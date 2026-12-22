use super::*;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{timeout, Duration},
};

pub async fn upgrade(
    State(app): State<Shared>,
    headers: axum::http::HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let origin = headers.get("origin").and_then(|v| v.to_str().ok());
    if !cfg!(target_os = "macos")
        || !origin.is_some_and(|o| o == app.local_origin || Some(o) == app.remote_origin.as_deref())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(65536)
        .on_upgrade(move |socket| relay(app, socket))
}

async fn relay(app: Shared, mut socket: WebSocket) {
    // Browser WebSockets cannot set a Bearer header. Authenticate before opening TCP.
    let Ok(Some(Ok(Message::Text(token)))) = timeout(Duration::from_secs(5), socket.recv()).await
    else {
        return;
    };
    let authorized = || matches!(auth::account(&app, token.as_str()), Ok(Some(1)));
    if !authorized() {
        return;
    }
    let Ok(Ok(mut tcp)) =
        timeout(Duration::from_secs(3), TcpStream::connect("127.0.0.1:5900")).await
    else {
        let _ = socket.send(Message::Text("unavailable".into())).await;
        return;
    };
    if socket.send(Message::Text("ready".into())).await.is_err() {
        return;
    }
    let mut buf = [0u8; 32768];
    let mut check = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = check.tick() => if !authorized() { break; },
            result = tcp.read(&mut buf) => {
                let Ok(n) = result else { break };
                if n == 0 || !matches!(timeout(Duration::from_secs(5),socket.send(Message::Binary(buf[..n].to_vec().into()))).await,Ok(Ok(()))) { break; }
            }
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    if !matches!(timeout(Duration::from_secs(5),tcp.write_all(&bytes)).await,Ok(Ok(()))) { break; }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => (),
                _ => break,
            }
        }
    }
}

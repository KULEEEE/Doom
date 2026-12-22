use super::*;
use axum::{body::Body, http::HeaderMap};
use std::{process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};
use webrtc::{
    api::{media_engine::MIME_TYPE_H264, APIBuilder},
    media::Sample,
    peer_connection::{
        peer_connection_state::RTCPeerConnectionState as PeerState,
        sdp::session_description::RTCSessionDescription, RTCPeerConnection,
    },
    rtp_transceiver::rtp_codec::RTCRtpCodecCapability,
    track::track_local::track_local_static_sample::TrackLocalStaticSample,
};

static VIEWERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);

fn token(headers: &HeaderMap) -> Result<String, Error> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_owned)
        .ok_or_else(missing)
}

async fn frames(
    app: Shared,
    key: String,
    peer: Option<Arc<RTCPeerConnection>>,
    tx: tokio::sync::mpsc::Sender<Result<Vec<u8>, std::io::Error>>,
) -> std::io::Result<()> {
    let mut command = Command::new("/usr/bin/swift");
    command.args(["-e", include_str!("display.swift")]);
    command.env("DOOM_JPEG", if peer.is_none() { "1" } else { "0" });
    let mut child = command.kill_on_drop(true).stdout(Stdio::piped()).spawn()?;
    let mut pipe = child.stdout.take().unwrap();
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    loop {
        let read = async {
            let len = pipe.read_u32().await? as usize;
            if !(1..=8 * 1024 * 1024).contains(&len) {
                return Err(std::io::Error::other("invalid frame"));
            }
            let mut data = vec![0; len + 4];
            data[..4].copy_from_slice(&(len as u32).to_be_bytes());
            pipe.read_exact(&mut data[4..]).await?;
            tx.send(Ok(data))
                .await
                .map_err(|_| std::io::Error::other("closed"))
        };
        tokio::pin!(read);
        loop {
            tokio::select! {
                result = &mut read => { result?; break; }
                _ = tx.closed() => return Ok(()),
                _ = tick.tick() => {
                    if !matches!(auth::account(&app, &key), Ok(Some(1))) ||
                        peer.as_ref().is_some_and(|p| p.connection_state()!=PeerState::Connected) {
                        return Ok(());
                    }
                }
            }
        }
    }
}

pub async fn view(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Response, Error> {
    let key = token(&headers)?;
    if !mac_control::display::can_capture() {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Screen Recording permission required",
        ));
    }
    let permit = VIEWERS
        .try_acquire()
        .map_err(|_| conflict("Display busy"))?;
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    if input["type"] == "jpeg" {
        tokio::spawn(async move {
            let _permit = permit;
            let _ = frames(app, key, None, tx).await;
        });
        let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
        return Ok((
            [
                ("cache-control", "no-store"),
                ("content-type", "application/octet-stream"),
            ],
            Body::from_stream(stream),
        )
            .into_response());
    }
    let offer: RTCSessionDescription =
        serde_json::from_value(input).map_err(|_| invalid("Bad offer"))?;
    let failed = |_| invalid("Display negotiation failed");
    let mut media = webrtc::api::media_engine::MediaEngine::default();
    media.register_default_codecs().map_err(failed)?;
    let registry = webrtc::api::interceptor_registry::register_default_interceptors(
        webrtc::interceptor::registry::Registry::new(), &mut media,
    ).map_err(failed)?;
    let peer = Arc::new(
        APIBuilder::new()
            .with_media_engine(media)
            .with_interceptor_registry(registry)
            .build()
            .new_peer_connection(Default::default())
            .await
            .map_err(failed)?,
    );
    let track = Arc::new(TrackLocalStaticSample::new(
        RTCRtpCodecCapability {
            mime_type: MIME_TYPE_H264.into(),
            clock_rate: 90000,
            sdp_fmtp_line: "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f"
                .into(),
            ..Default::default()
        },
        "screen".into(),
        "doom".into(),
    ));
    let negotiate = async {
        let sender = peer.add_track(track.clone()).await?;
        peer.set_remote_description(offer).await?;
        let answer = peer.create_answer(None).await?;
        let mut gathered = peer.gathering_complete_promise().await;
        peer.set_local_description(answer).await?;
        gathered.recv().await;
        Ok::<_, webrtc::Error>((sender, peer.local_description().await))
    };
    let Ok(Ok((sender, Some(answer)))) = timeout(Duration::from_secs(5), negotiate).await else {
        let _ = peer.close().await;
        return Err(invalid("Display negotiation failed"));
    };
    tokio::spawn(async move {
        let _permit = permit;
        let connected = timeout(Duration::from_secs(12), async {
            while peer.connection_state() != PeerState::Connected {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await;
        if connected.is_ok() && matches!(auth::account(&app, &key), Ok(Some(1))) {
            let capture = tokio::spawn(frames(app, key, Some(peer.clone()), tx));
            let mut buf = [0u8; 1500];
            loop {
                tokio::select! {
                    packet = sender.read(&mut buf) => if packet.is_err() { break; },
                    frame = rx.recv() => {
                        let Some(Ok(data)) = frame else { break; };
                        let sample = Sample { data: data[4..].to_vec().into(), duration:Duration::from_millis(50), ..Default::default() };
                        if !matches!(timeout(Duration::from_secs(2),track.write_sample(&sample)).await,Ok(Ok(()))) { break; }
                    }
                }
            }
            capture.abort();
        }
        let _ = peer.close().await;
    });
    Ok(Json(answer).into_response())
}

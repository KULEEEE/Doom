#![cfg(unix)]

use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

struct DataDir(PathBuf);

impl DataDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("doom-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Server {
    child: Child,
    origin: String,
    token: String,
}

impl Server {
    async fn start(data: &Path) -> Self {
        Self::with_cli(data, &data.join("codex-test")).await
    }

    async fn with_cli(data: &Path, cli: &Path) -> Self {
        let db = rusqlite::Connection::open(data.join("doom.sqlite3")).unwrap();
        db.execute_batch("CREATE TABLE IF NOT EXISTS web_account (id INTEGER PRIMARY KEY CHECK(id=1), username TEXT NOT NULL, salt BLOB NOT NULL, password_hash BLOB NOT NULL)").unwrap();
        let salt = [7u8; 16];
        let mut hash = [0u8; 32];
        ring::pbkdf2::derive(
            ring::pbkdf2::PBKDF2_HMAC_SHA256,
            std::num::NonZeroU32::new(600_000).unwrap(),
            &salt,
            b"test password 123",
            &mut hash,
        );
        db.execute(
            "INSERT OR IGNORE INTO web_account VALUES(1,?1,?2,?3)",
            rusqlite::params!["owner", salt.as_slice(), hash.as_slice()],
        )
        .unwrap();
        drop(db);
        let child = Command::new(env!("CARGO_BIN_EXE_doom"))
            .env("DOOM_DATA_DIR", data)
            .env("DOOM_PORT", "0")
            .env("DOOM_CODEX_BIN", cli)
            .env_remove("DOOM_REMOTE_ORIGIN")
            .stdout(Stdio::piped())
            .spawn()
            .expect("start Doom");
        let mut server = Self {
            child,
            origin: String::new(),
            token: String::new(),
        };
        let reader = BufReader::new(server.child.stdout.take().unwrap());
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut lines = reader.lines();
            let startup = lines.next().and_then(Result::ok);
            let _ = send.send(startup);
            for _ in lines {}
        });
        let origin = receive
            .recv_timeout(Duration::from_secs(10))
            .expect("Doom startup timed out")
            .expect("Doom exited without startup information");
        server.origin = origin.strip_prefix("Doom: ").unwrap().to_owned();
        server.token = client()
            .post(format!("{}/api/login", server.origin))
            .header("Origin", &server.origin)
            .json(&json!({"username":"owner","password":"test password 123"}))
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()["token"]
            .as_str()
            .unwrap()
            .to_owned();
        server
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        expected: StatusCode,
    ) -> reqwest::Response {
        let mut request = client()
            .request(method, format!("{}{path}", self.origin))
            .bearer_auth(&self.token)
            .header("Origin", self.origin.as_str());
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.unwrap();
        assert_eq!(response.status(), expected, "{path}");
        response
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap()
}

#[tokio::test]
async fn stage1_http_and_restart() {
    let data = DataDir::new();
    let server = Server::start(&data.0).await;
    let http = client();
    let bots_url = format!("{}/api/bots", server.origin);
    let page = http.get(server.origin.as_str()).send().await.unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    assert!(page.text().await.unwrap().contains("Doom에 연결"));
    assert_eq!(
        http.get(bots_url.as_str()).send().await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    let metrics: Value = server
        .request(Method::GET, "/api/memory-metrics", None, StatusCode::OK)
        .await.json().await.unwrap();
    assert_eq!(metrics["samples"], 0);
    assert_eq!(metrics["usage"]["completed"], 0);
    assert!(metrics["removed"].is_null());

    let mut bot = json!({"name":"검증 Bot","role":"테스트","persona":"","folder":data.0});
    for origin in [None, Some("https://invalid.example")] {
        let mut request = http
            .post(bots_url.as_str())
            .bearer_auth(&server.token)
            .json(&bot);
        if let Some(origin) = origin {
            request = request.header("Origin", origin);
        }
        assert_eq!(
            request.send().await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
    }

    let created: Value = server
        .request(Method::POST, "/api/bots", Some(bot.clone()), StatusCode::OK)
        .await
        .json()
        .await
        .unwrap();
    let bot_path = format!("/api/bots/{}", created["id"].as_i64().unwrap());
    server.request(Method::PUT, "/api/settings/model", Some(json!({"model":"doom-fixture","search_depth":2})), StatusCode::OK).await;
    server.request(Method::PUT, "/api/settings/model", Some(json!({"model":"invalid-change","search_depth":4})), StatusCode::BAD_REQUEST).await;
    server.request(Method::PUT, "/api/settings/model", Some(json!({"model":"doom-fixture"})), StatusCode::OK).await;
    bot["role"] = json!("수정됨");
    bot["model"] = json!("bot-fixture");
    server
        .request(Method::PUT, &bot_path, Some(bot), StatusCode::OK)
        .await;

    let workspaces = format!("{bot_path}/workspaces");
    let first: Value = server
        .request(
            Method::POST,
            &workspaces,
            Some(json!({"title":"첫 작업"})),
            StatusCode::OK,
        )
        .await
        .json()
        .await
        .unwrap();
    for number in 2..=16 {
        server
            .request(
                Method::POST,
                &workspaces,
                Some(json!({"title": format!("작업 {number}")})),
                StatusCode::OK,
            )
            .await;
    }
    server
        .request(
            Method::POST,
            &workspaces,
            Some(json!({"title":"한도 초과"})),
            StatusCode::CONFLICT,
        )
        .await;
    let workspace = format!("/api/workspaces/{}", first["id"].as_i64().unwrap());
    server
        .request(
            Method::POST,
            &format!("{workspace}/turns"),
            Some(json!({"prompt":"hello"})),
            StatusCode::SERVICE_UNAVAILABLE,
        )
        .await;
    use std::os::unix::fs::PermissionsExt;
    let fixture = data.0.join("codex-test");
    std::fs::write(&fixture, r#"#!/bin/sh
case " $* " in
  *" login status "*) echo 'Logged in using ChatGPT'; exit 0 ;;
esac
cat >/dev/null
echo '{"type":"item.completed","item":{"type":"agent_message","text":"테스트 응답"}}'
echo '{"type":"turn.completed","usage":{"input_tokens":20,"cached_input_tokens":4,"output_tokens":7}}'
"#).unwrap();
    std::fs::set_permissions(&fixture, std::fs::Permissions::from_mode(0o700)).unwrap();
    let turns_path = format!("{workspace}/turns");
    server
        .request(
            Method::POST,
            &turns_path,
            Some(json!({"prompt":"hello"})),
            StatusCode::OK,
        )
        .await;
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let items: Value = server
                .request(Method::GET, &turns_path, None, StatusCode::OK)
                .await
                .json()
                .await
                .unwrap();
            if items[0]["status"] != "running" {
                assert_eq!(items[0]["status"], "completed");
                assert_eq!(items[0]["output"], "테스트 응답");
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    server
        .request(
            Method::POST,
            &format!("{workspace}/archive"),
            None,
            StatusCode::OK,
        )
        .await;
    server
        .request(
            Method::POST,
            &format!("{workspace}/reopen"),
            None,
            StatusCode::OK,
        )
        .await;
    let usage: Value = server
        .request(Method::GET, "/api/usage", None, StatusCode::OK)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(usage[0]["model"], "bot-fixture");
    assert_eq!(usage[0]["requests"], 1);
    assert_eq!(usage[0]["input"], 20);
    assert_eq!(usage[0]["output"], 7);
    assert_eq!(usage[0]["cached"], 4);

    let old_token = server.token.clone();
    drop(server);
    let server = Server::start(&data.0).await;
    assert_eq!(
        http.get(format!("{}/api/bots", server.origin))
            .bearer_auth(old_token)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let bots: Value = server
        .request(Method::GET, "/api/bots", None, StatusCode::OK)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(bots[0]["role"], json!("수정됨"));
    assert_eq!(bots[0]["model"], "bot-fixture");
    let settings: Value = server.request(Method::GET, "/api/settings/model", None, StatusCode::OK)
        .await.json().await.unwrap();
    assert_eq!(settings["model"], "doom-fixture");
    assert_eq!(settings["search_depth"], 2);
    let restored: Vec<Value> = server
        .request(Method::GET, &workspaces, None, StatusCode::OK)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(restored.len(), 16);
    server
        .request(Method::DELETE, &bot_path, None, StatusCode::OK)
        .await;
    let bots: Value = server
        .request(Method::GET, "/api/bots", None, StatusCode::OK)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(bots, json!([]));
}

#[tokio::test]
#[ignore = "uses the signed-in Codex subscription and a local HTTP port"]
async fn real_codex_doom_memory_roundtrip() {
    let dir = DataDir::new();
    let cli = std::env::var_os("DOOM_CODEX_BIN").unwrap_or_else(|| "codex".into());
    let server = Server::with_cli(&dir.0, Path::new(&cli)).await;
    let path = "/api/workspaces/-1/turns";
    let input = json!({"language":"en","prompt":"Use the doom memory_put tool to save key smoke, kind report, title Smoke, body MCP roundtrip. Then confirm briefly."});
    server
        .request(Method::POST, path, Some(input), StatusCode::OK)
        .await;
    tokio::time::timeout(Duration::from_secs(320), async {
        loop {
            let items: Value = server
                .request(Method::GET, path, None, StatusCode::OK)
                .await
                .json()
                .await
                .unwrap();
            if items[0]["status"] != "running" {
                assert_eq!(items[0]["status"], "completed", "{}", items[0]["error"]);
                assert!(!items[0]["output"].as_str().unwrap().is_empty());
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    })
    .await
    .expect("live chat timed out");
    let data: Value = server
        .request(Method::GET, "/api/database", None, StatusCode::OK)
        .await
        .json()
        .await
        .unwrap();
    assert!(data["memory"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["key"] == "smoke"));
}

#[tokio::test]
async fn unavailable_local_bot_does_not_store_turns() {
    let data = DataDir::new();
    let server = Server::start(&data.0).await;
    let db = rusqlite::Connection::open(data.0.join("doom.sqlite3")).unwrap();
    db.execute(
        "INSERT INTO bots(name,role,persona,folder) VALUES('local','','',?)",
        [data.0.to_str().unwrap()],
    )
    .unwrap();
    let bot = db.last_insert_rowid();
    db.execute(
        "INSERT INTO local_bot_endpoints VALUES(?, '/nonexistent/bot.sock')",
        [bot],
    )
    .unwrap();
    let res = server
        .request(
            Method::POST,
            "/api/workspaces/-1/turns",
            Some(json!({"prompt":"synthetic local request","target_bot":bot})),
            StatusCode::SERVICE_UNAVAILABLE,
        )
        .await;
    assert!(res.text().await.unwrap().contains("로컬 봇"));
    let count: i64 = db
        .query_row("SELECT count(*) FROM turns", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn main_chat_routes_original_attachment_using_bot_registration() {
    let data = DataDir::new();
    let server = Server::start(&data.0).await;
    let db = rusqlite::Connection::open(data.0.join("doom.sqlite3")).unwrap();
    let socket = PathBuf::from("/tmp").join(format!("{}.sock", uuid::Uuid::new_v4()));
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let route = axum::routing::post(|axum::Json(input): axum::Json<Value>| async move {
        assert_eq!(input["attachments"][0]["data"], "YWJj");
        assert_eq!(input["prompt"], "explain this");
        axum::Json(json!({"answer":"fixture answer"}))
    });
    let service = tokio::spawn(async move {
        axum::serve(listener, axum::Router::new().route("/turns", route))
            .await
            .unwrap()
    });
    db.execute(
        "INSERT INTO bots(name,role,persona,folder) VALUES('fixture','','','.')",
        [],
    )
    .unwrap();
    let bot = db.last_insert_rowid();
    db.execute(
        "INSERT INTO local_bot_endpoints VALUES(?,?)",
        rusqlite::params![bot, socket.to_str().unwrap()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO local_bot_attachment_terms VALUES(?,'sample')",
        [bot],
    )
    .unwrap();
    let reply: Value = server.request(Method::POST, "/api/workspaces/-1/turns", Some(json!({
        "prompt":"explain this","attachments":[{"name":"sample.txt","mime":"text/plain","data":"YWJj","frames":[]}]
    })), StatusCode::OK).await.json().await.unwrap();
    assert_eq!(reply, json!({"answer":"fixture answer","bot":bot}));
    for table in ["turns", "attachments"] {
        let count: i64 = db
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
    service.abort();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn named_local_question_and_correction_use_registered_socket() {
    let data = DataDir::new();
    let server = Server::start(&data.0).await;
    let db = rusqlite::Connection::open(data.0.join("doom.sqlite3")).unwrap();
    let socket = PathBuf::from("/tmp").join(format!("{}.sock", uuid::Uuid::new_v4()));
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let route = axum::routing::post(|axum::Json(input): axum::Json<Value>| async move {
        assert!(input["history"].is_null());
        axum::Json(json!({"answer":input["prompt"]}))
    });
    let service = tokio::spawn(async move {
        axum::serve(listener, axum::Router::new().route("/turns", route)).await.unwrap()
    });
    db.execute("INSERT INTO bots(name,role,persona,folder) VALUES('의사','','','.')", []).unwrap();
    let bot = db.last_insert_rowid();
    db.execute("INSERT INTO local_bot_endpoints VALUES(?,?)", rusqlite::params![bot,socket.to_str().unwrap()]).unwrap();
    db.execute("INSERT INTO turns(workspace_id,prompt,model,status) VALUES(-1,'이전 질문','test','done')", []).unwrap();
    let previous = db.last_insert_rowid();
    for (prompt, expected) in [
        ("검사 원리를 의사한테 물어봐","검사 원리를 의사한테 물어봐"),
        ("의사봇에게 질문해 줘","의사봇에게 질문해 줘"),
        ("의사봇한테 물어보란거였음","이전 질문"),
    ] {
        let reply: Value = server.request(Method::POST,"/api/workspaces/-1/turns",
            Some(json!({"prompt":prompt,"previous_turn":previous})),StatusCode::OK).await.json().await.unwrap();
        assert_eq!(reply,json!({"answer":expected,"bot":bot}));
    }
    assert_eq!(db.query_row("SELECT count(*) FROM turns",[],|r| r.get::<_,i64>(0)).unwrap(),1);
    service.abort();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn bot_llm_and_ai_tools_are_independent_and_atomic() {
    let data = DataDir::new();
    let server = Server::start(&data.0).await;
    let mut ids = vec![];
    for name in ["video-test", "voice-test"] {
        let tools: Value = server.request(Method::POST, "/api/ai-tools",
            Some(json!({"name":name,"kind":"other","usage":"test"})), StatusCode::OK)
            .await.json().await.unwrap();
        ids.push(tools.as_array().unwrap().iter().find(|t| t["name"] == name).unwrap()["id"].clone());
    }
    let mut bot = json!({"name":"Studio","folder":data.0,"role":"","persona":"","model":"example","ai_tools":ids});
    let created: Value = server.request(Method::POST,"/api/bots",Some(bot.clone()),StatusCode::OK)
        .await.json().await.unwrap();
    let id = created["id"].as_i64().unwrap();
    bot["ai_tools"] = json!([ids[0],-1]);
    bot["model"] = json!("other");
    server.request(Method::PUT,&format!("/api/bots/{id}"),Some(bot),StatusCode::BAD_REQUEST).await;
    let db = rusqlite::Connection::open(data.0.join("doom.sqlite3")).unwrap();
    let saved: (String,i64) = db.query_row(
        "SELECT model,count(*) FROM bot_models JOIN bot_ai_tools USING(bot) WHERE bot=?",
        [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(saved, ("example".to_owned(), 2));
    server.request(Method::DELETE,&format!("/api/ai-tools/{}",ids[0]),None,StatusCode::CONFLICT).await;
}

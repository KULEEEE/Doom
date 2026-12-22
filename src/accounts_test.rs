use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

struct Local(Option<DuplexStream>);
impl axum::serve::Listener for Local {
    type Io = DuplexStream;
    type Addr = ();
    async fn accept(&mut self) -> (DuplexStream, ()) {
        match self.0.take() {
            Some(io) => (io, ()),
            None => std::future::pending().await,
        }
    }
    fn local_addr(&self) -> std::io::Result<()> {
        Ok(())
    }
}

pub(crate) async fn request(
    router: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
) -> (u16, Value) {
    let (mut io, server) = tokio::io::duplex(65536);
    let service = router.clone();
    let task =
        tokio::spawn(async move { axum::serve(Local(Some(server)), service).await.unwrap() });
    let body = body.to_string();
    let req=format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nOrigin: http://localhost\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
    io.write_all(req.as_bytes()).await.unwrap();
    let mut response = String::new();
    io.read_to_string(&mut response).await.unwrap();
    task.abort();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    (
        head.split_whitespace().nth(1).unwrap().parse().unwrap(),
        serde_json::from_str(body).unwrap_or_default(),
    )
}

#[tokio::test]
async fn legacy_owner_member_boundaries_and_revoke() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("schema.sql")).unwrap();
    db.execute_batch(include_str!("memory.sql")).unwrap();
    db.execute_batch("CREATE TABLE web_account(id INTEGER PRIMARY KEY CHECK(id=1),username TEXT NOT NULL,salt BLOB NOT NULL,password_hash BLOB NOT NULL);
        INSERT INTO bots VALUES(1,'Shared','role','persona','/private'); INSERT INTO bots VALUES(2,'Hidden','','','/private');
        INSERT INTO workspaces VALUES(1,1,'legacy',1); INSERT INTO turns(workspace_id,prompt,model) VALUES(1,'legacy secret','legacy');").unwrap();
    let hash = derive_password("owner password", &[1; 16]);
    db.execute(
        "INSERT INTO web_account VALUES(1,'owner',?,?)",
        params![[1u8; 16].as_slice(), hash.as_slice()],
    )
    .unwrap();
    for _ in 0..2 {
        db.execute_batch(include_str!("accounts.sql")).unwrap();
        db.execute_batch(include_str!("notifications.sql")).unwrap();
    }
    let app = Arc::new(App {
        db: Mutex::new(db),
        sessions: Default::default(),
        login_attempts: Default::default(),
        local_origin: "http://localhost".into(),
        remote_origin: None,
        provider: model::Codex::new(),
        controls: Default::default(),
    });
    {
        let db = app.db().unwrap();
        db.execute("INSERT INTO evidence(id,bot,topic,prompt,output) VALUES(101,1,'topic','q','a'),(102,-1,'doom','q','a'),(103,NULL,'legacy','q','a'),(104,999,'removed','q','a')", []).unwrap();
        let snapshot = store::snapshot(&db).unwrap();
        let nodes = snapshot["original_nodes"].as_array().unwrap();
        assert!(nodes.iter().any(|node| node["id"] == 101 && node["bot"] == 1 && node["bot_name"] == "Shared"));
        assert!(nodes.iter().any(|node| node["id"] == 103 && node["bot"].is_null()));
        assert!(nodes.iter().any(|node| node["id"] == 104 && node["bot"] == 999 && node["bot_name"].is_null()));
    }
    let r = router(app.clone());
    let login = |name: &str| json!({"username":name,"password":format!("{name} password")});
    let (code, owner) = request(&r, "POST", "/api/login", "", login("owner")).await;
    assert_eq!(code, 200);
    let admin = owner["token"].as_str().unwrap();
    let profile = "/api/doom-profile";
    let jpeg = "/9j/2Q=="; // JPEG signature and end marker for the storage endpoint.
    assert_eq!(request(&r, "GET", profile, "", Value::Null).await.0, 401);
    assert_eq!(request(&r, "GET", profile, admin, Value::Null).await, (200, json!({"photo":null})));
    assert_eq!(request(&r, "PUT", profile, admin, json!({"photo":jpeg})).await, (200, json!({"photo":jpeg})));
    assert_eq!(request(&r, "PUT", profile, admin, json!({"photo":"PHN2Zz4="})).await.0, 400);
    assert_eq!(request(&r, "GET", profile, admin, Value::Null).await, (200, json!({"photo":jpeg})));
    assert_eq!(
        request(&r, "GET", "/api/workspaces/1/turns", admin, Value::Null)
            .await
            .1[0]["prompt"],
        "legacy secret"
    );
    assert_eq!(
        request(&r, "GET", "/api/usage", admin, Value::Null).await.1[0]["requests"],
        1
    );
    let mut users = Vec::new();
    for name in ["alice", "bravo"] {
        let (code, data) = request(&r, "POST", "/api/accounts", admin, login(name)).await;
        assert_eq!(code, 200);
        let path = format!("/api/accounts/{}/bots/1", data["id"]);
        assert_eq!(request(&r, "PUT", &path, admin, Value::Null).await.0, 200);
        let (code, user) = request(&r, "POST", "/api/login", "", login(name)).await;
        assert_eq!(code, 200);
        users.push(user["token"].as_str().unwrap().to_owned());
    }
    for path in ["/api/display", "/api/display/input"] {
        assert_eq!(request(&r, "POST", path, "", json!({})).await.0, 401);
        assert_eq!(request(&r, "POST", path, &users[0], json!({})).await.0, 403);
    }
    assert_eq!(request(&r, "GET", "/api/display/available", admin, Value::Null).await,
        (200, json!(cfg!(target_os = "macos"))));
    let room = "/api/member/bots/1";
    for (method, path) in [
        ("GET", "/api/accounts"),
        ("POST", "/api/accounts"),
        ("PUT", "/api/accounts/3/bots/2"),
        ("DELETE", "/api/accounts/2/bots/1"),
        ("GET", "/api/database"),
        ("POST", "/api/database"),
        ("GET", "/api/workspaces/1/turns"),
        ("POST", "/api/workspaces/1/turns"),
        ("GET", "/api/attachments/1"),
        ("GET", "/api/running"),
        ("GET", "/api/usage"),
    ] {
        assert_eq!(
            request(&r, method, path, &users[0], Value::Null).await.0,
            403,
            "{path}"
        );
    }
    assert_eq!(
        request(&r, "POST", "/internal/tool", &users[0], json!({}))
            .await
            .0,
        404
    );
    assert_eq!(
        request(&r, "GET", "/api/member/bots/2", &users[0], Value::Null)
            .await
            .0,
        404
    );
    for v in [
        json!({"action":"file","name":"mine","text":"secret"}),
        json!({"action":"memory","text":"secret"}),
        json!({"action":"schedule","text":"secret","due":9999999999i64}),
    ] {
        assert_eq!(request(&r, "POST", room, &users[0], v).await.0, 200);
    }
    app.db()
        .unwrap()
        .execute(
            "INSERT INTO member_turns(account,bot,prompt,output) VALUES(2,1,'secret','secret')",
            [],
        )
        .unwrap();
    assert_eq!(request(&r, "GET", profile, &users[0], Value::Null).await.0, 403);
    assert_eq!(request(&r, "PUT", profile, &users[0], json!({"photo":""})).await.0, 403);
    assert_eq!(request(&r, "PUT", profile, admin, json!({"photo":""})).await, (200, json!({"photo":null})));
    assert_eq!(request(&r, "GET", profile, admin, Value::Null).await, (200, json!({"photo":null})));
    let (_, other) = request(&r, "GET", room, &users[1], Value::Null).await;
    assert_eq!(
        other,
        json!({"memory":null,"schedules":[],"turns":[],"files":[]})
    );
    assert_eq!(
        request(
            &r,
            "POST",
            room,
            &users[1],
            json!({"action":"read_file","id":1})
        )
        .await
        .0,
        404
    );
    let old = accounts::epoch(&app.db().unwrap(), 2, 1).unwrap();
    assert!(accounts::append_delta(&app.db().unwrap(), 2, 1, 1, &old, "streamed output").unwrap());
    assert_eq!(
        request(&r, "DELETE", "/api/accounts/2/bots/1", admin, Value::Null)
            .await
            .0,
        200
    );
    assert_eq!(
        request(&r, "GET", room, &users[0], Value::Null).await.0,
        404
    );
    assert_eq!(
        request(
            &r,
            "POST",
            room,
            &users[0],
            json!({"action":"chat","text":"x"})
        )
        .await
        .0,
        404
    );
    assert!(
        !accounts::append_delta(&app.db().unwrap(), 2, 1, 1, &old, "must not be stored").unwrap()
    );
    assert_eq!(
        request(&r, "PUT", "/api/accounts/2/bots/1", admin, Value::Null)
            .await
            .0,
        200
    );
    assert_ne!(old, accounts::epoch(&app.db().unwrap(), 2, 1).unwrap());
    let (_, restored) = request(&r, "GET", room, &users[0], Value::Null).await;
    assert_eq!(restored["turns"][0]["status"], "revoked");
    assert_eq!(restored["schedules"], json!([]));
    assert_eq!(request(&r, "DELETE", "/api/accounts/2", &users[1], Value::Null).await.0, 403);
    assert_eq!(request(&r, "DELETE", "/api/accounts/1", admin, Value::Null).await.0, 404);
    {
        let db = app.db().unwrap();
        db.execute("INSERT INTO member_schedules(account,bot,prompt,due) VALUES(2,1,'scheduled',9999999999)", []).unwrap();
        db.execute("INSERT INTO member_files(account,bot,name,body) VALUES(3,1,'other','other')", []).unwrap();
        db.execute_batch("CREATE TRIGGER block_member_delete BEFORE DELETE ON members BEGIN SELECT RAISE(ABORT, 'test rollback'); END;").unwrap();
    }
    assert_eq!(request(&r, "DELETE", "/api/accounts/2", admin, Value::Null).await.0, 500);
    assert_eq!(request(&r, "GET", room, &users[0], Value::Null).await.0, 200);
    assert_eq!(app.db().unwrap().query_row("SELECT count(*) FROM member_files WHERE account=2", [], |row| row.get::<_,i64>(0)).unwrap(), 1);
    app.db().unwrap().execute_batch("DROP TRIGGER block_member_delete").unwrap();
    let active_epoch = accounts::epoch(&app.db().unwrap(), 2, 1).unwrap();
    assert_eq!(request(&r, "DELETE", "/api/accounts/2", admin, Value::Null).await.0, 200);
    assert_eq!(request(&r, "GET", room, &users[0], Value::Null).await.0, 401);
    assert_eq!(request(&r, "GET", room, &users[1], Value::Null).await.0, 200);
    {
        let db = app.db().unwrap();
        for table in ["members", "member_turns", "member_memory", "member_schedules", "member_files", "bot_grants"] {
            let column = if table == "members" { "id" } else { "account" };
            let sql = format!("SELECT count(*) FROM {table} WHERE {column}=2");
            assert_eq!(db.query_row(&sql, [], |row| row.get::<_,i64>(0)).unwrap(), 0, "{table}");
        }
        assert_eq!(db.query_row("SELECT count(*) FROM member_files WHERE account=3", [], |row| row.get::<_,i64>(0)).unwrap(), 1);
        assert_eq!(db.query_row("SELECT count(*) FROM turns", [], |row| row.get::<_,i64>(0)).unwrap(), 1);
        assert!(!accounts::append_delta(&db, 2, 1, 1, &active_epoch, "late output").unwrap());
    }
    let (status, new_account) = request(&r, "POST", "/api/accounts", admin, login("charlie")).await;
    assert_eq!(status, 200);
    assert!(new_account["id"].as_i64().unwrap() > 3);
    assert_eq!(
        request(&r, "POST", "/api/logout", &users[1], Value::Null)
            .await
            .0,
        200
    );
    assert_eq!(
        request(&r, "GET", room, &users[1], Value::Null).await.0,
        401
    );
}

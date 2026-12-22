use super::*;
use std::{path::PathBuf,time::Duration};
use crate::accounts_test::request;
use std::os::unix::fs::PermissionsExt;

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn stored_notifications_survive_restart_and_attach_to_the_correct_account() {
    let dir = Directory(env::temp_dir().join(format!("doom-notifications-{}", Uuid::new_v4())));
    fs::create_dir(&dir.0).unwrap();
    let file = dir.0.join("doom.sqlite3");
    let cli = dir.0.join("codex");
    fs::write(
        &cli,
        r#"#!/bin/sh
cd "${0%/*}" || exit 1
while [ "$1" = "-c" ]; do shift 2; done
case "$1" in
login) echo 'Logged in using ChatGPT';;
app-server)
  read -r initialize
  echo '{"id":1,"result":{}}'
  read -r ready; read -r thread
  case "$thread" in *model/list*) echo '{"id":2,"result":{"data":[],"nextCursor":null}}'; exit 0;; esac
  echo '{"id":2,"result":{"thread":{"id":"test"}}}'
  read -r turn
  case "$thread" in *'Classify the latest'*)
    printf '%s\n' '{"method":"item/agentMessage/delta","params":{"delta":"{\"bot\":null}"}}'
    echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}'
    exit 0;;
  esac
  printf '%s\n' "$turn" >> owner-input
  echo '{"method":"item/agentMessage/delta","params":{"itemId":"answer","delta":"OK"}}'
  echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}';;
exec)
  cat > member-input
  echo '{"type":"item.completed","item":{"type":"agent_message","text":"OK"}}'
  echo '{"type":"turn.completed","usage":{"input_tokens":5,"output_tokens":2}}';;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    let new_app = || {
        let db = Connection::open(&file).unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        for schema in [
            include_str!("../schema.sql"),
            include_str!("../accounts.sql"),
            include_str!("../memory.sql"),
            include_str!("../notifications.sql"),
        ] {
            db.execute_batch(schema).unwrap();
        }
        db.execute_batch(
            "INSERT OR IGNORE INTO web_account VALUES(1,'owner',X'00',X'00');
             INSERT OR IGNORE INTO members VALUES(2,'member',X'00',X'00'),(3,'other',X'00',X'00'),(4,'trade',X'00',X'00');
             INSERT OR IGNORE INTO bot_grants VALUES(2,1,'grant'),(3,1,'other-grant');",
        )
        .unwrap();
        let mut provider = model::Codex::new();
        provider.binary = cli.to_str().unwrap().into();
        Arc::new(App {
            db: Mutex::new(db),
            local_origin: "http://localhost".into(),
            remote_origin: None,
            provider,
            login_attempts: Default::default(),
            controls: Default::default(),
            sessions: Mutex::new(
                [("owner", 1), ("member", 2), ("other", 3), ("trade", 4)]
                    .into_iter()
                    .map(|(name, id)| {
                        (
                            name.into(),
                            (std::time::Instant::now() + Duration::from_secs(60), id),
                        )
                    })
                    .collect(),
            ),
        })
    };
    {
        let db = Connection::open(&file).unwrap();
        db.execute_batch(include_str!("../schema.sql")).unwrap();
        db.execute(
            "INSERT INTO bots VALUES(-1,'Doom','owner','',?),(1,'Assigned','member','',?)",
            [dir.0.to_str().unwrap(); 2],
        )
        .unwrap();
        db.execute("INSERT INTO workspaces VALUES(-1,-1,'Doom',1)", [])
            .unwrap();
    }
    let app = new_app();
    for (account, title) in [(1, "Owner Test Listing"), (2, "Member Test Listing")] {
        app.db().unwrap().execute(
            "INSERT INTO notifications(account,source,scope,fingerprint,payload) VALUES(?,'fixture','old',X'00',?)",
            params![account, json!({"identity":title,"after":{"description":title}}).to_string()],
        ).unwrap();
    }
    let router = crate::router(app.clone());
    for allow in [false, true] {
        for socket in ["", "/tmp/model.sock"] {
            let (status, bot) = request(&router, "POST", "/api/bots", "owner",
                json!({"name":"Capability test","role":"","persona":"","folder":dir.0,
                       "allow_notifications":allow,"model_socket":socket})).await;
            assert_eq!(status, 200);
            assert_eq!(bot["token"].is_string(), allow);
            let id = bot["id"].as_i64().unwrap();
            let db = app.db().unwrap();
            assert_eq!(crate::local_bot::registered(&db, id).unwrap(), !socket.is_empty());
            let senders: i64 = db.query_row("SELECT count(*) FROM notification_senders WHERE bot=? AND account=1", [id], |row| row.get(0)).unwrap();
            assert_eq!(senders, i64::from(allow));
        }
    }
    let get = |who| request(&router, "GET", "/api/notifications", who, Value::Null);
    assert_eq!(get("anonymous").await.0, 401);
    let (owner_status, owner) = get("owner").await;
    let (member_status, member) = get("member").await;
    assert_eq!((owner_status, member_status), (200, 200));
    assert_eq!(owner["unread"], 1);
    assert_eq!(member["unread"], 1);
    assert_eq!(get("other").await.1, json!({"items":[],"unread":0}));
    let owner_id = owner["items"][0]["id"].as_i64().unwrap();
    let member_id = member["items"][0]["id"].as_i64().unwrap();
    let mark = format!("/api/notifications/{owner_id}/read");
    assert_eq!(
        request(&router, "POST", &mark, "member", Value::Null)
            .await
            .0,
        404
    );
    for _ in 0..2 {
        assert_eq!(
            request(&router, "POST", &mark, "owner", Value::Null)
                .await
                .0,
            200
        );
    }
    assert_eq!(get("owner").await.1["unread"], 0);
    app.db().unwrap().execute(
        "INSERT INTO notifications(account,source,scope,fingerprint,payload)
         SELECT account,source,scope,X'01',payload FROM notifications WHERE id=?",
        [owner_id],
    ).unwrap();
    let clear = |who| {
        request(&router, "POST", "/api/notifications/clear-read", who, Value::Null)
    };
    assert_eq!(clear("anonymous").await.0, 401);
    assert_eq!(clear("member").await, (200, json!({"cleared":0})));
    assert_eq!(clear("owner").await, (200, json!({"cleared":1})));
    assert_eq!(clear("owner").await, (200, json!({"cleared":0})));
    assert_eq!(get("member").await.1["unread"], 1);
    {
        let db = app.db().unwrap();
        for table in [
            "turns",
            "member_turns",
            "evidence",
            "memory",
            "member_memory",
            "model_requests",
            "turn_notifications",
            "member_turn_notifications",
        ] {
            assert_eq!(
                db.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row
                    .get::<_, i64>(0))
                    .unwrap(),
                0,
                "{table}"
            );
        }
    }
    drop(router);
    drop(app);
    let app = new_app();
    let router = crate::router(app.clone());
    let (_, inbox) = request(&router, "GET", "/api/notifications", "owner", Value::Null).await;
    assert_eq!(inbox["unread"], 1);
    assert_eq!(inbox["items"].as_array().unwrap().len(), 1);
    assert_ne!(inbox["items"][0]["id"], owner_id);
    let doom = "/api/workspaces/-1/turns";
    let room = "/api/member/bots/1";
    assert_eq!(
        request(
            &router,
            "POST",
            doom,
            "owner",
            json!({"prompt":"", "notification_id":owner_id})
        )
        .await
        .0,
        400
    );
    assert_eq!(
        request(
            &router,
            "POST",
            doom,
            "owner",
            json!({"prompt":"What?", "notification_id":member_id})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        request(
            &router,
            "POST",
            room,
            "member",
            json!({"action":"chat","text":"What?", "notification_id":owner_id})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        request(
            &router,
            "POST",
            doom,
            "owner",
            json!({"prompt":"Question without attachment"})
        )
        .await
        .0,
        200
    );
    let (status, turn) = request(
        &router,
        "POST",
        doom,
        "owner",
        json!({"prompt":"When does it close?", "language":"en", "notification_id":owner_id}),
    )
    .await;
    assert_eq!(status, 200, "{turn}");
    assert_eq!(
        request(
            &router,
            "POST",
            room,
            "member",
            json!({"action":"chat","text":"When?", "notification_id":member_id})
        )
        .await
        .0,
        200
    );
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let complete = app.db().unwrap().query_row(
                "SELECT (SELECT status FROM turns WHERE id=?)='completed' AND (SELECT status FROM member_turns LIMIT 1)='completed' AND (SELECT count(*) FROM turns WHERE status='completed')=2",
                [turn["id"].as_i64().unwrap()],
                |row| row.get::<_, Option<bool>>(0),
            ).unwrap();
            if complete == Some(true) { break; }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }).await.unwrap();

    let db = app.db().unwrap();
    assert_eq!(
        db.query_row(
            "SELECT prompt, notification FROM turns JOIN turn_notifications ON turn=id",
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        )
        .unwrap(),
        ("When does it close?".into(), owner_id)
    );
    assert_eq!(
        db.query_row(
            "SELECT notification FROM member_turn_notifications",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        member_id
    );
    let model_input = fs::read_to_string(dir.0.join("owner-input")).unwrap();
    assert!(model_input
        .lines()
        .filter(|line| line.contains("Owner Test Listing"))
        .all(|line| line.contains("When does it close?")));
    assert!(model_input.contains("Owner Test Listing"));
    assert!(model_input.contains("Question without attachment"));
    assert!(!model_input.contains("Member Test Listing"));
    let model_input = fs::read_to_string(dir.0.join("member-input")).unwrap();
    assert!(model_input.contains("Member Test Listing"));
    assert!(!model_input.contains("Owner Test Listing"));
}

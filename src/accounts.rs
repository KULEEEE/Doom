// The legacy singleton is the local owner. Member identifiers start at two.
use super::*;
use axum::{extract::Path, routing::delete, Extension};

#[derive(Clone, Copy)]
pub struct Identity(pub i64);

pub fn member_route(path: &str) -> bool {
    matches!(
        path,
        "/api/me" | "/api/logout" | "/api/member/bots" | "/api/member/bots/{bot}"
            | "/api/notifications" | "/api/notifications/clear-read" | "/api/notifications/{id}/read"
    )
}

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/me", get(me))
        .route("/accounts", get(accounts).post(create))
        .route("/accounts/{account}", delete(remove))
        .route(
            "/accounts/{account}/bots/{bot}",
            put(grant).merge(delete(revoke)),
        )
        .route("/member/bots", get(assigned))
        .route("/member/bots/{bot}", get(room).post(action))
}

async fn me(Extension(Identity(id)): Extension<Identity>) -> Api {
    Ok(Json(json!({"admin":id==1})))
}

async fn accounts(State(app): State<Shared>) -> Api {
    let db = app.db()?;
    collect(&db,"SELECT id,username,(SELECT json_group_array(bot) FROM bot_grants WHERE account=m.id) FROM members m ORDER BY username",[],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"username":r.get::<_,String>(1)?,"bots":serde_json::from_str::<Value>(&r.get::<_,String>(2)?).unwrap_or_default()})))
}

async fn create(State(app): State<Shared>, Json(input): Json<Credentials>) -> Api {
    let name = input.username.trim();
    if name.is_empty()
        || name.len() > 100
        || input.password.chars().count() < 12
        || input.password.len() > 1024
    {
        return Err(invalid("Check username and password length"));
    }
    let mut salt = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut salt)
        .map_err(|_| invalid("Unavailable"))?;
    let hash = derive_password(&input.password, &salt);
    let db = app.db()?;
    let changed=db.execute("INSERT OR IGNORE INTO members SELECT max(coalesce((SELECT seq FROM sqlite_sequence WHERE name='members'),1),coalesce((SELECT max(id) FROM members),1),1)+1,?1,?2,?3 WHERE NOT EXISTS(SELECT 1 FROM web_account WHERE username=?1)",params![name,salt.as_slice(),hash.as_slice()])?;
    if changed == 0 {
        return Err(conflict("Username already exists"));
    }
    Ok(Json(json!({"id":db.last_insert_rowid()})))
}

async fn remove(State(app): State<Shared>, Path(account): Path<i64>) -> Api {
    if account <= 1 {
        return Err(missing());
    }
    let mut db = app.db()?;
    let tx = db.transaction()?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM members WHERE id=?)", [account], |r| r.get::<_, bool>(0))? {
        return Err(missing());
    }
    for table in ["member_turns", "member_memory", "member_schedules", "member_files", "bot_grants", "notifications", "notification_senders", "notification_cursors", "persistent_sessions"] {
        tx.execute(&format!("DELETE FROM {table} WHERE account=?"), [account])?;
    }
    tx.execute("DELETE FROM members WHERE id=?", [account])?;
    tx.commit()?;
    app.sessions.lock().unwrap().retain(|_, (_, id)| *id != account);
    Ok(Json(json!(true)))
}

async fn grant(State(app): State<Shared>, Path((account, bot)): Path<(i64, i64)>) -> Api {
    let db = app.db()?;
    if bot <= 0
        || !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM bots,members WHERE bots.id=? AND members.id=?)",
            params![bot, account],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(missing());
    }
    db.execute(
        "INSERT OR IGNORE INTO bot_grants VALUES(?,?,?)",
        params![account, bot, Uuid::new_v4().to_string()],
    )?;
    Ok(Json(json!(true)))
}

async fn revoke(State(app): State<Shared>, Path((account, bot)): Path<(i64, i64)>) -> Api {
    let mut db = app.db()?;
    let tx = db.transaction()?;
    tx.execute("DELETE FROM notification_senders WHERE account=? AND bot=?", [account, bot])?;
    tx.execute(
        "DELETE FROM bot_grants WHERE account=? AND bot=?",
        params![account, bot],
    )?;
    tx.execute(
        "DELETE FROM member_schedules WHERE account=? AND bot=?",
        params![account, bot],
    )?;
    tx.execute(
        "UPDATE member_turns SET status='revoked' WHERE account=? AND bot=? AND status='running'",
        params![account, bot],
    )?;
    tx.commit()?;
    Ok(Json(json!(true)))
}

async fn assigned(State(app): State<Shared>, Extension(Identity(id)): Extension<Identity>) -> Api {
    let db = app.db()?;
    collect(&db,"SELECT b.id,b.name FROM bots b JOIN bot_grants g ON g.bot=b.id WHERE g.account=? ORDER BY b.name",[id],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?})))
}

pub(super) fn epoch(db: &Connection, id: i64, bot: i64) -> Result<String, Error> {
    db.query_row(
        "SELECT epoch FROM bot_grants WHERE account=? AND bot=?",
        params![id, bot],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(missing)
}

async fn room(
    State(app): State<Shared>,
    Extension(Identity(id)): Extension<Identity>,
    Path(bot): Path<i64>,
) -> Api {
    let db = app.db()?;
    epoch(&db, id, bot)?;
    let rows = |sql| store::rows(&db, sql, params![id, bot]);
    Ok(Json(json!({
        "turns":rows("SELECT json_object('prompt',prompt,'output',output,'status',status) FROM (SELECT * FROM member_turns WHERE account=? AND bot=? ORDER BY id DESC LIMIT 50) ORDER BY id")?,
        "memory":db.query_row("SELECT body FROM member_memory WHERE account=? AND bot=?",params![id,bot],|r|r.get::<_,String>(0)).optional()?,
        "schedules":rows("SELECT json_object('prompt',prompt,'due',due) FROM member_schedules WHERE account=? AND bot=? ORDER BY due")?,
        "files":rows("SELECT json_object('id',id,'name',name) FROM member_files WHERE account=? AND bot=? ORDER BY id")?
    })))
}

fn start(
    app: &Shared,
    db: &Connection,
    id: i64,
    bot: i64,
    prompt: &str,
    language: &str,
    notification: Option<i64>,
) -> Result<(), Error> {
    let grant = epoch(db, id, bot)?;
    if crate::local_bot::registered(db, bot)? {
        return Err(invalid("소유자의 둠 메인 채팅에서 보내세요"));
    }
    let attachment = notification
        .map(|key| notifications::context(db, id, key))
        .transpose()?;
    let (role, persona, folder): (String, String, String) = db.query_row(
        "SELECT role,persona,folder FROM bots WHERE id=?",
        [bot],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let memory = db
        .query_row(
            "SELECT body FROM member_memory WHERE account=? AND bot=?",
            params![id, bot],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    let history=store::rows(db,"SELECT json_object('user',prompt,'assistant',substr(output,-8000)) FROM (SELECT * FROM member_turns WHERE account=? AND bot=? AND status='completed' ORDER BY id DESC LIMIT 12) ORDER BY id",params![id,bot])?;
    let files=store::rows(db,"SELECT json_object('name',name,'text',substr(body,1,8000)) FROM member_files WHERE account=? AND bot=? ORDER BY id DESC LIMIT 4",params![id,bot])?;
    db.execute(
        "INSERT INTO member_turns(account,bot,prompt) VALUES(?,?,?)",
        params![id, bot, prompt],
    )?;
    let turn = db.last_insert_rowid();
    let guidance = if let Some(notification) = notification {
        db.execute(
            "INSERT INTO member_turn_notifications VALUES(?,?)",
            params![turn, notification],
        )?;
        notifications::CONTEXT_GUIDANCE
    } else {
        ""
    };
    let mut context = vec![json!({"history":history,"memory":memory,"files":files,"request":prompt})];
    context.extend(attachment);
    let task = crate::orchestration::Invocation {
        owner_mac: false,
        visual_input: vec![],
        id: turn,
        workspace: 0,
        instructions: format!("{role}\n{persona}\nReply in {language}. You are serving one assigned user. Do not use MCP tools or access files outside the bot folder.{guidance}"),
        context,
        folder,
        thread: None,
        model: crate::model_settings::selected(db, bot)?,
        writable: false,
        scheduled: false,
        capability: None,
    };
    let app = app.clone();
    tokio::spawn(async move {
        let call = app.provider.generate(&app, &task, |delta| {
            let db = app.db().map_err(|_| "Storage error".to_owned())?;
            append_delta(&db, id, bot, turn, &grant, delta)
                .map_err(|_| "Storage error".to_owned())?
                .then_some(())
                .ok_or_else(|| "Access revoked".to_owned())
        });
        tokio::pin!(call);
        loop {
            if !app
                .db()
                .ok()
                .and_then(|db| epoch(&db, id, bot).ok())
                .is_some_and(|current| current == grant)
            {
                break;
            }
            tokio::select! {
                result=&mut call=>{
                    let (status,usage)=match result {Ok(u)=>("completed",u.to_string()),Err(_)=>("failed",String::new())};
                    if let Ok(db)=app.db(){let _=db.execute("UPDATE member_turns SET status=?,usage=? WHERE id=? AND status='running' AND EXISTS(SELECT 1 FROM bot_grants WHERE account=? AND bot=? AND epoch=?)",params![status,usage,turn,id,bot,grant]);}
                    break;
                },
                _=tokio::time::sleep(std::time::Duration::from_millis(200))=>{}
            }
        }
    });
    Ok(())
}

pub(super) fn append_delta(
    db: &Connection,
    id: i64,
    bot: i64,
    turn: i64,
    grant: &str,
    delta: &str,
) -> Result<bool, Error> {
    Ok(db.execute("UPDATE member_turns SET output=output || ?1 WHERE id=?2 AND account=?3 AND bot=?4 AND status='running' AND EXISTS(SELECT 1 FROM bot_grants WHERE account=?3 AND bot=?4 AND epoch=?5)", params![delta,turn,id,bot,grant])?==1)
}

async fn action(
    State(app): State<Shared>,
    Extension(Identity(id)): Extension<Identity>,
    Path(bot): Path<i64>,
    Json(v): Json<Value>,
) -> Api {
    let mut db = app.db()?;
    epoch(&db, id, bot)?;
    match v["action"].as_str() {
        Some("chat") => {
            let notification = match &v["notification_id"] {
                Value::Null => None,
                value => Some(value.as_i64().ok_or_else(|| invalid("Invalid notification ID"))?),
            };
            let tx = db.transaction()?;
            start(
                &app,
                &tx,
                id,
                bot,
                store::field(&v, "text", 12000)?,
                if v["language"] == "en" {
                    "English"
                } else {
                    "Korean"
                },
                notification,
            )?;
            tx.commit()?;
        }
        Some("memory") => {
            db.execute("INSERT INTO member_memory VALUES(?,?,?) ON CONFLICT(account,bot) DO UPDATE SET body=excluded.body",params![id,bot,v["text"].as_str().filter(|s|s.len()<=16000).ok_or_else(||invalid("Invalid memory"))?])?;
        }
        Some("schedule") => {
            let due = v["due"].as_i64().ok_or_else(|| invalid("Invalid time"))?;
            db.execute(
                "INSERT INTO member_schedules(account,bot,prompt,due) VALUES(?,?,?,?)",
                params![id, bot, store::field(&v, "text", 12000)?, due],
            )?;
        }
        Some("file") => {
            db.execute(
                "INSERT INTO member_files(account,bot,name,body) VALUES(?,?,?,?)",
                params![
                    id,
                    bot,
                    store::field(&v, "name", 200)?,
                    store::field(&v, "text", 32000)?
                ],
            )?;
        }
        Some("read_file") => {
            let body = db
                .query_row(
                    "SELECT body FROM member_files WHERE account=? AND bot=? AND id=?",
                    params![id, bot, v["id"].as_i64()],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
                .ok_or_else(missing)?;
            return Ok(Json(json!({"text":body})));
        }
        _ => return Err(invalid("Unknown action")),
    }
    Ok(Json(json!(true)))
}

pub async fn scheduler(app: Shared) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let tick = || -> Result<(), Error> {
            let mut db = app.db()?;
            let tx = db.transaction()?;
            let due=tx.query_row("SELECT id,account,bot,prompt FROM member_schedules WHERE due<=unixepoch() ORDER BY due LIMIT 1",[],|r|Ok((r.get::<_,i64>(0)?,r.get(1)?,r.get(2)?,r.get::<_,String>(3)?))).optional()?;
            if let Some((job, id, bot, prompt)) = due {
                start(&app, &tx, id, bot, &prompt, "the language of the request", None)?;
                tx.execute("DELETE FROM member_schedules WHERE id=?", [job])?;
            }
            tx.commit()?;
            Ok(())
        };
        let _ = tick();
    }
}

use super::*;

pub fn hash(token: &str) -> [u8; 32] {
    let digest = ring::digest::digest(&ring::digest::SHA256, token.as_bytes());
    let mut hash = [0; 32];
    hash.copy_from_slice(digest.as_ref());
    hash
}

pub fn account(app: &Shared, token: &str) -> Result<Option<i64>, Error> {
    {
        let mut sessions = app.sessions.lock().unwrap();
        sessions.retain(|_, (expiry, _)| *expiry > std::time::Instant::now());
        if let Some((_, account)) = sessions.get(token) {
            return Ok(Some(*account));
        }
    }
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(None);
    }
    let db = app.db()?;
    db.query_row(
        "SELECT account FROM persistent_sessions WHERE token_hash=? AND expires_at>unixepoch() AND (EXISTS(SELECT 1 FROM web_account WHERE id=account) OR EXISTS(SELECT 1 FROM members WHERE id=account))",
        [hash(token).as_slice()],
        |row| row.get(0),
    ).optional().map_err(Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts_test::request;

    fn make_app(db: Connection) -> Shared {
        Arc::new(App {
            db: Mutex::new(db),
            sessions: Default::default(),
            login_attempts: Default::default(),
            local_origin: "http://localhost".into(),
            remote_origin: None,
            provider: model::Codex::new(),
            controls: Default::default(),
        })
    }

    #[tokio::test]
    async fn persistent_session_restart_expiry_logout_and_account_deletion() {
        let path = std::env::temp_dir().join(format!("doom-auth-{}.sqlite", Uuid::new_v4()));
        let db = Connection::open(&path).unwrap();
        db.execute_batch(include_str!("schema.sql")).unwrap();
        db.execute_batch(include_str!("accounts.sql")).unwrap();
        db.execute_batch(include_str!("memory.sql")).unwrap();
        db.execute_batch(include_str!("notifications.sql")).unwrap();
        let salt = [7u8; 16];
        let password = derive_password("password for test", &salt);
        db.execute("INSERT INTO web_account VALUES(1,'owner',?,?)", params![salt.as_slice(),password.as_slice()]).unwrap();
        db.execute("INSERT INTO members(id,username,salt,password_hash) VALUES(2,'member',?,?)", params![salt.as_slice(),password.as_slice()]).unwrap();
        db.execute("INSERT INTO bots(id,name,role,persona,folder) VALUES(1,'bot','','','.')", []).unwrap();
        db.execute("INSERT INTO bot_grants VALUES(2,1,'grant')", []).unwrap();
        let app = make_app(db);
        let router = crate::router(app.clone());
        let login = |username: &str, remember: bool| json!({"username":username,"password":"password for test","remember":remember});
        let (_, persistent) = request(&router,"POST","/api/login","",login("member",true)).await;
        let persistent = persistent["token"].as_str().unwrap().to_owned();
        let (_, temporary) = request(&router,"POST","/api/login","",login("owner",false)).await;
        let temporary = temporary["token"].as_str().unwrap().to_owned();
        {
            let db = app.db().unwrap();
            let (stored, seconds): (Vec<u8>, i64) = db.query_row("SELECT token_hash, expires_at-unixepoch() FROM persistent_sessions", [], |r|Ok((r.get(0)?,r.get(1)?))).unwrap();
            assert_eq!(stored, hash(&persistent));
            assert_ne!(stored, persistent.as_bytes());
            assert!((30*86400-5..=30*86400).contains(&seconds));
        }
        drop(router);
        drop(app);
        let restarted = make_app(Connection::open(&path).unwrap());
        let router = crate::router(restarted.clone());
        assert_eq!(request(&router,"GET","/api/member/bots/1",&persistent,Value::Null).await.0,200);
        assert_eq!(request(&router,"GET","/api/me",&temporary,Value::Null).await.0,401);
        let (_, owner) = request(&router,"POST","/api/login","",login("owner",true)).await;
        let owner = owner["token"].as_str().unwrap();
        assert_eq!(request(&router,"DELETE","/api/accounts/2/bots/1",owner,Value::Null).await.0,200);
        assert_eq!(request(&router,"GET","/api/member/bots/1",&persistent,Value::Null).await.0,404);
        assert_eq!(request(&router,"POST","/api/logout",&persistent,Value::Null).await.0,200);
        assert_eq!(request(&router,"GET","/api/me",&persistent,Value::Null).await.0,401);
        let (_, member) = request(&router,"POST","/api/login","",login("member",true)).await;
        let member = member["token"].as_str().unwrap();
        assert_eq!(request(&router,"DELETE","/api/accounts/2",owner,Value::Null).await.0,200);
        assert_eq!(request(&router,"GET","/api/me",member,Value::Null).await.0,401);
        restarted.db().unwrap().execute("UPDATE persistent_sessions SET expires_at=unixepoch() WHERE account=1",[]).unwrap();
        assert_eq!(request(&router,"GET","/api/me",owner,Value::Null).await.0,401);
        drop(router);
        drop(restarted);
        std::fs::remove_file(path).unwrap();
    }
}

mod accounts;
mod auth;
mod console;
mod local_bot;
mod live;
mod mac_control;
mod screen_share;
#[cfg(target_os = "macos")]
mod display;
mod mcp;
mod media;
mod vault;
mod generated_images;
mod model;
mod model_settings;
mod reply_style;
mod supervision;
mod notifications;
mod orchestration;
mod store;
mod memory_metrics;

use axum::{
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, OptionalExtension, Params, Row};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env, fs,
    sync::{Arc, Mutex},
};
use subtle::ConstantTimeEq;
use uuid::Uuid;

struct App {
    db: Mutex<Connection>,
    sessions: Mutex<std::collections::HashMap<String, (std::time::Instant, i64)>>,
    login_attempts: Mutex<Vec<std::time::Instant>>,
    local_origin: String,
    remote_origin: Option<String>,
    provider: model::Codex,
    controls: Mutex<std::collections::HashMap<i64, orchestration::Control>>,
}

type Shared = Arc<App>;
type Api = Result<Json<Value>, Error>;
#[derive(Debug)]
struct Error(StatusCode, &'static str);

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        eprintln!("SQLite: {error}");
        Self(StatusCode::INTERNAL_SERVER_ERROR, "저장소 오류")
    }
}

fn invalid(message: &'static str) -> Error {
    Error(StatusCode::BAD_REQUEST, message)
}

fn missing() -> Error {
    Error(StatusCode::NOT_FOUND, "항목을 찾을 수 없습니다")
}

fn conflict(message: &'static str) -> Error {
    Error(StatusCode::CONFLICT, message)
}

impl App {
    fn db(&self) -> Result<std::sync::MutexGuard<'_, Connection>, Error> {
        self.db
            .lock()
            .map_err(|_| Error(StatusCode::INTERNAL_SERVER_ERROR, "저장소 오류"))
    }
}

// Keep a second server from running startup recovery on live turns. SQLite
// readers use the database file independently of this process lock.
fn open_server_db(dir: &std::path::Path) -> Result<(fs::File, Connection), Box<dyn std::error::Error>> {
    let lock = fs::OpenOptions::new().read(true).write(true).create(true)
        .truncate(false).open(dir.join("server.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Err("Another Doom server is using this data directory".into()),
        Err(std::fs::TryLockError::Error(err)) => return Err(err.into()),
    }
    let db = Connection::open(dir.join("doom.sqlite3"))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
    Ok((lock, db))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::args().nth(1).as_deref() == Some("account-setup") {
        return setup_account();
    }
    if env::args().nth(1).as_deref() == Some("mcp") {
        return mcp::serve().await;
    }
    let port: u16 = env::var("DOOM_PORT")
        .unwrap_or_else(|_| "4317".into())
        .parse()?;
    let remote_origin = env::var("DOOM_REMOTE_ORIGIN").ok();
    if let Some(origin) = &remote_origin {
        let url = reqwest::Url::parse(origin)?;
        if url.scheme() != "https"
            || url.origin().ascii_serialization() != *origin
            || !url.host_str().is_some_and(|host| host.ends_with(".ts.net"))
        {
            return Err("DOOM_REMOTE_ORIGIN must be an exact https://…ts.net origin".into());
        }
    }

    let path = env::var("DOOM_DATA_DIR").unwrap_or_else(|_| ".doom".into());
    create_data_dir(&path)?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let (_server_lock, mut db) = open_server_db(std::path::Path::new(&path))?;
    let migration = db.transaction()?;
    migration.execute_batch(include_str!("schema.sql"))?;
    migration.execute_batch(include_str!("accounts.sql"))?;
    migration.execute_batch(include_str!("notifications.sql"))?;
    migration.execute(
        "UPDATE member_turns SET status='interrupted' WHERE status='running'",
        [],
    )?;
    migration.execute_batch(include_str!("memory.sql"))?;
    store::archive_expired(&migration).map_err(|e| e.1)?;
    migration.execute("INSERT OR IGNORE INTO bots(id,name,role,persona,folder) VALUES(-1,'Doom','Orchestrator','','.')",[])?;
    migration.execute(
        "INSERT OR IGNORE INTO workspaces(id,bot_id,title) VALUES(-1,-1,'Doom')",
        [],
    )?;
    migration.execute("UPDATE turns SET status='interrupted', error='서버가 다시 시작되었습니다', finished_at=CURRENT_TIMESTAMP WHERE status='running'",[])?;
    migration.execute("UPDATE turns SET status='interrupted',error='Cancelled before execution',finished_at=CURRENT_TIMESTAMP WHERE status='queued'",[])?;
    migration.commit()?;
    let app = Arc::new(App {
        db: Mutex::new(db),
        sessions: Mutex::new(Default::default()),
        login_attempts: Mutex::new(Vec::new()),
        local_origin: format!("http://127.0.0.1:{}", listener.local_addr()?.port()),
        remote_origin,
        provider: model::Codex::new(),
        controls: Mutex::new(Default::default()),
    });
    let router = router(app.clone());
    println!("Doom: {}", app.local_origin);
    tokio::spawn(accounts::scheduler(app.clone()));
    tokio::spawn(orchestration::scheduler(app.clone()));
    axum::serve(listener, router).await?;
    Ok(())
}

#[cfg(target_os = "macos")]
use display::view as display_view;
#[cfg(not(target_os = "macos"))]
async fn display_view() -> StatusCode { StatusCode::NOT_FOUND }

fn router(app: Shared) -> Router {
    let api = Router::new()
        .merge(accounts::routes())
        .merge(notifications::routes())
        .route("/display", post(display_view))
        .route("/display/locked", get(mac_control::locked))
        .route("/display/input", post(mac_control::input))
        .route("/display/available", get(|| async { Json(cfg!(target_os = "macos")) }))
        .route("/doom-profile", get(doom_profile).put(update_doom_profile).layer(DefaultBodyLimit::max(180 * 1024)))
        .route("/settings/tone", get(model_settings::tone).put(model_settings::update_tone))
        .route("/settings/model", get(model_settings::settings).put(model_settings::update))
        .route("/ai-tools", get(model_settings::list_tools).post(model_settings::save_tool))
        .route("/ai-tools/{id}", axum::routing::delete(model_settings::delete_tool))
        .route("/models", get(model_settings::catalog))
        .route("/bots", get(bots).post(create_bot))
        .route("/bots/{id}", put(update_bot).delete(delete_bot))
        .route(
            "/bots/{id}/workspaces",
            get(workspaces).post(create_workspace),
        )
        .route("/workspaces/{id}/archive", post(archive_workspace))
        .route("/workspaces/{id}/reopen", post(reopen_workspace))
        .route(
            "/workspaces/{id}/turns",
            get(turns)
                .post(create_turn)
                .layer(DefaultBodyLimit::max(48 * 1024 * 1024)),
        )
        .route("/workspaces/{workspace}/turns/{turn}/stop", post(stop_turn))
        .route("/doom/turns/{parent}/reports", get(bot_reports))
        .route("/running", get(media::running))
        .route("/generated-images/{id}/preview", get(generated_images::preview))
        .route("/generated-images/{id}", get(generated_images::image))
        .route("/vault", get(vault::list))
        .route("/vault/delete", post(vault::remove_many))
        .route("/vault/{source}/{turn}/{id}", axum::routing::delete(vault::remove))
        .route("/attachments/{id}", get(media::download))
        .route("/attachments/{id}/image", get(media::image))
        .route("/usage", get(usage))
        .route("/memory-metrics", get(memory_metrics::report))
        .route(
            "/database",
            get(orchestration::database).post(orchestration::manage),
        )
        .route_layer(middleware::from_fn_with_state(app.clone(), authorize));
    Router::new()
        .route(
            "/doom-face.svg",
            get(|| async { asset("image/svg+xml", include_str!("../web/doom-face.svg")) }),
        )
        .route(
            "/media.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("../web/media.js"),
                )
            }),
        )
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/app.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route(
            "/notifications.js",
            get(|| async { asset("text/javascript; charset=utf-8", include_str!("../web/notifications.js")) }),
        )
        .route(
            "/database.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("../web/database.js"),
                )
            }),
        )
        .route(
            "/app.css",
            get(|| async { asset("text/css; charset=utf-8", include_str!("../web/app.css")) }),
        )
        .route("/screen-share", get(screen_share::upgrade))
        .route("/rfb.js", get(|| async { asset("text/javascript; charset=utf-8", include_str!("../web/novnc/rfb.js")) }))
        .route("/display.js", get(|| async { asset("text/javascript; charset=utf-8", include_str!("../web/display.js")) }))
        .route("/viewer.html", get(|| async { asset("text/html; charset=utf-8", include_str!("../web/viewer.html")) }))
        .route("/api/login", post(web_login))
        .route(
            "/api/logout",
            post(web_logout).route_layer(middleware::from_fn_with_state(app.clone(), authorize)),
        )
        .nest("/api", api)
        .route("/internal/notifications", post(notifications::receive))
        .route("/internal/tool", post(orchestration::tool))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn(security_headers))
        .with_state(app)
}

async fn doom_profile(State(app): State<Shared>) -> Api {
    let photo = app.db()?.query_row("SELECT photo FROM doom_profile WHERE id=1", [], |row| {
        row.get::<_, Vec<u8>>(0)
    }).optional()?.map(|bytes| STANDARD.encode(bytes));
    Ok(Json(json!({"photo": photo})))
}

#[derive(Deserialize)]
struct DoomProfileUpdate {
    photo: String,
}

async fn update_doom_profile(State(app): State<Shared>, Json(input): Json<DoomProfileUpdate>) -> Api {
    let db = app.db()?;
    if input.photo.is_empty() {
        db.execute("DELETE FROM doom_profile WHERE id=1", [])?;
    } else {
        let bytes = STANDARD.decode(&input.photo).map_err(|_| invalid("Invalid profile photo"))?;
        if bytes.len() > 128 * 1024 || !bytes.starts_with(&[0xff, 0xd8, 0xff]) || !bytes.ends_with(&[0xff, 0xd9]) {
            return Err(invalid("Invalid profile photo"));
        }
        db.execute("INSERT INTO doom_profile VALUES(1,?) ON CONFLICT(id) DO UPDATE SET photo=excluded.photo", [bytes])?;
    }
    Ok(Json(json!({"photo": if input.photo.is_empty() { None } else { Some(input.photo) }})))
}

fn asset(content_type: &'static str, body: &'static str) -> impl IntoResponse {
    ([("content-type", content_type)], body)
}

async fn security_headers(request: Request, next: Next) -> Response {
    let viewer = request.uri().path() == "/viewer.html";
    let mut response = next.run(request).await;
    if viewer {
        response.headers_mut().insert("x-dns-prefetch-control", HeaderValue::from_static("off"));
    }
    for (name, value) in [
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("content-security-policy", if viewer {
            "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'self'"
        } else { "frame-src 'self'; default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' blob:; media-src blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'" }),
    ] {
        response.headers_mut().insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn authorize(State(app): State<Shared>, mut request: Request, next: Next) -> Response {
    match request
        .headers()
        .get("origin")
        .and_then(|value| value.to_str().ok())
    {
        Some(origin)
            if origin == app.local_origin || Some(origin) == app.remote_origin.as_deref() => {}
        None if request.method().is_safe() && !request.headers().contains_key("origin") => {}
        _ => return StatusCode::FORBIDDEN.into_response(),
    }
    let token = request
        .headers()
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let account = match token {
        Some(value) => match auth::account(&app, value) {
            Ok(account) => account,
            Err(error) => return error.into_response(),
        },
        None => None,
    };
    let Some(account) = account else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let path = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|p| p.as_str())
        .unwrap_or("");
    if account != 1 && !accounts::member_route(path) {
        return StatusCode::FORBIDDEN.into_response();
    }
    request.extensions_mut().insert(accounts::Identity(account));
    next.run(request).await
}

const PASSWORD_ROUNDS: u32 = 600_000;
fn derive_password(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut hash = [0; 32];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        std::num::NonZeroU32::new(PASSWORD_ROUNDS).unwrap(),
        salt,
        password.as_bytes(),
        &mut hash,
    );
    hash
}

fn artifact_root() -> Result<std::path::PathBuf, Error> {
    let data = env::var("DOOM_DATA_DIR").unwrap_or_else(|_| ".doom".into());
    std::path::absolute(std::path::Path::new(&data).join("artifacts"))
        .map_err(|_| invalid("Cannot resolve artifact directory"))
}

fn dated_artifact_dir(kind: &str) -> Result<std::path::PathBuf, Error> {
    let day: String = Connection::open_in_memory()?.query_row(
        "SELECT date('now','localtime')", [], |row| row.get(0),
    )?;
    let dir = artifact_root()?.join(day).join(kind);
    create_data_dir(&dir).map_err(|_| invalid("Cannot create artifact directory"))?;
    Ok(dir)
}

fn create_data_dir(path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

fn setup_account() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{self, IsTerminal, Write};
    if !io::stdin().is_terminal() {
        return Err("Account setup requires a local terminal".into());
    }
    let path = env::var("DOOM_DATA_DIR").unwrap_or_else(|_| ".doom".into());
    create_data_dir(&path)?;
    let db = Connection::open(std::path::Path::new(&path).join("doom.sqlite3"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS web_account (id INTEGER PRIMARY KEY CHECK(id=1), username TEXT NOT NULL, salt BLOB NOT NULL, password_hash BLOB NOT NULL)")?;
    if db.query_row("SELECT EXISTS(SELECT 1 FROM web_account)", [], |r| {
        r.get::<_, bool>(0)
    })? {
        return Err("Account already exists".into());
    }
    print!("Username: ");
    io::stdout().flush()?;
    let mut username = String::new();
    io::stdin().read_line(&mut username)?;
    let username = username.trim();
    if username.is_empty() || username.len() > 100 {
        return Err("Invalid username".into());
    }
    fn read_password(prompt: &str) -> io::Result<String> {
        print!("{prompt}");
        io::stdout().flush()?;
        let status = std::process::Command::new("stty").arg("-echo").status()?;
        if !status.success() {
            return Err(io::Error::other("Could not disable terminal echo"));
        }
        let mut value = String::new();
        let result = io::stdin().read_line(&mut value);
        let restore = std::process::Command::new("stty").arg("echo").status();
        println!();
        result?;
        if !restore?.success() {
            return Err(io::Error::other("Could not restore terminal echo"));
        }
        Ok(value.trim_end_matches(['\r', '\n']).to_owned())
    }
    let password = read_password("Password (12 or more characters): ")?;
    let confirm = read_password("Confirm password: ")?;
    if password.chars().count() < 12 || password.len() > 1024 || password != confirm {
        return Err(
            "Password must match and contain at least 12 characters (maximum 1024 bytes)".into(),
        );
    }
    let mut salt = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut salt)
        .map_err(|_| "Random generation failed")?;
    let hash = derive_password(&password, &salt);
    db.execute(
        "INSERT INTO web_account VALUES(1,?1,?2,?3)",
        params![username, salt.as_slice(), hash.as_slice()],
    )?;
    println!("Account created.");
    Ok(())
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
    #[serde(default)]
    remember: bool,
}
async fn web_login(
    State(app): State<Shared>,
    headers: axum::http::HeaderMap,
    Json(input): Json<Credentials>,
) -> Api {
    let origin = headers.get("origin").and_then(|v| v.to_str().ok());
    if !origin.is_some_and(|o| o == app.local_origin || Some(o) == app.remote_origin.as_deref()) {
        return Err(Error(StatusCode::FORBIDDEN, "요청 실패"));
    }
    {
        let mut attempts = app.login_attempts.lock().unwrap();
        attempts.retain(|t| t.elapsed() < std::time::Duration::from_secs(60));
        if attempts.len() >= 10 {
            return Err(Error(
                StatusCode::TOO_MANY_REQUESTS,
                "잠시 후 다시 시도하세요",
            ));
        }
        attempts.push(std::time::Instant::now());
    }
    if input.username.len() > 100 || input.password.len() > 1024 {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "아이디 또는 비밀번호를 확인하세요",
        ));
    }
    let account: Option<(i64, Vec<u8>, Vec<u8>)> = app
        .db()?
        .query_row(
            "SELECT id,salt,password_hash FROM web_account WHERE username=?1 UNION ALL SELECT id,salt,password_hash FROM members WHERE username=?1",
            [&input.username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (name, salt, hash) = account.unwrap_or_else(|| (0, vec![0; 16], vec![0; 32]));
    let computed = derive_password(&input.password, &salt);
    if name == 0 || !bool::from(computed.as_slice().ct_eq(hash.as_slice())) {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "아이디 또는 비밀번호를 확인하세요",
        ));
    }
    // Serialize session creation with member deletion, including a login that
    // was verifying its password while deletion committed.
    let db = app.db()?;
    let still_exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM web_account WHERE id=?1 AND username=?2 AND salt=?3 AND password_hash=?4 UNION ALL SELECT 1 FROM members WHERE id=?1 AND username=?2 AND salt=?3 AND password_hash=?4)",
        params![name, input.username, salt, hash], |r| r.get(0),
    )?;
    if !still_exists {
        return Err(Error(StatusCode::UNAUTHORIZED, "아이디 또는 비밀번호를 확인하세요"));
    }
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let mut sessions = app.sessions.lock().unwrap();
    sessions.retain(|_, (expiry, _)| *expiry > std::time::Instant::now());
    db.execute("DELETE FROM persistent_sessions WHERE expires_at<=unixepoch()", [])?;
    let persistent_count: i64 = db.query_row("SELECT count(*) FROM persistent_sessions", [], |row| row.get(0))?;
    if sessions.len() + persistent_count as usize >= 100 {
        return Err(Error(
            StatusCode::TOO_MANY_REQUESTS,
            "잠시 후 다시 시도하세요",
        ));
    }
    if input.remember {
        db.execute("INSERT INTO persistent_sessions(token_hash,account,expires_at) VALUES(?1,?2,unixepoch()+30*24*60*60)", params![auth::hash(&token).as_slice(), name])?;
    } else {
        sessions.insert(token.clone(), (std::time::Instant::now() + std::time::Duration::from_secs(12 * 60 * 60), name));
    }
    Ok(Json(json!({"token":token})))
}
async fn web_logout(State(app): State<Shared>, headers: axum::http::HeaderMap) -> Api {
    if let Some(token) = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        app.db()?.execute("DELETE FROM persistent_sessions WHERE token_hash=?", [auth::hash(token).as_slice()])?;
        app.sessions.lock().unwrap().remove(token);
    }
    Ok(Json(json!({"ok":true})))
}

fn collect(
    db: &Connection,
    sql: &str,
    args: impl Params,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<Value>,
) -> Api {
    let mut statement = db.prepare(sql)?;
    let values = statement
        .query_map(args, read)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(json!(values)))
}

#[derive(Deserialize)]
struct Bot {
    name: String,
    role: String,
    persona: String,
    folder: String,
    writable: Option<bool>,
    model: Option<String>,
    model_socket: Option<String>,
    allow_notifications: Option<bool>,
    ai_tools: Option<Vec<i64>>,
}

impl Bot {
    fn configure_model(&self, db: &Connection, id: i64) -> Result<(), Error> {
        if let Some(ids) = &self.ai_tools {
            model_settings::assign_tools(db, id, ids)?;
        }
        if let Some(model) = &self.model {
            model_settings::save(db, id, model)?;
        }
        if let Some(socket) = &self.model_socket {
            let socket = socket.trim();
            if socket.is_empty() {
                db.execute("DELETE FROM local_bot_endpoints WHERE bot=?", [id])?;
            } else {
                if !std::path::Path::new(socket).is_absolute() {
                    return Err(invalid("모델 서비스 소켓의 절대 경로를 입력하세요"));
                }
                db.execute("INSERT INTO local_bot_endpoints(bot,socket) VALUES(?,?) ON CONFLICT(bot) DO UPDATE SET socket=excluded.socket", params![id, socket])?;
            }
        }
        Ok(())
    }

    fn validate(&mut self) -> Result<(), Error> {
        self.name = self.name.trim().into();
        if self.name.is_empty()
            || self.name.chars().count() > 80
            || self.role.chars().count() > 120
            || self.persona.chars().count() > 6000
        {
            return Err(invalid("이름, 역할, 페르소나 길이를 확인하세요"));
        }
        let path = std::path::Path::new(&self.folder);
        if !path.is_absolute() || !path.is_dir() {
            return Err(invalid("서버 컴퓨터에 있는 작업 폴더의 절대 경로를 입력하세요"));
        }
        Ok(())
    }
}

async fn bots(State(app): State<Shared>) -> Api {
    let db = app.db()?;
    collect(&db, "SELECT id,name,role,persona,folder,coalesce((SELECT writable FROM bot_permissions WHERE bot=bots.id),0),(SELECT socket FROM local_bot_endpoints WHERE bot=bots.id),(SELECT model FROM bot_models WHERE bot=bots.id) FROM bots WHERE id>0 ORDER BY id", [], |row| {
        Ok(json!({"id":row.get::<_,i64>(0)?, "name":row.get::<_,String>(1)?,
                  "role":row.get::<_,String>(2)?, "persona":row.get::<_,String>(3)?,
                  "folder":row.get::<_,String>(4)?,"writable":row.get::<_,bool>(5)?,"local_bot":row.get::<_,Option<String>>(6)?.is_some(),"model":row.get::<_,Option<String>>(7)?,"model_socket":row.get::<_,Option<String>>(6)?}))
    })
}

async fn create_bot(State(app): State<Shared>, Json(bot): Json<Bot>) -> Api {
    let (id, key) = register_bot(&app, bot)?;
    Ok(Json(json!({"id":id,"token":key})))
}

fn register_bot(app: &Shared, mut bot: Bot) -> Result<(i64, Option<String>), Error> {
    bot.validate()?;
    let mut guard = app.db()?;
    let db = guard.transaction()?;
    db.execute(
        "INSERT INTO bots(name,role,persona,folder) VALUES (?1,?2,?3,?4)",
        params![bot.name, bot.role, bot.persona, bot.folder],
    )?;
    let id = db.last_insert_rowid();
    db.execute(
        "INSERT INTO bot_permissions VALUES(?,?)",
        params![id, bot.writable.unwrap_or(false)],
    )?;
    bot.configure_model(&db, id)?;
    let key = if bot.allow_notifications.unwrap_or(false) {
        Some(notifications::issue_sender_key(&db, id, 1)?)
    } else {
        None
    };
    db.commit()?;
    Ok((id, key))
}

async fn update_bot(
    State(app): State<Shared>,
    Path(id): Path<i64>,
    Json(mut bot): Json<Bot>,
) -> Api {
    if id <= 0 {
        return Err(invalid("Reserved workspace"));
    }
    bot.validate()?;
    let mut guard = app.db()?;
    let db = guard.transaction()?;
    if db.execute(
        "UPDATE bots SET name=?1,role=?2,persona=?3,folder=?4 WHERE id=?5",
        params![bot.name, bot.role, bot.persona, bot.folder, id],
    )? == 0
    {
        return Err(missing());
    }
    if let Some(writable) = bot.writable {
        db.execute("INSERT INTO bot_permissions VALUES(?,?) ON CONFLICT(bot) DO UPDATE SET writable=excluded.writable",params![id,writable])?;
    }
    bot.configure_model(&db, id)?;
    db.commit()?;
    Ok(Json(json!({"id":id})))
}

async fn delete_bot(State(app): State<Shared>, Path(id): Path<i64>) -> Api {
    if id <= 0 {
        return Err(invalid("Reserved workspace"));
    }
    let db = app.db()?;
    let running: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM turns JOIN workspaces ON workspaces.id=turns.workspace_id WHERE bot_id=?1 AND status IN ('running','queued'))",
        [id], |row| row.get(0))?;
    if running {
        return Err(conflict("진행 중인 응답이 있습니다"));
    }
    if db.execute("DELETE FROM bots WHERE id=?1", [id])? == 0 {
        return Err(missing());
    }
    Ok(Json(json!({"id":id})))
}

async fn workspaces(State(app): State<Shared>, Path(id): Path<i64>) -> Api {
    let db = app.db()?;
    collect(&db, "SELECT id,title,open,EXISTS(SELECT 1 FROM turns WHERE workspace_id=workspaces.id AND status='running') FROM workspaces WHERE bot_id=?1 ORDER BY id", [id], |row| {
        Ok(json!({"id":row.get::<_,i64>(0)?, "title":row.get::<_,String>(1)?,
                  "open":row.get::<_,bool>(2)?, "running":row.get::<_,bool>(3)?}))
    })
}

#[derive(Deserialize)]
struct WorkspaceInput {
    title: String,
}

fn check_workspace_limit(db: &Connection, bot_id: i64) -> Result<(), Error> {
    let count: i64 = db.query_row(
        "SELECT count(*) FROM workspaces WHERE bot_id=?1 AND open=1",
        [bot_id],
        |row| row.get(0),
    )?;
    if count >= 16 {
        return Err(conflict("Bot당 작업 창을 최대 16개까지 열 수 있습니다"));
    }
    Ok(())
}

async fn create_workspace(
    State(app): State<Shared>,
    Path(id): Path<i64>,
    Json(input): Json<WorkspaceInput>,
) -> Api {
    if id <= 0 {
        return Err(invalid("Reserved workspace"));
    }
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 100 {
        return Err(invalid("작업 이름은 1~100자로 입력하세요"));
    }
    let db = app.db()?;
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM bots WHERE id=?1)",
        [id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(missing());
    }
    if let Some((workspace,open))=db.query_row("SELECT id,open FROM workspaces WHERE bot_id=? AND title=? ORDER BY open DESC,id LIMIT 1",params![id,title],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,bool>(1)?))).optional()? {
        if !open {check_workspace_limit(&db,id)?;db.execute("UPDATE workspaces SET open=1 WHERE id=?",[workspace])?;}
        return Ok(Json(json!({"id":workspace})));
    }
    check_workspace_limit(&db, id)?;
    db.execute(
        "INSERT INTO workspaces(bot_id,title) VALUES (?1,?2)",
        params![id, title],
    )?;
    Ok(Json(json!({"id":db.last_insert_rowid()})))
}

async fn archive_workspace(State(app): State<Shared>, Path(id): Path<i64>) -> Api {
    if id <= 0 {
        return Err(invalid("Reserved workspace"));
    }
    let db = app.db()?;
    if db.execute("UPDATE workspaces SET open=0 WHERE id=?1", [id])? == 0 {
        return Err(missing());
    }
    Ok(Json(json!({"id":id})))
}

async fn reopen_workspace(State(app): State<Shared>, Path(id): Path<i64>) -> Api {
    if id <= 0 {
        return Err(invalid("Reserved workspace"));
    }
    let db = app.db()?;
    let (bot_id, open): (i64, bool) = db
        .query_row(
            "SELECT bot_id,open FROM workspaces WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(missing)?;
    if !open {
        check_workspace_limit(&db, bot_id)?;
        db.execute("UPDATE workspaces SET open=1 WHERE id=?1", [id])?;
    }
    Ok(Json(json!({"id":id})))
}

async fn bot_reports(State(app): State<Shared>, Path(parent): Path<i64>) -> Api {
    let db = app.db()?;
    collect(&db, "SELECT child.id,b.name,child.status,child.output,child.error
        FROM turns main JOIN jobs j ON j.parent=main.id
        JOIN turns child ON child.id=j.turn
        JOIN workspaces w ON w.id=child.workspace_id JOIN bots b ON b.id=w.bot_id
        WHERE main.id=? AND main.workspace_id=-1 AND main.status NOT IN ('running','queued')
        ORDER BY child.id", [parent], |row| {
        Ok(json!({"id": row.get::<_,i64>(0)?, "name": row.get::<_,String>(1)?,
            "status": row.get::<_,String>(2)?, "output": row.get::<_,String>(3)?,
            "error": row.get::<_,Option<String>>(4)?}))
    })
}

async fn turns(State(app): State<Shared>, Path(id): Path<i64>) -> Api {
    let db = app.db()?;
    let Json(mut result) = collect(&db, "SELECT * FROM (SELECT id,prompt,output,status,error,(SELECT json_group_array(json_object('id',a.id,'name',a.name,'mime',a.mime)) FROM attachments a WHERE a.turn=turns.id AND a.id NOT IN (SELECT attachment FROM reply_files)) AS files,(SELECT group_concat(tool,', ') FROM turn_activity WHERE turn=turns.id) AS activity,(SELECT json_group_array(json_object('id',g.id,'mime',g.mime)) FROM generated_images g WHERE g.turn=turns.id OR
        (turns.status NOT IN ('running','queued') AND g.turn IN (SELECT turn FROM jobs WHERE parent=turns.id)
        AND NOT EXISTS (SELECT 1 FROM generated_images own WHERE own.turn=turns.id AND own.digest=g.digest))) AS images,(SELECT json_group_array(html) FROM (SELECT html FROM turn_viewers WHERE turn=turns.id ORDER BY id)),
        (SELECT json_group_array(json_object('id',a.id,'name',a.name,'mime',a.mime,'size',length(a.original)))
         FROM attachments a JOIN reply_files f ON f.attachment=a.id
         WHERE a.turn=turns.id OR (turns.status NOT IN ('running','queued') AND a.turn IN (SELECT turn FROM jobs WHERE parent=turns.id))),
        CASE WHEN workspace_id=-1 AND status NOT IN ('running','queued')
             THEN (SELECT count(*) FROM jobs WHERE parent=turns.id) ELSE 0 END,
        started_at,finished_at
        FROM turns WHERE workspace_id=?1 AND NOT EXISTS(SELECT 1 FROM jobs WHERE turn=turns.id AND scheduled=1 AND (turns.status='running' OR trim(turns.output)='NOTHING')) ORDER BY (status='running') DESC,
        CASE WHEN workspace_id=-1 THEN coalesce(finished_at,started_at) END DESC,id DESC LIMIT 50) ORDER BY id", [id], |row| {
        Ok(json!({"id":row.get::<_,i64>(0)?, "prompt":row.get::<_,String>(1)?,
                  "output":row.get::<_,String>(2)?, "status":row.get::<_,String>(3)?,
                  "started_at":row.get::<_,String>(11)?, "finished_at":row.get::<_,Option<String>>(12)?, "report_count":row.get::<_,i64>(10)?, "reply_files":serde_json::from_str::<Value>(&row.get::<_,String>(9)?).unwrap_or_default(), "viewers":serde_json::from_str::<Value>(&row.get::<_,String>(8)?).unwrap_or_default(), "images":serde_json::from_str::<Value>(&row.get::<_,String>(7)?).unwrap_or_default(), "activity":row.get::<_,Option<String>>(6)?, "attachments":serde_json::from_str::<Value>(&row.get::<_,String>(5)?).unwrap_or_default(), "error":row.get::<_,Option<String>>(4)?}))
    })?;
    let active = if id == -1 { supervision::active(&db)? } else { Vec::new() };
    if !active.is_empty() {
        if let Some(items) = result.as_array_mut() {
            for item in items.iter_mut().filter(|item| item["status"] == "running") {
                let questions: Vec<_> = active.iter()
                    .filter(|job| job["parent"] == item["id"] && job["question"].is_string())
                    .map(|job| json!({"turn":job["turn"],"name":job["name"],"question":job["question"]}))
                    .collect();
                if !questions.is_empty() {
                    item["questions"] = json!(questions);
                }
            }
        }
    }
    drop(db);
    if let Some(items) = result.as_array_mut() {
        for item in items {
            if item["status"] != "running" || item["questions"].is_array() {
                continue;
            }
            if let Some(idle) = item["id"]
                .as_i64()
                .and_then(|turn| {
                    let own = console::idle_for(&app, turn)?;
                    Some(active.iter().filter(|job| job["parent"] == turn)
                        .filter_map(|job| console::idle_for(&app, job["turn"].as_i64()?))
                        .fold(own, std::cmp::min))
                })
            {
                if idle >= console::STALLED_AFTER {
                    item["idle_ms"] = json!(idle.as_millis() as u64);
                    item["stalled"] = json!(true);
                }
            }
        }
    }
    Ok(Json(result))
}

async fn stop_turn(State(app): State<Shared>, Path((workspace, turn)): Path<(i64, i64)>) -> Api {
    orchestration::stop(&app, workspace, turn)?;
    Ok(Json(json!({"id": turn, "status": "stopped"})))
}

#[derive(Deserialize, serde::Serialize)]
struct LocalExchange {
    question: String,
    answer: String,
}

#[derive(Deserialize)]
struct Prompt {
    previous_turn: Option<i64>,
    target_bot: Option<i64>,
    history_bot: Option<i64>,
    local_history: Option<Vec<LocalExchange>>,
    #[serde(default)]
    attachments: Vec<media::Upload>,
    prompt: String,
    language: Option<String>,
    notification_id: Option<i64>,
}

async fn create_turn(
    axum::Extension(accounts::Identity(account)): axum::Extension<accounts::Identity>,
    State(app): State<Shared>,
    Path(id): Path<i64>,
    Json(mut input): Json<Prompt>,
) -> Result<Response, Error> {
    let reply_language = match input.language.as_deref() {
        Some("en") => "English",
        Some("ko") | None => "Korean",
        _ => return Err(invalid("Unsupported language")),
    };
    let prompt = input.prompt.trim();
    if input.notification_id.is_some() && (id != -1 || prompt.is_empty()) {
        return Err(invalid("Send a question in Doom chat with the notification"));
    }
    if (prompt.is_empty() && input.attachments.is_empty()) || prompt.chars().count() > 12000 {
        return Err(invalid("메시지는 1~12,000자로 입력하세요"));
    }
    if id == -1 && account == 1 && prompt.starts_with("/reply ") {
        if !input.attachments.is_empty() || input.notification_id.is_some() {
            return Err(invalid("Task replies require text only"));
        }
        if let Some(turn) = supervision::answer(&mut *app.db()?, prompt, reply_language)? {
            return Ok(Json(json!({"id":turn})).into_response());
        }
        return Err(invalid("Enter a task number and answer"));
    }
    if id == -1 && account == 1 && input.notification_id.is_none() {
        let destination = local_bot::destination(&*app.db()?, &mut input)?;
        if let Some((bot, settings)) = destination {
            if input.history_bot != Some(bot) {
                input.local_history = None;
            }
            return local_bot::forward(bot, settings, input, reply_language).await;
        }
    }
    if input.target_bot.is_some() {
        return Err(invalid("로컬 봇을 이 요청에 사용할 수 없습니다"));
    }
    let configured = app.db()?.query_row("SELECT model FROM bot_models JOIN workspaces ON bot=bot_id WHERE workspaces.id=?", [id], |row| row.get::<_,String>(0)).optional()?;
    if !model_settings::external(configured.as_deref()) {
        app.provider.check_login()
        .await
        .map_err(|message| Error(StatusCode::SERVICE_UNAVAILABLE, message))?;
    }
    if id != -1 && !input.attachments.is_empty() {
        return Err(invalid("Attach files in Doom chat"));
    }
    let mut message =
        tokio::task::spawn_blocking(move || media::Message::prepare("", input.attachments))
            .await
            .map_err(|_| invalid("첨부 파일을 처리하지 못했습니다"))??;
    message.text = input.prompt.trim();
    message.notification = input.notification_id;
    let metadata_only = message.metadata_only();
    let turn_id = orchestration::launch_web(&app, id, message, reply_language, account)?;
    Ok(Json(json!({"id":turn_id,"metadata_only":metadata_only})).into_response())
}

async fn usage(State(app): State<Shared>) -> Api {
    let db = app.db()?;
    collect(&db, "SELECT substr(started_at,1,10),model,count(*),count(input_tokens),sum(input_tokens),sum(output_tokens),sum(cached_tokens) FROM model_requests GROUP BY 1,2 ORDER BY 1 DESC,2 LIMIT 90", [], |row| {
        Ok(json!({"date":row.get::<_,String>(0)?, "model":row.get::<_,String>(1)?,
                  "requests":row.get::<_,i64>(2)?, "measured":row.get::<_,i64>(3)?,
                  "input":row.get::<_,Option<i64>>(4)?, "output":row.get::<_,Option<i64>>(5)?,
                  "cached":row.get::<_,Option<i64>>(6)?}))
    })
}

#[cfg(all(test, unix))]
mod stages_test;

#[cfg(test)]
mod auth_tests {
    use super::*;
    #[tokio::test]
    async fn login_origin_password_and_logout() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(include_str!("accounts.sql")).unwrap();
        let salt = [42u8; 16];
        let hash = derive_password("long password 123", &salt);
        db.execute(
            "INSERT INTO web_account VALUES(1,?1,?2,?3)",
            params!["owner", salt.as_slice(), hash.as_slice()],
        )
        .unwrap();
        let app = Arc::new(App {
            db: Mutex::new(db),
            sessions: Mutex::new(Default::default()),
            login_attempts: Mutex::new(Vec::new()),
            local_origin: "http://127.0.0.1:4317".into(),
            remote_origin: None,
            provider: model::Codex::new(),
            controls: Mutex::new(Default::default()),
        });
        let credentials = || {
            Json(Credentials {
                username: "owner".into(),
                password: "long password 123".into(),
                remember: false,
            })
        };
        assert_eq!(
            web_login(State(app.clone()), Default::default(), credentials())
                .await
                .unwrap_err()
                .0,
            StatusCode::FORBIDDEN
        );
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("origin", HeaderValue::from_static("http://127.0.0.1:4317"));
        let bad = Json(Credentials {
            username: "owner".into(),
            password: "wrong".into(),
            remember: false,
        });
        assert_eq!(
            web_login(State(app.clone()), headers.clone(), bad)
                .await
                .unwrap_err()
                .0,
            StatusCode::UNAUTHORIZED
        );
        let Json(result) = web_login(State(app.clone()), headers, credentials())
            .await
            .unwrap();
        let token = result["token"].as_str().unwrap();
        assert!(app.sessions.lock().unwrap().contains_key(token));
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            "authorization",
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        let _ = web_logout(State(app.clone()), headers).await.unwrap();
        assert!(!app.sessions.lock().unwrap().contains_key(token));
    }
}

#[cfg(test)]
mod accounts_test;

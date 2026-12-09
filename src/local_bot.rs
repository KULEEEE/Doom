use super::*;

pub fn registered(db: &Connection, bot: i64) -> Result<bool, Error> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM local_bot_endpoints WHERE bot=?)",
        [bot],
        |r| r.get(0),
    )?)
}

type Settings = (String, String, String);

pub fn destination(db: &Connection, input: &Prompt) -> Result<Option<(i64, Settings)>, Error> {
    let files = input
        .attachments
        .iter()
        .map(|f| f.name.to_lowercase())
        .collect::<Vec<_>>();
    let mut query = db.prepare("SELECT b.id,b.name,e.socket,b.role,b.persona FROM local_bot_endpoints e JOIN bots b ON b.id=e.bot ORDER BY b.id")?;
    let mut rows = query.query([])?;
    let mut selected = None;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let name: String = row.get(1)?;
        let mention = format!("@{name}");
        let addressed = input
            .prompt
            .trim_start()
            .strip_prefix(&mention)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(char::is_whitespace));
        let matches = if let Some(target) = input.target_bot {
            target == id
        } else if input.prompt.trim_start().starts_with('@') {
            addressed
        } else if !files.is_empty() {
            let mut terms =
                db.prepare("SELECT term FROM local_bot_attachment_terms WHERE bot=?")?;
            let terms = terms.query_map([id], |r| r.get::<_, String>(0))?;
            let prompt = input.prompt.to_lowercase();
            let mut found = false;
            for term in terms {
                let term = term?.to_lowercase();
                found |= prompt.contains(&term) || files.iter().any(|file| file.contains(&term));
            }
            found
        } else {
            false
        };
        if matches {
            if selected.is_some() {
                return Err(invalid("담당 봇을 선택해 주세요"));
            }
            selected = Some((id, (row.get(2)?, row.get(3)?, row.get(4)?)));
        }
    }
    if selected.is_none() && input.target_bot.is_some() {
        return Err(missing());
    }
    Ok(selected)
}

#[cfg(not(unix))]
pub async fn forward(
    _bot: i64,
    _settings: Settings,
    _input: Prompt,
    _language: &str,
) -> Result<Response, Error> {
    Err(Error(
        StatusCode::NOT_IMPLEMENTED,
        "이 플랫폼에서는 Unix 소켓 모델 서비스를 지원하지 않습니다",
    ))
}

#[cfg(unix)]
pub async fn forward(
    bot: i64,
    (socket, role, persona): Settings,
    input: Prompt,
    language: &str,
) -> Result<Response, Error> {
    let unavailable = || {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "로컬 봇에 연결하지 못했습니다",
        )
    };
    let response = reqwest::Client::builder()
        .unix_socket(std::path::PathBuf::from(socket))
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(480))
        .build()
        .map_err(|_| unavailable())?
        .post("http://localhost/turns")
        .json(&json!({"role":role,"persona":persona,"language":language,
            "prompt":input.prompt,"attachments":input.attachments,"history":input.local_history}))
        .send()
        .await
        .map_err(|_| unavailable())?;
    let status = response.status();
    let body: Value = response.json().await.map_err(|_| unavailable())?;
    let field = if status.is_success() {
        "answer"
    } else {
        "error"
    };
    let message = body[field].as_str().ok_or_else(unavailable)?;
    Ok((status, Json(json!({(field):message,"bot":bot}))).into_response())
}

use super::*;

pub fn registered(db: &Connection, bot: i64) -> Result<bool, Error> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM local_bot_endpoints WHERE bot=?)",
        [bot],
        |r| r.get(0),
    )?)
}

type Settings = (String, String, String, Vec<Value>);

// Only direct requests, never a bare mention or a quoted instruction.
fn direct_request(prompt: &str, name: &str) -> Option<bool> {
    let text = prompt.trim().trim_end_matches(['.', '!', '?']).trim_end();
    let base = name.strip_suffix("봇").unwrap_or(name);
    if base.is_empty() {
        return None;
    }
    for (start, _) in text.match_indices(base) {
        if start > 0 && !text[..start].ends_with(char::is_whitespace) {
            continue;
        }
        let rest = text[start + base.len()..].trim_start();
        let rest = rest.strip_prefix("봇").unwrap_or(rest).trim_start();
        let Some(action) = rest
            .strip_prefix("한테")
            .or_else(|| rest.strip_prefix("에게"))
        else {
            continue;
        };
        let action = action.split_whitespace().collect::<String>();
        if ["말고", "말아", "하지마", "대신", "한테", "에게"]
            .iter()
            .any(|word| action.contains(word))
        {
            continue;
        }
        if start == 0
            && matches!(
                action.as_str(),
                "물어보란거였음" | "물어보라는거였어" | "물어보라고" | "다시물어봐" | "전달하라고"
            )
        {
            return Some(true);
        }
        if [
            "물어봐",
            "물어봐줘",
            "물어봐줘요",
            "물어봐주세요",
            "물어보세요",
            "물어보자",
            "질문해줘",
            "전달해줘",
            "보내줘",
            "맡겨줘",
            "시켜줘",
        ]
        .iter()
        .any(|verb| action.ends_with(verb))
        {
            return Some(false);
        }
    }
    None
}

pub fn destination(db: &Connection, input: &mut Prompt) -> Result<Option<(i64, Settings)>, Error> {
    let files = input
        .attachments
        .iter()
        .map(|f| f.name.to_lowercase())
        .collect::<Vec<_>>();
    let mut query = db.prepare("SELECT b.id,b.name,e.socket,b.role,b.persona FROM local_bot_endpoints e JOIN bots b ON b.id=e.bot ORDER BY b.id")?;
    let mut rows = query.query([])?;
    let mut selected = None;
    let mut repeat = false;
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
        } else if let Some(previous) = direct_request(&input.prompt, &name) {
            repeat = previous;
            true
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
            selected = Some((id, (row.get(2)?, row.get(3)?, row.get(4)?, model_settings::tools(db, id)?)));
        }
    }
    if selected.is_none() && input.target_bot.is_some() {
        return Err(missing());
    }
    if repeat {
        // Bind the correction to the question visible in this browser.
        let explain =
            || invalid("전달할 질문을 함께 입력해 주세요 / Include the question to forward");
        let previous = input.previous_turn.ok_or_else(explain)?;
        input.prompt = db
            .query_row(
                "SELECT prompt FROM turns WHERE workspace_id=-1 AND id=? AND length(trim(prompt))>0
             AND id=(SELECT max(id) FROM turns WHERE workspace_id=-1)
             AND NOT EXISTS(SELECT 1 FROM attachments WHERE turn=turns.id)",
                [previous],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(explain)?;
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
    (socket, role, persona, tools): Settings,
    input: Prompt,
    language: &str,
) -> Result<Response, Error> {
    let unavailable = || {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "로컬 봇에 연결하지 못했습니다",
        )
    };
    let mut payload = json!({"role":role,"persona":persona,"language":language,
        "prompt":input.prompt,"attachments":input.attachments,"history":input.local_history});
    if !tools.is_empty() {
        payload["ai_tools"] = json!(tools);
    }
    let response = reqwest::Client::builder()
        .unix_socket(std::path::PathBuf::from(socket))
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(480))
        .build()
        .map_err(|_| unavailable())?
        .post("http://localhost/turns")
        .json(&payload)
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_requires_a_request() {
        for prompt in [
            "의사봇은 있어?",
            "의사한테 물어보지 마",
            "의사한테 말고 다른 봇에게 물어봐",
            "수의사한테 물어봐",
        ] {
            assert_eq!(direct_request(prompt, "의사"), None);
        }
        assert_eq!(
            direct_request("테스트 봇에게 물어봐 주세요", "테스트봇"),
            Some(false)
        );
    }
}

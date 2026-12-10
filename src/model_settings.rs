use super::*;

// Provider URLs and credentials are deployment settings. Editors only choose a model.
const PROVIDERS: &[(&str, &str)] = &[
    ("claude", "Claude"),
    ("gemini", "Gemini"),
    ("local", "로컬 LLM"),
];

pub fn custom_catalog() -> Vec<Value> {
    let mut options = Vec::new();
    for &(provider, label) in PROVIDERS {
        let prefix = format!("DOOM_{}", provider.to_uppercase());
        if env::var(format!("{prefix}_BASE_URL"))
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            continue;
        }
        let models = env::var(format!("{prefix}_MODELS")).unwrap_or_default();
        for model in models.split(',').map(str::trim).filter(|id| !id.is_empty()) {
            options.push(json!({"value":format!("@{provider}/{model}"), "label":format!("{label} · {model}")}));
        }
    }
    options
}

pub fn external(selection: Option<&str>) -> bool {
    selection.is_some_and(|id| id.starts_with('@'))
}

pub fn configure(
    command: &mut tokio::process::Command,
    selection: Option<&str>,
) -> Result<(String, Option<String>), String> {
    let Some(selection) = selection.filter(|id| external(Some(id))) else {
        command.args(["-c", "model_provider=\"openai\""]);
        return Ok(("openai".into(), selection.map(str::to_owned)));
    };
    let (provider, model) = selection[1..]
        .split_once('/')
        .ok_or("모델 설정을 확인하세요")?;
    if !custom_catalog()
        .iter()
        .any(|entry| entry["value"] == selection)
    {
        return Err("선택한 제공자와 모델의 서버 설정을 확인하세요".into());
    }
    let prefix = format!("DOOM_{}", provider.to_uppercase());
    let url = env::var(format!("{prefix}_BASE_URL")).map_err(|_| "모델 서비스 주소가 없습니다")?;
    let provider_id = format!("doom_{provider}");
    let config = format!("model_providers.{provider_id}");
    command
        .arg("-c")
        .arg(format!("model_provider={}", json!(provider_id)))
        .arg("-c")
        .arg(format!("{config}.name={}", json!(provider)))
        .arg("-c")
        .arg(format!("{config}.base_url={}", json!(url)))
        .arg("-c")
        .arg(format!("{config}.wire_api=\"responses\""));
    let key = format!("{prefix}_API_KEY");
    if let Ok(value) = env::var(&key) {
        command
            .env("DOOM_PROVIDER_KEY", value)
            .arg("-c")
            .arg(format!("{config}.env_key=\"DOOM_PROVIDER_KEY\""));
        command.args([
            "-c",
            r#"shell_environment_policy.exclude=["DOOM_PROVIDER_KEY"]"#,
        ]);
    }
    Ok((provider_id, Some(model.into())))
}

pub fn selected(db: &Connection, bot: i64) -> Result<Option<String>, Error> {
    Ok(db
        .query_row("SELECT model FROM bot_models WHERE bot=?", [bot], |row| {
            row.get(0)
        })
        .optional()?)
}

pub fn save(db: &Connection, bot: i64, model: &str) -> Result<(), Error> {
    let model = model.trim();
    if model.len() > 200 || model.chars().any(char::is_control) {
        return Err(invalid("모델 ID를 확인하세요"));
    }
    if external(Some(model))
        && !custom_catalog()
            .iter()
            .any(|option| option["value"] == model)
        && selected(db, bot)?.as_deref() != Some(model)
    {
        return Err(invalid("서버에 등록되지 않은 모델입니다"));
    }
    if model.is_empty() {
        db.execute("DELETE FROM bot_models WHERE bot=?", [bot])?;
    } else {
        db.execute("INSERT INTO bot_models VALUES(?,?) ON CONFLICT(bot) DO UPDATE SET model=excluded.model", params![bot, model])?;
    }
    Ok(())
}

pub async fn settings(State(app): State<Shared>) -> Api {
    Ok(Json(json!({"model":selected(&*app.db()?,-1)?})))
}

#[derive(Deserialize)]
pub struct Selection {
    model: String,
}

pub async fn update(State(app): State<Shared>, Json(body): Json<Selection>) -> Api {
    save(&*app.db()?, -1, &body.model)?;
    Ok(Json(json!({"ok":true})))
}

pub async fn catalog(State(app): State<Shared>) -> Api {
    let mut options = custom_catalog();
    let catalog = app.provider.list_models().await;
    if let Ok(models) = &catalog {
        options.extend(models.iter().filter_map(|entry| {
            let id = entry["model"].as_str()?;
            Some(json!({"value":id,"label":format!("Codex · {id}")}))
        }));
    }
    Ok(Json(
        json!({"options":options,"codex_available":catalog.is_ok()}),
    ))
}

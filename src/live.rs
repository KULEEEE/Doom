use crate::{orchestration::Invocation, Shared};
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, Command},
};

async fn send(stdin: &mut ChildStdin, msg: Value) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    stdin
        .write_all(&bytes)
        .await
        .map_err(|_| "Codex RPC input closed".into())
}

async fn reply(
    lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    id: u64,
) -> Result<Value, String> {
    while let Some(line) = lines
        .next_line()
        .await
        .map_err(|_| "Codex RPC read failed")?
    {
        let msg: Value = serde_json::from_str(&line).map_err(|_| "Invalid Codex RPC response")?;
        if msg["id"].as_u64() == Some(id) {
            return msg
                .get("result")
                .cloned()
                .ok_or_else(|| "Codex rejected catalog request".into());
        }
    }
    Err("Codex closed the catalog connection".into())
}

pub async fn list_models(mut command: Command) -> Result<Vec<Value>, String> {
    let mut child = command
        .args(["app-server", "--stdio", "-c", "model_provider=\"openai\""])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Cannot start Codex app-server")?;
    let mut stdin = child.stdin.take().ok_or("Missing RPC input")?;
    let mut lines = BufReader::new(child.stdout.take().ok_or("Missing RPC output")?).lines();
    send(&mut stdin, json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"doom","version":env!("CARGO_PKG_VERSION")},"capabilities":{}}})).await?;
    reply(&mut lines, 1).await?;
    send(&mut stdin, json!({"method":"initialized"})).await?;
    let mut models = Vec::new();
    let mut cursors = std::collections::HashSet::new();
    let mut cursor = None;
    for id in 2..=101 {
        send(&mut stdin, json!({"id":id,"method":"model/list","params":{"modelProvider":"openai","includeHidden":false,"cursor":cursor}})).await?;
        let page = reply(&mut lines, id).await?;
        let data = page["data"].as_array().ok_or("Missing Codex model list")?;
        models.extend(
            data.iter()
                .filter(|entry| {
                    entry["hidden"] != true
                        && entry["model"].as_str().is_some_and(|id| !id.is_empty())
                })
                .cloned(),
        );
        let Some(next) = page["nextCursor"].as_str() else {
            return Ok(models);
        };
        if !cursors.insert(next.to_owned()) {
            return Err("Repeated Codex model list cursor".into());
        }
        cursor = Some(next.to_owned());
    }
    Err("Too many Codex model list pages".into())
}

pub async fn chat(
    mut command: Command,
    app: &Shared,
    task: &Invocation,
    model: Option<&str>,
    mut append: impl FnMut(&str) -> Result<(), String>,
) -> Result<Value, String> {
    let (provider, model) = crate::model_settings::configure(&mut command, model)?;
    let routing_only = task.workspace == -1 && task.capability.is_none();
    if task.capability.is_none() {
        command.args([
            "app-server",
            "--stdio",
            "-c",
            if routing_only {
                "features.shell_tool=false"
            } else {
                "features.shell_tool=true"
            },
            "-c",
            if routing_only {
                "features.unified_exec=false"
            } else {
                "features.unified_exec=true"
            },
            "-c",
            "features.multi_agent=false",
            "-c",
            "mcp_servers={}",
        ]);
    } else {
        let executable = std::env::current_exe().map_err(|_| "Doom executable unavailable")?;
        let token = task.capability.as_ref().ok_or("Missing tool capability")?;
        command.args(["app-server","--stdio","-c",if task.owner_mac || task.workspace > 0 { "features.shell_tool=true" } else { "features.shell_tool=false" },"-c"])
        .arg(format!("mcp_servers={{doom={{command={},required=true,default_tools_approval_mode=\"approve\",args=[\"mcp\"],env_vars=[\"DOOM_TOOL_ORIGIN\",\"DOOM_TOOL_TOKEN\",\"DOOM_MAC_TOOLS\",\"DOOM_NOTIFY_ONLY\",\"DOOM_REGISTER_BOT\"]}}}}",json!(executable)))
        .env("DOOM_TOOL_ORIGIN",&app.local_origin).env("DOOM_TOOL_TOKEN",token);
        command.env("DOOM_REGISTER_BOT", if task.owner_mac { "1" } else { "0" });
        command.env("DOOM_NOTIFY_ONLY", if task.workspace > 0 { "1" } else { "0" });
        if task.owner_mac || task.workspace > 0 {
            command.args(["-c", "features.multi_agent=false",
                      "-c", r#"shell_environment_policy.exclude=["DOOM_TOOL_TOKEN","DOOM_TOOL_ORIGIN","DOOM_MAC_TOOLS","DOOM_PROVIDER_KEY"]"#]);
        }
        command.env("DOOM_MAC_TOOLS", if cfg!(target_os = "macos") && task.owner_mac { "1" } else { "0" });
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Cannot start Codex app-server")?;
    let _console = crate::console::attach(app, task.id, &mut child);
    let mut stdin = child.stdin.take().ok_or("Missing RPC input")?;
    let mut lines = BufReader::new(child.stdout.take().ok_or("Missing RPC output")?).lines();
    send(&mut stdin,json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"doom","version":env!("CARGO_PKG_VERSION")},"capabilities":{}}})).await?;
    let mut usage = Value::Null;
    let show_images = !routing_only && task.workspace == -1 && !task.scheduled;
    let mut image_dir = None;
    let mut expected_image = false;
    let mut inline_image = false;
    let mut last_item = String::new();
    let mut final_message = String::new();
    while let Some(line) = lines
        .next_line()
        .await
        .map_err(|_| "Codex RPC read failed")?
    {
        let msg: Value = serde_json::from_str(&line).map_err(|_| "Invalid Codex RPC response")?;
        // Startup replies can contain configuration and echoed attachments. Only show
        // operational notifications and public message output in the monitor.
        if let Some(method) = msg["method"].as_str().filter(|_| !routing_only) {
            let item = &msg["params"]["item"];
            match method {
                "item/agentMessage/delta" | "item/commandExecution/outputDelta" => {
                    if let Some(delta) = msg["params"]["delta"].as_str() {
                        crate::console::write(app, task.id, delta);
                        if method == "item/commandExecution/outputDelta" {
                            crate::console::progress(app, task.id);
                        }
                    }
                }
                "item/started" | "item/completed" if item["type"] != "reasoning" => {
                    let label = item["command"]
                        .as_str()
                        .or_else(|| item["tool"].as_str())
                        .unwrap_or("");
                    crate::console::write(
                        app,
                        task.id,
                        &format!(
                            "\n[{method}] {} {label}\n",
                            item["type"].as_str().unwrap_or("item")
                        ),
                    );
                }
                "turn/started" | "turn/completed" => {
                    crate::console::write(app, task.id, &format!("\n[{method}]\n"));
                }
                _ => {}
            }
        }
        if let Some(err) = msg.get("error") {
            return Err(err["message"]
                .as_str()
                .unwrap_or("Codex RPC error")
                .chars()
                .take(1000)
                .collect());
        }
        let p = &msg["params"];
        match (msg["method"].as_str(), msg["id"].as_i64()) {
            (None, Some(1)) => {
                send(&mut stdin, json!({"method":"initialized"})).await?;
                let cwd =
                    std::fs::canonicalize(&task.folder).map_err(|_| "Missing Doom directory")?;
                let sandbox = task.sandbox();
                send(&mut stdin,json!({"id":2,"method":"thread/start","params":{"cwd":cwd,"developerInstructions":task.instructions,"ephemeral":true,"sandbox":sandbox,"approvalPolicy":"never","modelProvider":provider,"model":model}})).await?;
            }
            (None, Some(2)) => {
                let thread = msg["result"]["thread"]["id"]
                    .as_str()
                    .ok_or("Missing Codex thread ID")?;
                if show_images { image_dir = crate::generated_images::directory(thread); }
                let mut inputs =
                    vec![json!({"type":"text","text":json!(task.context).to_string()})];
                inputs.extend_from_slice(&task.visual_input);
                send(&mut stdin,json!({"id":3,"method":"turn/start","params":{"threadId":thread,"input":inputs}})).await?;
                if let Some(db) = (!routing_only).then(|| app.db().ok()).flatten() {
                    if let Err(error) =
                        crate::store::record_recall(&db, Some(task.id), &task.context)
                    {
                        eprintln!("Cannot record memory recall: {}", error.1);
                    }
                }
            }
            (Some(kind @ ("item/started" | "item/completed")), _) => {
                let item = &p["item"];
                if show_images && kind == "item/completed" && item["type"] == "imageGeneration"
                    && item["failure"].is_null() && item["status"] != "failed" {
                    expected_image = true;
                    if let Some(data) = item["result"].as_str().filter(|s| !s.is_empty()) {
                        crate::generated_images::inline(app, task.id, data)?;
                        inline_image = true;
                    }
                }
                crate::model::tool_activity(app, task.id, &p["item"], kind == "item/started")?;
            }
            (Some("item/agentMessage/delta"), _) => {
                if let Some(text) = p["delta"].as_str() {
                    if let Some(item) = p["itemId"].as_str() {
                        if !last_item.is_empty() && item != last_item {
                            if routing_only {
                                final_message.clear();
                            } else {
                                append("\n\n")?;
                            }
                        }
                        last_item = item.into();
                    }
                    if routing_only {
                        if final_message.len() + text.len() > 256 * 1024 {
                            return Err("Doom response too long".into());
                        }
                        final_message.push_str(text);
                    } else {
                        append(text)?;
                    }
                }
            }
            (Some("thread/tokenUsage/updated"), _) => {
                let u = &p["tokenUsage"]["total"];
                usage = json!({"input_tokens":u["inputTokens"],"output_tokens":u["outputTokens"],"cached_input_tokens":u["cachedInputTokens"]});
            }
            (Some("turn/completed"), _) => {
                if p["turn"]["status"] == "completed" {
                    let files = match image_dir.as_deref() {
                        Some(dir) => crate::generated_images::import(app, task.id, dir)?,
                        None => 0,
                    };
                    if expected_image && !inline_image && files == 0 {
                        return Err("Generated image could not be retrieved".into());
                    }
                    if routing_only {
                        append(&final_message)?;
                    }
                    return Ok(usage);
                }
                return Err(p["turn"]["error"]["message"]
                    .as_str()
                    .unwrap_or("Codex turn interrupted")
                    .chars()
                    .take(1000)
                    .collect());
            }
            (Some(_), _) if msg.get("id").is_some() => {
                send(&mut stdin,json!({"id":msg["id"],"error":{"code":-32601,"message":"Interactive approval unavailable"}})).await?;
            }
            _ => {}
        }
    }
    Err("Codex exited before completing the turn".into())
}

use crate::{orchestration::Invocation, Shared};
use rusqlite::params;
use serde_json::{json, Value};
use std::{
    env,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
};

pub struct Codex {
    pub(crate) binary: String,
    pub(crate) model: Option<String>,
}

impl Codex {
    pub fn new() -> Self {
        Self {
            binary: env::var("DOOM_CODEX_BIN").unwrap_or_else(|_| "codex".into()),
            model: env::var("DOOM_MODEL").ok().filter(|name| !name.is_empty()),
        }
    }

    pub fn name(&self) -> &str {
        self.model.as_deref().unwrap_or("Codex 기본 모델")
    }

    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.binary);
        command
            .kill_on_drop(true)
            .env_remove("DOOM_MAC_TOOLS")
            .env_remove("DOOM_TOOL_TOKEN")
            .env_remove("DOOM_TOOL_ORIGIN")
            .env_remove("DOOM_NOTIFY_ONLY")
            .env_remove("DOOM_CLAUDE_API_KEY")
            .env_remove("DOOM_GEMINI_API_KEY")
            .env_remove("DOOM_LOCAL_API_KEY")
            .env_remove("DOOM_PROVIDER_KEY")
            .env_remove("OPENAI_API_KEY")
            .env_remove("CODEX_API_KEY")
            .args(["-c", "forced_login_method=\"chatgpt\""]);
        command
    }

    pub async fn list_models(&self) -> Result<Vec<Value>, crate::Error> {
        tokio::time::timeout(
            Duration::from_secs(12),
            crate::live::list_models(self.command()),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or(crate::Error(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "Codex model catalog unavailable",
        ))
    }

    pub async fn check_login(&self) -> Result<(), &'static str> {
        let output = tokio::time::timeout(
            Duration::from_secs(10),
            self.command().args(["login", "status"]).output(),
        )
        .await
        .map_err(|_| "Codex 로그인 상태 확인 시간이 초과되었습니다")?
        .map_err(|_| "Mac에서 Codex CLI 설치 및 경로를 확인하세요")?;
        let logged_in = [&output.stdout, &output.stderr].iter().any(|bytes| {
            String::from_utf8_lossy(bytes)
                .lines()
                .any(|line| line.trim() == "Logged in using ChatGPT")
        });
        if output.status.success() && logged_in {
            Ok(())
        } else {
            Err("Mac에서 codex login으로 ChatGPT에 로그인하세요")
        }
    }

    pub(crate) async fn generate(
        &self,
        app: &Shared,
        task: &Invocation,
        mut append: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<Value, String> {
        let selection = task.model.as_deref().or(self.model.as_deref());
        if !task.scheduled && ((task.workspace == -1 && task.capability.is_some()) || !task.visual_input.is_empty()) {
            return crate::live::chat(self.command(), app, task, selection, append).await;
        }
        let mut command = self.command();
        command
            .args([
                "exec",
                "--json",
                "--skip-git-repo-check",
                "--ignore-user-config",
                "--sandbox",
                task.sandbox(),
                "--cd",
            ])
            .arg(&task.folder);
        let (_, model) = crate::model_settings::configure(&mut command, selection)?;
        if let Some(model) = model {
            command.arg("--model").arg(model);
        }
        if task.workspace > 0 {
            if let Some(token) = &task.capability {
                let exe = env::current_exe().map_err(|_| "Doom executable unavailable")?;
                command.arg("-c").arg(format!(
                    "mcp_servers={{doom={{command={},args=[\"mcp\"],required=true,default_tools_approval_mode=\"approve\",enabled_tools=[\"publish_notification\",\"attach_file\",\"task_checkpoint\"],env_vars=[\"DOOM_TOOL_ORIGIN\",\"DOOM_TOOL_TOKEN\",\"DOOM_NOTIFY_ONLY\"]}}}}", json!(exe)
                )).args(["-c", r#"shell_environment_policy.exclude=["DOOM_TOOL_ORIGIN","DOOM_TOOL_TOKEN","DOOM_NOTIFY_ONLY","DOOM_PROVIDER_KEY"]"#])
                    .env("DOOM_NOTIFY_ONLY","1").env("DOOM_TOOL_ORIGIN",&app.local_origin).env("DOOM_TOOL_TOKEN",token);
            }
        }
        if task.scheduled {
            let exe = env::current_exe().map_err(|_| "Doom executable unavailable")?;
            command.args(["--ephemeral","-c","features.shell_tool=false","-c"])
                .arg(format!("mcp_servers={{doom={{command={},args=[\"mcp\"],required=true,default_tools_approval_mode=\"approve\",enabled_tools=[\"list_agents\",\"memory_search\",\"memory_get\",\"source\",\"read_output\"],env_vars=[\"DOOM_TOOL_ORIGIN\",\"DOOM_TOOL_TOKEN\"]}}}}",json!(exe)))
                .env("DOOM_TOOL_TOKEN",task.capability.as_deref().ok_or("Missing schedule capability")?)
                .env("DOOM_TOOL_ORIGIN",&app.local_origin);
        }
        if let Some(thread) = &task.thread {
            command.arg("resume").arg(thread);
        }
        let mut child = command
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| "Codex 실행에 실패했습니다")?;
        let _console = crate::console::attach(app, task.id, &mut child);
        let prompt = json!({"bot_instructions":task.instructions,"conversation":task.context});
        let mut stdin = child.stdin.take().ok_or("Codex 입력 연결 오류")?;
        stdin
            .write_all(prompt.to_string().as_bytes())
            .await
            .map_err(|_| "Codex 입력 전송 실패")?;
        drop(stdin);
        if task.workspace != 0 {
            if let Err(error) = crate::store::record_recall(
                &*app.db().map_err(|_| "Database unavailable")?,
                Some(task.id),
                &task.context,
            ) {
                eprintln!("Cannot record source usage: {}", error.1);
            }
        }
        let stdout = child.stdout.take().ok_or("Codex 출력 연결 오류")?;
        let mut lines = BufReader::new(stdout).lines();
        let mut usage = None;
        let mut has_message = false;
        while let Some(line) = lines
            .next_line()
            .await
            .map_err(|_| "Codex 출력 읽기 실패")?
        {
            if line.trim().is_empty() {
                continue;
            }
            let event: Value = serde_json::from_str(&line).map_err(|_| "Codex JSONL 형식 오류")?;
            if event["item"]["type"] != "reasoning" {
                crate::console::write(app, task.id, &format!("{line}\n"));
            }
            if let Some(kind @ ("item.started" | "item.completed")) = event["type"].as_str() {
                tool_activity(app, task.id, &event["item"], kind == "item.started")?;
            }
            match event["type"].as_str() {
                Some("thread.started") if task.workspace > 0 => {
                    if let Some(thread) = event["thread_id"].as_str() {
                        uuid::Uuid::parse_str(thread).map_err(|_| "Invalid Codex thread ID")?;
                        app.db()
                            .map_err(|_| "Database unavailable")?
                            .execute(
                                "UPDATE sessions SET cli_id=? WHERE workspace_id=?",
                                params![(!crate::model_settings::external(task.model.as_deref())).then_some(thread), task.workspace],
                            )
                            .map_err(|_| "Cannot save Codex session")?;
                    }
                }
                Some("item.completed") if event["item"]["type"] == "agent_message" => {
                    if let Some(text) = event["item"]["text"].as_str() {
                        if has_message {
                            append("\n\n")?;
                        }
                        append(text)?;
                        has_message = true;
                    }
                }
                Some("turn.completed") => usage = Some(event["usage"].clone()),
                Some("turn.failed") => {
                    return Err(event["error"]["message"]
                        .as_str()
                        .unwrap_or("Codex 작업 실패")
                        .chars()
                        .take(1000)
                        .collect())
                }
                _ => {}
            }
        }
        if !child
            .wait()
            .await
            .map_err(|_| "Codex 종료 상태 확인 실패")?
            .success()
        {
            return Err("Codex가 오류로 종료되었습니다. 로그인과 작업 폴더를 확인하세요".into());
        }
        usage.ok_or_else(|| "Codex 완료 이벤트를 받지 못했습니다".into())
    }
}

enum NextStep {
    Finished,
    Wait,
    Continue(String),
}

fn finish_step(
    app: &Shared, id: i64, elapsed: Duration, text: &str,
    result: Result<Value, String>,
) -> Result<NextStep, crate::Error> {
    let mut db = app.db()?;
    let tx = db.transaction()?;
    let (status, error) = match result {
        Ok(usage) => {
            tx.execute("UPDATE turns SET
                input_tokens=coalesce(coalesce(input_tokens,0)+?1,input_tokens),
                output_tokens=coalesce(coalesce(output_tokens,0)+?2,output_tokens),
                cached_tokens=coalesce(coalesce(cached_tokens,0)+?3,cached_tokens)
                WHERE id=?4 AND status='running'",
                params![usage["input_tokens"].as_i64(), usage["output_tokens"].as_i64(),
                    usage["cached_input_tokens"].as_i64(), id])?;
            if let Some(message) = crate::supervision::take(&tx,id)? {
                tx.commit()?;
                return Ok(NextStep::Continue(message));
            }
            if let Some(question) = crate::supervision::question(text) {
                if tx.execute("UPDATE task_supervision SET question=? WHERE turn=?", params![question,id])? > 0 {
                    tx.commit()?;
                    return Ok(NextStep::Wait);
                }
            }
            ("completed", None)
        }
        Err(error) => ("failed", Some(error)),
    };
    tx.execute("UPDATE turns SET status=?,error=?,finished_at=CURRENT_TIMESTAMP,duration_ms=?
        WHERE id=? AND status='running'", params![status,error,elapsed.as_millis() as i64,id])?;
    tx.commit()?;
    Ok(NextStep::Finished)
}

async fn run_steps(app: &Shared, task: &mut Invocation) -> Result<(), crate::Error> {
    let id = task.id;
    let started = Instant::now();
    let mut output_size = 0;
    if let Some(message) = crate::supervision::take(&*app.db()?,id)? {
        task.context.push(json!({"role":"user","content":message}));
    }
    loop {
        let mut step = String::new();
        let result = app.provider.generate(app, task, |text| {
            let separator = if output_size > 0 && step.is_empty() { "\n\n" } else { "" };
            output_size += text.len() + separator.len();
            if output_size > 256 * 1024 {
                return Err("응답 크기 제한을 초과했습니다".into());
            }
            step.push_str(text);
            app.db().map_err(|_| "저장소 오류")?.execute(
                "UPDATE turns SET output=output || ?1 || ?2 WHERE id=?3 AND status='running'",
                params![separator,text,id],
            ).map_err(|_| "출력을 저장하지 못했습니다")?;
            crate::console::progress(app, id);
            Ok(())
        }).await;
        let message = match finish_step(app,id,started.elapsed(),&step,result)? {
            NextStep::Finished => return Ok(()),
            NextStep::Continue(message) => message,
            NextStep::Wait => loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                if let Some(message) = crate::supervision::take(&*app.db()?,id)? {
                    break message;
                }
            },
        };
        crate::console::progress(app,id);
        // Ephemeral and visual workers need the preceding exchange explicitly.
        task.context.push(json!({"role":"assistant","content":step}));
        task.context.push(json!({"role":"user","content":message}));
        if task.visual_input.is_empty() && !crate::model_settings::external(task.model.as_deref()) {
            task.thread = app.db()?.query_row("SELECT cli_id FROM sessions WHERE workspace_id=?",
                [task.workspace], |row| row.get(0))?;
            if task.thread.is_some() {
                task.context.drain(..task.context.len()-1);
            }
        }
    }
}

pub async fn run(app: Shared, mut task: Invocation) {
    if let Err(error) = run_steps(&app, &mut task).await {
        eprintln!("Failed to finalize turn {}: {error:?}",task.id);
        if let Ok(db) = app.db() {
            let _ = db.execute("UPDATE turns SET status='failed',error=?,finished_at=CURRENT_TIMESTAMP
                WHERE id=? AND status='running'",params![error.1,task.id]);
        }
    }
    app.controls.lock().unwrap().remove(&task.id);
}

pub fn tool_activity(app: &Shared, turn: i64, item: &Value, started: bool) -> Result<(), String> {
    let Some(id) = item["id"].as_str() else {
        return Ok(());
    };
    let kind = item["type"].as_str().unwrap_or_default();
    let tool = match kind {
        "mcpToolCall" | "mcp_tool_call" => item["tool"].as_str().unwrap_or("MCP"),
        "commandExecution" | "command_execution" => "shell",
        "fileChange" | "file_change" => "file",
        "webSearch" | "web_search" => "search",
        _ => return Ok(()),
    };
    let db = app.db().map_err(|_| "Database unavailable")?;
    if started {
        db.execute(
            "INSERT OR REPLACE INTO turn_activity(turn,item,tool) VALUES(?,?,?)",
            params![turn, id, tool],
        )
    } else {
        db.execute(
            "DELETE FROM turn_activity WHERE turn=? AND item=?",
            params![turn, id],
        )
    }
    .map_err(|_| "Cannot update tool activity")?;
    crate::console::progress(app, turn);
    Ok(())
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerMacMode {
    Off,
    Workspace,
    Host,
}

impl OwnerMacMode {
    fn from_local_setting(value: Option<&str>, macos: bool) -> Self {
        match (macos, value) {
            (true, Some("1")) => Self::Workspace,
            (true, Some("host")) => Self::Host,
            _ => Self::Off,
        }
    }

    pub(crate) fn enabled(self) -> bool {
        self != Self::Off
    }

    pub(crate) fn sandbox(self, owner_turn: bool) -> &'static str {
        match (owner_turn, self) {
            (true, Self::Host) => "danger-full-access",
            (true, Self::Workspace) => "workspace-write",
            _ => "read-only",
        }
    }
}

pub struct Codex {
    pub(crate) mac_control: OwnerMacMode,
    pub(crate) binary: String,
    model: Option<String>,
}

impl Codex {
    pub fn new() -> Self {
        Self {
            mac_control: OwnerMacMode::from_local_setting(
                env::var("DOOM_OWNER_MAC_CONTROL").ok().as_deref(), cfg!(target_os = "macos"),
            ),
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
            .env_remove("DOOM_OWNER_MAC_CONTROL")
            .env_remove("DOOM_MAC_TOOLS")
            .env_remove("DOOM_TOOL_TOKEN")
            .env_remove("DOOM_TOOL_ORIGIN")
            .env_remove("DOOM_NOTIFY_ONLY")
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
        let mut command = self.command();
        command
            .args([
                "exec",
                "--json",
                "--skip-git-repo-check",
                "--ignore-user-config",
                "-c",
                "model_provider=\"openai\"",
                "--sandbox",
                if task.writable {
                    "workspace-write"
                } else {
                    "read-only"
                },
                "--cd",
            ])
            .arg(&task.folder);
        if let Some(model) = task.model.as_deref().or(self.model.as_deref()) {
            command.arg("--model").arg(model);
        }
        if !task.scheduled && ((task.workspace == -1 && task.capability.is_some()) || !task.visual_input.is_empty()) {
            return crate::live::chat(self.command(), app, task, task.model.as_deref().or(self.model.as_deref()), append)
                .await;
        }
        if task.workspace > 0 {
            if let Some(token) = &task.capability {
                let exe = env::current_exe().map_err(|_| "Doom executable unavailable")?;
                command.arg("-c").arg(format!(
                    "mcp_servers={{doom={{command={},args=[\"mcp\"],required=true,default_tools_approval_mode=\"approve\",enabled_tools=[\"publish_notification\"],env_vars=[\"DOOM_TOOL_ORIGIN\",\"DOOM_TOOL_TOKEN\",\"DOOM_NOTIFY_ONLY\"]}}}}", json!(exe)
                )).args(["-c", r#"shell_environment_policy.exclude=["DOOM_TOOL_ORIGIN","DOOM_TOOL_TOKEN","DOOM_NOTIFY_ONLY"]"#])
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
                                params![thread, task.workspace],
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

pub async fn run(app: Shared, task: Invocation) {
    let id = task.id;
    let started = Instant::now();
    let mut output_size = 0;
    let generation = app.provider.generate(&app, &task, |text| {
        output_size += text.len();
        if output_size > 256 * 1024 {
            return Err("응답 크기 제한을 초과했습니다".into());
        }
        app.db()
            .map_err(|_| "저장소 오류")?
            .execute(
                "UPDATE turns SET output=output || ?1 WHERE id=?2 AND status='running'",
                params![text, id],
            )
            .map_err(|_| "출력을 저장하지 못했습니다")?;
        crate::console::progress(&app, id);
        Ok(())
    });
    let result = generation.await;
    let (status, usage, error) = match result {
        Ok(usage) => ("completed", usage, None),
        Err(error) => ("failed", Value::Null, Some(error)),
    };
    let update = app.db().and_then(|db| {
        db.execute(
            "UPDATE turns SET status=?1,error=?2,finished_at=CURRENT_TIMESTAMP,duration_ms=?3,input_tokens=?4,output_tokens=?5,cached_tokens=?6 WHERE id=?7 AND status='running'",
            params![status, error, started.elapsed().as_millis() as i64,
                usage["input_tokens"].as_i64(), usage["output_tokens"].as_i64(),
                usage["cached_input_tokens"].as_i64(), id],
        )?;
        Ok(())
    });
    app.controls.lock().unwrap().remove(&id);
    if update.is_err() {
        eprintln!("Failed to finalize turn {id}");
    }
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

#[cfg(test)]
mod owner_mode_tests {
    use super::OwnerMacMode;

    #[test]
    fn local_mode_selects_only_the_authorized_turn_sandbox() {
        for (setting, macos, expected, owner_sandbox) in [
            (None, true, OwnerMacMode::Off, "read-only"),
            (Some("0"), true, OwnerMacMode::Off, "read-only"),
            (Some("HOST"), true, OwnerMacMode::Off, "read-only"),
            (Some("host"), false, OwnerMacMode::Off, "read-only"),
            (Some("1"), true, OwnerMacMode::Workspace, "workspace-write"),
            (Some("host"), true, OwnerMacMode::Host, "danger-full-access"),
        ] {
            let mode = OwnerMacMode::from_local_setting(setting, macos);
            assert_eq!(mode, expected);
            assert_eq!(mode.sandbox(true), owner_sandbox);
            assert_eq!(mode.sandbox(false), "read-only");
        }
    }
}

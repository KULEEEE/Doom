use serde_json::{json, Value};
use std::{
    env,
    io::{self, BufRead, Write},
};

fn catalog(mac_enabled: bool, notification_only: bool, registration: bool) -> Vec<Value> {
    type ToolSpec = (
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str, bool)],
    );
    let specs:&[ToolSpec]=&[
        ("register_bot","Register a bot in the administrator's Doom chat. Call list_models and ask about LLM (model) and optional AI tools (ai_tools IDs). Ask separately about notifications and using the bot's own model. For the latter supply its absolute model_socket path, or an empty string for Doom's model. Returns the bot ID.",&[("name","string",true),("role","string",true),("persona","string",true),("folder","string",true),("writable","boolean",true),("allow_notifications","boolean",true),("model_socket","string",true),("model","string",false),("ai_tools","array",false)]),
        ("list_agents","List bots, workspaces and latest task IDs",&[]),
        ("list_models","List selectable Codex models with descriptions, capabilities and any available cost metadata. Use the model field as the exact delegation ID.",&[]),
        ("assign_task","Delegate work in a bot folder. Reuse a stable topic. Declare relative files to reserve. Optionally select a model from list_models.",&[("bot","integer",true),("topic","string",true),("task","string",true),("files","array",true),("model","string",false)]),
        ("wait_agents","Wait briefly for tasks assigned in this turn, returning current results",&[]),
        ("create_viewer","Store a self-contained interactive HTML document for this reply. Insert one standalone [[viewer]] line per call, in call order.",&[("html","string",true)]),
        ("resend_images","Attach the generated images from an earlier Doom reply to the current reply.",&[("turn","integer",true)]),
        ("read_output","Read a task result by turn ID",&[("turn","integer",true)]),
        ("active_tasks","List all active delegated turns, their latest progress and questions",&[]),
        ("direct_task","Queue a user instruction or answer for one active worker at its next checkpoint",&[("turn","integer",true),("message","string",true)]),
        ("task_checkpoint","Check for new user instructions for your own current task",&[]),
        ("stop_agent","Stop a delegated running task",&[("turn","integer",true)]),
        ("attach_file","Attach a finished file to this reply. Path relative to your bot folder or Doom artifacts directory. Maximum 128 MiB.",&[("path","string",true)]),
        ("publish_notification","Publish one notification to the administrator from the current authorized bot when explicitly requested. Reuse the same key for retries of the same event. Returns the stored inbox ID and title.",&[("key","string",true),("title","string",true),("body","string",true),("url","string",false)]),
        ("say","Display an intermediate message to the user",&[("message","string",true)]),
        ("memory_put","Save a memory and its conditions. Kinds: rule, preference, schedule, procedure, open, closed, report, log. Source is an original turn ID.",&[("key","string",true),("kind","string",true),("title","string",true),("body","string",true),("tags","string",false),("bot","integer",false),("until","string",false),("source","integer",false),("locked","boolean",false)]),
        ("memory_get","Read one memory",&[("key","string",true)]),
        ("link","Connect two existing memories when a recorded source establishes their relationship.",&[("from","string",true),("to","string",true),("relation","string",true),("source","integer",true)]),
        ("memory_search","Search memories and original turns. Expand adds one relation hop.",&[("query","string",true),("expand","boolean",false)]),
        ("source","Read the full original exchange for a source ID",&[("id","integer",true)]),
        ("memory_archive","Archive an unlocked memory",&[("key","string",true)]),
        ("schedule_add","Schedule a read-only Doom turn at local HH:MM or every:N minutes",&[("timing","string",true),("prompt","string",true),("language","string",false)]),
        ("schedule_remove","Remove a schedule by ID",&[("id","integer",true)]),
    ];
    let mac: &[ToolSpec] = &[
        ("mac_permissions", "Check GUI permissions without requesting access or capturing the screen.", &[]),
        ("mac_screen", "View the primary Mac display. Coordinates for clicking are logical display points.", &[]),
        ("mac_click", "Click the primary display at x,y in logical points.", &[("x","integer",true),("y","integer",true)]),
        ("mac_type", "Type plain text into the focused Mac app.", &[("text","string",true)]),
    ];
    specs.iter().filter(|(name, _, _)| (*name == "attach_file" || matches!(*name, "publish_notification" | "task_checkpoint") == notification_only) && (*name != "register_bot" || registration)).chain(mac.iter().filter(|_| mac_enabled && !notification_only)).map(|(name,description,fields)|{
        let mut props=serde_json::Map::new();
        let mut required=Vec::new();
        for &(key,ty,needed) in *fields{
            props.insert(key.into(),if ty=="array"{json!({"type":"array","items":{"type":if key=="ai_tools" {"integer"} else {"string"}}})}else{json!({"type":ty})});
            if needed{required.push(key)}
        }
        json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}})
    }).collect()
}

pub async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let origin = env::var("DOOM_TOOL_ORIGIN")?;
    let url = reqwest::Url::parse(&origin)?;
    if url.scheme() != "http" || url.host_str() != Some("127.0.0.1") {
        return Err("Expected loopback tool server".into());
    }
    let token = env::var("DOOM_TOOL_TOKEN")?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(20))
        .build()?;
    for line in io::stdin().lock().lines() {
        let request: Value = serde_json::from_str(&line?)?;
        let Some(id) = request.get("id") else {
            continue;
        };
        let result = match request["method"].as_str() {
            Some("initialize") => {
                json!({"protocolVersion":"2025-03-26","capabilities":{"tools":{}},"serverInfo":{"name":"doom","version":env!("CARGO_PKG_VERSION")}})
            }
            Some("ping") => json!({}),
            Some("tools/list") => json!({"tools":catalog(env::var("DOOM_MAC_TOOLS").as_deref() == Ok("1"), env::var("DOOM_NOTIFY_ONLY").as_deref() == Ok("1"), env::var("DOOM_REGISTER_BOT").as_deref() == Ok("1"))}),
            Some("tools/call") => {
                let response = client
                    .post(format!("{origin}/internal/tool"))
                    .bearer_auth(&token)
                    .json(&request["params"])
                    .send()
                    .await;
                let (bad, body) = match response {
                    Ok(r) => (!r.status().is_success(), r.text().await.unwrap_or_default()),
                    Err(_) => (true, "Doom server unavailable".into()),
                };
                if !bad && request["params"]["name"] == "mac_screen" {
                    serde_json::from_str(&body)?
                } else {
                    json!({"isError":bad,"content":[{"type":"text","text":body}]})
                }
            }
            _ => {
                println!(
                    "{}",
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}})
                );
                io::stdout().flush()?;
                continue;
            }
        };
        println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
        io::stdout().flush()?;
    }
    Ok(())
}

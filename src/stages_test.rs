use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

struct Fixture {
    dir: std::path::PathBuf,
    app: Shared,
}

impl Fixture {
    fn new() -> Self {
        let dir = env::temp_dir().join(format!("doom-stage-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(include_str!("schema.sql")).unwrap();
        db.execute_batch(include_str!("notifications.sql")).unwrap();
        db.execute(
            "INSERT INTO bots(id,name,role,persona,folder) VALUES(1,'Builder','developer','',?)",
            [&dir.to_str().unwrap()],
        )
        .unwrap();
        db.execute(
            "INSERT INTO workspaces(id,bot_id,title) VALUES(1,1,'existing')",
            [],
        )
        .unwrap();
        db.execute("INSERT INTO turns(workspace_id,prompt,output,model,status) VALUES(1,'Which protocol?','Decision: use SQLite','test','completed')",[]).unwrap();
        db.execute_batch(include_str!("memory.sql")).unwrap();
        db.execute_batch(include_str!("memory.sql")).unwrap();
        db.execute(
            "INSERT INTO bots VALUES(-1,'Doom','Orchestrator','','.')",
            [],
        )
        .unwrap();
        db.execute("INSERT INTO workspaces VALUES(-1,-1,'Doom',1)", [])
            .unwrap();
        let exe = dir.join("cli");
        fs::write(&exe,r#"#!/bin/sh
case " $* " in
 *" app-server "*)
  read -r init
  echo '{"id":1,"result":{}}'
  read -r ready; read -r thread
  echo '{"id":2,"result":{"thread":{"id":"demo"}}}'
  read -r turn
  case "$turn" in *generated-image-fixture*)
    echo '{"method":"item/completed","params":{"item":{"id":"picture","type":"imageGeneration","status":"completed","result":"iVBORw0KGgo="}}}' ;;
  esac
  case "$turn" in *scheduled-fixture*) answer=NOTHING;; *) answer=Doom;; esac
  echo "{\"method\":\"item/agentMessage/delta\",\"params\":{\"itemId\":\"a\",\"delta\":\"$answer\"}}"
  echo '{"method":"thread/tokenUsage/updated","params":{"tokenUsage":{"total":{"inputTokens":9,"outputTokens":2,"cachedInputTokens":1}}}}'
  echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}';;
 *)
  input=$(cat)
  echo '{"type":"thread.started","thread_id":"fbe1db02-1b48-48b6-8ec2-013f8ae4c70a"}'
  case "$input" in *error-fixture*) exit 1;; esac
  case "$input" in *console-fixture*) echo fixture-diagnostic >&2; sleep 1;; esac
  case " $* " in *" resume "*) answer=resumed;; *) answer=fresh;; esac
  case "$input" in *scheduled-fixture*) answer=NOTHING;; esac
  echo "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"$answer\"}}"
  echo '{"type":"turn.completed","usage":{"input_tokens":5,"output_tokens":2}}';;
esac
"#).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
        let mut provider = model::Codex::new();
        provider.binary = exe.to_str().unwrap().into();
        let app = Arc::new(App {
            db: Mutex::new(db),
            sessions: Mutex::new(Default::default()),
            login_attempts: Mutex::new(Vec::new()),
            local_origin: "http://127.0.0.1:1".into(),
            remote_origin: None,
            provider,
            controls: Mutex::new(Default::default()),
        });
        Self { dir, app }
    }

    async fn call(&self, name: &str, args: Value) -> Value {
        orchestration::dispatch(
            &self.app,
            &json!({"name":name,"arguments":args}),
            None,
            false,
        )
        .await
        .unwrap()
    }

    async fn output(&self, id: i64) -> String {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                let result = self.call("read_output", json!({"turn":id})).await;
                if !matches!(result[0]["status"].as_str(), Some("queued" | "running")) {
                    assert_eq!(result[0]["status"], "completed", "{result}");
                    return result[0]["output"].as_str().unwrap().into();
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn stage2_originals_memory_and_resume() {
    let f = Fixture::new();
    let rule = json!({"key":"sql","kind":"rule","title":"protocol","body":"Use SQLite","source":1,"locked":true});
    f.call("memory_put", rule.clone()).await;
    let result = f
        .call("memory_search", json!({"query":"protocol","expand":true}))
        .await;
    assert_eq!(result["originals"][0]["source"], 1);
    assert_eq!(result["memory"][0]["key"], "sql");
    assert!(orchestration::dispatch(
        &f.app,
        &json!({"name":"memory_put","arguments":rule}),
        Some(44),
        false
    )
    .await
    .is_err());
    f.call(
        "memory_put",
        json!({"key":"sql","kind":"rule","title":"protocol","body":"Updated","source":1}),
    )
    .await;
    assert_eq!(store::core(&f.app.db().unwrap(), 1).unwrap().len(), 1);
    f.call(
        "memory_put",
        json!({"key":"reason","kind":"report","title":"decision","body":"Use SQLite","source":1}),
    )
    .await;
    f.call(
        "link",
        json!({"from":"sql","to":"reason","relation":"supported by","source":1}),
    )
    .await;
    let expanded = f
        .call("memory_search", json!({"query":"protocol","expand":true}))
        .await;
    assert_eq!(expanded["related"][0]["source"], 1);
    f.call(
        "compare",
        json!({"query":"protocol","source":1,"budget":100,"decision":"use SQLite"}),
    )
    .await;
    let snapshot = store::snapshot(&f.app.db().unwrap()).unwrap();
    assert_eq!(snapshot["experiments"][0]["expanded"], 1);
    f.call("memory_archive", json!({"key":"sql"})).await;
    assert!(store::core(&f.app.db().unwrap(), 1).unwrap().is_empty());
    assert_eq!(
        f.call("memory_history", json!({"key":"sql"}))
            .await
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let first = orchestration::launch(&f.app, 1, "test", "English", None, None, &[]).unwrap();
    assert_eq!(f.output(first).await, "fresh");
    let next = orchestration::launch(&f.app, 1, "continue", "English", None, None, &[]).unwrap();
    assert_eq!(f.output(next).await, "resumed");
    let data = store::snapshot(&f.app.db().unwrap()).unwrap();
    assert_eq!(data["sessions"][0]["status"], "completed");
    assert_eq!(data["sessions"][0]["result"], "resumed");
}

#[tokio::test]
async fn stage3_chat_dispatch_and_readonly_schedule() {
    let f = Fixture::new();
    let parent = orchestration::launch(&f.app, -1, "hi", "English", None, None, &[]).unwrap();
    let task = json!({"name":"assign_task","arguments":{"bot":1,"topic":"review","task":"inspect","files":["src"]}});
    let job = orchestration::dispatch(&f.app, &task, Some(parent), false)
        .await
        .unwrap();
    let collision = orchestration::launch(
        &f.app,
        0,
        "collision",
        "English",
        None,
        Some((1, "another", parent)),
        &["src/lib.rs".into()],
    )
    .unwrap();
    assert_eq!(f.app.db().unwrap().query_row("SELECT status FROM turns WHERE id=?", [collision], |r| r.get::<_, String>(0)).unwrap(), "queued");
    let id = job["turn"].as_i64().unwrap();
    assert_eq!(f.output(id).await, "fresh");
    assert_eq!(f.output(collision).await, "fresh");
    assert_eq!(f.output(parent).await, "Doom");
    let listed = f.call("list_agents", json!({})).await;
    assert!(listed[0]["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["topic"] == "review"));
    let waited =
        orchestration::dispatch(&f.app, &json!({"name":"wait_agents"}), Some(parent), false)
            .await
            .unwrap();
    assert_eq!(waited[0]["output"], "fresh");
    assert_eq!(
        orchestration::dispatch(&f.app, &task, Some(parent), true)
            .await
            .unwrap_err()
            .0,
        StatusCode::FORBIDDEN
    );
    f.call(
        "schedule_add",
        json!({"timing":"every:3","prompt":"scheduled-fixture"}),
    )
    .await;
    f.app
        .db()
        .unwrap()
        .execute("UPDATE schedules SET next_at=0", [])
        .unwrap();
    orchestration::tick(&f.app).unwrap();
    let scheduled = f
        .app
        .db()
        .unwrap()
        .query_row("SELECT turn FROM jobs WHERE scheduled=1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(f.output(scheduled).await, "NOTHING");
    let visible = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    assert_eq!(visible.0.as_array().unwrap().len(), 1);
    let next: i64 = f
        .app
        .db()
        .unwrap()
        .query_row("SELECT next_at>unixepoch() FROM schedules", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(next, 1);
}

#[tokio::test]
async fn control_room_and_chat_attachment_lifecycle() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let f = Fixture::new();
    let jpg = STANDARD.encode([255, 216, 255, 217]);
    let file: media::Upload = serde_json::from_value(
        json!({"name":"test.jpg","mime":"image/jpeg","data":jpg,"frames":[jpg]}),
    )
    .unwrap();
    let message = media::Message::prepare("", vec![file]).unwrap();
    let turn = orchestration::launch(&f.app, -1, message, "English", None, None, &[]).unwrap();
    let tool = json!({"id":"m1","type":"mcpToolCall","tool":"assign_task"});
    model::tool_activity(&f.app, turn, &tool, true).unwrap();
    let active = media::running(State(f.app.clone())).await.unwrap();
    assert_eq!(active.0[0]["activity"], "assign_task");
    assert_eq!(active.0[0]["id"], turn);
    assert_eq!(f.output(turn).await, "Doom");
    assert_eq!(
        media::running(State(f.app.clone())).await.unwrap().0,
        json!([])
    );
    let history = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    let attachment = &history.0[0]["attachments"][0];
    assert_eq!(attachment["name"], "test.jpg");
    assert_eq!(attachment["mime"], "image/jpeg");
    let preview = media::image(State(f.app.clone()), Path(attachment["id"].as_i64().unwrap()))
        .await
        .unwrap();
    assert_eq!(preview.headers()["content-type"], "image/jpeg");
    let response = media::download(
        State(f.app.clone()),
        Path(attachment["id"].as_i64().unwrap()),
    )
    .await
    .unwrap();
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 100)
            .await
            .unwrap()
            .as_ref(),
        [255, 216, 255, 217]
    );
}

#[tokio::test]
async fn generated_image_turn_keeps_one_downloadable_original() {
    let f = Fixture::new();
    let turn = orchestration::launch(&f.app, -1, "generated-image-fixture", "English", None, None, &[]).unwrap();
    assert_eq!(f.output(turn).await, "Doom");
    let bytes = b"\x89PNG\r\n\x1a\n";
    fs::write(f.dir.join("exec-example.png"), bytes).unwrap();
    assert_eq!(generated_images::import(&f.app, turn, &f.dir).unwrap(), 1);
    let history = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    let images = history.0[0]["images"].as_array().unwrap();
    assert_eq!(images.len(), 1);
    let target = f.app.db().unwrap().query_row(
        "INSERT INTO turns(workspace_id,prompt,model) VALUES(-1,'show it again','fixture') RETURNING id",
        [], |row| row.get::<_, i64>(0),
    ).unwrap();
    let request = json!({"name":"resend_images","arguments":{"turn":turn}});
    for _ in 0..2 {
        let result = orchestration::dispatch(&f.app, &request, Some(target), false).await.unwrap();
        assert_eq!(result["attached"], 1);
    }
    let resent = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    let copies = resent.0[1]["images"].as_array().unwrap();
    assert_eq!(copies.len(), 1);
    let copy = generated_images::image(State(f.app.clone()), Path(copies[0]["id"].as_i64().unwrap())).await.unwrap();
    assert_eq!(axum::body::to_bytes(copy.into_body(), 100).await.unwrap().as_ref(), bytes);
    assert_eq!(history.0[0]["attachments"], json!([]));
    let response = generated_images::image(State(f.app.clone()), Path(images[0]["id"].as_i64().unwrap())).await.unwrap();
    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(axum::body::to_bytes(response.into_body(), 100).await.unwrap().as_ref(), bytes);
}

#[tokio::test]
async fn automatic_memory_links_and_archiving() {
    let f = Fixture::new();
    for (key, title) in [("one", "needle"), ("two", "related")] {
        f.call(
            "memory_put",
            json!({"key":key,"kind":"open","title":title,"body":"record","source":1}),
        )
        .await;
    }
    let found = f.call("memory_search", json!({"query":"needle"})).await;
    assert_eq!(found["related"][0]["memory"]["key"], "two");
    assert_eq!(found["related"][0]["relation"], "same_source");
    for (key, locked) in [("expired", false), ("locked", true)] {
        f.call("memory_put",json!({"key":key,"kind":"rule","title":key,"body":"record","until":"2000-01-01","locked":locked})).await;
    }
    let db = f.app.db().unwrap();
    db.execute(
        "UPDATE memory SET valid_until='2000-01-01' WHERE key='two'",
        [],
    )
    .unwrap();
    drop(db);
    orchestration::tick(&f.app).unwrap();
    orchestration::tick(&f.app).unwrap();
    assert_eq!(
        f.call("memory_get", json!({"key":"locked"})).await[0]["archived"],
        0
    );
    assert_eq!(
        f.call("memory_get", json!({"key":"expired"})).await[0]["archived"],
        1
    );
    let history = f.call("memory_history", json!({"key":"two"})).await;
    assert_eq!(history.as_array().unwrap().len(), 3);
    assert_eq!(history[0]["archived"], 1);
    assert!(
        f.call("memory_search", json!({"query":"needle"})).await["related"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn doom_context_uses_mandatory_rules_recent_turns_and_search_depth() {
    let f = Fixture::new();
    let db = f.app.db().unwrap();
    db.execute("INSERT INTO turns(workspace_id,prompt,output,model,status) VALUES(-1,'first recent','one','test','completed'),(-1,'previous question','two','test','completed')",[]).unwrap();
    store::put(
        &db,
        &json!({"key":"policy","kind":"rule","title":"policy","body":"mandatory"}),
        true,
    )
    .unwrap();
    store::put(&db, &json!({"key":"decision","kind":"report","title":"database choice","body":"SQLite decision","source":1}), true).unwrap();
    let (instructions, context) =
        store::doom_context(&db, "SQLite database choice", "base").unwrap();
    assert!(instructions.contains("mandatory"));
    assert_eq!(context[0]["user"], "first recent");
    assert_eq!(context[1]["user"], "previous question");
    assert_eq!(context.len(), 3);
    assert_eq!(context[2]["content"], "SQLite database choice");
    assert!(instructions.contains("up to 1 additional"));
    for depth in [0, 2, 3] {
        db.execute("UPDATE doom_search_settings SET depth=?", [depth]).unwrap();
        let (instructions, _) = store::doom_context(&db, "policy", "base").unwrap();
        assert!(instructions.contains(&format!("up to {depth} additional")));
    }
    assert!(store::doom_context(&db, &"x".repeat(store::CONTEXT_BYTES), "base").is_err());
    assert_eq!(
        db.query_row("SELECT output FROM turns WHERE id=1", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Decision: use SQLite"
    );
}

#[tokio::test]
async fn graph_snapshot_includes_isolated_memories_and_direction() {
    let f = Fixture::new();
    for (key, title) in [("a", "Accounts"), ("b", "Setup"), ("c", "Other topic")] {
        f.call(
            "memory_put",
            json!({"key":key,"kind":"report","title":title,"body":"record"}),
        )
        .await;
    }
    f.call(
        "link",
        json!({"from":"a","to":"b","relation":"depends on","source":1}),
    )
    .await;
    let db = f.app.db().unwrap();
    let snapshot = store::snapshot(&db).unwrap();
    let memories = snapshot["memory"].as_array().unwrap();
    assert_eq!(memories.len(), 3);
    assert!(memories.iter().any(|m| m["key"] == "c"));
    let edges = snapshot["relations"].as_array().unwrap();
    assert_eq!(edges.len(), 1);
    assert_eq!(
        edges[0],
        json!({"src":"a","dst":"b","relation":"depends on","source":1,"derived":0})
    );
}

#[tokio::test]
async fn recall_tracks_model_retrieval_without_changing_originals() {
    let f = Fixture::new();
    f.call(
        "memory_put",
        json!({"key":"sample","kind":"open","title":"sample","body":"unchanged","source":1}),
    )
    .await;
    f.call("memory_search", json!({"query":"sample"})).await;
    assert_eq!(
        f.app
            .db()
            .unwrap()
            .query_row("SELECT count(*) FROM recall_usage", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    orchestration::dispatch(
        &f.app,
        &json!({"name":"memory_search","arguments":{"query":"sample"}}),
        Some(44),
        false,
    )
    .await
    .unwrap();
    let db = f.app.db().unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM recall_usage WHERE kind='memory' AND item='sample'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("SELECT body FROM memory WHERE key='sample'", [], |r| r
            .get::<_, String>(
            0
        ))
        .unwrap(),
        "unchanged"
    );
    assert_eq!(
        db.query_row("SELECT output FROM evidence WHERE id=1", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Decision: use SQLite"
    );
    db.execute("INSERT INTO turns(id,workspace_id,prompt,model,status) VALUES(44,-1,'follow up','test','running')", []).unwrap();
    drop(db);
    orchestration::dispatch(
        &f.app,
        &json!({"name":"source","arguments":{"id":1}}),
        Some(44),
        false,
    )
    .await
    .unwrap();
    let db = f.app.db().unwrap();
    let uses = || db.query_row("SELECT uses FROM source_stats WHERE id=1", [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(uses(), 0);
    let context = [json!({"id":1,"assistant":"answer"})];
    store::record_recall(&db, Some(44), &context).unwrap();
    db.execute("UPDATE turns SET status='completed',output='see #10' WHERE id=44", []).unwrap();
    assert_eq!(uses(), 0);
    for (id, status, expected) in [(45,"failed",0),(46,"completed",1)] {
        db.execute("INSERT INTO turns(id,workspace_id,prompt,model,status) VALUES(?,-1,'follow up','test','running')", [id]).unwrap();
        store::record_recall(&db, Some(id), &context).unwrap();
        db.execute("UPDATE turns SET status=?,output='see #1 and #1' WHERE id=?", params![status,id]).unwrap();
        assert_eq!(uses(), expected);
    }
    let graph = store::snapshot(&db).unwrap();
    let edges = graph["original_edges"].as_array().unwrap();
    assert!(edges.contains(&json!({"src":1,"dst":44,"relation":"delivered","source":44})));
    assert!(edges.contains(&json!({"src":1,"dst":46,"relation":"cited","source":46})));
    assert!(!edges.iter().any(|e| e["dst"] == 45 && e["relation"] == "cited"));
    assert_eq!(db.query_row("SELECT count(*) FROM answer_sources", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
}

#[tokio::test]
async fn generic_followup_keeps_attachment_without_recalling_unrelated_original() {
    let f = Fixture::new();
    let db = f.app.db().unwrap();
    db.execute("INSERT INTO turns(id,workspace_id,prompt,output,model,status) VALUES(40,1,'휘닉스 파크 이거 두개 이따 내가 말하면','티켓','test','running')", []).unwrap();
    db.execute("UPDATE turns SET status='completed' WHERE id=40", []).unwrap();
    let attachment = json!({"attachment":"청약 공고"});
    for prompt in ["이거 좀 더 자세히 검색해서 알아버ㅏ 내가 넣을난한가", "이거 내가"] {
        let (_, context) = store::doom_context_with_attachment(&db, prompt, "", &attachment).unwrap();
        assert!(context.contains(&attachment));
        assert!(!json!(context).to_string().contains("휘닉스"));
    }
    let (_, context) = store::doom_context(&db, "휘닉스 파크", "").unwrap();
    assert!(!json!(context).to_string().contains("티켓"));
    let found = store::search(&db, &json!({"query":"휘닉스 파크","expand":false})).unwrap();
    assert_eq!(found["originals"][0]["source"], 40);
}

#[tokio::test]
async fn graph_search_finds_all_matches_in_full_originals() {
    let f = Fixture::new();
    {
        let db = f.app.db().unwrap();
        for id in 20..27 {
            db.execute("INSERT INTO turns(id,workspace_id,prompt,model) VALUES(?,1,?,'test')", params![id, format!("question {id}")]).unwrap();
            let output = format!("{} searchneedle", "x".repeat(9000));
            db.execute("UPDATE turns SET output=?,status='completed' WHERE id=?", params![output,id]).unwrap();
        }
    }
    let matches = f.call("original_search", json!({"query":"searchneedle"})).await;
    assert_eq!(matches.as_array().unwrap().len(), 7);
    assert!(matches.as_array().unwrap().iter().all(|item| item.as_object().unwrap().len() == 1));
    let old_search = f.call("memory_search", json!({"query":"searchneedle","expand":false})).await;
    assert_eq!(old_search["originals"].as_array().unwrap().len(), 5);
    assert!(orchestration::dispatch(&f.app, &json!({"name":"original_search","arguments":{"query":"searchneedle"}}), Some(44), false).await.is_err());
}

#[tokio::test]
async fn monitor_reads_from_the_running_child() {
    let f = Fixture::new();
    let turn =
        orchestration::launch(&f.app, 1, "console-fixture", "English", None, None, &[]).unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let rows = media::running(State(f.app.clone())).await.unwrap().0;
            if let Some(row) = rows
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"] == turn)
            {
                let text = row["console"].as_str().unwrap_or("");
                if text.contains("thread.started") && text.contains("[stderr] fixture-diagnostic") {
                    assert!(row["pid"].as_u64().unwrap() > 0);
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    // Polling must not count as progress. A real Codex event clears the warning.
    {
        let mut controls = f.app.controls.lock().unwrap();
        controls.get_mut(&turn).unwrap().last_progress =
            std::time::Instant::now() - Duration::from_secs(301);
    }
    let stalled = turns(State(f.app.clone()), Path(1)).await.unwrap().0;
    assert_eq!(stalled[1]["id"], turn);
    assert_eq!(stalled[1]["stalled"], true);
    assert!(stalled[1]["idle_ms"].as_u64().unwrap() >= 300_000);
    let monitor = media::running(State(f.app.clone())).await.unwrap().0;
    assert_eq!(monitor[0]["stalled"], true);
    crate::console::progress(&f.app, turn);
    let resumed = turns(State(f.app.clone()), Path(1)).await.unwrap().0;
    assert_ne!(resumed[1]["stalled"], true);

    orchestration::stop(&f.app, 1, turn).unwrap();
    let stopped: (String, String) = f
        .app
        .db()
        .unwrap()
        .query_row("SELECT status,error FROM turns WHERE id=?", [turn], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!(stopped.0, "stopped");
    assert_eq!(stopped.1, "사용자가 작업을 중단했습니다");
    assert_eq!(
        media::running(State(f.app.clone())).await.unwrap().0,
        json!([])
    );
}

#[tokio::test]
async fn failed_turn_removes_its_quiet_state() {
    let f = Fixture::new();
    let turn =
        orchestration::launch(&f.app, 1, "error-fixture", "English", None, None, &[]).unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let rows = turns(State(f.app.clone()), Path(1)).await.unwrap().0;
            if let Some(row) = rows
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"] == turn)
            {
                if row["status"] != "running" {
                    assert_eq!(row["status"], "failed");
                    assert!(row.get("stalled").is_none());
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert!(!f.app.controls.lock().unwrap().contains_key(&turn));
}

#[tokio::test]
async fn parallel_doom_and_serial_worker_session() {
    let f = Fixture::new();
    let start = |workspace, text| {
        orchestration::launch(&f.app, workspace, text, "English", None, None, &[]).unwrap()
    };
    let a = start(-1, "first question");
    let b = start(-1, "second question");
    let worker = start(1, "console-fixture");
    let assign = |parent, topic, task| {
        orchestration::launch(
            &f.app,
            0,
            task,
            "English",
            None,
            Some((1, topic, parent)),
            &[],
        )
        .unwrap()
    };
    let waiting = assign(b, "existing", "console-fixture");
    let last = assign(a, "existing", "third");
    let other = assign(b, "another topic", "independent");
    let status = |id| {
        f.app
            .db()
            .unwrap()
            .query_row("SELECT status FROM turns WHERE id=?", [id], |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
    };
    assert_eq!(status(a), "running");
    assert_eq!(status(b), "running");
    assert_eq!(status(waiting), "queued");
    assert_eq!(status(last), "queued");
    assert_eq!(status(other), "running");
    assert_eq!(f.output(other).await, "fresh");
    assert_eq!(f.output(worker).await, "fresh");
    tokio::time::timeout(Duration::from_secs(3), async {
        while status(waiting) == "queued" {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status(last), "queued");
    assert_eq!(f.output(waiting).await, "resumed");
    tokio::time::timeout(Duration::from_secs(3), async {
        while status(last) == "queued" {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(f.output(last).await, "resumed");
    assert_eq!(
        f.app
            .db()
            .unwrap()
            .query_row(
                "SELECT count(*) FROM model_requests WHERE id IN (?,?)",
                params![waiting, last],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        2
    );
}

#[tokio::test]
async fn original_links_backfill_and_live_capture() {
    let f = Fixture::new();
    let db = f.app.db().unwrap();
    db.execute_batch("DROP TRIGGER link_new_evidence;
        INSERT INTO evidence VALUES(10,1,1,'same topic','initial work','stopped','now');
        INSERT INTO evidence VALUES(30,1,1,'same topic','10에서 멈춘 작업 재개.','result','now');
        INSERT INTO evidence VALUES(40,-1,-1,'same topic','10에서 멈춘 작업 재개.','other workspace','now');").unwrap();
    db.execute_batch(include_str!("memory.sql")).unwrap();
    db.execute_batch(include_str!("memory.sql")).unwrap();
    let graph = store::snapshot(&db).unwrap();
    let edges = graph["original_edges"].as_array().unwrap();
    assert!(edges.contains(&json!({"src":10,"dst":30,"relation":"resumes","source":30})));
    assert!(!edges.iter().any(|edge| edge["dst"] == 40));
    db.execute("INSERT INTO turns(id,workspace_id,prompt,model,status) VALUES(20,1,'same topic','test','running')", []).unwrap();
    db.execute(
        "UPDATE turns SET status='completed',output='unrelated result' WHERE id=20",
        [],
    )
    .unwrap();
    let graph = store::snapshot(&db).unwrap();
    let edges = graph["original_edges"].as_array().unwrap();
    assert!(edges.contains(&json!({"src":10,"dst":20,"relation":"next_turn","source":20})));
    assert!(edges.contains(&json!({"src":20,"dst":30,"relation":"next_turn","source":30})));
    assert!(!edges.contains(&json!({"src":10,"dst":30,"relation":"next_turn","source":30})));
    assert!(!edges
        .iter()
        .any(|edge| edge["dst"] == 20 && edge["relation"] == "resumes"));
    db.execute(
        "INSERT INTO turns(id,workspace_id,prompt,model) VALUES(50,1,'Resume turn 30.','test')",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE turns SET status='completed',output='new result' WHERE id=50",
        [],
    )
    .unwrap();
    let search = store::search(&db, &json!({"query":"initial work"})).unwrap();
    let linked = search["original_links"].as_array().unwrap();
    assert!(linked
        .iter()
        .any(|edge| edge["src"] == 10 && edge["source"] == 30));
    assert!(!linked.iter().any(|edge| edge["source"] == 50));
    assert!(
        store::search(&db, &json!({"query":"initial work","expand":false})).unwrap()
            ["original_links"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(store::snapshot(&db).unwrap()["original_edges"]
        .as_array()
        .unwrap()
        .contains(&json!({"src":30,"dst":50,"relation":"resumes","source":50})));
}

#[test]
#[ignore = "requires an explicit disposable historical SQLite replay database"]
fn replay_original_relation_account_question() {
    let path = env::var("DOOM_REPLAY_DB").unwrap();
    let db =
        Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    db.execute_batch(include_str!("schema.sql")).unwrap();
    db.execute_batch(include_str!("memory.sql")).unwrap();
    let query = db
        .query_row("SELECT prompt FROM replay_question", [], |row| {
            row.get::<_, String>(0)
        })
        .unwrap();
    let results = store::search(&db, &json!({"query":query})).unwrap();
    let details = store::compare(&db, &json!({"query":query,"source":67,"budget":8000,"decision":"기존 관리자 계정으로 로그인합니다"})).unwrap();
    let summarize = |key: &str| {
        let items = details[key].as_array().unwrap();
        (
            items
                .iter()
                .map(|item| item["source"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            items
                .iter()
                .map(|item| item["excerpt"].as_str().unwrap().len())
                .sum::<usize>(),
        )
    };
    let plain = summarize("original");
    let expanded = summarize("expanded");
    let hits: (bool, bool) = db
        .query_row(
            "SELECT plain,expanded FROM experiments ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let links = results["original_links"].as_array().unwrap();
    assert!(links.iter().any(|edge| edge["src"] == 64
        && edge["dst"] == 67
        && edge["source"] == 67
        && edge["relation"] == "resumes"));
    assert!(expanded.0.contains(&67));
    assert!(plain.1 <= 8000 && expanded.1 <= 8000);
    println!("plain={plain:?} expanded={expanded:?} decision_phrase_hits={hits:?}");
}

#[test]
fn source_retention_boundaries_recovery_and_restart() {
    let dir=std::env::temp_dir().join(format!("doom-retention-{}.db",Uuid::new_v4()));
    let open=|| {
        let db=Connection::open(&dir).unwrap();
        db.execute_batch(include_str!("schema.sql")).unwrap();
        db
    };
    let db=open();
    db.execute_batch("INSERT INTO bots VALUES(1,'test','','','.');
      INSERT INTO workspaces VALUES(1,1,'test',1);
      INSERT INTO turns(id,workspace_id,prompt,output,model,status,started_at)
      VALUES(1,1,'obsolete','answer','test','running','0001-01-01');
      UPDATE turns SET status='completed',input_tokens=17 WHERE id=1;
      CREATE TABLE recall_usage(kind TEXT,item TEXT,recalled_at INTEGER NOT NULL,PRIMARY KEY(kind,item));
      INSERT INTO recall_usage VALUES('source','1',123);
      ").unwrap();
    db.execute_batch(include_str!("memory.sql")).unwrap();
    assert_eq!(db.query_row("SELECT accessed FROM source_stats WHERE id=1 AND uses=1",[],|r|r.get::<_,i64>(0)).unwrap(),123);
    db.execute_batch("UPDATE source_stats SET uses=0,accessed=NULL;
      INSERT INTO turns(id,workspace_id,prompt,model) VALUES(2,1,'recover','test');
      UPDATE turns SET status='completed' WHERE id=2;
      DELETE FROM evidence_links;
      UPDATE evidence SET recorded='0001-01-01';
      INSERT INTO experiments(query,source) VALUES('trial',1);
      INSERT INTO memory(key,kind,title,body,tags,locked,source_id) VALUES('k','open','t','b','',0,1);
      UPDATE source_clock SET turns=1199,swept=800;
      UPDATE source_stats SET born=1000;").unwrap();
    let count=|sql:&str| db.query_row(sql,[],|r|r.get::<_,i64>(0)).unwrap();
    store::sweep_sources(&db).unwrap();
    assert_eq!(count("SELECT count(*) FROM evidence"),2);
    db.execute_batch("UPDATE source_clock SET turns=1200").unwrap();
    let snapshot=store::snapshot(&db).unwrap();
    assert_eq!(snapshot["original_nodes"][0]["score"],0.10);
    db.execute_batch("INSERT INTO evidence_links VALUES(1,2,'next_turn',2);
        UPDATE source_stats SET uses=100 WHERE id=1;").unwrap();
    let aged = store::snapshot(&db).unwrap();
    assert_eq!(aged["original_nodes"][0]["degree"],0);
    assert_eq!(aged["original_nodes"][0]["score"],0.10);
    store::sweep_sources(&db).unwrap();
    assert_eq!(count("SELECT count(*) FROM evidence"),2);
    store::record_source_open(&db,2).unwrap();
    store::record_source_open(&db,2).unwrap();
    assert_eq!(count("SELECT uses FROM source_stats WHERE id=2"),1);
    db.execute_batch("UPDATE source_clock SET turns=4000;
        INSERT INTO turns(id,workspace_id,prompt,model) VALUES(3,1,'active','test');").unwrap();
    store::sweep_sources(&db).unwrap();
    assert_eq!(count("SELECT swept FROM source_clock"),1200);
    db.execute_batch("UPDATE turns SET status='completed' WHERE id=3;
        DELETE FROM evidence_links;
        INSERT INTO evidence_links VALUES(1,2,'next_turn',2);").unwrap();
    db.execute_batch("CREATE TRIGGER fail_sweep BEFORE DELETE ON evidence BEGIN SELECT raise(ABORT,'test rollback'); END;").unwrap();
    assert!(store::sweep_sources(&db).is_err());
    let prior_removed=count("SELECT coalesce(sum(removed),0) FROM source_sweeps");
    assert_eq!(count("SELECT count(*) FROM turns WHERE id=1"),1);
    assert_eq!(count("SELECT count(*) FROM evidence_links WHERE src=1"),1);
    assert_eq!(count("SELECT swept FROM source_clock"),1200);
    db.execute_batch("DROP TRIGGER fail_sweep").unwrap();
    store::sweep_sources(&db).unwrap();
    assert_eq!(count("SELECT count(*) FROM turns WHERE id=1"),0);
    assert!(count("SELECT sum(removed) FROM source_sweeps")>prior_removed);
    assert_eq!(count("SELECT input_tokens FROM model_requests WHERE id=1"),17);
    assert_eq!(count("SELECT count(*) FROM memory WHERE key='k' AND source_id IS NULL"),1);
    assert_eq!(count("SELECT count(*) FROM experiments WHERE source IS NULL"),1);
    assert_eq!(count("SELECT count(*) FROM evidence WHERE id=2"),1);
    drop(db);
    let db=open();
    db.execute_batch(include_str!("memory.sql")).unwrap();
    store::sweep_sources(&db).unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM evidence_fts WHERE evidence_fts MATCH 'obsolete'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    assert_eq!(db.query_row("SELECT turns FROM source_clock",[],|r|r.get::<_,i64>(0)).unwrap(),4001);
    assert!(db.prepare("PRAGMA foreign_key_check").unwrap().query([]).unwrap().next().unwrap().is_none());
    drop(db);
    fs::remove_file(dir).unwrap();
}


#[test]
fn running_server_allows_readers_and_excludes_duplicate_servers() {
    let dir = env::temp_dir().join(format!("doom-lock-{}", Uuid::new_v4()));
    fs::create_dir(&dir).unwrap();
    let (lock, mut db) = open_server_db(&dir).unwrap();
    db.execute_batch("CREATE TABLE sample(value INTEGER); INSERT INTO sample VALUES(1)").unwrap();
    let reader = Connection::open_with_flags(dir.join("doom.sqlite3"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let read = || reader.query_row("SELECT value FROM sample", [], |r| r.get::<_, i64>(0)).unwrap();
    let tx = db.transaction().unwrap();
    tx.execute("UPDATE sample SET value=2", []).unwrap();
    assert_eq!(read(), 1);
    assert!(open_server_db(&dir).is_err());
    tx.commit().unwrap();
    assert_eq!(read(), 2);
    drop((reader, db, lock));
    drop(open_server_db(&dir).unwrap());
    fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn viewer_tool_preserves_document_order_in_history() {
    let f = Fixture::new();
    let turn = f.app.db().unwrap().query_row(
        "INSERT INTO turns(workspace_id,prompt,model) VALUES(-1,'interactive formula','fixture') RETURNING id",
        [], |row| row.get::<_, i64>(0),
    ).unwrap();
    for html in ["<svg></svg>", "<canvas></canvas>"] {
        let request = json!({"name":"create_viewer","arguments":{"html":html}});
        let result = orchestration::dispatch(&f.app, &request, Some(turn), false).await.unwrap();
        assert_eq!(result["marker"], "[[viewer]]");
    }
    let history = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    assert_eq!(history.0[0]["viewers"], json!(["<svg></svg>", "<canvas></canvas>"]));
}

#[tokio::test]
async fn delegated_reply_file_is_downloadable_once_in_main_chat() {
    let f = Fixture::new();
    f.app.db().unwrap().execute_batch(
        "INSERT INTO bot_permissions VALUES(1,1);
         INSERT INTO turns(id,workspace_id,prompt,model,status) VALUES
         (81,-1,'request','test','running'),(82,1,'worker','test','running');
         INSERT INTO jobs(turn,parent) VALUES(82,81);"
    ).unwrap();
    let name = "작업 결과.pdf";
    let bytes = b"%PDF-1.4 sample";
    fs::write(f.dir.join(name), bytes).unwrap();
    let attach = |path| orchestration::attach_file(&f.app,82,1,path);
    assert!(attach("../outside").is_err());
    let file = attach(name).unwrap();
    assert_eq!(attach(name).unwrap(),file);
    let history = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    assert_eq!(history.0[0]["reply_files"], json!([]));
    assert_eq!(history.0[0]["report_count"], 0);
    assert_eq!(bot_reports(State(f.app.clone()), Path(81)).await.unwrap().0, json!([]));
    assert!(media::image(State(f.app.clone()), Path(file["id"].as_i64().unwrap())).await.is_err());
    let response = media::download(State(f.app.clone()),Path(file["id"].as_i64().unwrap())).await.unwrap();
    let body = axum::body::to_bytes(response.into_body(),1024).await.unwrap();
    assert_eq!(body.as_ref(),bytes);

    let image = b"\x89PNG\r\n\x1a\n";
    fs::write(f.dir.join("작업 이미지.png"), image).unwrap();
    let image_file = attach("작업 이미지.png").unwrap();
    let response = media::image(State(f.app.clone()), Path(image_file["id"].as_i64().unwrap()))
        .await
        .unwrap();
    assert_eq!(response.headers()["content-type"], "image/png");
    let body = axum::body::to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(body.as_ref(), image);
    f.app.db().unwrap().execute("UPDATE turns SET status='completed' WHERE id IN (81,82)", []).unwrap();
    let history = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    let reply = &history.0[0];
    assert_eq!(reply["attachments"],json!([]));
    let mut listed = file.clone();
    listed["mime"] = json!("application/octet-stream");
    assert_eq!(reply["report_count"], 1);
    f.app.db().unwrap().execute("UPDATE turns SET output='private draft' WHERE id=82", []).unwrap();
    let reports = bot_reports(State(f.app.clone()), Path(81)).await.unwrap().0;
    assert_eq!(reports[0]["output"], "private draft");
    assert_eq!(reports[0]["id"], 82);
    assert_eq!(bot_reports(State(f.app.clone()), Path(82)).await.unwrap().0, json!([]));
    let files = reply["reply_files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert!(files.contains(&listed));
    assert!(files.iter().any(|entry| entry["id"] == image_file["id"]));
}

#[tokio::test]
async fn late_doom_reply_survives_history_limit() {
    let f = Fixture::new();
    f.app.db().unwrap().execute_batch(
        "INSERT INTO turns(id,workspace_id,prompt,model,status,started_at,finished_at)
         VALUES(10,-1,'slow','test','completed','2026-01-01 01:00:00','2026-01-01 03:00:00');
         WITH RECURSIVE seq(i) AS (VALUES(11) UNION ALL SELECT i+1 FROM seq WHERE i<70)
         INSERT INTO turns(id,workspace_id,prompt,model,status,started_at,finished_at)
         SELECT i,-1,'later','test','completed','2026-01-01 02:00:00','2026-01-01 02:01:00' FROM seq;"
    ).unwrap();
    let Json(rows) = turns(State(f.app.clone()), Path(-1)).await.unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 50);
    assert_eq!(rows[0]["id"], 10);
    assert_eq!(rows[0]["finished_at"], "2026-01-01 03:00:00");
    assert_eq!(rows[49]["id"], 70);
    assert_eq!(rows[49]["started_at"], "2026-01-01 02:00:00");
}

#[tokio::test]
async fn vault_scopes_deletion_and_preserves_turns() {
    let f = Fixture::new();
    f.app.db().unwrap().execute_batch("
        INSERT INTO attachments VALUES(1,1,'clip.mp4','application/octet-stream',x'1234');
        INSERT INTO reply_files VALUES(1);
        INSERT INTO generated_images VALUES(1,1,x'01','image/png',x'42');
        INSERT INTO generated_image_previews VALUES(1,'image/png',x'42');
        INSERT INTO turns(id,workspace_id,prompt,model,status) VALUES(2,-1,'test','test','running');
        INSERT INTO jobs(turn,parent) VALUES(1,2);
    ").unwrap();
    let rows = vault::list(State(f.app.clone())).await.unwrap().0;
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["busy"], true);
    assert_eq!(rows[0]["size"], 2);
    let remove = |kind: &str, turn| vault::remove(State(f.app.clone()), Path((kind.to_owned(), turn, 1)));
    assert!(remove("attachment", 1).await.is_err());
    f.app.db().unwrap().execute("UPDATE turns SET status='completed' WHERE id=2", []).unwrap();
    assert!(remove("attachment", 2).await.is_err());
    let _ = remove("attachment", 1).await.unwrap();
    assert_eq!(vault::list(State(f.app.clone())).await.unwrap().0[0]["source"], "generated");
    let _ = remove("generated", 1).await.unwrap();
    let db = f.app.db().unwrap();
    for (table, expected) in [("turns",2), ("reply_files",0), ("generated_image_previews",0)] {
        let count: i64 = db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap();
        assert_eq!(count, expected);
    }
}

#[tokio::test]
async fn vault_batch_is_atomic_across_file_types() {
    let f = Fixture::new();
    f.app.db().unwrap().execute_batch("
        INSERT INTO attachments VALUES(1,1,'clip.mp4','video/mp4',x'01');
        INSERT INTO attachments VALUES(2,1,'keep.pdf','application/pdf',x'02');
        INSERT INTO turns(id,workspace_id,prompt,model,status) VALUES(2,-1,'test','test','running');
        INSERT INTO generated_images VALUES(1,2,x'01','image/png',x'42');
    ").unwrap();
    let batch = |files| vault::remove_many(State(f.app.clone()), Json(serde_json::from_value(files).unwrap()));
    let clip = json!({"source":"attachment","turn":1,"id":1});
    let image = json!({"source":"generated","turn":2,"id":1});
    assert!(batch(json!([])).await.is_err());
    assert!(batch(json!([clip,clip])).await.is_err());
    assert!(batch(json!([clip,image])).await.is_err());
    assert_eq!(vault::list(State(f.app.clone())).await.unwrap().0.as_array().unwrap().len(), 3);
    f.app.db().unwrap().execute("UPDATE turns SET status='completed' WHERE id=2", []).unwrap();
    assert_eq!(batch(json!([clip,image])).await.unwrap().0["deleted"], 2);
    let rows = vault::list(State(f.app.clone())).await.unwrap().0;
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["name"], "keep.pdf");
}

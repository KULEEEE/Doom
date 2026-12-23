use super::*;
use std::collections::BTreeMap;

struct Sample {
    recent: Vec<i64>,
    delivered: Vec<(i64, bool, bool)>,
}
struct Replay {
    usage: Value,
    texts: BTreeMap<i64, String>,
    samples: Vec<Sample>,
}

// Take a consistent snapshot under the application lock. Tokenize after releasing it.
fn collect_data(db: &Connection, end: &str) -> Result<Replay, Error> {
    let usage=db.query_row("SELECT count(*),count(input_tokens),sum(input_tokens),sum(cached_tokens),sum(output_tokens)
        FROM model_requests WHERE status='completed' AND started_at>=datetime(?1,'-30 days') AND started_at<?1",[end],|r|{
        let get=|i|r.get::<_,Option<i64>>(i);
        Ok(json!({"completed":get(0)?,"measured":get(1)?,"input":get(2)?,"cached":get(3)?,"output":get(4)?}))
    })?;
    let mut delivered = BTreeMap::<i64, Vec<(i64, bool, bool)>>::new();
    let mut q=db.prepare("SELECT a.answer,a.source,a.cited,
        (s.workspace_id=-1 AND s.status='completed' AND s.finished_at IS NOT NULL AND s.finished_at<=t.started_at
        AND NOT(coalesce(j.scheduled,0)=1 AND trim(s.output)='NOTHING'))
        FROM answer_sources a JOIN turns t ON t.id=a.answer JOIN turns s ON s.id=a.source LEFT JOIN jobs j ON j.turn=s.id
        WHERE t.workspace_id=-1 AND t.status='completed' AND t.started_at>=datetime(?1,'-30 days') AND t.started_at<?1")?;
    let mut rows = q.query([end])?;
    while let Some(r) = rows.next()? {
        delivered
            .entry(r.get(0)?)
            .or_default()
            .push((r.get(1)?, r.get(2)?, r.get(3)?));
    }
    let mut history = db.prepare(
        "SELECT t.id FROM turns t LEFT JOIN jobs j ON j.turn=t.id
        WHERE t.workspace_id=-1 AND t.status='completed' AND t.id<?1
        AND t.finished_at<=(SELECT started_at FROM turns WHERE id=?1)
        AND NOT(coalesce(j.scheduled,0)=1 AND trim(t.output)='NOTHING')
        ORDER BY t.id DESC LIMIT 20",
    )?;
    let mut source = db.prepare("SELECT prompt||char(10)||output FROM evidence WHERE id=?")?;
    let mut texts = BTreeMap::new();
    let mut samples = Vec::new();
    for (id, delivered) in delivered {
        let recent = history
            .query_map([id], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for &key in recent.iter().chain(delivered.iter().map(|x| &x.0)) {
            if let std::collections::btree_map::Entry::Vacant(e) = texts.entry(key) {
                e.insert(source.query_row([key], |r| r.get::<_, String>(0))?);
            }
        }
        samples.push(Sample { recent, delivered });
    }
    Ok(Replay {
        usage,
        texts,
        samples,
    })
}
impl Replay {
    fn summary(self) -> Value {
        let mut sizes = BTreeMap::new();
        for (id, text) in self.texts {
            sizes.insert(
                id,
                tiktoken_rs::o200k_base_singleton().count_ordinary(&text),
            );
        }
        let mut total = 0;
        let mut pairs = 0;
        let mut cites = 0;
        let mut older = 0;
        let mut old_cited = 0;
        let windows = [2, 5, 10, 20];
        let mut baseline = [0usize; 4];
        for s in &self.samples {
            let outside = |id: &i64| s.recent.len() >= 10 && *id < s.recent[9];
            let mut has_old = false;
            let mut cited_old = false;
            for (id, cited, eligible) in &s.delivered {
                total += sizes[id];
                pairs += 1;
                cites += usize::from(*cited);
                if *eligible && outside(id) {
                    has_old = true;
                    cited_old |= *cited;
                }
            }
            older += usize::from(has_old);
            old_cited += usize::from(cited_old);
            for (index, n) in windows.iter().enumerate() {
                baseline[index] += s.recent.iter().take(*n).map(|id| sizes[id]).sum::<usize>();
            }
        }
        json!({"usage":self.usage,"samples":self.samples.len(),"pairs":pairs,"cites":cites,
            "older":older,"old_cited":old_cited,"tokens":total,"windows":windows,"baseline":baseline})
    }
}

pub async fn report(State(app): State<Shared>) -> Api {
    tokio::task::spawn_blocking(move || {
        let (data, removed) = {
            let db = app.db()?;
            let end: String = db.query_row("SELECT datetime('now')", [], |r| r.get(0))?;
            let removed: Option<i64> = db.query_row(
                "SELECT sum(removed) FROM source_sweeps WHERE recorded>=datetime(?,'-30 days')",
                [&end],
                |r| r.get(0),
            )?;
            (collect_data(&db, &end)?, removed)
        };
        let mut result = data.summary();
        result["removed"] = json!(removed);
        Ok(Json(result))
    })
    .await
    .map_err(|_| invalid("Metrics unavailable"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an explicitly selected read-only SQLite snapshot"]
    fn replay_snapshot() {
        let db = Connection::open_with_flags(
            env::var("DOOM_REPLAY_DB").unwrap(),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        db.execute_batch("BEGIN").unwrap();
        println!(
            "{}",
            collect_data(&db, &env::var("DOOM_REPLAY_END").unwrap())
                .unwrap()
                .summary()
        );
    }
}

#[cfg(test)]
#[test]
fn replay_counts_only_eligible_history() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("schema.sql")).unwrap();
    db.execute_batch(include_str!("memory.sql")).unwrap();
    db.execute_batch("INSERT INTO bots VALUES(-1,'Doom','Orchestrator','','.');
    INSERT INTO workspaces VALUES(-1,-1,'Doom',1);
    INSERT INTO turns(id,workspace_id,prompt,model,started_at) VALUES(1,-1,'hello','test','2026-01-01'),(2,-1,'later','test','2026-01-02'),(3,-1,'ask','test','2026-01-03');
    UPDATE turns SET status='completed',finished_at=CASE WHEN id=2 THEN '2026-01-04' ELSE started_at END;
    INSERT INTO answer_sources VALUES(3,1,1);").unwrap();
    let m = collect_data(&db, "2026-01-05").unwrap().summary();
    assert_eq!(m["samples"], 1);
    assert_eq!(m["cites"], 1);
    assert_eq!(m["tokens"], m["baseline"][2]);
    assert_eq!(m["usage"]["measured"], 0);
    assert_eq!(
        collect_data(&db, "2026-03-01").unwrap().summary()["samples"],
        0
    );
}

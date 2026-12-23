use super::*;

pub fn rows(db: &Connection, sql: &str, args: impl Params) -> Result<Vec<Value>, Error> {
    let mut q = db.prepare(sql)?;
    let result = q
        .query_map(args, |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    result
        .iter()
        .map(|s| serde_json::from_str(s).map_err(|_| invalid("Invalid stored record")))
        .collect()
}

pub fn field<'a>(v: &'a Value, name: &str, max: usize) -> Result<&'a str, Error> {
    v[name]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= max)
        .ok_or_else(|| invalid("Missing or invalid text field"))
}

pub fn core(db: &Connection, bot: i64) -> Result<Vec<Value>, Error> {
    rows(db,"SELECT record FROM memory_records JOIN memory USING(key) WHERE archived=0 AND kind IN ('rule','preference','schedule','procedure','open') AND (scope IS NULL OR scope=?1) AND (valid_until IS NULL OR date(valid_until)>=date('now','localtime')) ORDER BY key",[bot])
}

// The serialized UTF-8 byte count is a conservative ceiling for text tokens.
// Images and protocol framing are accounted for by the provider separately.
pub const CONTEXT_BYTES: usize = 65_536;

pub fn doom_context(
    db: &Connection,
    prompt: &str,
    base: &str,
) -> Result<(String, Vec<Value>), Error> {
    doom_context_impl(db, prompt, base, None)
}

pub fn doom_context_with_attachment(
    db: &Connection,
    prompt: &str,
    base: &str,
    attachment: &Value,
) -> Result<(String, Vec<Value>), Error> {
    doom_context_impl(db, prompt, base, Some(attachment))
}

fn doom_context_impl(
    db: &Connection,
    prompt: &str,
    base: &str,
    attachment: Option<&Value>,
) -> Result<(String, Vec<Value>), Error> {
    let recent = rows(db,"SELECT json_object('id',id,'user',prompt,'assistant',output,'assigned_bot',(SELECT w.bot_id FROM jobs j JOIN turns child ON child.id=j.turn JOIN workspaces w ON w.id=child.workspace_id WHERE j.parent=recent.id ORDER BY child.id DESC LIMIT 1)) FROM (SELECT * FROM turns WHERE workspace_id=-1 AND status='completed' AND NOT EXISTS(SELECT 1 FROM jobs WHERE turn=turns.id AND scheduled=1 AND trim(output)='NOTHING') ORDER BY id DESC LIMIT 2) recent ORDER BY id",[])?;
    let rules = rows(db,"SELECT record FROM memory_records JOIN memory USING(key) WHERE archived=0 AND (scope IS NULL OR scope=-1) AND (valid_until IS NULL OR date(valid_until)>=date('now','localtime')) AND (kind='rule' OR (locked=1 AND kind IN ('preference','schedule','procedure','open'))) ORDER BY key",[])?;
    let depth = crate::model_settings::search_depth(db)?;
    let instructions = format!("{base}\nActive mandatory memory: {}\nUse recent turns and attachments to interpret the request. When historical evidence is needed, choose a focused term and call memory_search with expand=false. If evidence is insufficient, use up to {depth} additional keyword expansion rounds. For each round choose one new synonym or closely related expression for the preceding term that still fits the original intent. Skip repeated queries and stop once evidence is sufficient. Open relevant source IDs for details. Graph traversal is separate from keyword expansion.", json!(rules));
    let mut context = recent;
    context.extend(attachment.cloned());
    context.push(json!({"role":"user","content":prompt}));
    if instructions.len() + json!(context).to_string().len() > CONTEXT_BYTES {
        return Err(invalid("Mandatory context exceeds the context budget"));
    }
    Ok((instructions, context))
}

pub fn record_recall(db: &Connection, turn: Option<i64>, context: &[Value]) -> Result<(), Error> {
    let mut used = std::collections::BTreeSet::new();
    for row in context {
        if row.get("assistant").is_some() {
            if let Some(id) = row["id"].as_i64() {
                used.insert(("source", id.to_string()));
            }
        }
    }
    for item in context
        .iter()
        .filter_map(|v| v.get("recalled"))
        .filter_map(Value::as_array)
        .flatten()
    {
        let mut keys = Vec::new();
        if let Some(key) = item["memory"]["key"].as_str() {
            keys.push(("memory", key.to_owned()));
        }
        if let Some(id) = item["evidence"]["source"].as_i64() {
            keys.push(("source", id.to_string()));
        }
        if let Some(id) = item["original"]["source"].as_i64() {
            keys.push(("source", id.to_string()));
        }
        for edge in item["original_links"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(item.get("original_link"))
        {
            if let Some(id) = edge["source"].as_i64() {
                keys.push(("source", id.to_string()));
            }
        }
        if let Some(relations) = item["relations"].as_array() {
            for relation in relations {
                if let Some(key) = relation["memory"]["key"].as_str() {
                    keys.push(("memory", key.to_owned()));
                }
                if let Some(id) = relation["evidence"]["source"].as_i64() {
                    keys.push(("source", id.to_string()));
                }
            }
        }
        used.extend(keys);
    }
    let tx = db.unchecked_transaction()?;
    for (kind, key) in used {
        if kind == "source" {
            if let Some(turn) = turn {
                tx.execute("INSERT OR IGNORE INTO active_source_reads SELECT t.id,e.id FROM turns t,evidence e WHERE t.id=? AND t.status='running' AND e.id=?",params![turn,key])?;
            }
            continue;
        }
        tx.execute("INSERT INTO recall_usage(kind,item,recalled_at) VALUES(?,?,unixepoch()) ON CONFLICT(kind,item) DO UPDATE SET recalled_at=excluded.recalled_at",params![kind,key])?;
    }
    tx.commit()?;
    Ok(())
}

pub fn record_source_open(db: &Connection, id: i64) -> Result<(), Error> {
    db.execute("UPDATE source_stats SET uses=uses+1, accessed=unixepoch() WHERE id=? AND (accessed IS NULL OR accessed<=unixepoch()-60)", [id])?;
    Ok(())
}

pub fn archive_expired(db: &Connection) -> Result<(), Error> {
    db.execute("UPDATE memory SET archived=1,updated_at=CURRENT_TIMESTAMP WHERE archived=0 AND locked=0 AND valid_until<date('now','localtime')",[])?;
    Ok(())
}

pub fn put(db: &Connection, v: &Value, manual: bool) -> Result<Value, Error> {
    let key = field(v, "key", 160)?;
    let kind = field(v, "kind", 20)?;
    if ![
        "rule",
        "preference",
        "schedule",
        "procedure",
        "open",
        "closed",
        "report",
        "log",
    ]
    .contains(&kind)
    {
        return Err(invalid("Unknown memory kind"));
    }
    let locked: Option<bool> = db
        .query_row("SELECT locked FROM memory WHERE key=?", [key], |r| r.get(0))
        .optional()?;
    if locked == Some(true) && !manual {
        return Err(conflict("Memory is locked"));
    }
    let title = field(v, "title", 200)?;
    let body = field(v, "body", 12000)?;
    let source = v["source"].as_i64();
    if let Some(id) = source {
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM evidence WHERE id=?)",
            [id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(missing());
        }
    }
    let until = v["until"].as_str();
    if let Some(date) = until {
        if !db.query_row("SELECT coalesce(date(?1)=?1,0)", [date], |r| {
            r.get::<_, bool>(0)
        })? {
            return Err(invalid("Use YYYY-MM-DD"));
        }
    }
    let tx = db.unchecked_transaction()?;
    tx.execute("INSERT INTO memory(key,kind,title,body,tags,locked,scope,valid_until,source_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
      ON CONFLICT(key) DO UPDATE SET kind=excluded.kind,title=excluded.title,body=excluded.body,tags=excluded.tags,locked=excluded.locked,scope=excluded.scope,valid_until=excluded.valid_until,source_id=excluded.source_id,updated_at=CURRENT_TIMESTAMP",
      params![key,kind,title,body,v["tags"].as_str().unwrap_or(""),v["locked"].as_bool().unwrap_or(false),v["bot"].as_i64(),until,source])?;
    archive_expired(&tx)?;
    tx.commit()?;
    Ok(json!({"key":key}))
}

// Expand only the supplied seeds. Keep the persisted direction even when
// traversing an incoming edge.
fn original_neighbors(db: &Connection, seed: i64) -> Result<Vec<Value>, Error> {
    rows(
        db,
        "SELECT json_object('src',l.src,'dst',l.dst,'relation',l.relation,'evidence_id',l.source,
        'source',e.id,'prompt',substr(e.prompt,1,3000),'output',substr(e.output,1,6000),
        'truncated',length(e.prompt)>3000 OR length(e.output)>6000,'topic',e.topic)
        FROM evidence_links l JOIN evidence e ON e.id=CASE WHEN l.src=?1 THEN l.dst ELSE l.src END
        WHERE l.src=?1 OR l.dst=?1 ORDER BY l.relation='resumes' DESC,l.src=?1 DESC,e.id LIMIT 8",
        [seed],
    )
}

pub(crate) fn original_matches(
    db: &Connection,
    query: &str,
    limit: i64,
    ids_only: bool,
) -> Result<Vec<Value>, Error> {
    let find = |terms: Vec<String>| {
        if terms.is_empty() {
            return Ok(vec![]);
        }
        let expression = terms
            .into_iter()
            .map(|w| format!("\"{}\"", w.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" OR ");
        let sql = if ids_only {
            "SELECT json_object('source',e.id) FROM evidence_fts JOIN evidence e ON e.id=evidence_fts.rowid WHERE evidence_fts MATCH ? ORDER BY rank,e.id LIMIT ?"
        } else {
            "SELECT json_object('source',e.id,'topic',topic,'bot',bot,'prompt',substr(e.prompt,1,3000),'output',substr(e.output,1,6000),'time',recorded,'truncated',length(e.prompt)>3000 OR length(e.output)>6000) FROM evidence_fts JOIN evidence e ON e.id=evidence_fts.rowid WHERE evidence_fts MATCH ? ORDER BY rank,e.id LIMIT ?"
        };
        rows(db, sql, params![expression, limit])
    };
    let words: Vec<_> = query.split_whitespace().take(32).collect();
    let direct = find(words.iter().map(|w| (*w).to_owned()).collect())?;
    if !direct.is_empty() {
        return Ok(direct);
    }
    // FTS treats Korean compounds as single tokens. Try two-syllable
    // fragments when the whole search terms produced no hits.
    let fragments = words
        .iter()
        .flat_map(|word| {
            let chars: Vec<char> = word.chars().collect();
            chars
                .windows(2)
                .filter(|pair| pair.iter().all(|c| ('가'..='힣').contains(c)))
                .map(|pair| pair.iter().collect::<String>())
                .collect::<Vec<_>>()
        })
        .collect::<std::collections::BTreeSet<_>>();
    find(fragments.into_iter().take(64).collect())
}

pub fn search(db: &Connection, v: &Value) -> Result<Value, Error> {
    let q = field(v, "query", 300)?;
    let memories=rows(db,"SELECT record FROM memory_records JOIN memory USING(key) WHERE archived=0 AND instr(lower(key||' '||title||' '||body||' '||tags),lower(?))>0 ORDER BY updated_at DESC LIMIT 20",[q])?;
    let originals = original_matches(db, q, 5, false)?;
    let mut original_links = Vec::new();
    if v["expand"].as_bool().unwrap_or(true) {
        for seed in originals
            .iter()
            .chain(&memories)
            .filter_map(|item| item["source"].as_i64())
            .collect::<std::collections::BTreeSet<_>>()
        {
            for edge in original_neighbors(db, seed)? {
                if !original_links.contains(&edge) {
                    original_links.push(edge);
                }
            }
        }
        original_links.sort_by_key(|edge| {
            (
                edge["relation"] != "resumes",
                edge["src"].as_i64(),
                edge["dst"].as_i64(),
                edge["source"].as_i64(),
            )
        });
        original_links.truncate(20);
    }
    let related = if v["expand"].as_bool().unwrap_or(true) {
        rows(db,"SELECT json_object('from',l.src,'relation',l.relation,'memory',json(r.record),'source',l.source) FROM memory_relations l JOIN memory_records r ON r.key=l.dst JOIN memory m ON m.key=l.src JOIN memory d ON d.key=l.dst WHERE m.archived=0 AND d.archived=0 AND instr(lower(m.key||' '||m.title||' '||m.body||' '||m.tags),lower(?))>0 LIMIT 10",[q])?
    } else {
        vec![]
    };
    Ok(
        json!({"memory":memories,"originals":originals,"related":related,"original_links":original_links}),
    )
}

fn source_nodes(db: &Connection) -> Result<Vec<Value>, Error> {
    let mut nodes=rows(db,"WITH degree AS (
        SELECT id,count(*) AS n FROM (SELECT src AS id FROM evidence_links WHERE relation='resumes' UNION ALL SELECT dst FROM evidence_links WHERE relation='resumes') GROUP BY id
    ) SELECT json_object('id',e.id,'topic',e.topic,'prompt',substr(e.prompt,1,100),'bot',e.bot,'bot_name',b.name,
        'uses',s.uses,'peak',max(s.uses) OVER (), 'degree',coalesce(d.n,0),'age',c.turns-s.born,
        'days',max(0,unixepoch()-coalesce(s.accessed,unixepoch(e.recorded),unixepoch()))/86400.0)
        FROM evidence e JOIN source_stats s USING(id) CROSS JOIN source_clock c LEFT JOIN degree d ON d.id=e.id
        LEFT JOIN bots b ON b.id=e.bot ORDER BY e.workspace,e.id",[])?;
    for n in &mut nodes {
        let val = |key: &str| n[key].as_f64().unwrap();
        let recency = (-val("days") / 5.0).exp2();
        let frequency = val("uses").ln_1p() / (2.0 + val("peak")).ln();
        let connections = (val("degree").ln_1p() / 11_f64.ln()).min(1.0);
        let score = recency * (0.35 + 0.25 * frequency + 0.20 * connections)
            + 0.20 * (-val("age") / 200.0).exp2();
        n["score"] = json!(score);
    }
    Ok(nodes)
}

pub fn sweep_sources(db: &Connection) -> Result<(), Error> {
    let tx = db.unchecked_transaction()?;
    // Defer while tasks can still deliver pending context or refer to a parent.
    let due:bool=tx.query_row("SELECT turns/400>swept/400 AND NOT EXISTS(SELECT 1 FROM turns WHERE status IN ('queued','running')) FROM source_clock",[],|r|r.get(0))?;
    if due {
        let mut removed = 0;
        for node in source_nodes(&tx)? {
            if node["score"].as_f64().unwrap() >= 0.10 {
                continue;
            }
            let id = node["id"].as_i64().unwrap();
            removed += 1;
            for sql in [
                "DELETE FROM evidence_links WHERE src=?1 OR dst=?1 OR source=?1",
                "UPDATE memory_links SET source=NULL WHERE source=?",
                "UPDATE memory SET source_id=NULL WHERE source_id=?",
                "UPDATE experiments SET source=NULL WHERE source=?",
                "DELETE FROM recall_usage WHERE kind='source' AND item=CAST(? AS TEXT)",
                "DELETE FROM evidence_fts WHERE rowid=?",
                "UPDATE sessions SET cli_id=NULL WHERE workspace_id=(SELECT workspace_id FROM turns WHERE id=?)",
                "UPDATE sessions SET last_result=NULL WHERE workspace_id=(SELECT workspace_id FROM turns WHERE id=?1) AND last_result=(SELECT output FROM turns WHERE id=?1)",
                "DELETE FROM turns WHERE id=?",
                "DELETE FROM evidence WHERE id=?",
            ] { tx.execute(sql,[id])?; }
        }
        tx.execute("INSERT INTO source_sweeps(removed) VALUES(?)", [removed])?;
        tx.execute("UPDATE source_clock SET swept=turns/400*400", [])?;
    }
    tx.commit()?;
    Ok(())
}

pub fn snapshot(db: &Connection) -> Result<Value, Error> {
    Ok(json!({
      "runs":rows(db,"SELECT json_object('turn',t.id,'parent',j.parent,'task',substr(t.prompt,1,160),'topic',w.title,'bot',b.name,'model',t.model,'status',t.status,'input',t.input_tokens,'output',t.output_tokens,'cached',t.cached_tokens,'ms',t.duration_ms) FROM turns t JOIN workspaces w ON w.id=t.workspace_id JOIN bots b ON b.id=w.bot_id LEFT JOIN jobs j ON j.turn=t.id ORDER BY t.id DESC LIMIT 200",[])?,
      "metrics":rows(db,"SELECT json_object('task',task,'model',model,'requests',requests,'tokens',tokens,'time',recorded) FROM development_usage ORDER BY id DESC",[])?,
      "experiments":rows(db,"SELECT json_object('query',query,'budget',budget,'source',source,'plain',plain,'expanded',expanded,'details',json(details)) FROM experiments ORDER BY id DESC",[])?,
      "sessions":rows(db,"SELECT json_object('workspace',w.id,'bot',b.name,'topic',w.title,'cli',cli_id,'status',s.status,'start',s.started_at,'end',s.finished_at,'result',substr(last_result,1,300)) FROM sessions s JOIN workspaces w ON w.id=s.workspace_id JOIN bots b ON b.id=w.bot_id ORDER BY w.id DESC",[])?,
      "memory":rows(db,"SELECT record FROM memory_records ORDER BY key",[])?,
      "relations":rows(db,"SELECT json_object('src',src,'dst',dst,'relation',relation,'source',source,'derived',derived) FROM (SELECT src,dst,relation,source,0 AS derived FROM memory_links UNION ALL SELECT a.key,b.key,'same_source',a.source_id,1 FROM memory a JOIN memory b ON a.source_id=b.source_id AND a.key<b.key WHERE a.archived=0 AND b.archived=0 AND a.scope IS b.scope) ORDER BY src,dst,relation,derived",[])?,
      "original_nodes":source_nodes(db)?,
      "original_edges":rows(db,"SELECT json_object('src',src,'dst',dst,'relation',relation,'source',source) FROM original_graph_edges ORDER BY src,dst,relation",[])?,
      "schedules":rows(db,"SELECT json_object('id',id,'timing',timing,'prompt',prompt,'next_at',next_at) FROM schedules ORDER BY next_at",[])?
    }))
}

pub fn compare(db: &Connection, v: &Value) -> Result<Value, Error> {
    let query = field(v, "query", 300)?;
    let source = v["source"]
        .as_i64()
        .ok_or_else(|| invalid("Missing expected source"))?;
    let budget = v["budget"]
        .as_u64()
        .filter(|b| (1..=32000).contains(b))
        .ok_or_else(|| invalid("Invalid evidence budget"))? as usize;
    let results = search(db, &json!({"query":query,"expand":true}))?;
    let originals = results["originals"].as_array().unwrap();
    let mut expanded = results["original_links"].as_array().unwrap().clone();
    for link in results["related"].as_array().unwrap() {
        for id in [link["source"].as_i64(), link["memory"]["source"].as_i64()]
            .into_iter()
            .flatten()
        {
            expanded.extend(rows(db,"SELECT json_object('source',id,'prompt',prompt,'output',output) FROM evidence WHERE id=?",[id])?);
        }
    }
    let decision = field(v, "decision", 2000)?;
    // For byte-level BPE each text token covers at least one byte. A byte cap
    // enforces the same conservative token ceiling without a model tokenizer.
    let select = |items: Vec<&Value>| {
        let mut remaining = budget;
        let mut records = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut hit = false;
        for item in items {
            let Some(id) = item["source"].as_i64() else {
                continue;
            };
            if remaining == 0 || !seen.insert(id) {
                continue;
            }
            let text = format!(
                "{}\n{}",
                item["prompt"].as_str().unwrap_or(""),
                item["output"].as_str().unwrap_or("")
            );
            let mut end = remaining.min(text.len());
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            let excerpt = &text[..end];
            remaining -= end;
            hit |= id == source && excerpt.contains(decision);
            records.push(json!({"source":id,"excerpt":excerpt}));
        }
        (records, hit)
    };
    let (plain, plain_hit) = select(originals.iter().collect());
    let (linked, expanded_hit) = select(expanded.iter().chain(originals).collect());
    let details =
        json!({"budget_unit":"utf8_bytes","decision":decision,"original":plain,"expanded":linked});
    db.execute(
        "INSERT INTO experiments(query,source,budget,plain,expanded,details) VALUES(?,?,?,?,?,?)",
        params![
            query,
            source,
            budget as i64,
            plain_hit,
            expanded_hit,
            details.to_string()
        ],
    )?;
    Ok(details)
}

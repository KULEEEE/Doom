use super::*;

pub fn active(db: &Connection) -> Result<Vec<Value>, Error> {
    store::rows(
        db,
        "SELECT json_object('turn',t.id,'parent',j.parent,'bot',b.id,
        'name',b.name,'task',substr(t.prompt,1,500),'status',t.status,'question',s.question,
        'pending',s.pending<>'','latest',substr(t.output,-500))
        FROM task_supervision s JOIN turns t ON t.id=s.turn JOIN jobs j ON j.turn=t.id
        JOIN workspaces w ON w.id=t.workspace_id JOIN bots b ON b.id=w.bot_id
        WHERE t.status IN ('running','queued') ORDER BY t.id",
        [],
    )
}

pub fn direct(db: &Connection, turn: i64, message: &str) -> Result<Value, Error> {
    let changed = db.execute(
        "UPDATE task_supervision SET
        pending=CASE WHEN pending='' THEN ?2 ELSE pending||char(10)||?2 END,
        history=CASE WHEN history='' THEN ?2 ELSE history||char(10)||?2 END, question=NULL
        WHERE turn=?1 AND length(pending)+length(?2)<=24000
        AND EXISTS(SELECT 1 FROM turns WHERE id=?1 AND status IN ('running','queued'))",
        params![turn, message],
    )?;
    if changed == 0 {
        return Err(conflict("Task ended or pending instructions too long"));
    }
    Ok(json!({"turn":turn,"queued_for_next_checkpoint":true}))
}

// Called under the application's database lock, also held when finalizing a turn.
pub fn take(db: &Connection, id: i64) -> Result<Option<String>, Error> {
    let message = db
        .query_row(
            "SELECT pending FROM task_supervision WHERE turn=? AND pending<>''",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    if message.is_some() {
        db.execute("UPDATE task_supervision SET pending='' WHERE turn=?", [id])?;
    }
    Ok(message)
}

pub fn question(text: &str) -> Option<&str> {
    text.trim()
        .lines()
        .last()?
        .trim()
        .strip_prefix("DOOM_ASK:")
        .map(str::trim)
        .filter(|q| !q.is_empty() && q.chars().count() <= 1500)
}

// Explicit replies bypass model routing, including when several workers are waiting.
pub fn answer(db: &mut Connection, prompt: &str, language: &str) -> Result<Option<i64>, Error> {
    let Some((id, body)) = prompt
        .strip_prefix("/reply ")
        .and_then(|s| s.split_once(' '))
    else {
        return Ok(None);
    };
    let turn = id
        .parse::<i64>()
        .map_err(|_| invalid("Invalid task number"))?;
    let tx = db.transaction()?;
    let waiting: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM task_supervision WHERE turn=? AND question IS NOT NULL)",
        [turn],
        |row| row.get(0),
    )?;
    if !waiting || body.trim().is_empty() {
        return Err(conflict(if language == "English" {
            "No pending question or empty answer"
        } else {
            "답변 대기 중인 질문과 내용을 확인해 줘"
        }));
    }
    direct(&tx, turn, body.trim())?;
    let confirmation = if language == "English" {
        "Answer sent."
    } else {
        "둠이 답을 전달했어."
    };
    tx.execute(
        "INSERT INTO turns(workspace_id,prompt,output,status,model,finished_at)
        VALUES(-1,?,?,'completed','Doom',CURRENT_TIMESTAMP)",
        params![format!("#{turn} · {}", body.trim()), confirmation],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_instructions_are_ordered_isolated_and_consumed_once() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE turns(id INTEGER PRIMARY KEY,status TEXT);
            CREATE TABLE task_supervision(turn INTEGER PRIMARY KEY, pending TEXT DEFAULT '', history TEXT DEFAULT '', question TEXT);
            INSERT INTO turns VALUES(1,'queued'),(2,'running'),(3,'stopped');
            INSERT INTO task_supervision(turn) VALUES(1),(2),(3);").unwrap();
        direct(&db, 1, "first").unwrap();
        direct(&db, 1, "second").unwrap();
        direct(&db, 2, "other").unwrap();
        assert!(direct(&db, 3, "late").is_err());
        assert_eq!(take(&db, 2).unwrap().as_deref(), Some("other"));
        assert_eq!(take(&db, 1).unwrap().as_deref(), Some("first\nsecond"));
        assert!(take(&db, 1).unwrap().is_none());
    }
}

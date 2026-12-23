use super::*;

// Keep originals out of the index response. A delegated result can also appear in its parent.
const ACTIVE: &str = "EXISTS(SELECT 1 FROM turns busy
 WHERE busy.status IN ('running','queued') AND busy.id IN
 (file.turn,(SELECT parent FROM jobs WHERE turn=file.turn)))";

pub async fn list(State(app): State<Shared>) -> Api {
    let db = app.db()?;
    let sql = format!(
        "WITH file AS (
        SELECT 'attachment' source,id,turn,name,mime,length(original) size FROM attachments
        UNION ALL SELECT 'generated',id,turn,NULL,mime,length(original) FROM generated_images
    ) SELECT file.source,file.id,file.turn,file.name,file.mime,file.size,
        t.started_at,b.name,w.title,j.parent,{ACTIVE}
        FROM file JOIN turns t ON t.id=file.turn JOIN workspaces w ON w.id=t.workspace_id
        JOIN bots b ON b.id=w.bot_id LEFT JOIN jobs j ON j.turn=t.id
        ORDER BY file.turn DESC,file.source,file.id DESC"
    );
    collect(&db, &sql, [], |r| {
        Ok(json!({
            "source":r.get::<_,String>(0)?, "id":r.get::<_,i64>(1)?, "turn":r.get::<_,i64>(2)?,
            "name":r.get::<_,Option<String>>(3)?, "mime":r.get::<_,String>(4)?, "size":r.get::<_,i64>(5)?,
            "date":r.get::<_,String>(6)?, "bot":r.get::<_,String>(7)?, "workspace":r.get::<_,String>(8)?,
            "parent":r.get::<_,Option<i64>>(9)?, "busy":r.get::<_,bool>(10)?
        }))
    })
}

pub async fn remove(
    State(app): State<Shared>,
    Path((source, turn, id)): Path<(String, i64, i64)>,
) -> Api {
    delete_one(&*app.db()?, &source, turn, id)?;
    Ok(Json(json!({"deleted":true})))
}

#[derive(Deserialize)]
pub struct FileKey {
    source: String,
    turn: i64,
    id: i64,
}

pub async fn remove_many(State(app): State<Shared>, Json(files): Json<Vec<FileKey>>) -> Api {
    if files.is_empty() {
        return Err(invalid("No files selected"));
    }
    let mut db = app.db()?;
    let tx = db.transaction()?;
    for file in &files {
        delete_one(&tx, &file.source, file.turn, file.id)?;
    }
    tx.commit()?;
    Ok(Json(json!({"deleted":files.len()})))
}

fn delete_one(db: &Connection, source: &str, turn: i64, id: i64) -> Result<(), Error> {
    let table = match source {
        "attachment" => "attachments",
        "generated" => "generated_images",
        _ => return Err(missing()),
    };
    // SQLite may reuse the highest deleted rowid. Match its original turn as well.
    let sql =
        format!("DELETE FROM {table} AS file WHERE file.id=? AND file.turn=? AND NOT {ACTIVE}");
    if db.prepare_cached(&sql)?.execute(params![id, turn])? != 1 {
        return Err(conflict(
            "작업 중이거나 파일이 변경됐습니다. / Task active or file changed.",
        ));
    }
    Ok(())
}

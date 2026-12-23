CREATE TABLE IF NOT EXISTS sessions (
 workspace_id INTEGER PRIMARY KEY REFERENCES workspaces ON DELETE CASCADE,
 cli_id TEXT, status TEXT NOT NULL DEFAULT 'idle', started_at TEXT, finished_at TEXT, last_result TEXT
);
INSERT OR IGNORE INTO sessions(workspace_id,status,started_at,finished_at,last_result)
 SELECT w.id,coalesce(t.status,'idle'),t.started_at,t.finished_at,t.output FROM workspaces w
 LEFT JOIN turns t ON t.id=(SELECT max(id) FROM turns WHERE workspace_id=w.id);
CREATE TRIGGER IF NOT EXISTS open_session AFTER INSERT ON workspaces BEGIN
 INSERT INTO sessions(workspace_id) VALUES(NEW.id);
END;
DROP TRIGGER IF EXISTS start_session;
CREATE TRIGGER start_session AFTER INSERT ON turns WHEN NEW.status='running' BEGIN
 UPDATE sessions SET status='running',started_at=NEW.started_at,finished_at=NULL WHERE workspace_id=NEW.workspace_id;
END;
DROP TRIGGER IF EXISTS finish_session;
CREATE TRIGGER finish_session AFTER UPDATE OF status ON turns
WHEN NOT EXISTS(SELECT 1 FROM turns WHERE workspace_id=NEW.workspace_id AND id<>NEW.id AND status='running') BEGIN
 UPDATE sessions SET status=NEW.status,started_at=NEW.started_at,finished_at=NEW.finished_at,last_result=CASE WHEN NEW.status='running' THEN last_result ELSE NEW.output END WHERE workspace_id=NEW.workspace_id;
END;
CREATE TABLE IF NOT EXISTS memory (
 key TEXT PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, tags TEXT NOT NULL,
 locked INTEGER NOT NULL, archived INTEGER NOT NULL DEFAULT 0, scope INTEGER, valid_until TEXT,
 source_id INTEGER, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS memory_history (
 id INTEGER PRIMARY KEY, key TEXT NOT NULL, snapshot TEXT NOT NULL, changed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS recall_usage (
 kind TEXT NOT NULL, item TEXT NOT NULL, recalled_at INTEGER NOT NULL,
 PRIMARY KEY(kind,item)
);
CREATE VIEW IF NOT EXISTS memory_records AS SELECT key,json_object('key',key,'kind',kind,'title',title,'body',body,
 'tags',tags,'locked',locked,'archived',archived,'bot',scope,'until',valid_until,'source',source_id,'updated',updated_at) AS record FROM memory;
CREATE TRIGGER IF NOT EXISTS memory_insert AFTER INSERT ON memory BEGIN
 INSERT INTO memory_history(key,snapshot) SELECT key,record FROM memory_records WHERE key=NEW.key;
END;
CREATE TRIGGER IF NOT EXISTS memory_update AFTER UPDATE ON memory BEGIN
 INSERT INTO memory_history(key,snapshot) SELECT key,record FROM memory_records WHERE key=NEW.key;
END;
CREATE TABLE IF NOT EXISTS evidence (
 id INTEGER PRIMARY KEY, workspace INTEGER, bot INTEGER, topic TEXT, prompt TEXT, output TEXT, recorded TEXT
);
INSERT OR IGNORE INTO evidence SELECT t.id,w.id,w.bot_id,w.title,t.prompt,t.output,t.started_at FROM turns t JOIN workspaces w ON w.id=t.workspace_id WHERE t.status NOT IN ('running','queued');
CREATE VIRTUAL TABLE IF NOT EXISTS evidence_fts USING fts5(prompt,output,tokenize='unicode61');
INSERT INTO evidence_fts(rowid,prompt,output) SELECT id,prompt,output FROM evidence WHERE id NOT IN (SELECT rowid FROM evidence_fts);
DROP TRIGGER IF EXISTS capture_evidence;
CREATE TRIGGER capture_evidence AFTER UPDATE OF status ON turns WHEN NEW.status NOT IN ('running','queued') BEGIN
 INSERT INTO evidence SELECT NEW.id,id,bot_id,title,NEW.prompt,NEW.output,NEW.started_at FROM workspaces WHERE id=NEW.workspace_id
 ON CONFLICT(id) DO UPDATE SET output=excluded.output;
 INSERT OR REPLACE INTO evidence_fts(rowid,prompt,output) VALUES(NEW.id,NEW.prompt,NEW.output);
END;
CREATE TABLE IF NOT EXISTS memory_links (
 src TEXT REFERENCES memory(key), dst TEXT REFERENCES memory(key), relation TEXT, source INTEGER REFERENCES evidence(id),
 PRIMARY KEY(src,dst,relation)
);
CREATE TABLE IF NOT EXISTS schedules (
 id INTEGER PRIMARY KEY, timing TEXT NOT NULL, prompt TEXT NOT NULL, next_at INTEGER NOT NULL, language TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS jobs (
 turn INTEGER PRIMARY KEY REFERENCES turns ON DELETE CASCADE, parent INTEGER, files TEXT NOT NULL DEFAULT '[]', scheduled INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS jobs_by_parent ON jobs(parent);
CREATE TABLE IF NOT EXISTS development_usage(
 id INTEGER PRIMARY KEY, task TEXT NOT NULL, model TEXT NOT NULL, requests INTEGER, tokens INTEGER, recorded TEXT DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS experiments(
 id INTEGER PRIMARY KEY, query TEXT NOT NULL, source INTEGER REFERENCES evidence(id), budget INTEGER, plain INTEGER, expanded INTEGER, details TEXT, recorded TEXT DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS bot_permissions(
 bot INTEGER PRIMARY KEY REFERENCES bots ON DELETE CASCADE, writable INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS attachments(
 id INTEGER PRIMARY KEY, turn INTEGER NOT NULL REFERENCES turns ON DELETE CASCADE,
 name TEXT NOT NULL, mime TEXT NOT NULL, original BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS attachments_turn ON attachments(turn);
CREATE TABLE IF NOT EXISTS reply_files(
 attachment INTEGER PRIMARY KEY REFERENCES attachments ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS turn_activity(
 turn INTEGER NOT NULL REFERENCES turns ON DELETE CASCADE,
 item TEXT NOT NULL, tool TEXT NOT NULL, PRIMARY KEY(turn,item)
);
CREATE TRIGGER IF NOT EXISTS clear_turn_activity AFTER UPDATE OF status ON turns
WHEN NEW.status <> 'running' BEGIN DELETE FROM turn_activity WHERE turn=NEW.id; END;

CREATE INDEX IF NOT EXISTS memory_by_source ON memory(source_id) WHERE archived=0;
CREATE INDEX IF NOT EXISTS memory_due ON memory(valid_until) WHERE archived=0 AND locked=0;
CREATE VIEW IF NOT EXISTS memory_relations AS
 SELECT src,dst,relation,source FROM memory_links
 UNION ALL
 SELECT a.key,b.key,'same_source',a.source_id
 FROM memory a JOIN memory b ON a.source_id=b.source_id AND a.key<>b.key
 WHERE a.archived=0 AND b.archived=0 AND a.scope IS b.scope;

CREATE INDEX IF NOT EXISTS evidence_by_workspace ON evidence(workspace,id);
CREATE TABLE IF NOT EXISTS evidence_links (
 src INTEGER NOT NULL REFERENCES evidence(id),
 dst INTEGER NOT NULL REFERENCES evidence(id),
 relation TEXT NOT NULL CHECK(relation IN ('next_turn','resumes')),
 source INTEGER NOT NULL REFERENCES evidence(id),
 PRIMARY KEY(src,dst,relation),
 CHECK(src<dst)
);
CREATE INDEX IF NOT EXISTS evidence_links_by_destination ON evidence_links(dst);

-- Only explicit continuation requests at the start of the user prompt.
CREATE VIEW IF NOT EXISTS evidence_resume_links AS
 WITH requests AS (
   SELECT id,workspace,trim(prompt) AS request FROM evidence
 ), references_in_prompt AS (
   SELECT id,workspace,request,CASE
     WHEN request GLOB '기록 [0-9]*' THEN substr(request,length('기록 ')+1)
     WHEN request GLOB '원문 [0-9]*' THEN substr(request,length('원문 ')+1)
     WHEN lower(request) GLOB 'resume turn [0-9]*' THEN substr(request,length('resume turn ')+1)
     ELSE request
   END AS reference FROM requests
 )
 SELECT earlier.id AS src,later.id AS dst,'resumes' AS relation,later.id AS source
 FROM references_in_prompt later JOIN evidence earlier
 ON earlier.id=CAST(later.reference AS INTEGER) AND earlier.workspace=later.workspace AND earlier.id<later.id
 WHERE substr(later.reference,length(CAST(earlier.id AS TEXT))+1) GLOB '에서 멈춘 작업 재개*'
    OR substr(later.reference,length(CAST(earlier.id AS TEXT))+1) GLOB '에서 중단된 실제 변경*이어서*'
    OR substr(later.reference,length(CAST(earlier.id AS TEXT))+1) GLOB '에서 중단된 작업*이어서*'
    OR (lower(later.request) GLOB 'resume turn [0-9]*' AND substr(later.reference,length(CAST(earlier.id AS TEXT))+1,1) IN ('',' ','.',':',','));

INSERT OR IGNORE INTO evidence_links
 SELECT previous,id,'next_turn',id FROM (
   SELECT id,lag(id) OVER (PARTITION BY workspace ORDER BY id) AS previous
   FROM evidence WHERE workspace IS NOT NULL
 ) WHERE previous IS NOT NULL;
INSERT OR IGNORE INTO evidence_links SELECT * FROM evidence_resume_links;

-- Turns can finish out of order. Replace the edge that the arriving turn splits.
CREATE TRIGGER IF NOT EXISTS link_new_evidence AFTER INSERT ON evidence BEGIN
 DELETE FROM evidence_links WHERE relation='next_turn'
   AND src=(SELECT max(id) FROM evidence WHERE workspace=NEW.workspace AND id<NEW.id)
   AND dst=(SELECT min(id) FROM evidence WHERE workspace=NEW.workspace AND id>NEW.id);
 INSERT OR IGNORE INTO evidence_links
   SELECT max(id),NEW.id,'next_turn',NEW.id FROM evidence WHERE workspace=NEW.workspace AND id<NEW.id HAVING count(*)>0;
 INSERT OR IGNORE INTO evidence_links
   SELECT NEW.id,min(id),'next_turn',min(id) FROM evidence WHERE workspace=NEW.workspace AND id>NEW.id HAVING count(*)>0;
 INSERT OR IGNORE INTO evidence_links SELECT * FROM evidence_resume_links WHERE src=NEW.id OR dst=NEW.id;
END;

-- Administrator source pairs have their own monotonic completion clock.
CREATE TABLE IF NOT EXISTS source_clock (
 id INTEGER PRIMARY KEY CHECK(id=1), turns INTEGER NOT NULL, swept INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS source_stats (
 id INTEGER PRIMARY KEY REFERENCES evidence ON DELETE CASCADE,
 born INTEGER NOT NULL, uses INTEGER NOT NULL, accessed INTEGER
);
INSERT OR IGNORE INTO source_clock SELECT 1,count(*),count(*)/400*400 FROM evidence;
INSERT OR IGNORE INTO source_stats
 SELECT e.id,row_number() OVER (ORDER BY e.id),r.item IS NOT NULL,coalesce(r.recalled_at,CASE WHEN unixepoch(e.recorded) IS NULL THEN unixepoch() END)
 FROM evidence e LEFT JOIN recall_usage r ON r.kind='source' AND r.item=CAST(e.id AS TEXT);
CREATE TRIGGER IF NOT EXISTS source_created AFTER INSERT ON evidence BEGIN
 UPDATE source_clock SET turns=turns+1;
 INSERT INTO source_stats VALUES(NEW.id,(SELECT turns FROM source_clock),0,CASE WHEN unixepoch(NEW.recorded) IS NULL THEN unixepoch() END);
END;
-- One model invocation can receive a source in its prompt and then read it via MCP.
CREATE TABLE IF NOT EXISTS active_source_reads (
 turn INTEGER REFERENCES turns ON DELETE CASCADE, source INTEGER REFERENCES evidence ON DELETE CASCADE,
 PRIMARY KEY(turn,source)
);
-- The answer's evidence can be captured by another trigger in the same statement.
CREATE TABLE IF NOT EXISTS answer_sources (
 answer INTEGER NOT NULL REFERENCES evidence(id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED,
 source INTEGER NOT NULL REFERENCES evidence(id) ON DELETE CASCADE,
 cited INTEGER NOT NULL,
 PRIMARY KEY(answer,source)
);
CREATE INDEX IF NOT EXISTS answer_sources_by_source ON answer_sources(source);
CREATE VIEW IF NOT EXISTS original_graph_edges AS
 SELECT src,dst,relation,source FROM evidence_links
 UNION ALL
 SELECT source,answer,CASE WHEN cited THEN 'cited' ELSE 'delivered' END,answer FROM answer_sources;
DROP TRIGGER IF EXISTS finish_source_reads;
CREATE TRIGGER finish_source_reads AFTER UPDATE OF status ON turns
WHEN NEW.status NOT IN ('running','queued') BEGIN
 INSERT OR IGNORE INTO answer_sources
 SELECT NEW.id,source,(coalesce(NEW.output,'') || ' ') GLOB ('*#' || source || '[^0-9]*')
 FROM active_source_reads WHERE turn=NEW.id AND NEW.status='completed' AND source<>NEW.id;
 -- Count a delivered source once if its exact #ID occurs in the completed answer.
 UPDATE source_stats SET uses=uses+1, accessed=unixepoch()
 WHERE NEW.status='completed' AND id IN (
   SELECT source FROM active_source_reads WHERE turn=NEW.id
   AND (NEW.output || ' ') GLOB ('*#' || source || '[^0-9]*')
 );
 DELETE FROM active_source_reads WHERE turn=NEW.id;
END;

CREATE TABLE IF NOT EXISTS generated_images(
 id INTEGER PRIMARY KEY, turn INTEGER NOT NULL REFERENCES turns ON DELETE CASCADE,
 digest BLOB NOT NULL, mime TEXT NOT NULL, original BLOB NOT NULL, UNIQUE(turn,digest)
);

CREATE TABLE IF NOT EXISTS generated_image_previews(
 image_id INTEGER PRIMARY KEY REFERENCES generated_images ON DELETE CASCADE,
 mime TEXT NOT NULL, preview BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS task_supervision (
    turn INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
    question TEXT,
    pending TEXT NOT NULL DEFAULT '',
    history TEXT NOT NULL DEFAULT ''
);

-- Aggregate only. No deleted source text is retained.
CREATE TABLE IF NOT EXISTS source_sweeps (
 recorded TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, removed INTEGER NOT NULL
);

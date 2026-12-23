PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS doom_tone (id INTEGER PRIMARY KEY CHECK(id=1), tone TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS doom_search_settings (
  id INTEGER PRIMARY KEY CHECK(id=1),
  depth INTEGER NOT NULL CHECK(depth BETWEEN 0 AND 3)
);
INSERT OR IGNORE INTO doom_search_settings VALUES(1,1);
CREATE TABLE IF NOT EXISTS doom_profile (
  id INTEGER PRIMARY KEY CHECK(id=1),
  photo BLOB NOT NULL CHECK(length(photo) BETWEEN 4 AND 131072)
);
CREATE TABLE IF NOT EXISTS bots (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  role TEXT NOT NULL,
  persona TEXT NOT NULL,
  folder TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS bot_models (
  bot INTEGER PRIMARY KEY REFERENCES bots ON DELETE CASCADE,
  model TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS local_bot_endpoints (
  bot INTEGER PRIMARY KEY REFERENCES bots ON DELETE CASCADE,
  socket TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS local_bot_attachment_terms (
  bot INTEGER NOT NULL REFERENCES local_bot_endpoints ON DELETE CASCADE,
  term TEXT NOT NULL CHECK(length(trim(term)) > 0),
  PRIMARY KEY(bot,term)
);
CREATE TABLE IF NOT EXISTS workspaces (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  bot_id INTEGER NOT NULL REFERENCES bots ON DELETE CASCADE,
  title TEXT NOT NULL,
  open INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS turns (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  workspace_id INTEGER NOT NULL REFERENCES workspaces ON DELETE CASCADE,
  prompt TEXT NOT NULL,
  output TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'running',
  error TEXT,
  model TEXT NOT NULL,
  started_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  finished_at TEXT,
  duration_ms INTEGER,
  input_tokens INTEGER,
  output_tokens INTEGER,
  cached_tokens INTEGER
);
DROP INDEX IF EXISTS one_running_turn;
CREATE UNIQUE INDEX IF NOT EXISTS one_running_worker_turn
  ON turns(workspace_id) WHERE status='running' AND workspace_id<>-1;
CREATE INDEX IF NOT EXISTS turns_by_workspace ON turns(workspace_id, id);
CREATE TABLE IF NOT EXISTS model_requests (
  id INTEGER PRIMARY KEY,
  provider TEXT NOT NULL DEFAULT 'openai',
  model TEXT NOT NULL,
  started_at TEXT NOT NULL,
  status TEXT NOT NULL,
  duration_ms INTEGER,
  input_tokens INTEGER,
  output_tokens INTEGER,
  cached_tokens INTEGER
);
INSERT OR IGNORE INTO model_requests
  (id, model, started_at, status, duration_ms, input_tokens, output_tokens, cached_tokens)
  SELECT id, model, started_at, status, duration_ms, input_tokens, output_tokens, cached_tokens FROM turns WHERE status<>'queued' AND coalesce(error,'')<>'Cancelled before execution';
DROP TRIGGER IF EXISTS record_model_request;
CREATE TRIGGER record_model_request AFTER INSERT ON turns WHEN NEW.status='running'
BEGIN
  INSERT INTO model_requests (id, model, started_at, status)
    VALUES (NEW.id, NEW.model, NEW.started_at, NEW.status);
END;
CREATE TRIGGER IF NOT EXISTS finish_model_request
  AFTER UPDATE OF status, duration_ms, input_tokens, output_tokens, cached_tokens ON turns
BEGIN
  UPDATE model_requests SET status=NEW.status, duration_ms=NEW.duration_ms,
    input_tokens=NEW.input_tokens, output_tokens=NEW.output_tokens, cached_tokens=NEW.cached_tokens
    WHERE id=NEW.id;
END;

CREATE TRIGGER IF NOT EXISTS record_dequeued_request AFTER UPDATE OF status ON turns
WHEN OLD.status='queued' AND NEW.status='running' BEGIN
 INSERT INTO model_requests (id,model,started_at,status) VALUES(NEW.id,NEW.model,NEW.started_at,NEW.status);
END;

CREATE TRIGGER IF NOT EXISTS record_selected_provider AFTER INSERT ON model_requests
WHEN NEW.model LIKE '@%/%' BEGIN
  UPDATE model_requests SET provider=substr(NEW.model,2,instr(NEW.model,'/')-2) WHERE id=NEW.id;
END;

CREATE TABLE IF NOT EXISTS turn_viewers(id INTEGER PRIMARY KEY, turn INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE, html TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS turn_viewers_turn ON turn_viewers(turn,id);

CREATE TABLE IF NOT EXISTS ai_tools (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  kind TEXT NOT NULL,
  usage TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS bot_ai_tools (
  bot INTEGER NOT NULL REFERENCES bots ON DELETE CASCADE,
  tool INTEGER NOT NULL REFERENCES ai_tools ON DELETE RESTRICT,
  PRIMARY KEY(bot,tool)
);

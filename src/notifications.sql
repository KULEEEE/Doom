CREATE TABLE IF NOT EXISTS notification_senders (
    bot INTEGER NOT NULL REFERENCES bots(id) ON DELETE CASCADE CHECK(bot > 0),
    account INTEGER NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    PRIMARY KEY(bot, account)
);
CREATE TABLE IF NOT EXISTS notifications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account INTEGER NOT NULL,
    source TEXT NOT NULL,
    scope TEXT NOT NULL,
    fingerprint BLOB NOT NULL,
    payload TEXT NOT NULL,
    read_at TEXT,
    UNIQUE(account, source, scope, fingerprint)
);
CREATE INDEX IF NOT EXISTS notification_inbox ON notifications(account, id DESC);
CREATE TABLE IF NOT EXISTS dismissed_notifications (
    notification INTEGER PRIMARY KEY REFERENCES notifications(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS notification_cursors (
    account INTEGER NOT NULL,
    source TEXT NOT NULL,
    scope TEXT NOT NULL,
    event_id INTEGER NOT NULL,
    PRIMARY KEY(account, source, scope)
);
CREATE TABLE IF NOT EXISTS turn_notifications (
    turn INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
    notification INTEGER NOT NULL REFERENCES notifications(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS member_turn_notifications (
    turn INTEGER PRIMARY KEY REFERENCES member_turns(id) ON DELETE CASCADE,
    notification INTEGER NOT NULL REFERENCES notifications(id) ON DELETE CASCADE
);

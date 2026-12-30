CREATE TABLE IF NOT EXISTS node_commands (
    id TEXT PRIMARY KEY,
    node_id TEXT NOT NULL,
    action TEXT NOT NULL,
    payload_json TEXT NOT NULL DEFAULT '{}',
    status TEXT NOT NULL DEFAULT 'pending',
    output TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_node_commands_node_status ON node_commands(node_id, status, created_at);

CREATE TABLE IF NOT EXISTS temp_keys (
    id TEXT PRIMARY KEY,
    key_hash TEXT NOT NULL UNIQUE,
    purpose TEXT NOT NULL,
    username TEXT NOT NULL DEFAULT 'admin',
    expires_at TEXT NOT NULL,
    used_at TEXT,
    created_at TEXT NOT NULL
);

ALTER TABLE nodes ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0;
ALTER TABLE nodes ADD COLUMN proxy_url TEXT NOT NULL DEFAULT '';
ALTER TABLE core_profiles ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0;
ALTER TABLE backup_schedule ADD COLUMN telegram_bot_token_enc TEXT;
ALTER TABLE backup_schedule ADD COLUMN telegram_chat_id TEXT NOT NULL DEFAULT '';
ALTER TABLE backup_schedule ADD COLUMN telegram_proxy_url TEXT NOT NULL DEFAULT '';

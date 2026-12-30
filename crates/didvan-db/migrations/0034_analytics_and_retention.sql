ALTER TABLE admins ADD COLUMN used_traffic_bytes INTEGER NOT NULL DEFAULT 0;
ALTER TABLE admins ADD COLUMN lifetime_used_traffic_bytes INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS user_count_samples (
    bucket_ts INTEGER NOT NULL,
    node_id TEXT NOT NULL,
    online_count INTEGER NOT NULL DEFAULT 0,
    expired_count INTEGER NOT NULL DEFAULT 0,
    limited_count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (bucket_ts, node_id)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_user_count_samples_node_ts
    ON user_count_samples (node_id, bucket_ts);

CREATE TABLE IF NOT EXISTS node_resource_samples (
    node_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    sampled_at INTEGER NOT NULL,
    cpu_percent REAL NOT NULL DEFAULT 0,
    mem_used_bytes INTEGER NOT NULL DEFAULT 0,
    mem_total_bytes INTEGER NOT NULL DEFAULT 0,
    rx_bps INTEGER NOT NULL DEFAULT 0,
    tx_bps INTEGER NOT NULL DEFAULT 0,
    active_connections INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (node_id, sampled_at)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_node_resource_samples_ts
    ON node_resource_samples (sampled_at);

CREATE INDEX IF NOT EXISTS idx_traffic_rollups_entity_res_ts
    ON traffic_rollups (entity_type, entity_id, resolution, bucket_ts);

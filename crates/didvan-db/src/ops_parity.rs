use chrono::{Duration, Utc};
use didvan_shared::{NodeCommandItem, NodeHealthSettings};
use sqlx::Row;
use uuid::Uuid;

use crate::{Database, DbError, parse_uuid};

const NODE_HEALTH_SETTINGS_KEY: &str = "node_health_settings";

impl Database {
    pub async fn queue_node_command(
        &self,
        node_id: Uuid,
        action: &str,
        payload_json: &str,
    ) -> Result<NodeCommandItem, DbError> {
        let act = action.trim();
        if !matches!(
            act,
            "restart_core" | "reload_core" | "collect_logs" | "ping" | "refresh_geofiles"
        ) {
            return Err(DbError::InvalidData(format!(
                "unsupported node command action '{act}'"
            )));
        }
        let id = Uuid::new_v4();
        let now = Utc::now().to_rfc3339();
        let payload = if payload_json.trim().is_empty() {
            "{}"
        } else {
            payload_json.trim()
        };
        sqlx::query(
            "INSERT INTO node_commands (id, node_id, action, payload_json, status, output, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, 'pending', '', ?5, ?6)",
        )
        .bind(id.to_string())
        .bind(node_id.to_string())
        .bind(act)
        .bind(payload)
        .bind(&now)
        .bind(&now)
        .execute(self.pool())
        .await?;
        Ok(NodeCommandItem {
            id,
            node_id,
            action: act.to_owned(),
            payload_json: payload.to_owned(),
            status: "pending".to_owned(),
            output: String::new(),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub async fn list_node_commands(
        &self,
        node_id: Uuid,
        limit: i64,
    ) -> Result<Vec<NodeCommandItem>, DbError> {
        let rows = sqlx::query(
            "SELECT id, node_id, action, payload_json, status, output, created_at, updated_at \
             FROM node_commands WHERE node_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )
        .bind(node_id.to_string())
        .bind(limit.clamp(1, 200))
        .fetch_all(self.pool())
        .await?;
        rows.iter().map(parse_node_command).collect()
    }

    pub async fn list_pending_node_commands(
        &self,
        node_id: Uuid,
    ) -> Result<Vec<NodeCommandItem>, DbError> {
        let rows = sqlx::query(
            "SELECT id, node_id, action, payload_json, status, output, created_at, updated_at \
             FROM node_commands WHERE node_id = ?1 AND status = 'pending' ORDER BY created_at ASC LIMIT 20",
        )
        .bind(node_id.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter().map(parse_node_command).collect()
    }

    pub async fn complete_node_command(
        &self,
        id: Uuid,
        node_id: Uuid,
        status: &str,
        output: &str,
    ) -> Result<bool, DbError> {
        let st = match status.trim() {
            "completed" | "ok" => "completed",
            _ => "failed",
        };
        let truncated: String = output.chars().take(8192).collect();
        let res = sqlx::query(
            "UPDATE node_commands SET status = ?1, output = ?2, updated_at = ?3 \
             WHERE id = ?4 AND node_id = ?5",
        )
        .bind(st)
        .bind(truncated)
        .bind(Utc::now().to_rfc3339())
        .bind(id.to_string())
        .bind(node_id.to_string())
        .execute(self.pool())
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn reorder_nodes(&self, ids: &[Uuid]) -> Result<u64, DbError> {
        let mut tx = self.pool().begin().await?;
        let mut count = 0_u64;
        for (idx, id) in ids.iter().enumerate() {
            let order = i64::try_from(idx).unwrap_or(i64::MAX);
            let res = sqlx::query("UPDATE nodes SET sort_order = ?1 WHERE id = ?2")
                .bind(order)
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
            count = count.saturating_add(res.rows_affected());
        }
        tx.commit().await?;
        Ok(count)
    }

    pub async fn reorder_cores(&self, ids: &[Uuid]) -> Result<u64, DbError> {
        let mut tx = self.pool().begin().await?;
        let mut count = 0_u64;
        for (idx, id) in ids.iter().enumerate() {
            let order = i64::try_from(idx).unwrap_or(i64::MAX);
            let res = sqlx::query("UPDATE core_profiles SET sort_order = ?1 WHERE id = ?2")
                .bind(order)
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
            count = count.saturating_add(res.rows_affected());
        }
        tx.commit().await?;
        Ok(count)
    }

    pub async fn load_node_health_settings(&self) -> Result<NodeHealthSettings, DbError> {
        let raw: Option<String> =
            sqlx::query_scalar("SELECT value_json FROM settings WHERE key = ?1")
                .bind(NODE_HEALTH_SETTINGS_KEY)
                .fetch_optional(self.pool())
                .await?;
        Ok(raw
            .and_then(|s| serde_json::from_str::<NodeHealthSettings>(&s).ok())
            .unwrap_or_default())
    }

    pub async fn save_node_health_settings(
        &self,
        mut settings: NodeHealthSettings,
    ) -> Result<NodeHealthSettings, DbError> {
        settings.check_interval_secs = settings.check_interval_secs.clamp(5, 3600);
        settings.max_retries = settings.max_retries.clamp(1, 20);
        settings.timeout_secs = settings.timeout_secs.clamp(1, 120);
        let serialized = serde_json::to_string(&settings)
            .map_err(|e| DbError::InvalidData(e.to_string()))?;
        sqlx::query(
            "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        )
        .bind(NODE_HEALTH_SETTINGS_KEY)
        .bind(serialized)
        .bind(Utc::now().to_rfc3339())
        .execute(self.pool())
        .await?;
        Ok(settings)
    }

    pub async fn create_temp_key(
        &self,
        key_hash: &str,
        purpose: &str,
        username: &str,
        ttl_secs: i64,
    ) -> Result<Uuid, DbError> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let expires_at = now + Duration::seconds(ttl_secs.clamp(60, 3600));
        sqlx::query(
            "INSERT INTO temp_keys (id, key_hash, purpose, username, expires_at, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(id.to_string())
        .bind(key_hash)
        .bind(purpose)
        .bind(username)
        .bind(expires_at.to_rfc3339())
        .bind(now.to_rfc3339())
        .execute(self.pool())
        .await?;
        Ok(id)
    }

    pub async fn consume_temp_key(
        &self,
        key_hash: &str,
    ) -> Result<Option<(String, String)>, DbError> {
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool().begin_with("BEGIN IMMEDIATE").await?;
        let row = sqlx::query(
            "SELECT id, purpose, username FROM temp_keys \
             WHERE key_hash = ?1 AND used_at IS NULL AND expires_at > ?2",
        )
        .bind(key_hash)
        .bind(&now)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let id: String = r.try_get("id")?;
        let purpose: String = r.try_get("purpose")?;
        let username: String = r.try_get("username")?;
        sqlx::query("UPDATE temp_keys SET used_at = ?1 WHERE id = ?2")
            .bind(&now)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Some((purpose, username)))
    }

    pub async fn delete_sessions_for_admin(&self, admin_id: Uuid) -> Result<u64, DbError> {
        let res = sqlx::query("DELETE FROM admin_sessions WHERE admin_id = ?1")
            .bind(admin_id.to_string())
            .execute(self.pool())
            .await?;
        Ok(res.rows_affected())
    }
}

fn parse_node_command(row: &sqlx::sqlite::SqliteRow) -> Result<NodeCommandItem, DbError> {
    let id_str: String = row.try_get("id")?;
    let node_str: String = row.try_get("node_id")?;
    Ok(NodeCommandItem {
        id: parse_uuid(&id_str)?,
        node_id: parse_uuid(&node_str)?,
        action: row.try_get("action")?,
        payload_json: row.try_get("payload_json")?,
        status: row.try_get("status")?,
        output: row.try_get("output")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

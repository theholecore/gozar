use chrono::Utc;
use didvan_shared::{AdvancedNotificationSettings, WebhookOutboxItem, WebhookSettings};
use sqlx::Row;

use crate::{Database, DbError, SecretVault};

pub const WEBHOOK_SETTINGS_KEY: &str = "webhook_settings_enc";
pub const ADVANCED_NOTIF_SETTINGS_KEY: &str = "advanced_notification_settings_enc";

#[derive(Debug, Clone)]
pub struct DueWebhookRecord {
    pub id: i64,
    pub event: String,
    pub target_url: String,
    pub secret_enc: String,
    pub proxy_url: String,
    pub payload_json: String,
    pub attempts: i64,
    pub max_attempts: i64,
    pub timeout_secs: i64,
}

pub fn normalize_thresholds(values: &[u32], max_val: u32) -> Result<Vec<u32>, DbError> {
    let mut out = Vec::new();
    for &v in values {
        if v == 0 || v > max_val {
            return Err(DbError::InvalidData(format!(
                "threshold value {v} must be in 1..={max_val}"
            )));
        }
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out.sort_unstable();
    Ok(out)
}

impl Database {
    pub async fn load_webhook_settings(
        &self,
        vault: &SecretVault,
    ) -> Result<WebhookSettings, DbError> {
        let Some(enc) = self.get_setting(WEBHOOK_SETTINGS_KEY).await? else {
            return Ok(WebhookSettings::default());
        };
        let raw = vault.decrypt(&enc)?;
        Ok(serde_json::from_str::<WebhookSettings>(&raw).unwrap_or_default())
    }

    pub async fn save_webhook_settings(
        &self,
        vault: &SecretVault,
        mut settings: WebhookSettings,
    ) -> Result<WebhookSettings, DbError> {
        settings.days_left = normalize_thresholds(&settings.days_left, 3650)?;
        settings.usage_percent = normalize_thresholds(&settings.usage_percent, 100)?;
        settings.timeout_secs = settings.timeout_secs.clamp(2, 60);
        settings.max_retries = settings.max_retries.clamp(1, 10);
        settings.proxy_url = settings.proxy_url.trim().to_owned();
        if settings.enable && settings.webhooks.is_empty() {
            return Err(DbError::InvalidData(
                "at least one webhook endpoint is required when enabled".into(),
            ));
        }
        for ep in &mut settings.webhooks {
            ep.url = ep.url.trim().to_owned();
            ep.secret = ep.secret.trim().to_owned();
            if ep.url.is_empty() {
                return Err(DbError::InvalidData("webhook url cannot be empty".into()));
            }
        }
        let encoded =
            serde_json::to_string(&settings).map_err(|e| DbError::InvalidData(e.to_string()))?;
        let enc = vault.encrypt(&encoded)?;
        self.set_setting(WEBHOOK_SETTINGS_KEY, &enc).await?;
        Ok(settings)
    }

    pub async fn load_advanced_notification_settings(
        &self,
        vault: &SecretVault,
    ) -> Result<AdvancedNotificationSettings, DbError> {
        let Some(enc) = self.get_setting(ADVANCED_NOTIF_SETTINGS_KEY).await? else {
            return Ok(AdvancedNotificationSettings::default());
        };
        let raw = vault.decrypt(&enc)?;
        Ok(serde_json::from_str::<AdvancedNotificationSettings>(&raw).unwrap_or_default())
    }

    pub async fn save_advanced_notification_settings(
        &self,
        vault: &SecretVault,
        mut settings: AdvancedNotificationSettings,
    ) -> Result<AdvancedNotificationSettings, DbError> {
        settings.telegram_bot_token = settings.telegram_bot_token.trim().to_owned();
        settings.telegram_chat_id = settings.telegram_chat_id.trim().to_owned();
        settings.discord_webhook_url = settings.discord_webhook_url.trim().to_owned();
        settings.proxy_url = settings.proxy_url.trim().to_owned();
        settings.max_retries = settings.max_retries.clamp(1, 10);
        settings.events.admin_usage_warning_percentages =
            normalize_thresholds(&settings.events.admin_usage_warning_percentages, 100)?;
        if settings.notify_telegram
            && (settings.telegram_bot_token.is_empty() || settings.telegram_chat_id.is_empty())
        {
            return Err(DbError::InvalidData(
                "telegram bot token and chat id are required when telegram notifications are enabled".into(),
            ));
        }
        if settings.notify_discord && settings.discord_webhook_url.is_empty() {
            return Err(DbError::InvalidData(
                "discord webhook url is required when discord notifications are enabled".into(),
            ));
        }
        let encoded =
            serde_json::to_string(&settings).map_err(|e| DbError::InvalidData(e.to_string()))?;
        let enc = vault.encrypt(&encoded)?;
        self.set_setting(ADVANCED_NOTIF_SETTINGS_KEY, &enc).await?;
        Ok(settings)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn enqueue_webhook_delivery(
        &self,
        event: &str,
        target_url: &str,
        secret_enc: &str,
        proxy_url: &str,
        payload_json: &str,
        max_attempts: u32,
        timeout_secs: u32,
    ) -> Result<i64, DbError> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let res = sqlx::query(
            "INSERT INTO webhook_outbox \
             (event, target_url, secret_enc, proxy_url, payload_json, status, attempts, max_attempts, timeout_secs, next_attempt_at, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, 'pending', 0, ?6, ?7, ?8, ?9, ?9)",
        )
        .bind(event)
        .bind(target_url)
        .bind(secret_enc)
        .bind(proxy_url)
        .bind(payload_json)
        .bind(i64::from(max_attempts.max(1)))
        .bind(i64::from(timeout_secs.clamp(2, 60)))
        .bind(now.timestamp())
        .bind(&now_str)
        .execute(self.pool())
        .await?;
        sqlx::query(
            "DELETE FROM webhook_outbox WHERE id NOT IN (SELECT id FROM webhook_outbox ORDER BY id DESC LIMIT 500)",
        )
        .execute(self.pool())
        .await?;
        Ok(res.last_insert_rowid())
    }

    pub async fn due_webhook_deliveries(
        &self,
        now_ts: i64,
        limit: i64,
    ) -> Result<Vec<DueWebhookRecord>, DbError> {
        let rows = sqlx::query(
            "SELECT id, event, target_url, secret_enc, proxy_url, payload_json, attempts, max_attempts, timeout_secs \
             FROM webhook_outbox \
             WHERE status = 'pending' AND next_attempt_at <= ?1 \
             ORDER BY id ASC LIMIT ?2",
        )
        .bind(now_ts)
        .bind(limit)
        .fetch_all(self.pool())
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(DueWebhookRecord {
                id: row.try_get("id")?,
                event: row.try_get("event")?,
                target_url: row.try_get("target_url")?,
                secret_enc: row.try_get("secret_enc")?,
                proxy_url: row.try_get("proxy_url")?,
                payload_json: row.try_get("payload_json")?,
                attempts: row.try_get("attempts")?,
                max_attempts: row.try_get("max_attempts")?,
                timeout_secs: row.try_get("timeout_secs")?,
            });
        }
        Ok(out)
    }

    pub async fn mark_webhook_delivered(&self, id: i64) -> Result<(), DbError> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE webhook_outbox SET status = 'delivered', attempts = attempts + 1, last_error = NULL, updated_at = ?1 WHERE id = ?2",
        )
        .bind(&now)
        .bind(id)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn mark_webhook_failed(
        &self,
        id: i64,
        next_attempt_at: i64,
        error: &str,
        exhausted: bool,
    ) -> Result<(), DbError> {
        let now = Utc::now().to_rfc3339();
        let status = if exhausted { "failed" } else { "pending" };
        sqlx::query(
            "UPDATE webhook_outbox SET status = ?1, attempts = attempts + 1, next_attempt_at = ?2, last_error = ?3, updated_at = ?4 WHERE id = ?5",
        )
        .bind(status)
        .bind(next_attempt_at)
        .bind(error)
        .bind(&now)
        .bind(id)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn retry_webhook_outbox(&self, id: i64) -> Result<bool, DbError> {
        let now = Utc::now();
        let res = sqlx::query(
            "UPDATE webhook_outbox SET status = 'pending', attempts = 0, next_attempt_at = ?1, last_error = NULL, updated_at = ?2 WHERE id = ?3",
        )
        .bind(now.timestamp())
        .bind(now.to_rfc3339())
        .bind(id)
        .execute(self.pool())
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_webhook_outbox(&self, limit: i64) -> Result<Vec<WebhookOutboxItem>, DbError> {
        let rows = sqlx::query(
            "SELECT id, event, target_url, status, attempts, max_attempts, last_error, created_at, updated_at \
             FROM webhook_outbox ORDER BY id DESC LIMIT ?1",
        )
        .bind(limit.clamp(1, 200))
        .fetch_all(self.pool())
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(WebhookOutboxItem {
                id: row.try_get("id")?,
                event: row.try_get("event")?,
                target_url: row.try_get("target_url")?,
                status: row.try_get("status")?,
                attempts: row.try_get("attempts")?,
                max_attempts: row.try_get("max_attempts")?,
                last_error: row.try_get("last_error")?,
                created_at: row.try_get("created_at")?,
                updated_at: row.try_get("updated_at")?,
            });
        }
        Ok(out)
    }

    pub async fn mark_reminder_if_new(
        &self,
        entity_type: &str,
        entity_id: &str,
        kind: &str,
        threshold: u32,
    ) -> Result<bool, DbError> {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO notification_reminders (entity_type, entity_id, kind, threshold, sent_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(entity_type)
        .bind(entity_id)
        .bind(kind)
        .bind(i64::from(threshold))
        .bind(Utc::now().timestamp())
        .execute(self.pool())
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn clear_entity_reminders(
        &self,
        entity_type: &str,
        entity_id: &str,
    ) -> Result<(), DbError> {
        sqlx::query("DELETE FROM notification_reminders WHERE entity_type = ?1 AND entity_id = ?2")
            .bind(entity_type)
            .bind(entity_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn webhook_outbox_and_reminders_dedup() -> Result<(), DbError> {
        let db = Database::connect("sqlite::memory:").await?;
        let vault = SecretVault::generate_random();
        let saved = db
            .save_webhook_settings(
                &vault,
                WebhookSettings {
                    enable: true,
                    webhooks: vec![didvan_shared::WebhookEndpointConfig {
                        url: "https://example.com/hook".into(),
                        secret: "top-secret".into(),
                    }],
                    days_left: vec![3, 1, 3],
                    usage_percent: vec![90, 80],
                    timeout_secs: 8,
                    max_retries: 4,
                    proxy_url: String::new(),
                },
            )
            .await?;
        assert_eq!(saved.days_left, vec![1, 3]);
        assert_eq!(saved.usage_percent, vec![80, 90]);

        let loaded = db.load_webhook_settings(&vault).await?;
        assert_eq!(loaded.webhooks[0].secret, "top-secret");

        let id = db
            .enqueue_webhook_delivery("user.created", "https://example.com/hook", "", "", "{}", 3, 5)
            .await?;
        let due = db.due_webhook_deliveries(Utc::now().timestamp() + 1, 10).await?;
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].id, id);

        db.mark_webhook_failed(id, Utc::now().timestamp() + 60, "500", false)
            .await?;
        assert!(db.retry_webhook_outbox(id).await?);
        db.mark_webhook_delivered(id).await?;
        let items = db.list_webhook_outbox(10).await?;
        assert_eq!(items[0].status, "delivered");

        assert!(db.mark_reminder_if_new("user", "u1", "usage_percent", 80).await?);
        assert!(!db.mark_reminder_if_new("user", "u1", "usage_percent", 80).await?);
        db.clear_entity_reminders("user", "u1").await?;
        assert!(db.mark_reminder_if_new("user", "u1", "usage_percent", 80).await?);
        Ok(())
    }
}

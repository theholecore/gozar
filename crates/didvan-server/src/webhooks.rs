use std::time::{Duration, Instant};

use chrono::Utc;
use didvan_db::webhooks::DueWebhookRecord;
use didvan_shared::{AdvancedNotificationSettings, EntityNotificationChannel};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::state::AppState;

type HmacSha256 = Hmac<Sha256>;

pub fn sign_payload(secret: &str, timestamp: i64, body: &str) -> String {
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return String::new();
    };
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let mut hex = String::with_capacity(bytes.len() * 2 + 7);
    hex.push_str("sha256=");
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

pub fn validate_proxy_url(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let url = reqwest::Url::parse(trimmed).map_err(|e| format!("invalid proxy URL: {e}"))?;
    if !matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h") {
        return Err("proxy URL must use http, https, or socks5".into());
    }
    if url.host_str().is_none() {
        return Err("proxy URL missing host".into());
    }
    Ok(Some(trimmed.to_owned()))
}

pub fn build_http_client(timeout_secs: u64, proxy_url: &str) -> Result<reqwest::Client, String> {
    let fallback_proxy = crate::runtime_config::global_outbound_proxy_url();
    let effective_proxy =
        crate::runtime_config::effective_proxy_url(proxy_url, fallback_proxy.as_deref());
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.clamp(2, 60)))
        .redirect(reqwest::redirect::Policy::none());
    if let Some(proxy_str) = validate_proxy_url(effective_proxy)? {
        let proxy = reqwest::Proxy::all(&proxy_str)
            .map_err(|e| format!("invalid proxy configuration: {e}"))?;
        builder = builder.proxy(proxy);
    }
    builder.build().map_err(|e| e.to_string())
}

fn event_allowed(settings: &AdvancedNotificationSettings, event: &str) -> bool {
    let ev = &settings.events;
    match event {
        "user.created" => ev.user_created,
        "user.updated" => ev.user_updated,
        "user.deleted" => ev.user_deleted,
        "user.limited" | "user.expired" | "user.enabled" | "user.disabled" => ev.user_status_change,
        "user.data_usage_reset" => ev.user_reset_usage,
        "user.data_reset_by_next" => ev.user_next_plan,
        "user.subscription_revoked" => ev.user_sub_revoked,
        "user.reached_usage_percent" => ev.reached_usage_percent,
        "user.reached_days_left" => ev.reached_days_left,
        "admin.login" => ev.admin_login,
        "admin.usage_limit_warning" => ev.admin_usage_warning,
        "node.offline" => ev.node_offline,
        "node.recovered" => ev.node_recovered,
        "node.quota" => ev.node_quota,
        _ => ev.entity_crud,
    }
}

fn route_for_entity<'a>(
    settings: &'a AdvancedNotificationSettings,
    entity_type: &str,
) -> &'a EntityNotificationChannel {
    match entity_type {
        "user" => &settings.routes.user,
        "admin" => &settings.routes.admin,
        "node" => &settings.routes.node,
        "core" => &settings.routes.core,
        "group" => &settings.routes.group,
        "host" => &settings.routes.host,
        _ => &settings.routes.api_key,
    }
}

pub async fn emit_structured_event(
    state: &AppState,
    entity_type: &str,
    event: &str,
    actor: Option<&str>,
    summary: &str,
    data: Value,
) {
    let payload = json!({
        "source": "didvan",
        "event": event,
        "entity_type": entity_type,
        "actor": actor,
        "summary": summary,
        "timestamp": Utc::now().timestamp(),
        "data": data,
    });
    let payload_str = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned());

    if let Ok(wh) = state.db.load_webhook_settings(&state.vault).await
        && wh.enable
    {
        for ep in &wh.webhooks {
            let secret_enc = if ep.secret.is_empty() {
                String::new()
            } else {
                state.vault.encrypt(&ep.secret).unwrap_or_default()
            };
            let _ = state
                .db
                .enqueue_webhook_delivery(
                    event,
                    &ep.url,
                    &secret_enc,
                    &wh.proxy_url,
                    &payload_str,
                    wh.max_retries,
                    wh.timeout_secs,
                )
                .await;
        }
    }

    if let Ok(adv) = state
        .db
        .load_advanced_notification_settings(&state.vault)
        .await
        && event_allowed(&adv, event)
    {
        let route = route_for_entity(&adv, entity_type);
        let text = format!("[{event}]\n{summary}");
        if adv.notify_telegram && !adv.telegram_bot_token.is_empty() {
            let chat_id = if route.telegram_chat_id.trim().is_empty() {
                adv.telegram_chat_id.clone()
            } else {
                route.telegram_chat_id.clone()
            };
            let topic_id = route.telegram_topic_id.or(adv.telegram_topic_id);
            if !chat_id.is_empty() {
                let token = adv.telegram_bot_token.clone();
                let proxy = adv.proxy_url.clone();
                let body = text.clone();
                tokio::spawn(async move {
                    let _ = send_telegram_message(&token, &chat_id, topic_id, &proxy, &body).await;
                });
            }
        }
        if adv.notify_discord {
            let url = if route.discord_webhook_url.trim().is_empty() {
                adv.discord_webhook_url.clone()
            } else {
                route.discord_webhook_url.clone()
            };
            if !url.is_empty() {
                let proxy = adv.proxy_url.clone();
                let body = text;
                tokio::spawn(async move {
                    let _ = send_discord_message(&url, &proxy, &body).await;
                });
            }
        }
    }
}

pub async fn send_telegram_message(
    bot_token: &str,
    chat_id: &str,
    topic_id: Option<i64>,
    proxy_url: &str,
    text: &str,
) -> Result<(), String> {
    let client = build_http_client(10, proxy_url)?;
    let tg_base = crate::runtime_config::global_telegram_api_base();
    let url = format!("{tg_base}/bot{bot_token}/sendMessage");
    let mut body = json!({
        "chat_id": chat_id,
        "text": text,
    });
    if let Some(tid) = topic_id
        && let Some(obj) = body.as_object_mut()
    {
        obj.insert("message_thread_id".to_owned(), json!(tid));
    }
    let resp = client
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Telegram API returned {}", resp.status()));
    }
    Ok(())
}

pub async fn send_discord_message(
    webhook_url: &str,
    proxy_url: &str,
    content: &str,
) -> Result<(), String> {
    let client = build_http_client(10, proxy_url)?;
    let resp = client
        .post(webhook_url)
        .json(&json!({ "content": content }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Discord webhook returned {}", resp.status()));
    }
    Ok(())
}

pub async fn deliver_single_webhook(
    state: &AppState,
    item: &DueWebhookRecord,
) -> Result<(), String> {
    let timeout = u64::try_from(item.timeout_secs.max(2)).unwrap_or(10);
    let client = build_http_client(timeout, &item.proxy_url)?;
    let secret = if item.secret_enc.is_empty() {
        String::new()
    } else {
        state
            .vault
            .decrypt(&item.secret_enc)
            .map_err(|e| e.to_string())?
    };
    let ts = Utc::now().timestamp();
    let mut req = client
        .post(&item.target_url)
        .header("content-type", "application/json")
        .header("x-didvan-event", &item.event)
        .header("x-didvan-timestamp", ts.to_string())
        .body(item.payload_json.clone());
    if !secret.is_empty() {
        let sig = sign_payload(&secret, ts, &item.payload_json);
        req = req.header("x-didvan-signature", sig);
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    Ok(())
}

pub async fn process_due_webhooks(state: &AppState) -> usize {
    let now = Utc::now().timestamp();
    let Ok(due) = state.db.due_webhook_deliveries(now, 25).await else {
        return 0;
    };
    let count = due.len();
    for item in due {
        match deliver_single_webhook(state, &item).await {
            Ok(()) => {
                let _ = state.db.mark_webhook_delivered(item.id).await;
            }
            Err(err) => {
                let next_attempt = item.attempts + 1;
                let exhausted = next_attempt >= item.max_attempts;
                let backoff = match next_attempt {
                    1 => 15_i64,
                    2 => 60_i64,
                    3 => 300_i64,
                    _ => 900_i64,
                };
                let _ = state
                    .db
                    .mark_webhook_failed(item.id, now.saturating_add(backoff), &err, exhausted)
                    .await;
            }
        }
    }
    count
}

pub fn spawn_webhook_worker(state: AppState) {
    tokio::spawn(async move {
        state.record_worker_tick("webhooks", "ok", 0, None);
        let mut interval = tokio::time::interval(Duration::from_secs(
            state.runtime.webhook_poll_secs,
        ));
        loop {
            interval.tick().await;
            let started = Instant::now();
            let _ = process_due_webhooks(&state).await;
            state.record_worker_tick(
                "webhooks",
                "ok",
                u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                None,
            );
        }
    });
}

pub async fn evaluate_threshold_reminders(state: &AppState) {
    let wh = state
        .db
        .load_webhook_settings(&state.vault)
        .await
        .unwrap_or_default();
    let adv = state
        .db
        .load_advanced_notification_settings(&state.vault)
        .await
        .unwrap_or_default();

    let need_user_checks = (wh.enable || adv.notify_telegram || adv.notify_discord)
        && (!wh.usage_percent.is_empty() || !wh.days_left.is_empty());

    if need_user_checks && let Ok(users) = state.db.list_users().await {
        let now = Utc::now();
        for user in users {
            if user.status != "active" {
                continue;
            }
            if user.traffic_limit_bytes > 0 && !wh.usage_percent.is_empty() {
                let used = u128::try_from(user.traffic_used_bytes.max(0)).unwrap_or(0);
                let limit = u128::try_from(user.traffic_limit_bytes).unwrap_or(1);
                let pct = u32::try_from(used.saturating_mul(100) / limit).unwrap_or(100);
                for &threshold in &wh.usage_percent {
                    if pct >= threshold
                        && state
                            .db
                            .mark_reminder_if_new(
                                "user",
                                &user.id.to_string(),
                                "usage_percent",
                                threshold,
                            )
                            .await
                            .unwrap_or(false)
                    {
                        emit_structured_event(
                            state,
                            "user",
                            "user.reached_usage_percent",
                            None,
                            &format!(
                                "User '{}' reached {}% of traffic quota (threshold {}%)",
                                user.username, pct, threshold
                            ),
                            json!({
                                "user_id": user.id,
                                "username": user.username,
                                "used_percent": pct,
                                "threshold": threshold,
                                "traffic_used_bytes": user.traffic_used_bytes,
                                "traffic_limit_bytes": user.traffic_limit_bytes,
                            }),
                        )
                        .await;
                    }
                }
            }
            if let Some(exp) = user.expire_at
                && !wh.days_left.is_empty()
            {
                let remaining_secs = exp.signed_duration_since(now).num_seconds();
                if remaining_secs > 0 {
                    let days_left = u32::try_from((remaining_secs + 86_399) / 86_400).unwrap_or(0);
                    for &threshold in &wh.days_left {
                        if days_left <= threshold
                            && state
                                .db
                                .mark_reminder_if_new(
                                    "user",
                                    &user.id.to_string(),
                                    "days_left",
                                    threshold,
                                )
                                .await
                                .unwrap_or(false)
                        {
                            emit_structured_event(
                                state,
                                "user",
                                "user.reached_days_left",
                                None,
                                &format!(
                                    "User '{}' has {} day(s) left before expiry (threshold {}d)",
                                    user.username, days_left, threshold
                                ),
                                json!({
                                    "user_id": user.id,
                                    "username": user.username,
                                    "days_left": days_left,
                                    "threshold": threshold,
                                    "expire_at": exp,
                                }),
                            )
                            .await;
                        }
                    }
                }
            }
        }
    }

    if adv.events.admin_usage_warning
        && !adv.events.admin_usage_warning_percentages.is_empty()
        && let Ok(quotas) = state.db.list_reseller_quotas().await
        && let Ok(admins) = state.db.list_admins().await
    {
        for quota in quotas {
            if quota.max_traffic_gb <= 0 {
                continue;
            }
            let Some(admin) = admins.iter().find(|a| a.id == quota.admin_id) else {
                continue;
            };
            let cap_bytes =
                u128::try_from(quota.max_traffic_gb).unwrap_or(1) * 1_073_741_824_u128;
            let used = u128::try_from(admin.used_traffic_bytes.max(0)).unwrap_or(0);
            let pct = u32::try_from(used.saturating_mul(100) / cap_bytes).unwrap_or(100);
            for &threshold in &adv.events.admin_usage_warning_percentages {
                if pct >= threshold
                    && state
                        .db
                        .mark_reminder_if_new(
                            "admin",
                            &admin.id.to_string(),
                            "usage_warning",
                            threshold,
                        )
                        .await
                        .unwrap_or(false)
                {
                    emit_structured_event(
                        state,
                        "admin",
                        "admin.usage_limit_warning",
                        None,
                        &format!(
                            "Admin '{}' reached {}% of traffic cap (threshold {}%)",
                            admin.username, pct, threshold
                        ),
                        json!({
                            "admin_id": admin.id,
                            "username": admin.username,
                            "used_percent": pct,
                            "threshold": threshold,
                            "used_traffic_bytes": admin.used_traffic_bytes,
                            "max_traffic_gb": quota.max_traffic_gb,
                        }),
                    )
                    .await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_signature_is_deterministic_and_prefixed() {
        let sig1 = sign_payload("my-secret", 1_700_000_000, r#"{"event":"user.created"}"#);
        let sig2 = sign_payload("my-secret", 1_700_000_000, r#"{"event":"user.created"}"#);
        let sig3 = sign_payload("other-secret", 1_700_000_000, r#"{"event":"user.created"}"#);
        assert!(sig1.starts_with("sha256="));
        assert_eq!(sig1.len(), 7 + 64);
        assert_eq!(sig1, sig2);
        assert_ne!(sig1, sig3);
    }

    #[test]
    fn proxy_url_validator_accepts_http_socks_and_rejects_bad_schemes() {
        assert!(validate_proxy_url("").is_ok());
        assert!(validate_proxy_url("http://127.0.0.1:8080").is_ok());
        assert!(validate_proxy_url("socks5://127.0.0.1:1080").is_ok());
        assert!(validate_proxy_url("ftp://example.com:21").is_err());
    }
}

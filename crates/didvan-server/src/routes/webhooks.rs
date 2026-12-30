use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use didvan_shared::{
    AdminRole, AdvancedNotificationSettings, WebhookOutboxItem, WebhookSettings,
};
use serde::Deserialize;
use serde_json::json;

use crate::auth::AuthContext;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct OutboxQuery {
    pub limit: Option<i64>,
}

pub async fn get_webhook_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<WebhookSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    Ok(Json(state.db.load_webhook_settings(&state.vault).await?))
}

pub async fn update_webhook_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<WebhookSettings>,
) -> Result<Json<WebhookSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    crate::webhooks::validate_proxy_url(&req.proxy_url).map_err(ApiError::BadRequest)?;
    for ep in &req.webhooks {
        let url = reqwest::Url::parse(ep.url.trim())
            .map_err(|e| ApiError::BadRequest(format!("invalid webhook url: {e}")))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(ApiError::BadRequest(
                "webhook url must use http or https".into(),
            ));
        }
    }
    let saved = state
        .db
        .save_webhook_settings(&state.vault, req)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    let _ = state
        .db
        .insert_audit_log(
            Some(auth.admin.id),
            Some(&auth.admin.username),
            "webhooks.settings.update",
            "settings",
            Some("webhook_settings"),
            "127.0.0.1",
            &json!({
                "enable": saved.enable,
                "endpoint_count": saved.webhooks.len(),
                "days_left": saved.days_left,
                "usage_percent": saved.usage_percent
            })
            .to_string(),
        )
        .await;
    Ok(Json(saved))
}

pub async fn test_webhooks(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<StatusCode, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let wh = state.db.load_webhook_settings(&state.vault).await?;
    if wh.webhooks.is_empty() {
        return Err(ApiError::BadRequest(
            "configure at least one webhook endpoint first".into(),
        ));
    }
    crate::webhooks::emit_structured_event(
        &state,
        "system",
        "system.webhook_test",
        Some(&auth.admin.username),
        &format!("Test webhook triggered by {}", auth.admin.username),
        json!({ "triggered_by": auth.admin.username }),
    )
    .await;
    let _ = crate::webhooks::process_due_webhooks(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_webhook_outbox(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<OutboxQuery>,
) -> Result<Json<Vec<WebhookOutboxItem>>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let limit = query.limit.unwrap_or(50);
    Ok(Json(state.db.list_webhook_outbox(limit).await?))
}

pub async fn retry_webhook(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    if !state.db.retry_webhook_outbox(id).await? {
        return Err(ApiError::NotFound("webhook outbox item not found".into()));
    }
    let _ = crate::webhooks::process_due_webhooks(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_advanced_notifications(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<AdvancedNotificationSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    Ok(Json(
        state
            .db
            .load_advanced_notification_settings(&state.vault)
            .await?,
    ))
}

pub async fn update_advanced_notifications(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AdvancedNotificationSettings>,
) -> Result<Json<AdvancedNotificationSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    crate::webhooks::validate_proxy_url(&req.proxy_url).map_err(ApiError::BadRequest)?;
    let saved = state
        .db
        .save_advanced_notification_settings(&state.vault, req)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    let _ = state
        .db
        .insert_audit_log(
            Some(auth.admin.id),
            Some(&auth.admin.username),
            "notifications.advanced.update",
            "settings",
            Some("advanced_notification_settings"),
            "127.0.0.1",
            &json!({
                "notify_telegram": saved.notify_telegram,
                "notify_discord": saved.notify_discord,
                "has_proxy": !saved.proxy_url.is_empty()
            })
            .to_string(),
        )
        .await;
    Ok(Json(saved))
}

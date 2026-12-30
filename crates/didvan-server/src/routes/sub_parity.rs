use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum_extra::extract::Host;
use didvan_shared::{
    AdminRole, AdminSubBranding, AdvancedSubSettings, FullClientTemplate, SubApplicationConfig,
    UpsertFullClientTemplateRequest,
};
use uuid::Uuid;

use crate::auth::AuthContext;
use crate::error::ApiError;
use crate::state::AppState;

pub async fn get_advanced_sub_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<AdvancedSubSettings>, ApiError> {
    auth.require_permission(&state, "subscriptions", false)
        .await?;
    Ok(Json(state.db.load_advanced_sub_settings().await?))
}

pub async fn save_advanced_sub_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AdvancedSubSettings>,
) -> Result<Json<AdvancedSubSettings>, ApiError> {
    auth.require_permission(&state, "subscriptions", true)
        .await?;
    let saved = state
        .db
        .save_advanced_sub_settings(req)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    Ok(Json(saved))
}

pub async fn get_admin_branding(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AdminSubBranding>, ApiError> {
    auth.require_role(AdminRole::Reseller)?;
    if auth.admin.role == AdminRole::Reseller && auth.admin.id != id {
        return Err(ApiError::Forbidden("cannot view another admin branding".into()));
    }
    Ok(Json(state.db.get_admin_sub_branding(id).await?))
}

pub async fn save_admin_branding(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(mut req): Json<AdminSubBranding>,
) -> Result<Json<AdminSubBranding>, ApiError> {
    auth.require_role(AdminRole::Reseller)?;
    if auth.admin.role == AdminRole::Reseller && auth.admin.id != id {
        return Err(ApiError::Forbidden(
            "cannot modify another admin branding".into(),
        ));
    }
    req.admin_id = id;
    let saved = state
        .db
        .save_admin_sub_branding(req)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    Ok(Json(saved))
}

pub async fn list_full_templates(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<Vec<FullClientTemplate>>, ApiError> {
    auth.require_permission(&state, "templates", false).await?;
    Ok(Json(state.db.list_full_client_templates().await?))
}

pub async fn upsert_full_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpsertFullClientTemplateRequest>,
) -> Result<Json<FullClientTemplate>, ApiError> {
    auth.require_permission(&state, "templates", true).await?;
    let saved = state
        .db
        .upsert_full_client_template(&req)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    Ok(Json(saved))
}

pub async fn delete_full_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    auth.require_permission(&state, "templates", true).await?;
    if !state.db.delete_full_client_template(id).await? {
        return Err(ApiError::NotFound("client template not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn reset_user_devices(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    auth.require_permission(&state, "subscriptions", true)
        .await?;
    if auth.admin.role == AdminRole::Reseller
        && state
            .db
            .get_user_by_id(id)
            .await?
            .and_then(|u| u.owner_admin_id)
            != Some(auth.admin.id)
    {
        return Err(ApiError::Forbidden("user belongs to another owner".into()));
    }
    let removed = state.db.reset_user_devices(id).await?;
    Ok(Json(serde_json::json!({ "removed": removed })))
}

pub async fn public_sub_apps(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<Vec<SubApplicationConfig>>, ApiError> {
    let sub = state
        .db
        .get_subscription_by_token(&token)
        .await?
        .ok_or_else(|| ApiError::NotFound("subscription not found".into()))?;
    if !matches!(sub.status.as_str(), "active" | "on_hold") {
        return Err(ApiError::NotFound("subscription not available".into()));
    }
    let adv = state.db.load_advanced_sub_settings().await?;
    let user_limit = state.db.device_limit(sub.id).await?;
    let hwid_active = adv.hwid.enabled
        && (adv.hwid.forced || user_limit > 0 || adv.hwid.fallback_limit.unwrap_or(0) > 0);
    let filtered: Vec<SubApplicationConfig> = adv
        .applications
        .into_iter()
        .filter(|app| !hwid_active || app.show_when_hwid_enabled)
        .collect();
    Ok(Json(filtered))
}

pub async fn public_sub_raw(
    State(state): State<AppState>,
    req_host: Option<Host>,
    headers: HeaderMap,
    uri: Uri,
    Path(token): Path<String>,
) -> Result<String, ApiError> {
    let sub = state
        .db
        .get_subscription_by_token(&token)
        .await?
        .ok_or_else(|| ApiError::NotFound("subscription not found".into()))?;
    if !matches!(sub.status.as_str(), "active" | "on_hold") {
        return Err(ApiError::NotFound("subscription not available".into()));
    }
    let adv = state.db.load_advanced_sub_settings().await?;
    if !adv.manual_sub_request.raw {
        return Err(ApiError::Forbidden("raw format is disabled".into()));
    }
    let inbounds = state.db.list_inbounds().await?;
    let bindings = state.db.user_inbound_bindings(sub.id).await?;
    let host = super::subscriptions::resolve_panel_host(
        req_host.as_ref().map(|h| h.0.as_str()),
        &headers,
        &uri,
    );
    let lines: Vec<String> = crate::share_uri::build_share_uris(&host, None, &sub, &inbounds, &bindings)
        .into_iter()
        .map(|u| u.uri)
        .collect();
    Ok(lines.join("\n"))
}

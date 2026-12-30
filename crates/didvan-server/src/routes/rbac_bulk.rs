use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::{DateTime, Duration, Utc};
use didvan_shared::{
    AdminRole, ApiKeyView, BulkAdminActionRequest, BulkApplyTemplateRequest,
    BulkGroupActionRequest, BulkUsersFromTemplateRequest, CreateApiKeyResponse,
    PasskeyCredentialView, UpdateAdminTelegramRequest, UpdateApiKeyRequest, UserRecord,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::auth::{AuthContext, password};
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ExpiredQuery {
    pub before: Option<DateTime<Utc>>,
}

pub async fn bulk_users_from_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BulkUsersFromTemplateRequest>,
) -> Result<(StatusCode, Json<Vec<UserRecord>>), ApiError> {
    auth.require_permission(&state, "users", true).await?;
    let prefix = req.prefix.trim();
    if prefix.is_empty() || prefix.len() > 32 {
        return Err(ApiError::BadRequest(
            "prefix must be 1..=32 characters".into(),
        ));
    }
    if req.count == 0 || req.count > 200 {
        return Err(ApiError::BadRequest("count must be 1..=200".into()));
    }
    let preset = state
        .db
        .list_plan_presets()
        .await?
        .into_iter()
        .find(|p| p.id == req.preset_id)
        .ok_or_else(|| ApiError::NotFound("plan preset not found".into()))?;
    let owner_id = if auth.admin.role == AdminRole::Reseller {
        Some(auth.admin.id)
    } else {
        req.owner_admin_id.or(Some(auth.admin.id))
    };
    let traffic_limit_bytes = preset.traffic_limit_gb.max(0).saturating_mul(1 << 30);
    let expire_at = if preset.expire_days > 0 {
        Some(Utc::now() + Duration::days(i64::from(preset.expire_days)))
    } else {
        None
    };
    let start = req.start_index.unwrap_or(1);
    let mut created = Vec::with_capacity(usize::from(req.count));
    for idx in 0..u32::from(req.count) {
        let num = start.saturating_add(idx);
        let username = format!("{prefix}{num}");
        if state.db.username_exists_ci(&username).await? {
            return Err(ApiError::Conflict(format!(
                "username '{username}' already exists"
            )));
        }
        let token = password::generate_token();
        let user = state
            .db
            .create_user(
                &username,
                None,
                "active",
                traffic_limit_bytes,
                expire_at,
                None,
                preset.ip_limit,
                &token,
                &preset.reset_strategy,
                owner_id,
            )
            .await?;
        created.push(user);
    }
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn bulk_apply_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BulkApplyTemplateRequest>,
) -> Result<Json<Value>, ApiError> {
    auth.require_permission(&state, "users", true).await?;
    if req.user_ids.is_empty() {
        return Err(ApiError::BadRequest("user_ids cannot be empty".into()));
    }
    let preset = state
        .db
        .list_plan_presets()
        .await?
        .into_iter()
        .find(|p| p.id == req.preset_id)
        .ok_or_else(|| ApiError::NotFound("plan preset not found".into()))?;
    let limit_bytes = preset.traffic_limit_gb.max(0).saturating_mul(1 << 30);
    let expire_at = if preset.expire_days > 0 {
        Some(Utc::now() + Duration::days(i64::from(preset.expire_days)))
    } else {
        None
    };
    let mut updated = 0_u64;
    for uid in &req.user_ids {
        let Some(existing) = state.db.get_user_by_id(*uid).await? else {
            continue;
        };
        if auth.admin.role == AdminRole::Reseller && existing.owner_admin_id != Some(auth.admin.id)
        {
            return Err(ApiError::Forbidden(
                "resellers can only manage their own users".into(),
            ));
        }
        let _ = state
            .db
            .update_user_details(
                *uid,
                None,
                Some("active"),
                Some(limit_bytes),
                expire_at,
                Some(preset.ip_limit),
                Some(&preset.reset_strategy),
                None,
                None,
                None,
            )
            .await?;
        if req.reset_usage {
            let _ = state.db.reset_user_traffic(*uid).await?;
        }
        updated = updated.saturating_add(1);
    }
    Ok(Json(json!({ "updated": updated })))
}

pub async fn list_expired_users(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(q): Query<ExpiredQuery>,
) -> Result<Json<Vec<UserRecord>>, ApiError> {
    auth.require_permission(&state, "users", false).await?;
    let owner = if auth.admin.role == AdminRole::Reseller {
        Some(auth.admin.id)
    } else {
        None
    };
    let items = state.db.list_expired_users(q.before, owner).await?;
    Ok(Json(items))
}

pub async fn delete_expired_users(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(q): Query<ExpiredQuery>,
) -> Result<Json<Value>, ApiError> {
    auth.require_permission(&state, "users", true).await?;
    let owner = if auth.admin.role == AdminRole::Reseller {
        Some(auth.admin.id)
    } else {
        None
    };
    let deleted = state.db.delete_expired_users(q.before, owner).await?;
    Ok(Json(json!({ "deleted": deleted })))
}

pub async fn disable_admin_users(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(admin_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let affected = state.db.set_admin_users_status(admin_id, "disabled").await?;
    Ok(Json(json!({ "affected": affected })))
}

pub async fn activate_admin_users(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(admin_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let affected = state.db.set_admin_users_status(admin_id, "active").await?;
    Ok(Json(json!({ "affected": affected })))
}

pub async fn delete_admin_users(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(admin_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_role(AdminRole::SuperAdmin)?;
    let deleted = state.db.delete_admin_users(admin_id).await?;
    Ok(Json(json!({ "deleted": deleted })))
}

pub async fn update_admin_telegram(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(admin_id): Path<Uuid>,
    Json(req): Json<UpdateAdminTelegramRequest>,
) -> Result<StatusCode, ApiError> {
    auth.require_role(AdminRole::Reseller)?;
    if auth.admin.role != AdminRole::SuperAdmin && auth.admin.id != admin_id {
        return Err(ApiError::Forbidden(
            "cannot update another admin's Telegram ID".into(),
        ));
    }
    if !state
        .db
        .set_admin_telegram_id(admin_id, req.telegram_id)
        .await?
    {
        return Err(ApiError::NotFound("admin not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn bulk_admin_action(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BulkAdminActionRequest>,
) -> Result<Json<Value>, ApiError> {
    auth.require_role(AdminRole::SuperAdmin)?;
    let action = req.action.trim();
    if !matches!(action, "enable" | "disable" | "reset_usage" | "delete") {
        return Err(ApiError::BadRequest(format!(
            "unsupported bulk admin action '{action}'"
        )));
    }
    let mut affected = 0_u64;
    for id in &req.ids {
        if *id == auth.admin.id && matches!(action, "disable" | "delete") {
            continue;
        }
        let ok = match action {
            "enable" => state.db.set_admin_active(*id, true).await?,
            "disable" => state.db.set_admin_active(*id, false).await?,
            "reset_usage" => state.db.reset_admin_traffic(*id, false).await?.is_some(),
            "delete" => state.db.delete_admin(*id).await?,
            _ => false,
        };
        if ok {
            affected = affected.saturating_add(1);
        }
    }
    Ok(Json(json!({ "affected": affected })))
}

pub async fn bulk_group_action(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BulkGroupActionRequest>,
) -> Result<Json<Value>, ApiError> {
    auth.require_permission(&state, "groups", true).await?;
    let action = req.action.trim();
    if action != "delete" {
        return Err(ApiError::BadRequest(format!(
            "unsupported bulk group action '{action}'"
        )));
    }
    let affected = state.db.bulk_delete_inbound_groups(&req.ids).await?;
    Ok(Json(json!({ "affected": affected })))
}

pub async fn update_api_key(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateApiKeyRequest>,
) -> Result<Json<ApiKeyView>, ApiError> {
    auth.require_role(AdminRole::SuperAdmin)?;
    if let Some(ref scope) = req.scope
        && !matches!(scope.as_str(), "read_only" | "provisioning" | "full_admin")
    {
        return Err(ApiError::BadRequest("invalid API key scope".into()));
    }
    if let Some(lim) = req.request_limit
        && lim <= 0
    {
        return Err(ApiError::BadRequest(
            "request_limit must be positive".into(),
        ));
    }
    let updated = state
        .db
        .update_api_key(id, &req)
        .await?
        .ok_or_else(|| ApiError::NotFound("API key not found".into()))?;
    Ok(Json(updated))
}

pub async fn rotate_api_key(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<CreateApiKeyResponse>, ApiError> {
    auth.require_role(AdminRole::SuperAdmin)?;
    let raw_secret = password::generate_token();
    let raw_token = format!("dv_live_{raw_secret}");
    let prefix = raw_token.chars().take(14).collect::<String>();
    let hash = password::sha256_hex(&raw_token);
    let key = state
        .db
        .rotate_api_key(id, &prefix, &hash)
        .await?
        .ok_or_else(|| ApiError::NotFound("API key not found".into()))?;
    Ok(Json(CreateApiKeyResponse { key, raw_token }))
}

pub async fn list_admin_passkeys(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(admin_id): Path<Uuid>,
) -> Result<Json<Vec<PasskeyCredentialView>>, ApiError> {
    auth.require_role(AdminRole::SuperAdmin)?;
    let items = state.db.list_passkeys(admin_id).await?;
    Ok(Json(items))
}

pub async fn delete_admin_passkey(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((admin_id, passkey_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    auth.require_role(AdminRole::SuperAdmin)?;
    if !state.db.delete_passkey(admin_id, passkey_id).await? {
        return Err(ApiError::NotFound("passkey not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

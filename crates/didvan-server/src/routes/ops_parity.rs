use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use didvan_shared::{
    AdminRole, ConsumeTempKeyRequest, NodeCommandItem, NodeHealthSettings,
    QueueNodeCommandRequest, ReorderIdsRequest, ReportNodeCommandRequest,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::auth::{AuthContext, password};
use crate::error::ApiError;
use crate::state::AppState;

pub async fn consume_temp_key(
    State(state): State<AppState>,
    Json(req): Json<ConsumeTempKeyRequest>,
) -> Result<Json<Value>, ApiError> {
    let raw_key = req.temp_key.trim();
    if raw_key.len() < 16 {
        return Err(ApiError::BadRequest("invalid temporary key".into()));
    }
    if req.new_password.len() < 10 {
        return Err(ApiError::BadRequest(
            "password must be at least 10 characters".into(),
        ));
    }
    let key_hash = password::sha256_hex(raw_key);
    let Some((purpose, default_username)) = state.db.consume_temp_key(&key_hash).await? else {
        return Err(ApiError::Unauthorized(
            "temporary key is invalid, expired, or already used".into(),
        ));
    };
    let password_hash = password::hash_password(&req.new_password)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let target_username = req
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&default_username);

    let admins = state.db.list_admins().await?;
    let resolved_user = if admins.is_empty() {
        let created = state
            .db
            .create_admin(target_username, &password_hash, AdminRole::SuperAdmin)
            .await?;
        created.username
    } else if let Some(target) = admins
        .iter()
        .find(|a| a.username == target_username)
        .or_else(|| admins.iter().find(|a| a.role == AdminRole::SuperAdmin))
    {
        state
            .db
            .update_admin_password(&target.username, &password_hash)
            .await?;
        let _ = state.db.delete_sessions_for_admin(target.id).await;
        target.username.clone()
    } else {
        let created = state
            .db
            .create_admin(target_username, &password_hash, AdminRole::SuperAdmin)
            .await?;
        created.username
    };

    Ok(Json(json!({
        "ok": true,
        "purpose": purpose,
        "username": resolved_user
    })))
}

pub async fn queue_node_command(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(node_id): Path<Uuid>,
    Json(req): Json<QueueNodeCommandRequest>,
) -> Result<(StatusCode, Json<NodeCommandItem>), ApiError> {
    auth.require_permission(&state, "nodes", true).await?;
    let exists = state.db.list_nodes().await?.iter().any(|n| n.id == node_id);
    if !exists {
        return Err(ApiError::NotFound("node not found".into()));
    }
    let item = state
        .db
        .queue_node_command(node_id, &req.action, &req.payload_json)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    Ok((StatusCode::CREATED, Json(item)))
}

pub async fn list_node_commands(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(node_id): Path<Uuid>,
) -> Result<Json<Vec<NodeCommandItem>>, ApiError> {
    auth.require_permission(&state, "nodes", false).await?;
    let items = state.db.list_node_commands(node_id, 50).await?;
    Ok(Json(items))
}

pub async fn report_agent_command_result(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(command_id): Path<Uuid>,
    Json(req): Json<ReportNodeCommandRequest>,
) -> Result<StatusCode, ApiError> {
    let Some(node_id) = auth.edge else {
        return Err(ApiError::Forbidden("edge node credential required".into()));
    };
    if !state
        .db
        .complete_node_command(command_id, node_id, &req.status, &req.output)
        .await?
    {
        return Err(ApiError::NotFound("node command not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn reorder_nodes(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ReorderIdsRequest>,
) -> Result<Json<Value>, ApiError> {
    auth.require_permission(&state, "nodes", true).await?;
    let updated = state.db.reorder_nodes(&req.ids).await?;
    Ok(Json(json!({ "updated": updated })))
}

pub async fn reorder_cores(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ReorderIdsRequest>,
) -> Result<Json<Value>, ApiError> {
    auth.require_permission(&state, "cores", true).await?;
    let updated = state.db.reorder_cores(&req.ids).await?;
    Ok(Json(json!({ "updated": updated })))
}

pub async fn get_node_health_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<NodeHealthSettings>, ApiError> {
    auth.require_permission(&state, "nodes", false).await?;
    Ok(Json(state.db.load_node_health_settings().await?))
}

pub async fn save_node_health_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<NodeHealthSettings>,
) -> Result<Json<NodeHealthSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let saved = state.db.save_node_health_settings(req).await?;
    Ok(Json(saved))
}

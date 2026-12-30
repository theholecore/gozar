use std::collections::HashSet;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{Path, Query, State};
use chrono::{DateTime, Utc};
use didvan_shared::{
    AdminRole, AdminUsageResponse, AdminView, CleanupRunReport, CleanupSettings,
    NodeRealtimeStats, NodeResourceStatsResponse, NodeUsageSeriesResponse,
    SystemUsersStatsResponse, TrafficRollupPoint, UserCountSeriesResponse, UserOnlineIpsResponse,
    WorkersHealthResponse,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::AuthContext;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct TimeRangeQuery {
    pub start: Option<String>,
    pub end: Option<String>,
    pub period: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UserCountSeriesQuery {
    pub metric: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub period: Option<String>,
    pub node_id: Option<String>,
    pub group_by_node: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct NodeUsageQuery {
    pub start: Option<String>,
    pub end: Option<String>,
    pub period: Option<String>,
    pub node_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct UserOnlineIpsQuery {
    pub node_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct PublicUsageQuery {
    pub range: Option<String>,
}

fn parse_ts_param(raw: &str) -> Result<i64, ApiError> {
    let trimmed = raw.trim();
    if let Ok(num) = trimmed.parse::<i64>() {
        return Ok(num);
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(dt.timestamp());
    }
    Err(ApiError::BadRequest(format!(
        "invalid timestamp '{trimmed}'; expected unix seconds or RFC3339"
    )))
}

fn resolve_range(
    start: Option<&str>,
    end: Option<&str>,
    period: Option<&str>,
) -> Result<(i64, i64, String), ApiError> {
    let now = Utc::now().timestamp();
    let end_ts = match end {
        Some(raw) if !raw.trim().is_empty() => parse_ts_param(raw)?,
        _ => now,
    };
    let period_str = period.unwrap_or("hour").trim().to_ascii_lowercase();
    let default_span = match period_str.as_str() {
        "minute" => 3600_i64 * 6,
        "day" => 86_400_i64 * 30,
        "month" => 86_400_i64 * 365,
        _ => 86_400_i64,
    };
    let start_ts = match start {
        Some(raw) if !raw.trim().is_empty() => parse_ts_param(raw)?,
        _ => end_ts.saturating_sub(default_span),
    };
    didvan_db::analytics::validate_stats_query(start_ts, end_ts, &period_str)
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    Ok((start_ts, end_ts, period_str))
}

pub async fn user_count_series(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<UserCountSeriesQuery>,
) -> Result<Json<UserCountSeriesResponse>, ApiError> {
    auth.require_role(AdminRole::ReadOnly)?;
    let metric = query
        .metric
        .as_deref()
        .unwrap_or("online")
        .trim()
        .to_ascii_lowercase();
    let (start_ts, end_ts, period) = resolve_range(
        query.start.as_deref(),
        query.end.as_deref(),
        query.period.as_deref(),
    )?;
    let node_id = query
        .node_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let group_by_node = query.group_by_node.unwrap_or(false);
    let data = state
        .db
        .query_user_count_series(&metric, start_ts, end_ts, &period, node_id, group_by_node)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    Ok(Json(data))
}

pub async fn admin_usage(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(query): Query<TimeRangeQuery>,
) -> Result<Json<AdminUsageResponse>, ApiError> {
    auth.require_role(AdminRole::Reseller)?;
    if auth.admin.role == AdminRole::Reseller && auth.admin.id != id {
        return Err(ApiError::Forbidden(
            "resellers can only view their own usage statistics".into(),
        ));
    }
    let (start_ts, end_ts, period) = resolve_range(
        query.start.as_deref(),
        query.end.as_deref(),
        query.period.as_deref(),
    )?;
    let usage = state
        .db
        .query_admin_usage(id, start_ts, end_ts, &period)
        .await?
        .ok_or_else(|| ApiError::NotFound("admin not found".into()))?;
    Ok(Json(usage))
}

pub async fn reset_admin_usage(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AdminView>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let settings = state.db.load_cleanup_settings().await.unwrap_or_default();
    let updated = state
        .db
        .reset_admin_traffic(id, settings.reset_usage_clean_chart_data)
        .await?
        .ok_or_else(|| ApiError::NotFound("admin not found".into()))?;
    let _ = state
        .db
        .clear_entity_reminders("admin", &id.to_string())
        .await;
    crate::webhooks::emit_structured_event(
        &state,
        "admin",
        "admin.reset_usage",
        Some(&auth.admin.username),
        &format!("Admin '{}' usage reset by {}", updated.username, auth.admin.username),
        serde_json::json!({ "admin_id": id, "username": updated.username }),
    )
    .await;
    let _ = state
        .db
        .insert_audit_log(
            Some(auth.admin.id),
            Some(&auth.admin.username),
            "admin.reset_usage",
            "admin",
            Some(&id.to_string()),
            "127.0.0.1",
            &serde_json::json!({
                "clean_chart_data": settings.reset_usage_clean_chart_data,
                "lifetime_used_traffic_bytes": updated.lifetime_used_traffic_bytes
            })
            .to_string(),
        )
        .await;
    Ok(Json(AdminView::from(&updated)))
}

pub async fn user_online_ips(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(query): Query<UserOnlineIpsQuery>,
) -> Result<Json<UserOnlineIpsResponse>, ApiError> {
    auth.require_role(AdminRole::Reseller)?;
    let user = state
        .db
        .get_user_by_id(id)
        .await?
        .ok_or_else(|| ApiError::NotFound("user not found".into()))?;
    if auth.admin.role == AdminRole::Reseller && user.owner_admin_id != Some(auth.admin.id) {
        return Err(ApiError::Forbidden(
            "user belongs to another owner".into(),
        ));
    }
    let nodes = state.db.list_nodes().await?;
    let entries = state.user_online_ips_snapshot(&user.username, &nodes, query.node_id);
    let unique: HashSet<&str> = entries
        .iter()
        .flat_map(|e| e.ips.iter().map(String::as_str))
        .collect();
    Ok(Json(UserOnlineIpsResponse {
        user_id: user.id,
        username: user.username,
        total_ips: unique.len(),
        nodes: entries,
    }))
}

pub async fn nodes_realtime_stats(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<Vec<NodeRealtimeStats>>, ApiError> {
    auth.require_role(AdminRole::ReadOnly)?;
    let nodes = state.db.list_nodes().await?;
    let now = Instant::now();
    let online_counts = state.online_users_count_by_node(&nodes);
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let cached = state.node_realtime_stats.get(&node.id).and_then(|entry| {
            let (ts, live_metrics) = entry.value();
            (now.duration_since(*ts) <= Duration::from_secs(90)).then(|| live_metrics.clone())
        });
        if let Some(mut live) = cached {
            live.status = node.status;
            live.online_users = usize::try_from(
                online_counts
                    .get(&node.id.to_string())
                    .copied()
                    .unwrap_or(0)
                    .max(0),
            )
            .unwrap_or(0);
            out.push(live);
        } else {
            out.push(NodeRealtimeStats {
                node_id: node.id,
                node_name: node.name,
                status: node.status,
                is_local: node.is_local,
                cpu_cores: 0,
                cpu_percent: node.cpu_percent,
                mem_used_bytes: node.memory_used_bytes,
                mem_total_bytes: 0,
                rx_bps: 0,
                tx_bps: 0,
                active_connections: node.active_connections,
                online_users: usize::try_from(
                    online_counts
                        .get(&node.id.to_string())
                        .copied()
                        .unwrap_or(0)
                        .max(0),
                )
                .unwrap_or(0),
                uptime_secs: 0,
                updated_at: node.last_seen_at,
            });
        }
    }
    Ok(Json(out))
}

pub async fn node_resource_stats(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(query): Query<TimeRangeQuery>,
) -> Result<Json<NodeResourceStatsResponse>, ApiError> {
    auth.require_role(AdminRole::ReadOnly)?;
    let (start_ts, end_ts, period) = resolve_range(
        query.start.as_deref(),
        query.end.as_deref(),
        query.period.as_deref(),
    )?;
    let data = state
        .db
        .query_node_resource_stats(id, start_ts, end_ts, &period)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    Ok(Json(data))
}

pub async fn nodes_usage_series(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<NodeUsageQuery>,
) -> Result<Json<NodeUsageSeriesResponse>, ApiError> {
    auth.require_role(AdminRole::ReadOnly)?;
    let (start_ts, end_ts, period) = resolve_range(
        query.start.as_deref(),
        query.end.as_deref(),
        query.period.as_deref(),
    )?;
    let data = state
        .db
        .query_node_usage_series(query.node_id, start_ts, end_ts, &period)
        .await
        .map_err(|e| match e {
            didvan_db::DbError::InvalidData(msg) => ApiError::BadRequest(msg),
            other => ApiError::Database(other),
        })?;
    Ok(Json(data))
}

pub async fn system_users_stats(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<SystemUsersStatsResponse>, ApiError> {
    auth.require_role(AdminRole::ReadOnly)?;
    let (total_users, active_users, on_hold_users, disabled_users, expired_users, limited_users) =
        state.db.system_users_breakdown().await?;
    let (total_up_bytes, total_down_bytes) = state.db.total_traffic_summary().await?;
    let online_map = state.online_users_snapshot();
    let online_users = online_map.len();
    let active_connections: usize = online_map.values().map(|&c| c as usize).sum();
    Ok(Json(SystemUsersStatsResponse {
        total_users,
        online_users,
        active_users,
        on_hold_users,
        disabled_users,
        expired_users,
        limited_users,
        total_up_bytes,
        total_down_bytes,
        active_connections,
    }))
}

pub async fn workers_health(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<WorkersHealthResponse>, ApiError> {
    auth.require_role(AdminRole::ReadOnly)?;
    Ok(Json(state.workers_health_snapshot()))
}

pub async fn get_cleanup_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<CleanupSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    Ok(Json(state.db.load_cleanup_settings().await?))
}

pub async fn update_cleanup_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CleanupSettings>,
) -> Result<Json<CleanupSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let saved = state
        .db
        .save_cleanup_settings(&req)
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
            "system.cleanup_settings.update",
            "settings",
            Some("cleanup_settings"),
            "127.0.0.1",
            &serde_json::to_string(&saved).unwrap_or_default(),
        )
        .await;
    Ok(Json(saved))
}

pub async fn run_cleanup_now(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<CleanupRunReport>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let started = Instant::now();
    let settings = state.db.load_cleanup_settings().await?;
    let report = match state
        .db
        .run_cleanup_and_rollup(&settings, Utc::now().timestamp())
        .await
    {
        Ok(rep) => {
            state.record_worker_tick(
                "cleanup",
                "ok",
                u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                None,
            );
            rep
        }
        Err(err) => {
            state.record_worker_tick(
                "cleanup",
                "error",
                u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                Some(err.to_string()),
            );
            return Err(ApiError::Database(err));
        }
    };
    let _ = state
        .db
        .insert_audit_log(
            Some(auth.admin.id),
            Some(&auth.admin.username),
            "system.cleanup.run",
            "system",
            None,
            "127.0.0.1",
            &serde_json::to_string(&report).unwrap_or_default(),
        )
        .await;
    Ok(Json(report))
}

pub async fn public_sub_usage(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Query(query): Query<PublicUsageQuery>,
) -> Result<Json<Vec<TrafficRollupPoint>>, ApiError> {
    let sub = state
        .db
        .get_subscription_by_token(&token)
        .await?
        .ok_or_else(|| ApiError::NotFound("subscription not found".into()))?;
    if !matches!(sub.status.as_str(), "active" | "on_hold") {
        return Err(ApiError::NotFound("subscription not available".into()));
    }
    let range = query.range.as_deref().unwrap_or("24h");
    if !matches!(range, "24h" | "7d" | "30d") {
        return Err(ApiError::BadRequest(
            "range must be one of 24h, 7d, or 30d".into(),
        ));
    }
    let points = state.db.query_user_traffic_history(sub.id, range).await?;
    Ok(Json(points))
}

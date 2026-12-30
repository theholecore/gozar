use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Datelike, TimeZone, Timelike, Utc};
use didvan_shared::{
    AdminUsageResponse, CleanupRunReport, CleanupSettings, NodeResourcePoint,
    NodeResourceStatsResponse, NodeUsageSeriesResponse, TrafficRollupPoint, UserCountPoint,
    UserCountSeriesResponse,
};
use sqlx::Row;
use uuid::Uuid;

use crate::{AdminRecord, Database, DbError, parse_uuid};

pub const CLEANUP_SETTINGS_KEY: &str = "cleanup_settings";
pub const MAX_USAGE_BUCKETS: usize = 5000;

#[derive(Default)]
struct ResourceAccum {
    cpu: f64,
    mem_used: f64,
    mem_total: f64,
    rx_bps: f64,
    tx_bps: f64,
    conns: f64,
    count: u64,
}

type EntityDayPoints = HashMap<(String, String), Vec<(i64, i64, i64)>>;
type NodeSampleRow = (String, i64, f64, i64, i64, i64, i64, i64);

pub fn validate_stats_query(start_ts: i64, end_ts: i64, period: &str) -> Result<(), DbError> {
    if !matches!(period, "minute" | "hour" | "day" | "month") {
        return Err(DbError::InvalidData(
            "period must be one of minute, hour, day, or month".into(),
        ));
    }
    if start_ts > end_ts {
        return Err(DbError::InvalidData("start must be <= end".into()));
    }
    let span = end_ts.saturating_sub(start_ts);
    let width = match period {
        "minute" => 60_i64,
        "hour" => 3600_i64,
        _ => return Ok(()),
    };
    let buckets = (span / width).saturating_add(1);
    if usize::try_from(buckets).unwrap_or(usize::MAX) > MAX_USAGE_BUCKETS {
        return Err(DbError::InvalidData(format!(
            "requested range exceeds {MAX_USAGE_BUCKETS} buckets for period '{period}'"
        )));
    }
    Ok(())
}

pub fn validate_cleanup_settings(settings: &CleanupSettings) -> Result<(), DbError> {
    let checks = [
        settings.expired_users_retention_days,
        settings.usage_history_retention_days,
        settings.node_stats_retention_days,
        settings.usage_rollup_hourly_after_days,
        settings.usage_rollup_half_day_after_days,
        settings.usage_rollup_daily_after_days,
    ];
    for value in checks.into_iter().flatten() {
        if value > 36_500 {
            return Err(DbError::InvalidData(
                "retention and rollup days must be <= 36500".into(),
            ));
        }
    }
    for value in [
        settings.usage_history_retention_days,
        settings.node_stats_retention_days,
        settings.usage_rollup_hourly_after_days,
        settings.usage_rollup_half_day_after_days,
        settings.usage_rollup_daily_after_days,
    ]
    .into_iter()
    .flatten()
    {
        if value == 0 {
            return Err(DbError::InvalidData(
                "history retention and rollup thresholds must be >= 1 day".into(),
            ));
        }
    }
    let tiers: Vec<u32> = [
        settings.usage_rollup_hourly_after_days,
        settings.usage_rollup_half_day_after_days,
        settings.usage_rollup_daily_after_days,
    ]
    .into_iter()
    .flatten()
    .collect();
    for pair in tiers.windows(2) {
        if pair[0] >= pair[1] {
            return Err(DbError::InvalidData(
                "usage rollup days must strictly increase from hourly to half-day to daily".into(),
            ));
        }
    }
    Ok(())
}

fn format_utc_ts(ts: i64) -> String {
    Utc.timestamp_opt(ts, 0)
        .single()
        .map_or_else(|| Utc::now().to_rfc3339(), |dt| dt.to_rfc3339())
}

fn floor_to_period(ts: i64, period: &str) -> i64 {
    match period {
        "minute" => ts.div_euclid(60) * 60,
        "day" => ts.div_euclid(86_400) * 86_400,
        "month" => Utc
            .timestamp_opt(ts, 0)
            .single()
            .and_then(|dt| Utc.with_ymd_and_hms(dt.year(), dt.month(), 1, 0, 0, 0).single())
            .map_or_else(|| ts.div_euclid(86_400) * 86_400, |dt| dt.timestamp()),
        _ => ts.div_euclid(3600) * 3600,
    }
}

fn parse_rollup_bucket_ts(raw: &str) -> Option<i64> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.timestamp());
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        return date.and_hms_opt(0, 0, 0).map(|ndt| ndt.and_utc().timestamp());
    }
    None
}

fn format_half_day_bucket(ts: i64) -> String {
    let dt = Utc
        .timestamp_opt(ts, 0)
        .single()
        .unwrap_or_else(Utc::now);
    let hour = if dt.hour() < 12 { 0 } else { 12 };
    format!(
        "{:04}-{:02}-{:02}T{:02}:00:00Z",
        dt.year(),
        dt.month(),
        dt.day(),
        hour
    )
}

fn format_day_bucket(ts: i64) -> String {
    let dt = Utc
        .timestamp_opt(ts, 0)
        .single()
        .unwrap_or_else(Utc::now);
    dt.format("%Y-%m-%d").to_string()
}

impl Database {
    pub async fn load_cleanup_settings(&self) -> Result<CleanupSettings, DbError> {
        let raw = self.get_setting(CLEANUP_SETTINGS_KEY).await?;
        let Some(text) = raw else {
            return Ok(CleanupSettings::default());
        };
        Ok(serde_json::from_str::<CleanupSettings>(&text).unwrap_or_default())
    }

    pub async fn save_cleanup_settings(
        &self,
        settings: &CleanupSettings,
    ) -> Result<CleanupSettings, DbError> {
        validate_cleanup_settings(settings)?;
        let encoded =
            serde_json::to_string(settings).map_err(|e| DbError::InvalidData(e.to_string()))?;
        self.set_setting(CLEANUP_SETTINGS_KEY, &encoded).await?;
        Ok(settings.clone())
    }

    pub async fn record_user_count_sample(
        &self,
        bucket_ts: i64,
        node_id: &str,
        online_count: i64,
        expired_count: i64,
        limited_count: i64,
    ) -> Result<(), DbError> {
        let aligned = bucket_ts.div_euclid(60) * 60;
        sqlx::query(
            "INSERT INTO user_count_samples (bucket_ts, node_id, online_count, expired_count, limited_count) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(bucket_ts, node_id) DO UPDATE SET \
             online_count = MAX(online_count, excluded.online_count), \
             expired_count = excluded.expired_count, \
             limited_count = excluded.limited_count",
        )
        .bind(aligned)
        .bind(node_id)
        .bind(online_count)
        .bind(expired_count)
        .bind(limited_count)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn query_user_count_series(
        &self,
        metric: &str,
        start_ts: i64,
        end_ts: i64,
        period: &str,
        node_id: Option<&str>,
        group_by_node: bool,
    ) -> Result<UserCountSeriesResponse, DbError> {
        if !matches!(metric, "online" | "expired" | "limited") {
            return Err(DbError::InvalidData(
                "metric must be one of online, expired, or limited".into(),
            ));
        }
        if metric != "online" && (node_id.is_some() || group_by_node) {
            return Err(DbError::InvalidData(
                "only online metric supports node_id or group_by_node".into(),
            ));
        }
        validate_stats_query(start_ts, end_ts, period)?;

        let rows: Vec<(i64, String, i64, i64, i64)> = if let Some(target_node) = node_id {
            sqlx::query_as(
                "SELECT bucket_ts, node_id, online_count, expired_count, limited_count \
                 FROM user_count_samples \
                 WHERE node_id = ?1 AND bucket_ts >= ?2 AND bucket_ts <= ?3 \
                 ORDER BY bucket_ts ASC",
            )
            .bind(target_node)
            .bind(start_ts)
            .bind(end_ts)
            .fetch_all(self.pool())
            .await?
        } else if group_by_node {
            sqlx::query_as(
                "SELECT bucket_ts, node_id, online_count, expired_count, limited_count \
                 FROM user_count_samples \
                 WHERE node_id <> 'all' AND bucket_ts >= ?1 AND bucket_ts <= ?2 \
                 ORDER BY bucket_ts ASC",
            )
            .bind(start_ts)
            .bind(end_ts)
            .fetch_all(self.pool())
            .await?
        } else {
            sqlx::query_as(
                "SELECT bucket_ts, node_id, online_count, expired_count, limited_count \
                 FROM user_count_samples \
                 WHERE node_id = 'all' AND bucket_ts >= ?1 AND bucket_ts <= ?2 \
                 ORDER BY bucket_ts ASC",
            )
            .bind(start_ts)
            .bind(end_ts)
            .fetch_all(self.pool())
            .await?
        };

        let mut grouped: BTreeMap<String, BTreeMap<i64, i64>> = BTreeMap::new();
        let mut max_count = 0_i64;
        for (ts, n_id, online, expired, limited) in rows {
            let value = match metric {
                "online" => online,
                "expired" => expired,
                _ => limited,
            };
            let series_key = if group_by_node {
                n_id
            } else {
                node_id.unwrap_or("all").to_owned()
            };
            let bucket = floor_to_period(ts, period);
            let entry = grouped
                .entry(series_key)
                .or_default()
                .entry(bucket)
                .or_insert(0);
            if value > *entry {
                *entry = value;
            }
            if value > max_count {
                max_count = value;
            }
        }

        let series: BTreeMap<String, Vec<UserCountPoint>> = grouped
            .into_iter()
            .map(|(key, buckets)| {
                let points = buckets
                    .into_iter()
                    .map(|(b_ts, count)| UserCountPoint {
                        bucket_ts: format_utc_ts(b_ts),
                        count,
                    })
                    .collect();
                (key, points)
            })
            .collect();

        Ok(UserCountSeriesResponse {
            metric: metric.to_owned(),
            period: period.to_owned(),
            start: format_utc_ts(start_ts),
            end: format_utc_ts(end_ts),
            count_during_period: max_count,
            series,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn record_node_resource_sample(
        &self,
        node_id: Uuid,
        sampled_at: i64,
        cpu_percent: f32,
        mem_used_bytes: u64,
        mem_total_bytes: u64,
        rx_bps: u64,
        tx_bps: u64,
        active_connections: usize,
    ) -> Result<(), DbError> {
        let aligned = sampled_at.div_euclid(60) * 60;
        sqlx::query(
            "INSERT INTO node_resource_samples \
             (node_id, sampled_at, cpu_percent, mem_used_bytes, mem_total_bytes, rx_bps, tx_bps, active_connections) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT(node_id, sampled_at) DO UPDATE SET \
             cpu_percent = excluded.cpu_percent, \
             mem_used_bytes = excluded.mem_used_bytes, \
             mem_total_bytes = excluded.mem_total_bytes, \
             rx_bps = excluded.rx_bps, \
             tx_bps = excluded.tx_bps, \
             active_connections = excluded.active_connections",
        )
        .bind(node_id.to_string())
        .bind(aligned)
        .bind(f64::from(cpu_percent))
        .bind(i64::try_from(mem_used_bytes).unwrap_or(i64::MAX))
        .bind(i64::try_from(mem_total_bytes).unwrap_or(i64::MAX))
        .bind(i64::try_from(rx_bps).unwrap_or(i64::MAX))
        .bind(i64::try_from(tx_bps).unwrap_or(i64::MAX))
        .bind(i64::try_from(active_connections).unwrap_or(i64::MAX))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn query_node_resource_stats(
        &self,
        node_id: Uuid,
        start_ts: i64,
        end_ts: i64,
        period: &str,
    ) -> Result<NodeResourceStatsResponse, DbError> {
        validate_stats_query(start_ts, end_ts, period)?;
        let rows: Vec<(i64, f64, i64, i64, i64, i64, i64)> = sqlx::query_as(
            "SELECT sampled_at, cpu_percent, mem_used_bytes, mem_total_bytes, rx_bps, tx_bps, active_connections \
             FROM node_resource_samples \
             WHERE node_id = ?1 AND sampled_at >= ?2 AND sampled_at <= ?3 \
             ORDER BY sampled_at ASC",
        )
        .bind(node_id.to_string())
        .bind(start_ts)
        .bind(end_ts)
        .fetch_all(self.pool())
        .await?;

        let mut acc: BTreeMap<i64, ResourceAccum> = BTreeMap::new();
        for (ts, cpu, mem_used, mem_total, rx, tx, conns) in rows {
            let bucket = floor_to_period(ts, period);
            let entry = acc.entry(bucket).or_default();
            entry.cpu += cpu;
            entry.mem_used += mem_used as f64;
            entry.mem_total += mem_total as f64;
            entry.rx_bps += rx as f64;
            entry.tx_bps += tx as f64;
            entry.conns += conns as f64;
            entry.count += 1;
        }

        let points = acc
            .into_iter()
            .map(|(b_ts, slot)| {
                let n = slot.count.max(1) as f64;
                let avg_mem_used = (slot.mem_used / n).round() as i64;
                let avg_mem_total = (slot.mem_total / n).round() as i64;
                let mem_pct = if avg_mem_total > 0 {
                    (avg_mem_used as f64 * 100.0 / avg_mem_total as f64).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                NodeResourcePoint {
                    bucket_ts: format_utc_ts(b_ts),
                    cpu_percent: ((slot.cpu / n) * 100.0).round() / 100.0,
                    mem_usage_percent: (mem_pct * 100.0).round() / 100.0,
                    mem_used_bytes: avg_mem_used,
                    mem_total_bytes: avg_mem_total,
                    rx_bps: (slot.rx_bps / n).round(),
                    tx_bps: (slot.tx_bps / n).round(),
                    active_connections: ((slot.conns / n) * 100.0).round() / 100.0,
                }
            })
            .collect();

        Ok(NodeResourceStatsResponse {
            node_id,
            period: period.to_owned(),
            start: format_utc_ts(start_ts),
            end: format_utc_ts(end_ts),
            points,
        })
    }

    #[allow(clippy::too_many_lines)]
    pub async fn query_entity_usage_series(
        &self,
        entity_type: &str,
        entity_id: Option<&str>,
        start_ts: i64,
        end_ts: i64,
        period: &str,
    ) -> Result<BTreeMap<String, Vec<TrafficRollupPoint>>, DbError> {
        validate_stats_query(start_ts, end_ts, period)?;
        let use_daily_only = matches!(period, "day" | "month");
        let rows: Vec<(String, String, String, i64, i64)> = if let Some(eid) = entity_id {
            sqlx::query_as(
                "SELECT entity_id, bucket_ts, resolution, bytes_up, bytes_down \
                 FROM traffic_rollups \
                 WHERE entity_type = ?1 AND entity_id = ?2 \
                 ORDER BY bucket_ts ASC",
            )
            .bind(entity_type)
            .bind(eid)
            .fetch_all(self.pool())
            .await?
        } else {
            sqlx::query_as(
                "SELECT entity_id, bucket_ts, resolution, bytes_up, bytes_down \
                 FROM traffic_rollups \
                 WHERE entity_type = ?1 \
                 ORDER BY bucket_ts ASC",
            )
            .bind(entity_type)
            .fetch_all(self.pool())
            .await?
        };

        let mut preferred_by_entity_day: EntityDayPoints = HashMap::new();
        let mut fallback_daily: HashMap<(String, String), (i64, i64, i64)> = HashMap::new();

        for (eid, bucket_str, res, up, down) in rows {
            let Some(ts) = parse_rollup_bucket_ts(&bucket_str) else {
                continue;
            };
            if ts < floor_to_period(start_ts, "day") || ts > end_ts {
                continue;
            }
            let day_key = format_day_bucket(ts);
            if res == "daily" {
                let entry = fallback_daily
                    .entry((eid, day_key))
                    .or_insert((ts, 0, 0));
                entry.1 = entry.1.saturating_add(up);
                entry.2 = entry.2.saturating_add(down);
            } else if !use_daily_only
                && matches!(res.as_str(), "hourly" | "half_day")
                && ts >= start_ts
                && ts <= end_ts
            {
                preferred_by_entity_day
                    .entry((eid, day_key))
                    .or_default()
                    .push((ts, up, down));
            }
        }

        let mut grouped: BTreeMap<String, BTreeMap<i64, (i64, i64)>> = BTreeMap::new();
        if use_daily_only {
            for ((eid, _), (ts, up, down)) in fallback_daily {
                if ts < floor_to_period(start_ts, period) || ts > end_ts {
                    continue;
                }
                let b = floor_to_period(ts, period);
                let slot = grouped.entry(eid).or_default().entry(b).or_insert((0, 0));
                slot.0 = slot.0.saturating_add(up);
                slot.1 = slot.1.saturating_add(down);
            }
        } else {
            for ((eid, day_key), (ts, up, down)) in fallback_daily {
                if let Some(fine_points) = preferred_by_entity_day.remove(&(eid.clone(), day_key)) {
                    for (fts, fup, fdown) in fine_points {
                        let b = floor_to_period(fts, period);
                        let slot = grouped
                            .entry(eid.clone())
                            .or_default()
                            .entry(b)
                            .or_insert((0, 0));
                        slot.0 = slot.0.saturating_add(fup);
                        slot.1 = slot.1.saturating_add(fdown);
                    }
                } else if ts >= floor_to_period(start_ts, period) && ts <= end_ts {
                    let b = floor_to_period(ts, period);
                    let slot = grouped.entry(eid).or_default().entry(b).or_insert((0, 0));
                    slot.0 = slot.0.saturating_add(up);
                    slot.1 = slot.1.saturating_add(down);
                }
            }
            for ((eid, _), fine_points) in preferred_by_entity_day {
                for (fts, fup, fdown) in fine_points {
                    let b = floor_to_period(fts, period);
                    let slot = grouped
                        .entry(eid.clone())
                        .or_default()
                        .entry(b)
                        .or_insert((0, 0));
                    slot.0 = slot.0.saturating_add(fup);
                    slot.1 = slot.1.saturating_add(fdown);
                }
            }
        }

        Ok(grouped
            .into_iter()
            .map(|(eid, buckets)| {
                let points = buckets
                    .into_iter()
                    .map(|(b_ts, (bytes_up, bytes_down))| TrafficRollupPoint {
                        bucket_ts: format_utc_ts(b_ts),
                        bytes_up,
                        bytes_down,
                    })
                    .collect();
                (eid, points)
            })
            .collect())
    }

    pub async fn query_admin_usage(
        &self,
        admin_id: Uuid,
        start_ts: i64,
        end_ts: i64,
        period: &str,
    ) -> Result<Option<AdminUsageResponse>, DbError> {
        let Some(admin) = self.get_admin_by_id(admin_id).await? else {
            return Ok(None);
        };
        let series = self
            .query_entity_usage_series("admin", Some(&admin_id.to_string()), start_ts, end_ts, period)
            .await?;
        let points = series.get(&admin_id.to_string()).cloned().unwrap_or_default();
        Ok(Some(AdminUsageResponse {
            admin_id: admin.id,
            username: admin.username,
            used_traffic_bytes: admin.used_traffic_bytes,
            lifetime_used_traffic_bytes: admin.lifetime_used_traffic_bytes,
            period: period.to_owned(),
            start: format_utc_ts(start_ts),
            end: format_utc_ts(end_ts),
            points,
        }))
    }

    pub async fn reset_admin_traffic(
        &self,
        admin_id: Uuid,
        clean_chart_data: bool,
    ) -> Result<Option<AdminRecord>, DbError> {
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool().begin_with("BEGIN IMMEDIATE").await?;
        let res = sqlx::query(
            "UPDATE admins SET used_traffic_bytes = 0, updated_at = ?1 WHERE id = ?2",
        )
        .bind(&now)
        .bind(admin_id.to_string())
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            tx.rollback().await?;
            return Ok(None);
        }
        if clean_chart_data {
            sqlx::query("DELETE FROM traffic_rollups WHERE entity_type = 'admin' AND entity_id = ?1")
                .bind(admin_id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        self.get_admin_by_id(admin_id).await
    }

    pub async fn query_node_usage_series(
        &self,
        node_id: Option<Uuid>,
        start_ts: i64,
        end_ts: i64,
        period: &str,
    ) -> Result<NodeUsageSeriesResponse, DbError> {
        let target = node_id.map(|id| id.to_string());
        let series = self
            .query_entity_usage_series("node", target.as_deref(), start_ts, end_ts, period)
            .await?;
        Ok(NodeUsageSeriesResponse {
            period: period.to_owned(),
            start: format_utc_ts(start_ts),
            end: format_utc_ts(end_ts),
            series,
        })
    }

    pub async fn system_users_breakdown(&self) -> Result<(i64, i64, i64, i64, i64, i64), DbError> {
        let row = sqlx::query(
            "SELECT \
             COUNT(*) AS total, \
             COALESCE(SUM(CASE WHEN status = 'active' THEN 1 ELSE 0 END), 0) AS active_cnt, \
             COALESCE(SUM(CASE WHEN status = 'on_hold' THEN 1 ELSE 0 END), 0) AS on_hold_cnt, \
             COALESCE(SUM(CASE WHEN status = 'disabled' THEN 1 ELSE 0 END), 0) AS disabled_cnt, \
             COALESCE(SUM(CASE WHEN status = 'expired' THEN 1 ELSE 0 END), 0) AS expired_cnt, \
             COALESCE(SUM(CASE WHEN status = 'limited' THEN 1 ELSE 0 END), 0) AS limited_cnt \
             FROM users",
        )
        .fetch_one(self.pool())
        .await?;
        Ok((
            row.try_get("total")?,
            row.try_get("active_cnt")?,
            row.try_get("on_hold_cnt")?,
            row.try_get("disabled_cnt")?,
            row.try_get("expired_cnt")?,
            row.try_get("limited_cnt")?,
        ))
    }

    #[allow(clippy::too_many_lines)]
    pub async fn run_cleanup_and_rollup(
        &self,
        settings: &CleanupSettings,
        now_ts: i64,
    ) -> Result<CleanupRunReport, DbError> {
        validate_cleanup_settings(settings)?;
        let mut report = CleanupRunReport::default();
        let mut tx = self.pool().begin_with("BEGIN IMMEDIATE").await?;

        if let Some(days) = settings.expired_users_retention_days {
            let cutoff_ts = now_ts.saturating_sub(i64::from(days).saturating_mul(86_400));
            let cutoff_iso = format_utc_ts(cutoff_ts);
            let res = if settings.include_limited_users {
                sqlx::query(
                    "DELETE FROM users WHERE \
                     (status = 'expired' AND COALESCE(expire_at, updated_at) < ?1) \
                     OR (status = 'limited' AND updated_at < ?1)",
                )
                .bind(&cutoff_iso)
                .execute(&mut *tx)
                .await?
            } else {
                sqlx::query(
                    "DELETE FROM users WHERE status = 'expired' AND COALESCE(expire_at, updated_at) < ?1",
                )
                .bind(&cutoff_iso)
                .execute(&mut *tx)
                .await?
            };
            report.deleted_users = res.rows_affected();
        }

        if let Some(half_day_after) = settings.usage_rollup_half_day_after_days {
            let cutoff = now_ts.saturating_sub(i64::from(half_day_after).saturating_mul(86_400));
            let rows: Vec<(i64, String, String, String, i64, i64)> = sqlx::query_as(
                "SELECT id, entity_type, entity_id, bucket_ts, bytes_up, bytes_down \
                 FROM traffic_rollups WHERE resolution = 'hourly'",
            )
            .fetch_all(&mut *tx)
            .await?;
            let mut merged: HashMap<(String, String, String), (i64, i64)> = HashMap::new();
            let mut delete_ids = Vec::new();
            for (row_id, etype, eid, b_str, up, down) in rows {
                if let Some(ts) = parse_rollup_bucket_ts(&b_str)
                    && ts < cutoff
                {
                    let target_bucket = format_half_day_bucket(ts);
                    let slot = merged
                        .entry((etype, eid, target_bucket))
                        .or_insert((0, 0));
                    slot.0 = slot.0.saturating_add(up);
                    slot.1 = slot.1.saturating_add(down);
                    delete_ids.push(row_id);
                }
            }
            for ((etype, eid, bucket), (up, down)) in merged {
                sqlx::query(
                    "INSERT INTO traffic_rollups (entity_type, entity_id, bucket_ts, resolution, bytes_up, bytes_down) \
                     VALUES (?1, ?2, ?3, 'half_day', ?4, ?5) \
                     ON CONFLICT(entity_type, entity_id, bucket_ts, resolution) DO UPDATE SET \
                     bytes_up = bytes_up + excluded.bytes_up, bytes_down = bytes_down + excluded.bytes_down",
                )
                .bind(etype)
                .bind(eid)
                .bind(bucket)
                .bind(up)
                .bind(down)
                .execute(&mut *tx)
                .await?;
            }
            for row_id in delete_ids {
                sqlx::query("DELETE FROM traffic_rollups WHERE id = ?1")
                    .bind(row_id)
                    .execute(&mut *tx)
                    .await?;
                report.rolled_up_rows = report.rolled_up_rows.saturating_add(1);
            }
        }

        if let Some(daily_after) = settings.usage_rollup_daily_after_days {
            let cutoff = now_ts.saturating_sub(i64::from(daily_after).saturating_mul(86_400));
            let rows: Vec<(i64, String)> = sqlx::query_as(
                "SELECT id, bucket_ts FROM traffic_rollups WHERE resolution IN ('hourly', 'half_day')",
            )
            .fetch_all(&mut *tx)
            .await?;
            for (row_id, b_str) in rows {
                if let Some(ts) = parse_rollup_bucket_ts(&b_str)
                    && ts < cutoff
                {
                    sqlx::query("DELETE FROM traffic_rollups WHERE id = ?1")
                        .bind(row_id)
                        .execute(&mut *tx)
                        .await?;
                    report.rolled_up_rows = report.rolled_up_rows.saturating_add(1);
                }
            }
        }

        if let Some(hourly_after) = settings.usage_rollup_hourly_after_days {
            let cutoff = now_ts.saturating_sub(i64::from(hourly_after).saturating_mul(86_400));
            let rows: Vec<NodeSampleRow> = sqlx::query_as(
                "SELECT node_id, sampled_at, cpu_percent, mem_used_bytes, mem_total_bytes, rx_bps, tx_bps, active_connections \
                 FROM node_resource_samples WHERE sampled_at < ?1",
            )
            .bind(cutoff)
            .fetch_all(&mut *tx)
            .await?;
            let mut by_hour: HashMap<(String, i64), ResourceAccum> = HashMap::new();
            for (nid, ts, cpu, mu, mt, rx, tx_b, conns) in &rows {
                let hour_ts = ts.div_euclid(3600) * 3600;
                let entry = by_hour.entry((nid.clone(), hour_ts)).or_default();
                entry.cpu += *cpu;
                entry.mem_used += *mu as f64;
                entry.mem_total += *mt as f64;
                entry.rx_bps += *rx as f64;
                entry.tx_bps += *tx_b as f64;
                entry.conns += *conns as f64;
                entry.count += 1;
            }
            if by_hour.values().any(|v| v.count > 1) {
                sqlx::query("DELETE FROM node_resource_samples WHERE sampled_at < ?1")
                    .bind(cutoff)
                    .execute(&mut *tx)
                    .await?;
                let collapsed = rows.len().saturating_sub(by_hour.len());
                report.rolled_up_rows =
                    report.rolled_up_rows.saturating_add(collapsed as u64);
                for ((nid, hour_ts), slot) in by_hour {
                    let n = slot.count.max(1) as f64;
                    sqlx::query(
                        "INSERT INTO node_resource_samples \
                         (node_id, sampled_at, cpu_percent, mem_used_bytes, mem_total_bytes, rx_bps, tx_bps, active_connections) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    )
                    .bind(nid)
                    .bind(hour_ts)
                    .bind(slot.cpu / n)
                    .bind((slot.mem_used / n).round() as i64)
                    .bind((slot.mem_total / n).round() as i64)
                    .bind((slot.rx_bps / n).round() as i64)
                    .bind((slot.tx_bps / n).round() as i64)
                    .bind((slot.conns / n).round() as i64)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }

        if let Some(days) = settings.usage_history_retention_days {
            let cutoff_ts = now_ts.saturating_sub(i64::from(days).saturating_mul(86_400));
            let cutoff_hour = cutoff_ts.div_euclid(3600);
            let res_hist = sqlx::query("DELETE FROM user_traffic_history WHERE bucket_hour < ?1")
                .bind(cutoff_hour)
                .execute(&mut *tx)
                .await?;
            report.deleted_user_history_rows = res_hist.rows_affected();

            let res_counts = sqlx::query("DELETE FROM user_count_samples WHERE bucket_ts < ?1")
                .bind(cutoff_ts)
                .execute(&mut *tx)
                .await?;
            report.deleted_user_count_rows = res_counts.rows_affected();

            let rollup_rows: Vec<(i64, String)> =
                sqlx::query_as("SELECT id, bucket_ts FROM traffic_rollups")
                    .fetch_all(&mut *tx)
                    .await?;
            for (row_id, b_str) in rollup_rows {
                if let Some(ts) = parse_rollup_bucket_ts(&b_str)
                    && ts < cutoff_ts
                {
                    sqlx::query("DELETE FROM traffic_rollups WHERE id = ?1")
                        .bind(row_id)
                        .execute(&mut *tx)
                        .await?;
                    report.deleted_rollup_rows = report.deleted_rollup_rows.saturating_add(1);
                }
            }
        }

        if let Some(days) = settings.node_stats_retention_days {
            let cutoff_ts = now_ts.saturating_sub(i64::from(days).saturating_mul(86_400));
            let res_node = sqlx::query("DELETE FROM node_resource_samples WHERE sampled_at < ?1")
                .bind(cutoff_ts)
                .execute(&mut *tx)
                .await?;
            report.deleted_node_stats_rows = res_node.rows_affected();
        }

        tx.commit().await?;
        Ok(report)
    }

    pub async fn resolve_node_id_by_name(&self, name: Option<&str>) -> Result<Option<Uuid>, DbError> {
        let row = if let Some(node_name) = name {
            sqlx::query("SELECT id FROM nodes WHERE name = ?1 AND is_local = 0 LIMIT 1")
                .bind(node_name)
                .fetch_optional(self.pool())
                .await?
        } else {
            sqlx::query("SELECT id FROM nodes WHERE is_local = 1 LIMIT 1")
                .fetch_optional(self.pool())
                .await?
        };
        let Some(r) = row else {
            return Ok(None);
        };
        let id_str: String = r.try_get("id")?;
        Ok(Some(parse_uuid(&id_str)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use didvan_shared::{AdminRole, AgentTrafficDelta, TrafficSnapshot};

    #[test]
    fn bucket_limit_rejects_excessive_minute_range() {
        let start = 1_700_000_000_i64;
        let too_long = start + (MAX_USAGE_BUCKETS as i64 + 10) * 60;
        assert!(validate_stats_query(start, too_long, "minute").is_err());
        assert!(validate_stats_query(start, start + 3600, "minute").is_ok());
        assert!(validate_stats_query(start, start + 86_400 * 400, "day").is_ok());
        assert!(validate_stats_query(start + 10, start, "hour").is_err());
    }

    #[test]
    fn cleanup_settings_rejects_non_increasing_rollup_order() {
        let bad = CleanupSettings {
            usage_rollup_hourly_after_days: Some(30),
            usage_rollup_half_day_after_days: Some(15),
            usage_rollup_daily_after_days: Some(90),
            ..CleanupSettings::default()
        };
        assert!(validate_cleanup_settings(&bad).is_err());
        assert!(validate_cleanup_settings(&CleanupSettings::default()).is_ok());
    }

    #[tokio::test]
    async fn admin_usage_and_reset_preserve_lifetime_traffic() -> Result<(), DbError> {
        let db = Database::connect("sqlite::memory:").await?;
        db.ensure_local_node().await?;
        let admin = db
            .create_admin("reseller1", "hash", AdminRole::Reseller)
            .await?;
        db.create_user(
            "alice",
            None,
            "active",
            0,
            None,
            None,
            0,
            "tok-alice",
            "none",
            Some(admin.id),
        )
        .await?;

        let snap = TrafficSnapshot {
            runtime_id: Uuid::new_v4(),
            durable: false,
            applied_lease: None,
            raw_users: None,
            users: vec![AgentTrafficDelta {
                name: "alice".into(),
                bytes_up: 1000,
                bytes_down: 2500,
                unsettled: 0,
            }],
            inbounds: vec![],
        };
        db.apply_snapshot(None, &snap).await?;

        let now = Utc::now().timestamp();
        let usage = db
            .query_admin_usage(admin.id, now - 7200, now + 3600, "hour")
            .await?
            .ok_or(DbError::NotFound)?;
        assert_eq!(usage.used_traffic_bytes, 3500);
        assert_eq!(usage.lifetime_used_traffic_bytes, 3500);
        assert!(!usage.points.is_empty());

        let reset = db
            .reset_admin_traffic(admin.id, true)
            .await?
            .ok_or(DbError::NotFound)?;
        assert_eq!(reset.used_traffic_bytes, 0);
        assert_eq!(reset.lifetime_used_traffic_bytes, 3500);

        let after = db
            .query_admin_usage(admin.id, now - 7200, now + 3600, "hour")
            .await?
            .ok_or(DbError::NotFound)?;
        assert!(after.points.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn user_count_series_and_cleanup_retention_work() -> Result<(), DbError> {
        let db = Database::connect("sqlite::memory:").await?;
        let local_id = db.ensure_local_node().await?;
        let now = 1_770_000_000_i64;
        db.record_user_count_sample(now - 3600, "all", 12, 3, 1)
            .await?;
        db.record_user_count_sample(now - 1800, "all", 18, 4, 2)
            .await?;
        db.record_user_count_sample(now - 1800, &local_id.to_string(), 10, 0, 0)
            .await?;

        let series = db
            .query_user_count_series("online", now - 7200, now, "hour", None, false)
            .await?;
        assert_eq!(series.count_during_period, 18);
        assert_eq!(series.series.get("all").map(Vec::len), Some(2));

        let grouped = db
            .query_user_count_series("online", now - 7200, now, "hour", None, true)
            .await?;
        assert!(grouped.series.contains_key(&local_id.to_string()));
        assert!(
            db.query_user_count_series("expired", now - 7200, now, "hour", None, true)
                .await
                .is_err()
        );

        let old_ts = now - 40 * 86_400;
        db.record_node_resource_sample(local_id, old_ts, 20.0, 100, 1000, 50, 60, 2)
            .await?;
        db.record_node_resource_sample(local_id, old_ts + 60, 40.0, 200, 1000, 150, 140, 4)
            .await?;
        db.record_node_resource_sample(local_id, now - 60, 15.0, 300, 1000, 20, 30, 1)
            .await?;

        let settings = CleanupSettings {
            expired_users_retention_days: None,
            include_limited_users: false,
            usage_history_retention_days: Some(90),
            node_stats_retention_days: Some(30),
            usage_rollup_hourly_after_days: Some(7),
            usage_rollup_half_day_after_days: Some(30),
            usage_rollup_daily_after_days: Some(90),
            reset_usage_clean_chart_data: false,
            record_node_stats: true,
        };
        let report = db.run_cleanup_and_rollup(&settings, now).await?;
        assert_eq!(report.deleted_node_stats_rows, 1);

        let remaining = db
            .query_node_resource_stats(local_id, now - 3600, now, "minute")
            .await?;
        assert_eq!(remaining.points.len(), 1);
        Ok(())
    }
}

use std::collections::BTreeMap;
use std::net::SocketAddr;

use axum::Json;
use axum::extract::{ConnectInfo, Extension, State};
use axum::http::HeaderMap;
use axum_extra::extract::CookieJar;
use chrono::{Duration, Utc};
use didvan_shared::{
    AdminRole, AdminView, LoginResponse, TelegramMiniAppLoginRequest, TelegramMiniAppSettings,
    UpdateTelegramMiniAppSettingsRequest,
};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::auth::{AuthContext, password};
use crate::error::ApiError;
use crate::routes::auth::{SESSION_TTL_HOURS, build_session_cookie};
use crate::state::AppState;

type HmacSha256 = Hmac<Sha256>;

const MINIAPP_SETTINGS_KEY: &str = "telegram_miniapp_settings";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct StoredMiniAppSettings {
    enabled: bool,
    bot_username: String,
    bot_token_enc: Option<String>,
    max_auth_age_secs: i64,
}

#[derive(Debug, Deserialize)]
struct TelegramInitUser {
    id: i64,
}

async fn load_stored(state: &AppState) -> Result<StoredMiniAppSettings, ApiError> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM settings WHERE key = ?1")
            .bind(MINIAPP_SETTINGS_KEY)
            .fetch_optional(state.db.pool())
            .await
            .map_err(didvan_db::DbError::Sqlx)?;
    let mut cfg = raw
        .and_then(|s| serde_json::from_str::<StoredMiniAppSettings>(&s).ok())
        .unwrap_or_default();
    if cfg.max_auth_age_secs <= 0 {
        cfg.max_auth_age_secs = 86_400;
    }
    Ok(cfg)
}

fn parse_init_data_pairs(init_data: &str) -> BTreeMap<String, String> {
    let mut pairs = BTreeMap::new();
    let probe = format!("http://localhost/?{init_data}");
    if let Ok(parsed) = reqwest::Url::parse(&probe) {
        for (k, v) in parsed.query_pairs() {
            pairs.insert(k.into_owned(), v.into_owned());
        }
    }
    pairs
}

pub fn verify_telegram_init_data(
    init_data: &str,
    bot_token: &str,
    max_auth_age_secs: i64,
    now_ts: i64,
) -> Result<i64, String> {
    let mut pairs = parse_init_data_pairs(init_data);
    let received_hash = pairs
        .remove("hash")
        .ok_or_else(|| "missing Telegram initData hash".to_owned())?;
    let auth_date: i64 = pairs
        .get("auth_date")
        .and_then(|v| v.parse::<i64>().ok())
        .ok_or_else(|| "missing or invalid auth_date".to_owned())?;
    let age = now_ts.saturating_sub(auth_date);
    if age < -300 || age > max_auth_age_secs.max(60) {
        return Err("Telegram initData expired".to_owned());
    }
    let data_check_string = pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut secret_mac = HmacSha256::new_from_slice(b"WebAppData")
        .map_err(|_| "HMAC key error".to_owned())?;
    secret_mac.update(bot_token.as_bytes());
    let secret_key = secret_mac.finalize().into_bytes();

    let mut data_mac = HmacSha256::new_from_slice(&secret_key)
        .map_err(|_| "HMAC data key error".to_owned())?;
    data_mac.update(data_check_string.as_bytes());
    let expected = data_mac.finalize().into_bytes();

    let mut expected_hex = String::with_capacity(expected.len() * 2);
    for b in expected {
        use std::fmt::Write;
        let _ = write!(expected_hex, "{b:02x}");
    }
    let normalized = received_hash.trim().to_ascii_lowercase();
    if normalized.len() != expected_hex.len()
        || !bool::from(normalized.as_bytes().ct_eq(expected_hex.as_bytes()))
    {
        return Err("invalid Telegram initData signature".to_owned());
    }

    let user_raw = pairs
        .get("user")
        .ok_or_else(|| "missing Telegram user object".to_owned())?;
    let user: TelegramInitUser =
        serde_json::from_str(user_raw).map_err(|_| "invalid Telegram user JSON".to_owned())?;
    Ok(user.id)
}

pub async fn get_telegram_miniapp_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<TelegramMiniAppSettings>, ApiError> {
    auth.require_role(AdminRole::Admin)?;
    let cfg = load_stored(&state).await?;
    Ok(Json(TelegramMiniAppSettings {
        enabled: cfg.enabled,
        bot_username: cfg.bot_username,
        has_bot_token: cfg.bot_token_enc.is_some_and(|s| !s.is_empty()),
        max_auth_age_secs: cfg.max_auth_age_secs,
    }))
}

pub async fn update_telegram_miniapp_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateTelegramMiniAppSettingsRequest>,
) -> Result<Json<TelegramMiniAppSettings>, ApiError> {
    auth.require_role(AdminRole::SuperAdmin)?;
    let prev = load_stored(&state).await?;
    let next_token_enc = match req.bot_token.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() => Some(
            state
                .vault
                .encrypt(raw)
                .map_err(|e| ApiError::Internal(e.to_string()))?,
        ),
        _ => prev.bot_token_enc,
    };
    let stored = StoredMiniAppSettings {
        enabled: req.enabled,
        bot_username: req.bot_username.trim().trim_start_matches('@').to_owned(),
        bot_token_enc: next_token_enc,
        max_auth_age_secs: req.max_auth_age_secs.clamp(60, 604_800),
    };
    let serialized = serde_json::to_string(&stored)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query(
        "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3) \
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
    )
    .bind(MINIAPP_SETTINGS_KEY)
    .bind(serialized)
    .bind(Utc::now().to_rfc3339())
    .execute(state.db.pool())
    .await
    .map_err(didvan_db::DbError::Sqlx)?;

    Ok(Json(TelegramMiniAppSettings {
        enabled: stored.enabled,
        bot_username: stored.bot_username,
        has_bot_token: stored.bot_token_enc.is_some_and(|s| !s.is_empty()),
        max_auth_age_secs: stored.max_auth_age_secs,
    }))
}

pub async fn login_with_telegram_miniapp(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<TelegramMiniAppLoginRequest>,
) -> Result<(CookieJar, Json<LoginResponse>), ApiError> {
    let cfg = load_stored(&state).await?;
    if !cfg.enabled {
        return Err(ApiError::Forbidden(
            "Telegram Mini App authentication is disabled".into(),
        ));
    }
    let token_enc = cfg
        .bot_token_enc
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::BadRequest("Telegram Mini App bot token not configured".into()))?;
    let bot_token = state
        .vault
        .decrypt(&token_enc)
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let tg_id = verify_telegram_init_data(
        req.init_data.trim(),
        &bot_token,
        cfg.max_auth_age_secs,
        Utc::now().timestamp(),
    )
    .map_err(ApiError::Unauthorized)?;

    let Some(admin) = state.db.get_admin_by_telegram_id(tg_id).await? else {
        return Err(ApiError::Unauthorized(
            "no active admin account bound to this Telegram ID".into(),
        ));
    };
    if !admin.is_active {
        return Err(ApiError::Forbidden("admin account is disabled".into()));
    }

    let ip = peer
        .map(|Extension(ConnectInfo(addr))| addr.ip().to_string())
        .unwrap_or_else(|| "unknown".to_owned());
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("telegram-miniapp")
        .to_owned();

    let raw_token = password::generate_token();
    let token_hash = password::sha256_hex(&raw_token);
    let csrf_token = password::generate_token();
    let expires_at = Utc::now() + Duration::hours(SESSION_TTL_HOURS);
    state
        .db
        .create_session(admin.id, &token_hash, &csrf_token, &ip, &ua, expires_at)
        .await?;
    state.db.touch_admin_login(admin.id).await?;
    let _ = state
        .db
        .insert_audit_log(
            Some(admin.id),
            Some(&admin.username),
            "auth.telegram_miniapp_login",
            "admin",
            Some(&admin.id.to_string()),
            &ip,
            &format!("{{\"telegram_id\":{tg_id}}}"),
        )
        .await;

    let jar = jar.add(build_session_cookie(raw_token, state.secure_cookies));
    Ok((
        jar,
        Json(LoginResponse {
            admin: AdminView::from(&admin),
            csrf_token,
            requires_totp: false,
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign_test_init_data(bot_token: &str, user_id: i64, auth_date: i64) -> String {
        let user_json = format!(r#"{{"id":{user_id},"first_name":"Tester"}}"#);
        let data_check = format!("auth_date={auth_date}\nuser={user_json}");
        let mut s_mac = HmacSha256::new_from_slice(b"WebAppData").unwrap_or_else(|_| unreachable!());
        s_mac.update(bot_token.as_bytes());
        let sk = s_mac.finalize().into_bytes();
        let mut d_mac = HmacSha256::new_from_slice(&sk).unwrap_or_else(|_| unreachable!());
        d_mac.update(data_check.as_bytes());
        let hash = d_mac
            .finalize()
            .into_bytes()
            .iter()
            .fold(String::new(), |mut acc, b| {
                use std::fmt::Write;
                let _ = write!(acc, "{b:02x}");
                acc
            });
        let mut u = reqwest::Url::parse("http://localhost/").unwrap_or_else(|_| unreachable!());
        u.query_pairs_mut()
            .append_pair("auth_date", &auth_date.to_string())
            .append_pair("user", &user_json)
            .append_pair("hash", &hash);
        u.query().unwrap_or_default().to_owned()
    }

    #[test]
    fn telegram_init_data_hmac_verifies_valid_and_rejects_tampered() {
        let token = "123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11";
        let now = 1_750_000_000;
        let valid = sign_test_init_data(token, 555_001, now - 120);
        assert_eq!(verify_telegram_init_data(&valid, token, 3600, now), Ok(555_001));
        assert!(verify_telegram_init_data(&valid, "wrong-token", 3600, now).is_err());
        assert!(verify_telegram_init_data(&valid, token, 60, now).is_err());
    }
}

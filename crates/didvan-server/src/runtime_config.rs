use std::net::IpAddr;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub log_level: String,
    pub log_format: String,
    pub session_ttl_hours: i64,
    pub temp_key_ttl_secs: i64,
    pub login_rate_limit_max: usize,
    pub login_rate_limit_window_secs: u64,
    pub trusted_proxies: Vec<IpAddr>,
    pub cors_allowed_origins: Vec<String>,
    pub disable_openapi: bool,
    pub disable_metrics: bool,
    pub metrics_token: Option<String>,
    pub sub_path_prefix: String,
    pub sub_domain: Option<String>,
    pub node_load_capacity: u32,
    pub accounting_interval_secs: u64,
    pub cleanup_interval_secs: u64,
    pub webhook_poll_secs: u64,
    pub backup_poll_secs: u64,
    pub outbound_proxy_url: Option<String>,
    pub telegram_api_base: String,
    pub backup_split_mb: usize,
    pub max_body_mb: usize,
    pub disable_auto_start_core: bool,
    pub graceful_shutdown_secs: u64,
    pub event_bus_capacity: usize,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            log_level: "info,didvan_server=debug".to_owned(),
            log_format: "pretty".to_owned(),
            session_ttl_hours: 24,
            temp_key_ttl_secs: 300,
            login_rate_limit_max: 10,
            login_rate_limit_window_secs: 300,
            trusted_proxies: Vec::new(),
            cors_allowed_origins: Vec::new(),
            disable_openapi: false,
            disable_metrics: false,
            metrics_token: None,
            sub_path_prefix: "/sub".to_owned(),
            sub_domain: None,
            node_load_capacity: 1000,
            accounting_interval_secs: 10,
            cleanup_interval_secs: 21_600,
            webhook_poll_secs: 5,
            backup_poll_secs: 60,
            outbound_proxy_url: None,
            telegram_api_base: "https://api.telegram.org".to_owned(),
            backup_split_mb: 48,
            max_body_mb: 16,
            disable_auto_start_core: false,
            graceful_shutdown_secs: 10,
            event_bus_capacity: 512,
        }
    }
}

fn env_bool(key: &str, default: bool) -> bool {
    match std::env::var(key) {
        Ok(val) => match val.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            _ => default,
        },
        Err(_) => default,
    }
}

fn env_u64(key: &str, default: u64, min: u64, max: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(default, |n| n.clamp(min, max))
}

fn env_i64(key: &str, default: i64, min: i64, max: i64) -> i64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .map_or(default, |n| n.clamp(min, max))
}

fn env_usize(key: &str, default: usize, min: usize, max: usize) -> usize {
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .map_or(default, |n| n.clamp(min, max))
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

pub fn normalize_sub_prefix(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('/');
    if trimmed.is_empty()
        || trimmed.contains('/')
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return "/sub".to_owned();
    }
    format!("/{trimmed}")
}

impl RuntimeConfig {
    pub fn from_env() -> Self {
        let log_level = env_non_empty("DIDVAN_LOG_LEVEL")
            .or_else(|| env_non_empty("RUST_LOG"))
            .unwrap_or_else(|| "info,didvan_server=debug".to_owned());
        let log_format = env_non_empty("DIDVAN_LOG_FORMAT")
            .map(|s| s.to_ascii_lowercase())
            .filter(|s| matches!(s.as_str(), "json" | "pretty" | "compact"))
            .unwrap_or_else(|| "pretty".to_owned());
        let trusted_proxies = env_non_empty("DIDVAN_TRUSTED_PROXIES")
            .map(|raw| {
                raw.split(',')
                    .filter_map(|s| s.trim().parse::<IpAddr>().ok())
                    .map(|ip| ip.to_canonical())
                    .collect()
            })
            .unwrap_or_default();
        let cors_allowed_origins = env_non_empty("DIDVAN_CORS_ALLOWED_ORIGINS")
            .map(|raw| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let sub_path_prefix = env_non_empty("DIDVAN_SUB_PATH_PREFIX")
            .map_or_else(|| "/sub".to_owned(), |s| normalize_sub_prefix(&s));
        let telegram_api_base = env_non_empty("DIDVAN_TELEGRAM_API_BASE")
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
            .map_or_else(
                || "https://api.telegram.org".to_owned(),
                |u| u.trim_end_matches('/').to_owned(),
            );

        Self {
            log_level,
            log_format,
            session_ttl_hours: env_i64("DIDVAN_SESSION_TTL_HOURS", 24, 1, 720),
            temp_key_ttl_secs: env_i64("DIDVAN_TEMP_KEY_TTL_SECS", 300, 60, 3600),
            login_rate_limit_max: env_usize("DIDVAN_LOGIN_RATE_LIMIT_MAX", 10, 3, 200),
            login_rate_limit_window_secs: env_u64("DIDVAN_LOGIN_RATE_LIMIT_WINDOW_SECS", 300, 10, 86_400),
            trusted_proxies,
            cors_allowed_origins,
            disable_openapi: env_bool("DIDVAN_DISABLE_OPENAPI", false),
            disable_metrics: env_bool("DIDVAN_DISABLE_METRICS", false),
            metrics_token: env_non_empty("DIDVAN_METRICS_TOKEN"),
            sub_path_prefix,
            sub_domain: env_non_empty("DIDVAN_SUB_DOMAIN"),
            node_load_capacity: u32::try_from(env_u64(
                "DIDVAN_CONFIG_LOAD_CAPACITY",
                1000,
                10,
                1_000_000,
            ))
            .unwrap_or(1000),
            accounting_interval_secs: env_u64("DIDVAN_ACCOUNTING_INTERVAL_SECS", 10, 2, 300),
            cleanup_interval_secs: env_u64("DIDVAN_CLEANUP_INTERVAL_SECS", 21_600, 60, 604_800),
            webhook_poll_secs: env_u64("DIDVAN_WEBHOOK_POLL_SECS", 5, 1, 120),
            backup_poll_secs: env_u64("DIDVAN_BACKUP_POLL_SECS", 60, 10, 3600),
            outbound_proxy_url: env_non_empty("DIDVAN_OUTBOUND_PROXY_URL"),
            telegram_api_base,
            backup_split_mb: env_usize("DIDVAN_BACKUP_SPLIT_MB", 48, 1, 49),
            max_body_mb: env_usize("DIDVAN_MAX_BODY_MB", 16, 1, 128),
            disable_auto_start_core: env_bool("DIDVAN_DISABLE_AUTO_START_CORE", false),
            graceful_shutdown_secs: env_u64("DIDVAN_GRACEFUL_SHUTDOWN_SECS", 10, 1, 120),
            event_bus_capacity: env_usize("DIDVAN_EVENT_BUS_CAPACITY", 512, 64, 16_384),
        }
    }

    pub fn login_window(&self) -> Duration {
        Duration::from_secs(self.login_rate_limit_window_secs)
    }

    pub fn backup_split_bytes(&self) -> usize {
        self.backup_split_mb.saturating_mul(1024 * 1024)
    }

    pub fn max_body_bytes(&self) -> usize {
        self.max_body_mb.saturating_mul(1024 * 1024)
    }

    pub fn is_trusted_proxy(&self, ip: IpAddr) -> bool {
        let canonical = ip.to_canonical();
        canonical.is_loopback() || self.trusted_proxies.contains(&canonical)
    }

    pub fn telegram_endpoint(&self, bot_token: &str, method: &str) -> String {
        format!("{}/bot{bot_token}/{method}", self.telegram_api_base)
    }
}

pub fn effective_proxy_url<'a>(per_feature: &'a str, global_fallback: Option<&'a str>) -> &'a str {
    let trimmed = per_feature.trim();
    if !trimmed.is_empty() {
        return trimmed;
    }
    global_fallback.map(str::trim).unwrap_or_default()
}

pub fn global_telegram_api_base() -> String {
    env_non_empty("DIDVAN_TELEGRAM_API_BASE")
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .map_or_else(
            || "https://api.telegram.org".to_owned(),
            |u| u.trim_end_matches('/').to_owned(),
        )
}

pub fn global_outbound_proxy_url() -> Option<String> {
    env_non_empty("DIDVAN_OUTBOUND_PROXY_URL")
}

pub fn global_backup_split_bytes() -> usize {
    env_usize("DIDVAN_BACKUP_SPLIT_MB", 48, 1, 49).saturating_mul(1024 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_prefix_normalization_sanitizes_invalid_inputs() {
        assert_eq!(normalize_sub_prefix("/sub"), "/sub");
        assert_eq!(normalize_sub_prefix("profiles"), "/profiles");
        assert_eq!(normalize_sub_prefix(" /my_sub-1/ "), "/my_sub-1");
        assert_eq!(normalize_sub_prefix(""), "/sub");
        assert_eq!(normalize_sub_prefix("../etc"), "/sub");
        assert_eq!(normalize_sub_prefix("a/b"), "/sub");
    }

    #[test]
    fn effective_proxy_prefers_specific_over_global() {
        assert_eq!(
            effective_proxy_url("socks5://127.0.0.1:1080", Some("http://10.0.0.1:8080")),
            "socks5://127.0.0.1:1080"
        );
        assert_eq!(
            effective_proxy_url("   ", Some("http://10.0.0.1:8080")),
            "http://10.0.0.1:8080"
        );
        assert_eq!(effective_proxy_url("", None), "");
    }

    #[test]
    fn trusted_proxy_checks_loopback_and_explicit_list() {
        let mut cfg = RuntimeConfig::default();
        let proxy: IpAddr = "10.10.0.5".parse().unwrap_or_else(|_| unreachable!());
        let other: IpAddr = "203.0.113.9".parse().unwrap_or_else(|_| unreachable!());
        assert!(cfg.is_trusted_proxy("127.0.0.1".parse().unwrap_or_else(|_| unreachable!())));
        assert!(!cfg.is_trusted_proxy(proxy));
        cfg.trusted_proxies.push(proxy);
        assert!(cfg.is_trusted_proxy(proxy));
        assert!(!cfg.is_trusted_proxy(other));
    }
}

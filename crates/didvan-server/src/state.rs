use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use dashmap::DashMap;
use didvan_db::{Database, SecretVault};
use didvan_zurvan::ZurvanBridge;
use uuid::Uuid;

use crate::auth::rate_limit::RateLimiter;
use crate::telemetry::EventBus;

type OnlineUsers = Arc<DashMap<String, (Instant, std::collections::BTreeMap<String, usize>)>>;
type OnlineUserIps =
    Arc<DashMap<String, (Instant, std::collections::BTreeMap<String, Vec<String>>)>>;
type NodeRealtimeMap = Arc<DashMap<Uuid, (Instant, didvan_shared::NodeRealtimeStats)>>;
type WorkerHealthMap = Arc<DashMap<String, didvan_shared::WorkerHealthEntry>>;

#[derive(Debug)]
pub struct Lease {
    pub id: Uuid,
    until: i64,
    deadline: Instant,
    users: std::collections::HashMap<Uuid, Vec<String>>,
    profiles: std::collections::HashMap<Uuid, [u8; 32]>,
}

impl Lease {
    pub(crate) fn profile(ib: &didvan_shared::InboundRecord) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(ib.port.to_be_bytes());
        if crate::split_pair::pair(ib).is_some() {
            hash.update(ib.id.as_bytes());
            hash.update(
                ib.share_host_override
                    .as_deref()
                    .unwrap_or_default()
                    .as_bytes(),
            );
        }
        for value in [
            &ib.tag,
            &ib.protocol,
            &ib.listen,
            &ib.settings_json,
            &ib.tls_json,
            &ib.transport_json,
        ] {
            hash.update(value.len().to_be_bytes());
            hash.update(value.as_bytes());
        }
        hash.finalize().into()
    }

    pub fn new(
        doc: &didvan_shared::AgentSyncResponse,
        inbounds: &[didvan_shared::InboundRecord],
        ttl: Duration,
    ) -> Self {
        Self {
            id: doc.lease_id,
            until: doc.until,
            deadline: Instant::now() + ttl,
            users: doc
                .grants
                .values()
                .map(|g| {
                    (
                        g.account,
                        g.inbounds.iter().chain(g.rates.keys()).cloned().collect(),
                    )
                })
                .collect(),
            profiles: inbounds
                .iter()
                .filter(|ib| ib.is_enabled)
                .map(|ib| (ib.id, Self::profile(ib)))
                .collect(),
        }
    }

    pub fn active(&self) -> bool {
        Instant::now() < self.deadline && chrono::Utc::now().timestamp() < self.until
    }

    pub fn matches_inbounds(&self, expected: &[&didvan_shared::InboundRecord]) -> bool {
        self.active()
            && self.profiles.len() == expected.len()
            && expected
                .iter()
                .all(|ib| self.profiles.get(&ib.id) == Some(&Self::profile(ib)))
    }

    pub fn confirms(&self, ib: &didvan_shared::InboundRecord) -> bool {
        self.active() && ib.is_enabled && self.profiles.get(&ib.id) == Some(&Self::profile(ib))
    }

    pub fn permits(&self, user: Uuid, ib: &didvan_shared::InboundRecord) -> bool {
        self.active()
            && ib.is_enabled
            && self
                .users
                .get(&user)
                .is_some_and(|tags| tags.contains(&ib.tag))
            && self.profiles.get(&ib.id) == Some(&Self::profile(ib))
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub(crate) tunnel_installer: Option<crate::assets::TunnelInstaller>,
    pub legacy_links: Option<Arc<crate::routes::legacy::LegacyLinks>>,
    pub started: Instant,
    pub recovery_probe: Arc<std::sync::Mutex<Option<Uuid>>>,
    pub last_exit: Arc<std::sync::Mutex<Option<String>>>,
    pub pending: Arc<DashMap<Uuid, Lease>>,
    pub applied: Arc<DashMap<Uuid, Lease>>,
    pub config_lock: Arc<tokio::sync::Mutex<()>>,
    pub(crate) fetch_writer: Arc<tokio::sync::Mutex<()>>,
    pub db: Database,
    pub vault: Arc<SecretVault>,
    pub zurvan: ZurvanBridge,
    pub events: EventBus,
    pub login_limiter: Arc<RateLimiter>,
    pub panel_path: String,
    pub ip_allowlist: Arc<Vec<IpAddr>>,
    pub secure_cookies: bool,
    pub listen_host: String,
    pub listen_port: u16,
    pub acme_challenges: Arc<DashMap<String, String>>,
    pub passkey_challenges: Arc<DashMap<String, (Option<Uuid>, Instant)>>,
    pub online_users_by_node: OnlineUsers,
    pub online_user_ips_by_node: OnlineUserIps,
    pub node_realtime_stats: NodeRealtimeMap,
    pub worker_health: WorkerHealthMap,
    pub runtime: Arc<crate::runtime_config::RuntimeConfig>,
}

impl AppState {
    pub fn new(
        db: Database,
        vault: SecretVault,
        zurvan: ZurvanBridge,
        events: EventBus,
        panel_path: String,
        ip_allowlist: Vec<IpAddr>,
        secure_cookies: bool,
    ) -> Self {
        let runtime = crate::runtime_config::RuntimeConfig::from_env();
        let login_limiter = Arc::new(RateLimiter::new(
            runtime.login_rate_limit_max,
            runtime.login_window(),
        ));
        Self {
            legacy_links: None,
            tunnel_installer: None,
            started: Instant::now(),
            last_exit: Arc::default(),
            recovery_probe: Arc::default(),
            pending: Arc::default(),
            applied: Arc::default(),
            config_lock: Arc::default(),
            fetch_writer: Arc::default(),
            db,
            vault: Arc::new(vault),
            zurvan,
            events,
            login_limiter,
            panel_path,
            ip_allowlist: Arc::new(ip_allowlist),
            secure_cookies,
            listen_host: "0.0.0.0".to_owned(),
            listen_port: 8443,
            acme_challenges: Arc::new(DashMap::new()),
            passkey_challenges: Arc::new(DashMap::new()),
            online_users_by_node: Arc::new(DashMap::new()),
            online_user_ips_by_node: Arc::new(DashMap::new()),
            node_realtime_stats: Arc::new(DashMap::new()),
            worker_health: Arc::new(DashMap::new()),
            runtime: Arc::new(runtime),
        }
    }

    pub fn update_node_online_users(
        &self,
        node_name: &str,
        users: std::collections::BTreeMap<String, usize>,
    ) {
        self.online_users_by_node
            .insert(node_name.to_owned(), (Instant::now(), users));
    }

    pub fn update_node_online_ips(
        &self,
        node_name: &str,
        ips: std::collections::BTreeMap<String, Vec<String>>,
    ) {
        self.online_user_ips_by_node
            .insert(node_name.to_owned(), (Instant::now(), ips));
    }

    pub fn user_online_ips_snapshot(
        &self,
        username: &str,
        nodes: &[didvan_shared::NodeRecord],
        filter_node_id: Option<Uuid>,
    ) -> Vec<didvan_shared::UserOnlineIpEntry> {
        let now = Instant::now();
        let mut by_key: std::collections::HashMap<String, (String, String)> =
            std::collections::HashMap::new();
        for node in nodes {
            let key = if node.is_local {
                "local".to_owned()
            } else {
                node.name.clone()
            };
            by_key.insert(key, (node.id.to_string(), node.name.clone()));
        }
        let mut entries = Vec::new();
        for item in self.online_user_ips_by_node.iter() {
            let (ts, map) = item.value();
            if now.duration_since(*ts) > Duration::from_secs(60) {
                continue;
            }
            let Some(ips) = map.get(username) else {
                continue;
            };
            if ips.is_empty() {
                continue;
            }
            let (node_id, node_name) = by_key
                .get(item.key())
                .cloned()
                .unwrap_or_else(|| (item.key().clone(), item.key().clone()));
            if let Some(target_id) = filter_node_id
                && node_id != target_id.to_string()
            {
                continue;
            }
            entries.push(didvan_shared::UserOnlineIpEntry {
                node_id,
                node_name,
                ips: ips.clone(),
            });
        }
        entries.sort_by(|a, b| a.node_name.cmp(&b.node_name));
        entries
    }

    pub fn online_users_count_by_node(
        &self,
        nodes: &[didvan_shared::NodeRecord],
    ) -> std::collections::BTreeMap<String, i64> {
        let now = Instant::now();
        let mut key_to_id = std::collections::HashMap::new();
        for node in nodes {
            let key = if node.is_local {
                "local".to_owned()
            } else {
                node.name.clone()
            };
            key_to_id.insert(key, node.id.to_string());
        }
        let mut out = std::collections::BTreeMap::new();
        for entry in self.online_users_by_node.iter() {
            let (ts, map) = entry.value();
            if now.duration_since(*ts) <= Duration::from_secs(60) {
                let active = map.values().filter(|&&c| c > 0).count();
                let id = key_to_id
                    .get(entry.key())
                    .cloned()
                    .unwrap_or_else(|| entry.key().clone());
                out.insert(id, i64::try_from(active).unwrap_or(i64::MAX));
            }
        }
        out
    }

    pub fn update_node_realtime(&self, stats: didvan_shared::NodeRealtimeStats) {
        self.node_realtime_stats
            .insert(stats.node_id, (Instant::now(), stats));
    }

    pub fn record_worker_tick(
        &self,
        name: &str,
        status: &str,
        duration_ms: u64,
        error: Option<String>,
    ) {
        self.worker_health.insert(
            name.to_owned(),
            didvan_shared::WorkerHealthEntry {
                name: name.to_owned(),
                status: status.to_owned(),
                last_tick_at: Some(chrono::Utc::now()),
                last_duration_ms: Some(duration_ms),
                last_error: error,
            },
        );
    }

    pub fn workers_health_snapshot(&self) -> didvan_shared::WorkersHealthResponse {
        let mut workers = Vec::new();
        for name in ["accounting", "cleanup", "notifications", "webhooks"] {
            if let Some(entry) = self.worker_health.get(name) {
                workers.push(entry.value().clone());
            } else {
                workers.push(didvan_shared::WorkerHealthEntry {
                    name: name.to_owned(),
                    status: "idle".to_owned(),
                    last_tick_at: None,
                    last_duration_ms: None,
                    last_error: None,
                });
            }
        }
        didvan_shared::WorkersHealthResponse { workers }
    }

    pub fn online_users_snapshot(&self) -> std::collections::BTreeMap<String, u32> {
        let now = Instant::now();
        let mut merged = std::collections::BTreeMap::new();
        for entry in self.online_users_by_node.iter() {
            let (ts, map) = entry.value();
            if now.duration_since(*ts) <= Duration::from_secs(60) {
                for (uname, count) in map {
                    if *count > 0 {
                        *merged.entry(uname.clone()).or_insert(0_u32) +=
                            u32::try_from(*count).unwrap_or(u32::MAX);
                    }
                }
            }
        }
        merged
    }

    #[must_use]
    pub fn with_listen(mut self, addr: SocketAddr) -> Self {
        self.listen_host = addr.ip().to_string();
        self.listen_port = addr.port();
        self
    }

    pub fn is_ip_allowed(&self, ip: IpAddr) -> bool {
        self.ip_allowlist.is_empty() || self.ip_allowlist.contains(&ip)
    }
}

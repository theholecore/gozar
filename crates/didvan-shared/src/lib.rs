use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AdminRole {
    ReadOnly,
    Reseller,
    Admin,
    SuperAdmin,
}

impl AdminRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read_only",
            Self::Reseller => "reseller",
            Self::Admin => "admin",
            Self::SuperAdmin => "super_admin",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "read_only" => Some(Self::ReadOnly),
            "reseller" => Some(Self::Reseller),
            "admin" => Some(Self::Admin),
            "super_admin" => Some(Self::SuperAdmin),
            _ => None,
        }
    }

    pub fn can_manage_admins(self) -> bool {
        matches!(self, Self::SuperAdmin)
    }

    pub fn can_mutate_core(self) -> bool {
        matches!(self, Self::Admin | Self::SuperAdmin)
    }

    pub fn can_manage_users(self) -> bool {
        matches!(self, Self::Reseller | Self::Admin | Self::SuperAdmin)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AdminView {
    pub id: Uuid,
    pub username: String,
    pub role: AdminRole,
    pub totp_enabled: bool,
    pub is_active: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub used_traffic_bytes: i64,
    #[serde(default)]
    pub lifetime_used_traffic_bytes: i64,
    #[serde(default)]
    pub telegram_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AuthStatusResponse {
    pub initialized: bool,
    pub authenticated: bool,
    pub admin: Option<AdminView>,
    pub csrf_token: Option<String>,
    pub panel_path: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetupRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    pub totp_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ApiKeyLoginRequest {
    pub api_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LoginResponse {
    pub admin: AdminView,
    pub csrf_token: String,
    pub requires_totp: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TotpEnrollResponse {
    pub secret_base32: String,
    pub otpauth_uri: String,
    pub recovery_codes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TotpVerifyRequest {
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateAdminRequest {
    pub username: String,
    pub password: String,
    pub role: AdminRole,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AuditLogEntry {
    pub id: i64,
    pub admin_id: Option<Uuid>,
    pub admin_username: Option<String>,
    pub action: String,
    pub target_type: String,
    pub target_id: Option<String>,
    pub ip_address: String,
    pub details_json: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SupervisorState {
    Stopped,
    Starting,
    Running,
    Crashed,
    NotInstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZurvanHealthInfo {
    pub status: String,
    pub version: String,
    pub uptime_secs: u64,
    pub active_connections: usize,
    pub dynamic_users: usize,
    pub generation: u64,
    #[serde(default)]
    pub online_users: std::collections::BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZurvanStatusResponse {
    pub supervisor_state: SupervisorState,
    pub binary_path: String,
    pub config_path: String,
    pub api_url: String,
    pub pid: Option<u32>,
    pub restart_count: u64,
    pub last_error: Option<String>,
    pub health: Option<ZurvanHealthInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZurvanDynamicUser {
    pub id: String,
    pub inbound_tag: String,
    pub credential: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZurvanTrafficStat {
    pub name: String,
    pub bytes_up: u64,
    pub bytes_down: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZurvanStatsResponse {
    pub users: Vec<ZurvanTrafficStat>,
    pub inbounds: Vec<ZurvanTrafficStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZurvanReloadRequest {
    pub config_toml: String,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CliCommandOutput {
    pub success: bool,
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RealityCheckRequest {
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConfigRevisionEntry {
    pub id: i64,
    pub generation: i64,
    pub summary: String,
    pub author_admin_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HostMetricsSnapshot {
    pub timestamp: DateTime<Utc>,
    pub cpu_usage_percent: f32,
    pub cpu_brand: String,
    pub cpu_physical_cores: usize,
    pub cpu_logical_cores: usize,
    pub cpu_freq_mhz: u64,
    pub cpu_arch: String,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub load_one: f64,
    pub load_five: f64,
    pub load_fifteen: f64,
    pub net_rx_bytes_per_sec: u64,
    pub net_tx_bytes_per_sec: u64,
    pub uptime_secs: u64,
    pub open_fds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZurvanMetricsSnapshot {
    pub timestamp: DateTime<Utc>,
    pub supervisor_state: SupervisorState,
    pub active_connections: usize,
    pub dynamic_users: usize,
    pub generation: u64,
    pub total_bytes_up: u64,
    pub total_bytes_down: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StreamLogEntry {
    pub timestamp: DateTime<Utc>,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AlertEvent {
    pub timestamp: DateTime<Utc>,
    pub severity: AlertSeverity,
    pub title: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
#[ts(export)]
pub enum WsServerEvent {
    HostMetrics(HostMetricsSnapshot),
    ZurvanMetrics(ZurvanMetricsSnapshot),
    Log(StreamLogEntry),
    Alert(AlertEvent),
    Heartbeat { timestamp: DateTime<Utc> },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum WsClientCommand {
    Subscribe { topics: Vec<String> },
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
}

fn default_share_address_strategy() -> String {
    "panel_host".to_owned()
}

fn default_sub_sort_order() -> i32 {
    1
}

fn default_traffic_reset_strategy() -> String {
    "never".to_owned()
}

fn default_sniff_protocols_json() -> String {
    r#"["http","tls","quic"]"#.to_owned()
}

fn default_empty_object_json() -> String {
    "{}".to_owned()
}

fn default_empty_array_json() -> String {
    "[]".to_owned()
}

const fn default_true_bool() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InboundRecord {
    pub id: Uuid,
    pub node_id: Uuid,
    pub tag: String,
    pub remark: String,
    pub protocol: String,
    pub listen: String,
    pub port: u16,
    pub share_address_strategy: String,
    pub share_host_override: Option<String>,
    pub sub_sort_order: i32,
    pub traffic_limit_bytes: i64,
    pub traffic_used_bytes: i64,
    pub traffic_reset_strategy: String,
    pub expire_at: Option<DateTime<Utc>>,
    pub settings_json: String,
    pub tls_json: String,
    pub transport_json: String,
    pub sniff_enabled: bool,
    pub sniff_override_destination: bool,
    pub sniff_protocols_json: String,
    pub sockopt_json: String,
    pub finalmask_json: String,
    pub fallbacks_json: String,
    pub allow_all_users: bool,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpsertInboundRequest {
    pub tag: String,
    #[serde(default)]
    pub remark: String,
    pub protocol: String,
    pub listen: String,
    pub port: u16,
    #[serde(default = "default_share_address_strategy")]
    pub share_address_strategy: String,
    #[serde(default)]
    pub share_host_override: Option<String>,
    #[serde(default = "default_sub_sort_order")]
    pub sub_sort_order: i32,
    #[serde(default)]
    pub traffic_limit_bytes: i64,
    #[serde(default = "default_traffic_reset_strategy")]
    pub traffic_reset_strategy: String,
    #[serde(default)]
    pub expire_at: Option<DateTime<Utc>>,
    pub settings_json: String,
    pub tls_json: String,
    pub transport_json: String,
    pub sniff_enabled: bool,
    #[serde(default)]
    pub sniff_override_destination: bool,
    #[serde(default = "default_sniff_protocols_json")]
    pub sniff_protocols_json: String,
    #[serde(default = "default_empty_object_json")]
    pub sockopt_json: String,
    #[serde(default = "default_empty_object_json")]
    pub finalmask_json: String,
    #[serde(default = "default_empty_array_json")]
    pub fallbacks_json: String,
    #[serde(default = "default_true_bool")]
    pub allow_all_users: bool,
    pub is_enabled: bool,
}

impl Default for UpsertInboundRequest {
    fn default() -> Self {
        Self {
            tag: String::new(),
            remark: String::new(),
            protocol: "vless".to_owned(),
            listen: "0.0.0.0".to_owned(),
            port: 443,
            share_address_strategy: default_share_address_strategy(),
            share_host_override: None,
            sub_sort_order: default_sub_sort_order(),
            traffic_limit_bytes: 0,
            traffic_reset_strategy: default_traffic_reset_strategy(),
            expire_at: None,
            settings_json: default_empty_object_json(),
            tls_json: default_empty_object_json(),
            transport_json: default_empty_object_json(),
            sniff_enabled: true,
            sniff_override_destination: false,
            sniff_protocols_json: default_sniff_protocols_json(),
            sockopt_json: default_empty_object_json(),
            finalmask_json: default_empty_object_json(),
            fallbacks_json: default_empty_array_json(),
            allow_all_users: true,
            is_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserInboundBinding {
    #[serde(skip)]
    #[ts(skip)]
    pub worker: bool,
    pub user_id: Uuid,
    pub inbound_id: Uuid,
    pub credential_kind: String,
    pub credential_enc: String,
    pub extra_json: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StructuredKeygenResponse {
    pub uuid: Option<String>,
    pub x25519_private: Option<String>,
    pub x25519_public: Option<String>,
    pub wg_private: Option<String>,
    pub wg_public: Option<String>,
    pub reality_short_id: Option<String>,
    pub vless_decryption: Option<String>,
    pub vless_encryption: Option<String>,
    pub vless_xorpub_dec: Option<String>,
    pub vless_xorpub_enc: Option<String>,
    pub ss2022_128_psk: Option<String>,
    pub ss2022_256_psk: Option<String>,
    pub dnstt_private: Option<String>,
    pub dnstt_public: Option<String>,
    pub raw_stdout: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InboundPreviewResponse {
    pub zurvan_toml: String,
    pub sample_share_uri: String,
    pub warnings: Vec<String>,
    pub valid: bool,
    pub validation_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OutboundRecord {
    pub id: Uuid,
    pub node_id: Uuid,
    #[serde(default)]
    pub node_ids: Vec<Uuid>,
    pub tag: String,
    pub protocol: String,
    pub settings_json: String,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpsertOutboundRequest {
    pub tag: String,
    pub protocol: String,
    pub settings_json: String,
    pub is_default: bool,
    #[serde(default)]
    pub node_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CertificateView {
    pub id: Uuid,
    pub domain: String,
    pub provider: String,
    pub expires_at: DateTime<Utc>,
    pub auto_renew: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateCertificateRequest {
    pub domain: String,
    pub provider: String,
    pub cert_pem: Option<String>,
    pub key_pem: Option<String>,
    pub auto_renew: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RuleSetRecord {
    pub id: Uuid,
    pub tag: String,
    pub source_type: String,
    pub source_url: Option<String>,
    pub local_path: String,
    pub format: String,
    pub rule_count: i64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateRuleSetRequest {
    pub tag: String,
    pub source_type: String,
    pub source_url: Option<String>,
    pub format: String,
    pub raw_rules: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutingRuleRecord {
    pub id: Uuid,
    pub node_id: Uuid,
    #[serde(default)]
    pub node_ids: Vec<Uuid>,
    pub priority: i32,
    pub name: String,
    pub match_json: String,
    pub outbound_tag: String,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpsertRoutingRuleRequest {
    pub priority: i32,
    pub name: String,
    pub match_json: String,
    pub outbound_tag: String,
    pub is_enabled: bool,
    #[serde(default)]
    pub node_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DnsServerEntry {
    pub tag: String,
    pub address: String,
    pub detour: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SplitDnsConfig {
    pub servers: Vec<DnsServerEntry>,
    pub fakeip_enabled: bool,
    pub fakeip_inet4_range: String,
    pub fakeip_inet6_range: String,
    pub cache_capacity: u32,
    pub edns_client_subnet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GeneratedConfigResponse {
    pub config_toml: String,
    pub inbound_count: usize,
    pub outbound_count: usize,
    pub rule_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConfigRevisionDetail {
    pub id: i64,
    pub generation: i64,
    pub summary: String,
    pub config_toml: String,
    pub author_admin_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConvertConfigRequest {
    pub source_format: String,
    pub raw_config: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SubscriptionProfile {
    pub id: Uuid,
    pub username: String,
    pub email: Option<String>,
    pub status: String,
    pub traffic_limit_bytes: i64,
    pub traffic_used_bytes: i64,
    pub expire_at: Option<DateTime<Utc>>,
    pub ip_limit: i32,
    pub sub_token: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateSubscriptionRequest {
    pub username: String,
    pub email: Option<String>,
    pub traffic_limit_gb: u64,
    pub expire_days: Option<u32>,
    pub ip_limit: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ShareUriItem {
    pub tag: String,
    pub protocol: String,
    pub uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PublicSubPortalData {
    pub username: String,
    pub status: String,
    pub traffic_limit_bytes: i64,
    pub traffic_used_bytes: i64,
    pub expire_at: Option<DateTime<Utc>>,
    pub ip_limit: i32,
    pub reset_strategy: String,
    pub online_nodes: u32,
    pub sub_url: String,
    pub uris: Vec<ShareUriItem>,
    #[serde(default)]
    pub profile_title: String,
    #[serde(default)]
    pub support_url: String,
    #[serde(default)]
    pub profile_web_page_url: String,
    #[serde(default)]
    pub announce: String,
    #[serde(default)]
    pub device_limit: i32,
    #[serde(default)]
    pub registered_devices: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserRecord {
    pub id: Uuid,
    pub username: String,
    pub email: Option<String>,
    pub status: String,
    pub traffic_limit_bytes: i64,
    pub traffic_used_bytes: i64,
    pub expire_at: Option<DateTime<Utc>>,
    pub on_hold_duration_secs: Option<i64>,
    pub ip_limit: i32,
    pub sub_token: String,
    pub reset_strategy: String,
    pub owner_admin_id: Option<Uuid>,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub active_connections: u32,
    #[serde(default)]
    pub group_ids: Vec<Uuid>,
    #[serde(default)]
    pub note: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateUserRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_pct: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_limit: Option<i64>,
    pub operation_id: Option<Uuid>,
    pub lifetime_seconds: Option<i64>,
    #[serde(default)]
    pub node_ids: Vec<Uuid>,
    pub expire_at: Option<DateTime<Utc>>,
    pub traffic_limit_bytes: Option<u64>,
    pub username: String,
    pub email: Option<String>,
    pub traffic_limit_gb: Option<u64>,
    pub expire_days: Option<u32>,
    pub on_hold_days: Option<u32>,
    pub ip_limit: i32,
    pub reset_strategy: String,
    #[serde(default)]
    pub inbound_ids: Vec<Uuid>,
    #[serde(default)]
    pub group_ids: Vec<Uuid>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateUserRequest {
    pub rate_pct: Option<u16>,
    pub add_raw_bytes: Option<i64>,
    pub expire_at: Option<DateTime<Utc>>,
    pub clear_expiry: Option<bool>,
    pub traffic_limit_bytes: Option<u64>,
    pub email: Option<String>,
    pub status: Option<String>,
    pub traffic_limit_gb: Option<u64>,
    pub expire_days: Option<u32>,
    pub ip_limit: Option<i32>,
    pub reset_strategy: Option<String>,
    pub inbound_ids: Option<Vec<Uuid>>,
    pub group_ids: Option<Vec<Uuid>>,
    pub rotate_token: Option<bool>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrafficRollupPoint {
    pub bucket_ts: String,
    pub bytes_up: i64,
    pub bytes_down: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActiveConnectionView {
    pub id: u64,
    pub inbound: String,
    pub destination: String,
    pub upload: u64,
    pub download: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SelectorEntry {
    pub group: String,
    pub current: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SwitchSelectorRequest {
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PasskeyCredentialView {
    pub id: Uuid,
    pub credential_id: String,
    pub label: String,
    pub sign_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreatePasskeyRequest {
    pub credential_id: String,
    pub public_key_b64: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Grant {
    #[serde(default)]
    pub rates: std::collections::BTreeMap<String, u16>,
    #[serde(default)]
    pub raw_limit: Option<i64>,
    pub account: Uuid,
    pub epoch: Uuid,
    pub limit: Option<i64>,
    pub expires: Option<i64>,
    pub inbounds: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentSyncResponse {
    pub previous_lease: Uuid,
    pub lease_id: Uuid,
    pub config_toml: String,
    pub ledger: Uuid,
    pub until: i64,
    pub grants: std::collections::BTreeMap<String, Grant>,
    #[serde(default)]
    pub pending_commands: Vec<NodeCommandItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export)]
pub struct NodeCommandItem {
    pub id: Uuid,
    pub node_id: Uuid,
    pub action: String,
    pub payload_json: String,
    pub status: String,
    pub output: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueueNodeCommandRequest {
    pub action: String,
    #[serde(default)]
    pub payload_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportNodeCommandRequest {
    pub status: String,
    #[serde(default)]
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReorderIdsRequest {
    pub ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct NodeHealthSettings {
    pub check_interval_secs: u64,
    pub max_retries: u32,
    pub timeout_secs: u64,
    pub auto_reconnect: bool,
}

impl Default for NodeHealthSettings {
    fn default() -> Self {
        Self {
            check_interval_secs: 15,
            max_retries: 3,
            timeout_secs: 5,
            auto_reconnect: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsumeTempKeyRequest {
    pub temp_key: String,
    #[serde(default)]
    pub username: Option<String>,
    pub new_password: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct TelegramMiniAppSettings {
    pub enabled: bool,
    pub bot_username: String,
    pub has_bot_token: bool,
    pub max_auth_age_secs: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct UpdateTelegramMiniAppSettingsRequest {
    pub enabled: bool,
    pub bot_username: String,
    pub bot_token: Option<String>,
    pub max_auth_age_secs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TelegramMiniAppLoginRequest {
    pub init_data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FirewallApplyResponse {
    pub applied: bool,
    pub message: String,
    pub rules_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BulkUserActionRequest {
    pub ids: Vec<Uuid>,
    pub action: String,
    #[serde(default)]
    #[ts(optional)]
    pub delta_gb: Option<i64>,
    #[serde(default)]
    #[ts(optional)]
    pub delta_days: Option<i32>,
    #[serde(default)]
    #[ts(optional)]
    pub group_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanPresetRecord {
    pub id: Uuid,
    pub name: String,
    pub traffic_limit_gb: i64,
    pub expire_days: i32,
    pub ip_limit: i32,
    pub reset_strategy: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreatePlanPresetRequest {
    pub name: String,
    pub traffic_limit_gb: i64,
    pub expire_days: i32,
    pub ip_limit: i32,
    pub reset_strategy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResellerQuotaView {
    pub admin_id: Uuid,
    pub max_users: i32,
    pub max_traffic_gb: i64,
    pub credit_balance: f64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpsertResellerQuotaRequest {
    pub admin_id: Uuid,
    pub max_users: i32,
    pub max_traffic_gb: i64,
    pub credit_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NotificationChannelView {
    pub id: Uuid,
    pub name: String,
    pub channel_type: String,
    pub events_json: String,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateNotificationChannelRequest {
    pub name: String,
    pub channel_type: String,
    pub config_json: String,
    pub events_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NodeRecord {
    pub id: Uuid,
    pub name: String,
    pub address: String,
    pub api_port: u16,
    pub is_local: bool,
    pub status: String,
    pub tags_json: String,
    pub country_code: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    #[serde(default)]
    pub active_connections: usize,
    #[serde(default)]
    pub cpu_percent: f32,
    #[serde(default)]
    pub memory_used_bytes: u64,
    #[serde(default)]
    pub traffic_up_bytes: u64,
    #[serde(default)]
    pub traffic_down_bytes: u64,
    #[serde(default)]
    pub allowed_ips: Vec<String>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateNodeRequest {
    pub name: String,
    pub address: String,
    pub api_port: u16,
    pub tags: Vec<String>,
    pub country_code: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    #[serde(default)]
    pub allowed_ips: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentHeartbeatRequest {
    #[serde(default)]
    pub agent_version: Option<String>,
    #[serde(default)]
    pub core_version: Option<String>,
    #[serde(default)]
    pub applied_lease: Option<Uuid>,
    pub node_name: String,
    pub active_connections: usize,
    pub cpu_percent: f32,
    pub memory_used_bytes: u64,
    #[serde(default)]
    pub online_users: std::collections::BTreeMap<String, usize>,
    #[serde(default)]
    pub mem_total_bytes: u64,
    #[serde(default)]
    pub cpu_cores: u32,
    #[serde(default)]
    pub rx_bps: u64,
    #[serde(default)]
    pub tx_bps: u64,
    #[serde(default)]
    pub uptime_secs: u64,
    #[serde(default)]
    pub online_user_ips: std::collections::BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrafficSummaryResponse {
    pub total_up_bytes: u64,
    pub total_down_bytes: u64,
    pub total_bytes: u64,
    pub online_users: usize,
    pub active_connections: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentTrafficDelta {
    #[serde(default)]
    pub unsettled: i64,
    pub name: String,
    pub bytes_up: u64,
    pub bytes_down: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentTrafficReportRequest {
    pub node_name: String,
    pub snapshot: TrafficSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrafficSnapshot {
    #[serde(default)]
    pub raw_users: Option<Vec<AgentTrafficDelta>>,
    #[serde(default)]
    pub applied_lease: Option<Uuid>,
    #[serde(default)]
    pub durable: bool,
    pub runtime_id: Uuid,
    #[serde(default)]
    pub users: Vec<AgentTrafficDelta>,
    #[serde(default)]
    pub inbounds: Vec<AgentTrafficDelta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RouteTraceRequest {
    pub domain: Option<String>,
    pub ip: Option<String>,
    pub protocol: Option<String>,
    #[serde(default)]
    pub node_id: Option<Uuid>,
    #[serde(default)]
    pub inbound: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RouteTraceResponse {
    pub matched_rule_name: Option<String>,
    pub matched_priority: Option<i32>,
    pub outbound_tag: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FirewallBanRecord {
    pub id: Uuid,
    pub ip_address: String,
    pub reason: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateFirewallBanRequest {
    pub ip_address: String,
    pub reason: String,
    pub ttl_minutes: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NftablesPreviewResponse {
    pub script: String,
    pub port_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ApiKeyView {
    pub id: Uuid,
    pub name: String,
    pub key_prefix: String,
    pub scope: String,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub request_limit: Option<i64>,
    #[serde(default)]
    pub request_count: i64,
    #[serde(default)]
    pub inherit_permissions: bool,
    #[serde(default = "default_true_flag")]
    pub is_enabled: bool,
}

fn default_true_flag() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateApiKeyRequest {
    pub name: String,
    pub scope: String,
    #[serde(default)]
    pub request_limit: Option<i64>,
    #[serde(default)]
    pub inherit_permissions: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateApiKeyRequest {
    pub name: Option<String>,
    pub scope: Option<String>,
    pub request_limit: Option<i64>,
    #[serde(default)]
    pub clear_request_limit: bool,
    pub inherit_permissions: Option<bool>,
    pub is_enabled: Option<bool>,
    #[serde(default)]
    pub reset_count: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateApiKeyResponse {
    pub key: ApiKeyView,
    pub raw_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BackupSnapshotRecord {
    pub id: Uuid,
    pub filename: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub destination: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateBackupResponse {
    pub snapshot: BackupSnapshotRecord,
    pub encrypted_payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PanelMigrateRequest {
    pub source_panel: String,
    pub payload_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PanelMigrateResponse {
    pub imported_users: usize,
    pub imported_inbounds: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SystemVersionResponse {
    #[serde(default)]
    #[ts(type = "number")]
    pub panel_uptime_secs: u64,
    pub didvan_version: String,
    pub zurvan_version: String,
    pub rust_edition: String,
    pub target_arch: String,
    pub database_engine: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PanelSettingsView {
    pub listen_host: String,
    pub listen_port: u16,
    pub panel_path: String,
    pub ip_allowlist: String,
    pub https_enabled: bool,
    pub tls_mode: String,
    pub tls_domain: String,
    pub acme_email: String,
    pub acme_challenge: String,
    pub tls_cert_path: String,
    pub tls_key_path: String,
    pub tls_expires_at: Option<DateTime<Utc>>,
    pub secure_cookies: bool,
    pub restart_required: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdatePanelSettingsRequest {
    pub listen_host: String,
    pub listen_port: u16,
    pub panel_path: String,
    pub ip_allowlist: String,
    pub https_enabled: bool,
    pub tls_mode: String,
    pub tls_domain: String,
    pub acme_email: String,
    pub acme_challenge: String,
    pub tls_cert_path: String,
    pub tls_key_path: String,
    pub secure_cookies: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IssueTlsCertRequest {
    pub mode: String,
    pub domain: String,
    pub acme_email: Option<String>,
    pub acme_challenge: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IssueTlsCertResponse {
    pub mode: String,
    pub domain: String,
    pub cert_path: String,
    pub key_path: String,
    pub expires_at: DateTime<Utc>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PanelRestartResponse {
    pub scheduled: bool,
    pub target_url: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BackupScheduleView {
    pub enabled: bool,
    pub interval_hours: i64,
    pub retention_count: i64,
    pub local_dir: String,
    pub s3_endpoint: String,
    pub s3_bucket: String,
    pub has_s3_credentials: bool,
    #[serde(default)]
    pub telegram_chat_id: String,
    #[serde(default)]
    pub telegram_proxy_url: String,
    #[serde(default)]
    pub has_telegram_token: bool,
    pub last_run_at: Option<DateTime<Utc>>,
    pub last_status: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateBackupScheduleRequest {
    pub enabled: bool,
    pub interval_hours: i64,
    pub retention_count: i64,
    pub local_dir: String,
    pub s3_endpoint: String,
    pub s3_bucket: String,
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
    #[serde(default)]
    pub telegram_bot_token: Option<String>,
    #[serde(default)]
    pub telegram_chat_id: String,
    #[serde(default)]
    pub telegram_proxy_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RestoreBackupRequest {
    pub encrypted_payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RestoreBackupResponse {
    pub restored_inbounds: usize,
    pub restored_outbounds: usize,
    pub restored_rules: usize,
    pub restored_users: usize,
    pub restored_nodes: usize,
    pub restored_presets: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InboundGroupRecord {
    #[serde(default)]
    pub is_disabled: bool,
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub inbound_ids: Vec<Uuid>,
    #[serde(default)]
    pub user_ids: Vec<Uuid>,
    #[serde(default)]
    pub user_count: i64,
    #[serde(default)]
    pub traffic_used_bytes: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpsertInboundGroupRequest {
    pub is_disabled: Option<bool>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub inbound_ids: Vec<Uuid>,
    pub user_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetGroupUsersRequest {
    #[serde(default)]
    pub user_ids: Vec<Uuid>,
}

impl std::fmt::Debug for AgentSyncResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentSyncResponse")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserCountPoint {
    pub bucket_ts: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserCountSeriesResponse {
    pub metric: String,
    pub period: String,
    pub start: String,
    pub end: String,
    pub count_during_period: i64,
    pub series: std::collections::BTreeMap<String, Vec<UserCountPoint>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AdminUsageResponse {
    pub admin_id: Uuid,
    pub username: String,
    pub used_traffic_bytes: i64,
    pub lifetime_used_traffic_bytes: i64,
    pub period: String,
    pub start: String,
    pub end: String,
    pub points: Vec<TrafficRollupPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserOnlineIpEntry {
    pub node_id: String,
    pub node_name: String,
    pub ips: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserOnlineIpsResponse {
    pub user_id: Uuid,
    pub username: String,
    pub total_ips: usize,
    pub nodes: Vec<UserOnlineIpEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NodeRealtimeStats {
    pub node_id: Uuid,
    pub node_name: String,
    pub status: String,
    pub is_local: bool,
    pub cpu_cores: u32,
    pub cpu_percent: f32,
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub active_connections: usize,
    pub online_users: usize,
    pub uptime_secs: u64,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NodeResourcePoint {
    pub bucket_ts: String,
    pub cpu_percent: f64,
    pub mem_usage_percent: f64,
    pub mem_used_bytes: i64,
    pub mem_total_bytes: i64,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub active_connections: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NodeResourceStatsResponse {
    pub node_id: Uuid,
    pub period: String,
    pub start: String,
    pub end: String,
    pub points: Vec<NodeResourcePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NodeUsageSeriesResponse {
    pub period: String,
    pub start: String,
    pub end: String,
    pub series: std::collections::BTreeMap<String, Vec<TrafficRollupPoint>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SystemUsersStatsResponse {
    pub total_users: i64,
    pub online_users: usize,
    pub active_users: i64,
    pub on_hold_users: i64,
    pub disabled_users: i64,
    pub expired_users: i64,
    pub limited_users: i64,
    pub total_up_bytes: u64,
    pub total_down_bytes: u64,
    pub active_connections: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkerHealthEntry {
    pub name: String,
    pub status: String,
    pub last_tick_at: Option<DateTime<Utc>>,
    pub last_duration_ms: Option<u64>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkersHealthResponse {
    pub workers: Vec<WorkerHealthEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct CleanupSettings {
    pub expired_users_retention_days: Option<u32>,
    pub include_limited_users: bool,
    pub usage_history_retention_days: Option<u32>,
    pub node_stats_retention_days: Option<u32>,
    pub usage_rollup_hourly_after_days: Option<u32>,
    pub usage_rollup_half_day_after_days: Option<u32>,
    pub usage_rollup_daily_after_days: Option<u32>,
    pub reset_usage_clean_chart_data: bool,
    pub record_node_stats: bool,
}

impl Default for CleanupSettings {
    fn default() -> Self {
        Self {
            expired_users_retention_days: None,
            include_limited_users: false,
            usage_history_retention_days: Some(35),
            node_stats_retention_days: Some(30),
            usage_rollup_hourly_after_days: Some(7),
            usage_rollup_half_day_after_days: Some(14),
            usage_rollup_daily_after_days: Some(30),
            reset_usage_clean_chart_data: false,
            record_node_stats: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CleanupRunReport {
    pub deleted_users: u64,
    pub deleted_user_history_rows: u64,
    pub deleted_rollup_rows: u64,
    pub deleted_node_stats_rows: u64,
    pub deleted_user_count_rows: u64,
    pub rolled_up_rows: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct WebhookEndpointConfig {
    pub url: String,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct WebhookSettings {
    pub enable: bool,
    pub webhooks: Vec<WebhookEndpointConfig>,
    pub days_left: Vec<u32>,
    pub usage_percent: Vec<u32>,
    pub timeout_secs: u32,
    pub max_retries: u32,
    pub proxy_url: String,
}

impl Default for WebhookSettings {
    fn default() -> Self {
        Self {
            enable: false,
            webhooks: Vec::new(),
            days_left: vec![1, 3],
            usage_percent: vec![80, 90],
            timeout_secs: 10,
            max_retries: 3,
            proxy_url: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct EntityNotificationChannel {
    pub telegram_chat_id: String,
    pub telegram_topic_id: Option<i64>,
    pub discord_webhook_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct NotificationEntityRoutes {
    pub user: EntityNotificationChannel,
    pub admin: EntityNotificationChannel,
    pub node: EntityNotificationChannel,
    pub core: EntityNotificationChannel,
    pub group: EntityNotificationChannel,
    pub host: EntityNotificationChannel,
    pub api_key: EntityNotificationChannel,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct NotificationEventToggles {
    pub user_created: bool,
    pub user_updated: bool,
    pub user_deleted: bool,
    pub user_status_change: bool,
    pub user_reset_usage: bool,
    pub user_next_plan: bool,
    pub user_sub_revoked: bool,
    pub reached_usage_percent: bool,
    pub reached_days_left: bool,
    pub admin_login: bool,
    pub admin_usage_warning: bool,
    pub admin_usage_warning_percentages: Vec<u32>,
    pub node_offline: bool,
    pub node_recovered: bool,
    pub node_quota: bool,
    pub entity_crud: bool,
}

impl Default for NotificationEventToggles {
    fn default() -> Self {
        Self {
            user_created: true,
            user_updated: true,
            user_deleted: true,
            user_status_change: true,
            user_reset_usage: true,
            user_next_plan: true,
            user_sub_revoked: true,
            reached_usage_percent: true,
            reached_days_left: true,
            admin_login: true,
            admin_usage_warning: true,
            admin_usage_warning_percentages: vec![80, 90],
            node_offline: true,
            node_recovered: true,
            node_quota: true,
            entity_crud: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct AdvancedNotificationSettings {
    pub notify_telegram: bool,
    pub notify_discord: bool,
    pub telegram_bot_token: String,
    pub telegram_chat_id: String,
    pub telegram_topic_id: Option<i64>,
    pub discord_webhook_url: String,
    pub proxy_url: String,
    pub max_retries: u32,
    pub routes: NotificationEntityRoutes,
    pub events: NotificationEventToggles,
}

impl Default for AdvancedNotificationSettings {
    fn default() -> Self {
        Self {
            notify_telegram: false,
            notify_discord: false,
            telegram_bot_token: String::new(),
            telegram_chat_id: String::new(),
            telegram_topic_id: None,
            discord_webhook_url: String::new(),
            proxy_url: String::new(),
            max_retries: 3,
            routes: NotificationEntityRoutes::default(),
            events: NotificationEventToggles::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WebhookOutboxItem {
    pub id: i64,
    pub event: String,
    pub target_url: String,
    pub status: String,
    pub attempts: i64,
    pub max_attempts: i64,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct SubRuleConfig {
    pub pattern: String,
    pub target: String,
    pub response_headers: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct SubFormatEnable {
    pub raw: bool,
    pub base64: bool,
    pub xray: bool,
    pub wireguard: bool,
    pub singbox: bool,
    pub clash: bool,
    pub clash_meta: bool,
    pub outline: bool,
    pub zurvan: bool,
}

impl Default for SubFormatEnable {
    fn default() -> Self {
        Self {
            raw: true,
            base64: true,
            xray: true,
            wireguard: true,
            singbox: true,
            clash: true,
            clash_meta: true,
            outline: true,
            zurvan: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct SubDownloadLink {
    pub name: String,
    pub url: String,
    pub language: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct SubApplicationConfig {
    pub name: String,
    pub icon_url: String,
    pub import_url: String,
    pub description: std::collections::BTreeMap<String, String>,
    pub recommended: bool,
    pub show_when_hwid_enabled: bool,
    pub platform: String,
    pub download_links: Vec<SubDownloadLink>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct CustomVariableEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct HwidPolicySettings {
    pub enabled: bool,
    pub forced: bool,
    pub require_hwid_for_manual_sub: bool,
    pub fallback_limit: Option<u16>,
    pub min_limit: Option<u16>,
    pub max_limit: Option<u16>,
}

impl Default for HwidPolicySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            forced: false,
            require_hwid_for_manual_sub: false,
            fallback_limit: None,
            min_limit: None,
            max_limit: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct AdvancedSubSettings {
    pub url_prefix: String,
    pub announce_url: String,
    pub header_placement: String,
    pub response_headers: std::collections::BTreeMap<String, String>,
    pub rules: Vec<SubRuleConfig>,
    pub manual_sub_request: SubFormatEnable,
    pub applications: Vec<SubApplicationConfig>,
    pub allow_browser_config: bool,
    pub disable_sub_template: bool,
    pub clients_limit: u16,
    pub custom_variables: Vec<CustomVariableEntry>,
    pub hwid: HwidPolicySettings,
    pub auto_append_load: bool,
    pub sort_by_load: bool,
    pub node_load_capacity: u32,
}

impl Default for AdvancedSubSettings {
    fn default() -> Self {
        Self {
            url_prefix: String::new(),
            announce_url: String::new(),
            header_placement: "header".to_owned(),
            response_headers: std::collections::BTreeMap::new(),
            rules: Vec::new(),
            manual_sub_request: SubFormatEnable::default(),
            applications: Vec::new(),
            allow_browser_config: true,
            disable_sub_template: false,
            clients_limit: 10,
            custom_variables: Vec::new(),
            hwid: HwidPolicySettings::default(),
            auto_append_load: false,
            sort_by_load: false,
            node_load_capacity: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct AdminSubBranding {
    pub admin_id: Uuid,
    pub sub_domain: String,
    pub sub_template: String,
    pub profile_title: String,
    pub support_url: String,
    pub custom_variables: Vec<CustomVariableEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export)]
pub struct FullClientTemplate {
    pub id: Uuid,
    pub name: String,
    pub template_type: String,
    pub content: String,
    pub is_default: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpsertFullClientTemplateRequest {
    pub id: Option<Uuid>,
    pub name: String,
    pub template_type: String,
    pub content: String,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct RoleLimits {
    pub max_users: Option<i32>,
    pub max_active_users: Option<i32>,
    pub max_data_limit_gb: Option<i64>,
    pub min_data_limit_gb: Option<i64>,
    pub max_expire_days: Option<i32>,
    pub min_expire_days: Option<i32>,
    pub allow_unlimited_data: bool,
    pub allow_unlimited_time: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct RoleFeatures {
    pub allow_on_hold: bool,
    pub allow_next_plan: bool,
    pub allow_sub_branding: bool,
    pub allow_bulk_create: bool,
    pub allow_delete_expired: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct RoleAccess {
    pub allowed_group_ids: Vec<Uuid>,
    pub allowed_preset_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct RoleHwidSettings {
    pub enabled: bool,
    pub forced: bool,
    pub default_limit: Option<u16>,
    pub max_limit: Option<u16>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(default)]
#[ts(export)]
pub struct RolePolicy {
    pub action_scopes: std::collections::BTreeMap<String, String>,
    pub limits: RoleLimits,
    pub features: RoleFeatures,
    pub access: RoleAccess,
    pub hwid: RoleHwidSettings,
    pub disabled_when_limited: bool,
    pub disconnect_users_when_limited: bool,
    pub disconnect_users_when_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BulkUsersFromTemplateRequest {
    pub preset_id: Uuid,
    pub prefix: String,
    pub count: u16,
    #[serde(default)]
    pub start_index: Option<u32>,
    #[serde(default)]
    pub owner_admin_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BulkApplyTemplateRequest {
    pub user_ids: Vec<Uuid>,
    pub preset_id: Uuid,
    #[serde(default)]
    pub reset_usage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BulkAdminActionRequest {
    pub ids: Vec<Uuid>,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BulkGroupActionRequest {
    pub ids: Vec<Uuid>,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateAdminTelegramRequest {
    pub telegram_id: Option<i64>,
}

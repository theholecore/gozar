export type QualityControlWindow = "24h" | "7d" | "30d" | "all";

export interface QualityControlReport {
  window: QualityControlWindow;
  generated_at: string;
  summary: {
    total_bytes: number;
    total_up_bytes: number;
    total_down_bytes: number;
    all_time_inbound_bytes: number;
    tunnel_bytes: number;
    direct_bytes: number;
    tunnel_share_pct: number;
    direct_share_pct: number;
    tunnel_inbounds_count: number;
    direct_inbounds_count: number;
    enabled_inbounds_count: number;
    unused_enabled_inbounds_count: number;
    total_users: number;
    active_users_total: number;
    active_users_in_window: number;
    inactive_users_in_window: number;
    online_users_now: number;
    active_connections_now: number;
    avg_bytes_per_active_user: number;
  };
  path_trend: {
    bucket_ts: string;
    tunnel_bytes: number;
    direct_bytes: number;
    total_bytes: number;
  }[];
  nodes: {
    node_id: string;
    name: string;
    status: string;
    country_code: string | null;
    active_connections: number;
    cpu_percent: number;
    memory_used_bytes: number;
    inbound_count: number;
    enabled_inbound_count: number;
    tunnel_bytes: number;
    direct_bytes: number;
    period_bytes: number;
    total_bytes: number;
    share_pct: number;
  }[];
  locations: {
    code: string;
    label: string;
    tunnel_bytes: number;
    direct_bytes: number;
    period_bytes: number;
    share_pct: number;
    inbound_count: number;
  }[];
  protocols: {
    label: string;
    protocol: string;
    transport: string;
    period_bytes: number;
    share_pct: number;
    inbound_count: number;
  }[];
  inbounds: {
    id: string;
    node_name: string;
    tag: string;
    remark: string;
    protocol: string;
    transport: string;
    location: string;
    path_type: "tunnel" | "direct";
    port: number;
    is_enabled: boolean;
    period_up_bytes: number;
    period_down_bytes: number;
    period_bytes: number;
    total_bytes: number;
    share_pct: number;
  }[];
  peak_hours: {
    hour: number;
    bytes: number;
    active_user_samples: number;
  }[];
  user_tiers: {
    heavy_count: number;
    medium_count: number;
    light_count: number;
    zero_count: number;
  };
  top_users: {
    username: string;
    status: string;
    period_up_bytes: number;
    period_down_bytes: number;
    period_bytes: number;
    total_used_bytes: number;
    traffic_limit_bytes: number;
    quota_used_pct: number;
    ip_limit: number;
    online: boolean;
    active_connections: number;
  }[];
}

export type AdminRole = "read_only" | "reseller" | "admin" | "super_admin";

export interface AdminView {
  id: string;
  username: string;
  role: AdminRole;
  totp_enabled: boolean;
  is_active: boolean;
  last_login_at: string | null;
  created_at: string;
  used_traffic_bytes?: number;
  lifetime_used_traffic_bytes?: number;
  telegram_id?: number | null;
}

export interface AuthStatusResponse {
  initialized: boolean;
  authenticated: boolean;
  admin: AdminView | null;
  csrf_token: string | null;
  panel_path: string;
  version: string;
}

export interface LoginResponse {
  admin: AdminView;
  csrf_token: string;
  requires_totp: boolean;
}

export interface TotpEnrollResponse {
  secret_base32: string;
  otpauth_uri: string;
  recovery_codes: string[];
}

export interface AuditLogEntry {
  id: number;
  admin_id: string | null;
  admin_username: string | null;
  action: string;
  target_type: string;
  target_id: string | null;
  ip_address: string;
  details_json: string;
  created_at: string;
}

export type SupervisorState = "stopped" | "starting" | "running" | "crashed" | "not_installed";

export interface ZurvanHealthInfo {
  status: string;
  version: string;
  uptime_secs: number;
  active_connections: number;
  dynamic_users: number;
  generation: number;
}

export interface ZurvanStatusResponse {
  supervisor_state: SupervisorState;
  binary_path: string;
  config_path: string;
  api_url: string;
  pid: number | null;
  restart_count: number;
  last_error: string | null;
  health: ZurvanHealthInfo | null;
}

export interface CliCommandOutput {
  success: boolean;
  exit_code: number;
  stdout: string;
  stderr: string;
  duration_ms: number;
}

export interface HostMetricsSnapshot {
  timestamp: string;
  cpu_usage_percent: number;
  cpu_brand: string;
  cpu_physical_cores: number;
  cpu_logical_cores: number;
  cpu_freq_mhz: number;
  cpu_arch: string;
  memory_used_bytes: number;
  memory_total_bytes: number;
  swap_used_bytes: number;
  swap_total_bytes: number;
  load_one: number;
  load_five: number;
  load_fifteen: number;
  net_rx_bytes_per_sec: number;
  net_tx_bytes_per_sec: number;
  uptime_secs: number;
  open_fds: number;
}

export interface ZurvanMetricsSnapshot {
  timestamp: string;
  supervisor_state: SupervisorState;
  active_connections: number;
  dynamic_users: number;
  generation: number;
  total_bytes_up: number;
  total_bytes_down: number;
}

export interface StreamLogEntry {
  timestamp: string;
  level: string;
  source: string;
  message: string;
}

export interface AlertEvent {
  timestamp: string;
  severity: "info" | "warning" | "critical";
  title: string;
  message: string;
}

export type WsServerEvent =
  | { type: "host_metrics"; payload: HostMetricsSnapshot }
  | { type: "zurvan_metrics"; payload: ZurvanMetricsSnapshot }
  | { type: "log"; payload: StreamLogEntry }
  | { type: "alert"; payload: AlertEvent }
  | { type: "heartbeat"; payload: { timestamp: string } };

let csrfTokenCache = "";

export function setCsrfToken(token: string | null) {
  csrfTokenCache = token ?? "";
}

export function getCsrfToken(): string {
  return csrfTokenCache;
}

export function getBasePath(): string {
  const raw = (window as Window & { __DIDVAN_BASE_PATH__?: string }).__DIDVAN_BASE_PATH__;
  if (!raw || raw === "/") {
    return "";
  }
  return raw.endsWith("/") ? raw.slice(0, -1) : raw;
}

export function publicPortalUrl(token: string): string {
  const panel = getBasePath();
  const route = panel === "/portal" || panel.startsWith("/portal/") ? "sub" : "portal";
  return `${window.location.origin}/${route}/${encodeURIComponent(token)}`;
}

export function stripBasePath(pathname: string): string {
  const base = getBasePath();
  if (!base) {
    return pathname || "/";
  }
  if (pathname === base) {
    return "/";
  }
  if (pathname.startsWith(`${base}/`)) {
    return pathname.slice(base.length) || "/";
  }
  return pathname || "/";
}

async function responseError(resp: Response): Promise<string> {
  const fallback = `HTTP ${resp.status}`;
  const text = (await resp.text()).trim();
  try {
    const message = JSON.parse(text)?.message;
    return typeof message === "string" && message.trim() ? message : fallback;
  } catch {
    return text && text.length <= 512 && !text.includes("<") && text !== "svg" ? text : fallback;
  }
}

export async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (!headers.has("content-type") && init.body) {
    headers.set("content-type", "application/json");
  }
  if (csrfTokenCache && init.method && init.method !== "GET") {
    headers.set("x-csrf-token", csrfTokenCache);
  }

  const resp = await fetch(`${getBasePath()}/api/v1${path}`, {
    ...init,
    credentials: "include",
    headers,
  });

  if (!resp.ok) {
    throw new Error(await responseError(resp));
  }

  if (resp.status === 204) {
    return undefined as T;
  }
  return (await resp.json()) as T;
}

export interface PermissionsResponse {
  is_super_admin: boolean;
  role: AdminRole;
  permissions: Record<string, "none" | "read" | "write">;
}

export interface GeoFileEntry {
  tag: string;
  format: string;
  source_type: string;
  source_url: string | null;
  local_path: string;
  rule_count: number;
  exists: boolean;
  size_bytes: number;
  updated_at: string | null;
}

export interface NodeVersionEntry {
  node_id: string;
  node_name: string;
  status: string;
  agent_version: string | null;
  core_version: string | null;
}

export interface GeoFilesResponse {
  local_core_version: string;
  binary_path: string;
  rule_sets: GeoFileEntry[];
  node_versions: NodeVersionEntry[];
}

export interface RefreshGeoFilesResponse {
  refreshed: number;
  skipped: number;
  errors: string[];
}

export interface NodeProbeResult {
  id: string;
  name: string;
  address: string;
  api_port: number;
  is_local: boolean;
  reachable: boolean;
  latency_ms: number | null;
  status: string;
  error: string | null;
}

export const api = {
  authStatus: () => apiFetch<AuthStatusResponse>("/auth/status"),
  myPermissions: () => apiFetch<PermissionsResponse>("/auth/permissions"),
  setup: (username: string, password: string) =>
    apiFetch<LoginResponse>("/auth/setup", {
      method: "POST",
      body: JSON.stringify({ username, password }),
    }),
  login: (username: string, password: string, totp_code?: string) =>
    apiFetch<LoginResponse>("/auth/login", {
      method: "POST",
      body: JSON.stringify({ username, password, totp_code: totp_code || null }),
    }),
  logout: () => apiFetch<void>("/auth/logout", { method: "POST" }),
  enrollTotp: () => apiFetch<TotpEnrollResponse>("/auth/2fa/enroll", { method: "POST" }),
  verifyTotp: (code: string) =>
    apiFetch<void>("/auth/2fa/verify", {
      method: "POST",
      body: JSON.stringify({ code }),
    }),
  disableTotp: () => apiFetch<void>("/auth/2fa/disable", { method: "POST" }),
  listAdmins: () => apiFetch<AdminView[]>("/admins"),
  createAdmin: (username: string, password: string, role: AdminRole) =>
    apiFetch<AdminView>("/admins", {
      method: "POST",
      body: JSON.stringify({ username, password, role }),
    }),
  deleteAdmin: (id: string) => apiFetch<void>(`/admins/${id}`, { method: "DELETE" }),
  auditLogs: (limit = 50) => apiFetch<AuditLogEntry[]>(`/audit-logs?limit=${limit}`),
  zurvanStatus: () => apiFetch<ZurvanStatusResponse>("/zurvan/status"),
  zurvanStart: () => apiFetch<ZurvanStatusResponse>("/zurvan/start", { method: "POST" }),
  zurvanStop: () => apiFetch<ZurvanStatusResponse>("/zurvan/stop", { method: "POST" }),
  zurvanRestart: () => apiFetch<ZurvanStatusResponse>("/zurvan/restart", { method: "POST" }),
  zurvanDoctor: () => apiFetch<CliCommandOutput>("/zurvan/doctor"),
  zurvanKeygen: () => apiFetch<CliCommandOutput>("/zurvan/keygen", { method: "POST" }),
  zurvanKeygenStructured: (kind = "all") =>
    apiFetch<StructuredKeygenResponse>(
      `/zurvan/keygen/structured?kind=${encodeURIComponent(kind)}`,
      { method: "POST" },
    ),
  zurvanRealityCheck: (target: string) =>
    apiFetch<CliCommandOutput>("/zurvan/reality-check", {
      method: "POST",
      body: JSON.stringify({ target }),
    }),
  zurvanConnections: () => apiFetch<ActiveConnectionView[]>("/zurvan/connections"),
  zurvanKillSession: (id: number) =>
    apiFetch<void>(`/zurvan/sessions/${id}`, { method: "DELETE" }),
  zurvanSelectors: () => apiFetch<SelectorEntry[]>("/zurvan/selectors"),
  zurvanLogs: (level?: string, limit = 150) => {
    const params = new URLSearchParams({ limit: String(limit) });
    if (level && level !== "all") params.set("level", level);
    return apiFetch<StreamLogEntry[]>(`/zurvan/logs?${params.toString()}`);
  },
  zurvanGeofiles: () => apiFetch<GeoFilesResponse>("/zurvan/geofiles"),
  zurvanRefreshGeofiles: () =>
    apiFetch<RefreshGeoFilesResponse>("/zurvan/geofiles/refresh", { method: "POST" }),
  zurvanSwitchSelector: (group: string, target: string) =>
    apiFetch<void>(`/zurvan/selectors/${encodeURIComponent(group)}`, {
      method: "PUT",
      body: JSON.stringify({ target }),
    }),
  listPasskeys: () => apiFetch<PasskeyCredentialView[]>("/auth/passkeys"),
  createPasskey: (req: { credential_id: string; public_key_b64: string; label: string }) =>
    apiFetch<PasskeyCredentialView>("/auth/passkeys", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  deletePasskey: (id: string) => apiFetch<void>(`/auth/passkeys/${id}`, { method: "DELETE" }),
  passkeyRegisterStart: () =>
    apiFetch<{
      challenge: string;
      user_id: string;
      username: string;
      exclude_credentials: string[];
    }>("/auth/passkeys/register/start", { method: "POST" }),
  passkeyRegisterFinish: (req: {
    label: string;
    credential_id: string;
    client_data_json_b64: string;
    public_key_spki_b64: string;
  }) =>
    apiFetch<PasskeyCredentialView>("/auth/passkeys/register/finish", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  passkeyLoginStart: (username?: string) =>
    apiFetch<{ challenge: string; allow_credentials: string[] }>("/auth/passkeys/login/start", {
      method: "POST",
      body: JSON.stringify({ username: username || null }),
    }),
  passkeyLoginFinish: (req: {
    credential_id: string;
    client_data_json_b64: string;
    authenticator_data_b64: string;
    signature_b64: string;
  }) =>
    apiFetch<LoginResponse>("/auth/passkeys/login/finish", {
      method: "POST",
      body: JSON.stringify(req),
    }),
};

export interface StructuredKeygenResponse {
  uuid: string | null;
  x25519_private: string | null;
  x25519_public: string | null;
  wg_private: string | null;
  wg_public: string | null;
  reality_short_id: string | null;
  vless_decryption: string | null;
  vless_encryption: string | null;
  vless_xorpub_dec: string | null;
  vless_xorpub_enc: string | null;
  ss2022_128_psk: string | null;
  ss2022_256_psk: string | null;
  dnstt_private: string | null;
  dnstt_public: string | null;
  raw_stdout: string;
}

export interface InboundPreviewResponse {
  zurvan_toml: string;
  sample_share_uri: string;
  warnings: string[];
  valid: boolean;
  validation_error: string | null;
}

export interface InboundRecord {
  id: string;
  node_id: string;
  tag: string;
  remark: string;
  protocol: string;
  listen: string;
  port: number;
  share_address_strategy: string;
  share_host_override: string | null;
  sub_sort_order: number;
  traffic_limit_bytes: number;
  traffic_used_bytes: number;
  traffic_reset_strategy: string;
  expire_at: string | null;
  settings_json: string;
  tls_json: string;
  transport_json: string;
  sniff_enabled: boolean;
  sniff_override_destination: boolean;
  sniff_protocols_json: string;
  sockopt_json: string;
  finalmask_json: string;
  fallbacks_json: string;
  allow_all_users: boolean;
  is_enabled: boolean;
  created_at: string;
  updated_at: string;
}

export interface InboundGroupRecord {
  is_disabled: boolean;
  id: string;
  name: string;
  description: string;
  inbound_ids: string[];
  user_ids: string[];
  user_count: number;
  traffic_used_bytes: number;
  created_at: string;
  updated_at: string;
}

export interface UpsertInboundGroupRequest {
  is_disabled?: boolean;
  name: string;
  description: string;
  inbound_ids: string[];
  user_ids?: string[];
}

export interface UpsertInboundRequest {
  tag: string;
  remark?: string;
  protocol: string;
  listen: string;
  port: number;
  share_address_strategy?: string;
  share_host_override?: string | null;
  sub_sort_order?: number;
  traffic_limit_bytes?: number;
  traffic_reset_strategy?: string;
  expire_at?: string | null;
  settings_json: string;
  tls_json: string;
  transport_json: string;
  sniff_enabled: boolean;
  sniff_override_destination?: boolean;
  sniff_protocols_json?: string;
  sockopt_json?: string;
  finalmask_json?: string;
  fallbacks_json?: string;
  allow_all_users?: boolean;
  is_enabled: boolean;
}

export interface OutboundRecord {
  id: string;
  node_id: string;
  node_ids?: string[];
  tag: string;
  protocol: string;
  settings_json: string;
  is_default: boolean;
  created_at: string;
  updated_at: string;
}

export interface UpsertOutboundRequest {
  tag: string;
  protocol: string;
  settings_json: string;
  is_default: boolean;
  node_ids?: string[];
}

export interface CertificateView {
  id: string;
  domain: string;
  provider: string;
  expires_at: string;
  auto_renew: boolean;
  created_at: string;
}

export interface RuleSetRecord {
  id: string;
  tag: string;
  source_type: string;
  source_url: string | null;
  local_path: string;
  format: string;
  rule_count: number;
  updated_at: string;
}

export interface RoutingRuleRecord {
  id: string;
  node_id: string;
  node_ids?: string[];
  priority: number;
  name: string;
  match_json: string;
  outbound_tag: string;
  is_enabled: boolean;
  created_at: string;
}

export interface UpsertRoutingRuleRequest {
  priority: number;
  name: string;
  match_json: string;
  outbound_tag: string;
  is_enabled: boolean;
  node_ids?: string[];
}

export interface DnsServerEntry {
  tag: string;
  address: string;
  detour: string | null;
}

export interface SplitDnsConfig {
  servers: DnsServerEntry[];
  fakeip_enabled: boolean;
  fakeip_inet4_range: string;
  fakeip_inet6_range: string;
  cache_capacity: number;
  edns_client_subnet: string | null;
}

export interface GeneratedConfigResponse {
  config_toml: string;
  inbound_count: number;
  outbound_count: number;
  rule_count: number;
}

export interface ConfigRevisionEntry {
  id: number;
  generation: number;
  summary: string;
  author_admin_id: string | null;
  created_at: string;
}

export interface ConfigRevisionDetail {
  id: number;
  generation: number;
  summary: string;
  config_toml: string;
  author_admin_id: string | null;
  created_at: string;
}

export interface SubscriptionProfile {
  id: string;
  username: string;
  email: string | null;
  status: string;
  traffic_limit_bytes: number;
  traffic_used_bytes: number;
  expire_at: string | null;
  ip_limit: number;
  sub_token: string;
  group_ids?: string[];
  created_at: string;
}

export interface ShareUriItem {
  tag: string;
  protocol: string;
  uri: string;
}

export interface PublicSubPortalData {
  username: string;
  status: string;
  traffic_limit_bytes: number;
  traffic_used_bytes: number;
  expire_at: string | null;
  ip_limit: number;
  reset_strategy: string;
  online_nodes: number;
  sub_url: string;
  uris: ShareUriItem[];
  profile_title?: string;
  support_url?: string;
  profile_web_page_url?: string;
  announce?: string;
  device_limit?: number;
  registered_devices?: number;
}

export const proxyApi = {
  getSmartIranRouting: () =>
    apiFetch<{
      enabled: boolean;
      block_ads: boolean;
      block_security: boolean;
      block_ir_domains: boolean;
      block_ir_ips: boolean;
      repo_url: string;
      rule_sets: { tag: string; installed: boolean; rule_count: number; updated_at: string | null }[];
    }>("/routing/smart-iran"),
  updateSmartIranRouting: (req: {
    enabled: boolean;
    block_ads: boolean;
    block_security: boolean;
    block_ir_domains: boolean;
    block_ir_ips: boolean;
    refresh_rules?: boolean;
  }) =>
    apiFetch<{
      enabled: boolean;
      block_ads: boolean;
      block_security: boolean;
      block_ir_domains: boolean;
      block_ir_ips: boolean;
      repo_url: string;
      rule_sets: { tag: string; installed: boolean; rule_count: number; updated_at: string | null }[];
    }>("/routing/smart-iran", { method: "POST", body: JSON.stringify(req) }),
  listInbounds: () => apiFetch<InboundRecord[]>("/inbounds"),
  createInbound: (req: UpsertInboundRequest) =>
    apiFetch<InboundRecord>("/inbounds", { method: "POST", body: JSON.stringify(req) }),
  updateInbound: (id: string, req: UpsertInboundRequest) =>
    apiFetch<void>(`/inbounds/${id}`, { method: "PUT", body: JSON.stringify(req) }),
  deleteInbound: (id: string) => apiFetch<void>(`/inbounds/${id}`, { method: "DELETE" }),
  previewInbound: (req: UpsertInboundRequest) =>
    apiFetch<InboundPreviewResponse>("/inbounds/preview", {
      method: "POST",
      body: JSON.stringify(req),
    }),

  listInboundGroups: () => apiFetch<InboundGroupRecord[]>("/inbound-groups"),
  createInboundGroup: (req: UpsertInboundGroupRequest) =>
    apiFetch<InboundGroupRecord>("/inbound-groups", { method: "POST", body: JSON.stringify(req) }),
  updateInboundGroup: (id: string, req: UpsertInboundGroupRequest) =>
    apiFetch<InboundGroupRecord>(`/inbound-groups/${id}`, { method: "PUT", body: JSON.stringify(req) }),
  deleteInboundGroup: (id: string) => apiFetch<void>(`/inbound-groups/${id}`, { method: "DELETE" }),
  setInboundGroupUsers: (id: string, user_ids: string[]) =>
    apiFetch<InboundGroupRecord>(`/inbound-groups/${id}/users`, {
      method: "PUT",
      body: JSON.stringify({ user_ids }),
    }),

  listOutbounds: () => apiFetch<OutboundRecord[]>("/outbounds"),
  createOutbound: (req: UpsertOutboundRequest) =>
    apiFetch<OutboundRecord>("/outbounds", { method: "POST", body: JSON.stringify(req) }),
  updateOutbound: (id: string, req: UpsertOutboundRequest) =>
    apiFetch<OutboundRecord>(`/outbounds/${id}`, { method: "PUT", body: JSON.stringify(req) }),
  deleteOutbound: (id: string) => apiFetch<void>(`/outbounds/${id}`, { method: "DELETE" }),

  listCertificates: () => apiFetch<CertificateView[]>("/certificates"),
  createCertificate: (req: {
    domain: string;
    provider: string;
    cert_pem?: string | null;
    key_pem?: string | null;
    auto_renew: boolean;
  }) => apiFetch<CertificateView>("/certificates", { method: "POST", body: JSON.stringify(req) }),
  deleteCertificate: (id: string) => apiFetch<void>(`/certificates/${id}`, { method: "DELETE" }),

  listRuleSets: () => apiFetch<RuleSetRecord[]>("/rule-sets"),
  createRuleSet: (req: {
    tag: string;
    source_type: string;
    source_url?: string | null;
    format: string;
    raw_rules?: string | null;
  }) => apiFetch<RuleSetRecord>("/rule-sets", { method: "POST", body: JSON.stringify(req) }),
  deleteRuleSet: (id: string) => apiFetch<void>(`/rule-sets/${id}`, { method: "DELETE" }),

  listRoutingRules: () => apiFetch<RoutingRuleRecord[]>("/routing-rules"),
  createRoutingRule: (req: UpsertRoutingRuleRequest) =>
    apiFetch<RoutingRuleRecord>("/routing-rules", { method: "POST", body: JSON.stringify(req) }),
  updateRoutingRule: (id: string, req: UpsertRoutingRuleRequest) =>
    apiFetch<RoutingRuleRecord>(`/routing-rules/${id}`, { method: "PUT", body: JSON.stringify(req) }),
  deleteRoutingRule: (id: string) => apiFetch<void>(`/routing-rules/${id}`, { method: "DELETE" }),

  getDns: () => apiFetch<SplitDnsConfig>("/dns"),
  updateDns: (cfg: SplitDnsConfig) =>
    apiFetch<SplitDnsConfig>("/dns", { method: "PUT", body: JSON.stringify(cfg) }),

  synthesizeConfig: () => apiFetch<GeneratedConfigResponse>("/config/synthesize"),
  reloadConfig: (config_toml: string, summary?: string) =>
    apiFetch<CliCommandOutput>("/zurvan/reload", {
      method: "POST",
      body: JSON.stringify({ config_toml, summary: summary ?? null }),
    }),
  listRevisions: () => apiFetch<ConfigRevisionEntry[]>("/zurvan/revisions"),
  getRevisionDetail: (id: number) => apiFetch<ConfigRevisionDetail>(`/config/revisions/${id}`),
  convertLegacy: (source_format: string, raw_config: string) =>
    apiFetch<CliCommandOutput>("/config/convert", {
      method: "POST",
      body: JSON.stringify({ source_format, raw_config }),
    }),

  listSubscriptions: () => apiFetch<SubscriptionProfile[]>("/subscriptions"),
  getSubSettings: () => apiFetch<SubSettings>("/subscriptions/settings"),
  saveSubSettings: (req: SubSettings) =>
    apiFetch<SubSettings>("/subscriptions/settings", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  createSubscription: (req: {
    username: string;
    email?: string | null;
    traffic_limit_gb: number;
    expire_days?: number | null;
    ip_limit: number;
  }) => apiFetch<SubscriptionProfile>("/subscriptions", { method: "POST", body: JSON.stringify(req) }),
  deleteSubscription: (id: string) => apiFetch<void>(`/subscriptions/${id}`, { method: "DELETE" }),
  subscriptionUris: (token: string) => apiFetch<ShareUriItem[]>(`/subscriptions/${token}/uris`),
  publicPortal: async (token: string): Promise<PublicSubPortalData> => {
    const resp = await fetch(`/api/v1/public/sub/${encodeURIComponent(token)}`, {
      credentials: "omit",
    });
    if (!resp.ok) {
      throw new Error(await responseError(resp));
    }
    return (await resp.json()) as PublicSubPortalData;
  },
};

export interface SubSettings {
  profile_title: string;
  support_url: string;
  profile_web_page_url: string;
  announce: string;
  update_interval_hours: number;
  shuffle_configs: boolean;
}

export interface UserRecord {
  id: string;
  username: string;
  email: string | null;
  status: string;
  traffic_limit_bytes: number;
  traffic_used_bytes: number;
  expire_at: string | null;
  on_hold_duration_secs: number | null;
  ip_limit: number;
  sub_token: string;
  group_ids?: string[];
  note?: string;
  reset_strategy: string;
  owner_admin_id: string | null;
  online?: boolean;
  active_connections?: number;
  created_at: string;
  updated_at: string;
}

export interface PlanPresetRecord {
  id: string;
  name: string;
  traffic_limit_gb: number;
  expire_days: number;
  ip_limit: number;
  reset_strategy: string;
  created_at: string;
}

export interface NotificationChannelView {
  id: string;
  name: string;
  channel_type: string;
  events_json: string;
  is_enabled: boolean;
  created_at: string;
}

export interface NodeRecord {
  id: string;
  name: string;
  address: string;
  api_port: number;
  is_local: boolean;
  status: string;
  tags_json: string;
  country_code: string | null;
  lat: number | null;
  lon: number | null;
  active_connections?: number;
  cpu_percent?: number;
  memory_used_bytes?: number;
  traffic_up_bytes?: number;
  traffic_down_bytes?: number;
  allowed_ips?: string[];
  last_seen_at: string | null;
  created_at: string;
}

export interface TrafficSummaryResponse {
  total_up_bytes: number;
  total_down_bytes: number;
  total_bytes: number;
  online_users: number;
  active_connections: number;
}

export interface RouteTraceResponse {
  matched_rule_name: string | null;
  matched_priority: number | null;
  outbound_tag: string;
  reason: string;
}

export interface FirewallBanRecord {
  id: string;
  ip_address: string;
  reason: string;
  expires_at: string | null;
  created_at: string;
}

export interface ActiveConnectionView {
  id: number;
  inbound: string;
  destination: string;
  upload: number;
  download: number;
}

export interface SelectorEntry {
  group: string;
  current: string;
}

export interface TrafficRollupPoint {
  bucket_ts: string;
  bytes_up: number;
  bytes_down: number;
}

export interface PasskeyCredentialView {
  id: string;
  credential_id: string;
  label: string;
  sign_count: number;
  created_at: string;
}

export interface FirewallApplyResponse {
  applied: boolean;
  message: string;
  rules_preview: string;
}

export interface NftablesPreviewResponse {
  script: string;
  port_count: number;
}

export interface ResellerQuotaView {
  admin_id: string;
  max_users: number;
  max_traffic_gb: number;
  credit_balance: number;
  updated_at: string;
}

export const opsApi = {
  qualityControlReport: (window: QualityControlWindow = "7d") =>
    apiFetch<QualityControlReport>(`/traffic/quality-control?window=${encodeURIComponent(window)}`),
  listUsers: () => apiFetch<UserRecord[]>("/users"),
  createUser: (req: {
    rate_pct?: number;
    raw_limit?: number;
    node_ids?: string[];
    username: string;
    email?: string | null;
    traffic_limit_gb?: number;
    traffic_limit_bytes?: number;
    operation_id?: string;
    expire_at?: string | null;
    lifetime_seconds?: number | null;
    expire_days?: number | null;
    on_hold_days?: number | null;
    ip_limit: number;
    reset_strategy: string;
    inbound_ids?: string[];
    group_ids?: string[];
    note?: string | null;
  }) => apiFetch<UserRecord>("/users", { method: "POST", body: JSON.stringify(req) }),
  updateUser: (
    id: string,
    req: {
      email?: string | null;
      status?: string | null;
      traffic_limit_gb?: number | null;
      traffic_limit_bytes?: number;
      expire_at?: string | null;
      clear_expiry?: boolean;
      expire_days?: number | null;
      ip_limit?: number | null;
      reset_strategy?: string | null;
      inbound_ids?: string[] | null;
      group_ids?: string[] | null;
      rotate_token?: boolean;
      note?: string | null;
    },
  ) => apiFetch<UserRecord>(`/users/${id}`, { method: "PUT", body: JSON.stringify(req) }),
  userBindings: (id: string) => apiFetch<string[]>(`/users/${id}/bindings?direct=true`),
  userTraffic: (id: string, range: "24h" | "7d" | "30d" = "24h") =>
    apiFetch<TrafficRollupPoint[]>(`/users/${id}/traffic?range=${range}`),
  bulkUserAction: (
    ids: string[],
    action: string,
    extras?: { delta_gb?: number; delta_days?: number; group_ids?: string[] },
  ) =>
    apiFetch<void>("/users/bulk", {
      method: "POST",
      body: JSON.stringify({ ids, action, ...extras }),
    }),
  trafficRollups: (entityType = "user", resolution = "hourly", limit = 24) =>
    apiFetch<TrafficRollupPoint[]>(
      `/traffic/rollups?entity_type=${encodeURIComponent(entityType)}&resolution=${encodeURIComponent(resolution)}&limit=${limit}`,
    ),
  trafficSummary: () => apiFetch<TrafficSummaryResponse>("/traffic/summary"),
  applyFirewall: () =>
    apiFetch<FirewallApplyResponse>("/firewall/apply", { method: "POST" }),

  listPresets: () => apiFetch<PlanPresetRecord[]>("/presets"),
  createPreset: (req: {
    name: string;
    traffic_limit_gb: number;
    expire_days: number;
    ip_limit: number;
    reset_strategy: string;
  }) => apiFetch<PlanPresetRecord>("/presets", { method: "POST", body: JSON.stringify(req) }),
  deletePreset: (id: string) => apiFetch<void>(`/presets/${id}`, { method: "DELETE" }),
  listResellerQuotas: () => apiFetch<ResellerQuotaView[]>("/resellers/quotas"),
  upsertResellerQuota: (req: {
    admin_id: string;
    max_users: number;
    max_traffic_gb: number;
    credit_balance: number;
  }) =>
    apiFetch<ResellerQuotaView>("/resellers/quotas", {
      method: "PUT",
      body: JSON.stringify(req),
    }),

  listNotifications: () => apiFetch<NotificationChannelView[]>("/notifications"),
  createNotification: (req: {
    name: string;
    channel_type: string;
    config_json: string;
    events_json: string;
  }) =>
    apiFetch<NotificationChannelView>("/notifications", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  deleteNotification: (id: string) => apiFetch<void>(`/notifications/${id}`, { method: "DELETE" }),
  testNotification: (id: string) => apiFetch<void>(`/notifications/${id}/test`, { method: "POST" }),

  listNodes: () => apiFetch<NodeRecord[]>("/nodes"),
  createNode: (req: {
    name: string;
    address: string;
    api_port: number;
    tags: string[];
    country_code?: string | null;
    lat?: number | null;
    lon?: number | null;
    allowed_ips?: string[];
  }) => apiFetch<NodeRecord>("/nodes", { method: "POST", body: JSON.stringify(req) }),
  rotateNodeAgentKey: (id: string) =>
    apiFetch<CreateApiKeyResponse>(`/nodes/${id}/agent-key/rotate`, { method: "POST" }),
  deleteNode: (id: string) => apiFetch<void>(`/nodes/${id}`, { method: "DELETE" }),
  probeNode: (id: string) => apiFetch<NodeProbeResult>(`/nodes/${id}/probe`, { method: "POST" }),
  probeAllNodes: () => apiFetch<NodeProbeResult[]>("/nodes/probe", { method: "POST" }),

  traceRoute: (req: {
    domain?: string | null;
    ip?: string | null;
    protocol?: string | null;
    node_id?: string | null;
    inbound?: string | null;
    port?: number | null;
  }) =>
    apiFetch<RouteTraceResponse>("/diagnostics/route-trace", {
      method: "POST",
      body: JSON.stringify(req),
    }),

  listBans: () => apiFetch<FirewallBanRecord[]>("/firewall/bans"),
  createBan: (req: { ip_address: string; reason: string; ttl_minutes?: number | null }) =>
    apiFetch<FirewallBanRecord>("/firewall/bans", { method: "POST", body: JSON.stringify(req) }),
  deleteBan: (id: string) => apiFetch<void>(`/firewall/bans/${id}`, { method: "DELETE" }),
  nftablesPreview: () => apiFetch<NftablesPreviewResponse>("/firewall/nftables-preview"),
};

export interface ApiKeyView {
  id: string;
  name: string;
  key_prefix: string;
  scope: string;
  last_used_at: string | null;
  created_at: string;
  request_limit?: number | null;
  request_count?: number;
  inherit_permissions?: boolean;
  is_enabled?: boolean;
}

export interface CreateApiKeyResponse {
  key: ApiKeyView;
  raw_token: string;
}

export interface BackupSnapshotRecord {
  id: string;
  filename: string;
  size_bytes: number;
  sha256: string;
  destination: string;
  created_at: string;
}

export interface CreateBackupResponse {
  snapshot: BackupSnapshotRecord;
  encrypted_payload: string;
}

export interface PanelMigrateResponse {
  imported_users: number;
  imported_inbounds: number;
}

export interface SystemVersionResponse {
  panel_uptime_secs?: number;
  didvan_version: string;
  zurvan_version: string;
  rust_edition: string;
  target_arch: string;
  database_engine: string;
}

export interface PanelSettingsView {
  listen_host: string;
  listen_port: number;
  panel_path: string;
  ip_allowlist: string;
  https_enabled: boolean;
  tls_mode: string;
  tls_domain: string;
  acme_email: string;
  acme_challenge: string;
  tls_cert_path: string;
  tls_key_path: string;
  tls_expires_at: string | null;
  secure_cookies: boolean;
  restart_required: boolean;
  updated_at: string;
}

export interface UpdatePanelSettingsRequest {
  listen_host: string;
  listen_port: number;
  panel_path: string;
  ip_allowlist: string;
  https_enabled: boolean;
  tls_mode: string;
  tls_domain: string;
  acme_email: string;
  acme_challenge: string;
  tls_cert_path: string;
  tls_key_path: string;
  secure_cookies: boolean;
}

export interface IssueTlsCertResponse {
  mode: string;
  domain: string;
  cert_path: string;
  key_path: string;
  expires_at: string;
  message: string;
}

export interface PanelRestartResponse {
  scheduled: boolean;
  target_url: string;
  message: string;
}

export interface BackupScheduleView {
  enabled: boolean;
  interval_hours: number;
  retention_count: number;
  local_dir: string;
  s3_endpoint: string;
  s3_bucket: string;
  has_s3_credentials: boolean;
  telegram_chat_id?: string;
  telegram_proxy_url?: string;
  has_telegram_token?: boolean;
  last_run_at: string | null;
  last_status: string;
  updated_at: string;
}

export interface UpdateBackupScheduleRequest {
  enabled: boolean;
  interval_hours: number;
  retention_count: number;
  local_dir: string;
  s3_endpoint: string;
  s3_bucket: string;
  s3_access_key?: string | null;
  s3_secret_key?: string | null;
  telegram_bot_token?: string | null;
  telegram_chat_id?: string;
  telegram_proxy_url?: string;
}

export interface RestoreBackupResponse {
  restored_inbounds: number;
  restored_outbounds: number;
  restored_rules: number;
  restored_users: number;
  restored_nodes: number;
  restored_presets: number;
}

export const systemApi = {
  legacySubscriptions: () => apiFetch<{
    enabled: boolean;
    remaining: number;
    downloads: number;
    users_30d: number;
    last_used_at: number | null;
  }>("/system/legacy-subscriptions"),
  getPanelSettings: () => apiFetch<PanelSettingsView>("/system/settings"),
  updatePanelSettings: (req: UpdatePanelSettingsRequest) =>
    apiFetch<PanelSettingsView>("/system/settings", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  issueTlsCert: (req: {
    mode: string;
    domain: string;
    acme_email?: string | null;
    acme_challenge?: string | null;
  }) =>
    apiFetch<IssueTlsCertResponse>("/system/tls/issue", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  restartPanel: () => apiFetch<PanelRestartResponse>("/system/restart", { method: "POST" }),
  listApiKeys: () => apiFetch<ApiKeyView[]>("/system/api-keys"),
  createApiKey: (
    name: string,
    scope: string,
    options?: { request_limit?: number | null; inherit_permissions?: boolean },
  ) =>
    apiFetch<CreateApiKeyResponse>("/system/api-keys", {
      method: "POST",
      body: JSON.stringify({
        name,
        scope,
        request_limit: options?.request_limit ?? null,
        inherit_permissions: options?.inherit_permissions ?? false,
      }),
    }),
  updateApiKey: (
    id: string,
    req: {
      name?: string;
      scope?: string;
      request_limit?: number | null;
      clear_request_limit?: boolean;
      inherit_permissions?: boolean;
      is_enabled?: boolean;
      reset_count?: boolean;
    },
  ) =>
    apiFetch<ApiKeyView>(`/system/api-keys/${id}`, {
      method: "PATCH",
      body: JSON.stringify(req),
    }),
  rotateApiKey: (id: string) =>
    apiFetch<CreateApiKeyResponse>(`/system/api-keys/${id}/rotate`, {
      method: "POST",
    }),
  deleteApiKey: (id: string) => apiFetch<void>(`/system/api-keys/${id}`, { method: "DELETE" }),
  listBackups: () => apiFetch<BackupSnapshotRecord[]>("/system/backups"),
  createBackup: () => apiFetch<CreateBackupResponse>("/system/backups", { method: "POST" }),
  getBackupSchedule: () => apiFetch<BackupScheduleView>("/system/backups/schedule"),
  updateBackupSchedule: (req: UpdateBackupScheduleRequest) =>
    apiFetch<BackupScheduleView>("/system/backups/schedule", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  restoreBackup: (encrypted_payload: string) =>
    apiFetch<RestoreBackupResponse>("/system/backups/restore", {
      method: "POST",
      body: JSON.stringify({ encrypted_payload }),
    }),
  migratePanel: (source_panel: string, payload_json: string) =>
    apiFetch<PanelMigrateResponse>("/system/migrate", {
      method: "POST",
      body: JSON.stringify({ source_panel, payload_json }),
    }),
  version: () => apiFetch<SystemVersionResponse>("/system/version"),
};

export interface UserCountPoint {
  bucket_ts: string;
  count: number;
}

export interface UserCountSeriesResponse {
  metric: string;
  period: string;
  start: string;
  end: string;
  count_during_period: number;
  series: Record<string, UserCountPoint[]>;
}

export interface AdminUsageResponse {
  admin_id: string;
  username: string;
  used_traffic_bytes: number;
  lifetime_used_traffic_bytes: number;
  period: string;
  start: string;
  end: string;
  points: TrafficRollupPoint[];
}

export interface UserOnlineIpEntry {
  node_id: string;
  node_name: string;
  ips: string[];
}

export interface UserOnlineIpsResponse {
  user_id: string;
  username: string;
  total_ips: number;
  nodes: UserOnlineIpEntry[];
}

export interface NodeRealtimeStats {
  node_id: string;
  node_name: string;
  status: string;
  is_local: boolean;
  cpu_cores: number;
  cpu_percent: number;
  mem_used_bytes: number;
  mem_total_bytes: number;
  rx_bps: number;
  tx_bps: number;
  active_connections: number;
  online_users: number;
  uptime_secs: number;
  updated_at: string | null;
}

export interface NodeResourcePoint {
  bucket_ts: string;
  cpu_percent: number;
  mem_usage_percent: number;
  mem_used_bytes: number;
  mem_total_bytes: number;
  rx_bps: number;
  tx_bps: number;
  active_connections: number;
}

export interface NodeResourceStatsResponse {
  node_id: string;
  period: string;
  start: string;
  end: string;
  points: NodeResourcePoint[];
}

export interface NodeUsageSeriesResponse {
  period: string;
  start: string;
  end: string;
  series: Record<string, TrafficRollupPoint[]>;
}

export interface SystemUsersStatsResponse {
  total_users: number;
  online_users: number;
  active_users: number;
  on_hold_users: number;
  disabled_users: number;
  expired_users: number;
  limited_users: number;
  total_up_bytes: number;
  total_down_bytes: number;
  active_connections: number;
}

export interface WorkerHealthEntry {
  name: string;
  status: string;
  last_tick_at: string | null;
  last_duration_ms: number | null;
  last_error: string | null;
}

export interface WorkersHealthResponse {
  workers: WorkerHealthEntry[];
}

export interface CleanupSettings {
  expired_users_retention_days: number | null;
  include_limited_users: boolean;
  usage_history_retention_days: number | null;
  node_stats_retention_days: number | null;
  usage_rollup_hourly_after_days: number | null;
  usage_rollup_half_day_after_days: number | null;
  usage_rollup_daily_after_days: number | null;
  reset_usage_clean_chart_data: boolean;
  record_node_stats: boolean;
}

export interface CleanupRunReport {
  deleted_users: number;
  deleted_user_history_rows: number;
  deleted_rollup_rows: number;
  deleted_node_stats_rows: number;
  deleted_user_count_rows: number;
  rolled_up_rows: number;
}

export const analyticsApi = {
  userCountSeries: (params: {
    metric: "online" | "expired" | "limited";
    period: "minute" | "hour" | "day" | "month";
    start?: number;
    end?: number;
    node_id?: string;
    group_by_node?: boolean;
  }) => {
    const qs = new URLSearchParams();
    qs.set("metric", params.metric);
    qs.set("period", params.period);
    if (params.start !== undefined) qs.set("start", String(params.start));
    if (params.end !== undefined) qs.set("end", String(params.end));
    if (params.node_id) qs.set("node_id", params.node_id);
    if (params.group_by_node) qs.set("group_by_node", "true");
    return apiFetch<UserCountSeriesResponse>(`/stats/users/counts?${qs.toString()}`);
  },
  adminUsage: (
    adminId: string,
    params: { period: "hour" | "day" | "month"; start?: number; end?: number },
  ) => {
    const qs = new URLSearchParams({ period: params.period });
    if (params.start !== undefined) qs.set("start", String(params.start));
    if (params.end !== undefined) qs.set("end", String(params.end));
    return apiFetch<AdminUsageResponse>(`/admins/${adminId}/usage?${qs.toString()}`);
  },
  resetAdminUsage: (adminId: string) =>
    apiFetch<AdminView>(`/admins/${adminId}/reset-usage`, { method: "POST" }),
  userOnlineIps: (userId: string, nodeId?: string) => {
    const suffix = nodeId ? `?node_id=${encodeURIComponent(nodeId)}` : "";
    return apiFetch<UserOnlineIpsResponse>(`/users/${userId}/online-ips${suffix}`);
  },
  nodesRealtimeStats: () => apiFetch<NodeRealtimeStats[]>("/nodes/realtime-stats"),
  nodeResourceStats: (
    nodeId: string,
    params: { period: "minute" | "hour" | "day"; start?: number; end?: number },
  ) => {
    const qs = new URLSearchParams({ period: params.period });
    if (params.start !== undefined) qs.set("start", String(params.start));
    if (params.end !== undefined) qs.set("end", String(params.end));
    return apiFetch<NodeResourceStatsResponse>(`/nodes/${nodeId}/stats?${qs.toString()}`);
  },
  nodesUsageSeries: (params: {
    node_id?: string;
    period: "hour" | "day" | "month";
    start?: number;
    end?: number;
  }) => {
    const qs = new URLSearchParams({ period: params.period });
    if (params.node_id) qs.set("node_id", params.node_id);
    if (params.start !== undefined) qs.set("start", String(params.start));
    if (params.end !== undefined) qs.set("end", String(params.end));
    return apiFetch<NodeUsageSeriesResponse>(`/nodes/usage?${qs.toString()}`);
  },
  systemUsersStats: () => apiFetch<SystemUsersStatsResponse>("/system/users-stats"),
  workersHealth: () => apiFetch<WorkersHealthResponse>("/system/workers-health"),
  getCleanupSettings: () => apiFetch<CleanupSettings>("/system/cleanup-settings"),
  updateCleanupSettings: (req: CleanupSettings) =>
    apiFetch<CleanupSettings>("/system/cleanup-settings", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  runCleanupNow: () =>
    apiFetch<CleanupRunReport>("/system/cleanup/run", { method: "POST" }),
  publicSubUsage: async (token: string, range: "24h" | "7d" | "30d") => {
    const resp = await fetch(
      `/api/v1/public/sub/${encodeURIComponent(token)}/usage?range=${encodeURIComponent(range)}`,
      { credentials: "omit" },
    );
    if (!resp.ok) {
      throw new Error(await responseError(resp));
    }
    return (await resp.json()) as TrafficRollupPoint[];
  },
};

export interface WebhookEndpointConfig {
  url: string;
  secret: string;
}

export interface WebhookSettings {
  enable: boolean;
  webhooks: WebhookEndpointConfig[];
  days_left: number[];
  usage_percent: number[];
  timeout_secs: number;
  max_retries: number;
  proxy_url: string;
}

export interface EntityNotificationChannel {
  telegram_chat_id: string;
  telegram_topic_id: number | null;
  discord_webhook_url: string;
}

export interface NotificationEntityRoutes {
  user: EntityNotificationChannel;
  admin: EntityNotificationChannel;
  node: EntityNotificationChannel;
  core: EntityNotificationChannel;
  group: EntityNotificationChannel;
  host: EntityNotificationChannel;
  api_key: EntityNotificationChannel;
}

export interface NotificationEventToggles {
  user_created: boolean;
  user_updated: boolean;
  user_deleted: boolean;
  user_status_change: boolean;
  user_reset_usage: boolean;
  user_next_plan: boolean;
  user_sub_revoked: boolean;
  reached_usage_percent: boolean;
  reached_days_left: boolean;
  admin_login: boolean;
  admin_usage_warning: boolean;
  admin_usage_warning_percentages: number[];
  node_offline: boolean;
  node_recovered: boolean;
  node_quota: boolean;
  entity_crud: boolean;
}

export interface AdvancedNotificationSettings {
  notify_telegram: boolean;
  notify_discord: boolean;
  telegram_bot_token: string;
  telegram_chat_id: string;
  telegram_topic_id: number | null;
  discord_webhook_url: string;
  proxy_url: string;
  max_retries: number;
  routes: NotificationEntityRoutes;
  events: NotificationEventToggles;
}

export interface WebhookOutboxItem {
  id: number;
  event: string;
  target_url: string;
  status: string;
  attempts: number;
  max_attempts: number;
  last_error: string | null;
  created_at: string;
  updated_at: string;
}

export const webhooksApi = {
  getSettings: () => apiFetch<WebhookSettings>("/webhooks/settings"),
  updateSettings: (req: WebhookSettings) =>
    apiFetch<WebhookSettings>("/webhooks/settings", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  test: () => apiFetch<void>("/webhooks/test", { method: "POST" }),
  listOutbox: (limit = 50) =>
    apiFetch<WebhookOutboxItem[]>(`/webhooks/outbox?limit=${limit}`),
  retryOutbox: (id: number) =>
    apiFetch<void>(`/webhooks/outbox/${id}/retry`, { method: "POST" }),
  getAdvancedNotifications: () =>
    apiFetch<AdvancedNotificationSettings>("/notifications/advanced"),
  updateAdvancedNotifications: (req: AdvancedNotificationSettings) =>
    apiFetch<AdvancedNotificationSettings>("/notifications/advanced", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
};

export interface SubRuleConfig {
  pattern: string;
  target: string;
  response_headers: Record<string, string>;
}

export interface SubFormatEnable {
  raw: boolean;
  base64: boolean;
  xray: boolean;
  wireguard: boolean;
  singbox: boolean;
  clash: boolean;
  clash_meta: boolean;
  outline: boolean;
  zurvan: boolean;
}

export interface SubDownloadLink {
  name: string;
  url: string;
  language: string;
}

export interface SubApplicationConfig {
  name: string;
  icon_url: string;
  import_url: string;
  description: Record<string, string>;
  recommended: boolean;
  show_when_hwid_enabled: boolean;
  platform: string;
  download_links: SubDownloadLink[];
}

export interface CustomVariableEntry {
  key: string;
  value: string;
}

export interface HwidPolicySettings {
  enabled: boolean;
  forced: boolean;
  require_hwid_for_manual_sub: boolean;
  fallback_limit: number | null;
  min_limit: number | null;
  max_limit: number | null;
}

export interface AdvancedSubSettings {
  url_prefix: string;
  announce_url: string;
  header_placement: string;
  response_headers: Record<string, string>;
  rules: SubRuleConfig[];
  manual_sub_request: SubFormatEnable;
  applications: SubApplicationConfig[];
  allow_browser_config: boolean;
  disable_sub_template: boolean;
  clients_limit: number;
  custom_variables: CustomVariableEntry[];
  hwid: HwidPolicySettings;
  auto_append_load: boolean;
  sort_by_load: boolean;
  node_load_capacity: number;
}

export interface AdminSubBranding {
  admin_id: string;
  sub_domain: string;
  sub_template: string;
  profile_title: string;
  support_url: string;
  custom_variables: CustomVariableEntry[];
}

export interface FullClientTemplate {
  id: string;
  name: string;
  template_type: string;
  content: string;
  is_default: boolean;
  updated_at: string;
}

export interface UpsertFullClientTemplateRequest {
  id?: string | null;
  name: string;
  template_type: string;
  content: string;
  is_default: boolean;
}

export const subParityApi = {
  getAdvancedSettings: () =>
    apiFetch<AdvancedSubSettings>("/subscriptions/advanced-settings"),
  saveAdvancedSettings: (req: AdvancedSubSettings) =>
    apiFetch<AdvancedSubSettings>("/subscriptions/advanced-settings", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  getAdminBranding: (adminId: string) =>
    apiFetch<AdminSubBranding>(`/admins/${adminId}/sub-branding`),
  saveAdminBranding: (adminId: string, req: AdminSubBranding) =>
    apiFetch<AdminSubBranding>(`/admins/${adminId}/sub-branding`, {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  listFullTemplates: () =>
    apiFetch<FullClientTemplate[]>("/full-client-templates"),
  upsertFullTemplate: (req: UpsertFullClientTemplateRequest) =>
    apiFetch<FullClientTemplate>("/full-client-templates", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  deleteFullTemplate: (id: string) =>
    apiFetch<void>(`/full-client-templates/${id}`, { method: "DELETE" }),
  resetUserDevices: (userId: string) =>
    apiFetch<{ removed: number }>(`/subscriptions/${userId}/devices/reset`, {
      method: "POST",
    }),
  publicSubApps: async (token: string): Promise<SubApplicationConfig[]> => {
    const resp = await fetch(
      `/api/v1/public/sub/${encodeURIComponent(token)}/apps`,
      { credentials: "omit" },
    );
    if (!resp.ok) {
      return [];
    }
    return (await resp.json()) as SubApplicationConfig[];
  },
};

export const rbacBulkApi = {
  bulkUsersFromTemplate: (req: {
    preset_id: string;
    prefix: string;
    count: number;
    start_index?: number;
    owner_admin_id?: string | null;
  }) =>
    apiFetch<UserRecord[]>("/users/bulk-from-template", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  bulkApplyTemplate: (req: {
    user_ids: string[];
    preset_id: string;
    reset_usage: boolean;
  }) =>
    apiFetch<{ updated: number }>("/users/bulk-apply-template", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  listExpiredUsers: () => apiFetch<UserRecord[]>("/users/expired"),
  deleteExpiredUsers: () =>
    apiFetch<{ deleted: number }>("/users/expired", { method: "DELETE" }),
  disableAdminUsers: (adminId: string) =>
    apiFetch<{ affected: number }>(`/admins/${adminId}/users/disable`, {
      method: "POST",
    }),
  activateAdminUsers: (adminId: string) =>
    apiFetch<{ affected: number }>(`/admins/${adminId}/users/activate`, {
      method: "POST",
    }),
  deleteAdminUsers: (adminId: string) =>
    apiFetch<{ deleted: number }>(`/admins/${adminId}/users`, {
      method: "DELETE",
    }),
  updateAdminTelegram: (adminId: string, telegramId: number | null) =>
    apiFetch<void>(`/admins/${adminId}/telegram`, {
      method: "PUT",
      body: JSON.stringify({ telegram_id: telegramId }),
    }),
  bulkAdminAction: (ids: string[], action: "enable" | "disable" | "reset_usage" | "delete") =>
    apiFetch<{ affected: number }>("/admins/bulk", {
      method: "POST",
      body: JSON.stringify({ ids, action }),
    }),
  bulkGroupAction: (ids: string[], action: "delete") =>
    apiFetch<{ affected: number }>("/inbound-groups/bulk", {
      method: "POST",
      body: JSON.stringify({ ids, action }),
    }),
  listAdminPasskeys: (adminId: string) =>
    apiFetch<PasskeyCredentialView[]>(`/auth/passkeys/admins/${adminId}`),
  deleteAdminPasskey: (adminId: string, passkeyId: string) =>
    apiFetch<void>(`/auth/passkeys/admins/${adminId}/${passkeyId}`, {
      method: "DELETE",
    }),
};

export interface NodeCommandItem {
  id: string;
  node_id: string;
  action: string;
  payload_json: string;
  status: string;
  output: string;
  created_at: string;
  updated_at: string;
}

export interface NodeHealthSettings {
  check_interval_secs: number;
  max_retries: number;
  timeout_secs: number;
  auto_reconnect: boolean;
}

export const opsParityApi = {
  queueNodeCommand: (nodeId: string, action: string, payload_json = "{}") =>
    apiFetch<NodeCommandItem>(`/nodes/${nodeId}/commands`, {
      method: "POST",
      body: JSON.stringify({ action, payload_json }),
    }),
  listNodeCommands: (nodeId: string) =>
    apiFetch<NodeCommandItem[]>(`/nodes/${nodeId}/commands`),
  reorderNodes: (ids: string[]) =>
    apiFetch<{ updated: number }>("/nodes/order", {
      method: "PUT",
      body: JSON.stringify({ ids }),
    }),
  reorderCores: (ids: string[]) =>
    apiFetch<{ updated: number }>("/cores/order", {
      method: "PUT",
      body: JSON.stringify({ ids }),
    }),
  getNodeHealthSettings: () =>
    apiFetch<NodeHealthSettings>("/system/node-health-settings"),
  saveNodeHealthSettings: (req: NodeHealthSettings) =>
    apiFetch<NodeHealthSettings>("/system/node-health-settings", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
  getTelegramMiniApp: () =>
    apiFetch<TelegramMiniAppSettings>("/system/telegram-miniapp"),
  updateTelegramMiniApp: (req: UpdateTelegramMiniAppSettingsRequest) =>
    apiFetch<TelegramMiniAppSettings>("/system/telegram-miniapp", {
      method: "PUT",
      body: JSON.stringify(req),
    }),
};

export interface TelegramMiniAppSettings {
  enabled: boolean;
  bot_username: string;
  has_bot_token: boolean;
  max_auth_age_secs: number;
}

export interface UpdateTelegramMiniAppSettingsRequest {
  enabled: boolean;
  bot_username: string;
  bot_token: string | null;
  max_auth_age_secs: number;
}

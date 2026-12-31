# Subscription Engine (`v0.5.1`)

Didvan includes a unified subscription compiler (`/sub/:token` or custom `DIDVAN_SUB_PATH_PREFIX`), bilingual FA/EN RTL public portal (`/portal/:token`), live node-load telemetry remarks, two-pass nested custom variables, User-Agent routing rules, HWID device policy, and Happ / Hiddify / v2RayTun / Clash client management headers.

![Subscription Engine, Happ Header Presets & Nested Variables](images/screenshot-sub-engine.png)

---

## 1. Unified Two-Pass Variable Engine

Variables are interpolated uniformly across:
- Inbound & Host remarks (including status-notice hosts and remote edge inbounds)
- WebSocket / XHTTP `path`, `host`, `service_name`, TLS `server_name`, and `share_host_override`
- `profile_title`, `announce`, `support_url`, `profile_web_page_url`, and `announce_url`
- Every custom value in `response_headers` (global and per-UA-rule)
- Public Portal API (`GET /api/v1/public/sub/{token}`), Share URIs API, and Host Preview (`GET /api/v1/hosts/preview/{user_id}`)

### Expansion Order (Nested Custom Variables)
1. **Pass 1 — Custom Variables (up to 2 nested passes):** Per-admin custom variables override global custom variables on duplicate keys. Because custom variables expand first, a custom variable can embed built-in tokens (e.g. `PLAN_BANNER = "VIP-{ADMIN_USERNAME}-{JALALI_EXPIRE_DATE}"`) and be reused anywhere via `{PLAN_BANNER}`.
2. **Pass 2 — Built-In Tokens:** All built-in tokens expand cleanly. If a remark contains `{LOAD...}` or `{NODE_...}` on a node without live telemetry, empty placeholders collapse cleanly without trailing spaces.

### Built-In Variables Reference

#### Node Load & Live Telemetry
| Token | Example | Description |
| :--- | :--- | :--- |
| `{LOAD}` | `🟢 23%` | Load emoji + load percentage (`max(conn_pct, cpu_pct, ram_pct)` bounded `0..=100`) |
| `{LOAD_EMOJI}` | `🟢` / `🟡` / `🟠` / `🔴` | `<40%` green, `<70%` yellow, `<90%` orange, `>=90%` red |
| `{LOAD_PERCENT}` | `23%` | Node load percentage |
| `{LOAD_LEVEL}` | `free` / `normal` / `busy` / `full` | Text load tier |
| `{NODE_FLAG}` | `🇩🇪` | Regional indicator emoji derived from node ISO2 `country_code` |
| `{NODE_NAME}` | `de-edge-01` | Fleet node name |
| `{NODE_COUNTRY}` | `DE` | Uppercase ISO2 country code |
| `{NODE_CPU}` | `18%` | Live CPU usage percentage |
| `{NODE_RAM}` | `42%` | Live RAM usage percentage |
| `{NODE_CONNS}` | `250` | Active proxy connections |
| `{NODE_ONLINE}` | `90` | Live online users on node |
| `{NODE_BW}` | `125.0 Mbps` | Live combined RX + TX throughput |
| `{NODE_UPTIME}` | `1d 2h` | Live node uptime |

#### User, Quota & Device Tokens
`{USERNAME}`, `{EMAIL}`, `{NOTE}`, `{STATUS}`, `{STATUS_TEXT}`, `{STATUS_EMOJI}`, `{SUB_TOKEN}`, `{SUB_URL}`, `{RESET_STRATEGY}`, `{IP_LIMIT}`, `{DEVICE_LIMIT}`, `{REGISTERED_DEVICES}`, `{ONLINE_IPS}`, `{DATA_USAGE}` / `{USED_TRAFFIC}`, `{DATA_LIMIT}`, `{DATA_LEFT}`, `{USAGE_PERCENTAGE}`, `{LEFT_PERCENTAGE}`, `{USAGE_BAR}` (`██░░░░░░░░`).

#### Date & Jalali Tokens
`{EXPIRE_DATE}`, `{EXPIRE_TIME}`, `{JALALI_EXPIRE_DATE}`, `{JALALI_EXPIRE_TIME}`, `{DAYS_LEFT}`, `{HOURS_LEFT}`, `{TIME_LEFT}`, `{CREATED_DATE}`, `{NOW_DATE}`, `{NOW_JALALI}`.

#### Config & Branding Tokens
`{SERVER_IP}`, `{HOST}`, `{PORT}`, `{INBOUND_TAG}`, `{PROTOCOL}`, `{TRANSPORT}`, `{SECURITY}`, `{SNI}`, `{ADMIN_USERNAME}`, `{PROFILE_TITLE}`, `{SUPPORT_URL}`.

---

## 2. Live Node Load Options (`AdvancedSubSettings`)

Configure under **Subscriptions → Configure Engine** (or `PUT /api/v1/subscriptions/advanced-settings`):
- **`auto_append_load`**: Automatically appends ` {LOAD}` to every inbound/host remark that does not already contain `{LOAD` whenever live telemetry is available.
- **`sort_by_load`**: Sorts configs from lowest node load percentage to highest before rendering (disabled automatically if `shuffle_configs` is enabled).
- **`node_load_capacity`**: Connection capacity denominator used to calculate connection load % (`10..=1000000`). Set to `0` to inherit `DIDVAN_CONFIG_LOAD_CAPACITY` (default `1000`).

---

## 3. Client Management Headers (Happ / Hiddify / v2RayTun / Clash)

All custom headers in `response_headers` (global or matched UA rule) are emitted as HTTP response headers **and**, when `header_placement` is set to `body_start` or `body_end`, injected as `#key: value` lines into `raw`, **`base64` (injected prior to Base64 encoding)**, `clash`, `clash_meta`, and `zurvan` payloads.

Common client headers (available as 1-click presets in the UI):

| Header | Example Value | Purpose |
| :--- | :--- | :--- |
| `hide-settings` | `1` | Happ: hide raw server settings from end users |
| `subscription-always-hwid-enable` | `1` | Happ: always send HWID on subscription refresh |
| `notification-subs-expire` | `1` | Happ: show expiry notification alerts |
| `subscription-auto-update-open-enable` | `1` | Happ: refresh subscription automatically on app open |
| `ping-type` | `tcp` | Happ: probe latency method (`tcp` / `proxy` / `icmp`) |
| `routing-enable` | `1` | Happ / v2RayTun: enable managed routing |
| `fallback-url` | `https://backup.example.com/sub/{SUB_TOKEN}` | Happ: automatic fallback subscription URL |
| `new-domain` | `sub2.example.com` | Happ: seamless subscription domain migration |
| `dns` | `1.1.1.1` | Hiddify: custom DNS resolver |
| `content-disposition` | `attachment; filename="{USERNAME}.txt"` | Custom downloaded filename |

Standard metadata headers emitted automatically: `subscription-userinfo`, `profile-update-interval`, `profile-title` (`base64:...`), `support-url`, `profile-web-page-url`, `announce` (`base64:...`), and `announce-url`.

---

## 4. Subscription Formats, UA Rules & HWID

| Format | Trigger (`?format=` or UA / Rule) | Output |
| :--- | :--- | :--- |
| `base64` *(default)* | Default / v2rayNG / Happ / Shadowrocket | Standard Base64 URI list (with optional pre-encoded `#header:` lines) |
| `raw` | `raw` | Newline-separated Share URIs |
| `clash` / `clash_meta` | `clash`, `mihomo` | Full YAML with proxies, proxy groups & rules |
| `singbox` | `sing-box`, `sfa`, `sfi` | sing-box 1.12+ JSON outbounds & route |
| `xray` | `xray` | Xray VLESS JSON including Split-IP `downloadSettings`, XMUX, Mux & Fragment |
| `zurvan` | `zurvan` | Native Zurvan/thehole client TOML |
| `outline` | `outline` | Outline Shadowsocks JSON profile |
| `wireguard` | `wireguard` | Ready-to-import WireGuard `[Interface]` / `[Peer]` `.conf` |

- **Ordered User-Agent Rules:** Match wildcard patterns (`Happ/*`, `BadBot*`, `clash*|mihomo*`) to route to a format, inject rule-specific `response_headers`, or block with HTTP `403`.
- **Manual Request Toggles:** Independently enable/disable `?format=...` access per format.
- **HWID Device Policy:** Global enforcement, forced `X-HWID` header requirement, fallback/min/max device limits, and HWID-aware Public Portal app catalog.
- **Full Client Templates & Per-Admin Branding:** Store custom JSON/YAML/TOML client templates (`GET/PUT/DELETE /api/v1/full-client-templates`) and per-reseller branding/domain/variable overrides (`GET/PUT /api/v1/admins/{id}/sub-branding`).

---

## 5. Share Address Resolution & Split-IP

| Strategy | Resolved Host |
| :--- | :--- |
| `panel_host` *(default)* | `X-Forwarded-Host` → HTTP/2 `:authority` / `Host` → `DIDVAN_SUB_DOMAIN` → `DIDVAN_TLS_HOST` → server IPv4 |
| `custom` | Uses `share_host_override` (supports `{VARIABLES}`) |
| `node_address` | Parent node's configured IP/hostname |
| `inbound_listen` | Inbound bind IP if non-wildcard |

For Split-IP XHTTP routes (`downloadSettings`), see [docs/split-ip.md](split-ip.md).

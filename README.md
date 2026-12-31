# Didvan (Gozar)

<p align="center">
  <a href="https://theholecore.github.io/docs/panel/installation"><img src="docs/images/didvan-banner.png" alt="Didvan" width="640"></a>
</p>

<p align="center">
  <a href="https://theholecore.github.io/docs/panel/installation">Documentation</a> ·
  <a href="https://theholecore.github.io/fa/docs/panel/installation">مستندات فارسی</a> ·
  <a href="https://theholecore.github.io/docs/introduction/quick-start">Quick Start</a> ·
  <a href="https://github.com/theholecore/thehole-tunnel">TheHole Tunnel</a>
</p>

<p align="center">
  Self-hosted, single-binary proxy management control plane engineered from scratch in <strong>Rust</strong> and <strong>TypeScript 7</strong> natively for <a href="https://github.com/theholecore/thehole"><strong>thehole / Zurvan Core</strong></a> — with wait-free hot reloads, multi-node edge fleet orchestration, live node-load subscriptions, HMAC webhooks, scoped &amp; metered API keys, automated ACME TLS, and encrypted backups.
</p>

<p align="center">
  <a href="https://github.com/theholecore/gozar/releases/tag/v0.5.1"><img src="https://img.shields.io/badge/version-v0.5.1-007BB5?style=for-the-badge&logo=rust" alt="Version v0.5.1"></a>
  <a href="https://github.com/theholecore/thehole"><img src="https://img.shields.io/badge/core-Zurvan%20Core-F08700?style=for-the-badge" alt="Powered by Zurvan Core"></a>
  <a href="#project-layout"><img src="https://img.shields.io/badge/stack-Rust%20%7C%20TypeScript%207-1D1D1D?style=for-the-badge" alt="Rust and TypeScript 7"></a>
  <a href="https://github.com/theholecore/gozar"><img src="https://img.shields.io/github/stars/theholecore/gozar?style=for-the-badge&color=007BB5" alt="GitHub Stars"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-6E6E6E?style=for-the-badge" alt="AGPL-3.0 License"></a>
</p>

> [!NOTE]
> **v0.5.1** — Compiles the entire Axum/SQLite control plane and React 19/TypeScript 7 web interface into a single memory-safe Rust binary with zero Node.js runtime on the server. See the [Persian guide](README-fa.md), [GitHub Pages documentation](https://theholecore.github.io/), [HTTP API](docs/api-reference.md), and [operational roadmap](docs/roadmap/README.md).

## Screenshots

[![Didvan clients, routing, Persian portal and sign-in](docs/images/showcase.png)](https://theholecore.github.io/)

[Subscription Engine & Live Load](docs/images/screenshot-sub-engine.png) · [Clients](docs/images/screenshot-users.png) · [Routing](docs/images/screenshot-routing.png) · [Persian Portal](docs/images/screenshot-portal-fa.png) · [Sign-in](docs/images/screenshot-login.png) · [Tunnel Setup](docs/images/screenshot-tunnels.png)

## What Didvan does

Didvan supervises **Zurvan / thehole Core** directly on the host and across remote edge servers, translating structured inbounds, clients, outbounds, split-DNS, and `.zrs` routing rules into canonical `zurvan.toml` configurations validated by `zurvan check` before applying wait-free `arc-swap` hot reloads with zero dropped sessions.

```text
Web UI (React 19 + TS 7 embedded via rust-embed) / REST & API Key Clients / Prometheus
                                        │
                                        ▼
     didvan-server (Axum · IP Allowlist · Argon2id + Passkey + TOTP · CSRF · Rate Limiter)
                                        │
                  ┌─────────────────────┼─────────────────────┐
                  ▼                     ▼                     ▼
     SQLite WAL + AES-256-GCM    didvan-zurvan Bridge     Fleet & Ops Engine
     (Inbounds · Clients ·       (Auto-Start Supervisor · (Authenticated Edge
      RolePolicy · Webhooks ·     zurvan check/keygen ·    didvan-agent · Remote Cmds ·
      Analytics · Backups)        arc-swap Hot Reload)     nftables · ACME TLS)
                                        │
                                        ▼
                    Zurvan / thehole Core (https://github.com/theholecore/thehole)
```

## Highlights (`v0.5.1`)

- **Single-Binary, Zero-Node Deployment**: The Vite + React 19 + TypeScript 7 frontend is compiled into `didvan-server` via `rust-embed`. Deploy one binary with SQLite WAL — no Node.js, Redis, or external database required.
- **Unified Subscription Engine, Live Node Load & Happ Headers**:
  - **Two-pass nested variable interpolation** (admin custom variables override global variables before built-in tokens expand) applied everywhere: inbound/host remarks, WebSocket/XHTTP paths, `profile_title`, `announce`, `support_url`, `profile_web_page_url`, `announce_url`, custom `response_headers`, Public Portal API, and Host Preview.
  - **Live node load & telemetry tokens**: `{LOAD}` (`🟢 20%` / `🟡 55%` / `🟠 85%` / `🔴 95%`), `{LOAD_EMOJI}`, `{LOAD_PERCENT}`, `{LOAD_LEVEL}`, `{NODE_FLAG}`, `{NODE_NAME}`, `{NODE_COUNTRY}`, `{NODE_CPU}`, `{NODE_RAM}`, `{NODE_CONNS}`, `{NODE_ONLINE}`, `{NODE_BW}`, `{NODE_UPTIME}`, `{USAGE_BAR}`, and Jalali dates (`{JALALI_EXPIRE_DATE}`, `{NOW_JALALI}`).
  - **Smart load ordering & auto-append**: Toggle `auto_append_load`, `sort_by_load` (lowest load first), and `node_load_capacity` (`DIDVAN_CONFIG_LOAD_CAPACITY`).
  - **Client management headers & inline placement**: One-click presets for **Happ**, **Hiddify**, **v2RayTun**, and **Clash** (`hide-settings`, `subscription-always-hwid-enable`, `notification-subs-expire`, `subscription-auto-update-open-enable`, `ping-type`, `routing-enable`, `fallback-url`, `new-domain`, `dns`, `content-disposition`), emitted as HTTP headers and optionally injected as `#header: value` lines into Raw, Base64 (pre-encoding), Clash, Clash Meta, and Zurvan payloads.
  - **User-Agent rules, HWID policy & formats**: Ordered UA routing/blocking rules, per-format manual request toggles, **Outline** JSON & **WireGuard** `.conf` exports, HWID-aware public portal app catalog, and full client templates.
- **Analytics, Online IPs & Persistent Webhooks**:
  - Fleet-wide user statistics, node resource time-series, live per-user online IPs across nodes, per-admin lifetime usage & reset, and configurable data retention/rollup policies.
  - Structured **HMAC-SHA256 webhooks** with persistent outbox & retries, outbound HTTP/SOCKS5 proxy support, Telegram forum topic routing, and automated traffic/expiry threshold reminders.
- **Granular RBAC, Metered API Keys & Telegram Ecosystem**:
  - Custom `RolePolicy` presets, metered/rotatable `dv_live_*` API keys (scopes, expiry, request caps, inherited or custom permissions), bulk template operations, yearly/rolling resets, and automated expired-user cleanup.
  - **Telegram Mini App** HMAC authentication (bound to admin Telegram ID), standalone `companion/didvan-bot/` management bot, and official async Python SDK (`sdk/python/didvan_sdk/`).
- **Fleet Operations, CLIs & Sanctioned-Network Packaging**:
  - Interactive `didvan` & `didvan-node` CLIs, single-use temporary setup/reset keys, remote node command queue (`didvan-agent`), split Telegram backups (`DIDVAN_BACKUP_SPLIT_MB`), and mirror/proxy bundles under `packaging/iran-sanction/`.
  - **30+ runtime environment variables** covering logging, sessions, trusted proxies, CORS, `/metrics` bearer token, custom `/sub` path & domain, outbound proxy fallback, custom Telegram API mirror, and agent timeouts/failover (see [docs/configuration-env.md](docs/configuration-env.md)).

## Quick start

### One-line install (prebuilt release)

```bash
curl -fsSL https://raw.githubusercontent.com/theholecore/gozar/codex/didvan-fleet/install.sh | sudo bash
```

### `didvan` & `didvan-node` CLIs

| Command | Action |
| --- | --- |
| `didvan` | Open interactive control menu with live status |
| `didvan status` | Show Didvan & Zurvan service state, URL, port, versions, memory, and load |
| `didvan start` / `stop` / `restart` | Control `didvan.service` via `systemd` |
| `didvan logs` | Stream live `journalctl` logs |
| `didvan reset-pass` | Generate and apply a new random SuperAdmin password locally |
| `didvan update` | Download and install the latest release binaries |
| `didvan-node` | Interactive edge node CLI (`status`, `logs`, `restart`, `update`, `doctor`) |

### Compile from source

```bash
git clone https://github.com/theholecore/gozar.git
cd gozar
pnpm --dir web install --frozen-lockfile
pnpm --dir web run build
cargo build --workspace --locked --release
```

### Docker Compose

```bash
cp .env.example .env
docker compose up -d --build
```

## Documentation

| Document | Description |
| :--- | :--- |
| [https://theholecore.github.io/](https://theholecore.github.io/) | Official bilingual (EN / FA) documentation website |
| [docs/subscription-engine.md](docs/subscription-engine.md) | Unified 2-pass variables, live node load `{LOAD}`, Happ/Hiddify headers, UA rules & formats |
| [docs/configuration-env.md](docs/configuration-env.md) | Full controller & edge agent environment variable reference (30+ vars) |
| [docs/api-reference.md](docs/api-reference.md) | REST, Provisioning, Analytics, Webhook, RBAC & Telegram Mini App endpoints |
| [docs/getting-started.md](docs/getting-started.md) | Release install, Docker/RustOps deployment, CLI & first login |
| [docs/split-ip.md](docs/split-ip.md) / [docs/split-ip-fa.md](docs/split-ip-fa.md) | Independent XHTTP Split-IP upload/download configuration |
| [docs/roadmap/README.md](docs/roadmap/README.md) | Engineering roadmap & [PasarGuard parity tracker](docs/roadmap/00-pasarguard-feature-gaps.md) |
| [RELEASE.md](RELEASE.md) & [RUSTOPS.md](RUSTOPS.md) | Managed ledger setup, upgrades, backups & recovery procedures |

## Verification

```bash
npm --prefix web run build && npm --prefix web run check:ui-taste
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Project layout

```text
crates/didvan-server/   Axum HTTP/WS control plane, unified sub engine, webhooks, analytics, RBAC, embedded SPA
crates/didvan-db/       SQLite WAL connection pool, sqlx migrations, AES-256-GCM SecretVault
crates/didvan-zurvan/   Zurvan / thehole Core process supervisor, CLI wrapper, REST bridge
crates/didvan-shared/   Shared domain DTOs with ts-rs TypeScript binding generation
crates/didvan-agent/    Authenticated edge node heartbeat, sync & remote command daemon
web/                    Vite 8 + React 19 + TypeScript 7 + Tailwind v4 + motion.dev SPA
sdk/python/             Official async Python SDK (didvan-sdk)
companion/didvan-bot/   Standalone Telegram management bot
packaging/              systemd units, didvan/didvan-node CLIs, iran-sanction bundle & installers
docs/                   Technical documentation, roadmap & screenshots
```

## Security & License

Do not disclose security vulnerabilities in public issues. Use [GitHub Security Advisories](https://github.com/theholecore/gozar/security/advisories/new) ([SECURITY.md](SECURITY.md)).

Licensed under the **GNU Affero General Public License v3.0 (AGPL-3.0)** ([LICENSE](LICENSE)).

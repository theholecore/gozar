# Configuration & Environment

Didvan (`didvan` / `didvan-server`) and its edge daemon (`didvan-agent` / `didvan-agent`) are configured through environment variables or matching CLI flags. For backward compatibility with existing deployments, `DIDVAN_*` environment variable names remain supported alongside `DIDVAN_*` runtime flags.

---

## Standalone backup service

See [setup and restore](roadmap/00-backup-recovery.md) and [example configuration](../packaging/backup.example.json). Configure the independent journal on the controller before taking the first archive.

| Variable | Consumers | Purpose |
| --- | --- | --- |
| `DIDVAN_MASTER_KEY` | Controller, backup and migration tools | Existing vault key, at least 32 bytes for the tools |
| `DIDVAN_RECOVERY_KEY_FILE` | Backup and encrypted migration restore | Private file with a separate recovery secret, mode 0600 |
| `DIDVAN_REVOCATION_LOG` | Controller and recovery tools | Absolute path on independent durable storage. Recovery disables all subscribers if the journal cannot be trusted. |

## `didvan` (`didvan-server`) Environment Variables

| Variable | Default | Description |
| :--- | :--- | :--- |
| `DIDVAN_LISTEN` | `0.0.0.0:8443` | TCP bind address and port for the panel server |
| `DIDVAN_DATABASE_URL` | `sqlite://didvan.db` | SQLite database URL (installer sets `sqlite:///var/lib/didvan/didvan.db`) |
| `DIDVAN_MASTER_KEY` | *(required in prod)* | Master secret for Argon2id + AES-256-GCM `SecretVault` encryption |
| `DIDVAN_LINKS_CONFIG` | *(unset)* | File path for [signed PasarGuard links](roadmap/00-legacy-subscriptions.md), exact HTTPS bases and optional loopback listener |
| `DIDVAN_PANEL_PATH` | `/` | Stealth URL prefix (e.g., `/dc06exnc33`) |
| `DIDVAN_TLS_CERT` | *(unset)* | Path to PEM fullchain certificate (e.g., `/etc/didvan/certs/panel.crt`) |
| `DIDVAN_TLS_KEY` | *(unset)* | Path to PEM private key (e.g., `/etc/didvan/certs/panel.key`) |
| `DIDVAN_TLS_HOST` | *(unset)* | Public server IPv4 or domain used for HTTPS URLs and Share URI fallback |
| `DIDVAN_SECURE_COOKIES` | `false` | Set `Secure` flag on session cookies (`true` when HTTPS is enabled) |
| `DIDVAN_IP_ALLOWLIST` | *(unset)* | Comma-separated list of IP addresses allowed to access the panel |
| `DIDVAN_ZURVAN_BIN` | `zurvan` | Path to the `Zurvan` (`zurvan`) Core binary (`/usr/local/bin/zurvan`) |
| `DIDVAN_ZURVAN_CONFIG` | `./zurvan.toml` | Path to managed core config (`/etc/zurvan/config.toml` or `/data/zurvan.toml`) |
| `DIDVAN_ZURVAN_API` | `http://127.0.0.1:9090` | Local `Zurvan` REST Control Plane URL |
| `DIDVAN_ZURVAN_TOKEN` | *(unset)* | Bearer secret for `Zurvan` REST API (32+ bytes required in managed mode) |
| `DIDVAN_EXTERNAL_CORE` | `0` | Set `1` when Zurvan runs as an external systemd/Docker process rather than supervised by Didvan |
| `DIDVAN_DISABLE_AUTO_START_CORE` | `false` | Skip automatic startup/watch of local Zurvan core on boot |
| `DIDVAN_LOG_LEVEL` | `info,didvan_server=debug` | Tracing filter override (used when `RUST_LOG` is unset) |
| `DIDVAN_LOG_FORMAT` | `pretty` | Log output format: `pretty` or `compact` |
| `DIDVAN_SESSION_TTL_HOURS` | `24` | Admin cookie session lifetime in hours (`1..720`) |
| `DIDVAN_TEMP_KEY_TTL_SECS` | `300` | Single-use temporary setup/reset key lifetime in seconds (`60..3600`) |
| `DIDVAN_LOGIN_RATE_LIMIT_MAX` | `10` | Max failed login attempts per IP inside the rate-limit window (`3..200`) |
| `DIDVAN_LOGIN_RATE_LIMIT_WINDOW_SECS` | `300` | Rate-limit sliding window in seconds (`10..86400`) |
| `DIDVAN_TRUSTED_PROXIES` | *(unset)* | Comma-separated reverse-proxy IPs trusted to forward `X-Forwarded-For` |
| `DIDVAN_CORS_ALLOWED_ORIGINS` | *(unset)* | Comma-separated allowed CORS origins (e.g. for external Mini App / frontend origins) |
| `DIDVAN_DISABLE_OPENAPI` | `false` | Return `404` on `/api/v1/openapi.json` when `true` |
| `DIDVAN_DISABLE_METRICS` | `false` | Return `404` on `/metrics` when `true` |
| `DIDVAN_METRICS_TOKEN` | *(unset)* | Optional `Authorization: Bearer <token>` guard for `/metrics` |
| `DIDVAN_SUB_PATH_PREFIX` | `/sub` | Custom public subscription URL prefix (single path segment, e.g. `/profiles`) |
| `DIDVAN_SUB_DOMAIN` | *(unset)* | Override hostname used in generated subscription and share links |
| `DIDVAN_CONFIG_LOAD_CAPACITY` | `1000` | Default per-node active connection capacity used to compute `{LOAD}` percentage (`10..1000000`) when panel `node_load_capacity` is `0` |
| `DIDVAN_CUSTOM_SUB_TEMPLATE_DIR` | *(unset)* | Directory containing custom HTML subscription template (`index.html`) |
| `DIDVAN_ACCOUNTING_INTERVAL_SECS` | `10` | Accounting, IP-limit, and threshold-reminder polling interval (`2..300`) |
| `DIDVAN_CLEANUP_INTERVAL_SECS` | `21600` | Automated retention cleanup and traffic rollup interval in seconds (`60..604800`) |
| `DIDVAN_WEBHOOK_POLL_SECS` | `5` | Persistent webhook outbox worker polling interval (`1..120`) |
| `DIDVAN_BACKUP_POLL_SECS` | `60` | Automated backup schedule check interval in seconds (`10..3600`) |
| `DIDVAN_BACKUP_SPLIT_MB` | `48` | Max Telegram backup attachment part size in MiB (`1..49`) |
| `DIDVAN_OUTBOUND_PROXY_URL` | *(unset)* | Global HTTP/SOCKS5 proxy fallback for webhooks, Telegram/Discord notifications, and backups |
| `DIDVAN_TELEGRAM_API_BASE` | `https://api.telegram.org` | Custom Telegram Bot API base URL / reverse-proxy mirror for filtered networks |
| `DIDVAN_MAX_BODY_MB` | `16` | Maximum HTTP request payload size in MiB (`1..128`) |
| `DIDVAN_GRACEFUL_SHUTDOWN_SECS` | `10` | Graceful HTTPS shutdown drain timeout in seconds (`1..120`) |
| `DIDVAN_EVENT_BUS_CAPACITY` | `512` | In-memory WebSocket/alert broadcast channel buffer size (`64..16384`) |

---

## `didvan-agent` (`didvan-agent`) Environment Variables

| Variable | Default | Description |
| :--- | :--- | :--- |
| `DIDVAN_CONTROLLER_URL` | `http://127.0.0.1:8443` | Primary Didvan controller URL (including stealth path if configured) |
| `DIDVAN_CONTROLLER_CA_FILE` | *(unset)* | Optional PEM trust anchor for private controller TLS. When set, every controller URL must use HTTPS and only this CA is trusted. |
| `DIDVAN_NODE_NAME` | `edge-node` | Unique node name matching the Fleet registry |
| `DIDVAN_API_KEY` | *(unset)* | Scoped `dv_live_...` admin API key for heartbeat & config sync |
| `DIDVAN_ZURVAN_API_URL` | `http://127.0.0.1:9090` | Local Zurvan Core API URL on the edge node |
| `DIDVAN_ZURVAN_CONFIG` | `./zurvan.toml` | Path where synced `zurvan.toml` is written atomically |
| `DIDVAN_HEARTBEAT_SECS` | `15` | Heartbeat & config-sync polling interval in seconds (minimum `5`) |
| `DIDVAN_AGENT_HTTP_TIMEOUT_SECS` | `6` | Controller sync/heartbeat HTTP timeout in seconds (`2..60`) |
| `DIDVAN_AGENT_PROXY_URL` | *(unset)* | Optional HTTP/SOCKS5 proxy URL for edge-to-controller communication |
| `DIDVAN_AGENT_RETRY_DELAY_SECS` | `2` | Delay between multi-controller failover retries in seconds (`0..30`) |
| `DIDVAN_AGENT_DISABLE_COMMANDS` | `false` | Disable remote command execution queued from the controller |
| `DIDVAN_AGENT_LOG_LEVEL` | `info,didvan_agent=debug` | Tracing filter override for `didvan-agent` |

---

## Standard Server File Layout

| Path | Purpose |
| :--- | :--- |
| `/usr/local/bin/didvan-server` | Main single-binary Didvan control plane + embedded UI (`didvan` alias in release tarballs) |
| `/usr/local/bin/didvan-agent` | Edge node sync & heartbeat daemon (`didvan-agent` alias in release tarballs) |
| `/usr/local/bin/didvan` | Management CLI (`status`, `start`, `stop`, `restart`, `logs`, `reset-password`) |
| `/usr/local/bin/zurvan` | `Zurvan` proxy core binary |
| `/usr/local/bin/zurvan-reality` | Isolated XTLS REALITY worker paired with `Zurvan` |
| `/etc/didvan/didvan.env` | Environment configuration loaded by systemd |
| `/etc/didvan/certs/panel.crt` | Panel & default TLS inbound Let's Encrypt fullchain certificate |
| `/etc/didvan/certs/panel.key` | Panel & default TLS inbound private key (`chmod 600`) |
| `/etc/zurvan/config.toml` | Canonical Zurvan Core configuration synthesized by Didvan |
| `/var/lib/didvan/didvan.db` | SQLite WAL database |
| `/etc/systemd/system/didvan.service` | Systemd unit file |

## Optional tunnel installer

The Tunnels page can serve an operator-provided Linux installer from the panel. Installers are public to clients that can reach the panel path. Never include a node key, password or site-specific configuration in this file.

1. Obtain the compatible standalone tht installer and verify it against an independently trusted SHA-256 digest. For containers, mount it read-only in the panel service.
2. Set `DIDVAN_TUNNEL_INSTALLER` to the absolute path visible to the server and `DIDVAN_TUNNEL_INSTALLER_SHA256` to the 64 lowercase hex characters of that digest. Restart the panel after each change.
3. The server holds a verified copy in memory for the lifetime of the process. It rejects missing, empty, nonregular, oversized (over 32 MiB) or mismatched files. The download URL is `<panel-path>/tht-install.sh`. Without a valid installer it returns 404.
4. Over HTTPS the panel provides copyable commands for standalone installation, enrollment and staging. Each verifies the download before running the installer. With HTTP or no configured download the commands use a verified local `./tht-install.sh`. Staging passes `--stage` directly and leaves the active version in place.

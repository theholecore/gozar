# ماتریس کامل شکاف امکانات در برابر پاسارگارد و برنامهٔ تکمیل (`PasarGuard Feature Parity`)

**تاریخ ممیزی:** ۳۱ دسامبر ۲۰۲۶  
**مبنای مقایسه:** سورس مستقیم [`PasarGuard/panel`](https://github.com/PasarGuard/panel) و [`PasarGuard/scripts`](https://github.com/PasarGuard/scripts) (شاخهٔ `main`) در برابر کد فعلی مخزن `didvan` (`crates/didvan-server`، `crates/didvan-db`، `crates/didvan-shared`، `packaging/didvan`).

این سند مکمل [چک‌لیست پذیرش جایگزینی پاسارگارد](00-pasarguard.md) است. در حالی که `00-pasarguard.md` شرط‌های قبولی مهاجرت (P0/P1) را تعیین می‌کند، این فایل **فهرست کامل و مهندسی تمام امکانات موجود در پاسارگارد که در دیدوان وجود ندارند یا ناقص‌اند** را به تفکیک ۸ حوزه، همراه با مشخصات فنی پیاده‌سازی، موج هدف و معیار پذیرش ثبت می‌کند.

---

## خلاصهٔ اجرایی و تفکیک وضعیت

| شناسه | حوزه | تعداد شکاف اصلی | اولویت کلیدی | موج هدف |
| :--- | :--- | :---: | :---: | :--- |
| **G1** | وبهوک ساختاریافته و سیستم اعلان | ۵ | **P1** (حیاتی برای ربات فروش) | موج ۲ |
| **G2** | آمارگیری سری‌زمانی، گزارش‌گیری و Retention | ۹ | **P1** | موج ۱ و ۲ |
| **G3** | موتور سابسکریپشن، قالب کلاینت، اپلیکیشن‌ها و HWID | ۹ | **P1** | موج ۱ |
| **G4** | ابزارهای CLI، TUI، CLI نود و نصب آفلاین/تحریم‌شکن | ۶ | **P1 / P2** | موج ۲ |
| **G5** | بکاپ تلگرامی، بازیابی سرور خام (`--fresh`) و چنددیتابیسی | ۳ | **P1** | موج ۲ و ۴ |
| **G6** | ربات تلگرام مدیریتی/کاربری و Telegram Mini App | ۳ | **P2** (همراه جداگانه / Companion) | موج ۴ (اکوسیستم) |
| **G7** | RBAC سطح اکشن/نماینده، عملیات گروهی، API Key و چرخه کاربر | ۶ | **P1** | موج ۲ |
| **G8** | زیرساخت چندموتوره DB، معماری HA، مدیریت ریموت نود و SDK | ۵ | **P1 / P2** | موج ۲، ۳ و ۴ |

> **نقاط برتری فعلی دیدوان (نباید در مسیر برابری تضعیف شوند):**  
> بکاپ رمزگذاری‌شده + انتقال هماهنگ دفتر مصرف نودها (`didvan-backup` و `ledger-serve`)، بکاپ بومی S3/R2، دفتر کل ضدکرش SQLite روی نود (`ZURVAN_LEDGER`)، پشتیبانی Split-IP XHTTP دو-نودی، داشبورد `Quality Control`، Staged Rollout و Route Probe، احراز هویت TOTP + Passkey بومی، باینری سبک Rust بدون وابستگی Docker/Python.

---

## G1 · وبهوک ساختاریافته و سیستم اعلان (Webhooks & Notifications)

### وضعیت فعلی دیدوان
- کانال‌های `discord`، `telegram`، `slack`، `smtp/email` و `webhook` در [ops.rs](../../crates/didvan-server/src/routes/ops.rs#L686-L761) و دیسپچر درون‌حافظه‌ای در [accounting.rs](../../crates/didvan-server/src/accounting.rs#L47-L151) وجود دارند.
- وبهوک فعلی فقط JSON سادهٔ `{source, title, message}` را با یک `tokio::spawn` بدون Retry، بدون امضا/Secret و بدون پروکسی ارسال می‌کند ([accounting.rs](../../crates/didvan-server/src/accounting.rs#L594-L614)).
- فقط ۵ رویداد مشخص (`node_offline`، `node_quota`، `user_expired`، `user_limited`، `admin_login_failed` + `IP Limit Exceeded`) تولید می‌شود.

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`app/models/settings.py` / `notification_enable.py` / `webhook`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G1.1** | وبهوک ساختاریافته با `secret` (امضا)، `timeout`، `recurrent` (Retry با backoff)، صف پایدار و payload کامل (`action`, `user`, `by`, `timestamp`) | ناقص داریم | **P1** | موج ۲ |
| **G1.2** | هشدارهای پیش‌از‌موعد کاربر با آستانه‌های چندگانه: `reached_usage_percent` (مثلاً `[80, 90]`) و `reached_days_left` (مثلاً `[1, 3]`) با جدول ثبت جلوگیری از ارسال تکراری | نداریم | **P1** | موج ۲ |
| **G1.3** | پوشش کامل رویدادهای چرخه عمر و CRUD برای تمام موجودیت‌ها: `user` (`created`, `updated`, `deleted`, `enabled`, `disabled` با `reason`, `data_usage_reset`, `data_reset_by_next`, `subscription_revoked`)، `admin` (`login`, `reset_usage`, `usage_limit_warning` با درصد سفارشی)، `node` (`connect`, `recovered`, `error`, `limited`, `reset_usage`)، `core`، `group`، `host`، `user_template`، `api_key`، `admin_role` | ناقص داریم | **P1** | موج ۲ |
| **G1.4** | پشتیبانی از `proxy_url` (HTTP/SOCKS5) در سطح Webhook و Notification برای سرورهای فیلترشده (ایران) | نداریم | **P1** | موج ۲ |
| **G1.5** | مسیریابی اعلان به کانال مجزا به ازای هر موجودیت + پشتیبانی از `telegram_topic_id` (`message_thread_id` در گروه‌های Forum تلگرام) + کانال اعلان اختصاصی برای هر ادمین/نماینده | نداریم | **P2** | موج ۲ |

### مشخصات پیاده‌سازی
1. افزودن جدول `webhook_outbox` در SQLite (صف پایدار با وضعیت `pending/delivered/failed`، شمارنده تلاش `attempts`، `next_attempt_at`، backoff نمایی و پاکسازی خودکار رکوردهای قدیمی).
2. افزودن فیلدهای `secret`، `timeout_secs`، `max_retries`، `proxy_url`، `days_left_thresholds`، `usage_percent_thresholds`، `telegram_topic_id` و `entity_routes` (مپ موجودیت به کانال) به تنظیمات اعلان.
3. افزودن جدول `notification_reminders` برای ثبت آستانه‌های ارسال‌شدهٔ هر کاربر/ادمین تا هر درصد یا روز مانده در یک دوره دقیقاً یک‌بار ارسال شود و با ریست مصرف یا تمدید پاک شود.
4. ارسال امضای `X-Didvan-Signature: sha256=<hmac>` و `X-Didvan-Event` همراه با بدنهٔ کامل JSON (مطابق بخش `۲.۶` در [03-fleet-agent-and-resilience.md](03-fleet-agent-and-resilience.md)).

---

## G2 · آمارگیری سری‌زمانی، گزارش‌گیری و Retention (Analytics & Stats)

### وضعیت فعلی دیدوان
- مسیرهای `/traffic/summary`، `/traffic/rollups`، `/users/{id}/traffic` (محدود به `24h`/`7d`/`30d`)، `/nodes/{id}/activity`، `/traffic/quality-control` و `/metrics` موجودند ([ops.rs](../../crates/didvan-server/src/routes/ops.rs#L1971-L2032), [controls.rs](../../crates/didvan-server/src/routes/controls.rs#L73-L95)).

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`app/models/stats.py` / `routers/node.py` / `user.py` / `system.py`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G2.1** | سری‌زمانی تعداد کاربران بر اساس متریک: `GET /users/counts/{online\|expired\|limited}` و `/node/user_counts/{metric}` با بازه `start`/`end`/`period` (`minute\|hour\|day\|month`)، فیلتر `node_id`، `group_by_node` و `count_during_period` | نداریم | **P1** | موج ۲ |
| **G2.2** | آمار مصرف تاریخی به تفکیک Outbound Tag روی هر نود (`GET /node/usage/outbounds`: uplink/downlink هر خروجی مثل `direct`، `warp`، `relay`) | نداریم | **P1** | موج ۳ (وابسته به `/stats` هسته) |
| **G2.3** | آمار مصرف تاریخی ادمین/نماینده (`GET /admin/{id}/usage`) + تفکیک `used_traffic` جاری از `lifetime_used_traffic` + اکشن ریست مصرف نماینده | نداریم | **P1** | موج ۲ |
| **G2.4** | لیست IPهای آنلاینِ لحظه‌ایِ هر کاربر به تفکیک نود (`GET /node/online_stats/{user_id}/ip` و `/node/{node_id}/online_stats/{user_id}`) | نداریم | **P1** | موج ۲ |
| **G2.5** | تست تأخیر و سلامت تک‌تک Outboundها روی هر نود (`GET /node/{id}/outbounds_latency`: `alive`, `delay`, `last_seen_time`) | نداریم | **P2** | موج ۲ و ۳ |
| **G2.6** | آمار منابع تاریخی نود (سری‌زمانی CPU/RAM/Bandwidth Speed در بازه دلخواه `GET /node/{id}/stats`) + دریافت یکجای `realtime_stats` همهٔ نودها (`GET /nodes/realtime_stats`) + کوئری بازه دلخواه (`start`/`end`/`period`) با سقف محافظ `MAX_USAGE_BUCKETS` | ناقص داریم | **P1** | موج ۲ |
| **G2.7** | آمار مصرف تاریخی خود کاربر روی لینک اشتراک (`GET /sub/{token}/usage`) برای نمایش نمودار مصرف در پورتال عمومی | نداریم | **P2** | موج ۱ |
| **G2.8** | موتور `CleanupSettings` و Rollup پلکانی خودکار: حذف خودکار کاربران منقضی‌شده (و به انتخاب، لیمیت‌شده) بعد از X روز، حذف تاریخچه مصرف/آمار نود پس از X روز، فشرده‌سازی پلکانی (`hourly -> 12h -> daily` پس از X روز) و گزینه `reset_usage_clean_chart_data` | ناقص داریم | **P1** | موج ۰ و ۲ |
| **G2.9** | گزارش ظرفیت و IPهای آزاد ساب‌نت‌های WireGuard (`GET /wireguard/subnets`) + سلامت کارگرهای پس‌زمینه (`GET /workers/health`) + تفکیک کامل وضعیت کاربران در خلاصهٔ سیستم (`active/on_hold/disabled/expired/limited/online`) | نداریم | **P2** | موج ۲ و ۳ |

### مشخصات پیاده‌سازی
1. افزودن پارامترهای مشترک `start`، `end`، `period` (`minute|hour|day|month`) و محافظ `MAX_USAGE_BUCKETS = 5000` روی تمام اندپوینت‌های سری‌زمانی.
2. افزودن تسک نمونه‌برداری دوره‌ای (هر ۱۰ دقیقه) برای ثبت شمارندهٔ وضعیت کاربران (`user_count_snapshots`) و ادغام آمار `online_user_ips` گزارش‌شده توسط `didvan-agent` (هم‌سو با `Fleet Smart IP-Limit` در بخش `۲.۵` موج ۲).
3. تکمیل `CleanupSettings` در `panel_settings` با اجرای زمان‌بندی‌شدهٔ پاکسازی کاربران منقضی/لیمیت و Rollup پلکانی جداول ترافیک.

---

## G3 · موتور سابسکریپشن، صفحهٔ اشتراک و HWID (Subscription Engine)

### وضعیت فعلی دیدوان
- `/sub/{token}` تشخیص کلاینت هاردکدشده در [subscriptions.rs](../../crates/didvan-server/src/routes/subscriptions.rs#L581-L599) دارد (`clash`/`singbox`/`zurvan`/`base64`).
- تنظیمات اشتراک به ۶ فیلد پایه محدود است ([subscriptions.rs](../../crates/didvan-server/src/routes/subscriptions.rs#L27-L49))، `client_templates` فقط `port`/`label`/`interval`/`shuffle` دارد ([templates.rs](../../crates/didvan-server/src/routes/templates.rs#L9-L56)) و `devices.rs` فقط سقف سادهٔ دستگاه روی هر کاربر را چک می‌کند ([devices.rs](../../crates/didvan-server/src/routes/devices.rs#L68-L122)).

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`app/models/settings.py` / `client_template.py` / `host.py` / `routers/subscription.py`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G3.1** | قوانین User-Agent قابل تنظیم در پنل (`SubRule`: regex -> `target` + `response_headers` اختصاصی + اکشن `block`) | نداریم (در موج ۱ با SRR برنامه‌ریزی شده) | **P1** | موج ۱ |
| **G3.2** | فرمت‌های خروجی کامل: `outline` (ssconf/JSON)، فایل بومی `wireguard` (`.conf`)، تفکیک `clash` از `clash_meta` (Mihomo)، و پوشش کامل همه پروتکل‌ها در `xray` JSON (رفع محدودیت فعلی VLESS-only در [share_uri.rs](../../crates/didvan-server/src/share_uri.rs#L980-L989)) + کنترل `manual_sub_request` (فعال/غیرفعال کردن هر فرمت برای درخواست دستی) | ناقص داریم | **P1** | موج ۱ |
| **G3.3** | تنظیمات پیشرفتهٔ هدر و برندینگ: `header_placement` (`header \| body_start \| body_end`)، هدرهای سفارشی `response_headers`، `announce_url`، `url_prefix`، `allow_browser_config`، `disable_sub_template`، `clients_limit` و **دامنه/قالب/عنوان/پشتیبانی اختصاصی به ازای هر ادمین/نماینده** (`sub_domain`, `sub_template`, `profile_title`, `support_url`) | ناقص داریم | **P1** | موج ۱ |
| **G3.4** | موتور کامل متغیرهای داینامیک (`{JALALI_EXPIRE_DATE}`, `{EXPIRE_DATE}`, `{DAYS_LEFT}`, `{TIME_LEFT}`, `{DATA_USAGE}`, `{DATA_LIMIT}`, `{DATA_LEFT}`, `{USAGE_PERCENTAGE}`, `{STATUS_EMOJI}`, `{ADMIN_USERNAME}`, `{PROFILE_TITLE}`, `{PROTOCOL}`, `{TRANSPORT}`, `{SERVER_IP}`, `{SERVER_IPV6}`) + **متغیرهای سفارشی (`CustomVariable`)** در سطح سراسری و سطح هر ادمین | ناقص داریم | **P1** | موج ۱ |
| **G3.5** | کاتالوگ اپلیکیشن‌های کلاینت قابل مدیریت در پنل (`applications` + `GET /sub/{token}/apps`): تفکیک پلتفرم (`android`, `ios`, `windows`, `macos`, `linux`, `appletv`, `androidtv`)، توضیحات چندزبانه (`fa/en/ru/zh`)، لینک دانلود، `import_url` با `{url}`، نشان `recommended` و فیلتر `show_when_hwid_enabled` | نداریم | **P1** | موج ۱ |
| **G3.6** | قالب کلاینت کامل JSON/YAML (`ClientTemplate`: محتوای کامل قالب Clash / Xray / sing-box با DNS و Routing دلخواه + قالب `user_agent` / `grpc_user_agent` برای انتخاب تصادفی) | ناقص داریم | **P1** | موج ۱ |
| **G3.7** | پشتیبانی از قالب HTML سفارشی صفحهٔ اشتراک از دیسک (`DIDVAN_CUSTOM_SUB_TEMPLATE_DIR`) + اندپوینت‌های سازگار `/{token}/info`، `/{token}/raw`، `/{token}/apps`، `/{token}/usage`، `/{token}/{client_type}` | نداریم | **P2** | موج ۱ |
| **G3.8** | تنظیمات ضد‌فیلترینگ کامل‌تر روی Host ([hosts.rs](../../crates/didvan-server/src/routes/hosts.rs#L69-L126)): `ECH` مجزا برای Xray/Mihomo/sing-box، `Xray Noise`، `FinalMask` TCP/UDP (`fragment`, `header-custom`, `sudoku`, `xmc`)، `verifyPeerCertByName` / `pinnedPeerCertSha256`، `use_sni_as_host`، `WireGuard overrides` و `priority` | ناقص داریم (بخشی در موج ۱ آمده) | **P1** | موج ۱ |
| **G3.9** | سیاست‌های پیشرفته HWID: تنظیم سراسری (`enabled`, `forced`, `require_hwid_for_manual_sub`, `fallback_limit`, `min_limit`, `max_limit`) + Override سطح نقش (`disabled \| use_global \| override`) + اکشن ریست همه دستگاه‌های کاربر (`POST /subscriptions/{id}/devices/reset`) | ناقص داریم | **P1** | موج ۱ و ۲ |

---

## G4 · ابزارهای CLI، TUI، CLI نود و نصب آفلاین/تحریم‌شکن

### وضعیت فعلی دیدوان
- اسکریپت [packaging/didvan](../../packaging/didvan) شامل ۸ دستور پایه (`status`, `start`, `stop`, `restart`, `logs`, `reset-pass`, `update`, `uninstall`) و باینری‌های `didvan-backup` و `didvan-migrate` موجود است.

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`PasarGuard/scripts` + `cli/`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G4.1** | **TUI تعاملی ترمینال** (`didvan tui`) و **Bash/Zsh Autocompletion** (`didvan completion`) | نداریم | **P2** | موج ۲ |
| **G4.2** | **کلید موقت یک‌بارمصرف ۵ دقیقه‌ای (`didvan generate-temp-key`)** برای ساخت/ریست/حذف/ارتقای SuperAdmin از UI/API بدون ریست مستقیم پسورد روی ترمینال | نداریم | **P2** | موج ۲ |
| **G4.3** | دستورات عملیاتی پنل: `edit-env`، `version-script`، نصب/ارتقا با `--version <tag>`، `--pre-release` و `--dev` | ناقص داریم | **P2** | موج ۲ |
| **G4.4** | **CLI اختصاصی و کامل نود (`didvan-node`)**: پشتیبانی چند نود روی یک سرور (`--name <NAME>`)، دستور `connection-string` (`didvan://...`) و اسکریپت نصب یک‌خطی از UI Add Node، صدور گواهی Self-Signed با `--san-entries` (IP+DNS)، `renew-cert` و پایش انقضای گواهی در استارتاپ، `core-update --version`، `geofiles iran\|russia\|china` و مدیریت کامل سرویس (`service-install/start/stop/restart/status/logs/update/uninstall`) | نداریم | **P1** | موج ۲ |
| **G4.5** | **ابزار تحریم‌شکن و نصب آفلاین ایران (`packaging/iran-sanction/`)**: اسکریپت `mirror.sh` برای بنچمارک خودکار تأخیر و سرعت میرورهای داخلی ایران (ArvanCloud، HamDocker، IranServer، MobinHost، IUT) با `DRY_RUN=true` + بستهٔ `standalone.tar.gz` برای نصب Air-Gapped بدون دسترسی به GitHub | نداریم | **P1** | موج ۲ |
| **G4.6** | صدور خودکار گواهی **Let's Encrypt مستقیم روی IPv4 عمومی** (کوتاه‌مدت ACME بدون نیاز به دامنه) در کنار ACME دامنه و Cloudflare DNS-01 | نداریم | **P2** | موج ۰ / ۲ |

---

## G5 · ابزارهای بکاپ و بازیابی (Backup & Disaster Recovery)

### وضعیت فعلی دیدوان
- بکاپ رمزگذاری‌شده در UI/API (`/system/backups` با زمان‌بند لوکال و S3) و ابزار مستقل `didvan-backup` (`serve`, `ledger-serve`, `create`, `verify`, `send`, `restore`) با انتقال هماهنگ دفتر مصرف نودها موجود است ([didvan-backup/main.rs](../../crates/didvan-server/src/bin/didvan-backup/main.rs#L1-L95)).

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`lib/pasarguard-backup.sh` / `pasarguard-restore.sh`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G5.1** | **ارسال زمان‌بندی‌شدهٔ بکاپ به تلگرام (`didvan backup-service`)**: منوی تعاملی کرون (بازه‌های ۵ دقیقه تا روزانه)، **تقسیم خودکار آرشیوهای بزرگ به پارت‌های زیر ۵۰MB** (split parts با امکان تجمیع خودکار در restore) و **پشتیبانی از پروکسی HTTP/SOCKS5 (`BACKUP_PROXY_URL`)** | نداریم (در موج ۲ نسخه ساده بدون split و پروکسی آمده) | **P1** | موج ۲ |
| **G5.2** | **بازیابی تک‌دستوره روی سرور کاملاً خام (`didvan restore <archive> --fresh`)** + پیش‌بررسی غیرمخرب (`--check`): ثبت دقیق نسخه/هش باینری‌ها و محیط در مانیفست بکاپ، نصب پیش‌نیازها، بازیابی DB + تنظیمات + گواهی‌ها و بالا آوردن سرویس بدون نیاز به نصب قبلی پنل | ناقص داریم (`verify`/`restore` هست، `--fresh` روی میزبان خام نداریم) | **P1** | موج ۲ |
| **G5.3** | **بکاپ/بازیابی بومیِ چنددیتابیسی** (پشتیبانی از dump تراکنشی PostgreSQL/TimescaleDB و MySQL/MariaDB با بررسی سازگاری نسخه و جلوگیری از downgrade ناخواسته) | نداریم (وابسته به G8.1) | **P2** | موج ۴ |

---

## G6 · ربات تلگرام مدیریتی/کاربری و Telegram Mini App

### موضع معماری (هم‌راستا با خط قرمز شماره ۱ در `README.md`)
برای حفظ معماری سبک، امن و Clean Control Plane در `didvan-server`، ربات تلگرام نباید به شکل سنگین و درهم‌تنیده داخل هستهٔ سرور پنل قرار بگیرد. راهکار مهندسی دیدوان، ساخت یک **سرویس همراه اختیاری (`didvan-bot` / Companion)** متصل به API رسمی + Webhook امضاشده + SDK است، به‌اضافهٔ یک اندپوینت سبک احراز هویت Mini App داخل پنل.

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`app/telegram/` + `POST /admin/miniapp/token`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G6.1** | **ربات تلگرام مدیریتی (Webhook / Long-Polling + پروکسی)**: داشبورد آمار زنده، ساخت/جستجو/ویرایش/تمدید/ریست/حذف/ابطال کاربر با ارسال لینک و QR کد، **عملیات گروهی در تلگرام** (ساخت گروهی از قالب با ارسال chunkشدهٔ لینک‌ها، حذف منقضی‌ها)، Sync کاربران و Reconnect نودها با ACL مبتنی بر `telegram_id` و نقش | نداریم | **P2** (سرویس همراه `didvan-bot`) | موج ۴ |
| **G6.2** | **حالت کاربر نهایی در ربات (`for_admins_only=false`)**: نمایش وضعیت اشتراک، حجم مصرفی، تاریخ انقضا، QR و لینک اشتراک به کاربر بدون دسترسی ادمین | نداریم | **P2** (سرویس همراه `didvan-bot`) | موج ۴ |
| **G6.3** | **احراز هویت Telegram Mini App (`POST /api/v1/auth/telegram-miniapp`)**: تایید امضای `initData` تلگرام با توکن ربات تنظیم‌شده و صدور نشست ادمین برای باز کردن مستقیم پنل وب دیدوان داخل تلگرام | نداریم | **P2** | موج ۴ |

---

## G7 · مدیریت کاربران، ادمین‌ها، RBAC و API

### وضعیت فعلی دیدوان
- `access-profiles` فقط ۳ سطح `none` / `read` / `write` به ازای بخش دارد ([management.rs](../../crates/didvan-server/src/routes/management.rs#L17-L44)).
- `bulk_user_action` شامل `enable`, `disable`, `reset_traffic`, `delete`, `revoke_sub`, `add_data`, `extend_expire`, `assign_groups` است ([ops.rs](../../crates/didvan-server/src/routes/ops.rs#L510-L608)).
- ریست ترافیک فقط روزانه/هفتگی/ماهانه تقویمی UTC است ([00-pasarguard.md](00-pasarguard.md#L16)).

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`app/models/admin_role.py` / `admin.py` / `api_key.py` / `routers/user.py`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G7.1** | **RBAC ریزدانه با دامنه `NONE / OWN / ALL` برای هر اکشن** (`reset_usage`, `revoke_sub`, `set_owner`, `activate_next_plan`, `reconnect`, `update_core`, `logs`, `stats`, `passkeys`) | ناقص داریم | **P1** | موج ۲ |
| **G7.2** | **گاردریل‌ها و محدودیت‌های نقش نماینده (`RoleLimits`, `RoleFeatures`, `RoleAccess`)**: سقف تعداد کاربر، حداقل/حداکثر حجم (`data_limit_min/max`)، حداقل/حداکثر انقضا (`expire_min/max`)، حداقل/حداکثر HWID و `on_hold_timeout`، اجبار به ساخت از قالب (`require_template`)، محدود کردن به قالب‌ها/گروه‌های مجاز (`allowed_template_ids`, `allowed_group_ids`)، کنترل دسترسی به `reset_strategy` و `next_plan`، و سیاست قطع خودکار کاربران هنگام پرشدن/تعلیق نماینده (`disabled_when_limited`, `disconnect_users_when_limited`, `disconnect_users_when_disabled`) | نداریم | **P1** | موج ۲ |
| **G7.3** | **عملیات گروهی تکمیلی روی کاربران، ادمین‌ها و گروه‌ها**: ساخت گروهی کاربر از قالب با استراتژی نام‌گذاری (`bulk_create_from_template`)، اعمال قالب روی کاربران موجود (`bulk_apply_template`)، تغییر گروهی تنظیمات پروکسی، لیست/حذف یکجای منقضی‌ها (`GET/DELETE /users/expired`)، انتقال مالکیت گروهی در bulk عادی، عملیات یکجا روی همه کاربرانِ یک ادمین (`/{admin}/users/disable\|activate\|delete`)، و عملیات گروهی روی ادمین‌ها و گروه‌ها (`bulk_disable/enable/delete/reset_usage`) | ناقص داریم | **P1** | موج ۲ |
| **G7.4** | **سیاست پایان مهلت `on_hold` (`activate \| disable \| delete`)** + **ریست سالانه (`yearly`) و حالت rolling (از تاریخ ساخت/آخرین ریست به جای تقویمی UTC)** | نداریم | **P1** | موج ۲ |
| **G7.5** | **ویژگی‌های پیشرفته API Key**: سقف تعداد درخواست (`request_limit`)، ارث‌بری مجوز از ادمین (`inherit_permissions`)، ویرایش کلید (`PATCH`) و چرخش/بازتولید امن (`POST /{id}/rotate`) + حذف گروهی | ناقص داریم | **P2** | موج ۲ |
| **G7.6** | **مدیریت Passkey سایر ادمین‌ها توسط ادمین ارشد** (`/auth/passkeys/admins/{admin_id}/...`) + **نام کاربری Case-Insensitive** + دسترسی هم با `id` و هم با `username` در API | نداریم | **P2** | موج ۲ |

---

## G8 · زیرساخت، دیتابیس، مدیریت ریموت نود و اکوسیستم

### شکاف‌ها در برابر پاسارگارد

| کد | قابلیت در پاسارگارد (`docker-compose/` / `app/nats/` / `routers/node.py` / PyPI `pasarguard`) | وضعیت دیدوان | اولویت | موج |
| :--- | :--- | :--- | :---: | :--- |
| **G8.1** | **پشتیبانی چندموتوره دیتابیس (PostgreSQL + TimescaleDB به‌عنوان اولویت اول، سپس MySQL/MariaDB)** برای مقیاس ده‌ها هزار کاربر و میلیون‌ها ردیف تاریخچهٔ مصرف (فعلاً دیدوان فقط SQLite دارد) | نداریم | **P1** (برای نصب‌های بزرگ) | موج ۴ |
| **G8.2** | **معماری Multi-Process / HA** (جداسازی صف کارگر نود و زمان‌بند + Leader Election برای اجرای چند نمونه کنترلر پشت Load Balancer، معادل لایهٔ NATS در پاسارگارد) | نداریم | **P2** | موج ۴ |
| **G8.3** | **مدیریت کامل ریموت نود از داخل پنل**: آپدیت ریموت ایجنت/نود (`POST /nodes/{id}/update`)، آپدیت هسته (`core_update`) و GeoFiles منطقه‌ای (`iran/russia/china`)، استریم زندهٔ لاگ نود (`GET /nodes/{id}/logs`)، **پروکسی اتصال پنل به نود (`node.proxy_url`)**، ترتیب‌دهی نودها/هسته‌ها (`PUT /nodes/order`, `/cores/order`) و **تنظیمات آستانهٔ سلامت نود (`fail_threshold`, `recover_threshold`, `probe_timeout`, `max_backoff`)** | نداریم (بخشی در بخش `۲.۳` موج ۲ آمده) | **P1** | موج ۲ |
| **G8.4** | **پشتیبانی Managed کامل چندپروتکلی با حسابداری نود** (VLESS، VMess، Trojan، Shadowsocks، Hysteria 2، MASQUE و WireGuard بومی — رفع محدودیت فعلی VLESS-only در [sync.rs](../../crates/didvan-server/src/sync.rs#L69-L100)) | ناقص داریم (در K4 موج ۳ برنامه‌ریزی شده) | **P0/P1** | موج ۳ |
| **G8.5** | **SDK رسمی پایتون (`didvan-sdk` — async با `httpx` + Pydantic v2)** و مستندات OpenAPI خودکار/کامل (جایگزین فهرست دستی در [system.rs](../../crates/didvan-server/src/routes/system.rs#L320)) برای اتصال سریع ربات‌های فروش و اتوماسیون | نداریم | **P1** | موج ۴ |

---

## برنامهٔ ادغام در موج‌های نقشه راه

برای جلوگیری از پراکندگی، تمام موارد بالا در موج‌های زیر دسته‌بندی و زمان‌بندی می‌شوند:

1. **موج ۱ (`v0.4.0` — پروتکل‌ها و سابسکریپشن):** `G2.7`، `G3.1` تا `G3.9` (قوانین UA/SRR، فرمت‌های Outline/WireGuard/Clash Meta/Xray کامل، متغیرهای شمسی/سفارشی، کاتالوگ اپ‌ها، قالب کامل JSON/YAML، قالب HTML سفارشی، برندینگ اختصاصی نماینده، سیاست سراسری HWID و تنظیمات Host).
2. **موج ۲ (`v0.5.0` — ناوگان، اتوماسیون، RBAC و ابزارهای عملیاتی):** `G1.1` تا `G1.5` (وبهوک HMAC با صف پایدار/پروکسی/آستانه درصد و روز/رویدادهای کامل/تاپیک تلگرام)، `G2.1`، `G2.3` تا `G2.6`، `G2.8`، `G2.9`، `G4.1` تا `G4.6` (`didvan-node` CLI، `tui`، `mirror.sh` و بسته Air-Gapped، `generate-temp-key`)، `G5.1` و `G5.2` (بکاپ تلگرامی split + پروکسی و بازیابی `--fresh`)، `G7.1` تا `G7.6` (RBAC با Scope و گاردریل نماینده، Bulk تکمیلی، `on_hold_timeout_action`، ریست سالانه/rolling، API Key پیشرفته) و `G8.3`.
3. **موج ۳ (`v0.6.0` — ارتقای مشترک هسته `Zurvan`):** `G2.2` (آمار per-outbound هسته) و `G8.4` (حسابداری چندپروتکلی Managed).
4. **موج ۴ (`v0.7.0` — مقیاس‌پذیری سازمانی و اکوسیستم):** `G5.3`، `G6.1` تا `G6.3` (سرویس همراه `didvan-bot` و احراز هویت Mini App)، `G8.1` (PostgreSQL / TimescaleDB)، `G8.2` (معماری HA / Multi-Process) و `G8.5` (SDK رسمی پایتون + OpenAPI خودکار).

---

## وضعیت تکمیل واقعی در نسخه `v0.5.1` (پس از ممیزی پنل و تنظیمات)

| حوزه | وضعیت واقعی در `v0.5.1` | اقلام پیاده‌سازی‌شده و فعال در اجرا | شکاف‌های باقی‌مانده (صف `v0.5.2` یا موج ۳/۴) |
| :--- | :---: | :--- | :--- |
| **G1** | کامل | وبهوک HMAC-SHA256، صف پایدار با Retry، پروکسی HTTP/SOCKS، تاپیک تلگرام، هشدار آستانه درصد/روز و رویدادهای ادمین | — |
| **G2** | کامل (بخش کنترل‌پلین) | `stats/users/counts`، `admins/{id}/usage` + ریست، `users/{id}/online-ips`، `nodes/realtime-stats`، `nodes/{id}/stats`، `nodes/usage`، `public/sub/{token}/usage`، `CleanupSettings` و Rollup پلکانی، `workers-health` | `G2.2` (آمار per-outbound)، `G2.5` (تأخیر per-outbound) و `/wireguard/subnets` — وابسته به ارتقای هسته `Zurvan` (موج ۳) |
| **G3** | نیمه‌کامل (نیاز به بستن در `v0.5.2`) | موتور متغیر دو‌مرحله‌ای (`{LOAD}`/`{NODE_*}`/شمسی)، `auto_append_load`، `sort_by_load`، قوانین UA، فرمت‌های `outline`/`wireguard`/`clash_meta`، هدرهای Happ در HTTP و بدنه `raw`/`base64`/`clash`، کاتالوگ اپ‌های پرتال، ریست HWID | باگ بایپس `/sub/{token}/raw`، عدم مصرف `FullClientTemplate` در رندر ساب، عدم اعمال `fallback_limit`/`min_limit`/`max_limit`/`require_hwid_for_manual_sub` در `record_fetch`، بی‌اثر بودن `url_prefix`/`clients_limit` و نبود UI برای `AdminSubBranding` و برخی فیلدهای `AdvancedSubSettings` |
| **G4 / G5** | کامل (بخش SQLite) | `didvan` CLI (`tui`, `completion`, `edit-env`, `generate-temp-key`, `backup-service`, `restore --check|--fresh`)، `didvan-node` CLI، `packaging/iran-sanction/` (`mirror.sh` و `build-standalone.sh`)، بکاپ تلگرامی split <48MB با پروکسی، ۳۰+ متغیر محیطی | نبود دکمه `Generate Temp Key` در UI پنل؛ `G5.3` (دامپ چندموتوره PostgreSQL/MySQL) — موج ۴ |
| **G6** | کامل | احراز هویت Telegram Mini App (`WebAppData` HMAC-SHA256 + `POST /api/v1/auth/telegram-miniapp`) و سرویس همراه مستقل `companion/didvan-bot/` | — |
| **G7** | نیمه‌کامل (نیاز به بستن در `v0.5.2`) | عملیات گروهی از قالب و حذف منقضی‌ها، عملیات کاربران ادمین، ریست `yearly`/`rolling`، کلید API با سقف درخواست/ارث‌بری/چرخش، مدیریت Passkey ادمین‌ها | `RolePolicy` (`RoleLimits`/`RoleFeatures`/`RoleAccess`/`RoleHwidSettings`) در اجرا چک نمی‌شود و UI ندارد؛ `on_hold_timeout_action` در API/UI ساخت و ویرایش کاربر اکسپوز نشده؛ انتخاب `reset_strategy` در فرم Plan Preset هاردکد است |
| **G8** | کامل (`G8.3`, `G8.5`) | صف دستورات ریموت نود، ترتیب‌دهی نود/هسته، سیاست سلامت نود، SDK رسمی پایتون `sdk/python/didvan_sdk/` | `G8.4` (حسابداری چندپروتکلی Managed روی هسته `Zurvan` — موج ۳)؛ `G8.1` (PostgreSQL/TimescaleDB و MySQL) و `G8.2` (معماری HA/NATS) — موج ۴ |

---

## صف تکمیل و اصلاح پنل و تنظیمات (`v0.5.2` Audit Backlog)

موارد زیر حاصل ممیزی خط‌به‌خط پنل وب و بک‌اند در نسخه `v0.5.1` هستند و باید پیش از ادعای تکمیل کامل پنل بسته شوند:

### الف) شکاف‌های اجرا و امنیت در بک‌اند (`P0 / P1`)

| شناسه | مشکل شناسایی‌شده | محل دقیق در کد | کار لازم در `v0.5.2` |
| :--- | :--- | :--- | :--- |
| **P52-1** | **بایپس در `/sub/{token}/raw`:** مستقیم `list_inbounds()` را می‌خواند و HWID، قوانین UA، هاست‌ها، تایید نود، `sort_by_load`، موتور متغیر و هدرهای Happ را دور می‌زند | [sub_parity.rs](../../crates/didvan-server/src/routes/sub_parity.rs#L160-L191) | هدایت کامل `/sub/{token}/raw` به `render_download` با فرمت صریح `raw` و تست یکپارچه |
| **P52-2** | **بی‌اثر بودن `RolePolicy` در اجرا:** تابع `admin_role_policy` هیچ فراخوانی‌کننده‌ای در `didvan-server` ندارد؛ محدودیت‌های `RoleLimits`/`RoleFeatures`/`RoleAccess`/`RoleHwidSettings` و قطع کاربران هنگام محدودشدن نماینده اعمال نمی‌شوند | [management.rs](../../crates/didvan-db/src/management.rs#L15-L30)، [management.rs (routes)](../../crates/didvan-server/src/routes/management.rs#L13-L41) | اعمال واقعی `RoleLimits`/`RoleFeatures`/`RoleAccess`/`RoleHwidSettings` در ساخت/ویرایش کاربر و تنظیم HWID + افزودن فرم کامل در `OperatorAccess` |
| **P52-3** | **عدم مصرف `FullClientTemplate` در ساب:** قالب‌های کامل `singbox`/`clash`/`xray`/`user_agent` ذخیره می‌شوند اما در `subscriptions.rs` و `share_uri.rs` استفاده نمی‌شوند | [sub_parity.rs](../../crates/didvan-server/src/routes/sub_parity.rs#L78-L113) | بارگذاری قالب پیش‌فرض هر فرمت در `render_payload` و ادغام امن outboundها/proxies داخل قالب ذخیره‌شده |
| **P52-4** | **اعمال ناقص سیاست HWID:** `fallback_limit`، `min_limit`، `max_limit` و `require_hwid_for_manual_sub` در `devices::record` و `record_fetch` بررسی نمی‌شوند | [devices.rs](../../crates/didvan-server/src/routes/devices.rs#L116-L129)، [activity.rs](../../crates/didvan-db/src/activity.rs#L40-L52) | استفاده از `fallback_limit` وقتی `user.device_limit == 0`، اعمال `min_limit`/`max_limit` هنگام ویرایش و الزام `X-HWID` روی درخواست `?format=` وقتی `require_hwid_for_manual_sub=true` |
| **P52-5** | **فیلدهای بدون اتصال در `AdvancedSubSettings`:** برای `url_prefix` هیچ Route روی Axum ثبت نمی‌شود (خطای 404)، و `clients_limit` هیچ‌جا خوانده نمی‌شود | [subscriptions.rs](../../crates/didvan-server/src/routes/subscriptions.rs#L651-L655)، [lib.rs](../../crates/didvan-server/src/lib.rs#L135-L160) | پشتیبانی دینامیک از `url_prefix` یا اتصال شفاف به `DIDVAN_SUB_PATH_PREFIX` + اعمال واقعی `clients_limit` یا حذف فیلد مرده |
| **P52-6** | **همگام‌سازی ناقص `didvan.env` از تنظیمات پنل:** `sync_env_file_if_present` فقط `DIDVAN_LISTEN`، `DIDVAN_PANEL_PATH` و `DIDVAN_SECURE_COOKIES` را می‌نویسد و `DIDVAN_IP_ALLOWLIST` و تنظیمات TLS (`CERT`/`KEY`/`HOST`) را جا می‌گذارد | [system.rs](../../crates/didvan-server/src/routes/system.rs#L549-L589) | نوشتن کامل `DIDVAN_IP_ALLOWLIST`، `DIDVAN_TLS_HOST`، `DIDVAN_TLS_CERT` و `DIDVAN_TLS_KEY` در `sync_env_file_if_present` (یا لود مستقیم از DB در `main.rs`) |
| **P52-7** | **`on_hold_timeout_action` در API و UI کاربر اکسپوز نشده:** ستون DB و اجرای پس‌زمینه هست ولی `CreateUserRequest`/`UpdateUserRequest` فیلد آن را ندارند | [ops.rs](../../crates/didvan-db/src/ops.rs#L781-L793)، [lib.rs](../../crates/didvan-shared/src/lib.rs#L729-L775) | افزودن `on_hold_timeout_action` (`activate \| disable \| delete`) به DTOها، مسیرهای ساخت/ویرایش کاربر و مودال `UsersPage` |

### ب) شکاف‌های رابط کاربری تنظیمات و لینک‌های قدیمی پاسارگارد (`P1 / P2`)

| شناسه | شکاف در پنل / تنظیمات | محل دقیق در کد | کار لازم در `v0.5.2` |
| :--- | :--- | :--- | :--- |
| **P52-8** | **نبود UI برای برندینگ اختصاصی هر ادمین (`AdminSubBranding`):** بک‌اند آماده است ولی فرمی برای تنظیم `sub_domain`، `profile_title`، `support_url` و متغیرهای سفارشی هر نماینده در پنل نیست | [api.ts](../../web/src/lib/api.ts#L1727-L1734)، [SecurityPage.tsx](../../web/src/pages/SecurityPage.tsx) | افزودن کارت/دراور تنظیم برندینگ و متغیرهای سفارشی هر ادمین در `SecurityPage` یا `SubscriptionsPage` |
| **P52-9** | **نبود UI برای `RolePolicy`، فیلدهای باقیمانده `AdvancedSubSettings` و `Temp Key`:** فیلدهای `allow_browser_config`، `disable_sub_template`، `url_prefix`، `clients_limit` و دکمه `Generate Temp Key` در UI پنل ندارند | [management.tsx](../../web/src/components/management.tsx#L15-L35)، [sub-engine-panels.tsx](../../web/src/components/sub-engine-panels.tsx)، [SecurityPage.tsx](../../web/src/pages/SecurityPage.tsx) | افزودن کنترل‌های ساختاریافته برای `RolePolicy`، تنظیمات مرورگر/پورتال ساب و تولید کلید موقت یک‌بارمصرف |
| **P52-10** | **جزئیات فرم تنظیمات پنل و پلن‌ها:** هاردکد بودن `reset_strategy: "monthly"` در ساخت Plan Preset، نبود ورودی توکن DNS برای ACME `DNS-01` و چند رشته ترجمه‌نشده در `PanelSettingsPage` | [OperationsPage.tsx](../../web/src/pages/OperationsPage.tsx#L106)، [PanelSettingsPage.tsx](../../web/src/pages/PanelSettingsPage.tsx#L163-L316) | افزودن انتخابگر `reset_strategy` در Preset، تکمیل تنظیمات DNS-01 و ترجمه کامل دکمه‌های `PanelSettingsPage` |
| **P52-11** | **پشتیبانی ناقص پسوندها در لینک‌های قدیمی پاسارگارد:** در `legacy.rs` پسوندهای `outline` و `wireguard` نگاشت نشده‌اند و `LinkOrigin::PasarGuard` فقط به `vless` محدود است؛ `/api/v1/system/migrate` هم همچنان `pasarguard` را رد می‌کند (نیازمند `didvan-migrate` آفلاین) | [legacy.rs](../../crates/didvan-server/src/routes/legacy.rs#L76-L85)، [system.rs](../../crates/didvan-server/src/routes/system.rs#L258-L262) | افزودن نگاشت `outline`/`wireguard` در `legacy.rs` و مستندسازی شفاف یا یکپارچه‌سازی جریان ایمپورت امن پس از تایید پایلوت M1–M4 |

---

## معیارهای پذیرش و تست (Verification Gate)

برای بستن هر ردیف از این سند، وجود صرف UI یا Route کافی نیست؛ شواهد زیر الزامی‌اند:

- **G1 (وبهوک و اعلان):** تست یکپارچه برای امضای `X-Didvan-Signature`، ارسال موفق پس از ۲ خطای `500` از صف پایدار، ارسال دقیقاً یک‌بارهٔ `reached_usage_percent` و `reached_days_left`، ارسال از طریق پروکسی محلی و ارسال با `message_thread_id`.
- **G2 (آمار و Retention):** تست کوئری‌های `counts/{metric}`، `admin/{id}/usage`، `node/usage/outbounds`، `online_stats/{user_id}/ip`، محافظ `MAX_USAGE_BUCKETS` و تست پاکسازی/Rollup خودکار روی دادهٔ ساختگی چندماهه.
- **G3 (سابسکریپشن):** تست Regex و اکشن `block` روی `SubRule`، رندر واقعی همهٔ فرمت‌ها (`base64`, `raw`, `xray`, `singbox`, `clash`, `clash_meta`, `wireguard`, `outline`)، جایگذاری متغیر `{JALALI_EXPIRE_DATE}` و متغیر سفارشی ادمین، فیلتر `applications` بر اساس HWID و اعمال `RoleHWIDSettings`.
- **G4 و G5 (CLI و بکاپ):** تست roundtrip بکاپ و بازیابی `--check` و `--fresh` روی کانتینر/VM خام، تست تقسیم و بازسازی پارت‌های زیر ۵۰MB تلگرام، تست `DRY_RUN=true` روی `mirror.sh` و تست نصب چندنودی `didvan-node --name`.
- **G7 (RBAC و Bulk):** تست ماتریس دسترسی `NONE / OWN / ALL` برای دو نمایندهٔ هم‌زمان، رد ساخت کاربر خارج از `RoleLimits` و `allowed_template_ids`، قطع خودکار کاربران هنگام تعلیق نماینده، تست ریست سالانه (شامل سال کبیسه) و rolling ۳۰ روزه.
- **G6 و G8 (مقیاس و اکوسیستم):** اجرای کل مجموعه آزمون‌های API روی PostgreSQL/TimescaleDB در کنار SQLite، تست امضای `initData` Mini App و تست End-to-End با `didvan-sdk` پایتون.

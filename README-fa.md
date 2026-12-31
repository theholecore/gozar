<div dir="rtl">

# دیدوان (گذر)

[English](README.md)

<p align="center">
  <a href="https://theholecore.github.io/fa/docs/panel/installation"><img src="docs/images/didvan-banner.png" alt="Didvan" width="640"></a>
</p>

<p align="center">
  <a href="https://theholecore.github.io/docs/panel/installation">Documentation</a> ·
  <a href="https://theholecore.github.io/fa/docs/panel/installation">مستندات فارسی</a> ·
  <a href="https://theholecore.github.io/fa/docs/introduction/quick-start">شروع سریع</a> ·
  <a href="https://github.com/theholecore/thehole-tunnel">TheHole Tunnel</a> ·
  <a href="https://github.com/theholecore/gozar/releases/tag/v0.5.1">ریلیز v0.5.1</a>
</p>

## تصاویر پنل

[![کاربران، مسیریابی، پورتال فارسی و ورود دیدوان](docs/images/showcase.png)](https://theholecore.github.io/fa/)

[موتور اشتراک و بار زنده نود](docs/images/screenshot-sub-engine.png) · [کاربران](docs/images/screenshot-users.png) · [مسیریابی](docs/images/screenshot-routing.png) · [پورتال فارسی](docs/images/screenshot-portal-fa.png) · [ورود](docs/images/screenshot-login.png) · [تنظیم تانل](docs/images/screenshot-tunnels.png)

## معرفی

**دیدوان / گذر (`Didvan / Gozar`)** یک کنترل‌پلین خودمیزبان و memory-safe به زبان **Rust** (`axum`، `tokio`، `sqlx` با SQLite WAL) همراه با رابط وب داخلی **React 19 + TypeScript 7 + Vite** است. این پنل برای مدیریت کاربران، سهمیه ترافیک، ناوگان چندنودی، روتینگ و اوت‌باندهای یکپارچه، هاست‌ها، موتور پیشرفته سابسکریپشن، وب‌هوک HMAC و رله اختیاری Cloudflare Worker روی هسته [**thehole / Zurvan**](https://github.com/theholecore/thehole) طراحی شده است.

> **مرز معماری:** دیدوان روی کنترل دسترسی، مدیریت ناوگان، روتینگ، اشتراک و حسابداری تمرکز دارد. فروش، پرداخت و کیف‌پول از طریق Provisioning API، وب‌هوک HMAC و SDK رسمی پایتون متصل می‌شوند.

---

## قابلیت‌های کلیدی (`v0.5.1`)

### موتور اشتراک یکپارچه، بار زنده نود و هدرهای کلاینت‌ها
- **موتور متغیرهای دو‌مرحله‌ای (تو‌در‌تو):** متغیرهای سفارشی (با اولویت ادمین روی سراسری) ابتدا جایگزین می‌شوند و سپس همه متغیرهای داخلی؛ قابل استفاده در ریمارک کانفیگ‌ها، مسیر WebSocket/XHTTP، `profile_title`، `announce`، `support_url`، `announce_url`، هدرهای پاسخ، پورتال عمومی و پیش‌نمایش هاست.
- **بار زنده و منابع نود در اسم کانفیگ‌ها:** پشتیبانی از `{LOAD}` (`🟢 20%` / `🟡 55%` / `🟠 85%` / `🔴 95%`)، `{LOAD_EMOJI}`، `{LOAD_PERCENT}`، `{LOAD_LEVEL}`، `{NODE_FLAG}`، `{NODE_NAME}`، `{NODE_CPU}`، `{NODE_RAM}`، `{NODE_CONNS}`، `{NODE_BW}`، `{NODE_UPTIME}`، نوار مصرف `{USAGE_BAR}` و تاریخ شمسی `{JALALI_EXPIRE_DATE}`.
- **مرتب‌سازی هوشمند و افزودن خودکار:** گزینه‌های `auto_append_load`، `sort_by_load` (مرتب‌سازی از کمترین بار نود) و `node_load_capacity` / `DIDVAN_CONFIG_LOAD_CAPACITY`.
- **هدرهای مدیریتی Happ / Hiddify / v2RayTun / Clash:** پیش‌فرض‌های تک‌کلیک (`hide-settings`، `subscription-always-hwid-enable`، `notification-subs-expire`، `subscription-auto-update-open-enable`، `ping-type`، `routing-enable`، `fallback-url`، `new-domain`، `dns`، `content-disposition`) همراه با درج خطوط `#header: value` در بدنه `raw`، `base64` (پیش از انکد)، `clash`، `clash_meta` و `zurvan`.
- **قوانین User-Agent، فرمت‌ها و HWID:** قوانین ترتیبی مسیریابی/بلاک کلاینت، خروجی **Outline** و **WireGuard**، سیاست سراسری HWID، کاتالوگ اپ‌های پرتال و قالب‌های کامل کلاینت.

### آنالیتیکس، وب‌هوک HMAC و یادآورها
- **آمار و IP آنلاین زنده:** آمار جامع کاربران و منابع نود، مشاهده IPهای آنلاین هر کاربر به تفکیک نود، آمار مصرف و ریست هر ادمین، و تنظیم نگهداری/تجمیع داده‌ها.
- **وب‌هوک ساختاریافته با Outbox ماندگار:** امضای `HMAC-SHA256`، صف ارسال با Retry، پروکسی HTTP/SOCKS5، ارسال به Topicهای تلگرام و یادآور خودکار آستانه حجم و انقضا.

### امنیت، نقش‌های سفارشی، اکوسیستم تلگرام و CLI
- **کنترل دسترسی پیشرفته:** قالب‌های `RolePolicy`، کلیدهای API با محدودیت تعداد درخواست (`request_limit`) و تاریخ انقضا و قابلیت چرخش، عملیات گروهی، پاکسازی خودکار منقضی‌ها و ریست سالانه/دوره‌ای.
- **ورود با Telegram Mini App + ربات و SDK:** احراز هویت HMAC مینی‌اپ متصل به آیدی تلگرام ادمین، ربات مدیریتی مستقل در `companion/didvan-bot/` و کتابخانه رسمی Async پایتون در `sdk/python/didvan_sdk/`.
- **ابزارهای عملیاتی و ۳۰+ متغیر محیطی:** CLIهای `didvan` و `didvan-node`، کلید موقت یک‌بارمصرف، صف دستور ریموت نود، بکاپ چندتکه تلگرام (`DIDVAN_BACKUP_SPLIT_MB`)، بسته شبکه‌های تحریمی (`packaging/iran-sanction/`) و مرجع کامل متغیرهای محیطی در [docs/configuration-env.md](docs/configuration-env.md).

---

## ساخت و راستی‌آزمایی

<div dir="ltr">

```bash
pnpm --dir web install --frozen-lockfile
pnpm --dir web run build
cargo build --workspace --locked --release
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

</div>

---

## مستندات و نقشه راه

| سند | توضیح |
| :--- | :--- |
| [https://theholecore.github.io/fa/](https://theholecore.github.io/fa/) | وب‌سایت رسمی مستندات دوزبانه (GitHub Pages) |
| [docs/subscription-engine.md](docs/subscription-engine.md) | موتور اشتراک، متغیرهای `{LOAD}`، متغیرهای تو‌در‌تو و هدرهای Happ/Hiddify |
| [docs/configuration-env.md](docs/configuration-env.md) | مرجع کامل ۳۰+ متغیر محیطی کنترلر و ایجنت |
| [docs/api-reference.md](docs/api-reference.md) | مستندات REST، Provisioning، آنالیتیکس، وب‌هوک، RBAC و Mini App |
| [docs/getting-started.md](docs/getting-started.md) | نصب از آرشیو ریلیز، Docker/RustOps، CLI و راه‌اندازی اولیه |
| [docs/split-ip-fa.md](docs/split-ip-fa.md) و [docs/split-ip.md](docs/split-ip.md) | راهنمای Split-IP با XHTTP، TLS و REALITY |
| [docs/roadmap/README.md](docs/roadmap/README.md) | نقشه راه مهندسی و [ماتریس امکانات PasarGuard](docs/roadmap/00-pasarguard-feature-gaps.md) |
| [RUSTOPS.md](RUSTOPS.md) و [RELEASE.md](RELEASE.md) | استقرار RustOps، دفتر کل managed، بکاپ و بازیابی |

---

## امنیت و لایسنس

- گزارش آسیب‌پذیری‌های امنیتی از طریق [GitHub Security Advisories](https://github.com/theholecore/gozar/security/advisories/new) ([SECURITY.md](SECURITY.md)).
- منتشرشده تحت لایسنس **GNU Affero General Public License v3.0 (AGPL-3.0)** ([LICENSE](LICENSE)).

</div>

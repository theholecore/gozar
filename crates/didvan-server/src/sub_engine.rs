use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use base64::Engine;
use chrono::{Datelike, Utc};
use didvan_shared::{
    AdminSubBranding, AdvancedSubSettings, CustomVariableEntry, InboundRecord, NodeRecord,
    SubRuleConfig, SubscriptionProfile, UserInboundBinding,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::state::AppState;

const CANONICAL_INLINE_HEADERS: &[&str] = &[
    "profile-title",
    "profile-update-interval",
    "subscription-userinfo",
    "support-url",
    "profile-web-page-url",
    "announce",
    "announce-url",
];

const TRANSPORT_ONLY_HEADERS: &[&str] = &[
    "content-type",
    "cache-control",
    "content-length",
    "set-cookie",
    "vary",
    "retry-after",
    "date",
    "server",
    "connection",
    "transfer-encoding",
];

#[derive(Debug, Clone, Default)]
pub struct NodeLoadInfo {
    pub node_name: String,
    pub country_code: String,
    pub flag_emoji: String,
    pub load_percent: Option<u8>,
    pub cpu_percent: Option<f32>,
    pub ram_percent: Option<u8>,
    pub active_connections: Option<usize>,
    pub online_users: Option<usize>,
    pub bandwidth_bps: Option<u64>,
    pub uptime_secs: Option<u64>,
}

impl NodeLoadInfo {
    pub fn load_emoji(&self) -> &'static str {
        match self.load_percent {
            None => "",
            Some(p) if p < 40 => "🟢",
            Some(p) if p < 70 => "🟡",
            Some(p) if p < 90 => "🟠",
            Some(_) => "🔴",
        }
    }

    pub fn load_level(&self) -> &'static str {
        match self.load_percent {
            None => "",
            Some(p) if p < 40 => "free",
            Some(p) if p < 70 => "normal",
            Some(p) if p < 90 => "busy",
            Some(_) => "full",
        }
    }

    pub fn load_percent_str(&self) -> String {
        self.load_percent
            .map_or_else(String::new, |p| format!("{p}%"))
    }

    pub fn load_display(&self) -> String {
        self.load_percent
            .map_or_else(String::new, |p| format!("{} {p}%", self.load_emoji()))
    }
}

#[derive(Debug)]
pub struct SubVarContext<'a> {
    pub sub: &'a SubscriptionProfile,
    pub effective_status: &'a str,
    pub note: &'a str,
    pub reset_strategy: &'a str,
    pub sub_url: &'a str,
    pub device_limit: i32,
    pub registered_devices: u32,
    pub online_ips: usize,
    pub admin_username: &'a str,
    pub profile_title: &'a str,
    pub support_url: &'a str,
    pub server_ip: &'a str,
    pub host: &'a str,
    pub port: Option<u16>,
    pub inbound_tag: &'a str,
    pub protocol: &'a str,
    pub transport: &'a str,
    pub security: &'a str,
    pub sni: &'a str,
    pub node_load: Option<&'a NodeLoadInfo>,
    pub global_vars: &'a [CustomVariableEntry],
    pub admin_vars: &'a [CustomVariableEntry],
}

pub fn country_code_to_flag(code: &str) -> String {
    let trimmed = code.trim().to_ascii_uppercase();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 2 || !bytes[0].is_ascii_uppercase() || !bytes[1].is_ascii_uppercase() {
        return String::new();
    }
    let first = char::from_u32(0x1F1E6 + u32::from(bytes[0] - b'A'));
    let second = char::from_u32(0x1F1E6 + u32::from(bytes[1] - b'A'));
    match (first, second) {
        (Some(a), Some(b)) => format!("{a}{b}"),
        _ => String::new(),
    }
}

pub fn compute_node_load_map(
    state: &AppState,
    nodes: &[NodeRecord],
    capacity: u32,
) -> BTreeMap<Uuid, NodeLoadInfo> {
    let now = Instant::now();
    let cap = f64::from(capacity.max(10));
    let mut map = BTreeMap::new();
    for node in nodes {
        let country_code = node
            .country_code
            .as_deref()
            .map_or("", str::trim)
            .to_ascii_uppercase();
        let flag_emoji = country_code_to_flag(&country_code);
        let mut info = NodeLoadInfo {
            node_name: node.name.clone(),
            country_code,
            flag_emoji,
            ..NodeLoadInfo::default()
        };
        if let Some(entry) = state.node_realtime_stats.get(&node.id) {
            let (ts, rt) = entry.value();
            if now.duration_since(*ts) <= Duration::from_secs(60) {
                let conn_pct = ((rt.active_connections as f64 / cap) * 100.0).clamp(0.0, 100.0);
                let cpu_pct = f64::from(rt.cpu_percent).clamp(0.0, 100.0);
                let ram_pct_opt = if rt.mem_total_bytes > 0 {
                    let pct = ((rt.mem_used_bytes as f64 / rt.mem_total_bytes as f64) * 100.0)
                        .clamp(0.0, 100.0);
                    Some(pct.round() as u8)
                } else {
                    None
                };
                let ram_pct = ram_pct_opt.map_or(0.0, f64::from);
                let combined = conn_pct.max(cpu_pct).max(ram_pct).round().clamp(0.0, 100.0) as u8;
                info.load_percent = Some(combined);
                info.cpu_percent = Some(rt.cpu_percent.clamp(0.0, 100.0));
                info.ram_percent = ram_pct_opt;
                info.active_connections = Some(rt.active_connections);
                info.online_users = Some(rt.online_users);
                info.bandwidth_bps = Some(rt.rx_bps.saturating_add(rt.tx_bps));
                info.uptime_secs = Some(rt.uptime_secs);
            }
        }
        map.insert(node.id, info);
    }
    map
}

pub fn gregorian_to_jalali(gy: i32, gm: u32, gd: u32) -> (i32, u32, u32) {
    let g_d_m: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let gy2 = if gm > 2 { gy + 1 } else { gy };
    let mut days = 355_666
        + (365 * gy)
        + ((gy2 + 3) / 4)
        - ((gy2 + 99) / 100)
        + ((gy2 + 399) / 400)
        + gd as i32
        + g_d_m[(gm.saturating_sub(1).min(11)) as usize];
    let mut jy = -1595 + (33 * (days / 12053));
    days %= 12053;
    jy += 4 * (days / 1461);
    days %= 1461;
    if days > 365 {
        jy += (days - 1) / 365;
        days = (days - 1) % 365;
    }
    let (jm, jd) = if days < 186 {
        (1 + days / 31, 1 + (days % 31))
    } else {
        (7 + (days - 186) / 30, 1 + ((days - 186) % 30))
    };
    (jy, u32::try_from(jm).unwrap_or(1), u32::try_from(jd).unwrap_or(1))
}

fn format_bytes_human(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 B".to_owned();
    }
    let b = bytes as f64;
    if b >= 1_073_741_824.0 {
        format!("{:.2} GB", b / 1_073_741_824.0)
    } else if b >= 1_048_576.0 {
        format!("{:.1} MB", b / 1_048_576.0)
    } else if b >= 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn format_bps_human(bps: u64) -> String {
    let f = bps as f64;
    if f >= 1_000_000_000.0 {
        format!("{:.1} Gbps", f / 1_000_000_000.0)
    } else if f >= 1_000_000.0 {
        format!("{:.1} Mbps", f / 1_000_000.0)
    } else if f >= 1_000.0 {
        format!("{:.0} Kbps", f / 1_000.0)
    } else {
        format!("{bps} bps")
    }
}

fn format_uptime_human(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

fn build_usage_bar(pct: u8) -> String {
    let filled = usize::from(pct.min(100) / 10);
    let empty = 10_usize.saturating_sub(filled);
    format!("{}{}", "█".repeat(filled), "░".repeat(empty))
}

fn status_display(status: &str) -> (&'static str, &'static str) {
    match status {
        "active" => ("Active", "🟢"),
        "on_hold" => ("On Hold", "⏸️"),
        "limited" => ("Limited", "🟠"),
        "expired" => ("Expired", "⌛"),
        _ => ("Disabled", "🔴"),
    }
}

#[allow(clippy::too_many_lines)]
pub fn render_variables(input: &str, ctx: &SubVarContext<'_>) -> String {
    if !input.contains('{') {
        return input.to_owned();
    }
    let mut out = input.to_owned();

    let mut custom_map: BTreeMap<&str, &str> = BTreeMap::new();
    for item in ctx.global_vars {
        custom_map.insert(item.key.as_str(), item.value.as_str());
    }
    for item in ctx.admin_vars {
        custom_map.insert(item.key.as_str(), item.value.as_str());
    }
    if !custom_map.is_empty() {
        for _ in 0..2 {
            let before = out.clone();
            for (k, v) in &custom_map {
                let token = format!("{{{k}}}");
                if out.contains(&token) {
                    out = out.replace(&token, v);
                }
            }
            if out == before || !out.contains('{') {
                break;
            }
        }
    }

    if !out.contains('{') {
        return out;
    }

    let sub = ctx.sub;
    let data_usage = format_bytes_human(sub.traffic_used_bytes);
    let data_limit = if sub.traffic_limit_bytes <= 0 {
        "Unlimited".to_owned()
    } else {
        format_bytes_human(sub.traffic_limit_bytes)
    };
    let data_left = if sub.traffic_limit_bytes <= 0 {
        "Unlimited".to_owned()
    } else {
        format_bytes_human(
            sub.traffic_limit_bytes
                .saturating_sub(sub.traffic_used_bytes)
                .max(0),
        )
    };
    let usage_pct_num: u8 = if sub.traffic_limit_bytes > 0 {
        let used = u128::try_from(sub.traffic_used_bytes.max(0)).unwrap_or(0);
        let lim = u128::try_from(sub.traffic_limit_bytes).unwrap_or(1);
        u8::try_from((used.saturating_mul(100) / lim).min(100)).unwrap_or(100)
    } else {
        0
    };
    let usage_pct = format!("{usage_pct_num}%");
    let left_pct = if sub.traffic_limit_bytes > 0 {
        format!("{}%", 100_u8.saturating_sub(usage_pct_num))
    } else {
        "100%".to_owned()
    };
    let usage_bar = build_usage_bar(usage_pct_num);

    let now = Utc::now();
    let (j_year, j_month, j_day) = gregorian_to_jalali(now.year(), now.month(), now.day());
    let now_date = now.format("%Y-%m-%d").to_string();
    let now_jalali = format!("{j_year:04}/{j_month:02}/{j_day:02}");
    let created_date = sub.created_at.format("%Y-%m-%d").to_string();

    let (expire_date, expire_time, jalali_date, jalali_time, days_left, hours_left, time_left) =
        match sub.expire_at {
            Some(dt) => {
                let (jy, jm, jd) = gregorian_to_jalali(dt.year(), dt.month(), dt.day());
                let rem = dt.signed_duration_since(now).num_seconds().max(0);
                let days = rem / 86_400;
                let total_hours = rem / 3600;
                let rem_hours = (rem % 86_400) / 3600;
                (
                    dt.format("%Y-%m-%d").to_string(),
                    dt.format("%Y-%m-%d %H:%M").to_string(),
                    format!("{jy:04}/{jm:02}/{jd:02}"),
                    format!("{jy:04}/{jm:02}/{jd:02} {}", dt.format("%H:%M")),
                    days.to_string(),
                    total_hours.to_string(),
                    format!("{days}d {rem_hours}h"),
                )
            }
            None => (
                "Never".to_owned(),
                "Never".to_owned(),
                "نامحدود".to_owned(),
                "نامحدود".to_owned(),
                "Unlimited".to_owned(),
                "Unlimited".to_owned(),
                "Unlimited".to_owned(),
            ),
        };

    let (status_text, status_emoji) = status_display(ctx.effective_status);
    let email = sub.email.as_deref().unwrap_or("");
    let ip_limit = if sub.ip_limit <= 0 {
        "Unlimited".to_owned()
    } else {
        sub.ip_limit.to_string()
    };
    let device_limit = if ctx.device_limit <= 0 {
        "Unlimited".to_owned()
    } else {
        ctx.device_limit.to_string()
    };
    let registered_devices = ctx.registered_devices.to_string();
    let online_ips = ctx.online_ips.to_string();
    let port_str = ctx.port.map_or_else(String::new, |p| p.to_string());

    let (
        load_display,
        load_emoji,
        load_percent,
        load_level,
        node_name,
        node_country,
        node_flag,
        node_cpu,
        node_ram,
        node_conns,
        node_online,
        node_bw,
        node_uptime,
    ) = match ctx.node_load {
        Some(n) => (
            n.load_display(),
            n.load_emoji().to_owned(),
            n.load_percent_str(),
            n.load_level().to_owned(),
            n.node_name.clone(),
            n.country_code.clone(),
            n.flag_emoji.clone(),
            n.cpu_percent
                .map_or_else(String::new, |c| format!("{}%", c.round() as u8)),
            n.ram_percent
                .map_or_else(String::new, |r| format!("{r}%")),
            n.active_connections
                .map_or_else(String::new, |c| c.to_string()),
            n.online_users
                .map_or_else(String::new, |u| u.to_string()),
            n.bandwidth_bps.map_or_else(String::new, format_bps_human),
            n.uptime_secs.map_or_else(String::new, format_uptime_human),
        ),
        None => (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ),
    };

    let replacements: &[(&str, &str)] = &[
        ("{USERNAME}", &sub.username),
        ("{EMAIL}", email),
        ("{NOTE}", ctx.note),
        ("{STATUS}", ctx.effective_status),
        ("{STATUS_TEXT}", status_text),
        ("{STATUS_EMOJI}", status_emoji),
        ("{SUB_TOKEN}", &sub.sub_token),
        ("{SUB_URL}", ctx.sub_url),
        ("{RESET_STRATEGY}", ctx.reset_strategy),
        ("{IP_LIMIT}", &ip_limit),
        ("{DEVICE_LIMIT}", &device_limit),
        ("{REGISTERED_DEVICES}", &registered_devices),
        ("{ONLINE_IPS}", &online_ips),
        ("{DATA_USAGE}", &data_usage),
        ("{USED_TRAFFIC}", &data_usage),
        ("{DATA_LIMIT}", &data_limit),
        ("{DATA_LEFT}", &data_left),
        ("{USAGE_PERCENTAGE}", &usage_pct),
        ("{LEFT_PERCENTAGE}", &left_pct),
        ("{USAGE_BAR}", &usage_bar),
        ("{EXPIRE_DATE}", &expire_date),
        ("{EXPIRE_TIME}", &expire_time),
        ("{JALALI_EXPIRE_DATE}", &jalali_date),
        ("{JALALI_EXPIRE_TIME}", &jalali_time),
        ("{DAYS_LEFT}", &days_left),
        ("{HOURS_LEFT}", &hours_left),
        ("{TIME_LEFT}", &time_left),
        ("{CREATED_DATE}", &created_date),
        ("{NOW_DATE}", &now_date),
        ("{NOW_JALALI}", &now_jalali),
        ("{SERVER_IP}", ctx.server_ip),
        ("{HOST}", ctx.host),
        ("{PORT}", &port_str),
        ("{INBOUND_TAG}", ctx.inbound_tag),
        ("{PROTOCOL}", ctx.protocol),
        ("{TRANSPORT}", ctx.transport),
        ("{SECURITY}", ctx.security),
        ("{SNI}", ctx.sni),
        ("{ADMIN_USERNAME}", ctx.admin_username),
        ("{PROFILE_TITLE}", ctx.profile_title),
        ("{SUPPORT_URL}", ctx.support_url),
        ("{LOAD}", &load_display),
        ("{LOAD_EMOJI}", &load_emoji),
        ("{LOAD_PERCENT}", &load_percent),
        ("{LOAD_LEVEL}", &load_level),
        ("{NODE_NAME}", &node_name),
        ("{NODE_COUNTRY}", &node_country),
        ("{NODE_FLAG}", &node_flag),
        ("{NODE_CPU}", &node_cpu),
        ("{NODE_RAM}", &node_ram),
        ("{NODE_CONNS}", &node_conns),
        ("{NODE_ONLINE}", &node_online),
        ("{NODE_BW}", &node_bw),
        ("{NODE_UPTIME}", &node_uptime),
    ];

    for (k, v) in replacements {
        if out.contains(k) {
            out = out.replace(k, v);
        }
    }
    out
}

fn collapse_remark_whitespace(raw: &str) -> String {
    let mut result = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.trim().chars() {
        if ch == ' ' {
            if !prev_space {
                result.push(' ');
                prev_space = true;
            }
        } else {
            result.push(ch);
            prev_space = false;
        }
    }
    result
}

#[allow(clippy::too_many_lines)]
pub fn render_inbound_fields(
    ib: &mut InboundRecord,
    base_ctx: &SubVarContext<'_>,
    load_map: &BTreeMap<Uuid, NodeLoadInfo>,
    auto_append_load: bool,
    default_host: &str,
) {
    let mut tr = serde_json::from_str::<Value>(&ib.transport_json)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let mut tls = serde_json::from_str::<Value>(&ib.tls_json)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));

    let transport = tr
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("tcp")
        .to_owned();
    let security = tls.get("security").and_then(Value::as_str).map_or_else(
        || {
            if tls.get("public_key").is_some() {
                "reality".to_owned()
            } else if tls.get("enabled").and_then(Value::as_bool).unwrap_or(false) {
                "tls".to_owned()
            } else {
                "none".to_owned()
            }
        },
        ToOwned::to_owned,
    );
    let sni = tls
        .get("server_name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            tls.get("server_names")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })
        .unwrap_or_default();
    let host_val = ib
        .share_host_override
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_host)
        .to_owned();
    let node_load = load_map.get(&ib.node_id);

    let ctx = SubVarContext {
        host: &host_val,
        port: Some(ib.port),
        inbound_tag: &ib.tag,
        protocol: &ib.protocol,
        transport: &transport,
        security: &security,
        sni: &sni,
        node_load,
        ..*base_ctx
    };

    let raw_remark = ib.remark.clone();
    let had_load_placeholder = raw_remark.contains("{LOAD") || raw_remark.contains("{NODE_");
    let mut rendered_remark = if raw_remark.is_empty() {
        String::new()
    } else {
        render_variables(&raw_remark, &ctx)
    };
    if had_load_placeholder {
        rendered_remark = collapse_remark_whitespace(&rendered_remark);
    }
    if auto_append_load
        && !raw_remark.contains("{LOAD")
        && let Some(info) = node_load
        && info.load_percent.is_some()
    {
        let base_label = if rendered_remark.trim().is_empty() {
            ib.tag.clone()
        } else {
            rendered_remark
        };
        rendered_remark = format!("{base_label} {}", info.load_display());
    }
    ib.remark = rendered_remark;

    if let Some(override_host) = ib.share_host_override.as_deref()
        && override_host.contains('{')
    {
        ib.share_host_override = Some(render_variables(override_host, &ctx));
    }

    let mut tr_changed = false;
    for key in ["path", "host", "service_name"] {
        if let Some(val) = tr.get(key).and_then(Value::as_str)
            && val.contains('{')
        {
            tr[key] = json!(render_variables(val, &ctx));
            tr_changed = true;
        }
    }
    if tr_changed {
        ib.transport_json = tr.to_string();
    }

    let mut tls_changed = false;
    if let Some(val) = tls.get("server_name").and_then(Value::as_str)
        && val.contains('{')
    {
        let rendered = render_variables(val, &ctx);
        tls["server_name"] = json!(rendered.clone());
        if tls.get("server_names").is_some() {
            tls["server_names"] = json!([rendered]);
        }
        tls_changed = true;
    }
    if tls_changed {
        ib.tls_json = tls.to_string();
    }
}

pub fn sort_inbounds_by_load(
    inbounds: &mut [InboundRecord],
    load_map: &BTreeMap<Uuid, NodeLoadInfo>,
) {
    inbounds.sort_by_key(|ib| {
        let load = load_map
            .get(&ib.node_id)
            .and_then(|n| n.load_percent)
            .unwrap_or(101);
        (load, ib.sub_sort_order)
    });
    for (idx, ib) in inbounds.iter_mut().enumerate() {
        ib.sub_sort_order = i32::try_from(idx).unwrap_or(i32::MAX);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn interpolate_sub_variables(
    input: &str,
    sub: &SubscriptionProfile,
    profile_title: &str,
    admin_username: &str,
    server_ip: &str,
    protocol: &str,
    transport: &str,
    global_vars: &[CustomVariableEntry],
    admin_vars: &[CustomVariableEntry],
) -> String {
    let ctx = SubVarContext {
        sub,
        effective_status: &sub.status,
        note: "",
        reset_strategy: "none",
        sub_url: "",
        device_limit: 0,
        registered_devices: 0,
        online_ips: 0,
        admin_username,
        profile_title,
        support_url: "",
        server_ip,
        host: server_ip,
        port: None,
        inbound_tag: "",
        protocol,
        transport,
        security: "",
        sni: "",
        node_load: None,
        global_vars,
        admin_vars,
    };
    render_variables(input, &ctx)
}

pub fn ua_matches_pattern(ua: &str, pattern: &str) -> bool {
    let ua_low = ua.to_ascii_lowercase();
    for branch in pattern.split('|') {
        let p = branch.trim().to_ascii_lowercase();
        if p.is_empty() {
            continue;
        }
        if p == "*" {
            return true;
        }
        let parts: Vec<&str> = p.split('*').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return true;
        }
        let mut cursor = 0_usize;
        let mut matched = true;
        for part in parts {
            if let Some(found) = ua_low[cursor..].find(part) {
                cursor += found + part.len();
            } else {
                matched = false;
                break;
            }
        }
        if matched {
            return true;
        }
    }
    false
}

pub fn match_sub_rule<'a>(
    ua: &str,
    rules: &'a [SubRuleConfig],
) -> Option<&'a SubRuleConfig> {
    rules.iter().find(|r| ua_matches_pattern(ua, &r.pattern))
}

pub fn is_manual_format_enabled(settings: &AdvancedSubSettings, format: &str) -> bool {
    let m = &settings.manual_sub_request;
    match format {
        "raw" => m.raw,
        "base64" => m.base64,
        "xray" => m.xray,
        "wireguard" => m.wireguard,
        "singbox" => m.singbox,
        "clash" => m.clash,
        "clash_meta" => m.clash_meta,
        "outline" => m.outline,
        "zurvan" => m.zurvan,
        _ => true,
    }
}

pub fn render_outline_payload(
    host: &str,
    sub: &SubscriptionProfile,
    inbounds: &[InboundRecord],
    bindings: &[UserInboundBinding],
) -> Option<String> {
    let ss = inbounds.iter().find(|ib| {
        ib.is_enabled
            && crate::config_gen::normalize_zurvan_protocol(&ib.protocol) == "shadowsocks"
            && crate::config_gen::is_user_allowed_on_inbound(ib, sub.id, bindings)
    })?;
    let settings: Value = serde_json::from_str(&ss.settings_json).unwrap_or(Value::Null);
    let method = settings
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("chacha20-ietf-poly1305");
    let server = ss
        .share_host_override
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(host);
    let doc = json!({
        "server": server,
        "server_port": ss.port,
        "password": sub.sub_token,
        "method": method,
    });
    serde_json::to_string_pretty(&doc).ok()
}

pub fn render_wireguard_payload(
    host: &str,
    sub: &SubscriptionProfile,
    inbounds: &[InboundRecord],
    bindings: &[UserInboundBinding],
) -> Option<String> {
    let wg = inbounds.iter().find(|ib| {
        ib.is_enabled
            && crate::config_gen::normalize_zurvan_protocol(&ib.protocol) == "wire-guard"
            && crate::config_gen::is_user_allowed_on_inbound(ib, sub.id, bindings)
    })?;
    let settings: Value = serde_json::from_str(&wg.settings_json).unwrap_or(Value::Null);
    let server_pub = settings
        .get("public_key")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            settings
                .get("private_key")
                .and_then(Value::as_str)
                .and_then(crate::wg::derive_wg_server_public_key)
        })
        .unwrap_or_default();
    let server = wg
        .share_host_override
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(host);
    let peer = crate::wg::derive_wg_client_profile(sub.id, &sub.sub_token, &wg.tag);
    Some(format!(
        "[Interface]\nPrivateKey = {}\nAddress = {}, {}\nDNS = 1.1.1.1\nMTU = 1280\n\n[Peer]\nPublicKey = {server_pub}\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = {server}:{}\nPersistentKeepalive = 25\n",
        peer.private_key, peer.address_v4, peer.address_v6, wg.port
    ))
}

fn build_inline_header_block(headers: &BTreeMap<String, String>) -> String {
    let mut lines = Vec::new();
    for key in CANONICAL_INLINE_HEADERS {
        if let Some(val) = headers.get(*key)
            && !val.trim().is_empty()
        {
            lines.push(format!("#{key}: {val}"));
        }
    }
    for (key, val) in headers {
        if CANONICAL_INLINE_HEADERS.contains(&key.as_str())
            || TRANSPORT_ONLY_HEADERS.contains(&key.as_str())
            || val.trim().is_empty()
        {
            continue;
        }
        lines.push(format!("#{key}: {val}"));
    }
    lines.join("\n")
}

pub fn apply_header_placement(
    placement: &str,
    format: &str,
    body: String,
    headers: &BTreeMap<String, String>,
) -> String {
    if placement == "header"
        || !matches!(format, "raw" | "base64" | "clash" | "clash_meta" | "zurvan")
    {
        return body;
    }
    let block = build_inline_header_block(headers);
    if block.is_empty() {
        return body;
    }
    if format == "base64" {
        let Ok(decoded_bytes) = base64::engine::general_purpose::STANDARD.decode(body.as_bytes())
        else {
            return body;
        };
        let Ok(decoded) = String::from_utf8(decoded_bytes) else {
            return body;
        };
        let wrapped = if placement == "body_end" {
            format!("{decoded}\n{block}\n")
        } else {
            format!("{block}\n{decoded}")
        };
        return base64::engine::general_purpose::STANDARD.encode(wrapped.as_bytes());
    }
    if placement == "body_end" {
        format!("{body}\n{block}\n")
    } else {
        format!("{block}\n{body}")
    }
}

pub fn load_custom_sub_html(branding: Option<&AdminSubBranding>) -> Option<String> {
    let dir = std::env::var("DIDVAN_CUSTOM_SUB_TEMPLATE_DIR").ok()?;
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let file_name = branding
        .map(|b| b.sub_template.trim())
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains(".."))
        .unwrap_or("index.html");
    let path = std::path::Path::new(trimmed).join(file_name);
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample_sub() -> SubscriptionProfile {
        SubscriptionProfile {
            id: Uuid::new_v4(),
            username: "ali".into(),
            email: Some("ali@example.com".into()),
            status: "active".into(),
            sub_token: "tok123".into(),
            traffic_limit_bytes: 10 * 1_073_741_824,
            traffic_used_bytes: 2 * 1_073_741_824,
            expire_at: Utc.with_ymd_and_hms(2026, 3, 21, 14, 30, 0).single(),
            ip_limit: 2,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn jalali_conversion_matches_known_dates() {
        assert_eq!(gregorian_to_jalali(2026, 3, 21), (1405, 1, 1));
        assert_eq!(gregorian_to_jalali(2026, 12, 31), (1405, 10, 10));
    }

    #[test]
    fn country_code_flag_renders_iso2_emojis() {
        assert_eq!(country_code_to_flag("de"), "🇩🇪");
        assert_eq!(country_code_to_flag("IR"), "🇮🇷");
        assert_eq!(country_code_to_flag(""), "");
        assert_eq!(country_code_to_flag("GER"), "");
    }

    #[test]
    fn ua_pattern_matcher_handles_alternation_and_wildcards() {
        assert!(ua_matches_pattern("ClashMeta/1.19", "clash*|mihomo*"));
        assert!(ua_matches_pattern("Happ/2.3.1", "v2ray|happ"));
        assert!(!ua_matches_pattern("curl/8.5", "clash*|mihomo*"));
    }

    #[test]
    fn variable_interpolation_supports_nested_custom_vars_and_node_load() {
        let sub = sample_sub();
        let global = vec![
            CustomVariableEntry {
                key: "BRAND".into(),
                value: "DidvanNet".into(),
            },
            CustomVariableEntry {
                key: "BANNER".into(),
                value: "{BRAND} | {ADMIN_USERNAME} | {JALALI_EXPIRE_DATE}".into(),
            },
        ];
        let admin = vec![CustomVariableEntry {
            key: "BRAND".into(),
            value: "ResellerVIP".into(),
        }];
        let node_load = NodeLoadInfo {
            node_name: "de-edge-1".into(),
            country_code: "DE".into(),
            flag_emoji: "🇩🇪".into(),
            load_percent: Some(25),
            cpu_percent: Some(18.4),
            ram_percent: Some(42),
            active_connections: Some(250),
            online_users: Some(90),
            bandwidth_bps: Some(125_000_000),
            uptime_secs: Some(90_000),
        };
        let ctx = SubVarContext {
            sub: &sub,
            effective_status: "active",
            note: "VIP",
            reset_strategy: "month",
            sub_url: "https://sub.example.com/sub/tok123",
            device_limit: 3,
            registered_devices: 1,
            online_ips: 2,
            admin_username: "dealer1",
            profile_title: "MySub",
            support_url: "https://t.me/help",
            server_ip: "1.2.3.4",
            host: "edge.example.com",
            port: Some(443),
            inbound_tag: "vless-in",
            protocol: "vless",
            transport: "ws",
            security: "tls",
            sni: "sni.example.com",
            node_load: Some(&node_load),
            global_vars: &global,
            admin_vars: &admin,
        };
        let rendered = render_variables(
            "{NODE_FLAG} {NODE_NAME} {LOAD} | {BANNER} | {USAGE_BAR} {USAGE_PERCENTAGE} | CPU:{NODE_CPU} RAM:{NODE_RAM} BW:{NODE_BW}",
            &ctx,
        );
        assert_eq!(
            rendered,
            "🇩🇪 de-edge-1 🟢 25% | ResellerVIP | dealer1 | 1405/01/01 | ██░░░░░░░░ 20% | CPU:18% RAM:42% BW:125.0 Mbps"
        );
    }

    #[test]
    fn node_load_thresholds_and_empty_cleanup_work() {
        let mk = |p: Option<u8>| NodeLoadInfo {
            load_percent: p,
            ..NodeLoadInfo::default()
        };
        assert_eq!(mk(None).load_display(), "");
        assert_eq!(mk(Some(15)).load_display(), "🟢 15%");
        assert_eq!(mk(Some(55)).load_display(), "🟡 55%");
        assert_eq!(mk(Some(80)).load_display(), "🟠 80%");
        assert_eq!(mk(Some(95)).load_display(), "🔴 95%");
        assert_eq!(mk(Some(95)).load_level(), "full");
        assert_eq!(collapse_remark_whitespace("DE Server   | VLESS "), "DE Server | VLESS");
    }

    #[test]
    fn header_placement_emits_happ_headers_for_raw_and_base64() {
        let mut headers = BTreeMap::new();
        headers.insert("content-type".into(), "text/plain; charset=utf-8".into());
        headers.insert("profile-title".into(), "base64:VGVzdA==".into());
        headers.insert("hide-settings".into(), "1".into());
        headers.insert("fallback-url".into(), "https://backup.example.com/sub/tok".into());
        headers.insert("notification-subs-expire".into(), "1".into());

        let raw_out = apply_header_placement(
            "body_start",
            "raw",
            "vless://demo".into(),
            &headers,
        );
        assert!(raw_out.contains("#profile-title: base64:VGVzdA=="));
        assert!(raw_out.contains("#hide-settings: 1"));
        assert!(raw_out.contains("#fallback-url: https://backup.example.com/sub/tok"));
        assert!(raw_out.contains("#notification-subs-expire: 1"));
        assert!(!raw_out.contains("#content-type:"));
        assert!(raw_out.ends_with("vless://demo"));

        let b64_in = base64::engine::general_purpose::STANDARD.encode("vless://demo");
        let b64_out = apply_header_placement("body_start", "base64", b64_in, &headers);
        let decoded = String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(b64_out.as_bytes())
                .unwrap_or_default(),
        )
        .unwrap_or_default();
        assert!(decoded.contains("#hide-settings: 1"));
        assert!(decoded.ends_with("vless://demo"));
    }
}

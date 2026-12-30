use std::collections::BTreeMap;

use chrono::{Datelike, Utc};
use didvan_shared::{
    AdminSubBranding, AdvancedSubSettings, InboundRecord, SubRuleConfig, SubscriptionProfile,
    UserInboundBinding,
};
use serde_json::{Value, json};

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

pub fn interpolate_sub_variables(
    input: &str,
    sub: &SubscriptionProfile,
    profile_title: &str,
    admin_username: &str,
    server_ip: &str,
    protocol: &str,
    transport: &str,
    global_vars: &[didvan_shared::CustomVariableEntry],
    admin_vars: &[didvan_shared::CustomVariableEntry],
) -> String {
    let mut out = input.to_owned();
    let data_limit_str = if sub.traffic_limit_bytes <= 0 {
        "Unlimited".to_owned()
    } else {
        format_bytes_human(sub.traffic_limit_bytes)
    };
    let data_left_str = if sub.traffic_limit_bytes <= 0 {
        "Unlimited".to_owned()
    } else {
        format_bytes_human(sub.traffic_limit_bytes.saturating_sub(sub.traffic_used_bytes))
    };
    let usage_pct = if sub.traffic_limit_bytes > 0 {
        let used = u128::try_from(sub.traffic_used_bytes.max(0)).unwrap_or(0);
        let lim = u128::try_from(sub.traffic_limit_bytes).unwrap_or(1);
        format!("{}%", used.saturating_mul(100) / lim)
    } else {
        "0%".to_owned()
    };
    let (expire_str, jalali_str, days_left_str, time_left_str) = match sub.expire_at {
        Some(dt) => {
            let (jy, jm, jd) = gregorian_to_jalali(dt.year(), dt.month(), dt.day());
            let rem = dt.signed_duration_since(Utc::now()).num_seconds().max(0);
            let days = rem / 86_400;
            let hours = (rem % 86_400) / 3600;
            (
                dt.format("%Y-%m-%d").to_string(),
                format!("{jy:04}/{jm:02}/{jd:02}"),
                days.to_string(),
                format!("{days}d {hours}h"),
            )
        }
        None => (
            "Never".to_owned(),
            "نامحدود".to_owned(),
            "Unlimited".to_owned(),
            "Unlimited".to_owned(),
        ),
    };
    let status_marker = match sub.status.as_str() {
        "active" => "ACTIVE",
        "on_hold" => "HOLD",
        "limited" => "LIMITED",
        "expired" => "EXPIRED",
        _ => "DISABLED",
    };

    for item in global_vars.iter().chain(admin_vars.iter()) {
        out = out.replace(&format!("{{{}}}", item.key), &item.value);
    }

    let replacements: &[(&str, &str)] = &[
        ("{USERNAME}", &sub.username),
        ("{DATA_USAGE}", &format_bytes_human(sub.traffic_used_bytes)),
        ("{DATA_LIMIT}", &data_limit_str),
        ("{DATA_LEFT}", &data_left_str),
        ("{USAGE_PERCENTAGE}", &usage_pct),
        ("{EXPIRE_DATE}", &expire_str),
        ("{JALALI_EXPIRE_DATE}", &jalali_str),
        ("{DAYS_LEFT}", &days_left_str),
        ("{TIME_LEFT}", &time_left_str),
        ("{STATUS_EMOJI}", status_marker),
        ("{ADMIN_USERNAME}", admin_username),
        ("{PROFILE_TITLE}", profile_title),
        ("{SERVER_IP}", server_ip),
        ("{PROTOCOL}", protocol),
        ("{TRANSPORT}", transport),
    ];
    for (k, v) in replacements {
        out = out.replace(k, v);
    }
    out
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

pub fn apply_header_placement(
    placement: &str,
    format: &str,
    body: String,
    headers: &BTreeMap<String, String>,
) -> String {
    if placement == "header" || !matches!(format, "raw" | "clash" | "clash_meta" | "zurvan") {
        return body;
    }
    let mut lines = Vec::new();
    for key in [
        "profile-title",
        "profile-update-interval",
        "subscription-userinfo",
        "support-url",
        "announce",
        "announce-url",
    ] {
        if let Some(val) = headers.get(key) {
            lines.push(format!("#{key}: {val}"));
        }
    }
    if lines.is_empty() {
        return body;
    }
    let block = lines.join("\n");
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
    use uuid::Uuid;

    #[test]
    fn jalali_conversion_matches_known_dates() {
        assert_eq!(gregorian_to_jalali(2026, 3, 21), (1405, 1, 1));
        assert_eq!(gregorian_to_jalali(2026, 12, 31), (1405, 10, 10));
    }

    #[test]
    fn ua_pattern_matcher_handles_alternation_and_wildcards() {
        assert!(ua_matches_pattern("ClashMeta/1.19", "clash*|mihomo*"));
        assert!(ua_matches_pattern("Happ/2.3.1", "v2ray|happ"));
        assert!(!ua_matches_pattern("curl/8.5", "clash*|mihomo*"));
    }

    #[test]
    fn variable_interpolation_replaces_jalali_and_custom_vars() {
        let sub = SubscriptionProfile {
            id: Uuid::new_v4(),
            username: "ali".into(),
            email: None,
            status: "active".into(),
            sub_token: "tok".into(),
            traffic_limit_bytes: 10 * 1_073_741_824,
            traffic_used_bytes: 2 * 1_073_741_824,
            expire_at: Utc.with_ymd_and_hms(2026, 3, 21, 0, 0, 0).single(),
            ip_limit: 2,
            created_at: Utc::now(),
        };
        let global = vec![didvan_shared::CustomVariableEntry {
            key: "BRAND".into(),
            value: "DidvanNet".into(),
        }];
        let rendered = interpolate_sub_variables(
            "{BRAND} | {USERNAME} | {JALALI_EXPIRE_DATE} | {USAGE_PERCENTAGE}",
            &sub,
            "MySub",
            "root",
            "1.2.3.4",
            "vless",
            "tcp",
            &global,
            &[],
        );
        assert_eq!(rendered, "DidvanNet | ali | 1405/01/01 | 20%");
    }
}

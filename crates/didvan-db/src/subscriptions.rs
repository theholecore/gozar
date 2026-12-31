use chrono::Utc;
use didvan_shared::{
    AdminSubBranding, AdvancedSubSettings, CustomVariableEntry, FullClientTemplate,
    UpsertFullClientTemplateRequest,
};
use sqlx::Row;
use uuid::Uuid;

use crate::{Database, DbError, parse_uuid};

pub const ADVANCED_SUB_SETTINGS_KEY: &str = "advanced_sub_settings";

const BUILTIN_VARS: &[&str] = &[
    "SERVER_IP",
    "SERVER_IPV6",
    "HOST",
    "PORT",
    "INBOUND_TAG",
    "PROTOCOL",
    "TRANSPORT",
    "SECURITY",
    "SNI",
    "USERNAME",
    "EMAIL",
    "NOTE",
    "STATUS",
    "STATUS_TEXT",
    "STATUS_EMOJI",
    "SUB_TOKEN",
    "SUB_URL",
    "RESET_STRATEGY",
    "IP_LIMIT",
    "DEVICE_LIMIT",
    "REGISTERED_DEVICES",
    "ONLINE_IPS",
    "DATA_USAGE",
    "USED_TRAFFIC",
    "DATA_LIMIT",
    "DATA_LEFT",
    "USAGE_PERCENTAGE",
    "LEFT_PERCENTAGE",
    "USAGE_BAR",
    "EXPIRE_DATE",
    "EXPIRE_TIME",
    "JALALI_EXPIRE_DATE",
    "JALALI_EXPIRE_TIME",
    "DAYS_LEFT",
    "HOURS_LEFT",
    "TIME_LEFT",
    "CREATED_DATE",
    "NOW_DATE",
    "NOW_JALALI",
    "ADMIN_USERNAME",
    "PROFILE_TITLE",
    "SUPPORT_URL",
    "LOAD",
    "LOAD_EMOJI",
    "LOAD_PERCENT",
    "LOAD_LEVEL",
    "NODE_NAME",
    "NODE_COUNTRY",
    "NODE_FLAG",
    "NODE_CPU",
    "NODE_RAM",
    "NODE_CONNS",
    "NODE_ONLINE",
    "NODE_BW",
    "NODE_UPTIME",
];

pub fn validate_custom_variables(vars: &mut [CustomVariableEntry]) -> Result<(), DbError> {
    let mut seen = std::collections::HashSet::new();
    for item in vars {
        let key = item
            .key
            .trim()
            .trim_start_matches('{')
            .trim_end_matches('}')
            .trim()
            .to_ascii_uppercase();
        if key.is_empty()
            || key.len() > 64
            || !key
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(DbError::InvalidData(format!(
                "invalid custom variable key '{key}'"
            )));
        }
        if BUILTIN_VARS.contains(&key.as_str()) {
            return Err(DbError::InvalidData(format!(
                "custom variable '{key}' conflicts with built-in variable"
            )));
        }
        if !seen.insert(key.clone()) {
            return Err(DbError::InvalidData(format!(
                "duplicate custom variable '{key}'"
            )));
        }
        item.key = key;
        item.value = item.value.trim().to_owned();
    }
    Ok(())
}

pub fn validate_advanced_sub_settings(settings: &mut AdvancedSubSettings) -> Result<(), DbError> {
    settings.url_prefix = settings.url_prefix.trim().trim_matches('/').to_owned();
    settings.announce_url = settings.announce_url.trim().to_owned();
    if !matches!(
        settings.header_placement.as_str(),
        "header" | "body_start" | "body_end"
    ) {
        return Err(DbError::InvalidData(
            "header_placement must be header, body_start, or body_end".into(),
        ));
    }
    for rule in &mut settings.rules {
        rule.pattern = rule.pattern.trim().to_owned();
        rule.target = rule.target.trim().to_ascii_lowercase();
        if rule.pattern.is_empty() {
            return Err(DbError::InvalidData("sub rule pattern cannot be empty".into()));
        }
        if !matches!(
            rule.target.as_str(),
            "raw"
                | "base64"
                | "xray"
                | "wireguard"
                | "singbox"
                | "clash"
                | "clash_meta"
                | "outline"
                | "zurvan"
                | "block"
        ) {
            return Err(DbError::InvalidData(format!(
                "unsupported sub rule target '{}'",
                rule.target
            )));
        }
    }
    for app in &mut settings.applications {
        app.name = app.name.trim().to_owned();
        app.platform = app.platform.trim().to_ascii_lowercase();
        if app.name.is_empty() {
            return Err(DbError::InvalidData("application name cannot be empty".into()));
        }
        if !matches!(
            app.platform.as_str(),
            "android" | "ios" | "windows" | "macos" | "linux" | "appletv" | "androidtv"
        ) {
            return Err(DbError::InvalidData(format!(
                "unsupported platform '{}'",
                app.platform
            )));
        }
        if !app.import_url.is_empty() && !app.import_url.contains("{url}") {
            return Err(DbError::InvalidData(
                "application import_url must contain {url}".into(),
            ));
        }
    }
    if let (Some(min_l), Some(max_l)) = (settings.hwid.min_limit, settings.hwid.max_limit)
        && min_l > max_l
    {
        return Err(DbError::InvalidData(
            "hwid min_limit cannot exceed max_limit".into(),
        ));
    }
    if settings.node_load_capacity > 0 {
        settings.node_load_capacity = settings.node_load_capacity.clamp(10, 1_000_000);
    }
    let mut cleaned_headers = std::collections::BTreeMap::new();
    for (k, v) in &settings.response_headers {
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().to_owned();
        if key.is_empty() {
            continue;
        }
        if key.len() > 128
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || val.chars().any(char::is_control)
        {
            return Err(DbError::InvalidData(format!(
                "invalid response header '{key}'"
            )));
        }
        cleaned_headers.insert(key, val);
    }
    settings.response_headers = cleaned_headers;
    validate_custom_variables(&mut settings.custom_variables)?;
    Ok(())
}

impl Database {
    pub async fn load_advanced_sub_settings(&self) -> Result<AdvancedSubSettings, DbError> {
        let Some(raw) = self.get_setting(ADVANCED_SUB_SETTINGS_KEY).await? else {
            return Ok(AdvancedSubSettings::default());
        };
        Ok(serde_json::from_str::<AdvancedSubSettings>(&raw).unwrap_or_default())
    }

    pub async fn save_advanced_sub_settings(
        &self,
        mut settings: AdvancedSubSettings,
    ) -> Result<AdvancedSubSettings, DbError> {
        validate_advanced_sub_settings(&mut settings)?;
        let encoded =
            serde_json::to_string(&settings).map_err(|e| DbError::InvalidData(e.to_string()))?;
        self.set_setting(ADVANCED_SUB_SETTINGS_KEY, &encoded)
            .await?;
        Ok(settings)
    }

    pub async fn get_admin_sub_branding(
        &self,
        admin_id: Uuid,
    ) -> Result<AdminSubBranding, DbError> {
        let row = sqlx::query(
            "SELECT sub_domain, sub_template, profile_title, support_url, custom_variables_json \
             FROM admin_sub_branding WHERE admin_id = ?1",
        )
        .bind(admin_id.to_string())
        .fetch_optional(self.pool())
        .await?;
        let Some(r) = row else {
            return Ok(AdminSubBranding {
                admin_id,
                ..AdminSubBranding::default()
            });
        };
        let vars_raw: String = r.try_get("custom_variables_json")?;
        let custom_variables =
            serde_json::from_str::<Vec<CustomVariableEntry>>(&vars_raw).unwrap_or_default();
        Ok(AdminSubBranding {
            admin_id,
            sub_domain: r.try_get("sub_domain")?,
            sub_template: r.try_get("sub_template")?,
            profile_title: r.try_get("profile_title")?,
            support_url: r.try_get("support_url")?,
            custom_variables,
        })
    }

    pub async fn save_admin_sub_branding(
        &self,
        mut branding: AdminSubBranding,
    ) -> Result<AdminSubBranding, DbError> {
        branding.sub_domain = branding.sub_domain.trim().to_owned();
        branding.sub_template = branding.sub_template.trim().to_owned();
        branding.profile_title = branding.profile_title.trim().to_owned();
        branding.support_url = branding.support_url.trim().to_owned();
        validate_custom_variables(&mut branding.custom_variables)?;
        let vars_json = serde_json::to_string(&branding.custom_variables)
            .map_err(|e| DbError::InvalidData(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO admin_sub_branding \
             (admin_id, sub_domain, sub_template, profile_title, support_url, custom_variables_json, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(admin_id) DO UPDATE SET \
             sub_domain = excluded.sub_domain, sub_template = excluded.sub_template, \
             profile_title = excluded.profile_title, support_url = excluded.support_url, \
             custom_variables_json = excluded.custom_variables_json, updated_at = excluded.updated_at",
        )
        .bind(branding.admin_id.to_string())
        .bind(&branding.sub_domain)
        .bind(&branding.sub_template)
        .bind(&branding.profile_title)
        .bind(&branding.support_url)
        .bind(&vars_json)
        .bind(&now)
        .execute(self.pool())
        .await?;
        Ok(branding)
    }

    pub async fn list_full_client_templates(&self) -> Result<Vec<FullClientTemplate>, DbError> {
        let rows = sqlx::query(
            "SELECT id, name, template_type, content, is_default, updated_at \
             FROM full_client_templates ORDER BY template_type ASC, name ASC",
        )
        .fetch_all(self.pool())
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id_str: String = row.try_get("id")?;
            let is_default_i: i64 = row.try_get("is_default")?;
            out.push(FullClientTemplate {
                id: parse_uuid(&id_str)?,
                name: row.try_get("name")?,
                template_type: row.try_get("template_type")?,
                content: row.try_get("content")?,
                is_default: is_default_i != 0,
                updated_at: row.try_get("updated_at")?,
            });
        }
        Ok(out)
    }

    pub async fn upsert_full_client_template(
        &self,
        req: &UpsertFullClientTemplateRequest,
    ) -> Result<FullClientTemplate, DbError> {
        let name = req.name.trim();
        let ttype = req.template_type.trim();
        if name.is_empty() || name.len() > 64 {
            return Err(DbError::InvalidData(
                "template name must be 1..=64 characters".into(),
            ));
        }
        if !matches!(
            ttype,
            "clash_subscription"
                | "xray_subscription"
                | "singbox_subscription"
                | "user_agent"
                | "grpc_user_agent"
        ) {
            return Err(DbError::InvalidData(format!(
                "unsupported template_type '{ttype}'"
            )));
        }
        if req.content.trim().is_empty() {
            return Err(DbError::InvalidData("template content cannot be empty".into()));
        }
        let id = req.id.unwrap_or_else(Uuid::new_v4);
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool().begin_with("BEGIN IMMEDIATE").await?;
        if req.is_default {
            sqlx::query("UPDATE full_client_templates SET is_default = 0 WHERE template_type = ?1")
                .bind(ttype)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT INTO full_client_templates (id, name, template_type, content, is_default, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT(id) DO UPDATE SET \
             name = excluded.name, template_type = excluded.template_type, \
             content = excluded.content, is_default = excluded.is_default, updated_at = excluded.updated_at",
        )
        .bind(id.to_string())
        .bind(name)
        .bind(ttype)
        .bind(&req.content)
        .bind(i64::from(req.is_default))
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(FullClientTemplate {
            id,
            name: name.to_owned(),
            template_type: ttype.to_owned(),
            content: req.content.clone(),
            is_default: req.is_default,
            updated_at: now,
        })
    }

    pub async fn delete_full_client_template(&self, id: Uuid) -> Result<bool, DbError> {
        let res = sqlx::query("DELETE FROM full_client_templates WHERE id = ?1")
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn reset_user_devices(&self, user_id: Uuid) -> Result<u64, DbError> {
        let res = sqlx::query("DELETE FROM subscription_devices WHERE user_id = ?1")
            .bind(user_id.to_string())
            .execute(self.pool())
            .await?;
        Ok(res.rows_affected())
    }
}

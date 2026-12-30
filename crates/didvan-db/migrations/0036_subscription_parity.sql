CREATE TABLE IF NOT EXISTS admin_sub_branding (
    admin_id TEXT PRIMARY KEY NOT NULL REFERENCES admins(id) ON DELETE CASCADE,
    sub_domain TEXT NOT NULL DEFAULT '',
    sub_template TEXT NOT NULL DEFAULT '',
    profile_title TEXT NOT NULL DEFAULT '',
    support_url TEXT NOT NULL DEFAULT '',
    custom_variables_json TEXT NOT NULL DEFAULT '[]',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS full_client_templates (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    template_type TEXT NOT NULL,
    content TEXT NOT NULL,
    is_default INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

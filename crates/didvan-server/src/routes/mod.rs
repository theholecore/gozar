pub mod analytics;
pub mod auth;
mod controls;
mod cores;
mod devices;
mod hosts;
pub mod legacy;
mod managed_tunnels;
mod management;
pub mod ops;
pub mod ops_parity;
mod payload;
pub mod proxy;
pub mod quality_control;
pub mod rbac_bulk;
mod resilience;
pub mod smart_routing;
pub mod sub_parity;
pub mod subscriptions;
pub mod system;
pub mod telegram_miniapp;
mod templates;
mod tunnel_enroll;
pub mod tunnels;
mod webhooks;
mod workers;
pub mod zurvan;

use axum::Router;
use axum::routing::{delete, get, patch, post, put};

use crate::state::AppState;
use crate::telemetry::ws_handler;

#[allow(clippy::too_many_lines)]
pub fn api_router() -> Router<AppState> {
    Router::new()
        .route("/auth/status", get(auth::auth_status))
        .route("/auth/setup", post(auth::setup_super_admin))
        .route("/auth/temp-key", post(ops_parity::consume_temp_key))
        .route("/auth/login", post(auth::login))
        .route("/auth/api-key", post(auth::login_with_api_key))
        .route(
            "/auth/telegram-miniapp",
            post(telegram_miniapp::login_with_telegram_miniapp),
        )
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/permissions", get(auth::my_permissions))
        .route("/auth/2fa/enroll", post(auth::totp_enroll))
        .route("/auth/2fa/verify", post(auth::totp_verify))
        .route("/auth/2fa/disable", post(auth::totp_disable))
        .route(
            "/auth/passkeys",
            get(auth::list_passkeys).post(auth::create_passkey),
        )
        .route("/auth/passkeys/{id}", delete(auth::delete_passkey))
        .route(
            "/auth/passkeys/admins/{admin_id}",
            get(rbac_bulk::list_admin_passkeys),
        )
        .route(
            "/auth/passkeys/admins/{admin_id}/{passkey_id}",
            delete(rbac_bulk::delete_admin_passkey),
        )
        .route(
            "/auth/passkeys/register/start",
            post(auth::passkey_register_start),
        )
        .route(
            "/auth/passkeys/register/finish",
            post(auth::passkey_register_finish),
        )
        .route(
            "/auth/passkeys/login/start",
            post(auth::passkey_login_start),
        )
        .route(
            "/auth/passkeys/login/finish",
            post(auth::passkey_login_finish),
        )
        .route(
            "/client-templates",
            get(templates::list).put(templates::save),
        )
        .route(
            "/full-client-templates",
            get(sub_parity::list_full_templates).put(sub_parity::upsert_full_template),
        )
        .route(
            "/full-client-templates/{id}",
            delete(sub_parity::delete_full_template),
        )
        .route(
            "/access-profiles",
            get(management::profiles).put(management::save),
        )
        .route("/access-profiles/{id}", delete(management::remove))
        .route(
            "/next-plans",
            get(management::plans).put(management::assign),
        )
        .route("/admins", get(auth::list_admins).post(auth::create_admin))
        .route("/admins/bulk", post(rbac_bulk::bulk_admin_action))
        .route("/admins/{id}", delete(auth::delete_admin))
        .route("/admins/{id}/telegram", put(rbac_bulk::update_admin_telegram))
        .route(
            "/admins/{id}/users",
            delete(rbac_bulk::delete_admin_users),
        )
        .route(
            "/admins/{id}/users/disable",
            post(rbac_bulk::disable_admin_users),
        )
        .route(
            "/admins/{id}/users/activate",
            post(rbac_bulk::activate_admin_users),
        )
        .route("/admins/{id}/usage", get(analytics::admin_usage))
        .route("/admins/{id}/reset-usage", post(analytics::reset_admin_usage))
        .route(
            "/admins/{id}/sub-branding",
            get(sub_parity::get_admin_branding).put(sub_parity::save_admin_branding),
        )
        .route("/audit-logs", get(auth::list_audit_logs))
        .route("/zurvan/status", get(zurvan::status))
        .route("/zurvan/start", post(zurvan::start_core))
        .route("/zurvan/stop", post(zurvan::stop_core))
        .route("/zurvan/restart", post(zurvan::restart_core))
        .route("/zurvan/reload", post(zurvan::hot_reload))
        .route("/zurvan/doctor", get(zurvan::doctor))
        .route("/zurvan/keygen", post(zurvan::keygen))
        .route("/zurvan/keygen/structured", post(zurvan::keygen_structured))
        .route("/zurvan/reality-check", post(zurvan::reality_check))
        .route(
            "/zurvan/users",
            get(zurvan::list_users).post(zurvan::add_user),
        )
        .route("/zurvan/users/{id}", delete(zurvan::remove_user))
        .route("/zurvan/stats", get(zurvan::stats))
        .route("/zurvan/connections", get(zurvan::list_connections))
        .route("/zurvan/selectors", get(zurvan::list_selectors))
        .route("/zurvan/selectors/{group}", put(zurvan::switch_selector))
        .route("/zurvan/sessions/{id}", delete(zurvan::kill_session))
        .route("/zurvan/revisions", get(zurvan::list_revisions))
        .route("/zurvan/logs", get(zurvan::recent_logs))
        .route("/zurvan/geofiles", get(zurvan::geofiles_status))
        .route("/zurvan/geofiles/refresh", post(zurvan::refresh_geofiles))
        .route(
            "/inbounds",
            get(proxy::list_inbounds).post(proxy::create_inbound),
        )
        .route("/inbounds/preview", post(proxy::preview_inbound))
        .route(
            "/inbounds/{id}",
            put(proxy::update_inbound).delete(proxy::delete_inbound),
        )
        .route(
            "/inbound-groups",
            get(proxy::list_inbound_groups).post(proxy::create_inbound_group),
        )
        .route("/inbound-groups/bulk", post(rbac_bulk::bulk_group_action))
        .route(
            "/inbound-groups/{id}",
            put(proxy::update_inbound_group).delete(proxy::delete_inbound_group),
        )
        .route(
            "/inbound-groups/{id}/users",
            put(proxy::set_inbound_group_users),
        )
        .route(
            "/outbounds",
            get(proxy::list_outbounds).post(proxy::create_outbound),
        )
        .route(
            "/outbounds/{id}",
            put(proxy::update_outbound).delete(proxy::delete_outbound),
        )
        .route(
            "/certificates",
            get(proxy::list_certificates).post(proxy::create_certificate),
        )
        .route("/certificates/{id}", delete(proxy::delete_certificate))
        .route(
            "/rule-sets",
            get(proxy::list_rule_sets).post(proxy::create_rule_set),
        )
        .route("/rule-sets/{id}", delete(proxy::delete_rule_set))
        .route(
            "/routing-rules",
            get(proxy::list_routing_rules).post(proxy::create_routing_rule),
        )
        .route(
            "/routing-rules/{id}",
            put(proxy::update_routing_rule).delete(proxy::delete_routing_rule),
        )
        .route(
            "/dns",
            get(proxy::get_dns_config).put(proxy::update_dns_config),
        )
        .route("/config/synthesize", get(proxy::synthesize_config))
        .route("/config/revisions/{id}", get(proxy::get_revision_detail))
        .route("/config/convert", post(proxy::convert_legacy_config))
        .route(
            "/subscriptions",
            get(subscriptions::list_subscriptions).post(subscriptions::create_subscription),
        )
        .route(
            "/subscriptions/settings",
            get(subscriptions::get_sub_settings).put(subscriptions::save_sub_settings),
        )
        .route(
            "/subscriptions/advanced-settings",
            get(sub_parity::get_advanced_sub_settings).put(sub_parity::save_advanced_sub_settings),
        )
        .route(
            "/subscriptions/{id}",
            delete(subscriptions::delete_subscription),
        )
        .route(
            "/subscriptions/{id}/activity",
            get(devices::activity).put(devices::update),
        )
        .route(
            "/subscriptions/{id}/devices/reset",
            post(sub_parity::reset_user_devices),
        )
        .route(
            "/subscriptions/{token}/uris",
            get(subscriptions::subscription_uris),
        )
        .route("/users", get(ops::list_users).post(ops::create_user))
        .route("/users/rated", post(ops::create_user))
        .route("/users/{id}/rated", put(ops::update_user))
        .route("/users/{id}", put(ops::update_user))
        .route("/users/{id}/bindings", get(ops::user_inbound_bindings))
        .route("/users/{id}/traffic", get(ops::user_traffic_history))
        .route("/users/{id}/online-ips", get(analytics::user_online_ips))
        .route("/users/bulk", post(ops::bulk_user_action))
        .route(
            "/users/bulk-from-template",
            post(rbac_bulk::bulk_users_from_template),
        )
        .route(
            "/users/bulk-apply-template",
            post(rbac_bulk::bulk_apply_template),
        )
        .route(
            "/users/expired",
            get(rbac_bulk::list_expired_users).delete(rbac_bulk::delete_expired_users),
        )
        .route("/stats/users/counts", get(analytics::user_count_series))
        .route(
            "/routing/smart-iran",
            get(smart_routing::get_smart_iran_routing)
                .post(smart_routing::update_smart_iran_routing),
        )
        .route(
            "/traffic/quality-control",
            get(quality_control::quality_control_report),
        )
        .route("/traffic/rollups", get(ops::traffic_rollups))
        .route("/traffic/summary", get(ops::traffic_summary))
        .route("/presets", get(ops::list_presets).post(ops::create_preset))
        .route("/presets/{id}", delete(ops::delete_preset))
        .route(
            "/resellers/quotas",
            get(ops::list_reseller_quotas).put(ops::upsert_reseller_quota),
        )
        .route(
            "/notifications",
            get(ops::list_notification_channels).post(ops::create_notification_channel),
        )
        .route(
            "/notifications/{id}",
            delete(ops::delete_notification_channel),
        )
        .route(
            "/notifications/{id}/test",
            post(ops::test_notification_channel),
        )
        .route(
            "/notifications/advanced",
            get(webhooks::get_advanced_notifications).put(webhooks::update_advanced_notifications),
        )
        .route(
            "/webhooks/settings",
            get(webhooks::get_webhook_settings).put(webhooks::update_webhook_settings),
        )
        .route("/webhooks/test", post(webhooks::test_webhooks))
        .route("/webhooks/outbox", get(webhooks::list_webhook_outbox))
        .route(
            "/webhooks/outbox/{id}/retry",
            post(webhooks::retry_webhook),
        )
        .route("/traffic-rates", get(ops::traffic_rates).put(ops::set_rate))
        .route("/workers", get(workers::list).post(workers::create))
        .route("/workers/connection", put(workers::connect))
        .route(
            "/workers/{id}",
            post(workers::manage).delete(workers::remove),
        )
        .route("/hosts/review", post(resilience::review))
        .route(
            "/hosts/stage",
            post(resilience::stage).put(resilience::finish),
        )
        .route("/traffic/resilience", get(resilience::summary))
        .route(
            "/probe/routes",
            get(resilience::plan).post(resilience::report),
        )
        .route("/hosts", get(hosts::list).put(hosts::save))
        .route("/hosts/preview/{user_id}", get(hosts::preview))
        .route("/hosts/{node}/{inbound}", put(hosts::replace))
        .route("/cores", get(cores::list).put(cores::save))
        .route("/cores/order", put(ops_parity::reorder_cores))
        .route("/cores/{id}", delete(cores::remove))
        .route("/nodes", get(ops::list_nodes).post(ops::create_node))
        .route("/nodes/order", put(ops_parity::reorder_nodes))
        .route(
            "/nodes/{id}/commands",
            get(ops_parity::list_node_commands).post(ops_parity::queue_node_command),
        )
        .route("/nodes/realtime-stats", get(analytics::nodes_realtime_stats))
        .route("/nodes/usage", get(analytics::nodes_usage_series))
        .route("/nodes/{id}/stats", get(analytics::node_resource_stats))
        .route("/nodes/controls", get(controls::list).put(controls::edit))
        .route("/nodes/probe", post(controls::probe_all_nodes))
        .route("/nodes/{id}/probe", post(controls::probe_node))
        .route("/nodes/{id}/activity", get(controls::detail))
        .route(
            "/nodes/assignments",
            get(ops::node_assignments).patch(ops::edit_assignments),
        )
        .route(
            "/nodes/{id}",
            delete(ops::delete_node).put(ops::update_node),
        )
        .route("/nodes/{id}/inbounds", put(ops::set_edge_inbounds))
        .route(
            "/nodes/{id}/agent-key/rotate",
            post(system::rotate_node_agent_key),
        )
        .route(
            "/tunnels",
            get(tunnels::list_tunnels).post(tunnels::create_tunnel),
        )
        .route("/tunnels/{id}", delete(tunnels::delete_tunnel))
        .route("/tunnels/{id}/retry", post(tunnels::retry_tunnel))
        .route(
            "/agent/tunnels/releases",
            post(managed_tunnels::quality::inventory),
        )
        .route(
            "/managed-tunnels/peers/{id}/release",
            post(managed_tunnels::quality::select),
        )
        .route("/managed-tunnels/import", post(managed_tunnels::batch))
        .route(
            "/managed-tunnels/{id}/quality",
            get(managed_tunnels::quality::history).post(managed_tunnels::quality::configure),
        )
        .route("/agent/tunnels", post(managed_tunnels::sync))
        .route("/agent/tunnels/enroll", post(tunnel_enroll::enroll))
        .route(
            "/managed-tunnels",
            get(managed_tunnels::list).put(managed_tunnels::save),
        )
        .route("/managed-tunnels/metrics", get(managed_tunnels::metrics))
        .route(
            "/managed-tunnels/{id}/actions",
            post(managed_tunnels::action),
        )
        .route("/managed-tunnels/{id}", delete(managed_tunnels::remove))
        .route(
            "/managed-tunnels/peers/{id}",
            delete(managed_tunnels::forget),
        )
        .route("/agent/heartbeat", post(ops::agent_heartbeat))
        .route("/agent/traffic/snapshot", post(ops::agent_traffic_report))
        .route("/agent/sync", get(ops::agent_sync))
        .route(
            "/agent/commands/{id}/result",
            post(ops_parity::report_agent_command_result),
        )
        .route("/diagnostics/route-trace", post(ops::trace_route))
        .route(
            "/firewall/bans",
            get(ops::list_firewall_bans).post(ops::create_firewall_ban),
        )
        .route("/firewall/bans/{id}", delete(ops::delete_firewall_ban))
        .route("/firewall/nftables-preview", get(ops::nftables_preview))
        .route("/firewall/apply", post(ops::apply_firewall))
        .route(
            "/system/settings",
            get(system::get_panel_settings).put(system::update_panel_settings),
        )
        .route("/system/users-stats", get(analytics::system_users_stats))
        .route("/system/workers-health", get(analytics::workers_health))
        .route(
            "/system/cleanup-settings",
            get(analytics::get_cleanup_settings).put(analytics::update_cleanup_settings),
        )
        .route("/system/cleanup/run", post(analytics::run_cleanup_now))
        .route(
            "/system/node-health-settings",
            get(ops_parity::get_node_health_settings).put(ops_parity::save_node_health_settings),
        )
        .route(
            "/system/telegram-miniapp",
            get(telegram_miniapp::get_telegram_miniapp_settings)
                .put(telegram_miniapp::update_telegram_miniapp_settings),
        )
        .route("/system/tls/issue", post(system::issue_tls_cert))
        .route("/system/restart", post(system::restart_panel))
        .route(
            "/system/api-keys",
            get(system::list_api_keys).post(system::create_api_key),
        )
        .route(
            "/system/api-keys/{id}",
            patch(rbac_bulk::update_api_key).delete(system::delete_api_key),
        )
        .route(
            "/system/api-keys/{id}/rotate",
            post(rbac_bulk::rotate_api_key),
        )
        .route(
            "/system/backups",
            get(system::list_backups).post(system::create_backup),
        )
        .route(
            "/system/backups/schedule",
            get(system::get_backup_schedule).put(system::update_backup_schedule),
        )
        .route("/system/backups/restore", post(system::restore_backup))
        .route("/system/legacy-subscriptions", get(legacy::stats))
        .route("/system/migrate", post(system::migrate_panel))
        .route("/system/github-stars", get(system::github_stars))
        .route("/system/zurvan-releases", get(system::zurvan_releases))
        .route("/system/version", get(system::system_version))
        .route("/openapi.json", get(system::openapi_spec))
        .route("/ws", get(ws_handler))
}

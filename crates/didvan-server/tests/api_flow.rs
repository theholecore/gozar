use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use didvan_db::{Database, SecretVault};
use didvan_server::build_router;
use didvan_server::state::AppState;
use didvan_server::telemetry::EventBus;
use didvan_shared::{AuthStatusResponse, LoginResponse, TotpEnrollResponse};
use didvan_zurvan::ZurvanBridge;
use tokio::sync::broadcast;
use tower::ServiceExt;

async fn test_app_with_state() -> (axum::Router, AppState) {
    let db = Database::connect("sqlite::memory:").await.ok();
    assert!(db.is_some());
    let Some(db) = db else { unreachable!() };
    let vault = SecretVault::generate_random();
    let (log_tx, _log_rx) = broadcast::channel(32);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap_or_else(|_| unreachable!());
    let addr = listener.local_addr().unwrap_or_else(|_| unreachable!());
    let stub = axum::Router::new()
        .route(
            "/health",
            axum::routing::get(|| async {
                axum::Json(
                    serde_json::json!({"status":"ok","version":"test","generation":1,
                "active_connections":0,"dynamic_users":0,"uptime_secs":0}),
                )
            }),
        )
        .route(
            "/api/v1/reconcile",
            axum::routing::post(|| async {
                axum::Json(serde_json::json!({"ok":true,"generation":2}))
            }),
        )
        .route(
            "/api/v1/users",
            axum::routing::post(|| async { axum::Json(serde_json::json!({"ok":true})) }),
        )
        .route(
            "/api/v1/users/{id}",
            axum::routing::delete(|| async { axum::Json(serde_json::json!({"removed":true})) }),
        );
    let dir = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
    let config = dir.path().join("test.toml");
    tokio::spawn(async move {
        let _dir = dir;
        let _ = axum::serve(listener, stub).await;
    });
    let Ok(zurvan) = ZurvanBridge::new(
        "/nonexistent/zurvan",
        config.to_string_lossy(),
        format!("http://{addr}"),
        None,
        log_tx,
    ) else {
        unreachable!()
    };
    let state = AppState::new(
        db,
        vault,
        zurvan,
        EventBus::new(64),
        "/".to_owned(),
        Vec::new(),
        false,
    );
    (build_router(state.clone()), state)
}

async fn test_app() -> axum::Router {
    test_app_with_state().await.0
}

#[tokio::test]
async fn setup_login_totp_rbac_and_zurvan_status_flow() {
    let app = test_app().await;

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/status")
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let status: AuthStatusResponse =
        serde_json::from_slice(&body).unwrap_or_else(|_| unreachable!());
    assert!(!status.initialized);
    assert!(!status.authenticated);

    let setup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"zeth","password":"SuperSecretPassword123!"}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(setup_resp.status(), StatusCode::OK);

    let set_cookie = setup_resp
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .to_owned();
    assert!(set_cookie.starts_with("didvan_session="));

    let setup_bytes = axum::body::to_bytes(setup_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let login_res: LoginResponse =
        serde_json::from_slice(&setup_bytes).unwrap_or_else(|_| unreachable!());
    assert_eq!(login_res.admin.username, "zeth");
    assert_ne!(login_res.csrf_token, "");

    let enroll_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/2fa/enroll")
                .header(header::COOKIE, &set_cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(enroll_resp.status(), StatusCode::OK);
    let enroll_bytes = axum::body::to_bytes(enroll_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let enrolled: TotpEnrollResponse =
        serde_json::from_slice(&enroll_bytes).unwrap_or_else(|_| unreachable!());
    assert_eq!(enrolled.recovery_codes.len(), 8);

    let zurvan_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/zurvan/status")
                .header(header::COOKIE, &set_cookie)
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(zurvan_resp.status(), StatusCode::OK);

    let audit_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/audit-logs")
                .header(header::COOKIE, &set_cookie)
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(audit_resp.status(), StatusCode::OK);
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn phases_7_to_14_inbounds_certs_routing_synth_and_public_sub() {
    let app = test_app().await;

    let setup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"zeth","password":"SuperSecretPassword123!"}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(setup_resp.status(), StatusCode::OK);
    let cookie = setup_resp
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .to_owned();
    let setup_bytes = axum::body::to_bytes(setup_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let login_res: LoginResponse =
        serde_json::from_slice(&setup_bytes).unwrap_or_else(|_| unreachable!());

    let ib_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/inbounds")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"tag":"vless-main","allow_all_users":true,"protocol":"vless","listen":"0.0.0.0","port":443,"settings_json":"{\"flow\":\"xtls-rprx-vision\"}","tls_json":"{\"server_name\":\"www.cloudflare.com\"}","transport_json":"{}","sniff_enabled":true,"is_enabled":true}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(ib_resp.status(), StatusCode::CREATED);

    let conflict_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/inbounds")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"tag":"vless-dup","protocol":"vless","listen":"0.0.0.0","port":443,"settings_json":"{}","tls_json":"{}","transport_json":"{}","sniff_enabled":true,"is_enabled":true}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(conflict_resp.status(), StatusCode::CONFLICT);

    let cert_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/certificates")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"domain":"edge.didvan.local","provider":"self_signed","auto_renew":false}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(cert_resp.status(), StatusCode::CREATED);

    let synth_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/config/synthesize")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(synth_resp.status(), StatusCode::OK);
    let synth_bytes = axum::body::to_bytes(synth_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let synth_str = String::from_utf8_lossy(&synth_bytes);
    assert!(synth_str.contains("vless-main"));

    let sub_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/subscriptions")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"username":"alice","traffic_limit_gb":50,"expire_days":30,"ip_limit":2}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(sub_resp.status(), StatusCode::CREATED);
    let sub_bytes = axum::body::to_bytes(sub_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let sub: didvan_shared::SubscriptionProfile =
        serde_json::from_slice(&sub_bytes).unwrap_or_else(|_| unreachable!());

    let inbound: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(ib_resp.into_body(), usize::MAX)
            .await
            .unwrap_or_else(|_| unreachable!()),
    )
    .unwrap_or_else(|_| unreachable!());
    let saved=app.clone().oneshot(Request::put("/api/v1/hosts")
        .header(header::CONTENT_TYPE,"application/json").header(header::COOKIE,&cookie)
        .header("x-csrf-token",&login_res.csrf_token)
        .body(Body::from(serde_json::json!({"version":0,"hosts":[{"id":uuid::Uuid::new_v4(),"inbound_id":inbound["id"],"profile":{"remark":"test","addresses":["a.test"]}}]}).to_string())).unwrap_or_else(|_|unreachable!())).await.unwrap_or_else(|_|unreachable!());
    assert_eq!(saved.status(), StatusCode::OK);
    let public_sub = app
        .oneshot(
            Request::builder()
                .uri(format!("/sub/{}", sub.sub_token))
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(public_sub.status(), StatusCode::OK);
    assert!(public_sub.headers().contains_key("subscription-userinfo"));
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn phases_15_to_24_users_fleet_route_trace_firewall_and_metrics() {
    let app = test_app().await;

    let setup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"zeth","password":"SuperSecretPassword123!"}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(setup_resp.status(), StatusCode::OK);
    let cookie = setup_resp
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .to_owned();
    let setup_bytes = axum::body::to_bytes(setup_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let login_res: LoginResponse =
        serde_json::from_slice(&setup_bytes).unwrap_or_else(|_| unreachable!());

    let inbound = app.clone().oneshot(
        Request::builder().method(Method::POST).uri("/api/v1/inbounds")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &cookie)
            .header("x-csrf-token", &login_res.csrf_token)
            .body(Body::from(r#"{"tag":"local","protocol":"vless","listen":"127.0.0.1","port":9443,"settings_json":"{}","tls_json":"{}","transport_json":"{}","sniff_enabled":false,"is_enabled":true}"#))
            .unwrap_or_else(|_| unreachable!())
    ).await.unwrap_or_else(|_| unreachable!());
    assert_eq!(inbound.status(), StatusCode::CREATED);
    let user_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"username":"bob","traffic_limit_gb":100,"on_hold_days":30,"ip_limit":2,"reset_strategy":"monthly"}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(user_resp.status(), StatusCode::CREATED);

    let node_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/nodes")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"name":"eu-fra-01","address":"198.51.100.10","api_port":9090,"tags":["EU-Edge"],"country_code":"DE","lat":50.11,"lon":8.68}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(node_resp.status(), StatusCode::CREATED);

    let unauth_hb = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/agent/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"node_name":"eu-fra-01","active_connections":12,"cpu_percent":14.5,"memory_used_bytes":25600000}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(unauth_hb.status(), StatusCode::UNAUTHORIZED);

    let hb_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/agent/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"node_name":"eu-fra-01","active_connections":12,"cpu_percent":14.5,"memory_used_bytes":25600000}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(hb_resp.status(), StatusCode::FORBIDDEN);

    let trace_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/diagnostics/route-trace")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(r#"{"domain":"example.com"}"#))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(trace_resp.status(), StatusCode::OK);

    let ban_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/firewall/bans")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"ip_address":"203.0.113.99","reason":"scanner","ttl_minutes":60}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(ban_resp.status(), StatusCode::CREATED);

    let metrics_resp = app
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(metrics_resp.status(), StatusCode::OK);
    let metrics_bytes = axum::body::to_bytes(metrics_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let metrics_text = String::from_utf8_lossy(&metrics_bytes);
    assert!(metrics_text.contains("didvan_users_total 1"));
    assert!(metrics_text.contains("didvan_active_bans 1"));
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn phases_25_to_30_api_keys_openapi_encrypted_backup_and_migrator() {
    let app = test_app().await;

    let setup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"zeth","password":"SuperSecretPassword123!"}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(setup_resp.status(), StatusCode::OK);
    let cookie = setup_resp
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .to_owned();
    let setup_bytes = axum::body::to_bytes(setup_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let login_res: LoginResponse =
        serde_json::from_slice(&setup_bytes).unwrap_or_else(|_| unreachable!());

    let version = app
        .clone()
        .oneshot(
            Request::get("/api/v1/system/version")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(version.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(version.into_body(), 8192)
        .await
        .unwrap_or_else(|_| unreachable!());
    let info: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| unreachable!());
    assert!(info["panel_uptime_secs"].is_u64());

    let key_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/system/api-keys")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(r#"{"name":"shop-bot","scope":"provisioning"}"#))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(key_resp.status(), StatusCode::CREATED);
    let key_bytes = axum::body::to_bytes(key_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let key_res: didvan_shared::CreateApiKeyResponse =
        serde_json::from_slice(&key_bytes).unwrap_or_else(|_| unreachable!());
    assert!(key_res.raw_token.starts_with("dv_live_"));

    let backup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/system/backups")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(backup_resp.status(), StatusCode::CREATED);
    let backup_bytes = axum::body::to_bytes(backup_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let backup: didvan_shared::CreateBackupResponse =
        serde_json::from_slice(&backup_bytes).unwrap_or_else(|_| unreachable!());
    assert!(backup.encrypted_payload.starts_with("v1:"));

    let mig_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/system/migrate")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &login_res.csrf_token)
                .body(Body::from(
                    r#"{"source_panel":"marzban","payload_json":"{\"users\":[{\"username\":\"migrated_user\",\"data_limit\":1073741824}],\"inbounds\":[{\"tag\":\"migrated-vless\",\"protocol\":\"vless\",\"port\":8443}]}"}"#,
                ))
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(mig_resp.status(), StatusCode::OK);
    let mig_bytes = axum::body::to_bytes(mig_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let mig: didvan_shared::PanelMigrateResponse =
        serde_json::from_slice(&mig_bytes).unwrap_or_else(|_| unreachable!());
    assert_eq!(mig.imported_users, 1);
    assert_eq!(mig.imported_inbounds, 1);

    let openapi_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/openapi.json")
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(openapi_resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn public_sub_browser_and_client_negotiation_with_custom_panel_path() {
    let db = Database::connect("sqlite::memory:").await.ok();
    assert!(db.is_some());
    let Some(db) = db else { unreachable!() };
    let created = db
        .create_subscription(
            "alice",
            None,
            10 * 1024 * 1024 * 1024,
            None,
            3,
            "tok_browser_test_123",
            None,
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(created.sub_token, "tok_browser_test_123");

    let local = db
        .ensure_local_node()
        .await
        .unwrap_or_else(|_| unreachable!());
    let request=serde_json::from_value(serde_json::json!({"tag":"test","protocol":"vless","listen":"127.0.0.1","port":443,"sniff_enabled":false,"is_enabled":true,"allow_all_users":true,"settings_json":"{}","tls_json":"{}","transport_json":"{}"})).unwrap_or_else(|_|unreachable!());
    let ib = db
        .create_inbound(local, &request)
        .await
        .unwrap_or_else(|_| unreachable!());
    let catalog=serde_json::from_value(serde_json::json!({"version":0,"hosts":[{"id":uuid::Uuid::new_v4(),"inbound_id":ib.id,"profile":{"remark":"test","addresses":["a.test"]}}]})).unwrap_or_else(|_|unreachable!());
    assert!(db.save_catalog(&catalog).await.is_ok_and(|v| v));
    let vault = SecretVault::generate_random();
    let (log_tx, _log_rx) = broadcast::channel(32);
    let Ok(zurvan) = ZurvanBridge::new(
        "/nonexistent/zurvan",
        "/tmp/didvan-test-config.toml",
        "http://127.0.0.1:19998",
        None,
        log_tx,
    ) else {
        unreachable!()
    };
    let state = AppState::new(
        db,
        vault,
        zurvan,
        EventBus::new(64),
        "/secret-admin".to_owned(),
        vec![std::net::IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, 1))],
        false,
    );
    let app = build_router(state);

    let browser_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/sub/tok_browser_test_123")
                .header(header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8")
                .header(
                    header::USER_AGENT,
                    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36",
                )
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(browser_resp.status(), StatusCode::OK);
    let ct = browser_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/html"));
    let html_bytes = axum::body::to_bytes(browser_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let html = String::from_utf8_lossy(&html_bytes);
    assert!(html.contains("__DIDVAN_PUBLIC_SUB__=true"));

    let client_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/sub/tok_browser_test_123")
                .header(header::ACCEPT, "*/*")
                .header(header::USER_AGENT, "v2rayN/6.45")
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(client_resp.status(), StatusCode::OK);
    assert!(client_resp.headers().contains_key("subscription-userinfo"));
    let client_ct = client_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(client_ct.contains("text/plain"));

    let explicit_fmt_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/sub/tok_browser_test_123?format=base64")
                .header(header::ACCEPT, "text/html")
                .header(header::USER_AGENT, "Mozilla/5.0 Chrome/131.0.0.0")
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(explicit_fmt_resp.status(), StatusCode::OK);
    assert!(
        explicit_fmt_resp
            .headers()
            .contains_key("subscription-userinfo")
    );

    let portal_api_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/public/sub/tok_browser_test_123")
                .body(Body::empty())
                .unwrap_or_else(|_| unreachable!()),
        )
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(portal_api_resp.status(), StatusCode::OK);
    let portal_bytes = axum::body::to_bytes(portal_api_resp.into_body(), usize::MAX)
        .await
        .unwrap_or_else(|_| unreachable!());
    let portal: didvan_shared::PublicSubPortalData =
        serde_json::from_slice(&portal_bytes).unwrap_or_else(|_| unreachable!());
    assert_eq!(portal.username, "alice");
    assert_eq!(portal.ip_limit, 3);
    assert_eq!(portal.reset_strategy, "none");
    assert_eq!(portal.online_nodes, 1);
    assert!(portal.sub_url.ends_with("/sub/tok_browser_test_123"));
}

async fn admin_session(
    app: &axum::Router,
) -> Result<(String, LoginResponse), Box<dyn std::error::Error>> {
    use serde_json::json;
    let setup = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username":"tester","password":"SuperSecretPassword123!"}).to_string(),
                ))?,
        )
        .await?;
    let cookie = setup.headers()[header::SET_COOKIE]
        .to_str()?
        .split(';')
        .next()
        .unwrap_or_default()
        .to_owned();
    let login: LoginResponse =
        serde_json::from_slice(&axum::body::to_bytes(setup.into_body(), usize::MAX).await?)?;
    Ok((cookie, login))
}

async fn download(
    app: &axum::Router,
    token: &str,
    format: &str,
) -> Result<axum::response::Response, Box<dyn std::error::Error>> {
    Ok(app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/sub/{token}?format={format}"))
                .header(header::HOST, "panel.example")
                .body(Body::empty())?,
        )
        .await?)
}

async fn empty_routes(app: &axum::Router, token: &str) -> Result<(), Box<dyn std::error::Error>> {
    for fmt in ["raw", "base64", "clash", "singbox", "zurvan", "xray"] {
        let response = download(app, token, fmt).await?;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE, "{fmt}");
        assert_eq!(response.headers()[header::RETRY_AFTER], "15");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    }
    Ok(())
}

#[tokio::test]
async fn node_edits_and_subscription_hosts() -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let app = test_app().await;
    let (cookie, login) = admin_session(&app).await?;
    let call = async |method: Method,
                      path: &str,
                      data: Value,
                      status: StatusCode|
           -> Result<Value, Box<dyn std::error::Error>> {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(format!("/api/v1/{path}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &login.csrf_token)
                    .body(Body::from(data.to_string()))?,
            )
            .await?;
        let actual = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
        assert_eq!(actual, status, "{body:?}");
        Ok(if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body)?
        })
    };
    let mut payload = json!({"name":"edge","address":"192.0.2.1","api_port":9090,"tags":[],"country_code":"DE","lat":50.0,"lon":8.0});
    let edge = call(Method::POST, "nodes", payload.clone(), StatusCode::CREATED).await?;
    let path = format!("nodes/{}", edge["id"].as_str().ok_or("missing id")?);
    payload["api_port"] = json!(0);
    call(Method::PUT, &path, payload.clone(), StatusCode::BAD_REQUEST).await?;
    payload["api_port"] = json!(9091);
    payload["name"] = json!("renamed");
    call(Method::PUT, &path, payload.clone(), StatusCode::NO_CONTENT).await?;
    let nodes = call(Method::GET, "nodes", Value::Null, StatusCode::OK).await?;
    assert_eq!(nodes[1]["id"], edge["id"]);
    assert_eq!(nodes[1]["name"], "renamed");
    assert_eq!(nodes[1]["api_port"], 9091);
    let local = nodes[0]["id"].as_str().ok_or("missing local")?;
    payload["name"] = json!("forbidden");
    call(
        Method::PUT,
        &format!("nodes/{local}"),
        payload,
        StatusCode::CONFLICT,
    )
    .await?;
    let ib=call(Method::POST,"inbounds",json!({"tag":"test","protocol":"vless","listen":"0.0.0.0","port":443,"settings_json":"{}","tls_json":"{}","transport_json":"{}","sniff_enabled":false,"allow_all_users":true,"is_enabled":true}),StatusCode::CREATED).await?;
    let inbound_path = format!("inbounds/{}", ib["id"].as_str().ok_or("missing id")?);
    let mut renamed = ib.clone();
    renamed["tag"] = json!("public-name");
    renamed["remark"] = json!("public-name");
    call(
        Method::PUT,
        &inbound_path,
        renamed.clone(),
        StatusCode::NO_CONTENT,
    )
    .await?;
    renamed["tag"] = json!("new-listener");
    call(Method::PUT, &inbound_path, renamed, StatusCode::CONFLICT).await?;
    let saved = call(Method::GET, "inbounds", Value::Null, StatusCode::OK).await?;
    assert_eq!(saved[0]["tag"], "test");
    assert_eq!(saved[0]["remark"], "public-name");
    let route = format!(
        "hosts/{local}/{}",
        ib["id"].as_str().ok_or("missing inbound")?
    );
    let sub = call(
        Method::POST,
        "subscriptions",
        json!({"username":"alice","traffic_limit_gb":50,"expire_days":30,"ip_limit":2}),
        StatusCode::CREATED,
    )
    .await?;
    let links = format!(
        "subscriptions/{}/uris",
        sub["sub_token"].as_str().ok_or("missing token")?
    );
    let hosts = json!([{"label":"First","address":"a.example.com","port":8443},{"label":"Second","address":"b.example.com","port":null}]);
    let body = json!({"hosts":hosts,"previous":[]});
    call(Method::PUT, &route, body.clone(), StatusCode::NO_CONTENT).await?;
    call(Method::PUT, &route, body, StatusCode::CONFLICT).await?;
    let uris = call(Method::GET, &links, Value::Null, StatusCode::OK).await?;
    assert!(uris[0]["uri"].to_string().contains("a.example.com:8443"));
    assert!(uris[1]["uri"].to_string().contains("b.example.com:443"));
    let token = sub["sub_token"].as_str().ok_or("missing token")?;
    for fmt in ["raw", "base64", "clash", "singbox", "zurvan"] {
        assert_eq!(
            download(&app, token, fmt).await?.status(),
            StatusCode::OK,
            "{fmt}"
        );
    }
    assert_eq!(
        download(&app, token, "xray").await?.status(),
        StatusCode::NOT_ACCEPTABLE
    );
    call(
        Method::PUT,
        &route,
        json!({"previous":hosts,"hosts":[]}),
        StatusCode::NO_CONTENT,
    )
    .await?;
    let restored = call(Method::GET, &links, Value::Null, StatusCode::OK).await?;
    assert_eq!(restored.as_array().map(Vec::len), Some(0));
    empty_routes(&app, token).await
}

#[tokio::test]
async fn catalog_publication_and_concurrency() -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let app = test_app().await;
    let (cookie, login) = admin_session(&app).await?;
    let call = async |method: Method,
                      path: &str,
                      data: Value,
                      status: StatusCode|
           -> Result<Value, Box<dyn std::error::Error>> {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(format!("/api/v1/{path}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &login.csrf_token)
                    .body(Body::from(data.to_string()))?,
            )
            .await?;
        let actual = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
        assert_eq!(actual, status, "{body:?}");
        Ok(if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body)?
        })
    };
    let ib=call(Method::POST,"inbounds",json!({"tag":"test","protocol":"vless","listen":"0.0.0.0","port":443,"settings_json":"{}","tls_json":"{}","transport_json":"{\"type\":\"ws\"}","sniff_enabled":false,"allow_all_users":true,"is_enabled":true}),StatusCode::CREATED).await?;
    let sub = call(
        Method::POST,
        "subscriptions",
        json!({"username":"alice","traffic_limit_gb":50,"expire_days":30,"ip_limit":2}),
        StatusCode::CREATED,
    )
    .await?;
    let links = format!(
        "subscriptions/{}/uris",
        sub["sub_token"].as_str().ok_or("missing token")?
    );
    let mut data = json!({"version":0,"hosts":[{"id":uuid::Uuid::new_v4(),"inbound_id":ib["id"],"profile":{"remark":"A","addresses":["a.example","b.example"],"port":8443,"path":"/test","security":"tls","sni":["one.example"]}},{"id":uuid::Uuid::new_v4(),"inbound_id":ib["id"],"profile":{"remark":"B","addresses":["c.example"],"statuses":["on_hold"]}}]});
    let mut next = call(Method::PUT, "hosts", data.clone(), StatusCode::OK).await?;
    call(Method::PUT, "hosts", data.clone(), StatusCode::CONFLICT).await?;
    let uris = call(Method::GET, &links, Value::Null, StatusCode::OK).await?;
    assert_eq!(uris.as_array().map(Vec::len), Some(1));
    let uri = uris[0]["uri"].as_str().ok_or("missing uri")?;
    assert!(uri.contains("a.example:8443") || uri.contains("b.example:8443"));
    assert!(uri.contains("sni=one.example") && uri.contains("path=%2Ftest"));
    let template = uuid::Uuid::new_v4();
    call(Method::PUT,"client-templates",json!([{"id":template,"name":"Mobile","format":"singbox","label":"{INDEX} {NAME} {USERNAME}","port":8080,"interval":6,"shuffle":false}]),StatusCode::OK).await?;
    let token = sub["sub_token"].as_str().ok_or("missing token")?;
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/sub/{token}?format=profile-{template}"))
                .header(header::HOST, "panel.example")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["profile-update-interval"], "6");
    let config: Value =
        serde_json::from_slice(&axum::body::to_bytes(response.into_body(), usize::MAX).await?)?;
    assert_eq!(config["inbounds"][0]["listen_port"], 8080);
    assert_eq!(config["outbounds"][0]["tag"], "1 A alice");
    next["hosts"][0]["profile"]["disabled"] = json!(true);
    data = call(Method::PUT, "hosts", next, StatusCode::OK).await?;
    assert_eq!(
        call(Method::GET, &links, Value::Null, StatusCode::OK).await?,
        json!([])
    );
    data["hosts"][0]["profile"]["addresses"] = json!(["bad/path"]);
    call(Method::PUT, "hosts", data, StatusCode::BAD_REQUEST).await?;
    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn pasarguard_parity_preview_rbac_bulk_probe_and_backup()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let app = test_app().await;
    let (cookie, login) = admin_session(&app).await?;
    let call = async |method: Method,
                      path: &str,
                      data: Value,
                      status: StatusCode|
           -> Result<Value, Box<dyn std::error::Error>> {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(format!("/api/v1/{path}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &login.csrf_token)
                    .body(Body::from(data.to_string()))?,
            )
            .await?;
        let actual = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
        assert_eq!(actual, status, "{body:?}");
        Ok(if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body)?
        })
    };

    let ib = call(
        Method::POST,
        "inbounds",
        json!({"tag":"eu-xhttp","protocol":"vless","listen":"0.0.0.0","port":443,"settings_json":"{}","tls_json":"{\"security\":\"tls\",\"enabled\":true}","transport_json":"{\"type\":\"xhttp\",\"path\":\"/edge\"}","sniff_enabled":false,"allow_all_users":true,"is_enabled":true}),
        StatusCode::CREATED,
    )
    .await?;
    let sub = call(
        Method::POST,
        "subscriptions",
        json!({"username":"bob","traffic_limit_gb":20,"expire_days":15,"ip_limit":2}),
        StatusCode::CREATED,
    )
    .await?;
    let user_id = sub["id"].as_str().ok_or("missing user id")?;
    let active_host_id = uuid::Uuid::new_v4();
    let disabled_host_id = uuid::Uuid::new_v4();
    let expired_host_id = uuid::Uuid::new_v4();
    call(
        Method::PUT,
        "hosts",
        json!({
            "version": 0,
            "hosts": [
                {
                    "id": active_host_id,
                    "inbound_id": ib["id"],
                    "profile": {
                        "remark": "EU · {USERNAME} · {DATA_LEFT}",
                        "addresses": ["eu1.example.com", "eu2.example.com"],
                        "port": 8443,
                        "allow_insecure": true,
                        "xhttp_mode": "packet-up",
                        "statuses": ["active"]
                    }
                },
                {
                    "id": disabled_host_id,
                    "inbound_id": ib["id"],
                    "profile": {
                        "remark": "Disabled Host",
                        "addresses": ["off.example.com"],
                        "disabled": true
                    }
                },
                {
                    "id": expired_host_id,
                    "inbound_id": ib["id"],
                    "profile": {
                        "remark": "Renew Notice · {USERNAME}",
                        "addresses": ["renew.example.com"],
                        "statuses": ["expired"]
                    }
                }
            ]
        }),
        StatusCode::OK,
    )
    .await?;

    let preview = call(
        Method::GET,
        &format!("hosts/preview/{user_id}"),
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(preview["effective_status"], "active");
    assert_eq!(preview["published"].as_array().map(Vec::len), Some(1));
    let published_uri = preview["published"][0]["uri"]
        .as_str()
        .ok_or("missing uri")?;
    assert!(published_uri.contains("mode=packet-up"));
    assert!(published_uri.contains("allowInsecure=1"));
    let excluded = preview["excluded"].as_array().ok_or("missing excluded")?;
    assert_eq!(excluded.len(), 2);
    assert!(excluded.iter().any(|e| e["reason"] == "disabled_host"));
    assert!(excluded.iter().any(|e| e["reason"] == "status_mismatch"));

    call(
        Method::PUT,
        &format!("users/{user_id}"),
        json!({"status":"expired"}),
        StatusCode::OK,
    )
    .await?;
    let token = sub["sub_token"].as_str().ok_or("missing token")?;
    let exp_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/sub/{token}?format=raw"))
                .header(header::HOST, "panel.example")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(exp_resp.status(), StatusCode::OK);
    let exp_body = String::from_utf8(
        axum::body::to_bytes(exp_resp.into_body(), usize::MAX)
            .await?
            .to_vec(),
    )?;
    assert!(exp_body.contains("renew.example.com"));
    assert!(!exp_body.contains("eu1.example.com"));

    call(
        Method::POST,
        "users/bulk",
        json!({"ids":[user_id],"action":"extend_expire","delta_days":30}),
        StatusCode::NO_CONTENT,
    )
    .await?;
    call(
        Method::POST,
        "users/bulk",
        json!({"ids":[user_id],"action":"add_data","delta_gb":10}),
        StatusCode::NO_CONTENT,
    )
    .await?;
    let old_token = token.to_owned();
    call(
        Method::POST,
        "users/bulk",
        json!({"ids":[user_id],"action":"revoke_sub"}),
        StatusCode::NO_CONTENT,
    )
    .await?;
    let users = call(Method::GET, "users", Value::Null, StatusCode::OK).await?;
    let bob = users
        .as_array()
        .and_then(|arr| arr.iter().find(|u| u["username"] == "bob"))
        .ok_or("missing bob")?;
    assert_eq!(bob["status"], "active");
    assert_eq!(bob["traffic_limit_bytes"], 30_i64 << 30);
    assert_ne!(bob["sub_token"].as_str(), Some(old_token.as_str()));

    let operator = call(
        Method::POST,
        "admins",
        json!({"username":"hostops","password":"Password123!","role":"admin"}),
        StatusCode::CREATED,
    )
    .await?;
    let profile_id = uuid::Uuid::new_v4();
    call(
        Method::PUT,
        "access-profiles",
        json!({
            "id": profile_id,
            "name": "Host Editor",
            "permissions": {"hosts": "read", "monitoring": "read"},
            "admins": [operator["id"]]
        }),
        StatusCode::NO_CONTENT,
    )
    .await?;
    let op_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"username":"hostops","password":"Password123!"}).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(op_login.status(), StatusCode::OK);
    let op_cookie = op_login
        .headers()
        .get(header::SET_COOKIE)
        .ok_or("missing op cookie")?
        .to_str()?
        .split(';')
        .next()
        .ok_or("bad cookie")?
        .to_owned();
    let op_login_body: Value =
        serde_json::from_slice(&axum::body::to_bytes(op_login.into_body(), usize::MAX).await?)?;
    let op_csrf = op_login_body["csrf_token"].as_str().ok_or("missing csrf")?;

    let op_hosts = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/hosts")
                .header(header::COOKIE, &op_cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(op_hosts.status(), StatusCode::OK);

    let op_hosts_write = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/hosts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &op_cookie)
                .header("x-csrf-token", op_csrf)
                .body(Body::from(json!({"version":1,"hosts":[]}).to_string()))?,
        )
        .await?;
    assert_eq!(op_hosts_write.status(), StatusCode::FORBIDDEN);

    let perms = call(Method::GET, "auth/permissions", Value::Null, StatusCode::OK).await?;
    assert_eq!(perms["is_super_admin"], true);

    let probes = call(Method::POST, "nodes/probe", Value::Null, StatusCode::OK).await?;
    assert!(!probes.as_array().is_none_or(Vec::is_empty));

    let logs = call(Method::GET, "zurvan/logs", Value::Null, StatusCode::OK).await?;
    assert!(logs.is_array());
    let geo = call(Method::GET, "zurvan/geofiles", Value::Null, StatusCode::OK).await?;
    assert!(geo["rule_sets"].is_array());

    call(
        Method::POST,
        "inbound-groups",
        json!({"name":"VIP","description":"VIP group","is_disabled":false,"inbound_ids":[ib["id"]]}),
        StatusCode::CREATED,
    )
    .await?;
    let backup = call(
        Method::POST,
        "system/backups",
        Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    assert!(
        backup["encrypted_payload"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn local_node_assignment_split_ip_hosts_and_sub_branding()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let app = test_app().await;
    let (cookie, login) = admin_session(&app).await?;
    let call = async |method: Method,
                      path: &str,
                      data: Value,
                      status: StatusCode|
           -> Result<Value, Box<dyn std::error::Error>> {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(format!("/api/v1/{path}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &login.csrf_token)
                    .body(Body::from(data.to_string()))?,
            )
            .await?;
        let actual = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
        assert_eq!(actual, status, "{path}: {}", String::from_utf8_lossy(&body));
        Ok(if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body)?
        })
    };

    let inbound = call(
        Method::POST,
        "inbounds",
        json!({
            "tag": "split-host-test",
            "remark": "Split Test",
            "protocol": "vless",
            "listen": "0.0.0.0",
            "port": 18443,
            "sniff_enabled": false,
            "is_enabled": true,
            "allow_all_users": true,
            "share_address_strategy": "custom",
            "share_host_override": "198.51.100.10",
            "settings_json": "{\"encryption\":\"none\",\"decryption\":\"none\"}",
            "tls_json": json!({
                "security": "tls",
                "enabled": true,
                "certificate_path": "/tmp/cert.pem",
                "key_path": "/tmp/key.pem",
                "server_names": ["www.microsoft.com"],
                "alpn": ["h2"],
                "fingerprint": "chrome"
            }).to_string(),
            "transport_json": json!({
                "type": "xhttp",
                "path": "/splitpath",
                "mode": "stream-up",
                "download_settings": {
                    "server": "198.51.100.20",
                    "server_name": "www.microsoft.com"
                }
            }).to_string()
        }),
        StatusCode::CREATED,
    )
    .await?;

    let inbound_id = inbound["id"].as_str().ok_or("missing split id")?;
    let user = call(
        Method::POST,
        "users",
        json!({"username":"splituser","traffic_limit_bytes":0,"ip_limit":0,"reset_strategy":"no_reset","inbound_ids":[inbound_id]}),
        StatusCode::CREATED,
    )
    .await?;
    let token = user["sub_token"].as_str().ok_or("missing token")?;

    let initial_assignments = call(
        Method::GET,
        "nodes/assignments",
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    let local_id = initial_assignments["nodes"]
        .as_array()
        .and_then(|arr| arr.iter().find(|n| n["is_local"] == true))
        .and_then(|n| n["node_id"].as_str())
        .ok_or("missing local node id")?
        .to_owned();

    call(
        Method::PATCH,
        "nodes/assignments",
        json!([{"node_id": local_id, "inbound_id": inbound_id, "enabled": false}]),
        StatusCode::NO_CONTENT,
    )
    .await?;
    let assignments = call(
        Method::GET,
        "nodes/assignments",
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    let local_row = assignments["nodes"]
        .as_array()
        .and_then(|arr| arr.iter().find(|n| n["is_local"] == true))
        .ok_or("missing local row")?;
    assert!(
        !local_row["inbound_ids"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|v| v == inbound_id))
    );
    call(
        Method::PATCH,
        "nodes/assignments",
        json!([{"node_id": local_id, "inbound_id": inbound_id, "enabled": true}]),
        StatusCode::NO_CONTENT,
    )
    .await?;

    let host_id = uuid::Uuid::new_v4();
    let catalog = call(Method::GET, "hosts", Value::Null, StatusCode::OK).await?;
    call(
        Method::PUT,
        "hosts",
        json!({
            "version": catalog["version"],
            "hosts": [{
                "id": host_id,
                "inbound_id": inbound_id,
                "legacy_node_id": null,
                "profile": {
                    "remark": "Split Custom · {USERNAME}",
                    "addresses": ["203.0.113.10"],
                    "port": 20443,
                    "download_addresses": ["203.0.113.20"],
                    "download_sni": "cdn.example.com",
                    "download_port": 24443
                }
            }]
        }),
        StatusCode::OK,
    )
    .await?;

    call(
        Method::PUT,
        "subscriptions/settings",
        json!({
            "profile_title": "دیدوان VIP",
            "support_url": "https://t.me/didvan_support",
            "profile_web_page_url": "https://didvan.example",
            "announce": "خوش آمدید",
            "update_interval_hours": 6,
            "shuffle_configs": true
        }),
        StatusCode::OK,
    )
    .await?;

    let xray_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/sub/{token}?format=xray"))
                .header(header::HOST, "panel.example")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(xray_resp.status(), StatusCode::OK);
    assert!(
        xray_resp
            .headers()
            .get("profile-title")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("base64:"))
    );
    assert_eq!(
        xray_resp
            .headers()
            .get("support-url")
            .and_then(|v| v.to_str().ok()),
        Some("https://t.me/didvan_support")
    );
    assert_eq!(
        xray_resp
            .headers()
            .get("profile-update-interval")
            .and_then(|v| v.to_str().ok()),
        Some("6")
    );
    let xray_body: Value =
        serde_json::from_slice(&axum::body::to_bytes(xray_resp.into_body(), usize::MAX).await?)?;
    assert_eq!(xray_body["remarks"], "Split Custom · splituser");
    assert_eq!(
        xray_body["outbounds"][0]["settings"]["address"],
        "203.0.113.10"
    );
    assert_eq!(xray_body["outbounds"][0]["settings"]["port"], 20443);
    assert_eq!(
        xray_body["outbounds"][0]["streamSettings"]["xhttpSettings"]["downloadSettings"]["address"],
        "203.0.113.20"
    );
    assert_eq!(
        xray_body["outbounds"][0]["streamSettings"]["xhttpSettings"]["downloadSettings"]["port"],
        24443
    );
    assert_eq!(
        xray_body["outbounds"][0]["streamSettings"]["xhttpSettings"]["downloadSettings"]["tlsSettings"]
            ["serverName"],
        "cdn.example.com"
    );

    let no_host_ib = call(
        Method::POST,
        "inbounds",
        json!({
            "tag": "no-host-inbound",
            "remark": "Hidden Without Host",
            "protocol": "vless",
            "listen": "0.0.0.0",
            "port": 19443,
            "sniff_enabled": false,
            "is_enabled": true,
            "allow_all_users": true,
            "settings_json": "{}",
            "tls_json": "{\"security\":\"none\",\"enabled\":false}",
            "transport_json": "{\"type\":\"tcp\"}"
        }),
        StatusCode::CREATED,
    )
    .await?;
    assert!(no_host_ib["id"].is_string());

    let catalog2 = call(Method::GET, "hosts", Value::Null, StatusCode::OK).await?;
    call(
        Method::PUT,
        "hosts",
        json!({
            "version": catalog2["version"],
            "hosts": [{
                "id": host_id,
                "inbound_id": inbound_id,
                "legacy_node_id": null,
                "profile": {
                    "remark": "ExactLabelOnly",
                    "addresses": ["203.0.113.10"],
                    "port": 20443
                }
            }]
        }),
        StatusCode::OK,
    )
    .await?;
    let raw_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/sub/{token}?format=raw"))
                .header(header::HOST, "panel.example")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(raw_resp.status(), StatusCode::OK);
    let raw_body = String::from_utf8(
        axum::body::to_bytes(raw_resp.into_body(), usize::MAX)
            .await?
            .to_vec(),
    )?;
    assert_eq!(raw_body.lines().count(), 1, "{raw_body}");
    assert!(raw_body.trim().ends_with("#ExactLabelOnly"), "{raw_body}");
    assert!(!raw_body.contains("splituser"), "{raw_body}");
    assert!(!raw_body.contains("Hidden"), "{raw_body}");
    Ok(())
}

async fn authed_json(
    app: &axum::Router,
    cookie: &str,
    csrf: &str,
    method: Method,
    path: &str,
    data: serde_json::Value,
    expected: StatusCode,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let mut req = Request::builder()
        .method(method)
        .uri(format!("/api/v1/{path}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie)
        .header("x-csrf-token", csrf);
    if data.is_null() {
        req = req.header(header::ACCEPT, "application/json");
    }
    let body = if data.is_null() {
        Body::empty()
    } else {
        Body::from(data.to_string())
    };
    let resp = app.clone().oneshot(req.body(body)?).await?;
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await?;
    assert_eq!(
        status,
        expected,
        "{path}: {}",
        String::from_utf8_lossy(&bytes)
    );
    Ok(if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    })
}

async fn seed_open_inbound(
    app: &axum::Router,
    cookie: &str,
    csrf: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let ib = authed_json(
        app,
        cookie,
        csrf,
        Method::POST,
        "inbounds",
        serde_json::json!({
            "tag": format!("ib-{}", uuid::Uuid::new_v4().simple()),
            "remark": "Test Open Inbound",
            "protocol": "vless",
            "listen": "0.0.0.0",
            "port": 443,
            "sniff_enabled": true,
            "is_enabled": true,
            "allow_all_users": true,
            "settings_json": "{}",
            "tls_json": "{\"security\":\"none\",\"enabled\":false}",
            "transport_json": "{\"type\":\"tcp\"}"
        }),
        StatusCode::CREATED,
    )
    .await?;
    Ok(ib["id"].as_str().ok_or("missing ib id")?.to_owned())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn user_note_and_node_allowed_ips_backup_restore_roundtrip()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let (app, _) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let _ib_id = seed_open_inbound(&app, &cookie, &login.csrf_token).await?;
    let user = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "users",
        json!({
            "username": "noted_client",
            "traffic_limit_gb": 20,
            "expire_days": 15,
            "ip_limit": 2,
            "reset_strategy": "no_reset",
            "note": "VIP customer\nInvoice #42"
        }),
        StatusCode::CREATED,
    )
    .await?;
    assert_eq!(user["note"], "VIP customer\nInvoice #42");
    let expected_expire = user["expire_at"]
        .as_str()
        .ok_or("missing expire_at")?
        .to_owned();

    let node = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "nodes",
        json!({
            "name": "pinned-edge",
            "address": "198.51.100.10",
            "api_port": 9090,
            "tags": ["EU"],
            "country_code": "DE",
            "lat": 50.11,
            "lon": 8.68,
            "allowed_ips": ["198.51.100.10", "203.0.113.0/24", "198.51.100.10"]
        }),
        StatusCode::CREATED,
    )
    .await?;
    assert_eq!(
        node["allowed_ips"],
        json!(["198.51.100.10", "203.0.113.0/24"])
    );

    let backup = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "system/backups",
        Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    let encrypted = backup["encrypted_payload"]
        .as_str()
        .ok_or("missing encrypted_payload")?
        .to_owned();

    let r_node_id = node["id"].as_str().ok_or("missing node id")?;
    let r_user_id = user["id"].as_str().ok_or("missing user id")?;
    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::DELETE,
        &format!("nodes/{r_node_id}"),
        Value::Null,
        StatusCode::NO_CONTENT,
    )
    .await?;
    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::DELETE,
        &format!("subscriptions/{r_user_id}"),
        Value::Null,
        StatusCode::NO_CONTENT,
    )
    .await?;
    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "system/backups/restore",
        json!({ "encrypted_payload": encrypted }),
        StatusCode::OK,
    )
    .await?;
    let users = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        "users",
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    let restored_user = users
        .as_array()
        .and_then(|arr| arr.iter().find(|u| u["username"] == "noted_client"))
        .ok_or("restored user missing")?;
    assert_eq!(restored_user["note"], "VIP customer\nInvoice #42");
    assert_eq!(restored_user["expire_at"], expected_expire);

    let nodes = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        "nodes",
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    let restored_node = nodes
        .as_array()
        .and_then(|arr| arr.iter().find(|n| n["name"] == "pinned-edge"))
        .ok_or("restored node missing")?;
    assert_eq!(
        restored_node["allowed_ips"],
        json!(["198.51.100.10", "203.0.113.0/24"])
    );
    Ok(())
}

#[tokio::test]
async fn user_traffic_history_ranges_and_pruning() -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let _ib_id = seed_open_inbound(&app, &cookie, &login.csrf_token).await?;
    let user = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "users",
        json!({
            "username": "hist_user",
            "traffic_limit_gb": 50,
            "ip_limit": 1,
            "reset_strategy": "no_reset"
        }),
        StatusCode::CREATED,
    )
    .await?;
    let uid = uuid::Uuid::parse_str(user["id"].as_str().ok_or("missing id")?)?;
    let stale_hour = chrono::Utc::now().timestamp().div_euclid(3600) - 900;
    sqlx::query(
        "INSERT INTO user_traffic_history (user_id, bucket_hour, bytes_up, bytes_down) VALUES (?1, ?2, 111, 222)",
    )
    .bind(uid.to_string())
    .bind(stale_hour)
    .execute(state.db.pool())
    .await?;

    let snap = didvan_shared::TrafficSnapshot {
        runtime_id: uuid::Uuid::new_v4(),
        durable: false,
        applied_lease: None,
        raw_users: None,
        users: vec![didvan_shared::AgentTrafficDelta {
            name: "hist_user".to_owned(),
            bytes_up: 1024,
            bytes_down: 4096,
            unsettled: 0,
        }],
        inbounds: vec![],
    };
    let _ = state.db.apply_snapshot_detailed(None, &snap).await?;

    let stale_left: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_traffic_history WHERE user_id = ?1 AND bucket_hour = ?2",
    )
    .bind(uid.to_string())
    .bind(stale_hour)
    .fetch_one(state.db.pool())
    .await?;
    assert_eq!(stale_left, 0);

    for (range, expected_len) in [("24h", 24usize), ("7d", 7), ("30d", 30)] {
        let pts = authed_json(
            &app,
            &cookie,
            &login.csrf_token,
            Method::GET,
            &format!("users/{uid}/traffic?range={range}"),
            Value::Null,
            StatusCode::OK,
        )
        .await?;
        let arr = pts.as_array().ok_or("expected array")?;
        assert_eq!(arr.len(), expected_len, "range={range}");
        let up_sum: i64 = arr.iter().filter_map(|p| p["bytes_up"].as_i64()).sum();
        let down_sum: i64 = arr.iter().filter_map(|p| p["bytes_down"].as_i64()).sum();
        assert_eq!(up_sum, 1024);
        assert_eq!(down_sum, 4096);
    }

    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        &format!("users/{uid}/traffic?range=99d"),
        Value::Null,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn node_ip_pinning_audit_log_and_agent_key_rotation() -> Result<(), Box<dyn std::error::Error>>
{
    use serde_json::{Value, json};
    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let pinned = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "nodes",
        json!({
            "name": "edge-pinned",
            "address": "198.51.100.5",
            "api_port": 9090,
            "tags": [],
            "country_code": "FI",
            "lat": 60.17,
            "lon": 24.94,
            "allowed_ips": ["198.51.100.0/24"]
        }),
        StatusCode::CREATED,
    )
    .await?;
    let pinned_id = pinned["id"].as_str().ok_or("missing pinned id")?;

    let open_node = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "nodes",
        json!({
            "name": "edge-open",
            "address": "203.0.113.5",
            "api_port": 9090,
            "tags": [],
            "country_code": "NL",
            "lat": 52.37,
            "lon": 4.89,
            "allowed_ips": []
        }),
        StatusCode::CREATED,
    )
    .await?;
    let open_id = open_node["id"].as_str().ok_or("missing open id")?;

    let key1 = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        &format!("nodes/{pinned_id}/agent-key/rotate"),
        Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    let tok1 = key1["raw_token"].as_str().ok_or("missing tok1")?.to_owned();

    let key2 = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        &format!("nodes/{pinned_id}/agent-key/rotate"),
        Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    let tok2 = key2["raw_token"].as_str().ok_or("missing tok2")?.to_owned();
    assert_ne!(tok1, tok2);

    let ledger = uuid::Uuid::new_v4();
    let prev = uuid::Uuid::nil();
    let sync_uri = format!("/api/v1/agent/sync?previous_lease={prev}&ledger={ledger}");

    let old_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&sync_uri)
                .header("x-api-key", &tok1)
                .header("x-forwarded-for", "198.51.100.42")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(old_resp.status(), StatusCode::UNAUTHORIZED);

    let blocked_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&sync_uri)
                .header("x-api-key", &tok2)
                .header("x-forwarded-for", "203.0.113.9")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(blocked_resp.status(), StatusCode::FORBIDDEN);

    let allowed_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&sync_uri)
                .header("x-api-key", &tok2)
                .header("x-forwarded-for", "198.51.100.42")
                .body(Body::empty())?,
        )
        .await?;
    assert!(!matches!(
        allowed_resp.status(),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
    ));

    let open_key = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        &format!("nodes/{open_id}/agent-key/rotate"),
        Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    let open_tok = open_key["raw_token"].as_str().ok_or("missing open tok")?;
    let open_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&sync_uri)
                .header("x-api-key", open_tok)
                .header("x-forwarded-for", "203.0.113.9")
                .body(Body::empty())?,
        )
        .await?;
    assert!(!matches!(
        open_resp.status(),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
    ));

    let rejected_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE action = 'agent.ip_rejected' AND target_id = ?1",
    )
    .bind(pinned_id)
    .fetch_one(state.db.pool())
    .await?;
    assert_eq!(rejected_count, 1);
    let rotated_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE action = 'node.agent_key_rotated' AND target_id = ?1",
    )
    .bind(pinned_id)
    .fetch_one(state.db.pool())
    .await?;
    assert_eq!(rotated_count, 2);
    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn host_mux_fragment_and_multiformat_preview_debugger()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let (app, _) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let ib = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "inbounds",
        json!({
            "tag": "vless-tls-main",
            "remark": "VLESS TLS Main",
            "protocol": "vless",
            "listen": "0.0.0.0",
            "port": 443,
            "sniff_enabled": true,
            "is_enabled": true,
            "allow_all_users": true,
            "settings_json": "{}",
            "tls_json": "{\"security\":\"tls\",\"enabled\":true,\"server_names\":[\"sni.example.com\"]}",
            "transport_json": "{\"type\":\"ws\",\"path\":\"/ws\"}"
        }),
        StatusCode::CREATED,
    )
    .await?;
    let ib_id = ib["id"].as_str().ok_or("missing ib id")?;
    let user = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "users",
        json!({
            "username": "mux_user",
            "traffic_limit_gb": 10,
            "ip_limit": 0,
            "reset_strategy": "no_reset",
            "inbound_ids": [ib_id]
        }),
        StatusCode::CREATED,
    )
    .await?;
    let uid = user["id"].as_str().ok_or("missing user id")?;
    let catalog = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        "hosts",
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::PUT,
        "hosts",
        json!({
            "version": catalog["version"],
            "hosts": [{
                "id": uuid::Uuid::new_v4(),
                "inbound_id": ib_id,
                "legacy_node_id": null,
                "profile": {
                    "remark": "MuxFrag · {USERNAME}",
                    "addresses": ["198.51.100.20"],
                    "port": 8443,
                    "mux_enabled": true,
                    "mux_concurrency": 16,
                    "fragment_packets": "tlshello",
                    "fragment_length": "50-100",
                    "fragment_interval": "10-20"
                }
            }]
        }),
        StatusCode::OK,
    )
    .await?;
    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::PUT,
        "subscriptions/settings",
        json!({
            "profile_title": "Didvan Debug",
            "support_url": "https://t.me/debug_support",
            "profile_web_page_url": "https://debug.example",
            "announce": "Maintenance Friday",
            "update_interval_hours": 4,
            "shuffle_configs": false
        }),
        StatusCode::OK,
    )
    .await?;

    let xray_prev = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        &format!("hosts/preview/{uid}?format=xray"),
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(xray_prev["selected_format"], "xray");
    assert_eq!(
        xray_prev["response_headers"]["support-url"],
        "https://t.me/debug_support"
    );
    assert_eq!(
        xray_prev["response_headers"]["profile-update-interval"],
        "4"
    );
    assert!(
        xray_prev["response_headers"]["profile-title"]
            .as_str()
            .is_some_and(|s| s.starts_with("base64:"))
    );
    assert!(
        xray_prev["response_headers"]["announce"]
            .as_str()
            .is_some_and(|s| s.starts_with("base64:"))
    );
    let xray_doc: Value = serde_json::from_str(
        xray_prev["rendered_payload"]
            .as_str()
            .ok_or("missing xray payload")?,
    )?;
    assert_eq!(xray_doc["outbounds"][0]["mux"]["enabled"], true);
    assert_eq!(xray_doc["outbounds"][0]["mux"]["concurrency"], 16);
    assert_eq!(
        xray_doc["outbounds"][0]["streamSettings"]["sockopt"]["dialerProxy"],
        "fragment"
    );
    assert_eq!(
        xray_doc["outbounds"][1]["settings"]["fragment"]["packets"],
        "tlshello"
    );
    assert_eq!(
        xray_doc["outbounds"][1]["settings"]["fragment"]["length"],
        "50-100"
    );

    let sb_prev = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        &format!("hosts/preview/{uid}?format=singbox"),
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    let sb_doc: Value = serde_json::from_str(
        sb_prev["rendered_payload"]
            .as_str()
            .ok_or("missing singbox payload")?,
    )?;
    assert_eq!(sb_doc["outbounds"][0]["tls"]["fragment"], true);
    assert_eq!(sb_doc["outbounds"][0]["multiplex"]["enabled"], true);
    assert_eq!(sb_doc["outbounds"][0]["multiplex"]["max_streams"], 16);

    let raw_prev = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        &format!("hosts/preview/{uid}?format=raw"),
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert!(
        raw_prev["rendered_payload"]
            .as_str()
            .is_some_and(|s| s.contains("fragment=50-100%2C10-20%2Ctlshello"))
    );

    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::GET,
        &format!("hosts/preview/{uid}?format=nope"),
        Value::Null,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    Ok(())
}

#[tokio::test]
async fn public_portal_sub_settings_hwid_and_failed_login_alert_cooldown()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let _ib_id = seed_open_inbound(&app, &cookie, &login.csrf_token).await?;
    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::PUT,
        "subscriptions/settings",
        json!({
            "profile_title": "Brand Portal",
            "support_url": "https://t.me/brand_support",
            "profile_web_page_url": "https://brand.example",
            "announce": "Welcome notice",
            "update_interval_hours": 12,
            "shuffle_configs": false
        }),
        StatusCode::OK,
    )
    .await?;
    let user = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::POST,
        "users",
        json!({
            "username": "hwid_portal",
            "traffic_limit_gb": 5,
            "ip_limit": 2,
            "reset_strategy": "no_reset"
        }),
        StatusCode::CREATED,
    )
    .await?;
    let uid = user["id"].as_str().ok_or("missing uid")?;
    let token = user["sub_token"].as_str().ok_or("missing token")?;
    let _ = authed_json(
        &app,
        &cookie,
        &login.csrf_token,
        Method::PUT,
        &format!("subscriptions/{uid}/activity"),
        json!({ "limit": 2 }),
        StatusCode::OK,
    )
    .await?;

    let portal_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/public/sub/{token}"))
                .header(header::HOST, "brand.example")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(portal_resp.status(), StatusCode::OK);
    let portal: Value =
        serde_json::from_slice(&axum::body::to_bytes(portal_resp.into_body(), usize::MAX).await?)?;
    assert_eq!(portal["profile_title"], "Brand Portal");
    assert_eq!(portal["support_url"], "https://t.me/brand_support");
    assert_eq!(portal["profile_web_page_url"], "https://brand.example");
    assert_eq!(portal["announce"], "Welcome notice");
    assert_eq!(portal["device_limit"], 2);
    assert_eq!(portal["registered_devices"], 0);
    assert_eq!(portal["uris"], json!([]));

    let mut rx = state.events.subscribe();
    for _ in 0..4 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-forwarded-for", "198.51.100.77")
                    .body(Body::from(
                        json!({"username":"tester","password":"wrong-password"}).to_string(),
                    ))?,
            )
            .await?;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }
    let mut login_alerts = 0usize;
    while let Ok(ev) = rx.try_recv() {
        if let didvan_shared::WsServerEvent::Alert(a) = ev
            && a.title == "Repeated Failed Admin Logins"
        {
            login_alerts += 1;
        }
    }
    assert_eq!(login_alerts, 1);
    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn routing_outbound_node_scopes_updates_trace_and_nested_toml()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    let (app, _state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let csrf = login.csrf_token.as_str();

    let node_json = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "nodes",
        json!({
            "name": "de-edge-01",
            "address": "198.51.100.10",
            "api_port": 9090,
            "tags": ["eu"]
        }),
        StatusCode::CREATED,
    )
    .await?;
    let edge_node_id = node_json["id"]
        .as_str()
        .ok_or("missing node id")?
        .to_owned();

    let ob_json = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "outbounds",
        json!({
            "tag": "de-vless-exit",
            "protocol": "vless",
            "settings_json": json!({
                "server": "198.51.100.20",
                "server_port": 443,
                "uuid": "7c1b3e9a-2d4f-4a6b-9c8e-1f2a3b4c5d6e",
                "tls": {
                    "enabled": true,
                    "server_name": "www.cloudflare.com",
                    "reality": {
                        "enabled": true,
                        "public_key": "pub-key-sample",
                        "short_id": "a1b2c3d4"
                    }
                }
            }).to_string(),
            "is_default": false,
            "node_ids": [edge_node_id]
        }),
        StatusCode::CREATED,
    )
    .await?;
    let ob_id = ob_json["id"].as_str().ok_or("missing ob id")?.to_owned();
    assert_eq!(ob_json["node_ids"], json!([edge_node_id]));

    let ob_updated = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        &format!("outbounds/{ob_id}"),
        json!({
            "tag": "de-vless-exit",
            "protocol": "vless",
            "settings_json": ob_json["settings_json"],
            "is_default": false,
            "node_ids": []
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(ob_updated["node_ids"], json!([]));

    let rule_json = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "routing-rules",
        json!({
            "priority": 10,
            "name": "Scoped AI Rule",
            "match_json": json!({
                "inbound": ["vless-reality-443"],
                "domain": ["chatgpt.com"]
            }).to_string(),
            "outbound_tag": "de-vless-exit",
            "is_enabled": true,
            "node_ids": [edge_node_id]
        }),
        StatusCode::CREATED,
    )
    .await?;
    let rule_id = rule_json["id"]
        .as_str()
        .ok_or("missing rule id")?
        .to_owned();

    let hit_json = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "diagnostics/route-trace",
        json!({
            "domain": "chatgpt.com",
            "node_id": edge_node_id,
            "inbound": "vless-reality-443"
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(hit_json["outbound_tag"], "de-vless-exit");
    assert_eq!(hit_json["matched_priority"], 10);

    let miss_json = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "diagnostics/route-trace",
        json!({
            "domain": "chatgpt.com",
            "node_id": edge_node_id,
            "inbound": "other-inbound"
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(miss_json["outbound_tag"], "direct");

    let rule_updated = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        &format!("routing-rules/{rule_id}"),
        json!({
            "priority": 25,
            "name": "Scoped AI Rule Updated",
            "match_json": rule_json["match_json"],
            "outbound_tag": "de-vless-exit",
            "is_enabled": true,
            "node_ids": []
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(rule_updated["priority"], 25);

    let synth_json = authed_json(
        &app,
        &cookie,
        csrf,
        Method::GET,
        "config/synthesize",
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    let toml_text = synth_json["config_toml"].as_str().unwrap_or_default();
    assert!(toml_text.contains("[outbounds.tls]"));
    assert!(toml_text.contains("[outbounds.tls.reality]"));
    assert!(toml_text.contains("public_key = \"pub-key-sample\""));
    Ok(())
}

mod stabilization;

#[tokio::test]
async fn existing_and_managed_routes_have_separate_contracts()
-> Result<(), Box<dyn std::error::Error>> {
    let app = test_app().await;
    let (cookie, _) = admin_session(&app).await?;
    for (route, key) in [
        ("tunnels", None),
        ("managed-tunnels", Some("peers")),
        ("traffic/quality-control", Some("summary")),
        ("routing/smart-iran", Some("rule_sets")),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/{route}"))
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(response.status(), StatusCode::OK, "{route}");
        let bytes = axum::body::to_bytes(response.into_body(), 1_048_576).await?;
        let body: serde_json::Value = serde_json::from_slice(&bytes)?;
        match key {
            Some(name) => assert!(body.get(name).is_some(), "{route}"),
            None => assert!(body.is_array(), "{route}"),
        }
    }
    Ok(())
}

#[tokio::test]
async fn installer_download_is_scoped_and_pinned() -> Result<(), Box<dyn std::error::Error>> {
    use sha2::{Digest, Sha256};
    let (_, mut state) = test_app_with_state().await;
    state.panel_path = "/control".into();
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("installer");
    let payload = b"fixture only";
    let digest = format!("{:x}", Sha256::digest(payload));
    std::fs::write(&file, payload)?;
    let get = |path| Request::get(path).body(Body::empty());
    let path = "/control/tht-install.sh";
    assert!(state.load_tunnel_installer(&file, &"0".repeat(64)).is_err());
    let missing = build_router(state.clone()).oneshot(get(path)?).await?;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    state.load_tunnel_installer(&file, &digest)?;
    std::fs::write(&file, b"changed")?;
    let app = build_router(state);
    let response = app.clone().oneshot(get("/tht-install.sh")?).await?;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let response = app.oneshot(get(path)?).await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let received = axum::body::to_bytes(response.into_body(), 1024).await?;
    assert_eq!(received.as_ref(), payload);
    Ok(())
}

#[tokio::test]
async fn g2_analytics_online_ips_admin_usage_and_cleanup_flow()
-> Result<(), Box<dyn std::error::Error>> {
    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let csrf = login.csrf_token;
    let local_id = state.db.ensure_local_node().await?;

    let reseller_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/admins")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"reseller_g2","password":"ResellerPassword123!","role":"reseller"}"#,
                ))?,
        )
        .await?;
    assert_eq!(reseller_resp.status(), StatusCode::CREATED);
    let reseller_body = axum::body::to_bytes(reseller_resp.into_body(), 1_048_576).await?;
    let reseller: didvan_shared::AdminView = serde_json::from_slice(&reseller_body)?;

    let user = state
        .db
        .create_user(
            "g2_user",
            None,
            "active",
            0,
            None,
            None,
            0,
            "g2-sub-token",
            "none",
            Some(reseller.id),
        )
        .await?;

    let snap = didvan_shared::TrafficSnapshot {
        runtime_id: uuid::Uuid::new_v4(),
        durable: false,
        applied_lease: None,
        raw_users: None,
        users: vec![didvan_shared::AgentTrafficDelta {
            name: "g2_user".into(),
            bytes_up: 4096,
            bytes_down: 8192,
            unsettled: 0,
        }],
        inbounds: vec![],
    };
    state.db.apply_snapshot(None, &snap).await?;

    let now = chrono::Utc::now().timestamp();
    state
        .db
        .record_user_count_sample(now - 300, "all", 5, 1, 2)
        .await?;
    state
        .db
        .record_node_resource_sample(local_id, now - 300, 32.5, 512_000_000, 2_048_000_000, 1200, 2400, 7)
        .await?;
    state.update_node_online_ips(
        "local",
        std::collections::BTreeMap::from([(
            "g2_user".to_owned(),
            vec!["198.51.100.10".to_owned(), "203.0.113.5".to_owned()],
        )]),
    );

    let stats_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/system/users-stats")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(stats_resp.status(), StatusCode::OK);
    let stats_bytes = axum::body::to_bytes(stats_resp.into_body(), 1_048_576).await?;
    let users_stats: didvan_shared::SystemUsersStatsResponse = serde_json::from_slice(&stats_bytes)?;
    assert_eq!(users_stats.total_users, 1);
    assert_eq!(users_stats.active_users, 1);

    let workers_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/system/workers-health")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(workers_resp.status(), StatusCode::OK);
    let workers_bytes = axum::body::to_bytes(workers_resp.into_body(), 1_048_576).await?;
    let workers: didvan_shared::WorkersHealthResponse = serde_json::from_slice(&workers_bytes)?;
    assert_eq!(workers.workers.len(), 4);

    let counts_bad = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/stats/users/counts?metric=online&period=minute&start={}&end={}",
                now - 400_000,
                now
            ))
            .header(header::COOKIE, &cookie)
            .body(Body::empty())?,
        )
        .await?;
    assert_eq!(counts_bad.status(), StatusCode::BAD_REQUEST);

    let counts_ok = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/stats/users/counts?metric=online&period=hour&start={}&end={}",
                now - 7200,
                now + 60
            ))
            .header(header::COOKIE, &cookie)
            .body(Body::empty())?,
        )
        .await?;
    assert_eq!(counts_ok.status(), StatusCode::OK);
    let counts_bytes = axum::body::to_bytes(counts_ok.into_body(), 1_048_576).await?;
    let counts: didvan_shared::UserCountSeriesResponse = serde_json::from_slice(&counts_bytes)?;
    assert_eq!(counts.count_during_period, 5);

    let ips_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/users/{}/online-ips", user.id))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(ips_resp.status(), StatusCode::OK);
    let ips_bytes = axum::body::to_bytes(ips_resp.into_body(), 1_048_576).await?;
    let ips: didvan_shared::UserOnlineIpsResponse = serde_json::from_slice(&ips_bytes)?;
    assert_eq!(ips.total_ips, 2);
    assert_eq!(ips.nodes.len(), 1);

    let admin_usage_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/admins/{}/usage?period=hour", reseller.id))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(admin_usage_resp.status(), StatusCode::OK);
    let admin_usage_bytes = axum::body::to_bytes(admin_usage_resp.into_body(), 1_048_576).await?;
    let admin_usage: didvan_shared::AdminUsageResponse = serde_json::from_slice(&admin_usage_bytes)?;
    assert_eq!(admin_usage.used_traffic_bytes, 12_288);
    assert_eq!(admin_usage.lifetime_used_traffic_bytes, 12_288);

    let reset_resp = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/admins/{}/reset-usage", reseller.id))
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(reset_resp.status(), StatusCode::OK);
    let reset_bytes = axum::body::to_bytes(reset_resp.into_body(), 1_048_576).await?;
    let reset_admin: didvan_shared::AdminView = serde_json::from_slice(&reset_bytes)?;
    assert_eq!(reset_admin.used_traffic_bytes, 0);
    assert_eq!(reset_admin.lifetime_used_traffic_bytes, 12_288);

    let rt_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/nodes/realtime-stats")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(rt_resp.status(), StatusCode::OK);

    let node_stats_resp = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/nodes/{}/stats?period=hour&start={}&end={}",
                local_id,
                now - 7200,
                now + 60
            ))
            .header(header::COOKIE, &cookie)
            .body(Body::empty())?,
        )
        .await?;
    assert_eq!(node_stats_resp.status(), StatusCode::OK);
    let node_stats_bytes = axum::body::to_bytes(node_stats_resp.into_body(), 1_048_576).await?;
    let node_stats: didvan_shared::NodeResourceStatsResponse =
        serde_json::from_slice(&node_stats_bytes)?;
    assert_eq!(node_stats.points.len(), 1);

    let node_usage_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/nodes/usage?node_id={local_id}&period=hour"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(node_usage_resp.status(), StatusCode::OK);

    let pub_usage_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/public/sub/g2-sub-token/usage?range=24h").body(Body::empty())?,
        )
        .await?;
    assert_eq!(pub_usage_resp.status(), StatusCode::OK);

    let bad_cleanup_resp = app
        .clone()
        .oneshot(
            Request::put("/api/v1/system/cleanup-settings")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"expired_users_retention_days":null,"include_limited_users":false,"usage_history_retention_days":90,"node_stats_retention_days":30,"usage_rollup_hourly_after_days":30,"usage_rollup_half_day_after_days":10,"usage_rollup_daily_after_days":90,"reset_usage_clean_chart_data":false,"record_node_stats":true}"#,
                ))?,
        )
        .await?;
    assert_eq!(bad_cleanup_resp.status(), StatusCode::BAD_REQUEST);

    let ok_cleanup_resp = app
        .clone()
        .oneshot(
            Request::put("/api/v1/system/cleanup-settings")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"expired_users_retention_days":60,"include_limited_users":true,"usage_history_retention_days":90,"node_stats_retention_days":30,"usage_rollup_hourly_after_days":7,"usage_rollup_half_day_after_days":30,"usage_rollup_daily_after_days":90,"reset_usage_clean_chart_data":true,"record_node_stats":true}"#,
                ))?,
        )
        .await?;
    assert_eq!(ok_cleanup_resp.status(), StatusCode::OK);

    let run_cleanup_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/system/cleanup/run")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(run_cleanup_resp.status(), StatusCode::OK);

    Ok(())
}

#[tokio::test]
async fn g1_structured_webhooks_hmac_outbox_and_thresholds_flow()
-> Result<(), Box<dyn std::error::Error>> {
    use std::sync::{Arc, Mutex};
    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let csrf = login.csrf_token;

    let received: Arc<Mutex<Vec<(String, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let capture = Arc::clone(&received);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let receiver = axum::Router::new().route(
        "/hook",
        axum::routing::post(
            move |headers: axum::http::HeaderMap, body: String| {
                let cap = Arc::clone(&capture);
                async move {
                    let event = headers
                        .get("x-didvan-event")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default()
                        .to_owned();
                    let sig = headers
                        .get("x-didvan-signature")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default()
                        .to_owned();
                    if let Ok(mut guard) = cap.lock() {
                        guard.push((event, sig, body));
                    }
                    StatusCode::OK
                }
            },
        ),
    );
    tokio::spawn(async move {
        let _ = axum::serve(listener, receiver).await;
    });

    let hook_url = format!("http://{addr}/hook");
    let save_wh = app
        .clone()
        .oneshot(
            Request::put("/api/v1/webhooks/settings")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "enable": true,
                        "webhooks": [{ "url": hook_url, "secret": "g1-hmac-secret" }],
                        "days_left": [3, 1],
                        "usage_percent": [80, 90],
                        "timeout_secs": 5,
                        "max_retries": 3,
                        "proxy_url": ""
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(save_wh.status(), StatusCode::OK);

    let test_wh = app
        .clone()
        .oneshot(
            Request::post("/api/v1/webhooks/test")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(test_wh.status(), StatusCode::NO_CONTENT);

    let user = state
        .db
        .create_user(
            "wh_threshold_user",
            None,
            "active",
            1000,
            Some(chrono::Utc::now() + chrono::Duration::hours(36)),
            None,
            0,
            "wh-tok",
            "none",
            None,
        )
        .await?;
    sqlx::query("UPDATE users SET traffic_used_bytes = 850 WHERE id = ?1")
        .bind(user.id.to_string())
        .execute(state.db.pool())
        .await?;

    didvan_server::webhooks::evaluate_threshold_reminders(&state).await;
    didvan_server::webhooks::evaluate_threshold_reminders(&state).await;
    let delivered = didvan_server::webhooks::process_due_webhooks(&state).await;
    assert_eq!(delivered, 2);

    let events: Vec<String> = received
        .lock()
        .map(|g| {
            for (_, sig, _) in g.iter() {
                assert!(sig.starts_with("sha256="));
            }
            g.iter().map(|(e, _, _)| e.clone()).collect()
        })
        .unwrap_or_default();
    assert!(events.contains(&"system.webhook_test".to_owned()));
    assert!(events.contains(&"user.reached_usage_percent".to_owned()));
    assert!(events.contains(&"user.reached_days_left".to_owned()));
    assert_eq!(events.len(), 3);

    let outbox_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/webhooks/outbox")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(outbox_resp.status(), StatusCode::OK);
    let outbox_bytes = axum::body::to_bytes(outbox_resp.into_body(), 1_048_576).await?;
    let outbox: Vec<didvan_shared::WebhookOutboxItem> = serde_json::from_slice(&outbox_bytes)?;
    assert_eq!(outbox.len(), 3);
    assert!(outbox.iter().all(|item| item.status == "delivered"));

    let adv_resp = app
        .clone()
        .oneshot(
            Request::put("/api/v1/notifications/advanced")
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", &csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "notify_telegram": false,
                        "notify_discord": false,
                        "telegram_bot_token": "",
                        "telegram_chat_id": "-10012345",
                        "telegram_topic_id": 42,
                        "discord_webhook_url": "",
                        "proxy_url": "http://127.0.0.1:8080",
                        "max_retries": 3,
                        "routes": {
                            "user": { "telegram_chat_id": "-100999", "telegram_topic_id": 7, "discord_webhook_url": "" },
                            "admin": { "telegram_chat_id": "", "telegram_topic_id": null, "discord_webhook_url": "" },
                            "node": { "telegram_chat_id": "", "telegram_topic_id": null, "discord_webhook_url": "" },
                            "core": { "telegram_chat_id": "", "telegram_topic_id": null, "discord_webhook_url": "" },
                            "group": { "telegram_chat_id": "", "telegram_topic_id": null, "discord_webhook_url": "" },
                            "host": { "telegram_chat_id": "", "telegram_topic_id": null, "discord_webhook_url": "" },
                            "api_key": { "telegram_chat_id": "", "telegram_topic_id": null, "discord_webhook_url": "" }
                        },
                        "events": {
                            "user_created": true,
                            "user_updated": true,
                            "user_deleted": true,
                            "user_status_change": true,
                            "user_reset_usage": true,
                            "user_next_plan": true,
                            "user_sub_revoked": true,
                            "reached_usage_percent": true,
                            "reached_days_left": true,
                            "admin_login": true,
                            "admin_usage_warning": true,
                            "admin_usage_warning_percentages": [80, 95],
                            "node_offline": true,
                            "node_recovered": true,
                            "node_quota": true,
                            "entity_crud": true
                        }
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(adv_resp.status(), StatusCode::OK);

    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn g3_sub_rules_formats_apps_templates_branding_and_hwid_flow()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::json;
    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let csrf = login.csrf_token.as_str();

    let created_ss = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "inbounds",
        json!({
            "tag": "ss-g3-8388",
            "allow_all_users": true,
            "protocol": "shadowsocks",
            "listen": "0.0.0.0",
            "port": 8388,
            "settings_json": "{\"method\":\"chacha20-ietf-poly1305\"}",
            "tls_json": "{}",
            "transport_json": "{}",
            "sniff_enabled": false,
            "is_enabled": true
        }),
        StatusCode::CREATED,
    )
    .await?;
    assert_eq!(created_ss["tag"], "ss-g3-8388");

    let created_wg = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "inbounds",
        json!({
            "tag": "wg-g3-51820",
            "allow_all_users": true,
            "protocol": "wire-guard",
            "listen": "0.0.0.0",
            "port": 51820,
            "settings_json": "{\"public_key\":\"dGVzdC1zZXJ2ZXItcHVibGljLWtleS0wMDAwMDAwMDAwMDAw\"}",
            "tls_json": "{}",
            "transport_json": "{}",
            "sniff_enabled": false,
            "is_enabled": true
        }),
        StatusCode::CREATED,
    )
    .await?;
    assert_eq!(created_wg["tag"], "wg-g3-51820");

    let _saved_hosts = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        "hosts",
        json!({
            "version": 0,
            "hosts": [
                {
                    "id": uuid::Uuid::new_v4(),
                    "inbound_id": created_ss["id"],
                    "profile": { "remark": "SS Outline", "addresses": ["ss.g3.test"] }
                },
                {
                    "id": uuid::Uuid::new_v4(),
                    "inbound_id": created_wg["id"],
                    "profile": { "remark": "WG Edge", "addresses": ["wg.g3.test"] }
                }
            ]
        }),
        StatusCode::OK,
    )
    .await?;

    let user = state
        .db
        .create_user(
            "g3_sub_user",
            None,
            "active",
            10_737_418_240,
            Some(chrono::Utc::now() + chrono::Duration::days(30)),
            None,
            0,
            "g3-sub-token",
            "none",
            None,
        )
        .await?;

    let save_adv = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        "subscriptions/advanced-settings",
        json!({
            "url_prefix": "",
            "announce_url": "https://status.didvan.test",
            "header_placement": "body_start",
            "response_headers": { "X-Custom-Brand": "DidvanG3" },
            "rules": [
                { "pattern": "BadScraper/*", "target": "block", "response_headers": {} },
                { "pattern": "OutlineClient/*", "target": "outline", "response_headers": {} }
            ],
            "manual_sub_request": {
                "raw": false,
                "base64": true,
                "xray": true,
                "wireguard": true,
                "singbox": true,
                "clash": true,
                "clash_meta": true,
                "outline": true,
                "zurvan": true
            },
            "applications": [
                {
                    "name": "Happ HWID",
                    "icon_url": "",
                    "import_url": "happ://add/{url}",
                    "description": { "en": "Supports HWID" },
                    "recommended": true,
                    "show_when_hwid_enabled": true,
                    "platform": "ios",
                    "download_links": []
                },
                {
                    "name": "Legacy App",
                    "icon_url": "",
                    "import_url": "legacy://{url}",
                    "description": { "en": "No HWID" },
                    "recommended": false,
                    "show_when_hwid_enabled": false,
                    "platform": "windows",
                    "download_links": []
                }
            ],
            "allow_browser_config": true,
            "disable_sub_template": false,
            "clients_limit": 10,
            "custom_variables": [
                { "key": "BRAND_TAG", "value": "G3PRO" }
            ],
            "hwid": {
                "enabled": true,
                "forced": false,
                "require_hwid_for_manual_sub": false,
                "fallback_limit": 2,
                "min_limit": 1,
                "max_limit": 5
            }
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(save_adv["header_placement"], "body_start");

    let blocked = app
        .clone()
        .oneshot(
            Request::get("/sub/g3-sub-token")
                .header(header::USER_AGENT, "BadScraper/1.0")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(blocked.status(), StatusCode::FORBIDDEN);

    let disabled_raw = app
        .clone()
        .oneshot(
            Request::get("/sub/g3-sub-token?format=raw")
                .header(header::USER_AGENT, "v2rayNG/1.8")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(disabled_raw.status(), StatusCode::FORBIDDEN);

    let outline_resp = app
        .clone()
        .oneshot(
            Request::get("/sub/g3-sub-token?format=outline")
                .header(header::USER_AGENT, "OutlineClient/2.0")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(outline_resp.status(), StatusCode::OK);
    assert_eq!(
        outline_resp
            .headers()
            .get("x-custom-brand")
            .and_then(|v| v.to_str().ok()),
        Some("DidvanG3")
    );
    let outline_bytes = axum::body::to_bytes(outline_resp.into_body(), 1_048_576).await?;
    let outline_json: serde_json::Value = serde_json::from_slice(&outline_bytes)?;
    assert_eq!(outline_json["server_port"], 8388);
    assert_eq!(outline_json["method"], "chacha20-ietf-poly1305");

    let wg_resp = app
        .clone()
        .oneshot(
            Request::get("/sub/g3-sub-token?format=wireguard")
                .header(header::USER_AGENT, "WireGuard/1.0")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(wg_resp.status(), StatusCode::OK);
    let wg_bytes = axum::body::to_bytes(wg_resp.into_body(), 1_048_576).await?;
    let wg_text = String::from_utf8_lossy(&wg_bytes);
    assert!(wg_text.contains("[Interface]"));

    let apps_resp = app
        .clone()
        .oneshot(Request::get("/api/v1/public/sub/g3-sub-token/apps").body(Body::empty())?)
        .await?;
    assert_eq!(apps_resp.status(), StatusCode::OK);
    let apps_bytes = axum::body::to_bytes(apps_resp.into_body(), 1_048_576).await?;
    let apps: Vec<didvan_shared::SubApplicationConfig> = serde_json::from_slice(&apps_bytes)?;
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].name, "Happ HWID");

    let tpl = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        "full-client-templates",
        json!({
            "name": "SingBox Custom",
            "template_type": "singbox_subscription",
            "content": "{\"outbounds\": []}",
            "is_default": true
        }),
        StatusCode::OK,
    )
    .await?;
    let tpl_id = tpl["id"].as_str().ok_or("missing template id")?.to_owned();

    let list_tpl = authed_json(
        &app,
        &cookie,
        csrf,
        Method::GET,
        "full-client-templates",
        serde_json::Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(list_tpl.as_array().map(Vec::len), Some(1));

    let del_tpl = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/full-client-templates/{tpl_id}"))
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", csrf)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(del_tpl.status(), StatusCode::NO_CONTENT);

    let brand = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        &format!("admins/{}/sub-branding", login.admin.id),
        json!({
            "admin_id": login.admin.id,
            "sub_domain": "sub.g3.example",
            "sub_template": "",
            "profile_title": "Admin {BRAND_TAG} {JALALI_EXPIRE_DATE}",
            "support_url": "https://t.me/admin_g3",
            "custom_variables": []
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(brand["support_url"], "https://t.me/admin_g3");

    let reset_dev = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        &format!("subscriptions/{}/devices/reset", user.id),
        serde_json::Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(reset_dev["removed"], 0);

    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn g7_rbac_bulk_api_keys_and_resets_flow() -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::json;
    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let csrf = login.csrf_token.as_str();

    let key_resp = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "system/api-keys",
        json!({
            "name": "G7 Metered Key",
            "scope": "full_admin",
            "request_limit": 2,
            "inherit_permissions": true
        }),
        StatusCode::CREATED,
    )
    .await?;
    let key_id = key_resp["key"]["id"]
        .as_str()
        .ok_or("missing key id")?
        .to_owned();
    let raw_token = key_resp["raw_token"]
        .as_str()
        .ok_or("missing raw token")?
        .to_owned();

    for expected in [StatusCode::OK, StatusCode::OK, StatusCode::FORBIDDEN] {
        let r = app
            .clone()
            .oneshot(
                Request::get("/api/v1/auth/me")
                    .header("x-api-key", &raw_token)
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(r.status(), expected);
    }

    let patched = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PATCH,
        &format!("system/api-keys/{key_id}"),
        json!({ "reset_count": true, "request_limit": 5 }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(patched["request_count"], 0);
    assert_eq!(patched["request_limit"], 5);

    let rotated = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        &format!("system/api-keys/{key_id}/rotate"),
        serde_json::Value::Null,
        StatusCode::OK,
    )
    .await?;
    let new_token = rotated["raw_token"]
        .as_str()
        .ok_or("missing rotated token")?
        .to_owned();
    assert_ne!(new_token, raw_token);

    let after_rot = app
        .clone()
        .oneshot(
            Request::get("/api/v1/auth/me")
                .header("x-api-key", &new_token)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(after_rot.status(), StatusCode::OK);

    let preset = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "presets",
        json!({
            "name": "G7 Starter",
            "traffic_limit_gb": 20,
            "expire_days": 30,
            "ip_limit": 2,
            "reset_strategy": "yearly"
        }),
        StatusCode::CREATED,
    )
    .await?;
    let preset_id = preset["id"]
        .as_str()
        .ok_or("missing preset id")?
        .to_owned();

    let created_users = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "users/bulk-from-template",
        json!({
            "preset_id": preset_id,
            "prefix": "g7_batch_",
            "count": 3,
            "start_index": 1
        }),
        StatusCode::CREATED,
    )
    .await?;
    let arr = created_users
        .as_array()
        .ok_or("expected array of created users")?;
    assert_eq!(arr.len(), 3);
    let user_ids: Vec<&str> = arr.iter().filter_map(|u| u["id"].as_str()).collect();

    let applied = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "users/bulk-apply-template",
        json!({
            "user_ids": user_ids,
            "preset_id": preset_id,
            "reset_usage": true
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(applied["updated"], 3);

    let _exp_user = state
        .db
        .create_user(
            "g7_expired_one",
            None,
            "expired",
            1000,
            Some(chrono::Utc::now() - chrono::Duration::days(2)),
            None,
            0,
            "g7-exp-tok",
            "none",
            None,
        )
        .await?;
    let exp_list = authed_json(
        &app,
        &cookie,
        csrf,
        Method::GET,
        "users/expired",
        serde_json::Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(exp_list.as_array().map(Vec::len), Some(1));

    let exp_del = authed_json(
        &app,
        &cookie,
        csrf,
        Method::DELETE,
        "users/expired",
        serde_json::Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(exp_del["deleted"], 1);

    let tg_resp = app
        .clone()
        .oneshot(
            Request::put(format!("/api/v1/admins/{}/telegram", login.admin.id))
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"telegram_id":987654321}"#))?,
        )
        .await?;
    assert_eq!(tg_resp.status(), StatusCode::NO_CONTENT);
    let found_tg = state.db.get_admin_by_telegram_id(987654321).await?;
    assert_eq!(found_tg.map(|a| a.id), Some(login.admin.id));

    let reseller = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "admins",
        json!({
            "username": "g7_reseller",
            "password": "ResellerPassword123!",
            "role": "reseller"
        }),
        StatusCode::CREATED,
    )
    .await?;
    let reseller_id = reseller["id"]
        .as_str()
        .ok_or("missing reseller id")?
        .to_owned();

    let bulk_dis = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "admins/bulk",
        json!({ "ids": [reseller_id], "action": "disable" }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(bulk_dis["affected"], 1);

    let pk_list = authed_json(
        &app,
        &cookie,
        csrf,
        Method::GET,
        &format!("auth/passkeys/admins/{}", login.admin.id),
        serde_json::Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(pk_list.as_array().map(Vec::len), Some(0));

    let hold_user = state
        .db
        .create_user(
            "g7_hold_timeout",
            None,
            "on_hold",
            0,
            None,
            Some(86_400),
            0,
            "g7-hold-tok",
            "rolling",
            None,
        )
        .await?;
    let past = (chrono::Utc::now() - chrono::Duration::hours(2)).to_rfc3339();
    sqlx::query(
        "UPDATE users SET on_hold_timeout_at = ?1, on_hold_timeout_action = 'disable' WHERE id = ?2",
    )
    .bind(&past)
    .bind(hold_user.id.to_string())
    .execute(state.db.pool())
    .await?;
    let timed_out = state.db.process_on_hold_timeouts().await?;
    assert_eq!(timed_out, 1);
    let updated_hold = state
        .db
        .get_user_by_id(hold_user.id)
        .await?
        .ok_or("missing hold user")?;
    assert_eq!(updated_hold.status, "disabled");

    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn g4_g5_temp_key_node_commands_ordering_and_backup_chunks_flow()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::json;
    let (app, state) = test_app_with_state().await;
    let (_cookie, login) = admin_session(&app).await?;

    let raw_tmp = "dv_tmp_super_secret_one_time_key_123456";
    let tmp_hash = didvan_server::auth::password::sha256_hex(raw_tmp);
    state
        .db
        .create_temp_key(&tmp_hash, "setup_or_reset", &login.admin.username, 300)
        .await?;

    let consume_ok = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/temp-key")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "temp_key": raw_tmp,
                        "new_password": "NewResetPassword123!"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(consume_ok.status(), StatusCode::OK);

    let consume_replay = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/temp-key")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "temp_key": raw_tmp,
                        "new_password": "AnotherPassword123!"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(consume_replay.status(), StatusCode::UNAUTHORIZED);

    let relogin = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": login.admin.username,
                        "password": "NewResetPassword123!"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(relogin.status(), StatusCode::OK);
    let new_cookie = relogin
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .ok_or("missing session cookie")?
        .to_owned();
    let relogin_bytes = axum::body::to_bytes(relogin.into_body(), 1_048_576).await?;
    let relogin_body: didvan_shared::LoginResponse = serde_json::from_slice(&relogin_bytes)?;
    let csrf2 = relogin_body.csrf_token.as_str();

    let node = authed_json(
        &app,
        &new_cookie,
        csrf2,
        Method::POST,
        "nodes",
        json!({
            "name": "g4-edge-01",
            "address": "198.51.100.44",
            "api_port": 9090,
            "tags": ["eu"]
        }),
        StatusCode::CREATED,
    )
    .await?;
    let node_id = node["id"].as_str().ok_or("missing node id")?.to_owned();

    let cmd = authed_json(
        &app,
        &new_cookie,
        csrf2,
        Method::POST,
        &format!("nodes/{node_id}/commands"),
        json!({ "action": "ping", "payload_json": "{}" }),
        StatusCode::CREATED,
    )
    .await?;
    let cmd_id = cmd["id"].as_str().ok_or("missing cmd id")?.to_owned();
    assert_eq!(cmd["status"], "pending");

    let edge_key_resp = authed_json(
        &app,
        &new_cookie,
        csrf2,
        Method::POST,
        &format!("nodes/{node_id}/agent-key/rotate"),
        serde_json::Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    let edge_token = edge_key_resp["raw_token"]
        .as_str()
        .ok_or("missing edge token")?
        .to_owned();

    let rep = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/agent/commands/{cmd_id}/result"))
                .header(header::AUTHORIZATION, format!("Bearer {edge_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "status": "completed", "output": "pong from g4-edge-01" }).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(rep.status(), StatusCode::NO_CONTENT);

    let cmds = authed_json(
        &app,
        &new_cookie,
        csrf2,
        Method::GET,
        &format!("nodes/{node_id}/commands"),
        serde_json::Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(cmds[0]["status"], "completed");
    assert_eq!(cmds[0]["output"], "pong from g4-edge-01");

    let order_resp = authed_json(
        &app,
        &new_cookie,
        csrf2,
        Method::PUT,
        "nodes/order",
        json!({ "ids": [node_id] }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(order_resp["updated"], 1);

    let health_saved = authed_json(
        &app,
        &new_cookie,
        csrf2,
        Method::PUT,
        "system/node-health-settings",
        json!({
            "check_interval_secs": 30,
            "max_retries": 5,
            "timeout_secs": 8,
            "auto_reconnect": true
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(health_saved["check_interval_secs"], 30);

    let sched = authed_json(
        &app,
        &new_cookie,
        csrf2,
        Method::PUT,
        "system/backups/schedule",
        json!({
            "enabled": false,
            "interval_hours": 12,
            "retention_count": 7,
            "local_dir": "./backups",
            "s3_endpoint": "",
            "s3_bucket": "",
            "s3_access_key": null,
            "s3_secret_key": null,
            "telegram_bot_token": "123456:TEST_TOKEN",
            "telegram_chat_id": "-100999888",
            "telegram_proxy_url": "http://127.0.0.1:8080"
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(sched["has_telegram_token"], true);
    assert_eq!(sched["telegram_chat_id"], "-100999888");

    let chunks = didvan_server::routes::system::split_backup_chunks(&vec![42_u8; 105], 40);
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks[0].len(), 40);
    assert_eq!(chunks[2].len(), 25);

    Ok(())
}

#[tokio::test]
async fn g6_telegram_miniapp_hmac_login_flow() -> Result<(), Box<dyn std::error::Error>> {
    use hmac::{Hmac, Mac};
    use serde_json::json;
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;

    let (app, _state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let csrf = login.csrf_token.as_str();
    let bot_token = "999999:TEST_MINIAPP_BOT_TOKEN";

    let saved = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        "system/telegram-miniapp",
        json!({
            "enabled": true,
            "bot_username": "@didvan_admin_bot",
            "bot_token": bot_token,
            "max_auth_age_secs": 3600
        }),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(saved["enabled"], true);
    assert_eq!(saved["bot_username"], "didvan_admin_bot");
    assert_eq!(saved["has_bot_token"], true);

    let bind = app
        .clone()
        .oneshot(
            Request::put(format!("/api/v1/admins/{}/telegram", login.admin.id))
                .header(header::COOKIE, &cookie)
                .header("x-csrf-token", csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"telegram_id":777123456}"#))?,
        )
        .await?;
    assert_eq!(bind.status(), StatusCode::NO_CONTENT);

    let auth_date = chrono::Utc::now().timestamp();
    let user_json = r#"{"id":777123456,"first_name":"Admin"}"#;
    let data_check = format!("auth_date={auth_date}\nuser={user_json}");
    let mut s_mac = HmacSha256::new_from_slice(b"WebAppData")?;
    s_mac.update(bot_token.as_bytes());
    let sk = s_mac.finalize().into_bytes();
    let mut d_mac = HmacSha256::new_from_slice(&sk)?;
    d_mac.update(data_check.as_bytes());
    let hash_hex = d_mac
        .finalize()
        .into_bytes()
        .iter()
        .fold(String::new(), |mut acc, b| {
            use std::fmt::Write;
            let _ = write!(acc, "{b:02x}");
            acc
        });
    let mut u = reqwest::Url::parse("http://localhost/")?;
    u.query_pairs_mut()
        .append_pair("auth_date", &auth_date.to_string())
        .append_pair("user", user_json)
        .append_pair("hash", &hash_hex);
    let init_data = u.query().unwrap_or_default().to_owned();

    let login_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/telegram-miniapp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "init_data": init_data }).to_string()))?,
        )
        .await?;
    assert_eq!(login_resp.status(), StatusCode::OK);
    assert!(login_resp.headers().get(header::SET_COOKIE).is_some());

    let bad_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/telegram-miniapp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "init_data": "auth_date=1&user={}&hash=deadbeef" }).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(bad_resp.status(), StatusCode::UNAUTHORIZED);

    Ok(())
}

#[tokio::test]
async fn runtime_env_config_metrics_guard_openapi_toggle_and_sub_prefix()
-> Result<(), Box<dyn std::error::Error>> {
    let (_app, mut state) = test_app_with_state().await;
    let mut cfg = didvan_server::runtime_config::RuntimeConfig::default();
    cfg.disable_openapi = true;
    cfg.metrics_token = Some("prom-secret-123".to_owned());
    cfg.sub_path_prefix = "/profiles".to_owned();
    state.runtime = std::sync::Arc::new(cfg);

    let app = build_router(state);

    let oa = app
        .clone()
        .oneshot(Request::get("/api/v1/openapi.json").body(Body::empty())?)
        .await?;
    assert_eq!(oa.status(), StatusCode::NOT_FOUND);

    let unauth_metrics = app
        .clone()
        .oneshot(Request::get("/metrics").body(Body::empty())?)
        .await?;
    assert_eq!(unauth_metrics.status(), StatusCode::UNAUTHORIZED);

    let ok_metrics = app
        .clone()
        .oneshot(
            Request::get("/metrics")
                .header(header::AUTHORIZATION, "Bearer prom-secret-123")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(ok_metrics.status(), StatusCode::OK);

    let custom_sub = app
        .clone()
        .oneshot(Request::get("/profiles/nonexistent-token").body(Body::empty())?)
        .await?;
    assert_eq!(custom_sub.status(), StatusCode::NOT_FOUND);

    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn v051_unified_vars_node_load_sort_and_happ_headers_flow()
-> Result<(), Box<dyn std::error::Error>> {
    use base64::Engine;
    use serde_json::{Value, json};

    let (app, state) = test_app_with_state().await;
    let (cookie, login) = admin_session(&app).await?;
    let csrf = login.csrf_token.as_str();

    let node_busy = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "nodes",
        json!({
            "name": "de-busy",
            "address": "de-busy.didvan.test",
            "api_port": 9090,
            "tags": ["DE"],
            "country_code": "DE",
            "lat": 50.11,
            "lon": 8.68
        }),
        StatusCode::CREATED,
    )
    .await?;
    let node_free = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "nodes",
        json!({
            "name": "nl-free",
            "address": "nl-free.didvan.test",
            "api_port": 9090,
            "tags": ["NL"],
            "country_code": "NL",
            "lat": 52.37,
            "lon": 4.89
        }),
        StatusCode::CREATED,
    )
    .await?;
    let busy_id: uuid::Uuid = node_busy["id"]
        .as_str()
        .ok_or("missing busy id")?
        .parse()?;
    let free_id: uuid::Uuid = node_free["id"]
        .as_str()
        .ok_or("missing free id")?
        .parse()?;

    let ib = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "inbounds",
        json!({
            "tag": "vless-load-443",
            "remark": "Base",
            "protocol": "vless",
            "listen": "0.0.0.0",
            "port": 443,
            "settings_json": "{}",
            "tls_json": "{\"security\":\"none\",\"enabled\":false}",
            "transport_json": "{\"type\":\"ws\",\"path\":\"/{USERNAME}-ws\"}",
            "sniff_enabled": true,
            "is_enabled": true
        }),
        StatusCode::CREATED,
    )
    .await?;
    let ib_id: uuid::Uuid = ib["id"].as_str().ok_or("missing inbound id")?.parse()?;

    let _assign = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        &format!("nodes/{busy_id}/inbounds"),
        json!([ib_id]),
        StatusCode::NO_CONTENT,
    )
    .await?;
    let _assign2 = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        &format!("nodes/{free_id}/inbounds"),
        json!([ib_id]),
        StatusCode::NO_CONTENT,
    )
    .await?;

    let _hosts = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        "hosts",
        json!({
            "version": 0,
            "hosts": [
                {
                    "id": uuid::Uuid::new_v4(),
                    "inbound_id": ib_id,
                    "profile": {
                        "node_id": busy_id,
                        "remark": "{NODE_FLAG} {NODE_NAME} {LOAD} CPU:{NODE_CPU} {PLAN_BANNER}",
                        "addresses": ["de.didvan.test"]
                    }
                },
                {
                    "id": uuid::Uuid::new_v4(),
                    "inbound_id": ib_id,
                    "profile": {
                        "node_id": free_id,
                        "remark": "{NODE_FLAG} {NODE_NAME} {LOAD} CPU:{NODE_CPU} {PLAN_BANNER}",
                        "addresses": ["nl.didvan.test"]
                    }
                }
            ]
        }),
        StatusCode::OK,
    )
    .await?;

    let expire_at =
        chrono::DateTime::parse_from_rfc3339("2027-03-21T12:00:00Z")?.with_timezone(&chrono::Utc);
    let created_user = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        "users",
        json!({
            "username": "load_user",
            "email": "load@example.com",
            "status": "active",
            "traffic_limit_gb": 10,
            "ip_limit": 2,
            "reset_strategy": "month"
        }),
        StatusCode::CREATED,
    )
    .await?;
    let user_id: uuid::Uuid = created_user["id"]
        .as_str()
        .ok_or("missing created user id")?
        .parse()?;
    let sub_token = created_user["sub_token"]
        .as_str()
        .ok_or("missing created sub_token")?
        .to_owned();
    state.db.allocate_user(user_id, &[busy_id, free_id]).await?;
    let _set_exp = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        &format!("users/{user_id}"),
        json!({ "expire_at": expire_at }),
        StatusCode::OK,
    )
    .await?;

    let busy_key = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        &format!("nodes/{busy_id}/agent-key/rotate"),
        Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    let busy_tok = busy_key["raw_token"]
        .as_str()
        .ok_or("missing busy token")?
        .to_owned();
    let free_key = authed_json(
        &app,
        &cookie,
        csrf,
        Method::POST,
        &format!("nodes/{free_id}/agent-key/rotate"),
        Value::Null,
        StatusCode::CREATED,
    )
    .await?;
    let free_tok = free_key["raw_token"]
        .as_str()
        .ok_or("missing free token")?
        .to_owned();

    let prev = uuid::Uuid::nil();
    let busy_ledger = uuid::Uuid::new_v4();
    let sync_busy_resp = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/agent/sync?previous_lease={prev}&ledger={busy_ledger}"
            ))
            .header("x-api-key", &busy_tok)
            .body(Body::empty())?,
        )
        .await?;
    let sync_busy_status = sync_busy_resp.status();
    let sync_busy_bytes = axum::body::to_bytes(sync_busy_resp.into_body(), 1_048_576).await?;
    assert_eq!(
        sync_busy_status,
        StatusCode::OK,
        "sync_busy failed: {}",
        String::from_utf8_lossy(&sync_busy_bytes)
    );
    let sync_busy: Value = serde_json::from_slice(&sync_busy_bytes)?;
    let busy_lease = sync_busy["lease_id"]
        .as_str()
        .ok_or("missing busy lease")?
        .to_owned();
    let hb_busy_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/agent/heartbeat")
                .header("x-api-key", &busy_tok)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "node_name": "de-busy",
                        "applied_lease": busy_lease,
                        "active_connections": 820,
                        "cpu_percent": 85.0,
                        "memory_used_bytes": 700,
                        "mem_total_bytes": 1000,
                        "rx_bps": 50000000,
                        "tx_bps": 50000000,
                        "uptime_secs": 3600
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(hb_busy_resp.status(), StatusCode::NO_CONTENT);

    let free_ledger = uuid::Uuid::new_v4();
    let sync_free_resp = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v1/agent/sync?previous_lease={prev}&ledger={free_ledger}"
            ))
            .header("x-api-key", &free_tok)
            .body(Body::empty())?,
        )
        .await?;
    assert_eq!(sync_free_resp.status(), StatusCode::OK);
    let sync_free: Value = serde_json::from_slice(
        &axum::body::to_bytes(sync_free_resp.into_body(), 1_048_576).await?,
    )?;
    let free_lease = sync_free["lease_id"]
        .as_str()
        .ok_or("missing free lease")?
        .to_owned();
    let hb_free_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/agent/heartbeat")
                .header("x-api-key", &free_tok)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "node_name": "nl-free",
                        "applied_lease": free_lease,
                        "active_connections": 120,
                        "cpu_percent": 15.0,
                        "memory_used_bytes": 200,
                        "mem_total_bytes": 1000,
                        "rx_bps": 10000000,
                        "tx_bps": 10000000,
                        "uptime_secs": 7200
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(hb_free_resp.status(), StatusCode::NO_CONTENT);

    let _sub_settings = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        "subscriptions/settings",
        json!({
            "profile_title": "{PLAN_BANNER}",
            "support_url": "https://t.me/{ADMIN_USERNAME}",
            "profile_web_page_url": "https://portal.example.com/{USERNAME}",
            "announce": "User {USERNAME} {USAGE_BAR}",
            "update_interval_hours": 12,
            "shuffle_configs": false
        }),
        StatusCode::OK,
    )
    .await?;

    let _adv = authed_json(
        &app,
        &cookie,
        csrf,
        Method::PUT,
        "subscriptions/advanced-settings",
        json!({
            "url_prefix": "",
            "announce_url": "https://status.example.com/{USERNAME}",
            "header_placement": "body_start",
            "response_headers": {
                "hide-settings": "1",
                "notification-subs-expire": "1",
                "fallback-url": "https://backup.example.com/sub/{SUB_TOKEN}",
                "content-disposition": "attachment; filename=\"{USERNAME}.txt\""
            },
            "rules": [],
            "manual_sub_request": {
                "raw": true,
                "base64": true,
                "xray": true,
                "wireguard": true,
                "singbox": true,
                "clash": true,
                "clash_meta": true,
                "outline": true,
                "zurvan": true
            },
            "applications": [],
            "allow_browser_config": true,
            "disable_sub_template": false,
            "clients_limit": 10,
            "custom_variables": [
                { "key": "PLAN_BANNER", "value": "VIP-{ADMIN_USERNAME}-{JALALI_EXPIRE_DATE}" }
            ],
            "hwid": {
                "enabled": false,
                "forced": false,
                "require_hwid_for_manual_sub": false,
                "fallback_limit": null,
                "min_limit": null,
                "max_limit": null
            },
            "auto_append_load": false,
            "sort_by_load": true,
            "node_load_capacity": 1000
        }),
        StatusCode::OK,
    )
    .await?;

    let raw_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/sub/{sub_token}?format=raw"))
                .header(header::HOST, "panel.example")
                .header(header::USER_AGENT, "Happ/2.5.0")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(raw_resp.status(), StatusCode::OK);
    assert_eq!(
        raw_resp.headers().get("hide-settings").and_then(|v| v.to_str().ok()),
        Some("1")
    );
    let expected_fallback = format!("https://backup.example.com/sub/{sub_token}");
    assert_eq!(
        raw_resp.headers().get("fallback-url").and_then(|v| v.to_str().ok()),
        Some(expected_fallback.as_str())
    );
    assert_eq!(
        raw_resp.headers().get("content-disposition").and_then(|v| v.to_str().ok()),
        Some("attachment; filename=\"load_user.txt\"")
    );
    let title_hdr = raw_resp
        .headers()
        .get("profile-title")
        .and_then(|v| v.to_str().ok())
        .ok_or("missing profile-title")?;
    let title_decoded = String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(title_hdr.trim_start_matches("base64:"))?,
    )?;
    assert_eq!(title_decoded, "VIP-tester-1406/01/01");

    let raw_body = String::from_utf8(
        axum::body::to_bytes(raw_resp.into_body(), 1_048_576)
            .await?
            .to_vec(),
    )?;
    assert!(raw_body.contains("#hide-settings: 1"));
    assert!(raw_body.contains("#notification-subs-expire: 1"));
    assert!(raw_body.contains(&format!("#fallback-url: {expected_fallback}")));
    let uri_lines: Vec<&str> = raw_body
        .lines()
        .filter(|l| l.starts_with("vless://"))
        .collect();
    assert_eq!(uri_lines.len(), 2);
    assert!(uri_lines[0].contains("nl.didvan.test"));
    assert!(uri_lines[0].contains("nl-free"));
    assert!(uri_lines[0].contains("20%25"));
    assert!(uri_lines[0].contains("path=%2Fload_user-ws"));
    assert!(uri_lines[1].contains("de.didvan.test"));
    assert!(uri_lines[1].contains("de-busy"));
    assert!(uri_lines[1].contains("85%25"));

    let b64_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/sub/{sub_token}?format=base64"))
                .header(header::HOST, "panel.example")
                .header(header::USER_AGENT, "Happ/2.5.0")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(b64_resp.status(), StatusCode::OK);
    let b64_body = axum::body::to_bytes(b64_resp.into_body(), 1_048_576).await?;
    let b64_decoded = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(&b64_body)?)?;
    assert!(b64_decoded.contains("#hide-settings: 1"));
    assert!(b64_decoded.contains(&format!("#fallback-url: {expected_fallback}")));
    assert!(b64_decoded.contains("vless://"));

    let portal_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/public/sub/{sub_token}"))
                .header(header::HOST, "panel.example")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(portal_resp.status(), StatusCode::OK);
    let portal_json: Value = serde_json::from_slice(
        &axum::body::to_bytes(portal_resp.into_body(), 1_048_576).await?,
    )?;
    assert_eq!(portal_json["profile_title"], "VIP-tester-1406/01/01");
    assert_eq!(portal_json["support_url"], "https://t.me/tester");
    assert_eq!(portal_json["announce"], "User load_user ░░░░░░░░░░");
    let portal_uris = portal_json["uris"].as_array().ok_or("missing portal uris")?;
    assert_eq!(portal_uris.len(), 2);
    assert!(portal_uris[0]["uri"].as_str().unwrap_or("").contains("nl.didvan.test"));

    let preview = authed_json(
        &app,
        &cookie,
        csrf,
        Method::GET,
        &format!("hosts/preview/{user_id}"),
        Value::Null,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(preview["response_headers"]["hide-settings"], "1");
    let pub_items = preview["published"].as_array().ok_or("missing published")?;
    assert_eq!(pub_items.len(), 2);
    assert!(pub_items[0]["remark"].as_str().unwrap_or("").contains("nl-free"));
    assert!(pub_items[0]["remark"].as_str().unwrap_or("").contains("🟢 20%"));
    assert!(pub_items[1]["remark"].as_str().unwrap_or("").contains("de-busy"));
    assert!(pub_items[1]["remark"].as_str().unwrap_or("").contains("🟠 85%"));

    Ok(())
}

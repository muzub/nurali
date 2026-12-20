use app::http::handlers::projects;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn bootstrap(app: &Application, ip: [u8; 4], body: Value) -> TestResponse {
    app.post("/api/v1/auth/bootstrap").with_ip(ip).json(body).await
}

fn valid_bootstrap_body(email: &str) -> Value {
    json!({
        "workspace_name": "  Workspace Bootstrap  ",
        "workspace_slug": "  ws-bootstrap  ",
        "admin_email": email,
        "admin_password": "rahasia123"
    })
}

#[laravel::test]
async fn bootstrap_status_and_validation_errors(app: Application) {
    let status = app.get("/api/v1/auth/bootstrap").await;
    status
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("bootstrap_needed", true);

    app.post("/api/v1/auth/bootstrap")
        .with_ip([203, 0, 113, 29])
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    app.post("/api/v1/auth/bootstrap")
        .with_ip([203, 0, 113, 29])
        .json(json!({ "workspace_name": 123 }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    bootstrap(&app, [203, 0, 113, 30], json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.workspace_name", "Workspace name is required.");

    bootstrap(&app, [203, 0, 113, 31], json!({ "workspace_name": "   " }))
        .await
        .assert_bad_request()
        .assert_json_path("field_errors.workspace_name", "Workspace name is required.");

    bootstrap(&app, [203, 0, 113, 32], json!({ "workspace_name": "WS" }))
        .await
        .assert_bad_request()
        .assert_json_path("field_errors.workspace_slug", "Workspace slug is required.");

    bootstrap(
        &app,
        [203, 0, 113, 33],
        json!({ "workspace_name": "WS", "workspace_slug": "ws" }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("field_errors.admin_email", "Admin email is required.");

    bootstrap(
        &app,
        [203, 0, 113, 34],
        json!({
            "workspace_name": "WS",
            "workspace_slug": "ws",
            "admin_email": "not-an-email"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("field_errors.admin_email", "Admin email must be a valid email address.");

    bootstrap(
        &app,
        [203, 0, 113, 35],
        json!({
            "workspace_name": "WS",
            "workspace_slug": "ws",
            "admin_email": "admin@example.test"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("field_errors.admin_password", "Admin password is required.");

    bootstrap(
        &app,
        [203, 0, 113, 36],
        json!({
            "workspace_name": "WS",
            "workspace_slug": "ws",
            "admin_email": "admin@example.test",
            "admin_password": "short"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "VALIDATION_ERROR")
    .assert_json_path(
        "field_errors.admin_password",
        "Admin password must be at least 8 bytes.",
    );

    let status = app.get("/api/v1/auth/bootstrap").await;
    status.assert_ok().assert_json_path("bootstrap_needed", true);
}

#[laravel::test]
async fn bootstrap_creates_workspace_admin_and_rejects_second_attempt(app: Application) -> laravel::Result<()> {
    let created = bootstrap(
        &app,
        [203, 0, 113, 40],
        valid_bootstrap_body(" Admin.Bootstrap@Example.Test "),
    )
    .await;
    created
        .assert_created()
        .assert_header("cache-control", "no-store")
        .assert_json_path("message", "Bootstrap completed successfully")
        .assert_json_path("user.email", "admin.bootstrap@example.test")
        .assert_json_path("user.name", "Super Admin")
        .assert_json_path("user.color", "#10b981")
        .assert_json_path("user.workspace_name", "Workspace Bootstrap")
        .assert_json_path("user.workspace_timezone", "Asia/Jakarta")
        .assert_json_path("user.role_id", "super_admin")
        .assert_json_path("user.role_name", "Super Admin")
        .assert_json_path("csrf_token", "");
    let payload = created.json();
    assert!(payload["user"].get("phone").is_none());
    assert!(payload["user"]["permissions"].is_null());
    assert!(payload["user"]["assigned_project_ids"].is_null());
    let user_id = Uuid::parse_str(payload["user"]["id"].as_str().expect("user id")).expect("user uuid");
    let workspace_id =
        Uuid::parse_str(payload["user"]["workspace_id"].as_str().expect("workspace id")).expect("workspace uuid");
    // Status flips to false and a second setup is rejected.
    app.get("/api/v1/auth/bootstrap")
        .await
        .assert_ok()
        .assert_json_path("bootstrap_needed", false);
    bootstrap(&app, [203, 0, 113, 41], valid_bootstrap_body("second@example.test"))
        .await
        .assert_status(409)
        .assert_json_path("code", "ALREADY_INITIALIZED");

    // Workspace, features, user, credential, membership, built-in roles and default project exist.
    let users: Option<i64> = db::query!("SELECT COUNT(*) AS total FROM users")
        .scalar::<i64>()
        .await?;
    assert_eq!(users.unwrap_or(0), 1);
    let workspaces: Option<i64> = db::query!("SELECT COUNT(*) AS total FROM workspaces")
        .scalar::<i64>()
        .await?;
    assert_eq!(workspaces.unwrap_or(0), 1);
    let role_id: Option<String> = db::query!(
        "SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id} AND is_active = true"
    )
    .select_one_as::<String>()
    .await?;
    assert_eq!(role_id.as_deref(), Some("super_admin"));
    let password_hash: Option<String> =
        db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as::<String>()
            .await?;
    let password_hash = password_hash.expect("password credential");
    assert_ne!(password_hash, "rahasia123");
    assert!(password_hash.starts_with("$2"), "password must be bcrypt hashed");

    let project_names: Vec<String> = db::query!("SELECT name FROM projects WHERE workspace_id = {workspace_id}")
        .select_as::<String>()
        .await?;
    assert_eq!(project_names, vec!["General Workspace".to_owned()]);

    let html_enabled: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features WHERE workspace_id = {workspace_id} AND feature_key = 'html'"
    )
    .select_one_as::<bool>()
    .await?;
    assert_eq!(html_enabled, Some(false));
    let random_svg_enabled: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features WHERE workspace_id = {workspace_id} AND feature_key = 'randomSvg'"
    )
    .select_one_as::<bool>()
    .await?;
    assert_eq!(random_svg_enabled, Some(true));

    let builtin_roles: Option<i64> = db::query!("SELECT COUNT(*) AS total FROM roles WHERE is_builtin = true")
        .scalar::<i64>()
        .await?;
    assert!(builtin_roles.unwrap_or(0) >= 5);

    // The created admin can sign in through the web login form immediately.
    let login = app
        .post("/login")
        .form([("email", "admin.bootstrap@example.test"), ("password", "rahasia123")])
        .await;
    login.assert_redirect_to(route!(projects::index)?);
    let projects = app.get("/projects").with_cookies_from(&login).await;
    projects.assert_ok();

    Ok(())
}

#[laravel::test]
async fn bootstrap_rate_limits_setup_per_ip(app: Application) {
    let ip = [203, 0, 113, 50];
    for _ in 0..5 {
        app.post("/api/v1/auth/bootstrap")
            .with_ip(ip)
            .header("content-type", "application/json")
            .body("{")
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_REQUEST");
    }
    bootstrap(&app, ip, valid_bootstrap_body("limited@example.test"))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    // Another IP is unaffected and can still complete setup.
    bootstrap(&app, [203, 0, 113, 51], valid_bootstrap_body("fresh@example.test"))
        .await
        .assert_created()
        .assert_json_path("user.email", "fresh@example.test");

    app.get("/api/v1/auth/bootstrap")
        .await
        .assert_ok()
        .assert_json_path("bootstrap_needed", false);
}

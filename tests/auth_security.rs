mod support;

use app::http::handlers::projects;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::auth_security;
use laravel::auth::ResetPasswordEmail;
use laravel::db;
use laravel::mail;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{demo_id, principal, seed_demo};

async fn insert_session(id: &str, user_id: Uuid) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO sessions (id, user_id, ip_address, payload, last_activity)
         VALUES ({id}, {user_id}, '127.0.0.1', 'payload', now())"
    )
    .insert()
    .await?;

    Ok(())
}

async fn session_count(user_id: Uuid) -> laravel::Result<i64> {
    let count: Option<i64> = db::query!("SELECT count(*) AS count FROM sessions WHERE user_id = {user_id}")
        .scalar::<i64>()
        .await?;
    Ok(count.unwrap_or(0))
}

async fn session_exists(id: &str) -> laravel::Result<bool> {
    let count: Option<i64> = db::query!("SELECT count(*) AS count FROM sessions WHERE id = {id}")
        .scalar::<i64>()
        .await?;
    Ok(count.unwrap_or(0) > 0)
}

async fn audit_count(workspace_id: Uuid, action: &str) -> laravel::Result<i64> {
    let count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = {action}"
    )
    .scalar::<i64>()
    .await?;
    Ok(count.unwrap_or(0))
}

async fn latest_audit_metadata(workspace_id: Uuid, action: &str) -> laravel::Result<Value> {
    let metadata: Option<String> = db::query!(
        "SELECT metadata::text AS metadata FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = {action}
         ORDER BY created_at DESC, id DESC LIMIT 1"
    )
    .select_one_as()
    .await?;
    let metadata = metadata.expect("audit event exists");
    Ok(serde_json::from_str(&metadata).expect("audit metadata is valid JSON"))
}

#[laravel::test]
async fn api_change_password_requires_authentication(app: Application) {
    app.post("/api/v1/auth/change-password")
        .json(json!({ "old_password": "password", "new_password": "new-password-123" }))
        .await
        .assert_unauthorized();
    app.post("/api/v1/auth/revoke-sessions").await.assert_unauthorized();
}

#[laravel::test]
async fn api_change_password_rejects_wrong_old_password_and_keeps_existing_password(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .json(json!({ "old_password": "wrong-password", "new_password": "new-password-123" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_CREDENTIALS")
        .assert_json_path("message", "Current password is incorrect.");

    app.post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_to(route!(projects::index)?);

    Ok(())
}

#[laravel::test]
async fn api_change_password_validates_fields_and_checks_new_password_before_old(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .json(json!({ "old_password": "wrong-password", "new_password": "short" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.new_password",
            "new password must be at least 8 characters",
        );

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.old_password", "old password is required");

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .json(json!({ "old_password": "password" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.new_password", "new password is required");

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .json(json!({ "old_password": "", "new_password": "new-password-123" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.old_password", "old password is required");

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_to(route!(projects::index)?);

    Ok(())
}

#[laravel::test]
async fn api_change_password_updates_password_revokes_sessions_and_audits(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    insert_session("admin-api-1", admin_id).await?;
    insert_session("admin-api-2", admin_id).await?;

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .json(json!({ "old_password": "password", "new_password": "new-password-123" }))
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "status": "ok",
            "message": "Password updated successfully"
        }));

    assert_eq!(session_count(admin_id).await?, 0);
    assert_eq!(audit_count(workspace_id, "password_changed").await?, 1);
    let metadata = latest_audit_metadata(workspace_id, "password_changed").await?;
    assert_eq!(metadata, json!({}));

    app.post("/login")
        .from("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    app.post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "new-password-123")])
        .await
        .assert_redirect_to(route!(projects::index)?);

    Ok(())
}

#[laravel::test]
async fn api_change_password_is_rate_limited_on_sixth_attempt(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let body = json!({ "old_password": "wrong-password", "new_password": "new-password-123" });

    for _ in 0..5 {
        app.post("/api/v1/auth/change-password")
            .token(DEMO_API_TOKEN)
            .json(body.clone())
            .await
            .assert_unauthorized()
            .assert_json_path("code", "INVALID_CREDENTIALS");
    }

    app.post("/api/v1/auth/change-password")
        .token(DEMO_API_TOKEN)
        .json(body)
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    Ok(())
}

#[laravel::test]
async fn api_revoke_sessions_deletes_only_the_users_sessions_and_audits(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    insert_session("admin-revoke-1", admin_id).await?;
    insert_session("admin-revoke-2", admin_id).await?;
    insert_session("editor-revoke-1", editor_id).await?;

    app.post("/api/v1/auth/revoke-sessions")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok", "revoked_sessions": 2 }));

    assert_eq!(session_count(admin_id).await?, 0);
    assert_eq!(session_count(editor_id).await?, 1);
    assert_eq!(audit_count(workspace_id, "sessions_revoked").await?, 1);
    let metadata = latest_audit_metadata(workspace_id, "sessions_revoked").await?;
    assert_eq!(metadata["count"], 2);

    Ok(())
}

#[laravel::test]
async fn web_settings_security_tab_renders_for_authenticated_users(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings/security").await.assert_redirect_to("/login");
    app.get("/settings/security")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "security");

    Ok(())
}

#[laravel::test]
async fn web_change_password_rejects_wrong_old_password_on_old_password_field(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/settings/security/password")
        .acting_as(&admin)
        .from("/settings/security")
        .form([
            ("old_password", "wrong-password"),
            ("new_password", "new-password-123"),
            ("new_password_confirmation", "new-password-123"),
        ])
        .await
        .assert_redirect_back_with_errors(&["old_password"]);

    app.post("/settings/security/password")
        .acting_as(&admin)
        .json(json!({
            "old_password": "wrong-password",
            "new_password": "new-password-123",
            "new_password_confirmation": "new-password-123"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.old_password", "Current password is incorrect.");

    Ok(())
}

#[laravel::test]
async fn web_change_password_rejects_short_or_unconfirmed_new_password(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/settings/security/password")
        .acting_as(&admin)
        .from("/settings/security")
        .form([
            ("old_password", "password"),
            ("new_password", "short"),
            ("new_password_confirmation", "short"),
        ])
        .await
        .assert_redirect_back_with_errors(&["new_password"]);

    app.post("/settings/security/password")
        .acting_as(&admin)
        .from("/settings/security")
        .form([
            ("old_password", "password"),
            ("new_password", "new-password-123"),
            ("new_password_confirmation", "different-password-123"),
        ])
        .await
        .assert_redirect_back_with_errors(&["new_password"]);

    app.post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_to(route!(projects::index)?);

    Ok(())
}

#[laravel::test]
async fn web_change_password_updates_password_flashes_toast_and_audits(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let changed = app
        .post("/settings/security/password")
        .acting_as(&admin)
        .json(json!({
            "old_password": "password",
            "new_password": "new-password-123",
            "new_password_confirmation": "new-password-123"
        }))
        .await;
    changed.assert_redirect_to("/settings/security");

    app.get("/settings/security")
        .acting_as(&admin)
        .with_cookies_from(&changed)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "security")
        .flash("toast", "Password updated. Sesi lain telah dikeluarkan.");

    assert_eq!(audit_count(workspace_id, "password_changed").await?, 1);

    app.post("/login")
        .from("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    app.post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "new-password-123")])
        .await
        .assert_redirect_to(route!(projects::index)?);

    Ok(())
}

#[laravel::test]
async fn web_revoke_sessions_deletes_user_sessions_except_editor_and_flashes_toast(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    insert_session("admin-web-1", admin_id).await?;
    insert_session("admin-web-2", admin_id).await?;
    insert_session("editor-web-1", editor_id).await?;

    let revoked = app.post("/settings/security/revoke-sessions").acting_as(&admin).await;
    revoked.assert_redirect_to("/settings/security");

    assert_eq!(session_count(admin_id).await?, 0);
    assert_eq!(session_count(editor_id).await?, 1);
    assert_eq!(audit_count(workspace_id, "sessions_revoked").await?, 1);
    let metadata = latest_audit_metadata(workspace_id, "sessions_revoked").await?;
    assert_eq!(metadata["count"], 2);

    app.get("/settings/security")
        .acting_as(&admin)
        .with_cookies_from(&revoked)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "security")
        .flash("toast", "Sesi lain telah dikeluarkan.");

    Ok(())
}

#[laravel::test]
async fn service_revoke_other_sessions_keeps_except_session_then_revokes_remaining(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let auth = admin.auth_user();
    let admin_id = demo_id(DEMO_ADMIN_ID);
    insert_session("keep", admin_id).await?;
    insert_session("drop-1", admin_id).await?;
    insert_session("drop-2", admin_id).await?;

    let revoked = auth_security::revoke_other_sessions(&auth, Some("keep")).await?;
    assert_eq!(revoked, 2);
    assert!(session_exists("keep").await?);
    assert!(!session_exists("drop-1").await?);
    assert!(!session_exists("drop-2").await?);

    let remaining = auth_security::revoke_other_sessions(&auth, None).await?;
    assert_eq!(remaining, 1);
    assert!(!session_exists("keep").await?);

    Ok(())
}

#[laravel::test]
async fn forgot_and_reset_password_flow_queues_lowercased_link_resets_password_and_revokes_sessions(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);
    insert_session("admin-reset-1", admin_id).await?;
    insert_session("admin-reset-2", admin_id).await?;
    insert_session("editor-reset-1", editor_id).await?;

    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ForgotPassword");

    let mail = mail::fake();

    let sent = app
        .post("/forgot-password")
        .form([("email", " Admin@Nuralink.TEST ")])
        .await;
    sent.assert_redirect_to("/forgot-password");
    mail.assert_queued_to::<ResetPasswordEmail>("admin@nuralink.test");

    app.get("/forgot-password")
        .with_cookies_from(&sent)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ForgotPassword")
        .flash("toast", "Jika email terdaftar, tautan reset password telah dikirim.");

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();
    let url = emails[0].mailable().url.clone();
    assert!(url.contains("/reset-password/"), "reset url: {url}");
    assert!(url.contains(&token), "reset url includes token: {url}");
    assert!(
        url.contains("email=admin%40nuralink.test") || url.contains("email=admin@nuralink.test"),
        "reset url includes lowercased email: {url}"
    );

    app.get(format!("/reset-password/{token}?email=admin%40nuralink.test"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ResetPassword")
        .equals("token", token.as_str())
        .equals("email", "admin@nuralink.test");

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", "admin@nuralink.test"),
            ("password", "new-password-123"),
            ("password_confirmation", "new-password-123"),
        ])
        .await
        .assert_redirect_to("/login");

    assert_eq!(session_count(admin_id).await?, 0);
    assert_eq!(session_count(editor_id).await?, 1);

    app.post("/login")
        .from("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    app.post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "new-password-123")])
        .await
        .assert_redirect_to(route!(projects::index)?);

    app.post("/reset-password")
        .from("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", "admin@nuralink.test"),
            ("password", "another-password-123"),
            ("password_confirmation", "another-password-123"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    let unknown = app
        .post("/forgot-password")
        .form([("email", "unknown@nuralink.test")])
        .await;
    unknown.assert_redirect_to("/forgot-password");
    mail.assert_queued_times::<ResetPasswordEmail>(1);

    Ok(())
}

#[laravel::test]
async fn forgot_password_is_rate_limited_on_sixth_request_from_same_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();

    for _ in 0..5 {
        app.post("/forgot-password")
            .form([("email", "unknown@nuralink.test")])
            .await
            .assert_redirect_to("/forgot-password");
    }

    app.post("/forgot-password")
        .form([("email", "unknown@nuralink.test")])
        .await
        .assert_too_many_requests();

    mail.assert_nothing_sent();

    Ok(())
}

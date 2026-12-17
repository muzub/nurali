mod support;

use app::auth::Principal;
use app::http::handlers::{projects, settings};
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::google_auth::google_email_allowed;
use app::services::workspace_settings::normalize_google_auth_domain;
use app::support::AppError;
use laravel::auth::social::{self, Provider};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{create_api_token, create_member, create_role, demo_id, principal, seed_demo};

const REDIRECT_URI: &str = "http://localhost/auth/google/callback";

async fn create_super_admin(workspace_id: Uuid, email: &str, token: &str) -> laravel::Result<Principal> {
    let member = create_member(workspace_id, email, "Super Admin", "super_admin", &[]).await?;
    create_api_token(member.user.id, workspace_id, token).await?;
    Ok(member)
}

async fn configure_google_workspace(app: &Application, token: &str, allowed_domain: &str) -> laravel::Result<()> {
    app.patch("/api/v1/workspace/settings")
        .token(token)
        .json(json!({
            "google_auth_allowed_domain": allowed_domain,
            "google_oauth_client_id": "client-id",
            "google_oauth_client_secret": "super-secret",
            "google_oauth_redirect_uri": REDIRECT_URI,
        }))
        .await
        .assert_ok();
    app.patch("/api/v1/workspace/features/googleSignIn")
        .token(token)
        .json(json!({ "enabled": true }))
        .await
        .assert_ok();
    Ok(())
}

async fn stored_secret_enc(workspace_id: Uuid) -> laravel::Result<String> {
    let stored: Option<String> =
        db::query!("SELECT google_oauth_client_secret_enc FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    Ok(stored.unwrap_or_default())
}

async fn stored_allowed_domain(workspace_id: Uuid) -> laravel::Result<String> {
    let stored: Option<String> =
        db::query!("SELECT google_auth_allowed_domain FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    Ok(stored.unwrap_or_default())
}

#[laravel::test]
fn normalize_google_auth_domain_normalizes_and_validates() {
    assert_eq!(
        normalize_google_auth_domain("EXAMPLE.ORG,example.org,other.invalid").expect("valid domains"),
        "example.org,other.invalid"
    );
    assert_eq!(
        normalize_google_auth_domain("example.org,*,invalid").expect("wildcard wins"),
        "*"
    );
    assert_eq!(normalize_google_auth_domain("*,bad").expect("wildcard wins"), "*");
    assert_eq!(normalize_google_auth_domain("").expect("empty allowed"), "");
    assert_eq!(normalize_google_auth_domain("  ,  ").expect("empty allowed"), "");
    assert_eq!(
        normalize_google_auth_domain(" @Example.ORG , @UI.AC.ID , @example.org ").expect("leading @ stripped"),
        "example.org,ui.ac.id"
    );
    assert_eq!(
        normalize_google_auth_domain("a.b.dev, ,A.B.DEV").expect("deduped"),
        "a.b.dev"
    );
    let oversized_list = (0..40)
        .map(|index| format!("domain{index}.example.org"))
        .collect::<Vec<_>>()
        .join(",");
    assert!(oversized_list.len() > 253);

    let invalid_domains = [
        format!("{}.org", "a".repeat(64)),
        "example".to_owned(),
        "bad_domain.org".to_owned(),
        "bad domain.org".to_owned(),
        "-edge.org".to_owned(),
        "edge-.org".to_owned(),
        "example..org".to_owned(),
        "@@example.org".to_owned(),
        "a@b.org".to_owned(),
        "*.example.org".to_owned(),
        "example.org\nother.org".to_owned(),
        oversized_list,
    ];

    for invalid in invalid_domains {
        let error = normalize_google_auth_domain(&invalid).expect_err("invalid domain must be rejected");
        match error {
            AppError::Validation { field, message } => {
                assert_eq!(field, "google_auth_allowed_domain", "field for {invalid:?}");
                assert!(!message.is_empty(), "message for {invalid:?}");
            }
            other => panic!("unexpected error for {invalid:?}: {other:?}"),
        }
    }
}

#[laravel::test]
fn google_email_allowed_enforces_domain_and_hosted_domain_rules() {
    // Wildcard accepts any well-formed email.
    assert!(google_email_allowed("anyone@random.test", "", "*"));
    assert!(google_email_allowed(
        "anyone@random.test",
        "other.test",
        "example.org,*"
    ));

    // Allowed entry matches both email domain and hosted domain.
    assert!(google_email_allowed("User@Example.ORG", "example.org", "example.org"));
    assert!(google_email_allowed(
        " user@example.org ",
        " EXAMPLE.ORG ",
        "Example.Org"
    ));

    // Allowed entry matches email domain but hosted domain must be present and match.
    assert!(!google_email_allowed("demo@example.invalid", "", "example.invalid"));
    assert!(!google_email_allowed(
        "admin@nuralink.test",
        "other.test",
        "nuralink.test"
    ));
    assert!(!google_email_allowed(
        "user@example.org",
        "another.org",
        "example.org,another.org"
    ));

    // Email domain must appear in the allowed list even when hosted domain matches an entry.
    assert!(!google_email_allowed(
        "user@other.test",
        "nuralink.test",
        "nuralink.test"
    ));

    // Consumer Gmail accounts do not carry an hd claim, so gmail.com is exempt.
    assert!(google_email_allowed("someone@gmail.com", "", "gmail.com"));
    assert!(google_email_allowed("someone@gmail.com", "", "example.org,gmail.com"));
    assert!(!google_email_allowed("someone@googlemail.com", "", "gmail.com"));

    // Empty allowed domain falls back to ui.ac.id.
    assert!(google_email_allowed("staff@ui.ac.id", "ui.ac.id", ""));
    assert!(!google_email_allowed("staff@ui.ac.id", "", ""));
    assert!(!google_email_allowed("user@other.test", "other.test", ""));

    // Malformed emails are rejected even with a wildcard.
    for email in [
        "",
        "no-at-sign",
        "@example.org",
        "user@",
        "user@@example.org",
        "user name@example.org",
    ] {
        assert!(
            !google_email_allowed(email, "example.org", "*"),
            "malformed email accepted: {email:?}"
        );
    }
}

#[laravel::test]
async fn super_admin_updates_google_oauth_settings_without_exposing_secret(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.settings@nuralink.test", "super-token").await?;

    let secret = "super-secret-oauth-value";
    let response = app
        .patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({
            "name": "  PSB Google  ",
            "google_auth_allowed_domain": " @Example.ORG, example.org, other.invalid ",
            "google_oauth_client_id": "  client-id  ",
            "google_oauth_client_secret": secret,
            "google_oauth_redirect_uri": "  http://localhost:8000/auth/google/callback  ",
        }))
        .await;
    response
        .assert_ok()
        .assert_json_path("name", "PSB Google")
        .assert_json_path("google_auth_allowed_domain", "example.org,other.invalid")
        .assert_json_path("google_oauth_client_id", "client-id")
        .assert_json_path("google_oauth_client_secret_set", true)
        .assert_json_path(
            "google_oauth_redirect_uri",
            "http://localhost:8000/auth/google/callback",
        )
        .assert_json_missing_path("google_oauth_client_secret")
        .assert_json_missing_path("google_oauth_client_secret_enc");
    assert!(!response.text().contains(secret));
    assert!(!response.text().contains("google_oauth_client_secret_enc"));

    let stored = stored_secret_enc(workspace_id).await?;
    assert!(!stored.is_empty());
    assert_ne!(stored, secret);
    assert_eq!(laravel::crypt::decrypt_string(&stored)?, secret);

    let stored_domain = stored_allowed_domain(workspace_id).await?;
    assert_eq!(stored_domain, "example.org,other.invalid");

    Ok(())
}

#[laravel::test]
async fn google_oauth_secret_retention_redirect_validation_and_clearing(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.retain@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;
    let first_ciphertext = stored_secret_enc(workspace_id).await?;
    assert_eq!(laravel::crypt::decrypt_string(&first_ciphertext)?, "super-secret");

    // Blank secret and blank redirect retain the stored values while changing the client id.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({
            "google_oauth_client_id": "  client-id-2  ",
            "google_oauth_client_secret": "   ",
            "google_oauth_redirect_uri": "  ",
        }))
        .await
        .assert_ok()
        .assert_json_path("google_oauth_client_id", "client-id-2")
        .assert_json_path("google_oauth_client_secret_set", true)
        .assert_json_path("google_oauth_redirect_uri", REDIRECT_URI);
    assert_eq!(stored_secret_enc(workspace_id).await?, first_ciphertext);

    // Omitted secret and redirect also keep the stored values.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({ "google_oauth_client_id": "client-id-3" }))
        .await
        .assert_ok()
        .assert_json_path("google_oauth_client_id", "client-id-3")
        .assert_json_path("google_oauth_client_secret_set", true)
        .assert_json_path("google_oauth_redirect_uri", REDIRECT_URI);
    assert_eq!(stored_secret_enc(workspace_id).await?, first_ciphertext);

    let invalid_redirects = [
        "http://evil.test/auth/google/callback",
        "https://localhost/auth/google/callback",
        "http://localhost/wrong/callback",
        "http://localhost/auth/google/callback?x=1",
        "http://localhost/auth/google/callback#frag",
        "http://user:pass@localhost/auth/google/callback",
        "ftp://localhost/auth/google/callback",
        "not a url",
    ];
    for invalid in invalid_redirects {
        app.patch("/api/v1/workspace/settings")
            .token("super-token")
            .json(json!({
                "google_oauth_client_id": "client-id-invalid",
                "google_oauth_redirect_uri": invalid,
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path_where("field_errors.google_oauth_redirect_uri", |message: String| {
                !message.is_empty()
            });
    }
    let stored_client_id: Option<String> =
        db::query!("SELECT google_oauth_client_id FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored_client_id.as_deref(), Some("client-id-3"));
    let stored_redirect: Option<String> =
        db::query!("SELECT google_oauth_redirect_uri FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored_redirect.as_deref(), Some(REDIRECT_URI));

    // Empty client id clears the stored secret and redirect.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({ "google_oauth_client_id": "   " }))
        .await
        .assert_ok()
        .assert_json_path("google_oauth_client_id", "")
        .assert_json_path("google_oauth_client_secret_set", false)
        .assert_json_path("google_oauth_redirect_uri", "");
    assert_eq!(stored_secret_enc(workspace_id).await?, "");
    let stored_redirect: Option<String> =
        db::query!("SELECT google_oauth_redirect_uri FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored_redirect.as_deref(), Some(""));

    // Without a stored secret, a non-empty client id requires a new secret.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({
            "google_oauth_client_id": "fresh-client-id",
            "google_oauth_redirect_uri": REDIRECT_URI,
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.google_oauth_client_secret",
            "google oauth client secret is required",
        );

    // Omitting the redirect defaults it to APP_URL/auth/google/callback.
    let app_url = laravel::config().app.url.trim().trim_end_matches('/').to_owned();
    let expected_redirect = format!("{app_url}/auth/google/callback");
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({
            "google_oauth_client_id": "default-redirect-id",
            "google_oauth_client_secret": "another-secret",
        }))
        .await
        .assert_ok()
        .assert_json_path("google_oauth_client_id", "default-redirect-id")
        .assert_json_path("google_oauth_client_secret_set", true)
        .assert_json_path("google_oauth_redirect_uri", expected_redirect.as_str());
    let stored = stored_secret_enc(workspace_id).await?;
    assert_eq!(laravel::crypt::decrypt_string(&stored)?, "another-secret");

    Ok(())
}

#[laravel::test]
async fn google_settings_update_requires_super_admin_and_valid_domain(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(
        workspace_id,
        "google_settings_only",
        "Google Settings Only",
        &["settings"],
    )
    .await?;
    let settings_only = create_member(
        workspace_id,
        "settings.google@nuralink.test",
        "Settings Google",
        "google_settings_only",
        &[],
    )
    .await?;
    create_api_token(settings_only.user.id, workspace_id, "settings-only-token").await?;
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-settings-token").await?;
    create_super_admin(workspace_id, "super.google.rules@nuralink.test", "super-token").await?;

    for token in [DEMO_API_TOKEN, "editor-settings-token", "settings-only-token"] {
        for body in [
            json!({ "google_auth_allowed_domain": "example.org" }),
            json!({ "google_oauth_client_id": "client-id" }),
            json!({ "google_oauth_client_secret": "secret" }),
            json!({ "google_oauth_redirect_uri": REDIRECT_URI }),
        ] {
            app.patch("/api/v1/workspace/settings")
                .token(token)
                .json(body)
                .await
                .assert_forbidden()
                .assert_json_path("code", "FORBIDDEN");
        }
    }
    assert_eq!(stored_allowed_domain(workspace_id).await?, "");
    assert_eq!(stored_secret_enc(workspace_id).await?, "");

    // Non-super callers can still update regular settings.
    app.patch("/api/v1/workspace/settings")
        .token("settings-only-token")
        .json(json!({ "name": "Regular Update" }))
        .await
        .assert_ok()
        .assert_json_path("name", "Regular Update");

    // Super admins can set a valid domain.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({ "google_auth_allowed_domain": "nuralink.test" }))
        .await
        .assert_ok()
        .assert_json_path("google_auth_allowed_domain", "nuralink.test");

    let oversized_list = (0..40)
        .map(|index| format!("domain{index}.example.org"))
        .collect::<Vec<_>>()
        .join(",");
    let invalid_domains = [
        "not-a-domain".to_owned(),
        "bad_domain.org".to_owned(),
        "bad domain.org".to_owned(),
        "-edge.org".to_owned(),
        "example..org".to_owned(),
        format!("{}.org", "a".repeat(64)),
        oversized_list,
    ];
    for invalid in invalid_domains {
        app.patch("/api/v1/workspace/settings")
            .token("super-token")
            .json(json!({ "google_auth_allowed_domain": invalid }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path_where("field_errors.google_auth_allowed_domain", |message: String| {
                !message.is_empty()
            });
    }
    assert_eq!(stored_allowed_domain(workspace_id).await?, "nuralink.test");

    Ok(())
}

#[laravel::test]
async fn web_super_admin_updates_google_settings_and_admin_is_forbidden(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_super_admin(workspace_id, "super.google.web@nuralink.test", "super-token").await?;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.patch("/settings")
        .acting_as(&super_admin)
        .json(json!({
            "google_auth_allowed_domain": "@Nuralink.Test",
            "google_oauth_client_id": "web-client-id",
            "google_oauth_client_secret": "web-secret",
            "google_oauth_redirect_uri": REDIRECT_URI,
        }))
        .await
        .assert_redirect_to(route!(settings::index)?);
    assert_eq!(stored_allowed_domain(workspace_id).await?, "nuralink.test");
    assert!(!stored_secret_enc(workspace_id).await?.is_empty());
    assert_eq!(
        laravel::crypt::decrypt_string(&stored_secret_enc(workspace_id).await?)?,
        "web-secret"
    );
    let stored_client_id: Option<String> =
        db::query!("SELECT google_oauth_client_id FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored_client_id.as_deref(), Some("web-client-id"));

    app.patch("/settings")
        .acting_as(&admin)
        .json(json!({ "google_auth_allowed_domain": "evil.test" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    assert_eq!(stored_allowed_domain(workspace_id).await?, "nuralink.test");

    app.patch("/settings")
        .acting_as(&super_admin)
        .from("/settings")
        .form([("google_auth_allowed_domain", "bad domain")])
        .await
        .assert_redirect_back_with_errors(&["google_auth_allowed_domain"]);
    assert_eq!(stored_allowed_domain(workspace_id).await?, "nuralink.test");

    let response = app.get("/settings").acting_as(&super_admin).await;
    response
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("settings.google_auth_allowed_domain", "nuralink.test")
        .equals("settings.google_oauth_client_id", "web-client-id")
        .equals("settings.google_oauth_client_secret_set", true)
        .equals("settings.google_oauth_redirect_uri", REDIRECT_URI)
        .missing("settings.google_oauth_client_secret")
        .missing("settings.google_oauth_client_secret_enc");
    assert!(!response.text().contains("web-secret"));

    Ok(())
}

#[laravel::test]
async fn public_google_auth_status_reflects_workspace_configuration(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.status@nuralink.test", "super-token").await?;

    app.get("/api/v1/auth/google/status")
        .await
        .assert_ok()
        .assert_json(json!({
            "configured": false,
            "enabled": false,
            "allowed_domain": "ui.ac.id",
        }));

    // Credentials alone do not configure Google Sign-In until the feature is enabled.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({
            "google_auth_allowed_domain": "nuralink.test",
            "google_oauth_client_id": "client-id",
            "google_oauth_client_secret": "super-secret",
            "google_oauth_redirect_uri": REDIRECT_URI,
        }))
        .await
        .assert_ok();
    app.get("/api/v1/auth/google/status")
        .await
        .assert_ok()
        .assert_json(json!({
            "configured": false,
            "enabled": false,
            "allowed_domain": "ui.ac.id",
        }));

    app.patch("/api/v1/workspace/features/googleSignIn")
        .token("super-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_ok();
    app.get("/api/v1/auth/google/status")
        .await
        .assert_ok()
        .assert_json(json!({
            "configured": true,
            "enabled": true,
            "allowed_domain": "nuralink.test",
        }));

    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({ "google_auth_allowed_domain": "*" }))
        .await
        .assert_ok();
    app.get("/api/v1/auth/google/status")
        .await
        .assert_ok()
        .assert_json(json!({
            "configured": true,
            "enabled": true,
            "allowed_domain": "*",
        }));

    // A legacy plaintext secret cannot be decrypted, so the workspace is treated as unavailable.
    let plaintext_secret = "legacy-plaintext";
    db::query!("UPDATE workspaces SET google_oauth_client_secret_enc = {plaintext_secret} WHERE id = {workspace_id}")
        .update()
        .await?;
    app.get("/api/v1/auth/google/status")
        .await
        .assert_ok()
        .assert_json(json!({
            "configured": false,
            "enabled": false,
            "allowed_domain": "ui.ac.id",
        }));

    Ok(())
}

#[laravel::test]
async fn web_shared_props_expose_google_auth_status_and_sanitized_error(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.props@nuralink.test", "super-token").await?;

    app.get("/login?google_auth_error=domain_rejected")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login")
        .equals(
            "google_auth",
            json!({ "configured": false, "enabled": false, "allowed_domain": "ui.ac.id" }),
        )
        .equals("google_auth_error", "domain_rejected");

    for code in [
        "invalid_state",
        "access_denied",
        "provider_error",
        "domain_rejected",
        "account_not_linked",
        "google_unavailable",
    ] {
        app.get(format!("/login?google_auth_error={code}"))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("google_auth_error", code);
    }

    app.get("/login?google_auth_error=not-a-real-code")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("google_auth_error", serde_json::Value::Null);
    app.get("/login?google_auth_error=%20domain_rejected%20")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("google_auth_error", "domain_rejected");

    configure_google_workspace(&app, "super-token", "nuralink.test").await?;
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .equals(
            "google_auth",
            json!({ "configured": true, "enabled": true, "allowed_domain": "nuralink.test" }),
        )
        .equals("google_auth_error", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn google_sign_in_logs_in_existing_member_through_fake_provider(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.login@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;

    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-123")
            .name("Admin Nuralink")
            .verified_email("admin@nuralink.test")
            .raw(json!({ "hd": "nuralink.test" })),
    );

    let redirect_response = app.get("/auth/google/redirect").with_ip([203, 0, 113, 10]).await;
    redirect_response.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);

    let callback = app
        .get("/auth/google/callback")
        .with_ip([203, 0, 113, 10])
        .with_cookies_from(&redirect_response)
        .await;
    callback.assert_redirect_to(route!(projects::index)?);

    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    callback.assert_authenticated_as(&admin);
    app.get("/projects")
        .with_cookies_from(&callback)
        .await
        .assert_ok()
        .assert_authenticated_as(&admin);

    Ok(())
}

#[laravel::test]
async fn google_sign_in_rejects_domain_mismatch_missing_hd_and_unlisted_member(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.domain@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;
    create_member(workspace_id, "staff@other.test", "Other Staff", "content_editor", &[]).await?;

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-1")
                .verified_email("admin@nuralink.test")
                .raw(json!({ "hd": "other.test" })),
        );
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to("/login?google_auth_error=domain_rejected")
            .assert_guest();
    }

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-2")
                .verified_email("admin@nuralink.test")
                .raw(json!({})),
        );
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to("/login?google_auth_error=domain_rejected")
            .assert_guest();
    }

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-3")
                .verified_email("staff@other.test")
                .raw(json!({ "hd": "other.test" })),
        );
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to("/login?google_auth_error=domain_rejected")
            .assert_guest();
    }

    Ok(())
}

#[laravel::test]
async fn google_sign_in_rejects_unknown_user_and_unverified_email(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.reject@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-unknown")
                .verified_email("nobody@nuralink.test")
                .raw(json!({ "hd": "nuralink.test" })),
        );
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to("/login?google_auth_error=account_not_linked")
            .assert_guest();
    }

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-unverified")
                .unverified_email("admin@nuralink.test")
                .raw(json!({ "hd": "nuralink.test" })),
        );
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to("/login?google_auth_error=domain_rejected")
            .assert_guest();
    }

    Ok(())
}

#[laravel::test]
async fn google_sign_in_maps_denied_and_unavailable_provider(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.denied@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;

    {
        let _social = social::fake().denied(Provider::GOOGLE);
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to("/login?google_auth_error=access_denied")
            .assert_guest();
    }

    // Disabling the feature makes the provider unavailable again.
    app.patch("/api/v1/workspace/features/googleSignIn")
        .token("super-token")
        .json(json!({ "enabled": false }))
        .await
        .assert_ok();

    app.get("/auth/google/redirect")
        .await
        .assert_redirect_to("/login?google_auth_error=google_unavailable");
    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/login?google_auth_error=google_unavailable")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn google_sign_in_unavailable_without_workspace_configuration(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/auth/google/redirect")
        .await
        .assert_redirect_to("/login?google_auth_error=google_unavailable");
    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/login?google_auth_error=google_unavailable")
        .assert_guest();

    // A plaintext (undecryptable) secret also leaves the provider unavailable.
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.legacy@nuralink.test", "super-token").await?;
    let client_id = "client-id";
    let secret = "legacy-plaintext";
    let redirect_uri = REDIRECT_URI;
    db::query!(
        "UPDATE workspaces
         SET google_oauth_client_id = {client_id},
             google_oauth_client_secret_enc = {secret},
             google_oauth_redirect_uri = {redirect_uri}
         WHERE id = {workspace_id}"
    )
    .update()
    .await?;
    app.patch("/api/v1/workspace/features/googleSignIn")
        .token("super-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_ok();
    app.get("/auth/google/redirect")
        .await
        .assert_redirect_to("/login?google_auth_error=google_unavailable");

    Ok(())
}

#[laravel::test]
async fn google_sign_in_falls_back_to_default_domain_and_honors_wildcard(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.default@nuralink.test", "super-token").await?;
    let staff = create_member(workspace_id, "staff@ui.ac.id", "UI Staff", "content_editor", &[]).await?;

    // Configure credentials without overriding the allowed domain, then enable the feature.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({
            "google_oauth_client_id": "client-id",
            "google_oauth_client_secret": "super-secret",
            "google_oauth_redirect_uri": REDIRECT_URI,
        }))
        .await
        .assert_ok();
    app.patch("/api/v1/workspace/features/googleSignIn")
        .token("super-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_ok();

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-ui")
                .verified_email("staff@ui.ac.id")
                .raw(json!({ "hd": "ui.ac.id" })),
        );
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to(route!(projects::index)?)
            .assert_authenticated_as(&staff);
    }

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-other")
                .verified_email("admin@nuralink.test")
                .raw(json!({ "hd": "nuralink.test" })),
        );
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to("/login?google_auth_error=domain_rejected")
            .assert_guest();
    }

    // Wildcard accepts a verified account even without an hd claim.
    app.patch("/api/v1/workspace/settings")
        .token("super-token")
        .json(json!({ "google_auth_allowed_domain": "*" }))
        .await
        .assert_ok();
    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-wildcard").verified_email("admin@nuralink.test"),
        );
        let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
        app.get("/auth/google/callback")
            .await
            .assert_redirect_to(route!(projects::index)?)
            .assert_authenticated_as(&admin);
    }

    Ok(())
}

#[laravel::test]
async fn google_auth_redirect_is_rate_limited_per_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let ip = [203, 0, 113, 200];

    for _ in 0..20 {
        app.get("/auth/google/redirect")
            .with_ip(ip)
            .await
            .assert_redirect_to("/login?google_auth_error=google_unavailable");
    }

    app.get("/auth/google/redirect")
        .with_ip(ip)
        .header("accept", "application/json")
        .await
        .assert_status(429)
        .assert_json_path("code", "RATE_LIMITED");

    // Another client IP still has its own allowance.
    app.get("/auth/google/redirect")
        .with_ip([203, 0, 113, 201])
        .await
        .assert_redirect_to("/login?google_auth_error=google_unavailable");

    Ok(())
}

fn app_with_google_env() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "env-client-id")
        .with_env("GOOGLE_CLIENT_SECRET", "env-client-secret")
        .create()
}

#[laravel::test(app = app_with_google_env)]
async fn google_auth_status_falls_back_to_env_provider(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/api/v1/auth/google/status")
        .await
        .assert_ok()
        .assert_json(json!({
            "configured": true,
            "enabled": true,
            "allowed_domain": "ui.ac.id",
        }));

    // A configured workspace provider takes precedence over the environment fallback.
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.google.env@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;
    app.get("/api/v1/auth/google/status")
        .await
        .assert_ok()
        .assert_json(json!({
            "configured": true,
            "enabled": true,
            "allowed_domain": "nuralink.test",
        }));

    Ok(())
}

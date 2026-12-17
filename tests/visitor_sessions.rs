mod support;

use app::http::handlers::visitor_auth::{VISITOR_PENDING_SESSION_KEY, sanitize_visitor_next};
use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::google_auth::visitor_email_allowed;
use app::services::pages::{StoredPageSettings, normalize_google_allowed_domains};
use app::services::visitor_sessions::{self, VISITOR_COOKIE, VISITOR_SESSION_MINUTES};
use app::support::AppError;
use laravel::auth::social::{self, Provider};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};
use support::{create_api_token, create_member, create_workspace, demo_id, seed_demo};

const REDIRECT_URI: &str = "http://localhost/auth/google/callback";

#[derive(db::FromRow)]
struct StoredVisitorRow {
    google_sub: String,
    email: String,
    name: String,
    hosted_domain: String,
    token_hash: String,
}

async fn create_super_admin(workspace_id: Uuid, email: &str, token: &str) -> laravel::Result<()> {
    let member = create_member(workspace_id, email, "Super Admin", "super_admin", &[]).await?;
    create_api_token(member.user.id, workspace_id, token).await?;
    Ok(())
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

async fn publish_page(app: &Application, body: serde_json::Value) -> String {
    let created = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(body).await;
    created.assert_created();
    let asset_id = created.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published.assert_ok();
    published.json()["asset"]["slug"].as_str().expect("slug").to_owned()
}

fn too_many_domains() -> String {
    (0..21)
        .map(|index| format!("domain{index}.example.org"))
        .collect::<Vec<_>>()
        .join(",")
}

#[laravel::test]
fn google_allowed_domains_normalizes_and_validates(_app: Application) {
    assert_eq!(
        normalize_google_allowed_domains(" UI.AC.ID, example.com , ui.ac.id ").expect("valid domains"),
        Some("ui.ac.id,example.com".to_owned())
    );
    assert_eq!(
        normalize_google_allowed_domains(" * ").expect("wildcard"),
        Some("*".to_owned())
    );
    assert_eq!(normalize_google_allowed_domains("").expect("empty"), None);
    assert_eq!(normalize_google_allowed_domains("  ,  ").expect("empty"), None);
    assert_eq!(
        normalize_google_allowed_domains("a.b.dev, ,A.B.DEV").expect("deduped"),
        Some("a.b.dev".to_owned())
    );

    let too_long = (0..20)
        .map(|index| format!("{index:02}{}.example.org", "a".repeat(55)))
        .collect::<Vec<_>>()
        .join(",");
    assert!(too_long.len() > 1000);
    let invalid_domains = [
        "bad domain".to_owned(),
        "a..b".to_owned(),
        "*foo".to_owned(),
        "nodot".to_owned(),
        "-edge.example".to_owned(),
        "edge-.example".to_owned(),
        ".leading.example".to_owned(),
        "trailing.example.".to_owned(),
        "bad_domain.example".to_owned(),
        "user@example.com".to_owned(),
        "example.com\nother.com".to_owned(),
        too_many_domains(),
        too_long,
    ];
    for invalid in invalid_domains {
        match normalize_google_allowed_domains(&invalid).expect_err("invalid domains must be rejected") {
            AppError::Validation { field, message } => {
                assert_eq!(field, "google_allowed_domains", "field for {invalid:?}");
                assert_eq!(message, "Google allowed domains are invalid.");
            }
            other => panic!("unexpected error for {invalid:?}: {other:?}"),
        }
    }
}

#[laravel::test]
fn visitor_email_policy_honors_page_override_workspace_default_wildcard_and_gmail(_app: Application) {
    assert!(!visitor_email_allowed(
        "staff@ui.ac.id",
        "ui.ac.id",
        Some("example.com"),
        "ui.ac.id"
    ));
    assert!(visitor_email_allowed(
        "staff@example.com",
        "example.com",
        Some("example.com"),
        "ui.ac.id"
    ));
    assert!(visitor_email_allowed(
        "user@other.test",
        "other.test",
        Some("example.com,other.test"),
        "ui.ac.id"
    ));
    assert!(visitor_email_allowed("staff@ui.ac.id", "ui.ac.id", None, "ui.ac.id"));
    assert!(!visitor_email_allowed(
        "staff@example.com",
        "example.com",
        None,
        "ui.ac.id"
    ));
    assert!(visitor_email_allowed("anyone@random.test", "", Some("*"), "ui.ac.id"));
    assert!(visitor_email_allowed(
        "someone@gmail.com",
        "",
        Some("gmail.com"),
        "ui.ac.id"
    ));
    assert!(visitor_email_allowed(
        "someone@gmail.com",
        "",
        Some("example.com,gmail.com"),
        "ui.ac.id"
    ));
    assert!(!visitor_email_allowed(
        "demo@example.invalid",
        "",
        Some("example.invalid"),
        "ui.ac.id"
    ));
    assert!(!visitor_email_allowed(
        "not-an-email",
        "ui.ac.id",
        Some("*"),
        "ui.ac.id"
    ));
}

#[laravel::test]
fn visitor_cookie_and_next_helpers(_app: Application) {
    assert_eq!(
        visitor_sessions::visitor_cookie_header("tok_ABC-123", false),
        "nuralink_visitor=tok_ABC-123; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200"
    );
    let secure = visitor_sessions::visitor_cookie_header("tok", true);
    assert!(
        secure.ends_with("; Secure"),
        "unexpected secure cookie header: {secure}"
    );
    assert_eq!(
        visitor_sessions::extract_visitor_token_from_cookie_header("theme=dark; nuralink_visitor=abc_DEF-123; other=1"),
        Some("abc_DEF-123".to_owned())
    );
    assert_eq!(
        visitor_sessions::extract_visitor_token_from_cookie_header("nuralink_visitor=; other=1"),
        None
    );
    assert_eq!(
        visitor_sessions::extract_visitor_token_from_cookie_header("other=1"),
        None
    );

    assert_eq!(sanitize_visitor_next(Some("/p/demo?x=1"), "demo"), "/p/demo?x=1");
    assert_eq!(sanitize_visitor_next(Some("https://evil.test/x"), "demo"), "/p/demo");
    assert_eq!(sanitize_visitor_next(Some("//evil.test/x"), "demo"), "/p/demo");
    assert_eq!(sanitize_visitor_next(Some("/\\evil.test"), "demo"), "/p/demo");
    assert_eq!(sanitize_visitor_next(Some("/p/../secret"), "demo"), "/p/demo");
    assert_eq!(sanitize_visitor_next(None, "demo"), "/p/demo");
}

#[laravel::test]
async fn page_settings_save_normalize_clear_and_validate_google_allowed_domains(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Google Gate Settings",
            "slug": "google-gate-settings",
            "initial_draft": {
                "settings": {
                    "require_ui_sign_in": true,
                    "google_allowed_domains": " UI.AC.ID, example.com , ui.ac.id "
                }
            }
        }))
        .await;
    created
        .assert_created()
        .assert_json_path("draft.settings.require_ui_sign_in", true)
        .assert_json_path("draft.settings.google_allowed_domains", "ui.ac.id,example.com");
    let asset_id = created.json()["asset"]["id"].as_str().expect("asset id").to_owned();

    app.get(format!("/api/v1/pages/{asset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.settings.require_ui_sign_in", true)
        .assert_json_path("draft.settings.google_allowed_domains", "ui.ac.id,example.com");

    // Omitted google_allowed_domains keeps the stored list; other settings update normally.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "locale": "en" }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 2)
        .assert_json_path("draft.settings.locale", "en")
        .assert_json_path("draft.settings.require_ui_sign_in", true)
        .assert_json_path("draft.settings.google_allowed_domains", "ui.ac.id,example.com");

    // Explicit JSON null clears the stored list.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": { "google_allowed_domains": null }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 3)
        .assert_json_missing_path("draft.settings.google_allowed_domains")
        .assert_json_path("draft.settings.require_ui_sign_in", true);

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 3,
            "settings": { "google_allowed_domains": "example.com, example.org" }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.settings.google_allowed_domains", "example.com,example.org");

    // A blank string also clears the stored list.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 4,
            "settings": { "google_allowed_domains": "   " }
        }))
        .await
        .assert_ok()
        .assert_json_missing_path("draft.settings.google_allowed_domains");

    // Domains may be stored even when sign-in is not required.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 5,
            "settings": { "require_ui_sign_in": false, "google_allowed_domains": "example.com" }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.settings.require_ui_sign_in", false)
        .assert_json_path("draft.settings.google_allowed_domains", "example.com");

    for invalid in [
        json!("bad domain"),
        json!("a..b"),
        json!("*foo"),
        json!(too_many_domains()),
    ] {
        app.put(format!("/api/v1/pages/{asset_id}/draft"))
            .token(DEMO_API_TOKEN)
            .json(json!({
                "expected_revision": 6,
                "settings": { "google_allowed_domains": invalid }
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path(
                "field_errors.google_allowed_domains",
                "Google allowed domains are invalid.",
            );
    }

    app.get(format!("/api/v1/pages/{asset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 6)
        .assert_json_path("draft.settings.google_allowed_domains", "example.com")
        .assert_json_path("draft.settings.require_ui_sign_in", false);

    Ok(())
}

#[laravel::test]
async fn public_gated_page_hides_fields_and_requires_visitor_for_submit_and_unlock(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Gated Form",
            "slug": "gated-form",
            "initial_draft": {
                "settings": { "require_ui_sign_in": true, "google_allowed_domains": "ui.ac.id" }
            }
        }),
    )
    .await;

    let public = app.get(format!("/api/v1/public/pages/{slug}")).await;
    public
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("require_ui_sign_in", true)
        .assert_json_path("visitor_signed_in", false)
        .assert_json_path("visitor_sign_in_configured", false)
        .assert_json_missing_path("fields")
        .assert_json_missing_path("visitor_email")
        .assert_json_missing_path("google_allowed_domains")
        .assert_json_missing_path("settings.require_ui_sign_in")
        .assert_json_missing_path("settings.google_allowed_domains");
    assert!(!public.text().contains("google_allowed_domains"));
    assert!(!public.text().contains("password_hash"));

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({ "answers": { "f_name": "Alice" } }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "VISITOR_SIGN_IN_REQUIRED")
        .assert_json_path("message", "Sign in with Google to continue.");
    app.assert_database_count("submissions", 0).await;

    app.post(format!("/api/v1/public/pages/{slug}/unlock"))
        .with_ip([203, 0, 113, 101])
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "VISITOR_SIGN_IN_REQUIRED");

    let before = laravel::now().timestamp().as_second();
    let (token, dto) = visitor_sessions::establish_visitor_session(
        workspace_id,
        " Student@UI.AC.ID ",
        "UI.AC.ID",
        "  Student Name  ",
        " google-sub-1 ",
    )
    .await?;
    let after = laravel::now().timestamp().as_second();
    assert_eq!(dto.email, "student@ui.ac.id");
    assert_eq!(dto.name, "Student Name");
    assert_eq!(dto.workspace_id, workspace_id);
    let expires_second = dto.expires_at.as_second();
    assert!(
        expires_second >= before + VISITOR_SESSION_MINUTES * 60
            && expires_second <= after + VISITOR_SESSION_MINUTES * 60
    );
    assert_eq!(token.len(), 43);
    assert!(
        token
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
    );
    assert_eq!(
        visitor_sessions::hash_visitor_token(&token),
        hex::encode(Sha256::digest(token.as_bytes()))
    );

    let stored: Option<StoredVisitorRow> = db::query!(
        "SELECT google_sub, email, name, hosted_domain, token_hash
         FROM visitor_sessions
         WHERE workspace_id = {workspace_id} AND email = 'student@ui.ac.id'"
    )
    .select_one_as::<StoredVisitorRow>()
    .await?;
    let stored = stored.expect("visitor session row");
    assert_eq!(stored.google_sub, "google-sub-1");
    assert_eq!(stored.email, "student@ui.ac.id");
    assert_eq!(stored.name, "Student Name");
    assert_eq!(stored.hosted_domain, "ui.ac.id");
    assert_eq!(stored.token_hash, visitor_sessions::hash_visitor_token(&token));
    assert_ne!(stored.token_hash, token);

    app.get(format!("/api/v1/public/pages/{slug}"))
        .cookie(VISITOR_COOKIE, &token)
        .await
        .assert_ok()
        .assert_json_path("require_ui_sign_in", true)
        .assert_json_path("visitor_signed_in", true)
        .assert_json_path("visitor_email", "student@ui.ac.id")
        .assert_json_path("visitor_sign_in_configured", false)
        .assert_json_path("fields.0.id", "f_name");

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("cookie", format!("theme=dark; {VISITOR_COOKIE}={token}"))
        .json(json!({ "answers": { "f_name": "Alice" } }))
        .await
        .assert_created()
        .assert_json_path("success", true);

    app.post(format!("/api/v1/public/pages/{slug}/unlock"))
        .with_ip([203, 0, 113, 102])
        .cookie(VISITOR_COOKIE, &token)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("page.locked", false)
        .assert_json_path("page.require_ui_sign_in", true)
        .assert_json_path("page.visitor_signed_in", true)
        .assert_json_path("page.visitor_email", "student@ui.ac.id")
        .assert_json_path("page.fields.0.id", "f_name")
        .assert_json_path_where("unlock_token", |unlock: String| unlock.is_empty());

    Ok(())
}

#[laravel::test]
async fn gated_protected_page_requires_both_visitor_and_password(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Gated Protected Form",
            "slug": "gated-protected",
            "initial_draft": {
                "settings": {
                    "require_ui_sign_in": true,
                    "protected": true,
                    "password": "secret-pass"
                }
            }
        }),
    )
    .await;
    let (token, _) = visitor_sessions::establish_visitor_session(
        workspace_id,
        "student@ui.ac.id",
        "ui.ac.id",
        "Student",
        "sub-protected",
    )
    .await?;

    app.get(format!("/api/v1/public/pages/{slug}"))
        .cookie(VISITOR_COOKIE, &token)
        .await
        .assert_ok()
        .assert_json_path("locked", true)
        .assert_json_path("require_ui_sign_in", true)
        .assert_json_path("visitor_signed_in", true)
        .assert_json_path("visitor_email", "student@ui.ac.id")
        .assert_json_missing_path("fields");

    app.post(format!("/api/v1/public/pages/{slug}/unlock"))
        .with_ip([203, 0, 113, 111])
        .json(json!({ "password": "secret-pass" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "VISITOR_SIGN_IN_REQUIRED");

    app.post(format!("/api/v1/public/pages/{slug}/unlock"))
        .with_ip([203, 0, 113, 112])
        .cookie(VISITOR_COOKIE, &token)
        .json(json!({ "password": "wrong-pass" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "INVALID_PASSWORD");

    let unlocked = app
        .post(format!("/api/v1/public/pages/{slug}/unlock"))
        .with_ip([203, 0, 113, 113])
        .cookie(VISITOR_COOKIE, &token)
        .json(json!({ "password": "secret-pass" }))
        .await;
    unlocked
        .assert_ok()
        .assert_json_path("page.locked", false)
        .assert_json_path("page.require_ui_sign_in", true)
        .assert_json_path("page.visitor_signed_in", true)
        .assert_json_path("page.visitor_email", "student@ui.ac.id")
        .assert_json_path("page.fields.0.id", "f_name");
    let unlock_token = unlocked.json()["unlock_token"]
        .as_str()
        .expect("unlock token")
        .to_owned();

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .cookie(VISITOR_COOKIE, &token)
        .json(json!({ "answers": { "f_name": "Alice" } }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "PAGE_LOCKED");

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .cookie(VISITOR_COOKIE, &token)
        .json(json!({
            "answers": { "f_name": "Alice" },
            "unlock_token": unlock_token
        }))
        .await
        .assert_created()
        .assert_json_path("success", true);

    app.get(format!("/api/v1/public/pages/{slug}"))
        .cookie(VISITOR_COOKIE, "invalid-token")
        .await
        .assert_ok()
        .assert_json_path("locked", true)
        .assert_json_path("visitor_signed_in", false)
        .assert_json_missing_path("fields")
        .assert_json_missing_path("visitor_email");

    Ok(())
}

#[laravel::test]
async fn visitor_domain_policy_workspace_isolation_and_gmail_exemption(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let override_slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Domain Override",
            "slug": "domain-override",
            "initial_draft": {
                "settings": { "require_ui_sign_in": true, "google_allowed_domains": "example.com" }
            }
        }),
    )
    .await;

    let (ui_token, _) = visitor_sessions::establish_visitor_session(
        workspace_id,
        "student@ui.ac.id",
        "ui.ac.id",
        "UI Student",
        "sub-ui",
    )
    .await?;
    let override_settings = StoredPageSettings {
        google_allowed_domains: Some("example.com".to_owned()),
        ..StoredPageSettings::default()
    };
    assert!(
        !visitor_sessions::validate_visitor_identity(workspace_id, &override_settings, "student@ui.ac.id", "ui.ac.id")
            .await?
    );
    assert!(
        visitor_sessions::validate_visitor_identity(
            workspace_id,
            &override_settings,
            "user@example.com",
            "example.com"
        )
        .await?
    );
    assert!(
        visitor_sessions::resolve_visitor_allowed(&override_settings, workspace_id, Some(&ui_token))
            .await?
            .is_none()
    );
    let default_settings = StoredPageSettings::default();
    assert!(
        visitor_sessions::resolve_visitor_allowed(&default_settings, workspace_id, Some(&ui_token))
            .await?
            .is_some()
    );

    app.get(format!("/api/v1/public/pages/{override_slug}"))
        .cookie(VISITOR_COOKIE, &ui_token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", false)
        .assert_json_missing_path("fields")
        .assert_json_missing_path("visitor_email");
    app.post(format!("/api/v1/public/pages/{override_slug}/submit"))
        .cookie(VISITOR_COOKIE, &ui_token)
        .json(json!({ "answers": { "f_name": "Alice" } }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "VISITOR_SIGN_IN_REQUIRED");

    let (example_token, _) = visitor_sessions::establish_visitor_session(
        workspace_id,
        "user@example.com",
        "example.com",
        "Example User",
        "sub-example",
    )
    .await?;
    app.get(format!("/api/v1/public/pages/{override_slug}"))
        .cookie(VISITOR_COOKIE, &example_token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", true)
        .assert_json_path("visitor_email", "user@example.com")
        .assert_json_path("fields.0.id", "f_name");
    app.post(format!("/api/v1/public/pages/{override_slug}/submit"))
        .cookie(VISITOR_COOKIE, &example_token)
        .json(json!({ "answers": { "f_name": "Example" } }))
        .await
        .assert_created();

    // Wildcard and gmail.com consumer exemption follow google_email_allowed semantics.
    let wildcard_slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Wildcard Gate",
            "slug": "wildcard-gate",
            "initial_draft": {
                "settings": { "require_ui_sign_in": true, "google_allowed_domains": "*" }
            }
        }),
    )
    .await;
    let (wildcard_token, _) = visitor_sessions::establish_visitor_session(
        workspace_id,
        "anyone@random.test",
        "",
        "Random User",
        "sub-random",
    )
    .await?;
    app.get(format!("/api/v1/public/pages/{wildcard_slug}"))
        .cookie(VISITOR_COOKIE, &wildcard_token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", true)
        .assert_json_path("visitor_email", "anyone@random.test")
        .assert_json_path("fields.0.id", "f_name");

    let gmail_slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Gmail Gate",
            "slug": "gmail-gate",
            "initial_draft": {
                "settings": { "require_ui_sign_in": true, "google_allowed_domains": "gmail.com" }
            }
        }),
    )
    .await;
    let (gmail_token, _) =
        visitor_sessions::establish_visitor_session(workspace_id, "someone@gmail.com", "", "Gmail User", "sub-gmail")
            .await?;
    app.get(format!("/api/v1/public/pages/{gmail_slug}"))
        .cookie(VISITOR_COOKIE, &gmail_token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", true)
        .assert_json_path("visitor_email", "someone@gmail.com");
    let (googlemail_token, _) = visitor_sessions::establish_visitor_session(
        workspace_id,
        "someone@googlemail.com",
        "",
        "Googlemail User",
        "sub-googlemail",
    )
    .await?;
    app.get(format!("/api/v1/public/pages/{gmail_slug}"))
        .cookie(VISITOR_COOKIE, &googlemail_token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", false)
        .assert_json_missing_path("fields");

    // A session from another workspace never unlocks this workspace's page.
    let other_workspace_id = create_workspace("Other Visitor Workspace", "other-visitor-workspace").await?;
    let (other_token, _) = visitor_sessions::establish_visitor_session(
        other_workspace_id,
        "student@ui.ac.id",
        "ui.ac.id",
        "Other Student",
        "sub-other",
    )
    .await?;
    assert!(
        visitor_sessions::visitor_for_page(workspace_id, Some(&other_token))
            .await?
            .is_none()
    );
    app.get(format!("/api/v1/public/pages/{override_slug}"))
        .cookie(VISITOR_COOKIE, &other_token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", false)
        .assert_json_missing_path("fields");
    app.post(format!("/api/v1/public/pages/{override_slug}/submit"))
        .cookie(VISITOR_COOKIE, &other_token)
        .json(json!({ "answers": { "f_name": "Other" } }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "VISITOR_SIGN_IN_REQUIRED");

    Ok(())
}

#[laravel::test]
async fn visitor_session_expires_and_can_be_revoked(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Expiring Gate",
            "slug": "expiring-gate",
            "initial_draft": {
                "settings": { "require_ui_sign_in": true }
            }
        }),
    )
    .await;

    let (token, _dto) = visitor_sessions::establish_visitor_session(
        workspace_id,
        "student@ui.ac.id",
        "ui.ac.id",
        "Student",
        "sub-expiring",
    )
    .await?;
    app.travel((VISITOR_SESSION_MINUTES * 60 - 1).seconds());
    assert!(visitor_sessions::find_visitor_session(&token).await?.is_some());
    app.get(format!("/api/v1/public/pages/{slug}"))
        .cookie(VISITOR_COOKIE, &token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", true);

    // The session is invalid at the exact expiry boundary.
    app.travel(1.seconds());
    assert!(visitor_sessions::find_visitor_session(&token).await?.is_none());
    app.get(format!("/api/v1/public/pages/{slug}"))
        .cookie(VISITOR_COOKIE, &token)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", false)
        .assert_json_missing_path("fields");
    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .cookie(VISITOR_COOKIE, &token)
        .json(json!({ "answers": { "f_name": "Late" } }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "VISITOR_SIGN_IN_REQUIRED");

    let (active_token, _) = visitor_sessions::establish_visitor_session(
        workspace_id,
        "student@ui.ac.id",
        "ui.ac.id",
        "Student",
        "sub-revoke",
    )
    .await?;
    assert!(visitor_sessions::find_visitor_session(&active_token).await?.is_some());
    visitor_sessions::revoke_visitor_session(&active_token).await?;
    assert!(visitor_sessions::find_visitor_session(&active_token).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn visitor_oauth_redirect_handles_invalid_slug_unknown_page_and_unconfigured_workspace(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Visitor OAuth Page",
            "slug": "visitor-oauth-page",
            "initial_draft": { "settings": { "require_ui_sign_in": true } }
        }),
    )
    .await;

    app.get("/auth/google/visitor/redirect")
        .await
        .assert_redirect_to("/login?visitor_error=invalid_page");
    app.get("/auth/google/visitor/redirect?slug=unknown-page")
        .await
        .assert_redirect_to("/p/unknown-page?visitor_error=unavailable");
    app.get(format!("/auth/google/visitor/redirect?slug={slug}"))
        .await
        .assert_redirect_to(format!("/p/{slug}?visitor_error=google_unavailable"));
    app.get("/auth/google/visitor/callback")
        .await
        .assert_redirect_to("/login?visitor_error=invalid_state");

    Ok(())
}

#[laravel::test]
async fn visitor_oauth_redirect_builds_google_authorize_url_when_configured(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.visitor.url@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;
    let slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Visitor OAuth Configured",
            "slug": "visitor-oauth-configured",
            "initial_draft": { "settings": { "require_ui_sign_in": true } }
        }),
    )
    .await;

    let response = app
        .get(format!("/auth/google/visitor/redirect?slug={slug}&next=%2Fp%2F{slug}"))
        .await;
    response
        .assert_redirect()
        .assert_redirect_contains("accounts.google.com")
        .assert_redirect_contains("client_id=client-id")
        .assert_redirect_contains("prompt=select_account")
        .assert_session_present(VISITOR_PENDING_SESSION_KEY);

    let public = app.get(format!("/api/v1/public/pages/{slug}")).await;
    public
        .assert_ok()
        .assert_json_path("require_ui_sign_in", true)
        .assert_json_path("visitor_signed_in", false)
        .assert_json_path("visitor_sign_in_configured", true)
        .assert_json_missing_path("fields");

    Ok(())
}

#[laravel::test]
async fn visitor_oauth_fake_flow_establishes_cookie_session_and_unlocks_gate(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.visitor.flow@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;
    let slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Visitor Flow",
            "slug": "visitor-flow",
            "initial_draft": { "settings": { "require_ui_sign_in": true } }
        }),
    )
    .await;

    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-visitor-1")
            .name("Visitor One")
            .verified_email("Visitor@Nuralink.Test")
            .raw(json!({ "hd": "nuralink.test" })),
    );

    let start = app
        .get(format!(
            "/auth/google/visitor/redirect?slug={slug}&next=%2Fp%2F{slug}%3Fref%3Dgoogle"
        ))
        .with_ip([203, 0, 113, 211])
        .await;
    start
        .assert_redirect_contains("social.fake/google/authorize")
        .assert_session_present(VISITOR_PENDING_SESSION_KEY);
    social.assert_redirected(Provider::GOOGLE);

    let callback = app
        .get("/auth/google/visitor/callback")
        .with_ip([203, 0, 113, 211])
        .with_cookies_from(&start)
        .await;
    callback
        .assert_redirect_to(format!("/p/{slug}?ref=google"))
        .assert_cookie_present(VISITOR_COOKIE)
        .assert_session_missing(VISITOR_PENDING_SESSION_KEY);
    let token = callback.cookie(VISITOR_COOKIE).expect("visitor cookie value");
    assert_eq!(token.len(), 43);

    let set_cookies: Vec<String> = callback
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .map(str::to_owned)
        .collect();
    let visitor_header = set_cookies
        .iter()
        .find(|value| value.starts_with(&format!("{VISITOR_COOKIE}=")))
        .expect("visitor Set-Cookie header");
    assert!(visitor_header.contains("Path=/"), "header: {visitor_header}");
    assert!(visitor_header.contains("HttpOnly"), "header: {visitor_header}");
    assert!(visitor_header.contains("SameSite=Lax"), "header: {visitor_header}");
    assert!(visitor_header.contains("Max-Age=43200"), "header: {visitor_header}");
    assert!(!visitor_header.contains("Secure"), "header: {visitor_header}");

    let stored: Option<StoredVisitorRow> = db::query!(
        "SELECT google_sub, email, name, hosted_domain, token_hash
         FROM visitor_sessions
         WHERE workspace_id = {workspace_id} AND email = 'visitor@nuralink.test'"
    )
    .select_one_as::<StoredVisitorRow>()
    .await?;
    let stored = stored.expect("visitor session row");
    assert_eq!(stored.google_sub, "google-visitor-1");
    assert_eq!(stored.email, "visitor@nuralink.test");
    assert_eq!(stored.name, "Visitor One");
    assert_eq!(stored.hosted_domain, "nuralink.test");
    assert_eq!(stored.token_hash, visitor_sessions::hash_visitor_token(&token));
    assert_ne!(stored.token_hash, token);

    app.get(format!("/api/v1/public/pages/{slug}"))
        .cookie(VISITOR_COOKIE, &token)
        .await
        .assert_ok()
        .assert_json_path("require_ui_sign_in", true)
        .assert_json_path("visitor_signed_in", true)
        .assert_json_path("visitor_email", "visitor@nuralink.test")
        .assert_json_path("visitor_sign_in_configured", true)
        .assert_json_path("fields.0.id", "f_name");

    app.get(format!("/api/v1/public/pages/{slug}"))
        .with_cookies_from(&callback)
        .await
        .assert_ok()
        .assert_json_path("visitor_signed_in", true)
        .assert_json_path("visitor_email", "visitor@nuralink.test");

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .with_cookies_from(&callback)
        .json(json!({ "answers": { "f_name": "Visitor One" } }))
        .await
        .assert_created()
        .assert_json_path("success", true);

    // The pending login is single-use: replaying the callback without a pending session fails.
    app.get("/auth/google/visitor/callback")
        .with_ip([203, 0, 113, 212])
        .with_cookies_from(&callback)
        .await
        .assert_redirect_to("/login?visitor_error=invalid_state")
        .assert_cookie_missing(VISITOR_COOKIE);

    Ok(())
}

#[laravel::test]
async fn visitor_oauth_callback_maps_denied_domain_rejection_unverified_and_sanitizes_next(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_super_admin(workspace_id, "super.visitor.errors@nuralink.test", "super-token").await?;
    configure_google_workspace(&app, "super-token", "nuralink.test").await?;
    let slug = publish_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Visitor Errors",
            "slug": "visitor-errors",
            "initial_draft": { "settings": { "require_ui_sign_in": true } }
        }),
    )
    .await;

    {
        let _social = social::fake().denied(Provider::GOOGLE);
        let start = app
            .get(format!("/auth/google/visitor/redirect?slug={slug}"))
            .with_ip([203, 0, 113, 221])
            .await;
        start.assert_redirect();
        app.get("/auth/google/visitor/callback")
            .with_ip([203, 0, 113, 221])
            .with_cookies_from(&start)
            .await
            .assert_redirect_to(format!("/p/{slug}?visitor_error=access_denied"))
            .assert_cookie_missing(VISITOR_COOKIE);
    }

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-other-domain")
                .verified_email("visitor@other.test")
                .raw(json!({ "hd": "other.test" })),
        );
        let start = app
            .get(format!("/auth/google/visitor/redirect?slug={slug}"))
            .with_ip([203, 0, 113, 222])
            .await;
        start.assert_redirect();
        app.get("/auth/google/visitor/callback")
            .with_ip([203, 0, 113, 222])
            .with_cookies_from(&start)
            .await
            .assert_redirect_to(format!("/p/{slug}?visitor_error=domain_rejected"))
            .assert_cookie_missing(VISITOR_COOKIE);
    }

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-unverified")
                .unverified_email("visitor@nuralink.test")
                .raw(json!({ "hd": "nuralink.test" })),
        );
        let start = app
            .get(format!("/auth/google/visitor/redirect?slug={slug}"))
            .with_ip([203, 0, 113, 223])
            .await;
        start.assert_redirect();
        app.get("/auth/google/visitor/callback")
            .with_ip([203, 0, 113, 223])
            .with_cookies_from(&start)
            .await
            .assert_redirect_to(format!("/p/{slug}?visitor_error=domain_rejected"))
            .assert_cookie_missing(VISITOR_COOKIE);
    }

    {
        let _social = social::fake().with(
            Provider::GOOGLE,
            social::User::fake("google-safe-next")
                .verified_email("visitor@nuralink.test")
                .raw(json!({ "hd": "nuralink.test" })),
        );
        let pending = json!({
            VISITOR_PENDING_SESSION_KEY: {
                "workspace_id": workspace_id,
                "slug": slug,
                "next": "https://evil.test/steal"
            }
        });
        app.get("/auth/google/visitor/callback")
            .with_ip([203, 0, 113, 224])
            .with_session(pending)
            .await
            .assert_redirect_to(format!("/p/{slug}"))
            .assert_cookie_present(VISITOR_COOKIE);
    }

    Ok(())
}

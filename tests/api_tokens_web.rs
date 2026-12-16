mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::api_tokens as api_token_service;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

#[derive(db::FromRow)]
struct StoredApiToken {
    user_id: Uuid,
    workspace_id: Uuid,
    name: String,
    token_hash: String,
    token_prefix: String,
    created_at: Timestamp,
    expires_at: Option<Timestamp>,
    revoked_at: Option<Timestamp>,
    last_used_at: Option<Timestamp>,
}

async fn stored_token(token_id: Uuid) -> laravel::Result<StoredApiToken> {
    let row: Option<StoredApiToken> = db::query!(
        "SELECT user_id, workspace_id, name, token_hash, token_prefix,
                created_at, expires_at, revoked_at, last_used_at
         FROM api_tokens WHERE id = {token_id}"
    )
    .select_one_as()
    .await?;
    Ok(row.expect("stored API token"))
}

async fn create_token_via_api(app: &Application, token: &str, body: Value) -> (Uuid, Value) {
    let response = app.post("/api/v1/workspace/api-tokens").token(token).json(body).await;
    response.assert_created();
    let payload = response.json();
    let token_id = demo_id(payload["token"]["id"].as_str().expect("token id"));
    (token_id, payload)
}

fn inertia_page_json(response: &TestResponse) -> Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

fn raw_token_from_page(response: &TestResponse) -> String {
    let page = inertia_page_json(response);
    page["flash"]["api_token_raw"]
        .as_str()
        .expect("flash api_token_raw")
        .to_owned()
}

fn assert_raw_token_shape(raw: &str) {
    assert_eq!(raw.len(), 44, "raw token is nrl_ plus 40 hex characters");
    let hex_part = raw
        .strip_prefix("nrl_")
        .unwrap_or_else(|| panic!("raw token must start with nrl_: {raw}"));
    assert_eq!(hex_part.len(), 40);
    assert!(
        hex_part
            .chars()
            .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character)),
        "raw token must be lowercase hex: {raw}"
    );
}

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_api_tokens_settings(app: Application) {
    app.get("/settings/api-tokens").await.assert_redirect_to("/login");
    app.get("/settings/api_tokens").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_api_tokens_tab_renders_prefixes_statuses_and_alias_without_secrets(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let (active_id, active) = create_token_via_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Active Web Token", "expires_in_days": 5 }),
    )
    .await;
    let (revoked_id, revoked) =
        create_token_via_api(&app, DEMO_API_TOKEN, json!({ "name": "Revoked Web Token" })).await;
    app.delete(format!("/api/v1/workspace/api-tokens/{revoked_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    db::query!("UPDATE api_tokens SET created_at = now() - interval '3 hours' WHERE name = 'Local demo token'")
        .update()
        .await?;
    db::query!("UPDATE api_tokens SET created_at = now() - interval '1 hour' WHERE id = {active_id}")
        .update()
        .await?;
    db::query!("UPDATE api_tokens SET created_at = now() - interval '2 hours' WHERE id = {revoked_id}")
        .update()
        .await?;

    let active_raw = active["raw_token"].as_str().expect("active raw");
    let active_prefix = &active_raw[..12];
    let revoked_raw = revoked["raw_token"].as_str().expect("revoked raw");
    let active_hash = api_token_service::hash_api_token(active_raw);
    let revoked_hash = api_token_service::hash_api_token(revoked_raw);

    let page = app.get("/settings/api-tokens").acting_as(&admin).await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "api-tokens")
        .has_count("api_tokens", 3)
        .equals("api_tokens.0.id", active_id.to_string())
        .equals("api_tokens.0.name", "Active Web Token")
        .equals("api_tokens.0.token_prefix", active_prefix)
        .equals("api_tokens.0.user_id", DEMO_ADMIN_ID)
        .equals("api_tokens.0.user_name", "Admin Nuralink")
        .equals("api_tokens.0.user_email", "admin@nuralink.test")
        .equals("api_tokens.0.is_revoked", false)
        .equals("api_tokens.0.is_expired", false)
        .equals("api_tokens.1.id", revoked_id.to_string())
        .equals("api_tokens.1.name", "Revoked Web Token")
        .equals("api_tokens.1.is_revoked", true)
        .equals("api_tokens.1.is_expired", false)
        .has("api_tokens.1.revoked_at")
        .equals("api_tokens.2.name", "Local demo token")
        .equals("api_tokens.2.token_prefix", "")
        .equals("api_tokens.2.is_revoked", false)
        .missing("api_tokens.0.token_hash")
        .missing("api_tokens.0.raw_token")
        .missing("api_tokens.1.token_hash");
    assert!(!page.text().contains(active_raw));
    assert!(!page.text().contains(revoked_raw));
    assert!(!page.text().contains(&active_hash));
    assert!(!page.text().contains(&revoked_hash));
    assert!(!page.text().contains("token_hash"));

    let alias = app.get("/settings/api_tokens").acting_as(&admin).await;
    alias
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "api-tokens")
        .has_count("api_tokens", 3)
        .equals("api_tokens.0.name", "Active Web Token")
        .equals("api_tokens.2.name", "Local demo token");
    Ok(())
}

#[laravel::test]
async fn web_all_settings_tabs_include_api_tokens_prop(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    for (path, expected_tab) in [
        ("/settings", "general"),
        ("/settings/general", "general"),
        ("/settings/features", "features"),
        ("/settings/templates", "templates"),
        ("/settings/message-templates", "templates"),
        ("/settings/documents", "documents"),
        ("/settings/document-studio", "documents"),
        ("/settings/audit", "audit"),
        ("/settings/api-tokens", "api-tokens"),
        ("/settings/api_tokens", "api-tokens"),
    ] {
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Index")
            .equals("tab", expected_tab)
            .has("api_tokens")
            .has_count("api_tokens", 1)
            .equals("api_tokens.0.name", "Local demo token")
            .equals("api_tokens.0.token_prefix", "")
            .equals("api_tokens.0.is_revoked", false)
            .equals("api_tokens.0.is_expired", false);
    }
    Ok(())
}

#[laravel::test]
async fn web_api_tokens_tab_permissions_editor_forbidden_users_only_fallback_and_settings_only_visible(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings/api-tokens")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.get("/settings/api_tokens")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    create_role(workspace_id, "tokens_web_users", "Tokens Web Users", &["users"]).await?;
    let users_only = create_member(
        workspace_id,
        "tokens.web.users@nuralink.test",
        "Tokens Web Users",
        "tokens_web_users",
        &[],
    )
    .await?;
    for path in ["/settings/api-tokens", "/settings/api_tokens"] {
        app.get(path)
            .acting_as(&users_only)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Index")
            .equals("tab", "api-tokens")
            .has("api_tokens")
            .has_count("api_tokens", 0);
    }

    create_role(
        workspace_id,
        "tokens_web_settings",
        "Tokens Web Settings",
        &["settings"],
    )
    .await?;
    let settings_only = create_member(
        workspace_id,
        "tokens.web.settings@nuralink.test",
        "Tokens Web Settings",
        "tokens_web_settings",
        &[],
    )
    .await?;
    app.get("/settings/api-tokens")
        .acting_as(&settings_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "api-tokens")
        .has_count("api_tokens", 1)
        .equals("api_tokens.0.name", "Local demo token");
    Ok(())
}

#[laravel::test]
async fn web_admin_creates_api_token_flashes_raw_once_and_persists_hash(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let now_seconds = laravel::now().timestamp().as_second();

    let created = app
        .post("/settings/api-tokens")
        .acting_as(&admin)
        .json(json!({ "name": "  Web Created Token  ", "expires_in_days": 7 }))
        .await;
    created.assert_redirect_to("/settings/api-tokens");

    let page = app
        .get("/settings/api-tokens")
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "api-tokens")
        .has_count("api_tokens", 2)
        .equals("api_tokens.0.name", "Web Created Token")
        .equals("api_tokens.0.user_id", DEMO_ADMIN_ID)
        .equals("api_tokens.0.is_revoked", false)
        .equals("api_tokens.0.is_expired", false)
        .flash("toast", "API token created.")
        .has_flash("api_token_raw")
        .missing("api_tokens.0.token_hash")
        .missing("api_tokens.0.raw_token");
    let raw = raw_token_from_page(&page);
    assert_raw_token_shape(&raw);
    let page_json = inertia_page_json(&page);
    let token_id = demo_id(page_json["props"]["api_tokens"][0]["id"].as_str().expect("token id"));
    assert_eq!(
        page_json["props"]["api_tokens"][0]["token_prefix"].as_str(),
        Some(&raw[..12])
    );
    assert!(!page.text().contains("token_hash"));
    assert!(!page.text().contains(&api_token_service::hash_api_token(&raw)));

    let stored = stored_token(token_id).await?;
    assert_eq!(stored.user_id, demo_id(DEMO_ADMIN_ID));
    assert_eq!(stored.workspace_id, workspace_id);
    assert_eq!(stored.name, "Web Created Token");
    let expected_hash = api_token_service::hash_api_token(&raw);
    assert_eq!(stored.token_hash, expected_hash);
    assert_ne!(stored.token_hash, raw);
    assert_eq!(stored.token_prefix.as_str(), &raw[..12]);
    assert_eq!(stored.revoked_at, None);
    assert_eq!(stored.last_used_at, None);
    let expires_at = stored.expires_at.expect("expiry set");
    assert!((expires_at.as_second() - now_seconds - 7 * 86_400).abs() <= 15);
    assert!((stored.created_at.as_second() - now_seconds).abs() <= 15);
    let row_text: Option<String> =
        db::query!("SELECT row_to_json(t)::text AS row FROM api_tokens t WHERE t.id = {token_id}")
            .select_one_as()
            .await?;
    assert!(!row_text.expect("token row").contains(&raw));
    app.assert_database_count("audit_events", 1).await;

    app.get("/api/v1/projects")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("projects", 3);
    app.get("/api/v1/workspace/api-tokens")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("tokens", 2);
    assert!(stored_token(token_id).await?.last_used_at.is_some());

    let fresh = app.get("/settings/api-tokens").acting_as(&admin).await;
    fresh
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .missing_flash("api_token_raw")
        .has_count("api_tokens", 2);
    assert!(!fresh.text().contains(&raw));

    let created_no_expiry = app
        .post("/settings/api-tokens")
        .acting_as(&admin)
        .json(json!({ "name": "No Expiry Web" }))
        .await;
    created_no_expiry.assert_redirect_to("/settings/api-tokens");
    let page_no_expiry = app
        .get("/settings/api-tokens")
        .acting_as(&admin)
        .with_cookies_from(&created_no_expiry)
        .await;
    page_no_expiry
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .has_count("api_tokens", 3)
        .equals("api_tokens.0.name", "No Expiry Web")
        .has_flash("api_token_raw");
    let raw_no_expiry = raw_token_from_page(&page_no_expiry);
    assert_ne!(raw_no_expiry, raw);
    let no_expiry_json = inertia_page_json(&page_no_expiry);
    assert!(
        no_expiry_json["props"]["api_tokens"][0]
            .get("expires_at")
            .is_none_or(Value::is_null)
    );
    let no_expiry_id = demo_id(
        no_expiry_json["props"]["api_tokens"][0]["id"]
            .as_str()
            .expect("token id"),
    );
    assert_eq!(stored_token(no_expiry_id).await?.expires_at, None);
    Ok(())
}

#[laravel::test]
async fn web_create_api_token_validation_errors_map_to_general_and_create_nothing(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let long_name = "a".repeat(101);

    app.post("/settings/api-tokens")
        .acting_as(&admin)
        .json(json!({ "name": "   " }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "name is required");

    app.post("/settings/api-tokens")
        .acting_as(&admin)
        .json(json!({ "name": long_name }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "name may not be greater than 100 characters");

    for days in [0_i64, -1_i64, 366_i64] {
        app.post("/settings/api-tokens")
            .acting_as(&admin)
            .json(json!({ "name": "Valid", "expires_in_days": days }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path("field_errors.general", "expires_in_days must be between 1 and 365");
    }

    app.post("/settings/api-tokens")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "invalid API token request payload");

    app.post("/settings/api-tokens")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "invalid API token request payload");

    app.post("/settings/api-tokens")
        .acting_as(&admin)
        .from("/settings/api-tokens")
        .form([("name", "Form Token")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.assert_database_count("api_tokens", 1).await;
    app.assert_database_count("audit_events", 0).await;
    Ok(())
}

#[laravel::test]
async fn web_editor_and_users_only_cannot_create_or_revoke_api_tokens(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let demo_token_id: Uuid = db::query!("SELECT id FROM api_tokens WHERE name = 'Local demo token'")
        .select_one_as()
        .await?
        .expect("demo token id");

    create_role(workspace_id, "tokens_web_mut_users", "Tokens Web Mut Users", &["users"]).await?;
    let users_only = create_member(
        workspace_id,
        "tokens.mut.users@nuralink.test",
        "Tokens Mut Users",
        "tokens_web_mut_users",
        &[],
    )
    .await?;

    for actor in [&editor, &users_only] {
        app.post("/settings/api-tokens")
            .acting_as(actor)
            .json(json!({ "name": "Blocked Token" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
        app.delete(format!("/settings/api-tokens/{demo_token_id}"))
            .acting_as(actor)
            .json(json!({}))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    app.assert_database_count("api_tokens", 1).await;
    assert_eq!(stored_token(demo_token_id).await?.revoked_at, None);
    Ok(())
}

#[laravel::test]
async fn web_admin_revokes_token_with_redirect_toast_and_handles_invalid_missing_foreign_ids(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (token_id, created) = create_token_via_api(&app, DEMO_API_TOKEN, json!({ "name": "Revoke Web Token" })).await;
    let token_id_text = token_id.to_string();
    let raw = created["raw_token"].as_str().expect("raw token").to_owned();

    let revoked = app
        .delete(format!("/settings/api-tokens/{token_id}"))
        .acting_as(&admin)
        .await;
    revoked.assert_redirect_to("/settings/api-tokens");

    let page = app
        .get("/settings/api-tokens")
        .acting_as(&admin)
        .with_cookies_from(&revoked)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "api-tokens")
        .has_count("api_tokens", 2)
        .equals("api_tokens.0.id", token_id_text.as_str())
        .equals("api_tokens.0.is_revoked", true)
        .has("api_tokens.0.revoked_at")
        .flash("toast", "API token revoked.")
        .missing_flash("api_token_raw");
    let first_revoked_at = stored_token(token_id).await?.revoked_at.expect("revoked_at set");
    app.get("/api/v1/projects").token(&raw).await.assert_unauthorized();

    let revoked_again = app
        .delete(format!("/settings/api-tokens/{token_id}"))
        .acting_as(&admin)
        .await;
    revoked_again.assert_redirect_to("/settings/api-tokens");
    assert_eq!(stored_token(token_id).await?.revoked_at, Some(first_revoked_at));

    app.delete("/settings/api-tokens/not-a-uuid")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Invalid identifier.");
    app.delete("/settings/api-tokens/not-a-uuid")
        .acting_as(&admin)
        .from("/settings/api-tokens")
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let missing = laravel::str::uuid7();
    app.delete(format!("/settings/api-tokens/{missing}"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "API token not found");

    let other_workspace = create_workspace("Other Web Revoke", "other-web-revoke").await?;
    let other_admin = create_member(
        other_workspace,
        "other.web.revoke@nuralink.test",
        "Other Web Revoke",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-web-revoke-bearer").await?;
    let (foreign_id, foreign) =
        create_token_via_api(&app, "other-web-revoke-bearer", json!({ "name": "Foreign Web Token" })).await;
    let foreign_raw = foreign["raw_token"].as_str().expect("foreign raw").to_owned();
    app.delete(format!("/settings/api-tokens/{foreign_id}"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "API token not found");
    assert_eq!(stored_token(foreign_id).await?.revoked_at, None);
    app.get("/api/v1/projects").token(&foreign_raw).await.assert_ok();

    let admin_tab = app.get("/settings/api-tokens").acting_as(&admin).await;
    admin_tab
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .has_count("api_tokens", 2);
    assert!(!admin_tab.text().contains("Foreign Web Token"));
    Ok(())
}

#[laravel::test]
fn web_api_tokens_frontend_assets_exist_and_reference_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in [
        "resources/js/pages/Settings/Index.tsx",
        "resources/js/components/settings/ApiTokensPanel.tsx",
        "resources/js/types/apiTokens.ts",
    ] {
        assert!(root.join(path).exists(), "missing frontend asset: {path}");
    }

    let settings_page = std::fs::read_to_string(root.join("resources/js/pages/Settings/Index.tsx"))
        .expect("settings page source readable");
    assert!(settings_page.contains("ApiTokensPanel"));
    assert!(settings_page.contains("api_tokens"));

    let types_index = std::fs::read_to_string(root.join("resources/js/types/index.ts")).expect("types index readable");
    assert!(types_index.contains("ApiToken"));

    let panel = std::fs::read_to_string(root.join("resources/js/components/settings/ApiTokensPanel.tsx"))
        .expect("api tokens panel source readable");
    for needle in [
        "/settings/api-tokens",
        "token_prefix",
        "api_token_raw",
        "is_revoked",
        "is_expired",
    ] {
        assert!(panel.contains(needle), "ApiTokensPanel should reference {needle}");
    }

    let types =
        std::fs::read_to_string(root.join("resources/js/types/apiTokens.ts")).expect("api tokens types readable");
    for needle in ["token_prefix", "user_name", "user_email", "is_revoked", "is_expired"] {
        assert!(types.contains(needle), "apiTokens type should include {needle}");
    }
}

mod support;

use app::http::handlers::settings;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::testing::prelude::*;
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

const FEATURE_CATALOG: &[(&str, bool, bool, bool)] = &[
    ("pages", true, false, false),
    ("microsites", true, false, false),
    ("links", true, false, false),
    ("master", true, false, false),
    ("reports", true, false, false),
    ("approval", true, false, false),
    ("checkin", true, false, false),
    ("html", true, true, false),
    ("assets", true, false, false),
    ("randomSvg", true, false, true),
    ("documentStudio", true, false, false),
    ("planner", false, false, true),
    ("googleSignIn", false, false, true),
];

#[laravel::test]
async fn api_workspace_settings_and_features_require_a_bearer_token(app: Application) {
    app.get("/api/v1/workspace/settings")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    app.patch("/api/v1/workspace/settings")
        .json(json!({ "name": "Nope" }))
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    app.get("/api/v1/workspace/features")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    app.patch("/api/v1/workspace/features/pages")
        .json(json!({ "enabled": false }))
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));
}

#[laravel::test]
async fn admin_reads_workspace_settings_without_exposing_oauth_secret(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let response = app.get("/api/v1/workspace/settings").token(DEMO_API_TOKEN).await;
    response
        .assert_ok()
        .assert_json(json!({
            "id": DEMO_WORKSPACE_ID,
            "name": "PSB FEB UI",
            "slug": "psb-feb-ui",
            "timezone": "Asia/Jakarta",
            "default_role_id": "content_editor",
            "google_auth_allowed_domain": "",
            "google_oauth_client_id": "",
            "google_oauth_client_secret_set": false,
            "google_oauth_redirect_uri": "",
        }))
        .assert_json_missing_path("google_oauth_client_secret_enc")
        .assert_json_missing_path("google_oauth_client_secret");
    assert!(response.json()["updated_at"].is_string());

    let client_id = "client-id";
    let secret = "super-secret-oauth-value";
    let redirect_uri = "https://x/cb";
    db::query!(
        "UPDATE workspaces
         SET google_oauth_client_id = {client_id},
             google_oauth_client_secret_enc = {secret},
             google_oauth_redirect_uri = {redirect_uri}
         WHERE id = {workspace_id}"
    )
    .update()
    .await?;

    let response = app.get("/api/v1/workspace/settings").token(DEMO_API_TOKEN).await;
    response
        .assert_ok()
        .assert_json_path("google_oauth_client_id", client_id)
        .assert_json_path("google_oauth_client_secret_set", true)
        .assert_json_path("google_oauth_redirect_uri", redirect_uri)
        .assert_json_missing_path("google_oauth_client_secret_enc");
    assert!(!response.text().contains(secret));
    assert!(!response.text().contains("google_oauth_client_secret_enc"));

    Ok(())
}

#[laravel::test]
async fn workspace_settings_endpoints_enforce_role_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "settings_only", "Settings Only", &["settings"]).await?;
    create_role(workspace_id, "users_only", "Users Only", &["users"]).await?;
    create_role(workspace_id, "features_only", "Features Only", &["features"]).await?;

    let settings_member =
        create_member(workspace_id, "settings@nuralink.test", "Settings", "settings_only", &[]).await?;
    let users_member = create_member(workspace_id, "users@nuralink.test", "Users", "users_only", &[]).await?;
    let features_member =
        create_member(workspace_id, "features@nuralink.test", "Features", "features_only", &[]).await?;
    create_api_token(settings_member.user.id, workspace_id, "settings-token").await?;
    create_api_token(users_member.user.id, workspace_id, "users-token").await?;
    create_api_token(features_member.user.id, workspace_id, "features-token").await?;
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-settings-token").await?;

    app.get("/api/v1/workspace/settings")
        .token("settings-token")
        .await
        .assert_ok();
    app.get("/api/v1/workspace/features")
        .token("settings-token")
        .await
        .assert_ok();
    app.patch("/api/v1/workspace/settings")
        .token("settings-token")
        .json(json!({ "name": "Updated By Settings" }))
        .await
        .assert_ok()
        .assert_json_path("name", "Updated By Settings");
    app.patch("/api/v1/workspace/features/pages")
        .token("settings-token")
        .json(json!({ "enabled": false }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/workspace/settings")
        .token("users-token")
        .await
        .assert_ok();
    app.get("/api/v1/workspace/features")
        .token("users-token")
        .await
        .assert_ok();
    app.patch("/api/v1/workspace/settings")
        .token("users-token")
        .json(json!({ "name": "Nope" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.patch("/api/v1/workspace/features/pages")
        .token("users-token")
        .json(json!({ "enabled": false }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/workspace/settings")
        .token("features-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/workspace/features")
        .token("features-token")
        .await
        .assert_ok();
    app.patch("/api/v1/workspace/features/pages")
        .token("features-token")
        .json(json!({ "enabled": false }))
        .await
        .assert_ok()
        .assert_json_path("enabled", false);
    app.patch("/api/v1/workspace/settings")
        .token("features-token")
        .json(json!({ "name": "Nope" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    for (method, path, body) in [
        ("GET", "/api/v1/workspace/settings", None),
        ("PATCH", "/api/v1/workspace/settings", Some(json!({ "name": "Nope" }))),
        ("GET", "/api/v1/workspace/features", None),
        (
            "PATCH",
            "/api/v1/workspace/features/pages",
            Some(json!({ "enabled": true })),
        ),
        (
            "PATCH",
            "/api/v1/workspace/features/unknownFeature",
            Some(json!({ "enabled": true })),
        ),
    ] {
        match method {
            "GET" => {
                app.get(path)
                    .token("editor-settings-token")
                    .await
                    .assert_forbidden()
                    .assert_json_path("code", "FORBIDDEN");
            }
            _ => {
                app.patch(path)
                    .token("editor-settings-token")
                    .json(body.expect("body"))
                    .await
                    .assert_forbidden()
                    .assert_json_path("code", "FORBIDDEN");
            }
        }
    }

    let name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("Updated By Settings"));

    Ok(())
}

#[laravel::test]
async fn admin_updates_workspace_settings_and_trims_name(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "name": "  PSB FEB UI Baru  ",
            "timezone": "Asia/Makassar",
            "default_role_id": "data_analyst"
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "id": DEMO_WORKSPACE_ID,
            "name": "PSB FEB UI Baru",
            "slug": "psb-feb-ui",
            "timezone": "Asia/Makassar",
            "default_role_id": "data_analyst",
            "google_oauth_client_secret_set": false,
        }));

    let name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    let timezone: Option<String> = db::query!("SELECT timezone FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    let default_role: Option<Option<String>> =
        db::query!("SELECT default_role_id FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(name.as_deref(), Some("PSB FEB UI Baru"));
    assert_eq!(timezone.as_deref(), Some("Asia/Makassar"));
    assert_eq!(default_role, Some(Some("data_analyst".to_owned())));

    Ok(())
}

#[laravel::test]
async fn workspace_settings_update_accepts_supported_timezones(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    for timezone in [
        "Asia/Jakarta",
        "Asia/Makassar",
        "Asia/Jayapura",
        "Asia/Singapore",
        "UTC",
    ] {
        app.patch("/api/v1/workspace/settings")
            .token(DEMO_API_TOKEN)
            .json(json!({ "timezone": timezone }))
            .await
            .assert_ok()
            .assert_json_path("timezone", timezone)
            .assert_json_path("name", "PSB FEB UI");

        let stored: Option<String> = db::query!("SELECT timezone FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
        assert_eq!(stored.as_deref(), Some(timezone));
    }

    Ok(())
}

#[laravel::test]
async fn workspace_settings_partial_update_keeps_omitted_fields_and_validates_roles(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "ops_role", "Ops Role", &["edit"]).await?;
    let other_workspace = create_workspace("Other", "other-settings-role").await?;
    create_role(other_workspace, "foreign_role", "Foreign Role", &["edit"]).await?;

    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "timezone": "Asia/Jayapura" }))
        .await
        .assert_ok()
        .assert_json_path("name", "PSB FEB UI")
        .assert_json_path("timezone", "Asia/Jayapura")
        .assert_json_path("default_role_id", "content_editor");

    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("name", "PSB FEB UI")
        .assert_json_path("timezone", "Asia/Jayapura")
        .assert_json_path("default_role_id", "content_editor");

    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "default_role_id": "admin" }))
        .await
        .assert_ok()
        .assert_json_path("default_role_id", "admin");

    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "default_role_id": "ops_role" }))
        .await
        .assert_ok()
        .assert_json_path("default_role_id", "ops_role")
        .assert_json_path("name", "PSB FEB UI")
        .assert_json_path("timezone", "Asia/Jayapura");

    for invalid_role in ["missing_role", "foreign_role", "   "] {
        app.patch("/api/v1/workspace/settings")
            .token(DEMO_API_TOKEN)
            .json(json!({ "default_role_id": invalid_role }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path("field_errors.default_role_id", "role not found");
    }

    let stored: Option<Option<String>> = db::query!("SELECT default_role_id FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    assert_eq!(stored, Some(Some("ops_role".to_owned())));

    Ok(())
}

#[laravel::test]
async fn workspace_settings_rejects_blank_and_oversized_names_without_changes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "   " }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.name", "workspace name is required");

    let stored_name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    assert_eq!(stored_name.as_deref(), Some("PSB FEB UI"));

    let oversized = "a".repeat(256);
    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": oversized }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.name", |message: String| !message.is_empty());

    let stored_name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    assert_eq!(stored_name.as_deref(), Some("PSB FEB UI"));

    let max_length = "a".repeat(255);
    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": max_length }))
        .await
        .assert_ok()
        .assert_json_path("name", max_length);

    Ok(())
}

#[laravel::test]
async fn workspace_settings_rejects_unknown_timezone_without_changes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    for invalid_timezone in ["Region/NoSuchZone", "   "] {
        app.patch("/api/v1/workspace/settings")
            .token(DEMO_API_TOKEN)
            .json(json!({ "timezone": invalid_timezone }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path("field_errors.timezone", "unknown timezone");
    }

    let stored: Option<String> = db::query!("SELECT timezone FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    assert_eq!(stored.as_deref(), Some("Asia/Jakarta"));

    Ok(())
}

#[laravel::test]
async fn api_lists_feature_catalog_in_order_with_defaults_and_flags(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let response = app.get("/api/v1/workspace/features").token(DEMO_API_TOKEN).await;
    response
        .assert_ok()
        .assert_json_count_at("features", FEATURE_CATALOG.len());

    let body = response.json();
    let features = body["features"].as_array().expect("features array");
    assert_eq!(features.len(), FEATURE_CATALOG.len());
    for (feature, (key, enabled, experimental, super_admin_only)) in features.iter().zip(FEATURE_CATALOG) {
        assert_eq!(feature["key"], *key);
        assert_eq!(feature["enabled"], *enabled, "default enabled for {key}");
        assert_eq!(feature["experimental"], *experimental, "experimental for {key}");
        assert_eq!(
            feature["super_admin_only"], *super_admin_only,
            "super_admin_only for {key}"
        );
        assert!(
            feature["label"].as_str().is_some_and(|label| !label.is_empty()),
            "label for {key}"
        );
        assert!(
            feature["description"]
                .as_str()
                .is_some_and(|description| !description.is_empty()),
            "description for {key}"
        );
    }

    let mut keys: Vec<&str> = features[0]
        .as_object()
        .expect("feature object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "description",
            "enabled",
            "experimental",
            "key",
            "label",
            "super_admin_only"
        ]
    );

    Ok(())
}

#[laravel::test]
async fn admin_toggles_regular_feature_and_persists_workspace_override(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.patch("/api/v1/workspace/features/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({ "enabled": false }))
        .await
        .assert_ok()
        .assert_json(json!({
            "key": "pages",
            "label": "Pages",
            "description": "Formulir dan halaman publik",
            "enabled": false,
            "experimental": false,
            "super_admin_only": false,
        }));

    let stored: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'pages'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(false));

    app.get("/api/v1/workspace/features")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("features.0.key", "pages")
        .assert_json_path("features.0.enabled", false)
        .assert_json_path("features.1.enabled", true)
        .assert_json_path("features.7.key", "html")
        .assert_json_path("features.7.enabled", true);

    let other_workspace = create_workspace("Other", "other-feature-overrides").await?;
    let other_super = create_member(
        other_workspace,
        "other.super@nuralink.test",
        "Other Super",
        "super_admin",
        &[],
    )
    .await?;
    create_api_token(other_super.user.id, other_workspace, "other-super-token").await?;
    app.get("/api/v1/workspace/features")
        .token("other-super-token")
        .await
        .assert_ok()
        .assert_json_path("features.0.key", "pages")
        .assert_json_path("features.0.enabled", true);

    app.patch("/api/v1/workspace/features/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({ "enabled": true }))
        .await
        .assert_ok()
        .assert_json_path("enabled", true);

    let stored: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'pages'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(true));

    Ok(())
}

#[laravel::test]
async fn super_admin_only_features_are_forbidden_for_admin_and_custom_roles(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "feature_manager", "Feature Manager", &["features"]).await?;
    let manager = create_member(
        workspace_id,
        "manager.features@nuralink.test",
        "Manager",
        "feature_manager",
        &[],
    )
    .await?;
    create_api_token(manager.user.id, workspace_id, "feature-manager-token").await?;

    for (key, enabled) in [("planner", true), ("randomSvg", false), ("googleSignIn", true)] {
        app.patch(format!("/api/v1/workspace/features/{key}"))
            .token(DEMO_API_TOKEN)
            .json(json!({ "enabled": enabled }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");

        let stored: Option<i64> = db::query!(
            "SELECT count(*) AS count FROM workspace_features
             WHERE workspace_id = {workspace_id} AND feature_key = {key}"
        )
        .select_one_as()
        .await?;
        assert_eq!(stored, Some(0), "admin must not persist {key}");
    }

    app.patch("/api/v1/workspace/features/planner")
        .token("feature-manager-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.patch("/api/v1/workspace/features/pages")
        .token("feature-manager-token")
        .json(json!({ "enabled": false }))
        .await
        .assert_ok()
        .assert_json_path("enabled", false);

    let stored: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'planner'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(0));

    Ok(())
}

#[laravel::test]
async fn super_admin_toggles_super_admin_only_features(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_member(workspace_id, "super@nuralink.test", "Super Admin", "super_admin", &[]).await?;
    create_api_token(super_admin.user.id, workspace_id, "super-settings-token").await?;

    app.patch("/api/v1/workspace/features/randomSvg")
        .token("super-settings-token")
        .json(json!({ "enabled": false }))
        .await
        .assert_ok()
        .assert_json(json!({
            "key": "randomSvg",
            "label": "Random SVG",
            "description": "Pola SVG acak",
            "enabled": false,
            "experimental": false,
            "super_admin_only": true,
        }));

    app.patch("/api/v1/workspace/features/planner")
        .token("super-settings-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_ok()
        .assert_json_path("enabled", true)
        .assert_json_path("super_admin_only", true);

    app.get("/api/v1/workspace/features")
        .token("super-settings-token")
        .await
        .assert_ok()
        .assert_json_path("features.9.key", "randomSvg")
        .assert_json_path("features.9.enabled", false)
        .assert_json_path("features.11.key", "planner")
        .assert_json_path("features.11.enabled", true)
        .assert_json_path("features.12.key", "googleSignIn")
        .assert_json_path("features.12.enabled", false);

    let random_svg: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'randomSvg'"
    )
    .select_one_as()
    .await?;
    let planner: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'planner'"
    )
    .select_one_as()
    .await?;
    assert_eq!(random_svg, Some(false));
    assert_eq!(planner, Some(true));

    Ok(())
}

#[laravel::test]
async fn google_sign_in_requires_oauth_configuration_and_then_persists(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_member(
        workspace_id,
        "super.google@nuralink.test",
        "Super Google",
        "super_admin",
        &[],
    )
    .await?;
    create_api_token(super_admin.user.id, workspace_id, "super-google-token").await?;

    app.patch("/api/v1/workspace/features/googleSignIn")
        .token("super-google-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.enabled", "google sign-in is not configured");

    let stored: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'googleSignIn'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(0));

    let partial_client_id = "cid";
    db::query!("UPDATE workspaces SET google_oauth_client_id = {partial_client_id} WHERE id = {workspace_id}")
        .update()
        .await?;
    app.patch("/api/v1/workspace/features/googleSignIn")
        .token("super-google-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.enabled", "google sign-in is not configured");

    let client_id = "cid";
    let secret = "enc";
    let redirect_uri = "https://x/cb";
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
        .token("super-google-token")
        .json(json!({ "enabled": true }))
        .await
        .assert_ok()
        .assert_json(json!({
            "key": "googleSignIn",
            "enabled": true,
            "super_admin_only": true,
        }));

    let stored: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'googleSignIn'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(true));

    let response = app.get("/api/v1/workspace/settings").token("super-google-token").await;
    response
        .assert_ok()
        .assert_json_path("google_oauth_client_id", client_id)
        .assert_json_path("google_oauth_client_secret_set", true)
        .assert_json_path("google_oauth_redirect_uri", redirect_uri)
        .assert_json_missing_path("google_oauth_client_secret_enc");
    assert!(!response.text().contains("google_oauth_client_secret_enc"));

    app.get("/api/v1/workspace/features")
        .token("super-google-token")
        .await
        .assert_ok()
        .assert_json_path("features.12.key", "googleSignIn")
        .assert_json_path("features.12.enabled", true);

    Ok(())
}

#[laravel::test]
async fn feature_update_validates_key_body_and_malformed_json(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.patch("/api/v1/workspace/features/unknownFeature")
        .token(DEMO_API_TOKEN)
        .json(json!({ "enabled": true }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.feature", "unknown feature");

    app.patch("/api/v1/workspace/features/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.enabled", |message: String| !message.is_empty());

    let response = app
        .patch("/api/v1/workspace/features/pages")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await;
    response
        .assert_bad_request()
        .assert_json_path_where("message", |message: String| message.contains("Invalid JSON body"));

    let stored: Option<i64> =
        db::query!("SELECT count(*) AS count FROM workspace_features WHERE workspace_id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored, Some(0));

    Ok(())
}

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_settings(app: Application) {
    app.get("/settings").await.assert_redirect_to("/login");
    app.get("/settings/features").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_settings_page_renders_inertia_props_and_tabs(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("settings.id", DEMO_WORKSPACE_ID)
        .equals("settings.name", "PSB FEB UI")
        .equals("settings.slug", "psb-feb-ui")
        .equals("settings.timezone", "Asia/Jakarta")
        .equals("settings.default_role_id", "content_editor")
        .equals("settings.google_oauth_client_secret_set", false)
        .missing("settings.google_oauth_client_secret_enc")
        .has_count("features", FEATURE_CATALOG.len())
        .equals("features.0.key", "pages")
        .equals("features.12.key", "googleSignIn")
        .has_count("roles", 5)
        .equals("roles.0.id", "super_admin")
        .equals("abilities.update_settings", true)
        .equals("abilities.update_features", false)
        .equals("tab", "general");

    app.get("/settings/features")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "features");

    app.get("/settings/unknown").acting_as(&admin).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn web_settings_access_and_abilities_follow_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings").acting_as(&editor).await.assert_forbidden();
    app.get("/settings/features")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.patch("/settings")
        .acting_as(&editor)
        .json(json!({ "name": "Nope" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.patch("/settings/features/pages")
        .acting_as(&editor)
        .json(json!({ "enabled": false }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let super_admin = create_member(workspace_id, "super.web@nuralink.test", "Super Web", "super_admin", &[]).await?;
    app.get("/settings")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("abilities.update_settings", true)
        .equals("abilities.update_features", true)
        .has_count("roles", 5);

    create_role(workspace_id, "web_settings_only", "Web Settings Only", &["settings"]).await?;
    let settings_only = create_member(
        workspace_id,
        "web.settings@nuralink.test",
        "Web Settings",
        "web_settings_only",
        &[],
    )
    .await?;
    app.get("/settings")
        .acting_as(&settings_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("settings.name", "PSB FEB UI")
        .has_count("features", FEATURE_CATALOG.len())
        .has_count("roles", 0)
        .equals("abilities.update_settings", true)
        .equals("abilities.update_features", false)
        .equals("tab", "general");

    create_role(workspace_id, "web_users_only", "Web Users Only", &["users"]).await?;
    let users_only = create_member(
        workspace_id,
        "web.users@nuralink.test",
        "Web Users",
        "web_users_only",
        &[],
    )
    .await?;
    app.get("/settings")
        .acting_as(&users_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .has_count("roles", 7)
        .equals("abilities.update_settings", false)
        .equals("abilities.update_features", false);

    Ok(())
}

#[laravel::test]
async fn web_admin_updates_settings_with_redirect_and_toast_flash(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.patch("/settings")
        .acting_as(&admin)
        .json(json!({
            "name": "  Web Workspace  ",
            "timezone": "Asia/Makassar",
            "default_role_id": "data_analyst"
        }))
        .await
        .assert_redirect_to(route!(settings::index)?);

    let name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    let timezone: Option<String> = db::query!("SELECT timezone FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    let default_role: Option<Option<String>> =
        db::query!("SELECT default_role_id FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(name.as_deref(), Some("Web Workspace"));
    assert_eq!(timezone.as_deref(), Some("Asia/Makassar"));
    assert_eq!(default_role, Some(Some("data_analyst".to_owned())));

    app.patch("/settings")
        .acting_as(&admin)
        .json(json!({ "timezone": "UTC" }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("settings.timezone", "UTC")
        .flash("toast", "Settings saved.");

    Ok(())
}

#[laravel::test]
async fn web_settings_validation_handles_json_and_form_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.patch("/settings")
        .acting_as(&admin)
        .json(json!({ "timezone": "Region/NoSuchZone" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.timezone", "unknown timezone");

    app.patch("/settings")
        .acting_as(&admin)
        .json(json!({ "name": "   " }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.name", "workspace name is required");

    app.patch("/settings")
        .acting_as(&admin)
        .from("/settings")
        .form([("timezone", "Region/NoSuchZone")])
        .await
        .assert_redirect_back_with_errors(&["timezone"]);

    app.patch("/settings")
        .acting_as(&admin)
        .from("/settings")
        .form([("name", "   ")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    let name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    let timezone: Option<String> = db::query!("SELECT timezone FROM workspaces WHERE id = {workspace_id}")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("PSB FEB UI"));
    assert_eq!(timezone.as_deref(), Some("Asia/Jakarta"));

    Ok(())
}

#[laravel::test]
async fn web_feature_toggles_redirect_persist_and_enforce_super_admin_only(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let super_admin = create_member(
        workspace_id,
        "super.toggle@nuralink.test",
        "Super Toggle",
        "super_admin",
        &[],
    )
    .await?;

    app.patch("/settings/features/pages")
        .acting_as(&admin)
        .json(json!({ "enabled": false }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("features.0.key", "pages")
        .equals("features.0.enabled", false)
        .flash("toast", "Feature updated.");

    let stored: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'pages'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(false));

    app.patch("/settings/features/pages")
        .acting_as(&admin)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect_to(route!(settings::index)?);

    app.patch("/settings/features/randomSvg")
        .acting_as(&super_admin)
        .json(json!({ "enabled": false }))
        .await
        .assert_redirect_to(route!(settings::index)?);

    let stored: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'randomSvg'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(false));

    app.patch("/settings/features/planner")
        .acting_as(&admin)
        .json(json!({ "enabled": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let stored: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'planner'"
    )
    .select_one_as()
    .await?;
    assert_eq!(stored, Some(0));

    Ok(())
}

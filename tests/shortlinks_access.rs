mod support;

use std::collections::BTreeMap;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use app::services::shortlinks::{
    check_link_lifecycle, merge_utm, normalize_destination, normalize_slug, slug_is_valid, validate_destination,
};
use app::support::AppError;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

fn future_expiry(hours: i64) -> String {
    laravel::now().plus(hours.hours()).format("%Y-%m-%dT%H:%M:%SZ")
}

async fn create_asset(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/assets").token(token).json(body).await;
    response.assert_created();
    response.json()
}

#[laravel::test]
fn shortlinks_merge_utm_keeps_existing_attribution_and_skips_blank_values() {
    let mut utm = BTreeMap::new();
    utm.insert("source".to_owned(), "other".to_owned());
    utm.insert("utm_term".to_owned(), " two words ".to_owned());
    utm.insert("content".to_owned(), " ".to_owned());

    assert_eq!(
        merge_utm("https://example.test/?utm_source=wire", &utm),
        "https://example.test/?utm_source=wire&utm_term=two+words"
    );

    let mut utm = BTreeMap::new();
    utm.insert("medium".to_owned(), " email ".to_owned());
    utm.insert("campaign".to_owned(), "".to_owned());
    assert_eq!(
        merge_utm("https://example.test/path", &utm),
        "https://example.test/path?utm_medium=email"
    );

    let empty = BTreeMap::new();
    assert_eq!(
        merge_utm("https://example.test/path", &empty),
        "https://example.test/path"
    );
}

#[laravel::test]
fn shortlinks_destination_normalization_and_safety_checks() {
    assert_eq!(
        normalize_destination("docs.example.test/alpha").expect("valid destination"),
        "https://docs.example.test/alpha"
    );
    assert_eq!(
        normalize_destination("  https://example.test/a?b=1  ").expect("valid destination"),
        "https://example.test/a?b=1"
    );
    assert_eq!(
        validate_destination("https://example.test/path").expect("valid destination"),
        "https://example.test/path"
    );
    assert!(matches!(
        validate_destination("example.test/path"),
        Err(AppError::UnsafeUrl(_))
    ));

    for raw in [
        "https://user@example.test/path",
        "https://user:pass@example.test/path",
        "https:///path",
        "https://",
        "",
    ] {
        let normalized = normalize_destination(raw).expect_err("unsafe destination");
        assert!(
            matches!(&normalized, AppError::UnsafeUrl(message) if message == "invalid destination URL: missing host"),
            "unexpected normalize error for {raw:?}: {normalized:?}"
        );

        let validated = validate_destination(raw).expect_err("unsafe destination");
        assert!(
            matches!(&validated, AppError::UnsafeUrl(message) if message == "invalid destination URL: missing host"),
            "unexpected validate error for {raw:?}: {validated:?}"
        );
    }

    assert!(matches!(
        normalize_destination("ftp://example.test/file"),
        Err(AppError::UnsafeUrl(message)) if message == "invalid destination URL: unsupported scheme"
    ));
    assert!(matches!(
        validate_destination("javascript:alert(1)"),
        Err(AppError::UnsafeUrl(message)) if message == "invalid destination URL: unsupported scheme"
    ));

    assert_eq!(normalize_slug("  Hello, World!!  "), "hello-world");
    assert_eq!(normalize_slug("---"), "");
    assert!(slug_is_valid("abc-123"));
    assert!(!slug_is_valid("ab"));
    assert!(!slug_is_valid("abc--def"));
    assert!(!slug_is_valid("-abc"));
    assert!(!slug_is_valid("abc-"));
    assert!(!slug_is_valid("Abc"));
}

#[laravel::test]
fn shortlinks_lifecycle_expiry_is_exclusive_and_checks_status_and_quota() {
    let before: Timestamp = "2029-12-31T23:59:59Z".parse().expect("timestamp");
    let equal: Timestamp = "2030-01-01T00:00:00Z".parse().expect("timestamp");

    assert!(check_link_lifecycle("published", Some("2030-01-01T00:00:00Z"), 0, 0, before).is_ok());
    assert!(matches!(
        check_link_lifecycle("published", Some("2030-01-01T00:00:00Z"), 0, 0, equal),
        Err(AppError::LinkExpired)
    ));
    assert!(matches!(
        check_link_lifecycle("published", Some("not-a-date"), 0, 0, before),
        Err(AppError::LinkExpired)
    ));
    assert!(matches!(
        check_link_lifecycle("Draft", None, 0, 0, before),
        Err(AppError::LinkUnavailable)
    ));
    assert!(matches!(
        check_link_lifecycle("Inactive", None, 0, 0, before),
        Err(AppError::LinkUnavailable)
    ));
    assert!(check_link_lifecycle("published", None, 2, 1, before).is_ok());
    assert!(matches!(
        check_link_lifecycle("published", None, 2, 2, before),
        Err(AppError::LinkLimitReached)
    ));
    assert!(check_link_lifecycle("published", None, 0, 999, before).is_ok());
}

#[laravel::test]
async fn shortlinks_api_requires_a_bearer_token(app: Application) {
    let asset_id = laravel::str::uuid7();
    let cases: Vec<(&str, String)> = vec![
        ("GET", "/api/v1/assets".to_owned()),
        ("POST", "/api/v1/assets".to_owned()),
        ("GET", format!("/api/v1/assets/{asset_id}")),
        ("PUT", format!("/api/v1/assets/{asset_id}/draft")),
        ("POST", format!("/api/v1/assets/{asset_id}/publish")),
        ("POST", format!("/api/v1/assets/{asset_id}/deactivate")),
        ("GET", format!("/api/v1/assets/{asset_id}/analytics")),
        ("GET", format!("/api/v1/assets/{asset_id}/qr")),
    ];

    for (method, path) in cases {
        let response = match method {
            "GET" => app.get(&path).await,
            "POST" => app.post(&path).json(json!({})).await,
            _ => app.put(&path).json(json!({})).await,
        };
        response
            .assert_unauthorized()
            .assert_json_path("code", "UNAUTHORIZED")
            .assert_json_path("message", "Unauthenticated.");
    }
}

#[laravel::test]
async fn api_creates_and_lists_link_assets_with_defaults_and_filters(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "initial_draft": {
                "link": {
                    "target": "docs.example.test/alpha"
                }
            }
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    assert_eq!(created["asset"]["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(created["asset"]["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(created["asset"]["owner_id"], DEMO_ADMIN_ID);
    assert_eq!(created["asset"]["type"], "link");
    assert_eq!(created["asset"]["title"], "docs.example.test");
    assert_eq!(created["asset"]["description"], "");
    assert_eq!(created["asset"]["slug"], "docs-example-test");
    assert_eq!(created["asset"]["status"], "Draft");
    assert_eq!(created["asset"]["color"], "#10b981");
    assert_eq!(created["asset"]["revision"], 1);
    assert_eq!(created["asset"]["clicks"], 0);
    assert_eq!(created["asset"]["views"], 0);
    assert!(created["asset"]["created_at"].is_string());
    assert!(created["asset"]["updated_at"].is_string());

    assert_eq!(created["draft"]["asset_id"], asset_id);
    assert_eq!(created["draft"]["revision"], 1);
    assert_eq!(created["draft"]["updated_by"], DEMO_ADMIN_ID);
    assert!(created["draft"]["updated_at"].is_string());
    let link = &created["draft"]["link"];
    assert_eq!(link["target"], "https://docs.example.test/alpha");
    assert_eq!(link["protected"], false);
    assert_eq!(link["password_set"], false);
    assert!(link.get("expires").is_none());
    assert_eq!(link["utm"], json!({}));
    assert_eq!(link["redirect_mode"], "timer");
    assert_eq!(link["delay_seconds"], 5);
    assert_eq!(link["status_code"], 302);
    assert_eq!(link["open_in_new_tab"], false);
    assert_eq!(link["custom_title"], "");
    assert_eq!(link["custom_message"], "");
    assert_eq!(link["button_label"], "");
    assert_eq!(link["notice_text"], "");
    assert_eq!(link["theme_color"], "feb-slate");
    assert_eq!(link["show_branding"], true);
    assert_eq!(link["fallback_url"], "");
    assert_eq!(link["max_clicks"], 0);
    assert_eq!(link["pass_query"], true);
    assert_eq!(link["og_title"], "");
    assert_eq!(link["og_desc"], "");

    let detail = app
        .get(format!("/api/v1/assets/{asset_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    detail
        .assert_ok()
        .assert_json_path("asset.id", asset_id.as_str())
        .assert_json_path("draft.link.target", "https://docs.example.test/alpha")
        .assert_json_missing_path("asset.password")
        .assert_json_missing_path("draft.link.password")
        .assert_json_missing_path("draft.link.password_hash");
    assert!(!detail.text().contains("password_hash"));

    let second = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "type": "link",
            "title": "  Beta  ",
            "slug": " Beta Link ",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/beta"
                }
            }
        }),
    )
    .await;
    let second_id = second["asset"]["id"].as_str().expect("asset id").to_owned();
    assert_eq!(second["asset"]["title"], "Beta");
    assert_eq!(second["asset"]["slug"], "beta-link");
    assert_eq!(second["asset"]["project_id"], DEMO_PROJECT_KEMAHASISWAAN_ID);

    let third = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "type": "link",
            "title": "Gamma",
            "slug": "gamma",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/gamma"
                }
            }
        }),
    )
    .await;
    let third_id = third["asset"]["id"].as_str().expect("asset id").to_owned();
    assert!(third["asset"]["project_id"].is_null());

    app.post(format!("/api/v1/assets/{second_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");

    app.get("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 3);

    app.get("/api/v1/assets?type=link")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 3);
    app.get("/api/v1/assets?type=page")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 0);

    app.get(format!("/api/v1/assets?project_id={DEMO_PROJECT_PRODI_ID}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 1)
        .assert_json_path("assets.0.id", asset_id.as_str());

    app.get("/api/v1/assets?status=Published")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 1)
        .assert_json_path("assets.0.id", second_id.as_str());
    app.get("/api/v1/assets?status=Draft")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 2);

    create_api_token(demo_id(DEMO_EDITOR_ID), demo_id(DEMO_WORKSPACE_ID), "editor-list-token").await?;
    app.get("/api/v1/assets")
        .token("editor-list-token")
        .await
        .assert_ok()
        .assert_json_count_at("assets", 1)
        .assert_json_path("assets.0.id", asset_id.as_str());

    app.get(format!("/api/v1/assets/{third_id}"))
        .token("editor-list-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/assets/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing_id = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{missing_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn api_create_validates_link_settings_and_project_access(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    create_api_token(
        demo_id(DEMO_EDITOR_ID),
        demo_id(DEMO_WORKSPACE_ID),
        "editor-create-token",
    )
    .await?;

    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({ "type": "page", "title": "Nope" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.type", "unsupported asset type");

    app.post("/api/v1/assets")
        .token("editor-create-token")
        .json(json!({ "type": "link", "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let missing_project = laravel::str::uuid7();
    app.post("/api/v1/assets")
        .token("editor-create-token")
        .json(json!({ "type": "link", "project_id": missing_project }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "type": "link",
            "initial_draft": { "link": { "target": "https://user@example.test/path" } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSAFE_URL")
        .assert_json_path("message", "invalid destination URL: missing host");

    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "type": "link",
            "initial_draft": { "link": { "target": "https:///path" } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSAFE_URL")
        .assert_json_path("message", "invalid destination URL: missing host");

    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test", "protected": true, "password": "xyz" } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.password", "Use a password with at least 4 characters.");

    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test", "protected": true } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.password", "Use a password with at least 4 characters.");

    let now_text = laravel::now().format("%Y-%m-%dT%H:%M:%SZ");
    for expires in ["2020-01-01T00:00:00Z", now_text.as_str(), "not-a-date"] {
        app.post("/api/v1/assets")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "type": "link",
                "initial_draft": { "link": { "target": "https://example.test", "expires": expires } }
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path(
                "field_errors.expires",
                "Choose an expiration date after the application time.",
            );
    }

    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test", "fallback_url": "ftp://example.test/fb" } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.fallback_url", "invalid fallback URL");

    let oversized_title = "a".repeat(256);
    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "type": "link",
            "title": oversized_title,
            "initial_draft": { "link": { "target": "https://example.test" } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.title", |message: String| !message.is_empty());

    app.assert_database_count("assets", 0).await;

    let expires = future_expiry(2);
    let created = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "type": "link",
            "title": "  Protected Link  ",
            "slug": " Protected Link! ",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "initial_draft": {
                "link": {
                    "target": "example.test/protected",
                    "protected": true,
                    "password": "secret-pass",
                    "expires": expires,
                    "fallback_url": "example.test/closed",
                    "utm": { "source": "news", "utm_term": " two words " },
                    "redirect_mode": "manual",
                    "open_in_new_tab": true,
                    "status_code": 307
                }
            }
        }),
    )
    .await;
    assert_eq!(created["asset"]["title"], "Protected Link");
    assert_eq!(created["asset"]["slug"], "protected-link");
    let link = &created["draft"]["link"];
    assert_eq!(link["target"], "https://example.test/protected");
    assert_eq!(link["fallback_url"], "https://example.test/closed");
    assert_eq!(link["protected"], true);
    assert_eq!(link["password_set"], true);
    assert_eq!(link["expires"], expires.as_str());
    assert_eq!(link["utm"], json!({ "source": "news", "utm_term": "two words" }));
    assert_eq!(link["redirect_mode"], "manual");
    assert_eq!(link["open_in_new_tab"], true);
    assert_eq!(link["status_code"], 307);
    assert!(link.get("password").is_none());
    assert!(link.get("password_hash").is_none());

    let asset_id = Uuid::parse_str(created["asset"]["id"].as_str().expect("asset id")).expect("uuid");
    let stored_hash: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    let stored_hash = stored_hash.flatten().expect("password hash stored");
    assert_ne!(stored_hash, "secret-pass");
    assert!(!stored_hash.is_empty());

    Ok(())
}

#[laravel::test]
async fn api_updates_draft_with_revision_conflict_explicit_clears_and_password_retention(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Start",
            "slug": "rev-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/start",
                    "protected": true,
                    "password": "secret",
                    "expires": future_expiry(2),
                    "fallback_url": "example.test/fallback"
                }
            }
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();

    let hash_before: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    let hash_before = hash_before.flatten().expect("hash stored");

    let updated = app
        .put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "  Updated  ",
            "description": "  Description  ",
            "slug": " Updated Slug! ",
            "link": {
                "target": "example.test/updated",
                "protected": true,
                "password": "",
                "expires": null,
                "fallback_url": "https://example.test/closed",
                "redirect_mode": "instant",
                "status_code": 307,
                "delay_seconds": 0,
                "open_in_new_tab": true,
                "custom_title": "  Hello  ",
                "custom_message": "  Message  ",
                "button_label": "  Go  ",
                "notice_text": "  Notice  ",
                "theme_color": "ocean-blue",
                "show_branding": false,
                "max_clicks": 5,
                "pass_query": false,
                "og_title": "  OG  ",
                "og_desc": "  Desc  ",
                "utm": { "source": "news", "utm_medium": "email" }
            }
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("asset.revision", 2)
        .assert_json_path("asset.title", "Updated")
        .assert_json_path("asset.description", "Description")
        .assert_json_path("asset.slug", "updated-slug")
        .assert_json_path("draft.revision", 2)
        .assert_json_path("draft.updated_by", DEMO_ADMIN_ID)
        .assert_json_path("draft.link.target", "https://example.test/updated")
        .assert_json_path("draft.link.protected", true)
        .assert_json_path("draft.link.password_set", true)
        .assert_json_missing_path("draft.link.expires")
        .assert_json_missing_path("draft.link.password")
        .assert_json_missing_path("draft.link.password_hash")
        .assert_json_path("draft.link.redirect_mode", "instant")
        .assert_json_path("draft.link.status_code", 307)
        .assert_json_path("draft.link.open_in_new_tab", true)
        .assert_json_path("draft.link.custom_title", "Hello")
        .assert_json_path("draft.link.custom_message", "Message")
        .assert_json_path("draft.link.button_label", "Go")
        .assert_json_path("draft.link.notice_text", "Notice")
        .assert_json_path("draft.link.theme_color", "ocean-blue")
        .assert_json_path("draft.link.show_branding", false)
        .assert_json_path("draft.link.fallback_url", "https://example.test/closed")
        .assert_json_path("draft.link.max_clicks", 5)
        .assert_json_path("draft.link.pass_query", false)
        .assert_json_path("draft.link.og_title", "OG")
        .assert_json_path("draft.link.og_desc", "Desc")
        .assert_json_path("draft.link.utm.source", "news")
        .assert_json_path("draft.link.utm.utm_medium", "email");

    let stored: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored.flatten().as_deref(), Some(hash_before.as_str()));
    let expires_stored: Option<Option<String>> =
        db::query!("SELECT link->>'expires' AS expires FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(expires_stored, Some(None));

    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Stale" }))
        .await
        .assert_status(409)
        .assert_json_path("code", "CONFLICT");

    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "title": "Missing Revision" }))
        .await
        .assert_status(409)
        .assert_json_path("code", "CONFLICT");

    let title: Option<String> = db::query!("SELECT title FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(title.as_deref(), Some("Updated"));

    app.put("/api/v1/assets/not-a-uuid/draft")
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Nope" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing_id = laravel::str::uuid7();
    app.put(format!("/api/v1/assets/{missing_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Nope" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "link": { "target": "https://user@example.test/path" }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSAFE_URL")
        .assert_json_path("message", "invalid destination URL: missing host");
    let title: Option<String> = db::query!("SELECT title FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(title.as_deref(), Some("Updated"));

    let expires = future_expiry(3);
    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "link": { "expires": expires }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.link.expires", expires.as_str());
    let expires_stored: Option<Option<String>> =
        db::query!("SELECT link->>'expires' AS expires FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(expires_stored, Some(Some(expires.clone())));

    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 3,
            "link": { "expires": "", "password": "", "protected": true }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 4)
        .assert_json_missing_path("draft.link.expires")
        .assert_json_path("draft.link.password_set", true);
    let expires_stored: Option<Option<String>> =
        db::query!("SELECT link->>'expires' AS expires FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(expires_stored, Some(None));
    let stored: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored.flatten().as_deref(), Some(hash_before.as_str()));

    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 4,
            "link": { "protected": false }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.link.protected", false)
        .assert_json_path("draft.link.password_set", false);
    let stored: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored, Some(None));

    Ok(())
}

#[laravel::test]
async fn shortlinks_cross_workspace_assets_are_not_found(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other Workspace", "other-shortlinks").await?;
    let other_admin = create_member(
        other_workspace,
        "other.shortlinks@nuralink.test",
        "Other Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-shortlink-token").await?;

    let demo_asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Demo Asset",
            "slug": "demo-cross",
            "initial_draft": { "link": { "target": "https://example.test/demo" } }
        }),
    )
    .await;
    let demo_asset_id = demo_asset["asset"]["id"].as_str().expect("asset id").to_owned();

    let other_asset = create_asset(
        &app,
        "other-shortlink-token",
        json!({
            "type": "link",
            "title": "Other Asset",
            "slug": "other-cross",
            "initial_draft": { "link": { "target": "https://example.test/other" } }
        }),
    )
    .await;
    let other_asset_id = other_asset["asset"]["id"].as_str().expect("asset id").to_owned();

    for (method, path, body) in [
        ("GET", format!("/api/v1/assets/{other_asset_id}"), None),
        (
            "PUT",
            format!("/api/v1/assets/{other_asset_id}/draft"),
            Some(json!({ "expected_revision": 1, "title": "Hijacked" })),
        ),
        ("POST", format!("/api/v1/assets/{other_asset_id}/publish"), None),
        ("POST", format!("/api/v1/assets/{other_asset_id}/deactivate"), None),
        ("GET", format!("/api/v1/assets/{other_asset_id}/analytics"), None),
        ("GET", format!("/api/v1/assets/{other_asset_id}/qr"), None),
    ] {
        let response = match method {
            "GET" => app.get(&path).token(DEMO_API_TOKEN).await,
            "PUT" => app.put(&path).token(DEMO_API_TOKEN).json(body.expect("body")).await,
            _ => {
                app.post(&path)
                    .token(DEMO_API_TOKEN)
                    .json(body.unwrap_or(json!({})))
                    .await
            }
        };
        response.assert_not_found().assert_json_path("code", "NOT_FOUND");
    }

    for (method, path, body) in [
        ("GET", format!("/api/v1/assets/{demo_asset_id}"), None),
        (
            "PUT",
            format!("/api/v1/assets/{demo_asset_id}/draft"),
            Some(json!({ "expected_revision": 1, "title": "Hijacked" })),
        ),
        ("POST", format!("/api/v1/assets/{demo_asset_id}/publish"), None),
        ("POST", format!("/api/v1/assets/{demo_asset_id}/deactivate"), None),
        ("GET", format!("/api/v1/assets/{demo_asset_id}/analytics"), None),
        ("GET", format!("/api/v1/assets/{demo_asset_id}/qr"), None),
    ] {
        let response = match method {
            "GET" => app.get(&path).token("other-shortlink-token").await,
            "PUT" => {
                app.put(&path)
                    .token("other-shortlink-token")
                    .json(body.expect("body"))
                    .await
            }
            _ => {
                app.post(&path)
                    .token("other-shortlink-token")
                    .json(body.unwrap_or(json!({})))
                    .await
            }
        };
        response.assert_not_found().assert_json_path("code", "NOT_FOUND");
    }

    let other_asset_status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {other_asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(other_asset_status.as_deref(), Some("Draft"));
    let demo_asset_status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {demo_asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(demo_asset_status.as_deref(), Some("Draft"));

    app.get("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 1)
        .assert_json_path("assets.0.id", demo_asset_id.as_str());
    app.get("/api/v1/assets")
        .token("other-shortlink-token")
        .await
        .assert_ok()
        .assert_json_count_at("assets", 1)
        .assert_json_path("assets.0.id", other_asset_id.as_str());

    Ok(())
}

#[laravel::test]
async fn shortlinks_permission_matrix_and_editor_ownership_are_enforced(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    create_role(workspace_id, "create_only", "Create Only", &["create"]).await?;
    create_role(workspace_id, "edit_only", "Edit Only", &["edit"]).await?;
    create_role(workspace_id, "publish_only", "Publish Only", &["publish"]).await?;
    create_role(workspace_id, "responses_only", "Responses Only", &["responses"]).await?;
    create_role(workspace_id, "no_permissions", "No Permissions", &[]).await?;

    let create_only = create_member(
        workspace_id,
        "create.only@nuralink.test",
        "Create Only",
        "create_only",
        &[prodi],
    )
    .await?;
    let edit_only = create_member(
        workspace_id,
        "edit.only@nuralink.test",
        "Edit Only",
        "edit_only",
        &[prodi],
    )
    .await?;
    let publish_only = create_member(
        workspace_id,
        "publish.only@nuralink.test",
        "Publish Only",
        "publish_only",
        &[prodi],
    )
    .await?;
    let responses_prodi = create_member(
        workspace_id,
        "responses.prodi@nuralink.test",
        "Responses Prodi",
        "responses_only",
        &[prodi],
    )
    .await?;
    let responses_no_project = create_member(
        workspace_id,
        "responses.none@nuralink.test",
        "Responses None",
        "responses_only",
        &[],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "none@nuralink.test",
        "No Permissions",
        "no_permissions",
        &[prodi],
    )
    .await?;
    create_api_token(create_only.user.id, workspace_id, "create-only-token").await?;
    create_api_token(edit_only.user.id, workspace_id, "edit-only-token").await?;
    create_api_token(publish_only.user.id, workspace_id, "publish-only-token").await?;
    create_api_token(responses_prodi.user.id, workspace_id, "responses-prodi-token").await?;
    create_api_token(responses_no_project.user.id, workspace_id, "responses-none-token").await?;
    create_api_token(no_permissions.user.id, workspace_id, "none-token").await?;
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-token").await?;

    let admin_asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Admin Link",
            "slug": "admin-link",
            "initial_draft": { "link": { "target": "https://example.test/admin" } }
        }),
    )
    .await;
    let admin_asset_id = admin_asset["asset"]["id"].as_str().expect("asset id").to_owned();

    app.put(format!("/api/v1/assets/{admin_asset_id}/draft"))
        .token("editor-token")
        .json(json!({ "expected_revision": 1, "title": "Editor Hijack" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/assets/{admin_asset_id}/publish"))
        .token("editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/assets/{admin_asset_id}/deactivate"))
        .token("editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/assets")
        .token("editor-token")
        .json(json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test/denied" } }
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let editor_asset = create_asset(
        &app,
        "editor-token",
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Editor Link",
            "slug": "editor-link",
            "initial_draft": { "link": { "target": "https://example.test/editor" } }
        }),
    )
    .await;
    let editor_asset_id = editor_asset["asset"]["id"].as_str().expect("asset id").to_owned();
    assert_eq!(editor_asset["asset"]["owner_id"], DEMO_EDITOR_ID);
    app.put(format!("/api/v1/assets/{editor_asset_id}/draft"))
        .token("editor-token")
        .json(json!({ "expected_revision": 1, "title": "Editor Own Edit" }))
        .await
        .assert_ok()
        .assert_json_path("asset.title", "Editor Own Edit")
        .assert_json_path("asset.revision", 2);
    app.post(format!("/api/v1/assets/{editor_asset_id}/publish"))
        .token("editor-token")
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");

    app.post("/api/v1/assets")
        .token("create-only-token")
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Create Only Link",
            "slug": "create-only",
            "initial_draft": { "link": { "target": "https://example.test/create-only" } }
        }))
        .await
        .assert_created();
    let create_only_asset_id: String = db::query!("SELECT id::text AS id FROM assets WHERE slug = 'create-only'")
        .select_one_as()
        .await?
        .expect("created asset");
    app.put(format!("/api/v1/assets/{create_only_asset_id}/draft"))
        .token("create-only-token")
        .json(json!({ "expected_revision": 1, "title": "Denied" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/assets/{create_only_asset_id}/publish"))
        .token("create-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{create_only_asset_id}/deactivate"))
        .token("create-only-token")
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/assets/{create_only_asset_id}/analytics"))
        .token("create-only-token")
        .await
        .assert_forbidden();
    app.get("/api/v1/assets")
        .token("create-only-token")
        .await
        .assert_ok()
        .assert_json_count_at("assets", 3);

    app.get("/api/v1/assets").token("edit-only-token").await.assert_ok();
    app.post("/api/v1/assets")
        .token("edit-only-token")
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test/nope" } }
        }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/assets/{admin_asset_id}/draft"))
        .token("edit-only-token")
        .json(json!({ "expected_revision": 1, "title": "Edited By Custom Role" }))
        .await
        .assert_ok()
        .assert_json_path("asset.title", "Edited By Custom Role")
        .assert_json_path("asset.revision", 2)
        .assert_json_path("draft.updated_by", edit_only.user.id.to_string());
    app.post(format!("/api/v1/assets/{admin_asset_id}/publish"))
        .token("edit-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{admin_asset_id}/deactivate"))
        .token("edit-only-token")
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/assets/{admin_asset_id}/analytics"))
        .token("edit-only-token")
        .await
        .assert_forbidden();

    app.get("/api/v1/assets").token("publish-only-token").await.assert_ok();
    app.post("/api/v1/assets")
        .token("publish-only-token")
        .json(json!({ "type": "link" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/assets/{admin_asset_id}/draft"))
        .token("publish-only-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{admin_asset_id}/publish"))
        .token("publish-only-token")
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");
    app.post(format!("/api/v1/assets/{admin_asset_id}/deactivate"))
        .token("publish-only-token")
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Inactive");
    app.get(format!("/api/v1/assets/{admin_asset_id}/analytics"))
        .token("publish-only-token")
        .await
        .assert_forbidden();

    app.get("/api/v1/assets")
        .token("responses-prodi-token")
        .await
        .assert_ok();
    app.get(format!("/api/v1/assets/{admin_asset_id}/analytics"))
        .token("responses-prodi-token")
        .await
        .assert_ok();
    app.post("/api/v1/assets")
        .token("responses-prodi-token")
        .json(json!({ "type": "link" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/assets/{admin_asset_id}/draft"))
        .token("responses-prodi-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{admin_asset_id}/publish"))
        .token("responses-prodi-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{admin_asset_id}/deactivate"))
        .token("responses-prodi-token")
        .await
        .assert_forbidden();

    app.get("/api/v1/assets")
        .token("responses-none-token")
        .await
        .assert_ok();
    app.get(format!("/api/v1/assets/{admin_asset_id}/analytics"))
        .token("responses-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{admin_asset_id}/qr"))
        .token("responses-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{admin_asset_id}"))
        .token("responses-none-token")
        .await
        .assert_forbidden();

    app.get("/api/v1/assets")
        .token("none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/assets")
        .token("none-token")
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test/none" } }
        }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/assets/{admin_asset_id}/draft"))
        .token("none-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{admin_asset_id}/publish"))
        .token("none-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{admin_asset_id}/deactivate"))
        .token("none-token")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn api_publish_versions_validates_slugs_and_collisions_and_deactivates(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let short_slug = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Short Slug",
            "slug": "ab",
            "initial_draft": { "link": { "target": "https://example.test/short" } }
        }),
    )
    .await;
    let short_id = short_slug["asset"]["id"].as_str().expect("asset id").to_owned();
    app.post(format!("/api/v1/assets/{short_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.slug", |message: String| !message.is_empty());
    let status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {short_id}")
        .select_one_as()
        .await?;
    assert_eq!(status.as_deref(), Some("Draft"));

    let empty_slug = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Empty Slug",
            "slug": "abc",
            "initial_draft": { "link": { "target": "https://example.test/empty" } }
        }),
    )
    .await;
    let empty_id = empty_slug["asset"]["id"].as_str().expect("asset id").to_owned();
    app.put(format!("/api/v1/assets/{empty_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "slug": "!!!" }))
        .await
        .assert_ok()
        .assert_json_path("asset.slug", "");
    app.post(format!("/api/v1/assets/{empty_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.slug", |message: String| !message.is_empty());

    let publishable = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Publishable",
            "slug": "abc",
            "initial_draft": { "link": { "target": "https://example.test/v1" } }
        }),
    )
    .await;
    let asset_id = publishable["asset"]["id"].as_str().expect("asset id").to_owned();
    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "slug": "Good-Slug" }))
        .await
        .assert_ok()
        .assert_json_path("asset.slug", "good-slug")
        .assert_json_path("asset.revision", 2);

    app.post(format!("/api/v1/assets/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published")
        .assert_json_path("asset.revision", 2)
        .assert_json_path("asset.slug", "good-slug");

    let active_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM asset_published_versions
         WHERE asset_id = {asset_id} AND status = 'active'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(active_count, Some(1));
    let version: Option<i32> =
        db::query!("SELECT version FROM asset_published_versions WHERE asset_id = {asset_id} AND status = 'active'")
            .scalar::<i32>()
            .await?;
    assert_eq!(version, Some(1));

    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "title": "Published V2",
            "link": { "target": "https://example.test/v2" }
        }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 3);

    app.post(format!("/api/v1/assets/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published")
        .assert_json_path("asset.title", "Published V2")
        .assert_json_path("asset.revision", 3);

    let versions: Vec<i32> =
        db::query!("SELECT version FROM asset_published_versions WHERE asset_id = {asset_id} ORDER BY version ASC")
            .select_as::<i32>()
            .await?;
    assert_eq!(versions, vec![1, 2]);
    let statuses: Vec<String> =
        db::query!("SELECT status FROM asset_published_versions WHERE asset_id = {asset_id} ORDER BY version ASC")
            .select_as::<String>()
            .await?;
    assert_eq!(statuses, vec!["superseded".to_owned(), "active".to_owned()]);
    let active_version: Option<i32> =
        db::query!("SELECT version FROM asset_published_versions WHERE asset_id = {asset_id} AND status = 'active'")
            .scalar::<i32>()
            .await?;
    assert_eq!(active_version, Some(2));
    let snapshot_target: Option<Option<String>> = db::query!(
        "SELECT link_snapshot->>'target' AS target FROM asset_published_versions
         WHERE asset_id = {asset_id} AND status = 'active'"
    )
    .select_one_as()
    .await?;
    assert_eq!(snapshot_target.flatten().as_deref(), Some("https://example.test/v2"));
    let snapshot_title: Option<String> =
        db::query!("SELECT title FROM asset_published_versions WHERE asset_id = {asset_id} AND status = 'active'")
            .select_one_as()
            .await?;
    assert_eq!(snapshot_title.as_deref(), Some("Published V2"));

    let collision = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Collision",
            "slug": "good-slug",
            "initial_draft": { "link": { "target": "https://example.test/collision" } }
        }),
    )
    .await;
    let collision_id = collision["asset"]["id"].as_str().expect("asset id").to_owned();
    app.post(format!("/api/v1/assets/{collision_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.slug", "slug is already in use");
    let collision_status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {collision_id}")
        .select_one_as()
        .await?;
    assert_eq!(collision_status.as_deref(), Some("Draft"));
    let collision_versions: Option<i64> =
        db::query!("SELECT count(*) AS count FROM asset_published_versions WHERE asset_id = {collision_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(collision_versions, Some(0));

    app.post(format!("/api/v1/assets/{asset_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Inactive");
    let status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(status.as_deref(), Some("Inactive"));

    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "title": "Published V3" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 4);
    app.post(format!("/api/v1/assets/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");
    let active_version: Option<i32> =
        db::query!("SELECT version FROM asset_published_versions WHERE asset_id = {asset_id} AND status = 'active'")
            .scalar::<i32>()
            .await?;
    assert_eq!(active_version, Some(3));

    let no_target = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "No Target",
            "slug": "no-target"
        }),
    )
    .await;
    let no_target_id = no_target["asset"]["id"].as_str().expect("asset id").to_owned();
    app.post(format!("/api/v1/assets/{no_target_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSAFE_URL")
        .assert_json_path("message", "invalid destination URL: missing host");

    Ok(())
}

#[laravel::test]
async fn web_links_guards_and_inertia_props_follow_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/links").await.assert_redirect_to("/login");

    app.get("/links")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Links/Index")
        .has_count("links", 0)
        .has("selected")
        .satisfies("selected", |value: serde_json::Value| value.is_null())
        .has_count("projects", 3)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    app.get("/links")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Links/Index")
        .has_count("links", 0)
        .has_count("projects", 1)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    create_role(workspace_id, "web_links_none", "Web Links None", &[]).await?;
    let field_staff = create_member(
        workspace_id,
        "links.staff@nuralink.test",
        "Links Staff",
        "field_staff",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "links.none@nuralink.test",
        "Links None",
        "web_links_none",
        &[prodi],
    )
    .await?;
    let analyst = create_member(
        workspace_id,
        "links.analyst@nuralink.test",
        "Links Analyst",
        "data_analyst",
        &[prodi],
    )
    .await?;

    app.get("/links").acting_as(&field_staff).await.assert_forbidden();
    app.get("/links").acting_as(&no_permissions).await.assert_forbidden();

    app.get("/links")
        .acting_as(&analyst)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Links/Index")
        .equals("abilities.create", false)
        .equals("abilities.edit", false)
        .equals("abilities.publish", false);

    Ok(())
}

#[laravel::test]
async fn web_links_create_update_publish_deactivate_show_and_qr(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let expires = future_expiry(2);
    let response = app
        .post("/links")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Web Link",
            "slug": "web-link",
            "initial_draft": {
                "link": {
                    "target": "example.test/web",
                    "protected": true,
                    "password": "secret",
                    "expires": expires,
                    "fallback_url": "https://example.test/fb"
                }
            }
        }))
        .await;
    let asset_id: Option<Uuid> = db::query!("SELECT id FROM assets WHERE slug = 'web-link'")
        .scalar::<Uuid>()
        .await?;
    let asset_id = asset_id.expect("created asset id");
    response.assert_redirect_to(format!("/links/{asset_id}"));

    app.get(format!("/links/{asset_id}"))
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Links/Index")
        .equals("selected.asset.id", asset_id.to_string())
        .equals("selected.asset.status", "Draft")
        .equals("selected.draft.link.target", "https://example.test/web")
        .equals("selected.draft.link.protected", true)
        .equals("selected.draft.link.password_set", true)
        .missing("selected.draft.link.password")
        .missing("selected.draft.link.password_hash")
        .has_count("links", 1)
        .has_count("projects", 3)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true)
        .flash("toast", "Link created.");

    let hash_before: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    let hash_before = hash_before.flatten().expect("hash stored");

    app.put(format!("/links/{asset_id}/draft"))
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 1,
            "title": "Web Updated",
            "description": "Web Description",
            "slug": "web-updated",
            "link": {
                "expires": null,
                "password": "",
                "protected": true,
                "theme_color": "emerald",
                "button_label": "Open"
            }
        }))
        .await
        .assert_redirect_to(format!("/links/{asset_id}"));

    let title: Option<String> = db::query!("SELECT title FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    let description: Option<String> = db::query!("SELECT description FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    let slug: Option<String> = db::query!("SELECT slug FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    let revision: Option<i32> = db::query!("SELECT revision FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(title.as_deref(), Some("Web Updated"));
    assert_eq!(description.as_deref(), Some("Web Description"));
    assert_eq!(slug.as_deref(), Some("web-updated"));
    assert_eq!(revision, Some(2));
    let draft_revision: Option<i32> = db::query!("SELECT revision FROM asset_drafts WHERE asset_id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(draft_revision, Some(2));
    let expires_stored: Option<Option<String>> =
        db::query!("SELECT link->>'expires' AS expires FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(expires_stored, Some(None));
    let hash_after: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(hash_after.flatten().as_deref(), Some(hash_before.as_str()));
    let theme: Option<Option<String>> =
        db::query!("SELECT link->>'theme_color' AS theme FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(theme, Some(Some("emerald".to_owned())));
    let button: Option<Option<String>> =
        db::query!("SELECT link->>'button_label' AS button FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(button, Some(Some("Open".to_owned())));

    app.put(format!("/links/{asset_id}/draft"))
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 2,
            "link": { "expires": future_expiry(3), "password": "" }
        }))
        .await
        .assert_redirect_to(format!("/links/{asset_id}"));
    let expires_stored: Option<Option<String>> =
        db::query!("SELECT link->>'expires' AS expires FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert!(expires_stored.flatten().is_some());

    app.put(format!("/links/{asset_id}/draft"))
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 3,
            "link": { "expires": "", "password": "" }
        }))
        .await
        .assert_redirect_to(format!("/links/{asset_id}"));
    let expires_stored: Option<Option<String>> =
        db::query!("SELECT link->>'expires' AS expires FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(expires_stored, Some(None));
    let hash_after: Option<Option<String>> =
        db::query!("SELECT link->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as()
            .await?;
    assert_eq!(hash_after.flatten().as_deref(), Some(hash_before.as_str()));

    let publish_response = app.post(format!("/links/{asset_id}/publish")).acting_as(&admin).await;
    publish_response.assert_redirect_to(format!("/links/{asset_id}"));
    let status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(status.as_deref(), Some("Published"));
    app.get(format!("/links/{asset_id}"))
        .acting_as(&admin)
        .with_cookies_from(&publish_response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Links/Index")
        .flash("toast", "Link published.");

    let qr = app.get(format!("/links/{asset_id}/qr")).acting_as(&admin).await;
    qr.assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("x-content-type-options", "nosniff");
    let svg = qr.text();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("viewBox="));
    assert!(svg.contains("Web Updated"));

    let deactivate_response = app
        .post(format!("/links/{asset_id}/deactivate"))
        .acting_as(&admin)
        .await;
    deactivate_response.assert_redirect_to(format!("/links/{asset_id}"));
    let status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(status.as_deref(), Some("Inactive"));
    app.get(format!("/links/{asset_id}"))
        .acting_as(&admin)
        .with_cookies_from(&deactivate_response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Links/Index")
        .flash("toast", "Link deactivated.");

    Ok(())
}

#[laravel::test]
async fn web_links_reject_invalid_settings_and_unauthorized_mutations(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let field_staff = create_member(
        workspace_id,
        "web.links.staff@nuralink.test",
        "Web Links Staff",
        "field_staff",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;

    app.post("/links")
        .acting_as(&admin)
        .json(json!({
            "type": "link",
            "initial_draft": {
                "link": { "target": "https://example.test", "protected": true, "password": "xyz" }
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.password", "Use a password with at least 4 characters.");

    app.post("/links")
        .acting_as(&field_staff)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test" } }
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/links")
        .acting_as(&editor)
        .json(json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "type": "link",
            "initial_draft": { "link": { "target": "https://example.test" } }
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let created = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Admin Web Link",
            "slug": "admin-web-link",
            "initial_draft": { "link": { "target": "https://example.test/admin-web" } }
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();

    app.put(format!("/links/{asset_id}/draft"))
        .acting_as(&editor)
        .json(json!({ "expected_revision": 1, "title": "Nope" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/links/{asset_id}/publish"))
        .acting_as(&editor)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/links/{asset_id}/deactivate"))
        .acting_as(&editor)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    assert_eq!(status.as_deref(), Some("Draft"));

    Ok(())
}

mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use support::seed_demo;

fn future_expiry(hours: i64) -> String {
    laravel::now().plus(hours.hours()).format("%Y-%m-%dT%H:%M:%SZ")
}

async fn create_asset(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/assets").token(token).json(body).await;
    response.assert_created();
    response.json()
}

fn detail_id(detail: &serde_json::Value) -> String {
    detail["asset"]["id"].as_str().expect("asset id").to_owned()
}

async fn create_published(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let created = create_asset(app, token, body).await;
    let asset_id = detail_id(&created);
    app.post(format!("/api/v1/assets/{asset_id}/publish"))
        .token(token)
        .await
        .assert_ok();
    created
}

async fn asset_clicks(asset_id: &str) -> Option<i64> {
    db::query!("SELECT clicks FROM assets WHERE id = {asset_id}")
        .scalar::<i64>()
        .await
        .expect("clicks query")
}

async fn asset_event_count(asset_id: &str, event_type: &str) -> Option<i64> {
    db::query!(
        "SELECT count(*) AS count FROM traffic_events
         WHERE asset_id = {asset_id} AND event_type = {event_type}"
    )
    .scalar::<i64>()
    .await
    .expect("event count query")
}

#[laravel::test]
async fn public_metadata_requires_published_slug_and_omits_sensitive_fields(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/api/v1/public/links/does-not-exist")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Draft Only",
            "slug": "draft-only",
            "initial_draft": { "link": { "target": "https://example.test/draft-only" } }
        }),
    )
    .await;
    app.get("/api/v1/public/links/draft-only")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let created = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Public Link",
            "slug": "public-link",
            "initial_draft": {
                "link": {
                    "target": "example.test/destination",
                    "fallback_url": "https://example.test/closed",
                    "redirect_mode": "timer",
                    "delay_seconds": 7,
                    "status_code": 301,
                    "open_in_new_tab": true,
                    "custom_title": "Custom Title",
                    "custom_message": "Custom Message",
                    "button_label": "Open Link",
                    "notice_text": "Notice Text",
                    "theme_color": "violet",
                    "show_branding": false,
                    "max_clicks": 10,
                    "pass_query": false,
                    "og_title": "OG Title",
                    "og_desc": "OG Description",
                    "utm": { "source": "news" }
                }
            }
        }),
    )
    .await;
    let asset_id = detail_id(&created);
    app.put(format!("/api/v1/assets/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "description": "Public description" }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/assets/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let response = app.get("/api/v1/public/links/public-link").await;
    response
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("asset_id", asset_id.as_str())
        .assert_json_path("type", "link")
        .assert_json_path("title", "Public Link")
        .assert_json_path("description", "Public description")
        .assert_json_path("slug", "public-link")
        .assert_json_path("version", 1)
        .assert_json_path("available", true)
        .assert_json_missing_path("unavailable_reason")
        .assert_json_path("target", "https://example.test/destination")
        .assert_json_path("protected", false)
        .assert_json_path("password_set", false)
        .assert_json_missing_path("expires")
        .assert_json_path("redirect_mode", "timer")
        .assert_json_path("delay_seconds", 7)
        .assert_json_path("status_code", 301)
        .assert_json_path("open_in_new_tab", true)
        .assert_json_path("custom_title", "Custom Title")
        .assert_json_path("custom_message", "Custom Message")
        .assert_json_path("button_label", "Open Link")
        .assert_json_path("notice_text", "Notice Text")
        .assert_json_path("theme_color", "violet")
        .assert_json_path("show_branding", false)
        .assert_json_path("fallback_url", "https://example.test/closed")
        .assert_json_path("max_clicks", 10)
        .assert_json_path("pass_query", false)
        .assert_json_path("og_title", "OG Title")
        .assert_json_path("og_desc", "OG Description")
        .assert_json_missing_path("workspace_id")
        .assert_json_missing_path("project_id")
        .assert_json_missing_path("password")
        .assert_json_missing_path("password_hash")
        .assert_json_missing_path("utm");

    let expires = future_expiry(3);
    let protected = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Protected Link",
            "slug": "protected-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/secret-target",
                    "fallback_url": "https://example.test/secret-fallback",
                    "protected": true,
                    "password": "top-secret-password",
                    "expires": expires
                }
            }
        }),
    )
    .await;
    let protected_id = detail_id(&protected);
    let response = app.get("/api/v1/public/links/protected-link").await;
    response
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("asset_id", protected_id.as_str())
        .assert_json_path("available", true)
        .assert_json_path("protected", true)
        .assert_json_path("password_set", true)
        .assert_json_path("expires", expires.as_str())
        .assert_json_path("fallback_url", "https://example.test/secret-fallback")
        .assert_json_missing_path("target")
        .assert_json_missing_path("unavailable_reason")
        .assert_json_missing_path("workspace_id")
        .assert_json_missing_path("project_id")
        .assert_json_missing_path("password")
        .assert_json_missing_path("password_hash")
        .assert_json_missing_path("utm");
    assert!(!response.text().contains("top-secret-password"));
    assert!(!response.text().contains("password_hash"));
    assert!(!response.text().contains("https://example.test/secret-target"));

    Ok(())
}

#[laravel::test]
async fn public_metadata_reports_inactive_unavailable_reason_and_fallback(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Inactive Link",
            "slug": "inactive-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/inactive",
                    "fallback_url": "example.test/inactive-fallback"
                }
            }
        }),
    )
    .await;
    let asset_id = detail_id(&created);
    app.post(format!("/api/v1/assets/{asset_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    app.get("/api/v1/public/links/inactive-link")
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("available", false)
        .assert_json_path(
            "unavailable_reason",
            "short link is inactive or its published version changed",
        )
        .assert_json_path("fallback_url", "https://example.test/inactive-fallback")
        .assert_json_missing_path("target");

    assert_eq!(asset_event_count(&asset_id, "view").await, Some(0));

    Ok(())
}

#[laravel::test]
async fn public_metadata_reports_expired_and_exhausted_links(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let expired = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Expired Link",
            "slug": "expired-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/expired",
                    "fallback_url": "https://example.test/expired-fallback",
                    "expires": future_expiry(2)
                }
            }
        }),
    )
    .await;
    let _expired_id = detail_id(&expired);

    let limited = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Limited Link",
            "slug": "limited-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/limited",
                    "max_clicks": 1
                }
            }
        }),
    )
    .await;
    let limited_id = detail_id(&limited);
    app.post("/api/v1/public/links/limited-link/resolve")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("target_url", "https://example.test/limited")
        .assert_json_path("fallback", false);
    app.get("/api/v1/public/links/limited-link")
        .await
        .assert_ok()
        .assert_json_path("available", false)
        .assert_json_path("unavailable_reason", "short link click limit reached")
        .assert_json_missing_path("target");
    assert_eq!(asset_clicks(&limited_id).await, Some(1));

    app.travel(2.hours());

    app.get("/api/v1/public/links/expired-link")
        .await
        .assert_ok()
        .assert_json_path("available", false)
        .assert_json_path("unavailable_reason", "short link has expired")
        .assert_json_path("fallback_url", "https://example.test/expired-fallback")
        .assert_json_missing_path("target");

    Ok(())
}

#[laravel::test]
async fn public_metadata_and_resolve_reject_unsafe_published_target(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Unsafe Link",
            "slug": "unsafe-link",
            "initial_draft": { "link": { "target": "https://example.test/safe" } }
        }),
    )
    .await;
    let asset_id = detail_id(&created);
    let unsafe_target = "javascript:alert(1)";
    db::query!(
        "UPDATE asset_published_versions
         SET link_snapshot = jsonb_set(link_snapshot, ARRAY['target'], to_jsonb({unsafe_target}::text))
         WHERE asset_id = {asset_id} AND status = 'active'"
    )
    .update()
    .await?;

    app.get("/api/v1/public/links/unsafe-link")
        .await
        .assert_ok()
        .assert_json_path("available", false)
        .assert_json_path("unavailable_reason", "invalid destination URL: unsupported scheme")
        .assert_json_missing_path("target");

    app.post("/api/v1/public/links/unsafe-link/resolve")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSAFE_URL")
        .assert_json_path("message", "invalid destination URL: unsupported scheme");
    assert_eq!(asset_clicks(&asset_id).await, Some(0));
    assert_eq!(asset_event_count(&asset_id, "redirect").await, Some(0));

    Ok(())
}

#[laravel::test]
async fn public_unlock_verifies_password_without_consuming_quota(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Unlock Link",
            "slug": "unlock-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/unlock",
                    "protected": true,
                    "password": "sample-match",
                    "max_clicks": 1
                }
            }
        }),
    )
    .await;
    let asset_id = detail_id(&created);

    app.post("/api/v1/public/links/unlock-link/unlock")
        .json(json!({ "password": "sample-match" }))
        .await
        .assert_ok()
        .assert_json(json!({ "unlocked": true }));
    assert_eq!(asset_clicks(&asset_id).await, Some(0));
    assert_eq!(asset_event_count(&asset_id, "redirect").await, Some(0));
    assert_eq!(asset_event_count(&asset_id, "view").await, Some(0));

    for body in [
        json!({ "password": "wrong-password" }),
        json!({ "password": "" }),
        json!({ "password": "   " }),
        json!({}),
    ] {
        app.post("/api/v1/public/links/unlock-link/unlock")
            .json(body)
            .await
            .assert_unauthorized()
            .assert_json_path("code", "INVALID_PASSWORD");
    }
    assert_eq!(asset_clicks(&asset_id).await, Some(0));

    create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Unlock Draft",
            "slug": "unlock-draft",
            "initial_draft": {
                "link": { "target": "https://example.test/unlock-draft", "protected": true, "password": "sample-match" }
            }
        }),
    )
    .await;
    app.post("/api/v1/public/links/unlock-draft/unlock")
        .json(json!({ "password": "sample-match" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post("/api/v1/public/links/missing-unlock/unlock")
        .json(json!({ "password": "sample-match" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.post("/api/v1/public/links/unlock-link/unlock")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path_where("message", |message: String| message.contains("Invalid JSON body"));

    let oversized = format!("{{\"password\":\"{}\"}}", "a".repeat(4096));
    app.post("/api/v1/public/links/unlock-link/unlock")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(oversized)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_JSON");

    Ok(())
}

#[laravel::test]
async fn public_unlock_is_rate_limited_per_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Unlock Limit",
            "slug": "unlock-limit",
            "initial_draft": {
                "link": {
                    "target": "https://example.test/unlock-limit",
                    "protected": true,
                    "password": "right-pass"
                }
            }
        }),
    )
    .await;
    let asset_id = detail_id(&created);

    for _ in 0..10 {
        app.post("/api/v1/public/links/unlock-limit/unlock")
            .with_ip([203, 0, 113, 41])
            .json(json!({ "password": "wrong-pass" }))
            .await
            .assert_unauthorized()
            .assert_json_path("code", "INVALID_PASSWORD");
    }

    app.post("/api/v1/public/links/unlock-limit/unlock")
        .with_ip([203, 0, 113, 41])
        .json(json!({ "password": "right-pass" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.post("/api/v1/public/links/unlock-limit/unlock")
        .with_ip([203, 0, 113, 42])
        .json(json!({ "password": "right-pass" }))
        .await
        .assert_ok()
        .assert_json(json!({ "unlocked": true }));
    assert_eq!(asset_clicks(&asset_id).await, Some(0));

    Ok(())
}

#[laravel::test]
async fn public_resolve_merges_utm_forwards_query_and_records_redirect(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Query Link",
            "slug": "query-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/?a=1",
                    "pass_query": true,
                    "utm": { "source": "news", "utm_term": " two words " }
                }
            }
        }),
    )
    .await;
    let asset_id = detail_id(&created);
    let final_url = "https://example.invalid/?a=1&utm_source=news&utm_term=two+words&b=3";
    app.post("/api/v1/public/links/query-link/resolve?a=2&b=3&PWD=x&Password=y")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": final_url, "fallback": false }));
    assert_eq!(asset_clicks(&asset_id).await, Some(1));
    let redirect_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM traffic_events
         WHERE asset_id = {asset_id} AND event_type = 'redirect' AND source = 'real' AND target_url = {final_url}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(redirect_count, Some(1));

    let no_query = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "No Query",
            "slug": "no-query-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/plain",
                    "pass_query": false
                }
            }
        }),
    )
    .await;
    let no_query_id = detail_id(&no_query);
    app.post("/api/v1/public/links/no-query-link/resolve?b=3&PWD=x")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": "https://example.invalid/plain", "fallback": false }));
    assert_eq!(asset_clicks(&no_query_id).await, Some(1));

    let existing = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Existing UTM",
            "slug": "existing-utm",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/?utm_source=wire",
                    "utm": { "source": "other", "utm_term": " two words " }
                }
            }
        }),
    )
    .await;
    let existing_id = detail_id(&existing);
    app.post("/api/v1/public/links/existing-utm/resolve")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({
            "target_url": "https://example.invalid/?utm_source=wire&utm_term=two+words",
            "fallback": false
        }));
    assert_eq!(asset_clicks(&existing_id).await, Some(1));

    let quota = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Quota Link",
            "slug": "quota-link",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/quota",
                    "fallback_url": "https://example.invalid/full",
                    "max_clicks": 1
                }
            }
        }),
    )
    .await;
    let quota_id = detail_id(&quota);
    app.post("/api/v1/public/links/quota-link/resolve")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": "https://example.invalid/quota", "fallback": false }));
    app.post("/api/v1/public/links/quota-link/resolve")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": "https://example.invalid/full", "fallback": true }));
    assert_eq!(asset_clicks(&quota_id).await, Some(1));
    assert_eq!(asset_event_count(&quota_id, "redirect").await, Some(1));

    Ok(())
}

#[laravel::test]
async fn public_protected_resolve_requires_password_and_shares_unlock_limit(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Protected Resolve",
            "slug": "protected-resolve",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/protected",
                    "protected": true,
                    "password": "right-pass"
                }
            }
        }),
    )
    .await;
    let asset_id = detail_id(&created);

    for body in [
        json!({ "password": "wrong-pass" }),
        json!({ "password": "" }),
        json!({}),
    ] {
        app.post("/api/v1/public/links/protected-resolve/resolve")
            .json(body)
            .await
            .assert_unauthorized()
            .assert_json_path("code", "INVALID_PASSWORD");
    }
    assert_eq!(asset_clicks(&asset_id).await, Some(0));
    assert_eq!(asset_event_count(&asset_id, "redirect").await, Some(0));

    app.post("/api/v1/public/links/protected-resolve/resolve")
        .json(json!({ "password": "right-pass" }))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": "https://example.invalid/protected", "fallback": false }));
    assert_eq!(asset_clicks(&asset_id).await, Some(1));
    assert_eq!(asset_event_count(&asset_id, "redirect").await, Some(1));

    for _ in 0..10 {
        app.post("/api/v1/public/links/protected-resolve/unlock")
            .with_ip([203, 0, 113, 51])
            .json(json!({ "password": "wrong-pass" }))
            .await
            .assert_unauthorized()
            .assert_json_path("code", "INVALID_PASSWORD");
    }
    app.post("/api/v1/public/links/protected-resolve/resolve")
        .with_ip([203, 0, 113, 51])
        .json(json!({ "password": "right-pass" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");
    assert_eq!(asset_clicks(&asset_id).await, Some(1));

    Ok(())
}

#[laravel::test]
async fn public_resolve_reports_lifecycle_errors_and_fallbacks(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let inactive = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Inactive Resolve",
            "slug": "inactive-resolve",
            "initial_draft": { "link": { "target": "https://example.invalid/inactive" } }
        }),
    )
    .await;
    let inactive_id = detail_id(&inactive);
    app.post(format!("/api/v1/assets/{inactive_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post("/api/v1/public/links/inactive-resolve/resolve")
        .json(json!({}))
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_UNAVAILABLE")
        .assert_json_path("message", "short link is inactive or its published version changed");
    assert_eq!(asset_clicks(&inactive_id).await, Some(0));
    assert_eq!(asset_event_count(&inactive_id, "redirect").await, Some(0));

    let inactive_fallback = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Inactive Fallback",
            "slug": "inactive-fallback",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/inactive-fb",
                    "fallback_url": "https://example.invalid/closed"
                }
            }
        }),
    )
    .await;
    let inactive_fallback_id = detail_id(&inactive_fallback);
    app.post(format!("/api/v1/assets/{inactive_fallback_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post("/api/v1/public/links/inactive-fallback/resolve")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": "https://example.invalid/closed", "fallback": true }));
    assert_eq!(asset_clicks(&inactive_fallback_id).await, Some(0));
    assert_eq!(asset_event_count(&inactive_fallback_id, "redirect").await, Some(0));

    let expired = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Expired Resolve",
            "slug": "expired-resolve",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/expired",
                    "expires": future_expiry(2)
                }
            }
        }),
    )
    .await;
    let expired_id = detail_id(&expired);

    let expired_fallback = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Expired Fallback",
            "slug": "expired-fallback",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/expired-fb",
                    "fallback_url": "https://example.invalid/expired-closed",
                    "expires": future_expiry(2)
                }
            }
        }),
    )
    .await;
    let expired_fallback_id = detail_id(&expired_fallback);

    let limited = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Limited Resolve",
            "slug": "limited-resolve",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/limited",
                    "max_clicks": 2
                }
            }
        }),
    )
    .await;
    let limited_id = detail_id(&limited);
    for _ in 0..2 {
        app.post("/api/v1/public/links/limited-resolve/resolve")
            .json(json!({}))
            .await
            .assert_ok()
            .assert_json_path("target_url", "https://example.invalid/limited");
    }
    app.post("/api/v1/public/links/limited-resolve/resolve")
        .json(json!({}))
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_LIMIT_REACHED");
    assert_eq!(asset_clicks(&limited_id).await, Some(2));
    assert_eq!(asset_event_count(&limited_id, "redirect").await, Some(2));

    app.travel(2.hours());

    app.post("/api/v1/public/links/expired-resolve/resolve")
        .json(json!({}))
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");
    assert_eq!(asset_clicks(&expired_id).await, Some(0));

    app.post("/api/v1/public/links/expired-fallback/resolve")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": "https://example.invalid/expired-closed", "fallback": true }));
    assert_eq!(asset_clicks(&expired_fallback_id).await, Some(0));
    assert_eq!(asset_event_count(&expired_fallback_id, "redirect").await, Some(0));

    app.post("/api/v1/public/links/missing-resolve/resolve")
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.post("/api/v1/public/links/limited-resolve/resolve")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path_where("message", |message: String| message.contains("Invalid JSON body"));

    Ok(())
}

#[laravel::test]
async fn native_redirect_routes_use_published_status_and_no_store(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let instant = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Instant",
            "slug": "native-instant",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/instant",
                    "redirect_mode": "instant",
                    "status_code": 307,
                    "pass_query": true
                }
            }
        }),
    )
    .await;
    let instant_id = detail_id(&instant);
    app.get("/s/native-instant?x=1&pwd=secret")
        .await
        .assert_status(307)
        .assert_header("location", "https://example.invalid/instant?x=1")
        .assert_header("cache-control", "no-store");
    assert_eq!(asset_clicks(&instant_id).await, Some(1));
    assert_eq!(asset_event_count(&instant_id, "redirect").await, Some(1));

    app.get("/r/native-instant")
        .await
        .assert_status(307)
        .assert_header("location", "https://example.invalid/instant")
        .assert_header("cache-control", "no-store");
    assert_eq!(asset_clicks(&instant_id).await, Some(2));

    let moved = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Moved",
            "slug": "native-moved",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/moved",
                    "redirect_mode": "instant",
                    "status_code": 301
                }
            }
        }),
    )
    .await;
    let moved_id = detail_id(&moved);
    app.get("/s/native-moved")
        .await
        .assert_status(301)
        .assert_header("location", "https://example.invalid/moved")
        .assert_header("cache-control", "no-store");
    assert_eq!(asset_clicks(&moved_id).await, Some(1));

    create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Default",
            "slug": "native-default",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/default",
                    "redirect_mode": "instant",
                    "status_code": 308
                }
            }
        }),
    )
    .await;
    app.get("/s/native-default")
        .await
        .assert_status(302)
        .assert_header("location", "https://example.invalid/default")
        .assert_header("cache-control", "no-store");

    app.get("/s/does-not-exist")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/r/does-not-exist")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Draft",
            "slug": "native-draft",
            "initial_draft": { "link": { "target": "https://example.invalid/draft", "redirect_mode": "instant" } }
        }),
    )
    .await;
    app.get("/s/native-draft")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn native_interstitial_renders_timer_manual_protected_new_tab_and_escapes_html(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let timer = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Timer Link",
            "slug": "native-timer",
            "initial_draft": { "link": { "target": "https://example.invalid/timer" } }
        }),
    )
    .await;
    let timer_id = detail_id(&timer);
    let response = app.get("/s/native-timer").await;
    response
        .assert_ok()
        .assert_header_contains("content-type", "text/html")
        .assert_header("cache-control", "no-store");
    let html = response.text();
    assert!(html.contains("id=\"timer-panel\""));
    assert!(html.contains("id=\"pause-btn\""));
    assert!(html.contains("id=\"skip-btn\""));
    assert!(html.contains("id=\"countdown\""));
    assert!(html.contains(">5<"));
    assert_eq!(asset_event_count(&timer_id, "view").await, Some(1));
    let view_target: Option<String> = db::query!(
        "SELECT target_url FROM traffic_events
         WHERE asset_id = {timer_id} AND event_type = 'view' AND source = 'real'"
    )
    .scalar::<String>()
    .await?;
    assert_eq!(view_target.as_deref(), Some("https://example.invalid/timer"));

    create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Manual Link",
            "slug": "native-manual",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/manual",
                    "redirect_mode": "manual",
                    "button_label": "Open now",
                    "custom_title": "Manual Title",
                    "custom_message": "Hello there",
                    "notice_text": "Notice text",
                    "show_branding": false
                }
            }
        }),
    )
    .await;
    let response = app.get("/r/native-manual").await;
    response
        .assert_ok()
        .assert_header_contains("content-type", "text/html")
        .assert_header("cache-control", "no-store");
    let html = response.text();
    assert!(html.contains("id=\"manual-panel\""));
    assert!(html.contains("id=\"continue-btn\""));
    assert!(html.contains("Open now"));
    assert!(html.contains("Manual Title"));
    assert!(html.contains("Hello there"));
    assert!(html.contains("Notice text"));
    assert!(!html.contains("Powered by Nuralink"));

    create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Protected Native",
            "slug": "native-protected",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/secret-destination",
                    "redirect_mode": "instant",
                    "protected": true,
                    "password": "secret"
                }
            }
        }),
    )
    .await;
    let response = app.get("/s/native-protected").await;
    response
        .assert_ok()
        .assert_header_contains("content-type", "text/html")
        .assert_header("cache-control", "no-store");
    let html = response.text();
    assert!(html.contains("type=\"password\""));
    assert!(html.contains("id=\"gate\""));
    assert!(html.contains("id=\"unlock-btn\""));
    assert!(!html.contains("https://example.invalid/secret-destination"));

    create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "New Tab Link",
            "slug": "native-newtab",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/newtab",
                    "redirect_mode": "instant",
                    "open_in_new_tab": true
                }
            }
        }),
    )
    .await;
    let response = app.get("/s/native-newtab").await;
    response.assert_ok().assert_header_contains("content-type", "text/html");
    let html = response.text();
    assert!(html.contains("openInNewTab"));
    assert!(html.contains("true"));

    create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "XSS Link",
            "slug": "native-xss",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/xss",
                    "redirect_mode": "manual",
                    "custom_title": "<script>alert(\"x\")</script>",
                    "custom_message": "<img src=x onerror=alert(1)>",
                    "button_label": "<svg onload=alert(1)>",
                    "notice_text": "<b>notice</b>",
                    "og_title": "<meta og>",
                    "og_desc": "<iframe>"
                }
            }
        }),
    )
    .await;
    let response = app.get("/s/native-xss").await;
    response.assert_ok();
    let html = response.text();
    for raw in [
        "<script>alert(\"x\")</script>",
        "<img src=x onerror=alert(1)>",
        "<svg onload=alert(1)>",
        "<b>notice</b>",
        "<meta og>",
        "<iframe>",
    ] {
        assert!(!html.contains(raw), "raw payload leaked: {raw}");
    }
    for escaped in [
        "&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;",
        "&lt;img src=x onerror=alert(1)&gt;",
        "&lt;svg onload=alert(1)&gt;",
        "&lt;b&gt;notice&lt;/b&gt;",
        "&lt;meta og&gt;",
        "&lt;iframe&gt;",
    ] {
        assert!(html.contains(escaped), "escaped payload missing: {escaped}");
    }

    Ok(())
}

#[laravel::test]
async fn native_unavailable_links_return_error_json_or_fallback_redirect(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let inactive = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Inactive",
            "slug": "native-inactive",
            "initial_draft": { "link": { "target": "https://example.invalid/native-inactive" } }
        }),
    )
    .await;
    let inactive_id = detail_id(&inactive);
    app.post(format!("/api/v1/assets/{inactive_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/s/native-inactive")
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_UNAVAILABLE")
        .assert_json_path("message", "short link is inactive or its published version changed");

    let inactive_fallback = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Inactive Fallback",
            "slug": "native-inactive-fallback",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/native-inactive-fb",
                    "fallback_url": "https://example.invalid/native-closed"
                }
            }
        }),
    )
    .await;
    let inactive_fallback_id = detail_id(&inactive_fallback);
    app.post(format!("/api/v1/assets/{inactive_fallback_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/s/native-inactive-fallback?x=1")
        .await
        .assert_status(302)
        .assert_header("location", "https://example.invalid/native-closed")
        .assert_header("cache-control", "no-store");
    assert_eq!(asset_clicks(&inactive_fallback_id).await, Some(0));
    assert_eq!(asset_event_count(&inactive_fallback_id, "redirect").await, Some(0));

    let expired = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Expired",
            "slug": "native-expired",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/native-expired",
                    "redirect_mode": "instant",
                    "expires": future_expiry(2)
                }
            }
        }),
    )
    .await;
    let _expired_id = detail_id(&expired);

    let limited = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Limited",
            "slug": "native-limited",
            "initial_draft": {
                "link": {
                    "target": "https://example.invalid/native-limited",
                    "redirect_mode": "instant",
                    "max_clicks": 1
                }
            }
        }),
    )
    .await;
    let limited_id = detail_id(&limited);
    app.get("/s/native-limited")
        .await
        .assert_status(302)
        .assert_header("location", "https://example.invalid/native-limited");
    app.get("/s/native-limited")
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_LIMIT_REACHED");
    assert_eq!(asset_clicks(&limited_id).await, Some(1));

    let unsafe_link = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Native Unsafe",
            "slug": "native-unsafe",
            "initial_draft": { "link": { "target": "https://example.invalid/native-unsafe" } }
        }),
    )
    .await;
    let unsafe_id = detail_id(&unsafe_link);
    let unsafe_target = "javascript:alert(1)";
    db::query!(
        "UPDATE asset_published_versions
         SET link_snapshot = jsonb_set(link_snapshot, ARRAY['target'], to_jsonb({unsafe_target}::text))
         WHERE asset_id = {unsafe_id} AND status = 'active'"
    )
    .update()
    .await?;
    app.get("/s/native-unsafe")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSAFE_URL");

    app.travel(2.hours());
    app.get("/s/native-expired")
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");

    Ok(())
}

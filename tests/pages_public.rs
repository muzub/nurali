mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use support::seed_demo;

fn future_timestamp(hours: i64) -> String {
    laravel::now().plus(hours.hours()).format("%Y-%m-%dT%H:%M:%SZ")
}

async fn create_page(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn create_published(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let created = create_page(app, body).await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published.assert_ok();
    published.json()
}

#[laravel::test]
async fn public_page_serves_only_published_pages_and_reports_schedule_and_closed_forms(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/api/v1/public/pages/does-not-exist")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Draft Only",
            "slug": "draft-page"
        }),
    )
    .await;
    app.get("/api/v1/public/pages/draft-page")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    let created = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Public Form",
            "description": "Public description",
            "slug": "public-page"
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let response = app.get("/api/v1/public/pages/public-page").await;
    response
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("asset_id", asset_id.as_str())
        .assert_json_path("type", "page")
        .assert_json_path("title", "Public Form")
        .assert_json_path("description", "Public description")
        .assert_json_path("slug", "public-page")
        .assert_json_path("version", 1)
        .assert_json_path("color", "#10b981")
        .assert_json_path("locked", false)
        .assert_json_path("fields.0.id", "f_name")
        .assert_json_path("fields.0.label", "Full Name")
        .assert_json_path("fields.1.id", "f_email")
        .assert_json_path("fields.1.label", "Email Address")
        .assert_json_path("fields.1.sensitive", true)
        .assert_json_path("settings.locale", "id")
        .assert_json_path("settings.collect_responses", true)
        .assert_json_path("settings.allow_manual", true)
        .assert_json_path("settings.receipt", true)
        .assert_json_path("settings.approval", false)
        .assert_json_path("settings.protected", false)
        .assert_json_path("settings.password_set", false)
        .assert_json_path("settings.unique_key", false)
        .assert_json_path("settings.ticket", false)
        .assert_json_path("settings.show_tracking_stages", false)
        .assert_json_path("settings.result_mode", "personal")
        .assert_json_missing_path("workspace_id")
        .assert_json_missing_path("project_id")
        .assert_json_missing_path("password")
        .assert_json_missing_path("password_hash")
        .assert_json_missing_path("settings.password")
        .assert_json_missing_path("settings.password_hash");
    assert!(!response.text().contains("password_hash"));

    let inactive = create_published(&app, json!({ "title": "Inactive Form", "slug": "inactive-page" })).await;
    let inactive_id = inactive["asset"]["id"].as_str().expect("asset id").to_owned();
    app.post(format!("/api/v1/pages/{inactive_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/api/v1/public/pages/inactive-page")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    let link = app
        .post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Link Only",
            "slug": "link-only",
            "initial_draft": { "link": { "target": "https://example.test" } }
        }))
        .await;
    link.assert_created();
    let link_id = link.json()["asset"]["id"].as_str().expect("link id").to_owned();
    app.post(format!("/api/v1/assets/{link_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/api/v1/public/pages/link-only")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    create_published(
        &app,
        json!({
            "title": "Closed Form",
            "slug": "closed-form",
            "initial_draft": {
                "settings": { "collect_responses": false }
            }
        }),
    )
    .await;
    app.get("/api/v1/public/pages/closed-form")
        .await
        .assert_ok()
        .assert_json_path("settings.collect_responses", false)
        .assert_json_path("fields.0.id", "f_name");
    app.post("/api/v1/public/pages/closed-form/submit")
        .json(json!({ "answers": {} }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORM_CLOSED");

    create_published(
        &app,
        json!({
            "title": "Scheduled Form",
            "slug": "scheduled-form",
            "initial_draft": {
                "settings": {
                    "start_at": future_timestamp(1),
                    "end_at": future_timestamp(3)
                }
            }
        }),
    )
    .await;
    app.get("/api/v1/public/pages/scheduled-form")
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_CLOSED");
    app.post("/api/v1/public/pages/scheduled-form/submit")
        .json(json!({ "answers": {} }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_CLOSED");
    app.post("/api/v1/public/pages/scheduled-form/unlock")
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_CLOSED");

    app.travel(2.hours());
    app.get("/api/v1/public/pages/scheduled-form")
        .await
        .assert_ok()
        .assert_json_path("slug", "scheduled-form");
    app.travel(2.hours());
    app.get("/api/v1/public/pages/scheduled-form")
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_CLOSED");

    let malformed = create_published(
        &app,
        json!({ "title": "Malformed Schedule", "slug": "malformed-schedule" }),
    )
    .await;
    let malformed_id = Uuid::parse_str(malformed["asset"]["id"].as_str().expect("asset id")).expect("uuid");
    db::query!(
        "UPDATE asset_published_versions
         SET settings_snapshot = jsonb_set(settings_snapshot, ARRAY['start_at'], to_jsonb('invalid'::text))
         WHERE asset_id = {malformed_id} AND status = 'active'"
    )
    .update()
    .await?;
    app.get("/api/v1/public/pages/malformed-schedule")
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_CLOSED");

    Ok(())
}

#[laravel::test]
async fn public_page_uses_published_snapshot_and_old_slug_until_republish(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let published = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Published Title",
            "description": "Published Desc",
            "slug": "snapshot-v1",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Full Name", "required": true },
                    { "id": "f_note", "type": "paragraph", "label": "Note" }
                ]
            }
        }),
    )
    .await;
    let asset_id = published["asset"]["id"].as_str().expect("asset id").to_owned();

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "Draft Title",
            "description": "Draft Desc",
            "slug": "snapshot-v2",
            "fields": [
                { "id": "f_new", "type": "short", "label": "New Field", "required": true }
            ]
        }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 2);

    app.get("/api/v1/public/pages/snapshot-v1")
        .await
        .assert_ok()
        .assert_json_path("title", "Published Title")
        .assert_json_path("description", "Published Desc")
        .assert_json_path("slug", "snapshot-v1")
        .assert_json_path("version", 1)
        .assert_json_count_at("fields", 2)
        .assert_json_path("fields.0.id", "f_name")
        .assert_json_path("fields.0.label", "Full Name")
        .assert_json_path("fields.1.id", "f_note");
    app.get("/api/v1/public/pages/snapshot-v2")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    app.post("/api/v1/public/pages/snapshot-v1/submit")
        .json(json!({
            "answers": { "f_name": "Alice", "f_note": "Hello" }
        }))
        .await
        .assert_created();

    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");

    app.get("/api/v1/public/pages/snapshot-v1")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");
    app.get("/api/v1/public/pages/snapshot-v2")
        .await
        .assert_ok()
        .assert_json_path("title", "Draft Title")
        .assert_json_path("description", "Draft Desc")
        .assert_json_path("slug", "snapshot-v2")
        .assert_json_path("version", 2)
        .assert_json_count_at("fields", 1)
        .assert_json_path("fields.0.id", "f_new")
        .assert_json_path("fields.0.label", "New Field");

    app.post("/api/v1/public/pages/snapshot-v2/submit")
        .json(json!({ "answers": { "f_name": "Alice" } }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.f_new", |message: String| !message.is_empty());
    app.post("/api/v1/public/pages/snapshot-v2/submit")
        .json(json!({ "answers": { "f_new": "Bob" } }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn public_unlock_protected_page_returns_version_bound_token_and_grants_submit(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let published = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Protected Form",
            "slug": "protected-page",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Full Name", "required": true },
                    { "id": "f_secret", "type": "short", "label": "Secret", "sensitive": true }
                ],
                "settings": {
                    "protected": true,
                    "password": "secret-pass"
                }
            }
        }),
    )
    .await;
    let asset_id = published["asset"]["id"].as_str().expect("asset id").to_owned();

    let locked = app.get("/api/v1/public/pages/protected-page").await;
    locked
        .assert_ok()
        .assert_json_path("locked", true)
        .assert_json_path("version", 1)
        .assert_json_path("settings.protected", true)
        .assert_json_path("settings.password_set", true)
        .assert_json_missing_path("fields");
    assert!(!locked.text().contains("secret-pass"));
    assert!(!locked.text().contains("password_hash"));

    app.post("/api/v1/public/pages/protected-page/submit")
        .json(json!({ "answers": { "f_name": "Alice", "f_secret": "rahasia" } }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "PAGE_LOCKED");
    app.post("/api/v1/public/pages/protected-page/submit")
        .json(json!({
            "answers": { "f_name": "Alice", "f_secret": "rahasia" },
            "unlock_token": "v1.bad.token"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "PAGE_LOCKED");

    app.post("/api/v1/public/pages/protected-page/unlock")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    for body in [
        json!({ "password": "wrong-password" }),
        json!({ "password": "" }),
        json!({ "password": "   " }),
        json!({}),
    ] {
        app.post("/api/v1/public/pages/protected-page/unlock")
            .with_ip([203, 0, 113, 80])
            .json(body)
            .await
            .assert_forbidden()
            .assert_json_path("code", "INVALID_PASSWORD");
    }

    let unlocked = app
        .post("/api/v1/public/pages/protected-page/unlock")
        .with_ip([203, 0, 113, 80])
        .json(json!({ "password": "secret-pass" }))
        .await;
    unlocked
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("page.locked", false)
        .assert_json_path("page.settings.protected", true)
        .assert_json_path("page.settings.password_set", true)
        .assert_json_path("page.fields.0.id", "f_name")
        .assert_json_path("page.fields.1.id", "f_secret");
    let unlocked_json = unlocked.json();
    let token = unlocked_json["unlock_token"].as_str().expect("unlock token").to_owned();
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts.len(), 5, "unexpected unlock token format: {token}");
    assert_eq!(parts[0], "v1");
    assert_eq!(parts[1], asset_id.as_str());
    assert_eq!(parts[2], "1");
    let expiry = parts[3].parse::<i64>().expect("token expiry");
    assert!(expiry > laravel::now().timestamp().as_second());
    assert_eq!(parts[4].len(), 64);

    app.post("/api/v1/public/pages/protected-page/submit")
        .json(json!({
            "expected_version": 1,
            "answers": { "f_name": "Alice", "f_secret": "rahasia" },
            "unlock_token": token
        }))
        .await
        .assert_created()
        .assert_json_path("success", true);

    app.post("/api/v1/public/pages/protected-page/submit")
        .json(json!({
            "answers": { "f_name": "Alice", "f_secret": "rahasia" },
            "unlock_token": format!("{token}0")
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "PAGE_LOCKED");

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Protected Form V2" }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");

    app.post("/api/v1/public/pages/protected-page/submit")
        .json(json!({
            "answers": { "f_name": "Alice", "f_secret": "rahasia" },
            "unlock_token": token
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "PAGE_LOCKED");

    let refreshed = app
        .post("/api/v1/public/pages/protected-page/unlock")
        .with_ip([203, 0, 113, 81])
        .json(json!({ "password": "secret-pass" }))
        .await;
    refreshed.assert_ok().assert_json_path("page.version", 2);
    let refreshed_token = refreshed.json()["unlock_token"]
        .as_str()
        .expect("refreshed token")
        .to_owned();
    let refreshed_parts: Vec<&str> = refreshed_token.split('.').collect();
    assert_eq!(refreshed_parts.len(), 5);
    assert_eq!(refreshed_parts[2], "2");

    create_published(&app, json!({ "title": "Open Form", "slug": "open-page" })).await;
    app.post("/api/v1/public/pages/open-page/unlock")
        .with_ip([203, 0, 113, 82])
        .json(json!({ "password": "anything" }))
        .await
        .assert_ok()
        .assert_json_path("page.locked", false)
        .assert_json_path("page.fields.0.id", "f_name")
        .assert_json_path_where("unlock_token", |token: String| token.is_empty());

    Ok(())
}

#[laravel::test]
async fn public_unlock_is_rate_limited_per_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    create_published(
        &app,
        json!({
            "title": "Unlock Limit",
            "slug": "protected-limit",
            "initial_draft": {
                "settings": { "protected": true, "password": "right-pass" }
            }
        }),
    )
    .await;

    for _ in 0..5 {
        app.post("/api/v1/public/pages/protected-limit/unlock")
            .with_ip([203, 0, 113, 71])
            .json(json!({ "password": "wrong-pass" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "INVALID_PASSWORD");
    }

    app.post("/api/v1/public/pages/protected-limit/unlock")
        .with_ip([203, 0, 113, 71])
        .json(json!({ "password": "right-pass" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.post("/api/v1/public/pages/protected-limit/unlock")
        .with_ip([203, 0, 113, 72])
        .json(json!({ "password": "right-pass" }))
        .await
        .assert_ok()
        .assert_json_path("page.locked", false)
        .assert_json_path_where("unlock_token", |token: String| !token.is_empty());

    Ok(())
}

#[laravel::test]
async fn public_submit_is_rate_limited_per_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    create_published(
        &app,
        json!({
            "title": "Submit Limit",
            "slug": "submit-limit",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;

    for _ in 0..20 {
        app.post("/api/v1/public/pages/submit-limit/submit")
            .with_ip([203, 0, 113, 73])
            .json(json!({}))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path_where("field_errors.f_name", |message: String| !message.is_empty());
    }

    app.post("/api/v1/public/pages/submit-limit/submit")
        .with_ip([203, 0, 113, 73])
        .json(json!({}))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.post("/api/v1/public/pages/submit-limit/submit")
        .with_ip([203, 0, 113, 74])
        .json(json!({ "answers": { "f_name": "Ok" } }))
        .await
        .assert_created()
        .assert_json_path("success", true);

    app.assert_database_count("submissions", 1).await;

    Ok(())
}

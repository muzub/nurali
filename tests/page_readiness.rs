mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::page_readiness::{catalog_number_key, catalog_number_valid, validate_catalog_block};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_page_api, create_role, demo_id, principal, seed_demo, set_feature_enabled,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

async fn check(app: &Application, asset_id: &str, body: Value) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/assets/{asset_id}/readiness"))
        .token(DEMO_API_TOKEN)
        .json(body)
        .await
}

fn issue_codes(report: &Value) -> Vec<String> {
    report["issues"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["code"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[laravel::test]
async fn readiness_requires_auth_permission_identifier_revision_and_returns_stable_report(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_role(workspace_id, "readiness_viewer", "Readiness Viewer", &["responses"]).await?;
    let viewer = create_member(
        workspace_id,
        "readiness.viewer@example.test",
        "Rina Viewer",
        "readiness_viewer",
        &[prodi],
    )
    .await?;
    create_api_token(viewer.user.id, workspace_id, "readiness-viewer-token").await?;

    let created = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Readiness Page",
            "slug": "readiness-page",
            "initial_draft": {
                "fields": [{ "id": "nama", "type": "short", "label": "Nama" }]
            }
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let path = format!("/api/v1/assets/{asset_id}/readiness");

    // Fixture 001: unauthenticated is rejected by the API guard.
    app.post(&path)
        .json(json!({ "expectedRevision": 1 }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // Editor permission is required (responses-only member is forbidden).
    app.post(&path)
        .token("readiness-viewer-token")
        .json(json!({ "expectedRevision": 1 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Invalid identifier, malformed body and zero/missing revision (fixture 002).
    app.post("/api/v1/assets/not-a-uuid/readiness")
        .token(DEMO_API_TOKEN)
        .json(json!({ "expectedRevision": 1 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    check(&app, &Uuid::nil().to_string(), json!({ "expectedRevision": 1 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post(&path)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    check(&app, &asset_id, json!({}))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    check(&app, &asset_id, json!({ "expectedRevision": 0 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    check(&app, &asset_id, json!({ "expectedRevision": -2 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");

    // Stale revision (fixture 003).
    check(&app, &asset_id, json!({ "expectedRevision": 3 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");

    // Valid draft (fixture 004): both camelCase and snake_case inputs work.
    let report = check(&app, &asset_id, json!({ "expectedRevision": 1 })).await;
    report
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_path("status", "ready")
        .assert_json_path("issues", json!([]));
    let report_json = report.json();
    let fingerprint = report_json["fingerprint"].as_str().expect("fingerprint").to_owned();
    assert_eq!(fingerprint.len(), 64);
    assert!(
        fingerprint
            .chars()
            .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase())
    );
    assert!(report_json["checked_at"].is_string());
    let snake = check(&app, &asset_id, json!({ "expected_revision": 1 })).await;
    snake.assert_ok().assert_json_path("fingerprint", fingerprint.clone());
    // Fingerprint is stable across check time.
    app.travel_to(ts("2026-06-01T02:00:00Z"));
    let later = check(
        &app,
        &asset_id,
        json!({ "expectedRevision": 1, "fingerprint": fingerprint.clone() }),
    )
    .await;
    later
        .assert_ok()
        .assert_json_path("fingerprint", fingerprint.clone())
        .assert_json_path("status", "ready");
    // Nonempty supplied fingerprint mismatch conflicts.
    check(
        &app,
        &asset_id,
        json!({ "expectedRevision": 1, "fingerprint": "deadbeef" }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "REVISION_CONFLICT");

    Ok(())
}

#[laravel::test]
async fn readiness_reports_blockers_for_empty_invalid_protected_missing_dataset_disabled_feature_and_links(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    // Fixture 005: empty page is blocked with EMPTY_PAGE.
    let empty = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Empty Page",
            "slug": "readiness-empty",
            "initial_draft": { "fields": [] }
        }),
    )
    .await;
    let empty_id = empty["asset"]["id"].as_str().expect("empty id").to_owned();
    let empty_report = check(&app, &empty_id, json!({ "expectedRevision": 1 })).await;
    empty_report.assert_ok().assert_json_path("status", "blocked");
    let empty_json = empty_report.json();
    assert!(
        issue_codes(&empty_json).contains(&"EMPTY_PAGE".to_owned()),
        "report={empty_json}"
    );
    let empty_issue = empty_json["issues"]
        .as_array()
        .expect("issues")
        .iter()
        .find(|item| item["code"] == "EMPTY_PAGE")
        .expect("EMPTY_PAGE issue");
    assert_eq!(empty_issue["severity"], "blocker");
    assert!(!empty_issue["fix_target"].as_str().unwrap_or("").is_empty());

    // Heading-only page is still empty.
    let heading_only = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Heading Only",
            "slug": "readiness-heading-only",
            "initial_draft": {
                "fields": [{ "id": "judul", "type": "heading", "label": "Bagian" }]
            }
        }),
    )
    .await;
    let heading_id = heading_only["asset"]["id"].as_str().expect("heading id").to_owned();
    let heading_report = check(&app, &heading_id, json!({ "expectedRevision": 1 })).await;
    heading_report.assert_ok().assert_json_path("status", "blocked");
    assert!(issue_codes(&heading_report.json()).contains(&"EMPTY_PAGE".to_owned()));

    // Duplicate field IDs and invalid field types produce blockers (persisted directly).
    let issues_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Issue Page",
            "slug": "readiness-issues",
            "initial_draft": {
                "fields": [{ "id": "nama", "type": "short", "label": "Nama" }]
            }
        }),
    )
    .await;
    let issues_id = issues_page["asset"]["id"].as_str().expect("issues id").to_owned();
    let issues_uuid = Uuid::parse_str(&issues_id)?;
    let duplicate_fields =
        r#"[{"id":"nama","type":"short","label":"Nama"},{"id":"nama","type":"short","label":"Duplikat"}]"#;
    db::query!("UPDATE asset_drafts SET fields = {duplicate_fields}::jsonb WHERE asset_id = {issues_uuid}")
        .update()
        .await?;
    let duplicate_report = check(&app, &issues_id, json!({ "expectedRevision": 1 })).await;
    duplicate_report.assert_ok().assert_json_path("status", "blocked");
    let duplicate_json = duplicate_report.json();
    assert!(issue_codes(&duplicate_json).contains(&"DUPLICATE_FIELD_ID".to_owned()));
    assert!(!duplicate_json["fingerprint"].as_str().unwrap_or("").is_empty());

    let invalid_fields = r#"[{"id":"bad type","type":"unknown","label":""}]"#;
    db::query!("UPDATE asset_drafts SET fields = {invalid_fields}::jsonb WHERE asset_id = {issues_uuid}")
        .update()
        .await?;
    let invalid_report = check(&app, &issues_id, json!({ "expectedRevision": 1 })).await;
    invalid_report.assert_ok().assert_json_path("status", "blocked");
    let invalid_codes = issue_codes(&invalid_report.json());
    assert!(
        invalid_codes.contains(&"FIELD_INVALID".to_owned()),
        "codes={invalid_codes:?}"
    );

    // Protected without password + required sign-in without provider.
    let protected_fields = r#"[{"id":"nama","type":"short","label":"Nama"}]"#;
    let protected_settings = r#"{"protected":true,"require_ui_sign_in":true}"#;
    db::query!(
        "UPDATE asset_drafts SET fields = {protected_fields}::jsonb, settings = {protected_settings}::jsonb
         WHERE asset_id = {issues_uuid}"
    )
    .update()
    .await?;
    let protected_report = check(&app, &issues_id, json!({ "expectedRevision": 1 })).await;
    protected_report.assert_ok().assert_json_path("status", "blocked");
    let protected_codes = issue_codes(&protected_report.json());
    assert!(
        protected_codes.contains(&"PASSWORD_REQUIRED".to_owned()),
        "codes={protected_codes:?}"
    );
    assert!(
        protected_codes.contains(&"GOOGLE_AUTH_NOT_CONFIGURED".to_owned()),
        "codes={protected_codes:?}"
    );

    // Missing dataset/version binding.
    let master_id = laravel::str::uuid7();
    let dataset_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Dataset Page",
            "slug": "readiness-dataset",
            "initial_draft": {
                "fields": [{
                    "id": "mhs",
                    "type": "lookup",
                    "label": "Mahasiswa",
                    "master_id": master_id,
                    "master_version": 1,
                    "key_column": "nim",
                    "lookup_column": "nama"
                }]
            }
        }),
    )
    .await;
    let dataset_id = dataset_page["asset"]["id"]
        .as_str()
        .expect("dataset page id")
        .to_owned();
    let dataset_report = check(&app, &dataset_id, json!({ "expectedRevision": 1 })).await;
    dataset_report.assert_ok().assert_json_path("status", "blocked");
    let dataset_json = dataset_report.json();
    let dataset_issue = dataset_json["issues"]
        .as_array()
        .expect("issues")
        .iter()
        .find(|item| item["code"] == "MASTER_UNAVAILABLE")
        .expect("MASTER_UNAVAILABLE issue");
    assert_eq!(dataset_issue["field_id"], "mhs");
    assert_eq!(dataset_issue["resource_type"], "dataset");
    assert_eq!(dataset_issue["resource_id"], master_id.to_string());

    // Link readiness: valid link ready, protected-without-password and unsafe target blocked.
    let link_created = app
        .post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Readiness Link",
            "slug": "readiness-link",
            "initial_draft": {
                "link": { "target": "https://example.com/tujuan" }
            }
        }))
        .await;
    link_created.assert_created();
    let link_id = link_created.json()["asset"]["id"].as_str().expect("link id").to_owned();
    let link_report = check(&app, &link_id, json!({ "expectedRevision": 1 })).await;
    link_report.assert_ok().assert_json_path("status", "ready");
    let link_uuid = Uuid::parse_str(&link_id)?;
    let bad_link = r#"{"target":"javascript:alert(1)","fallback_url":"not a url","protected":true}"#;
    db::query!("UPDATE asset_drafts SET link = {bad_link}::jsonb WHERE asset_id = {link_uuid}")
        .update()
        .await?;
    let bad_link_report = check(&app, &link_id, json!({ "expectedRevision": 1 })).await;
    bad_link_report.assert_ok().assert_json_path("status", "blocked");
    let bad_link_codes = issue_codes(&bad_link_report.json());
    assert!(
        bad_link_codes.contains(&"LINK_TARGET_INVALID".to_owned()),
        "codes={bad_link_codes:?}"
    );
    assert!(
        bad_link_codes.contains(&"LINK_FALLBACK_INVALID".to_owned()),
        "codes={bad_link_codes:?}"
    );
    assert!(
        bad_link_codes.contains(&"PASSWORD_REQUIRED".to_owned()),
        "codes={bad_link_codes:?}"
    );

    // Disabled module becomes a FEATURE_DISABLED blocker on an otherwise valid draft.
    set_feature_enabled(workspace_id, "pages", false).await?;
    let disabled_report = check(&app, &dataset_id, json!({ "expectedRevision": 1 })).await;
    disabled_report.assert_ok().assert_json_path("status", "blocked");
    assert!(issue_codes(&disabled_report.json()).contains(&"FEATURE_DISABLED".to_owned()));

    // Catalog helpers (fixtures 007/008).
    assert_eq!(catalog_number_key("007"), "7");
    assert_eq!(catalog_number_key(" 000 "), "0");
    assert_eq!(catalog_number_key("12"), "12");
    assert!(catalog_number_valid("007"));
    assert!(catalog_number_valid("999"));
    assert!(!catalog_number_valid("1000"));
    assert!(!catalog_number_valid("12a"));
    assert!(!validate_catalog_block("1000"));
    assert!(validate_catalog_block("12"));
    assert!(validate_catalog_block(""));

    Ok(())
}

#[laravel::test]
async fn web_readiness_route_uses_session_permissions_and_revision_checks(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    create_role(
        workspace_id,
        "readiness_web_viewer",
        "Readiness Web Viewer",
        &["responses"],
    )
    .await?;
    let viewer = create_member(
        workspace_id,
        "readiness.web@example.test",
        "Web Viewer",
        "readiness_web_viewer",
        &[prodi],
    )
    .await?;
    let created = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Readiness Page",
            "slug": "web-readiness-page",
            "initial_draft": {
                "fields": [{ "id": "nama", "type": "short", "label": "Nama" }]
            }
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let path = format!("/pages/{asset_id}/readiness");

    let first = app
        .post(&path)
        .acting_as(&admin)
        .json(json!({ "expectedRevision": 1 }))
        .await;
    first
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("status", "ready")
        .assert_json_path("revision", 1)
        .assert_json_path("issues", json!([]));
    let fingerprint = first.json()["fingerprint"].as_str().expect("fingerprint").to_owned();
    app.post(&path)
        .acting_as(&admin)
        .json(json!({ "expectedRevision": 1, "fingerprint": fingerprint }))
        .await
        .assert_ok()
        .assert_json_path("status", "ready");
    app.post(&path)
        .acting_as(&admin)
        .json(json!({ "expectedRevision": 2 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");
    app.post(&path)
        .acting_as(&admin)
        .json(json!({ "expectedRevision": 0 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post(&path)
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post("/pages/not-a-uuid/readiness")
        .acting_as(&admin)
        .json(json!({ "expectedRevision": 1 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post(&path)
        .acting_as(&viewer)
        .json(json!({ "expectedRevision": 1 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn readiness_warns_when_whatsapp_channel_is_enabled_without_gateway(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let created = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "WhatsApp Readiness Page",
            "slug": "whatsapp-readiness-page",
            "initial_draft": {
                "fields": [{ "id": "nama", "type": "short", "label": "Nama" }],
                "settings": {}
            }
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();

    let baseline = check(&app, &asset_id, json!({ "expectedRevision": 1 })).await;
    baseline.assert_ok().assert_json_path("status", "ready");
    let baseline = baseline.json();
    assert!(!issue_codes(&baseline).contains(&"WHATSAPP_GATEWAY_MISSING".to_owned()));
    let baseline_fingerprint = baseline["fingerprint"].as_str().expect("fingerprint").to_owned();

    // Enabled WhatsApp channel without a gateway URL is a warning, not a blocker.
    db::query!(
        "INSERT INTO workspace_notification_settings (workspace_id, whatsapp_enabled, whatsapp_gateway_url, updated_at)
         VALUES ({workspace_id}, true, '', now())
         ON CONFLICT (workspace_id) DO UPDATE SET whatsapp_enabled = true, whatsapp_gateway_url = '', updated_at = now()"
    )
    .insert()
    .await?;
    let warned = check(&app, &asset_id, json!({ "expectedRevision": 1 })).await;
    warned
        .assert_ok()
        .assert_json_path("status", "ready")
        .assert_json_path("issues.0.code", "WHATSAPP_GATEWAY_MISSING")
        .assert_json_path("issues.0.severity", "warning")
        .assert_json_path("issues.0.fix_target", "settings");
    let warned = warned.json();
    assert_ne!(warned["fingerprint"], baseline_fingerprint.as_str());

    // Configuring the gateway clears the warning and restores the baseline fingerprint.
    db::query!(
        "UPDATE workspace_notification_settings
         SET whatsapp_gateway_url = 'https://gateway.example.test/send', updated_at = now()
         WHERE workspace_id = {workspace_id}"
    )
    .update()
    .await?;
    let resolved = check(&app, &asset_id, json!({ "expectedRevision": 1 })).await;
    resolved.assert_ok().assert_json_path("status", "ready");
    let resolved = resolved.json();
    assert!(!issue_codes(&resolved).contains(&"WHATSAPP_GATEWAY_MISSING".to_owned()));
    assert_eq!(resolved["fingerprint"], baseline_fingerprint.as_str());

    Ok(())
}

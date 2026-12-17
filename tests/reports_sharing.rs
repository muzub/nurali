mod support;

use std::collections::BTreeMap;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{
    approve_submission, create_api_token, create_member, create_page_api, create_published_page, create_role, demo_id,
    parse_csv, reject_submission, seed_demo, submit_public_page, zip_stored_entries,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

fn report_fields() -> Value {
    json!([
        { "id": "f_name", "type": "short", "label": "Full Name", "required": true },
        { "id": "f_emp", "type": "short", "label": "Employee ID" },
        { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
        { "id": "f_pin", "type": "pin", "label": "PIN" },
        {
            "id": "f_choice",
            "type": "choice",
            "label": "Category",
            "options": [
                { "id": "a", "label": "Alpha" },
                { "id": "b", "label": "Beta" }
            ]
        },
        {
            "id": "f_checks",
            "type": "checkboxes",
            "label": "Interests",
            "options": [
                { "id": "x", "label": "X" },
                { "id": "y", "label": "Y" }
            ]
        },
        { "id": "f_rating", "type": "rating", "label": "Score" },
        { "id": "f_number", "type": "number", "label": "Amount" },
        { "id": "f_terms", "type": "terms", "label": "Agree" },
        { "id": "f_note", "type": "paragraph", "label": "Note" },
        { "id": "f_head", "type": "heading", "label": "Section" },
        { "id": "f_md", "type": "markdown", "label": "Info" }
    ])
}

fn shared_report(enabled: bool, protected: bool, password: Option<&str>) -> Value {
    let mut settings = json!({
        "enabled": enabled,
        "id_scoped": false,
        "protected": protected,
        "visible_fields": [],
        "allow_export": true
    });
    if let Some(password) = password {
        settings["password"] = json!(password);
    }
    settings
}

fn report_page_body(title: &str, slug: &str, shared_report: Value) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": title,
        "description": "Shared report description",
        "slug": slug,
        "initial_draft": {
            "fields": report_fields(),
            "settings": {
                "shared_report": shared_report
            }
        }
    })
}

async fn create_report_page(app: &Application, title: &str, slug: &str, shared_report: Value) -> (String, String) {
    create_published_page(app, report_page_body(title, slug, shared_report)).await
}

fn submission_id(receipt: &Value) -> String {
    receipt["submission_id"].as_str().expect("submission id").to_owned()
}

fn receipt_number(receipt: &Value) -> String {
    receipt["receipt_number"].as_str().expect("receipt number").to_owned()
}

fn grant_path(asset_id: &str) -> String {
    format!("/api/v1/assets/{asset_id}/reports/grants")
}

async fn stored_shared_report_hash(asset_id: &str) -> laravel::Result<Option<String>> {
    let asset_uuid = Uuid::parse_str(asset_id).expect("asset uuid");
    let stored: Option<Option<String>> = db::query!(
        "SELECT settings->'shared_report'->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_uuid}"
    )
    .select_one_as()
    .await?;
    Ok(stored.flatten())
}

#[laravel::test]
async fn page_settings_shared_report_validation_password_retention_and_public_redaction(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Shared Settings",
            "slug": "shared-settings",
            "initial_draft": {
                "fields": report_fields(),
                "settings": {
                    "shared_report": {
                        "enabled": true,
                        "id_scoped": false,
                        "protected": true,
                        "password": "secret",
                        "visible_fields": ["f_name", "f_choice"],
                        "allow_export": true,
                        "start_at": "2026-01-01T00:00:00Z",
                        "end_at": "2026-12-31T00:00:00Z"
                    }
                }
            }
        }))
        .await;
    created.assert_created();
    let created_json = created.json();
    let asset_id = created_json["asset"]["id"].as_str().expect("asset id").to_owned();
    let shared = &created_json["draft"]["settings"]["shared_report"];
    assert_eq!(shared["enabled"], true);
    assert_eq!(shared["id_scoped"], false);
    assert_eq!(shared["protected"], true);
    assert_eq!(shared["password_set"], true);
    assert_eq!(shared["start_at"], "2026-01-01T00:00:00Z");
    assert_eq!(shared["end_at"], "2026-12-31T00:00:00Z");
    assert_eq!(shared["visible_fields"], json!(["f_name", "f_choice"]));
    assert_eq!(shared["allow_export"], true);
    assert!(shared.get("password").is_none());
    assert!(shared.get("password_hash").is_none());
    let created_text = created.text();
    assert!(!created_text.contains("password_hash"));
    assert!(!created_text.contains("secret"));

    let stored_hash = stored_shared_report_hash(&asset_id).await?.expect("shared report hash");
    assert_ne!(stored_hash, "secret");
    assert!(!stored_hash.is_empty());

    let fetched = app.get(format!("/api/v1/pages/{asset_id}")).token(DEMO_API_TOKEN).await;
    fetched
        .assert_ok()
        .assert_json_path("draft.settings.shared_report.password_set", true);
    assert!(!fetched.text().contains("password_hash"));
    assert!(!fetched.text().contains("secret"));

    let kept = app
        .put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": {
                "shared_report": {
                    "enabled": true,
                    "id_scoped": false,
                    "protected": true,
                    "visible_fields": ["f_choice", "f_name"],
                    "allow_export": false
                }
            }
        }))
        .await;
    kept.assert_ok()
        .assert_json_path("draft.settings.shared_report.password_set", true)
        .assert_json_path("draft.settings.shared_report.allow_export", false)
        .assert_json_path("draft.settings.shared_report.visible_fields.0", "f_choice");
    assert_eq!(
        stored_shared_report_hash(&asset_id).await?,
        Some(stored_hash.clone()),
        "omitting password keeps the stored hash"
    );

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Missing Shared Password",
            "initial_draft": {
                "fields": report_fields(),
                "settings": { "shared_report": { "enabled": true, "protected": true } }
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "field_errors.shared_report",
            "Shared report password is required when protection is enabled.",
        );

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Short Shared Password",
            "initial_draft": {
                "fields": report_fields(),
                "settings": { "shared_report": { "enabled": true, "protected": true, "password": "abc" } }
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "field_errors.shared_report",
            "Shared report password must be at least 4 characters.",
        );

    for visible_fields in [json!(["f_missing"]), json!(["f_name", "f_name"])] {
        app.put(format!("/api/v1/pages/{asset_id}/draft"))
            .token(DEMO_API_TOKEN)
            .json(json!({
                "expected_revision": 2,
                "settings": { "shared_report": { "visible_fields": visible_fields } }
            }))
            .await
            .assert_unprocessable()
            .assert_json_path(
                "field_errors.shared_report",
                "Shared report visible fields are invalid.",
            );
    }

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": { "shared_report": { "start_at": "not-a-timestamp" } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "field_errors.shared_report",
            "Shared report schedule must be a valid RFC3339 timestamp.",
        );

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": {
                "shared_report": {
                    "start_at": "2026-12-31T00:00:00Z",
                    "end_at": "2026-01-01T00:00:00Z"
                }
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.shared_report", "Shared report start must be before end.");

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": { "shared_report": { "start_at": null, "end_at": "" } }
        }))
        .await
        .assert_ok()
        .assert_json_missing_path("draft.settings.shared_report.start_at")
        .assert_json_missing_path("draft.settings.shared_report.end_at");

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 3,
            "settings": { "shared_report": { "protected": false } }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.settings.shared_report.enabled", true)
        .assert_json_path("draft.settings.shared_report.protected", false)
        .assert_json_path("draft.settings.shared_report.password_set", false);
    assert_eq!(stored_shared_report_hash(&asset_id).await?, None);

    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published.assert_ok();
    let slug = published.json()["asset"]["slug"].as_str().expect("slug").to_owned();

    let public_page = app.get(format!("/api/v1/public/pages/{slug}")).await;
    public_page
        .assert_ok()
        .assert_json_missing_path("settings.shared_report")
        .assert_json_missing_path("shared_report");
    let public_text = public_page.text();
    assert!(!public_text.contains("shared_report"));
    assert!(!public_text.contains("password_hash"));
    assert!(!public_text.contains("secret"));

    Ok(())
}

#[laravel::test]
async fn shared_report_meta_and_projection_apply_visibility_redaction_metrics_and_status_rules(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_report_page(
        &app,
        "Projection Report",
        "projection-report",
        json!({
            "enabled": true,
            "id_scoped": false,
            "protected": false,
            "visible_fields": [
                "f_name",
                "f_choice",
                "f_checks",
                "f_rating",
                "f_number",
                "f_terms",
                "f_email",
                "f_pin"
            ],
            "allow_export": true
        }),
    )
    .await;

    let receipt_a = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Alice",
            "f_emp": "EMP-1",
            "f_email": "alice@example.com",
            "f_pin": "1234",
            "f_choice": "a",
            "f_checks": ["x", "y"],
            "f_rating": 4,
            "f_number": "2",
            "f_terms": true,
            "f_note": "secret note"
        }),
    )
    .await;
    let receipt_b = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Bob",
            "f_emp": "EMP-2",
            "f_choice": "b",
            "f_checks": ["x"],
            "f_rating": 5,
            "f_number": "3"
        }),
    )
    .await;
    let receipt_c = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Cara",
            "f_emp": "EMP-3",
            "f_choice": "a",
            "f_checks": ["y"],
            "f_rating": 4,
            "f_number": "2"
        }),
    )
    .await;
    let receipt_d = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Dan",
            "f_emp": "EMP-4",
            "f_choice": "b",
            "f_checks": ["x"],
            "f_rating": 5,
            "f_number": "3"
        }),
    )
    .await;

    reject_submission(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id(&receipt_b),
        "Not eligible",
    )
    .await;

    let sub_c = Uuid::parse_str(&submission_id(&receipt_c)).expect("submission c uuid");
    let answers_text: Option<String> =
        db::query!("SELECT answers::text AS answers FROM submissions WHERE id = {sub_c}")
            .scalar::<String>()
            .await?;
    let mut answers: BTreeMap<String, Value> =
        serde_json::from_str(&answers_text.expect("submission c answers")).expect("answers json");
    answers.get_mut("f_number").expect("number answer")["value"] = json!("invalid");
    let answers_value = serde_json::to_value(&answers).expect("answers value");
    db::query!("UPDATE submissions SET answers = {answers_value} WHERE id = {sub_c}")
        .update()
        .await?;

    app.patch(format!(
        "/api/v1/assets/{asset_id}/submissions/{}/status",
        submission_id(&receipt_d)
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({
        "action": "start",
        "expected_revision": 1,
        "reason": "private review note"
    }))
    .await
    .assert_ok();

    let meta = app.get(format!("/api/v1/public/reports/{slug}/meta")).await;
    meta.assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("asset_id", asset_id.as_str())
        .assert_json_path("title", "Projection Report")
        .assert_json_path("description", "Shared report description")
        .assert_json_path("slug", slug.as_str())
        .assert_json_path("settings.enabled", true)
        .assert_json_path("settings.id_scoped", false)
        .assert_json_path("settings.protected", false)
        .assert_json_path("settings.visible_fields.0", "f_name")
        .assert_json_path("settings.allow_export", true)
        .assert_json_missing_path("settings.password_set")
        .assert_json_missing_path("settings.password")
        .assert_json_missing_path("records")
        .assert_json_missing_path("metrics");

    let data = app.get(format!("/api/v1/public/reports/{slug}")).await;
    data.assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("report.asset_id", asset_id.as_str())
        .assert_json_path("report.title", "Projection Report")
        .assert_json_path("report.slug", slug.as_str())
        .assert_json_path("report.total_submissions", 3)
        .assert_json_path("report.settings.enabled", true)
        .assert_json_path("report.settings.password_set", false)
        .assert_json_count_at("report.records", 3)
        .assert_json_path("report.metrics.f_name.total_answers", 3)
        .assert_json_path("report.metrics.f_name.label", "Full Name")
        .assert_json_path("report.metrics.f_name.type", "short")
        .assert_json_missing_path("report.metrics.f_name.option_counts")
        .assert_json_missing_path("report.metrics.f_name.rating_average")
        .assert_json_path("report.metrics.f_choice.total_answers", 3)
        .assert_json_path("report.metrics.f_choice.option_counts.a", 2)
        .assert_json_path("report.metrics.f_choice.option_counts.b", 1)
        .assert_json_path("report.metrics.f_checks.total_answers", 3)
        .assert_json_path("report.metrics.f_checks.option_counts.x", 2)
        .assert_json_path("report.metrics.f_checks.option_counts.y", 2)
        .assert_json_path("report.metrics.f_rating.total_answers", 3)
        .assert_json_path("report.metrics.f_rating.rating_average", 4.3)
        .assert_json_path("report.metrics.f_number.total_answers", 3)
        .assert_json_path("report.metrics.f_number.rating_average", 2.5)
        .assert_json_path("report.metrics.f_terms.total_answers", 1)
        .assert_json_missing_path("report.metrics.f_email")
        .assert_json_missing_path("report.metrics.f_pin")
        .assert_json_missing_path("report.metrics.f_note");
    let data_text = data.text();
    assert!(!data_text.contains("alice@example.com"));
    assert!(!data_text.contains("secret note"));
    assert!(!data_text.contains("private review note"));
    assert!(!data_text.contains("password_hash"));
    assert!(!data_text.contains("1234"));

    let payload = data.json();
    let records = payload["report"]["records"].as_array().expect("records array");
    let record_a = records
        .iter()
        .find(|record| record["receipt"] == receipt_number(&receipt_a))
        .expect("record a");
    let record_c = records
        .iter()
        .find(|record| record["receipt"] == receipt_number(&receipt_c))
        .expect("record c");
    assert!(
        !records
            .iter()
            .any(|record| record["receipt"] == receipt_number(&receipt_b)),
        "rejected submission is skipped"
    );
    assert_eq!(
        record_a["id"].as_str().expect("short id"),
        &submission_id(&receipt_a)[..8]
    );
    assert_eq!(record_a["answers"]["f_name"], "Alice");
    assert_eq!(record_a["answers"]["f_choice"], "a");
    assert_eq!(record_a["answers"]["f_checks"], "x, y");
    assert_eq!(record_a["answers"]["f_rating"], "4");
    assert_eq!(record_a["answers"]["f_number"], "2");
    assert_eq!(record_a["answers"]["f_terms"], "Ya");
    assert!(record_a["answers"].get("f_email").is_none());
    assert!(record_a["answers"].get("f_pin").is_none());
    assert!(record_a["answers"].get("f_note").is_none());
    assert!(record_a["answers"].get("f_emp").is_none());
    assert!(record_c["answers"].get("f_number").is_some());
    assert!(record_a["submitted_at"].as_str().is_some());

    let (_, disabled_slug) = create_report_page(
        &app,
        "Disabled Report",
        "disabled-report",
        shared_report(false, false, None),
    )
    .await;
    app.get(format!("/api/v1/public/reports/{disabled_slug}/meta"))
        .await
        .assert_not_found()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("code", "REPORT_DISABLED")
        .assert_json_path("message", "Shared report is not available");
    app.get(format!("/api/v1/public/reports/{disabled_slug}"))
        .await
        .assert_not_found()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("code", "REPORT_DISABLED")
        .assert_json_path("message", "Shared report is not enabled for this asset");
    app.get("/api/v1/public/reports/unknown-report")
        .await
        .assert_not_found()
        .assert_json_path("code", "REPORT_DISABLED");

    let (_, approval_slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Approval Report",
            "slug": "approval-report",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Full Name", "required": true }
                ],
                "settings": {
                    "approval": true,
                    "shared_report": {
                        "enabled": true,
                        "id_scoped": false,
                        "protected": false,
                        "visible_fields": [],
                        "allow_export": true
                    }
                }
            }
        }),
    )
    .await;
    let pending = submit_public_page(&app, &approval_slug, json!({ "f_name": "Pending" })).await;
    let approved = submit_public_page(&app, &approval_slug, json!({ "f_name": "Approved" })).await;
    let rejected = submit_public_page(&app, &approval_slug, json!({ "f_name": "Rejected" })).await;
    let unknown = submit_public_page(&app, &approval_slug, json!({ "f_name": "Unknown" })).await;
    let approval_asset_id = app.get("/api/v1/pages").token(DEMO_API_TOKEN).await.json()["pages"]
        .as_array()
        .expect("pages")
        .iter()
        .find(|page| page["slug"] == "approval-report")
        .and_then(|page| page["id"].as_str())
        .expect("approval asset id")
        .to_owned();
    approve_submission(&app, DEMO_API_TOKEN, &approval_asset_id, &submission_id(&approved)).await;
    reject_submission(
        &app,
        DEMO_API_TOKEN,
        &approval_asset_id,
        &submission_id(&rejected),
        "Rejected",
    )
    .await;
    let unknown_uuid = Uuid::parse_str(&submission_id(&unknown)).expect("unknown uuid");
    db::query!("UPDATE submissions SET status = 'archived' WHERE id = {unknown_uuid}")
        .update()
        .await?;

    let approval_data = app.get(format!("/api/v1/public/reports/{approval_slug}")).await;
    approval_data
        .assert_ok()
        .assert_json_path("report.total_submissions", 2);
    let approval_records = approval_data.json()["report"]["records"]
        .as_array()
        .expect("approval records")
        .clone();
    let receipts: Vec<&str> = approval_records
        .iter()
        .filter_map(|record| record["receipt"].as_str())
        .collect();
    assert!(receipts.contains(&receipt_number(&pending).as_str()));
    assert!(receipts.contains(&receipt_number(&approved).as_str()));
    assert!(!receipts.contains(&receipt_number(&rejected).as_str()));
    assert!(!receipts.contains(&receipt_number(&unknown).as_str()));

    Ok(())
}

#[laravel::test]
async fn shared_report_projection_redacts_historical_sensitive_and_pin_answers(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Historical Report",
            "slug": "historical-report",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true },
                    { "id": "f_secret", "type": "short", "label": "Secret", "sensitive": true },
                    { "id": "f_pin", "type": "pin", "label": "PIN" },
                    { "id": "f_keep", "type": "short", "label": "Keep" }
                ],
                "settings": {
                    "shared_report": { "enabled": false }
                }
            }
        }),
    )
    .await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let published_v1 = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published_v1.assert_ok();
    let slug = published_v1.json()["asset"]["slug"].as_str().expect("slug").to_owned();

    let receipt_old = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Old",
            "f_secret": "hidden",
            "f_pin": "1234",
            "f_keep": "old-keep"
        }),
    )
    .await;

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "fields": [
                { "id": "f_name", "type": "short", "label": "Name", "required": true },
                { "id": "f_secret", "type": "short", "label": "Secret" },
                { "id": "f_pin", "type": "short", "label": "PIN" },
                { "id": "f_keep", "type": "short", "label": "Keep" },
                { "id": "f_cur_sensitive", "type": "short", "label": "Current Secret", "sensitive": true },
                { "id": "f_cur_pin", "type": "pin", "label": "Current PIN" }
            ],
            "settings": {
                "shared_report": {
                    "enabled": true,
                    "id_scoped": false,
                    "protected": false,
                    "visible_fields": [
                        "f_name",
                        "f_secret",
                        "f_pin",
                        "f_keep",
                        "f_cur_sensitive",
                        "f_cur_pin"
                    ],
                    "allow_export": true
                }
            }
        }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let receipt_new = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "New",
            "f_secret": "shown",
            "f_pin": "4321",
            "f_keep": "new-keep",
            "f_cur_sensitive": "top-secret",
            "f_cur_pin": "9999"
        }),
    )
    .await;

    let response = app.get(format!("/api/v1/public/reports/{slug}")).await;
    response
        .assert_ok()
        .assert_json_path("report.total_submissions", 2)
        .assert_json_missing_path("report.metrics.f_cur_sensitive")
        .assert_json_missing_path("report.metrics.f_cur_pin")
        .assert_json_path("report.metrics.f_secret.total_answers", 1)
        .assert_json_path("report.metrics.f_pin.total_answers", 1);
    let text = response.text();
    assert!(!text.contains("hidden"));
    assert!(!text.contains("top-secret"));
    let payload = response.json();
    let records = payload["report"]["records"].as_array().expect("records");
    let old = records
        .iter()
        .find(|record| record["receipt"] == receipt_number(&receipt_old))
        .expect("old record");
    let new = records
        .iter()
        .find(|record| record["receipt"] == receipt_number(&receipt_new))
        .expect("new record");
    assert_eq!(old["answers"]["f_name"], "Old");
    assert_eq!(old["answers"]["f_keep"], "old-keep");
    assert!(old["answers"].get("f_secret").is_none());
    assert!(old["answers"].get("f_pin").is_none());
    assert_eq!(new["answers"]["f_secret"], "shown");
    assert_eq!(new["answers"]["f_pin"], "4321");
    assert!(new["answers"].get("f_cur_sensitive").is_none());
    assert!(new["answers"].get("f_cur_pin").is_none());

    Ok(())
}

#[laravel::test]
async fn shared_report_password_unlock_and_error_contracts(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (_, slug) = create_report_page(
        &app,
        "Protected Report",
        "protected-report",
        shared_report(true, true, Some("secret")),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Alice" })).await;

    app.get(format!("/api/v1/public/reports/{slug}"))
        .await
        .assert_unauthorized()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("code", "PASSWORD_REQUIRED")
        .assert_json_path("message", "This report is password protected");
    app.get(format!("/api/v1/public/reports/{slug}?password=wrong"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_PASSWORD")
        .assert_json_path("message", "Incorrect password");
    app.get(format!("/api/v1/public/reports/{slug}?password=secret"))
        .await
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("report.total_submissions", 1);

    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Invalid JSON payload");

    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({}))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED")
        .assert_json_path("message", "Password is required to unlock this report");

    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "wrong" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_PASSWORD");

    let unlocked = app
        .post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "secret" }))
        .await;
    unlocked
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("report.total_submissions", 1)
        .assert_json_missing_path("grant");

    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(r#"{"password":null}"#)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    Ok(())
}

#[laravel::test]
async fn shared_report_password_rate_limit_counts_unlock_and_password_get(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-03-01T10:00:00Z"));
    let (_, slug) = create_report_page(
        &app,
        "Rate Limited Report",
        "rate-limited-report",
        shared_report(true, true, Some("secret")),
    )
    .await;

    for _ in 0..10 {
        app.post(format!("/api/v1/public/reports/{slug}/unlock"))
            .json(json!({ "password": "wrong" }))
            .await
            .assert_unauthorized()
            .assert_json_path("code", "INVALID_PASSWORD");
    }
    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "wrong" }))
        .await
        .assert_too_many_requests()
        .assert_header("retry-after", "60")
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("code", "RATE_LIMITED");

    app.travel_to(ts("2026-03-01T10:01:01Z"));
    for _ in 0..9 {
        app.get(format!("/api/v1/public/reports/{slug}?password=wrong"))
            .await
            .assert_unauthorized()
            .assert_json_path("code", "INVALID_PASSWORD");
    }
    app.get(format!("/api/v1/public/reports/{slug}?password=secret"))
        .await
        .assert_ok();
    app.get(format!("/api/v1/public/reports/{slug}?password=secret"))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");
    app.get(format!("/api/v1/public/reports/{slug}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED");

    Ok(())
}

#[laravel::test]
async fn shared_report_schedule_bounds_are_enforced_and_invalid_bounds_are_ignored(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-05-31T23:59:59Z"));
    let (asset_id, slug) = create_report_page(
        &app,
        "Scheduled Report",
        "scheduled-report",
        json!({
            "enabled": true,
            "id_scoped": false,
            "protected": false,
            "visible_fields": [],
            "allow_export": true,
            "start_at": "2026-06-01T00:00:00Z",
            "end_at": "2026-06-01T12:00:00Z"
        }),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Alice" })).await;

    app.get(format!("/api/v1/public/reports/{slug}"))
        .await
        .assert_forbidden()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("code", "SCHEDULE_RESTRICTED")
        .assert_json_path(
            "message",
            "This report is currently not accessible according to its schedule",
        );
    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_RESTRICTED");
    app.post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": "csv" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_RESTRICTED");

    app.travel_to(ts("2026-06-01T00:00:00Z"));
    app.get(format!("/api/v1/public/reports/{slug}")).await.assert_ok();
    app.travel_to(ts("2026-06-01T12:00:00Z"));
    app.get(format!("/api/v1/public/reports/{slug}")).await.assert_ok();
    app.post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": "csv" }))
        .await
        .assert_ok();
    app.travel_to(ts("2026-06-01T12:00:01Z"));
    app.get(format!("/api/v1/public/reports/{slug}"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "SCHEDULE_RESTRICTED");

    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");
    let settings_text: Option<String> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_uuid} AND status = 'active'"
    )
    .scalar::<String>()
    .await?;
    let mut settings: Value = serde_json::from_str(&settings_text.expect("settings snapshot")).expect("settings json");
    settings["shared_report"]["start_at"] = json!("not-a-timestamp");
    settings["shared_report"]["end_at"] = Value::Null;
    db::query!(
        "UPDATE asset_published_versions SET settings_snapshot = {settings}
         WHERE asset_id = {asset_uuid} AND status = 'active'"
    )
    .update()
    .await?;
    app.get(format!("/api/v1/public/reports/{slug}")).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn shared_report_id_scoped_identity_grants_headers_and_expiry(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-04-01T10:00:00Z"));
    let (_, slug) = create_report_page(
        &app,
        "Identity Report",
        "identity-report",
        json!({
            "enabled": true,
            "id_scoped": true,
            "protected": true,
            "password": "pw12",
            "visible_fields": [],
            "allow_export": true
        }),
    )
    .await;

    let alice = submit_public_page(&app, &slug, json!({ "f_name": "Alice", "f_emp": "EMP-1" })).await;
    let bob = submit_public_page(&app, &slug, json!({ "f_name": "Bob", "f_emp": "EMP-2" })).await;
    let _carol = submit_public_page(&app, &slug, json!({ "f_name": "Carol", "f_emp": "EMP-3" })).await;
    let _cara = submit_public_page(&app, &slug, json!({ "f_name": "Cara", "f_emp": "EMP-3" })).await;

    app.get(format!("/api/v1/public/reports/{slug}?password=pw12"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "GRANT_REQUIRED");
    app.get(format!("/api/v1/public/reports/{slug}?password=pw12&grant=bogus"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "GRANT_INVALID");
    app.get(format!("/api/v1/public/reports/{slug}?grant=bogus"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED");

    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "pw12", "identity": "emp-999" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_REPORT_IDENTITY");
    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "pw12", "identity": "" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_REPORT_IDENTITY");
    app.post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "pw12", "identity": "emp-3" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_REPORT_IDENTITY");

    let unlocked = app
        .post(format!("/api/v1/public/reports/{slug}/unlock"))
        .json(json!({ "password": "pw12", "identity": "  EMP-2  " }))
        .await;
    unlocked
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("report.total_submissions", 1)
        .assert_json_count_at("report.records", 1);
    let payload = unlocked.json();
    let token = payload["grant"].as_str().expect("grant token").to_owned();
    assert_eq!(token.len(), 43);
    assert!(
        token
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
    );
    assert_eq!(payload["report"]["records"][0]["receipt"], receipt_number(&bob));
    assert_eq!(payload["report"]["records"][0]["answers"]["f_name"], "Bob");
    assert_eq!(payload["report"]["records"][0]["answers"]["f_emp"], "EMP-2");
    assert!(payload["report"]["records"][0]["receipt"] != receipt_number(&alice));

    app.get(format!("/api/v1/public/reports/{slug}?password=pw12&grant={token}"))
        .await
        .assert_ok()
        .assert_json_path("report.total_submissions", 1)
        .assert_json_path("report.records.0.receipt", receipt_number(&bob).as_str());

    app.get(format!("/api/v1/public/reports/{slug}?password=pw12"))
        .header("x-report-grant", &token)
        .await
        .assert_ok()
        .assert_json_path("report.total_submissions", 1);

    let exported = app
        .post(format!("/api/v1/public/reports/{slug}/export"))
        .header("x-report-grant", &token)
        .json(json!({ "password": "pw12", "format": "csv" }))
        .await;
    exported
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8");
    let rows = parse_csv(&exported.text());
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1][0], receipt_number(&bob));

    app.travel_to(ts("2026-04-01T10:14:59Z"));
    app.get(format!("/api/v1/public/reports/{slug}?password=pw12&grant={token}"))
        .await
        .assert_ok();
    app.travel_to(ts("2026-04-01T10:15:00Z"));
    app.get(format!("/api/v1/public/reports/{slug}?password=pw12&grant={token}"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "GRANT_INVALID");

    Ok(())
}

#[laravel::test]
async fn staff_report_grants_permissions_ttl_persistence_and_revocation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-05-10T08:00:00Z"));

    let (asset_id, slug) = create_report_page(
        &app,
        "Granted Report",
        "granted-report",
        json!({
            "enabled": true,
            "id_scoped": true,
            "protected": false,
            "visible_fields": [],
            "allow_export": true
        }),
    )
    .await;
    let alice = submit_public_page(&app, &slug, json!({ "f_name": "Alice", "f_emp": "EMP-1" })).await;
    let _bob = submit_public_page(&app, &slug, json!({ "f_name": "Bob", "f_emp": "EMP-2" })).await;
    let alice_submission = submission_id(&alice);

    let (other_asset_id, other_slug) =
        create_report_page(&app, "Other Report", "other-report", shared_report(false, false, None)).await;
    let other_receipt = submit_public_page(&app, &other_slug, json!({ "f_name": "Other" })).await;
    let other_submission = submission_id(&other_receipt);

    let draft_asset = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Draft Grant Page" }),
    )
    .await;
    let draft_asset_id = draft_asset["asset"]["id"].as_str().expect("draft id").to_owned();

    let (non_scoped_asset_id, non_scoped_slug) = create_report_page(
        &app,
        "Non Scoped Report",
        "non-scoped-report",
        json!({
            "enabled": true,
            "id_scoped": false,
            "protected": false,
            "visible_fields": [],
            "allow_export": true
        }),
    )
    .await;
    let non_scoped_receipt = submit_public_page(&app, &non_scoped_slug, json!({ "f_name": "Nina" })).await;

    app.post(grant_path(&asset_id))
        .json(json!({ "submissionId": alice_submission }))
        .await
        .assert_unauthorized();
    app.delete(format!("{}/{}", grant_path(&asset_id), laravel::str::uuid7()))
        .await
        .assert_unauthorized();

    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    create_role(
        workspace_id,
        "sharing_no_responses",
        "Sharing No Responses",
        &["create"],
    )
    .await?;
    let no_responses = create_member(
        workspace_id,
        "sharing.noresponses@nuralink.test",
        "Sharing No Responses",
        "sharing_no_responses",
        &[prodi],
    )
    .await?;
    create_api_token(no_responses.user.id, workspace_id, "sharing-no-responses-token").await?;
    create_role(workspace_id, "sharing_responses", "Sharing Responses", &["responses"]).await?;
    let wrong_project = create_member(
        workspace_id,
        "sharing.wrongproject@nuralink.test",
        "Sharing Wrong Project",
        "sharing_responses",
        &[kemahasiswaan],
    )
    .await?;
    create_api_token(wrong_project.user.id, workspace_id, "sharing-wrong-project-token").await?;

    app.post(grant_path(&asset_id))
        .token("sharing-no-responses-token")
        .json(json!({ "submissionId": alice_submission }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!("{}/{}", grant_path(&asset_id), laravel::str::uuid7()))
        .token("sharing-no-responses-token")
        .await
        .assert_forbidden();
    app.post(grant_path(&asset_id))
        .token("sharing-wrong-project-token")
        .json(json!({ "submissionId": alice_submission }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let created = app
        .post(grant_path(&asset_id))
        .token(DEMO_API_TOKEN)
        .json(json!({ "submissionId": alice_submission, "expiresInMinutes": 60 }))
        .await;
    created
        .assert_created()
        .assert_json_path("grant.workspace_id", DEMO_WORKSPACE_ID)
        .assert_json_path("grant.project_id", DEMO_PROJECT_PRODI_ID)
        .assert_json_path("grant.asset_id", asset_id.as_str())
        .assert_json_path("grant.submission_id", alice_submission.as_str())
        .assert_json_missing_path("grant.revoked_at")
        .assert_json_missing_path("grant.token_hash");
    let created_json = created.json();
    let created_text = created.text();
    assert!(!created_text.contains("token_hash"));
    let token = created_json["token"].as_str().expect("grant token").to_owned();
    assert_eq!(token.len(), 43);
    assert!(!token.contains('='));
    assert!(
        token
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
    );
    let grant_id = created_json["grant"]["id"].as_str().expect("grant id").to_owned();
    let created_at = ts(created_json["grant"]["created_at"].as_str().expect("created_at"));
    let expires_at = ts(created_json["grant"]["expires_at"].as_str().expect("expires_at"));
    assert_eq!(expires_at.as_second() - created_at.as_second(), 3600);

    let grant_uuid = Uuid::parse_str(&grant_id).expect("grant uuid");
    let stored_hash: Option<String> = db::query!("SELECT token_hash FROM report_grants WHERE id = {grant_uuid}")
        .scalar::<String>()
        .await?;
    let expected_hash = hex::encode(Sha256::digest(token.as_bytes()));
    assert_eq!(stored_hash.as_deref(), Some(expected_hash.as_str()));
    assert_ne!(stored_hash.as_deref(), Some(token.as_str()));

    app.get(format!("/api/v1/public/reports/{slug}?grant={token}"))
        .await
        .assert_ok()
        .assert_json_path("report.total_submissions", 1)
        .assert_json_path("report.records.0.receipt", receipt_number(&alice).as_str());

    for body in [
        json!({}),
        json!({ "submissionId": "" }),
        json!({ "submissionId": "not-a-uuid" }),
        json!({ "submissionId": "00000000-0000-0000-0000-000000000000" }),
    ] {
        app.post(grant_path(&asset_id))
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BODY")
            .assert_json_path("message", "submissionId is required");
    }
    app.post(grant_path(&asset_id))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Invalid JSON payload");
    app.post(grant_path(&asset_id))
        .token(DEMO_API_TOKEN)
        .json(json!({ "submissionId": alice_submission, "expiresInMinutes": "sixty" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.post(grant_path(&asset_id))
        .token(DEMO_API_TOKEN)
        .json(json!({ "submissionId": other_submission }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "GRANT_INVALID")
        .assert_json_path("message", "The submission is not eligible for this report");
    app.post(grant_path(&asset_id))
        .token(DEMO_API_TOKEN)
        .json(json!({ "submissionId": laravel::str::uuid7() }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "GRANT_INVALID");

    for (asset, submission) in [
        (&other_asset_id, other_submission.as_str()),
        (&draft_asset_id, alice_submission.as_str()),
        (&non_scoped_asset_id, submission_id(&non_scoped_receipt).as_str()),
    ] {
        app.post(grant_path(asset))
            .token(DEMO_API_TOKEN)
            .json(json!({ "submissionId": submission }))
            .await
            .assert_status(409)
            .assert_json_path("code", "REPORT_NOT_PUBLISHED")
            .assert_json_path("message", "The asset must have a published ID-scoped report");
    }

    let missing_asset = laravel::str::uuid7();
    app.post(grant_path(&missing_asset.to_string()))
        .token(DEMO_API_TOKEN)
        .json(json!({ "submissionId": alice_submission }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post(grant_path("not-a-uuid"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "submissionId": alice_submission }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid asset UUID");

    for (minutes, expected_ttl) in [
        (json!(2000), 86_400i64),
        (json!(0), 900),
        (json!(-5), 900),
        (Value::Null, 900),
    ] {
        let mut body = json!({ "submissionId": alice_submission });
        if !minutes.is_null() {
            body["expiresInMinutes"] = minutes;
        }
        let response = app.post(grant_path(&asset_id)).token(DEMO_API_TOKEN).json(body).await;
        response.assert_created();
        let payload = response.json();
        let created = ts(payload["grant"]["created_at"].as_str().expect("created_at"));
        let expires = ts(payload["grant"]["expires_at"].as_str().expect("expires_at"));
        assert_eq!(expires.as_second() - created.as_second(), expected_ttl);
    }

    app.delete(format!("/api/v1/assets/not-a-uuid/reports/grants/{grant_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid asset UUID");
    app.delete(format!("{}/not-a-uuid", grant_path(&asset_id)))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid grant UUID");
    app.delete(format!("{}/{}", grant_path(&asset_id), laravel::str::uuid7()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "Report grant not found");
    app.delete(format!("{}/{}", grant_path(&other_asset_id), grant_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.delete(format!("{}/{}", grant_path(&asset_id), grant_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();
    app.get(format!("/api/v1/public/reports/{slug}?grant={token}"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "GRANT_INVALID");
    let revoked_at: Option<Option<String>> =
        db::query!("SELECT revoked_at::text AS revoked_at FROM report_grants WHERE id = {grant_uuid}")
            .select_one_as()
            .await?;
    assert!(revoked_at.flatten().is_some());

    Ok(())
}

#[laravel::test]
async fn shared_report_export_formats_headers_filters_and_authorization(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Export Report",
            "slug": "export-report",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Full Name", "required": true },
                    { "id": "f_formula", "type": "short", "label": "=Formula" },
                    {
                        "id": "f_choice",
                        "type": "choice",
                        "label": "Category",
                        "options": [
                            { "id": "a", "label": "Alpha" },
                            { "id": "b", "label": "Beta" }
                        ]
                    }
                ],
                "settings": {
                    "shared_report": {
                        "enabled": true,
                        "id_scoped": false,
                        "protected": false,
                        "visible_fields": ["f_name", "f_choice", "f_formula"],
                        "allow_export": true
                    }
                }
            }
        }),
    )
    .await;
    let first = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Alice", "f_formula": "=1+1", "f_choice": "a" }),
    )
    .await;
    let second = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Bob", "f_formula": "+2", "f_choice": "b" }),
    )
    .await;
    let first_uuid = Uuid::parse_str(&submission_id(&first)).expect("first uuid");
    let second_uuid = Uuid::parse_str(&submission_id(&second)).expect("second uuid");
    db::query!("UPDATE submissions SET created_at = '2026-05-01T10:00:00Z'::timestamptz WHERE id = {first_uuid}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET created_at = '2026-05-03T10:00:00Z'::timestamptz WHERE id = {second_uuid}")
        .update()
        .await?;

    let csv = app
        .post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": "csv" }))
        .await;
    csv.assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{slug}-shared-report.csv\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store")
        .assert_header_present("content-length");
    let rows = parse_csv(&csv.text());
    assert_eq!(
        rows[0],
        vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "Full Name".to_owned(),
            "Category".to_owned(),
            "'=Formula".to_owned()
        ]
    );
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1][0], receipt_number(&first));
    assert!(rows[1][1].starts_with("2026-05-01T10:00:00"));
    assert!(rows[1][1].parse::<Timestamp>().is_ok());
    assert_eq!(rows[1][2], "approved");
    assert_eq!(rows[1][3], "Alice");
    assert_eq!(rows[1][4], "a");
    assert_eq!(rows[1][5], "'=1+1");
    assert_eq!(rows[2][0], receipt_number(&second));
    assert_eq!(rows[2][3], "Bob");
    assert_eq!(rows[2][5], "'+2");

    let filtered = app
        .post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({
            "format": "csv",
            "dateFrom": "2026-05-02T00:00:00Z",
            "dateTo": "2026-05-03T23:59:59Z"
        }))
        .await;
    filtered.assert_ok();
    let filtered_rows = parse_csv(&filtered.text());
    assert_eq!(filtered_rows.len(), 2);
    assert_eq!(filtered_rows[1][0], receipt_number(&second));

    app.post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": "csv", "dateFrom": "not-a-date" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_DATE")
        .assert_json_path("message", "invalid date");
    app.post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({
            "format": "csv",
            "dateFrom": "2026-05-04T00:00:00Z",
            "dateTo": "2026-05-01T00:00:00Z"
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_DATE");
    app.post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": " CSV " }))
        .await
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8");

    let xlsx = app
        .post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": "xlsx" }))
        .await;
    xlsx.assert_ok()
        .assert_header(
            "content-type",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        )
        .assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{slug}-shared-report.xlsx\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert_eq!(xlsx.bytes().get(..4), Some(&[0x50, 0x4b, 0x03, 0x04][..]));
    let entries = zip_stored_entries(xlsx.bytes());
    for entry in [
        "[Content_Types].xml",
        "_rels/.rels",
        "xl/workbook.xml",
        "xl/_rels/workbook.xml.rels",
        "xl/worksheets/sheet1.xml",
    ] {
        assert!(entries.contains_key(entry), "xlsx is missing {entry}");
    }
    let sheet = String::from_utf8(entries["xl/worksheets/sheet1.xml"].clone()).expect("sheet utf8");
    for expected in [
        "Receipt Number",
        "Submission Date",
        "Status",
        "Alice",
        "Bob",
        "=1+1",
        "+2",
    ] {
        assert!(sheet.contains(expected), "sheet1 is missing {expected}");
    }

    let pdf = app
        .post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": "pdf" }))
        .await;
    pdf.assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{slug}-shared-report.pdf\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert!(pdf.bytes().starts_with(b"%PDF-1.4"));
    assert!(pdf.bytes().windows(b"Alice".len()).any(|window| window == b"Alice"));

    app.post(format!("/api/v1/public/reports/{slug}/export"))
        .json(json!({ "format": "zip" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "UNSUPPORTED_FORMAT");
    app.post(format!("/api/v1/public/reports/{slug}/export"))
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Invalid JSON payload");

    let (_, disabled_slug) = create_report_page(
        &app,
        "No Export Report",
        "no-export-report",
        json!({
            "enabled": true,
            "id_scoped": false,
            "protected": false,
            "visible_fields": [],
            "allow_export": false
        }),
    )
    .await;
    app.post(format!("/api/v1/public/reports/{disabled_slug}/export"))
        .json(json!({ "format": "csv" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "EXPORT_DISABLED")
        .assert_json_path("message", "Export is disabled for this published report");

    let (_, protected_slug) = create_report_page(
        &app,
        "Protected Export Report",
        "protected-export-report",
        shared_report(true, true, Some("pw12")),
    )
    .await;
    submit_public_page(&app, &protected_slug, json!({ "f_name": "Protected" })).await;
    app.post(format!("/api/v1/public/reports/{protected_slug}/export"))
        .json(json!({ "format": "csv" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED")
        .assert_json_path("message", "Password is required to export this report");
    app.post(format!("/api/v1/public/reports/{protected_slug}/export"))
        .json(json!({ "format": "csv", "password": "wrong" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_PASSWORD");
    app.post(format!("/api/v1/public/reports/{protected_slug}/export"))
        .json(json!({ "format": "csv", "password": "pw12" }))
        .await
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8");

    let (_, sorted_slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Sorted Columns Report",
            "slug": "sorted-columns-report",
            "initial_draft": {
                "fields": [
                    { "id": "f_b", "type": "short", "label": "B", "required": true },
                    { "id": "f_a", "type": "short", "label": "A" }
                ],
                "settings": {
                    "shared_report": {
                        "enabled": true,
                        "id_scoped": false,
                        "protected": false,
                        "visible_fields": [],
                        "allow_export": true
                    }
                }
            }
        }),
    )
    .await;
    submit_public_page(&app, &sorted_slug, json!({ "f_b": "B-value", "f_a": "A-value" })).await;
    let sorted = app
        .post(format!("/api/v1/public/reports/{sorted_slug}/export"))
        .json(json!({ "format": "csv" }))
        .await;
    sorted.assert_ok();
    let sorted_rows = parse_csv(&sorted.text());
    assert_eq!(
        sorted_rows[0],
        vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "A".to_owned(),
            "B".to_owned()
        ]
    );
    assert_eq!(sorted_rows[1][3], "A-value");
    assert_eq!(sorted_rows[1][4], "B-value");
    let _ = asset_id;

    Ok(())
}

#[laravel::test]
async fn shared_report_public_web_route_renders_inertia_page_for_guests(app: Application) -> laravel::Result<()> {
    app.get("/shared-report/demo-report")
        .await
        .assert_ok()
        .assert_inertia()
        .component("SharedReport/Public")
        .equals("slug", "demo-report");
    app.get("/shared-report/disabled-or-missing")
        .await
        .assert_ok()
        .assert_inertia()
        .component("SharedReport/Public")
        .equals("slug", "disabled-or-missing");

    Ok(())
}

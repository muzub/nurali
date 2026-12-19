mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, seed_demo};

async fn create_page(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn create_published(app: &Application, body: serde_json::Value) -> (String, String) {
    let created = create_page(app, body).await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published.assert_ok();
    let slug = published.json()["asset"]["slug"].as_str().expect("slug").to_owned();
    (asset_id, slug)
}

async fn submit_ok(app: &Application, slug: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post(format!("/api/v1/public/pages/{slug}/submit")).json(body).await;
    response.assert_created().assert_json_path("success", true);
    response.json()["receipt"].clone()
}

#[laravel::test]
async fn submissions_and_review_endpoints_require_a_bearer_token(app: Application) {
    let asset_id = laravel::str::uuid7();
    let submission_id = laravel::str::uuid7();
    let cases: Vec<(&str, String)> = vec![
        ("GET", format!("/api/v1/assets/{asset_id}/submissions")),
        ("GET", format!("/api/v1/assets/{asset_id}/submissions/{submission_id}")),
        (
            "PATCH",
            format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"),
        ),
    ];

    for (method, path) in cases {
        let response = match method {
            "GET" => app.get(&path).await,
            _ => app.patch(&path).json(json!({})).await,
        };
        response
            .assert_unauthorized()
            .assert_json_path("code", "UNAUTHORIZED")
            .assert_json_path("message", "Unauthenticated.");
    }
}

#[laravel::test]
async fn public_submit_validates_all_field_types_and_stores_answers(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (_asset_id, slug) = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "All Types",
            "slug": "types-form",
            "initial_draft": {
                "fields": [
                    { "id": "f_req", "type": "short", "label": "Nama", "required": true },
                    { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
                    { "id": "f_phone", "type": "phone", "label": "Telepon" },
                    { "id": "f_num", "type": "number", "label": "Angka" },
                    { "id": "f_date", "type": "date", "label": "Tanggal" },
                    {
                        "id": "f_choice",
                        "type": "choice",
                        "label": "Pilihan",
                        "options": [
                            { "id": "a", "label": "Alpha" },
                            { "id": "b", "label": "Beta" }
                        ]
                    },
                    {
                        "id": "f_drop",
                        "type": "dropdown",
                        "label": "Dropdown",
                        "options": [{ "id": "d1", "label": "Satu" }]
                    },
                    {
                        "id": "f_checks",
                        "type": "checkboxes",
                        "label": "Centang",
                        "options": [
                            { "id": "c1", "label": "C1" },
                            { "id": "c2", "label": "C2" }
                        ]
                    },
                    { "id": "f_rating", "type": "rating", "label": "Rating" },
                    { "id": "f_terms", "type": "terms", "label": "Setuju", "required": true },
                    { "id": "f_pin", "type": "pin", "label": "PIN" },
                    { "id": "f_head", "type": "heading", "label": "Judul" }
                ]
            }
        }),
    )
    .await;

    let base = |extra: serde_json::Value| {
        let mut answers = serde_json::Map::new();
        answers.insert("f_req".to_owned(), json!("Ok"));
        answers.insert("f_terms".to_owned(), json!(true));
        if let Some(extra) = extra.as_object() {
            for (key, value) in extra {
                answers.insert(key.clone(), value.clone());
            }
        }
        json!({ "answers": answers })
    };

    let invalid_cases: Vec<(serde_json::Value, &str)> = vec![
        (json!({ "answers": {} }), "f_req"),
        (base(json!({ "f_terms": false })), "f_terms"),
        (base(json!({ "f_terms": "maybe" })), "f_terms"),
        (base(json!({ "f_email": "not-an-email" })), "f_email"),
        (base(json!({ "f_phone": "abc" })), "f_phone"),
        (base(json!({ "f_phone": "123" })), "f_phone"),
        (base(json!({ "f_num": "abc" })), "f_num"),
        (base(json!({ "f_date": "2026-13-99" })), "f_date"),
        (base(json!({ "f_choice": "Gamma" })), "f_choice"),
        (base(json!({ "f_drop": "d2" })), "f_drop"),
        (base(json!({ "f_checks": "c1" })), "f_checks"),
        (base(json!({ "f_checks": ["c1", "nope"] })), "f_checks"),
        (base(json!({ "f_rating": 6 })), "f_rating"),
        (base(json!({ "f_rating": "abc" })), "f_rating"),
        (base(json!({ "f_pin": "12" })), "f_pin"),
        (base(json!({ "f_pin": 1234 })), "f_pin"),
    ];

    for (body, field) in invalid_cases {
        app.post(format!("/api/v1/public/pages/{slug}/submit"))
            .json(body)
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path_where(&format!("field_errors.{field}"), |message: String| !message.is_empty());
    }

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.assert_database_count("submissions", 0).await;

    let valid = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({
            "expected_version": 1,
            "answers": {
                "f_req": "Alice",
                "f_email": "  Alice@Example.test  ",
                "f_phone": "+628123456789",
                "f_num": "42.5",
                "f_date": "2026-05-17",
                "f_choice": "Alpha",
                "f_drop": "d1",
                "f_checks": ["c1", "C2"],
                "f_rating": "5",
                "f_terms": "yes",
                "f_pin": "1234",
                "f_head": "should be ignored"
            }
        }))
        .await;
    valid.assert_created().assert_json_path("success", true);
    let receipt = &valid.json()["receipt"];
    assert_eq!(receipt["status"], "pending");
    assert_eq!(receipt["status_label"], "Pending");
    assert_eq!(receipt["status_category"], "pending");
    assert!(receipt["submitted_at"].is_string());
    assert!(receipt.get("ticket_token").is_none());
    assert!(
        receipt
            .get("tracking_token")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|token| token.starts_with("tr_"))
    );
    let submission_id = receipt["submission_id"].as_str().expect("submission id");
    Uuid::parse_str(submission_id).expect("valid submission uuid");
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number");
    let prefix = format!("RC-{}-", laravel::now().year());
    assert!(
        receipt_number.starts_with(&prefix),
        "unexpected receipt number: {receipt_number}"
    );
    let suffix = &receipt_number[prefix.len()..];
    assert_eq!(suffix.len(), 20);
    assert!(
        suffix
            .chars()
            .all(|character| character.is_ascii_digit() || ('A'..='F').contains(&character))
    );

    let submission_uuid = Uuid::parse_str(submission_id).expect("uuid");
    let answers_text: Option<String> =
        db::query!("SELECT answers::text AS answers FROM submissions WHERE id = {submission_uuid}")
            .select_one_as::<String>()
            .await?;
    let answers: serde_json::Value = serde_json::from_str(&answers_text.expect("answers")).expect("valid answers json");
    assert_eq!(answers["f_email"]["value"], "Alice@Example.test");
    assert_eq!(answers["f_email"]["sensitive"], true);
    assert_eq!(answers["f_phone"]["value"], "+628123456789");
    assert_eq!(answers["f_num"]["value"], "42.5");
    assert_eq!(answers["f_date"]["value"], "2026-05-17");
    assert_eq!(answers["f_choice"]["value"], "Alpha");
    assert_eq!(answers["f_drop"]["value"], "d1");
    assert_eq!(answers["f_checks"]["value"], json!(["c1", "C2"]));
    assert_eq!(answers["f_rating"]["value"], 5);
    assert_eq!(answers["f_terms"]["value"], true);
    assert_eq!(answers["f_pin"]["pin_protected"], true);
    let stored_pin = answers["f_pin"]["value"].as_str().expect("pin hash");
    let expected_pin = hex::encode(Sha256::digest(b"nuralink-pin-v1:1234"));
    assert_eq!(stored_pin, expected_pin);
    assert!(!answers.as_object().expect("answers object").contains_key("f_head"));

    let second = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({
            "answers": {
                "f_req": "Bob",
                "f_terms": true,
                "f_choice": "a",
                "f_drop": "Satu"
            }
        }))
        .await;
    second.assert_created();
    let second_id = Uuid::parse_str(
        second.json()["receipt"]["submission_id"]
            .as_str()
            .expect("submission id"),
    )
    .expect("uuid");
    let second_answers: Option<String> =
        db::query!("SELECT answers::text AS answers FROM submissions WHERE id = {second_id}")
            .select_one_as::<String>()
            .await?;
    let second_answers: serde_json::Value =
        serde_json::from_str(&second_answers.expect("answers")).expect("valid answers json");
    assert_eq!(second_answers["f_choice"]["value"], "a");
    assert_eq!(second_answers["f_drop"]["value"], "Satu");
    app.assert_database_count("submissions", 2).await;

    Ok(())
}

#[laravel::test]
async fn public_submit_idempotency_version_conflict_and_ticket_receipts(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Idempotent Form",
            "slug": "idem-form",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ],
                "settings": { "ticket": true }
            }
        }),
    )
    .await;

    let body = json!({
        "expected_version": 1,
        "answers": { "f_name": "Alice" }
    });
    let first = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "attempt-1")
        .json(body.clone())
        .await;
    first.assert_created().assert_json_path("success", true);
    let first_receipt = first.json()["receipt"].clone();
    let submission_id = first_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    let receipt_number = first_receipt["receipt_number"]
        .as_str()
        .expect("receipt number")
        .to_owned();
    let ticket_token = first_receipt["ticket_token"].as_str().expect("ticket token").to_owned();
    assert!(
        ticket_token.starts_with("tt_"),
        "unexpected ticket token: {ticket_token}"
    );
    assert!(ticket_token.len() > 10);
    assert_eq!(first_receipt["status"], "pending");
    assert_eq!(first_receipt["status_label"], "Pending");
    assert_eq!(first_receipt["status_category"], "pending");

    let replay = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "attempt-1")
        .json(body.clone())
        .await;
    replay
        .assert_created()
        .assert_json_path("success", true)
        .assert_json_path("receipt.submission_id", submission_id.as_str())
        .assert_json_path("receipt.receipt_number", receipt_number.as_str())
        .assert_json_path("receipt.ticket_token", ticket_token.as_str())
        .assert_json_path("receipt.status", "pending");
    app.assert_database_count("submissions", 1).await;

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "attempt-1")
        .json(json!({
            "expected_version": 1,
            "answers": { "f_name": "Bob" }
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "IDEMPOTENCY_CONFLICT");

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "attempt-1")
        .json(json!({
            "expected_version": 2,
            "answers": { "f_name": "Alice" }
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "IDEMPOTENCY_CONFLICT");

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "attempt-2")
        .json(json!({
            "expected_version": 99,
            "answers": { "f_name": "Alice" }
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "SUBMISSION_CONFLICT");

    let zero_version = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "attempt-3")
        .json(json!({
            "expected_version": 0,
            "answers": { "f_name": "Alice" }
        }))
        .await;
    zero_version.assert_created();
    assert_ne!(
        zero_version.json()["receipt"]["submission_id"]
            .as_str()
            .expect("submission id"),
        submission_id
    );

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "attempt-4")
        .json(body)
        .await
        .assert_created();
    app.assert_database_count("submissions", 3).await;

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Idempotent Form V2" }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({
            "expected_version": 1,
            "answers": { "f_name": "Alice" }
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "SUBMISSION_CONFLICT");
    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({
            "expected_version": 2,
            "answers": { "f_name": "Alice" }
        }))
        .await
        .assert_created();
    app.assert_database_count("submissions", 4).await;

    let (_no_ticket_asset, no_ticket_slug) =
        create_published(&app, json!({ "title": "No Ticket", "slug": "no-ticket" })).await;
    let no_ticket = app
        .post(format!("/api/v1/public/pages/{no_ticket_slug}/submit"))
        .json(json!({ "answers": { "f_name": "Dana" } }))
        .await;
    no_ticket
        .assert_created()
        .assert_json_missing_path("receipt.ticket_token")
        .assert_json_path_where("receipt.tracking_token", |token: String| token.starts_with("tr_"));

    Ok(())
}

#[laravel::test]
async fn public_submit_unique_key_and_operator_projection_redact_sensitive_and_pin(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let (asset_id, slug) = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Unique Protected",
            "slug": "unique-form",
            "initial_draft": {
                "fields": [
                    { "id": "f_code", "type": "short", "label": "Kode", "required": true },
                    { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                    { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
                    { "id": "f_pin", "type": "pin", "label": "PIN", "required": true }
                ],
                "settings": {
                    "unique_key": true,
                    "unique_field_id": "f_code"
                }
            }
        }),
    )
    .await;

    let first_receipt = submit_ok(
        &app,
        &slug,
        json!({
            "answers": {
                "f_code": "ABC-01",
                "f_name": "Alice",
                "f_email": "secret@example.test",
                "f_pin": "9876"
            }
        }),
    )
    .await;
    let sid1 = first_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    let sid1_uuid = Uuid::parse_str(&sid1).expect("uuid");
    let unique_key: Option<Option<String>> =
        db::query!("SELECT unique_key_value FROM submissions WHERE id = {sid1_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(unique_key.flatten().as_deref(), Some("abc-01"));

    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({
            "answers": {
                "f_code": " abc-01 ",
                "f_name": "Duplicate",
                "f_pin": "1111"
            }
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "UNIQUE_KEY_DUPLICATE");
    app.assert_database_count("submissions", 1).await;

    let second_receipt = submit_ok(
        &app,
        &slug,
        json!({
            "answers": {
                "f_code": "ABC-02",
                "f_name": "Bob",
                "f_email": "bob@example.test",
                "f_pin": "4321"
            }
        }),
    )
    .await;
    let sid2 = second_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    app.assert_database_count("submissions", 2).await;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "submissions-editor-token").await?;

    let admin_list = app
        .get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await;
    admin_list
        .assert_ok()
        .assert_json_path("page", 1)
        .assert_json_path("limit", 20)
        .assert_json_path("total", 2)
        .assert_json_path("total_pages", 1)
        .assert_json_count_at("submissions", 2);
    let list_json = admin_list.json();
    let sub1 = list_json["submissions"]
        .as_array()
        .expect("submissions")
        .iter()
        .find(|submission| submission["id"] == sid1.as_str())
        .expect("submission 1 present");
    assert_eq!(sub1["asset_id"], asset_id.as_str());
    assert_eq!(sub1["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(sub1["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(sub1["version"], 1);
    assert_eq!(sub1["status"], "pending");
    assert_eq!(sub1["review_stage"], "received");
    assert_eq!(sub1["review_revision"], 1);
    assert_eq!(sub1["is_sample"], false);
    assert_eq!(sub1["receipt_number"], first_receipt["receipt_number"]);
    assert!(sub1.get("review_reason").is_none());
    assert!(sub1.get("assigned_officer_id").is_none());
    assert!(sub1.get("anonymized_at").is_none());
    assert_eq!(sub1["answers"]["f_email"]["value"], "secret@example.test");
    assert_eq!(sub1["answers"]["f_email"]["sensitive"], true);
    assert_eq!(sub1["answers"]["f_pin"]["value"], "[REDACTED]");
    assert_eq!(sub1["answers"]["f_pin"]["pin_protected"], true);
    assert_eq!(sub1["answers"]["f_name"]["value"], "Alice");
    let sub2 = list_json["submissions"]
        .as_array()
        .expect("submissions")
        .iter()
        .find(|submission| submission["id"] == sid2.as_str())
        .expect("submission 2 present");
    assert_eq!(sub2["answers"]["f_email"]["value"], "bob@example.test");
    assert_eq!(sub2["answers"]["f_pin"]["value"], "[REDACTED]");

    let admin_detail = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{sid1}"))
        .token(DEMO_API_TOKEN)
        .await;
    admin_detail
        .assert_ok()
        .assert_json_path("id", sid1.as_str())
        .assert_json_path("answers.f_email.value", "secret@example.test")
        .assert_json_path("answers.f_email.sensitive", true)
        .assert_json_path("answers.f_pin.value", "[REDACTED]")
        .assert_json_path("answers.f_pin.pin_protected", true)
        .assert_json_path("answers.f_code.value", "ABC-01")
        .assert_json_path("answers.f_name.value", "Alice");

    let editor_detail = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{sid1}"))
        .token("submissions-editor-token")
        .await;
    editor_detail
        .assert_ok()
        .assert_json_path("answers.f_email.value", "[REDACTED]")
        .assert_json_path("answers.f_email.sensitive", true)
        .assert_json_path("answers.f_pin.value", "[REDACTED]")
        .assert_json_path("answers.f_code.value", "ABC-01");
    assert!(!editor_detail.text().contains("secret@example.test"));
    let editor_list = app
        .get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token("submissions-editor-token")
        .await;
    editor_list.assert_ok().assert_json_count_at("submissions", 2);
    let editor_sub1 = editor_list.json()["submissions"]
        .as_array()
        .expect("submissions")
        .iter()
        .find(|submission| submission["id"] == sid1.as_str())
        .expect("submission 1 present")
        .clone();
    assert_eq!(editor_sub1["answers"]["f_email"]["value"], "[REDACTED]");
    assert_eq!(editor_sub1["answers"]["f_pin"]["value"], "[REDACTED]");

    create_role(workspace_id, "subs_create_only", "Subs Create Only", &["create"]).await?;
    let create_only = create_member(
        workspace_id,
        "subs.create.only@nuralink.test",
        "Subs Create Only",
        "subs_create_only",
        &[prodi],
    )
    .await?;
    create_api_token(create_only.user.id, workspace_id, "subs-create-only-token").await?;
    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token("subs-create-only-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{sid1}"))
        .token("subs-create-only-token")
        .await
        .assert_forbidden();

    let other_page = create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Other Page",
            "slug": "other-page"
        }),
    )
    .await;
    let other_page_id = other_page["asset"]["id"].as_str().expect("other id");
    app.get(format!("/api/v1/assets/{other_page_id}/submissions/{sid1}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let missing_submission = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{missing_submission}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    let missing_asset = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{missing_asset}/submissions"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/assets/not-a-uuid/submissions")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.get(format!("/api/v1/assets/{asset_id}/submissions/not-a-uuid"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let other_workspace = create_workspace("Other Submissions", "other-submissions").await?;
    let other_admin = create_member(
        other_workspace,
        "other.subs@nuralink.test",
        "Other Subs Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-subs-token").await?;
    let other_asset = app
        .post("/api/v1/pages")
        .token("other-subs-token")
        .json(json!({ "title": "Foreign Assets Page" }))
        .await;
    other_asset.assert_created();
    let other_asset_id = other_asset.json()["asset"]["id"].as_str().expect("id").to_owned();
    app.get(format!("/api/v1/assets/{other_asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token("other-subs-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn submission_list_paginates_filters_orders_and_enforces_project_and_permission_scope(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let (asset_id, slug) = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "List Form",
            "slug": "list-form",
            "initial_draft": {
                "fields": [
                    { "id": "f_v", "type": "short", "label": "Value", "required": true }
                ]
            }
        }),
    )
    .await;

    let receipt1 = submit_ok(&app, &slug, json!({ "answers": { "f_v": "one" } })).await;
    let receipt2 = submit_ok(&app, &slug, json!({ "answers": { "f_v": "two" } })).await;
    let receipt3 = submit_ok(&app, &slug, json!({ "answers": { "f_v": "three" } })).await;
    let sid1 = receipt1["submission_id"].as_str().expect("id").to_owned();
    let sid2 = receipt2["submission_id"].as_str().expect("id").to_owned();
    let sid3 = receipt3["submission_id"].as_str().expect("id").to_owned();

    let status_url = |submission: &str| format!("/api/v1/assets/{asset_id}/submissions/{submission}/status");
    app.patch(status_url(&sid1))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("review_stage", "in_review")
        .assert_json_path("review_revision", 2);
    app.patch(status_url(&sid1))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_ok()
        .assert_json_path("status", "approved");
    app.patch(status_url(&sid2))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    app.patch(status_url(&sid2))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reject",
            "expected_revision": 2,
            "reason": "Missing data"
        }))
        .await
        .assert_ok()
        .assert_json_path("status", "rejected");

    let default_list = app
        .get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await;
    default_list
        .assert_ok()
        .assert_json_path("page", 1)
        .assert_json_path("limit", 20)
        .assert_json_path("total", 3)
        .assert_json_path("total_pages", 1)
        .assert_json_count_at("submissions", 3)
        .assert_json_path("submissions.0.id", sid3.as_str())
        .assert_json_path("submissions.1.id", sid2.as_str())
        .assert_json_path("submissions.2.id", sid1.as_str());

    app.get(format!("/api/v1/assets/{asset_id}/submissions?limit=2"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("page", 1)
        .assert_json_path("limit", 2)
        .assert_json_path("total", 3)
        .assert_json_path("total_pages", 2)
        .assert_json_count_at("submissions", 2)
        .assert_json_path("submissions.0.id", sid3.as_str())
        .assert_json_path("submissions.1.id", sid2.as_str());
    app.get(format!("/api/v1/assets/{asset_id}/submissions?page=2&limit=2"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("page", 2)
        .assert_json_path("limit", 2)
        .assert_json_path("total", 3)
        .assert_json_path("total_pages", 2)
        .assert_json_count_at("submissions", 1)
        .assert_json_path("submissions.0.id", sid1.as_str());

    for query in ["limit=0", "limit=101", "page=0&limit=0", "page=-2&limit=-5"] {
        app.get(format!("/api/v1/assets/{asset_id}/submissions?{query}"))
            .token(DEMO_API_TOKEN)
            .await
            .assert_ok()
            .assert_json_path("page", 1)
            .assert_json_path("limit", 20)
            .assert_json_path("total", 3)
            .assert_json_path("total_pages", 1)
            .assert_json_count_at("submissions", 3);
    }

    app.get(format!("/api/v1/assets/{asset_id}/submissions?status=approved"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("total_pages", 1)
        .assert_json_count_at("submissions", 1)
        .assert_json_path("submissions.0.id", sid1.as_str());
    app.get(format!("/api/v1/assets/{asset_id}/submissions?status=rejected"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("submissions.0.id", sid2.as_str());
    app.get(format!("/api/v1/assets/{asset_id}/submissions?status=pending"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("submissions.0.id", sid3.as_str());
    for query in ["status=all", "status="] {
        app.get(format!("/api/v1/assets/{asset_id}/submissions?{query}"))
            .token(DEMO_API_TOKEN)
            .await
            .assert_ok()
            .assert_json_path("total", 3)
            .assert_json_count_at("submissions", 3);
    }
    app.get(format!("/api/v1/assets/{asset_id}/submissions?status=unknown"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("total", 0)
        .assert_json_path("total_pages", 1)
        .assert_json_path("page", 1)
        .assert_json_count_at("submissions", 0);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "list-editor-token").await?;
    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token("list-editor-token")
        .await
        .assert_ok()
        .assert_json_path("total", 3);

    create_role(
        workspace_id,
        "list_responses_only",
        "List Responses Only",
        &["responses"],
    )
    .await?;
    create_role(workspace_id, "list_approve_only", "List Approve Only", &["approve"]).await?;
    let responses_prodi = create_member(
        workspace_id,
        "list.responses.prodi@nuralink.test",
        "List Responses Prodi",
        "list_responses_only",
        &[prodi],
    )
    .await?;
    create_api_token(responses_prodi.user.id, workspace_id, "list-responses-prodi-token").await?;
    let responses_none = create_member(
        workspace_id,
        "list.responses.none@nuralink.test",
        "List Responses None",
        "list_responses_only",
        &[],
    )
    .await?;
    create_api_token(responses_none.user.id, workspace_id, "list-responses-none-token").await?;
    let approve_only = create_member(
        workspace_id,
        "list.approve.only@nuralink.test",
        "List Approve Only",
        "list_approve_only",
        &[prodi],
    )
    .await?;
    create_api_token(approve_only.user.id, workspace_id, "list-approve-only-token").await?;

    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token("list-responses-prodi-token")
        .await
        .assert_ok()
        .assert_json_path("total", 3)
        .assert_json_path("submissions.0.answers.f_v.value", "three");
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{sid1}"))
        .token("list-responses-prodi-token")
        .await
        .assert_ok()
        .assert_json_path("answers.f_v.value", "one");
    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token("list-responses-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{sid1}"))
        .token("list-responses-none-token")
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token("list-approve-only-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn submission_review_workflow_transitions_permissions_conflicts_and_reasons(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let (asset_id, slug) = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Review Form",
            "slug": "review-form",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    let receipt = submit_ok(&app, &slug, json!({ "answers": { "f_name": "Alice" } })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let status_path = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status");

    create_role(
        workspace_id,
        "review_responses_only",
        "Review Responses Only",
        &["responses"],
    )
    .await?;
    create_role(workspace_id, "review_approve_only", "Review Approve Only", &["approve"]).await?;
    create_role(workspace_id, "review_none", "Review None", &[]).await?;
    let responses_only = create_member(
        workspace_id,
        "review.responses@nuralink.test",
        "Review Responses",
        "review_responses_only",
        &[prodi],
    )
    .await?;
    let approve_only = create_member(
        workspace_id,
        "review.approve@nuralink.test",
        "Review Approve",
        "review_approve_only",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "review.none@nuralink.test",
        "Review None",
        "review_none",
        &[prodi],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "review-responses-token").await?;
    create_api_token(approve_only.user.id, workspace_id, "review-approve-token").await?;
    create_api_token(no_permissions.user.id, workspace_id, "review-none-token").await?;
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "review-editor-token").await?;

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "cancel", "expected_revision": 1 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.action", |message: String| !message.is_empty());

    for body in [
        json!({ "action": "start" }),
        json!({ "action": "start", "expected_revision": 2 }),
    ] {
        app.patch(&status_path)
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_status(409)
            .assert_json_path("code", "REVIEW_CONFLICT");
    }

    app.patch(&status_path)
        .token("review-none-token")
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.patch(&status_path)
        .token("review-approve-token")
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.patch(&status_path)
        .token("review-responses-token")
        .json(json!({ "action": "approve", "expected_revision": 1 }))
        .await
        .assert_forbidden();
    app.patch(&status_path)
        .token("review-responses-token")
        .json(json!({ "action": "reject", "expected_revision": 1, "reason": "No" }))
        .await
        .assert_forbidden();

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 1 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_REVIEW");
    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reopen",
            "expected_revision": 1,
            "acknowledge_impact": true
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_REVIEW");
    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "start",
            "expected_revision": 1,
            "reason": "a".repeat(2001)
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_REVIEW");

    app.patch(&status_path)
        .token("review-responses-token")
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("status", "pending")
        .assert_json_path("review_stage", "in_review")
        .assert_json_path("review_revision", 2);

    app.patch(&status_path)
        .token("review-responses-token")
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.patch(&status_path)
        .token("review-responses-token")
        .json(json!({
            "action": "reject",
            "expected_revision": 2,
            "reason": "No"
        }))
        .await
        .assert_forbidden();

    for body in [
        json!({ "action": "reject", "expected_revision": 2 }),
        json!({ "action": "reject", "expected_revision": 2, "reason": "   " }),
    ] {
        app.patch(&status_path)
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_json_path("code", "REJECTION_BASIS_REQUIRED");
    }
    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "approve",
            "expected_revision": 2,
            "reason": "a".repeat(2001)
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_REVIEW");

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "approve",
            "expected_revision": 2,
            "reason": "  Verified  "
        }))
        .await
        .assert_ok()
        .assert_json_path("status", "approved")
        .assert_json_path("review_stage", "approved")
        .assert_json_path("review_revision", 3)
        .assert_json_path("review_reason", "Verified");

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 3 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_REVIEW");
    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reject",
            "expected_revision": 3,
            "reason": "Late"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_REVIEW");

    for body in [
        json!({
            "action": "reopen",
            "expected_revision": 3,
            "reason": "correction",
            "acknowledge_impact": false
        }),
        json!({
            "action": "reopen",
            "expected_revision": 3,
            "reason": "correction"
        }),
    ] {
        app.patch(&status_path)
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_json_path("code", "REOPEN_IMPACT_REQUIRED");
    }

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reopen",
            "expected_revision": 3,
            "reason": "correction",
            "acknowledge_impact": true
        }))
        .await
        .assert_ok()
        .assert_json_path("status", "pending")
        .assert_json_path("review_stage", "received")
        .assert_json_path("review_revision", 4)
        .assert_json_path("review_reason", "correction");

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reopen",
            "expected_revision": 4,
            "acknowledge_impact": true
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_REVIEW");

    app.patch(&status_path)
        .token("review-responses-token")
        .json(json!({ "action": "start", "expected_revision": 4 }))
        .await
        .assert_ok()
        .assert_json_path("review_stage", "in_review")
        .assert_json_path("review_revision", 5);

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "reject", "expected_revision": 5 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "REJECTION_BASIS_REQUIRED");

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reject",
            "expected_revision": 5,
            "reason": "  Incomplete documents  "
        }))
        .await
        .assert_ok()
        .assert_json_path("status", "rejected")
        .assert_json_path("review_stage", "rejected")
        .assert_json_path("review_revision", 6)
        .assert_json_path("review_reason", "Incomplete documents");

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reopen",
            "expected_revision": 6,
            "reason": "",
            "acknowledge_impact": true
        }))
        .await
        .assert_ok()
        .assert_json_path("status", "pending")
        .assert_json_path("review_stage", "received")
        .assert_json_path("review_revision", 7)
        .assert_json_missing_path("review_reason");

    app.patch(&status_path)
        .token("review-editor-token")
        .json(json!({ "action": "start", "expected_revision": 7 }))
        .await
        .assert_ok()
        .assert_json_path("review_stage", "in_review")
        .assert_json_path("review_revision", 8);
    app.patch(&status_path)
        .token("review-editor-token")
        .json(json!({
            "action": "approve",
            "expected_revision": 8,
            "reason": "OK"
        }))
        .await
        .assert_ok()
        .assert_json_path("status", "approved")
        .assert_json_path("review_stage", "approved")
        .assert_json_path("review_revision", 9)
        .assert_json_path("review_reason", "OK");

    app.patch(&status_path)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    let other_page = create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Review Other",
            "slug": "review-other"
        }),
    )
    .await;
    let other_page_id = other_page["asset"]["id"].as_str().expect("other id");
    app.patch(format!(
        "/api/v1/assets/{other_page_id}/submissions/{submission_id}/status"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "action": "start", "expected_revision": 9 }))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    let missing_submission = laravel::str::uuid7();
    app.patch(format!(
        "/api/v1/assets/{asset_id}/submissions/{missing_submission}/status"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "action": "start", "expected_revision": 9 }))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.patch(format!("/api/v1/assets/not-a-uuid/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 9 }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/not-a-uuid/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 9 }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    Ok(())
}

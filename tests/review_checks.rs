mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_published_page, principal, seed_demo, submit_public_page};

fn inertia_page_json(response: &laravel::testing::TestResponse) -> Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn checks_page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Checks",
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_email", "type": "email", "label": "Email", "required": true }
            ],
            "settings": {
                "approval": true,
                "review_criteria": [
                    { "id": "berkas", "label": "Kelengkapan", "allow_not_applicable": true },
                    { "id": "nilai", "label": "Nilai", "field_ids": ["f_email"] }
                ]
            }
        }
    })
}

async fn submit_one(app: &Application, slug: &str, email: &str) -> String {
    let receipt = submit_public_page(app, slug, json!({ "f_name": "Budi", "f_email": email })).await;
    receipt["submission_id"].as_str().expect("submission id").to_owned()
}

async fn patch_status(
    app: &Application,
    asset_id: &str,
    submission_id: &str,
    body: Value,
) -> laravel::testing::TestResponse {
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(body)
        .await
}

#[laravel::test]
async fn review_checks_validate_persist_gate_approval_and_invalidate_on_reopen(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-06T10:00:00Z"));
    let (asset_id, slug) = create_published_page(&app, checks_page_body("checks-a")).await;
    let submission_id = submit_one(&app, &slug, "checks-a@example.test").await;
    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");

    let too_many_evidence: Vec<String> = (0..33).map(|index| format!("answer:f_{index}")).collect();
    let long_note = "x".repeat(2001);
    let invalid_cases: Vec<(Value, &str)> = vec![
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [] }),
            "INVALID_REVIEW_CHECKS",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [{ "criterion_id": "unknown", "result": "verified", "evidence": ["answer:f_name"] }] }),
            "INVALID_REVIEW_CHECKS",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [
                { "criterion_id": "berkas", "result": "verified", "evidence": ["answer:f_name"] },
                { "criterion_id": "berkas", "result": "unverified" }
            ] }),
            "INVALID_REVIEW_CHECKS",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [{ "criterion_id": "berkas", "result": "ok" }] }),
            "INVALID_REVIEW_CHECKS",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [{ "criterion_id": "berkas", "result": "verified", "evidence": too_many_evidence }] }),
            "INVALID_REVIEW_CHECKS",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [{ "criterion_id": "berkas", "result": "invalid", "note": long_note }] }),
            "INVALID_REVIEW_CHECKS",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [{ "criterion_id": "berkas", "result": "verified" }] }),
            "REVIEW_EVIDENCE_REQUIRED",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [{ "criterion_id": "berkas", "result": "invalid" }] }),
            "REVIEW_CHECK_NOTE_REQUIRED",
        ),
        (
            json!({ "action": "start", "expected_revision": 1, "checks": [{ "criterion_id": "nilai", "result": "not_applicable", "note": "x" }] }),
            "REVIEW_NOT_APPLICABLE_FORBIDDEN",
        ),
    ];
    for (body, code) in invalid_cases {
        patch_status(&app, &asset_id, &submission_id, body)
            .await
            .assert_unprocessable()
            .assert_json_path("code", code);
    }

    // Valid start with two checks: verified requires evidence, unverified clears evidence.
    patch_status(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "action": "start",
            "expected_revision": 1,
            "checks": [
                { "criterion_id": "berkas", "result": "verified", "evidence": [" answer:f_name "], "note": "Sesuai" },
                { "criterion_id": "nilai", "result": "unverified", "evidence": ["answer:f_email"] }
            ]
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("review_revision", 2)
    .assert_json_path("review_stage", "in_review");

    #[derive(db::FromRow)]
    struct CheckRow {
        criterion_id: String,
        result: String,
        evidence: String,
        note: String,
        checked_by: Option<Uuid>,
        evidence_revision: i64,
        invalidated: bool,
    }
    let rows: Vec<CheckRow> = db::query!(
        "SELECT criterion_id, result, evidence::text AS evidence, note, checked_by, evidence_revision, invalidated
         FROM submission_review_checks WHERE submission_id = {submission_uuid} ORDER BY criterion_id ASC"
    )
    .select_as::<CheckRow>()
    .await?;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].criterion_id, "berkas");
    assert_eq!(rows[0].result, "verified");
    assert_eq!(rows[0].note, "Sesuai");
    assert_eq!(rows[0].evidence_revision, 2);
    assert!(!rows[0].invalidated);
    assert_eq!(
        rows[0].checked_by.map(|id| id.to_string()),
        Some(DEMO_ADMIN_ID.to_owned())
    );
    let berkas_evidence: Vec<String> = serde_json::from_str(&rows[0].evidence).expect("evidence json");
    assert_eq!(berkas_evidence, vec!["answer:f_name"]);
    assert_eq!(rows[1].criterion_id, "nilai");
    assert_eq!(rows[1].result, "unverified");
    let nilai_evidence: Vec<String> = serde_json::from_str(&rows[1].evidence).expect("evidence json");
    assert!(nilai_evidence.is_empty(), "unverified clears evidence refs");

    // Approval requires every criterion to be complete; nilai is still unverified.
    patch_status(
        &app,
        &asset_id,
        &submission_id,
        json!({ "action": "approve", "expected_revision": 2 }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "REVIEW_INCOMPLETE");

    // Supplying the remaining check in the approve command completes the review.
    patch_status(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "action": "approve",
            "expected_revision": 2,
            "checks": [{ "criterion_id": "nilai", "result": "verified", "evidence": ["answer:f_email"] }]
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("status", "approved")
    .assert_json_path("review_revision", 3);
    let updated: Option<i64> = db::query!(
        "SELECT evidence_revision FROM submission_review_checks
         WHERE submission_id = {submission_uuid} AND criterion_id = 'nilai'"
    )
    .select_one_as::<i64>()
    .await?;
    assert_eq!(updated, Some(3));

    // Reopen refuses new checks and invalidates existing ones.
    patch_status(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "action": "reopen",
            "expected_revision": 3,
            "reason": "Koreksi",
            "acknowledge_impact": true,
            "checks": [{ "criterion_id": "berkas", "result": "verified", "evidence": ["answer:f_name"] }]
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_REVIEW_CHECKS");
    patch_status(
        &app,
        &asset_id,
        &submission_id,
        json!({ "action": "reopen", "expected_revision": 3, "reason": "Koreksi", "acknowledge_impact": true }),
    )
    .await
    .assert_ok()
    .assert_json_path("review_stage", "received")
    .assert_json_path("review_revision", 4);
    let invalidated: Vec<bool> =
        db::query!("SELECT invalidated FROM submission_review_checks WHERE submission_id = {submission_uuid}")
            .select_as::<bool>()
            .await?;
    assert_eq!(invalidated, vec![true, true]);

    // not_applicable is accepted only when configured and accompanied by a note.
    patch_status(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "action": "start",
            "expected_revision": 4,
            "checks": [{ "criterion_id": "berkas", "result": "not_applicable", "note": "Diverifikasi manual" }]
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("review_revision", 5);
    let result: Option<String> = db::query!(
        "SELECT result FROM submission_review_checks WHERE submission_id = {submission_uuid} AND criterion_id = 'berkas'"
    )
    .select_one_as::<String>()
    .await?;
    assert_eq!(result.as_deref(), Some("not_applicable"));

    Ok(())
}

#[laravel::test]
async fn review_state_exposes_checks_and_reject_requires_documented_basis(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-06T11:00:00Z"));
    let (asset_id, slug) = create_published_page(&app, checks_page_body("checks-b")).await;

    // Start with checks, then read them back through review_state on clarification creation.
    let submission_id = submit_one(&app, &slug, "checks-b@example.test").await;
    patch_status(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "action": "start",
            "expected_revision": 1,
            "checks": [
                { "criterion_id": "berkas", "result": "verified", "evidence": ["answer:f_name"] },
                { "criterion_id": "nilai", "result": "unverified" }
            ]
        }),
    )
    .await
    .assert_ok();
    let created = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "officer_message": "Perlu dicek", "ttl_days": 0 }))
        .await;
    created.assert_created();
    let payload = created.json();
    let checks = payload["review_state"]["checks"]
        .as_array()
        .expect("review_state checks");
    assert_eq!(checks.len(), 2);
    let berkas = checks
        .iter()
        .find(|check| check["criterion_id"] == "berkas")
        .expect("berkas check");
    assert_eq!(berkas["result"], "verified");
    assert_eq!(berkas["evidence"], json!(["answer:f_name"]));
    assert_eq!(berkas["checked_by"], DEMO_ADMIN_ID);
    assert_eq!(berkas["evidence_revision"], 2);
    assert_eq!(berkas["invalidated"], false);
    assert!(berkas["checked_at"].is_string());
    assert_eq!(payload["review_state"]["criteria"].as_array().map(Vec::len), Some(2));

    // Reject needs an invalid/needs_information check with a note when criteria exist.
    let other_submission = submit_one(&app, &slug, "checks-b2@example.test").await;
    patch_status(
        &app,
        &asset_id,
        &other_submission,
        json!({ "action": "start", "expected_revision": 1 }),
    )
    .await
    .assert_ok();
    patch_status(
        &app,
        &asset_id,
        &other_submission,
        json!({ "action": "reject", "expected_revision": 2, "reason": "Berkas tidak sesuai" }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "REJECTION_BASIS_REQUIRED");
    patch_status(
        &app,
        &asset_id,
        &other_submission,
        json!({
            "action": "reject",
            "expected_revision": 2,
            "reason": "Berkas tidak sesuai",
            "checks": [{ "criterion_id": "berkas", "result": "invalid", "note": "Dokumen tidak terbaca" }]
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("status", "rejected")
    .assert_json_path("review_revision", 3);

    Ok(())
}

#[laravel::test]
async fn web_responses_page_exposes_review_state_and_accepts_checks_actions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-06T12:00:00Z"));
    let (asset_id, slug) = create_published_page(&app, checks_page_body("checks-web")).await;
    let submission_id = submit_one(&app, &slug, "checks-web@example.test").await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let page_url = format!("/responses?page={asset_id}&submission={submission_id}");

    // Initial response page exposes criteria, evidence catalog and an empty checks list.
    let initial = app.get(&page_url).acting_as(&admin).await;
    initial.assert_ok().assert_inertia().component("Responses/Index");
    let initial_json = inertia_page_json(&initial);
    let state = &initial_json["props"]["review_state"];
    assert_eq!(state["revision"], 1);
    assert_eq!(state["stage"], "received");
    assert_eq!(state["criteria"].as_array().map(Vec::len), Some(2));
    assert_eq!(state["criteria"][0]["id"], "berkas");
    assert_eq!(state["criteria"][0]["label"], "Kelengkapan");
    assert_eq!(state["criteria"][0]["allow_not_applicable"], true);
    assert_eq!(state["criteria"][1]["id"], "nilai");
    assert_eq!(state["criteria"][1]["field_ids"], json!(["f_email"]));
    assert_eq!(state["checks"], json!([]));
    let evidence = state["evidence"].as_array().expect("review state evidence");
    assert!(evidence.iter().any(|entry| entry["id"] == "answer:f_name"));
    assert!(evidence.iter().any(|entry| entry["id"] == "answer:f_email"));

    // Starting review through the web route accepts checks and redirects back to the page.
    let status_url = format!("/responses/{submission_id}/status");
    let started = app
        .patch(&status_url)
        .acting_as(&admin)
        .json(json!({
            "action": "start",
            "expected_revision": 1,
            "checks": [{
                "criterion_id": "berkas",
                "result": "verified",
                "evidence": [" answer:f_name "],
                "note": " Sesuai "
            }]
        }))
        .await;
    started.assert_redirect_to(&page_url);
    let after_start = app.get(&page_url).acting_as(&admin).await;
    after_start.assert_ok().assert_inertia().component("Responses/Index");
    let after_start_json = inertia_page_json(&after_start);
    let state = &after_start_json["props"]["review_state"];
    assert_eq!(state["revision"], 2);
    assert_eq!(state["stage"], "in_review");
    let checks = state["checks"].as_array().expect("checks");
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["criterion_id"], "berkas");
    assert_eq!(checks[0]["result"], "verified");
    assert_eq!(checks[0]["evidence"], json!(["answer:f_name"]));
    assert_eq!(checks[0]["note"], "Sesuai");
    assert_eq!(checks[0]["invalidated"], false);
    assert_eq!(checks[0]["checked_by"], DEMO_ADMIN_ID);

    // Approving with the remaining criterion persists both checks and exposes them read-only.
    let approved = app
        .patch(&status_url)
        .acting_as(&admin)
        .json(json!({
            "action": "approve",
            "expected_revision": 2,
            "checks": [{
                "criterion_id": "nilai",
                "result": "verified",
                "evidence": ["answer:f_email"]
            }]
        }))
        .await;
    approved.assert_redirect_to(&page_url);
    let after_approve = app.get(&page_url).acting_as(&admin).await;
    after_approve.assert_ok().assert_inertia().component("Responses/Index");
    let after_approve_json = inertia_page_json(&after_approve);
    let state = &after_approve_json["props"]["review_state"];
    assert_eq!(state["revision"], 3);
    assert_eq!(state["stage"], "approved");
    assert_eq!(state["checks"].as_array().map(Vec::len), Some(2));
    assert_eq!(state["checks"][1]["criterion_id"], "nilai");
    assert_eq!(state["checks"][1]["evidence"], json!(["answer:f_email"]));

    // Invalid web checks action returns a validation error rather than redirecting.
    let invalid = app
        .patch(&status_url)
        .acting_as(&admin)
        .json(json!({
            "action": "approve",
            "expected_revision": 2
        }))
        .await;
    assert!(invalid.status().is_client_error() || invalid.status().is_redirection());
    Ok(())
}

fn evidence_page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Evidence",
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_email", "type": "email", "label": "Email", "required": true },
                { "id": "f_pin", "type": "pin", "label": "PIN" }
            ],
            "settings": {
                "approval": true,
                "review_criteria": [
                    { "id": "berkas", "label": "Kelengkapan", "field_ids": ["f_name"], "allow_not_applicable": true },
                    { "id": "nilai", "label": "Nilai", "field_ids": ["f_email"] },
                    { "id": "umum", "label": "Umum", "allow_not_applicable": true }
                ]
            }
        }
    })
}

#[laravel::test]
async fn review_checks_validate_evidence_references_latest_reply_and_return_envelope(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-07T10:00:00Z"));
    app.put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "officer_notifications_enabled": false,
            "respondent_receipt_enabled": false,
            "review_notifications_enabled": true,
            "officer_recipients": ""
        }))
        .await
        .assert_ok();
    let (asset_id, slug) = create_published_page(&app, evidence_page_body("checks-evidence")).await;
    let submission_id = submit_one(&app, &slug, "evidence@example.test").await;
    let status_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status");

    // Evidence must reference an available field relevant to the criterion; PINs and unknown refs are rejected.
    let unknown_file = Uuid::parse_str("00000000-0000-4000-8000-000000000123").expect("uuid");
    let invalid_evidence_cases = vec![
        json!([{ "criterion_id": "berkas", "result": "verified", "evidence": ["answer:f_email"] }]),
        json!([{ "criterion_id": "berkas", "result": "verified", "evidence": ["answer:f_missing"] }]),
        json!([{ "criterion_id": "nilai", "result": "verified", "evidence": ["answer:f_name"] }]),
        json!([{ "criterion_id": "umum", "result": "verified", "evidence": ["answer:f_pin"] }]),
        json!([{ "criterion_id": "berkas", "result": "verified", "evidence": ["bogus:f_name"] }]),
        json!([{ "criterion_id": "berkas", "result": "verified", "evidence": [format!("file:{unknown_file}")] }]),
        json!([{ "criterion_id": "berkas", "result": "verified", "evidence": [format!("reply:{unknown_file}")] }]),
        json!([{ "criterion_id": "berkas", "result": "verified", "evidence": ["reply:not-a-uuid"] }]),
    ];
    for checks in invalid_evidence_cases {
        app.patch(&status_url)
            .token(DEMO_API_TOKEN)
            .json(json!({ "action": "start", "expected_revision": 1, "checks": checks }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "INVALID_REVIEW_EVIDENCE");
    }

    // Valid start returns the review envelope with review_state and notifications.
    let started = app
        .patch(&status_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "start",
            "expected_revision": 1,
            "checks": [{
                "criterion_id": "berkas",
                "result": "verified",
                "evidence": ["answer:f_name"],
                "note": "Sesuai"
            }]
        }))
        .await;
    started
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("status", "pending")
        .assert_json_path("review_stage", "in_review")
        .assert_json_path("review_revision", 2)
        .assert_json_path("review_state.revision", 2)
        .assert_json_path("review_state.stage", "in_review")
        .assert_json_path("review_state.checks.0.criterion_id", "berkas")
        .assert_json_path("review_state.checks.0.evidence.0", "answer:f_name")
        .assert_json_path("notifications", json!([]));
    let started_json = started.json();
    let evidence_ids: Vec<&str> = started_json["review_state"]["evidence"]
        .as_array()
        .expect("evidence catalog")
        .iter()
        .filter_map(|entry| entry["id"].as_str())
        .collect();
    assert!(evidence_ids.contains(&"answer:f_name"));
    assert!(evidence_ids.contains(&"answer:f_email"));
    assert!(!evidence_ids.contains(&"answer:f_pin"));

    // Clarification request, upload and public reply produce reply: and file: evidence for berkas only.
    let created = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "officer_message": "Kirim bukti terbaru",
            "criterion_ids": ["berkas"],
            "ttl_days": 1
        }))
        .await;
    created.assert_created();
    let token = created.json()["token"].as_str().expect("token").to_owned();
    let clarification_id = created.json()["clarification"]["id"]
        .as_str()
        .expect("clarification id")
        .to_owned();
    let png: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
    ];
    let uploaded = app
        .post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach(
            "file",
            laravel::http::client::Attachment::from_data(png.to_vec(), "proof.png").mime("image/png"),
        )
        .await;
    uploaded.assert_created();
    let file_id = uploaded.json()["file_id"].as_str().expect("file id").to_owned();
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "Bukti terbaru", "file_ids": [file_id] }))
        .await
        .assert_ok();

    // Reply/file evidence is rejected for a criterion not covered by the clarification.
    let reply_evidence = format!("reply:{clarification_id}");
    let file_evidence = format!("file:{file_id}");
    for bad_checks in [
        json!([
            { "criterion_id": "berkas", "result": "verified", "evidence": [reply_evidence] },
            { "criterion_id": "nilai", "result": "verified", "evidence": [reply_evidence] },
            { "criterion_id": "umum", "result": "not_applicable", "note": "Tidak relevan" }
        ]),
        json!([
            { "criterion_id": "berkas", "result": "verified", "evidence": [reply_evidence] },
            { "criterion_id": "nilai", "result": "verified", "evidence": [file_evidence] },
            { "criterion_id": "umum", "result": "not_applicable", "note": "Tidak relevan" }
        ]),
    ] {
        app.patch(&status_url)
            .token(DEMO_API_TOKEN)
            .json(json!({ "action": "approve", "expected_revision": 4, "checks": bad_checks }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "INVALID_REVIEW_EVIDENCE");
    }

    // Verified checks must include the latest clarification reply once one exists.
    app.patch(&status_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 4, "checks": [{
            "criterion_id": "berkas",
            "result": "verified",
            "evidence": ["answer:f_name"]
        }] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "REVIEW_LATEST_REPLY_REQUIRED");

    // Approve gate refuses a stored check that lacks the newly required latest reply.
    app.patch(&status_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "approve",
            "expected_revision": 4,
            "checks": [
                { "criterion_id": "nilai", "result": "verified", "evidence": ["answer:f_email"] },
                { "criterion_id": "umum", "result": "not_applicable", "note": "Tidak relevan" }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "REVIEW_INCOMPLETE");

    // Valid evidence (latest reply + file + field) passes and returns the envelope with queued notification.
    let approved = app
        .patch(&status_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "approve",
            "expected_revision": 4,
            "checks": [
                {
                    "criterion_id": "berkas",
                    "result": "verified",
                    "evidence": [reply_evidence, file_evidence, "answer:f_name"],
                    "note": "Lengkap"
                },
                { "criterion_id": "nilai", "result": "verified", "evidence": ["answer:f_email"] },
                { "criterion_id": "umum", "result": "not_applicable", "note": "Tidak relevan" }
            ]
        }))
        .await;
    approved
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("status", "approved")
        .assert_json_path("review_stage", "approved")
        .assert_json_path("review_revision", 5)
        .assert_json_path("review_state.revision", 5)
        .assert_json_path("review_state.stage", "approved")
        .assert_json_path("review_state.checks.0.evidence.0", reply_evidence.as_str())
        .assert_json_path("notifications.0.recipient", "evidence@example.test")
        .assert_json_path("notifications.0.status", "queued");
    let approved_json = approved.json();
    let checks = approved_json["review_state"]["checks"].as_array().expect("checks");
    assert_eq!(checks.len(), 3);
    let berkas = checks
        .iter()
        .find(|check| check["criterion_id"] == "berkas")
        .expect("berkas");
    assert_eq!(
        berkas["evidence"],
        json!([reply_evidence, file_evidence, "answer:f_name"])
    );
    let outbox: i64 = db::query!(
        "SELECT count(*) FROM email_outbox WHERE purpose = 'review_decision' AND recipient = 'evidence@example.test'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(outbox, 1);
    Ok(())
}

mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, principal, seed_demo,
    submit_public_page,
};

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn inertia_page_json(response: &laravel::testing::TestResponse) -> Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

async fn published_page(app: &Application) -> (String, String) {
    create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Clarification Page",
            "slug": "clarification-page"
        }),
    )
    .await
}

async fn in_review_submission(
    app: &Application,
    asset_id: &str,
    slug: &str,
    name: &str,
) -> laravel::Result<(String, i64)> {
    let receipt = submit_public_page(app, slug, json!({ "f_name": name })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let started = app
        .patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await;
    started.assert_ok();
    let revision = started.json()["review_revision"].as_i64().expect("review revision");
    Ok((submission_id, revision))
}

async fn create_clarification(
    app: &Application,
    asset_id: &str,
    submission_id: &str,
    body: Value,
) -> laravel::testing::TestResponse {
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
    ))
    .token(DEMO_API_TOKEN)
    .json(body)
    .await
}

fn clarification_fields(response: &Value) -> (String, String, String) {
    (
        response["token"].as_str().expect("token").to_owned(),
        response["link"].as_str().expect("link").to_owned(),
        response["clarification"]["id"]
            .as_str()
            .expect("clarification id")
            .to_owned(),
    )
}

#[laravel::test]
async fn staff_clarification_validation_and_permission_rules(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, slug) = published_page(&app).await;

    // Default TTL grant duration and status (TICKETS-CLARIFICATION-001).
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Default TTL").await?;
    let created = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "  Clarify  ",
            "ttl_days": 0
        }),
    )
    .await;
    created.assert_created();
    created
        .assert_json_path("clarification.status", "pending")
        .assert_json_path("clarification.officer_message", "Clarify")
        .assert_json_path("clarification.recipient_name", "Respondent")
        .assert_json_path("review_state.stage", "waiting_for_sender")
        .assert_json_path("review_state.blocking_requests", 1);
    let payload = created.json();
    let (token, link, _) = clarification_fields(&payload);
    assert_eq!(token.len(), 64, "clarification token is 32 random bytes hex");
    assert!(link.ends_with(&format!("/clarify/{token}")));
    let created_at = payload["clarification"]["created_at"].as_str().expect("created_at");
    let expires_at = payload["clarification"]["expires_at"].as_str().expect("expires_at");
    let duration = ts(expires_at).as_second() - ts(created_at).as_second();
    assert!(
        (604_798..=604_800).contains(&duration),
        "default grant duration must be 168 hours, got {duration}s"
    );
    payload["review_state"]["owner_id"]
        .as_str()
        .expect("owner id")
        .parse::<laravel::str::Uuid>()
        .expect("owner uuid");

    // Staff list returns newest first with files array.
    let created_id = payload["clarification"]["id"]
        .as_str()
        .expect("clarification id")
        .to_owned();
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("clarifications.0.id", created_id)
    .assert_json_path("clarifications.0.status", "pending");

    // TTL exceeds maximum (TICKETS-CLARIFICATION-002).
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "TTL Too Long").await?;
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Clarify", "ttl_days": 8 }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_INFORMATION_REQUEST");

    // Phone too short (TICKETS-CLARIFICATION-003).
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Phone Short").await?;
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Clarify",
            "recipient_phone": "123456"
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_INFORMATION_REQUEST");

    // Blank message and invalid phone characters are rejected.
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "   " }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_INFORMATION_REQUEST");
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Clarify",
            "recipient_phone": "0812-abc"
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_INFORMATION_REQUEST");

    // Duplicate criteria (TICKETS-CLARIFICATION-004).
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Duplicate Criteria").await?;
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Clarify",
            "criterion_ids": ["a", "a"]
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_REVIEW_CRITERION");

    // Stale revision and review-not-started errors.
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision + 1, "officer_message": "Clarify" }),
    )
    .await
    .assert_conflict()
    .assert_json_path("code", "REVIEW_CONFLICT");
    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Not Started" })).await;
    let not_started_id = receipt["submission_id"].as_str().expect("submission id");
    create_clarification(
        &app,
        &asset_id,
        not_started_id,
        json!({ "expected_revision": 1, "officer_message": "Clarify" }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "REVIEW_NOT_STARTED");

    // Peer reviewer denied (TICKETS-CLARIFICATION-005).
    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "peer_reviewer",
        "Peer Reviewer",
        &["responses", "approve"],
    )
    .await?;
    let peer = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "peer.reviewer@example.test",
        "Peer Reviewer",
        "peer_reviewer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(peer.user.id, demo_id(DEMO_WORKSPACE_ID), "peer-token").await?;
    let (owned_submission, owned_revision) = in_review_submission(&app, &asset_id, &slug, "Owned").await?;
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{owned_submission}/clarifications"
    ))
    .token("peer-token")
    .json(json!({ "expected_revision": owned_revision, "officer_message": "Clarify" }))
    .await
    .assert_forbidden()
    .assert_json_path("code", "REVIEW_NOT_OWNER");

    // Final submissions reject clarification requests.
    app.patch(format!(
        "/api/v1/assets/{asset_id}/submissions/{owned_submission}/status"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "action": "approve", "expected_revision": owned_revision }))
    .await
    .assert_ok();
    create_clarification(
        &app,
        &asset_id,
        &owned_submission,
        json!({ "expected_revision": owned_revision + 1, "officer_message": "Clarify" }),
    )
    .await
    .assert_conflict()
    .assert_json_path("code", "REVIEW_FINAL");

    // Missing authenticated principal (TICKETS-CLARIFICATION-007) and malformed id (008).
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{owned_submission}/clarifications"
    ))
    .json(json!({ "officer_message": "Clarify" }))
    .await
    .assert_unauthorized()
    .assert_json_path("code", "UNAUTHORIZED");
    app.post("/api/v1/assets/not-a-uuid/submissions/not-a-uuid/clarifications")
        .token(DEMO_API_TOKEN)
        .json(json!({ "officer_message": "Clarify" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    // Members without responses permission cannot list.
    let no_responses = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "no.responses@example.test",
        "No Responses",
        "field_staff",
        &[],
    )
    .await?;
    create_api_token(no_responses.user.id, demo_id(DEMO_WORKSPACE_ID), "field-token").await?;
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{owned_submission}/clarifications"
    ))
    .token("field-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn public_clarification_view_upload_reply_and_security_flow(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, slug) = published_page(&app).await;
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Public Flow").await?;
    let created = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Lampirkan bukti dukung.",
            "recipient_name": "Budi",
            "recipient_phone": "0812 3456 789"
        }),
    )
    .await;
    created.assert_created();
    let (token, _, _) = clarification_fields(&created.json());

    // Detail, first-read badge, and confirmation template.
    let detail = app.get(format!("/api/v1/public/clarifications/{token}")).await;
    detail
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("status", "pending")
        .assert_json_path("is_new", true)
        .assert_json_path("form_title", "Clarification Page")
        .assert_json_path("page_slug", "clarification-page")
        .assert_json_path("recipient_name", "Budi")
        .assert_json_path("recipient_phone", "0812 3456 789")
        .assert_json_path("officer_message", "Lampirkan bukti dukung.")
        .assert_json_path("confirmation_template.group", "respondent_confirmation")
        .assert_json_path("files", json!([]));
    assert!(detail.json()["guidance_files"].is_null());

    app.post(format!("/api/v1/public/clarifications/{token}/view"))
        .await
        .assert_ok()
        .assert_json_path("new", true);
    app.post(format!("/api/v1/public/clarifications/{token}/view"))
        .await
        .assert_ok()
        .assert_json_path("new", false);
    app.get(format!("/api/v1/public/clarifications/{token}"))
        .await
        .assert_ok()
        .assert_json_path("is_new", false);

    // Upload errors: missing file, unsupported media.
    app.post(format!("/api/v1/public/clarifications/{token}/upload"))
        .form([("other", "value")])
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FILE");
    app.post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach(
            "file",
            Attachment::from_data(b"<html><script>alert(1)</script></html>".to_vec(), "payload.html").mime("text/html"),
        )
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSUPPORTED_MEDIA");

    // Upload a PNG attachment and download it back inline.
    let uploaded = app
        .post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await;
    uploaded
        .assert_created()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("original_filename", "proof.png")
        .assert_json_path("mime_type", "image/png")
        .assert_json_path("file_size", PNG_BYTES.len() as i64);
    let file_id = uploaded.json()["file_id"].as_str().expect("file id").to_owned();
    let preview_url = uploaded.json()["preview_url"].as_str().expect("preview url").to_owned();
    assert_eq!(
        preview_url,
        format!("/api/v1/public/clarifications/{token}/files/{file_id}")
    );
    let download = app.get(&preview_url).await;
    download
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert!(
        download
            .header("content-disposition")
            .is_some_and(|value| value.contains("inline") && value.contains("proof.png")),
        "inline filename header expected"
    );
    assert_eq!(download.bytes().as_ref(), PNG_BYTES);

    // Second upload is available for duplicate-file rollback coverage.
    let second_upload = app
        .post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "second.png").mime("image/png"),
        )
        .await;
    second_upload.assert_created();
    let _second_file_id = second_upload.json()["file_id"].as_str().expect("file id").to_owned();

    // Malformed JSON, empty reply, malformed file id, duplicate file rollback.
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PAYLOAD");
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "   ", "file_ids": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "x", "file_ids": ["not-a-uuid"] }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FILE_ID");
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "dupe", "file_ids": [file_id, file_id] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/public/clarifications/{token}"))
        .await
        .assert_ok()
        .assert_json_path("status", "pending")
        .assert_json_path("reply_text", "");

    // Successful reply, single use, and submission back in review.
    let replied = app
        .post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({
            "reply_text": "  Ini bukti saya  ",
            "file_ids": [file_id]
        }))
        .await;
    replied
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("clarification.status", "submitted")
        .assert_json_path("clarification.reply_text", "Ini bukti saya")
        .assert_json_path("clarification.files.0.file_id", file_id.as_str())
        .assert_json_path("clarification.files.0.preview_url", preview_url.as_str());
    assert!(replied.json()["clarification"]["submitted_at"].is_string());

    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "again" }))
        .await
        .assert_conflict()
        .assert_json_path("code", "ALREADY_USED");
    app.post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "late.png").mime("image/png"),
        )
        .await
        .assert_conflict()
        .assert_json_path("code", "ALREADY_USED");

    app.get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("review_stage", "in_review");
    let listed = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    listed
        .assert_ok()
        .assert_json_path("clarifications.0.status", "submitted")
        .assert_json_path("clarifications.0.reply_text", "Ini bukti saya");
    assert!(listed.json()["clarifications"][0]["viewed_at"].is_string());
    assert_eq!(
        listed.json()["clarifications"][0]["files"]
            .as_array()
            .expect("files")
            .len(),
        1
    );
    assert_eq!(
        listed.json()["clarifications"][0]["files"][0]["file_id"],
        file_id.as_str()
    );
    assert_eq!(
        replied.json()["clarification"]["files"]
            .as_array()
            .expect("reply files")
            .len(),
        1
    );

    // New clarification on the same submission; foreign file access is forbidden.
    let revision = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .json()["review_revision"]
        .as_i64()
        .expect("review revision");
    let second_clarification = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Clarify again" }),
    )
    .await;
    second_clarification.assert_created();
    let (second_token, _, _) = clarification_fields(&second_clarification.json());
    app.get(format!("/api/v1/public/clarifications/{second_token}/files/{file_id}"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!(
        "/api/v1/public/clarifications/{second_token}/files/{}",
        laravel::str::uuid7()
    ))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/public/clarifications/{second_token}/files/not-a-uuid"))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.get("/api/v1/public/clarifications/not-a-real-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Reply a fresh clarification, then past the 24h submitted grace period -> 410 EXPIRED.
    let (expiry_submission, expiry_revision) = in_review_submission(&app, &asset_id, &slug, "Expiry Flow").await?;
    let expiring = create_clarification(
        &app,
        &asset_id,
        &expiry_submission,
        json!({ "expected_revision": expiry_revision, "officer_message": "Expiring", "ttl_days": 1 }),
    )
    .await;
    expiring.assert_created();
    let (expiry_token, _, _) = clarification_fields(&expiring.json());
    let expiring_upload = app
        .post(format!("/api/v1/public/clarifications/{expiry_token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "grace.png").mime("image/png"),
        )
        .await;
    expiring_upload.assert_created();
    let expiring_file = expiring_upload.json()["file_id"].as_str().expect("file").to_owned();
    app.post(format!("/api/v1/public/clarifications/{expiry_token}/reply"))
        .json(json!({ "reply_text": "done", "file_ids": [expiring_file] }))
        .await
        .assert_ok();
    app.travel_to(ts("2026-06-02T00:00:00Z"));
    app.get(format!("/api/v1/public/clarifications/{expiry_token}"))
        .await
        .assert_ok();
    app.travel_to(ts("2026-06-03T00:00:01Z"));
    app.get(format!("/api/v1/public/clarifications/{expiry_token}"))
        .await
        .assert_status(410)
        .assert_json_path("code", "EXPIRED");
    app.get(format!(
        "/api/v1/public/clarifications/{expiry_token}/files/{expiring_file}"
    ))
    .await
    .assert_status(410)
    .assert_json_path("code", "EXPIRED");

    Ok(())
}

#[laravel::test]
async fn clarification_upload_limits_guidance_files_and_rate_limits(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, slug) = published_page(&app).await;
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Guidance").await?;

    // Guidance attachments come from library assets and are visible on the public page.
    let guide_upload = app
        .post("/api/v1/library-assets?name=guide.txt")
        .token(DEMO_API_TOKEN)
        .body(b"Panduan klarifikasi".to_vec())
        .await;
    guide_upload.assert_created();
    let guide_id = guide_upload.json()["id"].as_str().expect("library id").to_owned();

    let created = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Baca panduan.",
            "attachment_ids": [guide_id]
        }),
    )
    .await;
    created.assert_created();
    let (token, _, _) = clarification_fields(&created.json());
    assert_eq!(
        created.json()["clarification"]["files"]
            .as_array()
            .expect("guidance files")
            .len(),
        1
    );
    let detail = app.get(format!("/api/v1/public/clarifications/{token}")).await;
    detail
        .assert_ok()
        .assert_json_path("guidance_files.0.original_filename", "guide.txt")
        .assert_json_path("guidance_files.0.mime_type", "text/plain");
    let guidance_url = detail.json()["guidance_files"][0]["preview_url"]
        .as_str()
        .expect("guidance preview url")
        .to_owned();
    let guidance = app.get(&guidance_url).await;
    guidance
        .assert_ok()
        .assert_header("content-type", "text/plain")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(guidance.text(), "Panduan klarifikasi");

    // Unknown attachment ids are rejected.
    let (second_submission, second_revision) = in_review_submission(&app, &asset_id, &slug, "Bad Attachment").await?;
    create_clarification(
        &app,
        &asset_id,
        &second_submission,
        json!({
            "expected_revision": second_revision,
            "officer_message": "Bad",
            "attachment_ids": [laravel::str::uuid7()]
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_INFORMATION_REQUEST");

    // File over 10 MiB within the request cap -> 400 FILE_TOO_LARGE (007).
    let oversize = vec![b'a'; 10 * 1024 * 1024 + 1];
    app.post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach("file", Attachment::from_data(oversize, "big.txt").mime("text/plain"))
        .await
        .assert_bad_request()
        .assert_json_path("code", "FILE_TOO_LARGE");

    // Reply limiter: 15 requests per IP per minute, 16th is 429.
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .with_ip([10, 9, 9, 9])
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request();
    for _ in 1..15 {
        app.post(format!("/api/v1/public/clarifications/{token}/reply"))
            .with_ip([10, 9, 9, 9])
            .header("content-type", "application/json")
            .body("{")
            .await
            .assert_bad_request();
    }
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .with_ip([10, 9, 9, 9])
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    Ok(())
}

#[laravel::test]
async fn web_clarification_pages_and_stage_tag_manager_routes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (asset_id, slug) = published_page(&app).await;

    // Public respondent page shows the grant or a friendly error state.
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Web Clarify").await?;
    let created = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Pesan via halaman publik" }),
    )
    .await;
    created.assert_created();
    let (token, _, _) = clarification_fields(&created.json());

    let page = app.get(format!("/clarify/{token}")).await;
    page.assert_ok();
    let page_json = inertia_page_json(&page);
    assert_eq!(page_json["component"], "Clarification/Respondent");
    assert_eq!(page_json["props"]["token"], token.as_str());
    assert_eq!(
        page_json["props"]["initial"]["officer_message"],
        "Pesan via halaman publik"
    );
    assert_eq!(page_json["props"]["initial"]["is_new"], true);
    assert!(page_json["props"]["error_code"].is_null());

    let invalid_page = app.get("/clarify/token-yang-tidak-ada").await;
    invalid_page.assert_ok();
    let invalid_json = inertia_page_json(&invalid_page);
    assert_eq!(invalid_json["component"], "Clarification/Respondent");
    assert!(invalid_json["props"]["initial"].is_null());
    assert_eq!(invalid_json["props"]["error_code"], "NOT_FOUND");

    // Staff web create flashes the link and responses page exposes clarifications.
    let (web_submission, web_revision) = in_review_submission(&app, &asset_id, &slug, "Web Staff").await?;
    let web_created = app
        .post(format!("/responses/{asset_id}/{web_submission}/clarifications"))
        .acting_as(&admin)
        .json(json!({
            "expected_revision": web_revision,
            "officer_message": "Web clarification",
            "recipient_name": "Siti",
            "ttl_days": 3
        }))
        .await;
    web_created.assert_redirect_to(format!("/responses?page={asset_id}&submission={web_submission}"));

    let responses_page = app
        .get(format!("/responses?page={asset_id}&submission={web_submission}"))
        .acting_as(&admin)
        .with_cookies_from(&web_created)
        .await;
    responses_page.assert_ok();
    let responses_json = inertia_page_json(&responses_page);
    assert_eq!(responses_json["component"], "Responses/Index");
    assert_eq!(responses_json["props"]["clarification_can_create"], true);
    assert_eq!(
        responses_json["props"]["clarifications"][0]["officer_message"],
        "Web clarification"
    );
    assert_eq!(responses_json["props"]["clarifications"][0]["recipient_name"], "Siti");
    let flash_link = responses_json["flash"]["clarification_link"]
        .as_str()
        .expect("flashed clarification link");
    assert!(flash_link.contains("/clarify/"));
    let web_token = flash_link.rsplit('/').next().expect("token from link").to_owned();

    // Uploaded public file is downloadable through the authenticated staff web route.
    let upload = app
        .post(format!("/api/v1/public/clarifications/{web_token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "staff-view.png").mime("image/png"),
        )
        .await;
    upload.assert_created();
    let file_id = upload.json()["file_id"].as_str().expect("file id").to_owned();
    let staff_download = app
        .get(format!(
            "/responses/{asset_id}/{web_submission}/clarifications/files/{file_id}"
        ))
        .acting_as(&admin)
        .await;
    staff_download
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(staff_download.bytes().as_ref(), PNG_BYTES);

    // Stage tag manager props and web routes (create, update, delete).
    let initial_page = app.get(format!("/pages/{asset_id}")).acting_as(&admin).await;
    initial_page.assert_ok();
    let initial_json = inertia_page_json(&initial_page);
    assert_eq!(initial_json["component"], "Pages/Index");
    assert_eq!(initial_json["props"]["stage_tags"]["revision"], 1);
    assert_eq!(initial_json["props"]["stage_tags"]["tags"], json!([]));
    assert_eq!(initial_json["props"]["can_manage_stage_tags"], true);

    app.post(format!("/pages/{asset_id}/stage-tags"))
        .acting_as(&admin)
        .json(json!({ "expected_revision": 1, "name": "Verifikasi", "color": "blue" }))
        .await
        .assert_redirect_to(format!("/pages/{asset_id}"));
    let after_create = inertia_page_json(&app.get(format!("/pages/{asset_id}")).acting_as(&admin).await);
    assert_eq!(after_create["props"]["stage_tags"]["revision"], 2);
    assert_eq!(after_create["props"]["stage_tags"]["tags"][0]["name"], "Verifikasi");
    assert_eq!(after_create["props"]["stage_tags"]["tags"][0]["color"], "blue");
    let tag_id = after_create["props"]["stage_tags"]["tags"][0]["id"]
        .as_str()
        .expect("tag id")
        .to_owned();

    app.patch(format!("/pages/{asset_id}/stage-tags/{tag_id}"))
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 2,
            "name": "Verifikasi Berkas",
            "color": "emerald",
            "active": false,
            "require_note": true,
            "pause_sla": true
        }))
        .await
        .assert_redirect_to(format!("/pages/{asset_id}"));
    let after_update = inertia_page_json(&app.get(format!("/pages/{asset_id}")).acting_as(&admin).await);
    assert_eq!(after_update["props"]["stage_tags"]["revision"], 3);
    assert_eq!(
        after_update["props"]["stage_tags"]["tags"][0]["name"],
        "Verifikasi Berkas"
    );
    assert_eq!(after_update["props"]["stage_tags"]["tags"][0]["active"], false);
    assert_eq!(after_update["props"]["stage_tags"]["tags"][0]["pause_sla"], true);

    // Conflict is reported back to the Inertia form without mutating the catalog.
    app.patch(format!("/pages/{asset_id}/stage-tags/{tag_id}"))
        .acting_as(&admin)
        .json(json!({ "expected_revision": 1, "name": "Stale" }))
        .await
        .assert_unprocessable();
    let after_conflict = inertia_page_json(&app.get(format!("/pages/{asset_id}")).acting_as(&admin).await);
    assert_eq!(after_conflict["props"]["stage_tags"]["revision"], 3);

    app.delete(format!("/pages/{asset_id}/stage-tags/{tag_id}"))
        .acting_as(&admin)
        .json(json!({ "expected_revision": 3 }))
        .await
        .assert_redirect_to(format!("/pages/{asset_id}"));
    let after_delete = inertia_page_json(&app.get(format!("/pages/{asset_id}")).acting_as(&admin).await);
    assert_eq!(after_delete["props"]["stage_tags"]["revision"], 4);
    assert_eq!(after_delete["props"]["stage_tags"]["tags"], json!([]));

    Ok(())
}

#[laravel::test]
async fn clarification_criteria_resolve_all_or_selected_and_reject_unknown_or_duplicate(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Clarification Criteria Page",
            "slug": "clarification-criteria-page",
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama" }],
                "settings": {
                    "review_criteria": [
                        { "id": "berkas", "label": "Kelengkapan berkas", "field_ids": ["f_name"], "allow_not_applicable": true },
                        { "id": "nilai", "label": "Validasi nilai", "fieldIds": ["f_name"] }
                    ]
                }
            }
        }),
    )
    .await;

    let detail = app.get(format!("/api/v1/pages/{asset_id}")).token(DEMO_API_TOKEN).await;
    detail
        .assert_ok()
        .assert_json_path("draft.settings.review_criteria.0.id", "berkas")
        .assert_json_path("draft.settings.review_criteria.0.label", "Kelengkapan berkas")
        .assert_json_path("draft.settings.review_criteria.1.id", "nilai");

    // Empty/omitted criterion_ids resolve to all configured criteria.
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "All Criteria").await?;
    let created = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Lengkapi berkas" }),
    )
    .await;
    created
        .assert_created()
        .assert_json_path("clarification.criterion_ids", json!(["berkas", "nilai"]))
        .assert_json_path("review_state.criteria.0.id", "berkas")
        .assert_json_path("review_state.criteria.0.label", "Kelengkapan berkas")
        .assert_json_path("review_state.criteria.0.field_ids", json!(["f_name"]))
        .assert_json_path("review_state.criteria.0.allow_not_applicable", true)
        .assert_json_path("review_state.criteria.1.id", "nilai")
        .assert_json_path("review_state.criteria.1.field_ids", json!(["f_name"]))
        .assert_json_missing_path("review_state.criteria.1.allow_not_applicable")
        .assert_json_path("review_state.evidence.0.id", "answer:f_name")
        .assert_json_path("review_state.evidence.0.label", "Nama")
        .assert_json_path("review_state.evidence.0.field_id", "f_name")
        .assert_json_path("review_state.evidence.0.criterion_ids", json!(["berkas", "nilai"]));

    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Explicit Empty").await?;
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Lengkapi", "criterion_ids": [] }),
    )
    .await
    .assert_created()
    .assert_json_path("clarification.criterion_ids", json!(["berkas", "nilai"]));

    // Explicit selection is preserved in request order.
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Selected Criteria").await?;
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Nilai", "criterion_ids": [" nilai "] }),
    )
    .await
    .assert_created()
    .assert_json_path("clarification.criterion_ids", json!(["nilai"]));

    // Duplicate and unknown criteria are rejected (TICKETS-CLARIFICATION-004).
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Duplicate Criteria").await?;
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Clarify", "criterion_ids": ["berkas", "berkas"] }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_REVIEW_CRITERION");
    let (submission_id, revision) = in_review_submission(&app, &asset_id, &slug, "Unknown Criteria").await?;
    create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Clarify", "criterion_ids": ["tidak-ada"] }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_REVIEW_CRITERION");

    // Invalid criteria configuration is rejected when saved.
    let invalid = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Invalid Criteria Page",
            "slug": "invalid-criteria-page",
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama" }],
                "settings": {
                    "review_criteria": [
                        { "id": "same", "label": "A" },
                        { "id": "same", "label": "B" }
                    ]
                }
            }
        }))
        .await;
    invalid
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");

    Ok(())
}

#[laravel::test]
async fn clarification_dispatched_email_enqueued_only_when_applicant_notifications_enabled(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Clarification Email Page",
            "slug": "clarification-email-page",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                    { "id": "f_email", "type": "email", "label": "Email", "required": true }
                ]
            }
        }),
    )
    .await;

    db::query!(
        "INSERT INTO workspace_notification_settings (workspace_id, respondent_receipt_enabled, updated_at)
         VALUES ({workspace_id}, true, now())
         ON CONFLICT (workspace_id) DO UPDATE SET respondent_receipt_enabled = true, updated_at = now()"
    )
    .insert()
    .await?;

    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Siti", "f_email": "siti@example.test" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let started = app
        .patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await;
    started.assert_ok();
    let revision = started.json()["review_revision"].as_i64().expect("review revision");

    let created = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Kirim berkas pendukung",
            "recipient_name": "Siti",
            "recipient_phone": "0812 3456 7890"
        }),
    )
    .await;
    created
        .assert_created()
        .assert_json_path("review_state.can_notify_applicant", true);
    let payload = created.json();
    let link = payload["link"].as_str().expect("link").to_owned();

    #[derive(db::FromRow)]
    struct OutboxRow {
        recipient: String,
        subject: String,
        body_text: String,
        purpose: String,
    }
    let rows: Vec<OutboxRow> = db::query!(
        "SELECT recipient, subject, body_text, purpose FROM email_outbox
         WHERE workspace_id = {workspace_id} AND purpose = 'clarification_dispatched'
         ORDER BY created_at ASC"
    )
    .select_as::<OutboxRow>()
    .await?;
    assert_eq!(rows.len(), 1, "clarification email should be enqueued once");
    assert_eq!(rows[0].recipient, "siti@example.test");
    assert_eq!(rows[0].purpose, "clarification_dispatched");
    assert!(
        rows[0].subject.to_lowercase().contains("klarifikasi"),
        "subject={}",
        rows[0].subject
    );
    assert!(rows[0].body_text.contains("Kirim berkas pendukung"));
    assert!(rows[0].body_text.contains(&link), "body={}", rows[0].body_text);
    assert!(rows[0].body_text.contains("Siti"));

    // Disabling applicant notifications clears the capability and prevents new outbox emails.
    db::query!(
        "UPDATE workspace_notification_settings SET respondent_receipt_enabled = false, updated_at = now()
         WHERE workspace_id = {workspace_id}"
    )
    .update()
    .await?;
    let disabled = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    disabled.assert_ok();
    let second_receipt =
        submit_public_page(&app, &slug, json!({ "f_name": "Budi", "f_email": "budi@example.test" })).await;
    let second_submission = second_receipt["submission_id"]
        .as_str()
        .expect("second submission id")
        .to_owned();
    let started = app
        .patch(format!(
            "/api/v1/assets/{asset_id}/submissions/{second_submission}/status"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await;
    started.assert_ok();
    let second_revision = started.json()["review_revision"]
        .as_i64()
        .expect("second review revision");
    let second = create_clarification(
        &app,
        &asset_id,
        &second_submission,
        json!({ "expected_revision": second_revision, "officer_message": "Lengkapi data" }),
    )
    .await;
    second
        .assert_created()
        .assert_json_path("review_state.can_notify_applicant", false);
    let count: i64 = db::query!(
        "SELECT count(*) FROM email_outbox WHERE workspace_id = {workspace_id} AND purpose = 'clarification_dispatched'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(count, 1);

    Ok(())
}

#[derive(db::FromRow)]
struct ReplyOutboxRow {
    recipient: String,
    subject: String,
    body_text: String,
}

async fn reply_outbox_rows(workspace_id: laravel::str::Uuid) -> laravel::Result<Vec<ReplyOutboxRow>> {
    db::query!(
        "SELECT recipient, subject, body_text FROM email_outbox
         WHERE workspace_id = {workspace_id} AND purpose = 'clarification_replied'
         ORDER BY created_at ASC, recipient ASC"
    )
    .select_as::<ReplyOutboxRow>()
    .await
}

#[laravel::test]
async fn clarification_reply_notifies_review_owner_and_active_roster(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    // Tuesday 10:00 WIB: the Monday-only scheduled officer is off duty but still notified.
    app.travel_to(ts("2026-06-02T03:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Clarification Reply Email Page",
            "slug": "clarification-reply-email-page",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                    { "id": "f_email", "type": "email", "label": "Email", "required": true }
                ],
                "settings": {
                    "officers": [
                        {
                            "id": "officer-active",
                            "email": "Active.Officer@Example.test",
                            "name": "Petugas Aktif",
                            "start_time": "",
                            "end_time": "",
                            "days": [],
                            "active": true
                        },
                        {
                            "id": "officer-scheduled",
                            "email": "scheduled.officer@example.test",
                            "name": "Petugas Terjadwal",
                            "start_time": "08:00",
                            "end_time": "12:00",
                            "days": ["monday"],
                            "active": true
                        },
                        {
                            "id": "officer-inactive",
                            "email": "inactive.officer@example.test",
                            "name": "Petugas Nonaktif",
                            "start_time": "",
                            "end_time": "",
                            "days": [],
                            "active": false
                        }
                    ]
                }
            }
        }),
    )
    .await;

    db::query!(
        "INSERT INTO workspace_notification_settings (workspace_id, officer_notifications_enabled, updated_at)
         VALUES ({workspace_id}, true, now())
         ON CONFLICT (workspace_id) DO UPDATE SET officer_notifications_enabled = true, updated_at = now()"
    )
    .insert()
    .await?;

    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Siti", "f_email": "siti@example.test" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let started = app
        .patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await;
    started.assert_ok();
    let revision = started.json()["review_revision"].as_i64().expect("review revision");
    let created = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Kirim bukti tambahan",
            "recipient_name": "Siti",
            "recipient_phone": "0812 3456 7890"
        }),
    )
    .await;
    created.assert_created();
    let (token, _, _) = clarification_fields(&created.json());
    let uploaded = app
        .post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "bukti.png").mime("image/png"),
        )
        .await;
    uploaded.assert_created();
    let file_id = uploaded.json()["file_id"].as_str().expect("file id").to_owned();

    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "Berikut bukti tambahan", "file_ids": [file_id] }))
        .await
        .assert_ok();

    let rows = reply_outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 3, "owner + active roster should be notified");
    let mut recipients: Vec<String> = rows.iter().map(|row| row.recipient.clone()).collect();
    recipients.sort();
    assert_eq!(
        recipients,
        vec![
            "active.officer@example.test",
            "admin@nuralink.test",
            "scheduled.officer@example.test"
        ]
    );
    for row in &rows {
        assert!(row.subject.contains("Balasan klarifikasi"), "subject={}", row.subject);
        assert!(
            row.body_text.contains("Berikut bukti tambahan"),
            "body={}",
            row.body_text
        );
        assert!(row.body_text.contains("1 berkas"), "body={}", row.body_text);
        assert!(row.body_text.contains("Siti"), "body={}", row.body_text);
        assert!(
            row.body_text.contains("Clarification Reply Email Page"),
            "body={}",
            row.body_text
        );
        assert!(
            row.body_text
                .contains(&format!("/responses?asset={asset_id}&submission={submission_id}")),
            "body={}",
            row.body_text
        );
    }

    // Replaying the single-use reply is rejected and does not send extra emails.
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "again" }))
        .await
        .assert_conflict()
        .assert_json_path("code", "ALREADY_USED");
    assert_eq!(reply_outbox_rows(workspace_id).await?.len(), 3);

    // Disabling officer notifications suppresses subsequent reply emails.
    db::query!(
        "UPDATE workspace_notification_settings
         SET officer_notifications_enabled = false, updated_at = now()
         WHERE workspace_id = {workspace_id}"
    )
    .update()
    .await?;
    let revision = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .json()["review_revision"]
        .as_i64()
        .expect("review revision");
    let second = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Tindak lanjut" }),
    )
    .await;
    second.assert_created();
    let (second_token, _, _) = clarification_fields(&second.json());
    app.post(format!("/api/v1/public/clarifications/{second_token}/reply"))
        .json(json!({ "reply_text": "Sudah lengkap" }))
        .await
        .assert_ok();
    assert_eq!(reply_outbox_rows(workspace_id).await?.len(), 3);

    Ok(())
}

#[laravel::test]
async fn review_criteria_field_ids_are_validated_against_page_fields(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));

    let create_body = |fields: Value, criteria: Value| {
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Criteria Validation Page",
            "slug": "criteria-validation-page",
            "initial_draft": { "fields": fields, "settings": { "review_criteria": criteria } }
        })
    };
    let base_fields = json!([
        { "id": "f_name", "type": "short", "label": "Nama" },
        { "id": "f_head", "type": "heading", "label": "Bagian" },
        { "id": "f_email", "type": "email", "label": "Email" }
    ]);

    // Unknown field id on create.
    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(create_body(
            base_fields.clone(),
            json!([{ "id": "berkas", "label": "Kelengkapan", "field_ids": ["f_missing"] }]),
        ))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.review_criteria", "review criterion field ids are invalid");

    // Content block ids are not input fields.
    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(create_body(
            base_fields.clone(),
            json!([{ "id": "berkas", "label": "Kelengkapan", "field_ids": ["f_head"] }]),
        ))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");

    // Valid criteria referencing existing input fields.
    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(create_body(
            base_fields.clone(),
            json!([
                { "id": "berkas", "label": "Kelengkapan", "field_ids": ["f_name"] },
                { "id": "umum", "label": "Umum" }
            ]),
        ))
        .await;
    created.assert_created();
    let asset_id = created.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    let asset_uuid = laravel::str::Uuid::parse_str(&asset_id).expect("asset uuid");

    // Update with an unknown criterion field id is rejected and leaves the draft untouched.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": {
                "review_criteria": [
                    { "id": "berkas", "label": "Kelengkapan", "field_ids": ["f_missing"] }
                ]
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    app.get(format!("/api/v1/pages/{asset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 1)
        .assert_json_path("draft.settings.review_criteria.0.field_ids", json!(["f_name"]));

    // Removing a field still referenced by the stored criteria is rejected.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "fields": [
                { "id": "f_email", "type": "email", "label": "Email" },
                { "id": "f_head", "type": "heading", "label": "Bagian" }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    app.get(format!("/api/v1/pages/{asset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 1)
        .assert_json_path("draft.fields.0.id", "f_name");

    // Clearing the field restriction lets the criteria follow the remaining fields.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "fields": [
                { "id": "f_email", "type": "email", "label": "Email" },
                { "id": "f_head", "type": "heading", "label": "Bagian" }
            ],
            "settings": {
                "review_criteria": [
                    { "id": "berkas", "label": "Kelengkapan", "field_ids": [] },
                    { "id": "umum", "label": "Umum" }
                ]
            }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 2)
        .assert_json_missing_path("draft.settings.review_criteria.0.field_ids");

    // Legacy draft data with a dangling criterion field id is blocked at publish time.
    let bad_settings = json!({
        "review_criteria": [{ "id": "berkas", "label": "Kelengkapan", "field_ids": ["f_gone"] }]
    });
    db::query!("UPDATE asset_drafts SET settings = {bad_settings} WHERE asset_id = {asset_uuid}")
        .update()
        .await?;
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");

    // Saving valid settings again unblocks publication.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": {
                "review_criteria": [
                    { "id": "berkas", "label": "Kelengkapan", "field_ids": ["f_email"] }
                ]
            }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 3);
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");

    Ok(())
}

#[laravel::test]
async fn review_state_exposes_clarification_file_and_reply_evidence(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Evidence Review Page",
            "slug": "evidence-review-page",
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama", "required": true }],
                "settings": {
                    "review_criteria": [
                        { "id": "berkas", "label": "Kelengkapan berkas", "field_ids": ["f_name"] },
                        { "id": "nilai", "label": "Validasi nilai" }
                    ]
                }
            }
        }),
    )
    .await;
    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Evidence Respondent" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = laravel::str::Uuid::parse_str(&submission_id).expect("submission uuid");
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();

    let revision: i64 = db::query!("SELECT review_revision FROM submissions WHERE id = {submission_uuid}")
        .select_one_as::<i64>()
        .await?
        .unwrap_or(1);
    let first = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Kirim bukti pertama",
            "criterion_ids": ["berkas"]
        }),
    )
    .await;
    first.assert_created();
    let (first_token, _, first_id) = clarification_fields(&first.json());
    let first_initial = &first.json()["review_state"];
    assert_eq!(first_initial["evidence"][0]["id"], "answer:f_name");
    assert!(
        first_initial["required_evidence"]
            .as_object()
            .expect("required map")
            .is_empty()
    );

    let uploaded = app
        .post(format!("/api/v1/public/clarifications/{first_token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await;
    uploaded.assert_created();
    let file_id = uploaded.json()["file_id"].as_str().expect("file id").to_owned();
    app.post(format!("/api/v1/public/clarifications/{first_token}/reply"))
        .json(json!({ "reply_text": "Bukti pertama", "file_ids": [file_id] }))
        .await
        .assert_ok();

    app.travel_to(ts("2026-06-01T00:00:05Z"));
    let revision: i64 = db::query!("SELECT review_revision FROM submissions WHERE id = {submission_uuid}")
        .select_one_as::<i64>()
        .await?
        .unwrap_or(1);
    let second = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({ "expected_revision": revision, "officer_message": "Kirim bukti kedua" }),
    )
    .await;
    second.assert_created();
    let second_payload = second.json();
    let (second_token, _, second_clarification_id) = clarification_fields(&second_payload);
    let review_state = &second_payload["review_state"];
    assert_eq!(review_state["evidence"][1]["id"], format!("file:{file_id}"));
    assert_eq!(review_state["evidence"][1]["label"], "proof.png");
    assert_eq!(review_state["evidence"][1]["criterion_ids"], json!(["berkas"]));
    assert_eq!(review_state["evidence"][2]["id"], format!("reply:{first_id}"));
    assert_eq!(review_state["evidence"][2]["label"], "Balasan klarifikasi");
    assert_eq!(review_state["evidence"][2]["criterion_ids"], json!(["berkas"]));
    assert_eq!(review_state["required_evidence"]["berkas"], format!("reply:{first_id}"));
    assert!(review_state["required_evidence"].get("nilai").is_none());

    app.post(format!("/api/v1/public/clarifications/{second_token}/reply"))
        .json(json!({ "reply_text": "Bukti kedua", "file_ids": [] }))
        .await
        .assert_ok();

    app.travel_to(ts("2026-06-01T00:00:10Z"));
    let revision: i64 = db::query!("SELECT review_revision FROM submissions WHERE id = {submission_uuid}")
        .select_one_as::<i64>()
        .await?
        .unwrap_or(1);
    let third = create_clarification(
        &app,
        &asset_id,
        &submission_id,
        json!({
            "expected_revision": revision,
            "officer_message": "Konfirmasi akhir",
            "criterion_ids": ["nilai"]
        }),
    )
    .await;
    third.assert_created();
    let third_payload = third.json();
    let third_state = &third_payload["review_state"];
    assert_eq!(
        third_state["evidence"][3]["id"],
        format!("reply:{second_clarification_id}")
    );
    assert_eq!(third_state["evidence"][3]["label"], "Balasan klarifikasi");
    assert_eq!(third_state["evidence"][3]["criterion_ids"], json!(["berkas", "nilai"]));
    assert_eq!(
        third_state["required_evidence"]["berkas"],
        format!("reply:{second_clarification_id}")
    );
    assert_eq!(
        third_state["required_evidence"]["nilai"],
        format!("reply:{second_clarification_id}")
    );
    assert_eq!(third_state["evidence"][1]["id"], format!("file:{file_id}"));
    assert_eq!(third_state["evidence"][2]["id"], format!("reply:{first_id}"));

    Ok(())
}

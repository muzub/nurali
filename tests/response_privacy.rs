mod support;

use std::path::{Path, PathBuf};

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, seed_demo, submit_public_page,
};

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn privacy_page_body(slug: &str, title: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": title,
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_email", "type": "email", "label": "Email", "required": true }
            ],
            "settings": {
                "ticket": true,
                "unique_key": true,
                "unique_field_id": "f_email"
            }
        }
    })
}

async fn anonymize(
    app: &Application,
    token: &str,
    asset_id: &str,
    submission_id: &str,
    body: Value,
) -> laravel::testing::TestResponse {
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/anonymize"
    ))
    .token(token)
    .json(body)
    .await
}

async fn submit_public_with_headers(app: &Application, slug: &str, answers: Value) -> Value {
    let response = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("user-agent", "PrivacyQA/1.0")
        .json(json!({ "answers": answers }))
        .await;
    response.assert_created().assert_json_path("success", true);
    response.json()["receipt"].clone()
}

#[laravel::test]
async fn anonymize_requires_auth_permissions_and_scope(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);

    let (asset_a, slug_a) = create_published_page(&app, privacy_page_body("privacy-a", "Privacy A")).await;
    let receipt_a = submit_public_page(
        &app,
        &slug_a,
        json!({ "f_name": "Budi", "f_email": "budi@example.test" }),
    )
    .await;
    let submission_a = receipt_a["submission_id"].as_str().expect("submission id").to_owned();

    let (_, slug_b) = create_published_page(&app, privacy_page_body("privacy-b", "Privacy B")).await;
    let receipt_b = submit_public_page(
        &app,
        &slug_b,
        json!({ "f_name": "Siti", "f_email": "siti@example.test" }),
    )
    .await;
    let submission_b = receipt_b["submission_id"].as_str().expect("submission id").to_owned();
    let submission_b_uuid = Uuid::parse_str(&submission_b).expect("submission uuid");
    let submission_a_uuid = Uuid::parse_str(&submission_a).expect("submission uuid");

    // Missing authenticated principal -> 401 UNAUTHORIZED (RESPONSE-PRIVACY-008).
    let url_a = format!("/api/v1/assets/{asset_a}/submissions/{submission_a}/anonymize");
    app.post(&url_a)
        .json(json!({ "reason": "x" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // Invalid UUIDs and unknown asset.
    app.post(format!(
        "/api/v1/assets/not-a-uuid/submissions/{submission_a}/anonymize"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({}))
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_ID");
    app.post(format!("/api/v1/assets/{asset_a}/submissions/not-a-uuid/anonymize"))
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing_asset = Uuid::parse_str("00000000-0000-7000-8000-000000000999").expect("uuid");
    app.post(format!(
        "/api/v1/assets/{missing_asset}/submissions/{submission_a}/anonymize"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({}))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    // Responses-only and approve-only members are denied even with project access.
    create_role(workspace_id, "privacy_responses_only", "Responses Only", &["responses"]).await?;
    let responses_only = create_member(
        workspace_id,
        "privacy.responses@example.test",
        "Responses Only",
        "privacy_responses_only",
        &[project_id],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "privacy-responses-token").await?;
    anonymize(&app, "privacy-responses-token", &asset_a, &submission_a, json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "privacy_approve_only", "Approve Only", &["approve"]).await?;
    let approve_only = create_member(
        workspace_id,
        "privacy.approve@example.test",
        "Approve Only",
        "privacy_approve_only",
        &[project_id],
    )
    .await?;
    create_api_token(approve_only.user.id, workspace_id, "privacy-approve-token").await?;
    anonymize(&app, "privacy-approve-token", &asset_a, &submission_a, json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Responses + approve member outside the project -> 403 FORBIDDEN (RESPONSE-PRIVACY-001).
    create_role(
        workspace_id,
        "privacy_manager",
        "Privacy Manager",
        &["responses", "approve"],
    )
    .await?;
    let outside = create_member(
        workspace_id,
        "privacy.outside@example.test",
        "Outside Project",
        "privacy_manager",
        &[],
    )
    .await?;
    create_api_token(outside.user.id, workspace_id, "privacy-outside-token").await?;
    anonymize(&app, "privacy-outside-token", &asset_a, &submission_a, json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Submission belonging to a different asset -> 404 SUBMISSION_NOT_FOUND (RESPONSE-PRIVACY-002).
    anonymize(&app, DEMO_API_TOKEN, &asset_a, &submission_b, json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "SUBMISSION_NOT_FOUND");
    let unknown_submission = Uuid::parse_str("00000000-0000-7000-8000-000000000998").expect("uuid");
    anonymize(
        &app,
        DEMO_API_TOKEN,
        &asset_a,
        &unknown_submission.to_string(),
        json!({}),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "SUBMISSION_NOT_FOUND");

    // All failed attempts left both submissions untouched.
    for submission_uuid in [submission_a_uuid, submission_b_uuid] {
        let anonymized_at: Option<Option<Timestamp>> =
            db::query!("SELECT anonymized_at FROM submissions WHERE id = {submission_uuid}")
                .select_one_as()
                .await?;
        assert!(anonymized_at.flatten().is_none(), "submission must remain untouched");
    }
    let answers_b: Option<String> =
        db::query!("SELECT answers::text AS answers FROM submissions WHERE id = {submission_b_uuid}")
            .select_one_as::<String>()
            .await?;
    let answers_b: Value = serde_json::from_str(&answers_b.unwrap_or_default()).expect("answers json");
    assert_eq!(answers_b["f_name"]["value"], "Siti");

    // A manager with project access succeeds.
    let manager = create_member(
        workspace_id,
        "privacy.manager@example.test",
        "Privacy Manager",
        "privacy_manager",
        &[project_id],
    )
    .await?;
    create_api_token(manager.user.id, workspace_id, "privacy-manager-token").await?;
    let ok = anonymize(&app, "privacy-manager-token", &asset_a, &submission_a, json!({})).await;
    ok.assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("submission.id", submission_a.as_str())
        .assert_json_path("submission.answers.f_name.value", "[ANONYMIZED]");

    Ok(())
}

#[laravel::test]
async fn anonymize_masks_answers_identity_and_clarifications(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let (asset_id, slug) = create_published_page(&app, privacy_page_body("privacy-clarify", "Privacy Clarify")).await;
    let receipt = submit_public_with_headers(
        &app,
        &slug,
        json!({ "f_name": "Budi Santoso", "f_email": "Budi@Example.Test" }),
    )
    .await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");

    // Legacy/imported file answer to verify the file placeholder (RESPONSE-PRIVACY-003).
    let raw_answers: Option<String> =
        db::query!("SELECT answers::text AS answers FROM submissions WHERE id = {submission_uuid}")
            .select_one_as::<String>()
            .await?;
    let mut answers: Value = serde_json::from_str(&raw_answers.unwrap_or_default()).expect("answers json");
    answers["f_file"] = json!({
        "field_id": "f_file",
        "type": "file",
        "label": "Berkas KTP",
        "value": { "file_id": "00000000-0000-7000-8000-000000000321", "file_name": "ktp.png" }
    });
    db::query!("UPDATE submissions SET answers = {answers} WHERE id = {submission_uuid}")
        .update()
        .await?;

    #[derive(db::FromRow)]
    struct PreRow {
        client_ip: String,
        user_agent: String,
        fingerprint: String,
        unique_key_value: Option<String>,
        ticket_token: Option<String>,
        ticket_hash: Option<String>,
        tracking_hash: Option<String>,
    }
    let pre: PreRow = db::query!(
        "SELECT client_ip, user_agent, fingerprint, unique_key_value, ticket_token, ticket_hash, tracking_hash
         FROM submissions WHERE id = {submission_uuid}"
    )
    .select_one_as::<PreRow>()
    .await?
    .expect("submission row");
    assert_eq!(pre.user_agent, "PrivacyQA/1.0");
    assert!(!pre.client_ip.is_empty(), "client ip recorded");
    assert!(!pre.fingerprint.is_empty());
    assert_eq!(pre.unique_key_value.as_deref(), Some("budi@example.test"));
    assert!(pre.ticket_token.is_some());
    assert!(pre.ticket_hash.is_some());
    assert!(pre.tracking_hash.is_some());

    // Start review so staff clarifications are allowed.
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();

    // Staff clarification with recipient PII, public upload + reply.
    let created = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "officer_message": "Mohon kirim bukti identitas.",
            "recipient_name": "Budi Santoso",
            "recipient_phone": "08123456789"
        }))
        .await;
    created.assert_created();
    let token = created.json()["token"].as_str().expect("token").to_owned();
    let clarification_id = created.json()["clarification"]["id"]
        .as_str()
        .expect("clarification id")
        .to_owned();
    let clarification_uuid = Uuid::parse_str(&clarification_id).expect("clarification uuid");
    let old_token_hash: Option<String> =
        db::query!("SELECT token_hash FROM submission_clarifications WHERE id = {clarification_uuid}")
            .select_one_as::<String>()
            .await?;
    let old_token_hash = old_token_hash.expect("token hash");

    let uploaded = app
        .post(format!("/api/v1/public/clarifications/{token}/upload"))
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await;
    uploaded.assert_created();
    let file_id = uploaded.json()["file_id"].as_str().expect("file id").to_owned();
    let replied = app
        .post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "Ini rahasia saya", "file_ids": [file_id] }))
        .await;
    replied.assert_ok();
    let storage_path: Option<String> = db::query!(
        "SELECT storage_path FROM clarification_files WHERE clarification_id = {clarification_uuid} LIMIT 1"
    )
    .select_one_as::<String>()
    .await?;
    let storage_path = storage_path.expect("clarification file path");
    let blob_path: PathBuf = Path::new("uploads").join(&storage_path);
    assert!(
        blob_path.exists(),
        "uploaded clarification blob should exist before anonymize"
    );

    // Simulate a clarification_replied audit/event actor that must be masked.
    let admin_id = demo_id(DEMO_ADMIN_ID);
    db::query!(
        "UPDATE audit_events
         SET user_id = {admin_id},
             metadata = metadata || '{{\"actor_name\":\"Admin\",\"actor_email\":\"admin@nuralink.test\"}}'::jsonb
         WHERE workspace_id = {workspace_id} AND action = 'clarification_replied' AND target_id = {submission_id}"
    )
    .update()
    .await?;
    let event_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO submission_events
         (id, workspace_id, asset_id, submission_id, action, actor_key, actor_name, old_status, new_status, metadata, created_at)
         VALUES ({event_id}, {workspace_id}, {asset_id}, {submission_uuid}, 'clarification_replied', 'actor@example.test',
                 'Actor Lama', 'pending', 'pending', '{{}}'::jsonb, now())"
    )
    .insert()
    .await?;

    let anonymized = anonymize(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "reason": "  Permintaan penghapusan subjek  " }),
    )
    .await;
    anonymized
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("submission.answers.f_name.value", "[ANONYMIZED]")
        .assert_json_path("submission.answers.f_name.label", "Nama")
        .assert_json_path("submission.answers.f_name.type", "short")
        .assert_json_path("submission.answers.f_name.field_id", "f_name")
        .assert_json_path("submission.answers.f_email.value", "[ANONYMIZED]")
        .assert_json_path("submission.answers.f_file.value.file_id", "")
        .assert_json_path("submission.answers.f_file.value.file_name", "[DELETED_FILE]")
        .assert_json_path("submission.answers.f_file.label", "Berkas KTP")
        .assert_json_path("submission.client_ip", "")
        .assert_json_path("submission.user_agent", "")
        .assert_json_missing_path("submission.unique_key_value");
    let anonymized_json = anonymized.json();
    assert!(anonymized_json["submission"]["anonymized_at"].is_string());
    assert_eq!(
        anonymized_json["submission"]["anonymized_at"],
        anonymized_json["anonymized_at"]
    );
    let response_text = anonymized.text();
    assert!(!response_text.contains("Budi Santoso"));
    assert!(!response_text.contains("Budi@Example.Test"));
    assert!(!response_text.contains("ktp.png"));

    // Submission row scrubbed.
    #[derive(db::FromRow)]
    struct PostRow {
        client_ip: String,
        user_agent: String,
        fingerprint: String,
        unique_key_value: Option<String>,
        ticket_token: Option<String>,
        ticket_hash: Option<String>,
        tracking_hash: Option<String>,
        anonymized_at: Option<Timestamp>,
    }
    let post: PostRow = db::query!(
        "SELECT client_ip, user_agent, fingerprint, unique_key_value, ticket_token, ticket_hash, tracking_hash, anonymized_at
         FROM submissions WHERE id = {submission_uuid}"
    )
    .select_one_as::<PostRow>()
    .await?
    .expect("submission row");
    assert_eq!(post.client_ip, "");
    assert_eq!(post.user_agent, "");
    assert_eq!(post.fingerprint, "");
    assert!(post.unique_key_value.is_none());
    assert!(post.ticket_token.is_none());
    assert!(post.ticket_hash.is_none());
    assert!(post.tracking_hash.is_none());
    assert!(post.anonymized_at.is_some());

    // Clarification grant revoked and masked; files deleted and blob removed.
    #[derive(db::FromRow)]
    struct ClarificationPostRow {
        status: String,
        token_hash: String,
        recipient_phone: String,
        recipient_name: String,
        officer_message: String,
        reply_text: String,
        reply_file_ids: String,
    }
    let clarification_post: ClarificationPostRow = db::query!(
        "SELECT status, token_hash, recipient_phone, recipient_name, officer_message, reply_text,
                reply_file_ids::text AS reply_file_ids
         FROM submission_clarifications WHERE id = {clarification_uuid}"
    )
    .select_one_as::<ClarificationPostRow>()
    .await?
    .expect("clarification row");
    assert_eq!(clarification_post.status, "revoked");
    assert_ne!(clarification_post.token_hash, old_token_hash);
    assert_eq!(clarification_post.token_hash.len(), 64);
    assert_eq!(clarification_post.recipient_phone, "");
    assert_eq!(clarification_post.recipient_name, "");
    assert_eq!(clarification_post.officer_message, "");
    assert_eq!(clarification_post.reply_text, "");
    assert_eq!(clarification_post.reply_file_ids, "[]");
    let file_count: i64 =
        db::query!("SELECT count(*) FROM clarification_files WHERE clarification_id = {clarification_uuid}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(file_count, 0);
    assert!(!blob_path.exists(), "clarification blob must be removed after commit");
    let public_detail = app.get(format!("/api/v1/public/clarifications/{token}")).await;
    public_detail.assert_not_found();

    // Anonymization timeline event has actor email, role, and reason.
    #[derive(db::FromRow)]
    struct EventRow {
        action: String,
        actor_key: String,
        actor_name: String,
        metadata: String,
    }
    let event: EventRow = db::query!(
        "SELECT action, actor_key, actor_name, metadata::text AS metadata
         FROM submission_events WHERE submission_id = {submission_uuid} AND action = 'anonymized'
         ORDER BY created_at DESC, id DESC LIMIT 1"
    )
    .select_one_as::<EventRow>()
    .await?
    .expect("anonymized event");
    assert_eq!(event.action, "anonymized");
    assert_eq!(event.actor_key, "admin@nuralink.test");
    assert_eq!(event.actor_name, "admin@nuralink.test");
    let metadata: Value = serde_json::from_str(&event.metadata).expect("event metadata");
    assert_eq!(metadata["reason"], "Permintaan penghapusan subjek");
    assert!(
        metadata["role"].as_str().is_some_and(|role| !role.is_empty()),
        "role must be recorded in anonymization event"
    );

    // Clarification reply actors masked in audit and timeline tables.
    let audit_actor: Option<Option<Uuid>> = db::query!(
        "SELECT user_id FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'clarification_replied' AND target_id = {submission_id}"
    )
    .select_one_as()
    .await?;
    assert!(audit_actor.flatten().is_none());
    let audit_metadata: Option<String> = db::query!(
        "SELECT metadata::text AS metadata FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'clarification_replied' AND target_id = {submission_id}"
    )
    .select_one_as::<String>()
    .await?;
    let audit_metadata = audit_metadata.expect("audit metadata");
    assert!(!audit_metadata.contains("actor_name"));
    assert!(!audit_metadata.contains("actor_email"));
    let reply_event_actor: Option<String> = db::query!("SELECT actor_key FROM submission_events WHERE id = {event_id}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(reply_event_actor.as_deref(), Some(""));
    let reply_event_name: Option<String> = db::query!("SELECT actor_name FROM submission_events WHERE id = {event_id}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(reply_event_name.as_deref(), Some(""));

    Ok(())
}

#[laravel::test]
async fn anonymize_uses_default_reason_for_malformed_body_and_purges_discussion(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Privacy Discussion Page",
            "slug": "privacy-discussion-page",
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama", "required": true }],
                "settings": {
                    "officers": [{
                        "id": "officer1",
                        "email": "external.officer@example.test",
                        "name": "Petugas Eksternal",
                        "start_time": "",
                        "end_time": "",
                        "days": [],
                        "active": true
                    }]
                }
            }
        }),
    )
    .await;
    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Responden Diskusi" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");

    // Discussion message with attachment, read watermark, and an exchanged public link.
    let upload = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/attachments"
        ))
        .token(DEMO_API_TOKEN)
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "bukti.png").mime("image/png"),
        )
        .await;
    upload.assert_created();
    let file_id = upload.json()["id"].as_str().expect("file id").to_owned();
    let sent = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/actions"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "body": "Pesan internal rahasia",
            "client_action_id": "privacy-disc-1",
            "notify_emails": false,
            "attachment_ids": [file_id]
        }))
        .await;
    sent.assert_ok()
        .assert_json_path("message.attachments.0.id", file_id.as_str());
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok();
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/read"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok();

    let issued = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/links"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({ "page_officer_id": "officer1" }))
        .await;
    issued.assert_ok();
    let link = issued.json()["link"].as_str().expect("link").to_owned();
    let raw_token = link.rsplit('/').next().expect("token segment").to_owned();
    let exchanged = app
        .post("/api/v1/public/discussion-access/exchange")
        .json(json!({ "token": raw_token }))
        .await;
    exchanged.assert_ok();
    let set_cookie = exchanged.header("set-cookie").unwrap_or("").to_owned();
    let cookie_name = if set_cookie.starts_with("__Host-tautan_discussion=") {
        "__Host-tautan_discussion"
    } else {
        "tautan_discussion"
    };
    let session_value = exchanged.cookie(cookie_name).expect("session cookie").to_owned();

    let storage_path: Option<String> = db::query!(
        "SELECT storage_path FROM submission_discussion_files WHERE submission_id = {submission_uuid} LIMIT 1"
    )
    .select_one_as::<String>()
    .await?;
    let storage_path = storage_path.expect("discussion file path");
    let blob_path: PathBuf = Path::new("uploads").join(&storage_path);
    assert!(blob_path.exists(), "discussion blob should exist before anonymize");
    let old_token_hash: Option<String> = db::query!(
        "SELECT token_hash FROM submission_discussion_tokens WHERE submission_id = {submission_uuid} LIMIT 1"
    )
    .select_one_as::<String>()
    .await?;
    let old_token_hash = old_token_hash.expect("discussion token hash");

    // Malformed body is ignored and falls back to the default reason (legacy quirk).
    let anonymized = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/anonymize"
        ))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{broken json")
        .await;
    anonymized
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("submission.answers.f_name.value", "[ANONYMIZED]");

    #[derive(db::FromRow)]
    struct TokenPostRow {
        token_hash: String,
        token_enc: String,
        revoked_at: Option<Timestamp>,
        session_hash: Option<String>,
        session_expires_at: Option<Timestamp>,
    }
    let token_post: TokenPostRow = db::query!(
        "SELECT token_hash, token_enc, revoked_at, session_hash, session_expires_at
         FROM submission_discussion_tokens WHERE submission_id = {submission_uuid} LIMIT 1"
    )
    .select_one_as::<TokenPostRow>()
    .await?
    .expect("discussion token row");
    assert_ne!(token_post.token_hash, old_token_hash);
    assert_eq!(token_post.token_hash.len(), 64);
    assert_eq!(token_post.token_enc, "");
    assert!(token_post.revoked_at.is_some());
    assert!(token_post.session_hash.is_none());
    assert!(token_post.session_expires_at.is_none());

    let messages: i64 =
        db::query!("SELECT count(*) FROM submission_discussion_messages WHERE submission_id = {submission_uuid}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    let files: i64 =
        db::query!("SELECT count(*) FROM submission_discussion_files WHERE submission_id = {submission_uuid}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    let reads: i64 = db::query!(
        "SELECT count(*) FROM submission_discussion_reads
         WHERE submission_id = {submission_uuid} AND workspace_id = {workspace_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(messages, 0);
    assert_eq!(files, 0);
    assert_eq!(reads, 0);
    assert!(!blob_path.exists(), "discussion blob must be removed after commit");

    // Old link and session are unusable.
    app.get("/api/v1/public/discussion-access/context")
        .cookie(cookie_name, &session_value)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    app.post("/api/v1/public/discussion-access/exchange")
        .json(json!({ "token": raw_token }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");

    // Default reason is recorded on the anonymization event.
    #[derive(db::FromRow)]
    struct EventRow {
        metadata: String,
    }
    let event: EventRow = db::query!(
        "SELECT metadata::text AS metadata FROM submission_events
         WHERE submission_id = {submission_uuid} AND asset_id = {asset_uuid} AND action = 'anonymized'
         ORDER BY created_at DESC, id DESC LIMIT 1"
    )
    .select_one_as::<EventRow>()
    .await?
    .expect("anonymized event");
    let metadata: Value = serde_json::from_str(&event.metadata).expect("event metadata");
    assert_eq!(
        metadata["reason"],
        "Permintaan penghapusan data subjek sesuai UU PDP No. 27/2022"
    );

    Ok(())
}

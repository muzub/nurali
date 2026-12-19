mod support;

use app::dto::submission_actions::ActionPayload;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::submission_actions::{
    action_token_hash, generate_action_token, generate_action_token_with_officer_id, record_action_token_use,
    sign_action_payload, verify_action_token_at,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{create_published_page, demo_id, seed_demo, submit_public_page};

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

async fn create_action_page(
    app: &Application,
    slug: &str,
    approval: bool,
    quick_actions: bool,
) -> (String, String, String, String) {
    let (asset_id, slug) = create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": format!("Signed Action {slug}"),
            "slug": slug,
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama", "required": true }],
                "settings": {
                    "approval": approval,
                    "enable_quick_actions": quick_actions
                }
            }
        }),
    )
    .await;
    let receipt = submit_public_page(app, &slug, json!({ "f_name": "Rina" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number").to_owned();
    (asset_id, slug, submission_id, receipt_number)
}

fn token_for(asset_id: &str, submission_id: &str, action: &str, ttl_seconds: i64) -> String {
    generate_action_token_with_officer_id(
        Uuid::parse_str(submission_id).expect("submission uuid"),
        Uuid::parse_str(asset_id).expect("asset uuid"),
        demo_id(DEMO_WORKSPACE_ID),
        action,
        "  Petugas Review  ",
        Some(demo_id(DEMO_ADMIN_ID)),
        ttl_seconds,
    )
    .expect("action token")
}

async fn submission_state(submission_id: Uuid) -> laravel::Result<(String, i64)> {
    #[derive(db::FromRow)]
    struct Row {
        status: String,
        review_revision: i64,
    }
    let row: Option<Row> = db::query!("SELECT status, review_revision FROM submissions WHERE id = {submission_id}")
        .select_one_as::<Row>()
        .await?;
    let row = row.expect("submission row");
    Ok((row.status, row.review_revision))
}

async fn action_use_count() -> laravel::Result<i64> {
    db::query!("SELECT count(*) FROM action_token_uses")
        .scalar::<i64>()
        .await
        .map(|count| count.unwrap_or(0))
}

#[laravel::test]
async fn signed_action_token_format_roundtrip_boundaries_and_tamper_rejection(app: Application) -> laravel::Result<()> {
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let submission_id = Uuid::parse_str("01900000-0000-7000-8000-0000000000aa").expect("submission uuid");
    let asset_id = Uuid::parse_str("01900000-0000-7000-8000-0000000000bb").expect("asset uuid");
    let workspace_id = Uuid::parse_str("01900000-0000-7000-8000-000000000001").expect("workspace uuid");
    let officer_user_id = Uuid::parse_str("01900000-0000-7000-8000-000000000011").expect("user uuid");
    let now = 1_780_272_000i64; // 2026-06-01T00:00:00Z

    let token = generate_action_token_with_officer_id(
        submission_id,
        asset_id,
        workspace_id,
        "  Approve  ",
        "  Petugas Review  ",
        Some(officer_user_id),
        100,
    )
    .expect("token");
    assert!(token.starts_with("act_"));
    let body = token.strip_prefix("act_").expect("prefix");
    let (payload_part, signature_part) = body.split_once('.').expect("two segments");
    assert!(!payload_part.contains('=') && !signature_part.contains('='));
    assert!(!payload_part.contains('.') && !signature_part.contains('.'));

    let exp = now + 100;
    let payload = verify_action_token_at(&token, exp).expect("last valid second");
    assert_eq!(payload.sub_id, submission_id);
    assert_eq!(payload.asset_id, asset_id);
    assert_eq!(payload.ws_id, workspace_id);
    assert_eq!(payload.action, "approve");
    assert_eq!(payload.officer, "Petugas Review");
    assert_eq!(payload.officer_user_id, Some(officer_user_id));
    assert_eq!(payload.exp, exp);
    assert_eq!(payload.nonce.len(), 32);
    assert!(payload.nonce.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert!(verify_action_token_at(&token, exp - 1).is_ok());

    let expired = verify_action_token_at(&token, exp + 1).expect_err("expired after boundary");
    assert_eq!(expired.code(), "TOKEN_EXPIRED");

    // TTL 0 falls back to seven days; action is trimmed and lowercased; officer is trimmed.
    let default_token = generate_action_token(submission_id, asset_id, workspace_id, " CLAIM ", " Officer ", 0)
        .expect("default ttl token");
    let default_payload = verify_action_token_at(&default_token, now + 7 * 86_400).expect("7 day boundary");
    assert_eq!(default_payload.action, "claim");
    assert_eq!(default_payload.officer, "Officer");
    assert_eq!(default_payload.officer_user_id, None);
    assert_eq!(default_payload.exp, now + 7 * 86_400);
    assert_eq!(
        verify_action_token_at(&default_token, now + 7 * 86_400 + 1)
            .expect_err("default ttl expired")
            .code(),
        "TOKEN_EXPIRED"
    );

    // Tampering and malformed tokens are rejected.
    let mut tampered_signature = token.clone();
    let last = tampered_signature.pop().expect("last char");
    let replacement = if last == 'A' { 'B' } else { 'A' };
    tampered_signature.push(replacement);
    assert_eq!(
        verify_action_token_at(&tampered_signature, now)
            .expect_err("tampered")
            .code(),
        "INVALID_TOKEN"
    );
    let mut tampered_payload = token.clone();
    let payload_start = "act_".len();
    let changed = if tampered_payload.as_bytes()[payload_start] == b'A' {
        'B'
    } else {
        'A'
    };
    tampered_payload.replace_range(payload_start..payload_start + 1, &changed.to_string());
    assert_eq!(
        verify_action_token_at(&tampered_payload, now)
            .expect_err("tampered payload")
            .code(),
        "INVALID_TOKEN"
    );
    for malformed in [
        "",
        "not-a-token",
        "act_",
        "act_abc",
        "act_abc.def",
        "act_abc.def.ghi",
        "act_***.***",
        "XYZ_abc.def",
    ] {
        assert_eq!(
            verify_action_token_at(malformed, now).expect_err("malformed").code(),
            "INVALID_TOKEN",
            "malformed token {malformed:?}"
        );
    }

    // Correctly signed payloads with invalid UUIDs or blank action are still rejected.
    let base_payload = ActionPayload {
        sub_id: submission_id,
        asset_id,
        ws_id: workspace_id,
        action: "approve".to_owned(),
        officer: "Petugas".to_owned(),
        officer_user_id: None,
        exp: now + 100,
        nonce: "00112233445566778899aabbccddeeff".to_owned(),
    };
    let nil_submission = ActionPayload {
        sub_id: Uuid::nil(),
        ..base_payload.clone()
    };
    let nil_asset = ActionPayload {
        asset_id: Uuid::nil(),
        ..base_payload.clone()
    };
    let blank_action = ActionPayload {
        action: "   ".to_owned(),
        ..base_payload.clone()
    };
    for invalid in [nil_submission, nil_asset, blank_action] {
        let signed = sign_action_payload(&invalid).expect("signed invalid payload");
        assert_eq!(
            verify_action_token_at(&signed, now)
                .expect_err("invalid signed payload")
                .code(),
            "INVALID_TOKEN"
        );
    }
    assert_eq!(action_token_hash(&token).len(), 64);
    assert_eq!(action_token_hash(&token), action_token_hash(&token));
    assert_eq!(action_token_hash(&token), hex::encode(Sha256::digest(token.as_bytes())));
    Ok(())
}

#[laravel::test]
async fn signed_action_preview_scope_mapping_usage_expiry_and_landing(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, _slug, submission_id, receipt_number) =
        create_action_page(&app, "signed-action-main", true, true).await;
    let submission_uuid = Uuid::parse_str(&submission_id)?;

    let approve_token = token_for(&asset_id, &submission_id, "approve", 300);
    let preview = app.get(format!("/api/v1/public/actions/{approve_token}")).await;
    preview
        .assert_ok()
        .assert_json_path("valid", true)
        .assert_json_path("already_used", false)
        .assert_json_path("action", "approve")
        .assert_json_path("target_status", "approved")
        .assert_json_path("current_status", "pending")
        .assert_json_path("receipt_number", receipt_number.clone())
        .assert_json_path("submission_id", submission_id.clone())
        .assert_json_path("asset_id", asset_id.clone())
        .assert_json_path("officer", "Petugas Review");
    assert!(
        preview.header("cache-control").unwrap_or("").contains("no-store"),
        "preview must be no-store"
    );
    assert_eq!(preview.json()["expires_at"], 1_780_272_300i64); // 2026-06-01T00:05:00Z

    // Action mappings and invalid action rejection.
    for (action, expected) in [
        ("reject", "rejected"),
        ("reviewed", "reviewed"),
        ("in_progress", "reviewed"),
        ("progress", "reviewed"),
        ("claim", "reviewed"),
    ] {
        let token = token_for(&asset_id, &submission_id, action, 300);
        app.get(format!("/api/v1/public/actions/{token}"))
            .await
            .assert_ok()
            .assert_json_path("action", action)
            .assert_json_path("target_status", expected);
    }
    let invalid_action_token = token_for(&asset_id, &submission_id, "erase", 300);
    app.get(format!("/api/v1/public/actions/{invalid_action_token}"))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_ACTION");

    // Used link still previews and reports already_used true (fixture 001).
    let claim_token = token_for(&asset_id, &submission_id, "claim", 300);
    record_action_token_use(
        &claim_token,
        "claim",
        submission_uuid,
        Some(demo_id(DEMO_ADMIN_ID)),
        "Petugas Review",
        "127.0.0.1",
    )
    .await?;
    // Duplicate use is ignored by unique token_hash.
    record_action_token_use(
        &claim_token,
        "claim",
        submission_uuid,
        Some(demo_id(DEMO_ADMIN_ID)),
        "Petugas Review",
        "127.0.0.1",
    )
    .await?;
    assert_eq!(action_use_count().await?, 1);
    let used_preview = app.get(format!("/api/v1/public/actions/{claim_token}")).await;
    used_preview
        .assert_ok()
        .assert_json_path("valid", true)
        .assert_json_path("already_used", true)
        .assert_json_path("target_status", "reviewed")
        .assert_json_path("current_status", "pending");
    app.get(format!("/api/v1/public/actions/{claim_token}"))
        .await
        .assert_ok()
        .assert_json_path("already_used", true);

    // Missing token (and query fallback), malformed tokens.
    app.get("/api/v1/public/actions")
        .await
        .assert_status(400)
        .assert_json_path("code", "MISSING_TOKEN");
    app.get(format!("/api/v1/public/actions?token={approve_token}"))
        .await
        .assert_ok()
        .assert_json_path("valid", true);
    app.get("/api/v1/public/actions?token=%20%20")
        .await
        .assert_status(400)
        .assert_json_path("code", "MISSING_TOKEN");
    app.get("/api/v1/public/actions/not-a-token")
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_TOKEN");
    let mut tampered = approve_token.clone();
    tampered.push('A');
    app.get(format!("/api/v1/public/actions/{tampered}"))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_TOKEN");

    // Expiry boundary: valid at exp, expired one second later (fixtures 002/003).
    let boundary_token = token_for(&asset_id, &submission_id, "approve", 100);
    app.travel_to(ts("2026-06-01T00:01:40Z"));
    app.get(format!("/api/v1/public/actions/{boundary_token}"))
        .await
        .assert_ok()
        .assert_json_path("valid", true);
    app.travel_to(ts("2026-06-01T00:01:41Z"));
    app.get(format!("/api/v1/public/actions/{boundary_token}"))
        .await
        .assert_status(410)
        .assert_json_path("code", "TOKEN_EXPIRED");

    // Landing routes render the Inertia landing component for both path aliases.
    let landing_token = token_for(&asset_id, &submission_id, "approve", 300);
    for path in [format!("/action/{landing_token}"), format!("/actions/{landing_token}")] {
        let landing = app.get(&path).await;
        landing.assert_ok();
        let page = inertia_page_json(&landing);
        assert_eq!(page["component"], "Actions/Landing");
        assert_eq!(page["props"]["token"], landing_token);
    }

    // Missing/disabled scope -> 404 NOT_FOUND.
    let (inactive_asset, _, inactive_submission, _) =
        create_action_page(&app, "signed-action-draft-off", true, true).await;
    app.put(format!("/api/v1/pages/{inactive_asset}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "enable_quick_actions": false }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.settings.enable_quick_actions", false);
    let draft_quick_off = token_for(&inactive_asset, &inactive_submission, "approve", 300);
    app.get(format!("/api/v1/public/actions/{draft_quick_off}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let (no_approval_asset, _, no_approval_submission, _) =
        create_action_page(&app, "signed-action-no-approval", false, true).await;
    let no_approval_token = token_for(&no_approval_asset, &no_approval_submission, "approve", 300);
    app.get(format!("/api/v1/public/actions/{no_approval_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let (no_quick_asset, _, no_quick_submission, _) =
        create_action_page(&app, "signed-action-no-quick", true, false).await;
    let no_quick_token = token_for(&no_quick_asset, &no_quick_submission, "approve", 300);
    app.get(format!("/api/v1/public/actions/{no_quick_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Draft approval turned off after publish revokes existing links.
    let (revoked_asset, _, revoked_submission, _) =
        create_action_page(&app, "signed-action-revoked-approval", true, true).await;
    let revoked_token = token_for(&revoked_asset, &revoked_submission, "approve", 300);
    app.get(format!("/api/v1/public/actions/{revoked_token}"))
        .await
        .assert_ok();
    app.put(format!("/api/v1/pages/{revoked_asset}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "approval": false }
        }))
        .await
        .assert_ok();
    app.get(format!("/api/v1/public/actions/{revoked_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Wrong workspace, asset or submission identifiers are not exposed.
    let wrong_workspace_token = generate_action_token(
        submission_uuid,
        Uuid::parse_str(&asset_id)?,
        Uuid::nil(),
        "approve",
        "Petugas Review",
        300,
    )?;
    app.get(format!("/api/v1/public/actions/{wrong_workspace_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    let wrong_asset_token = generate_action_token(
        submission_uuid,
        laravel::str::uuid7(),
        demo_id(DEMO_WORKSPACE_ID),
        "approve",
        "Petugas Review",
        300,
    )?;
    app.get(format!("/api/v1/public/actions/{wrong_asset_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn signed_action_execute_variants_refuse_mutation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, _slug, submission_id, _) = create_action_page(&app, "signed-action-execute", true, true).await;
    let submission_uuid = Uuid::parse_str(&submission_id)?;
    let before = submission_state(submission_uuid).await?;

    let token = token_for(&asset_id, &submission_id, "approve", 300);
    for path in [
        format!("/api/v1/public/actions/{token}"),
        format!("/api/v1/public/actions/{token}/execute"),
        format!("/api/v1/public/actions?token={token}"),
    ] {
        let response = app.post(&path).await;
        response
            .assert_forbidden()
            .assert_json_path("code", "AUTHENTICATED_REVIEW_REQUIRED")
            .assert_json_path("decisionChanged", false);
    }
    assert_eq!(submission_state(submission_uuid).await?, before);
    assert_eq!(action_use_count().await?, 0);

    // Invalid action payloads on preview do not bypass execute's 403 for accessible responses.
    let claim_token = token_for(&asset_id, &submission_id, "claim", 300);
    app.post(format!("/api/v1/public/actions/{claim_token}"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "AUTHENTICATED_REVIEW_REQUIRED")
        .assert_json_path("decisionChanged", false);

    // Expired execute returns INVALID_TOKEN at any expiry boundary (fixture 005).
    let short_token = token_for(&asset_id, &submission_id, "approve", 1);
    app.travel_to(ts("2026-06-01T00:00:02Z"));
    app.post(format!("/api/v1/public/actions/{short_token}"))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_TOKEN");
    app.post(format!("/api/v1/public/actions/{short_token}/execute"))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_TOKEN");

    // Malformed and missing tokens return INVALID_TOKEN for execute.
    for path in [
        "/api/v1/public/actions",
        "/api/v1/public/actions/not-a-token",
        "/api/v1/public/actions/not-a-token/execute",
    ] {
        app.post(path)
            .await
            .assert_status(400)
            .assert_json_path("code", "INVALID_TOKEN");
    }

    // Scope disappears -> 404 NOT_FOUND for execute.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "enable_quick_actions": false }
        }))
        .await
        .assert_ok();
    let fresh_token = token_for(&asset_id, &submission_id, "approve", 300);
    app.post(format!("/api/v1/public/actions/{fresh_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post(format!("/api/v1/public/actions/{fresh_token}/execute"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    assert_eq!(submission_state(submission_uuid).await?, before);
    assert_eq!(action_use_count().await?, 0);
    Ok(())
}

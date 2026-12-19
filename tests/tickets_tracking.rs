mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_role, demo_id, seed_demo};

fn extract_tracking_token(body: &str, slug: &str) -> String {
    let marker = format!("/track/{slug}/");
    let start = body.find(&marker).expect("tracking link in email") + marker.len();
    body[start..]
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.'))
        .collect()
}

async fn create_published_page(app: &Application, body: Value) -> (String, String) {
    let created = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(body).await;
    created.assert_created();
    let asset_id = created.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published.assert_ok();
    let slug = published.json()["asset"]["slug"].as_str().expect("slug").to_owned();
    (asset_id, slug)
}

#[laravel::test]
async fn stage_tag_catalog_lifecycle_conflicts_limits_and_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Stage Tag Page", "slug": "stage-tag-page" }))
        .await;
    created.assert_created();
    let asset_id = created.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    let base = format!("/api/v1/assets/{asset_id}/stage-tags");

    app.get(&base)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "revision": 1, "tags": [] }));

    let first = app
        .post(&base)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "name": "Review", "color": "blue" }))
        .await;
    first.assert_created();
    let body = first.json();
    assert_eq!(body["revision"], 2);
    assert_eq!(body["tags"][0]["name"], "Review");
    assert_eq!(body["tags"][0]["color"], "blue");
    assert_eq!(body["tags"][0]["position"], 1);
    assert_eq!(body["tags"][0]["active"], true);
    assert_eq!(body["tags"][0]["require_note"], false);
    assert_eq!(body["tags"][0]["pause_sla"], false);
    let tag_id = body["tags"][0]["id"].as_str().expect("tag id").to_owned();

    app.get(format!("{base}/{tag_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("revision", 2)
        .assert_json_path("tag.id", tag_id.as_str())
        .assert_json_path("tag.in_use", 0);

    app.post(&base)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "name": "Stale" }))
        .await
        .assert_status(409)
        .assert_json_path("code", "STAGE_TAG_CONFLICT");

    app.post(&base)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "name": "review" }))
        .await
        .assert_status(409)
        .assert_json_path("code", "TAG_NAME_IN_USE");

    app.post(&base)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "name": "Bad Position", "position": 99 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_STAGE_TAG");

    app.post(&base)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "name": "Bad Color", "color": "pink" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_STAGE_TAG");

    app.post(&base)
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Missing Revision" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_STAGE_TAG");

    let updated = app
        .patch(format!("{base}/{tag_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "name": "Ditinjau",
            "color": "emerald",
            "active": false,
            "require_note": true,
            "pause_sla": true,
            "position": 1
        }))
        .await;
    updated.assert_ok();
    let updated_body = updated.json();
    assert_eq!(updated_body["revision"], 3);
    assert_eq!(updated_body["tags"][0]["name"], "Ditinjau");
    assert_eq!(updated_body["tags"][0]["color"], "emerald");
    assert_eq!(updated_body["tags"][0]["active"], false);
    assert_eq!(updated_body["tags"][0]["require_note"], true);
    assert_eq!(updated_body["tags"][0]["pause_sla"], true);

    // Delete also requires a valid StageTagUpdate body with expected_revision.
    app.delete(format!("{base}/{tag_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_STAGE_TAG");
    app.delete(format!("{base}/{tag_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "STAGE_TAG_CONFLICT");
    app.delete(format!("{base}/{tag_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3 }))
        .await
        .assert_ok()
        .assert_json_path("revision", 4)
        .assert_json(json!({ "revision": 4, "tags": [] }));

    app.get(format!("{base}/{}", Uuid::nil()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "STAGE_TAG_NOT_FOUND");

    // Catalog size cap: 64 tags is the maximum, creating another is rejected.
    for index in 0..64 {
        let id = laravel::str::uuid7();
        let name = format!("Stage {}", index + 1);
        let position = index + 1;
        db::query!(
            "INSERT INTO stage_tags
             (id, workspace_id, asset_id, name, color, position, active, require_note, pause_sla, created_at, updated_at)
             VALUES ({id}, {workspace_id}, {asset_id}, {name}, 'slate', {position}, true, false, false, now(), now())"
        )
        .insert()
        .await?;
    }
    app.post(&base)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 4, "name": "Overflow", "position": 65 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_STAGE_TAG");

    // Editor has responses/approve but lacks settings: read succeeds, write is denied.
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "stage-editor-token").await?;
    app.get(&base).token("stage-editor-token").await.assert_ok();
    app.post(&base)
        .token("stage-editor-token")
        .json(json!({ "expected_revision": 4, "name": "No Settings" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "tag_denied", "Tag Denied", &["create"]).await?;
    let denied = create_member(
        workspace_id,
        "tag.denied@nuralink.test",
        "Tag Denied",
        "tag_denied",
        &[prodi],
    )
    .await?;
    create_api_token(denied.user.id, workspace_id, "tag-denied-token").await?;
    app.get(&base)
        .token("tag-denied-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "tag_reader", "Tag Reader", &["responses", "approve"]).await?;
    let reader = create_member(
        workspace_id,
        "tag.reader@nuralink.test",
        "Tag Reader",
        "tag_reader",
        &[prodi],
    )
    .await?;
    create_api_token(reader.user.id, workspace_id, "tag-reader-token").await?;
    app.get(&base).token("tag-reader-token").await.assert_ok();
    app.post(&base)
        .token("tag-reader-token")
        .json(json!({ "expected_revision": 4, "name": "No Settings" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn public_tracking_token_replay_stage_projection_expiry_and_recovery(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (_asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Tracking Form",
            "slug": "tracking-form"
        }),
    )
    .await;

    let answers = json!({ "f_name": "Tracking User", "f_email": "tracking@example.test" });
    let idem = "tracking-idem-1";
    let first = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("idempotency-key", idem)
        .json(json!({ "answers": answers }))
        .await;
    first.assert_created();
    let first_body = first.json();
    let tracking_token = first_body["receipt"]["tracking_token"]
        .as_str()
        .expect("tracking token in receipt")
        .to_owned();
    let receipt_number = first_body["receipt"]["receipt_number"]
        .as_str()
        .expect("receipt")
        .to_owned();
    assert!(tracking_token.starts_with("tr_"));
    assert!(tracking_token.contains(&receipt_number));

    let replay = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("idempotency-key", idem)
        .json(json!({ "answers": answers }))
        .await;
    replay.assert_created();
    assert_eq!(replay.json()["receipt"]["tracking_token"], tracking_token);

    let track_url = format!("/api/v1/public/pages/{slug}/track");
    let tracked = app.post(&track_url).json(json!({ "token": tracking_token })).await;
    tracked
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("title", "Tracking Form")
        .assert_json_path("reference", receipt_number.as_str())
        .assert_json_path("status", "Pending")
        .assert_json_path("category", "pending")
        .assert_json_path("events.0.label", "Request received")
        .assert_json_missing_path("decision")
        .assert_json_missing_path("stages");

    // Token binding: tampering, missing token, malformed body, and wrong page all fail closed.
    let mut tampered = tracking_token.clone();
    let last = tampered.pop().expect("last char");
    tampered.push(if last == 'A' { 'B' } else { 'A' });
    app.post(&track_url)
        .json(json!({ "token": tampered }))
        .await
        .assert_not_found()
        .assert_json_path("code", "TRACKING_NOT_FOUND");
    app.post(&track_url)
        .json(json!({ "token": "" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Invalid tracking request");
    app.post(&track_url)
        .body("{not-json")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");
    let mut oversized = tracking_token.clone();
    oversized.push_str(&"x".repeat(1100));
    app.post(&track_url)
        .json(json!({ "token": oversized }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");
    app.post("/api/v1/public/pages/other-page/track")
        .json(json!({ "token": tracking_token }))
        .await
        .assert_not_found()
        .assert_json_path("code", "TRACKING_NOT_FOUND");

    // A second page opts into tracking stages and projects ordered stage states.
    let (stage_asset, stage_slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Staged Tracking Form",
            "slug": "staged-tracking-form",
            "initial_draft": { "settings": { "show_tracking_stages": true } }
        }),
    )
    .await;
    let mut tag_ids = Vec::new();
    let mut revision = 1;
    for name in ["Tahap Satu", "Tahap Dua", "Tahap Tiga"] {
        let created = app
            .post(format!("/api/v1/assets/{stage_asset}/stage-tags"))
            .token(DEMO_API_TOKEN)
            .json(json!({ "expected_revision": revision, "name": name, "color": "blue" }))
            .await;
        created.assert_created();
        let body = created.json();
        revision = body["revision"].as_i64().expect("revision");
        tag_ids.push(
            body["tags"].as_array().expect("tags").last().expect("tag")["id"]
                .as_str()
                .expect("id")
                .to_owned(),
        );
    }
    let staged = app
        .post(format!("/api/v1/public/pages/{stage_slug}/submit"))
        .json(json!({ "answers": answers }))
        .await;
    staged.assert_created();
    let staged_token = staged.json()["receipt"]["tracking_token"]
        .as_str()
        .expect("token")
        .to_owned();
    let staged_submission = staged.json()["receipt"]["submission_id"]
        .as_str()
        .expect("submission")
        .to_owned();
    let staged_submission_uuid = Uuid::parse_str(&staged_submission).expect("uuid");
    let second_tag = Uuid::parse_str(&tag_ids[1]).expect("tag uuid");
    let first_tag = Uuid::parse_str(&tag_ids[0]).expect("tag uuid");

    db::query!("UPDATE submissions SET stage_tag_id = {second_tag} WHERE id = {staged_submission_uuid}")
        .update()
        .await?;
    let stages = app
        .post(format!("/api/v1/public/pages/{stage_slug}/track"))
        .json(json!({ "token": staged_token }))
        .await;
    stages
        .assert_ok()
        .assert_json_path("stage", "Tahap Dua")
        .assert_json_path("stages.0.name", "Request received")
        .assert_json_path("stages.0.state", "done")
        .assert_json_path("stages.1.name", "Tahap Satu")
        .assert_json_path("stages.1.state", "done")
        .assert_json_path("stages.2.name", "Tahap Dua")
        .assert_json_path("stages.2.state", "current")
        .assert_json_path("stages.3.name", "Tahap Tiga")
        .assert_json_path("stages.3.state", "upcoming");

    // Rejected requests stop remaining stages (current stage is Tahap Satu here).
    db::query!(
        "UPDATE submissions SET stage_tag_id = {first_tag}, status = 'rejected', review_stage = 'closed',
                review_reason = 'Berkas kurang'
         WHERE id = {staged_submission_uuid}"
    )
    .update()
    .await?;
    let rejected = app
        .post(format!("/api/v1/public/pages/{stage_slug}/track"))
        .json(json!({ "token": staged_token }))
        .await;
    rejected
        .assert_ok()
        .assert_json_path("status", "Rejected")
        .assert_json_path("category", "rejected")
        .assert_json_path("decision", "Berkas kurang")
        .assert_json_path("stages.0.state", "done")
        .assert_json_path("stages.1.state", "done")
        .assert_json_path("stages.2.state", "stopped")
        .assert_json_path("stages.3.state", "stopped");

    // Recovery is generic for unknown contacts, rotates the token for the matching email
    // answer, enqueues a replacement link, and throttles rotations within five minutes.
    let recover_url = format!("/api/v1/public/pages/{slug}/track/recover");
    let recovery_outbox_count = || async {
        db::query!("SELECT count(*) AS count FROM email_outbox WHERE purpose = 'tracking_recovery'")
            .scalar::<i64>()
            .await
            .map(|value| value.unwrap_or(0))
    };
    app.post(&recover_url)
        .json(json!({ "reference": receipt_number, "contact": "unknown" }))
        .await
        .assert_status(202)
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("accepted", true);
    assert_eq!(recovery_outbox_count().await?, 0);

    app.post(&recover_url)
        .json(json!({ "reference": receipt_number, "contact": "  TRACKING@EXAMPLE.TEST  " }))
        .await
        .assert_status(202)
        .assert_json_path("accepted", true);
    assert_eq!(recovery_outbox_count().await?, 1);
    let recovery_body: String = db::query!(
        "SELECT body_text FROM email_outbox
         WHERE purpose = 'tracking_recovery' AND recipient = 'tracking@example.test'
         ORDER BY created_at DESC, id DESC LIMIT 1"
    )
    .select_one_as::<String>()
    .await?
    .expect("tracking recovery email body");
    let rotated_token = extract_tracking_token(&recovery_body, &slug);
    assert_ne!(rotated_token, tracking_token);
    assert!(rotated_token.starts_with("tr_"));
    app.post(&track_url)
        .json(json!({ "token": tracking_token }))
        .await
        .assert_not_found()
        .assert_json_path("code", "TRACKING_NOT_FOUND");
    app.post(&track_url)
        .json(json!({ "token": rotated_token }))
        .await
        .assert_ok()
        .assert_json_path("reference", receipt_number.as_str());

    // A second recovery inside five minutes is silently accepted without rotating again.
    app.post(&recover_url)
        .json(json!({ "reference": receipt_number, "contact": "tracking@example.test" }))
        .await
        .assert_status(202)
        .assert_json_path("accepted", true);
    assert_eq!(recovery_outbox_count().await?, 1);
    app.post(&track_url)
        .json(json!({ "token": rotated_token }))
        .await
        .assert_ok();

    app.travel(6.minutes());
    app.post(&recover_url)
        .json(json!({ "reference": receipt_number, "contact": "tracking@example.test" }))
        .await
        .assert_status(202)
        .assert_json_path("accepted", true);
    assert_eq!(recovery_outbox_count().await?, 2);
    let second_body: String = db::query!(
        "SELECT body_text FROM email_outbox
         WHERE purpose = 'tracking_recovery' AND recipient = 'tracking@example.test'
         ORDER BY created_at DESC, id DESC LIMIT 1"
    )
    .select_one_as::<String>()
    .await?
    .expect("second tracking recovery email body");
    let second_token = extract_tracking_token(&second_body, &slug);
    assert_ne!(second_token, rotated_token);
    app.post(&track_url)
        .json(json!({ "token": rotated_token }))
        .await
        .assert_not_found()
        .assert_json_path("code", "TRACKING_NOT_FOUND");
    app.post(&track_url)
        .json(json!({ "token": second_token }))
        .await
        .assert_ok()
        .assert_json_path("reference", receipt_number.as_str());

    app.post(&recover_url)
        .json(json!({ "reference": "", "contact": "" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Enter a reference and original contact");
    app.post("/api/v1/public/pages/missing-page/track/recover")
        .json(json!({ "reference": "RC-1", "contact": "x@example.test" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    // 29 days after creation the latest rotated token is still valid; after the 30-day
    // upper bound both old and rotated tokens are expired.
    app.travel(29.days());
    app.post(&track_url)
        .json(json!({ "token": second_token }))
        .await
        .assert_ok()
        .assert_json_path("reference", receipt_number.as_str());
    app.travel(1.days());
    app.post(&track_url)
        .json(json!({ "token": second_token }))
        .await
        .assert_not_found()
        .assert_json_path("code", "TRACKING_NOT_FOUND");
    app.post(&track_url)
        .json(json!({ "token": tracking_token }))
        .await
        .assert_not_found()
        .assert_json_path("code", "TRACKING_NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn web_tracking_page_renders_slug_and_optional_token_without_shell(app: Application) {
    app.get("/track/demo-form")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Tracking/Index")
        .equals("slug", "demo-form")
        .equals("token", json!(null));
    app.get("/track/demo-form/tr_RC-2026-ABC.abcdefghijklmnopqrstuvwxyz0123456789ABCDEFG")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Tracking/Index")
        .equals("slug", "demo-form")
        .equals("token", "tr_RC-2026-ABC.abcdefghijklmnopqrstuvwxyz0123456789ABCDEFG");
}

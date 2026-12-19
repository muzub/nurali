mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, load_principal, seed_demo,
    submit_public_page,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

async fn officer_page(app: &Application, slug: &str, officers: serde_json::Value, mode: &str) -> (String, String) {
    create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Officer Flow Page",
            "slug": slug,
            "initial_draft": {
                "settings": {
                    "officers": officers,
                    "assignment_mode": mode
                }
            }
        }),
    )
    .await
}

async fn new_submission(app: &Application, slug: &str, name: &str) -> String {
    let receipt = submit_public_page(app, slug, json!({ "f_name": name })).await;
    receipt["submission_id"].as_str().expect("submission id").to_owned()
}

#[laravel::test]
async fn claim_self_assign_overwrites_owner_keeps_revision_and_records_history(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:00:00Z"));
    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "claim_officer",
        "Claim Officer",
        &["responses"],
    )
    .await?;
    let first = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "claim.one@example.test",
        "Claim One",
        "claim_officer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    let second = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "claim.two@example.test",
        "Claim Two",
        "claim_officer",
        &[],
    )
    .await?;
    create_api_token(first.user.id, demo_id(DEMO_WORKSPACE_ID), "claim-one-token").await?;
    create_api_token(second.user.id, demo_id(DEMO_WORKSPACE_ID), "claim-two-token").await?;
    let field = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "claim.field@example.test",
        "Claim Field",
        "field_staff",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(field.user.id, demo_id(DEMO_WORKSPACE_ID), "claim-field-token").await?;

    let officers = json!([
        {
            "id": "off-claim",
            "user_id": first.user.id.to_string(),
            "email": "claim.one@example.test",
            "name": "Claim One",
            "start_time": "",
            "end_time": "",
            "days": [],
            "active": true
        },
        {
            "id": "off-claim2",
            "user_id": second.user.id.to_string(),
            "email": "claim.two@example.test",
            "name": "Claim Two",
            "start_time": "",
            "end_time": "",
            "days": [],
            "active": true
        }
    ]);
    let (asset_id, slug) = officer_page(&app, "claim-page", officers, "claim").await;
    let submission_id = new_submission(&app, &slug, "Claim Respondent").await;
    let submission_uuid = Uuid::parse_str(&submission_id)?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-initial', assigned_officer_name = 'Initial Officer',
                assigned_officer_email = 'initial@example.test', review_stage = 'received', review_revision = 1
         WHERE id = {submission_uuid}"
    )
    .update()
    .await?;
    let claim_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/claim");

    // Missing auth -> 401, insufficient permission -> 403, malformed IDs -> 400.
    app.post(&claim_url)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post(&claim_url)
        .token("claim-field-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/assets/not-a-uuid/submissions/not-a-uuid/claim")
        .token("claim-one-token")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    // Linked roster officer claims: assigned ID becomes roster officer ID, revision unchanged,
    // existing ownership ignored (legacy claim write), history event + audit recorded.
    let claimed = app.post(&claim_url).token("claim-one-token").await;
    claimed
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("submission_id", submission_id.clone())
        .assert_json_path("assigned_officer_id", "off-claim")
        .assert_json_path("assigned_officer_name", "Claim One")
        .assert_json_path("assigned_officer_email", "claim.one@example.test");
    let row = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    row.assert_ok()
        .assert_json_path("assigned_officer_id", "off-claim")
        .assert_json_path("assigned_officer_name", "Claim One")
        .assert_json_path("assigned_officer_email", "claim.one@example.test")
        .assert_json_path("review_stage", "received")
        .assert_json_path("review_revision", 1);

    // Roster-linked officer without project access can still claim (second claim overwrites ownership).
    let second_claim = app.post(&claim_url).token("claim-two-token").await;
    second_claim
        .assert_ok()
        .assert_json_path("assigned_officer_id", "off-claim2")
        .assert_json_path("assigned_officer_name", "Claim Two");
    let row = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    row.assert_ok()
        .assert_json_path("assigned_officer_id", "off-claim2")
        .assert_json_path("review_revision", 1);

    // Staff with project access without roster match claims as their own user UUID.
    let admin_claim = app.post(&claim_url).token(DEMO_API_TOKEN).await;
    admin_claim
        .assert_ok()
        .assert_json_path("assigned_officer_id", demo_id(DEMO_ADMIN_ID).to_string());

    #[derive(db::FromRow)]
    struct EventRow {
        action: String,
        actor_key: String,
    }
    let events: Vec<EventRow> = db::query!(
        "SELECT action, actor_key FROM submission_events
         WHERE submission_id = {submission_uuid} AND action = 'claimed'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<EventRow>()
    .await?;
    assert_eq!(events.len(), 3);
    assert!(events.iter().all(|event| event.action == "claimed"));
    assert_eq!(events[0].actor_key, first.user.id.to_string());
    assert_eq!(events[1].actor_key, second.user.id.to_string());
    let audit_count: i64 = db::query!(
        "SELECT count(*) FROM audit_events
         WHERE action = 'submission_claimed' AND target_type = 'submission' AND target_id = {submission_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(audit_count, 3);

    // Web route claims using the session principal and redirects back to the response detail.
    let first_principal = load_principal(first.user.id, demo_id(DEMO_WORKSPACE_ID)).await;
    app.post(format!("/responses/{asset_id}/{submission_id}/claim"))
        .acting_as(&first_principal)
        .json(json!({}))
        .await
        .assert_redirect_to(format!("/responses?page={asset_id}&submission={submission_id}"));
    let row = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    row.assert_ok()
        .assert_json_path("assigned_officer_id", "off-claim")
        .assert_json_path("review_revision", 1);

    Ok(())
}

#[laravel::test]
async fn publishing_roster_changes_reassigns_or_clears_open_submissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:00:00Z"));
    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "roster_officer",
        "Roster Officer",
        &["responses"],
    )
    .await?;
    let old_officer = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "old.officer@example.test",
        "Old Officer",
        "roster_officer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    let replacement = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "replacement.officer@example.test",
        "Replacement Officer",
        "roster_officer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    let old_user_id = old_officer.user.id.to_string();
    let new_user_id = replacement.user.id.to_string();
    let old_officer_entry = json!({
        "id": "off-old",
        "user_id": old_user_id,
        "email": "old.officer@example.test",
        "name": "Old Officer",
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": true
    });
    let new_officer_entry = json!({
        "id": "off-new",
        "user_id": new_user_id,
        "email": "replacement.officer@example.test",
        "name": "Replacement Officer",
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": true
    });
    let (asset_id, slug) = officer_page(
        &app,
        "roster-propagation-page",
        json!([old_officer_entry, new_officer_entry]),
        "round_robin",
    )
    .await;

    let open_by_officer_id = new_submission(&app, &slug, "Open Officer Id").await;
    let open_by_user_id = new_submission(&app, &slug, "Open User Id").await;
    let final_sub = new_submission(&app, &slug, "Final Approved").await;
    let anonymized_sub = new_submission(&app, &slug, "Anonymized").await;
    let other_sub = new_submission(&app, &slug, "Other Officer").await;
    let open_a = Uuid::parse_str(&open_by_officer_id)?;
    let open_b = Uuid::parse_str(&open_by_user_id)?;
    let final_uuid = Uuid::parse_str(&final_sub)?;
    let anonymized_uuid = Uuid::parse_str(&anonymized_sub)?;
    let other_uuid = Uuid::parse_str(&other_sub)?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-old', assigned_officer_name = 'Old Officer',
                assigned_officer_email = 'old.officer@example.test', assigned_at = now(),
                review_stage = 'in_review', review_revision = 2, status = 'pending', created_at = now(), updated_at = now()
         WHERE id = {open_a}"
    )
    .update()
    .await?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = {old_user_id}, assigned_officer_name = 'Old Officer',
                assigned_officer_email = 'old.officer@example.test', assigned_at = now(),
                review_stage = 'received', review_revision = 3, status = 'pending', created_at = now(), updated_at = now()
         WHERE id = {open_b}"
    )
    .update()
    .await?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-old', assigned_officer_name = 'Old Officer',
                review_stage = 'approved', status = 'approved', review_revision = 4, created_at = now(), updated_at = now()
         WHERE id = {final_uuid}"
    )
    .update()
    .await?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-old', anonymized_at = now(),
                review_stage = 'in_review', review_revision = 2, created_at = now(), updated_at = now()
         WHERE id = {anonymized_uuid}"
    )
    .update()
    .await?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-other', review_stage = 'in_review', review_revision = 2,
                created_at = now(), updated_at = now()
         WHERE id = {other_uuid}"
    )
    .update()
    .await?;

    // Publish v2 without the old officer: open rows assigned to old officer ID or user UUID
    // move to the first eligible active linked replacement.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "officers": [new_officer_entry.clone()], "assignment_mode": "round_robin" }
        }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let first = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{open_by_officer_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    first
        .assert_ok()
        .assert_json_path("assigned_officer_id", new_user_id.clone())
        .assert_json_path("assigned_officer_name", "Replacement Officer")
        .assert_json_path("assigned_officer_email", "replacement.officer@example.test")
        .assert_json_path("review_stage", "in_review")
        .assert_json_path("review_revision", 3);
    let second = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{open_by_user_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    second
        .assert_ok()
        .assert_json_path("assigned_officer_id", new_user_id.clone())
        .assert_json_path("assigned_officer_name", "Replacement Officer")
        .assert_json_path("review_stage", "received")
        .assert_json_path("review_revision", 4);
    let final_row = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{final_sub}"))
        .token(DEMO_API_TOKEN)
        .await;
    final_row
        .assert_ok()
        .assert_json_path("assigned_officer_id", "off-old")
        .assert_json_path("review_revision", 4);
    let other_row = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{other_sub}"))
        .token(DEMO_API_TOKEN)
        .await;
    other_row
        .assert_ok()
        .assert_json_path("assigned_officer_id", "off-other")
        .assert_json_path("review_revision", 2);
    let anonymized_row: (Option<String>, Option<Timestamp>) =
        db::query!("SELECT assigned_officer_id, anonymized_at FROM submissions WHERE id = {anonymized_uuid}")
            .select_one_as::<(Option<String>, Option<Timestamp>)>()
            .await?
            .expect("anonymized submission");
    assert_eq!(anonymized_row.0.as_deref(), Some("off-old"));
    assert!(anonymized_row.1.is_some());

    #[derive(db::FromRow)]
    struct EventMetaRow {
        metadata: String,
    }
    let events: Vec<EventMetaRow> = db::query!(
        "SELECT metadata::text AS metadata FROM submission_events
         WHERE submission_id = {open_a} AND action = 'reassigned'"
    )
    .select_as::<EventMetaRow>()
    .await?;
    assert_eq!(events.len(), 1);
    let metadata: serde_json::Value = serde_json::from_str(&events[0].metadata)?;
    assert_eq!(metadata["reason"], "roster_removed");
    assert_eq!(metadata["system"], true);
    assert_eq!(metadata["to_user_id"], new_user_id);

    #[derive(db::FromRow)]
    struct ChatRow {
        author_name: String,
        body: String,
        mentions: String,
    }
    let chats: Vec<ChatRow> = db::query!(
        "SELECT author_name, body, mentions::text AS mentions FROM submission_discussion_messages
         WHERE submission_id = {open_a} AND kind = 'reassignment'"
    )
    .select_as::<ChatRow>()
    .await?;
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].author_name, "Sistem");
    assert!(chats[0].body.contains("Old Officer"));
    assert!(chats[0].body.contains("Replacement Officer"));
    let mentions: serde_json::Value = serde_json::from_str(&chats[0].mentions)?;
    assert_eq!(mentions[0]["user_id"], new_user_id);

    #[derive(db::FromRow)]
    struct OutboxRow {
        body_text: String,
    }
    let outbox: Vec<OutboxRow> = db::query!(
        "SELECT body_text FROM email_outbox
         WHERE purpose = 'reassignment_summary' AND recipient = 'replacement.officer@example.test'"
    )
    .select_as::<OutboxRow>()
    .await?;
    assert_eq!(outbox.len(), 1);
    assert!(outbox[0].body_text.contains("2 respons"));

    // Publish v3 with an empty roster: open rows assigned to the replacement are cleared, revision bumps,
    // and no extra replacement summary is queued.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": { "officers": [], "assignment_mode": "round_robin" }
        }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    let cleared = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{open_by_officer_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    cleared.assert_ok().assert_json_path("review_revision", 4);
    let cleared_row = cleared.json();
    assert!(cleared_row["assigned_officer_id"].is_null());
    assert!(cleared_row["assigned_officer_name"].is_null());
    assert!(cleared_row["assigned_officer_email"].is_null());
    assert_eq!(cleared_row["review_stage"], "in_review");
    let cleared_events: i64 =
        db::query!("SELECT count(*) FROM submission_events WHERE submission_id = {open_a} AND action = 'reassigned'")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(cleared_events, 2);
    let outbox_after: i64 = db::query!(
        "SELECT count(*) FROM email_outbox
         WHERE purpose = 'reassignment_summary' AND recipient = 'replacement.officer@example.test'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(outbox_after, 1);
    let final_still = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{final_sub}"))
        .token(DEMO_API_TOKEN)
        .await;
    final_still
        .assert_ok()
        .assert_json_path("assigned_officer_id", "off-old")
        .assert_json_path("review_revision", 4);

    Ok(())
}

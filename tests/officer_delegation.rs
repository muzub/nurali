mod support;

use app::dto::pages::PageOfficerDto;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::officers::{broadcast_recipients, shift_on_duty};
use app::services::pages::StoredPageSettings;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, seed_demo, submit_public_page,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn officer(
    id: &str,
    email: &str,
    name: &str,
    start_time: &str,
    end_time: &str,
    days: &[&str],
    active: bool,
) -> PageOfficerDto {
    PageOfficerDto {
        id: id.to_owned(),
        user_id: None,
        email: email.to_owned(),
        name: Some(name.to_owned()),
        role: None,
        start_time: start_time.to_owned(),
        end_time: end_time.to_owned(),
        days: days.iter().map(|day| (*day).to_owned()).collect(),
        notes: None,
        active,
    }
}

#[test]
fn officer_duty_and_broadcast_helpers_match_fixtures() {
    // OFFICER-KPI-008: after midnight on Tuesday still belongs to the Monday overnight shift.
    let monday = vec!["mon".to_owned()];
    assert!(shift_on_duty(&monday, "22:00", "06:00", "tuesday", "monday", 60));
    assert!(!shift_on_duty(&monday, "22:00", "06:00", "tuesday", "monday", 12 * 60));
    assert!(shift_on_duty(&monday, "22:00", "06:00", "monday", "sunday", 22 * 60));
    assert!(!shift_on_duty(&monday, "22:00", "06:00", "monday", "sunday", 60 + 1));
    // Missing start or end means on duty for any matching day.
    assert!(shift_on_duty(&[], "", "", "sunday", "saturday", 0));

    // NOTIFICATION-RECIPIENTS-001 style: only the overnight officer at 23:30 WIB is selected.
    let now = ts("2026-06-01T16:30:00Z"); // Monday 23:30 Asia/Jakarta
    let mut settings = StoredPageSettings {
        assignment_mode: "broadcast".to_owned(),
        officers: vec![
            officer("day", "day@example.test", "Day", "08:00", "16:00", &["mon"], true),
            officer("night", "Night@Example.test", "Night", "22:00", "06:00", &["mon"], true),
            officer("inactive", "off@example.test", "Off", "22:00", "06:00", &["mon"], false),
        ],
        ..StoredPageSettings::default()
    };
    let recipients = broadcast_recipients(&settings, now).expect("roster broadcast");
    assert_eq!(recipients, vec!["night@example.test".to_owned()]);

    // Claim mode falls back to all active officers when nobody is on duty.
    settings.assignment_mode = "claim".to_owned();
    settings.officers = vec![
        officer("day", "day@example.test", "Day", "08:00", "16:00", &["mon"], true),
        officer("inactive", "off@example.test", "Off", "", "", &[], false),
    ];
    let recipients = broadcast_recipients(&settings, now).expect("roster claim");
    assert_eq!(recipients, vec!["day@example.test".to_owned()]);

    // Non-roster modes keep the workspace-level recipient resolution.
    settings.assignment_mode = "round_robin".to_owned();
    settings.officers = vec![officer("a", "a@example.test", "A", "", "", &[], true)];
    assert!(broadcast_recipients(&settings, now).is_none());
}

async fn officer_page(app: &Application, slug: &str, officers: Value, extra_settings: Value) -> (String, String) {
    let mut settings = json!({
        "officers": officers,
        "assignment_mode": "round_robin"
    });
    if let (Some(target), Some(extra)) = (settings.as_object_mut(), extra_settings.as_object()) {
        for (key, value) in extra {
            target.insert(key.clone(), value.clone());
        }
    }
    create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Delegation Page",
            "slug": slug,
            "initial_draft": { "settings": settings }
        }),
    )
    .await
}

async fn new_submission(app: &Application, slug: &str, name: &str) -> String {
    let receipt = submit_public_page(app, slug, json!({ "f_name": name })).await;
    receipt["submission_id"].as_str().expect("submission id").to_owned()
}

#[laravel::test]
async fn eligible_assignees_filter_scope_grants_queue_and_duty(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:00:00Z")); // Monday 10:00 Asia/Jakarta

    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "deleg_reviewer",
        "Reviewer",
        &["responses", "approve"],
    )
    .await?;
    let beta = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "beta.reviewer@example.test",
        "Beta Reviewer",
        "deleg_reviewer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    let beta_id = beta.user.id;
    db::query!("UPDATE users SET phone = '+628111222' WHERE id = {beta_id}")
        .update()
        .await?;
    let _ = beta_id;
    let alpha = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "alpha.admin@example.test",
        "Alpha Admin",
        "admin",
        &[],
    )
    .await?;
    let gamma = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "gamma.noproject@example.test",
        "Gamma No Project",
        "deleg_reviewer",
        &[],
    )
    .await?;
    let reader = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "reader.only@example.test",
        "Reader Only",
        "deleg_reviewer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_role(demo_id(DEMO_WORKSPACE_ID), "deleg_reader", "Reader", &["responses"]).await?;
    let reader_id = reader.user.id;
    db::query!("UPDATE memberships SET role_id = 'deleg_reader' WHERE user_id = {reader_id}")
        .update()
        .await?;
    let inactive = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "inactive.member@example.test",
        "Inactive Member",
        "deleg_reviewer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    let inactive_id = inactive.user.id;
    db::query!("UPDATE memberships SET is_active = false WHERE user_id = {inactive_id}")
        .update()
        .await?;

    let officers = json!([
        {
            "id": "off-linked",
            "user_id": beta.user.id.to_string(),
            "email": "beta.reviewer@example.test",
            "name": "Beta Reviewer",
            "start_time": "08:00",
            "end_time": "17:00",
            "days": ["monday"],
            "active": true
        },
        {
            "id": "off-by-email",
            "email": "ALPHA.ADMIN@example.test",
            "name": "Alpha Admin",
            "start_time": "18:00",
            "end_time": "22:00",
            "days": ["monday"],
            "active": true
        }
    ]);
    let (asset_id, slug) = officer_page(&app, "eligible-page", officers, json!({})).await;
    let submission_id = new_submission(&app, &slug, "Queue One").await;
    let submission_uuid = Uuid::parse_str(&submission_id)?;
    let beta_text = beta.user.id.to_string();
    db::query!(
        "UPDATE submissions SET assigned_officer_id = {beta_text}, assigned_officer_name = 'Beta Reviewer',
                assigned_officer_email = 'beta.reviewer@example.test', assigned_at = now()
         WHERE id = {submission_uuid}"
    )
    .update()
    .await?;

    // Page scope: Beta has queue 1, Alpha (admin) bypasses project membership, Gamma is excluded,
    // Reader lacks approve, inactive member is ignored, and sort is queue then name.
    let page_list = app
        .get(format!("/api/v1/assets/{asset_id}/eligible-assignees"))
        .token(DEMO_API_TOKEN)
        .await;
    page_list.assert_ok();
    let body = page_list.json();
    let assignees = body["assignees"].as_array().expect("assignees");
    let user_ids: Vec<&str> = assignees.iter().filter_map(|item| item["user_id"].as_str()).collect();
    assert!(user_ids.contains(&alpha.user.id.to_string().as_str()));
    assert!(user_ids.contains(&beta.user.id.to_string().as_str()));
    assert!(!user_ids.contains(&gamma.user.id.to_string().as_str()));
    assert!(!user_ids.contains(&reader.user.id.to_string().as_str()));
    assert!(!user_ids.contains(&inactive.user.id.to_string().as_str()));
    assert_eq!(
        assignees.first().map(|item| item["name"].as_str()),
        Some(Some("Admin Nuralink"))
    );
    let beta_item = assignees
        .iter()
        .find(|item| item["user_id"] == beta.user.id.to_string())
        .expect("beta assignee");
    assert_eq!(beta_item["active_queue"], 1);
    assert_eq!(beta_item["phone"], "+628111222");
    assert_eq!(beta_item["officer_id"], "off-linked");
    assert_eq!(beta_item["on_duty"], true);
    assert_eq!(beta_item["role_label"], "Reviewer");
    let alpha_item = assignees
        .iter()
        .find(|item| item["user_id"] == alpha.user.id.to_string())
        .expect("alpha assignee");
    assert_eq!(alpha_item["active_queue"], 0);
    assert_eq!(alpha_item["officer_id"], "off-by-email");
    assert_eq!(alpha_item["on_duty"], false);

    // Workspace query scope includes project-less reviewers; asset filter re-applies page scope.
    let workspace_list = app
        .get("/api/v1/submissions/eligible-assignees")
        .token(DEMO_API_TOKEN)
        .await;
    workspace_list.assert_ok();
    let all_ids: Vec<String> = workspace_list.json()["assignees"]
        .as_array()
        .expect("assignees")
        .iter()
        .filter_map(|item| item["user_id"].as_str().map(str::to_owned))
        .collect();
    assert!(all_ids.contains(&gamma.user.id.to_string()));
    assert!(!all_ids.contains(&reader.user.id.to_string()));
    assert!(!all_ids.contains(&inactive.user.id.to_string()));
    let filtered = app
        .get(format!("/api/v1/submissions/eligible-assignees?asset_id={asset_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    filtered.assert_ok();
    let filtered_ids: Vec<String> = filtered.json()["assignees"]
        .as_array()
        .expect("assignees")
        .iter()
        .filter_map(|item| item["user_id"].as_str().map(str::to_owned))
        .collect();
    assert!(!filtered_ids.contains(&gamma.user.id.to_string()));

    // Unauthenticated -> 401 (OFFICER-REASSIGNMENT-008), user without approve -> 403,
    // reviewer without project access -> 403.
    app.get(format!("/api/v1/assets/{asset_id}/eligible-assignees"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    create_api_token(reader.user.id, demo_id(DEMO_WORKSPACE_ID), "reader-only-token").await?;
    app.get(format!("/api/v1/assets/{asset_id}/eligible-assignees"))
        .token("reader-only-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    create_api_token(gamma.user.id, demo_id(DEMO_WORKSPACE_ID), "gamma-token").await?;
    app.get(format!("/api/v1/assets/{asset_id}/eligible-assignees"))
        .token("gamma-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

async fn reassign(app: &Application, token: &str, body: Value) -> laravel::testing::TestResponse {
    app.post("/api/v1/submissions/reassign").token(token).json(body).await
}

#[laravel::test]
async fn bulk_reassign_handles_fixtures_validation_rollback_chat_and_summary(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:00:00Z"));

    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "deleg_target",
        "Target Reviewer",
        &["responses", "approve"],
    )
    .await?;
    let target = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "target.reviewer@example.test",
        "Target Reviewer",
        "deleg_target",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    let nonadmin = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "nonadmin.reviewer@example.test",
        "Nonadmin Reviewer",
        "deleg_target",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    let no_project = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "noproject.reviewer@example.test",
        "No Project Reviewer",
        "deleg_target",
        &[],
    )
    .await?;
    create_api_token(nonadmin.user.id, demo_id(DEMO_WORKSPACE_ID), "nonadmin-token").await?;
    let target_id = target.user.id.to_string();
    let no_project_id = no_project.user.id.to_string();

    let (asset_id, slug) = officer_page(&app, "reassign-page", json!([]), json!({})).await;
    let submission_id = new_submission(&app, &slug, "Reassign One").await;
    let submission_uuid = Uuid::parse_str(&submission_id)?;
    let submission_two = new_submission(&app, &slug, "Reassign Two").await;
    let submission_two_uuid = Uuid::parse_str(&submission_two)?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-old', assigned_officer_name = 'Old Officer',
                assigned_officer_email = 'old@example.test', review_stage = 'received', review_revision = 2
         WHERE id = {submission_uuid}"
    )
    .update()
    .await?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-keep', review_stage = 'in_review', review_revision = 5
         WHERE id = {submission_two_uuid}"
    )
    .update()
    .await?;

    // Missing selector (OFFICER-REASSIGNMENT-002), reason bound (003), nonadmin (004).
    reassign(
        &app,
        DEMO_API_TOKEN,
        json!({ "submission_ids": [], "from_officer_id": "   ", "to_user_id": target_id }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_DELEGATE");
    reassign(
        &app,
        DEMO_API_TOKEN,
        json!({ "from_officer_id": "off-old", "to_user_id": target_id, "reason": "x".repeat(2001) }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_REVIEW");
    reassign(
        &app,
        "nonadmin-token",
        json!({ "from_officer_id": "off-old", "to_user_id": target_id }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    // Invalid/zero/ineligible targets and inaccessible project cancel without writes (005).
    for bad_target in ["not-a-uuid", "00000000-0000-0000-0000-000000000000", &no_project_id] {
        reassign(
            &app,
            DEMO_API_TOKEN,
            json!({ "submission_ids": [submission_id], "to_user_id": bad_target, "reason": "R" }),
        )
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_DELEGATE");
    }
    let unchanged = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    unchanged
        .assert_ok()
        .assert_json_path("assigned_officer_id", "off-old")
        .assert_json_path("review_stage", "received")
        .assert_json_path("review_revision", 2);

    // Initial assignment advances stage and revision (001).
    let first = reassign(
        &app,
        DEMO_API_TOKEN,
        json!({
            "submission_ids": [submission_id],
            "to_user_id": target_id,
            "reason": "  Beban merata  ",
            "notify_assignee": false,
            "post_to_team_chat": true
        }),
    )
    .await;
    first
        .assert_ok()
        .assert_json_path("reassigned_count", 1)
        .assert_json_path("skipped_count", 0)
        .assert_json_path("stage", "in_review")
        .assert_json_path("revision", 3)
        .assert_json_path("target.user_id", target_id.clone())
        .assert_json_path("target.name", "Target Reviewer")
        .assert_json_path("target.email", "target.reviewer@example.test");
    assert!(first.json().get("notifications").is_none());
    let updated = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    updated
        .assert_ok()
        .assert_json_path("assigned_officer_id", target_id.clone())
        .assert_json_path("assigned_officer_name", "Target Reviewer")
        .assert_json_path("assigned_officer_email", "target.reviewer@example.test")
        .assert_json_path("review_stage", "in_review")
        .assert_json_path("review_revision", 3);

    // Team chat handoff message recorded inside the transaction with trimmed reason.
    #[derive(db::FromRow)]
    struct ChatRow {
        body: String,
    }
    let chats: Vec<ChatRow> = db::query!(
        "SELECT body FROM submission_discussion_messages
         WHERE submission_id = {submission_uuid} AND kind = 'reassignment'"
    )
    .select_as::<ChatRow>()
    .await?;
    assert_eq!(chats.len(), 1);
    assert!(chats[0].body.contains("Target Reviewer"));
    assert!(chats[0].body.contains("Beban merata"));
    #[derive(db::FromRow)]
    struct AuditRow {
        action: String,
    }
    let audits: Vec<AuditRow> =
        db::query!("SELECT action FROM audit_events WHERE target_type = 'submission' AND target_id = {submission_id}")
            .select_as::<AuditRow>()
            .await?;
    assert!(audits.iter().any(|row| row.action == "submission_reassigned"));

    // Same target is skipped (007).
    reassign(
        &app,
        DEMO_API_TOKEN,
        json!({ "submission_ids": [submission_id], "to_user_id": target_id }),
    )
    .await
    .assert_ok()
    .assert_json_path("reassigned_count", 0)
    .assert_json_path("skipped_count", 1);

    // Final response is excluded from matching rows (006).
    db::query!("UPDATE submissions SET review_stage = 'approved', status = 'approved', review_revision = 6 WHERE id = {submission_two_uuid}")
        .update()
        .await?;
    reassign(
        &app,
        DEMO_API_TOKEN,
        json!({ "submission_ids": [submission_two], "to_user_id": target_id }),
    )
    .await
    .assert_ok()
    .assert_json_path("reassigned_count", 0)
    .assert_json_path("skipped_count", 0);
    let final_row = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_two}"))
        .token(DEMO_API_TOKEN)
        .await;
    final_row
        .assert_ok()
        .assert_json_path("assigned_officer_id", "off-keep")
        .assert_json_path("review_revision", 6);

    // Source selector, asset filter, notify default, and post_to_team_chat=false.
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-source', assigned_officer_name = 'Source Officer',
                review_stage = 'received', review_revision = 1
         WHERE id = {submission_two_uuid}"
    )
    .update()
    .await?;
    let source = reassign(
        &app,
        DEMO_API_TOKEN,
        json!({
            "from_officer_id": " off-source ",
            "asset_id": asset_id,
            "to_user_id": target_id,
            "post_to_team_chat": false
        }),
    )
    .await;
    source
        .assert_ok()
        .assert_json_path("reassigned_count", 1)
        .assert_json_path("skipped_count", 0)
        .assert_json_path("stage", "in_review")
        .assert_json_path("revision", 2)
        .assert_json_path("notifications.0.recipient", "target.reviewer@example.test")
        .assert_json_path("notifications.0.status", "queued");
    let source_chats: i64 = db::query!(
        "SELECT count(*) FROM submission_discussion_messages
         WHERE submission_id = {submission_two_uuid} AND kind = 'reassignment'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(source_chats, 0);

    // Summary email lists up to 10 receipts plus overflow count.
    let mut extra_ids = Vec::new();
    for index in 0..11 {
        let id = new_submission(&app, &slug, &format!("Bulk {index}")).await;
        let uuid = Uuid::parse_str(&id)?;
        db::query!(
            "UPDATE submissions SET assigned_officer_id = 'off-bulk', assigned_officer_name = 'Bulk Officer'
             WHERE id = {uuid}"
        )
        .update()
        .await?;
        extra_ids.push(id);
    }
    let bulk = reassign(
        &app,
        DEMO_API_TOKEN,
        json!({
            "from_officer_id": "off-bulk",
            "submission_ids": extra_ids,
            "to_user_id": target_id,
            "reason": "Rotasi beban",
            "post_to_team_chat": false
        }),
    )
    .await;
    bulk.assert_ok()
        .assert_json_path("reassigned_count", 11)
        .assert_json_path("skipped_count", 0)
        .assert_json_path("notifications.0.status", "queued");
    #[derive(db::FromRow)]
    struct OutboxRow {
        body_text: String,
        subject: String,
    }
    let outbox: Vec<OutboxRow> = db::query!(
        "SELECT body_text, subject FROM email_outbox
         WHERE recipient = 'target.reviewer@example.test' AND purpose = 'reassignment_summary'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<OutboxRow>()
    .await?;
    assert_eq!(outbox.len(), 2);
    assert!(outbox[1].subject.contains("11 respons"));
    assert!(outbox[1].body_text.contains("+1 lainnya"));
    assert!(outbox[1].body_text.contains("Rotasi beban"));

    // Self-assignment notification is skipped.
    let self_submission = new_submission(&app, &slug, "Self Assign").await;
    let self_uuid = Uuid::parse_str(&self_submission)?;
    db::query!(
        "UPDATE submissions SET assigned_officer_id = 'off-self', review_stage = 'received'
         WHERE id = {self_uuid}"
    )
    .update()
    .await?;
    let admin_id = demo_id(DEMO_ADMIN_ID).to_string();
    let self_result = reassign(
        &app,
        DEMO_API_TOKEN,
        json!({ "submission_ids": [self_submission], "to_user_id": admin_id, "post_to_team_chat": false }),
    )
    .await;
    self_result
        .assert_ok()
        .assert_json_path("reassigned_count", 1)
        .assert_json_path("notifications.0.status", "skipped")
        .assert_json_path("notifications.0.reason", "self_assignment");

    Ok(())
}

#[laravel::test]
async fn broadcast_submission_notifications_target_only_on_duty_roster_officers(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T16:30:00Z")); // Monday 23:30 Asia/Jakarta

    app.put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "officer_notifications_enabled": true,
            "respondent_receipt_enabled": false,
            "review_notifications_enabled": false,
            "officer_recipients": "fallback@example.test"
        }))
        .await
        .assert_ok();

    let officers = json!([
        {
            "id": "day",
            "email": "day.officer@example.test",
            "name": "Day Officer",
            "start_time": "08:00",
            "end_time": "16:00",
            "days": ["monday"],
            "active": true
        },
        {
            "id": "night",
            "email": "Night.Officer@Example.test",
            "name": "Night Officer",
            "start_time": "22:00",
            "end_time": "06:00",
            "days": ["monday"],
            "active": true
        },
        {
            "id": "inactive",
            "email": "inactive.officer@example.test",
            "name": "Inactive Officer",
            "start_time": "",
            "end_time": "",
            "days": [],
            "active": false
        }
    ]);
    let (_, slug) = officer_page(
        &app,
        "broadcast-page",
        officers,
        json!({ "assignment_mode": "broadcast" }),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Broadcast Respondent" })).await;

    #[derive(db::FromRow)]
    struct OutboxRecipientRow {
        recipient: String,
    }
    let rows: Vec<OutboxRecipientRow> = db::query!(
        "SELECT recipient FROM email_outbox
         WHERE purpose = 'officer_notification'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<OutboxRecipientRow>()
    .await?;
    let recipients: Vec<String> = rows.into_iter().map(|row| row.recipient).collect();
    assert_eq!(recipients, vec!["night.officer@example.test".to_owned()]);

    Ok(())
}

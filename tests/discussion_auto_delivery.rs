mod support;

use app::dto::pages::PageOfficerDto;
use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::discussion_links::{self, AutomaticDiscussionDelivery};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_page_api, create_published_page, demo_id, seed_demo, submit_public_page};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn officer(id: &str, email: &str, name: &str, active: bool, start: &str, end: &str, days: &[&str]) -> Value {
    json!({
        "id": id,
        "email": email,
        "name": name,
        "start_time": start,
        "end_time": end,
        "days": days,
        "active": active,
    })
}

fn officer_dto(id: &str, email: &str, active: bool) -> PageOfficerDto {
    PageOfficerDto {
        id: id.to_owned(),
        user_id: None,
        email: email.to_owned(),
        name: Some(format!("Officer {id}")),
        role: None,
        start_time: String::new(),
        end_time: String::new(),
        days: Vec::new(),
        notes: None,
        active,
    }
}

async fn active_tokens(submission_id: Uuid) -> laravel::Result<i64> {
    db::query!(
        "SELECT count(*) FROM submission_discussion_tokens
         WHERE submission_id = {submission_id} AND revoked_at IS NULL"
    )
    .scalar::<i64>()
    .await
    .map(|count| count.unwrap_or(0))
}

async fn officer_tokens(submission_id: Uuid, officer_id: &str) -> laravel::Result<i64> {
    db::query!(
        "SELECT count(*) FROM submission_discussion_tokens
         WHERE submission_id = {submission_id} AND page_officer_id = {officer_id} AND revoked_at IS NULL"
    )
    .scalar::<i64>()
    .await
    .map(|count| count.unwrap_or(0))
}

async fn discussion_outbox_count(recipient: &str) -> laravel::Result<i64> {
    db::query!(
        "SELECT count(*) FROM email_outbox
         WHERE recipient = {recipient} AND purpose = 'discussion_link'"
    )
    .scalar::<i64>()
    .await
    .map(|count| count.unwrap_or(0))
}

#[derive(db::FromRow)]
struct OutboxRow {
    id: Uuid,
    recipient: String,
    subject: String,
    body_text: String,
}

async fn outbox_for(recipient: &str) -> laravel::Result<Vec<OutboxRow>> {
    db::query!(
        "SELECT id, recipient, subject, body_text FROM email_outbox
         WHERE recipient = {recipient} AND purpose = 'discussion_link'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<OutboxRow>()
    .await
}

#[test]
fn automatic_discussion_email_id_is_rfc4122_uuid_v5() {
    let dns_namespace = Uuid::parse_str("6ba7b810-9dad-11d1-80b4-00c04fd430c8").expect("dns namespace");
    let id = discussion_links::uuid_v5(&dns_namespace, b"www.example.com");
    assert_eq!(
        id.to_string(),
        "2ed6657d-e927-568b-95e1-2665a8aea6a2",
        "UUIDv5 DNS www.example.com vector"
    );
    let submission = Uuid::parse_str("01900000-0000-7000-8000-0000000000aa").expect("submission uuid");
    let email_id = discussion_links::response_discussion_email_id(&submission, "officer1");
    assert_eq!(
        email_id,
        discussion_links::uuid_v5(&submission, b"discussion-email:officer1")
    );
    assert_eq!(email_id.get_version_num(), 5);
}

#[laravel::test]
async fn automatic_discussion_delivery_respects_flags_roster_and_is_idempotent(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:00:00Z"));
    let officers = json!([
        officer(
            "officer1",
            "auto.officer@example.test",
            "Petugas Otomatis",
            true,
            "",
            "",
            &[]
        ),
        officer(
            "officer-off",
            "auto.inactive@example.test",
            "Petugas Nonaktif",
            false,
            "",
            "",
            &[]
        ),
    ]);
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Automatic Discussion Page",
            "slug": "auto-discussion-page",
            "initial_draft": {
                "settings": {
                    "officers": officers,
                    "notify_officers": true,
                    "notify_only_on_duty": false
                }
            }
        }),
    )
    .await;

    // Settings flags persist and are exposed by the page detail API.
    let detail = app.get(format!("/api/v1/pages/{asset_id}")).token(DEMO_API_TOKEN).await;
    detail
        .assert_ok()
        .assert_json_path("draft.settings.notify_officers", true)
        .assert_json_path("draft.settings.notify_only_on_duty", false);

    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Responden Otomatis" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id)?;

    // Only the active roster officer receives a token + deterministic email.
    assert_eq!(active_tokens(submission_uuid).await?, 1);
    assert_eq!(officer_tokens(submission_uuid, "officer1").await?, 1);
    assert_eq!(officer_tokens(submission_uuid, "officer-off").await?, 0);
    assert_eq!(discussion_outbox_count("auto.officer@example.test").await?, 1);
    assert_eq!(discussion_outbox_count("auto.inactive@example.test").await?, 0);

    let rows = outbox_for("auto.officer@example.test").await?;
    assert_eq!(rows.len(), 1);
    let expected_email_id = discussion_links::response_discussion_email_id(&submission_uuid, "officer1");
    assert_eq!(rows[0].id, expected_email_id);
    assert_eq!(rows[0].recipient, "auto.officer@example.test");
    assert!(rows[0].subject.contains("Automatic Discussion Page"));
    assert!(
        rows[0].body_text.contains("/discussion-access/"),
        "automatic email should include the discussion link: {}",
        rows[0].body_text
    );
    let auto_link = rows[0]
        .body_text
        .split_whitespace()
        .find(|token| token.contains("/discussion-access/"))
        .expect("link in email body")
        .to_owned();

    // Manual issuance reuses the automatic grant without a second email.
    let manual = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/links"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({ "page_officer_id": "officer1" }))
        .await;
    manual
        .assert_ok()
        .assert_json_path("reused", true)
        .assert_json_path("link", auto_link.clone());
    assert_eq!(discussion_outbox_count("auto.officer@example.test").await?, 1);
    assert_eq!(active_tokens(submission_uuid).await?, 1);

    // Retrying automatic delivery is idempotent: no duplicate tokens or emails.
    let request = AutomaticDiscussionDelivery {
        workspace_id: demo_id(DEMO_WORKSPACE_ID),
        asset_id: Uuid::parse_str(&asset_id)?,
        submission_id: submission_uuid,
        officers: vec![
            officer_dto("officer1", "auto.officer@example.test", true),
            officer_dto("officer-off", "auto.inactive@example.test", false),
        ],
        notify_only_on_duty: false,
        submitted_at: ts("2026-06-01T03:00:00Z"),
    };
    assert_eq!(discussion_links::issue_response_discussion_links(&request).await?, 1);
    assert_eq!(discussion_outbox_count("auto.officer@example.test").await?, 1);
    assert_eq!(outbox_for("auto.officer@example.test").await?.len(), 1);
    assert_eq!(active_tokens(submission_uuid).await?, 1);

    // Unmatched roster recipients (same ID but different email, or unknown ID) are skipped.
    let unmatched = AutomaticDiscussionDelivery {
        officers: vec![
            officer_dto("officer1", "wrong.email@example.test", true),
            officer_dto("ghost", "auto.officer@example.test", true),
        ],
        ..request.clone()
    };
    assert_eq!(discussion_links::issue_response_discussion_links(&unmatched).await?, 0);
    assert_eq!(discussion_outbox_count("auto.officer@example.test").await?, 1);
    assert_eq!(discussion_outbox_count("wrong.email@example.test").await?, 0);
    assert_eq!(active_tokens(submission_uuid).await?, 1);

    // Page without notify_officers keeps the default off behavior (no automatic delivery).
    let (_off_asset, off_slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Manual Discussion Page",
            "slug": "manual-discussion-page",
            "initial_draft": {
                "settings": {
                    "officers": [
                        officer(
                            "officer1",
                            "auto.officer@example.test",
                            "Petugas Otomatis",
                            true,
                            "",
                            "",
                            &[]
                        )
                    ]
                }
            }
        }),
    )
    .await;
    let off_detail = app
        .get(format!("/api/v1/pages/{_off_asset}"))
        .token(DEMO_API_TOKEN)
        .await;
    off_detail
        .assert_ok()
        .assert_json_path("draft.settings.notify_officers", false)
        .assert_json_path("draft.settings.notify_only_on_duty", false);
    let off_receipt = submit_public_page(&app, &off_slug, json!({ "f_name": "Manual Only" })).await;
    let off_submission = Uuid::parse_str(off_receipt["submission_id"].as_str().expect("off submission id"))?;
    assert_eq!(active_tokens(off_submission).await?, 0);
    assert_eq!(discussion_outbox_count("auto.officer@example.test").await?, 1);

    // Draft settings update accepts and persists both delivery flags.
    let draft = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Flag Update Page",
            "slug": "flag-update-page"
        }),
    )
    .await;
    let draft_id = draft["asset"]["id"].as_str().expect("draft page id");
    app.put(format!("/api/v1/pages/{draft_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": {
                "notify_officers": true,
                "notify_only_on_duty": true
            }
        }))
        .await
        .assert_ok();
    app.get(format!("/api/v1/pages/{draft_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.settings.notify_officers", true)
        .assert_json_path("draft.settings.notify_only_on_duty", true);

    Ok(())
}

#[laravel::test]
async fn automatic_discussion_delivery_applies_duty_filter_at_submission_time(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:00:00Z")); // Monday 10:00 Asia/Jakarta
    let (_asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Duty Filter Discussion Page",
            "slug": "duty-filter-discussion-page",
            "initial_draft": {
                "settings": {
                    "notify_officers": true,
                    "notify_only_on_duty": true,
                    "officers": [
                        officer("day", "duty.day@example.test", "Petugas Siang", true, "08:00", "16:00", &["monday"]),
                        officer("night", "duty.night@example.test", "Petugas Malam", true, "18:00", "22:00", &["monday"]),
                        officer("any", "duty.any@example.test", "Petugas Kapan Saja", true, "", "", &[])
                    ]
                }
            }
        }),
    )
    .await;

    let first = submit_public_page(&app, &slug, json!({ "f_name": "Siang" })).await;
    let first_id = Uuid::parse_str(first["submission_id"].as_str().expect("first id"))?;
    assert_eq!(officer_tokens(first_id, "day").await?, 1);
    assert_eq!(officer_tokens(first_id, "night").await?, 0);
    assert_eq!(officer_tokens(first_id, "any").await?, 1);
    assert_eq!(active_tokens(first_id).await?, 2);
    assert_eq!(discussion_outbox_count("duty.day@example.test").await?, 1);
    assert_eq!(discussion_outbox_count("duty.night@example.test").await?, 0);
    assert_eq!(discussion_outbox_count("duty.any@example.test").await?, 1);

    // Monday 20:00 Asia/Jakarta: night + anytime officers qualify, daytime officer is off duty.
    app.travel_to(ts("2026-06-01T13:00:00Z"));
    let second = submit_public_page(&app, &slug, json!({ "f_name": "Malam" })).await;
    let second_id = Uuid::parse_str(second["submission_id"].as_str().expect("second id"))?;
    assert_eq!(officer_tokens(second_id, "day").await?, 0);
    assert_eq!(officer_tokens(second_id, "night").await?, 1);
    assert_eq!(officer_tokens(second_id, "any").await?, 1);
    assert_eq!(active_tokens(second_id).await?, 2);
    assert_eq!(discussion_outbox_count("duty.day@example.test").await?, 1);
    assert_eq!(discussion_outbox_count("duty.night@example.test").await?, 1);
    assert_eq!(discussion_outbox_count("duty.any@example.test").await?, 2);
    // First submission evidence remains untouched by the later submission.
    assert_eq!(active_tokens(first_id).await?, 2);

    // Direct automatic delivery at an off-duty instant skips scheduled officers but keeps always-on officers.
    let (direct_asset, direct_slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Direct Duty Filter Page",
            "slug": "direct-duty-filter-page",
            "initial_draft": {
                "settings": {
                    "notify_officers": false,
                    "notify_only_on_duty": true,
                    "officers": [
                        officer("day", "duty.day@example.test", "Petugas Siang", true, "08:00", "16:00", &["monday"]),
                        officer("night", "duty.night@example.test", "Petugas Malam", true, "18:00", "22:00", &["monday"]),
                        officer("any", "duty.any@example.test", "Petugas Kapan Saja", true, "", "", &[])
                    ]
                }
            }
        }),
    )
    .await;
    let third = submit_public_page(&app, &direct_slug, json!({ "f_name": "Direct" })).await;
    let third_id = Uuid::parse_str(third["submission_id"].as_str().expect("third id"))?;
    assert_eq!(active_tokens(third_id).await?, 0);
    let request = AutomaticDiscussionDelivery {
        workspace_id: demo_id(DEMO_WORKSPACE_ID),
        asset_id: Uuid::parse_str(&direct_asset)?,
        submission_id: third_id,
        officers: vec![
            officer_dto("day", "duty.day@example.test", true),
            officer_dto("night", "duty.night@example.test", true),
            officer_dto("any", "duty.any@example.test", true),
        ],
        notify_only_on_duty: true,
        submitted_at: ts("2026-06-02T03:00:00Z"), // Tuesday 10:00 WIB: Monday-only schedules are off duty
    };
    app.travel_to(ts("2026-06-02T03:00:00Z"));
    assert_eq!(discussion_links::issue_response_discussion_links(&request).await?, 1);
    assert_eq!(officer_tokens(third_id, "day").await?, 0);
    assert_eq!(officer_tokens(third_id, "night").await?, 0);
    assert_eq!(officer_tokens(third_id, "any").await?, 1);
    assert_eq!(active_tokens(third_id).await?, 1);
    assert_eq!(discussion_outbox_count("duty.any@example.test").await?, 3);

    Ok(())
}

mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::ticket_sla::check_simple_sla;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};
use support::{create_api_token, demo_id, principal, seed_demo};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

#[derive(db::FromRow)]
struct OutboxRow {
    purpose: String,
    recipient: String,
    subject: String,
    body_text: String,
}

async fn escalation_outbox(recipient: &str) -> laravel::Result<Vec<OutboxRow>> {
    db::query!(
        "SELECT purpose, recipient, subject, body_text
         FROM email_outbox
         WHERE recipient = {recipient} AND purpose = 'sla_escalation'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<OutboxRow>()
    .await
}

async fn published_sla_page(app: &Application, slug: &str, settings: Value) -> (String, String) {
    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "SLA Test Page",
            "slug": slug,
            "initial_draft": { "settings": settings }
        }))
        .await;
    created.assert_created();
    let asset_id = created.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    (asset_id, slug.to_owned())
}

#[laravel::test]
async fn ticket_sla_calendar_api_validates_persists_and_requires_settings_permission(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    create_api_token(demo_id(DEMO_EDITOR_ID), demo_id(DEMO_WORKSPACE_ID), "editor-token").await?;

    let initial = app
        .get("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .await;
    initial.assert_ok();
    initial
        .assert_json_path("enabled", false)
        .assert_json_path("timezone", "Asia/Jakarta")
        .assert_json_path("weekdays", json!([1, 2, 3, 4, 5]))
        .assert_json_path("opens", "08:00")
        .assert_json_path("closes", "17:00")
        .assert_json_path("holidays", json!([]));

    let valid = json!({
        "enabled": true,
        "timezone": "Asia/Jakarta",
        "weekdays": [1, 2, 3, 4, 5],
        "opens": "08:00",
        "closes": "17:00",
        "holidays": ["2026-08-17", "2026-12-25"]
    });
    let saved = app
        .put("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .json(valid.clone())
        .await;
    saved.assert_ok();
    assert_eq!(saved.json(), valid);
    app.get("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("enabled", true)
        .assert_json_path("holidays.0", "2026-08-17");

    // Disabled calendars skip validation so a schedule can be cleared before re-enabling.
    let disabled = json!({
        "enabled": false,
        "timezone": "",
        "weekdays": [],
        "opens": "",
        "closes": "",
        "holidays": []
    });
    app.put("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .json(disabled.clone())
        .await
        .assert_ok()
        .assert_json_path("enabled", false)
        .assert_json_path("timezone", "");
    app.get("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("enabled", false)
        .assert_json_path("weekdays", json!([]));

    // Bad JSON body -> 400 INVALID_CALENDAR.
    app.put("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_CALENDAR");
    app.put("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_CALENDAR");

    let invalid_cases = [
        json!({
            "enabled": true,
            "timezone": "UTC",
            "weekdays": [1, 1],
            "opens": "08:00",
            "closes": "17:00",
            "holidays": []
        }),
        json!({
            "enabled": true,
            "timezone": "Mars/Olympus",
            "weekdays": [1],
            "opens": "08:00",
            "closes": "17:00",
            "holidays": []
        }),
        json!({
            "enabled": true,
            "timezone": "UTC",
            "weekdays": [1],
            "opens": "17:00",
            "closes": "08:00",
            "holidays": []
        }),
        json!({
            "enabled": true,
            "timezone": "UTC",
            "weekdays": [1],
            "opens": "8:00",
            "closes": "17:00",
            "holidays": []
        }),
        json!({
            "enabled": true,
            "timezone": "UTC",
            "weekdays": [7],
            "opens": "08:00",
            "closes": "17:00",
            "holidays": []
        }),
        json!({
            "enabled": true,
            "timezone": "UTC",
            "weekdays": [],
            "opens": "08:00",
            "closes": "17:00",
            "holidays": []
        }),
        json!({
            "enabled": true,
            "timezone": "UTC",
            "weekdays": [1],
            "opens": "08:00",
            "closes": "17:00",
            "holidays": ["2026-02-30"]
        }),
    ];
    for case in invalid_cases {
        app.put("/api/v1/settings/ticket-sla-calendar")
            .token(DEMO_API_TOKEN)
            .json(case)
            .await
            .assert_unprocessable()
            .assert_json_path("code", "INVALID_CALENDAR");
    }

    // Members without the settings permission receive 403 FORBIDDEN for GET and PUT.
    app.get("/api/v1/settings/ticket-sla-calendar")
        .token("editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put("/api/v1/settings/ticket-sla-calendar")
        .token("editor-token")
        .json(valid)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Stored valid calendar stays persisted after rejected mutations.
    app.put("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "enabled": true,
            "timezone": "UTC",
            "weekdays": [1, 2, 3, 4, 5],
            "opens": "09:00",
            "closes": "16:30",
            "holidays": ["2026-01-01"]
        }))
        .await
        .assert_ok();
    app.get("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("opens", "09:00")
        .assert_json_path("closes", "16:30")
        .assert_json_path("holidays.0", "2026-01-01");

    Ok(())
}

#[laravel::test]
async fn simple_sla_monitor_boundaries_and_escalation_thresholds(_app: Application) -> laravel::Result<()> {
    let start = ts("2026-06-01T00:00:00Z");

    let warning = check_simple_sla(start, start.plus(420.minutes()), 10, 0);
    assert_eq!(warning.status, "warning");
    assert_eq!(warning.elapsed_minutes, 420);
    assert_eq!(warning.remaining_minutes, 180);
    assert!(!warning.should_escalate);

    let just_before_warning = check_simple_sla(start, start.plus(419.minutes()), 10, 0);
    assert_eq!(just_before_warning.status, "normal");

    let breached = check_simple_sla(start, start.plus(600.minutes()), 10, 0);
    assert_eq!(breached.status, "breached");
    assert_eq!(breached.elapsed_minutes, 600);
    assert_eq!(breached.remaining_minutes, 0);
    assert!(breached.should_escalate);

    let escalation_early = check_simple_sla(start, start.plus(240.minutes()), 10, 4);
    assert_eq!(escalation_early.status, "normal");
    assert!(escalation_early.should_escalate);
    let escalation_just_before = check_simple_sla(start, start.plus(239.minutes()), 10, 4);
    assert!(!escalation_just_before.should_escalate);

    let disabled = check_simple_sla(start, start.plus(1000.minutes()), 0, 4);
    assert_eq!(disabled.status, "normal");
    assert_eq!(disabled.elapsed_minutes, 0);
    assert_eq!(disabled.remaining_minutes, 0);
    assert!(!disabled.should_escalate);
    assert!(disabled.due_at.is_none());

    Ok(())
}

#[laravel::test]
async fn submissions_expose_sla_status_and_escalate_once_at_threshold(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let start = ts("2026-06-01T00:00:00Z");
    app.travel_to(start);

    let settings = json!({
        "enable_sla_tracking": true,
        "sla_hours": 10,
        "escalate_to_email": "lead@example.test",
        "escalation_timeout_hours": 0,
        "officers": [{
            "id": "off-sla",
            "email": "officer@example.test",
            "name": "Officer SLA",
            "start_time": "",
            "end_time": "",
            "days": [],
            "active": true
        }],
        "assignment_mode": "round_robin"
    });
    let (asset_id, slug) = published_sla_page(&app, "sla-monitor-page", settings).await;

    let receipt = support::submit_public_page(&app, &slug, json!({ "f_name": "Respondent One" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id).expect("uuid");
    db::query!("UPDATE submissions SET created_at = {start} WHERE id = {submission_uuid}")
        .update()
        .await?;

    // 7 hours elapsed of a 10-hour budget -> warning, not yet escalating.
    app.travel_to(start.plus(420.minutes()));
    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("submissions.0.sla_status", "warning")
        .assert_json_path("submissions.0.sla_elapsed_minutes", 420)
        .assert_json_path("submissions.0.sla_remaining_minutes", 180)
        .assert_json_path("submissions.0.sla_should_escalate", false)
        .assert_json_path("submissions.0.assigned_officer_name", "Officer SLA");
    assert!(escalation_outbox("lead@example.test").await?.is_empty());

    // At 10 hours the SLA is breached and one escalation email is enqueued lazily on read.
    app.travel_to(start.plus(600.minutes()));
    app.get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("submissions.0.sla_status", "breached")
        .assert_json_path("submissions.0.sla_elapsed_minutes", 600)
        .assert_json_path("submissions.0.sla_remaining_minutes", 0)
        .assert_json_path("submissions.0.sla_should_escalate", true);
    let outbox = escalation_outbox("lead@example.test").await?;
    assert_eq!(outbox.len(), 1);
    assert_eq!(outbox[0].purpose, "sla_escalation");
    assert_eq!(outbox[0].recipient, "lead@example.test");
    assert!(outbox[0].subject.contains("Peringatan SLA"));
    assert!(outbox[0].body_text.contains("Respondent One") || outbox[0].body_text.contains("SLA Test Page"));
    assert!(outbox[0].body_text.contains("Officer SLA"));
    assert!(
        outbox[0]
            .body_text
            .contains(&format!("/responses?asset={asset_id}&submission={submission_id}")),
        "escalation email must contain a review link, got {}",
        outbox[0].body_text
    );

    // Repeated reads and the scheduled command do not escalate the same submission twice.
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("sla_status", "breached");
    app.command("tickets:sla-alerts")
        .await
        .assert_successful()
        .assert_output_contains("SLA alerts dispatched: 0");
    assert_eq!(escalation_outbox("lead@example.test").await?.len(), 1);

    // A second unread submission is picked up by the scheduled command.
    let second = support::submit_public_page(&app, &slug, json!({ "f_name": "Respondent Two" })).await;
    let second_id = Uuid::parse_str(second["submission_id"].as_str().expect("submission id")).expect("uuid");
    db::query!("UPDATE submissions SET created_at = {start} WHERE id = {second_id}")
        .update()
        .await?;
    app.travel_to(start.plus(700.minutes()));
    app.command("tickets:sla-alerts")
        .await
        .assert_successful()
        .assert_output_contains("SLA alerts dispatched: 1");
    assert_eq!(escalation_outbox("lead@example.test").await?.len(), 2);
    app.command("tickets:sla-alerts")
        .await
        .assert_successful()
        .assert_output_contains("SLA alerts dispatched: 0");
    assert_eq!(escalation_outbox("lead@example.test").await?.len(), 2);

    // Approved submissions stop escalating even when overdue.
    let third = support::submit_public_page(&app, &slug, json!({ "f_name": "Respondent Three" })).await;
    let third_id = Uuid::parse_str(third["submission_id"].as_str().expect("submission id")).expect("uuid");
    support::approve_submission(&app, DEMO_API_TOKEN, &asset_id, &third_id.to_string()).await;
    db::query!("UPDATE submissions SET created_at = {start} WHERE id = {third_id}")
        .update()
        .await?;
    app.command("tickets:sla-alerts")
        .await
        .assert_successful()
        .assert_output_contains("SLA alerts dispatched: 0");
    assert_eq!(escalation_outbox("lead@example.test").await?.len(), 2);

    // Pages without SLA tracking keep SLA fields omitted.
    let (plain_asset, plain_slug) = published_sla_page(&app, "sla-disabled-page", json!({})).await;
    support::submit_public_page(&app, &plain_slug, json!({ "f_name": "Plain" })).await;
    app.get(format!("/api/v1/assets/{plain_asset}/submissions"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_missing_path("submissions.0.sla_status");

    Ok(())
}

#[laravel::test]
async fn web_settings_include_service_calendar_and_update_redirects(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let page = app.get("/settings").acting_as(&admin).await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("service_calendar.enabled", false)
        .equals("service_calendar.timezone", "Asia/Jakarta")
        .equals("service_calendar.opens", "08:00");

    app.put("/settings/ticket-sla-calendar")
        .acting_as(&admin)
        .json(json!({
            "enabled": true,
            "timezone": "Asia/Makassar",
            "weekdays": [1, 2, 3],
            "opens": "07:30",
            "closes": "15:30",
            "holidays": []
        }))
        .await
        .assert_redirect();

    app.get("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("timezone", "Asia/Makassar")
        .assert_json_path("opens", "07:30")
        .assert_json_path("weekdays", json!([1, 2, 3]));

    app.get("/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("service_calendar.enabled", true)
        .equals("service_calendar.timezone", "Asia/Makassar")
        .equals("service_calendar.closes", "15:30");

    Ok(())
}

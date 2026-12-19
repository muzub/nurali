mod support;

use app::dto::ticket_sla::ServiceCalendarDto;
use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use app::services::ticket_sla::{SlaEventInput, TicketSlaEvaluation, evaluate_ticket_sla};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};
use support::{seed_demo, submit_public_page};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn calendar(enabled: bool) -> ServiceCalendarDto {
    ServiceCalendarDto {
        enabled,
        timezone: "Asia/Jakarta".to_owned(),
        weekdays: vec![1, 2, 3, 4, 5],
        opens: "08:00".to_owned(),
        closes: "17:00".to_owned(),
        holidays: vec!["2026-06-02".to_owned()],
    }
}

fn event(at: Timestamp, mode: &str, until: Option<Timestamp>) -> SlaEventInput {
    SlaEventInput {
        at,
        mode: mode.to_owned(),
        sla_until: until,
    }
}

#[test]
fn ticket_clock_matches_fixtures_and_boundaries() {
    let start = ts("2026-06-01T00:00:00Z");
    let disabled = ServiceCalendarDto::default();

    // OFFICER-ASSIGNMENT-SLA-005: 80% boundary is warning, mode running.
    let warning = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: start.plus(480.minutes()),
        final_status: false,
        calendar: &disabled,
        timeline: &[],
    })
    .expect("ticket SLA");
    assert_eq!(warning.target_hours, 10);
    assert_eq!(warning.elapsed_minutes, 480);
    assert_eq!(warning.mode, "running");
    assert_eq!(warning.status, "warning");
    assert_eq!(warning.due_at, Some(start.plus(600.minutes())));

    // Below 80% is normal, at 100% breached without due_at.
    let normal = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: start.plus(479.minutes()),
        final_status: false,
        calendar: &disabled,
        timeline: &[],
    })
    .expect("ticket SLA");
    assert_eq!(normal.status, "normal");
    assert_eq!(normal.due_at, Some(start.plus(600.minutes())));

    let breached = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: start.plus(600.minutes()),
        final_status: false,
        calendar: &disabled,
        timeline: &[],
    })
    .expect("ticket SLA");
    assert_eq!(breached.status, "breached");
    assert_eq!(breached.elapsed_minutes, 600);
    assert_eq!(breached.mode, "running");
    assert!(breached.due_at.is_none());

    // OFFICER-ASSIGNMENT-SLA-006: target outside 1..=720 or missing creation -> null.
    for target in [0, -1, 721] {
        let absent = evaluate_ticket_sla(&TicketSlaEvaluation {
            target_hours: target,
            created_at: Some(start),
            updated_at: start,
            now: start.plus(60.minutes()),
            final_status: false,
            calendar: &disabled,
            timeline: &[],
        });
        assert!(absent.is_none(), "target {target} must be absent");
    }
    assert!(
        evaluate_ticket_sla(&TicketSlaEvaluation {
            target_hours: 10,
            created_at: None,
            updated_at: start,
            now: start.plus(60.minutes()),
            final_status: false,
            calendar: &disabled,
            timeline: &[],
        })
        .is_none()
    );
}

#[test]
fn ticket_clock_calendar_excludes_closures_and_holidays() {
    let calendar = calendar(true);
    // Monday 08:00 Asia/Jakarta = 01:00 UTC; Tuesday 2026-06-02 is a holiday.
    let start = ts("2026-06-01T01:00:00Z");
    let monday_noon_local = ts("2026-06-01T05:00:00Z");
    let sla = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: monday_noon_local,
        final_status: false,
        calendar: &calendar,
        timeline: &[],
    })
    .expect("ticket SLA");
    assert_eq!(sla.elapsed_minutes, 240);
    assert_eq!(sla.status, "normal");
    assert_eq!(sla.mode, "running");
    assert_eq!(sla.due_at, Some(ts("2026-06-03T02:00:00Z")));

    // Tuesday 10:00 local is a holiday: elapsed stays at Monday's 9 service hours.
    let tuesday_holiday = ts("2026-06-02T03:00:00Z");
    let sla = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: tuesday_holiday,
        final_status: false,
        calendar: &calendar,
        timeline: &[],
    })
    .expect("ticket SLA");
    assert_eq!(sla.elapsed_minutes, 540);
    assert_eq!(sla.status, "warning");
    assert_eq!(sla.due_at, Some(ts("2026-06-03T02:00:00Z")));

    // After the calendar is disabled, the same wall duration counts continuously.
    let continuous = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: monday_noon_local,
        final_status: false,
        calendar: &ServiceCalendarDto::default(),
        timeline: &[],
    })
    .expect("ticket SLA");
    assert_eq!(continuous.elapsed_minutes, 240);
    assert_eq!(continuous.due_at, Some(monday_noon_local.plus(360.minutes())));
}

#[test]
fn ticket_clock_pauses_resumes_and_stops() {
    let disabled = ServiceCalendarDto::default();
    let start = ts("2026-06-01T00:00:00Z");
    let paused = vec![event(
        start.plus(120.minutes()),
        "paused",
        Some(start.plus(300.minutes())),
    )];

    // During the active pause no time accrues and no due date is shown.
    let during = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: start.plus(200.minutes()),
        final_status: false,
        calendar: &disabled,
        timeline: &paused,
    })
    .expect("ticket SLA");
    assert_eq!(during.elapsed_minutes, 120);
    assert_eq!(during.mode, "paused");
    assert_eq!(during.status, "normal");
    assert!(during.due_at.is_none());

    // Once the pause expiry passes, time resumes even without a new event.
    let resumed = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: start.plus(360.minutes()),
        final_status: false,
        calendar: &disabled,
        timeline: &paused,
    })
    .expect("ticket SLA");
    assert_eq!(resumed.elapsed_minutes, 180);
    assert_eq!(resumed.mode, "running");
    assert_eq!(resumed.due_at, Some(start.plus(780.minutes())));

    // A paused event without expiry stays paused until another event arrives.
    let indefinite = vec![event(start.plus(120.minutes()), "paused", None)];
    let waiting = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: start.plus(600.minutes()),
        final_status: false,
        calendar: &disabled,
        timeline: &indefinite,
    })
    .expect("ticket SLA");
    assert_eq!(waiting.elapsed_minutes, 120);
    assert_eq!(waiting.mode, "paused");
    assert!(waiting.due_at.is_none());

    // Stopped tickets freeze elapsed time permanently.
    let stopped = vec![
        event(start.plus(120.minutes()), "paused", Some(start.plus(300.minutes()))),
        event(start.plus(420.minutes()), "stopped", None),
    ];
    let frozen = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start.plus(420.minutes()),
        now: start.plus(900.minutes()),
        final_status: true,
        calendar: &disabled,
        timeline: &stopped,
    })
    .expect("ticket SLA");
    assert_eq!(frozen.elapsed_minutes, 240);
    assert_eq!(frozen.mode, "stopped");
    assert_eq!(frozen.status, "normal");
    assert!(frozen.due_at.is_none());

    // Final approval/rejection without a stored stop event counts only to updated_at.
    let fallback = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start.plus(400.minutes()),
        now: start.plus(900.minutes()),
        final_status: true,
        calendar: &disabled,
        timeline: &[],
    })
    .expect("ticket SLA");
    assert_eq!(fallback.elapsed_minutes, 400);
    assert_eq!(fallback.mode, "stopped");
    assert!(fallback.due_at.is_none());

    // Events outside [cursor, now] and invalid modes are ignored.
    let noisy = vec![
        event(start.minus(60.minutes()), "stopped", None),
        event(start.plus(60.minutes()), "  ", None),
        event(start.plus(1000.minutes()), "stopped", None),
        event(start.plus(120.minutes()), "paused", Some(start.plus(300.minutes()))),
    ];
    let ignored = evaluate_ticket_sla(&TicketSlaEvaluation {
        target_hours: 10,
        created_at: Some(start),
        updated_at: start,
        now: start.plus(360.minutes()),
        final_status: false,
        calendar: &disabled,
        timeline: &noisy,
    })
    .expect("ticket SLA");
    assert_eq!(ignored.elapsed_minutes, 180);
    assert_eq!(ignored.mode, "running");
}

async fn published_clock_page(app: &Application, slug: &str, settings: Value) -> (String, String) {
    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Ticket Clock Page",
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

#[derive(db::FromRow)]
struct SlaEventModeRow {
    sla_mode: String,
}

#[laravel::test]
async fn ticket_clock_integrates_calendar_clarification_pause_and_review_stop(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let start = ts("2026-06-01T01:00:00Z"); // Monday 08:00 Asia/Jakarta
    app.travel_to(start);

    app.put("/api/v1/settings/ticket-sla-calendar")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "enabled": true,
            "timezone": "Asia/Jakarta",
            "weekdays": [1, 2, 3, 4, 5],
            "opens": "08:00",
            "closes": "17:00",
            "holidays": ["2026-06-02"]
        }))
        .await
        .assert_ok();

    let settings = json!({
        "enable_sla_tracking": true,
        "sla_hours": 10
    });
    let (asset_id, slug) = published_clock_page(&app, "ticket-clock-page", settings).await;
    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Clock Respondent" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id)?;
    db::query!("UPDATE submissions SET created_at = {start}, updated_at = {start} WHERE id = {submission_uuid}")
        .update()
        .await?;
    let show_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}");

    // Fresh ticket: 0 elapsed, 10h target, due Wednesday 09:00 Jakarta (Tuesday is a holiday).
    let initial = app.get(&show_url).token(DEMO_API_TOKEN).await;
    initial
        .assert_ok()
        .assert_json_path("ticket_sla.target_hours", 10)
        .assert_json_path("ticket_sla.elapsed_minutes", 0)
        .assert_json_path("ticket_sla.mode", "running")
        .assert_json_path("ticket_sla.status", "normal");
    let due = initial.json()["ticket_sla"]["due_at"]
        .as_str()
        .expect("due_at")
        .to_owned();
    assert_eq!(ts(&due).as_second(), ts("2026-06-03T02:00:00Z").as_second());

    // Monday 12:00 local -> 4 elapsed hours, still normal.
    app.travel_to(ts("2026-06-01T05:00:00Z"));
    let midday = app.get(&show_url).token(DEMO_API_TOKEN).await;
    midday
        .assert_ok()
        .assert_json_path("ticket_sla.elapsed_minutes", 240)
        .assert_json_path("ticket_sla.status", "normal")
        .assert_json_path("ticket_sla.mode", "running");
    let due = midday.json()["ticket_sla"]["due_at"]
        .as_str()
        .expect("due_at")
        .to_owned();
    assert_eq!(ts(&due).as_second(), ts("2026-06-03T02:00:00Z").as_second());

    // Pause-enabled stage tag + active review + pending clarification pauses the clock.
    let tag = app
        .post(format!("/api/v1/assets/{asset_id}/stage-tags"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "name": "Menunggu Jawaban",
            "color": "amber",
            "pause_sla": true
        }))
        .await;
    tag.assert_created();
    let tag_id = tag.json()["tags"][0]["id"].as_str().expect("tag id").to_owned();

    let started = app
        .patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await;
    started.assert_ok().assert_json_path("review_revision", 2);
    started.assert_json_path("ticket_sla.mode", "running");

    let created = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "officer_message": "Mohon lengkapi dokumen",
            "recipient_phone": "081234567890",
            "recipient_name": "Budi",
            "ttl_days": 2,
            "stage_tag_id": tag_id
        }))
        .await;
    created.assert_created();
    created
        .assert_json_path("review_state.sla.mode", "paused")
        .assert_json_path("review_state.sla.elapsed_minutes", 240)
        .assert_json_path("review_state.sla.target_hours", 10)
        .assert_json_path("review_state.sla.status", "normal");
    let created_json = created.json();
    assert!(created_json["review_state"]["sla"]["due_at"].is_null());
    let clarification_token = created_json["token"].as_str().expect("clarification token").to_owned();

    // Tuesday 10:00 local is a holiday and inside the pause: elapsed stays at 240.
    app.travel_to(ts("2026-06-02T03:00:00Z"));
    let paused = app.get(&show_url).token(DEMO_API_TOKEN).await;
    paused
        .assert_ok()
        .assert_json_path("ticket_sla.elapsed_minutes", 240)
        .assert_json_path("ticket_sla.mode", "paused")
        .assert_json_path("ticket_sla.status", "normal");
    assert!(paused.json()["ticket_sla"]["due_at"].is_null());

    // Public reply resolves the clarification -> clock resumes even though Tuesday is a holiday.
    app.post(format!("/api/v1/public/clarifications/{clarification_token}/reply"))
        .json(json!({ "reply_text": "Dokumen sudah dilengkapi", "file_ids": [] }))
        .await
        .assert_ok()
        .assert_json_path("success", true);
    let resumed = app.get(&show_url).token(DEMO_API_TOKEN).await;
    resumed
        .assert_ok()
        .assert_json_path("ticket_sla.elapsed_minutes", 240)
        .assert_json_path("ticket_sla.mode", "running")
        .assert_json_path("ticket_sla.status", "normal");
    let due = resumed.json()["ticket_sla"]["due_at"]
        .as_str()
        .expect("due_at")
        .to_owned();
    assert_eq!(ts(&due).as_second(), ts("2026-06-03T07:00:00Z").as_second());

    // Wednesday 10:00 local -> 2 more service hours (6h total), normal, due 14:00 local.
    app.travel_to(ts("2026-06-03T03:00:00Z"));
    let wednesday = app.get(&show_url).token(DEMO_API_TOKEN).await;
    wednesday
        .assert_ok()
        .assert_json_path("ticket_sla.elapsed_minutes", 360)
        .assert_json_path("ticket_sla.mode", "running")
        .assert_json_path("ticket_sla.status", "normal");
    let due = wednesday.json()["ticket_sla"]["due_at"]
        .as_str()
        .expect("due_at")
        .to_owned();
    assert_eq!(ts(&due).as_second(), ts("2026-06-03T07:00:00Z").as_second());
    let revision = wednesday.json()["review_revision"].as_i64().expect("revision");

    // Approval stops the clock; later reads keep elapsed frozen and omit due_at.
    let approved = app
        .patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": revision }))
        .await;
    approved
        .assert_ok()
        .assert_json_path("status", "approved")
        .assert_json_path("ticket_sla.mode", "stopped")
        .assert_json_path("ticket_sla.elapsed_minutes", 360)
        .assert_json_path("ticket_sla.status", "normal");
    assert!(approved.json()["ticket_sla"]["due_at"].is_null());

    app.travel_to(ts("2026-06-03T06:00:00Z"));
    let stopped = app.get(&show_url).token(DEMO_API_TOKEN).await;
    stopped
        .assert_ok()
        .assert_json_path("ticket_sla.mode", "stopped")
        .assert_json_path("ticket_sla.elapsed_minutes", 360)
        .assert_json_path("ticket_sla.status", "normal");
    assert!(stopped.json()["ticket_sla"]["due_at"].is_null());

    let events: Vec<SlaEventModeRow> = db::query!(
        "SELECT sla_mode FROM submission_sla_events
         WHERE submission_id = {submission_uuid}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<SlaEventModeRow>()
    .await?;
    let modes: Vec<&str> = events.iter().map(|row| row.sla_mode.as_str()).collect();
    assert_eq!(modes, vec!["paused", "running", "stopped"]);

    // Repeated reads do not append duplicate events.
    app.get(&show_url).token(DEMO_API_TOKEN).await.assert_ok();
    let count: i64 = db::query!("SELECT count(*) FROM submission_sla_events WHERE submission_id = {submission_uuid}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(count, 3);

    // Disabled tracking exposes no ticket clock.
    let (disabled_asset, disabled_slug) = published_clock_page(
        &app,
        "ticket-clock-disabled",
        json!({ "enable_sla_tracking": false, "sla_hours": 10 }),
    )
    .await;
    let disabled_receipt = submit_public_page(&app, &disabled_slug, json!({ "f_name": "No Clock" })).await;
    let disabled_submission = disabled_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    let disabled = app
        .get(format!(
            "/api/v1/assets/{disabled_asset}/submissions/{disabled_submission}"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    disabled.assert_ok();
    assert!(disabled.json()["ticket_sla"].is_null());

    Ok(())
}

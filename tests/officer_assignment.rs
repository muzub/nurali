mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::testing::prelude::*;
use serde_json::json;
use support::seed_demo;

fn officer(id: &str, email: &str, name: &str) -> serde_json::Value {
    json!({
        "id": id,
        "email": email,
        "name": name,
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": true
    })
}

#[laravel::test]
async fn page_settings_validate_officer_roster_schedule_and_clamp_sla(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Officer Settings",
            "slug": "officer-settings",
            "initial_draft": {
                "settings": {
                    "officers": [
                        {
                            "id": "off-a",
                            "email": "  Officer.A@Example.TEST ",
                            "name": " Officer A ",
                            "start_time": "08:00",
                            "end_time": "17:00",
                            "days": ["Monday", "Senin", "monday", " "],
                            "active": true
                        }
                    ],
                    "assignment_mode": "ROUND_ROBIN",
                    "enable_sla_tracking": true,
                    "sla_hours": 12,
                    "escalate_to_email": "  Lead@Example.TEST ",
                    "escalation_timeout_hours": 4
                }
            }
        }))
        .await;
    created.assert_created();
    let page_id = created.json()["asset"]["id"].as_str().expect("page id").to_owned();

    app.get(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.settings.assignment_mode", "round_robin")
        .assert_json_path("draft.settings.officers.0.id", "off-a")
        .assert_json_path("draft.settings.officers.0.email", "officer.a@example.test")
        .assert_json_path("draft.settings.officers.0.name", "Officer A")
        .assert_json_path("draft.settings.officers.0.start_time", "08:00")
        .assert_json_path("draft.settings.officers.0.days", json!(["monday", "senin"]))
        .assert_json_path("draft.settings.enable_sla_tracking", true)
        .assert_json_path("draft.settings.sla_hours", 12)
        .assert_json_path("draft.settings.escalate_to_email", "lead@example.test")
        .assert_json_path("draft.settings.escalation_timeout_hours", 4);

    let invalid_roster_cases = [
        (
            json!([{
                "id": "a",
                "email": "same@example.test",
                "start_time": "",
                "end_time": "",
                "days": [],
                "active": true
            }, {
                "id": "b",
                "email": "SAME@example.test",
                "start_time": "",
                "end_time": "",
                "days": [],
                "active": true
            }]),
            "officer email must be unique",
        ),
        (
            json!([{
                "id": "a",
                "email": "not-an-email",
                "start_time": "",
                "end_time": "",
                "days": [],
                "active": true
            }]),
            "officer email is invalid",
        ),
        (
            json!([{
                "id": "a",
                "email": "a@example.test",
                "start_time": "8:00",
                "end_time": "17:00",
                "days": [],
                "active": true
            }]),
            "officer duty time must use HH:mm",
        ),
        (
            json!([{
                "id": "a",
                "email": "a@example.test",
                "start_time": "09:00",
                "end_time": "09:00",
                "days": [],
                "active": true
            }]),
            "officer duty start and end times must differ",
        ),
    ];
    for (index, (officers, message)) in invalid_roster_cases.into_iter().enumerate() {
        app.post("/api/v1/pages")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "project_id": DEMO_PROJECT_PRODI_ID,
                "title": format!("Invalid Officer {index}"),
                "initial_draft": { "settings": { "officers": officers } }
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path("field_errors.officers", message);
    }

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Invalid Escalation",
            "initial_draft": { "settings": { "escalate_to_email": "bad" } }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.escalate_to_email", "invalid escalation email");

    // SLA hours are clamped to 1..720 and default to 24 when nonpositive.
    let clamped = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Clamped SLA",
            "initial_draft": { "settings": { "sla_hours": 9999 } }
        }))
        .await;
    clamped.assert_created();
    let clamped_id = clamped.json()["asset"]["id"].as_str().expect("page id").to_owned();
    app.get(format!("/api/v1/pages/{clamped_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.settings.sla_hours", 720)
        .assert_json_path("draft.settings.assignment_mode", "broadcast");
    let defaulted = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Default SLA",
            "initial_draft": { "settings": { "sla_hours": 0 } }
        }))
        .await;
    defaulted.assert_created();
    let defaulted_id = defaulted.json()["asset"]["id"].as_str().expect("page id").to_owned();
    app.get(format!("/api/v1/pages/{defaulted_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("draft.settings.sla_hours", 24);

    Ok(())
}

#[laravel::test]
async fn round_robin_assignment_splits_submissions_across_active_officers(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Round Robin Page",
            "slug": "round-robin-page",
            "initial_draft": {
                "settings": {
                    "officers": [
                        officer("off-a", "a.officer@example.test", "Alpha"),
                        officer("off-b", "b.officer@example.test", "Beta"),
                        {
                            "id": "off-c",
                            "email": "c.officer@example.test",
                            "name": "Inactive",
                            "start_time": "",
                            "end_time": "",
                            "days": [],
                            "active": false
                        }
                    ],
                    "assignment_mode": "round_robin"
                }
            }
        }))
        .await;
    page.assert_created();
    let asset_id = page.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    for index in 0..3 {
        app.post("/api/v1/public/pages/round-robin-page/submit")
            .json(json!({ "answers": { "f_name": format!("Respondent {index}") } }))
            .await
            .assert_created();
    }

    let listed = app
        .get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await;
    listed.assert_ok();
    let body = listed.json();
    let submissions = body["submissions"].as_array().expect("submissions");
    assert_eq!(submissions.len(), 3);
    // Newest first: sequence 3 -> Alpha, 2 -> Beta, 1 -> Alpha.
    assert_eq!(submissions[0]["assigned_officer_id"], "off-a");
    assert_eq!(submissions[0]["assigned_officer_name"], "Alpha");
    assert_eq!(submissions[0]["assigned_officer_email"], "a.officer@example.test");
    assert_eq!(submissions[1]["assigned_officer_id"], "off-b");
    assert_eq!(submissions[1]["assigned_officer_name"], "Beta");
    assert_eq!(submissions[1]["assigned_officer_email"], "b.officer@example.test");
    assert_eq!(submissions[2]["assigned_officer_id"], "off-a");

    // Broadcast mode keeps submissions unassigned.
    let broadcast = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Broadcast Page",
            "slug": "broadcast-page",
            "initial_draft": {
                "settings": {
                    "officers": [officer("off-a", "a.officer@example.test", "Alpha")],
                    "assignment_mode": "broadcast"
                }
            }
        }))
        .await;
    broadcast.assert_created();
    let broadcast_id = broadcast.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    app.post(format!("/api/v1/pages/{broadcast_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post("/api/v1/public/pages/broadcast-page/submit")
        .json(json!({ "answers": { "f_name": "Broadcast Respondent" } }))
        .await
        .assert_created();
    app.get(format!("/api/v1/assets/{broadcast_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_missing_path("submissions.0.assigned_officer_id");

    Ok(())
}

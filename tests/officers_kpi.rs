mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::officers::{is_recorded_decision, median_and_average, sla_compliance_rate};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, principal, seed_demo,
    submit_public_page,
};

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

#[test]
fn kpi_helpers_match_acceptance_fixtures() {
    // OFFICER-KPI-003: one breach in three assignments.
    assert_eq!(sla_compliance_rate(3, 1), 66.7);
    assert_eq!(sla_compliance_rate(0, 0), 100.0);

    // OFFICER-KPI-004: positive minima by submission -> median 10 and average 10.
    let (median, average) = median_and_average(&[5, 15]);
    assert_eq!(median, 10.0);
    assert_eq!(average, Some(10.0));
    assert_eq!(median_and_average(&[]), (0.0, None));

    // OFFICER-KPI-006/007: unknown status is not resolved; retired rejection still counts.
    assert!(!is_recorded_decision("outside", None));
    assert!(is_recorded_decision("old_denial", Some("rejected")));
    assert!(is_recorded_decision("approved", None));
    assert!(!is_recorded_decision("pending", None));
}

async fn kpi_page(app: &Application, slug: &str, officers: serde_json::Value) -> (String, String) {
    create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "KPI Page",
            "slug": slug,
            "initial_draft": {
                "settings": {
                    "officers": officers,
                    "assignment_mode": "round_robin",
                    "enable_sla_tracking": true,
                    "sla_hours": 10,
                    "escalation_timeout_hours": 0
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
async fn officers_kpi_report_aggregates_scope_metrics_and_filters(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:00:00Z")); // Monday 10:00 Asia/Jakarta

    // OFFICER-KPI-005: no pages -> empty report with zero compliance.
    let empty = app
        .get("/api/v1/officers/kpi?active_only=true")
        .token(DEMO_API_TOKEN)
        .await;
    empty
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("scope", "workspace")
        .assert_json_path("officers", json!([]))
        .assert_json_path("overall_sla_compliance", 0.0);
    // Missing auth -> 401.
    app.get("/api/v1/officers/kpi")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // OFFICER-KPI-001: user without responses permission -> 403.
    let field = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "field.kpi@example.test",
        "Field Staff",
        "field_staff",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(field.user.id, demo_id(DEMO_WORKSPACE_ID), "field-kpi-token").await?;
    app.get("/api/v1/officers/kpi")
        .token("field-kpi-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "kpi_officer",
        "KPI Officer",
        &["responses", "approve"],
    )
    .await?;
    let internal = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "kpi.internal@example.test",
        "KPI Internal",
        "kpi_officer",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(internal.user.id, demo_id(DEMO_WORKSPACE_ID), "kpi-internal-token").await?;
    let internal_id = internal.user.id.to_string();

    let officers = json!([
        {
            "id": "off-internal",
            "user_id": internal_id.clone(),
            "email": "kpi.internal@example.test",
            "name": "KPI Internal",
            "start_time": "",
            "end_time": "",
            "days": [],
            "active": true
        },
        {
            "id": "ext-1",
            "email": "mitra@example.test",
            "name": "Mitra Eksternal",
            "role": "Mitra",
            "start_time": "08:00",
            "end_time": "17:00",
            "days": ["monday"],
            "active": true
        }
    ]);
    let (asset_id, slug) = kpi_page(&app, "kpi-page", officers).await;

    // Three June 1 submissions for the internal officer plus one May 31 SLA breach.
    let sub1 = new_submission(&app, &slug, "KPI One").await;
    let sub2 = new_submission(&app, &slug, "KPI Two").await;
    let sub3 = new_submission(&app, &slug, "KPI Three").await;
    let breach_sub = new_submission(&app, &slug, "KPI Breach").await;
    for id in [&sub1, &sub2, &sub3] {
        let uuid = Uuid::parse_str(id)?;
        db::query!(
            "UPDATE submissions SET created_at = '2026-06-01T00:00:00Z'::timestamptz,
                    assigned_officer_id = {internal_id}, assigned_officer_name = 'KPI Internal',
                    assigned_officer_email = 'kpi.internal@example.test', assigned_at = '2026-06-01T00:00:00Z'::timestamptz
             WHERE id = {uuid}"
        )
        .update()
        .await?;
    }
    let breach_uuid = Uuid::parse_str(&breach_sub)?;
    db::query!(
        "UPDATE submissions SET created_at = '2026-05-31T10:00:00Z'::timestamptz,
                assigned_officer_id = {internal_id}, assigned_officer_name = 'KPI Internal',
                assigned_officer_email = 'kpi.internal@example.test'
         WHERE id = {breach_uuid}"
    )
    .update()
    .await?;

    // 01:00 UTC: start review on sub2 and send a team message on sub1 (both 60 minutes after creation).
    app.travel_to(ts("2026-06-01T01:00:00Z"));
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{sub2}/status"))
        .token("kpi-internal-token")
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{sub1}/discussion/actions"
    ))
    .token("kpi-internal-token")
    .json(json!({ "body": "Catatan KPI", "client_action_id": "kpi-msg-1" }))
    .await
    .assert_ok();

    // 02:00 UTC: approve sub2 (first decision at 120 minutes) and start sub3.
    app.travel_to(ts("2026-06-01T02:00:00Z"));
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{sub2}/status"))
        .token("kpi-internal-token")
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_ok();
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{sub3}/status"))
        .token("kpi-internal-token")
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();

    // 02:30 UTC: clarification sent on sub3, replied publicly at 02:45.
    app.travel_to(ts("2026-06-01T02:30:00Z"));
    let clarification = app
        .post(format!("/api/v1/assets/{asset_id}/submissions/{sub3}/clarifications"))
        .token("kpi-internal-token")
        .json(json!({
            "expected_revision": 2,
            "officer_message": "Mohon lengkapi dokumen KPI",
            "ttl_days": 1
        }))
        .await;
    clarification.assert_created();
    let token = clarification.json()["token"].as_str().expect("token").to_owned();
    app.travel_to(ts("2026-06-01T02:45:00Z"));
    app.post(format!("/api/v1/public/clarifications/{token}/reply"))
        .json(json!({ "reply_text": "Sudah dilengkapi", "file_ids": [] }))
        .await
        .assert_ok();

    // 03:00 UTC: discussion link issued to external roster officer and opened.
    app.travel_to(ts("2026-06-01T03:00:00Z"));
    let issued = app
        .post(format!("/api/v1/assets/{asset_id}/submissions/{sub1}/discussion/links"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "page_officer_id": "ext-1" }))
        .await;
    issued.assert_ok();
    let link = issued.json()["link"].as_str().expect("link").to_owned();
    let raw_token = link.rsplit('/').next().expect("token segment").to_owned();
    app.post("/api/v1/public/discussion-access/exchange")
        .with_ip([203, 0, 113, 250])
        .json(json!({ "token": raw_token }))
        .await
        .assert_ok();

    let report = app.get("/api/v1/officers/kpi").token(DEMO_API_TOKEN).await;
    report
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("scope", "workspace")
        .assert_json_path("date_from", "")
        .assert_json_path("date_to", "");
    let body = report.json();
    let rows = body["officers"].as_array().expect("officers");
    let internal_row = rows
        .iter()
        .find(|row| row["email"] == "kpi.internal@example.test")
        .expect("internal officer row");
    assert_eq!(internal_row["id"], internal_id);
    assert_eq!(internal_row["display_name"], "KPI Internal");
    assert_eq!(internal_row["kind"], "internal");
    assert_eq!(internal_row["on_duty"], true);
    assert_eq!(internal_row["assigned_pages"], json!(["KPI Page"]));
    assert_eq!(internal_row["assigned_page_ids"], json!([asset_id.clone()]));
    assert_eq!(internal_row["total_assigned"], 4);
    assert_eq!(internal_row["active_queue"], 3);
    assert_eq!(internal_row["resolved_count"], 1);
    assert_eq!(internal_row["total_reviews"], 3);
    assert_eq!(internal_row["messages_sent"], 1);
    assert_eq!(internal_row["total_chat_messages"], 1);
    assert_eq!(internal_row["status_breakdown"]["pending"], 2);
    assert_eq!(internal_row["status_breakdown"]["approved"], 1);
    assert_eq!(internal_row["clarifications_sent"], 1);
    assert_eq!(internal_row["clarifications_replied"], 1);
    assert_eq!(internal_row["links_issued"], 0);
    assert_eq!(internal_row["links_opened"], 0);
    assert_eq!(internal_row["median_first_action_minutes"], 60.0);
    assert_eq!(internal_row["avg_first_response_minutes"], 80.0);
    assert_eq!(internal_row["avg_resolution_minutes"], 120.0);
    assert_eq!(internal_row["sla_breached_count"], 1);
    assert_eq!(internal_row["sla_breaches"], 1);
    assert_eq!(internal_row["sla_compliance_rate"], 75.0);
    assert_eq!(internal_row["active_within_range"], true);
    assert!(internal_row["last_active_at"].as_str().is_some());
    assert_eq!(internal_row["last_active_at"], internal_row["last_activity_at"]);

    let external_row = rows
        .iter()
        .find(|row| row["id"] == "ext-1")
        .expect("external officer row");
    assert_eq!(external_row["display_name"], "Mitra Eksternal");
    assert_eq!(external_row["role_label"], "Mitra");
    assert_eq!(external_row["email"], "mitra@example.test");
    assert_eq!(external_row["kind"], "external");
    assert_eq!(external_row["on_duty"], true);
    assert_eq!(external_row["duty_schedule"], "08:00-17:00");
    assert_eq!(external_row["assigned_pages"], json!(["KPI Page"]));
    assert_eq!(external_row["total_assigned"], 0);
    assert_eq!(external_row["links_issued"], 1);
    assert_eq!(external_row["links_opened"], 1);
    assert_eq!(external_row["sla_compliance_rate"], 100.0);
    assert_eq!(external_row["active_within_range"], true);

    // Filters: kind=external, search, only_on_duty, active_only.
    let external_only = app
        .get("/api/v1/officers/kpi?kind=external")
        .token(DEMO_API_TOKEN)
        .await;
    external_only.assert_ok();
    let external_rows = external_only.json()["officers"].as_array().cloned().unwrap_or_default();
    assert!(!external_rows.is_empty());
    assert!(external_rows.iter().all(|row| row["kind"] == "external"));
    assert!(external_rows.iter().any(|row| row["id"] == "ext-1"));

    let searched = app.get("/api/v1/officers/kpi?search=mitra").token(DEMO_API_TOKEN).await;
    searched.assert_ok();
    let searched_rows = searched.json()["officers"].as_array().cloned().unwrap_or_default();
    assert_eq!(searched_rows.len(), 1);
    assert_eq!(searched_rows[0]["id"], "ext-1");

    let on_duty = app
        .get("/api/v1/officers/kpi?only_on_duty=true")
        .token(DEMO_API_TOKEN)
        .await;
    on_duty.assert_ok();
    let duty_rows = on_duty.json()["officers"].as_array().cloned().unwrap_or_default();
    assert!(duty_rows.iter().all(|row| row["on_duty"] == true));
    assert!(duty_rows.iter().any(|row| row["id"] == "ext-1"));
    assert!(duty_rows.iter().any(|row| row["email"] == "kpi.internal@example.test"));

    let active = app
        .get("/api/v1/officers/kpi?active_only=true")
        .token(DEMO_API_TOKEN)
        .await;
    active.assert_ok();
    let active_rows = active.json()["officers"].as_array().cloned().unwrap_or_default();
    assert!(active_rows.iter().all(|row| row["active_within_range"] == true));
    assert!(active_rows.iter().any(|row| row["id"] == "ext-1"));
    assert!(
        active_rows
            .iter()
            .any(|row| row["email"] == "kpi.internal@example.test")
    );
    assert!(!active_rows.iter().any(|row| row["email"] == "admin@nuralink.test"));

    // Page scope and date filters (June 1 excludes the May 31 SLA breach submission).
    let page_report = app
        .get(format!("/api/v1/officers/kpi?asset_id={asset_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    page_report.assert_ok().assert_json_path("scope", "page");
    let scoped_rows = page_report.json()["officers"].as_array().cloned().unwrap_or_default();
    let scoped_internal = scoped_rows
        .iter()
        .find(|row| row["email"] == "kpi.internal@example.test")
        .expect("scoped internal");
    assert_eq!(scoped_internal["total_assigned"], 4);
    assert_eq!(scoped_internal["sla_compliance_rate"], 75.0);

    let june_first = app
        .get("/api/v1/officers/kpi?from=2026-06-01&to=2026-06-01")
        .token(DEMO_API_TOKEN)
        .await;
    june_first
        .assert_ok()
        .assert_json_path("date_from", "2026-06-01")
        .assert_json_path("date_to", "2026-06-01");
    let june_rows = june_first.json()["officers"].as_array().cloned().unwrap_or_default();
    let june_internal = june_rows
        .iter()
        .find(|row| row["email"] == "kpi.internal@example.test")
        .expect("june internal");
    assert_eq!(june_internal["total_assigned"], 3);
    assert_eq!(june_internal["sla_breached_count"], 0);
    assert_eq!(june_internal["sla_compliance_rate"], 100.0);
    assert_eq!(june_internal["resolved_count"], 1);
    assert_eq!(june_internal["clarifications_sent"], 1);
    let june_external = june_rows
        .iter()
        .find(|row| row["id"] == "ext-1")
        .expect("june external");
    assert_eq!(june_external["links_issued"], 1);
    assert_eq!(june_external["links_opened"], 1);

    // Web dashboard renders the KPI report, filters, assignees and reassign form gate.
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let dashboard = app.get("/officers").acting_as(&admin).await;
    dashboard.assert_ok();
    let page_json = inertia_page_json(&dashboard);
    assert_eq!(page_json["component"], "Officers/Index");
    assert_eq!(page_json["props"]["report"]["scope"], "workspace");
    assert_eq!(page_json["props"]["can_reassign"], true);
    let dashboard_rows = page_json["props"]["report"]["officers"]
        .as_array()
        .expect("dashboard officers");
    assert!(dashboard_rows.iter().any(|row| row["id"] == "ext-1"));
    assert!(
        page_json["props"]["assignees"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
    );
    let filtered_dashboard = app.get("/officers?kind=external").acting_as(&admin).await;
    filtered_dashboard.assert_ok();
    let filtered_json = inertia_page_json(&filtered_dashboard);
    assert_eq!(filtered_json["props"]["filters"]["kind"], "external");
    let filtered_rows = filtered_json["props"]["report"]["officers"]
        .as_array()
        .expect("filtered dashboard officers");
    assert!(!filtered_rows.is_empty());
    assert!(filtered_rows.iter().all(|row| row["kind"] == "external"));
    app.get("/officers").await.assert_redirect();

    // Project scope: non-admin editor cannot request another project (OFFICER-KPI-002).
    let other_project: Option<Uuid> = {
        let workspace_uuid = demo_id(DEMO_WORKSPACE_ID);
        let prodi_uuid = demo_id(DEMO_PROJECT_PRODI_ID);
        db::query!(
            "SELECT id FROM projects
             WHERE workspace_id = {workspace_uuid} AND id <> {prodi_uuid} AND is_archived = false
             LIMIT 1"
        )
        .select_one_as::<Uuid>()
        .await?
    };
    let other_project = other_project.expect("seeded second project");
    let other_page = create_published_page(
        &app,
        json!({
            "project_id": other_project,
            "title": "Restricted KPI Page",
            "slug": "restricted-kpi-page",
            "initial_draft": { "settings": { "officers": [] } }
        }),
    )
    .await;
    let editor = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "editor.kpi@example.test",
        "Editor KPI",
        "content_editor",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(editor.user.id, demo_id(DEMO_WORKSPACE_ID), "editor-kpi-token").await?;
    app.get(format!("/api/v1/officers/kpi?asset_id={}", other_page.0))
        .token("editor-kpi-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/officers/kpi?project_id={other_project}"))
        .token("editor-kpi-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

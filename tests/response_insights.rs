mod support;

use std::collections::BTreeMap;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_KEMAHASISWAAN_ID,
    DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use support::{
    approve_submission, create_api_token, create_member, create_page_api, create_published_page, create_role,
    create_workspace, demo_id, principal, seed_demo, set_feature_enabled, submit_public_page,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

fn page_body(project_id: &str, title: &str, slug: &str, approval: bool) -> Value {
    json!({
        "project_id": project_id,
        "title": title,
        "slug": slug,
        "initial_draft": {
            "fields": [{ "id": "f_name", "type": "short", "label": "Name", "required": true }],
            "settings": { "approval": approval }
        }
    })
}

async fn submit_response(app: &Application, slug: &str, name: &str) -> String {
    let receipt = submit_public_page(app, slug, json!({ "f_name": name })).await;
    receipt["submission_id"].as_str().expect("submission id").to_owned()
}

async fn mark_sample(submission_id: &str) -> laravel::Result<()> {
    let submission_id = Uuid::parse_str(submission_id).expect("submission uuid");
    db::query!("UPDATE submissions SET is_sample = true WHERE id = {submission_id}")
        .update()
        .await?;
    Ok(())
}

async fn set_submission_created_at(submission_id: &str, created_at: Timestamp) -> laravel::Result<()> {
    let submission_id = Uuid::parse_str(submission_id).expect("submission uuid");
    db::query!(
        "UPDATE submissions SET created_at = {created_at}, updated_at = {created_at} WHERE id = {submission_id}"
    )
    .update()
    .await?;
    Ok(())
}

async fn insert_traffic_event(
    workspace_id: Uuid,
    project_id: Uuid,
    asset_id: Uuid,
    event_type: &str,
    source: &str,
    created_at: Timestamp,
) -> laravel::Result<()> {
    let id = laravel::str::uuid7();
    let target_url = "https://example.test/insights-target";
    let channel = "direct";
    let device = "Desktop";
    let browser = "Unknown";
    let os = "Unknown";
    let referrer = "";
    let ip_hash = "";
    db::query!(
        "INSERT INTO traffic_events
         (id, workspace_id, project_id, asset_id, event_type, target_url, block_id, channel, device, browser, os,
          referrer, ip_hash, source, created_at)
         VALUES ({id}, {workspace_id}, {project_id}, {asset_id}, {event_type}, {target_url}, '', {channel}, {device},
                 {browser}, {os}, {referrer}, {ip_hash}, {source}, {created_at})"
    )
    .insert()
    .await?;
    Ok(())
}

fn series_bucket<'a>(json: &'a Value, date: &str) -> &'a Value {
    json["time_series"]
        .as_array()
        .expect("time series")
        .iter()
        .find(|bucket| bucket["date"] == date)
        .unwrap_or_else(|| panic!("missing bucket {date}"))
}

fn analytics_page(response: &laravel::testing::TestResponse) -> laravel::inertia::AssertablePage {
    response.assert_ok();
    let page = response.assert_inertia();
    assert_eq!(page.page().component, "Analytics/Index");
    page
}

#[laravel::test]
async fn api_response_overview_auth_validation_and_day_windows(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/api/v1/response-overview")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.get("/api/v1/response-overview?project_id=xyz")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PROJECT")
        .assert_json_path("message", "Choose a valid project");

    let unknown = laravel::str::uuid7();
    app.get(format!("/api/v1/response-overview?project_id={unknown}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PROJECT");

    let other_workspace = create_workspace("Other Insights", "other-insights").await?;
    let foreign_project = laravel::str::uuid7();
    db::query!(
        "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
         VALUES ({foreign_project}, {other_workspace}, 'Foreign Project', '', '#10b981', false, now(), now())"
    )
    .insert()
    .await?;
    app.get(format!("/api/v1/response-overview?project_id={foreign_project}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PROJECT");

    let default_response = app.get("/api/v1/response-overview").token(DEMO_API_TOKEN).await;
    default_response
        .assert_ok()
        .assert_json_path("total_responses", 0)
        .assert_json_path("actionable_pending", 0)
        .assert_json_path("timezone", "UTC")
        .assert_json_count_at("time_series", 60);
    let default_json = default_response.json();
    let first_bucket = &default_json["time_series"][0];
    assert_eq!(first_bucket["date"].as_str().map(str::len), Some(10));
    assert_eq!(first_bucket["views"], 0);
    assert_eq!(first_bucket["responses"], 0);
    assert_eq!(first_bucket["clicks"], 0);
    assert!(default_json["page_counts"].as_object().expect("map").is_empty());
    assert!(default_json["page_pending_counts"].as_object().expect("map").is_empty());

    app.get("/api/v1/response-overview?days=abc")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("time_series", 60);

    for (days, expected) in [("7", 14), ("30", 60), ("90", 180)] {
        app.get(format!("/api/v1/response-overview?days={days}"))
            .token(DEMO_API_TOKEN)
            .await
            .assert_ok()
            .assert_json_count_at("time_series", expected);
    }

    for days in ["8", "0", "-1", "365"] {
        app.get(format!("/api/v1/response-overview?days={days}"))
            .token(DEMO_API_TOKEN)
            .await
            .assert_status(503)
            .assert_json_path("code", "OVERVIEW_UNAVAILABLE");
    }

    app.get("/api/v1/response-overview?timezone=Mars/Olympus")
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(503)
        .assert_json_path("code", "OVERVIEW_UNAVAILABLE")
        .assert_json_path(
            "message",
            "Workspace insights are unavailable. Retry; no illustrative data is substituted.",
        );

    app.get("/api/v1/response-overview?days=7&timezone=Asia/Jakarta")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("timezone", "Asia/Jakarta")
        .assert_json_count_at("time_series", 14);

    Ok(())
}

#[laravel::test]
async fn api_response_overview_counts_pending_policies_and_scopes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi_id = demo_id(DEMO_PROJECT_PRODI_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-overview-token").await?;

    let (a1_id, a1_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_PRODI_ID, "Insights A1", "insights-a1", true),
    )
    .await;
    submit_response(&app, &a1_slug, "A1 Pending").await;
    let a1_approved = submit_response(&app, &a1_slug, "A1 Approved").await;
    approve_submission(&app, DEMO_API_TOKEN, &a1_id, &a1_approved).await;
    let a1_sample = submit_response(&app, &a1_slug, "A1 Sample").await;
    mark_sample(&a1_sample).await?;

    let (a2_id, a2_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_PRODI_ID, "Insights A2", "insights-a2", false),
    )
    .await;
    submit_response(&app, &a2_slug, "A2 One").await;
    submit_response(&app, &a2_slug, "A2 Two").await;

    let (a3_id, _a3_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_PRODI_ID, "Insights A3", "insights-a3", false),
    )
    .await;

    let a4 = create_page_api(
        &app,
        DEMO_API_TOKEN,
        page_body(DEMO_PROJECT_PRODI_ID, "Insights A4 Draft", "insights-a4", true),
    )
    .await;
    let a4_id = a4["asset"]["id"].as_str().expect("a4 id").to_owned();

    let (a5_id, a5_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_PRODI_ID, "Insights A5", "insights-a5", true),
    )
    .await;
    app.put(format!("/api/v1/pages/{a5_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "settings": { "approval": false } }))
        .await
        .assert_ok();
    submit_response(&app, &a5_slug, "A5 Pending").await;

    let (a6_id, a6_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_PRODI_ID, "Insights A6", "insights-a6", false),
    )
    .await;
    app.put(format!("/api/v1/pages/{a6_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "settings": { "approval": true } }))
        .await
        .assert_ok();
    submit_response(&app, &a6_slug, "A6 Pending").await;

    let (b1_id, b1_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_KEMAHASISWAAN_ID, "Insights B1", "insights-b1", true),
    )
    .await;
    for name in ["B1 One", "B1 Two", "B1 Three"] {
        submit_response(&app, &b1_slug, name).await;
    }

    let (c1_id, c1_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_ARSIP_ID, "Insights Archive", "insights-archive", true),
    )
    .await;
    submit_response(&app, &c1_slug, "Archive Pending").await;

    let all = app.get("/api/v1/response-overview?days=7").token(DEMO_API_TOKEN).await;
    all.assert_ok()
        .assert_json_path("total_responses", 9)
        .assert_json_path("actionable_pending", 4);
    let all_json = all.json();
    let page_counts = all_json["page_counts"].as_object().expect("page counts");
    assert_eq!(page_counts.len(), 7);
    assert_eq!(page_counts.get(&a1_id).and_then(Value::as_i64), Some(2));
    assert_eq!(page_counts.get(&a2_id).and_then(Value::as_i64), Some(2));
    assert_eq!(page_counts.get(&a3_id).and_then(Value::as_i64), Some(0));
    assert_eq!(page_counts.get(&a4_id).and_then(Value::as_i64), Some(0));
    assert_eq!(page_counts.get(&a5_id).and_then(Value::as_i64), Some(1));
    assert_eq!(page_counts.get(&a6_id).and_then(Value::as_i64), Some(1));
    assert_eq!(page_counts.get(&b1_id).and_then(Value::as_i64), Some(3));
    assert!(!page_counts.contains_key(&c1_id));
    let pending_counts = all_json["page_pending_counts"].as_object().expect("pending counts");
    assert_eq!(pending_counts.len(), 7);
    assert_eq!(pending_counts.get(&a1_id).and_then(Value::as_i64), Some(1));
    assert_eq!(pending_counts.get(&a2_id).and_then(Value::as_i64), Some(0));
    assert_eq!(pending_counts.get(&a5_id).and_then(Value::as_i64), Some(0));
    assert_eq!(pending_counts.get(&a6_id).and_then(Value::as_i64), Some(0));
    assert_eq!(pending_counts.get(&b1_id).and_then(Value::as_i64), Some(3));

    let prodi = app
        .get(format!("/api/v1/response-overview?project_id={DEMO_PROJECT_PRODI_ID}"))
        .token(DEMO_API_TOKEN)
        .await;
    prodi
        .assert_ok()
        .assert_json_path("total_responses", 6)
        .assert_json_path("actionable_pending", 1);
    let prodi_json = prodi.json();
    let prodi_counts = prodi_json["page_counts"].as_object().expect("prodi counts");
    assert_eq!(prodi_counts.len(), 6);
    assert_eq!(prodi_counts.get(&a1_id).and_then(Value::as_i64), Some(2));
    assert!(!prodi_counts.contains_key(&b1_id));

    let archived = app
        .get(format!("/api/v1/response-overview?project_id={DEMO_PROJECT_ARSIP_ID}"))
        .token(DEMO_API_TOKEN)
        .await;
    archived
        .assert_ok()
        .assert_json_path("total_responses", 0)
        .assert_json_path("actionable_pending", 0)
        .assert_json_count_at("time_series", 60);
    let archived_json = archived.json();
    assert!(archived_json["page_counts"].as_object().expect("map").is_empty());
    assert!(
        archived_json["page_pending_counts"]
            .as_object()
            .expect("map")
            .is_empty()
    );

    let editor_all = app
        .get("/api/v1/response-overview")
        .token("editor-overview-token")
        .await;
    editor_all
        .assert_ok()
        .assert_json_path("total_responses", 6)
        .assert_json_path("actionable_pending", 1);
    let editor_json = editor_all.json();
    let editor_counts = editor_json["page_counts"].as_object().expect("editor counts");
    assert_eq!(editor_counts.len(), 6);
    assert!(!editor_counts.contains_key(&b1_id));
    assert!(!editor_counts.contains_key(&c1_id));

    app.get(format!(
        "/api/v1/response-overview?project_id={DEMO_PROJECT_KEMAHASISWAAN_ID}"
    ))
    .token("editor-overview-token")
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_PROJECT");
    app.get(format!("/api/v1/response-overview?project_id={DEMO_PROJECT_ARSIP_ID}"))
        .token("editor-overview-token")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PROJECT");

    create_role(
        workspace_id,
        "insights_no_approve",
        "Insights No Approve",
        &["responses"],
    )
    .await?;
    let viewer = create_member(
        workspace_id,
        "insights.viewer@nuralink.test",
        "Insights Viewer",
        "insights_no_approve",
        &[prodi_id],
    )
    .await?;
    create_api_token(viewer.user.id, workspace_id, "viewer-overview-token").await?;
    let viewer_response = app
        .get("/api/v1/response-overview")
        .token("viewer-overview-token")
        .await;
    viewer_response
        .assert_ok()
        .assert_json_path("total_responses", 6)
        .assert_json_path("actionable_pending", 0);
    let viewer_json = viewer_response.json();
    let viewer_counts = viewer_json["page_counts"].as_object().expect("viewer counts");
    assert_eq!(viewer_counts.get(&a1_id).and_then(Value::as_i64), Some(2));
    let viewer_pending = viewer_json["page_pending_counts"].as_object().expect("viewer pending");
    assert_eq!(viewer_pending.len(), 6);
    assert!(viewer_pending.values().all(|count| count.as_i64() == Some(0)));

    create_role(workspace_id, "insights_none", "Insights None", &[]).await?;
    let nobody = create_member(
        workspace_id,
        "insights.none@nuralink.test",
        "Insights None",
        "insights_none",
        &[prodi_id],
    )
    .await?;
    create_api_token(nobody.user.id, workspace_id, "none-overview-token").await?;
    app.get("/api/v1/response-overview")
        .token("none-overview-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn api_response_overview_ignores_sample_submissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Sample Insights Page",
            "sample-insights-page",
            true,
        ),
    )
    .await;
    let submission_id = submit_response(&app, &slug, "Sample Pending").await;
    mark_sample(&submission_id).await?;

    let response = app
        .get("/api/v1/response-overview?days=30&timezone=UTC")
        .token(DEMO_API_TOKEN)
        .await;
    response
        .assert_ok()
        .assert_json_path("total_responses", 0)
        .assert_json_path("actionable_pending", 0);
    let json = response.json();
    assert_eq!(
        json["page_counts"].get(asset_id.as_str()).and_then(Value::as_i64),
        Some(0)
    );
    assert_eq!(
        json["page_pending_counts"]
            .get(asset_id.as_str())
            .and_then(Value::as_i64),
        Some(0)
    );
    assert!(
        json["time_series"]
            .as_array()
            .expect("series")
            .iter()
            .all(|bucket| bucket["responses"] == 0)
    );

    Ok(())
}

#[laravel::test]
async fn api_response_overview_time_series_uses_requested_timezone(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (_asset_id, slug) = create_published_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Timezone Insights Page",
            "timezone-insights-page",
            true,
        ),
    )
    .await;
    let first = submit_response(&app, &slug, "First").await;
    let second = submit_response(&app, &slug, "Second").await;
    set_submission_created_at(&first, ts("2026-12-16T18:30:00Z")).await?;
    set_submission_created_at(&second, ts("2026-12-17T10:00:00Z")).await?;

    app.travel_to(ts("2026-12-17T12:00:00Z"));

    let jakarta = app
        .get("/api/v1/response-overview?days=7&timezone=Asia/Jakarta")
        .token(DEMO_API_TOKEN)
        .await;
    jakarta
        .assert_ok()
        .assert_json_path("timezone", "Asia/Jakarta")
        .assert_json_path("data_as_of", "2026-12-17T12:00:00Z")
        .assert_json_path("time_series.0.date", "2026-12-04")
        .assert_json_path("time_series.13.date", "2026-12-17")
        .assert_json_count_at("time_series", 14);
    let jakarta_json = jakarta.json();
    assert_eq!(series_bucket(&jakarta_json, "2026-12-17")["responses"], 2);
    assert_eq!(series_bucket(&jakarta_json, "2026-12-16")["responses"], 0);

    let utc = app
        .get("/api/v1/response-overview?days=7&timezone=UTC")
        .token(DEMO_API_TOKEN)
        .await;
    utc.assert_ok().assert_json_path("timezone", "UTC");
    let utc_json = utc.json();
    assert_eq!(series_bucket(&utc_json, "2026-12-17")["responses"], 1);
    assert_eq!(series_bucket(&utc_json, "2026-12-16")["responses"], 1);

    app.travel_to(ts("2026-12-17T18:00:00Z"));
    let next_local_day = app
        .get("/api/v1/response-overview?days=7&timezone=Asia/Jakarta")
        .token(DEMO_API_TOKEN)
        .await;
    next_local_day
        .assert_ok()
        .assert_json_path("time_series.13.date", "2026-12-18");
    let next_json = next_local_day.json();
    assert_eq!(series_bucket(&next_json, "2026-12-17")["responses"], 2);
    assert_eq!(series_bucket(&next_json, "2026-12-18")["responses"], 0);

    Ok(())
}

#[laravel::test]
async fn api_response_overview_link_traffic_scopes_and_feature_gates(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let kem_id = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);

    let prodi_link = app
        .post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Insights Link Prodi",
            "slug": "insights-link-prodi",
            "initial_draft": { "link": { "target": "https://example.test/insights-prodi" } }
        }))
        .await;
    prodi_link.assert_created();
    let prodi_link_id =
        Uuid::parse_str(prodi_link.json()["asset"]["id"].as_str().expect("prodi link id")).expect("uuid");
    let kem_link = app
        .post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "type": "link",
            "title": "Insights Link Kem",
            "slug": "insights-link-kem",
            "initial_draft": { "link": { "target": "https://example.test/insights-kem" } }
        }))
        .await;
    kem_link.assert_created();
    let kem_link_id = Uuid::parse_str(kem_link.json()["asset"]["id"].as_str().expect("kem link id")).expect("uuid");

    let (_page_id, page_slug) = create_published_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Insights Traffic Page",
            "insights-traffic-page",
            true,
        ),
    )
    .await;
    let page_submission = submit_response(&app, &page_slug, "Traffic Page Response").await;
    set_submission_created_at(&page_submission, ts("2026-12-17T05:00:00Z")).await?;

    insert_traffic_event(
        workspace_id,
        prodi_id,
        prodi_link_id,
        "view",
        "real",
        ts("2026-12-16T18:30:00Z"),
    )
    .await?;
    insert_traffic_event(
        workspace_id,
        prodi_id,
        prodi_link_id,
        "redirect",
        "real",
        ts("2026-12-17T01:00:00Z"),
    )
    .await?;
    insert_traffic_event(
        workspace_id,
        prodi_id,
        prodi_link_id,
        "click",
        "real",
        ts("2026-12-17T01:00:00Z"),
    )
    .await?;
    insert_traffic_event(
        workspace_id,
        prodi_id,
        prodi_link_id,
        "view",
        "sample",
        ts("2026-12-17T01:00:00Z"),
    )
    .await?;
    insert_traffic_event(
        workspace_id,
        kem_id,
        kem_link_id,
        "view",
        "real",
        ts("2026-12-17T01:00:00Z"),
    )
    .await?;
    insert_traffic_event(
        workspace_id,
        kem_id,
        kem_link_id,
        "redirect",
        "real",
        ts("2026-12-17T01:00:00Z"),
    )
    .await?;

    app.travel_to(ts("2026-12-17T12:00:00Z"));

    let prodi_jakarta = app
        .get(format!(
            "/api/v1/response-overview?project_id={DEMO_PROJECT_PRODI_ID}&days=7&timezone=Asia/Jakarta"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    prodi_jakarta
        .assert_ok()
        .assert_json_path("total_responses", 1)
        .assert_json_path("actionable_pending", 1);
    let prodi_json = prodi_jakarta.json();
    let bucket = series_bucket(&prodi_json, "2026-12-17");
    assert_eq!(bucket["views"], 1);
    assert_eq!(bucket["clicks"], 2);
    assert_eq!(bucket["responses"], 1);

    let prodi_utc = app
        .get(format!(
            "/api/v1/response-overview?project_id={DEMO_PROJECT_PRODI_ID}&days=7&timezone=UTC"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    prodi_utc.assert_ok();
    let prodi_utc_json = prodi_utc.json();
    assert_eq!(series_bucket(&prodi_utc_json, "2026-12-16")["views"], 1);
    assert_eq!(series_bucket(&prodi_utc_json, "2026-12-16")["clicks"], 0);
    assert_eq!(series_bucket(&prodi_utc_json, "2026-12-16")["responses"], 0);
    assert_eq!(series_bucket(&prodi_utc_json, "2026-12-17")["views"], 0);
    assert_eq!(series_bucket(&prodi_utc_json, "2026-12-17")["clicks"], 2);
    assert_eq!(series_bucket(&prodi_utc_json, "2026-12-17")["responses"], 1);

    let all_jakarta = app
        .get("/api/v1/response-overview?days=7&timezone=Asia/Jakarta")
        .token(DEMO_API_TOKEN)
        .await;
    all_jakarta.assert_ok();
    let all_json = all_jakarta.json();
    let all_bucket = series_bucket(&all_json, "2026-12-17");
    assert_eq!(all_bucket["views"], 2);
    assert_eq!(all_bucket["clicks"], 3);

    set_feature_enabled(workspace_id, "links", false).await?;
    let links_disabled = app
        .get(format!(
            "/api/v1/response-overview?project_id={DEMO_PROJECT_PRODI_ID}&days=7&timezone=Asia/Jakarta"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    links_disabled.assert_ok().assert_json_path("total_responses", 1);
    let links_disabled_json = links_disabled.json();
    let bucket = series_bucket(&links_disabled_json, "2026-12-17");
    assert_eq!(bucket["views"], 0);
    assert_eq!(bucket["clicks"], 0);
    assert_eq!(bucket["responses"], 1);

    set_feature_enabled(workspace_id, "links", true).await?;
    set_feature_enabled(workspace_id, "pages", false).await?;
    let pages_disabled = app
        .get(format!(
            "/api/v1/response-overview?project_id={DEMO_PROJECT_PRODI_ID}&days=7&timezone=Asia/Jakarta"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    pages_disabled
        .assert_ok()
        .assert_json_path("total_responses", 0)
        .assert_json_path("actionable_pending", 0);
    let pages_disabled_json = pages_disabled.json();
    assert!(pages_disabled_json["page_counts"].as_object().expect("map").is_empty());
    assert!(
        pages_disabled_json["page_pending_counts"]
            .as_object()
            .expect("map")
            .is_empty()
    );
    let bucket = series_bucket(&pages_disabled_json, "2026-12-17");
    assert_eq!(bucket["views"], 1);
    assert_eq!(bucket["clicks"], 2);
    assert_eq!(bucket["responses"], 0);

    Ok(())
}

#[laravel::test]
async fn web_analytics_renders_props_and_handles_invalid_filters(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/analytics").await.assert_redirect_to("/login");

    let (alpha_id, alpha_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_PRODI_ID, "Analytics Alpha", "analytics-alpha", true),
    )
    .await;
    submit_response(&app, &alpha_slug, "Alpha User").await;
    let (_beta_id, beta_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_KEMAHASISWAAN_ID, "Analytics Beta", "analytics-beta", true),
    )
    .await;
    submit_response(&app, &beta_slug, "Beta User").await;
    let (zero_id, _zero_slug) = create_published_page(
        &app,
        page_body(DEMO_PROJECT_PRODI_ID, "Analytics Zero", "analytics-zero", false),
    )
    .await;

    let page = app.get("/analytics").acting_as(&admin).await;
    analytics_page(&page)
        .equals("overview.total_responses", 2)
        .equals("overview.actionable_pending", 2)
        .equals("filters.project_id", json!(null))
        .equals("filters.days", 30)
        .equals("filters.timezone", "UTC")
        .equals("error", json!(null))
        .has_count("projects", 2)
        .equals("projects.0.id", DEMO_PROJECT_KEMAHASISWAAN_ID)
        .equals("projects.0.name", "Kemahasiswaan")
        .equals("projects.1.id", DEMO_PROJECT_PRODI_ID)
        .equals("projects.1.name", "Program Studi")
        .has_count("page_summaries", 3)
        .equals("page_summaries.0.asset_id", alpha_id.as_str())
        .equals("page_summaries.0.title", "Analytics Alpha")
        .equals("page_summaries.0.slug", "analytics-alpha")
        .equals("page_summaries.0.responses", 1)
        .equals("page_summaries.0.pending", 1)
        .equals("page_summaries.1.title", "Analytics Beta")
        .equals("page_summaries.2.asset_id", zero_id.as_str())
        .equals("page_summaries.2.title", "Analytics Zero")
        .equals("page_summaries.2.responses", 0)
        .equals("page_summaries.2.pending", 0)
        .satisfies("overview.page_counts", |counts: BTreeMap<String, i64>| {
            counts.len() == 3 && counts.get(&alpha_id) == Some(&1) && counts.get(&zero_id) == Some(&0)
        })
        .satisfies("overview.page_pending_counts", |counts: BTreeMap<String, i64>| {
            counts.len() == 3 && counts.get(&alpha_id) == Some(&1) && counts.get(&zero_id) == Some(&0)
        });

    let page = app
        .get(format!(
            "/analytics?project_id={DEMO_PROJECT_PRODI_ID}&days=7&timezone=Asia/Jakarta"
        ))
        .acting_as(&admin)
        .await;
    analytics_page(&page)
        .equals("overview.total_responses", 1)
        .equals("overview.actionable_pending", 1)
        .equals("overview.timezone", "Asia/Jakarta")
        .equals("filters.project_id", DEMO_PROJECT_PRODI_ID)
        .equals("filters.days", 7)
        .equals("filters.timezone", "Asia/Jakarta")
        .equals("error", json!(null))
        .has_count("page_summaries", 2)
        .equals("page_summaries.0.asset_id", alpha_id.as_str())
        .equals("page_summaries.1.asset_id", zero_id.as_str())
        .satisfies("overview.time_series", |series: Vec<Value>| series.len() == 14);

    let page = app.get("/analytics?project_id=xyz").acting_as(&admin).await;
    analytics_page(&page)
        .equals("error", "Choose a valid project")
        .equals("filters.project_id", json!(null))
        .equals("filters.days", 30)
        .equals("filters.timezone", "UTC")
        .equals("overview.total_responses", 0)
        .equals("overview.actionable_pending", 0)
        .equals("overview.timezone", "UTC")
        .has_count("projects", 2)
        .has_count("page_summaries", 0)
        .has_count("overview.time_series", 0);

    let page = app
        .get(format!("/analytics?project_id={DEMO_PROJECT_PRODI_ID}&days=8"))
        .acting_as(&admin)
        .await;
    analytics_page(&page)
        .equals(
            "error",
            "Workspace insights are unavailable. Retry; no illustrative data is substituted.",
        )
        .equals("filters.project_id", DEMO_PROJECT_PRODI_ID)
        .equals("filters.days", 30)
        .equals("filters.timezone", "UTC")
        .equals("overview.total_responses", 0)
        .has_count("page_summaries", 0);

    let page = app.get("/analytics?timezone=Mars/Olympus").acting_as(&admin).await;
    analytics_page(&page)
        .equals(
            "error",
            "Workspace insights are unavailable. Retry; no illustrative data is substituted.",
        )
        .equals("filters.project_id", json!(null))
        .equals("filters.days", 30)
        .equals("filters.timezone", "UTC")
        .has_count("projects", 2);

    let page = app.get("/analytics").acting_as(&editor).await;
    analytics_page(&page)
        .equals("overview.total_responses", 1)
        .equals("overview.actionable_pending", 1)
        .has_count("projects", 1)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .has_count("page_summaries", 2)
        .equals("error", json!(null));

    create_role(
        workspace_id,
        "web_analytics_viewer",
        "Web Analytics Viewer",
        &["responses"],
    )
    .await?;
    let viewer = create_member(
        workspace_id,
        "web.analytics.viewer@nuralink.test",
        "Web Analytics Viewer",
        "web_analytics_viewer",
        &[prodi_id],
    )
    .await?;
    let page = app.get("/analytics").acting_as(&viewer).await;
    analytics_page(&page)
        .equals("overview.total_responses", 1)
        .equals("overview.actionable_pending", 0)
        .equals("page_summaries.0.pending", 0)
        .satisfies("overview.page_pending_counts", |counts: BTreeMap<String, i64>| {
            counts.len() == 2 && counts.values().all(|count| *count == 0)
        });

    create_role(workspace_id, "web_analytics_none", "Web Analytics None", &[]).await?;
    let nobody = create_member(
        workspace_id,
        "web.analytics.none@nuralink.test",
        "Web Analytics None",
        "web_analytics_none",
        &[prodi_id],
    )
    .await?;
    app.get("/analytics").acting_as(&nobody).await.assert_forbidden();

    Ok(())
}

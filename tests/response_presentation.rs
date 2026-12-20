mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_published_page, create_role, demo_id, seed_demo};

fn page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Presentasi",
        "slug": slug,
        "initial_draft": {
            "fields": [{ "id": "f_name", "type": "short", "label": "Nama", "required": true }],
            "settings": {}
        }
    })
}

async fn put_presentation(
    app: &Application,
    token: &str,
    asset_id: &str,
    body: Value,
) -> laravel::testing::TestResponse {
    app.put(format!("/api/v1/assets/{asset_id}/response-analytics/presentation"))
        .token(token)
        .json(body)
        .await
}

#[laravel::test]
async fn presentation_defaults_validation_optimistic_revision_and_per_user_isolation(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, _slug) = create_published_page(&app, page_body("presentasi-a")).await;
    let url = format!("/api/v1/assets/{asset_id}/response-analytics/presentation");

    // Auth and permission gates.
    app.get(&url).await.assert_unauthorized();
    app.put(&url).json(json!({})).await.assert_unauthorized();
    create_role(workspace_id, "presentation_editor_only", "Editor Only", &["edit"]).await?;
    let editor = create_member(
        workspace_id,
        "presentation.editor@example.test",
        "Presentation Editor",
        "presentation_editor_only",
        &[project_id],
    )
    .await?;
    create_api_token(editor.user.id, workspace_id, "presentation-editor-token").await?;
    app.get(&url)
        .token("presentation-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    put_presentation(&app, "presentation-editor-token", &asset_id, json!({ "revision": 0 }))
        .await
        .assert_forbidden();

    // IDs and missing assets.
    app.get("/api/v1/assets/not-a-uuid/response-analytics/presentation")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing = Uuid::parse_str("00000000-0000-7000-8000-000000000999").expect("uuid");
    app.get(format!("/api/v1/assets/{missing}/response-analytics/presentation"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Absent settings -> revision 0 defaults.
    let initial = app.get(&url).token(DEMO_API_TOKEN).await;
    initial
        .assert_ok()
        .assert_json_path("revision", 0)
        .assert_json_path("widget_config_version", 0)
        .assert_json_path("preset", "overview")
        .assert_json_path("hidden_columns", json!([]))
        .assert_json_path("column_order", json!([]))
        .assert_json_path("fields", json!([]))
        .assert_json_path("sort", json!([]))
        .assert_json_path("time_field", "submitted")
        .assert_json_path("timezone", "UTC")
        .assert_json_path("remapped", false)
        .assert_json_path("dashboards", json!([]))
        .assert_json_path("preferred_dashboard_id", "");

    // Invalid payloads.
    app.put(&url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PRESENTATION");
    app.put(&url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body(" ".repeat(256 * 1024 + 1))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PRESENTATION");

    let dash_a = "11111111-1111-4111-8111-111111111111";
    let dash_b = "22222222-2222-4222-8222-222222222222";
    let widget_id = "33333333-3333-4333-8333-333333333333";
    let valid_widget = json!({
        "id": widget_id, "type": "category", "title": "Sebaran", "fields": ["f_name"],
        "measure": "answered", "variant": "bar", "span": 2
    });
    let valid_dashboard = json!({
        "id": dash_a, "name": "Dashboard QA", "kind": "custom", "preset": "custom",
        "config_version": 1, "versions": [1], "fields": ["f_name"], "widgets": [valid_widget]
    });
    let invalid_payloads: Vec<Value> = vec![
        json!([]),
        json!({ "revision": "0" }),
        json!({ "revision": -1 }),
        json!({ "revision": 0, "unknown": true }),
        json!({ "revision": 0, "preset": "unknown" }),
        json!({ "revision": 0, "widget_config_version": 2 }),
        json!({ "revision": 0, "timezone": "Local" }),
        json!({ "revision": 0, "sort": [{ "field": "x", "direction": "up" }] }),
        json!({ "revision": 0, "fields": ["a", "a"] }),
        json!({ "revision": 0, "dashboards": [{ "id": "bad", "name": "X" }] }),
        json!({ "revision": 0, "dashboards": [{ "id": dash_a, "name": "   " }] }),
        json!({ "revision": 0, "dashboards": [
            { "id": dash_a, "name": "A" }, { "id": dash_a, "name": "B" }
        ] }),
        json!({ "revision": 0, "dashboards": [{ "id": dash_a, "name": "A", "preset": "custom", "config_version": 0, "widgets": [valid_widget] }] }),
        json!({ "revision": 0, "dashboards": [{ "id": dash_a, "name": "A", "preset": "custom", "config_version": 1, "widgets": [] }] }),
        json!({ "revision": 0, "dashboards": [{
            "id": dash_a, "name": "A", "preset": "custom", "config_version": 1,
            "widgets": [{ "id": widget_id, "type": "category", "title": "T", "fields": ["f_name"], "span": 4 }]
        }] }),
        json!({ "revision": 0, "dashboards": [valid_dashboard.clone()], "preferred_dashboard_id": dash_b }),
    ];
    for payload in invalid_payloads {
        put_presentation(&app, DEMO_API_TOKEN, &asset_id, payload)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_PRESENTATION");
    }
    let still_absent = app.get(&url).token(DEMO_API_TOKEN).await;
    still_absent.assert_ok().assert_json_path("revision", 0);

    // Optimistic create at revision 0 -> revision 1 with normalization.
    let created = put_presentation(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({
            "revision": 0,
            "widget_config_version": 1,
            "preset": "custom",
            "hidden_columns": ["client_ip"],
            "column_order": ["receipt_number"],
            "fields": ["f_name"],
            "sort": [{ "field": "submitted_at", "direction": "desc" }],
            "time_field": "submitted",
            "timezone": "Asia/Jakarta",
            "dashboards": [{
                "id": dash_a,
                "name": "  Dashboard QA  ",
                "kind": "custom",
                "preset": "custom",
                "config_version": 1,
                "versions": [1],
                "fields": ["f_name"],
                "widgets": [{
                    "id": widget_id,
                    "type": "category",
                    "title": "  Sebaran  ",
                    "description": "",
                    "fields": ["f_name"],
                    "measure": "answered",
                    "variant": "bar",
                    "span": 2
                }]
            }],
            "preferred_dashboard_id": dash_a
        }),
    )
    .await;
    created
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_path("preset", "custom")
        .assert_json_path("hidden_columns", json!(["client_ip"]))
        .assert_json_path("sort.0.direction", "desc")
        .assert_json_path("timezone", "Asia/Jakarta")
        .assert_json_path("dashboards.0.name", "Dashboard QA")
        .assert_json_path("dashboards.0.widgets.0.title", "Sebaran")
        .assert_json_path("preferred_dashboard_id", dash_a);

    // Stale revision -> 409 PRESENTATION_CHANGED.
    put_presentation(&app, DEMO_API_TOKEN, &asset_id, json!({ "revision": 0 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "PRESENTATION_CHANGED");
    put_presentation(&app, DEMO_API_TOKEN, &asset_id, json!({ "revision": 2 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "PRESENTATION_CHANGED");

    // GET returns saved settings; next update clears dashboards and normalizes empty time field/timezone.
    let fetched = app.get(&url).token(DEMO_API_TOKEN).await;
    fetched
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_path("dashboards.0.id", dash_a)
        .assert_json_path("fields", json!(["f_name"]));
    let updated = put_presentation(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({
            "revision": 1,
            "preset": "overview",
            "time_field": "",
            "timezone": "",
            "dashboards": []
        }),
    )
    .await;
    updated
        .assert_ok()
        .assert_json_path("revision", 2)
        .assert_json_path("preset", "overview")
        .assert_json_path("time_field", "submitted")
        .assert_json_path("timezone", "UTC")
        .assert_json_path("dashboards", json!([]))
        .assert_json_path("preferred_dashboard_id", "");
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let stored_revision: Option<i64> = db::query!(
        "SELECT revision FROM response_presentations
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_uuid} AND user_id = {admin_id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(stored_revision, Some(2));

    // Presentation is private per user: another data analyst starts at revision 0.
    let analyst = create_member(
        workspace_id,
        "presentation.analyst@example.test",
        "Presentation Analyst",
        "data_analyst",
        &[project_id],
    )
    .await?;
    create_api_token(analyst.user.id, workspace_id, "presentation-analyst-token").await?;
    app.get(&url)
        .token("presentation-analyst-token")
        .await
        .assert_ok()
        .assert_json_path("revision", 0)
        .assert_json_path("dashboards", json!([]));

    Ok(())
}

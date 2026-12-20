mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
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
    raw.parse::<Timestamp>().expect("timestamp")
}

fn page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Dashboard",
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_choice", "type": "choice", "label": "Pilihan", "options": [
                    { "id": "a", "label": "Alpha" },
                    { "id": "b", "label": "Beta" }
                ]},
                { "id": "f_num", "type": "number", "label": "Jumlah" },
                { "id": "f_rating", "type": "rating", "label": "Nilai" },
                { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
                { "id": "f_heading", "type": "heading", "label": "Bagian" }
            ],
            "settings": {}
        }
    })
}

fn widget(id: &str, widget_type: &str, title: &str, fields: &[&str], measure: &str, variant: &str) -> Value {
    json!({
        "id": id,
        "type": widget_type,
        "title": title,
        "description": "",
        "fields": fields,
        "measure": measure,
        "variant": variant,
        "span": 1
    })
}

fn dashboard(id: &str, widgets: Vec<Value>) -> Value {
    json!({
        "id": id,
        "name": "Dashboard QA",
        "kind": "custom",
        "preset": "custom",
        "config_version": 1,
        "versions": [1],
        "fields": ["f_name", "f_choice", "f_num", "f_rating"],
        "widgets": widgets
    })
}

fn find_widget<'a>(body: &'a Value, id: &str) -> &'a Value {
    body["widgets"]
        .as_array()
        .expect("widgets array")
        .iter()
        .find(|item| item["id"] == id)
        .unwrap_or_else(|| panic!("widget {id} missing"))
}

async fn query(app: &Application, asset_id: &str, body: Value) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/assets/{asset_id}/response-analytics/dashboard-query"))
        .token(DEMO_API_TOKEN)
        .json(body)
        .await
}

#[laravel::test]
async fn dashboard_query_aggregates_widgets_enforces_scope_and_tracks_saved_revision(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-03T08:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, slug) = create_published_page(&app, page_body("dashboard-qa")).await;
    let url = format!("/api/v1/assets/{asset_id}/response-analytics/dashboard-query");
    let dash_id = "11111111-1111-4111-8111-111111111111";

    // Auth, permission and malformed asset/body gates.
    app.post(&url).json(json!({ "query": {} })).await.assert_unauthorized();
    create_role(workspace_id, "dashboard_editor_only", "Dashboard Editor", &["edit"]).await?;
    let editor = create_member(
        workspace_id,
        "dashboard.editor@example.test",
        "Dashboard Editor",
        "dashboard_editor_only",
        &[project_id],
    )
    .await?;
    create_api_token(editor.user.id, workspace_id, "dashboard-editor-token").await?;
    app.post(&url)
        .token("dashboard-editor-token")
        .json(json!({ "query": {} }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/assets/not-a-uuid/response-analytics/dashboard-query")
        .token(DEMO_API_TOKEN)
        .json(json!({ "query": {} }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing = Uuid::parse_str("00000000-0000-7000-8000-000000000999").expect("uuid");
    app.post(format!("/api/v1/assets/{missing}/response-analytics/dashboard-query"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "query": {} }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post(&url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_DASHBOARD");
    app.post(&url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body(" ".repeat(256 * 1024 + 1))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_DASHBOARD");

    // Three real submissions and one sample response that must be excluded.
    let first = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Ani", "f_choice": "Alpha", "f_num": "10", "f_rating": 4, "f_email": "ani@example.test" }),
    )
    .await;
    let second = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Budi", "f_choice": "Beta", "f_num": "20", "f_rating": 2, "f_email": "budi@example.test" }),
    )
    .await;
    let third = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Citra", "f_choice": "Alpha", "f_rating": 5 }),
    )
    .await;
    let sample = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Sampel", "f_choice": "Beta", "f_num": "99", "f_rating": 1 }),
    )
    .await;
    let sub_one = Uuid::parse_str(first["submission_id"].as_str().expect("submission id")).expect("uuid");
    let sub_two = Uuid::parse_str(second["submission_id"].as_str().expect("submission id")).expect("uuid");
    let sub_three = Uuid::parse_str(third["submission_id"].as_str().expect("submission id")).expect("uuid");
    let sub_sample = Uuid::parse_str(sample["submission_id"].as_str().expect("submission id")).expect("uuid");
    let at_one = ts("2026-05-31T18:30:00Z");
    let at_two = ts("2026-06-01T10:00:00Z");
    let at_three = ts("2026-06-02T05:00:00Z");
    db::query!("UPDATE submissions SET created_at = {at_one} WHERE id = {sub_one}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET created_at = {at_two} WHERE id = {sub_two}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET created_at = {at_three} WHERE id = {sub_three}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET is_sample = true WHERE id = {sub_sample}")
        .update()
        .await?;

    // Inline definition: overview, completion, numeric mean, category, histogram, trend, table, narrative.
    let w_total = "22222222-2222-4222-8222-222222222222";
    let w_completion = "33333333-3333-4333-8333-333333333333";
    let w_mean = "44444444-4444-4444-8444-444444444444";
    let w_cat = "55555555-5555-4555-8555-555555555555";
    let w_hist = "66666666-6666-4666-8666-666666666666";
    let w_trend = "77777777-7777-4777-8777-777777777777";
    let w_table = "88888888-8888-4888-8888-888888888888";
    let w_narrative = "99999999-9999-4999-8999-999999999999";
    let overview_definition = dashboard(
        dash_id,
        vec![
            widget(w_total, "metric", "Total", &[], "total", ""),
            widget(w_completion, "metric", "Kelengkapan", &["f_num"], "completion", ""),
            widget(w_mean, "metric", "Rata-rata jumlah", &["f_num"], "mean", ""),
            widget(w_cat, "category", "Pilihan", &["f_choice"], "", "bar"),
            widget(w_hist, "histogram", "Sebaran nilai", &["f_rating"], "", "bar"),
            widget(w_trend, "trend", "Tren", &[], "", "line"),
            widget(w_table, "table", "Ringkasan", &["f_name", "f_choice"], "", ""),
            widget(w_narrative, "narrative", "Narasi", &["f_num", "f_choice"], "", ""),
        ],
    );
    let response = query(
        &app,
        &asset_id,
        json!({ "definition": overview_definition, "query": {} }),
    )
    .await;
    response
        .assert_ok()
        .assert_json_path("asset_id", asset_id.as_str())
        .assert_json_path("title", "Halaman Dashboard")
        .assert_json_path("completeness", "complete")
        .assert_json_path("timezone", "UTC")
        .assert_json_path("total", 3)
        .assert_json_path("search_active", false)
        .assert_json_path("can_save_presentation", true)
        .assert_json_path("available_versions.0", 1);
    let body = response.json();
    let report_revision = body["report_revision"].as_str().expect("report revision");
    assert!(report_revision.starts_with("dashboard-v1:"));
    let columns = body["columns"].as_array().expect("columns");
    assert!(columns.iter().any(|column| column["field_id"] == "f_name"));
    assert!(!columns.iter().any(|column| column["field_id"] == "f_email"));
    assert!(!columns.iter().any(|column| column["field_id"] == "f_heading"));

    let total_widget = find_widget(&body, w_total);
    assert_eq!(total_widget["state"], "ready");
    assert_eq!(total_widget["value"], "3");
    assert_eq!(total_widget["base_n"], 3);

    let completion = find_widget(&body, w_completion);
    assert_eq!(completion["state"], "ready");
    assert_eq!(completion["value"], "66.7");
    assert_eq!(completion["unit"], "%");
    assert_eq!(completion["base_n"], 3);
    assert_eq!(completion["summary"]["answered_n"], 2);
    assert_eq!(completion["summary"]["missing_n"], 1);

    let mean = find_widget(&body, w_mean);
    assert_eq!(mean["state"], "ready");
    assert_eq!(mean["value"], "15");
    assert_eq!(mean["base_n"], 2);

    let category = find_widget(&body, w_cat);
    assert_eq!(category["state"], "ready");
    assert_eq!(category["base_n"], 3);
    assert_eq!(category["summary"]["distribution"][0]["value"], "a");
    assert_eq!(category["summary"]["distribution"][0]["label"], "Alpha");
    assert_eq!(category["summary"]["distribution"][0]["count"], 2);
    assert_eq!(category["summary"]["distribution"][1]["value"], "b");
    assert_eq!(category["summary"]["distribution"][1]["count"], 1);

    let histogram = find_widget(&body, w_hist);
    assert_eq!(histogram["state"], "ready");
    assert_eq!(histogram["base_n"], 3);
    let buckets = histogram["summary"]["histogram"].as_array().expect("histogram buckets");
    let bucket_total: i64 = buckets.iter().map(|bucket| bucket["count"].as_i64().unwrap_or(0)).sum();
    assert_eq!(bucket_total, 3);
    assert_eq!(buckets.last().expect("last bucket")["last"], true);

    let trend = find_widget(&body, w_trend);
    assert_eq!(trend["state"], "ready");
    assert_eq!(trend["granularity"], "day");
    assert_eq!(trend["time_series"].as_array().map(Vec::len), Some(3));
    assert_eq!(trend["time_series"][0]["date"], "2026-05-31");
    assert_eq!(trend["time_series"][0]["count"], 1);
    assert_eq!(trend["time_series"][2]["date"], "2026-06-02");

    let table = find_widget(&body, w_table);
    assert_eq!(table["state"], "ready");
    assert_eq!(table["summaries"].as_array().map(Vec::len), Some(2));
    assert_eq!(table["summaries"][0]["key"], "f_name");
    assert_eq!(table["summaries"][0]["answered_n"], 3);

    let narrative = find_widget(&body, w_narrative);
    assert_eq!(narrative["state"], "ready");
    assert_eq!(narrative["narratives"][0]["template"], "total_responses");
    assert_eq!(narrative["narratives"][0]["base_n"], 3);
    assert!(narrative["narratives"].as_array().map(Vec::len).unwrap_or(0) >= 2);

    // Timezone + inclusive date filter: 2026-06-01 in Asia/Jakarta includes sub_one & sub_two only.
    let filtered_definition = dashboard(
        dash_id,
        vec![
            widget(w_total, "metric", "Total", &[], "total", ""),
            widget(w_completion, "metric", "Kelengkapan", &["f_num"], "completion", ""),
            widget(w_trend, "trend", "Tren", &[], "", "line"),
        ],
    );
    let filtered = query(
        &app,
        &asset_id,
        json!({
            "definition": filtered_definition,
            "query": {
                "timezone": "Asia/Jakarta",
                "date": { "from": "2026-06-01", "to": "2026-06-01", "timezone": "Asia/Jakarta" }
            }
        }),
    )
    .await;
    filtered
        .assert_ok()
        .assert_json_path("timezone", "Asia/Jakarta")
        .assert_json_path("total", 2);
    let filtered_body = filtered.json();
    assert_eq!(find_widget(&filtered_body, w_total)["value"], "2");
    assert_eq!(find_widget(&filtered_body, w_completion)["value"], "100.0");
    assert_eq!(
        find_widget(&filtered_body, w_trend)["time_series"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        find_widget(&filtered_body, w_trend)["time_series"][0]["date"],
        "2026-06-01"
    );
    assert_eq!(find_widget(&filtered_body, w_trend)["time_series"][0]["count"], 2);

    // Remaining numeric metrics.
    let w_sum = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    let w_answered = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    let w_missing = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    let w_median = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
    let w_min = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
    let w_max = "ffffffff-ffff-4fff-8fff-ffffffffffff";
    let metrics_definition = dashboard(
        dash_id,
        vec![
            widget(w_sum, "metric", "Jumlah", &["f_num"], "sum", ""),
            widget(w_answered, "metric", "Terjawab", &["f_num"], "answered", ""),
            widget(w_missing, "metric", "Kosong", &["f_num"], "missing", ""),
            widget(w_median, "metric", "Median", &["f_num"], "median", ""),
            widget(w_min, "metric", "Min", &["f_num"], "min", ""),
            widget(w_max, "metric", "Max", &["f_num"], "max", ""),
        ],
    );
    let metrics = query(
        &app,
        &asset_id,
        json!({ "definition": metrics_definition, "query": {} }),
    )
    .await;
    metrics.assert_ok();
    let metrics_body = metrics.json();
    assert_eq!(find_widget(&metrics_body, w_sum)["value"], "30");
    assert_eq!(find_widget(&metrics_body, w_sum)["base_n"], 2);
    assert_eq!(find_widget(&metrics_body, w_answered)["value"], "2");
    assert_eq!(find_widget(&metrics_body, w_answered)["base_n"], 3);
    assert_eq!(find_widget(&metrics_body, w_missing)["value"], "1");
    assert_eq!(find_widget(&metrics_body, w_median)["value"], "15");
    assert_eq!(find_widget(&metrics_body, w_min)["value"], "10");
    assert_eq!(find_widget(&metrics_body, w_max)["value"], "20");

    // Remapped widgets fail closed without data.
    let remapped_widget = json!({
        "id": w_total, "type": "metric", "title": "Total", "fields": [],
        "measure": "total", "variant": "", "span": 1, "remapped": true
    });
    let remapped_definition = dashboard(dash_id, vec![remapped_widget]);
    let remapped = query(
        &app,
        &asset_id,
        json!({ "definition": remapped_definition, "query": {} }),
    )
    .await;
    remapped.assert_ok();
    assert_eq!(find_widget(&remapped.json(), w_total)["state"], "needs_remapping");
    assert_eq!(find_widget(&remapped.json(), w_total)["base_n"], 0);
    assert!(find_widget(&remapped.json(), w_total).get("value").is_none());

    // Validation gates: ambiguous selectors, malformed definitions/bindings/query.
    let valid_definition = dashboard(dash_id, vec![widget(w_total, "metric", "Total", &[], "total", "")]);
    query(
        &app,
        &asset_id,
        json!({ "dashboard_id": dash_id, "definition": valid_definition, "query": {} }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");
    query(&app, &asset_id, json!({ "query": {} }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_DASHBOARD");
    query(&app, &asset_id, json!({ "dashboard_id": "not-a-uuid", "query": {} }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_DASHBOARD");
    let sensitive_definition = dashboard(
        dash_id,
        vec![widget(w_cat, "category", "Email", &["f_email"], "", "bar")],
    );
    query(
        &app,
        &asset_id,
        json!({ "definition": sensitive_definition, "query": {} }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");
    let missing_field_definition = dashboard(
        dash_id,
        vec![widget(w_sum, "metric", "Asing", &["f_missing"], "sum", "")],
    );
    query(
        &app,
        &asset_id,
        json!({ "definition": missing_field_definition, "query": {} }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");
    let non_numeric_definition = dashboard(dash_id, vec![widget(w_sum, "metric", "Teks", &["f_name"], "sum", "")]);
    query(
        &app,
        &asset_id,
        json!({ "definition": non_numeric_definition, "query": {} }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");
    query(
        &app,
        &asset_id,
        json!({ "definition": valid_definition, "query": { "unknown": true } }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");
    query(
        &app,
        &asset_id,
        json!({ "definition": valid_definition, "query": { "date": { "from": "not-a-date" } } }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");
    query(
        &app,
        &asset_id,
        json!({ "definition": valid_definition, "query": { "timezone": "Local" } }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");
    query(
        &app,
        &asset_id,
        json!({ "definition": valid_definition, "query": { "date": { "from": "2026-06-02", "to": "2026-06-01" } } }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");

    // Saved presentation flow: dashboard_id + optimistic revision.
    let presentation_url = format!("/api/v1/assets/{asset_id}/response-analytics/presentation");
    app.put(&presentation_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "revision": 0,
            "widget_config_version": 1,
            "preset": "custom",
            "dashboards": [valid_definition],
            "preferred_dashboard_id": dash_id
        }))
        .await
        .assert_ok()
        .assert_json_path("revision", 1);
    query(
        &app,
        &asset_id,
        json!({ "dashboard_id": dash_id, "revision": 1, "query": {} }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 3);
    query(
        &app,
        &asset_id,
        json!({ "dashboard_id": dash_id, "revision": 0, "query": {} }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "PRESENTATION_CHANGED");
    query(
        &app,
        &asset_id,
        json!({ "dashboard_id": "12121212-1212-4121-8121-121212121212", "query": {} }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_DASHBOARD");

    // Trend spanning more than 120 days fails closed as query_too_large.
    let old = ts("2025-12-01T05:00:00Z");
    db::query!("UPDATE submissions SET created_at = {old} WHERE id = {sub_three}")
        .update()
        .await?;
    let trend_definition = dashboard(dash_id, vec![widget(w_trend, "trend", "Tren", &[], "", "line")]);
    let too_large = query(
        &app,
        &asset_id,
        json!({
            "definition": trend_definition,
            "query": { "date": { "from": "2025-01-01", "to": "2026-06-03" } }
        }),
    )
    .await;
    too_large.assert_ok();
    assert_eq!(find_widget(&too_large.json(), w_trend)["state"], "query_too_large");
    assert!(find_widget(&too_large.json(), w_trend).get("time_series").is_none());

    Ok(())
}

#[laravel::test]
async fn web_dashboard_routes_bridge_session_presentation_and_query(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-04T08:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, slug) = create_published_page(&app, page_body("dashboard-web")).await;
    submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Dewi", "f_choice": "Beta", "f_num": "7", "f_rating": 3 }),
    )
    .await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let presentation_url = format!("/responses/{asset_id}/dashboard/presentation");
    let query_url = format!("/responses/{asset_id}/dashboard/query");
    let dash_id = "11111111-1111-4111-8111-111111111111";
    let w_total = "22222222-2222-4222-8222-222222222222";

    // Guests are redirected or receive JSON 401 depending on the expected response format.
    app.get(&presentation_url).await.assert_redirect_to("/login");
    app.put(&presentation_url)
        .json(json!({ "revision": 0 }))
        .await
        .assert_unauthorized();
    app.post(&query_url)
        .json(json!({ "query": {} }))
        .await
        .assert_unauthorized();

    // Members without responses permission are forbidden and malformed IDs are rejected.
    create_role(workspace_id, "dashboard_web_editor", "Dashboard Web Editor", &["edit"]).await?;
    let editor = create_member(
        workspace_id,
        "dashboard.web.editor@example.test",
        "Dashboard Web Editor",
        "dashboard_web_editor",
        &[project_id],
    )
    .await?;
    app.get(&presentation_url)
        .acting_as(&editor)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/responses/not-a-uuid/dashboard/presentation")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing = Uuid::parse_str("00000000-0000-7000-8000-000000000998").expect("uuid");
    app.get(format!("/responses/{missing}/dashboard/presentation"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Default presentation, strict validation and save through the session route.
    app.get(&presentation_url)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("revision", 0)
        .assert_json_path("dashboards", json!([]));
    app.put(&presentation_url)
        .acting_as(&admin)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_PRESENTATION");
    let definition = dashboard(dash_id, vec![widget(w_total, "metric", "Total", &[], "total", "")]);
    app.put(&presentation_url)
        .acting_as(&admin)
        .json(json!({
            "revision": 0,
            "widget_config_version": 1,
            "preset": "custom",
            "dashboards": [definition],
            "preferred_dashboard_id": dash_id
        }))
        .await
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_path("preferred_dashboard_id", dash_id);

    // Session-authenticated query returns aggregate result; stale revision is rejected.
    app.post(&query_url)
        .acting_as(&admin)
        .json(json!({ "dashboard_id": dash_id, "revision": 1, "query": {} }))
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("widgets.0.value", "1")
        .assert_json_path("widgets.0.state", "ready");
    app.post(&query_url)
        .acting_as(&admin)
        .json(json!({ "dashboard_id": dash_id, "revision": 0, "query": {} }))
        .await
        .assert_status(409)
        .assert_json_path("code", "PRESENTATION_CHANGED");
    app.post(&query_url)
        .acting_as(&admin)
        .json(json!({ "query": {} }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_DASHBOARD");
    Ok(())
}

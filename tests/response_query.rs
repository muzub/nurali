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
        "title": "Halaman Response Query",
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_choice", "type": "choice", "label": "Pilihan", "options": [
                    { "id": "a", "label": "Alpha" },
                    { "id": "b", "label": "Beta" }
                ]},
                { "id": "f_checks", "type": "checkboxes", "label": "Minat", "options": [
                    { "id": "tech", "label": "Teknologi" },
                    { "id": "art", "label": "Seni" },
                    { "id": "sport", "label": "Olahraga" }
                ]},
                { "id": "f_num", "type": "number", "label": "Jumlah" },
                { "id": "f_rating", "type": "rating", "label": "Nilai" },
                { "id": "f_date", "type": "date", "label": "Tanggal" },
                { "id": "f_terms", "type": "terms", "label": "Setuju" },
                { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
                { "id": "f_heading", "type": "heading", "label": "Bagian" },
                { "id": "f_pin", "type": "pin", "label": "PIN" }
            ],
            "settings": { "approval": true }
        }
    })
}

async fn query(app: &Application, asset_id: &str, token: &str, body: Value) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/assets/{asset_id}/response-analytics/query"))
        .token(token)
        .json(body)
        .await
}

fn row_by_name<'a>(body: &'a Value, name: &str) -> &'a Value {
    body["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|row| row["cells"]["f_name"]["display"] == name)
        .unwrap_or_else(|| panic!("row {name} missing in {}", body["rows"]))
}

#[laravel::test]
async fn response_query_filters_search_facets_privacy_dates_review_sort_and_paging(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-03T08:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, slug) = create_published_page(&app, page_body("response-query-qa")).await;
    let url = format!("/api/v1/assets/{asset_id}/response-analytics/query");

    // Auth, permissions, invalid IDs and strict payload gates.
    app.post(&url).json(json!({})).await.assert_unauthorized();
    create_role(workspace_id, "query_editor_only", "Query Editor", &["edit"]).await?;
    let editor = create_member(
        workspace_id,
        "query.editor@example.test",
        "Query Editor",
        "query_editor_only",
        &[project_id],
    )
    .await?;
    create_api_token(editor.user.id, workspace_id, "query-editor-token").await?;
    app.post(&url)
        .token("query-editor-token")
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/assets/not-a-uuid/response-analytics/query")
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing = Uuid::parse_str("00000000-0000-7000-8000-000000000999").expect("uuid");
    app.post(format!("/api/v1/assets/{missing}/response-analytics/query"))
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post(&url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_QUERY");
    app.post(&url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body(" ".repeat(64 * 1024 + 1))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_QUERY");
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "unknown": true }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_QUERY");
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "page": 1_000_001 }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_QUERY");
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "limit": 101 }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_QUERY");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "date": { "timezone": "Local" } }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_QUERY");

    // Four submissions with distinct values, dates, review stages and assignments.
    let first = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Ani", "f_choice": "Alpha", "f_checks": ["tech", "art"], "f_num": "10",
            "f_rating": 4, "f_date": "2026-06-01", "f_terms": true, "f_email": "ani@example.test"
        }),
    )
    .await;
    let second = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Budi", "f_choice": "Beta", "f_checks": ["art"], "f_num": "20",
            "f_rating": 2, "f_date": "2026-06-02", "f_terms": false, "f_email": "budi@example.test"
        }),
    )
    .await;
    let third = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Citra", "f_choice": "Alpha", "f_checks": ["sport"], "f_email": "citra@example.test"
        }),
    )
    .await;
    let fourth = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Dewi", "f_choice": "a", "f_checks": ["tech", "sport"], "f_num": "30",
            "f_rating": 5, "f_date": "2026-05-31", "f_terms": true, "f_email": "dewi@example.test"
        }),
    )
    .await;
    let id_one = Uuid::parse_str(first["submission_id"].as_str().expect("id")).expect("uuid");
    let id_two = Uuid::parse_str(second["submission_id"].as_str().expect("id")).expect("uuid");
    let id_three = Uuid::parse_str(third["submission_id"].as_str().expect("id")).expect("uuid");
    let id_four = Uuid::parse_str(fourth["submission_id"].as_str().expect("id")).expect("uuid");
    let at_one = ts("2026-05-31T18:30:00Z");
    let at_two = ts("2026-06-01T10:00:00Z");
    let at_three = ts("2026-06-02T05:00:00Z");
    let at_four = ts("2026-05-30T03:00:00Z");
    db::query!("UPDATE submissions SET created_at = {at_one} WHERE id = {id_one}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET created_at = {at_two} WHERE id = {id_two}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET created_at = {at_three} WHERE id = {id_three}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET created_at = {at_four} WHERE id = {id_four}")
        .update()
        .await?;
    // Review states, stages and assignment.
    db::query!("UPDATE submissions SET status = 'approved' WHERE id = {id_two}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET status = 'rejected' WHERE id = {id_three}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET review_stage = 'in_review' WHERE id = {id_four}")
        .update()
        .await?;
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let admin_email = "admin@nuralink.test";
    db::query!(
        "UPDATE submissions SET assigned_officer_id = {admin_id}, assigned_officer_name = 'Admin Nuralink',
                assigned_officer_email = {admin_email}
         WHERE id = {id_one}"
    )
    .update()
    .await?;

    // Defaults: page 1, limit 20, UTC, submitted desc, catalog without sensitive/content/PIN.
    let default_response = query(&app, &asset_id, DEMO_API_TOKEN, json!({})).await;
    default_response
        .assert_ok()
        .assert_json_path("policy_version", "response-query-v1")
        .assert_json_path("page", 1)
        .assert_json_path("limit", 20)
        .assert_json_path("timezone", "UTC")
        .assert_json_path("total", 4)
        .assert_json_path("available_versions.0", 1)
        .assert_json_path("search_active", false)
        .assert_json_path("completeness", "complete")
        .assert_json_path("approval_scope_n", 4)
        .assert_json_path("review_statuses.pending", 2)
        .assert_json_path("review_statuses.approved", 1)
        .assert_json_path("review_statuses.rejected", 1);
    let default_body = default_response.json();
    assert!(
        default_body["report_revision"]
            .as_str()
            .unwrap_or("")
            .starts_with("response-query-v1:")
    );
    assert_eq!(default_body["query_fingerprint"].as_str().map(str::len), Some(64));
    let names: Vec<&str> = default_body["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["cells"]["f_name"]["display"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, vec!["Citra", "Budi", "Ani", "Dewi"]);
    let columns = default_body["columns"].as_array().expect("columns");
    for expected in [
        "f_name", "f_choice", "f_checks", "f_num", "f_rating", "f_date", "f_terms", "f_email",
    ] {
        assert!(
            columns.iter().any(|column| column["field_id"] == expected),
            "missing column {expected}"
        );
    }
    assert!(!columns.iter().any(|column| column["field_id"] == "f_heading"));
    assert!(!columns.iter().any(|column| column["field_id"] == "f_pin"));
    let email_column = columns
        .iter()
        .find(|column| column["field_id"] == "f_email")
        .expect("sensitive column");
    assert_eq!(email_column["sensitive"], true);
    assert_eq!(email_column["searchable"], true);
    let choice_column = columns
        .iter()
        .find(|column| column["field_id"] == "f_choice")
        .expect("choice column");
    assert_eq!(choice_column["filter_mode"], "checkbox");
    assert_eq!(choice_column["options"][0]["label"], "Alpha");
    let ani = row_by_name(&default_body, "Ani");
    assert_eq!(ani["cells"]["f_choice"]["display"], "Alpha");
    assert_eq!(ani["cells"]["f_choice"]["value"], "a");
    assert_eq!(ani["cells"]["f_checks"]["value"], json!(["tech", "art"]));
    assert_eq!(ani["cells"]["f_checks"]["display"], "Teknologi, Seni");
    assert_eq!(ani["cells"]["f_num"]["display"], "10");
    assert_eq!(ani["cells"]["f_terms"]["display"], "Ya");
    assert_eq!(ani["cells"]["f_date"]["state"], "answered");
    assert_eq!(ani["cells"]["f_email"]["display"], "ani@example.test");
    assert_eq!(ani["assigned_officer_id"], admin_id.to_string());
    let citra = row_by_name(&default_body, "Citra");
    assert_eq!(citra["cells"]["f_num"]["state"], "missing");
    let dewi = row_by_name(&default_body, "Dewi");
    assert_eq!(dewi["review_category"], "in_progress");
    assert_eq!(dewi["review_stage"], "in_review");
    assert_eq!(dewi["review_actions_allowed"], true);
    // Facets: checkbox option counts over all rows.
    let facets = default_body["facets"].as_array().expect("facets");
    let choice_facet = facets
        .iter()
        .find(|facet| facet["field"] == "f_choice")
        .expect("choice facet");
    let alpha = choice_facet["options"]
        .as_array()
        .expect("options")
        .iter()
        .find(|option| option["value"] == "a")
        .expect("alpha facet");
    assert_eq!(alpha["label"], "Alpha");
    assert_eq!(alpha["count"], 3);
    let checks_facet = facets
        .iter()
        .find(|facet| facet["field"] == "f_checks")
        .expect("checks facet");
    let tech_count = checks_facet["options"]
        .as_array()
        .expect("options")
        .iter()
        .find(|option| option["value"] == "tech")
        .and_then(|option| option["count"].as_i64());
    assert_eq!(tech_count, Some(2));
    // Field summaries over all matches, sensitive fields omitted.
    let summaries = default_body["field_summaries"].as_array().expect("summaries");
    assert!(!summaries.iter().any(|summary| summary["key"] == "f_email"));
    let num_summary = summaries
        .iter()
        .find(|summary| summary["key"] == "f_num")
        .expect("num summary");
    assert_eq!(num_summary["answered_n"], 3);
    assert_eq!(num_summary["missing_n"], 1);
    assert_eq!(num_summary["mean"], "20");
    assert_eq!(num_summary["minimum"], "10");
    assert_eq!(num_summary["maximum"], "30");
    assert_eq!(num_summary["sum"], "60");
    assert_eq!(default_body["activity_base_n"], 4);
    assert_eq!(default_body["time_series"].as_array().map(Vec::len), Some(4));
    assert!(
        default_body["narratives"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
    );

    // Non-sensitive member: sensitive column is hidden, global search cannot reach it, explicit filter/search rejected.
    create_role(workspace_id, "query_reader", "Query Reader", &["responses"]).await?;
    let reader = create_member(
        workspace_id,
        "query.reader@example.test",
        "Query Reader",
        "query_reader",
        &[project_id],
    )
    .await?;
    create_api_token(reader.user.id, workspace_id, "query-reader-token").await?;
    let reader_response = query(&app, &asset_id, "query-reader-token", json!({})).await;
    reader_response.assert_ok();
    let reader_body = reader_response.json();
    assert!(
        !reader_body["columns"]
            .as_array()
            .expect("columns")
            .iter()
            .any(|column| column["field_id"] == "f_email")
    );
    assert!(
        !reader_body["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .any(|row| row["cells"].get("f_email").is_some())
    );
    query(
        &app,
        &asset_id,
        "query-reader-token",
        json!({ "search": { "text": "budi@example.test" } }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 0);
    query(
        &app,
        &asset_id,
        "query-reader-token",
        json!({ "search": { "text": "budi", "field": "f_email" } }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_QUERY");
    query(
        &app,
        &asset_id,
        "query-reader-token",
        json!({ "filters": [{ "field": "f_email", "operator": "contains", "values": ["budi"] }] }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_QUERY");
    // Explicit search on a sensitive column works for a viewer with sensitive access.
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "search": { "text": "budi", "field": "f_email" } }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("search_active", true);
    // Global search checks name/choice/options/receipt, not sensitive fields.
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "search": { "text": "teknologi" } }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "search": { "text": "ani", "field": "f_name" } }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1);
    let receipt_number = first["receipt_number"].as_str().expect("receipt").to_owned();
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "search": { "text": receipt_number, "field": "receipt" } }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1);

    // Field filters: option sets, checkbox operators, numbers, dates, terms, states and AND composition.
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_choice", "operator": "in", "values": ["b"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("rows.0.cells.f_name.display", "Budi");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "filters": [{ "field": "f_choice", "operator": "in", "values": ["a"] }],
            "limit": 20
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 3)
    .assert_json_path("facets.0.field", "f_choice")
    .assert_json_path("facets.0.options.0.label", "Alpha")
    .assert_json_path("facets.0.options.0.count", 3)
    .assert_json_path("facets.0.options.1.label", "Beta")
    .assert_json_path("facets.0.options.1.count", 1);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_checks", "operator": "all", "values": ["Teknologi", "seni"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("rows.0.cells.f_name.display", "Ani");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_checks", "operator": "any", "values": ["tech"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_checks", "operator": "none", "values": ["sport"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_checks", "operator": "in", "values": ["art"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_num", "operator": "between", "values": ["10", "20"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_num", "operator": "bucket", "values": ["10", "20"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("rows.0.cells.f_name.display", "Ani");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_num", "operator": "bucket", "values": ["1/2", "25"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_num", "operator": "bucket_closed", "values": ["1/2", "10"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_rating", "operator": "gte", "values": ["4"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_date", "operator": "between", "values": ["2026-06-01", "2026-06-02"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_terms", "operator": "eq", "values": ["true"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_name", "operator": "contains", "values": ["it"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("rows.0.cells.f_name.display", "Citra");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_name", "operator": "starts_with", "values": ["c"] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "filters": [{ "field": "f_num", "operator": "empty", "values": [] }] }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("rows.0.cells.f_name.display", "Citra");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "filters": [
                { "field": "f_choice", "operator": "in", "values": ["a"] },
                { "field": "f_num", "operator": "gte", "values": ["10"] }
            ]
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);

    // Invalid filter shapes and operators.
    for bad in [
        json!({ "filters": [{ "field": "f_missing", "operator": "empty", "values": [] }] }),
        json!({ "filters": [{ "field": "f_num", "operator": "contains", "values": ["1"] }] }),
        json!({ "filters": [{ "field": "f_num", "operator": "eq", "values": [] }] }),
        json!({ "filters": [{ "field": "f_num", "operator": "between", "values": ["20", "10"] }] }),
        json!({ "filters": [{ "field": "f_num", "operator": "bucket", "values": ["1/0", "10"] }] }),
        json!({ "filters": [{ "field": "f_choice", "operator": "in", "values": [] }] }),
        json!({ "filters": [{ "field": "f_choice", "operator": "empty", "values": ["x"] }] }),
        json!({ "filters": [{ "field": "f_date", "operator": "eq", "values": ["2026-13-01"] }] }),
        json!({ "filters": [{ "field": "f_terms", "operator": "eq", "values": ["maybe"] }] }),
        json!({ "filters": vec![json!({ "field": "f_name", "operator": "contains", "values": ["a"] }); 11] }),
    ] {
        query(&app, &asset_id, DEMO_API_TOKEN, bad)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_QUERY");
    }

    // Date range in reporting timezone is half-open and inclusive of local calendar days.
    let jakarta = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "field": "submitted", "from": "2026-06-01", "to": "2026-06-01", "timezone": "Asia/Jakarta" }
        }),
    )
    .await;
    jakarta
        .assert_ok()
        .assert_json_path("timezone", "Asia/Jakarta")
        .assert_json_path("total", 2);
    let jakarta_body = jakarta.json();
    let jakarta_names: Vec<&str> = jakarta_body["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["cells"]["f_name"]["display"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(jakarta_names, vec!["Budi", "Ani"]);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "date": { "from": "2026-06-02", "to": "2026-06-01" } }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_QUERY");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "date": { "field": "f_date", "from": "2026-06-01", "to": "2026-06-02" } }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);

    // Sort, paging, option paging and sort validation.
    let sorted_asc = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "sort": [{ "field": "f_num", "direction": "asc" }] }),
    )
    .await;
    sorted_asc.assert_ok();
    let sorted_asc_body = sorted_asc.json();
    let asc_names: Vec<&str> = sorted_asc_body["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["cells"]["f_name"]["display"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(asc_names, vec!["Ani", "Budi", "Dewi", "Citra"]);
    let sorted_desc = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "sort": [{ "field": "f_num", "direction": "desc" }] }),
    )
    .await;
    sorted_desc.assert_ok();
    let sorted_desc_body = sorted_desc.json();
    let desc_names: Vec<&str> = sorted_desc_body["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["cells"]["f_name"]["display"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(desc_names, vec!["Dewi", "Budi", "Ani", "Citra"]);
    let page_two = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "page": 2, "limit": 2, "sort": [{ "field": "f_num", "direction": "asc" }] }),
    )
    .await;
    page_two
        .assert_ok()
        .assert_json_path("total", 4)
        .assert_json_path("page", 2)
        .assert_json_path("limit", 2)
        .assert_json_path("rows.0.cells.f_name.display", "Dewi")
        .assert_json_path("rows.1.cells.f_name.display", "Citra");
    let beyond = query(&app, &asset_id, DEMO_API_TOKEN, json!({ "page": 9, "limit": 10 })).await;
    beyond
        .assert_ok()
        .assert_json_path("total", 4)
        .assert_json_path("rows", json!([]));
    let option_paged = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "option_field": "f_choice", "option_offset": 1 }),
    )
    .await;
    option_paged
        .assert_ok()
        .assert_json_path("columns.1.field_id", "f_choice")
        .assert_json_path("columns.1.options.0.label", "Beta");
    for bad in [
        json!({ "sort": [{ "field": "f_checks", "direction": "asc" }] }),
        json!({ "sort": [{ "field": "f_name", "direction": "sideways" }] }),
        json!({ "sort": [
            { "field": "f_name", "direction": "asc" },
            { "field": "f_name", "direction": "desc" }
        ] }),
        json!({ "sort": [
            { "field": "f_name", "direction": "asc" },
            { "field": "f_num", "direction": "asc" },
            { "field": "f_date", "direction": "asc" },
            { "field": "receipt", "direction": "asc" }
        ] }),
        json!({ "option_field": "f_num" }),
        json!({ "option_search": "a".repeat(201) }),
        json!({ "option_offset": 100_001 }),
        json!({ "search": { "text": "x", "mode": "regex" } }),
        json!({ "search": { "text": "x", "field": "f_terms" } }),
        json!({ "versions": [99] }),
        json!({ "export_columns": ["f_missing"] }),
    ] {
        query(&app, &asset_id, DEMO_API_TOKEN, bad)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_QUERY");
    }

    // Review queues/categories/status, assignment and versions across approval policies.
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "review_status": "approved" }))
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("rows.0.cells.f_name.display", "Budi");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "review_status": "not_applicable" }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 0);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "review_category": "in_progress" }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("rows.0.cells.f_name.display", "Dewi");
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "review_queue": "completed" }))
        .await
        .assert_ok()
        .assert_json_path("total", 2);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "review_queue": "needs_review" }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 2);
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "assigned_to": "me" }))
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("rows.0.cells.f_name.display", "Ani");
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "assigned_to": "unassigned" }))
        .await
        .assert_ok()
        .assert_json_path("total", 3);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "assigned_to": admin_id.to_string() }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1);
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "review_status": "bogus" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_QUERY");

    // Publish v2 with approval disabled; its submission is not_applicable while v1 rows stay applicable.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "settings": { "approval": false } }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Eka", "f_choice": "Beta", "f_email": "eka@example.test" }),
    )
    .await;
    let all_versions = query(&app, &asset_id, DEMO_API_TOKEN, json!({})).await;
    all_versions
        .assert_ok()
        .assert_json_path("total", 5)
        .assert_json_path("available_versions.0", 2)
        .assert_json_path("available_versions.1", 1)
        .assert_json_path("has_approval_versions", true)
        .assert_json_path("approval_scope_n", 4)
        .assert_json_path("review_statuses.not_applicable", 1);
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "versions": [1] }))
        .await
        .assert_ok()
        .assert_json_path("total", 4);
    query(&app, &asset_id, DEMO_API_TOKEN, json!({ "versions": [2] }))
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("rows.0.cells.f_name.display", "Eka")
        .assert_json_path("rows.0.review_policy_unknown", false);
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "review_status": "not_applicable" }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("rows.0.cells.f_name.display", "Eka");
    query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({ "versions": [2], "review_status": "pending" }),
    )
    .await
    .assert_ok()
    .assert_json_path("total", 0);

    let _ = (id_four, id_three, id_two, id_one);
    Ok(())
}

fn comparison_page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Perbandingan",
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_choice", "type": "choice", "label": "Pilihan", "options": [
                    { "id": "a", "label": "Alpha" },
                    { "id": "b", "label": "Beta" }
                ]},
                { "id": "f_priv", "type": "choice", "label": "Privasi", "options": [
                    { "id": "x", "label": "X" },
                    { "id": "y", "label": "Y" }
                ]},
                { "id": "f_num", "type": "number", "label": "Jumlah" },
                { "id": "f_email", "type": "email", "label": "Email", "sensitive": true }
            ],
            "settings": { "approval": true }
        }
    })
}

fn effect<'a>(body: &'a Value, key: &str) -> &'a Value {
    body["comparison"]["effects"]
        .as_array()
        .expect("effects")
        .iter()
        .find(|effect| effect["key"] == key)
        .unwrap_or_else(|| panic!("effect {key} missing in {}", body["comparison"]))
}

#[laravel::test]
async fn response_query_comparison_effects_overlap_suppression_and_incompatible(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-08-01T08:00:00Z"));
    let (asset_id, slug) = create_published_page(&app, comparison_page_body("response-comparison-qa")).await;

    let mut primary_ids = Vec::new();
    for index in 0..20 {
        let receipt = submit_public_page(
            &app,
            &slug,
            json!({
                "f_name": format!("Primary {index}"),
                "f_choice": if index < 12 { "a" } else { "b" },
                "f_priv": if index < 16 { "x" } else { "y" },
                "f_num": if index < 10 { "10" } else { "20" },
                "f_email": format!("primary{index}@example.test")
            }),
        )
        .await;
        primary_ids.push(Uuid::parse_str(receipt["submission_id"].as_str().expect("id")).expect("uuid"));
    }
    app.travel_to(ts("2026-08-01T08:02:00Z"));
    let mut comparison_ids = Vec::new();
    for index in 0..20 {
        let receipt = submit_public_page(
            &app,
            &slug,
            json!({
                "f_name": format!("Comparison {index}"),
                "f_choice": if index < 8 { "a" } else { "b" },
                "f_priv": if index < 10 { "x" } else { "y" },
                "f_num": if index < 10 { "20" } else { "30" },
                "f_email": format!("comparison{index}@example.test")
            }),
        )
        .await;
        comparison_ids.push(Uuid::parse_str(receipt["submission_id"].as_str().expect("id")).expect("uuid"));
    }
    app.travel_to(ts("2026-08-01T08:04:00Z"));
    let mut small_ids = Vec::new();
    for index in 0..5 {
        let receipt = submit_public_page(
            &app,
            &slug,
            json!({
                "f_name": format!("Small {index}"),
                "f_choice": "a",
                "f_priv": "x",
                "f_num": "10",
                "f_email": format!("small{index}@example.test")
            }),
        )
        .await;
        small_ids.push(Uuid::parse_str(receipt["submission_id"].as_str().expect("id")).expect("uuid"));
    }
    let at_primary = ts("2026-05-10T10:00:00Z");
    for id in &primary_ids {
        db::query!("UPDATE submissions SET created_at = {at_primary} WHERE id = {id}")
            .update()
            .await?;
    }
    let at_comparison = ts("2026-06-10T10:00:00Z");
    for id in &comparison_ids {
        db::query!("UPDATE submissions SET created_at = {at_comparison} WHERE id = {id}")
            .update()
            .await?;
    }
    let at_small = ts("2026-07-10T10:00:00Z");
    for id in &small_ids {
        db::query!("UPDATE submissions SET created_at = {at_small} WHERE id = {id}")
            .update()
            .await?;
    }

    // Disjoint dates on the same version reveal numeric and categorical comparison effects.
    let primary_only = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "from": "2026-05-01", "to": "2026-05-31", "timezone": "UTC" }
        }),
    )
    .await;
    primary_only.assert_ok().assert_json_path("total", 20);
    assert!(primary_only.json().get("comparison").is_none());
    let primary_revision = primary_only.json()["report_revision"].as_str().unwrap_or("").to_owned();

    let compared = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "from": "2026-05-01", "to": "2026-05-31", "timezone": "UTC" },
            "comparison": { "date": { "from": "2026-06-01", "to": "2026-06-30" } }
        }),
    )
    .await;
    compared
        .assert_ok()
        .assert_json_path("total", 20)
        .assert_json_path("comparison.state", "available")
        .assert_json_path("comparison.total", 20)
        .assert_json_path("comparison.date.field", "submitted")
        .assert_json_path("comparison.date.from", "2026-06-01")
        .assert_json_path("comparison.date.to", "2026-06-30")
        .assert_json_path("comparison.date.timezone", "UTC")
        .assert_json_path("comparison.versions", json!([1]))
        .assert_json_path("comparison.overlap", false);
    let compared_body = compared.json();
    let comparison_revision = compared_body["comparison"]["report_revision"]
        .as_str()
        .expect("comparison revision");
    assert!(comparison_revision.starts_with("response-query-v1:"));
    assert_ne!(
        compared_body["report_revision"].as_str().unwrap_or(""),
        primary_revision.as_str()
    );
    let num_effect = effect(&compared_body, "f_num");
    assert_eq!(num_effect["state"], "available");
    assert_eq!(num_effect["kind"], "number");
    assert_eq!(num_effect["current_base_n"], 20);
    assert_eq!(num_effect["comparison_base_n"], 20);
    assert_eq!(num_effect["current_mean"], "15");
    assert_eq!(num_effect["comparison_mean"], "25");
    assert_eq!(num_effect["mean_difference"], "-10");
    assert_eq!(num_effect["pooled_mean"], "20");
    let choice_effect = effect(&compared_body, "f_choice");
    assert_eq!(choice_effect["state"], "available");
    assert_eq!(choice_effect["kind"], "category");
    let alpha = choice_effect["options"]
        .as_array()
        .expect("options")
        .iter()
        .find(|option| option["value"] == "alpha")
        .expect("alpha option");
    assert_eq!(alpha["label"], "Alpha");
    assert_eq!(alpha["current_count"], 12);
    assert_eq!(alpha["comparison_count"], 8);
    assert_eq!(alpha["state"], "available");
    assert_eq!(alpha["current_rate"], "60.0");
    assert_eq!(alpha["comparison_rate"], "40.0");
    assert_eq!(alpha["difference_points"], "+20.0");
    assert_eq!(alpha["relative_risk"], "1.50");
    let beta = choice_effect["options"]
        .as_array()
        .expect("options")
        .iter()
        .find(|option| option["value"] == "beta")
        .expect("beta option");
    assert_eq!(beta["current_count"], 8);
    assert_eq!(beta["comparison_count"], 12);
    assert_eq!(beta["current_rate"], "40.0");
    assert_eq!(beta["comparison_rate"], "60.0");
    assert_eq!(beta["difference_points"], "-20.0");
    assert_eq!(beta["relative_risk"], "0.67");
    // Count 16 with base 20 leaves complement 4 < 5: counts remain, rates are suppressed (fixture 006).
    let privacy_effect = effect(&compared_body, "f_priv");
    assert_eq!(privacy_effect["state"], "available");
    for value in ["x", "y"] {
        let option = privacy_effect["options"]
            .as_array()
            .expect("options")
            .iter()
            .find(|option| option["value"] == value)
            .expect("privacy option");
        assert_eq!(option["state"], "suppressed");
        assert_eq!(option["current_count"], if value == "x" { 16 } else { 4 });
        assert_eq!(option["comparison_count"], 10);
        assert!(option.get("current_rate").is_none());
        assert!(option.get("relative_risk").is_none());
    }
    assert!(
        !compared_body["comparison"]["effects"]
            .as_array()
            .expect("effects")
            .iter()
            .any(|effect| effect["key"] == "f_email")
    );
    let comparison_num_summary = compared_body["comparison"]["field_summaries"]
        .as_array()
        .expect("summaries")
        .iter()
        .find(|summary| summary["key"] == "f_num")
        .expect("comparison numeric summary");
    assert_eq!(comparison_num_summary["answered_n"], 20);
    assert_eq!(comparison_num_summary["mean"], "25");

    // Overlap: same dates + same version, and touching inclusive endpoints, both hide effects while keeping totals.
    let overlap_same = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "from": "2026-05-01", "to": "2026-05-31" },
            "versions": [1],
            "comparison": {
                "date": { "from": "2026-05-01", "to": "2026-05-31" },
                "versions": [1]
            }
        }),
    )
    .await;
    overlap_same
        .assert_ok()
        .assert_json_path("comparison.state", "available")
        .assert_json_path("comparison.total", 20)
        .assert_json_path("comparison.overlap", true);
    assert!(overlap_same.json()["comparison"]["overlap_reason"].as_str().is_some());
    assert!(overlap_same.json()["comparison"].get("effects").is_none());
    let touching = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "from": "2026-05-01", "to": "2026-05-31" },
            "comparison": { "date": { "from": "2026-05-31", "to": "2026-06-30" } }
        }),
    )
    .await;
    touching.assert_ok().assert_json_path("comparison.overlap", true);
    assert!(touching.json()["comparison"].get("effects").is_none());

    // Small cohort suppression for both numeric and category effects (comparison base 5 < 20).
    let small = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "from": "2026-05-01", "to": "2026-05-31" },
            "comparison": { "date": { "from": "2026-07-01", "to": "2026-07-31" } }
        }),
    )
    .await;
    small
        .assert_ok()
        .assert_json_path("comparison.total", 5)
        .assert_json_path("comparison.overlap", false);
    let small_body = small.json();
    let small_num = effect(&small_body, "f_num");
    assert_eq!(small_num["state"], "suppressed");
    assert_eq!(small_num["comparison_base_n"], 5);
    assert!(small_num.get("pooled_mean").is_none());
    assert!(small_num.get("mean_difference").is_none());
    let small_choice = effect(&small_body, "f_choice");
    assert_eq!(small_choice["state"], "suppressed");
    assert!(small_choice.get("options").is_none());

    // Publish v2 without f_choice/f_priv: distinct versions on shared dates do not overlap; missing filter field incompatible.
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_num", "type": "number", "label": "Jumlah" },
                { "id": "f_email", "type": "email", "label": "Email", "sensitive": true }
            ]
        }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    let distinct_versions = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "from": "2026-06-01", "to": "2026-06-30" },
            "versions": [1],
            "comparison": {
                "date": { "from": "2026-06-01", "to": "2026-06-30" },
                "versions": [2]
            }
        }),
    )
    .await;
    distinct_versions
        .assert_ok()
        .assert_json_path("total", 20)
        .assert_json_path("comparison.state", "available")
        .assert_json_path("comparison.overlap", false)
        .assert_json_path("comparison.versions", json!([2]))
        .assert_json_path("comparison.total", 0);
    assert!(distinct_versions.json()["comparison"].get("effects").is_none());

    let incompatible = query(
        &app,
        &asset_id,
        DEMO_API_TOKEN,
        json!({
            "date": { "from": "2026-06-01", "to": "2026-06-30" },
            "versions": [1],
            "filters": [{ "field": "f_choice", "operator": "in", "values": ["a"] }],
            "comparison": {
                "date": { "from": "2026-06-01", "to": "2026-06-30" },
                "versions": [2]
            }
        }),
    )
    .await;
    incompatible
        .assert_ok()
        .assert_json_path("total", 8)
        .assert_json_path("comparison.state", "incompatible")
        .assert_json_path("comparison.total", 0)
        .assert_json_path("comparison.versions", json!([2]));
    let incompatible_body = incompatible.json();
    assert!(
        incompatible_body["comparison"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("f_choice"))
    );
    assert!(incompatible_body["comparison"].get("report_revision").is_none());
    assert!(incompatible_body["comparison"].get("effects").is_none());

    for bad in [
        json!({ "comparison": { "versions": [99] } }),
        json!({ "comparison": { "date": { "from": "2026-06-30", "to": "2026-06-01" } } }),
        json!({ "comparison": { "date": { "timezone": "Local" } } }),
        json!({ "comparison": { "unknown": true } }),
    ] {
        query(&app, &asset_id, DEMO_API_TOKEN, bad)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_QUERY");
    }
    Ok(())
}

#[laravel::test]
async fn web_response_query_proxy_requires_session_and_returns_query_result(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-04T08:00:00Z"));
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (asset_id, slug) = create_published_page(&app, page_body("web-response-query")).await;
    submit_public_page(&app, &slug, json!({ "f_name": "Ani", "f_choice": "Alpha" })).await;
    let url = format!("/responses/{asset_id}/query");

    app.post(&url)
        .header("accept", "application/json")
        .json(json!({}))
        .await
        .assert_unauthorized();
    let response = app
        .post(&url)
        .acting_as(&admin)
        .header("accept", "application/json")
        .json(json!({ "filters": [{ "field": "f_choice", "operator": "in", "values": ["Alpha"] }] }))
        .await;
    response
        .assert_ok()
        .assert_json_path("asset_id", asset_id.as_str())
        .assert_json_path("total", 1)
        .assert_json_path("page", 1)
        .assert_json_path("limit", 20)
        .assert_json_path("rows.0.cells.f_name.display", "Ani");
    let invalid = app
        .post(&url)
        .acting_as(&admin)
        .header("accept", "application/json")
        .json(json!({ "unknown": true }))
        .await;
    invalid.assert_bad_request().assert_json_path("code", "INVALID_QUERY");
    Ok(())
}

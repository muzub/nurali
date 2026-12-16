mod support;

use app::seeders::{
    DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use app::services::reports::{archive_name, sanitize_csv_cell, unique_export_headers};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{
    create_api_token, create_member, create_page_api, create_published_page, create_role, create_workspace, demo_id,
    parse_csv, seed_demo, submit_public_page,
};

#[laravel::test]
fn csv_sanitizer_prefixes_dangerous_formulas_and_preserves_normal_values() {
    assert_eq!(sanitize_csv_cell(" =2"), "' =2");
    assert_eq!(sanitize_csv_cell("\t=1"), "'\t=1");
    assert_eq!(sanitize_csv_cell("@x"), "'@x");
    assert_eq!(sanitize_csv_cell("+1"), "'+1");
    assert_eq!(sanitize_csv_cell("-1"), "'-1");
    assert_eq!(sanitize_csv_cell("\u{feff}=x"), "'\u{feff}=x");
    assert_eq!(sanitize_csv_cell("\r=sum"), "'\r=sum");
    assert_eq!(sanitize_csv_cell("\n=sum"), "'\n=sum");
    assert_eq!(sanitize_csv_cell("  -2"), "'  -2");

    assert_eq!(sanitize_csv_cell(""), "");
    assert_eq!(sanitize_csv_cell("hello"), "hello");
    assert_eq!(sanitize_csv_cell("a=b"), "a=b");
    assert_eq!(sanitize_csv_cell("1+1"), "1+1");
    assert_eq!(sanitize_csv_cell("trailing="), "trailing=");
}

#[laravel::test]
fn archive_names_strip_directories_and_unsafe_characters() {
    assert_eq!(archive_name("dir/a_b.pdf"), "a_b.pdf");
    assert_eq!(archive_name("../x y?.pdf"), "x_y_.pdf");
    assert_eq!(archive_name("dir\\sub\\file.txt"), "file.txt");
    assert_eq!(archive_name("..."), "file");
    assert_eq!(archive_name("___"), "file");
    assert_eq!(archive_name("a/b/.."), "file");
    assert_eq!(archive_name("café.pdf"), "caf_.pdf");
    assert_eq!(archive_name("_keep.name-1_.pdf"), "keep.name-1_.pdf");

    let long = "a".repeat(150);
    assert_eq!(archive_name(&long), "a".repeat(100));
}

#[laravel::test]
fn unique_export_headers_resolve_collisions_and_reserved_labels() {
    let labels = vec!["A".to_owned(), "A".to_owned(), "Submitted".to_owned()];
    assert_eq!(
        unique_export_headers(&labels, false),
        vec![
            "A".to_owned(),
            "A [2]".to_owned(),
            "Submitted".to_owned(),
            "Submitted [2]".to_owned(),
            "Receipt".to_owned(),
            "Form version".to_owned(),
        ]
    );
    assert_eq!(
        unique_export_headers(&labels, true),
        vec![
            "A".to_owned(),
            "A [2]".to_owned(),
            "Submitted".to_owned(),
            "Submitted [2]".to_owned(),
            "Receipt".to_owned(),
            "Form version".to_owned(),
            "Review status".to_owned(),
        ]
    );

    let repeated = vec!["A".to_owned(), "A".to_owned(), "A".to_owned(), "A".to_owned()];
    assert_eq!(
        unique_export_headers(&repeated, false),
        vec![
            "A".to_owned(),
            "A [2]".to_owned(),
            "A [3]".to_owned(),
            "A [4]".to_owned(),
            "Submitted".to_owned(),
            "Receipt".to_owned(),
            "Form version".to_owned(),
        ]
    );

    let pre_suffixed = vec!["A".to_owned(), "A [2]".to_owned(), "A".to_owned()];
    assert_eq!(
        unique_export_headers(&pre_suffixed, false),
        vec![
            "A".to_owned(),
            "A [2]".to_owned(),
            "A [3]".to_owned(),
            "Submitted".to_owned(),
            "Receipt".to_owned(),
            "Form version".to_owned(),
        ]
    );

    let case_sensitive = vec!["a".to_owned(), "A".to_owned()];
    assert_eq!(
        unique_export_headers(&case_sensitive, false),
        vec![
            "a".to_owned(),
            "A".to_owned(),
            "Submitted".to_owned(),
            "Receipt".to_owned(),
            "Form version".to_owned(),
        ]
    );
}

fn direct_export_fields() -> serde_json::Value {
    json!([
        { "id": "f_head", "type": "heading", "label": "Section" },
        { "id": "f_name", "type": "short", "label": "Name", "required": true },
        { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
        { "id": "f_pin", "type": "pin", "label": "PIN" },
        {
            "id": "f_tags",
            "type": "checkboxes",
            "label": "Tags",
            "options": [
                { "id": "c1", "label": "C1" },
                { "id": "c2", "label": "C2" }
            ]
        },
        { "id": "f_formula", "type": "short", "label": "=Formula" },
        { "id": "f_rating", "type": "rating", "label": "Rating" },
        { "id": "f_opt", "type": "short", "label": "Optional" },
        { "id": "f_mark", "type": "markdown", "label": "Info" },
        { "id": "f_break", "type": "break", "label": "" }
    ])
}

#[laravel::test]
async fn direct_submissions_export_json_and_csv_apply_privacy_and_sanitization(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Direct Export Form",
            "slug": "direct-export-form",
            "initial_draft": { "fields": direct_export_fields() }
        }),
    )
    .await;

    let first = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Alice",
            "f_email": "alice@example.test",
            "f_pin": "1234",
            "f_tags": ["c1", "c2"],
            "f_formula": "=SUM(A1)",
            "f_rating": 5
        }),
    )
    .await;
    let second = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Doe, \"John\"",
            "f_tags": ["c2"],
            "f_formula": " =2"
        }),
    )
    .await;
    let first_receipt = first["receipt_number"].as_str().expect("first receipt").to_owned();
    let second_receipt = second["receipt_number"].as_str().expect("second receipt").to_owned();
    let first_id = first["submission_id"].as_str().expect("first id").to_owned();
    let second_id = second["submission_id"].as_str().expect("second id").to_owned();
    let asset_simple = asset_id.replace('-', "");
    let short_id = &asset_simple[..8];

    let json_response = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/export?format=JSON"))
        .token(DEMO_API_TOKEN)
        .await;
    json_response
        .assert_ok()
        .assert_header("content-type", "application/json")
        .assert_header_contains(
            "content-disposition",
            &format!("attachment; filename=\"submissions-{short_id}.json\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("cache-control", "private")
        .assert_header_contains("cache-control", "no-store");

    let json_body = json_response.json();
    let items = json_body.as_array().expect("json array");
    assert_eq!(items.len(), 2);
    let first_item = items
        .iter()
        .find(|item| item["receipt_number"] == first_receipt.as_str())
        .expect("first item present");
    assert_eq!(first_item["id"], first_id.as_str());
    assert_eq!(first_item["status"], "pending");
    assert!(
        first_item["created_at"]
            .as_str()
            .expect("created_at")
            .parse::<Timestamp>()
            .is_ok()
    );
    let first_answers = first_item["answers"].as_object().expect("answers object");
    let mut first_keys: Vec<&str> = first_answers.keys().map(String::as_str).collect();
    first_keys.sort_unstable();
    assert_eq!(first_keys, vec!["f_formula", "f_name", "f_rating", "f_tags"]);
    assert_eq!(first_answers["f_name"], "Alice");
    assert_eq!(first_answers["f_tags"], json!(["c1", "c2"]));
    assert_eq!(first_answers["f_formula"], "=SUM(A1)");
    assert_eq!(first_answers["f_rating"], 5);

    let second_item = items
        .iter()
        .find(|item| item["receipt_number"] == second_receipt.as_str())
        .expect("second item present");
    assert_eq!(second_item["id"], second_id.as_str());
    let second_answers = second_item["answers"].as_object().expect("second answers");
    let mut second_keys: Vec<&str> = second_answers.keys().map(String::as_str).collect();
    second_keys.sort_unstable();
    assert_eq!(second_keys, vec!["f_formula", "f_name", "f_tags"]);
    assert_eq!(second_answers["f_name"], "Doe, \"John\"");
    assert_eq!(second_answers["f_formula"], " =2");
    assert_eq!(second_answers["f_tags"], json!(["c2"]));

    let csv_response = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/export"))
        .token(DEMO_API_TOKEN)
        .await;
    csv_response
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header_contains(
            "content-disposition",
            &format!("attachment; filename=\"submissions-{short_id}.csv\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("cache-control", "no-store");

    let csv_text = csv_response.text();
    assert!(!csv_text.contains("alice@example.test"));
    let rows = parse_csv(&csv_text);
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0],
        vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "Assigned Officer".to_owned(),
            "SLA Status".to_owned(),
            "Name".to_owned(),
            "Email".to_owned(),
            "PIN".to_owned(),
            "Tags".to_owned(),
            "'=Formula".to_owned(),
            "Rating".to_owned(),
            "Optional".to_owned(),
        ]
    );

    let header_index = |name: &str| {
        rows[0]
            .iter()
            .position(|header| header == name)
            .unwrap_or_else(|| panic!("missing header {name}"))
    };
    let first_row = rows.iter().find(|row| row[0] == first_receipt).expect("first csv row");
    assert!(first_row[1].parse::<Timestamp>().is_ok());
    assert_eq!(first_row[header_index("Status")], "pending");
    assert_eq!(first_row[header_index("Assigned Officer")], "");
    assert_eq!(first_row[header_index("SLA Status")], "");
    assert_eq!(first_row[header_index("Name")], "Alice");
    assert_eq!(first_row[header_index("Email")], "");
    assert_eq!(first_row[header_index("PIN")], "");
    assert_eq!(first_row[header_index("Tags")], "c1, c2");
    assert_eq!(first_row[header_index("'=Formula")], "'=SUM(A1)");
    assert_eq!(first_row[header_index("Rating")], "5");
    assert_eq!(first_row[header_index("Optional")], "");

    let second_row = rows
        .iter()
        .find(|row| row[0] == second_receipt)
        .expect("second csv row");
    assert_eq!(second_row[header_index("Name")], "Doe, \"John\"");
    assert_eq!(second_row[header_index("Email")], "");
    assert_eq!(second_row[header_index("PIN")], "");
    assert_eq!(second_row[header_index("Tags")], "c2");
    assert_eq!(second_row[header_index("'=Formula")], "' =2");
    assert_eq!(second_row[header_index("Rating")], "");
    assert_eq!(second_row[header_index("Optional")], "");

    for format in ["xlsx", "csv", ""] {
        let response = app
            .get(format!("/api/v1/assets/{asset_id}/submissions/export?format={format}"))
            .token(DEMO_API_TOKEN)
            .await;
        response
            .assert_ok()
            .assert_header("content-type", "text/csv; charset=utf-8")
            .assert_header_contains("content-disposition", &format!("submissions-{short_id}.csv"));
    }

    Ok(())
}

#[laravel::test]
async fn direct_submissions_export_enforces_permissions_scope_and_handles_empty_pages(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let prodi_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Empty Direct Export",
            "slug": "empty-direct-export",
            "initial_draft": { "fields": [] }
        }),
    )
    .await;
    let prodi_asset = prodi_page["asset"]["id"].as_str().expect("prodi asset").to_owned();

    let foreign_project_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Other Project Page",
            "slug": "other-project-page"
        }),
    )
    .await;
    let foreign_project_asset = foreign_project_page["asset"]["id"]
        .as_str()
        .expect("foreign project asset")
        .to_owned();

    app.get(format!("/api/v1/assets/{prodi_asset}/submissions/export"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED")
        .assert_json_path("message", "Unauthenticated.");

    let empty_json = app
        .get(format!("/api/v1/assets/{prodi_asset}/submissions/export?format=json"))
        .token(DEMO_API_TOKEN)
        .await;
    empty_json.assert_ok();
    assert_eq!(empty_json.json(), json!([]));

    let empty_csv = app
        .get(format!("/api/v1/assets/{prodi_asset}/submissions/export?format=csv"))
        .token(DEMO_API_TOKEN)
        .await;
    empty_csv.assert_ok();
    let csv_rows = parse_csv(&empty_csv.text());
    assert_eq!(csv_rows.len(), 1);
    assert_eq!(
        csv_rows[0],
        vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "Assigned Officer".to_owned(),
            "SLA Status".to_owned(),
        ]
    );

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "direct-editor-token").await?;
    app.get(format!("/api/v1/assets/{prodi_asset}/submissions/export"))
        .token("direct-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(
        workspace_id,
        "direct_responses_only",
        "Direct Responses Only",
        &["responses"],
    )
    .await?;
    create_role(workspace_id, "direct_export_only", "Direct Export Only", &["export"]).await?;
    create_role(
        workspace_id,
        "direct_responses_export",
        "Direct Responses Export",
        &["responses", "export"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "direct.responses@nuralink.test",
        "Direct Responses",
        "direct_responses_only",
        &[prodi],
    )
    .await?;
    let export_only = create_member(
        workspace_id,
        "direct.export@nuralink.test",
        "Direct Export",
        "direct_export_only",
        &[prodi],
    )
    .await?;
    let responses_export = create_member(
        workspace_id,
        "direct.both@nuralink.test",
        "Direct Both",
        "direct_responses_export",
        &[prodi],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "direct-responses-token").await?;
    create_api_token(export_only.user.id, workspace_id, "direct-export-token").await?;
    create_api_token(responses_export.user.id, workspace_id, "direct-both-token").await?;

    for token in ["direct-responses-token", "direct-export-token"] {
        app.get(format!("/api/v1/assets/{prodi_asset}/submissions/export"))
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    app.get(format!("/api/v1/assets/{prodi_asset}/submissions/export"))
        .token("direct-both-token")
        .await
        .assert_ok();
    app.get(format!("/api/v1/assets/{foreign_project_asset}/submissions/export"))
        .token("direct-both-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/assets/not-a-uuid/submissions/export")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{missing}/submissions/export"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let other_workspace = create_workspace("Other Direct Export", "other-direct-export").await?;
    let other_admin = create_member(
        other_workspace,
        "direct.other@nuralink.test",
        "Other Direct Export",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-direct-token").await?;
    let other_page = create_page_api(
        &app,
        "other-direct-token",
        json!({ "title": "Other Workspace Direct Page" }),
    )
    .await;
    let other_asset = other_page["asset"]["id"].as_str().expect("other asset").to_owned();

    app.get(format!("/api/v1/assets/{prodi_asset}/submissions/export"))
        .token("other-direct-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{other_asset}/submissions/export"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn direct_export_uses_draft_labels_while_export_job_uses_published_snapshot(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Snapshot Draft Difference",
            "slug": "snapshot-draft-difference",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Published Name", "required": true }
                ]
            }
        }),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Alice" })).await;

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "fields": [
                { "id": "f_name", "type": "short", "label": "Draft Name", "required": true }
            ]
        }))
        .await
        .assert_ok();

    let export = app
        .post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await;
    export.assert_accepted();
    let export_json = export.json();
    let token = export_json["job"]["download_token"].as_str().expect("token");
    let export_download = app
        .get(format!("/api/v1/exports/download/{token}"))
        .token(DEMO_API_TOKEN)
        .await;
    export_download.assert_ok();
    let export_rows = parse_csv(&export_download.text());
    assert_eq!(export_rows[0][3], "Published Name");
    assert_eq!(export_rows[1][3], "Alice");

    let direct_json = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/export?format=json"))
        .token(DEMO_API_TOKEN)
        .await;
    direct_json.assert_ok();
    assert_eq!(
        direct_json.json()[0]["answers"]["f_name"],
        "Alice",
        "direct json export keeps draft/all field ids usable for answers"
    );

    let direct_csv = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/export?format=csv"))
        .token(DEMO_API_TOKEN)
        .await;
    direct_csv.assert_ok();
    let direct_rows = parse_csv(&direct_csv.text());
    assert_eq!(direct_rows[0][5], "Draft Name");
    assert_eq!(direct_rows[1][5], "Alice");

    let fields_snapshot: Option<String> =
        db::query!("SELECT fields_snapshot::text AS fields_snapshot FROM export_jobs WHERE asset_id = {asset_id}")
            .select_one_as::<String>()
            .await?;
    let fields: serde_json::Value =
        serde_json::from_str(&fields_snapshot.expect("fields snapshot")).expect("valid snapshot json");
    assert_eq!(fields[0]["label"], "Published Name");

    Ok(())
}

#[laravel::test]
async fn direct_export_requires_sensitive_and_pin_to_be_always_omitted(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (_asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Privacy Direct",
            "slug": "privacy-direct",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true },
                    { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
                    { "id": "f_pin", "type": "pin", "label": "PIN" }
                ]
            }
        }),
    )
    .await;
    submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Alice",
            "f_email": "alice@example.test",
            "f_pin": "1234"
        }),
    )
    .await;

    let response = app
        .get(format!("/api/v1/assets/{}/submissions/export?format=json", _asset_id))
        .token(DEMO_API_TOKEN)
        .await;
    response.assert_ok();
    let body = response.json();
    assert_eq!(body[0]["answers"]["f_name"], "Alice");
    assert!(body[0]["answers"].get("f_email").is_none());
    assert!(body[0]["answers"].get("f_pin").is_none());

    Ok(())
}

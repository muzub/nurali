mod support;

use app::jobs::ProcessExportJob;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{
    create_api_token, create_member, create_page_api, create_published_page, create_role, create_workspace, demo_id,
    parse_csv, seed_demo, submit_public_page, zip_stored_entries,
};

struct SeedJob<'a> {
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    requester_id: Uuid,
    format: &'a str,
    status: &'a str,
    download_token: Option<&'a str>,
    storage_path: &'a str,
    file_name: &'a str,
    file_size: i64,
    row_count: i32,
    error_message: &'a str,
    expires_at: Timestamp,
    created_at: Timestamp,
    status_filter: &'a str,
    date_from: Option<Timestamp>,
    date_to: Option<Timestamp>,
    include_sensitive: bool,
    fields_snapshot: &'a str,
}

fn seed_job<'a>(
    workspace_id: Uuid,
    asset_id: Uuid,
    requester_id: Uuid,
    project_id: Uuid,
    token: &'a str,
    file_name: &'a str,
    created_at: Timestamp,
) -> SeedJob<'a> {
    SeedJob {
        workspace_id,
        project_id: Some(project_id),
        asset_id,
        requester_id,
        format: "csv",
        status: "completed",
        download_token: Some(token),
        storage_path: "",
        file_name,
        file_size: 10,
        row_count: 1,
        error_message: "",
        expires_at: "2030-01-01T00:00:00Z".parse::<Timestamp>().expect("expiry timestamp"),
        created_at,
        status_filter: "",
        date_from: None,
        date_to: None,
        include_sensitive: false,
        fields_snapshot: "[]",
    }
}

async fn insert_seed_job(job: SeedJob<'_>) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let updated_at = job.created_at;
    let fields_snapshot: serde_json::Value =
        serde_json::from_str(job.fields_snapshot).expect("valid fields snapshot json");
    let SeedJob {
        workspace_id,
        project_id,
        asset_id,
        requester_id,
        format,
        status,
        download_token,
        storage_path,
        file_name,
        file_size,
        row_count,
        error_message,
        expires_at,
        created_at,
        status_filter,
        date_from,
        date_to,
        include_sensitive,
        fields_snapshot: _,
    } = job;
    db::query!(
        "INSERT INTO export_jobs
         (id, workspace_id, project_id, asset_id, requester_id, format, status, download_token, storage_path,
          file_name, file_size, row_count, error_message, expires_at, created_at, updated_at, status_filter,
          date_from, date_to, include_sensitive, fields_snapshot)
         VALUES ({id}, {workspace_id}, {project_id}, {asset_id}, {requester_id}, {format}, {status},
                 {download_token}, {storage_path}, {file_name}, {file_size}, {row_count}, {error_message},
                 {expires_at}, {created_at}, {updated_at}, {status_filter}, {date_from}, {date_to},
                 {include_sensitive}, {fields_snapshot})"
    )
    .insert()
    .await?;
    Ok(id)
}

async fn create_export_job(
    app: &Application,
    token: &str,
    asset_id: &str,
    body: serde_json::Value,
) -> serde_json::Value {
    let response = app
        .post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(token)
        .json(body)
        .await;
    response.assert_accepted();
    response.json()["job"].clone()
}

async fn download_job(app: &Application, token: &str, job: &serde_json::Value) -> laravel::testing::TestResponse {
    let download_token = job["download_token"]
        .as_str()
        .expect("download token present")
        .to_owned();
    app.get(format!("/api/v1/exports/download/{download_token}"))
        .token(token)
        .await
}

#[laravel::test]
async fn export_job_endpoints_require_a_bearer_token(app: Application) {
    let asset_id = laravel::str::uuid7();
    let job_id = laravel::str::uuid7();
    let token = "dl_missing_token";
    let cases: Vec<(&str, String)> = vec![
        ("GET", format!("/api/v1/assets/{asset_id}/exports")),
        ("POST", format!("/api/v1/assets/{asset_id}/exports")),
        ("GET", format!("/api/v1/assets/{asset_id}/exports/{job_id}")),
        ("GET", format!("/api/v1/exports/download/{token}")),
        ("GET", format!("/api/v1/assets/{asset_id}/submissions/export")),
    ];

    for (method, path) in cases {
        let response = match method {
            "GET" => app.get(&path).await,
            _ => app.post(&path).json(json!({})).await,
        };
        response
            .assert_unauthorized()
            .assert_json_path("code", "UNAUTHORIZED")
            .assert_json_path("message", "Unauthenticated.");
    }
}

#[laravel::test]
async fn export_job_create_validates_format_payload_and_falls_back_on_malformed_json(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);

    let created_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Export Create",
            "slug": "export-create",
            "initial_draft": {
                "fields": [
                    { "id": "f_head", "type": "heading", "label": "Section" },
                    { "id": "f_name", "type": "short", "label": "Name" }
                ]
            }
        }),
    )
    .await;
    let asset_id = created_page["asset"]["id"].as_str().expect("asset id").to_owned();
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");

    let default_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({})).await;
    assert_eq!(default_job["format"], "csv");
    assert_eq!(default_job["status"], "completed");
    assert_eq!(default_job["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(default_job["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(default_job["asset_id"], asset_id.as_str());
    assert_eq!(default_job["requester_id"], DEMO_ADMIN_ID);
    assert_eq!(default_job["row_count"], 0);
    assert!(default_job["file_size"].as_i64().expect("file size") > 0);
    assert!(default_job.get("fields_snapshot").is_none());
    assert!(default_job.get("include_sensitive").is_none());
    assert!(default_job.get("status_filter").is_none());
    assert!(default_job.get("date_from").is_none());
    assert!(default_job.get("date_to").is_none());

    let job_uuid = Uuid::parse_str(default_job["id"].as_str().expect("job id")).expect("job uuid");
    let simple_id = job_uuid.to_string().replace('-', "");
    let short_id = &simple_id[..8];
    let download_token = default_job["download_token"].as_str().expect("download token");
    assert!(download_token.starts_with("dl_"));
    assert_eq!(default_job["file_name"], format!("export-create-export-{short_id}.csv"));
    let created_at: Timestamp = default_job["created_at"]
        .as_str()
        .expect("created_at")
        .parse()
        .expect("valid created_at");
    let expires_at: Timestamp = default_job["expires_at"]
        .as_str()
        .expect("expires_at")
        .parse()
        .expect("valid expires_at");
    let delta_seconds = expires_at.as_second() - created_at.as_second();
    assert!(
        (86_390..=86_410).contains(&delta_seconds),
        "unexpected expiry delta {delta_seconds}"
    );
    let updated_at: Timestamp = default_job["updated_at"]
        .as_str()
        .expect("updated_at")
        .parse()
        .expect("valid updated_at");
    assert!(updated_at >= created_at);

    let include_sensitive: Option<bool> = db::query!("SELECT include_sensitive FROM export_jobs WHERE id = {job_uuid}")
        .scalar::<bool>()
        .await?;
    assert_eq!(include_sensitive, Some(true));
    let fields_snapshot: Option<String> =
        db::query!("SELECT fields_snapshot::text AS fields_snapshot FROM export_jobs WHERE id = {job_uuid}")
            .scalar::<String>()
            .await?;
    let fields: serde_json::Value =
        serde_json::from_str(&fields_snapshot.expect("fields snapshot")).expect("valid snapshot json");
    assert_eq!(fields.as_array().expect("fields array").len(), 1);
    assert_eq!(fields[0]["id"], "f_name");
    assert_eq!(fields[0]["label"], "Name");

    let empty_body = app
        .post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .body("")
        .await;
    empty_body.assert_accepted().assert_json_path("job.format", "csv");
    empty_body.assert_json_path("job.status", "completed");

    let malformed_body = app
        .post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{\"format\":\"pdf\",")
        .await;
    malformed_body
        .assert_accepted()
        .assert_json_path("job.format", "csv")
        .assert_json_path("job.status", "completed");
    let malformed_id =
        Uuid::parse_str(malformed_body.json()["job"]["id"].as_str().expect("malformed job id")).expect("uuid");
    let malformed_filter: Option<String> =
        db::query!("SELECT status_filter FROM export_jobs WHERE id = {malformed_id}")
            .scalar::<String>()
            .await?;
    assert_eq!(malformed_filter.as_deref(), Some(""));
    let malformed_from: Option<Timestamp> = db::query!("SELECT date_from FROM export_jobs WHERE id = {malformed_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    let malformed_to: Option<Timestamp> = db::query!("SELECT date_to FROM export_jobs WHERE id = {malformed_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    assert_eq!(malformed_from, None);
    assert_eq!(malformed_to, None);

    for format in ["", " CSV "] {
        let job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": format })).await;
        assert_eq!(job["format"], "csv");
        assert_eq!(job["status"], "completed");
    }
    let upper_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "XLSX" })).await;
    assert_eq!(upper_job["format"], "xlsx");
    assert_eq!(upper_job["status"], "completed");

    for format in ["docx", "json", "CSV2"] {
        app.post(format!("/api/v1/assets/{asset_id}/exports"))
            .token(DEMO_API_TOKEN)
            .json(json!({ "format": format }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "UNSUPPORTED_FORMAT")
            .assert_json_path("message", "unsupported export format");
    }

    let job_count_before: Option<i64> = db::query!("SELECT count(*) AS count FROM export_jobs")
        .scalar::<i64>()
        .await?;
    app.post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "format": "csv",
            "date_from": "2026-02-01T00:00:00Z",
            "date_to": "2026-01-01T00:00:00Z"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.date_to", |message: String| !message.is_empty());
    let job_count_after: Option<i64> = db::query!("SELECT count(*) AS count FROM export_jobs")
        .scalar::<i64>()
        .await?;
    assert_eq!(job_count_after, job_count_before);

    let camel_job = create_export_job(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({
            "format": "csv",
            "statusFilter": "approved",
            "dateFrom": "2026-01-01T00:00:00Z",
            "dateTo": "2026-12-31T23:59:59Z"
        }),
    )
    .await;
    let camel_id = Uuid::parse_str(camel_job["id"].as_str().expect("camel id")).expect("uuid");
    let camel_filter: Option<String> = db::query!("SELECT status_filter FROM export_jobs WHERE id = {camel_id}")
        .scalar::<String>()
        .await?;
    assert_eq!(camel_filter.as_deref(), Some("approved"));
    let camel_from: Option<Timestamp> = db::query!("SELECT date_from FROM export_jobs WHERE id = {camel_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    let camel_to: Option<Timestamp> = db::query!("SELECT date_to FROM export_jobs WHERE id = {camel_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    assert_eq!(
        camel_from,
        Some("2026-01-01T00:00:00Z".parse::<Timestamp>().expect("from"))
    );
    assert_eq!(camel_to, Some("2026-12-31T23:59:59Z".parse::<Timestamp>().expect("to")));

    let all_job = create_export_job(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({ "format": "csv", "status_filter": " ALL " }),
    )
    .await;
    let all_id = Uuid::parse_str(all_job["id"].as_str().expect("all id")).expect("uuid");
    let all_filter: Option<String> = db::query!("SELECT status_filter FROM export_jobs WHERE id = {all_id}")
        .scalar::<String>()
        .await?;
    assert_eq!(all_filter.as_deref(), Some(""));

    app.assert_database_has(
        "export_jobs",
        json!({
            "id": default_job["id"],
            "workspace_id": workspace_id.to_string(),
            "asset_id": asset_uuid.to_string(),
            "requester_id": admin_id.to_string(),
            "format": "csv",
            "status": "completed",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn export_job_filters_status_and_inclusive_dates(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Filter Export",
            "slug": "filter-export",
            "initial_draft": {
                "fields": [
                    { "id": "f_v", "type": "short", "label": "Value", "required": true }
                ]
            }
        }),
    )
    .await;
    let first = submit_public_page(&app, &slug, json!({ "f_v": "one" })).await;
    let second = submit_public_page(&app, &slug, json!({ "f_v": "two" })).await;
    let third = submit_public_page(&app, &slug, json!({ "f_v": "three" })).await;
    let first_id = Uuid::parse_str(first["submission_id"].as_str().expect("first id")).expect("uuid");
    let second_id = Uuid::parse_str(second["submission_id"].as_str().expect("second id")).expect("uuid");
    let third_id = Uuid::parse_str(third["submission_id"].as_str().expect("third id")).expect("uuid");
    let first_receipt = first["receipt_number"].as_str().expect("first receipt").to_owned();
    let second_receipt = second["receipt_number"].as_str().expect("second receipt").to_owned();
    let third_receipt = third["receipt_number"].as_str().expect("third receipt").to_owned();

    let t1: Timestamp = "2026-01-01T10:00:00Z".parse().expect("t1");
    let t2: Timestamp = "2026-01-02T10:00:00Z".parse().expect("t2");
    let t3: Timestamp = "2026-01-03T10:00:00Z".parse().expect("t3");
    db::query!("UPDATE submissions SET status = 'approved', created_at = {t1} WHERE id = {first_id}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET status = 'rejected', created_at = {t2} WHERE id = {second_id}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET status = 'pending', created_at = {t3} WHERE id = {third_id}")
        .update()
        .await?;

    let approved_job = create_export_job(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({ "format": "csv", "status_filter": "approved" }),
    )
    .await;
    assert_eq!(approved_job["row_count"], 1);
    let approved_rows = parse_csv(&download_job(&app, DEMO_API_TOKEN, &approved_job).await.text());
    assert_eq!(approved_rows.len(), 2);
    assert_eq!(approved_rows[1][0], first_receipt);
    assert_eq!(approved_rows[1][2], "approved");
    let approved_id = Uuid::parse_str(approved_job["id"].as_str().expect("approved id")).expect("uuid");
    let stored_filter: Option<String> = db::query!("SELECT status_filter FROM export_jobs WHERE id = {approved_id}")
        .scalar::<String>()
        .await?;
    assert_eq!(stored_filter.as_deref(), Some("approved"));

    for filter in ["all", "ALL", "", " "] {
        let job = create_export_job(
            &app,
            DEMO_API_TOKEN,
            &asset_id,
            json!({ "format": "csv", "status_filter": filter }),
        )
        .await;
        assert_eq!(job["row_count"], 3, "filter {filter:?} should include all");
    }

    let range_job = create_export_job(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({
            "format": "csv",
            "date_from": t2.to_string(),
            "date_to": t3.to_string()
        }),
    )
    .await;
    assert_eq!(range_job["row_count"], 2);
    let range_rows = parse_csv(&download_job(&app, DEMO_API_TOKEN, &range_job).await.text());
    assert_eq!(range_rows.len(), 3);
    let receipts: Vec<&str> = range_rows.iter().skip(1).map(|row| row[0].as_str()).collect();
    assert!(receipts.contains(&second_receipt.as_str()));
    assert!(receipts.contains(&third_receipt.as_str()));
    assert!(!receipts.contains(&first_receipt.as_str()));
    let range_id = Uuid::parse_str(range_job["id"].as_str().expect("range id")).expect("uuid");
    let stored_from: Option<Timestamp> = db::query!("SELECT date_from FROM export_jobs WHERE id = {range_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    let stored_to: Option<Timestamp> = db::query!("SELECT date_to FROM export_jobs WHERE id = {range_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    assert_eq!(stored_from, Some(t2));
    assert_eq!(stored_to, Some(t3));

    app.post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "format": "csv",
            "date_from": t3.to_string(),
            "date_to": t2.to_string()
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.date_to", |message: String| !message.is_empty());

    Ok(())
}

#[laravel::test]
async fn export_job_sensitive_redaction_depends_on_requester_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Sensitive Export",
            "slug": "sensitive-export",
            "initial_draft": {
                "fields": [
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
                    { "id": "f_formula", "type": "short", "label": "=Formula" }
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
            "f_email": "secret@example.test",
            "f_pin": "1234",
            "f_tags": ["c1", "c2"],
            "f_formula": "=SUM(A1)"
        }),
    )
    .await;

    let admin_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "csv" })).await;
    let admin_job_id = Uuid::parse_str(admin_job["id"].as_str().expect("admin job id")).expect("uuid");
    let admin_sensitive: Option<bool> =
        db::query!("SELECT include_sensitive FROM export_jobs WHERE id = {admin_job_id}")
            .scalar::<bool>()
            .await?;
    assert_eq!(admin_sensitive, Some(true));
    let admin_snapshot_text: Option<String> =
        db::query!("SELECT fields_snapshot::text AS fields_snapshot FROM export_jobs WHERE id = {admin_job_id}")
            .scalar::<String>()
            .await?;
    let admin_snapshot: serde_json::Value =
        serde_json::from_str(&admin_snapshot_text.expect("snapshot")).expect("valid json");
    let field_ids: Vec<&str> = admin_snapshot
        .as_array()
        .expect("snapshot array")
        .iter()
        .map(|field| field["id"].as_str().expect("field id"))
        .collect();
    assert_eq!(field_ids, vec!["f_name", "f_email", "f_pin", "f_tags", "f_formula"]);

    let admin_download = download_job(&app, DEMO_API_TOKEN, &admin_job).await;
    let admin_rows = parse_csv(&admin_download.text());
    assert_eq!(
        admin_rows[0],
        vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "Name".to_owned(),
            "Email".to_owned(),
            "PIN".to_owned(),
            "Tags".to_owned(),
            "'=Formula".to_owned(),
        ]
    );
    assert_eq!(admin_rows[1][3], "Alice");
    assert_eq!(admin_rows[1][4], "secret@example.test");
    assert_eq!(admin_rows[1][5], "");
    assert_eq!(admin_rows[1][6], "c1, c2");
    assert_eq!(admin_rows[1][7], "'=SUM(A1)");

    create_role(
        workspace_id,
        "export_no_sensitive",
        "Export No Sensitive",
        &["responses", "export"],
    )
    .await?;
    create_role(
        workspace_id,
        "export_with_sensitive",
        "Export With Sensitive",
        &["responses", "export", "sensitive"],
    )
    .await?;
    let no_sensitive = create_member(
        workspace_id,
        "export.no.sensitive@nuralink.test",
        "Export No Sensitive",
        "export_no_sensitive",
        &[prodi],
    )
    .await?;
    let with_sensitive = create_member(
        workspace_id,
        "export.with.sensitive@nuralink.test",
        "Export With Sensitive",
        "export_with_sensitive",
        &[prodi],
    )
    .await?;
    create_api_token(no_sensitive.user.id, workspace_id, "export-no-sensitive-token").await?;
    create_api_token(with_sensitive.user.id, workspace_id, "export-with-sensitive-token").await?;

    let restricted_job = create_export_job(
        &app,
        "export-no-sensitive-token",
        &asset_id,
        json!({ "format": "csv", "include_sensitive": true }),
    )
    .await;
    let restricted_job_id = Uuid::parse_str(restricted_job["id"].as_str().expect("restricted id")).expect("uuid");
    let restricted_sensitive: Option<bool> =
        db::query!("SELECT include_sensitive FROM export_jobs WHERE id = {restricted_job_id}")
            .scalar::<bool>()
            .await?;
    assert_eq!(restricted_sensitive, Some(false));
    let restricted_download = download_job(&app, "export-no-sensitive-token", &restricted_job).await;
    let restricted_text = restricted_download.text();
    assert!(!restricted_text.contains("secret@example.test"));
    let restricted_rows = parse_csv(&restricted_text);
    assert_eq!(restricted_rows[1][4], "");
    assert_eq!(restricted_rows[1][5], "");
    assert_eq!(restricted_rows[1][6], "c1, c2");
    assert_eq!(restricted_rows[1][7], "'=SUM(A1)");

    download_job(&app, "export-no-sensitive-token", &admin_job)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let admin_downloading_restricted = download_job(&app, DEMO_API_TOKEN, &restricted_job).await;
    admin_downloading_restricted.assert_ok();
    let admin_restricted_rows = parse_csv(&admin_downloading_restricted.text());
    assert_eq!(admin_restricted_rows[1][4], "");

    let entitled_job = create_export_job(
        &app,
        "export-with-sensitive-token",
        &asset_id,
        json!({ "format": "csv" }),
    )
    .await;
    let entitled_job_id = Uuid::parse_str(entitled_job["id"].as_str().expect("entitled id")).expect("uuid");
    let entitled_sensitive: Option<bool> =
        db::query!("SELECT include_sensitive FROM export_jobs WHERE id = {entitled_job_id}")
            .scalar::<bool>()
            .await?;
    assert_eq!(entitled_sensitive, Some(true));
    let entitled_download = download_job(&app, "export-with-sensitive-token", &entitled_job).await;
    entitled_download.assert_ok();
    assert!(entitled_download.text().contains("secret@example.test"));
    download_job(&app, "export-with-sensitive-token", &admin_job)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn export_job_uses_published_snapshot_honors_export_veto_and_draft_fallback(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Published Snapshot",
            "slug": "published-snapshot",
            "initial_draft": {
                "fields": [
                    { "id": "f_head", "type": "heading", "label": "Section" },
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
                { "id": "f_head", "type": "heading", "label": "Section" },
                { "id": "f_name", "type": "short", "label": "Draft Name", "required": true }
            ]
        }))
        .await
        .assert_ok();

    let published_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "csv" })).await;
    let published_rows = parse_csv(&download_job(&app, DEMO_API_TOKEN, &published_job).await.text());
    assert_eq!(published_rows[0][3], "Published Name");
    assert_eq!(published_rows[1][3], "Alice");
    let published_job_id = Uuid::parse_str(published_job["id"].as_str().expect("published id")).expect("uuid");
    let snapshot_text: Option<String> =
        db::query!("SELECT fields_snapshot::text AS fields_snapshot FROM export_jobs WHERE id = {published_job_id}")
            .scalar::<String>()
            .await?;
    let snapshot: serde_json::Value =
        serde_json::from_str(&snapshot_text.expect("snapshot")).expect("valid snapshot json");
    assert_eq!(snapshot.as_array().expect("snapshot array").len(), 1);
    assert_eq!(snapshot[0]["label"], "Published Name");

    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");
    let settings_text: Option<String> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_uuid} AND status = 'active'
         ORDER BY version DESC
         LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let mut settings: serde_json::Value =
        serde_json::from_str(&settings_text.expect("settings snapshot")).expect("valid settings json");
    settings["report"] = json!({ "enabled": true, "allow_export": false });
    db::query!(
        "UPDATE asset_published_versions SET settings_snapshot = {settings}
         WHERE asset_id = {asset_uuid} AND status = 'active'"
    )
    .update()
    .await?;

    for format in ["pdf", "csv", "xlsx"] {
        app.post(format!("/api/v1/assets/{asset_id}/exports"))
            .token(DEMO_API_TOKEN)
            .json(json!({ "format": format }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "EXPORT_DISABLED");
    }

    let zip_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "zip" })).await;
    assert_eq!(zip_job["format"], "zip");
    assert_eq!(zip_job["status"], "completed");
    assert_eq!(zip_job["row_count"], 1);
    assert!(zip_job["file_size"].as_i64().expect("zip size") > 0);
    assert!(zip_job.get("error_message").is_none());
    let zip_download = download_job(&app, DEMO_API_TOKEN, &zip_job).await;
    zip_download
        .assert_ok()
        .assert_header("content-type", "application/zip");
    let zip_entries = zip_stored_entries(zip_download.bytes());
    let zip_manifest: serde_json::Value =
        serde_json::from_slice(&zip_entries["manifest.json"]).expect("valid zip manifest");
    assert_eq!(zip_manifest["asset_title"], "Published Snapshot");
    assert_eq!(zip_manifest["row_count"], 1);
    assert_eq!(zip_manifest["fields"][0]["label"], "Published Name");

    app.post(format!("/api/v1/pages/{asset_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    let inactive_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "csv" })).await;
    assert_eq!(inactive_job["status"], "completed");
    let inactive_rows = parse_csv(&download_job(&app, DEMO_API_TOKEN, &inactive_job).await.text());
    assert_eq!(inactive_rows[0][3], "Draft Name");
    assert_eq!(inactive_rows[1][3], "Alice");

    Ok(())
}

#[laravel::test]
async fn export_jobs_generate_valid_csv_xlsx_and_pdf_files_and_working_zip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Format: Test/One?*[A]",
            "slug": "format-test",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true },
                    { "id": "f_q", "type": "short", "label": "Q&A" }
                ]
            }
        }),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Alice", "f_q": "A<B" })).await;
    submit_public_page(&app, &slug, json!({ "f_name": "Bob" })).await;

    let csv_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": " CSV " })).await;
    assert_eq!(csv_job["format"], "csv");
    assert_eq!(csv_job["status"], "completed");
    assert_eq!(csv_job["row_count"], 2);
    let csv_simple = csv_job["id"].as_str().expect("csv id").replace('-', "");
    assert_eq!(
        csv_job["file_name"],
        format!("format-test-export-{}.csv", &csv_simple[..8])
    );
    let csv_download = download_job(&app, DEMO_API_TOKEN, &csv_job).await;
    csv_download
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header_contains("cache-control", "private")
        .assert_header_contains("cache-control", "no-store")
        .assert_header("x-content-type-options", "nosniff");
    let csv_rows = parse_csv(&csv_download.text());
    assert_eq!(csv_rows.len(), 3);
    assert_eq!(
        csv_rows[0],
        vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "Name".to_owned(),
            "Q&A".to_owned(),
        ]
    );

    let xlsx_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "XLSX" })).await;
    assert_eq!(xlsx_job["format"], "xlsx");
    assert_eq!(xlsx_job["status"], "completed");
    assert_eq!(xlsx_job["row_count"], 2);
    assert!(xlsx_job["file_size"].as_i64().expect("xlsx size") > 0);
    let xlsx_simple = xlsx_job["id"].as_str().expect("xlsx id").replace('-', "");
    let xlsx_file_name = format!("format-test-export-{}.xlsx", &xlsx_simple[..8]);
    assert_eq!(xlsx_job["file_name"], xlsx_file_name.as_str());
    assert!(
        xlsx_job["download_token"]
            .as_str()
            .expect("xlsx token")
            .starts_with("dl_")
    );
    let xlsx_download = download_job(&app, DEMO_API_TOKEN, &xlsx_job).await;
    xlsx_download
        .assert_ok()
        .assert_header(
            "content-type",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        )
        .assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{xlsx_file_name}\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("cache-control", "no-store");
    let xlsx_text = xlsx_download.text();
    assert!(xlsx_text.as_bytes().starts_with(&[0x50, 0x4B, 0x03, 0x04]));
    for part in [
        "[Content_Types].xml",
        "_rels/.rels",
        "xl/workbook.xml",
        "xl/_rels/workbook.xml.rels",
        "xl/worksheets/sheet1.xml",
        "xl/worksheets/sheet2.xml",
    ] {
        assert!(xlsx_text.contains(part), "xlsx archive missing {part}");
    }
    assert!(xlsx_text.contains("name=\"Format  Test One  (A)\""));
    assert!(xlsx_text.contains("Q&amp;A"));
    assert!(xlsx_text.contains("A&lt;B"));
    assert!(xlsx_text.contains("Report context"));

    let pdf_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "pdf" })).await;
    assert_eq!(pdf_job["format"], "pdf");
    assert_eq!(pdf_job["status"], "completed");
    assert_eq!(pdf_job["row_count"], 2);
    assert!(pdf_job["file_size"].as_i64().expect("pdf size") > 0);
    let pdf_simple = pdf_job["id"].as_str().expect("pdf id").replace('-', "");
    let pdf_file_name = format!("format-test-export-{}.pdf", &pdf_simple[..8]);
    assert_eq!(pdf_job["file_name"], pdf_file_name.as_str());
    let pdf_download = download_job(&app, DEMO_API_TOKEN, &pdf_job).await;
    pdf_download
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{pdf_file_name}\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("cache-control", "no-store");
    let pdf_text = pdf_download.text();
    assert!(pdf_text.starts_with("%PDF-1.4"));
    assert!(pdf_text.contains("%%EOF"));
    assert!(pdf_text.contains("Page 1 of 1"));
    assert!(pdf_text.contains("Format: Test/One?*[A]"));
    assert!(pdf_text.contains("Format: PDF"));

    let zip_from_expected: Timestamp = "2026-01-01T00:00:00Z".parse().expect("zip date_from");
    let zip_to_expected: Timestamp = "2026-12-31T00:00:00Z".parse().expect("zip date_to");
    let zip_job = create_export_job(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({
            "format": "ZIP",
            "status_filter": "approved",
            "date_from": "2026-01-01T00:00:00Z",
            "date_to": "2026-12-31T00:00:00Z"
        }),
    )
    .await;
    assert_eq!(zip_job["format"], "zip");
    assert_eq!(zip_job["status"], "completed");
    assert_eq!(zip_job["row_count"], 0);
    assert!(zip_job.get("error_message").is_none());
    assert!(zip_job["file_size"].as_i64().expect("zip size") > 0);
    assert!(zip_job["file_name"].as_str().expect("zip file").ends_with(".zip"));
    assert!(
        zip_job["download_token"]
            .as_str()
            .expect("zip token")
            .starts_with("dl_")
    );
    let zip_id = Uuid::parse_str(zip_job["id"].as_str().expect("zip id")).expect("uuid");
    let zip_filter: Option<String> = db::query!("SELECT status_filter FROM export_jobs WHERE id = {zip_id}")
        .scalar::<String>()
        .await?;
    assert_eq!(zip_filter.as_deref(), Some("approved"));
    let zip_from: Option<Timestamp> = db::query!("SELECT date_from FROM export_jobs WHERE id = {zip_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    let zip_to: Option<Timestamp> = db::query!("SELECT date_to FROM export_jobs WHERE id = {zip_id}")
        .scalar::<Option<Timestamp>>()
        .await?
        .flatten();
    assert_eq!(zip_from, Some(zip_from_expected));
    assert_eq!(zip_to, Some(zip_to_expected));

    let zip_simple = zip_id.to_string().replace('-', "");
    let zip_file_name = format!("format-test-export-{}.zip", &zip_simple[..8]);
    assert_eq!(zip_job["file_name"], zip_file_name.as_str());
    let zip_download = download_job(&app, DEMO_API_TOKEN, &zip_job).await;
    zip_download
        .assert_ok()
        .assert_header("content-type", "application/zip")
        .assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{zip_file_name}\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("cache-control", "no-store");
    let zip_entries = zip_stored_entries(zip_download.bytes());
    for entry in ["manifest.json", "submissions.csv", "submissions.json", "README.txt"] {
        assert!(zip_entries.contains_key(entry), "zip archive missing {entry}");
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&zip_entries["manifest.json"]).expect("valid manifest json");
    assert_eq!(manifest["schema_version"], 1);
    assert_eq!(manifest["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(manifest["asset_id"], asset_id.as_str());
    assert_eq!(manifest["asset_title"], "Format: Test/One?*[A]");
    assert_eq!(manifest["asset_slug"], "format-test");
    assert_eq!(manifest["format"], "zip");
    assert_eq!(manifest["include_sensitive"], true);
    assert_eq!(manifest["status_filter"], "approved");
    assert_eq!(
        manifest["date_from"]
            .as_str()
            .expect("manifest date_from")
            .parse::<Timestamp>()
            .expect("valid date_from"),
        zip_from_expected
    );
    assert_eq!(
        manifest["date_to"]
            .as_str()
            .expect("manifest date_to")
            .parse::<Timestamp>()
            .expect("valid date_to"),
        zip_to_expected
    );
    assert!(
        manifest["generated_at"]
            .as_str()
            .expect("manifest generated_at")
            .parse::<Timestamp>()
            .is_ok()
    );
    assert_eq!(manifest["row_count"], 0);
    let manifest_fields = manifest["fields"].as_array().expect("manifest fields");
    assert_eq!(manifest_fields.len(), 2);
    assert_eq!(
        manifest_fields[0],
        json!({ "id": "f_name", "label": "Name", "type": "short" })
    );
    assert_eq!(
        manifest_fields[1],
        json!({ "id": "f_q", "label": "Q&A", "type": "short" })
    );

    let zip_csv_rows = parse_csv(&String::from_utf8(zip_entries["submissions.csv"].clone()).expect("zip csv utf8"));
    assert_eq!(
        zip_csv_rows,
        vec![vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "Name".to_owned(),
            "Q&A".to_owned(),
        ]]
    );
    let zip_json: serde_json::Value =
        serde_json::from_slice(&zip_entries["submissions.json"]).expect("valid submissions json");
    assert_eq!(zip_json, json!([]));
    let zip_readme = String::from_utf8(zip_entries["README.txt"].clone()).expect("zip readme utf8");
    assert!(zip_readme.contains("manifest.json"));
    assert!(zip_readme.contains("submissions.csv"));
    assert!(zip_readme.contains("submissions.json"));
    assert!(zip_readme.contains("Lampiran"));

    Ok(())
}

#[laravel::test]
async fn export_job_list_returns_latest_20_and_isolates_assets_and_workspaces(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let first_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "History One", "slug": "history-one" }),
    )
    .await;
    let first_asset = first_page["asset"]["id"].as_str().expect("first asset").to_owned();
    let first_asset_uuid = Uuid::parse_str(&first_asset).expect("uuid");
    let second_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "History Two", "slug": "history-two" }),
    )
    .await;
    let second_asset = second_page["asset"]["id"].as_str().expect("second asset").to_owned();
    let second_asset_uuid = Uuid::parse_str(&second_asset).expect("uuid");

    let mut inserted_ids = Vec::new();
    for minute in 0..=20 {
        let created_at: Timestamp = format!("2026-06-01T00:{minute:02}:00Z")
            .parse()
            .expect("history timestamp");
        let token = format!("dl_hist_{minute}");
        let file_name = format!("history-{minute}.csv");
        let mut job = seed_job(
            workspace_id,
            first_asset_uuid,
            admin_id,
            prodi,
            &token,
            &file_name,
            created_at,
        );
        job.format = "csv";
        job.status = "completed";
        job.file_size = 100 + i64::from(minute);
        job.row_count = minute;
        job.fields_snapshot = "[]";
        let id = insert_seed_job(job).await?;
        inserted_ids.push(id);
    }
    let second_created: Timestamp = "2026-06-01T01:00:00Z".parse().expect("second timestamp");
    let second_id = insert_seed_job(seed_job(
        workspace_id,
        second_asset_uuid,
        admin_id,
        prodi,
        "dl_hist_other_asset",
        "other-asset.csv",
        second_created,
    ))
    .await?;

    let list = app
        .get(format!("/api/v1/assets/{first_asset}/exports"))
        .token(DEMO_API_TOKEN)
        .await;
    list.assert_ok().assert_json_count_at("jobs", 20);
    let list_json = list.json();
    let jobs = list_json["jobs"].as_array().expect("jobs array");
    assert_eq!(jobs.len(), 20);
    assert_eq!(jobs[0]["id"], inserted_ids[20].to_string());
    assert_eq!(jobs[0]["row_count"], 20);
    assert_eq!(jobs[0]["file_size"], 120);
    assert_eq!(jobs[0]["format"], "csv");
    assert_eq!(jobs[0]["status"], "completed");
    assert_eq!(jobs[19]["id"], inserted_ids[1].to_string());
    assert!(jobs.iter().all(|job| job["id"] != inserted_ids[0].to_string()));
    assert!(jobs.iter().all(|job| job["asset_id"] == first_asset.as_str()));
    assert!(jobs.iter().all(|job| job["id"] != second_id.to_string()));

    let second_list = app
        .get(format!("/api/v1/assets/{second_asset}/exports"))
        .token(DEMO_API_TOKEN)
        .await;
    second_list
        .assert_ok()
        .assert_json_count_at("jobs", 1)
        .assert_json_path("jobs.0.id", second_id.to_string().as_str());
    assert_eq!(second_list.json()["jobs"][0]["asset_id"], second_asset.as_str());

    let detail = app
        .get(format!("/api/v1/assets/{first_asset}/exports/{}", inserted_ids[20]))
        .token(DEMO_API_TOKEN)
        .await;
    detail
        .assert_ok()
        .assert_json_path("job.id", inserted_ids[20].to_string().as_str())
        .assert_json_path("job.asset_id", first_asset.as_str())
        .assert_json_path("job.row_count", 20);

    let missing_job = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{first_asset}/exports/{missing_job}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{second_asset}/exports/{}", inserted_ids[20]))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/not-a-uuid/exports/{}", inserted_ids[20]))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.get(format!("/api/v1/assets/{first_asset}/exports/not-a-uuid"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing_asset = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{missing_asset}/exports"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/assets/not-a-uuid/exports")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let other_workspace = create_workspace("Other History", "other-history").await?;
    let other_admin = create_member(
        other_workspace,
        "history.other@nuralink.test",
        "Other History",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-history-token").await?;
    app.get(format!("/api/v1/assets/{first_asset}/exports"))
        .token("other-history-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{first_asset}/exports/{}", inserted_ids[20]))
        .token("other-history-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let other_page = create_page_api(
        &app,
        "other-history-token",
        json!({ "title": "Other History Page", "slug": "other-history-page" }),
    )
    .await;
    let other_asset = other_page["asset"]["id"].as_str().expect("other asset").to_owned();
    app.get(format!("/api/v1/assets/{other_asset}/exports"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn export_download_headers_expiry_and_access_rules(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Download Rules",
            "slug": "download-rules",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Alice" })).await;
    let admin_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "csv" })).await;
    let admin_token = admin_job["download_token"].as_str().expect("download token").to_owned();
    let admin_job_id = Uuid::parse_str(admin_job["id"].as_str().expect("admin job id")).expect("uuid");
    let file_size = admin_job["file_size"].as_i64().expect("file size");
    let file_name = admin_job["file_name"].as_str().expect("file name").to_owned();

    app.get(format!("/api/v1/exports/download/{admin_token}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.get("/api/v1/exports/download/dl_missing")
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.get("/api/v1/exports/download/%20")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_TOKEN");

    let download = app
        .get(format!("/api/v1/exports/download/{admin_token}"))
        .token(DEMO_API_TOKEN)
        .await;
    download
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header("content-disposition", &format!("attachment; filename=\"{file_name}\""))
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("cache-control", "private")
        .assert_header_contains("cache-control", "no-store")
        .assert_header("content-length", file_size.to_string().as_str());
    assert!(
        download
            .text()
            .starts_with("Receipt Number,Submission Date,Status,Name\n")
    );

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "download-editor-token").await?;
    app.get(format!("/api/v1/exports/download/{admin_token}"))
        .token("download-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(
        workspace_id,
        "download_responses_only",
        "Download Responses Only",
        &["responses"],
    )
    .await?;
    create_role(
        workspace_id,
        "download_export_only",
        "Download Export Only",
        &["export"],
    )
    .await?;
    create_role(workspace_id, "download_both", "Download Both", &["responses", "export"]).await?;
    let responses_only = create_member(
        workspace_id,
        "download.responses@nuralink.test",
        "Download Responses",
        "download_responses_only",
        &[prodi],
    )
    .await?;
    let export_only = create_member(
        workspace_id,
        "download.export@nuralink.test",
        "Download Export",
        "download_export_only",
        &[prodi],
    )
    .await?;
    let both = create_member(
        workspace_id,
        "download.both@nuralink.test",
        "Download Both",
        "download_both",
        &[prodi],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "download-responses-token").await?;
    create_api_token(export_only.user.id, workspace_id, "download-export-token").await?;
    create_api_token(both.user.id, workspace_id, "download-both-token").await?;

    for token in ["download-responses-token", "download-export-token"] {
        app.get(format!("/api/v1/exports/download/{admin_token}"))
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    app.get(format!("/api/v1/exports/download/{admin_token}"))
        .token("download-both-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let own_job = create_export_job(&app, "download-both-token", &asset_id, json!({ "format": "csv" })).await;
    let own_job_id = Uuid::parse_str(own_job["id"].as_str().expect("own job id")).expect("uuid");
    let own_sensitive: Option<bool> = db::query!("SELECT include_sensitive FROM export_jobs WHERE id = {own_job_id}")
        .scalar::<bool>()
        .await?;
    assert_eq!(own_sensitive, Some(false));
    download_job(&app, "download-both-token", &own_job).await.assert_ok();
    download_job(&app, DEMO_API_TOKEN, &own_job).await.assert_ok();

    let foreign_project = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Foreign Project Download",
            "slug": "foreign-project-download",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    let foreign_job = create_export_job(&app, DEMO_API_TOKEN, &foreign_project.0, json!({ "format": "csv" })).await;
    download_job(&app, "download-both-token", &foreign_job)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let other_workspace = create_workspace("Other Download", "other-download").await?;
    let other_admin = create_member(
        other_workspace,
        "download.other@nuralink.test",
        "Other Download",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-download-token").await?;
    app.get(format!("/api/v1/exports/download/{admin_token}"))
        .token("other-download-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let zip_job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "zip" })).await;
    assert_eq!(zip_job["status"], "completed");
    download_job(&app, DEMO_API_TOKEN, &zip_job)
        .await
        .assert_ok()
        .assert_header("content-type", "application/zip");

    db::query!("UPDATE export_jobs SET expires_at = now() - interval '1 hour' WHERE id = {admin_job_id}")
        .update()
        .await?;
    app.get(format!("/api/v1/exports/download/{admin_token}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(410)
        .assert_json_path("code", "TOKEN_EXPIRED");

    Ok(())
}

#[laravel::test]
async fn export_job_permissions_project_scope_and_asset_isolation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let prodi_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Scope Prodi", "slug": "scope-prodi" }),
    )
    .await;
    let prodi_asset = prodi_page["asset"]["id"].as_str().expect("prodi asset").to_owned();
    let foreign_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Scope Foreign",
            "slug": "scope-foreign"
        }),
    )
    .await;
    let foreign_asset = foreign_page["asset"]["id"].as_str().expect("foreign asset").to_owned();

    let admin_job = create_export_job(&app, DEMO_API_TOKEN, &prodi_asset, json!({ "format": "csv" })).await;
    let admin_job_id = admin_job["id"].as_str().expect("admin job id").to_owned();
    let foreign_job = create_export_job(&app, DEMO_API_TOKEN, &foreign_asset, json!({ "format": "csv" })).await;
    let foreign_job_id = foreign_job["id"].as_str().expect("foreign job id").to_owned();

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "scope-editor-token").await?;
    for path in [
        format!("/api/v1/assets/{prodi_asset}/exports"),
        format!("/api/v1/assets/{prodi_asset}/exports/{admin_job_id}"),
        format!("/api/v1/assets/{prodi_asset}/submissions/export"),
    ] {
        app.get(&path)
            .token("scope-editor-token")
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }
    app.post(format!("/api/v1/assets/{prodi_asset}/exports"))
        .token("scope-editor-token")
        .json(json!({ "format": "csv" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "scope_responses", "Scope Responses", &["responses"]).await?;
    create_role(workspace_id, "scope_export", "Scope Export", &["export"]).await?;
    create_role(workspace_id, "scope_both", "Scope Both", &["responses", "export"]).await?;
    create_role(workspace_id, "scope_none", "Scope None", &[]).await?;
    let responses_member = create_member(
        workspace_id,
        "scope.responses@nuralink.test",
        "Scope Responses",
        "scope_responses",
        &[prodi],
    )
    .await?;
    let export_member = create_member(
        workspace_id,
        "scope.export@nuralink.test",
        "Scope Export",
        "scope_export",
        &[prodi],
    )
    .await?;
    let both_member = create_member(
        workspace_id,
        "scope.both@nuralink.test",
        "Scope Both",
        "scope_both",
        &[prodi],
    )
    .await?;
    let none_member = create_member(
        workspace_id,
        "scope.none@nuralink.test",
        "Scope None",
        "scope_none",
        &[prodi],
    )
    .await?;
    create_api_token(responses_member.user.id, workspace_id, "scope-responses-token").await?;
    create_api_token(export_member.user.id, workspace_id, "scope-export-token").await?;
    create_api_token(both_member.user.id, workspace_id, "scope-both-token").await?;
    create_api_token(none_member.user.id, workspace_id, "scope-none-token").await?;

    for token in ["scope-responses-token", "scope-export-token", "scope-none-token"] {
        app.post(format!("/api/v1/assets/{prodi_asset}/exports"))
            .token(token)
            .json(json!({ "format": "csv" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
        app.get(format!("/api/v1/assets/{prodi_asset}/exports"))
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
        app.get(format!("/api/v1/assets/{prodi_asset}/exports/{admin_job_id}"))
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    let allowed_job = create_export_job(&app, "scope-both-token", &prodi_asset, json!({ "format": "csv" })).await;
    assert_eq!(allowed_job["status"], "completed");
    app.get(format!("/api/v1/assets/{prodi_asset}/exports"))
        .token("scope-both-token")
        .await
        .assert_ok()
        .assert_json_path("jobs.0.id", allowed_job["id"].as_str().expect("allowed id"));
    app.get(format!(
        "/api/v1/assets/{prodi_asset}/exports/{}",
        allowed_job["id"].as_str().expect("allowed id")
    ))
    .token("scope-both-token")
    .await
    .assert_ok()
    .assert_json_path("job.id", allowed_job["id"].as_str().expect("allowed id"));

    app.post(format!("/api/v1/assets/{foreign_asset}/exports"))
        .token("scope-both-token")
        .json(json!({ "format": "csv" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{foreign_asset}/exports"))
        .token("scope-both-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{foreign_asset}/exports/{foreign_job_id}"))
        .token("scope-both-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{foreign_asset}/submissions/export"))
        .token("scope-both-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let missing_asset = laravel::str::uuid7();
    app.post(format!("/api/v1/assets/{missing_asset}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{missing_asset}/exports"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{missing_asset}/exports/{admin_job_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post("/api/v1/assets/not-a-uuid/exports")
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let other_workspace = create_workspace("Other Scope", "other-scope").await?;
    let other_admin = create_member(
        other_workspace,
        "scope.other@nuralink.test",
        "Other Scope",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-scope-token").await?;
    let other_page = create_page_api(
        &app,
        "other-scope-token",
        json!({ "title": "Other Scope Page", "slug": "other-scope-page" }),
    )
    .await;
    let other_asset = other_page["asset"]["id"].as_str().expect("other asset").to_owned();

    app.post(format!("/api/v1/assets/{prodi_asset}/exports"))
        .token("other-scope-token")
        .json(json!({ "format": "csv" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{prodi_asset}/exports"))
        .token("other-scope-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{prodi_asset}/exports/{admin_job_id}"))
        .token("other-scope-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post(format!("/api/v1/assets/{other_asset}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn export_jobs_and_direct_export_fail_when_report_is_too_large(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, _slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Too Large",
            "slug": "too-large",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name" }
                ]
            }
        }),
    )
    .await;
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");

    db::query!(
        "INSERT INTO submissions
         (id, workspace_id, project_id, asset_id, version, status, review_stage, review_revision, review_reason,
          receipt_number, idempotency_key, fingerprint, unique_key_value, answers, client_ip, user_agent,
          ticket_token, is_sample, created_at, updated_at)
         SELECT ('01900000-0000-7000-8000-' || lpad(g::text, 12, '0'))::uuid,
                {workspace_id}, {prodi}, {asset_uuid}, 1, 'pending', 'received', 1, '',
                'RC-ROW-' || g::text, NULL, '', NULL,
                jsonb_build_object('f_name', jsonb_build_object(
                    'field_id', 'f_name', 'type', 'short', 'label', 'Name', 'value', 'x',
                    'pin_protected', false, 'sensitive', false
                )),
                '', '', NULL, false, now(), now()
         FROM generate_series(1, 10001) AS g"
    )
    .insert()
    .await?;

    let job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "csv" })).await;
    assert_eq!(job["format"], "csv");
    assert_eq!(job["status"], "failed");
    assert_eq!(job["error_message"], "export too large");
    assert_eq!(job["row_count"], 0);
    assert_eq!(job["file_size"], 0);

    app.get(format!("/api/v1/assets/{asset_id}/submissions/export?format=json"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "EXPORT_TOO_LARGE")
        .assert_json_path("message", "export too large");

    app.get(format!("/api/v1/assets/{asset_id}/submissions/export?format=csv"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "EXPORT_TOO_LARGE");

    Ok(())
}

#[laravel::test]
async fn export_admission_rejects_when_requester_has_64_pending_jobs(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Queue Requester", "slug": "queue-requester" }),
    )
    .await;
    let asset_id = page["asset"]["id"].as_str().expect("asset id").to_owned();
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");
    let created_at: Timestamp = "2026-06-01T00:00:00Z".parse().expect("timestamp");

    for index in 0..63 {
        let token = format!("dl_pending_req_{index}");
        let file_name = format!("pending-{index}.csv");
        let mut job = seed_job(
            workspace_id,
            asset_uuid,
            admin_id,
            prodi,
            &token,
            &file_name,
            created_at,
        );
        job.status = "queued";
        job.file_size = 0;
        job.row_count = 0;
        insert_seed_job(job).await?;
    }

    let admitted = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "csv" })).await;
    assert_eq!(admitted["status"], "completed");

    let extra_token = "dl_pending_req_extra";
    let mut extra = seed_job(
        workspace_id,
        asset_uuid,
        admin_id,
        prodi,
        extra_token,
        "pending-extra.csv",
        created_at,
    );
    extra.status = "queued";
    extra.file_size = 0;
    extra.row_count = 0;
    insert_seed_job(extra).await?;

    app.post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "EXPORT_QUEUE_FULL");

    let queued_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM export_jobs
         WHERE workspace_id = {workspace_id} AND requester_id = {admin_id} AND status IN ('queued', 'processing')"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(queued_count, Some(64));

    Ok(())
}

#[laravel::test]
async fn export_admission_rejects_when_workspace_has_128_pending_jobs(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Queue Workspace", "slug": "queue-workspace" }),
    )
    .await;
    let asset_id = page["asset"]["id"].as_str().expect("asset id").to_owned();
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");
    let created_at: Timestamp = "2026-06-01T00:00:00Z".parse().expect("timestamp");

    for index in 0..127 {
        let token = format!("dl_pending_ws_{index}");
        let file_name = format!("pending-ws-{index}.csv");
        let mut job = seed_job(
            workspace_id,
            asset_uuid,
            editor_id,
            prodi,
            &token,
            &file_name,
            created_at,
        );
        job.status = "queued";
        job.file_size = 0;
        job.row_count = 0;
        insert_seed_job(job).await?;
    }

    let admitted = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "csv" })).await;
    assert_eq!(admitted["status"], "completed");

    let extra_token = "dl_pending_ws_extra";
    let mut extra = seed_job(
        workspace_id,
        asset_uuid,
        editor_id,
        prodi,
        extra_token,
        "pending-ws-extra.csv",
        created_at,
    );
    extra.status = "queued";
    extra.file_size = 0;
    extra.row_count = 0;
    insert_seed_job(extra).await?;

    app.post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "EXPORT_QUEUE_FULL");

    let workspace_queued: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM export_jobs
         WHERE workspace_id = {workspace_id} AND status IN ('queued', 'processing')"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(workspace_queued, Some(128));
    let admin_queued: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM export_jobs
         WHERE workspace_id = {workspace_id} AND requester_id = {admin_id} AND status IN ('queued', 'processing')"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(admin_queued, Some(0));

    Ok(())
}

fn app_with_database_queue() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

#[laravel::test(app = app_with_database_queue)]
async fn export_job_is_queued_on_database_connection_and_processed_by_job(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Async Zip Export",
            "slug": "async-zip-export",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Alice" })).await;

    let job = create_export_job(&app, DEMO_API_TOKEN, &asset_id, json!({ "format": "zip" })).await;
    assert_eq!(job["format"], "zip");
    assert_eq!(job["status"], "queued");
    assert_eq!(job["file_size"], 0);
    assert_eq!(job["row_count"], 0);
    assert!(job.get("error_message").is_none());
    let job_id = Uuid::parse_str(job["id"].as_str().expect("job id")).expect("uuid");

    app.get(format!("/api/v1/assets/{asset_id}/exports/{job_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("job.status", "queued");
    app.get(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("jobs.0.status", "queued");

    let queued_count: Option<i64> = db::query!("SELECT count(*) AS count FROM jobs").scalar::<i64>().await?;
    assert_eq!(queued_count, Some(1));
    let payload: Option<String> = db::query!("SELECT payload FROM jobs LIMIT 1").select_one_as().await?;
    let payload = payload.expect("queued job payload exists");
    assert!(
        payload.contains("ProcessExportJob"),
        "queued payload names the job: {payload}"
    );
    assert!(
        payload.contains(&job_id.to_string()),
        "queued payload carries the export job id: {payload}"
    );
    download_job(&app, DEMO_API_TOKEN, &job)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.job(ProcessExportJob { job_id }).await.assert_succeeded();
    app.get(format!("/api/v1/assets/{asset_id}/exports/{job_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("job.status", "completed")
        .assert_json_path("job.row_count", 1);

    let download = download_job(&app, DEMO_API_TOKEN, &job).await;
    download.assert_ok().assert_header("content-type", "application/zip");
    let entries = zip_stored_entries(download.bytes());
    let manifest: serde_json::Value = serde_json::from_slice(&entries["manifest.json"]).expect("valid manifest json");
    assert_eq!(manifest["row_count"], 1);
    let items: serde_json::Value =
        serde_json::from_slice(&entries["submissions.json"]).expect("valid submissions json");
    assert_eq!(items.as_array().expect("items array").len(), 1);
    assert_eq!(items[0]["answers"]["f_name"], "Alice");

    app.job(ProcessExportJob { job_id }).await.assert_succeeded();
    let status: Option<String> = db::query!("SELECT status FROM export_jobs WHERE id = {job_id}")
        .scalar::<String>()
        .await?;
    assert_eq!(status.as_deref(), Some("completed"));

    Ok(())
}

#[laravel::test]
async fn export_zip_contains_filtered_submissions_and_applies_sensitive_redaction(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Zip Export Page",
            "slug": "zip-export-page",
            "initial_draft": {
                "fields": [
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
                    { "id": "f_formula", "type": "short", "label": "=Formula" }
                ]
            }
        }),
    )
    .await;
    let approved = submit_public_page(
        &app,
        &slug,
        json!({
            "f_name": "Alice",
            "f_email": "secret@example.test",
            "f_pin": "1234",
            "f_tags": ["c1", "c2"],
            "f_formula": "=SUM(A1)"
        }),
    )
    .await;
    let pending = submit_public_page(&app, &slug, json!({ "f_name": "Bob", "f_tags": ["c2"] })).await;
    let approved_id = Uuid::parse_str(approved["submission_id"].as_str().expect("approved id")).expect("uuid");
    let pending_id = Uuid::parse_str(pending["submission_id"].as_str().expect("pending id")).expect("uuid");
    let approved_receipt = approved["receipt_number"]
        .as_str()
        .expect("approved receipt")
        .to_owned();
    db::query!("UPDATE submissions SET status = 'approved' WHERE id = {approved_id}")
        .update()
        .await?;
    db::query!("UPDATE submissions SET status = 'pending' WHERE id = {pending_id}")
        .update()
        .await?;

    let admin_job = create_export_job(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        json!({ "format": "zip", "status_filter": "approved" }),
    )
    .await;
    assert_eq!(admin_job["format"], "zip");
    assert_eq!(admin_job["status"], "completed");
    assert_eq!(admin_job["row_count"], 1);
    assert!(admin_job["file_size"].as_i64().expect("zip size") > 0);
    let admin_download = download_job(&app, DEMO_API_TOKEN, &admin_job).await;
    admin_download
        .assert_ok()
        .assert_header("content-type", "application/zip");
    let admin_entries = zip_stored_entries(admin_download.bytes());

    let admin_manifest: serde_json::Value =
        serde_json::from_slice(&admin_entries["manifest.json"]).expect("valid manifest json");
    assert_eq!(admin_manifest["schema_version"], 1);
    assert_eq!(admin_manifest["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(admin_manifest["asset_id"], asset_id.as_str());
    assert_eq!(admin_manifest["asset_title"], "Zip Export Page");
    assert_eq!(admin_manifest["asset_slug"], "zip-export-page");
    assert_eq!(admin_manifest["format"], "zip");
    assert_eq!(admin_manifest["include_sensitive"], true);
    assert_eq!(admin_manifest["status_filter"], "approved");
    assert!(admin_manifest["date_from"].is_null());
    assert!(admin_manifest["date_to"].is_null());
    assert_eq!(admin_manifest["row_count"], 1);
    let manifest_fields = admin_manifest["fields"].as_array().expect("manifest fields");
    let manifest_field_ids: Vec<&str> = manifest_fields
        .iter()
        .map(|field| field["id"].as_str().expect("manifest field id"))
        .collect();
    assert_eq!(
        manifest_field_ids,
        vec!["f_name", "f_email", "f_pin", "f_tags", "f_formula"]
    );
    assert_eq!(
        manifest_fields[1],
        json!({ "id": "f_email", "label": "Email", "type": "email" })
    );

    let admin_csv_rows =
        parse_csv(&String::from_utf8(admin_entries["submissions.csv"].clone()).expect("admin zip csv utf8"));
    assert_eq!(admin_csv_rows.len(), 2);
    assert_eq!(
        admin_csv_rows[0],
        vec![
            "Receipt Number".to_owned(),
            "Submission Date".to_owned(),
            "Status".to_owned(),
            "Name".to_owned(),
            "Email".to_owned(),
            "PIN".to_owned(),
            "Tags".to_owned(),
            "'=Formula".to_owned(),
        ]
    );
    assert_eq!(admin_csv_rows[1][0], approved_receipt);
    assert_eq!(admin_csv_rows[1][2], "approved");
    assert_eq!(admin_csv_rows[1][3], "Alice");
    assert_eq!(admin_csv_rows[1][4], "secret@example.test");
    assert_eq!(admin_csv_rows[1][5], "");
    assert_eq!(admin_csv_rows[1][6], "c1, c2");
    assert_eq!(admin_csv_rows[1][7], "'=SUM(A1)");

    let admin_items: serde_json::Value =
        serde_json::from_slice(&admin_entries["submissions.json"]).expect("valid submissions json");
    let admin_items = admin_items.as_array().expect("admin items array");
    assert_eq!(admin_items.len(), 1);
    let admin_item = &admin_items[0];
    assert_eq!(admin_item["id"], approved_id.to_string());
    assert_eq!(admin_item["receipt_number"], approved_receipt.as_str());
    assert_eq!(admin_item["status"], "approved");
    assert!(
        admin_item["created_at"]
            .as_str()
            .expect("created_at")
            .parse::<Timestamp>()
            .is_ok()
    );
    let admin_answers = admin_item["answers"].as_object().expect("admin answers object");
    assert_eq!(admin_answers["f_name"], "Alice");
    assert_eq!(admin_answers["f_email"], "secret@example.test");
    assert_eq!(admin_answers["f_tags"], json!(["c1", "c2"]));
    assert_eq!(admin_answers["f_formula"], "=SUM(A1)");
    assert!(!admin_answers.contains_key("f_pin"));

    create_role(
        workspace_id,
        "zip_no_sensitive",
        "Zip No Sensitive",
        &["responses", "export"],
    )
    .await?;
    let member = create_member(
        workspace_id,
        "zip.no.sensitive@nuralink.test",
        "Zip No Sensitive",
        "zip_no_sensitive",
        &[prodi],
    )
    .await?;
    create_api_token(member.user.id, workspace_id, "zip-no-sensitive-token").await?;
    let restricted_job = create_export_job(
        &app,
        "zip-no-sensitive-token",
        &asset_id,
        json!({ "format": "zip", "status_filter": "approved" }),
    )
    .await;
    assert_eq!(restricted_job["status"], "completed");
    assert_eq!(restricted_job["row_count"], 1);
    let restricted_download = download_job(&app, "zip-no-sensitive-token", &restricted_job).await;
    restricted_download.assert_ok();
    let restricted_entries = zip_stored_entries(restricted_download.bytes());
    let restricted_manifest: serde_json::Value =
        serde_json::from_slice(&restricted_entries["manifest.json"]).expect("valid manifest json");
    assert_eq!(restricted_manifest["include_sensitive"], false);
    assert_eq!(restricted_manifest["row_count"], 1);
    let restricted_csv_text =
        String::from_utf8(restricted_entries["submissions.csv"].clone()).expect("restricted zip csv utf8");
    assert!(!restricted_csv_text.contains("secret@example.test"));
    let restricted_csv_rows = parse_csv(&restricted_csv_text);
    assert_eq!(restricted_csv_rows[1][4], "");
    let restricted_json_text =
        String::from_utf8(restricted_entries["submissions.json"].clone()).expect("restricted zip json utf8");
    assert!(!restricted_json_text.contains("secret@example.test"));
    let restricted_items: serde_json::Value =
        serde_json::from_slice(&restricted_entries["submissions.json"]).expect("valid submissions json");
    assert!(restricted_items[0]["answers"].get("f_email").is_none());
    assert_eq!(restricted_items[0]["answers"]["f_name"], "Alice");

    Ok(())
}

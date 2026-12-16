mod support;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{
    create_member, create_page_api, create_published_page, create_role, create_workspace, demo_id, principal,
    seed_demo, submit_public_page,
};

#[laravel::test]
async fn web_reports_guests_are_redirected_to_login(app: Application) {
    let asset_id = laravel::str::uuid7();
    app.get("/reports").await.assert_redirect_to("/login");
    app.get(format!("/reports?page={asset_id}"))
        .await
        .assert_redirect_to("/login");
    app.get("/reports/download/dl_missing")
        .await
        .assert_redirect_to("/login");
    app.post("/reports/exports")
        .form([("asset_id", asset_id.to_string()), ("format", "csv".to_owned())])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn web_reports_index_renders_pages_selection_jobs_and_abilities(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let (page_one, _slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Reports One",
            "slug": "web-reports-one",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    let page_two_response = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Reports Two",
            "slug": "web-reports-two"
        }),
    )
    .await;
    let page_two = page_two_response["asset"]["id"].as_str().expect("page two").to_owned();

    let export_response = app
        .post(format!("/api/v1/assets/{page_one}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await;
    export_response.assert_accepted();
    let job = export_response.json()["job"].clone();
    let job_id = job["id"].as_str().expect("job id").to_owned();
    assert_eq!(job["status"], "completed");

    app.get("/reports")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .has_count("pages", 2)
        .satisfies("pages", |pages: Vec<serde_json::Value>| {
            let ids: Vec<&str> = pages.iter().filter_map(|page| page["id"].as_str()).collect();
            ids.contains(&page_one.as_str())
                && ids.contains(&page_two.as_str())
                && pages.iter().all(|page| page["type"] == "page")
        })
        .equals("selected_page_id", json!(null))
        .equals("jobs", json!([]))
        .equals("abilities.export", true)
        .equals("abilities.sensitive", true);

    app.get(format!("/reports?page={page_one}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .equals("selected_page_id", page_one.as_str())
        .has_count("jobs", 1)
        .equals("jobs.0.id", job_id.as_str())
        .equals("jobs.0.asset_id", page_one.as_str())
        .equals("jobs.0.format", "csv")
        .equals("jobs.0.status", "completed")
        .equals("abilities.export", true)
        .equals("abilities.sensitive", true)
        .has_count("pages", 2);

    app.get(format!("/reports?page={page_two}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .equals("selected_page_id", page_two.as_str())
        .has_count("jobs", 0)
        .equals("abilities.export", true)
        .equals("abilities.sensitive", true);

    Ok(())
}

#[laravel::test]
async fn web_reports_access_follows_permissions_and_project_scope(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let prodi_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Accessible Prodi Page",
            "slug": "accessible-prodi-page"
        }),
    )
    .await;
    let prodi_page_id = prodi_page["asset"]["id"].as_str().expect("prodi page").to_owned();
    let foreign_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Accessible Foreign Page",
            "slug": "accessible-foreign-page"
        }),
    )
    .await;
    let foreign_page_id = foreign_page["asset"]["id"].as_str().expect("foreign page").to_owned();

    app.get("/reports").acting_as(&editor).await.assert_forbidden();

    create_role(
        workspace_id,
        "web_reports_responses",
        "Web Reports Responses",
        &["responses"],
    )
    .await?;
    create_role(
        workspace_id,
        "web_reports_export",
        "Web Reports Export",
        &["responses", "export"],
    )
    .await?;
    create_role(
        workspace_id,
        "web_reports_sensitive",
        "Web Reports Sensitive",
        &["responses", "export", "sensitive"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "web.reports.responses@nuralink.test",
        "Web Reports Responses",
        "web_reports_responses",
        &[prodi],
    )
    .await?;
    let exporter = create_member(
        workspace_id,
        "web.reports.export@nuralink.test",
        "Web Reports Export",
        "web_reports_export",
        &[prodi],
    )
    .await?;
    let sensitive_exporter = create_member(
        workspace_id,
        "web.reports.sensitive@nuralink.test",
        "Web Reports Sensitive",
        "web_reports_sensitive",
        &[prodi],
    )
    .await?;

    app.get("/reports").acting_as(&responses_only).await.assert_forbidden();

    app.get("/reports")
        .acting_as(&exporter)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .has_count("pages", 1)
        .equals("pages.0.id", prodi_page_id.as_str())
        .equals("selected_page_id", json!(null))
        .equals("jobs", json!([]))
        .equals("abilities.export", true)
        .equals("abilities.sensitive", false);

    app.get(format!("/reports?page={prodi_page_id}"))
        .acting_as(&exporter)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .equals("selected_page_id", prodi_page_id.as_str())
        .has_count("jobs", 0);

    app.get(format!("/reports?page={foreign_page_id}"))
        .acting_as(&exporter)
        .await
        .assert_forbidden();

    app.get("/reports")
        .acting_as(&sensitive_exporter)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .equals("abilities.export", true)
        .equals("abilities.sensitive", true);

    app.get("/reports")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .has_count("pages", 2);

    Ok(())
}

#[laravel::test]
async fn web_reports_store_export_redirects_flashes_and_persists_job(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (asset_id, _slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Store Export",
            "slug": "web-store-export",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");

    let created = app
        .post("/reports/exports")
        .acting_as(&admin)
        .json(json!({
            "asset_id": asset_id,
            "format": "csv",
            "status_filter": "",
            "date_from": "",
            "date_to": ""
        }))
        .await;
    let page_path = format!("/reports?page={asset_id}");
    created.assert_redirect_to(&page_path);

    app.assert_database_count("export_jobs", 1).await;
    app.assert_database_has(
        "export_jobs",
        json!({
            "workspace_id": DEMO_WORKSPACE_ID,
            "asset_id": asset_id,
            "requester_id": DEMO_ADMIN_ID,
            "format": "csv",
            "status": "completed",
        }),
    )
    .await;

    app.get(&page_path)
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reports/Index")
        .equals("selected_page_id", asset_id.as_str())
        .has_count("jobs", 1)
        .equals("jobs.0.format", "csv")
        .equals("jobs.0.status", "completed")
        .equals("abilities.export", true)
        .equals("abilities.sensitive", true)
        .flash("toast", "Export created.");

    let second = app
        .post("/reports/exports")
        .acting_as(&admin)
        .json(json!({
            "asset_id": asset_id,
            "format": "XLSX",
            "statusFilter": "all"
        }))
        .await;
    second.assert_redirect_to(&page_path);
    let xlsx_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM export_jobs
         WHERE asset_id = {asset_uuid} AND format = 'xlsx' AND status = 'completed'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(xlsx_count, Some(1));
    let xlsx_filter: Option<String> =
        db::query!("SELECT status_filter FROM export_jobs WHERE asset_id = {asset_uuid} AND format = 'xlsx'")
            .scalar::<String>()
            .await?;
    assert_eq!(xlsx_filter.as_deref(), Some(""));

    app.post("/reports/exports")
        .acting_as(&admin)
        .json(json!({ "asset_id": asset_id, "format": "docx" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.format", "unsupported export format");

    Ok(())
}

#[laravel::test]
async fn web_reports_store_export_validates_json_and_enforces_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let prodi_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Validate Prodi",
            "slug": "web-validate-prodi"
        }),
    )
    .await;
    let prodi_page_id = prodi_page["asset"]["id"].as_str().expect("prodi page").to_owned();
    let foreign_page = create_page_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Web Validate Foreign",
            "slug": "web-validate-foreign"
        }),
    )
    .await;
    let foreign_page_id = foreign_page["asset"]["id"].as_str().expect("foreign page").to_owned();

    app.post("/reports/exports")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    let prodi_path = format!("/reports?page={prodi_page_id}");
    app.post("/reports/exports")
        .acting_as(&admin)
        .from(&prodi_path)
        .form([("format", "csv")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.post("/reports/exports")
        .acting_as(&admin)
        .json(json!({ "format": "csv" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.asset_id", "asset_id is required");

    app.post("/reports/exports")
        .acting_as(&admin)
        .json(json!({
            "asset_id": prodi_page_id,
            "format": "csv",
            "date_from": "2026-02-01T00:00:00Z",
            "date_to": "2026-01-01T00:00:00Z"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.date_to", |message: String| !message.is_empty());

    app.post("/reports/exports")
        .acting_as(&editor)
        .json(json!({ "asset_id": prodi_page_id, "format": "csv" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(
        workspace_id,
        "web_store_responses",
        "Web Store Responses",
        &["responses"],
    )
    .await?;
    create_role(
        workspace_id,
        "web_store_export",
        "Web Store Export",
        &["responses", "export"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "web.store.responses@nuralink.test",
        "Web Store Responses",
        "web_store_responses",
        &[prodi],
    )
    .await?;
    let exporter = create_member(
        workspace_id,
        "web.store.export@nuralink.test",
        "Web Store Export",
        "web_store_export",
        &[prodi],
    )
    .await?;

    app.post("/reports/exports")
        .acting_as(&responses_only)
        .json(json!({ "asset_id": prodi_page_id, "format": "csv" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/reports/exports")
        .acting_as(&exporter)
        .json(json!({ "asset_id": foreign_page_id, "format": "csv" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.assert_database_count("export_jobs", 0).await;

    let allowed = app
        .post("/reports/exports")
        .acting_as(&exporter)
        .json(json!({ "asset_id": prodi_page_id, "format": "csv" }))
        .await;
    allowed.assert_redirect_to(&prodi_path);
    app.assert_database_count("export_jobs", 1).await;
    let stored_requester: Option<String> =
        db::query!("SELECT requester_id::text AS requester_id FROM export_jobs LIMIT 1")
            .scalar::<String>()
            .await?;
    let exporter_id = exporter.user.id.to_string();
    assert_eq!(stored_requester.as_deref(), Some(exporter_id.as_str()));

    Ok(())
}

#[laravel::test]
async fn web_reports_download_returns_file_and_handles_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Download",
            "slug": "web-download",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    submit_public_page(&app, &slug, json!({ "f_name": "Alice" })).await;
    let export_response = app
        .post(format!("/api/v1/assets/{asset_id}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await;
    export_response.assert_accepted();
    let job = export_response.json()["job"].clone();
    let job_id = Uuid::parse_str(job["id"].as_str().expect("job id")).expect("uuid");
    let token = job["download_token"].as_str().expect("download token").to_owned();
    let file_name = job["file_name"].as_str().expect("file name").to_owned();

    let download = app.get(format!("/reports/download/{token}")).acting_as(&admin).await;
    download
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header("content-disposition", &format!("attachment; filename=\"{file_name}\""))
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("cache-control", "private")
        .assert_header_contains("cache-control", "no-store");
    let body = download.text();
    assert!(body.starts_with("Receipt Number,Submission Date,Status,Name\n"));
    assert!(body.contains("Alice"));

    app.get("/reports/download/dl_missing")
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get("/reports/download/dl_missing")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.get(format!("/reports/download/{token}"))
        .acting_as(&editor)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let other_workspace = create_workspace("Other Web Reports", "other-web-reports").await?;
    let other_admin = create_member(
        other_workspace,
        "web.reports.other@nuralink.test",
        "Other Web Reports",
        "admin",
        &[],
    )
    .await?;
    app.get(format!("/reports/download/{token}"))
        .acting_as(&other_admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    db::query!("UPDATE export_jobs SET expires_at = now() - interval '1 hour' WHERE id = {job_id}")
        .update()
        .await?;
    app.get(format!("/reports/download/{token}"))
        .acting_as(&admin)
        .await
        .assert_status(410);
    app.get(format!("/reports/download/{token}"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_status(410)
        .assert_json_path("code", "TOKEN_EXPIRED");

    Ok(())
}

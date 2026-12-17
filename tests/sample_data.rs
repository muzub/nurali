mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

const SAMPLE_PAGE_SLUGS: [&str; 6] = [
    "sample-beasiswa-2026",
    "sample-magang-2026",
    "sample-survei-akademik",
    "sample-seminar-2026",
    "sample-organisasi-2026",
    "sample-surat-aktif",
];

const SAMPLE_LINK_SLUGS: [&str; 3] = ["sample-beasiswa", "sample-magang", "sample-info-kampus"];

#[derive(db::FromRow)]
struct LibraryPathRow {
    id: Uuid,
    storage_path: String,
}

#[derive(db::FromRow)]
struct SubmissionTimeRow {
    created_at: Timestamp,
    updated_at: Timestamp,
}

fn disk_path(storage_path: &str) -> PathBuf {
    Path::new("uploads").join(storage_path)
}

async fn generate_api(app: &Application, token: &str) -> Value {
    let response = app.post("/api/v1/workspace/sample-data/generate").token(token).await;
    response.assert_ok();
    response.json()
}

async fn status_of(app: &Application, token: &str) -> Value {
    let response = app.get("/api/v1/workspace/sample-data").token(token).await;
    response.assert_ok();
    response.json()
}

async fn delete_api(app: &Application, token: &str, acknowledge: bool) -> Value {
    let response = app
        .post("/api/v1/workspace/sample-data/delete")
        .token(token)
        .json(json!({ "acknowledge": acknowledge }))
        .await;
    response.assert_ok();
    response.json()
}

async fn workspace_library_rows(workspace_id: Uuid) -> laravel::Result<Vec<LibraryPathRow>> {
    let rows = db::query!(
        "SELECT id, storage_path FROM library_assets
         WHERE workspace_id = {workspace_id} AND deleted_at IS NULL
         ORDER BY id"
    )
    .select_as::<LibraryPathRow>()
    .await?;
    Ok(rows)
}

struct RealData {
    project_id: String,
    page_id: String,
    link_id: String,
    submission_id: String,
    dataset_id: String,
    library_id: String,
    library_storage_path: String,
}

async fn seed_real_workspace_data(app: &Application, token: &str) -> RealData {
    let project = app
        .post("/api/v1/projects")
        .token(token)
        .json(json!({
            "name": "Proyek Asli",
            "description": "Data asli milik workspace.",
            "color": "#111827",
        }))
        .await;
    project.assert_created();
    let project_id = project.json()["id"].as_str().expect("project id").to_owned();

    let page = app
        .post("/api/v1/pages")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "title": "Formulir Asli",
            "description": "Halaman asli workspace.",
            "slug": "formulir-asli",
            "initial_draft": {
                "fields": [{ "id": "f_nama", "type": "short", "label": "Nama", "required": true }],
                "settings": { "collect_responses": true, "receipt": true }
            }
        }))
        .await;
    page.assert_created();
    let page_id = page.json()["asset"]["id"].as_str().expect("page id").to_owned();
    app.post(format!("/api/v1/pages/{page_id}/publish"))
        .token(token)
        .await
        .assert_ok();

    let link = app
        .post("/api/v1/assets")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "title": "Tautan Asli",
            "slug": "tautan-asli",
            "initial_draft": { "link": { "target": "https://example.com/asli" } }
        }))
        .await;
    link.assert_created();
    let link_id = link.json()["asset"]["id"].as_str().expect("link id").to_owned();
    app.post(format!("/api/v1/assets/{link_id}/publish"))
        .token(token)
        .await
        .assert_ok();

    let dataset = app
        .post("/api/v1/datasets")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "title": "Dataset Asli",
            "key_column": "ID",
            "columns": ["ID", "Nama"],
            "rows": [{ "ID": "R1", "Nama": "Nyata" }]
        }))
        .await;
    dataset.assert_created();
    let dataset_id = dataset.json()["dataset"]["id"].as_str().expect("dataset id").to_owned();

    let option = app
        .post("/api/v1/option-lists")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "name": "Kategori Asli",
            "options": ["Nyata A", "Nyata B"]
        }))
        .await;
    option.assert_created();
    let option_list_id = option.json()["id"].as_str().expect("option list id").to_owned();
    assert!(!option_list_id.is_empty());

    let library = app
        .post("/api/v1/library-assets?name=asli.txt")
        .token(token)
        .header("content-type", "application/octet-stream")
        .body(b"Data asli workspace\n".to_vec())
        .await;
    library.assert_created();
    let library_id = library.json()["id"].as_str().expect("library id").to_owned();
    let library_uuid = Uuid::parse_str(&library_id).expect("library uuid");
    let library_storage_path: Option<String> =
        db::query!("SELECT storage_path FROM library_assets WHERE id = {library_uuid}")
            .select_one_as::<String>()
            .await
            .expect("storage path query");
    let library_storage_path = library_storage_path.expect("real library storage path");
    assert!(disk_path(&library_storage_path).exists());

    let submission = app
        .post("/api/v1/public/pages/formulir-asli/submit")
        .json(json!({ "answers": { "f_nama": "Responden Asli" } }))
        .await;
    submission.assert_created();
    let submission_id = submission.json()["receipt"]["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();

    RealData {
        project_id,
        page_id,
        link_id,
        submission_id,
        dataset_id,
        library_id,
        library_storage_path,
    }
}

#[laravel::test]
async fn sample_data_endpoints_require_auth_and_enforce_role_and_settings_permissions(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/v1/workspace/sample-data")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post("/api/v1/workspace/sample-data/generate")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post("/api/v1/workspace/sample-data/delete")
        .json(json!({ "acknowledge": true }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.get("/settings/sample-data").await.assert_redirect_to("/login");
    app.post("/settings/sample-data/generate")
        .await
        .assert_redirect_to("/login");
    app.post("/settings/sample-data/delete")
        .await
        .assert_redirect_to("/login");

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let editor_token = "sample-editor-token";
    create_api_token(editor.user.id, workspace_id, editor_token).await?;

    // Content editors have no settings permission.
    app.get("/api/v1/workspace/sample-data")
        .token(editor_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/workspace/sample-data/generate")
        .token(editor_token)
        .await
        .assert_forbidden();
    app.post("/api/v1/workspace/sample-data/delete")
        .token(editor_token)
        .json(json!({ "acknowledge": true }))
        .await
        .assert_forbidden();
    app.get("/settings/sample-data")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    // A users-only role can open Settings but has no settings permission, so it receives the
    // default empty sample_data prop and cannot manage sample data.
    create_role(workspace_id, "sample_users_only", "Sample Users Only", &["users"]).await?;
    let users_only = create_member(
        workspace_id,
        "sample.users.only@nuralink.test",
        "Users Only",
        "sample_users_only",
        &[],
    )
    .await?;
    app.get("/settings/sample-data")
        .acting_as(&users_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "sample-data")
        .equals("sample_data.exists", false)
        .equals("sample_data.items_count", 0)
        .equals("sample_data.published_pages_count", 0)
        .equals("sample_data.links_count", 0)
        .equals("sample_data.datasets_count", 0)
        .equals("sample_data.option_lists_count", 0)
        .equals("sample_data.library_assets_count", 0)
        .equals("sample_data.document_templates_count", 0)
        .equals("sample_data.submissions_count", 0)
        .equals("sample_data.project_name", json!(null))
        .equals("sample_data.generated_at", json!(null));
    app.post("/settings/sample-data/generate")
        .acting_as(&users_only)
        .json(json!({}))
        .await
        .assert_forbidden();

    // A custom role with settings permission but not admin/super_admin can read status, but
    // generate and delete remain restricted to admin/super_admin.
    create_role(
        workspace_id,
        "sample_settings_only",
        "Sample Settings Only",
        &["settings"],
    )
    .await?;
    let settings_only = create_member(
        workspace_id,
        "sample.settings.only@nuralink.test",
        "Settings Only",
        "sample_settings_only",
        &[],
    )
    .await?;
    let settings_token = "sample-settings-only-token";
    create_api_token(settings_only.user.id, workspace_id, settings_token).await?;
    app.get("/api/v1/workspace/sample-data")
        .token(settings_token)
        .await
        .assert_ok()
        .assert_json_path("exists", false)
        .assert_json_path("items_count", 0);
    app.post("/api/v1/workspace/sample-data/generate")
        .token(settings_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/workspace/sample-data/delete")
        .token(settings_token)
        .json(json!({ "acknowledge": true }))
        .await
        .assert_forbidden();
    app.get("/settings/sample-data")
        .acting_as(&settings_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "sample-data")
        .equals("sample_data.exists", false);
    app.post("/settings/sample-data/generate")
        .acting_as(&settings_only)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.post("/settings/sample-data/delete")
        .acting_as(&settings_only)
        .json(json!({ "acknowledge": true }))
        .await
        .assert_forbidden();

    // super_admin is allowed via the role bypass and can generate and delete.
    let super_admin = create_member(
        workspace_id,
        "sample.super.admin@nuralink.test",
        "Super Admin Sample",
        "super_admin",
        &[],
    )
    .await?;
    let super_token = "sample-super-admin-token";
    create_api_token(super_admin.user.id, workspace_id, super_token).await?;
    let generated = generate_api(&app, super_token).await;
    assert_eq!(generated["exists"], true);
    assert_eq!(generated["items_count"], 19);
    let deleted = delete_api(&app, super_token, true).await;
    assert_eq!(deleted["deleted_items"], 19);
    assert_eq!(deleted["deleted_project"], true);
    assert_eq!(status_of(&app, super_token).await["exists"], false);

    Ok(())
}

#[laravel::test]
async fn admin_generates_rich_sample_data_visible_through_public_and_internal_apis(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let generated = generate_api(&app, DEMO_API_TOKEN).await;
    assert_eq!(
        generated,
        json!({
            "exists": true,
            "items_count": 19,
            "published_pages_count": 6,
            "links_count": 3,
            "datasets_count": 2,
            "option_lists_count": 2,
            "library_assets_count": 4,
            "document_templates_count": 1,
            "submissions_count": 60,
            "project_name": "Contoh Kampus — Data Sample",
            "generated_at": generated["generated_at"].clone(),
        })
    );
    assert!(generated["generated_at"].is_string());

    // Status is stable and repeated generate calls are idempotent.
    assert_eq!(status_of(&app, DEMO_API_TOKEN).await, generated);
    let second = generate_api(&app, DEMO_API_TOKEN).await;
    assert_eq!(second, generated);
    app.assert_database_count("sample_data_items", 19).await;
    app.assert_database_count("assets", 9).await;
    app.assert_database_count("datasets", 2).await;
    app.assert_database_count("dataset_versions", 2).await;
    app.assert_database_count("dataset_rows", 17).await;
    app.assert_database_count("option_lists", 2).await;
    app.assert_database_count("library_assets", 4).await;
    app.assert_database_count("document_templates", 1).await;
    app.assert_database_count("submissions", 60).await;
    app.assert_database_count("traffic_events", 30).await;

    // Sample library files live on disk at uploads/library/{id}.{ext}.
    let library_rows = workspace_library_rows(workspace_id).await?;
    assert_eq!(library_rows.len(), 4);
    let sample_file_paths: Vec<PathBuf> = library_rows.iter().map(|row| disk_path(&row.storage_path)).collect();
    for row in &library_rows {
        assert!(row.storage_path.starts_with("library/"));
        assert!(
            disk_path(&row.storage_path).exists(),
            "missing sample file {}",
            row.storage_path
        );
    }

    // Audit log records generation with counts.
    let audit_events = app.get("/api/v1/workspace/audit").token(DEMO_API_TOKEN).await;
    audit_events.assert_ok();
    let audit_json = audit_events.json();
    let events = audit_json["events"].as_array().expect("audit events");
    let generated_event = events
        .iter()
        .find(|event| event["action"] == "sample_data_generated")
        .expect("sample_data_generated audit event");
    assert_eq!(generated_event["target_type"], "sample_data");
    assert_eq!(generated_event["metadata"]["pages"], 6);
    assert_eq!(generated_event["metadata"]["links"], 3);
    assert_eq!(generated_event["metadata"]["submissions"], 60);
    let generated_count: i64 = db::query!(
        "SELECT count(*) AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'sample_data_generated'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(generated_count, 1);

    // Pages.
    let pages_response = app.get("/api/v1/pages").token(DEMO_API_TOKEN).await;
    pages_response.assert_ok();
    let pages_json = pages_response.json();
    let pages = pages_json["pages"].as_array().expect("pages").clone();
    assert_eq!(pages.len(), 6);
    let mut page_ids: BTreeMap<String, String> = BTreeMap::new();
    let mut sample_project_id: Option<String> = None;
    for page in &pages {
        let slug = page["slug"].as_str().expect("page slug").to_owned();
        assert!(
            SAMPLE_PAGE_SLUGS.contains(&slug.as_str()),
            "unexpected sample page slug {slug}"
        );
        assert_eq!(page["type"], "page");
        assert_eq!(page["status"], "Published");
        assert_eq!(page["workspace_id"], DEMO_WORKSPACE_ID);
        assert!(page["title"].as_str().expect("title").contains("Sample"));
        let project_id = page["project_id"].as_str().expect("project id").to_owned();
        match &sample_project_id {
            Some(existing) => assert_eq!(existing, &project_id),
            None => sample_project_id = Some(project_id),
        }
        page_ids.insert(slug, page["id"].as_str().expect("page id").to_owned());
    }
    let sample_project_id = sample_project_id.expect("sample project id");
    for slug in SAMPLE_PAGE_SLUGS {
        assert!(page_ids.contains_key(slug), "missing sample page {slug}");
    }

    // Public pages load with their fields and settings.
    for slug in SAMPLE_PAGE_SLUGS {
        app.get(format!("/api/v1/public/pages/{slug}"))
            .await
            .assert_ok()
            .assert_json_path("slug", slug)
            .assert_json_path("locked", false)
            .assert_json_path("settings.collect_responses", true);
    }
    let beasiswa_public = app.get("/api/v1/public/pages/sample-beasiswa-2026").await;
    beasiswa_public
        .assert_ok()
        .assert_json_path("settings.receipt", true)
        .assert_json_path("settings.approval", true)
        .assert_json_path("settings.ticket", true)
        .assert_json_path("settings.show_tracking_stages", true);
    let public_fields = beasiswa_public.json()["fields"]
        .as_array()
        .expect("public fields")
        .clone();
    let public_types: Vec<&str> = public_fields
        .iter()
        .map(|field| field["type"].as_str().expect("field type"))
        .collect();
    for expected in [
        "heading",
        "markdown",
        "short",
        "email",
        "dropdown",
        "number",
        "paragraph",
        "terms",
    ] {
        assert!(
            public_types.contains(&expected),
            "beasiswa page should have a {expected} field"
        );
    }
    app.get("/api/v1/public/pages/sample-seminar-2026")
        .await
        .assert_ok()
        .assert_json_path("settings.unique_key", true)
        .assert_json_path("settings.unique_field_id", "f_email");
    app.get("/api/v1/public/pages/sample-survei-akademik")
        .await
        .assert_ok()
        .assert_json_path("settings.result_mode", "aggregate")
        .assert_json_path("settings.approval", false);

    // Short links and their seeded analytics.
    let links_response = app.get("/api/v1/assets?type=link").token(DEMO_API_TOKEN).await;
    links_response.assert_ok();
    let links_json = links_response.json();
    let links = links_json["assets"].as_array().expect("links").clone();
    assert_eq!(links.len(), 3);
    let mut links_by_slug: BTreeMap<String, Value> = BTreeMap::new();
    for link in &links {
        let slug = link["slug"].as_str().expect("link slug").to_owned();
        assert!(
            SAMPLE_LINK_SLUGS.contains(&slug.as_str()),
            "unexpected sample link slug {slug}"
        );
        assert_eq!(link["type"], "link");
        assert_eq!(link["status"], "Published");
        assert_eq!(link["workspace_id"], DEMO_WORKSPACE_ID);
        assert_eq!(link["project_id"], sample_project_id.as_str());
        assert!(link["title"].as_str().expect("title").contains("(Sample)"));
        assert!(link["clicks"].as_i64().expect("clicks") > 0);
        assert!(link["views"].as_i64().expect("views") > 0);
        links_by_slug.insert(slug, link.clone());
    }
    let beasiswa_link_id = links_by_slug["sample-beasiswa"]["id"]
        .as_str()
        .expect("beasiswa link id")
        .to_owned();
    assert_eq!(links_by_slug["sample-beasiswa"]["clicks"], 3);
    assert_eq!(links_by_slug["sample-beasiswa"]["views"], 7);
    assert_eq!(links_by_slug["sample-magang"]["clicks"], 2);
    assert_eq!(links_by_slug["sample-magang"]["views"], 6);
    assert_eq!(links_by_slug["sample-info-kampus"]["clicks"], 2);
    assert_eq!(links_by_slug["sample-info-kampus"]["views"], 5);

    let analytics = app
        .get(format!("/api/v1/assets/{beasiswa_link_id}/analytics"))
        .token(DEMO_API_TOKEN)
        .await;
    analytics
        .assert_ok()
        .assert_json_path("asset_id", beasiswa_link_id.as_str())
        .assert_json_path("summary.total_views", 7)
        .assert_json_path("summary.total_clicks", 2)
        .assert_json_path("summary.total_redirects", 3);
    let analytics_json = analytics.json();
    assert_eq!(analytics_json["timeline"].as_array().expect("timeline").len(), 366);
    assert!(!analytics_json["devices"].as_array().expect("devices").is_empty());
    assert!(!analytics_json["channels"].as_array().expect("channels").is_empty());
    assert_eq!(
        analytics_json["recent_events"].as_array().expect("recent events").len(),
        12
    );

    let sample_event_count: i64 = db::query!(
        "SELECT count(*) AS count FROM traffic_events
         WHERE workspace_id = {workspace_id} AND source = 'sample'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(sample_event_count, 30);
    let malformed_ip_hashes: i64 = db::query!(
        "SELECT count(*) AS count FROM traffic_events
         WHERE workspace_id = {workspace_id} AND source = 'sample'
           AND (length(ip_hash) <> 16 OR ip_hash !~ '^[0-9a-f]{{16}}$')"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(malformed_ip_hashes, 0);

    // Public link show/resolve/QR work after analytics assertions.
    app.get("/api/v1/public/links/sample-magang")
        .await
        .assert_ok()
        .assert_json_path("slug", "sample-magang")
        .assert_json_path("available", true)
        .assert_json_path("protected", false);
    let resolved = app
        .post("/api/v1/public/links/sample-beasiswa/resolve")
        .json(json!({}))
        .await;
    resolved.assert_ok();
    let target_url = resolved.json()["target_url"].as_str().expect("target url").to_owned();
    assert!(target_url.starts_with("https://example.com/contoh-kampus/beasiswa-2026?"));
    assert!(target_url.contains("utm_source=kampus-sample"));
    assert!(target_url.contains("utm_campaign=beasiswa-contoh-2026"));
    app.get("/api/v1/public/qr/sample-info-kampus").await.assert_ok();
    app.get(format!("/api/v1/assets/{beasiswa_link_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.clicks", 4);

    // Datasets and lookups.
    let datasets_response = app.get("/api/v1/datasets").token(DEMO_API_TOKEN).await;
    datasets_response.assert_ok();
    let datasets_json = datasets_response.json();
    let datasets = datasets_json["datasets"].as_array().expect("datasets").clone();
    assert_eq!(datasets.len(), 2);
    let prodi = datasets
        .iter()
        .find(|dataset| dataset["title"] == "Program Studi (Sample)")
        .expect("prodi dataset");
    assert_eq!(prodi["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(prodi["project_id"], sample_project_id.as_str());
    assert_eq!(prodi["key_column"], "Kode");
    assert_eq!(prodi["columns"], json!(["Kode", "Nama", "Fakultas", "Jenjang"]));
    assert_eq!(prodi["row_count"], 5);
    assert_eq!(prodi["archived"], false);
    let prodi_id = prodi["id"].as_str().expect("prodi id").to_owned();
    let prodi_detail = app
        .get(format!("/api/v1/datasets/{prodi_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    prodi_detail.assert_ok();
    let prodi_rows = prodi_detail.json()["version"]["rows"]
        .as_array()
        .expect("prodi rows")
        .clone();
    assert_eq!(prodi_rows.len(), 5);
    let ti_row = prodi_rows.iter().find(|row| row["Kode"] == "TI").expect("TI row");
    assert_eq!(ti_row["Nama"], "Teknik Informatika");
    let lookup = app
        .get(format!("/api/v1/datasets/{prodi_id}/lookup?key=TI"))
        .token(DEMO_API_TOKEN)
        .await;
    lookup
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("key", "TI")
        .assert_json_path("data.Nama", "Teknik Informatika");

    let mahasiswa = datasets
        .iter()
        .find(|dataset| dataset["title"] == "Mahasiswa (Sample)")
        .expect("mahasiswa dataset");
    assert_eq!(mahasiswa["key_column"], "NIM");
    assert_eq!(
        mahasiswa["columns"],
        json!(["NIM", "Nama", "Program Studi", "Email", "Status"])
    );
    assert_eq!(mahasiswa["row_count"], 12);
    let mahasiswa_id = mahasiswa["id"].as_str().expect("mahasiswa id").to_owned();
    let mahasiswa_detail = app
        .get(format!("/api/v1/datasets/{mahasiswa_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    mahasiswa_detail.assert_ok();
    let mahasiswa_rows = mahasiswa_detail.json()["version"]["rows"]
        .as_array()
        .expect("mahasiswa rows")
        .clone();
    assert_eq!(mahasiswa_rows.len(), 12);
    let first_student = mahasiswa_rows
        .iter()
        .find(|row| row["NIM"] == "2026001")
        .expect("sample student row");
    assert_eq!(first_student["Nama"], "Alya Rahmawati");
    assert_eq!(first_student["Email"], "alya.rahmawati@example.test");
    assert!(mahasiswa_rows.iter().all(|row| {
        row["Email"]
            .as_str()
            .is_some_and(|email| email.ends_with("@example.test"))
    }));

    // Published option lists.
    let options_response = app.get("/api/v1/option-lists").token(DEMO_API_TOKEN).await;
    options_response.assert_ok();
    let options_json = options_response.json();
    let option_lists = options_json["option_lists"].as_array().expect("option lists").clone();
    assert_eq!(option_lists.len(), 2);
    let kategori = option_lists
        .iter()
        .find(|list| list["name"] == "Kategori Beasiswa (Sample)")
        .expect("kategori option list");
    assert_eq!(
        kategori["options"],
        json!([
            "Beasiswa Prestasi",
            "Beasiswa Ekonomi",
            "Beasiswa Riset",
            "Beasiswa Atlet"
        ])
    );
    assert_eq!(kategori["publication"]["official"], true);
    assert_eq!(kategori["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(kategori["project_id"], sample_project_id.as_str());
    let status_list = option_lists
        .iter()
        .find(|list| list["name"] == "Status Kepesertaan (Sample)")
        .expect("status option list");
    assert_eq!(status_list["options"], json!(["Aktif", "Cuti", "Lulus"]));
    assert_eq!(status_list["publication"]["official"], true);

    // Library assets download with expected content types and bytes.
    let library_response = app.get("/api/v1/library-assets").token(DEMO_API_TOKEN).await;
    library_response.assert_ok();
    let library_json = library_response.json();
    let library_assets = library_json["assets"].as_array().expect("library assets").clone();
    assert_eq!(library_assets.len(), 4);
    let mut library_names: Vec<String> = Vec::new();
    for asset in &library_assets {
        let id = asset["id"].as_str().expect("library asset id");
        let name = asset["name"].as_str().expect("library asset name").to_owned();
        let mime_type = asset["mime_type"].as_str().expect("mime type");
        library_names.push(name.clone());
        let download = app
            .get(format!("/api/v1/library-assets/{id}/download"))
            .token(DEMO_API_TOKEN)
            .await;
        download.assert_ok();
        let bytes = download.bytes();
        match name.as_str() {
            "poster-beasiswa-sample.png" => {
                assert_eq!(mime_type, "image/png");
                assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
                let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
                let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
                assert_eq!((width, height), (160, 100));
            }
            "template-data-mahasiswa-sample.csv" => {
                assert_eq!(mime_type, "text/csv");
                let text = String::from_utf8_lossy(bytes);
                assert!(text.starts_with("NIM,Nama,Program Studi,Email,Status"));
                assert!(text.contains("alya.rahmawati@example.test"));
            }
            "panduan-sample.txt" => {
                assert_eq!(mime_type, "text/plain; charset=utf-8");
                let text = String::from_utf8_lossy(bytes);
                assert!(text.contains("Panduan Data Contoh"));
                assert!(text.contains("fiktif"));
            }
            "surat-edaran-sample.pdf" => {
                assert_eq!(mime_type, "application/pdf");
                assert!(bytes.starts_with(b"%PDF-1.4"));
                assert!(String::from_utf8_lossy(bytes).contains("%%EOF"));
            }
            other => panic!("unexpected sample library file {other}"),
        }
        assert_eq!(asset["download_url"], format!("/api/v1/library-assets/{id}/download"));
        assert!(asset.get("storage_path").is_none());
    }
    library_names.sort();
    assert_eq!(
        library_names,
        vec![
            "panduan-sample.txt",
            "poster-beasiswa-sample.png",
            "surat-edaran-sample.pdf",
            "template-data-mahasiswa-sample.csv",
        ]
    );

    // Document template attached to the sample surat page.
    let templates_response = app.get("/api/v1/document-templates").token(DEMO_API_TOKEN).await;
    templates_response.assert_ok();
    let templates_json = templates_response.json();
    let templates = templates_json["templates"].as_array().expect("templates").clone();
    assert_eq!(templates.len(), 1);
    let template = &templates[0];
    assert_eq!(template["name"], "Surat Keterangan Aktif (Sample)");
    assert_eq!(template["asset_id"], page_ids["sample-surat-aktif"].as_str());
    assert_eq!(template["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(template["owner_id"], DEMO_ADMIN_ID);
    assert_eq!(template["is_default"], true);
    assert_eq!(template["is_active"], true);
    assert_eq!(template["purpose"], "");
    assert_eq!(template["page_size"], "A4");
    assert_eq!(template["letterhead_source"], "workspace");
    assert_eq!(template["required_fields"], json!(["f_nama", "f_nim", "f_prodi"]));
    assert_eq!(template["blocks"].as_array().expect("blocks").len(), 7);
    assert_eq!(template["revision"], 1);

    // Submissions across sample pages.
    let page_submission_counts = [
        ("sample-beasiswa-2026", 14_i64),
        ("sample-magang-2026", 10),
        ("sample-survei-akademik", 10),
        ("sample-seminar-2026", 8),
        ("sample-organisasi-2026", 10),
        ("sample-surat-aktif", 8),
    ];
    for (slug, expected_count) in page_submission_counts {
        let page_id = &page_ids[slug];
        let response = app
            .get(format!("/api/v1/assets/{page_id}/submissions?limit=100"))
            .token(DEMO_API_TOKEN)
            .await;
        response.assert_ok();
        let body = response.json();
        assert_eq!(body["total"], expected_count, "submission count for {slug}");
        let submissions = body["submissions"].as_array().expect("submissions");
        assert_eq!(submissions.len() as i64, expected_count);
        for submission in submissions {
            assert_eq!(submission["is_sample"], true);
            assert_eq!(submission["asset_id"], page_id.as_str());
            assert_eq!(submission["workspace_id"], DEMO_WORKSPACE_ID);
            assert_eq!(submission["project_id"], sample_project_id.as_str());
            assert!(
                submission["client_ip"]
                    .as_str()
                    .expect("client ip")
                    .starts_with("203.0.113.")
            );
            assert!(
                submission["receipt_number"]
                    .as_str()
                    .expect("receipt number")
                    .starts_with("RC-")
            );
            assert!(submission["user_agent"].as_str().is_some_and(|ua| !ua.is_empty()));
            let answers = submission["answers"].as_object().expect("answers");
            assert!(!answers.is_empty());
            for answer in answers.values() {
                assert!(answer.get("field_id").is_some());
                assert!(answer.get("type").is_some());
                assert!(answer.get("label").is_some());
                assert!(answer.get("value").is_some());
                assert_eq!(answer["pin_protected"], false);
                assert!(answer.get("sensitive").is_some());
            }
            match submission["status"].as_str().expect("status") {
                "approved" => {
                    assert_eq!(submission["review_stage"], "approved");
                    assert_eq!(submission["review_revision"], 3);
                    assert!(submission.get("review_reason").is_none());
                }
                "rejected" => {
                    assert_eq!(submission["review_stage"], "rejected");
                    assert_eq!(submission["review_revision"], 3);
                    assert!(
                        !submission["review_reason"]
                            .as_str()
                            .expect("rejection reason")
                            .is_empty()
                    );
                }
                "pending" => {
                    assert!(matches!(
                        submission["review_stage"].as_str(),
                        Some("received" | "in_review")
                    ));
                }
                other => panic!("unexpected sample submission status {other}"),
            }
        }
    }

    let beasiswa_page_id = &page_ids["sample-beasiswa-2026"];
    let beasiswa_submissions = app
        .get(format!("/api/v1/assets/{beasiswa_page_id}/submissions?limit=100"))
        .token(DEMO_API_TOKEN)
        .await;
    beasiswa_submissions.assert_ok();
    let beasiswa_list = beasiswa_submissions.json()["submissions"]
        .as_array()
        .expect("beasiswa submissions")
        .clone();
    let approved = beasiswa_list
        .iter()
        .find(|submission| submission["status"] == "approved")
        .expect("approved sample submission");
    let rejected = beasiswa_list
        .iter()
        .find(|submission| submission["status"] == "rejected")
        .expect("rejected sample submission");
    assert_eq!(rejected["review_stage"], "rejected");
    assert!(!rejected["review_reason"].as_str().expect("rejection reason").is_empty());
    let email_answer = approved["answers"]
        .as_object()
        .expect("approved answers")
        .values()
        .find(|answer| answer["type"] == "email")
        .expect("email answer");
    assert!(email_answer["sensitive"].as_bool().expect("sensitive flag"));
    assert!(
        email_answer["value"]
            .as_str()
            .expect("email value")
            .ends_with("@example.test")
    );
    let approved_detail = app
        .get(format!(
            "/api/v1/assets/{beasiswa_page_id}/submissions/{}",
            approved["id"].as_str().expect("submission id")
        ))
        .token(DEMO_API_TOKEN)
        .await;
    approved_detail
        .assert_ok()
        .assert_json_path("is_sample", true)
        .assert_json_path("status", "approved");

    let total_sample_submissions: i64 = db::query!(
        "SELECT count(*) AS count FROM submissions
         WHERE workspace_id = {workspace_id} AND is_sample = true"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(total_sample_submissions, 60);
    let non_sample_submissions: i64 = db::query!(
        "SELECT count(*) AS count FROM submissions
         WHERE workspace_id = {workspace_id} AND is_sample = false"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(non_sample_submissions, 0);
    let distinct_statuses: Vec<String> = db::query!(
        "SELECT DISTINCT status FROM submissions
         WHERE workspace_id = {workspace_id} AND is_sample = true
         ORDER BY status"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(
        distinct_statuses,
        vec!["approved".to_owned(), "pending".to_owned(), "rejected".to_owned()]
    );
    let distinct_stages: Vec<String> = db::query!(
        "SELECT DISTINCT review_stage FROM submissions
         WHERE workspace_id = {workspace_id} AND is_sample = true
         ORDER BY review_stage"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(
        distinct_stages,
        vec![
            "approved".to_owned(),
            "in_review".to_owned(),
            "received".to_owned(),
            "rejected".to_owned()
        ]
    );
    let unique_receipts: i64 = db::query!(
        "SELECT count(DISTINCT receipt_number) AS count FROM submissions
         WHERE workspace_id = {workspace_id} AND is_sample = true"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(unique_receipts, 60);
    let unique_keys: i64 = db::query!(
        "SELECT count(*) AS count FROM submissions
         WHERE workspace_id = {workspace_id} AND unique_key_value IS NOT NULL
           AND unique_key_value LIKE '%@example.test'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(unique_keys, 8);

    let times = db::query!(
        "SELECT created_at, updated_at FROM submissions
         WHERE workspace_id = {workspace_id} AND is_sample = true"
    )
    .select_as::<SubmissionTimeRow>()
    .await?;
    let now_seconds = laravel::now().timestamp().as_second();
    let mut min_created = i64::MAX;
    let mut max_created = i64::MIN;
    for row in &times {
        let created = row.created_at.as_second();
        let updated = row.updated_at.as_second();
        assert!(created <= now_seconds + 5);
        assert!(
            now_seconds - created <= 14 * 86_400 + 60,
            "sample submission is older than 14 days"
        );
        assert!(updated <= now_seconds + 5);
        assert!(updated + 2 >= created, "updated_at should not precede created_at");
        min_created = min_created.min(created);
        max_created = max_created.max(created);
    }
    assert!(
        max_created - min_created >= 5 * 86_400,
        "sample submissions should span several days"
    );

    // Delete via the API so the generated files are removed from disk.
    let deleted = delete_api(&app, DEMO_API_TOKEN, true).await;
    assert_eq!(deleted["deleted_items"], 19);
    assert_eq!(deleted["deleted_assets"], 9);
    assert_eq!(deleted["deleted_submissions"], 60);
    assert_eq!(deleted["deleted_datasets"], 2);
    assert_eq!(deleted["deleted_option_lists"], 2);
    assert_eq!(deleted["deleted_library_assets"], 4);
    assert_eq!(deleted["deleted_document_templates"], 1);
    assert_eq!(deleted["deleted_project"], true);
    for path in &sample_file_paths {
        assert!(!path.exists(), "sample file should be removed: {}", path.display());
    }
    assert_eq!(status_of(&app, DEMO_API_TOKEN).await["exists"], false);

    Ok(())
}

#[laravel::test]
async fn delete_requires_confirmation_and_removes_only_registered_sample_data(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let real = seed_real_workspace_data(&app, DEMO_API_TOKEN).await;
    let real_library_uuid = Uuid::parse_str(&real.library_id).expect("real library uuid");

    let generated = generate_api(&app, DEMO_API_TOKEN).await;
    assert_eq!(generated["exists"], true);
    assert_eq!(generated["items_count"], 19);
    assert_eq!(generated["submissions_count"], 60);

    let library_rows = workspace_library_rows(workspace_id).await?;
    assert_eq!(library_rows.len(), 5);
    let sample_paths: Vec<PathBuf> = library_rows
        .iter()
        .filter(|row| row.id != real_library_uuid)
        .map(|row| disk_path(&row.storage_path))
        .collect();
    assert_eq!(sample_paths.len(), 4);
    for path in &sample_paths {
        assert!(
            path.exists(),
            "sample file should exist before delete: {}",
            path.display()
        );
    }

    // Missing, false, empty, and malformed confirmation are rejected without deleting anything.
    let missing = app
        .post("/api/v1/workspace/sample-data/delete")
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await;
    missing
        .assert_bad_request()
        .assert_json_path("code", "CONFIRMATION_REQUIRED")
        .assert_json_path("message", "Confirmation required to delete sample data.");
    let declined = app
        .post("/api/v1/workspace/sample-data/delete")
        .token(DEMO_API_TOKEN)
        .json(json!({ "acknowledge": false }))
        .await;
    declined
        .assert_bad_request()
        .assert_json_path("code", "CONFIRMATION_REQUIRED");
    let empty = app
        .post("/api/v1/workspace/sample-data/delete")
        .token(DEMO_API_TOKEN)
        .await;
    empty
        .assert_bad_request()
        .assert_json_path("code", "CONFIRMATION_REQUIRED");
    let malformed = app
        .post("/api/v1/workspace/sample-data/delete")
        .token(DEMO_API_TOKEN)
        .json(json!({ "acknowledge": "yes" }))
        .await;
    malformed.assert_bad_request().assert_json_path("code", "INVALID_BODY");
    let after_rejections = status_of(&app, DEMO_API_TOKEN).await;
    assert_eq!(after_rejections["exists"], true);
    assert_eq!(after_rejections["items_count"], 19);
    assert_eq!(after_rejections["submissions_count"], 60);

    let deleted = delete_api(&app, DEMO_API_TOKEN, true).await;
    assert_eq!(
        deleted,
        json!({
            "deleted_items": 19,
            "deleted_assets": 9,
            "deleted_submissions": 60,
            "deleted_datasets": 2,
            "deleted_option_lists": 2,
            "deleted_library_assets": 4,
            "deleted_document_templates": 1,
            "deleted_project": true,
        })
    );
    assert_eq!(
        status_of(&app, DEMO_API_TOKEN).await,
        json!({
            "exists": false,
            "items_count": 0,
            "published_pages_count": 0,
            "links_count": 0,
            "datasets_count": 0,
            "option_lists_count": 0,
            "library_assets_count": 0,
            "document_templates_count": 0,
            "submissions_count": 0,
            "project_name": null,
            "generated_at": null,
        })
    );

    for path in &sample_paths {
        assert!(!path.exists(), "sample file should be removed: {}", path.display());
    }
    assert!(disk_path(&real.library_storage_path).exists());

    // Sample entities are gone from public and internal APIs.
    app.get("/api/v1/public/pages/sample-beasiswa-2026")
        .await
        .assert_not_found();
    app.get("/api/v1/public/links/sample-beasiswa").await.assert_not_found();
    let remaining_pages = app.get("/api/v1/pages").token(DEMO_API_TOKEN).await;
    remaining_pages.assert_ok();
    let remaining_pages_json = remaining_pages.json();
    let remaining_page_list = remaining_pages_json["pages"].as_array().expect("pages");
    assert_eq!(remaining_page_list.len(), 1);
    assert_eq!(remaining_page_list[0]["id"], real.page_id.as_str());
    let remaining_links = app.get("/api/v1/assets?type=link").token(DEMO_API_TOKEN).await;
    remaining_links.assert_ok();
    let remaining_links_json = remaining_links.json();
    assert_eq!(remaining_links_json["assets"].as_array().expect("assets").len(), 1);
    let sample_traffic: i64 = db::query!(
        "SELECT count(*) AS count FROM traffic_events
         WHERE workspace_id = {workspace_id} AND source = 'sample'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(sample_traffic, 0);

    app.assert_database_count("sample_data_items", 0).await;
    app.assert_database_count("assets", 2).await;
    app.assert_database_count("datasets", 1).await;
    app.assert_database_count("option_lists", 1).await;
    app.assert_database_count("library_assets", 1).await;
    app.assert_database_count("document_templates", 0).await;
    app.assert_database_count("submissions", 1).await;
    app.assert_database_count("projects", 4).await;

    // Real workspace data is untouched and remains readable.
    app.get(format!("/api/v1/projects/{}", real.project_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("name", "Proyek Asli");
    app.get(format!("/api/v1/pages/{}", real.page_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.title", "Formulir Asli");
    app.get("/api/v1/public/pages/formulir-asli")
        .await
        .assert_ok()
        .assert_json_path("title", "Formulir Asli");
    app.get(format!("/api/v1/assets/{}", real.link_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.title", "Tautan Asli");
    app.get("/api/v1/public/links/tautan-asli")
        .await
        .assert_ok()
        .assert_json_path("slug", "tautan-asli");
    app.get(format!("/api/v1/datasets/{}", real.dataset_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("dataset.title", "Dataset Asli");
    let real_option_lists = app.get("/api/v1/option-lists").token(DEMO_API_TOKEN).await;
    real_option_lists.assert_ok();
    let real_option_json = real_option_lists.json();
    let real_options = real_option_json["option_lists"].as_array().expect("option lists");
    assert_eq!(real_options.len(), 1);
    assert_eq!(real_options[0]["name"], "Kategori Asli");
    app.get(format!("/api/v1/library-assets/{}", real.library_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("name", "asli.txt");
    let real_download = app
        .get(format!("/api/v1/library-assets/{}/download", real.library_id))
        .token(DEMO_API_TOKEN)
        .await;
    real_download.assert_ok();
    assert_eq!(real_download.text(), "Data asli workspace\n");
    let real_page_submissions = app
        .get(format!("/api/v1/assets/{}/submissions", real.page_id))
        .token(DEMO_API_TOKEN)
        .await;
    real_page_submissions.assert_ok();
    let real_submissions_json = real_page_submissions.json();
    let real_submissions = real_submissions_json["submissions"].as_array().expect("submissions");
    assert_eq!(real_submissions.len(), 1);
    assert_eq!(real_submissions[0]["id"], real.submission_id.as_str());
    assert_eq!(real_submissions[0]["is_sample"], false);
    app.get(format!(
        "/api/v1/assets/{}/submissions/{}",
        real.page_id, real.submission_id
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("is_sample", false);

    // Service-level safety: deleting again is a zero result with no audit entry.
    let second = delete_api(&app, DEMO_API_TOKEN, true).await;
    assert_eq!(
        second,
        json!({
            "deleted_items": 0,
            "deleted_assets": 0,
            "deleted_submissions": 0,
            "deleted_datasets": 0,
            "deleted_option_lists": 0,
            "deleted_library_assets": 0,
            "deleted_document_templates": 0,
            "deleted_project": false,
        })
    );
    let deleted_audits: i64 = db::query!(
        "SELECT count(*) AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'sample_data_deleted'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(deleted_audits, 1);

    let _ = std::fs::remove_file(disk_path(&real.library_storage_path));
    Ok(())
}

#[laravel::test]
async fn delete_keeps_sample_project_when_real_data_still_references_it(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let generated = generate_api(&app, DEMO_API_TOKEN).await;
    assert_eq!(generated["exists"], true);
    assert_eq!(generated["items_count"], 19);

    let pages = app.get("/api/v1/pages").token(DEMO_API_TOKEN).await;
    pages.assert_ok();
    let pages_json = pages.json();
    let sample_pages = pages_json["pages"].as_array().expect("pages");
    let sample_project_id = sample_pages[0]["project_id"].as_str().expect("project id").to_owned();

    let real_page = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": sample_project_id,
            "title": "Halaman Asli di Proyek Contoh",
            "slug": "halaman-asli-contoh",
            "initial_draft": {
                "fields": [{ "id": "f_nama", "type": "short", "label": "Nama", "required": true }]
            }
        }))
        .await;
    real_page.assert_created();
    let real_page_id = real_page.json()["asset"]["id"].as_str().expect("page id").to_owned();
    app.post(format!("/api/v1/pages/{real_page_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let deleted = delete_api(&app, DEMO_API_TOKEN, true).await;
    assert_eq!(deleted["deleted_items"], 19);
    assert_eq!(deleted["deleted_assets"], 9);
    assert_eq!(deleted["deleted_submissions"], 60);
    assert_eq!(deleted["deleted_document_templates"], 1);
    assert_eq!(deleted["deleted_project"], false);

    // The real page and the retained sample project remain intact.
    app.get(format!("/api/v1/pages/{real_page_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.title", "Halaman Asli di Proyek Contoh");
    app.get("/api/v1/public/pages/halaman-asli-contoh")
        .await
        .assert_ok()
        .assert_json_path("title", "Halaman Asli di Proyek Contoh");
    app.get(format!("/api/v1/projects/{sample_project_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("name", "Contoh Kampus — Data Sample");
    app.get("/api/v1/public/pages/sample-beasiswa-2026")
        .await
        .assert_not_found();

    let after = status_of(&app, DEMO_API_TOKEN).await;
    assert_eq!(after["exists"], false);
    assert_eq!(after["items_count"], 0);
    assert_eq!(after["project_name"], json!(null));
    app.assert_database_count("sample_data_items", 0).await;
    app.assert_database_count("projects", 4).await;
    app.assert_database_count("assets", 1).await;
    app.assert_database_count("submissions", 0).await;
    app.assert_database_count("library_assets", 0).await;
    app.assert_database_count("document_templates", 0).await;
    app.assert_database_count("datasets", 0).await;
    app.assert_database_count("option_lists", 0).await;

    Ok(())
}

#[laravel::test]
async fn sample_data_delete_is_scoped_to_the_current_workspace(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_a = demo_id(DEMO_WORKSPACE_ID);
    let workspace_b = create_workspace("Kampus Lain", "kampus-lain").await?;
    let admin_b = create_member(workspace_b, "admin.b@nuralink.test", "Admin B", "admin", &[]).await?;
    let token_b = "sample-workspace-b-token";
    create_api_token(admin_b.user.id, workspace_b, token_b).await?;

    let status_a = generate_api(&app, DEMO_API_TOKEN).await;
    assert_eq!(status_a["exists"], true);
    assert_eq!(status_a["items_count"], 19);
    let status_b = generate_api(&app, token_b).await;
    assert_eq!(status_b["exists"], true);
    assert_eq!(status_b["items_count"], 19);
    assert_eq!(status_b["submissions_count"], 60);

    // Workspace A keeps the base slugs.
    let a_pages = app.get("/api/v1/pages").token(DEMO_API_TOKEN).await;
    a_pages.assert_ok();
    let a_pages_json = a_pages.json();
    let a_page_slugs: Vec<String> = a_pages_json["pages"]
        .as_array()
        .expect("pages")
        .iter()
        .map(|page| page["slug"].as_str().expect("slug").to_owned())
        .collect();
    assert_eq!(a_page_slugs.len(), 6);
    for slug in SAMPLE_PAGE_SLUGS {
        assert!(
            a_page_slugs.iter().any(|candidate| candidate == slug),
            "workspace A should keep base slug {slug}"
        );
    }

    // Workspace B receives workspace-suffixed slugs because published slugs are globally unique.
    let b_pages = app.get("/api/v1/pages").token(token_b).await;
    b_pages.assert_ok();
    let b_pages_json = b_pages.json();
    let b_page_list = b_pages_json["pages"].as_array().expect("pages").clone();
    assert_eq!(b_page_list.len(), 6);
    let b_page_slugs: Vec<String> = b_page_list
        .iter()
        .map(|page| page["slug"].as_str().expect("slug").to_owned())
        .collect();
    for slug in &b_page_slugs {
        assert!(slug.starts_with("sample-"));
        assert!(
            !SAMPLE_PAGE_SLUGS.contains(&slug.as_str()),
            "workspace B slug should not collide with workspace A: {slug}"
        );
    }
    let b_beasiswa_page = b_page_list
        .iter()
        .find(|page| {
            page["slug"]
                .as_str()
                .is_some_and(|slug| slug.starts_with("sample-beasiswa-2026"))
        })
        .expect("workspace B beasiswa page");
    let b_beasiswa_slug = b_beasiswa_page["slug"].as_str().expect("slug").to_owned();
    let b_beasiswa_page_id = b_beasiswa_page["id"].as_str().expect("page id").to_owned();
    assert_ne!(b_beasiswa_slug, "sample-beasiswa-2026");

    let b_links = app.get("/api/v1/assets?type=link").token(token_b).await;
    b_links.assert_ok();
    let b_links_json = b_links.json();
    let b_link_list = b_links_json["assets"].as_array().expect("links");
    assert_eq!(b_link_list.len(), 3);
    for link in b_link_list {
        let slug = link["slug"].as_str().expect("link slug");
        assert!(slug.starts_with("sample-"));
        assert!(!SAMPLE_LINK_SLUGS.contains(&slug));
    }

    // Both workspaces' libraries live on disk, and public pages resolve independently.
    let a_files = workspace_library_rows(workspace_a).await?;
    let b_files = workspace_library_rows(workspace_b).await?;
    assert_eq!(a_files.len(), 4);
    assert_eq!(b_files.len(), 4);
    let a_file_paths: Vec<PathBuf> = a_files.iter().map(|row| disk_path(&row.storage_path)).collect();
    for row in a_files.iter().chain(b_files.iter()) {
        assert!(disk_path(&row.storage_path).exists(), "missing {}", row.storage_path);
    }
    app.get("/api/v1/public/pages/sample-beasiswa-2026")
        .await
        .assert_ok()
        .assert_json_path("slug", "sample-beasiswa-2026");
    app.get(format!("/api/v1/public/pages/{b_beasiswa_slug}"))
        .await
        .assert_ok()
        .assert_json_path("slug", b_beasiswa_slug.as_str());

    // Deleting workspace A leaves workspace B untouched.
    let deleted_a = delete_api(&app, DEMO_API_TOKEN, true).await;
    assert_eq!(deleted_a["deleted_items"], 19);
    assert_eq!(deleted_a["deleted_assets"], 9);
    assert_eq!(deleted_a["deleted_submissions"], 60);
    assert_eq!(deleted_a["deleted_project"], true);
    for path in &a_file_paths {
        assert!(!path.exists(), "workspace A file should be removed: {}", path.display());
    }
    assert_eq!(status_of(&app, DEMO_API_TOKEN).await["exists"], false);

    let b_status = status_of(&app, token_b).await;
    assert_eq!(b_status["exists"], true);
    assert_eq!(b_status["items_count"], 19);
    assert_eq!(b_status["published_pages_count"], 6);
    assert_eq!(b_status["links_count"], 3);
    assert_eq!(b_status["datasets_count"], 2);
    assert_eq!(b_status["option_lists_count"], 2);
    assert_eq!(b_status["library_assets_count"], 4);
    assert_eq!(b_status["document_templates_count"], 1);
    assert_eq!(b_status["submissions_count"], 60);
    assert_eq!(b_status["project_name"], "Contoh Kampus — Data Sample");

    let b_pages_after = app.get("/api/v1/pages").token(token_b).await;
    b_pages_after.assert_ok();
    let b_pages_after_json = b_pages_after.json();
    assert_eq!(b_pages_after_json["pages"].as_array().expect("pages").len(), 6);
    let b_datasets_after = app.get("/api/v1/datasets").token(token_b).await;
    b_datasets_after.assert_ok();
    let b_datasets_json = b_datasets_after.json();
    assert_eq!(b_datasets_json["datasets"].as_array().expect("datasets").len(), 2);
    let b_options_after = app.get("/api/v1/option-lists").token(token_b).await;
    b_options_after.assert_ok();
    let b_options_json = b_options_after.json();
    assert_eq!(b_options_json["option_lists"].as_array().expect("options").len(), 2);
    let b_library_after = app.get("/api/v1/library-assets").token(token_b).await;
    b_library_after.assert_ok();
    let b_library_json = b_library_after.json();
    let b_library_list = b_library_json["assets"].as_array().expect("assets").clone();
    assert_eq!(b_library_list.len(), 4);
    let b_library_id = b_library_list[0]["id"].as_str().expect("library id");
    let b_download = app
        .get(format!("/api/v1/library-assets/{b_library_id}/download"))
        .token(token_b)
        .await;
    b_download.assert_ok();
    for row in &b_files {
        assert!(disk_path(&row.storage_path).exists());
    }
    let b_submissions = app
        .get(format!("/api/v1/assets/{b_beasiswa_page_id}/submissions?limit=100"))
        .token(token_b)
        .await;
    b_submissions.assert_ok().assert_json_path("total", 14);
    app.get(format!("/api/v1/public/pages/{b_beasiswa_slug}"))
        .await
        .assert_ok();
    app.get("/api/v1/public/pages/sample-beasiswa-2026")
        .await
        .assert_not_found();

    // Deleting workspace B afterwards cleans up its files and leaves both registries empty.
    let deleted_b = delete_api(&app, token_b, true).await;
    assert_eq!(deleted_b["deleted_items"], 19);
    assert_eq!(deleted_b["deleted_project"], true);
    for row in &b_files {
        assert!(!disk_path(&row.storage_path).exists());
    }
    assert_eq!(status_of(&app, token_b).await["exists"], false);
    app.assert_database_count("sample_data_items", 0).await;
    app.assert_database_count("projects", 3).await;

    Ok(())
}

#[laravel::test]
async fn web_settings_sample_data_generate_and_delete_flow(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let initial = app.get("/settings/sample-data").acting_as(&admin).await;
    initial
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "sample-data")
        .has("sample_data")
        .equals("sample_data.exists", false)
        .equals("sample_data.items_count", 0)
        .equals("sample_data.published_pages_count", 0)
        .equals("sample_data.links_count", 0)
        .equals("sample_data.datasets_count", 0)
        .equals("sample_data.option_lists_count", 0)
        .equals("sample_data.library_assets_count", 0)
        .equals("sample_data.document_templates_count", 0)
        .equals("sample_data.submissions_count", 0)
        .equals("sample_data.project_name", json!(null))
        .equals("sample_data.generated_at", json!(null));
    app.get("/settings/sample_data")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "sample-data")
        .equals("sample_data.exists", false);

    let generated = app
        .post("/settings/sample-data/generate")
        .acting_as(&admin)
        .json(json!({}))
        .await;
    generated.assert_redirect_to("/settings/sample-data");

    let page = app
        .get("/settings/sample-data")
        .acting_as(&admin)
        .with_cookies_from(&generated)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "sample-data")
        .equals("sample_data.exists", true)
        .equals("sample_data.items_count", 19)
        .equals("sample_data.published_pages_count", 6)
        .equals("sample_data.links_count", 3)
        .equals("sample_data.datasets_count", 2)
        .equals("sample_data.option_lists_count", 2)
        .equals("sample_data.library_assets_count", 4)
        .equals("sample_data.document_templates_count", 1)
        .equals("sample_data.submissions_count", 60)
        .equals("sample_data.project_name", "Contoh Kampus — Data Sample")
        .has("sample_data.generated_at")
        .flash("toast", "Data contoh berhasil dibuat.");

    // Confirmation failures never delete data.
    let missing = app
        .post("/settings/sample-data/delete")
        .acting_as(&admin)
        .json(json!({}))
        .await;
    missing
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.acknowledge", |message: String| !message.is_empty());
    let declined_form = app
        .post("/settings/sample-data/delete")
        .acting_as(&admin)
        .from("/settings/sample-data")
        .form([("acknowledge", "false")])
        .await;
    declined_form.assert_redirect_back_with_errors(&["acknowledge"]);
    let declined_json = app
        .post("/settings/sample-data/delete")
        .acting_as(&admin)
        .from("/settings/sample-data")
        .header("content-type", "application/json")
        .body("{}")
        .await;
    declined_json.assert_redirect_back_with_errors(&["acknowledge"]);
    app.get("/settings/sample-data")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("sample_data.exists", true)
        .equals("sample_data.items_count", 19);

    let library_rows = workspace_library_rows(workspace_id).await?;
    assert_eq!(library_rows.len(), 4);
    let file_paths: Vec<PathBuf> = library_rows.iter().map(|row| disk_path(&row.storage_path)).collect();

    let deleted = app
        .post("/settings/sample-data/delete")
        .acting_as(&admin)
        .json(json!({ "acknowledge": true }))
        .await;
    deleted.assert_redirect_to("/settings/sample-data");
    let after = app
        .get("/settings/sample-data")
        .acting_as(&admin)
        .with_cookies_from(&deleted)
        .await;
    after
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "sample-data")
        .equals("sample_data.exists", false)
        .equals("sample_data.items_count", 0)
        .equals("sample_data.project_name", json!(null))
        .flash(
            "toast",
            "Data contoh berhasil dihapus. Data asli workspace tidak tersentuh.",
        );
    for path in &file_paths {
        assert!(!path.exists(), "sample file should be removed: {}", path.display());
    }

    // Form-encoded acknowledgement is accepted as well.
    let regenerated = app
        .post("/settings/sample-data/generate")
        .acting_as(&admin)
        .json(json!({}))
        .await;
    regenerated.assert_redirect_to("/settings/sample-data");
    let deleted_form = app
        .post("/settings/sample-data/delete")
        .acting_as(&admin)
        .form([("acknowledge", "true")])
        .await;
    deleted_form.assert_redirect_to("/settings/sample-data");
    let after_form = app
        .get("/settings/sample-data")
        .acting_as(&admin)
        .with_cookies_from(&deleted_form)
        .await;
    after_form
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("sample_data.exists", false)
        .flash(
            "toast",
            "Data contoh berhasil dihapus. Data asli workspace tidak tersentuh.",
        );
    let remaining_files: i64 =
        db::query!("SELECT count(*) AS count FROM library_assets WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(remaining_files, 0);

    Ok(())
}

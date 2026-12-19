mod support;

use app::auth::Principal;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::message_templates;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_workspace, demo_id, principal, seed_demo, update_document_settings_api,
};

const SUPER_TOKEN: &str = "backup-super-admin-token";
const RESTORE_PHRASE: &str = "RESTORE WORKSPACE";
const TOAST: &str = "Backup berhasil dipulihkan. Data workspace telah diganti.";

async fn create_super_admin(workspace_id: Uuid, email: &str, token: &str) -> laravel::Result<Principal> {
    let member = create_member(workspace_id, email, "Super Admin", "super_admin", &[]).await?;
    create_api_token(member.user.id, workspace_id, token).await?;
    Ok(member)
}

async fn fetch_archive(app: &Application, token: &str) -> Value {
    let response = app.get("/api/v1/workspace/backups/export").token(token).await;
    response.assert_ok();
    response.json()
}

fn stock_templates_value() -> Value {
    serde_json::to_value(message_templates::stock_templates()).expect("stock templates serialize")
}

struct SeededContent {
    project_id: String,
    page_id: String,
    page_slug: String,
    submission_id: String,
    receipt_number: String,
    link_id: String,
    link_slug: String,
    dataset_id: String,
    option_list_id: String,
    template_id: String,
    issued_document_id: String,
    letter_number: String,
    traffic_event_id: String,
    export_job_id: String,
}

async fn seed_content(app: &Application, token: &str) -> laravel::Result<SeededContent> {
    let workspace_uuid = demo_id(DEMO_WORKSPACE_ID);
    let admin_uuid = demo_id(DEMO_ADMIN_ID);

    let project = app
        .post("/api/v1/projects")
        .token(token)
        .json(json!({
            "name": "Proyek Backup",
            "description": "Proyek untuk pengujian backup.",
            "color": "#0ea5e9",
        }))
        .await;
    project.assert_created();
    let project_id = project.json()["id"].as_str().expect("project id").to_owned();

    let page = app
        .post("/api/v1/pages")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "title": "Formulir Backup",
            "description": "Halaman backup.",
            "slug": "backup-form",
            "initial_draft": {
                "fields": [{ "id": "f_nama", "type": "short", "label": "Nama", "required": true }],
                "settings": { "collect_responses": true, "receipt": true }
            }
        }))
        .await;
    page.assert_created();
    let page_id = page.json()["asset"]["id"].as_str().expect("page id").to_owned();
    let published_page = app.post(format!("/api/v1/pages/{page_id}/publish")).token(token).await;
    published_page.assert_ok();
    let page_slug = published_page.json()["asset"]["slug"]
        .as_str()
        .expect("page slug")
        .to_owned();

    let submission = app
        .post(format!("/api/v1/public/pages/{page_slug}/submit"))
        .json(json!({ "answers": { "f_nama": "Siti Backup" } }))
        .await;
    submission.assert_created();
    let submission_id = submission.json()["receipt"]["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    let receipt_number = submission.json()["receipt"]["receipt_number"]
        .as_str()
        .expect("receipt number")
        .to_owned();

    let link = app
        .post("/api/v1/assets")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "title": "Tautan Backup",
            "slug": "backup-tautan",
            "initial_draft": { "link": { "target": "https://example.com/backup" } }
        }))
        .await;
    link.assert_created();
    let link_id = link.json()["asset"]["id"].as_str().expect("link id").to_owned();
    let published_link = app.post(format!("/api/v1/assets/{link_id}/publish")).token(token).await;
    published_link.assert_ok();
    let link_slug = published_link.json()["asset"]["slug"]
        .as_str()
        .expect("link slug")
        .to_owned();

    let dataset = app
        .post("/api/v1/datasets")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "title": "Dataset Backup",
            "key_column": "Kode",
            "columns": ["Kode", "Nama"],
            "rows": [{ "Kode": "B1", "Nama": "Backup" }]
        }))
        .await;
    dataset.assert_created();
    let dataset_id = dataset.json()["dataset"]["id"].as_str().expect("dataset id").to_owned();

    let option = app
        .post("/api/v1/option-lists")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "name": "Opsi Backup",
            "options": ["A", "B"]
        }))
        .await;
    option.assert_created();
    let option_list_id = option.json()["id"].as_str().expect("option list id").to_owned();

    app.put("/api/v1/workspace/message-templates")
        .token(token)
        .json(json!({ "revision": 0, "templates": stock_templates_value() }))
        .await
        .assert_ok();
    update_document_settings_api(app, token, json!({ "default_city": "Bandung" })).await;
    app.patch("/api/v1/workspace/features/pages")
        .token(token)
        .json(json!({ "enabled": false }))
        .await
        .assert_ok();

    let page_uuid = Uuid::parse_str(&page_id).expect("page uuid");
    let project_uuid = Uuid::parse_str(&project_id).expect("project uuid");
    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");
    let template_id = laravel::str::uuid7();
    let issued_document_id = laravel::str::uuid7();
    let letter_number = "001/BACKUP/2026";
    let traffic_event_id = laravel::str::uuid7();
    let export_job_id = laravel::str::uuid7();

    db::query!(
        "INSERT INTO document_templates (id, workspace_id, asset_id, owner_id, name, created_at, updated_at)
         VALUES ({template_id}, {workspace_uuid}, {page_uuid}, {admin_uuid}, 'Template Backup', now(), now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO issued_documents
         (id, workspace_id, asset_id, submission_id, document_template_id, template_name, letter_number,
          letter_date, format, issued_by, issued_by_name, metadata)
         VALUES ({issued_document_id}, {workspace_uuid}, {page_uuid}, {submission_uuid}, {template_id},
                 'Surat Backup', {letter_number}, '2026-12-17', 'print', {admin_uuid}, 'Admin Nuralink', '{{}}'::jsonb)"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO traffic_events (id, workspace_id, project_id, asset_id, event_type, target_url)
         VALUES ({traffic_event_id}, {workspace_uuid}, {project_uuid}, {page_uuid}, 'view', '')"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO export_jobs
         (id, workspace_id, project_id, asset_id, requester_id, format, status, storage_path, file_name, expires_at)
         VALUES ({export_job_id}, {workspace_uuid}, {project_uuid}, {page_uuid}, {admin_uuid}, 'csv', 'completed', '',
                 'backup.csv', now() + interval '1 day')"
    )
    .insert()
    .await?;

    Ok(SeededContent {
        project_id,
        page_id,
        page_slug,
        submission_id,
        receipt_number,
        link_id,
        link_slug,
        dataset_id,
        option_list_id,
        template_id: template_id.to_string(),
        issued_document_id: issued_document_id.to_string(),
        letter_number: letter_number.to_owned(),
        traffic_event_id: traffic_event_id.to_string(),
        export_job_id: export_job_id.to_string(),
    })
}

async fn upload_library_asset(app: &Application, token: &str, name: &str, bytes: &[u8]) -> String {
    let response = app
        .post(format!("/api/v1/library-assets?name={name}"))
        .token(token)
        .header("content-type", "application/octet-stream")
        .body(bytes.to_vec())
        .await;
    response.assert_created();
    response.json()["id"].as_str().expect("library id").to_owned()
}

#[derive(Debug, PartialEq, Eq, db::FromRow)]
struct WorkspaceStateRow {
    name: String,
    slug: String,
    timezone: String,
    google_auth_allowed_domain: String,
    google_oauth_client_id: String,
    google_oauth_client_secret_enc: String,
    google_oauth_redirect_uri: String,
}

async fn workspace_state(workspace_id: Uuid) -> laravel::Result<WorkspaceStateRow> {
    db::query!(
        "SELECT name, slug, timezone, google_auth_allowed_domain, google_oauth_client_id,
                google_oauth_client_secret_enc, google_oauth_redirect_uri
         FROM workspaces
         WHERE id = {workspace_id}"
    )
    .select_one_as::<WorkspaceStateRow>()
    .await?
    .ok_or_else(|| laravel::Error::msg("workspace missing"))
}

#[laravel::test]
async fn backup_endpoints_require_super_admin_and_authentication(app: Application) -> laravel::Result<()> {
    app.get("/api/v1/workspace/backups/export").await.assert_unauthorized();
    app.post("/api/v1/workspace/backups/preview")
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.post("/api/v1/workspace/backups/restore")
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.get("/settings/backup").await.assert_redirect_to("/login");
    app.get("/settings/backup/export").await.assert_redirect_to("/login");
    app.post("/settings/backup/restore").await.assert_redirect_to("/login");

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let editor_token = "backup-editor-token";
    create_api_token(editor.user.id, workspace_id, editor_token).await?;
    let super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let archive = fetch_archive(&app, SUPER_TOKEN).await;

    for token in [DEMO_API_TOKEN, editor_token] {
        app.get("/api/v1/workspace/backups/export")
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
        app.post("/api/v1/workspace/backups/preview")
            .token(token)
            .json(json!({ "backup": archive }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
        app.post("/api/v1/workspace/backups/restore")
            .token(token)
            .json(json!({ "backup": archive, "acknowledge": true, "phrase": RESTORE_PHRASE }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    for user in [&admin, &editor] {
        app.get("/settings/backup/export")
            .acting_as(user)
            .await
            .assert_forbidden();
        app.post("/settings/backup/restore")
            .acting_as(user)
            .json(json!({ "backup": archive, "acknowledge": true, "phrase": RESTORE_PHRASE }))
            .await
            .assert_forbidden();
        app.post("/settings/backup/restore")
            .acting_as(user)
            .body("")
            .await
            .assert_forbidden();
    }

    app.get("/settings/backup")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "backup");
    app.get("/settings/backup").acting_as(&editor).await.assert_forbidden();
    app.get("/settings/backup")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "backup");

    Ok(())
}

#[laravel::test]
async fn export_returns_downloadable_archive_without_secrets_and_records_audit(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let _super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let content = seed_content(&app, DEMO_API_TOKEN).await?;
    let _library_id = upload_library_asset(&app, DEMO_API_TOKEN, "backup.txt", b"Pustaka backup\n").await;

    // Markers prove workspace OAuth secrets never leave the workspace.
    db::query!(
        "UPDATE workspaces
         SET google_oauth_client_id = 'google-client-marker', google_oauth_client_secret_enc = 'google-secret-marker'
         WHERE id = {workspace_id}"
    )
    .update()
    .await?;
    let stored_password_hash: Option<String> =
        db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {admin_id}")
            .select_one_as::<String>()
            .await?;
    let stored_password_hash = stored_password_hash.expect("admin password hash");

    let response = app.get("/api/v1/workspace/backups/export").token(SUPER_TOKEN).await;
    response
        .assert_ok()
        .assert_header("content-type", "application/json")
        .assert_header("cache-control", "no-store")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains(
            "content-disposition",
            "attachment; filename=\"nuralink-backup-psb-feb-ui-",
        )
        .assert_header_contains("content-disposition", ".json\"");
    let disposition = response.header("content-disposition").expect("content-disposition");
    let file_name = disposition
        .split("filename=\"")
        .nth(1)
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("attachment filename");
    let stamp = file_name
        .strip_prefix("nuralink-backup-psb-feb-ui-")
        .and_then(|rest| rest.strip_suffix(".json"))
        .expect("backup filename shape");
    assert_eq!(stamp.len(), 15, "UTC timestamp YYYYMMDD-HHMMSS");
    assert!(stamp.as_bytes()[8] == b'-');
    assert!(
        stamp
            .chars()
            .enumerate()
            .all(|(index, ch)| index == 8 || ch.is_ascii_digit())
    );

    let text = response.text();
    let archive: Value = serde_json::from_str(&text).expect("archive is valid JSON");
    assert_eq!(archive["schema_version"], 1);
    assert_eq!(archive["workspace_name"], "PSB FEB UI");
    assert!(
        archive["exported_at"]
            .as_str()
            .is_some_and(|value| value.ends_with('Z'))
    );
    assert_eq!(archive["summary"]["schema_version"], 1);
    assert_eq!(archive["summary"]["workspace_name"], "PSB FEB UI");
    assert_eq!(archive["summary"]["exported_at"], archive["exported_at"]);
    let counts = &archive["summary"]["counts"];
    assert_eq!(counts["projects"], 4);
    assert_eq!(counts["datasets"], 1);
    assert_eq!(counts["option_lists"], 1);
    assert_eq!(counts["assets"], 2);
    assert_eq!(counts["submissions"], 1);
    assert_eq!(counts["document_templates"], 1);
    assert_eq!(counts["features"], 1);
    assert_eq!(counts["message_templates"], 14);
    assert_eq!(counts.as_object().expect("counts object").len(), 8);

    let data = archive["data"].as_object().expect("data object");
    let mut data_keys: Vec<&str> = data.keys().map(String::as_str).collect();
    data_keys.sort_unstable();
    assert_eq!(
        data_keys,
        vec![
            "assets",
            "datasets",
            "document_settings",
            "document_templates",
            "features",
            "issued_documents",
            "message_templates",
            "option_lists",
            "projects",
            "sample_data_items",
            "submissions",
        ]
    );
    assert_eq!(data["projects"].as_array().expect("projects").len(), 4);
    assert_eq!(data["datasets"].as_array().expect("datasets").len(), 1);
    assert_eq!(data["datasets"][0]["versions"].as_array().expect("versions").len(), 1);
    assert_eq!(data["datasets"][0]["versions"][0]["rows"][0]["data"]["Kode"], "B1");
    assert_eq!(data["option_lists"].as_array().expect("option lists").len(), 1);
    assert_eq!(data["assets"].as_array().expect("assets").len(), 2);
    let page_entry = data["assets"]
        .as_array()
        .expect("assets")
        .iter()
        .find(|entry| entry["asset"]["id"] == content.page_id)
        .expect("page entry");
    assert!(page_entry["draft"].is_object());
    assert!(page_entry["draft"]["fields"].is_array());
    assert_eq!(page_entry["published_versions"].as_array().expect("versions").len(), 1);
    assert!(page_entry["asset"].get("workspace_id").is_none());
    assert!(page_entry["asset"].get("owner_id").is_some());
    let link_entry = data["assets"]
        .as_array()
        .expect("assets")
        .iter()
        .find(|entry| entry["asset"]["id"] == content.link_id)
        .expect("link entry");
    assert_eq!(link_entry["asset"]["slug"], content.link_slug);
    assert_eq!(data["submissions"].as_array().expect("submissions").len(), 1);
    assert_eq!(data["submissions"][0]["id"], content.submission_id);
    assert_eq!(data["submissions"][0]["receipt_number"], content.receipt_number);
    assert!(data["submissions"][0]["answers"].is_object());
    assert_eq!(data["document_templates"][0]["name"], "Template Backup");
    assert_eq!(data["issued_documents"].as_array().expect("issued").len(), 1);
    assert_eq!(data["issued_documents"][0]["letter_number"], content.letter_number);
    assert_eq!(data["issued_documents"][0]["document_template_id"], content.template_id);
    assert_eq!(
        data["message_templates"]["templates"]
            .as_array()
            .expect("templates")
            .len(),
        message_templates::stock_templates().len()
    );
    assert_eq!(data["document_settings"]["default_city"], "Bandung");
    assert_eq!(data["features"][0]["feature_key"], "pages");
    assert_eq!(data["features"][0]["is_enabled"], false);

    for forbidden in [
        "admin@nuralink.test",
        "editor@nuralink.test",
        "backup.super@nuralink.test",
        DEMO_API_TOKEN,
        SUPER_TOKEN,
        "google-client-marker",
        "google-secret-marker",
        &stored_password_hash,
        "password_credentials",
        "token_hash",
        "\"api_tokens\"",
        "\"memberships\"",
        "\"audit_events\"",
        "\"users\"",
        "\"library_assets\"",
        "\"workspace_invitations\"",
        "\"email_outbox\"",
        "\"sessions\"",
    ] {
        assert!(!text.contains(forbidden), "archive must not contain {forbidden}");
    }

    let workspace_key = DEMO_WORKSPACE_ID;
    let exported_events: i64 = db::query!(
        "SELECT count(*) FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'backup_exported' AND target_id = {workspace_key}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(exported_events, 1);
    Ok(())
}

#[laravel::test]
async fn preview_validates_archive_and_computes_counts_from_data(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let _super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let _content = seed_content(&app, DEMO_API_TOKEN).await?;
    let archive = fetch_archive(&app, SUPER_TOKEN).await;

    let preview = app
        .post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive }))
        .await;
    preview
        .assert_ok()
        .assert_json_path("summary", archive["summary"].clone());
    let warnings = preview.json()["warnings"].as_array().expect("warnings").clone();
    assert_eq!(warnings.len(), 2);
    assert!(
        warnings
            .iter()
            .all(|warning| warning.as_str().is_some_and(|text| !text.is_empty()))
    );
    assert_eq!(preview.json()["summary"]["counts"]["projects"], 4);
    assert_eq!(preview.json()["summary"]["counts"]["submissions"], 1);

    // Preview ignores stale counts in the archive's own summary and counts the arrays instead.
    let mut tampered = archive.clone();
    tampered["summary"]["counts"]["projects"] = json!(999);
    tampered["summary"]["counts"]["message_templates"] = json!(999);
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": tampered }))
        .await
        .assert_ok()
        .assert_json_path("summary.counts.projects", 4)
        .assert_json_path("summary.counts.message_templates", 14);

    let mut bad_version = archive.clone();
    bad_version["schema_version"] = json!(2);
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": bad_version }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.backup", "unsupported backup schema version: 2");

    let mut missing_data = archive.clone();
    missing_data.as_object_mut().expect("archive object").remove("data");
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": missing_data }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where::<String>("field_errors.backup", |message| {
            message.starts_with("invalid backup archive:")
        });

    let mut wrong_projects = archive.clone();
    wrong_projects["data"]["projects"] = json!("not-an-array");
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": wrong_projects }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where::<String>("field_errors.backup", |message| {
            message.starts_with("invalid backup archive:")
        });

    let mut bad_project_id = archive.clone();
    bad_project_id["data"]["projects"][0]["id"] = json!("not-a-uuid");
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": bad_project_id }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.backup", "project id is invalid");

    let mut duplicate_slug = archive.clone();
    let version = duplicate_slug["data"]["assets"][0]["published_versions"][0].clone();
    let mut duplicate = version.clone();
    duplicate["id"] = json!(laravel::str::uuid7().to_string());
    duplicate["version"] = json!(99);
    duplicate_slug["data"]["assets"][0]["published_versions"]
        .as_array_mut()
        .expect("published versions")
        .push(duplicate);
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": duplicate_slug }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.backup",
            format!(
                "backup contains duplicate active published slug: {}",
                version["slug"].as_str().expect("slug")
            ),
        );

    let mut bad_settings = archive.clone();
    bad_settings["data"]["document_settings"] = json!("not-an-object");
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": bad_settings }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.backup", "document_settings must be a JSON object or null");

    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": "not-an-object" }))
        .await
        .assert_unprocessable()
        .assert_json_path_where::<String>("field_errors.backup", |message| {
            message.starts_with("invalid backup archive:")
        });
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.backup", "backup archive is required");

    let mut oversized = archive.clone();
    oversized["data"]["projects"][0]["description"] = json!("x".repeat(5 * 1024 * 1024 + 1024));
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": oversized }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.backup", "backup file is too large (max 5 MB)");

    // Preview never modifies workspace content.
    let project_count: i64 = db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(project_count, 4);
    let other_workspace = create_workspace("Workspace Tetangga", "workspace-tetangga").await?;
    let other_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
         VALUES ({other_id}, {other_workspace}, 'Proyek Tetangga', '', '#10b981', false, now(), now())"
    )
    .insert()
    .await?;
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive }))
        .await
        .assert_ok();
    let other_count: i64 = db::query!("SELECT count(*) FROM projects WHERE workspace_id = {other_workspace}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(other_count, 1);

    Ok(())
}

#[laravel::test]
async fn api_backup_endpoints_reject_malformed_json_and_bad_envelopes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let _super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let archive = fetch_archive(&app, SUPER_TOKEN).await;

    for path in ["/api/v1/workspace/backups/preview", "/api/v1/workspace/backups/restore"] {
        app.post(path)
            .token(SUPER_TOKEN)
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .body("{")
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BODY");
        app.post(path)
            .token(SUPER_TOKEN)
            .json(json!([]))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BODY");
    }

    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": null }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.backup", "backup archive is required");
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.backup", "backup archive is required");
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": false, "phrase": RESTORE_PHRASE }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.acknowledge",
            "confirm that the current workspace data will be replaced",
        );
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": "true", "phrase": RESTORE_PHRASE }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "field_errors.acknowledge",
            "confirm that the current workspace data will be replaced",
        );
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": true, "phrase": "restore workspace" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.phrase", "type RESTORE WORKSPACE to confirm the restore");
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": true }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.phrase", "type RESTORE WORKSPACE to confirm the restore");

    let oversized_request = vec![b' '; 8 * 1024 * 1024 + 16];
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(oversized_request)
        .await
        .assert_status(413);

    let project_count: i64 = db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(project_count, 3);
    let restored_events: i64 = db::query!(
        "SELECT count(*) FROM audit_events WHERE workspace_id = {workspace_id} AND action = 'backup_restored'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(restored_events, 0);
    Ok(())
}

#[laravel::test]
async fn restore_roundtrip_replaces_content_and_preserves_other_domains(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let _super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let content = seed_content(&app, DEMO_API_TOKEN).await?;
    let library_id = upload_library_asset(&app, DEMO_API_TOKEN, "backup.txt", b"Pustaka backup\n").await;
    db::query!(
        "UPDATE workspaces
         SET google_oauth_client_id = 'google-client-marker', google_oauth_client_secret_enc = 'google-secret-marker'
         WHERE id = {workspace_id}"
    )
    .update()
    .await?;

    let other_workspace = create_workspace("Workspace Lain", "workspace-lain").await?;
    let _other_admin = create_member(
        other_workspace,
        "other.admin@nuralink.test",
        "Other Admin",
        "admin",
        &[],
    )
    .await?;
    let other_project_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
         VALUES ({other_project_id}, {other_workspace}, 'Proyek Lain', '', '#111111', false, now(), now())"
    )
    .insert()
    .await?;

    let membership_count_before: i64 =
        db::query!("SELECT count(*) FROM project_memberships WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    let users_before: i64 = db::query!("SELECT count(*) FROM users")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let memberships_before: i64 = db::query!("SELECT count(*) FROM memberships WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let roles_before: i64 = db::query!("SELECT count(*) FROM roles")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let tokens_before: i64 = db::query!("SELECT count(*) FROM api_tokens WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let library_before: i64 = db::query!("SELECT count(*) FROM library_assets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert!(membership_count_before > 0);

    let archive = fetch_archive(&app, SUPER_TOKEN).await;
    assert_eq!(archive["summary"]["counts"]["projects"], 4);
    assert_eq!(archive["summary"]["counts"]["assets"], 2);
    assert_eq!(archive["summary"]["counts"]["submissions"], 1);

    // Mutate workspace content after the export. Re-enable pages first so public submissions keep working
    // while the restored archive still carries the original disabled pages flag.
    app.patch("/api/v1/workspace/features/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({ "enabled": true }))
        .await
        .assert_ok();
    let extra_project = app
        .post("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Proyek Sementara", "description": "Harus hilang." }))
        .await;
    extra_project.assert_created();
    let extra_project_id = extra_project.json()["id"]
        .as_str()
        .expect("extra project id")
        .to_owned();
    let extra_link = app
        .post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": extra_project_id,
            "title": "Tautan Sementara",
            "slug": "sementara-tautan",
            "initial_draft": { "link": { "target": "https://example.com/sementara" } }
        }))
        .await;
    extra_link.assert_created();
    let extra_link_id = extra_link.json()["asset"]["id"]
        .as_str()
        .expect("extra link id")
        .to_owned();
    app.post(format!("/api/v1/assets/{extra_link_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post(format!("/api/v1/public/pages/{}/submit", content.page_slug))
        .json(json!({ "answers": { "f_nama": "Budi Tambahan" } }))
        .await
        .assert_created();

    let dataset_uuid = Uuid::parse_str(&content.dataset_id).expect("dataset uuid");
    db::query!("DELETE FROM datasets WHERE id = {dataset_uuid}")
        .delete()
        .await?;
    let option_uuid = Uuid::parse_str(&content.option_list_id).expect("option list uuid");
    db::query!("DELETE FROM option_lists WHERE id = {option_uuid}")
        .delete()
        .await?;
    update_document_settings_api(&app, DEMO_API_TOKEN, json!({ "default_city": "Surabaya" })).await;
    // The workspace keeps its current identity even when it differs from the archive's name.
    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Nama Tetap Workspace" }))
        .await
        .assert_ok();
    let state_before_restore = workspace_state(workspace_id).await?;
    assert_eq!(state_before_restore.name, "Nama Tetap Workspace");

    // Wrong confirmations fail without touching data.
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": false, "phrase": RESTORE_PHRASE }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "field_errors.acknowledge",
            "confirm that the current workspace data will be replaced",
        );
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": true, "phrase": "restore workspace" }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.phrase", "type RESTORE WORKSPACE to confirm the restore");
    let extra_project_uuid = Uuid::parse_str(&extra_project_id).expect("extra project uuid");
    let extra_still_there: i64 =
        db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id} AND id = {extra_project_uuid}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(extra_still_there, 1);

    let audit_before_restore: i64 = db::query!("SELECT count(*) FROM audit_events WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

    let restored = app
        .post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await;
    restored
        .assert_ok()
        .assert_json_path("restored", true)
        .assert_json_path("summary", archive["summary"].clone());

    // Workspace settings and identity stay as they were right before the restore.
    let state_after = workspace_state(workspace_id).await?;
    assert_eq!(state_after, state_before_restore);
    assert_eq!(state_after.slug, "psb-feb-ui");
    assert_eq!(state_after.timezone, "Asia/Jakarta");
    assert_eq!(state_after.google_oauth_client_id, "google-client-marker");
    assert_eq!(state_after.google_oauth_client_secret_enc, "google-secret-marker");

    // Content tables match the archive again.
    let mut project_names: Vec<String> =
        db::query!("SELECT name FROM projects WHERE workspace_id = {workspace_id} ORDER BY name ASC")
            .select_as::<String>()
            .await?;
    project_names.sort();
    let mut expected_projects = vec![
        "Arsip 2025".to_owned(),
        "Kemahasiswaan".to_owned(),
        "Program Studi".to_owned(),
        "Proyek Backup".to_owned(),
    ];
    expected_projects.sort();
    assert_eq!(project_names, expected_projects);

    let asset_count: i64 = db::query!("SELECT count(*) FROM assets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(asset_count, 2);
    // Ownership and publisher references that still belong to the workspace survive the restore.
    let owner_count: i64 = db::query!(
        "SELECT count(*) FROM assets
         WHERE workspace_id = {workspace_id} AND owner_id = {admin_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(owner_count, 2);
    let publisher_count: i64 = db::query!(
        "SELECT count(*) FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE a.workspace_id = {workspace_id} AND v.published_by = {admin_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(publisher_count, 2);
    // The archive disabled the pages feature, so the restored page stays hidden publicly until enabled.
    app.get("/api/v1/public/pages/backup-form")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");
    app.get("/api/v1/public/links/sementara-tautan")
        .await
        .assert_not_found();
    app.get("/api/v1/projects").token(DEMO_API_TOKEN).await.assert_ok();

    #[derive(db::FromRow)]
    struct SubmissionIdentityRow {
        id: Uuid,
        receipt_number: String,
    }
    let submissions: Vec<SubmissionIdentityRow> =
        db::query!("SELECT id, receipt_number FROM submissions WHERE workspace_id = {workspace_id}")
            .select_as::<SubmissionIdentityRow>()
            .await?;
    assert_eq!(submissions.len(), 1);
    assert_eq!(submissions[0].id.to_string(), content.submission_id);
    assert_eq!(submissions[0].receipt_number, content.receipt_number);
    let submission_uuid = Uuid::parse_str(&content.submission_id).expect("submission uuid");
    let answer_text: String =
        db::query!("SELECT answers::text AS answers FROM submissions WHERE id = {submission_uuid}")
            .select_one_as::<String>()
            .await?
            .expect("submission answers");
    assert!(answer_text.contains("Siti Backup"));
    assert!(!answer_text.contains("Budi Tambahan"));

    let documents_response = app
        .get(format!(
            "/api/v1/assets/{}/submissions/{}/documents",
            content.page_id, content.submission_id
        ))
        .token(DEMO_API_TOKEN)
        .await;
    documents_response.assert_ok();
    assert!(documents_response.text().contains(&content.letter_number));

    let dataset_count: i64 = db::query!("SELECT count(*) FROM datasets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(dataset_count, 1);
    let dataset_row_count: i64 = db::query!(
        "SELECT count(*) FROM dataset_rows r
         JOIN dataset_versions v ON v.id = r.version_id
         JOIN datasets d ON d.id = v.dataset_id
         WHERE d.workspace_id = {workspace_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(dataset_row_count, 1);
    app.get(format!("/api/v1/datasets/{}/lookup?key=B1", content.dataset_id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("data.Nama", "Backup");
    let option_count: i64 = db::query!("SELECT count(*) FROM option_lists WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(option_count, 1);

    let template_uuid = Uuid::parse_str(&content.template_id).expect("template uuid");
    let template_name: Option<String> =
        db::query!("SELECT name FROM document_templates WHERE workspace_id = {workspace_id} AND id = {template_uuid}")
            .select_one_as::<String>()
            .await?;
    assert_eq!(template_name.as_deref(), Some("Template Backup"));
    let issued_uuid = Uuid::parse_str(&content.issued_document_id).expect("issued uuid");
    let issued_letter: Option<String> = db::query!(
        "SELECT letter_number FROM issued_documents
         WHERE workspace_id = {workspace_id} AND id = {issued_uuid} AND submission_id = {submission_uuid}
           AND document_template_id = {template_uuid}"
    )
    .select_one_as::<String>()
    .await?;
    assert_eq!(issued_letter.as_deref(), Some(content.letter_number.as_str()));

    // Features, message templates, and document settings come from the archive.
    app.get("/api/v1/workspace/features")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path_where::<Value>("features", |features| {
            features.as_array().is_some_and(|list| {
                list.iter()
                    .any(|feature| feature["key"] == "pages" && feature["enabled"] == false)
            })
        });
    app.get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_count_at("templates", 14);
    app.get("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("settings.default_city", "Bandung");
    app.patch("/api/v1/workspace/features/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({ "enabled": true }))
        .await
        .assert_ok();
    app.get("/api/v1/public/pages/backup-form")
        .await
        .assert_ok()
        .assert_json_path("slug", "backup-form");

    // Other domains and the other workspace stay untouched.
    let users_after: i64 = db::query!("SELECT count(*) FROM users")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(users_after, users_before);
    let memberships_after: i64 = db::query!("SELECT count(*) FROM memberships WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(memberships_after, memberships_before);
    let roles_after: i64 = db::query!("SELECT count(*) FROM roles")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(roles_after, roles_before);
    let tokens_after: i64 = db::query!("SELECT count(*) FROM api_tokens WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(tokens_after, tokens_before);
    let library_after: i64 = db::query!("SELECT count(*) FROM library_assets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(library_after, library_before);
    let library_uuid = Uuid::parse_str(&library_id).expect("library uuid");
    let library_name: Option<String> =
        db::query!("SELECT name FROM library_assets WHERE workspace_id = {workspace_id} AND id = {library_uuid}")
            .select_one_as::<String>()
            .await?;
    assert_eq!(library_name.as_deref(), Some("backup.txt"));

    let membership_count_after: i64 =
        db::query!("SELECT count(*) FROM project_memberships WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(membership_count_after, membership_count_before);
    let restored_project_uuid = Uuid::parse_str(&content.project_id).expect("project uuid");
    let member_exists: i64 = db::query!(
        "SELECT count(*) FROM project_memberships
         WHERE workspace_id = {workspace_id} AND project_id = {restored_project_uuid} AND user_id = {admin_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(member_exists, 1);

    let event_uuid = Uuid::parse_str(&content.traffic_event_id).expect("event uuid");
    let page_uuid = Uuid::parse_str(&content.page_id).expect("page uuid");
    let project_uuid = Uuid::parse_str(&content.project_id).expect("project uuid");
    let traffic_exists: i64 = db::query!(
        "SELECT count(*) FROM traffic_events
         WHERE workspace_id = {workspace_id} AND id = {event_uuid} AND asset_id = {page_uuid}
           AND project_id = {project_uuid}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(traffic_exists, 1);
    let job_uuid = Uuid::parse_str(&content.export_job_id).expect("job uuid");
    let export_job_exists: i64 = db::query!(
        "SELECT count(*) FROM export_jobs
         WHERE workspace_id = {workspace_id} AND id = {job_uuid} AND asset_id = {page_uuid}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(export_job_exists, 1);

    let audit_after_restore: i64 = db::query!("SELECT count(*) FROM audit_events WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    // `backup_restored` plus the `feature_toggled` audit event from re-enabling pages above.
    assert_eq!(audit_after_restore, audit_before_restore + 2);
    let workspace_key = DEMO_WORKSPACE_ID;
    let restored_metadata: Option<String> = db::query!(
        "SELECT metadata::text AS metadata FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'backup_restored' AND target_id = {workspace_key}"
    )
    .select_one_as::<String>()
    .await?;
    let metadata: Value =
        serde_json::from_str(&restored_metadata.expect("backup_restored audit metadata")).expect("audit JSON");
    assert_eq!(metadata["projects"], 4);
    assert_eq!(metadata["submissions"], 1);
    assert_eq!(metadata["schema_version"], 1);

    let other_projects: Vec<String> =
        db::query!("SELECT name FROM projects WHERE workspace_id = {other_workspace} ORDER BY name ASC")
            .select_as::<String>()
            .await?;
    assert_eq!(other_projects, vec!["Proyek Lain".to_owned()]);

    Ok(())
}

#[laravel::test]
async fn restore_rejects_cross_workspace_conflicts_and_rolls_back_failed_inserts(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let _super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let content = seed_content(&app, DEMO_API_TOKEN).await?;
    let archive = fetch_archive(&app, SUPER_TOKEN).await;

    let extra_project = app
        .post("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Proyek Sisa", "description": "Bukti rollback." }))
        .await;
    extra_project.assert_created();
    let extra_project_id = extra_project.json()["id"]
        .as_str()
        .expect("extra project id")
        .to_owned();

    // Free the active slug in this workspace after export, then let another workspace claim it.
    let link_uuid = Uuid::parse_str(&content.link_id).expect("link uuid");
    db::query!("UPDATE asset_published_versions SET status = 'archived' WHERE asset_id = {link_uuid}")
        .update()
        .await?;
    let other_workspace = create_workspace("Workspace Lain", "workspace-lain").await?;
    let other_admin = create_member(
        other_workspace,
        "other.admin@nuralink.test",
        "Other Admin",
        "admin",
        &[],
    )
    .await?;
    let other_asset_id = laravel::str::uuid7();
    let other_version_id = laravel::str::uuid7();
    let other_owner = other_admin.user.id;
    let conflict_slug = content.link_slug.as_str();
    db::query!(
        "INSERT INTO assets (id, workspace_id, owner_id, type, title, slug, status, created_at, updated_at)
         VALUES ({other_asset_id}, {other_workspace}, {other_owner}, 'link', 'Konflik', {conflict_slug}, 'Published',
                 now(), now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO asset_published_versions (id, asset_id, version, title, slug, published_by, published_at)
         VALUES ({other_version_id}, {other_asset_id}, 1, 'Konflik', {conflict_slug}, {other_owner}, now())"
    )
    .insert()
    .await?;

    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.backup", "slug is already in use in another workspace");

    // Remove the external conflict so later failures happen inside the restore transaction.
    db::query!("DELETE FROM assets WHERE id = {other_asset_id}")
        .delete()
        .await?;

    async fn assert_original_workspace_intact(
        workspace_id: Uuid,
        extra_project_id: &str,
        content: &SeededContent,
    ) -> laravel::Result<()> {
        let extra_uuid = Uuid::parse_str(extra_project_id).expect("extra project uuid");
        let extra_exists: i64 =
            db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id} AND id = {extra_uuid}")
                .scalar::<i64>()
                .await?
                .unwrap_or(0);
        assert_eq!(extra_exists, 1);
        let project_count: i64 = db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        assert_eq!(project_count, 5);
        let dataset_count: i64 = db::query!("SELECT count(*) FROM datasets WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        assert_eq!(dataset_count, 1);
        let option_count: i64 = db::query!("SELECT count(*) FROM option_lists WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        assert_eq!(option_count, 1);
        let option_id = Uuid::parse_str(&content.option_list_id).expect("option list uuid");
        let option_exists: i64 =
            db::query!("SELECT count(*) FROM option_lists WHERE workspace_id = {workspace_id} AND id = {option_id}")
                .scalar::<i64>()
                .await?
                .unwrap_or(0);
        assert_eq!(option_exists, 1);
        let submission_count: i64 = db::query!("SELECT count(*) FROM submissions WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        assert_eq!(submission_count, 1);
        let issued_count: i64 = db::query!("SELECT count(*) FROM issued_documents WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
        assert_eq!(issued_count, 1);
        let template_count: i64 =
            db::query!("SELECT count(*) FROM document_templates WHERE workspace_id = {workspace_id}")
                .scalar::<i64>()
                .await?
                .unwrap_or(0);
        assert_eq!(template_count, 1);
        let audit_count: i64 = db::query!(
            "SELECT count(*) FROM audit_events WHERE workspace_id = {workspace_id} AND action = 'backup_restored'"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        assert_eq!(audit_count, 0);
        Ok(())
    }

    // A duplicate primary key fails midway through the transaction after deletes ran; rollback
    // must restore everything, including rows the archive would have replaced.
    let mut duplicate_option = archive.clone();
    let option_row = duplicate_option["data"]["option_lists"][0].clone();
    duplicate_option["data"]["option_lists"]
        .as_array_mut()
        .expect("option lists")
        .push(option_row);
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": duplicate_option, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.backup", "backup conflicts with existing workspace data");
    assert_original_workspace_intact(workspace_id, &extra_project_id, &content).await?;

    // Invalid references inside the archive are rejected before deleting anything.
    let mut bad_reference = archive.clone();
    let mut fake_submission = bad_reference["data"]["submissions"][0].clone();
    fake_submission["id"] = json!(laravel::str::uuid7().to_string());
    fake_submission["asset_id"] = json!(laravel::str::uuid7().to_string());
    fake_submission["receipt_number"] = json!("RC-FAKE-0000000001");
    bad_reference["data"]["submissions"]
        .as_array_mut()
        .expect("submissions")
        .push(fake_submission);
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": bad_reference, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.backup",
            "submission references an asset that is not in the backup",
        );
    assert_original_workspace_intact(workspace_id, &extra_project_id, &content).await?;

    let mut bad_template = archive.clone();
    let mut fake_template = bad_template["data"]["document_templates"][0].clone();
    fake_template["id"] = json!(laravel::str::uuid7().to_string());
    fake_template["asset_id"] = json!(laravel::str::uuid7().to_string());
    bad_template["data"]["document_templates"]
        .as_array_mut()
        .expect("document templates")
        .push(fake_template);
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": bad_template, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "field_errors.backup",
            "document template references an asset that is not in the backup",
        );
    assert_original_workspace_intact(workspace_id, &extra_project_id, &content).await?;

    // Once the archive is valid, the restore removes the post-export project.
    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await
        .assert_ok()
        .assert_json_path("restored", true);
    let project_count: i64 = db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(project_count, 4);
    let restored_events: i64 = db::query!(
        "SELECT count(*) FROM audit_events WHERE workspace_id = {workspace_id} AND action = 'backup_restored'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(restored_events, 1);

    Ok(())
}

#[laravel::test]
async fn web_super_admin_settings_tab_export_and_restore_flow(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings/backup")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "backup");

    let exported = app.get("/settings/backup/export").acting_as(&super_admin).await;
    exported
        .assert_ok()
        .assert_header("content-type", "application/json")
        .assert_header("cache-control", "no-store")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains(
            "content-disposition",
            "attachment; filename=\"nuralink-backup-psb-feb-ui-",
        )
        .assert_header_contains("content-disposition", ".json\"");
    let archive: Value = exported.json();
    assert_eq!(archive["schema_version"], 1);
    assert_eq!(archive["workspace_name"], "PSB FEB UI");
    assert_eq!(archive["summary"]["counts"]["projects"], 3);

    let extra_project = app
        .post("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Proyek Web Sementara", "description": "" }))
        .await;
    extra_project.assert_created();
    let extra_project_id =
        Uuid::parse_str(extra_project.json()["id"].as_str().expect("extra project id")).expect("extra project uuid");

    let wrong_phrase_body =
        serde_json::to_vec(&json!({ "backup": archive, "acknowledge": true, "phrase": "restore workspace" }))
            .expect("body serializes");
    app.post("/settings/backup/restore")
        .acting_as(&super_admin)
        .from("/settings/backup")
        .header("content-type", "application/json")
        .body(wrong_phrase_body)
        .await
        .assert_redirect_back_with_errors(&["phrase"]);
    let missing_ack_body =
        serde_json::to_vec(&json!({ "backup": archive, "acknowledge": false, "phrase": RESTORE_PHRASE }))
            .expect("body serializes");
    app.post("/settings/backup/restore")
        .acting_as(&super_admin)
        .from("/settings/backup")
        .header("content-type", "application/json")
        .body(missing_ack_body)
        .await
        .assert_redirect_back_with_errors(&["acknowledge"]);
    app.post("/settings/backup/restore")
        .acting_as(&super_admin)
        .from("/settings/backup")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let still_there: i64 =
        db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id} AND id = {extra_project_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(still_there, 1);

    let restored = app
        .post("/settings/backup/restore")
        .acting_as(&super_admin)
        .json(json!({ "backup": archive, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await;
    restored.assert_redirect_to("/settings/backup");

    app.get("/settings/backup")
        .acting_as(&super_admin)
        .with_cookies_from(&restored)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "backup")
        .flash("toast", TOAST);

    let removed: i64 =
        db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id} AND id = {extra_project_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(removed, 0);
    let oversized_request = vec![b' '; 8 * 1024 * 1024 + 16];
    app.post("/api/v1/workspace/backups/preview")
        .token(SUPER_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(oversized_request)
        .await
        .assert_status(413);

    let project_count: i64 = db::query!("SELECT count(*) FROM projects WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(project_count, 3);
    let restored_events: i64 = db::query!(
        "SELECT count(*) FROM audit_events WHERE workspace_id = {workspace_id} AND action = 'backup_restored'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(restored_events, 1);

    // Admin still sees the tab and its workspace data; API tokens remain valid.
    app.get("/settings/backup")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "backup");
    app.get("/api/v1/projects").token(DEMO_API_TOKEN).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn sample_data_backup_roundtrip_restores_counts_and_sample_registry(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let _super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    app.post("/api/v1/workspace/sample-data/generate")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let archive = fetch_archive(&app, SUPER_TOKEN).await;
    let counts = archive["summary"]["counts"].clone();
    assert_eq!(counts["submissions"], 60);
    assert_eq!(counts["assets"], 9);
    assert_eq!(counts["datasets"], 2);
    assert_eq!(counts["option_lists"], 2);
    assert_eq!(counts["document_templates"], 1);
    assert!(counts["projects"].as_i64().expect("projects count") >= 4);
    let sample_items_count = archive["data"]["sample_data_items"]
        .as_array()
        .expect("sample_data_items")
        .len();
    assert!(sample_items_count > 0);

    app.post("/api/v1/workspace/sample-data/delete")
        .token(DEMO_API_TOKEN)
        .json(json!({ "acknowledge": true }))
        .await
        .assert_ok();
    let after_delete_assets: i64 = db::query!("SELECT count(*) FROM assets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(after_delete_assets, 0);

    app.post("/api/v1/workspace/backups/restore")
        .token(SUPER_TOKEN)
        .json(json!({ "backup": archive, "acknowledge": true, "phrase": RESTORE_PHRASE }))
        .await
        .assert_ok()
        .assert_json_path("restored", true)
        .assert_json_path("summary.counts", counts.clone());

    let asset_count: i64 = db::query!("SELECT count(*) FROM assets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(asset_count, 9);
    let submission_count: i64 = db::query!("SELECT count(*) FROM submissions WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(submission_count, 60);
    let dataset_count: i64 = db::query!("SELECT count(*) FROM datasets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(dataset_count, 2);
    let option_count: i64 = db::query!("SELECT count(*) FROM option_lists WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(option_count, 2);
    let template_count: i64 = db::query!("SELECT count(*) FROM document_templates WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(template_count, 1);
    let registry_count: i64 = db::query!("SELECT count(*) FROM sample_data_items WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(registry_count as usize, sample_items_count);

    app.get("/api/v1/public/pages/sample-beasiswa-2026").await.assert_ok();
    let status = app.get("/api/v1/workspace/sample-data").token(DEMO_API_TOKEN).await;
    status
        .assert_ok()
        .assert_json_path("exists", true)
        .assert_json_path("submissions_count", 60);

    Ok(())
}

#[laravel::test]
async fn export_preserves_seeded_and_created_project_ids(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let _super_admin = create_super_admin(workspace_id, "backup.super@nuralink.test", SUPER_TOKEN).await?;
    let project = app
        .post("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Proyek Dasar", "description": "" }))
        .await;
    project.assert_created();
    let project_id = project.json()["id"].as_str().expect("project id").to_owned();
    assert_ne!(project_id, DEMO_PROJECT_PRODI_ID);

    let archive = fetch_archive(&app, SUPER_TOKEN).await;
    assert_eq!(archive["summary"]["counts"]["projects"], 4);
    let ids: Vec<&str> = archive["data"]["projects"]
        .as_array()
        .expect("projects")
        .iter()
        .filter_map(|project| project["id"].as_str())
        .collect();
    assert!(ids.contains(&DEMO_PROJECT_PRODI_ID));
    assert!(ids.contains(&project_id.as_str()));
    Ok(())
}

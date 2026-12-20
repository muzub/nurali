mod support;

use std::path::{Path, PathBuf};

use app::seeders::{DEMO_ADMIN_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_published_page, demo_id, seed_demo};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

fn page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Export Cleanup",
        "slug": slug,
        "initial_draft": {
            "fields": [{ "id": "f_name", "type": "short", "label": "Nama", "required": true }],
            "settings": {}
        }
    })
}

async fn insert_job(
    workspace_id: Uuid,
    project_id: Uuid,
    asset_id: Uuid,
    requester_id: Uuid,
    status: &str,
    storage_path: &str,
    expires_at: Timestamp,
) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO export_jobs
         (id, workspace_id, project_id, asset_id, requester_id, format, status, download_token, storage_path,
          file_name, file_size, row_count, error_message, expires_at, created_at, updated_at, status_filter,
          date_from, date_to, include_sensitive, fields_snapshot)
         VALUES ({id}, {workspace_id}, {project_id}, {asset_id}, {requester_id}, 'csv', {status}, NULL,
                 {storage_path}, 'export.csv', 12, 1, '', {expires_at}, now(), now(), '', NULL, NULL, false,
                 '[]'::jsonb)"
    )
    .insert()
    .await?;
    Ok(id)
}

fn export_path(name: &str) -> PathBuf {
    Path::new("uploads/exports").join(name)
}

#[laravel::test]
async fn cleanup_expired_exports_removes_only_unreferenced_expired_artifacts(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-12T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let (asset_id, _slug) = create_published_page(&app, page_body("export-cleanup-a")).await;
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");
    std::fs::create_dir_all("uploads/exports").expect("exports dir");

    let tag = laravel::str::uuid7().to_string();
    let expired_name = format!("expired-{tag}.csv");
    let active_name = format!("active-{tag}.csv");
    let queued_name = format!("queued-{tag}.xlsx");
    let missing_name = format!("missing-{tag}.pdf");
    for name in [&expired_name, &active_name, &queued_name] {
        std::fs::write(export_path(name), b"report-bytes").expect("write artifact");
    }
    let past = ts("2026-06-12T09:00:00Z");
    let future = ts("2026-06-12T12:00:00Z");
    let expired_id = insert_job(
        workspace_id,
        project_id,
        asset_uuid,
        admin_id,
        "completed",
        &expired_name,
        past,
    )
    .await?;
    let active_id = insert_job(
        workspace_id,
        project_id,
        asset_uuid,
        admin_id,
        "completed",
        &active_name,
        future,
    )
    .await?;
    let queued_id = insert_job(
        workspace_id,
        project_id,
        asset_uuid,
        admin_id,
        "queued",
        &queued_name,
        past,
    )
    .await?;
    let missing_id = insert_job(
        workspace_id,
        project_id,
        asset_uuid,
        admin_id,
        "failed",
        &missing_name,
        past,
    )
    .await?;
    // A second expired job referencing the same active artifact keeps it alive while one reference is unexpired.
    let _shared_id = insert_job(
        workspace_id,
        project_id,
        asset_uuid,
        admin_id,
        "failed",
        &active_name,
        past,
    )
    .await?;

    let first = app::services::reports::cleanup_expired_exports().await?;
    assert_eq!(first, 1);
    assert!(!export_path(&expired_name).exists(), "expired artifact must be removed");
    assert!(
        export_path(&active_name).exists(),
        "artifact referenced by unexpired job must stay"
    );
    assert!(export_path(&queued_name).exists(), "queued job artifact must stay");
    let cleared: Option<String> = db::query!("SELECT storage_path FROM export_jobs WHERE id = {expired_id}")
        .scalar::<String>()
        .await?;
    assert_eq!(cleared.as_deref(), Some(""));
    // Missing artifact is tolerated and clears its reference without counting a deletion.
    let missing_path: Option<String> = db::query!("SELECT storage_path FROM export_jobs WHERE id = {missing_id}")
        .scalar::<String>()
        .await?;
    assert_eq!(missing_path.as_deref(), Some(""));

    assert_eq!(app::services::reports::cleanup_expired_exports().await?, 0);

    // After the unexpired job expires, the shared artifact is removed; queued job still protects its own file.
    app.travel_to(ts("2026-06-12T13:00:00Z"));
    let second = app::services::reports::cleanup_expired_exports().await?;
    assert_eq!(second, 1);
    assert!(!export_path(&active_name).exists());
    assert!(export_path(&queued_name).exists());
    let _ = (active_id, queued_id);

    // Unsafe artifact names are ignored even if rows point at them.
    let _unsafe_id = insert_job(
        workspace_id,
        project_id,
        asset_uuid,
        admin_id,
        "completed",
        "../escape.csv",
        past,
    )
    .await?;
    assert_eq!(app::services::reports::cleanup_expired_exports().await?, 0);

    Ok(())
}

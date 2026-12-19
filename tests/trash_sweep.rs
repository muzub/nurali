mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::recycle_bin;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{create_api_token, create_member, demo_id, seed_demo};

const SUPER_TOKEN: &str = "trash-sweep-super-token";

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

async fn create_page(app: &Application, slug: &str, title: &str) -> String {
    let response = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": title,
            "slug": slug,
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama" }],
                "settings": {}
            }
        }))
        .await;
    response.assert_created();
    response.json()["asset"]["id"].as_str().expect("page id").to_owned()
}

async fn create_dataset(app: &Application, title: &str) -> String {
    let response = app
        .post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": title,
            "columns": ["ID", "Nama"],
            "key_column": "ID",
            "rows": [{ "ID": "1", "Nama": "Satu" }]
        }))
        .await;
    response.assert_created();
    response.json()["dataset"]["id"]
        .as_str()
        .expect("dataset id")
        .to_owned()
}

async fn soft_delete_page(app: &Application, page_id: &str) {
    app.delete(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok();
}

async fn row_exists(table: &str, id: &str) -> laravel::Result<bool> {
    let id = Uuid::parse_str(id).expect("uuid");
    let exists: Option<bool> = match table {
        "assets" => {
            db::query!("SELECT EXISTS(SELECT 1 FROM assets WHERE id = {id}) AS exists")
                .select_one_as::<bool>()
                .await?
        }
        _ => {
            db::query!("SELECT EXISTS(SELECT 1 FROM datasets WHERE id = {id}) AS exists")
                .select_one_as::<bool>()
                .await?
        }
    };
    Ok(exists.unwrap_or(false))
}

async fn audit_count(workspace_id: Uuid, action: &str, target_id: &str) -> laravel::Result<i64> {
    let count: Option<i64> = db::query!(
        "SELECT COUNT(*)::bigint AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = {action} AND target_id = {target_id}"
    )
    .select_one_as()
    .await?;
    Ok(count.unwrap_or(0))
}

async fn set_auto_purge(app: &Application, enabled: bool) {
    if enabled {
        app.put("/api/v1/trash/policy")
            .token(SUPER_TOKEN)
            .json(json!({
                "auto_purge": true,
                "retention_days": 7,
                "acknowledge_permanent_deletion": true
            }))
            .await
            .assert_ok()
            .assert_json_path("auto_purge", true)
            .assert_json_path("retention_days", 7);
    } else {
        app.put("/api/v1/trash/policy")
            .token(SUPER_TOKEN)
            .json(json!({ "auto_purge": false, "retention_days": 30 }))
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn trash_sweep_purges_due_assets_and_datasets_and_honors_maintenance(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_member(
        workspace_id,
        "trash.sweep.super@nuralink.test",
        "Super Admin",
        "super_admin",
        &[],
    )
    .await?;
    create_api_token(super_admin.user.id, workspace_id, SUPER_TOKEN).await?;

    // Live items must never be touched by the sweep.
    let live_page = create_page(&app, "sweep-live-page", "Live Sweep Page").await;
    let live_dataset = create_dataset(&app, "Live Sweep Dataset").await;

    // Trashed items before the policy is enabled are rewritten once auto-purge is turned on.
    let trashed_page = create_page(&app, "sweep-page-a", "Trashed Sweep A").await;
    soft_delete_page(&app, &trashed_page).await;
    let trashed_dataset = create_dataset(&app, "Trashed Sweep Dataset").await;
    app.delete(format!("/api/v1/datasets/{trashed_dataset}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(204);

    set_auto_purge(&app, true).await;

    // Items trashed after the policy is enabled receive their deadline immediately.
    let later_page = create_page(&app, "sweep-page-b", "Trashed Sweep B").await;
    soft_delete_page(&app, &later_page).await;

    // One second before the seven-day deadline nothing is due.
    app.travel_to(ts("2026-06-07T23:59:59Z"));
    let before = recycle_bin::sweep_expired_trash().await?;
    assert_eq!(before.assets, 0);
    assert_eq!(before.datasets, 0);
    assert!(row_exists("assets", &trashed_page).await?);
    assert!(row_exists("assets", &later_page).await?);
    assert!(row_exists("datasets", &trashed_dataset).await?);

    // Past the deadline all trashed items are purged, live items and audit records remain.
    app.travel_to(ts("2026-06-08T00:00:01Z"));
    let due = recycle_bin::sweep_expired_trash().await?;
    assert_eq!(due.assets, 2);
    assert_eq!(due.datasets, 1);
    assert!(!row_exists("assets", &trashed_page).await?);
    assert!(!row_exists("assets", &later_page).await?);
    assert!(!row_exists("datasets", &trashed_dataset).await?);
    assert!(row_exists("assets", &live_page).await?);
    assert!(row_exists("datasets", &live_dataset).await?);
    assert_eq!(audit_count(workspace_id, "asset_purged", &trashed_page).await?, 1);
    assert_eq!(audit_count(workspace_id, "asset_purged", &later_page).await?, 1);
    assert_eq!(
        audit_count(workspace_id, "recycle_item_purged", &trashed_dataset).await?,
        1
    );

    // Repeating the sweep is idempotent.
    let repeat = recycle_bin::sweep_expired_trash().await?;
    assert_eq!(repeat.assets, 0);
    assert_eq!(repeat.datasets, 0);

    // Workspace maintenance pauses the sweep until it is turned off.
    let gated_page = create_page(&app, "sweep-page-c", "Trashed Sweep C").await;
    soft_delete_page(&app, &gated_page).await;
    let maintenance_key = format!("workspace:{workspace_id}");
    db::query!(
        "INSERT INTO maintenance_states (key, scope, workspace_id, status, message, revision, updated_at)
         VALUES ({maintenance_key}, 'workspace', {workspace_id}, 'active', '', 1, now())"
    )
    .insert()
    .await?;
    app.travel_to(ts("2026-06-16T00:00:00Z"));
    let paused = recycle_bin::sweep_expired_trash().await?;
    assert_eq!(paused.assets, 0);
    assert!(row_exists("assets", &gated_page).await?);
    db::query!("DELETE FROM maintenance_states WHERE key = {maintenance_key}")
        .delete()
        .await?;
    let resumed = recycle_bin::sweep_expired_trash().await?;
    assert_eq!(resumed.assets, 1);
    assert!(!row_exists("assets", &gated_page).await?);

    // Server-wide maintenance also pauses every workspace sweep.
    let server_gated_page = create_page(&app, "sweep-page-d", "Trashed Sweep D").await;
    soft_delete_page(&app, &server_gated_page).await;
    db::query!(
        "INSERT INTO maintenance_states (key, scope, workspace_id, status, message, revision, updated_at)
         VALUES ('server', 'server', NULL, 'active', '', 1, now())"
    )
    .insert()
    .await?;
    app.travel_to(ts("2026-06-24T00:00:00Z"));
    let server_paused = recycle_bin::sweep_expired_trash().await?;
    assert_eq!(server_paused.assets, 0);
    assert!(row_exists("assets", &server_gated_page).await?);
    db::query!("DELETE FROM maintenance_states WHERE key = 'server'")
        .delete()
        .await?;
    let server_resumed = recycle_bin::sweep_expired_trash().await?;
    assert_eq!(server_resumed.assets, 1);
    assert!(!row_exists("assets", &server_gated_page).await?);

    Ok(())
}

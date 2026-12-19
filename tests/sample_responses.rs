mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::json;
use support::{create_api_token, create_member, create_published_submission, create_role, demo_id, seed_demo};

fn real_page_body() -> serde_json::Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Real Page Sample Purge",
        "slug": "real-page-sample-purge",
        "initial_draft": {
            "fields": [{ "id": "f_name", "type": "short", "label": "Nama" }],
            "settings": {}
        }
    })
}

async fn insert_traffic(
    workspace_id: Uuid,
    project_id: Uuid,
    asset_id: Uuid,
    source: &str,
    ip_hash: &str,
) -> laravel::Result<()> {
    let event_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO traffic_events
         (id, workspace_id, project_id, asset_id, event_type, target_url, block_id, channel, device, browser, os,
          referrer, ip_hash, source, created_at)
         VALUES ({event_id}, {workspace_id}, {project_id}, {asset_id}, 'view', '', '', 'direct', 'Desktop', 'Chrome',
                 'Windows', '', {ip_hash}, {source}, now())"
    )
    .insert()
    .await?;
    Ok(())
}

#[laravel::test]
async fn sample_response_stats_requires_auth_and_responses_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);

    app.get("/api/v1/workspace/sample-responses/stats")
        .await
        .assert_unauthorized();
    app.post("/api/v1/workspace/sample-responses/purge")
        .await
        .assert_unauthorized();

    create_api_token(admin_id, workspace_id, "sample-admin-token").await?;
    let empty_stats = app
        .get("/api/v1/workspace/sample-responses/stats")
        .token("sample-admin-token")
        .await;
    empty_stats
        .assert_ok()
        .assert_json_path("sample_count", 0)
        .assert_json_path("can_purge", false);

    create_role(workspace_id, "sample_no_responses", "No Responses", &["edit"]).await?;
    let no_responses = create_member(
        workspace_id,
        "sample.no.responses@nuralink.test",
        "No Responses",
        "sample_no_responses",
        &[prodi],
    )
    .await?;
    create_api_token(no_responses.user.id, workspace_id, "sample-no-responses-token").await?;
    app.get("/api/v1/workspace/sample-responses/stats")
        .token("sample-no-responses-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/workspace/sample-responses/purge")
        .token("sample-no-responses-token")
        .await
        .assert_forbidden();

    let editor = support::principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    create_api_token(editor.user.id, workspace_id, "sample-editor-token").await?;
    app.get("/api/v1/workspace/sample-responses/stats")
        .token("sample-editor-token")
        .await
        .assert_ok();
    app.post("/api/v1/workspace/sample-responses/purge")
        .token("sample-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    Ok(())
}

#[laravel::test]
async fn sample_response_purge_removes_only_flagged_rows_and_clamps_views(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    create_api_token(admin_id, workspace_id, "sample-admin-token").await?;

    let (real_asset_id, _slug, _submission_id, _receipt, _receipt_value) =
        create_published_submission(&app, real_page_body(), json!({ "f_name": "Real Person" })).await;
    let real_asset_uuid = Uuid::parse_str(&real_asset_id).expect("uuid");

    let generated = app
        .post("/api/v1/workspace/sample-data/generate")
        .token("sample-admin-token")
        .await;
    generated.assert_ok();
    generated.assert_json_path("submissions_count", 60);

    let stats = app
        .get("/api/v1/workspace/sample-responses/stats")
        .token("sample-admin-token")
        .await;
    stats
        .assert_ok()
        .assert_json_path("sample_count", 60)
        .assert_json_path("can_purge", true);

    // Real traffic and an extra sample traffic event on the real page; views=1 so decrement clamps to 0.
    insert_traffic(workspace_id, prodi, real_asset_uuid, "real", "real-visitor-ip").await?;
    insert_traffic(workspace_id, prodi, real_asset_uuid, "sample", "sample-manual-ip").await?;
    db::query!("UPDATE assets SET views = 1 WHERE id = {real_asset_uuid}")
        .update()
        .await?;

    let sample_link_id: Option<Uuid> = db::query!(
        "SELECT id FROM assets WHERE workspace_id = {workspace_id} AND type = 'link' AND slug = 'sample-beasiswa'"
    )
    .select_one_as()
    .await?;
    let sample_link_uuid = sample_link_id.expect("sample link");
    let sample_link_traffic_before: Option<i64> =
        db::query!("SELECT count(*)::bigint AS count FROM traffic_events WHERE asset_id = {sample_link_uuid}")
            .scalar::<i64>()
            .await?;
    assert!(sample_link_traffic_before.unwrap_or(0) > 0);
    db::query!("UPDATE assets SET views = 1 WHERE id = {sample_link_uuid}")
        .update()
        .await?;

    let purged = app
        .post("/api/v1/workspace/sample-responses/purge")
        .token("sample-admin-token")
        .await;
    purged
        .assert_ok()
        .assert_json_path("purged", 60)
        .assert_json_path("message", "60 sample responses successfully purged");

    let sample_submissions_left: Option<i64> = db::query!(
        "SELECT count(*)::bigint AS count FROM submissions WHERE workspace_id = {workspace_id} AND is_sample = true"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(sample_submissions_left, Some(0));
    let real_submissions_left: Option<i64> = db::query!(
        "SELECT count(*)::bigint AS count FROM submissions
         WHERE workspace_id = {workspace_id} AND asset_id = {real_asset_uuid} AND is_sample = false"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(real_submissions_left, Some(1));

    let sample_traffic_left: Option<i64> = db::query!(
        "SELECT count(*)::bigint AS count FROM traffic_events
         WHERE workspace_id = {workspace_id} AND (source = 'sample' OR ip_hash LIKE 'sample-data-traffic:%')"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(sample_traffic_left, Some(0));
    let real_traffic_left: Option<i64> = db::query!(
        "SELECT count(*)::bigint AS count FROM traffic_events
         WHERE workspace_id = {workspace_id} AND asset_id = {real_asset_uuid} AND source = 'real'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(real_traffic_left, Some(1));

    let real_views: Option<i64> = db::query!("SELECT views FROM assets WHERE id = {real_asset_uuid}")
        .scalar::<i64>()
        .await?;
    assert_eq!(real_views, Some(0), "views decrement clamps at zero");
    let link_views: Option<i64> = db::query!("SELECT views FROM assets WHERE id = {sample_link_uuid}")
        .scalar::<i64>()
        .await?;
    assert_eq!(link_views, Some(0));

    let after_stats = app
        .get("/api/v1/workspace/sample-responses/stats")
        .token("sample-admin-token")
        .await;
    after_stats
        .assert_ok()
        .assert_json_path("sample_count", 0)
        .assert_json_path("can_purge", false);

    let audit_count: Option<i64> = db::query!(
        "SELECT count(*)::bigint AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'sample_responses_purged'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(audit_count, Some(1));

    let second = app
        .post("/api/v1/workspace/sample-responses/purge")
        .token("sample-admin-token")
        .await;
    second
        .assert_ok()
        .assert_json_path("purged", 0)
        .assert_json_path("message", "0 sample responses successfully purged");

    // The registry still lists the generated sample assets; deleting sample data afterwards remains safe.
    let status = app
        .get("/api/v1/workspace/sample-data")
        .token("sample-admin-token")
        .await;
    status.assert_ok().assert_json_path("exists", true);
    status.assert_json_path("submissions_count", 0);
    let deleted = app
        .post("/api/v1/workspace/sample-data/delete")
        .token("sample-admin-token")
        .json(json!({ "acknowledge": true }))
        .await;
    deleted.assert_ok().assert_json_path("deleted_submissions", 0);
    let real_submissions_still: Option<i64> =
        db::query!("SELECT count(*)::bigint AS count FROM submissions WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(real_submissions_still, Some(1));
    Ok(())
}

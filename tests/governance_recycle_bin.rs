mod support;

use app::auth::Principal;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_role, demo_id, seed_demo, set_feature_enabled, submit_public_page,
};

const SUPER_TOKEN: &str = "trash-super-token";
const ADMIN_TOKEN: &str = "trash-admin-token";
const EDITOR_TOKEN: &str = "trash-editor-token";
const EMPTY_TOKEN: &str = "trash-empty-token";
const OWNER_TOKEN: &str = "trash-owner-token";
const MASTER_TOKEN: &str = "trash-master-token";

type AssetRestoreRow = (
    String,
    i32,
    Option<laravel::time::Timestamp>,
    Option<Uuid>,
    Option<laravel::time::Timestamp>,
);

async fn create_super_admin(workspace_id: Uuid, email: &str, token: &str) -> laravel::Result<Principal> {
    let member = create_member(workspace_id, email, "Super Admin", "super_admin", &[]).await?;
    create_api_token(member.user.id, workspace_id, token).await?;
    Ok(member)
}

async fn create_admin_with_token(workspace_id: Uuid, email: &str, token: &str) -> laravel::Result<Principal> {
    let member = create_member(workspace_id, email, "Trash Admin", "admin", &[]).await?;
    create_api_token(member.user.id, workspace_id, token).await?;
    Ok(member)
}

async fn create_page(app: &Application, token: &str, slug: &str, title: &str, project_id: &str) -> Value {
    let response = app
        .post("/api/v1/pages")
        .token(token)
        .json(json!({
            "project_id": project_id,
            "title": title,
            "slug": slug,
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama" }],
                "settings": {}
            }
        }))
        .await;
    response.assert_created();
    response.json()
}

async fn create_dataset(app: &Application, token: &str, title: &str) -> String {
    let response = app
        .post("/api/v1/datasets")
        .token(token)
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

async fn audit_count(workspace_id: Uuid, action: &str, target_id: &str) -> laravel::Result<i64> {
    let count: Option<i64> = db::query!(
        "SELECT COUNT(*)::bigint AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = {action} AND target_id = {target_id}"
    )
    .select_one_as()
    .await?;
    Ok(count.unwrap_or(0))
}

async fn insert_deleted_asset(
    workspace_id: Uuid,
    project_id: Uuid,
    owner_id: Uuid,
    slug: &str,
    deleted_at: Option<laravel::time::Timestamp>,
) -> laravel::Result<Uuid> {
    let asset_id = laravel::str::uuid7();
    let title = format!("Deleted {slug}");
    let deleted_by = owner_id;
    db::query!(
        "INSERT INTO assets
         (id, workspace_id, project_id, owner_id, type, title, description, slug, status, color, revision, clicks, views,
          created_at, updated_at, deleted_at, deleted_by)
         VALUES ({asset_id}, {workspace_id}, {project_id}, {owner_id}, 'page', {title}, '', {slug}, 'Published', '#10b981',
                 1, 0, 0, now(), now(), COALESCE({deleted_at}, now()), {deleted_by})"
    )
    .insert()
    .await?;
    Ok(asset_id)
}

#[laravel::test]
async fn trash_policy_validation_and_rewrites_purge_deadlines(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let super_admin = create_super_admin(workspace_id, "trash.policy.super@nuralink.test", SUPER_TOKEN).await?;
    create_admin_with_token(workspace_id, "trash.policy.admin@nuralink.test", ADMIN_TOKEN).await?;

    let page = create_page(
        &app,
        DEMO_API_TOKEN,
        "policy-page",
        "Policy Page",
        DEMO_PROJECT_PRODI_ID,
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("page id").to_owned();
    app.delete(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("purge_after", Value::Null);

    app.put("/api/v1/trash/policy")
        .token(ADMIN_TOKEN)
        .json(json!({ "auto_purge": true, "retention_days": 30, "acknowledge_permanent_deletion": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put("/api/v1/trash/policy")
        .token(DEMO_API_TOKEN)
        .json(json!({ "auto_purge": false, "retention_days": 30 }))
        .await
        .assert_forbidden();

    for body in [
        json!({ "auto_purge": false, "retention_days": 366 }),
        json!({ "auto_purge": false, "retention_days": 6 }),
        json!({ "auto_purge": true, "retention_days": 30, "acknowledge_permanent_deletion": false }),
    ] {
        app.put("/api/v1/trash/policy")
            .token(SUPER_TOKEN)
            .json(body)
            .await
            .assert_status(400)
            .assert_json_path("code", "INVALID_INPUT");
    }

    app.put("/api/v1/trash/policy")
        .token(SUPER_TOKEN)
        .json(json!({ "auto_purge": true, "retention_days": 7, "acknowledge_permanent_deletion": true }))
        .await
        .assert_ok()
        .assert_json_path("auto_purge", true)
        .assert_json_path("retention_days", 7);

    let page_uuid = Uuid::parse_str(&page_id).expect("uuid");
    let purge_after: Option<Option<laravel::time::Timestamp>> =
        db::query!("SELECT purge_after FROM assets WHERE id = {page_uuid}")
            .select_one_as()
            .await?;
    assert!(
        purge_after.flatten().is_some(),
        "policy rewrite sets purge_after on trashed asset"
    );

    let dataset_id = create_dataset(&app, DEMO_API_TOKEN, "Policy Dataset").await;
    app.delete(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(204);
    let dataset_uuid = Uuid::parse_str(&dataset_id).expect("uuid");
    let dataset_archived: Option<bool> = db::query!("SELECT archived FROM datasets WHERE id = {dataset_uuid}")
        .select_one_as()
        .await?;
    assert_eq!(dataset_archived, Some(true));
    let dataset_deleted_at: Option<Option<laravel::time::Timestamp>> =
        db::query!("SELECT deleted_at FROM datasets WHERE id = {dataset_uuid}")
            .select_one_as()
            .await?;
    assert!(dataset_deleted_at.flatten().is_some());
    let dataset_purge_after: Option<Option<laravel::time::Timestamp>> =
        db::query!("SELECT purge_after FROM datasets WHERE id = {dataset_uuid}")
            .select_one_as()
            .await?;
    assert!(dataset_purge_after.flatten().is_some());

    app.put("/api/v1/trash/policy")
        .token(SUPER_TOKEN)
        .json(json!({ "auto_purge": false, "retention_days": 30 }))
        .await
        .assert_ok()
        .assert_json_path("auto_purge", false);
    let cleared: Option<Option<laravel::time::Timestamp>> =
        db::query!("SELECT purge_after FROM assets WHERE id = {page_uuid}")
            .select_one_as()
            .await?;
    assert!(cleared.flatten().is_none());
    let dataset_cleared: Option<Option<laravel::time::Timestamp>> =
        db::query!("SELECT purge_after FROM datasets WHERE id = {dataset_uuid}")
            .select_one_as()
            .await?;
    assert!(dataset_cleared.flatten().is_none());

    assert!(audit_count(workspace_id, "trash_policy_updated", &workspace_id.to_string()).await? >= 2);
    let _ = (admin_id, prodi, super_admin);

    app.put("/api/v1/trash/policy")
        .token(SUPER_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    Ok(())
}

#[laravel::test]
async fn soft_delete_enforces_permissions_revision_public_access_and_audit(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_super_admin(workspace_id, "trash.delete.super@nuralink.test", SUPER_TOKEN).await?;
    let editor = create_member(
        workspace_id,
        "trash.delete.editor@nuralink.test",
        "Trash Editor",
        "content_editor",
        &[prodi],
    )
    .await?;
    create_api_token(editor.user.id, workspace_id, EDITOR_TOKEN).await?;
    create_role(workspace_id, "trash_edit_only", "Edit Only", &["edit"]).await?;
    let edit_only = create_member(
        workspace_id,
        "trash.delete.edit@nuralink.test",
        "Edit Only",
        "trash_edit_only",
        &[prodi],
    )
    .await?;
    create_api_token(edit_only.user.id, workspace_id, EMPTY_TOKEN).await?;

    let own = create_page(&app, EDITOR_TOKEN, "own-delete", "Own Delete", DEMO_PROJECT_PRODI_ID).await;
    let own_id = own["asset"]["id"].as_str().expect("id").to_owned();
    app.post(format!("/api/v1/pages/{own_id}/publish"))
        .token(EDITOR_TOKEN)
        .await
        .assert_ok();
    let slug = app
        .get(format!("/api/v1/pages/{own_id}"))
        .token(EDITOR_TOKEN)
        .await
        .json()["asset"]["slug"]
        .as_str()
        .expect("slug")
        .to_owned();

    app.delete(format!("/api/v1/pages/{own_id}"))
        .token(EDITOR_TOKEN)
        .json(json!({ "expected_revision": 99 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");
    app.delete(format!("/api/v1/pages/{own_id}"))
        .token(EDITOR_TOKEN)
        .json(json!({}))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.delete(format!("/api/v1/pages/{own_id}"))
        .token(EMPTY_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_forbidden();

    app.delete(format!("/api/v1/pages/{own_id}"))
        .token(EDITOR_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("id", own_id.as_str());

    let own_uuid = Uuid::parse_str(&own_id).expect("uuid");
    let row: Option<(
        Option<laravel::time::Timestamp>,
        Option<Uuid>,
        Option<laravel::time::Timestamp>,
    )> = db::query!("SELECT deleted_at, deleted_by, purge_after FROM assets WHERE id = {own_uuid}")
        .select_one_as()
        .await?;
    let (deleted_at, deleted_by, purge_after) = row.expect("asset row");
    assert!(deleted_at.is_some());
    assert_eq!(deleted_by, Some(editor.user.id));
    assert!(purge_after.is_none());
    assert_eq!(audit_count(workspace_id, "asset_trashed", &own_id).await?, 1);

    app.get(format!("/api/v1/public/pages/{slug}")).await.assert_not_found();
    let list = app.get("/api/v1/pages").token(EDITOR_TOKEN).await;
    list.assert_ok();
    assert!(
        !list.text().contains(&own_id),
        "deleted page is hidden from page catalog"
    );

    let admin_page = create_page(
        &app,
        DEMO_API_TOKEN,
        "admin-delete-by-other",
        "Admin Page",
        DEMO_PROJECT_PRODI_ID,
    )
    .await;
    let admin_page_id = admin_page["asset"]["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/pages/{admin_page_id}"))
        .token(EDITOR_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_forbidden();
    app.delete(format!("/api/v1/assets/{admin_page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("success", true);
    let admin_page_uuid = Uuid::parse_str(&admin_page_id).expect("uuid");
    let admin_deleted_by: Option<Option<Uuid>> =
        db::query!("SELECT deleted_by FROM assets WHERE id = {admin_page_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(admin_deleted_by.flatten(), Some(demo_id(DEMO_ADMIN_ID)));
    Ok(())
}

#[laravel::test]
async fn trash_list_visibility_filters_cursor_and_policy_defaults(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    let super_admin = create_super_admin(workspace_id, "trash.list.super@nuralink.test", SUPER_TOKEN).await?;
    create_api_token(admin_id, workspace_id, ADMIN_TOKEN).await?;
    create_role(workspace_id, "trash_owner_only", "Owner Only", &["deleteOwn", "edit"]).await?;
    let owner = create_member(
        workspace_id,
        "trash.list.owner@nuralink.test",
        "Trash Owner",
        "trash_owner_only",
        &[prodi],
    )
    .await?;
    create_api_token(owner.user.id, workspace_id, OWNER_TOKEN).await?;
    create_role(workspace_id, "trash_no_delete", "No Delete", &["edit"]).await?;
    let no_delete = create_member(
        workspace_id,
        "trash.list.none@nuralink.test",
        "No Delete",
        "trash_no_delete",
        &[prodi],
    )
    .await?;
    create_api_token(no_delete.user.id, workspace_id, EMPTY_TOKEN).await?;

    app.get("/api/v1/trash").await.assert_unauthorized();
    app.get("/api/v1/trash").token(EMPTY_TOKEN).await.assert_forbidden();

    for index in 0..27 {
        insert_deleted_asset(workspace_id, prodi, admin_id, &format!("bulk-trash-{index:02}"), None).await?;
    }
    let owner_asset = insert_deleted_asset(workspace_id, prodi, owner.user.id, "owner-trashed", None).await?;
    let kemahasiswaan_asset =
        insert_deleted_asset(workspace_id, kemahasiswaan, admin_id, "kemahasiswaan-trashed", None).await?;

    let first = app.get("/api/v1/trash").token(ADMIN_TOKEN).await;
    first
        .assert_ok()
        .assert_json_path("policy.auto_purge", false)
        .assert_json_path("policy.retention_days", 30)
        .assert_json_path("can_manage_policy", false);
    let first_body = first.json();
    assert_eq!(first_body["items"].as_array().expect("items").len(), 25);
    let next_cursor = first_body["next_cursor"].as_str().expect("next cursor").to_owned();
    let first_ids: Vec<String> = first_body["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| item["id"].as_str().expect("id").to_owned())
        .collect();
    let second = app
        .get(format!("/api/v1/trash?cursor={next_cursor}"))
        .token(ADMIN_TOKEN)
        .await;
    second.assert_ok();
    let second_body = second.json();
    let second_ids: Vec<String> = second_body["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| item["id"].as_str().expect("id").to_owned())
        .collect();
    assert_eq!(second_body["items"].as_array().expect("items").len(), 4);
    for id in &second_ids {
        assert!(!first_ids.contains(id), "cursor pagination does not duplicate items");
    }
    let mut all_ids = first_ids.clone();
    all_ids.extend(second_ids.clone());
    assert_eq!(all_ids.len(), 29);
    assert!(all_ids.contains(&owner_asset.to_string()));
    assert!(all_ids.contains(&kemahasiswaan_asset.to_string()));

    let owner_list = app.get("/api/v1/trash").token(OWNER_TOKEN).await;
    owner_list.assert_ok();
    let owner_items = owner_list.json()["items"].as_array().expect("items").clone();
    assert_eq!(owner_items.len(), 1);
    assert_eq!(owner_items[0]["id"], owner_asset.to_string());
    assert_eq!(owner_items[0]["owner_id"], owner.user.id.to_string());
    assert_eq!(
        owner_items[0]["can_restore"], true,
        "owner with edit + deleteOwn may restore"
    );
    assert_eq!(owner_items[0]["can_purge"], false);

    let super_list = app.get("/api/v1/trash").token(SUPER_TOKEN).await;
    super_list.assert_ok().assert_json_path("can_manage_policy", true);
    assert_eq!(super_list.json()["items"][0]["can_purge"], true);

    let filtered = app
        .get(format!("/api/v1/trash?project_id={DEMO_PROJECT_KEMAHASISWAAN_ID}"))
        .token(ADMIN_TOKEN)
        .await;
    filtered.assert_ok();
    let filtered_items = filtered.json()["items"].as_array().expect("items").clone();
    assert_eq!(filtered_items.len(), 1);
    assert_eq!(filtered_items[0]["id"], kemahasiswaan_asset.to_string());

    app.get("/api/v1/trash?project_id=not-a-uuid")
        .token(ADMIN_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.get("/api/v1/trash?cursor=not-valid-base64!!")
        .token(ADMIN_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    let oversized = "a".repeat(513);
    app.get(format!("/api/v1/trash?cursor={oversized}"))
        .token(ADMIN_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");

    let _ = (super_admin, prodi);
    Ok(())
}

#[laravel::test]
async fn trash_restore_and_purge_rules_audit_and_idempotency(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_super_admin(workspace_id, "trash.restore.super@nuralink.test", SUPER_TOKEN).await?;
    create_api_token(admin_id, workspace_id, ADMIN_TOKEN).await?;

    let page = create_page(
        &app,
        DEMO_API_TOKEN,
        "restore-purge",
        "Restore Purge",
        DEMO_PROJECT_PRODI_ID,
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("id").to_owned();
    app.post(format!("/api/v1/pages/{page_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    let slug = app
        .get(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .json()["asset"]["slug"]
        .as_str()
        .expect("slug")
        .to_owned();
    submit_public_page(&app, &slug, json!({ "f_name": "Peserta" })).await;
    app.delete(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok();

    let trash = app.get("/api/v1/trash").token(ADMIN_TOKEN).await;
    trash.assert_ok();
    let item = trash.json()["items"][0].clone();
    assert_eq!(item["responses"], 1, "trash item counts submissions");
    assert_eq!(item["revision"], 1);

    app.post(format!("/api/v1/trash/{page_id}/restore"))
        .token(ADMIN_TOKEN)
        .json(json!({ "expected_revision": 99 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");
    app.post(format!("/api/v1/trash/{page_id}/restore"))
        .token(ADMIN_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("success", true);

    let page_uuid = Uuid::parse_str(&page_id).expect("uuid");
    let row: Option<AssetRestoreRow> =
        db::query!("SELECT status, revision, deleted_at, deleted_by, purge_after FROM assets WHERE id = {page_uuid}")
            .select_one_as()
            .await?;
    let (status, revision, deleted_at, deleted_by, purge_after) = row.expect("asset row");
    assert_eq!(status, "Inactive");
    assert_eq!(revision, 2);
    assert!(deleted_at.is_none());
    assert!(deleted_by.is_none());
    assert!(purge_after.is_none());
    let draft_revision: Option<i32> = db::query!("SELECT revision FROM asset_drafts WHERE asset_id = {page_uuid}")
        .select_one_as()
        .await?;
    assert_eq!(draft_revision, Some(2));
    let draft_updated_by: Option<Option<Uuid>> =
        db::query!("SELECT updated_by FROM asset_drafts WHERE asset_id = {page_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(draft_updated_by.flatten(), Some(admin_id));
    assert_eq!(audit_count(workspace_id, "asset_restored", &page_id).await?, 1);

    app.post(format!("/api/v1/trash/{page_id}/bogus"))
        .token(ADMIN_TOKEN)
        .json(json!({ "expected_revision": 2 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");

    app.delete(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2 }))
        .await
        .assert_ok();

    app.post(format!("/api/v1/trash/{page_id}/purge"))
        .token(ADMIN_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "acknowledge_permanent_deletion": true,
            "confirmation_phrase": "DELETE PERMANENTLY"
        }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/trash/{page_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "acknowledge_permanent_deletion": true,
            "confirmation_phrase": "PERMANENT DELETE"
        }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post(format!("/api/v1/trash/{page_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "acknowledge_permanent_deletion": false,
            "confirmation_phrase": "DELETE PERMANENTLY"
        }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post(format!("/api/v1/trash/{page_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "acknowledge_permanent_deletion": true,
            "confirmation_phrase": "DELETE PERMANENTLY"
        }))
        .await
        .assert_ok()
        .assert_json_path("success", true);

    let exists: Option<bool> = db::query!("SELECT EXISTS(SELECT 1 FROM assets WHERE id = {page_uuid}) AS exists")
        .select_one_as()
        .await?;
    assert_eq!(exists, Some(false));
    let submissions_left: Option<i64> =
        db::query!("SELECT COUNT(*)::bigint AS count FROM submissions WHERE asset_id = {page_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(submissions_left, Some(0));
    assert_eq!(audit_count(workspace_id, "asset_purged", &page_id).await?, 1);

    app.post(format!("/api/v1/trash/{page_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "acknowledge_permanent_deletion": true,
            "confirmation_phrase": "DELETE PERMANENTLY"
        }))
        .await
        .assert_ok()
        .assert_json_path("success", true);

    let missing = Uuid::nil();
    app.post(format!("/api/v1/trash/{missing}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "acknowledge_permanent_deletion": true,
            "confirmation_phrase": "DELETE PERMANENTLY"
        }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let feature_page = create_page(
        &app,
        DEMO_API_TOKEN,
        "restore-feature",
        "Restore Feature",
        DEMO_PROJECT_PRODI_ID,
    )
    .await;
    let feature_id = feature_page["asset"]["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/pages/{feature_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok();
    set_feature_enabled(workspace_id, "pages", false).await?;
    app.post(format!("/api/v1/trash/{feature_id}/restore"))
        .token(ADMIN_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_forbidden();
    set_feature_enabled(workspace_id, "pages", true).await?;

    let archived_project_page = create_page(
        &app,
        DEMO_API_TOKEN,
        "restore-archived-project",
        "Restore Archived Project",
        DEMO_PROJECT_KEMAHASISWAAN_ID,
    )
    .await;
    let archived_page_id = archived_project_page["asset"]["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/pages/{archived_page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok();
    let kemahasiswaan_uuid = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    db::query!("UPDATE projects SET is_archived = true WHERE id = {kemahasiswaan_uuid}")
        .update()
        .await?;
    app.post(format!("/api/v1/trash/{archived_page_id}/restore"))
        .token(ADMIN_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_forbidden();

    let _ = (prodi, admin_id);
    Ok(())
}

#[laravel::test]
async fn governance_recycle_bin_lists_filters_paginates_restores_and_purges_datasets_and_assets(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_super_admin(workspace_id, "gov.super@nuralink.test", SUPER_TOKEN).await?;
    create_api_token(admin_id, workspace_id, ADMIN_TOKEN).await?;
    create_role(workspace_id, "gov_master_only", "Master Only", &["master", "edit"]).await?;
    let master_user = create_member(
        workspace_id,
        "gov.master@nuralink.test",
        "Master Only",
        "gov_master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_user.user.id, workspace_id, MASTER_TOKEN).await?;
    create_role(workspace_id, "gov_none", "None", &[]).await?;
    let nobody = create_member(workspace_id, "gov.none@nuralink.test", "Nobody", "gov_none", &[prodi]).await?;
    create_api_token(nobody.user.id, workspace_id, EMPTY_TOKEN).await?;

    app.get("/api/v1/governance/recycle-bin").await.assert_unauthorized();
    app.get("/api/v1/governance/recycle-bin")
        .token(EMPTY_TOKEN)
        .await
        .assert_forbidden();

    let dataset_id = create_dataset(&app, DEMO_API_TOKEN, "Governance Dataset").await;
    app.delete(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(204);
    let page = create_page(
        &app,
        DEMO_API_TOKEN,
        "gov-page",
        "Governance Page",
        DEMO_PROJECT_PRODI_ID,
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok();

    let admin_list = app.get("/api/v1/governance/recycle-bin").token(ADMIN_TOKEN).await;
    admin_list
        .assert_ok()
        .assert_json_path("can_manage_policy", false)
        .assert_json_path("policy.auto_purge", false)
        .assert_json_path("policy.retention_days", 30);
    let admin_body = admin_list.json();
    let admin_items = admin_body["items"].as_array().expect("items");
    assert_eq!(admin_items.len(), 2);
    let asset_item = admin_items
        .iter()
        .find(|item| item["origin_module"] == "pages")
        .expect("asset item");
    assert_eq!(asset_item["slug"], "gov-page");
    assert_eq!(asset_item["project_name"], "Program Studi");
    assert!(asset_item["project_color"].is_string());
    assert_eq!(asset_item["deleted_by_name"], "Admin Nuralink");
    assert_eq!(asset_item["child_count"], 0);
    assert_eq!(asset_item["can_restore"], true);
    assert_eq!(asset_item["can_purge"], false);
    let dataset_item = admin_items
        .iter()
        .find(|item| item["origin_module"] == "masters")
        .expect("dataset item");
    assert_eq!(dataset_item["title"], "Governance Dataset");
    assert_eq!(dataset_item["child_count"], 0);
    assert!(admin_body["total_count"].as_i64().expect("total") >= 2);

    let pages_only = app
        .get("/api/v1/governance/recycle-bin?module=pages")
        .token(ADMIN_TOKEN)
        .await;
    pages_only.assert_ok();
    let pages_items = pages_only.json()["items"].as_array().expect("items").clone();
    assert_eq!(pages_items.len(), 1);
    assert_eq!(pages_items[0]["origin_module"], "pages");

    let masters_only = app
        .get("/api/v1/governance/recycle-bin?module=masters")
        .token(ADMIN_TOKEN)
        .await;
    masters_only.assert_ok();
    assert_eq!(masters_only.json()["items"].as_array().expect("items").len(), 1);

    let master_list = app.get("/api/v1/governance/recycle-bin").token(MASTER_TOKEN).await;
    master_list.assert_ok();
    let master_items = master_list.json()["items"].as_array().expect("items").clone();
    assert_eq!(master_items.len(), 1);
    assert_eq!(master_items[0]["origin_module"], "masters");
    assert_eq!(master_items[0]["can_restore"], true);

    app.get("/api/v1/governance/recycle-bin?module=unknown")
        .token(ADMIN_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.get("/api/v1/governance/recycle-bin?cursor=bad-cursor")
        .token(ADMIN_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.get("/api/v1/governance/recycle-bin?project_id=invalid")
        .token(ADMIN_TOKEN)
        .await
        .assert_ok();

    for index in 0..51 {
        insert_deleted_asset(workspace_id, prodi, admin_id, &format!("gov-bulk-{index:02}"), None).await?;
    }
    let page_one = app.get("/api/v1/governance/recycle-bin").token(ADMIN_TOKEN).await;
    page_one.assert_ok();
    let page_one_body = page_one.json();
    assert_eq!(page_one_body["items"].as_array().expect("items").len(), 50);
    let next_cursor = page_one_body["next_cursor"].as_str().expect("next_cursor").to_owned();
    let page_two = app
        .get(format!("/api/v1/governance/recycle-bin?cursor={next_cursor}"))
        .token(ADMIN_TOKEN)
        .await;
    page_two.assert_ok();
    let page_two_items = page_two.json()["items"].as_array().expect("items").clone();
    assert!(!page_two_items.is_empty());
    assert!(page_two_items.len() <= 50);

    let dataset_uuid = Uuid::parse_str(&dataset_id).expect("uuid");
    app.post(format!("/api/v1/governance/recycle-bin/masters/{dataset_id}/restore"))
        .token(EMPTY_TOKEN)
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/governance/recycle-bin/masters/{dataset_id}/restore"))
        .token(MASTER_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("message", "Item berhasil dipulihkan.");
    let restored: Option<(bool, Option<laravel::time::Timestamp>)> =
        db::query!("SELECT archived, deleted_at FROM datasets WHERE id = {dataset_uuid}")
            .select_one_as()
            .await?;
    let (archived, deleted_at) = restored.expect("dataset row");
    assert!(!archived);
    assert!(deleted_at.is_none());
    assert_eq!(
        audit_count(workspace_id, "recycle_item_restored", &dataset_id).await?,
        1
    );

    app.delete(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(204);
    app.post(format!("/api/v1/governance/recycle-bin/masters/{dataset_id}/purge"))
        .token(ADMIN_TOKEN)
        .json(json!({ "confirmation_phrase": "PERMANENT DELETE" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/governance/recycle-bin/masters/{dataset_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({ "confirmation_phrase": "DELETE PERMANENTLY" }))
        .await
        .assert_status(400)
        .assert_json_path("code", "PHRASE_MISMATCH");
    app.post(format!("/api/v1/governance/recycle-bin/masters/{dataset_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({ "confirmation_phrase": "PERMANENT DELETE" }))
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("message", "Item dihapus permanen.");
    let dataset_exists: Option<bool> =
        db::query!("SELECT EXISTS(SELECT 1 FROM datasets WHERE id = {dataset_uuid}) AS exists")
            .select_one_as()
            .await?;
    assert_eq!(dataset_exists, Some(false));
    assert_eq!(audit_count(workspace_id, "recycle_item_purged", &dataset_id).await?, 1);
    app.post(format!("/api/v1/governance/recycle-bin/masters/{dataset_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({ "confirmation_phrase": "PERMANENT DELETE" }))
        .await
        .assert_ok();

    app.post(format!("/api/v1/governance/recycle-bin/links/{page_id}/restore"))
        .token(ADMIN_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post(format!("/api/v1/governance/recycle-bin/pages/{page_id}/restore"))
        .token(ADMIN_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("success", true);
    let page_uuid = Uuid::parse_str(&page_id).expect("uuid");
    let restored_page: Option<(String, i32)> = db::query!("SELECT status, revision FROM assets WHERE id = {page_uuid}")
        .select_one_as()
        .await?;
    assert_eq!(restored_page, Some(("Inactive".to_owned(), 2)));

    app.delete(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2 }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/governance/recycle-bin/pages/{page_id}/purge"))
        .token(ADMIN_TOKEN)
        .json(json!({ "confirmation_phrase": "PERMANENT DELETE" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/governance/recycle-bin/pages/{page_id}/purge"))
        .token(SUPER_TOKEN)
        .json(json!({ "confirmation_phrase": "PERMANENT DELETE" }))
        .await
        .assert_ok()
        .assert_json_path("success", true);
    let asset_exists: Option<bool> = db::query!("SELECT EXISTS(SELECT 1 FROM assets WHERE id = {page_uuid}) AS exists")
        .select_one_as()
        .await?;
    assert_eq!(asset_exists, Some(false));
    assert_eq!(audit_count(workspace_id, "recycle_item_purged", &page_id).await?, 1);

    app.post("/api/v1/governance/recycle-bin/pages/not-a-uuid/restore")
        .token(ADMIN_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post(format!("/api/v1/governance/recycle-bin/pages/{page_id}/purge"))
        .token(SUPER_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");

    Ok(())
}

#[laravel::test]
async fn web_recycle_bin_page_policy_restore_purge_and_delete_page(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let super_admin = create_super_admin(workspace_id, "web.trash.super@nuralink.test", SUPER_TOKEN).await?;
    let admin = create_admin_with_token(workspace_id, "web.trash.admin@nuralink.test", ADMIN_TOKEN).await?;
    let editor = create_member(
        workspace_id,
        "web.trash.editor@nuralink.test",
        "Web Editor",
        "content_editor",
        &[prodi],
    )
    .await?;
    create_api_token(editor.user.id, workspace_id, EDITOR_TOKEN).await?;
    create_role(workspace_id, "web_trash_none", "Web Trash None", &[]).await?;
    let nobody = create_member(
        workspace_id,
        "web.trash.none@nuralink.test",
        "Web Nobody",
        "web_trash_none",
        &[prodi],
    )
    .await?;
    create_role(workspace_id, "web_trash_pending", "Web Pending", &[]).await?;

    app.get("/recycle-bin").await.assert_redirect_to("/login");
    app.get("/recycle-bin").acting_as(&nobody).await.assert_forbidden();

    app.get("/recycle-bin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Trash/Index")
        .equals("items", json!([]))
        .equals("can_manage_policy", false)
        .equals("policy.auto_purge", false)
        .equals("policy.retention_days", 30)
        .equals("total_count", 0)
        .equals("filters.module", Value::Null)
        .equals("error", Value::Null)
        .satisfies("projects", |projects: Value| {
            projects.as_array().is_some_and(|items| !items.is_empty())
        });

    let page = create_page(
        &app,
        EDITOR_TOKEN,
        "web-delete-page",
        "Web Delete Page",
        DEMO_PROJECT_PRODI_ID,
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("id").to_owned();

    app.delete(format!("/pages/{page_id}"))
        .acting_as(&editor)
        .json(json!({ "expected_revision": 99 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Halaman berubah. Muat ulang lalu coba lagi.");
    let deleted = app
        .delete(format!("/pages/{page_id}"))
        .acting_as(&editor)
        .json(json!({ "expected_revision": 1 }))
        .await;
    deleted.assert_redirect_to("/pages");
    app.get("/recycle-bin")
        .acting_as(&super_admin)
        .with_cookies_from(&deleted)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Trash/Index")
        .equals("items.0.id", page_id.as_str())
        .equals("items.0.origin_module", "pages")
        .equals("can_manage_policy", true)
        .equals("items.0.can_restore", true)
        .equals("items.0.can_purge", true)
        .flash("toast", "Halaman dipindahkan ke recycle bin.");

    app.get("/recycle-bin?module=bogus")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Trash/Index")
        .equals("items", json!([]))
        .satisfies("error", |error: Option<String>| {
            error.is_some_and(|value| !value.is_empty())
        });

    let admin_policy = app
        .post("/trash/policy")
        .acting_as(&admin)
        .from("/recycle-bin")
        .header("content-type", "application/json")
        .header("accept", "text/html")
        .body(json!({ "auto_purge": true, "retention_days": 30, "acknowledge_permanent_deletion": true }).to_string())
        .await;
    admin_policy.assert_redirect_back_with_errors(&["general"]);
    app.get("/recycle-bin")
        .acting_as(&admin)
        .with_cookies_from(&admin_policy)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Trash/Index")
        .equals("errors.general", "Hanya Super Admin yang dapat mengubah kebijakan.");

    let policy_saved = app
        .post("/trash/policy")
        .acting_as(&super_admin)
        .json(json!({ "auto_purge": true, "retention_days": 14, "acknowledge_permanent_deletion": true }))
        .await;
    policy_saved.assert_redirect_to("/recycle-bin");
    app.get("/recycle-bin")
        .acting_as(&super_admin)
        .with_cookies_from(&policy_saved)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Trash/Index")
        .equals("policy.auto_purge", true)
        .equals("policy.retention_days", 14)
        .flash("toast", "Kebijakan retensi disimpan.");

    let restored = app
        .post(format!("/recycle-bin/pages/{page_id}/restore"))
        .acting_as(&editor)
        .json(json!({}))
        .await;
    restored.assert_redirect_to("/recycle-bin");
    app.get("/recycle-bin")
        .acting_as(&super_admin)
        .with_cookies_from(&restored)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Trash/Index")
        .flash("toast", "Item berhasil dipulihkan.");

    app.delete(format!("/pages/{page_id}"))
        .acting_as(&editor)
        .json(json!({ "expected_revision": 2 }))
        .await
        .assert_redirect_to("/pages");

    let wrong_phrase = app
        .post(format!("/recycle-bin/pages/{page_id}/purge"))
        .acting_as(&super_admin)
        .json(json!({ "confirmation_phrase": "DELETE PERMANENTLY" }))
        .await;
    wrong_phrase
        .assert_unprocessable()
        .assert_json_path("field_errors.general", "Frasa konfirmasi tidak sesuai.");
    let purged = app
        .post(format!("/recycle-bin/pages/{page_id}/purge"))
        .acting_as(&super_admin)
        .json(json!({ "confirmation_phrase": "PERMANENT DELETE" }))
        .await;
    purged.assert_redirect_to("/recycle-bin");
    app.get("/recycle-bin")
        .acting_as(&super_admin)
        .with_cookies_from(&purged)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Trash/Index")
        .equals("items", json!([]))
        .flash("toast", "Item dihapus permanen.");

    let _ = (admin, prodi);
    Ok(())
}

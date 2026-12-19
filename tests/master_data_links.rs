mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::testing::prelude::*;
use serde_json::json;
use support::{create_api_token, create_member, create_role, demo_id, seed_demo};

async fn create_dataset(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/datasets").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

fn dataset_body(project_id: &str, title: &str) -> serde_json::Value {
    json!({
        "project_id": project_id,
        "title": title,
        "columns": ["ID", "Name"],
        "key_column": "ID",
        "rows": [{ "ID": "A1", "Name": "Alpha" }],
    })
}

fn lookup_field(master_id: &str) -> serde_json::Value {
    json!({
        "id": "f_kode",
        "type": "short",
        "label": "Kode",
        "required": false,
        "master_id": master_id,
        "master_version": 1,
        "key_column": "ID",
        "lookup_field": "f_nama",
        "lookup_column": "Name",
    })
}

async fn create_page(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn publish_page(app: &Application, page_id: &str) -> serde_json::Value {
    let response = app
        .post(format!("/api/v1/pages/{page_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    response.assert_ok();
    response.json()
}

#[laravel::test]
async fn dataset_page_links_report_draft_and_published_bindings_scoped_to_project_access(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let draft_dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Draft Dataset")).await;
    let draft_dataset_id = draft_dataset["dataset"]["id"]
        .as_str()
        .expect("draft dataset id")
        .to_owned();
    let published_dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Published Dataset")).await;
    let published_dataset_id = published_dataset["dataset"]["id"]
        .as_str()
        .expect("published dataset id")
        .to_owned();
    let kemahasiswaan_dataset = create_dataset(
        &app,
        dataset_body(DEMO_PROJECT_KEMAHASISWAAN_ID, "Kemahasiswaan Dataset"),
    )
    .await;
    let kemahasiswaan_dataset_id = kemahasiswaan_dataset["dataset"]["id"]
        .as_str()
        .expect("kemahasiswaan dataset id")
        .to_owned();

    let draft_page = create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Halaman Draft",
            "slug": "halaman-draft",
            "initial_draft": { "fields": [lookup_field(&draft_dataset_id)] },
        }),
    )
    .await;
    let draft_page_id = draft_page["asset"]["id"].as_str().expect("draft page id").to_owned();

    let published_page = create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Halaman Terbit",
            "slug": "halaman-terbit",
            "initial_draft": { "fields": [lookup_field(&published_dataset_id)] },
        }),
    )
    .await;
    let published_page_id = published_page["asset"]["id"]
        .as_str()
        .expect("published page id")
        .to_owned();
    publish_page(&app, &published_page_id).await;

    let kemahasiswaan_page = create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Halaman Kemahasiswaan",
            "slug": "halaman-kemahasiswaan",
            "initial_draft": { "fields": [lookup_field(&kemahasiswaan_dataset_id)] },
        }),
    )
    .await;
    let kemahasiswaan_page_id = kemahasiswaan_page["asset"]["id"]
        .as_str()
        .expect("kemahasiswaan page id")
        .to_owned();

    // Admin/super-admin sees links across every workspace project, from drafts and active snapshots.
    let admin_links = app.get("/api/v1/datasets/page-links").token(DEMO_API_TOKEN).await;
    admin_links.assert_ok();
    let admin_body = admin_links.json();
    let links = admin_body["links"].as_object().expect("links map");
    assert_eq!(links.len(), 3);
    assert_eq!(links[&draft_dataset_id][0]["id"], draft_page_id.as_str());
    assert_eq!(links[&draft_dataset_id][0]["title"], "Halaman Draft");
    assert_eq!(links[&published_dataset_id][0]["id"], published_page_id.as_str());
    assert_eq!(links[&published_dataset_id][0]["title"], "Halaman Terbit");
    assert_eq!(
        links[&kemahasiswaan_dataset_id][0]["id"],
        kemahasiswaan_page_id.as_str()
    );

    // A master operator scoped to Prodi only sees Prodi pages, never Kemahasiswaan links.
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    let prodi_member = create_member(
        workspace_id,
        "links.prodi@nuralink.test",
        "Links Prodi",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(prodi_member.user.id, workspace_id, "links-prodi-token").await?;
    let scoped_links = app.get("/api/v1/datasets/page-links").token("links-prodi-token").await;
    scoped_links.assert_ok();
    let scoped_body = scoped_links.json();
    let scoped = scoped_body["links"].as_object().expect("scoped links");
    assert!(scoped.contains_key(&draft_dataset_id));
    assert!(scoped.contains_key(&published_dataset_id));
    assert!(!scoped.contains_key(&kemahasiswaan_dataset_id));

    // A master operator with no assigned projects sees no page links.
    let none_member = create_member(
        workspace_id,
        "links.none@nuralink.test",
        "Links None",
        "master_only",
        &[],
    )
    .await?;
    create_api_token(none_member.user.id, workspace_id, "links-none-token").await?;
    app.get("/api/v1/datasets/page-links")
        .token("links-none-token")
        .await
        .assert_ok()
        .assert_json(json!({ "links": {} }));

    Ok(())
}

#[laravel::test]
async fn dataset_archive_is_blocked_by_published_page_binding_but_not_draft_or_inactive_pages(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    // Draft-only binding does not block archive.
    let draft_dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Draft Only Binding")).await;
    let draft_dataset_id = draft_dataset["dataset"]["id"]
        .as_str()
        .expect("draft dataset id")
        .to_owned();
    create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Binding Draft",
            "slug": "binding-draft",
            "initial_draft": { "fields": [lookup_field(&draft_dataset_id)] },
        }),
    )
    .await;
    app.delete(format!("/api/v1/datasets/{draft_dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();
    app.get(format!("/api/v1/datasets/{draft_dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("dataset.archived", true);

    // Active published page binding blocks archive with 409 DATASET_IN_USE.
    let published_dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Published Binding")).await;
    let published_dataset_id = published_dataset["dataset"]["id"]
        .as_str()
        .expect("published dataset id")
        .to_owned();
    let page = create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Binding Terbit",
            "slug": "binding-terbit",
            "initial_draft": { "fields": [lookup_field(&published_dataset_id)] },
        }),
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &page_id).await;

    app.delete(format!("/api/v1/datasets/{published_dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(409)
        .assert_json_path("code", "DATASET_IN_USE");
    app.get(format!("/api/v1/datasets/{published_dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("dataset.archived", false);

    // Deactivating the page removes the active published binding and allows archive.
    app.post(format!("/api/v1/pages/{page_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.delete(format!("/api/v1/datasets/{published_dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();
    app.get(format!("/api/v1/datasets/{published_dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("dataset.archived", true);

    Ok(())
}

#[laravel::test]
async fn page_draft_accepts_master_binding_camel_aliases_and_validates_binding(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Alias Dataset")).await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("dataset id").to_owned();

    let page = create_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Alias Binding",
            "slug": "alias-binding",
            "initial_draft": {
                "fields": [{
                    "id": "f_kode",
                    "type": "short",
                    "label": "Kode",
                    "masterId": dataset_id,
                    "masterVersion": 1,
                    "keyColumn": "ID",
                    "lookupField": "f_nama",
                    "lookupColumn": "Name"
                }]
            },
        }),
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("page id").to_owned();
    let detail = app.get(format!("/api/v1/pages/{page_id}")).token(DEMO_API_TOKEN).await;
    detail.assert_ok();
    let body = detail.json();
    let field = &body["draft"]["fields"][0];
    assert_eq!(field["master_id"], dataset_id.as_str());
    assert_eq!(field["master_version"], 1);
    assert_eq!(field["key_column"], "ID");
    assert_eq!(field["lookup_field"], "f_nama");
    assert_eq!(field["lookup_column"], "Name");

    let zero = "00000000-0000-0000-0000-000000000000";
    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Invalid Nil Binding",
            "initial_draft": { "fields": [lookup_field(zero)] },
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.fields", |message: String| !message.is_empty());

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Invalid Version",
            "initial_draft": {
                "fields": [{
                    "id": "f_kode",
                    "type": "short",
                    "label": "Kode",
                    "master_id": dataset_id,
                    "master_version": 0
                }]
            },
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.fields", |message: String| !message.is_empty());

    Ok(())
}

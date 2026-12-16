mod support;

use app::models::Project;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, seed_demo};

async fn create_page(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/pages").token(token).json(body).await;
    response.assert_created();
    response.json()
}

fn page_id(detail: &serde_json::Value) -> String {
    detail["asset"]["id"].as_str().expect("page id").to_owned()
}

#[laravel::test]
async fn api_pages_endpoints_require_a_bearer_token(app: Application) {
    let page_id = laravel::str::uuid7();
    let cases: Vec<(&str, String)> = vec![
        ("GET", "/api/v1/pages".to_owned()),
        ("POST", "/api/v1/pages".to_owned()),
        ("GET", format!("/api/v1/pages/{page_id}")),
        ("PUT", format!("/api/v1/pages/{page_id}/draft")),
        ("POST", format!("/api/v1/pages/{page_id}/publish")),
        ("POST", format!("/api/v1/pages/{page_id}/deactivate")),
    ];

    for (method, path) in cases {
        let response = match method {
            "GET" => app.get(&path).await,
            "POST" => app.post(&path).json(json!({})).await,
            _ => app.put(&path).json(json!({})).await,
        };
        response
            .assert_unauthorized()
            .assert_json_path("code", "UNAUTHORIZED")
            .assert_json_path("message", "Unauthenticated.");
    }
}

#[laravel::test]
async fn api_creates_page_with_defaults_fields_settings_and_normalized_metadata(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "  Form Pendaftaran  ",
            "description": "  Deskripsi  ",
            "slug": " Form Pendaftaran! "
        }),
    )
    .await;
    let asset_id = page_id(&created);
    assert_eq!(created["asset"]["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(created["asset"]["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(created["asset"]["owner_id"], DEMO_ADMIN_ID);
    assert_eq!(created["asset"]["type"], "page");
    assert_eq!(created["asset"]["title"], "Form Pendaftaran");
    assert_eq!(created["asset"]["description"], "Deskripsi");
    assert_eq!(created["asset"]["slug"], "form-pendaftaran");
    assert_eq!(created["asset"]["status"], "Draft");
    assert_eq!(created["asset"]["color"], "#10b981");
    assert_eq!(created["asset"]["revision"], 1);
    assert_eq!(created["asset"]["clicks"], 0);
    assert_eq!(created["asset"]["views"], 0);
    assert!(created["asset"]["created_at"].is_string());
    assert!(created["asset"]["updated_at"].is_string());

    assert_eq!(created["draft"]["asset_id"], asset_id.as_str());
    assert_eq!(created["draft"]["revision"], 1);
    assert_eq!(created["draft"]["updated_by"], DEMO_ADMIN_ID);
    assert!(created["draft"]["updated_at"].is_string());
    assert_eq!(created["draft"]["fields"].as_array().expect("fields").len(), 2);
    assert_eq!(created["draft"]["fields"][0]["id"], "f_name");
    assert_eq!(created["draft"]["fields"][0]["type"], "short");
    assert_eq!(created["draft"]["fields"][0]["label"], "Full Name");
    assert_eq!(created["draft"]["fields"][0]["required"], true);
    assert_eq!(created["draft"]["fields"][1]["id"], "f_email");
    assert_eq!(created["draft"]["fields"][1]["type"], "email");
    assert_eq!(created["draft"]["fields"][1]["label"], "Email Address");
    assert_eq!(created["draft"]["fields"][1]["required"], false);
    assert_eq!(created["draft"]["fields"][1]["sensitive"], true);

    let settings = &created["draft"]["settings"];
    assert_eq!(settings["locale"], "id");
    assert_eq!(settings["collect_responses"], true);
    assert_eq!(settings["allow_manual"], true);
    assert_eq!(settings["receipt"], true);
    assert_eq!(settings["approval"], false);
    assert_eq!(settings["protected"], false);
    assert_eq!(settings["password_set"], false);
    assert_eq!(settings["unique_key"], false);
    assert_eq!(settings["ticket"], false);
    assert_eq!(settings["show_tracking_stages"], false);
    assert_eq!(settings["result_mode"], "personal");
    assert!(settings.get("start_at").is_none());
    assert!(settings.get("end_at").is_none());
    assert!(settings.get("unique_field_id").is_none());
    assert!(settings.get("password").is_none());
    assert!(settings.get("password_hash").is_none());
    assert!(!created.to_string().contains("password_hash"));

    let stored: Option<String> =
        db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<String>()
            .await?;
    let stored_fields: serde_json::Value =
        serde_json::from_str(&stored.expect("stored fields")).expect("valid fields json");
    assert_eq!(stored_fields[0]["id"], "f_name");
    assert_eq!(stored_fields[1]["id"], "f_email");

    let blank = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "title": "  ",
            "slug": "abc"
        }),
    )
    .await;
    assert_eq!(blank["asset"]["title"], "Untitled page");
    assert_eq!(blank["asset"]["slug"], "abc");
    assert_eq!(blank["asset"]["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(blank["asset"]["revision"], 1);
    assert_eq!(blank["asset"]["status"], "Draft");
    assert_eq!(blank["draft"]["revision"], 1);
    assert_eq!(blank["draft"]["fields"][0]["id"], "f_name");
    assert_eq!(blank["draft"]["fields"][1]["id"], "f_email");

    let derived = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "title": "Acara Kampus"
        }),
    )
    .await;
    assert_eq!(derived["asset"]["slug"], "acara-kampus");
    assert_eq!(derived["asset"]["project_id"], DEMO_PROJECT_PRODI_ID);

    Ok(())
}

#[laravel::test]
async fn api_creates_page_with_custom_fields_settings_and_hashes_password(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Form Lengkap",
            "slug": "form-lengkap",
            "initial_draft": {
                "fields": [
                    { "id": "f_head", "type": "heading", "label": "  Bagian 1  " },
                    { "id": "f_mark", "type": "markdown", "label": "Info" },
                    { "id": "f_break", "type": "break", "label": "" },
                    { "id": "f_short", "type": "short", "label": "  Nama  ", "required": true },
                    { "id": "f_para", "type": "paragraph", "label": "Alamat" },
                    {
                        "id": "f_drop",
                        "type": "dropdown",
                        "label": "Pilih",
                        "options": [
                            { "id": "a", "label": "  Alpha  " },
                            { "id": "b", "label": "Beta" }
                        ],
                        "default_value": "Alpha"
                    },
                    {
                        "id": "f_choice",
                        "type": "choice",
                        "label": "Pilihan",
                        "required": true,
                        "options": [{ "id": "x", "label": "X" }]
                    },
                    {
                        "id": "f_checks",
                        "type": "checkboxes",
                        "label": "Centang",
                        "options": [
                            { "id": "c1", "label": "C1" },
                            { "id": "c2", "label": "C2" }
                        ]
                    },
                    { "id": "f_date", "type": "date", "label": "Tanggal" },
                    { "id": "f_email", "type": "email", "label": "Email", "sensitive": true },
                    { "id": "f_num", "type": "number", "label": "Angka" },
                    { "id": "f_phone", "type": "phone", "label": "Telepon" },
                    { "id": "f_rating", "type": "rating", "label": "Rating", "default_value": "5" },
                    { "id": "f_pin", "type": "pin", "label": "PIN" },
                    { "id": "f_terms", "type": "terms", "label": "Saya setuju", "required": true }
                ],
                "settings": {
                    "locale": "EN",
                    "collect_responses": true,
                    "allow_manual": false,
                    "receipt": false,
                    "approval": true,
                    "protected": true,
                    "password": "secret1",
                    "unique_key": true,
                    "unique_field_id": "f_short",
                    "ticket": true,
                    "show_tracking_stages": true,
                    "result_mode": "score"
                }
            }
        }),
    )
    .await;
    let asset_id = page_id(&created);
    let draft = &created["draft"];
    assert_eq!(draft["fields"].as_array().expect("fields").len(), 15);
    assert_eq!(draft["fields"][0]["label"], "Bagian 1");
    assert_eq!(draft["fields"][3]["label"], "Nama");
    assert_eq!(draft["fields"][4]["id"], "f_para");
    assert_eq!(draft["fields"][5]["options"][0]["label"], "Alpha");
    assert_eq!(draft["fields"][14]["type"], "terms");
    assert_eq!(draft["fields"][14]["label"], "Saya setuju");

    let settings = &draft["settings"];
    assert_eq!(settings["locale"], "en");
    assert_eq!(settings["collect_responses"], true);
    assert_eq!(settings["allow_manual"], false);
    assert_eq!(settings["receipt"], false);
    assert_eq!(settings["approval"], true);
    assert_eq!(settings["protected"], true);
    assert_eq!(settings["password_set"], true);
    assert_eq!(settings["unique_key"], true);
    assert_eq!(settings["unique_field_id"], "f_short");
    assert_eq!(settings["ticket"], true);
    assert_eq!(settings["show_tracking_stages"], true);
    assert_eq!(settings["result_mode"], "score");
    assert!(settings.get("password").is_none());
    assert!(settings.get("password_hash").is_none());
    let response_text = created.to_string();
    assert!(!response_text.contains("secret1"));
    assert!(!response_text.contains("password_hash"));

    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");
    let stored_hash: Option<Option<String>> =
        db::query!("SELECT settings->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_uuid}")
            .select_one_as()
            .await?;
    let stored_hash = stored_hash.flatten().expect("password hash stored");
    assert_ne!(stored_hash, "secret1");
    assert!(!stored_hash.is_empty());

    Ok(())
}

#[laravel::test]
async fn api_create_validates_json_fields_and_settings_without_writing_rows(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Failed to parse JSON body");

    let field_cases = [
        json!([{ "id": "f1", "type": "short", "label": "   " }]),
        json!([
            { "id": "f1", "type": "short", "label": "A" },
            { "id": "f1", "type": "short", "label": "B" }
        ]),
        json!([{ "id": "f1", "type": "weird", "label": "X" }]),
        json!([{ "id": "bad id", "type": "short", "label": "X" }]),
        json!([{ "id": "f1", "type": "choice", "label": "Choice" }]),
        json!([{
            "id": "f1",
            "type": "dropdown",
            "label": "Drop",
            "options": [{ "id": "a", "label": " " }]
        }]),
        json!([{
            "id": "f1",
            "type": "dropdown",
            "label": "Drop",
            "options": [
                { "id": "a", "label": "A" },
                { "id": "a", "label": "B" }
            ]
        }]),
        json!([{
            "id": "f1",
            "type": "dropdown",
            "label": "Drop",
            "options": [{ "id": "a", "label": "A" }],
            "default_value": "Z"
        }]),
        json!([{ "id": "f1", "type": "rating", "label": "Rating", "default_value": "6" }]),
        json!(
            (0..201)
                .map(|index| json!({
                    "id": format!("f{index}"),
                    "type": "short",
                    "label": format!("Field {index}")
                }))
                .collect::<Vec<_>>()
        ),
    ];

    for fields in field_cases {
        app.post("/api/v1/pages")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "title": "Invalid Fields",
                "initial_draft": { "fields": fields }
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path_where("field_errors.fields", |message: String| !message.is_empty());
    }

    let settings_cases = [
        (json!({ "start_at": "not-a-date" }), "start_at"),
        (json!({ "end_at": "not-a-date" }), "end_at"),
        (
            json!({
                "start_at": "2026-01-02T00:00:00Z",
                "end_at": "2026-01-01T00:00:00Z"
            }),
            "end_at",
        ),
        (
            json!({
                "start_at": "2026-01-01T00:00:00Z",
                "end_at": "2026-01-01T00:00:00Z"
            }),
            "end_at",
        ),
        (json!({ "unique_key": true }), "unique_field_id"),
        (
            json!({ "unique_key": true, "unique_field_id": "missing" }),
            "unique_field_id",
        ),
        (json!({ "protected": true }), "password"),
        (json!({ "protected": true, "password": "abc" }), "password"),
    ];

    for (settings, field) in settings_cases {
        app.post("/api/v1/pages")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "title": "Invalid Settings",
                "initial_draft": { "settings": settings }
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path_where(&format!("field_errors.{field}"), |message: String| !message.is_empty());
    }

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Content Unique",
            "initial_draft": {
                "fields": [{ "id": "f_head", "type": "heading", "label": "Heading" }],
                "settings": { "unique_key": true, "unique_field_id": "f_head" }
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.unique_field_id", |message: String| !message.is_empty());

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "a".repeat(256),
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.title", |message: String| !message.is_empty());

    app.assert_database_count("assets", 0).await;
    app.assert_database_count("asset_drafts", 0).await;

    Ok(())
}

#[laravel::test]
async fn api_list_and_get_pages_enforce_visibility_ordering_type_and_workspace_isolation(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let prodi_page = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Prodi Page",
            "slug": "prodi-page"
        }),
    )
    .await;
    let prodi_id = page_id(&prodi_page);
    let kem_page = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Kemahasiswaan Page",
            "slug": "kem-page"
        }),
    )
    .await;
    let kem_id = page_id(&kem_page);
    let deleted_page = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Deleted Page",
            "slug": "deleted-page"
        }),
    )
    .await;
    let deleted_id = Uuid::parse_str(&page_id(&deleted_page)).expect("uuid");
    db::query!("UPDATE assets SET deleted_at = now() WHERE id = {deleted_id}")
        .update()
        .await?;

    let link = app
        .post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Link Asset",
            "slug": "link-asset",
            "initial_draft": { "link": { "target": "https://example.test" } }
        }))
        .await;
    link.assert_created();
    let link_id = link.json()["asset"]["id"].as_str().expect("link id").to_owned();

    let global_admin = create_member(workspace_id, "global.pages@nuralink.test", "Global Admin", "admin", &[]).await?;
    create_api_token(global_admin.user.id, workspace_id, "global-pages-token").await?;
    let global_page = create_page(
        &app,
        "global-pages-token",
        json!({
            "title": "Global Page",
            "slug": "global-page"
        }),
    )
    .await;
    assert!(global_page["asset"]["project_id"].is_null());
    let global_id = page_id(&global_page);

    app.put(format!("/api/v1/pages/{prodi_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Prodi Updated" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 2);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-pages-list-token").await?;
    let editor_list = app.get("/api/v1/pages").token("editor-pages-list-token").await;
    editor_list
        .assert_ok()
        .assert_json_count_at("pages", 2)
        .assert_json_path("pages.0.id", prodi_id.as_str());
    let editor_ids: Vec<String> = editor_list.json()["pages"]
        .as_array()
        .expect("pages")
        .iter()
        .map(|page| page["id"].as_str().expect("id").to_owned())
        .collect();
    assert!(editor_ids.contains(&global_id));
    assert!(!editor_ids.contains(&kem_id));
    assert!(!editor_ids.contains(&link_id));
    assert!(!editor_ids.contains(&deleted_id.to_string()));

    let analyst = create_member(
        workspace_id,
        "analyst.pages@nuralink.test",
        "Analyst Pages",
        "data_analyst",
        &[],
    )
    .await?;
    create_api_token(analyst.user.id, workspace_id, "analyst-pages-token").await?;
    app.get("/api/v1/pages")
        .token("analyst-pages-token")
        .await
        .assert_ok()
        .assert_json_count_at("pages", 1)
        .assert_json_path("pages.0.id", global_id.as_str());

    let admin_list = app.get("/api/v1/pages").token(DEMO_API_TOKEN).await;
    admin_list
        .assert_ok()
        .assert_json_count_at("pages", 3)
        .assert_json_path("pages.0.id", prodi_id.as_str())
        .assert_json_path("pages.0.title", "Prodi Updated");

    for page in admin_list.json()["pages"].as_array().expect("pages") {
        assert_eq!(page["type"], "page");
        assert_eq!(page["workspace_id"], DEMO_WORKSPACE_ID);
    }

    app.get(format!("/api/v1/pages/{prodi_id}"))
        .token("editor-pages-list-token")
        .await
        .assert_ok()
        .assert_json_path("asset.id", prodi_id.as_str())
        .assert_json_path("draft.asset_id", prodi_id.as_str())
        .assert_json_path("draft.fields.0.id", "f_name");

    app.get(format!("/api/v1/pages/{kem_id}"))
        .token("editor-pages-list-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/pages/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing = laravel::str::uuid7();
    app.get(format!("/api/v1/pages/{missing}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    app.get(format!("/api/v1/pages/{link_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    let other_workspace = create_workspace("Other Pages", "other-pages").await?;
    let other_project = Project::factory().for_workspace(other_workspace).create().await?;
    let other_admin = create_member(
        other_workspace,
        "other.pages@nuralink.test",
        "Other Pages Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-pages-token").await?;

    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": other_project.id.to_string(),
            "title": "Foreign Project"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/pages")
        .token("other-pages-token")
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Foreign Project"
        }))
        .await
        .assert_forbidden();

    let other_page = create_page(
        &app,
        "other-pages-token",
        json!({
            "project_id": other_project.id.to_string(),
            "title": "Other Workspace Page",
            "slug": "other-workspace-page"
        }),
    )
    .await;
    let other_id = page_id(&other_page);

    app.get(format!("/api/v1/pages/{other_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");
    app.get(format!("/api/v1/pages/{prodi_id}"))
        .token("other-pages-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    app.get("/api/v1/pages")
        .token("other-pages-token")
        .await
        .assert_ok()
        .assert_json_count_at("pages", 1)
        .assert_json_path("pages.0.id", other_id.as_str());

    Ok(())
}

#[laravel::test]
async fn api_update_draft_validates_revision_fields_settings_and_password_retention(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let created = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Start",
            "slug": "draft-page"
        }),
    )
    .await;
    let asset_id = page_id(&created);
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");

    let updated = app
        .put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "  Updated Form  ",
            "description": "  New Desc  ",
            "slug": "  New Slug!  ",
            "fields": [
                { "id": "f_code", "type": "short", "label": "  Kode  ", "required": true },
                { "id": "f_pin", "type": "pin", "label": "PIN" },
                { "id": "f_n", "type": "number", "label": "Nilai" }
            ],
            "settings": {
                "locale": "EN",
                "start_at": "2030-01-01T00:00:00Z",
                "end_at": "2030-01-02T00:00:00Z",
                "protected": true,
                "password": "secret-pass",
                "unique_key": true,
                "unique_field_id": "f_code",
                "ticket": true,
                "collect_responses": false
            }
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("asset.title", "Updated Form")
        .assert_json_path("asset.description", "New Desc")
        .assert_json_path("asset.slug", "new-slug")
        .assert_json_path("asset.revision", 2)
        .assert_json_path("draft.revision", 2)
        .assert_json_path("draft.updated_by", DEMO_ADMIN_ID)
        .assert_json_path("draft.fields.0.label", "Kode")
        .assert_json_path("draft.settings.locale", "en")
        .assert_json_path("draft.settings.start_at", "2030-01-01T00:00:00Z")
        .assert_json_path("draft.settings.end_at", "2030-01-02T00:00:00Z")
        .assert_json_path("draft.settings.protected", true)
        .assert_json_path("draft.settings.password_set", true)
        .assert_json_path("draft.settings.unique_key", true)
        .assert_json_path("draft.settings.unique_field_id", "f_code")
        .assert_json_path("draft.settings.ticket", true)
        .assert_json_path("draft.settings.collect_responses", false)
        .assert_json_missing_path("draft.settings.password")
        .assert_json_missing_path("draft.settings.password_hash");
    assert!(!updated.text().contains("secret-pass"));

    let hash_before: Option<Option<String>> =
        db::query!("SELECT settings->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_uuid}")
            .select_one_as()
            .await?;
    let hash_before = hash_before.flatten().expect("hash stored");
    assert_ne!(hash_before, "secret-pass");

    let retained = app
        .put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": { "protected": true, "password": "" }
        }))
        .await;
    retained
        .assert_ok()
        .assert_json_path("draft.revision", 3)
        .assert_json_path("draft.settings.protected", true)
        .assert_json_path("draft.settings.password_set", true);
    let hash_after: Option<Option<String>> =
        db::query!("SELECT settings->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(hash_after.flatten().as_deref(), Some(hash_before.as_str()));

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 3,
            "settings": { "protected": true, "password": "xyz" }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.password", "Use a password with at least 4 characters.");

    let cleared = app
        .put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 3,
            "settings": {
                "start_at": "",
                "end_at": "",
                "unique_key": false,
                "protected": false
            }
        }))
        .await;
    cleared
        .assert_ok()
        .assert_json_path("draft.revision", 4)
        .assert_json_path("draft.settings.protected", false)
        .assert_json_path("draft.settings.password_set", false)
        .assert_json_path("draft.settings.unique_key", false)
        .assert_json_missing_path("draft.settings.start_at")
        .assert_json_missing_path("draft.settings.end_at")
        .assert_json_missing_path("draft.settings.unique_field_id");
    let stored_hash: Option<Option<String>> =
        db::query!("SELECT settings->>'password_hash' AS hash FROM asset_drafts WHERE asset_id = {asset_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(stored_hash, Some(None));

    for body in [
        json!({ "expected_revision": 1, "title": "Stale" }),
        json!({ "title": "Missing Revision" }),
    ] {
        app.put(format!("/api/v1/pages/{asset_id}/draft"))
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_status(409)
            .assert_json_path("code", "REVISION_CONFLICT");
    }

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 4,
            "fields": [
                { "id": "dup", "type": "short", "label": "A" },
                { "id": "dup", "type": "short", "label": "B" }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.fields", |message: String| !message.is_empty());

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 4, "title": "   " }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.title", |message: String| !message.is_empty());

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 4,
            "settings": {
                "start_at": "2030-01-02T00:00:00Z",
                "end_at": "2030-01-01T00:00:00Z"
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.end_at", |message: String| !message.is_empty());

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    let title: Option<String> = db::query!("SELECT title FROM assets WHERE id = {asset_uuid}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(title.as_deref(), Some("Updated Form"));
    let revision: Option<i32> = db::query!("SELECT revision FROM assets WHERE id = {asset_uuid}")
        .select_one_as::<i32>()
        .await?;
    assert_eq!(revision, Some(4));

    app.put("/api/v1/pages/not-a-uuid/draft")
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Nope" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing = laravel::str::uuid7();
    app.put(format!("/api/v1/pages/{missing}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Nope" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn api_page_permission_matrix_editor_ownership_and_project_write_access(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_role(workspace_id, "pages_create_only", "Pages Create Only", &["create"]).await?;
    create_role(workspace_id, "pages_edit_only", "Pages Edit Only", &["edit"]).await?;
    create_role(workspace_id, "pages_publish_only", "Pages Publish Only", &["publish"]).await?;
    create_role(
        workspace_id,
        "pages_responses_only",
        "Pages Responses Only",
        &["responses"],
    )
    .await?;
    create_role(workspace_id, "pages_none", "Pages None", &[]).await?;

    let create_only = create_member(
        workspace_id,
        "pages.create.only@nuralink.test",
        "Pages Create Only",
        "pages_create_only",
        &[prodi],
    )
    .await?;
    let edit_only = create_member(
        workspace_id,
        "pages.edit.only@nuralink.test",
        "Pages Edit Only",
        "pages_edit_only",
        &[prodi],
    )
    .await?;
    let publish_only = create_member(
        workspace_id,
        "pages.publish.only@nuralink.test",
        "Pages Publish Only",
        "pages_publish_only",
        &[prodi],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "pages.responses.only@nuralink.test",
        "Pages Responses Only",
        "pages_responses_only",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "pages.none@nuralink.test",
        "Pages None",
        "pages_none",
        &[prodi],
    )
    .await?;

    create_api_token(create_only.user.id, workspace_id, "pages-create-only-token").await?;
    create_api_token(edit_only.user.id, workspace_id, "pages-edit-only-token").await?;
    create_api_token(publish_only.user.id, workspace_id, "pages-publish-only-token").await?;
    create_api_token(responses_only.user.id, workspace_id, "pages-responses-only-token").await?;
    create_api_token(no_permissions.user.id, workspace_id, "pages-none-token").await?;
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "pages-editor-token").await?;

    let admin_prodi = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Admin Prodi Page",
            "slug": "admin-prodi-page"
        }),
    )
    .await;
    let admin_prodi_id = page_id(&admin_prodi);
    let admin_kem = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Admin Kem Page",
            "slug": "admin-kem-page"
        }),
    )
    .await;
    let admin_kem_id = page_id(&admin_kem);

    let created = create_page(
        &app,
        "pages-create-only-token",
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Create Only Page",
            "slug": "create-only-page"
        }),
    )
    .await;
    assert_eq!(created["asset"]["owner_id"], create_only.user.id.to_string());
    app.post("/api/v1/pages")
        .token("pages-create-only-token")
        .json(json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Denied Project"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(format!("/api/v1/pages/{admin_prodi_id}/draft"))
        .token("pages-create-only-token")
        .json(json!({ "expected_revision": 1, "title": "Denied" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/pages/{admin_prodi_id}/publish"))
        .token("pages-create-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/deactivate"))
        .token("pages-create-only-token")
        .await
        .assert_forbidden();

    app.post("/api/v1/pages")
        .token("pages-edit-only-token")
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/pages/{admin_prodi_id}/draft"))
        .token("pages-edit-only-token")
        .json(json!({ "expected_revision": 1, "title": "Edited By Custom Role" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 2)
        .assert_json_path("asset.title", "Edited By Custom Role")
        .assert_json_path("draft.updated_by", edit_only.user.id.to_string());
    app.put(format!("/api/v1/pages/{admin_kem_id}/draft"))
        .token("pages-edit-only-token")
        .json(json!({ "expected_revision": 1, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/publish"))
        .token("pages-edit-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/deactivate"))
        .token("pages-edit-only-token")
        .await
        .assert_forbidden();

    app.post("/api/v1/pages")
        .token("pages-publish-only-token")
        .json(json!({ "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/pages/{admin_prodi_id}/draft"))
        .token("pages-publish-only-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/publish"))
        .token("pages-publish-only-token")
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");
    app.post(format!("/api/v1/pages/{admin_prodi_id}/deactivate"))
        .token("pages-publish-only-token")
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Inactive");
    app.post(format!("/api/v1/pages/{admin_kem_id}/publish"))
        .token("pages-publish-only-token")
        .await
        .assert_forbidden();

    app.post("/api/v1/pages")
        .token("pages-responses-only-token")
        .json(json!({ "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/pages/{admin_prodi_id}/draft"))
        .token("pages-responses-only-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/publish"))
        .token("pages-responses-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/deactivate"))
        .token("pages-responses-only-token")
        .await
        .assert_forbidden();
    app.get("/api/v1/pages")
        .token("pages-responses-only-token")
        .await
        .assert_ok();

    app.get("/api/v1/pages")
        .token("pages-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/pages")
        .token("pages-none-token")
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/pages/{admin_prodi_id}/draft"))
        .token("pages-none-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/publish"))
        .token("pages-none-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/deactivate"))
        .token("pages-none-token")
        .await
        .assert_forbidden();

    app.put(format!("/api/v1/pages/{admin_prodi_id}/draft"))
        .token("pages-editor-token")
        .json(json!({ "expected_revision": 2, "title": "Editor Hijack" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/pages/{admin_prodi_id}/publish"))
        .token("pages-editor-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{admin_prodi_id}/deactivate"))
        .token("pages-editor-token")
        .await
        .assert_forbidden();

    let editor_page = create_page(
        &app,
        "pages-editor-token",
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Editor Page",
            "slug": "editor-page"
        }),
    )
    .await;
    let editor_page_id = page_id(&editor_page);
    assert_eq!(editor_page["asset"]["owner_id"], DEMO_EDITOR_ID);
    app.put(format!("/api/v1/pages/{editor_page_id}/draft"))
        .token("pages-editor-token")
        .json(json!({ "expected_revision": 1, "title": "Editor Own Edit" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 2);
    app.post(format!("/api/v1/pages/{editor_page_id}/publish"))
        .token("pages-editor-token")
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");
    app.put(format!("/api/v1/pages/{editor_page_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "title": "Admin Edited Editor Page" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 3)
        .assert_json_path("asset.title", "Admin Edited Editor Page");

    Ok(())
}

#[laravel::test]
async fn api_publish_and_deactivate_manage_versions_slug_validation_and_collisions(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Publishable",
            "slug": "good-slug"
        }),
    )
    .await;
    let asset_id = page_id(&created);
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");

    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published")
        .assert_json_path("asset.revision", 1)
        .assert_json_path("asset.slug", "good-slug");

    let active_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM asset_published_versions
         WHERE asset_id = {asset_uuid} AND status = 'active'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(active_count, Some(1));
    let version: Option<i32> =
        db::query!("SELECT version FROM asset_published_versions WHERE asset_id = {asset_uuid} AND status = 'active'")
            .scalar::<i32>()
            .await?;
    assert_eq!(version, Some(1));
    let snapshot_title: Option<String> =
        db::query!("SELECT title FROM asset_published_versions WHERE asset_id = {asset_uuid} AND status = 'active'")
            .select_one_as::<String>()
            .await?;
    assert_eq!(snapshot_title.as_deref(), Some("Publishable"));
    let fields_snapshot: Option<String> = db::query!(
        "SELECT fields_snapshot::text AS fields FROM asset_published_versions
         WHERE asset_id = {asset_uuid} AND status = 'active'"
    )
    .select_one_as::<String>()
    .await?;
    let fields_snapshot: serde_json::Value =
        serde_json::from_str(&fields_snapshot.expect("fields snapshot")).expect("valid json");
    assert_eq!(fields_snapshot[0]["id"], "f_name");

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "Published V2",
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama Lengkap", "required": true }
            ]
        }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 2);
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published")
        .assert_json_path("asset.title", "Published V2")
        .assert_json_path("asset.revision", 2);

    let versions: Vec<i32> =
        db::query!("SELECT version FROM asset_published_versions WHERE asset_id = {asset_uuid} ORDER BY version ASC")
            .select_as::<i32>()
            .await?;
    assert_eq!(versions, vec![1, 2]);
    let statuses: Vec<String> =
        db::query!("SELECT status FROM asset_published_versions WHERE asset_id = {asset_uuid} ORDER BY version ASC")
            .select_as::<String>()
            .await?;
    assert_eq!(statuses, vec!["superseded".to_owned(), "active".to_owned()]);
    let snapshot_fields: Option<String> = db::query!(
        "SELECT fields_snapshot::text AS fields FROM asset_published_versions
         WHERE asset_id = {asset_uuid} AND status = 'active'"
    )
    .select_one_as::<String>()
    .await?;
    let snapshot_fields: serde_json::Value =
        serde_json::from_str(&snapshot_fields.expect("snapshot")).expect("valid json");
    assert_eq!(snapshot_fields[0]["label"], "Nama Lengkap");

    let short = create_page(&app, DEMO_API_TOKEN, json!({ "title": "Short Slug", "slug": "ab" })).await;
    let short_id = page_id(&short);
    app.post(format!("/api/v1/pages/{short_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.slug", |message: String| !message.is_empty());

    let empty = create_page(&app, DEMO_API_TOKEN, json!({ "title": "Empty Slug", "slug": "abc" })).await;
    let empty_id = page_id(&empty);
    app.put(format!("/api/v1/pages/{empty_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "slug": "!!!" }))
        .await
        .assert_ok()
        .assert_json_path("asset.slug", "");
    app.post(format!("/api/v1/pages/{empty_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.slug", |message: String| !message.is_empty());

    let repeated = create_page(&app, DEMO_API_TOKEN, json!({ "title": "Repeated", "slug": "ab-cd" })).await;
    let repeated_id = page_id(&repeated);
    let repeated_uuid = Uuid::parse_str(&repeated_id).expect("uuid");
    db::query!("UPDATE assets SET slug = 'ab--cd' WHERE id = {repeated_uuid}")
        .update()
        .await?;
    app.post(format!("/api/v1/pages/{repeated_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.slug", |message: String| !message.is_empty());

    let collision = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({ "title": "Collision", "slug": "good-slug" }),
    )
    .await;
    let collision_id = page_id(&collision);
    app.post(format!("/api/v1/pages/{collision_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.slug", "slug is already in use");
    let collision_status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {collision_id}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(collision_status.as_deref(), Some("Draft"));
    let collision_uuid = Uuid::parse_str(&collision_id).expect("uuid");
    let collision_versions: Option<i64> =
        db::query!("SELECT count(*) AS count FROM asset_published_versions WHERE asset_id = {collision_uuid}")
            .scalar::<i64>()
            .await?;
    assert_eq!(collision_versions, Some(0));

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "slug": "renamed-slug" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 3);
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");
    let active_slug: Option<String> =
        db::query!("SELECT slug FROM asset_published_versions WHERE asset_id = {asset_uuid} AND status = 'active'")
            .select_one_as::<String>()
            .await?;
    assert_eq!(active_slug.as_deref(), Some("renamed-slug"));

    app.post(format!("/api/v1/pages/{collision_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");

    app.post(format!("/api/v1/pages/{asset_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Inactive");
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "title": "Published V4" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 4);
    app.post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset.status", "Published");
    let version: Option<i32> =
        db::query!("SELECT version FROM asset_published_versions WHERE asset_id = {asset_uuid} AND status = 'active'")
            .scalar::<i32>()
            .await?;
    assert_eq!(version, Some(4));

    let no_password = create_page(
        &app,
        DEMO_API_TOKEN,
        json!({ "title": "Protected Corrupt", "slug": "protected-corrupt" }),
    )
    .await;
    let no_password_id = page_id(&no_password);
    let no_password_uuid = Uuid::parse_str(&no_password_id).expect("uuid");
    db::query!(
        "UPDATE asset_drafts
         SET settings = jsonb_set(settings, ARRAY['protected'], to_jsonb(true))
         WHERE asset_id = {no_password_uuid}"
    )
    .update()
    .await?;
    app.post(format!("/api/v1/pages/{no_password_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.password", |message: String| !message.is_empty());

    Ok(())
}

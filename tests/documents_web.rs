mod support;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{create_document_page, create_member, create_role, demo_id, principal, seed_demo, set_feature_enabled};

async fn create_template_api(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app
        .post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .json(body)
        .await;
    response.assert_created();
    response.json()
}

fn template_id(response: &serde_json::Value) -> String {
    response["template"]["id"].as_str().expect("template id").to_owned()
}

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_documents_and_settings_pages(app: Application) {
    app.get("/documents").await.assert_redirect_to("/login");
    app.get("/settings/documents").await.assert_redirect_to("/login");
    app.get("/settings/document-studio").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_documents_index_renders_props_and_selected_asset(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Web Documents Page", Some(DEMO_PROJECT_PRODI_ID)).await;
    create_template_api(&app, json!({ "name": "Web Template", "asset_id": page_id })).await;

    let response = app.get("/documents").acting_as(&admin).await;
    response
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .has_count("pages", 1)
        .equals("pages.0.id", page_id.as_str())
        .equals("selected_asset_id", json!(null))
        .has_count("templates", 0)
        .equals("document_settings.revision", 0)
        .equals("document_settings.default_city", "Jakarta")
        .equals("document_settings.default_number_pattern", "{seq}/DOC/{year}")
        .equals("document_settings.default_date_locale", "en")
        .equals(
            "document_settings.footer_template",
            "{{workspace_name}} · Receipt {{receipt_number}}",
        )
        .equals("document_settings.default_page_size", "A4")
        .equals("document_settings.default_font_family", "Times New Roman")
        .equals("document_settings.default_font_size_pt", 12)
        .equals("document_settings.default_margins_mm.top", 20.0)
        .equals("document_settings.default_margins_mm.left", 25.0)
        .equals("document_settings.default_letterhead.layout", "left")
        .equals("document_settings.allow_print_export", true)
        .equals("document_settings.allow_docx_export", true)
        .equals("document_settings.require_letter_number", true)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.delete", true);

    app.get(format!("/documents?asset_id={page_id}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .equals("selected_asset_id", page_id.as_str())
        .has_count("pages", 1)
        .has_count("templates", 1)
        .equals("templates.0.name", "Web Template")
        .equals("templates.0.asset_id", page_id.as_str())
        .equals("document_settings.revision", 0);

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    app.get("/documents")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .has_count("pages", 1)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.delete", true);

    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_role(workspace_id, "doc_web_responses", "Doc Web Responses", &["responses"]).await?;
    let responses = create_member(
        workspace_id,
        "doc.web.responses@nuralink.test",
        "Doc Web Responses",
        "doc_web_responses",
        &[prodi],
    )
    .await?;
    app.get("/documents")
        .acting_as(&responses)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .has_count("pages", 1)
        .equals("abilities.create", false)
        .equals("abilities.edit", false)
        .equals("abilities.delete", false);

    create_role(workspace_id, "doc_web_users", "Doc Web Users", &["users"]).await?;
    let users_only = create_member(
        workspace_id,
        "doc.web.users@nuralink.test",
        "Doc Web Users",
        "doc_web_users",
        &[prodi],
    )
    .await?;
    app.get("/documents").acting_as(&users_only).await.assert_forbidden();

    app.get("/documents?asset_id=not-a-uuid")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let kemahasiswaan_page = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Web Kemahasiswaan Page",
        Some(DEMO_PROJECT_KEMAHASISWAAN_ID),
    )
    .await;
    app.get(format!("/documents?asset_id={kemahasiswaan_page}"))
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.get("/documents")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("pages", 1);

    set_feature_enabled(workspace_id, "documentStudio", false).await?;
    app.get("/documents").acting_as(&admin).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn web_settings_documents_tab_and_shared_props_render_for_admin_and_fallbacks(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    for (path, expected_tab) in [
        ("/settings/documents", "documents"),
        ("/settings/document-studio", "documents"),
        ("/settings", "general"),
        ("/settings/general", "general"),
        ("/settings/features", "features"),
        ("/settings/templates", "templates"),
        ("/settings/message-templates", "templates"),
    ] {
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Index")
            .equals("tab", expected_tab)
            .equals("document_settings.revision", 0)
            .equals("document_settings.default_city", "Jakarta")
            .equals("document_settings.default_page_size", "A4")
            .equals("document_settings.default_margins_mm.left", 25.0)
            .equals("document_settings.allow_print_export", true)
            .equals("document_settings.allow_docx_export", true);
    }

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    app.get("/settings/documents")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.get("/settings/document-studio")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    create_role(workspace_id, "doc_web_settings_only", "Doc Web Settings", &["settings"]).await?;
    let settings_only = create_member(
        workspace_id,
        "doc.web.settings@nuralink.test",
        "Doc Web Settings",
        "doc_web_settings_only",
        &[],
    )
    .await?;
    create_role(
        workspace_id,
        "doc_web_settings_users",
        "Doc Web Settings Users",
        &["users"],
    )
    .await?;
    let users_only = create_member(
        workspace_id,
        "doc.web.settings.users@nuralink.test",
        "Doc Web Settings Users",
        "doc_web_settings_users",
        &[],
    )
    .await?;

    app.get("/settings/documents")
        .acting_as(&settings_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "documents")
        .equals("document_settings.revision", 0);

    app.get("/settings/documents")
        .acting_as(&users_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "documents")
        .equals("document_settings.revision", 0)
        .equals("document_settings.default_city", "Jakarta");

    app.put("/settings/documents")
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "allow_docx_export": true,
            "require_letter_number": true,
            "default_city": "Bandung"
        }))
        .await
        .assert_redirect_to("/settings/documents");

    app.get("/settings/documents")
        .acting_as(&settings_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "documents")
        .equals("document_settings.revision", 1)
        .equals("document_settings.default_city", "Bandung");

    app.get("/settings/documents")
        .acting_as(&users_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "documents")
        .equals("document_settings.revision", 0)
        .equals("document_settings.default_city", "Jakarta");

    set_feature_enabled(workspace_id, "documentStudio", false).await?;
    app.get("/settings/documents")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "documents")
        .equals("document_settings.revision", 0)
        .equals("document_settings.default_city", "Jakarta");

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        root.join("resources/js/pages/Documents/Index.tsx").exists(),
        "Documents page component exists"
    );
    assert!(
        root.join("resources/js/components/settings/DocumentSettingsPanel.tsx")
            .exists(),
        "Document settings panel component exists"
    );

    Ok(())
}

#[laravel::test]
async fn web_admin_updates_document_settings_with_redirect_toast_and_error_handling(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.put("/settings/documents")
        .acting_as(&editor)
        .json(json!({ "expected_revision": 0, "allow_print_export": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let saved = app
        .put("/settings/documents")
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "allow_docx_export": true,
            "require_letter_number": true,
            "default_city": "  Bandung  ",
            "default_page_size": "F4"
        }))
        .await;
    saved.assert_redirect_to("/settings/documents");

    app.get("/settings/documents")
        .acting_as(&admin)
        .with_cookies_from(&saved)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "documents")
        .equals("document_settings.revision", 1)
        .equals("document_settings.default_city", "Bandung")
        .equals("document_settings.default_page_size", "F4")
        .equals("document_settings.default_date_locale", "en")
        .equals("document_settings.default_letterhead.layout", "left")
        .flash("toast", "Document settings saved.");

    let stored: Option<String> =
        db::query!("SELECT document_settings::text AS document_settings FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    let stored: serde_json::Value = serde_json::from_str(&stored.expect("settings")).expect("json");
    assert_eq!(stored["revision"], 1);
    assert_eq!(stored["default_city"], "Bandung");
    assert_eq!(stored["default_page_size"], "F4");

    app.put("/settings/documents")
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 1,
            "allow_print_export": true,
            "allow_docx_export": true,
            "require_letter_number": true,
            "default_margins_mm": { "top": 999, "right": 20, "bottom": 20, "left": 25 }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| !message.is_empty());

    let second = app
        .put("/settings/documents")
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 1,
            "allow_print_export": true,
            "allow_docx_export": true,
            "require_letter_number": true,
            "default_city": "Bogor"
        }))
        .await;
    second.assert_redirect_to("/settings/documents");

    app.put("/settings/documents")
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 1,
            "allow_print_export": true,
            "allow_docx_export": true,
            "require_letter_number": true,
            "default_city": "Stale"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "revision conflict");

    let stale_body = json!({
        "expected_revision": 1,
        "allow_print_export": true,
        "allow_docx_export": true,
        "require_letter_number": true,
        "default_city": "Stale Redirect"
    });
    app.put("/settings/documents")
        .acting_as(&admin)
        .from("/settings/documents")
        .header("content-type", "application/json")
        .body(stale_body.to_string())
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.put("/settings/documents")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| !message.is_empty());

    let stored: Option<String> =
        db::query!("SELECT document_settings::text AS document_settings FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    let stored: serde_json::Value = serde_json::from_str(&stored.expect("settings")).expect("json");
    assert_eq!(stored["revision"], 2);
    assert_eq!(stored["default_city"], "Bogor");

    create_role(workspace_id, "doc_web_update_users", "Doc Web Update Users", &["users"]).await?;
    let users_only = create_member(
        workspace_id,
        "doc.web.update.users@nuralink.test",
        "Doc Web Update Users",
        "doc_web_update_users",
        &[],
    )
    .await?;
    app.put("/settings/documents")
        .acting_as(&users_only)
        .json(json!({ "expected_revision": 2, "allow_print_export": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn web_template_mutations_redirect_flash_persist_and_enforce_permissions(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Web Template Page", Some(DEMO_PROJECT_PRODI_ID)).await;
    let redirect_path = format!("/documents?asset_id={page_id}");

    let created = app
        .post("/documents/templates")
        .acting_as(&admin)
        .json(json!({ "name": "  Web Template  ", "asset_id": page_id, "priority": 0 }))
        .await;
    created.assert_redirect_to(&redirect_path);

    app.get(&redirect_path)
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .equals("selected_asset_id", page_id.as_str())
        .has_count("templates", 1)
        .equals("templates.0.name", "Web Template")
        .equals("templates.0.priority", 100)
        .equals("templates.0.owner_id", DEMO_ADMIN_ID)
        .flash("toast", "Document template created.");

    let listed = app
        .get(format!("/api/v1/document-templates?asset_id={page_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    listed.assert_ok();
    let web_template_id = listed.json()["templates"][0]["id"]
        .as_str()
        .expect("template id")
        .to_owned();
    let template_uuid = Uuid::parse_str(&web_template_id).expect("uuid");
    let stored_owner: Option<Option<Uuid>> =
        db::query!("SELECT owner_id FROM document_templates WHERE id = {template_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(stored_owner, Some(Some(demo_id(DEMO_ADMIN_ID))));

    let updated = app
        .put(format!("/documents/templates/{web_template_id}"))
        .acting_as(&admin)
        .json(json!({ "name": "Web Template Updated", "expected_revision": 1 }))
        .await;
    updated.assert_redirect_to(&redirect_path);
    let stored_revision: Option<i32> = db::query!("SELECT revision FROM document_templates WHERE id = {template_uuid}")
        .select_one_as()
        .await?;
    let stored_name: Option<String> = db::query!("SELECT name FROM document_templates WHERE id = {template_uuid}")
        .select_one_as()
        .await?;
    let stored_updated_by: Option<Option<Uuid>> =
        db::query!("SELECT updated_by FROM document_templates WHERE id = {template_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(stored_revision, Some(2));
    assert_eq!(stored_name.as_deref(), Some("Web Template Updated"));
    assert_eq!(stored_updated_by, Some(Some(demo_id(DEMO_ADMIN_ID))));

    app.post("/documents/templates")
        .acting_as(&admin)
        .json(json!({ "name": "   ", "asset_id": page_id }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| !message.is_empty());

    app.post("/documents/templates")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| !message.is_empty());

    app.put(format!("/documents/templates/{web_template_id}"))
        .acting_as(&admin)
        .json(json!({ "name": "Stale", "expected_revision": 1 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "revision conflict");

    let stale_body = json!({ "name": "Stale Redirect", "expected_revision": 1 });
    app.put(format!("/documents/templates/{web_template_id}"))
        .acting_as(&admin)
        .from(&redirect_path)
        .header("content-type", "application/json")
        .body(stale_body.to_string())
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.put(format!("/documents/templates/{web_template_id}"))
        .acting_as(&admin)
        .json(json!({ "name": "Missing Revision" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| !message.is_empty());

    let deleted = app
        .delete(format!("/documents/templates/{web_template_id}?expected_revision=2"))
        .acting_as(&admin)
        .await;
    deleted.assert_redirect_to(&redirect_path);
    app.get(&redirect_path)
        .acting_as(&admin)
        .with_cookies_from(&deleted)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .has_count("templates", 0)
        .flash("toast", "Document template deleted.");

    let deleted_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM document_templates WHERE id = {template_uuid} AND deleted_at IS NOT NULL"
    )
    .select_one_as()
    .await?;
    assert_eq!(deleted_count, Some(1));
    let deleted_revision: Option<i32> =
        db::query!("SELECT revision FROM document_templates WHERE id = {template_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(deleted_revision, Some(3));

    let editor_created = app
        .post("/documents/templates")
        .acting_as(&editor)
        .json(json!({ "name": "Editor Web Template", "asset_id": page_id }))
        .await;
    editor_created.assert_redirect_to(&redirect_path);
    let editor_template =
        create_template_api(&app, json!({ "name": "Admin For Editor Delete", "asset_id": page_id })).await;
    let admin_template_id = template_id(&editor_template);
    app.delete(format!("/documents/templates/{admin_template_id}?expected_revision=1"))
        .acting_as(&editor)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/document-templates/{admin_template_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let editor_list = app
        .get(format!("/api/v1/document-templates?asset_id={page_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    let editor_template_id = editor_list.json()["templates"]
        .as_array()
        .expect("templates")
        .iter()
        .find(|template| template["name"] == "Editor Web Template")
        .expect("editor template")["id"]
        .as_str()
        .expect("id")
        .to_owned();
    let editor_deleted = app
        .delete(format!("/documents/templates/{editor_template_id}?expectedRevision=1"))
        .acting_as(&editor)
        .await;
    editor_deleted.assert_redirect_to(&redirect_path);
    let editor_uuid = Uuid::parse_str(&editor_template_id).expect("uuid");
    let editor_deleted_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM document_templates WHERE id = {editor_uuid} AND deleted_at IS NOT NULL"
    )
    .select_one_as()
    .await?;
    assert_eq!(editor_deleted_count, Some(1));

    let camel_template = create_template_api(&app, json!({ "name": "Camel Delete", "asset_id": page_id })).await;
    let camel_id = template_id(&camel_template);
    app.delete(format!("/documents/templates/{camel_id}?expectedRevision=1"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(&redirect_path);

    create_role(workspace_id, "doc_web_responses", "Doc Web Responses", &["responses"]).await?;
    let responses = create_member(
        workspace_id,
        "doc.web.responses@nuralink.test",
        "Doc Web Responses",
        "doc_web_responses",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    app.post("/documents/templates")
        .acting_as(&responses)
        .json(json!({ "name": "Nope", "asset_id": page_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::message_templates;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{create_member, create_role, demo_id, principal, seed_demo};

fn stock_json() -> serde_json::Value {
    serde_json::to_value(message_templates::stock_templates()).expect("stock templates serialize")
}

fn modified_stock_json(name: &str, body: &str) -> serde_json::Value {
    let mut templates = message_templates::stock_templates();
    let template = templates
        .iter_mut()
        .find(|template| template.id == "discussion_reply")
        .expect("discussion_reply stock template");
    template.name = name.to_owned();
    template.body = body.to_owned();
    serde_json::to_value(templates).expect("modified templates serialize")
}

async fn stored_document(workspace_id: Uuid) -> laravel::Result<serde_json::Value> {
    let stored: Option<String> =
        db::query!("SELECT message_templates::text AS message_templates FROM workspaces WHERE id = {workspace_id}")
            .select_one_as::<String>()
            .await?;
    Ok(serde_json::from_str(&stored.expect("workspace exists")).expect("stored document is valid JSON"))
}

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_templates_settings(app: Application) {
    app.get("/settings/templates").await.assert_redirect_to("/login");
    app.get("/settings/message-templates")
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_templates_tab_renders_document_and_settings_tabs_carry_templates_prop(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let stock = message_templates::stock_templates();

    app.get("/settings/templates")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "templates")
        .has("message_templates")
        .equals("message_templates.revision", 0)
        .has_count("message_templates.groups", 14)
        .has_count("message_templates.templates", 14)
        .equals("message_templates.groups.0.id", "discussion_reply")
        .equals("message_templates.groups.0.channel", "discussion")
        .equals("message_templates.groups.0.selectable", true)
        .equals("message_templates.groups.0.variables.0", "receipt_number")
        .equals("message_templates.groups.1.id", "officer_whatsapp")
        .equals("message_templates.groups.1.channel", "whatsapp")
        .equals("message_templates.groups.1.required.0", "response_url")
        .equals("message_templates.groups.1.required.1", "message_body")
        .equals("message_templates.groups.4.id", "officer_notification")
        .equals("message_templates.groups.4.channel", "email")
        .equals("message_templates.templates.0.id", stock[0].id.as_str())
        .equals("message_templates.templates.0.group", stock[0].group.as_str())
        .equals("message_templates.templates.0.name", stock[0].name.as_str())
        .equals("message_templates.templates.0.subject", stock[0].subject.as_str())
        .equals("message_templates.templates.0.body", stock[0].body.as_str())
        .has_count("roles", 5)
        .equals("abilities.update_settings", true);

    for (path, expected_tab) in [
        ("/settings", "general"),
        ("/settings/general", "general"),
        ("/settings/features", "features"),
        ("/settings/message-templates", "templates"),
    ] {
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Index")
            .equals("tab", expected_tab)
            .equals("message_templates.revision", 0)
            .has_count("message_templates.groups", 14)
            .has_count("message_templates.templates", 14);
    }

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        root.join("resources/js/pages/Settings/Index.tsx").exists(),
        "Settings page component exists"
    );
    assert!(
        root.join("resources/js/components/settings/MessageTemplateSettings.tsx")
            .exists(),
        "Message templates tab component exists"
    );

    Ok(())
}

#[laravel::test]
async fn web_editor_is_forbidden_from_templates_page_and_mutation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings/templates")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.get("/settings/message-templates")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    app.put("/settings/message-templates")
        .acting_as(&editor)
        .json(json!({ "revision": 0, "templates": stock_json() }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put("/settings/message-templates")
        .acting_as(&editor)
        .json(json!({ "revision": 0 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let stored = stored_document(demo_id(DEMO_WORKSPACE_ID)).await?;
    assert_eq!(stored, json!({}));

    Ok(())
}

#[laravel::test]
async fn web_users_only_member_can_view_templates_but_cannot_save(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "templates_users_only", "Templates Users Only", &["users"]).await?;
    let member = create_member(
        workspace_id,
        "templates.users@nuralink.test",
        "Templates Users",
        "templates_users_only",
        &[],
    )
    .await?;

    app.get("/settings/templates")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "templates")
        .equals("message_templates.revision", 0)
        .has_count("message_templates.groups", 14)
        .has_count("message_templates.templates", 14)
        .equals("abilities.update_settings", false);

    app.put("/settings/message-templates")
        .acting_as(&member)
        .json(json!({ "revision": 0, "templates": stock_json() }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn web_admin_saves_message_templates_with_redirect_toast_flash_and_db_revision(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let modified = modified_stock_json("Web Reply", "Web body {{officer_name}}");

    let saved = app
        .put("/settings/message-templates")
        .acting_as(&admin)
        .json(json!({ "revision": 0, "templates": modified.clone() }))
        .await;
    saved.assert_redirect_to("/settings/templates");

    app.get("/settings/templates")
        .acting_as(&admin)
        .with_cookies_from(&saved)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "templates")
        .equals("message_templates.revision", 1)
        .equals("message_templates.templates.0.name", "Web Reply")
        .equals("message_templates.templates.0.body", "Web body {{officer_name}}")
        .flash("toast", "Message templates saved.");

    let stored = stored_document(workspace_id).await?;
    assert_eq!(stored["revision"], 1);
    assert_eq!(stored["templates"], modified);

    app.get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_path("templates.0.name", "Web Reply");

    let modified_v2 = modified_stock_json("Web Reply V2", "Web body v2 {{officer_name}}");
    let saved_v2 = app
        .put("/settings/message-templates")
        .acting_as(&admin)
        .json(json!({ "revision": 1, "templates": modified_v2.clone() }))
        .await;
    saved_v2.assert_redirect_to("/settings/templates");

    let stored = stored_document(workspace_id).await?;
    assert_eq!(stored["revision"], 2);
    assert_eq!(stored["templates"], modified_v2);

    app.get("/settings/message-templates")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "templates")
        .equals("message_templates.revision", 2)
        .equals("message_templates.templates.0.name", "Web Reply V2");

    Ok(())
}

#[laravel::test]
async fn web_message_templates_validation_errors_map_to_general_json_and_redirect(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let mut invalid_templates = message_templates::stock_templates();
    let reply = invalid_templates
        .iter_mut()
        .find(|template| template.id == "discussion_link")
        .expect("discussion_link stock template");
    reply.subject = "{{response_url}}".to_owned();
    reply.body = "{{expires_at}}".to_owned();
    let invalid_json = serde_json::to_value(invalid_templates).expect("invalid templates serialize");

    app.put("/settings/message-templates")
        .acting_as(&admin)
        .json(json!({ "revision": 0, "templates": invalid_json }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| !message.is_empty());

    app.put("/settings/message-templates")
        .acting_as(&admin)
        .json(json!({ "revision": 0, "groups": [], "templates": stock_json() }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| !message.is_empty());

    app.put("/settings/message-templates")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| {
            message.contains("invalid template document")
        });

    app.put("/settings/message-templates")
        .acting_as(&admin)
        .from("/settings/templates")
        .form([("revision", "0"), ("templates", "")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let stored = stored_document(workspace_id).await?;
    assert_eq!(stored, json!({}));

    Ok(())
}

#[laravel::test]
async fn web_stale_message_templates_save_reports_reload_error_and_keeps_current_document(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let first_templates = modified_stock_json("Stale Base", "Base body {{officer_name}}");

    let first = app
        .put("/settings/message-templates")
        .acting_as(&admin)
        .json(json!({ "revision": 0, "templates": first_templates.clone() }))
        .await;
    first.assert_redirect_to("/settings/templates");

    let stale_templates = modified_stock_json("Stale Attempt", "Stale body {{officer_name}}");
    app.put("/settings/message-templates")
        .acting_as(&admin)
        .json(json!({ "revision": 0, "templates": stale_templates.clone() }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.general",
            "Message templates changed elsewhere. Reload before saving.",
        );

    let stale_body = json!({ "revision": 0, "templates": stale_templates });
    app.put("/settings/message-templates")
        .acting_as(&admin)
        .from("/settings/templates")
        .header("content-type", "application/json")
        .body(stale_body.to_string())
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let stored = stored_document(workspace_id).await?;
    assert_eq!(stored["revision"], 1);
    assert_eq!(stored["templates"], first_templates);

    let next_templates = modified_stock_json("Stale Next", "Next body {{officer_name}}");
    app.put("/settings/message-templates")
        .acting_as(&admin)
        .json(json!({ "revision": 1, "templates": next_templates.clone() }))
        .await
        .assert_redirect_to("/settings/templates");

    let stored = stored_document(workspace_id).await?;
    assert_eq!(stored["revision"], 2);
    assert_eq!(stored["templates"], next_templates);

    Ok(())
}

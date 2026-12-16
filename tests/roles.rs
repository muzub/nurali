mod support;

use app::auth::PERMISSION_CATALOG;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::testing::prelude::*;
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

#[laravel::test]
async fn api_roles_require_a_bearer_token(app: Application) {
    app.get("/api/v1/workspace/roles")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    app.post("/api/v1/workspace/roles")
        .json(json!({ "id": "reader", "name": "Reader", "permissions": [] }))
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));
}

#[laravel::test]
async fn admin_lists_builtin_roles_in_order_with_permission_catalog(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let worker_space = create_workspace("Other Workspace", "other-roles-list").await?;
    create_role(worker_space, "other_role", "Other Role", &["edit"]).await?;

    app.get("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("roles", 5)
        .assert_json_count_at("permission_catalog", PERMISSION_CATALOG.len())
        .assert_json_path("roles.0.id", "super_admin")
        .assert_json_path("roles.0.name", "Super Admin")
        .assert_json_path("roles.0.is_builtin", true)
        .assert_json_path("roles.0.workspace_id", json!(null))
        .assert_json_path("roles.1.id", "admin")
        .assert_json_path("roles.2.id", "content_editor")
        .assert_json_path("roles.3.id", "data_analyst")
        .assert_json_path("roles.4.id", "field_staff")
        .assert_json_path("roles.4.name", "Field Staff")
        .assert_json_path("roles.4.permissions", json!(["checkin"]))
        .assert_json_path("roles.4.workspace_id", json!(null))
        .assert_json_path("permission_catalog.0.id", "create")
        .assert_json_path("permission_catalog.0.label", "Create")
        .assert_json_path("permission_catalog.13.id", "checkin")
        .assert_json_path("permission_catalog.13.label", "Check-in");

    Ok(())
}

#[laravel::test]
async fn custom_roles_follow_builtin_roles_sorted_by_name(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "zeta_role", "Zeta", &[]).await?;
    create_role(workspace_id, "alpha_role", "Alpha", &["edit"]).await?;
    let other_workspace = create_workspace("Other", "other-custom-order").await?;
    create_role(other_workspace, "middle_role", "Middle", &[]).await?;

    app.get("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("roles", 7)
        .assert_json_path("roles.0.id", "super_admin")
        .assert_json_path("roles.4.id", "field_staff")
        .assert_json_path("roles.5.id", "alpha_role")
        .assert_json_path("roles.5.name", "Alpha")
        .assert_json_path("roles.5.is_builtin", false)
        .assert_json_path("roles.5.workspace_id", DEMO_WORKSPACE_ID)
        .assert_json_path("roles.5.permissions", json!(["edit"]))
        .assert_json_path("roles.6.id", "zeta_role");

    Ok(())
}

#[laravel::test]
async fn admin_creates_role_and_role_input_is_validated(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "id": "reader",
            "name": " Reader ",
            "description": " Read only ",
            "permissions": []
        }))
        .await
        .assert_created()
        .assert_json(json!({
            "id": "reader",
            "workspace_id": DEMO_WORKSPACE_ID,
            "name": "Reader",
            "description": "Read only",
            "is_builtin": false,
            "permissions": [],
        }));

    let name: Option<String> = db::query!("SELECT name FROM roles WHERE id = 'reader'")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("Reader"));
    let stored_workspace: Option<Option<laravel::str::Uuid>> =
        db::query!("SELECT workspace_id FROM roles WHERE id = 'reader'")
            .select_one_as()
            .await?;
    assert_eq!(stored_workspace, Some(Some(workspace_id)));

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({ "id": "reader", "name": "Duplicate", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.id", "role ID is already in use");

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({ "id": "blank_name", "name": "   ", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.name", "role ID and name are required");

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({ "id": "   ", "name": "Blank ID", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.id", "role ID and name are required");

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({ "id": "Bad ID", "name": "Bad ID", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.id", |message: String| {
            message.contains("role ID must be 1-64 lowercase")
        });

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({ "id": "unknown_perm", "name": "Unknown", "permissions": ["nope"] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.permissions", |message: String| {
            message.contains("unknown permission: nope")
        });

    let role_count: Option<i64> = db::query!("SELECT count(*) AS count FROM roles")
        .select_one_as()
        .await?;
    assert_eq!(role_count, Some(6));

    Ok(())
}

#[laravel::test]
async fn role_permissions_are_canonicalized_deduped_and_sorted(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "id": "canon",
            "name": "Canon",
            "permissions": ["EDIT", "edit", "Create"]
        }))
        .await
        .assert_created()
        .assert_json_path("permissions", json!(["create", "edit"]));

    let permissions: Vec<String> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = 'canon' ORDER BY permission")
            .select_as::<String>()
            .await?;
    assert_eq!(permissions, vec!["create", "edit"]);

    Ok(())
}

#[laravel::test]
async fn only_super_admin_can_grant_features_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .json(json!({ "id": "feature_role", "name": "Feature Role", "permissions": ["features"] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let stored: Option<i64> = db::query!("SELECT count(*) AS count FROM roles WHERE id = 'feature_role'")
        .select_one_as()
        .await?;
    assert_eq!(stored, Some(0));

    let super_admin = create_member(workspace_id, "super@nuralink.test", "Super Admin", "super_admin", &[]).await?;
    create_api_token(super_admin.user.id, workspace_id, "super-roles-token").await?;

    app.post("/api/v1/workspace/roles")
        .token("super-roles-token")
        .json(json!({ "id": "feature_role", "name": "Feature Role", "permissions": ["FEATURES"] }))
        .await
        .assert_created()
        .assert_json_path("permissions", json!(["features"]));

    let stored: Option<i64> = db::query!("SELECT count(*) AS count FROM roles WHERE id = 'feature_role'")
        .select_one_as()
        .await?;
    assert_eq!(stored, Some(1));

    Ok(())
}

#[laravel::test]
async fn custom_manager_can_only_grant_permissions_it_owns(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "manager", "Manager", &["users", "create"]).await?;
    let manager = create_member(workspace_id, "manager@nuralink.test", "Manager", "manager", &[]).await?;
    create_api_token(manager.user.id, workspace_id, "manager-roles-token").await?;

    app.post("/api/v1/workspace/roles")
        .token("manager-roles-token")
        .json(json!({ "id": "edit_role", "name": "Edit Role", "permissions": ["edit"] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/workspace/roles")
        .token("manager-roles-token")
        .json(json!({ "id": "create_role", "name": "Create Role", "permissions": ["CREATE"] }))
        .await
        .assert_created()
        .assert_json_path("permissions", json!(["create"]));

    create_role(workspace_id, "existing_create", "Existing Create", &["create"]).await?;
    app.put("/api/v1/workspace/roles/existing_create")
        .token("manager-roles-token")
        .json(json!({ "name": "Escalated", "permissions": ["create", "edit"] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let name: Option<String> = db::query!("SELECT name FROM roles WHERE id = 'existing_create'")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("Existing Create"));

    app.put("/api/v1/workspace/roles/existing_create")
        .token("manager-roles-token")
        .json(json!({ "name": "Allowed", "permissions": ["create"] }))
        .await
        .assert_ok()
        .assert_json_path("name", "Allowed")
        .assert_json_path("permissions", json!(["create"]));

    Ok(())
}

#[laravel::test]
async fn admin_updates_custom_role_and_its_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "role_update", "Old Role", &["edit"]).await?;

    app.put("/api/v1/workspace/roles/role_update")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "name": " Renamed Role ",
            "description": " Updated description ",
            "permissions": ["EDIT", "create", "EDIT"]
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "id": "role_update",
            "workspace_id": DEMO_WORKSPACE_ID,
            "name": "Renamed Role",
            "description": "Updated description",
            "is_builtin": false,
            "permissions": ["create", "edit"],
        }));

    let name: Option<String> = db::query!("SELECT name FROM roles WHERE id = 'role_update'")
        .select_one_as()
        .await?;
    let description: Option<String> = db::query!("SELECT description FROM roles WHERE id = 'role_update'")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("Renamed Role"));
    assert_eq!(description.as_deref(), Some("Updated description"));

    let permissions: Vec<String> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = 'role_update' ORDER BY permission")
            .select_as::<String>()
            .await?;
    assert_eq!(permissions, vec!["create", "edit"]);

    Ok(())
}

#[laravel::test]
async fn builtin_roles_cannot_be_updated_or_deleted(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.put("/api/v1/workspace/roles/content_editor")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Hijacked", "permissions": ["edit"] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.role", "built-in roles cannot be modified");

    app.delete("/api/v1/workspace/roles/field_staff")
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.role", "built-in roles cannot be deleted");

    let name: Option<String> = db::query!("SELECT name FROM roles WHERE id = 'content_editor'")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("Content Editor"));
    let permissions: Vec<String> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = 'content_editor' ORDER BY permission")
            .select_as::<String>()
            .await?;
    assert_eq!(
        permissions,
        vec!["approve", "create", "deleteOwn", "edit", "publish", "responses"]
    );
    let staff_exists: Option<i64> = db::query!("SELECT count(*) AS count FROM roles WHERE id = 'field_staff'")
        .select_one_as()
        .await?;
    assert_eq!(staff_exists, Some(1));

    Ok(())
}

#[laravel::test]
async fn updating_missing_or_foreign_role_returns_not_found(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other", "other-role-update").await?;
    create_role(other_workspace, "foreign_role", "Foreign Role", &[]).await?;

    app.put("/api/v1/workspace/roles/foreign_role")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Hijacked", "permissions": [] }))
        .await
        .assert_not_found()
        .assert_json_path("code", "ROLE_NOT_FOUND");

    app.put("/api/v1/workspace/roles/does_not_exist")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Missing", "permissions": [] }))
        .await
        .assert_not_found()
        .assert_json_path("code", "ROLE_NOT_FOUND");

    let name: Option<String> = db::query!("SELECT name FROM roles WHERE id = 'foreign_role'")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("Foreign Role"));

    Ok(())
}

#[laravel::test]
async fn deleting_roles_guards_default_and_assigned_roles(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "default_custom", "Default Custom", &[]).await?;
    create_role(workspace_id, "assigned_role", "Assigned Role", &[]).await?;
    create_member(
        workspace_id,
        "assigned@nuralink.test",
        "Assigned Member",
        "assigned_role",
        &[],
    )
    .await?;
    db::query!("UPDATE workspaces SET default_role_id = 'default_custom' WHERE id = {workspace_id}")
        .update()
        .await?;

    app.delete("/api/v1/workspace/roles/default_custom")
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.role", "default workspace role cannot be deleted");

    app.delete("/api/v1/workspace/roles/assigned_role")
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.role", "role is still assigned to workspace users");

    let retained: Option<i64> =
        db::query!("SELECT count(*) AS count FROM roles WHERE id IN ('default_custom', 'assigned_role')")
            .select_one_as()
            .await?;
    assert_eq!(retained, Some(2));

    Ok(())
}

#[laravel::test]
async fn deleting_unused_custom_role_succeeds_and_removes_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "temp_role", "Temp Role", &["edit"]).await?;

    app.delete("/api/v1/workspace/roles/temp_role")
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();

    let role_count: Option<i64> = db::query!("SELECT count(*) AS count FROM roles WHERE id = 'temp_role'")
        .select_one_as()
        .await?;
    let permission_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM role_permissions WHERE role_id = 'temp_role'")
            .select_one_as()
            .await?;
    assert_eq!(role_count, Some(0));
    assert_eq!(permission_count, Some(0));

    Ok(())
}

#[laravel::test]
async fn deleting_foreign_or_missing_role_returns_not_found(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other", "other-role-delete").await?;
    create_role(other_workspace, "foreign_delete", "Foreign Delete", &[]).await?;

    app.delete("/api/v1/workspace/roles/foreign_delete")
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "ROLE_NOT_FOUND");

    app.delete("/api/v1/workspace/roles/does_not_exist")
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "ROLE_NOT_FOUND");

    let retained: Option<i64> = db::query!("SELECT count(*) AS count FROM roles WHERE id = 'foreign_delete'")
        .select_one_as()
        .await?;
    assert_eq!(retained, Some(1));

    Ok(())
}

#[laravel::test]
async fn roles_endpoints_require_users_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-roles-token").await?;
    let staff = create_member(workspace_id, "staff@nuralink.test", "Field Staff", "field_staff", &[]).await?;
    create_api_token(staff.user.id, workspace_id, "staff-roles-token").await?;

    for token in ["editor-roles-token", "staff-roles-token"] {
        app.get("/api/v1/workspace/roles")
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");

        app.post("/api/v1/workspace/roles")
            .token(token)
            .json(json!({
                "id": if token == "editor-roles-token" { "editor_make" } else { "staff_make" },
                "name": "Nope",
                "permissions": []
            }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");

        app.put("/api/v1/workspace/roles/content_editor")
            .token(token)
            .json(json!({ "name": "Nope", "permissions": [] }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");

        app.delete("/api/v1/workspace/roles/content_editor")
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    let role_count: Option<i64> = db::query!("SELECT count(*) AS count FROM roles")
        .select_one_as()
        .await?;
    assert_eq!(role_count, Some(5));

    Ok(())
}

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_roles(app: Application) {
    app.get("/people/roles").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_roles_page_renders_inertia_props(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.get("/people/roles")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Roles")
        .has_count("roles", 5)
        .has_count("permission_catalog", 14)
        .equals("roles.0.id", "super_admin")
        .equals("abilities.manage", true);

    Ok(())
}

#[laravel::test]
async fn web_editor_cannot_view_roles_page(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/people/roles").acting_as(&editor).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn web_roles_can_be_created_updated_and_deleted_with_toast_flash(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/people/roles")
        .acting_as(&admin)
        .json(json!({
            "id": "writer",
            "name": "Writer",
            "description": "Writes content",
            "permissions": ["edit"]
        }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Roles")
        .has_count("roles", 6)
        .flash("toast", "Role created.");

    let name: Option<String> = db::query!("SELECT name FROM roles WHERE id = 'writer'")
        .select_one_as()
        .await?;
    let permissions: Vec<String> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = 'writer' ORDER BY permission")
            .select_as::<String>()
            .await?;
    assert_eq!(name.as_deref(), Some("Writer"));
    assert_eq!(permissions, vec!["edit"]);

    app.put("/people/roles/writer")
        .acting_as(&admin)
        .json(json!({
            "name": "Senior Writer",
            "description": "Updated",
            "permissions": ["create", "edit"]
        }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Roles")
        .flash("toast", "Role updated.");

    let name: Option<String> = db::query!("SELECT name FROM roles WHERE id = 'writer'")
        .select_one_as()
        .await?;
    let permissions: Vec<String> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = 'writer' ORDER BY permission")
            .select_as::<String>()
            .await?;
    assert_eq!(name.as_deref(), Some("Senior Writer"));
    assert_eq!(permissions, vec!["create", "edit"]);

    app.delete("/people/roles/writer")
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Roles")
        .flash("toast", "Role deleted.");

    let role_count: Option<i64> = db::query!("SELECT count(*) AS count FROM roles WHERE id = 'writer'")
        .select_one_as()
        .await?;
    let permission_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM role_permissions WHERE role_id = 'writer'")
            .select_one_as()
            .await?;
    assert_eq!(role_count, Some(0));
    assert_eq!(permission_count, Some(0));

    Ok(())
}

#[laravel::test]
async fn web_role_blank_name_redirects_back_with_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/people/roles")
        .acting_as(&admin)
        .from("/people/roles")
        .form([("id", "writer"), ("name", "   ")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    let role_count: Option<i64> = db::query!("SELECT count(*) AS count FROM roles WHERE id = 'writer'")
        .select_one_as()
        .await?;
    assert_eq!(role_count, Some(0));

    app.post("/people/roles")
        .acting_as(&admin)
        .json(json!({ "id": "writer", "name": "   ", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.name", "role ID and name are required");

    Ok(())
}

#[laravel::test]
async fn malformed_role_request_body_is_a_bad_request(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let response = app
        .post("/api/v1/workspace/roles")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await;
    response
        .assert_bad_request()
        .assert_json_path_where("message", |message: String| message.contains("Invalid JSON body"))
        .assert_json_missing_path("code");

    Ok(())
}

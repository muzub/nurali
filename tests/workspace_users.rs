mod support;

use app::models::Project;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_KEMAHASISWAAN_ID,
    DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{
    create_api_token, create_member, create_role, create_workspace, demo_id, load_principal, principal, seed_demo,
};

#[derive(db::FromRow)]
struct StoredUser {
    email: String,
    name: String,
    phone: String,
    color: String,
}

#[laravel::test]
async fn api_users_require_a_bearer_token(app: Application) {
    app.get("/api/v1/workspace/users")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    app.post("/api/v1/workspace/users")
        .json(json!({
            "email": "nobody@nuralink.test",
            "name": "Nobody",
            "role_id": "field_staff"
        }))
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));
}

#[laravel::test]
async fn admin_lists_workspace_members_with_roles_and_projects(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other", "other-users-list").await?;
    create_member(
        other_workspace,
        "other.member@nuralink.test",
        "Other Member",
        "field_staff",
        &[],
    )
    .await?;

    let response = app.get("/api/v1/workspace/users").token(DEMO_API_TOKEN).await;
    response
        .assert_ok()
        .assert_json_count_at("users", 2)
        .assert_json_path("users.0.id", DEMO_ADMIN_ID)
        .assert_json_path("users.0.email", "admin@nuralink.test")
        .assert_json_path("users.0.name", "Admin Nuralink")
        .assert_json_path("users.0.color", "#10b981")
        .assert_json_path("users.0.role_id", "admin")
        .assert_json_path("users.0.role_name", "Admin")
        .assert_json_path("users.0.is_active", true)
        .assert_json_path(
            "users.0.project_ids",
            json!([
                DEMO_PROJECT_PRODI_ID,
                DEMO_PROJECT_KEMAHASISWAAN_ID,
                DEMO_PROJECT_ARSIP_ID
            ]),
        )
        .assert_json_missing_path("users.0.phone")
        .assert_json_path("users.1.id", DEMO_EDITOR_ID)
        .assert_json_path("users.1.email", "editor@nuralink.test")
        .assert_json_path("users.1.name", "Editor Nuralink")
        .assert_json_path("users.1.role_id", "content_editor")
        .assert_json_path("users.1.role_name", "Content Editor")
        .assert_json_path("users.1.is_active", true)
        .assert_json_path("users.1.project_ids", json!([DEMO_PROJECT_PRODI_ID]))
        .assert_json_missing_path("users.1.phone");

    let body = response.json();
    assert!(body["users"][0].get("joined_at").is_some());
    assert!(body["users"][1].get("joined_at").is_some());

    Ok(())
}

#[laravel::test]
async fn admin_creates_user_with_password_normalizes_fields_and_allows_login(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let response = app
        .post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "New.User@Example.COM",
            "name": "  New User  ",
            "phone": "  08123456789  ",
            "role_id": "content_editor",
            "password": "secret123",
            "project_ids": [DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID]
        }))
        .await;
    response
        .assert_created()
        .assert_json_path("email", "new.user@example.com")
        .assert_json_path("name", "New User")
        .assert_json_path("phone", "08123456789")
        .assert_json_path("color", "#10b981")
        .assert_json_path("role_id", "content_editor")
        .assert_json_path("role_name", "Content Editor")
        .assert_json_path("is_active", true)
        .assert_json_path(
            "project_ids",
            json!([DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_KEMAHASISWAAN_ID]),
        );

    let body = response.json();
    let user_id = demo_id(body["id"].as_str().expect("created user id"));
    assert!(body.get("joined_at").is_some());

    let stored: Option<StoredUser> = db::query!("SELECT email, name, phone, color FROM users WHERE id = {user_id}")
        .select_one_as()
        .await?;
    let stored = stored.expect("created user row");
    assert_eq!(stored.email, "new.user@example.com");
    assert_eq!(stored.name, "New User");
    assert_eq!(stored.phone, "08123456789");
    assert_eq!(stored.color, "#10b981");

    let password_hash: Option<String> =
        db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as()
            .await?;
    let password_hash = password_hash.expect("password credential");
    assert_ne!(password_hash, "secret123");

    let role_id: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}")
            .select_one_as()
            .await?;
    assert_eq!(role_id.as_deref(), Some("content_editor"));

    let project_ids: Vec<Uuid> = db::query!(
        "SELECT project_id FROM project_memberships
         WHERE workspace_id = {workspace_id} AND user_id = {user_id}
         ORDER BY project_id"
    )
    .select_as::<Uuid>()
    .await?;
    assert_eq!(
        project_ids,
        vec![demo_id(DEMO_PROJECT_PRODI_ID), demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID)]
    );

    let new_principal = load_principal(user_id, workspace_id).await;
    app.post("/login")
        .form([("email", "NEW.USER@example.com"), ("password", "secret123")])
        .await
        .assert_redirect_to("/projects")
        .assert_authenticated_as(&new_principal);

    Ok(())
}

#[laravel::test]
async fn user_without_password_can_login_only_after_setting_password(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let response = app
        .post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "nopass@nuralink.test",
            "name": "No Pass",
            "role_id": "field_staff"
        }))
        .await;
    response
        .assert_created()
        .assert_json_path("email", "nopass@nuralink.test")
        .assert_json_missing_path("phone");
    let user_id = demo_id(response.json()["id"].as_str().expect("created user id"));

    let credential_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as()
            .await?;
    assert_eq!(credential_count, Some(0));

    app.post("/login")
        .from("/login")
        .form([("email", "nopass@nuralink.test"), ("password", "anything")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    app.post(format!("/api/v1/workspace/users/{user_id}/password"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "password": "1234567" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.password", "password must be at least 8 characters long");

    let credential_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as()
            .await?;
    assert_eq!(credential_count, Some(0));

    app.post(format!("/api/v1/workspace/users/{user_id}/password"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "password": "secret123" }))
        .await
        .assert_no_content();

    let credential_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as()
            .await?;
    assert_eq!(credential_count, Some(1));

    let created_principal = load_principal(user_id, workspace_id).await;
    app.post("/login")
        .form([("email", "nopass@nuralink.test"), ("password", "secret123")])
        .await
        .assert_redirect_to("/projects")
        .assert_authenticated_as(&created_principal);

    Ok(())
}

#[laravel::test]
async fn create_user_rejects_optional_password_outside_length_bounds(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "short@nuralink.test",
            "name": "Short Pass",
            "role_id": "field_staff",
            "password": "1234567"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.password", "password must be at least 8 characters long");

    let long_password = "a".repeat(73);
    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "long@nuralink.test",
            "name": "Long Pass",
            "role_id": "field_staff",
            "password": long_password
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.password", "password may not be greater than 72 bytes");

    let user_count: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .select_one_as()
        .await?;
    let membership_count: Option<i64> = db::query!("SELECT count(*) AS count FROM memberships")
        .select_one_as()
        .await?;
    assert_eq!(user_count, Some(2));
    assert_eq!(membership_count, Some(2));

    Ok(())
}

#[laravel::test]
async fn admin_and_super_admin_role_assignment_rules_are_enforced(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "admin2@nuralink.test",
            "name": "Admin Two",
            "role_id": "admin"
        }))
        .await
        .assert_created()
        .assert_json_path("role_id", "admin")
        .assert_json_path("role_name", "Admin");

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "escalated@nuralink.test",
            "name": "Escalated",
            "role_id": "super_admin"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let escalated_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM users WHERE email = 'escalated@nuralink.test'")
            .select_one_as()
            .await?;
    assert_eq!(escalated_count, Some(0));

    let super_admin = create_member(workspace_id, "super@nuralink.test", "Super Admin", "super_admin", &[]).await?;
    create_api_token(super_admin.user.id, workspace_id, "super-users-token").await?;

    app.post("/api/v1/workspace/users")
        .token("super-users-token")
        .json(json!({
            "email": "admin3@nuralink.test",
            "name": "Admin Three",
            "role_id": "admin"
        }))
        .await
        .assert_created()
        .assert_json_path("role_id", "admin")
        .assert_json_path("role_name", "Admin");

    Ok(())
}

#[laravel::test]
async fn custom_manager_cannot_assign_admin_or_roles_with_permissions_it_lacks(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "manager", "Manager", &["users", "create"]).await?;
    create_role(workspace_id, "assistant", "Assistant", &["create"]).await?;
    create_role(workspace_id, "edit_role", "Edit Role", &["edit"]).await?;
    let manager = create_member(workspace_id, "manager@nuralink.test", "Manager", "manager", &[]).await?;
    create_api_token(manager.user.id, workspace_id, "manager-users-token").await?;

    app.post("/api/v1/workspace/users")
        .token("manager-users-token")
        .json(json!({
            "email": "blocked.admin@nuralink.test",
            "name": "Blocked Admin",
            "role_id": "admin"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/workspace/users")
        .token("manager-users-token")
        .json(json!({
            "email": "blocked.super@nuralink.test",
            "name": "Blocked Super",
            "role_id": "super_admin"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/workspace/users")
        .token("manager-users-token")
        .json(json!({
            "email": "blocked.edit@nuralink.test",
            "name": "Blocked Edit",
            "role_id": "edit_role"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/workspace/users")
        .token("manager-users-token")
        .json(json!({
            "email": "assistant@nuralink.test",
            "name": "Assistant",
            "role_id": "assistant"
        }))
        .await
        .assert_created()
        .assert_json_path("role_id", "assistant")
        .assert_json_path("role_name", "Assistant");

    let created_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM users
         WHERE email IN ('blocked.admin@nuralink.test', 'blocked.super@nuralink.test', 'blocked.edit@nuralink.test')"
    )
    .select_one_as()
    .await?;
    assert_eq!(created_count, Some(0));

    Ok(())
}

#[laravel::test]
async fn admin_updates_user_and_project_assignments_are_replaced(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);

    app.patch(format!("/api/v1/workspace/users/{DEMO_EDITOR_ID}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "name": "  Editor Baru  ",
            "phone": " 08123 ",
            "color": "#3b82f6",
            "role_id": "data_analyst",
            "is_active": false,
            "project_ids": [
                DEMO_PROJECT_KEMAHASISWAAN_ID,
                DEMO_PROJECT_PRODI_ID,
                DEMO_PROJECT_KEMAHASISWAAN_ID
            ]
        }))
        .await
        .assert_ok()
        .assert_json_path("name", "Editor Baru")
        .assert_json_path("phone", "08123")
        .assert_json_path("color", "#3b82f6")
        .assert_json_path("role_id", "data_analyst")
        .assert_json_path("role_name", "Data Analyst")
        .assert_json_path("is_active", false)
        .assert_json_path(
            "project_ids",
            json!([DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_KEMAHASISWAAN_ID]),
        );

    let stored: Option<StoredUser> = db::query!("SELECT email, name, phone, color FROM users WHERE id = {editor_id}")
        .select_one_as()
        .await?;
    let stored = stored.expect("updated user");
    assert_eq!(stored.email, "editor@nuralink.test");
    assert_eq!(stored.name, "Editor Baru");
    assert_eq!(stored.phone, "08123");
    assert_eq!(stored.color, "#3b82f6");

    let role_id: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {editor_id}")
            .select_one_as()
            .await?;
    let is_active: Option<bool> =
        db::query!("SELECT is_active FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {editor_id}")
            .select_one_as()
            .await?;
    assert_eq!(role_id.as_deref(), Some("data_analyst"));
    assert_eq!(is_active, Some(false));

    let project_ids: Vec<Uuid> = db::query!(
        "SELECT project_id FROM project_memberships
         WHERE workspace_id = {workspace_id} AND user_id = {editor_id}
         ORDER BY project_id"
    )
    .select_as::<Uuid>()
    .await?;
    assert_eq!(
        project_ids,
        vec![demo_id(DEMO_PROJECT_PRODI_ID), demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID)]
    );

    app.patch(format!("/api/v1/workspace/users/{DEMO_EDITOR_ID}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "phone": "",
            "project_ids": [DEMO_PROJECT_ARSIP_ID]
        }))
        .await
        .assert_ok()
        .assert_json_path("name", "Editor Baru")
        .assert_json_path("role_id", "data_analyst")
        .assert_json_path("is_active", false)
        .assert_json_path("project_ids", json!([DEMO_PROJECT_ARSIP_ID]))
        .assert_json_missing_path("phone");

    let phone: Option<String> = db::query!("SELECT phone FROM users WHERE id = {editor_id}")
        .select_one_as()
        .await?;
    assert_eq!(phone.as_deref(), Some(""));

    let project_ids: Vec<Uuid> = db::query!(
        "SELECT project_id FROM project_memberships
         WHERE workspace_id = {workspace_id} AND user_id = {editor_id}
         ORDER BY project_id"
    )
    .select_as::<Uuid>()
    .await?;
    assert_eq!(project_ids, vec![demo_id(DEMO_PROJECT_ARSIP_ID)]);

    app.patch(format!("/api/v1/workspace/users/{DEMO_EDITOR_ID}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "role_id": "super_admin" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let role_id: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {editor_id}")
            .select_one_as()
            .await?;
    assert_eq!(role_id.as_deref(), Some("data_analyst"));

    Ok(())
}

#[laravel::test]
async fn update_user_rejects_malformed_ids_and_non_members(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.patch("/api/v1/workspace/users/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Nobody" }))
        .await
        .assert_bad_request()
        .assert_json(json!({
            "code": "INVALID_ID",
            "message": "Invalid identifier.",
        }));

    let missing_id = laravel::str::uuid7();
    app.patch(format!("/api/v1/workspace/users/{missing_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Missing" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "WORKSPACE_USER_NOT_FOUND");

    let other_workspace = create_workspace("Other", "other-user-update").await?;
    let foreign = create_member(
        other_workspace,
        "foreign@nuralink.test",
        "Foreign Member",
        "field_staff",
        &[],
    )
    .await?;
    let foreign_id = foreign.user.id;

    app.patch(format!("/api/v1/workspace/users/{foreign_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Hijacked" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "WORKSPACE_USER_NOT_FOUND");

    let name: Option<String> = db::query!("SELECT name FROM users WHERE id = {foreign_id}")
        .select_one_as()
        .await?;
    assert_eq!(name.as_deref(), Some("Foreign Member"));

    Ok(())
}

#[laravel::test]
async fn last_active_super_admin_cannot_be_demoted_or_deactivated(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_one = create_member(workspace_id, "super1@nuralink.test", "Super One", "super_admin", &[]).await?;
    let super_one_id = super_one.user.id;
    create_api_token(super_one_id, workspace_id, "super1-token").await?;

    app.patch(format!("/api/v1/workspace/users/{super_one_id}"))
        .token("super1-token")
        .json(json!({ "role_id": "admin" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.role_id", "at least one super admin must remain");

    let role_id: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {super_one_id}")
            .select_one_as()
            .await?;
    assert_eq!(role_id.as_deref(), Some("super_admin"));

    app.patch(format!("/api/v1/workspace/users/{super_one_id}"))
        .token("super1-token")
        .json(json!({ "is_active": false }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.is_active", "at least one super admin must remain");

    let is_active: Option<bool> = db::query!(
        "SELECT is_active FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {super_one_id}"
    )
    .select_one_as()
    .await?;
    assert_eq!(is_active, Some(true));

    let super_two = create_member(workspace_id, "super2@nuralink.test", "Super Two", "super_admin", &[]).await?;
    let super_two_id = super_two.user.id;

    app.patch(format!("/api/v1/workspace/users/{super_two_id}"))
        .token("super1-token")
        .json(json!({ "role_id": "admin" }))
        .await
        .assert_ok()
        .assert_json_path("role_id", "admin")
        .assert_json_path("role_name", "Admin");

    let super_two_role: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {super_two_id}")
            .select_one_as()
            .await?;
    assert_eq!(super_two_role.as_deref(), Some("admin"));

    let super_one_role: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {super_one_id}")
            .select_one_as()
            .await?;
    assert_eq!(super_one_role.as_deref(), Some("super_admin"));

    Ok(())
}

#[laravel::test]
async fn admin_and_super_admin_targets_are_protected_from_lower_roles(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_member(workspace_id, "super@nuralink.test", "Super", "super_admin", &[]).await?;
    let super_id = super_admin.user.id;

    app.patch(format!("/api/v1/workspace/users/{super_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Hijacked Super" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "manager", "Manager", &["users", "create"]).await?;
    let manager = create_member(workspace_id, "manager@nuralink.test", "Manager", "manager", &[]).await?;
    create_api_token(manager.user.id, workspace_id, "manager-protect-token").await?;

    app.patch(format!("/api/v1/workspace/users/{DEMO_ADMIN_ID}"))
        .token("manager-protect-token")
        .json(json!({ "name": "Hijacked Admin" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let super_name: Option<String> = db::query!("SELECT name FROM users WHERE id = {super_id}")
        .select_one_as()
        .await?;
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let admin_name: Option<String> = db::query!("SELECT name FROM users WHERE id = {admin_id}")
        .select_one_as()
        .await?;
    assert_eq!(super_name.as_deref(), Some("Super"));
    assert_eq!(admin_name.as_deref(), Some("Admin Nuralink"));

    create_api_token(super_id, workspace_id, "super-protect-token").await?;
    app.patch(format!("/api/v1/workspace/users/{DEMO_ADMIN_ID}"))
        .token("super-protect-token")
        .json(json!({ "name": "Admin Updated" }))
        .await
        .assert_ok()
        .assert_json_path("name", "Admin Updated")
        .assert_json_path("role_id", "admin");

    Ok(())
}

#[laravel::test]
async fn patch_can_replace_user_password_credential(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);

    app.patch(format!("/api/v1/workspace/users/{DEMO_EDITOR_ID}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "password": "new-secret-123" }))
        .await
        .assert_ok()
        .assert_json_path("id", DEMO_EDITOR_ID);

    app.patch(format!("/api/v1/workspace/users/{DEMO_EDITOR_ID}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "password": "1234567" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.password", "password must be at least 8 characters long");

    app.post("/login")
        .from("/login")
        .form([("email", "editor@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    let editor_principal = load_principal(editor_id, workspace_id).await;
    app.post("/login")
        .form([("email", "editor@nuralink.test"), ("password", "new-secret-123")])
        .await
        .assert_redirect_to("/projects")
        .assert_authenticated_as(&editor_principal);

    let credentials: Option<i64> =
        db::query!("SELECT count(*) AS count FROM password_credentials WHERE user_id = {editor_id}")
            .select_one_as()
            .await?;
    assert_eq!(credentials, Some(1));

    Ok(())
}

#[laravel::test]
async fn users_endpoints_require_users_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-users-token").await?;
    let staff = create_member(workspace_id, "staff@nuralink.test", "Field Staff", "field_staff", &[]).await?;
    create_api_token(staff.user.id, workspace_id, "staff-users-token").await?;

    for token in ["editor-users-token", "staff-users-token"] {
        app.get("/api/v1/workspace/users")
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");

        app.post("/api/v1/workspace/users")
            .token(token)
            .json(json!({
                "email": format!("blocked.{token}@nuralink.test"),
                "name": "Blocked",
                "role_id": "field_staff"
            }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");

        app.patch(format!("/api/v1/workspace/users/{DEMO_EDITOR_ID}"))
            .token(token)
            .json(json!({ "name": "Nope" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");

        app.post(format!("/api/v1/workspace/users/{DEMO_EDITOR_ID}/password"))
            .token(token)
            .json(json!({ "password": "newsecret" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    let user_count: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .select_one_as()
        .await?;
    let editor_id = demo_id(DEMO_EDITOR_ID);
    let editor_name: Option<String> = db::query!("SELECT name FROM users WHERE id = {editor_id}")
        .select_one_as()
        .await?;
    assert_eq!(user_count, Some(3));
    assert_eq!(editor_name.as_deref(), Some("Editor Nuralink"));

    Ok(())
}

#[laravel::test]
async fn create_user_validates_email_name_role_and_foreign_projects(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other", "other-user-projects").await?;
    let foreign_project = Project::factory().for_workspace(other_workspace).create().await?;

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "not-an-email",
            "name": "Valid Name",
            "role_id": "field_staff"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.email", |message: String| message.contains("valid email"));

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "blank.name@nuralink.test",
            "name": "   ",
            "role_id": "field_staff"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.name", |message: String| !message.is_empty());

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "missing.role@nuralink.test",
            "name": "Valid Name",
            "role_id": "missing_role"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.role_id", "role not found");

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "foreign.project@nuralink.test",
            "name": "Valid Name",
            "role_id": "field_staff",
            "project_ids": [foreign_project.id]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.project_ids", "project not found in this workspace");

    let user_count: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .select_one_as()
        .await?;
    assert_eq!(user_count, Some(2));

    Ok(())
}

#[laravel::test]
async fn create_user_validates_phone_color_and_duplicate_email(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let long_phone = "1".repeat(65);
    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "long.phone@nuralink.test",
            "name": "Long Phone",
            "phone": long_phone,
            "role_id": "field_staff"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.phone", |message: String| message.contains("64"));

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "bad.color@nuralink.test",
            "name": "Bad Color",
            "color": "red",
            "role_id": "field_staff"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.color", "color must be a hex color such as #10b981");

    app.post("/api/v1/workspace/users")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "ADMIN@NURALINK.TEST",
            "name": "Duplicate",
            "role_id": "field_staff"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.email", "email has already been taken");

    let user_count: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .select_one_as()
        .await?;
    assert_eq!(user_count, Some(2));

    Ok(())
}

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_users(app: Application) {
    app.get("/people/users").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_users_page_renders_inertia_props(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.get("/people/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Users")
        .has_count("users", 2)
        .has_count("roles", 5)
        .has_count("projects", 3)
        .equals("users.0.id", DEMO_ADMIN_ID)
        .equals("users.1.id", DEMO_EDITOR_ID)
        .equals("users.1.role_id", "content_editor")
        .equals("projects.2.is_archived", true)
        .equals("abilities.create", true)
        .equals("abilities.update", true);

    Ok(())
}

#[laravel::test]
async fn web_editor_cannot_view_users_page(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/people/users").acting_as(&editor).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn web_users_can_be_created_and_updated_and_invalid_id_is_rejected(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/people/users")
        .acting_as(&admin)
        .json(json!({
            "email": "web.user@nuralink.test",
            "name": "Web User",
            "phone": "0812",
            "color": "#ef4444",
            "role_id": "content_editor",
            "password": "secret123",
            "project_ids": [DEMO_PROJECT_PRODI_ID]
        }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Users")
        .has_count("users", 3)
        .flash("toast", "User created.");

    let user_id: Option<Uuid> = db::query!("SELECT id FROM users WHERE email = 'web.user@nuralink.test'")
        .select_one_as()
        .await?;
    let user_id = user_id.expect("web-created user");
    let password_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as()
            .await?;
    let role_id: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}")
            .select_one_as()
            .await?;
    assert_eq!(password_count, Some(1));
    assert_eq!(role_id.as_deref(), Some("content_editor"));

    app.patch(format!("/people/users/{user_id}"))
        .acting_as(&admin)
        .json(json!({
            "name": "Web User Updated",
            "phone": "0899",
            "color": "#3b82f6",
            "role_id": "data_analyst",
            "is_active": false,
            "project_ids": [DEMO_PROJECT_KEMAHASISWAAN_ID]
        }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Users")
        .flash("toast", "User updated.");

    let stored: Option<StoredUser> = db::query!("SELECT email, name, phone, color FROM users WHERE id = {user_id}")
        .select_one_as()
        .await?;
    let stored = stored.expect("updated web user");
    assert_eq!(stored.email, "web.user@nuralink.test");
    assert_eq!(stored.name, "Web User Updated");
    assert_eq!(stored.phone, "0899");
    assert_eq!(stored.color, "#3b82f6");

    let role_id: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}")
            .select_one_as()
            .await?;
    let is_active: Option<bool> =
        db::query!("SELECT is_active FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}")
            .select_one_as()
            .await?;
    let project_ids: Vec<Uuid> = db::query!(
        "SELECT project_id FROM project_memberships
         WHERE workspace_id = {workspace_id} AND user_id = {user_id}
         ORDER BY project_id"
    )
    .select_as::<Uuid>()
    .await?;
    assert_eq!(role_id.as_deref(), Some("data_analyst"));
    assert_eq!(is_active, Some(false));
    assert_eq!(project_ids, vec![demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID)]);

    app.patch("/people/users/not-a-uuid")
        .acting_as(&admin)
        .json(json!({ "name": "Nope" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid identifier.");

    Ok(())
}

#[laravel::test]
async fn web_user_form_validation_redirects_back_with_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/people/users")
        .acting_as(&admin)
        .from("/people/users")
        .form([("email", "not-an-email"), ("name", ""), ("role_id", "")])
        .await
        .assert_redirect_back_with_errors(&["email", "name", "role_id"]);

    let user_count: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .select_one_as()
        .await?;
    assert_eq!(user_count, Some(2));

    Ok(())
}

#[laravel::test]
async fn malformed_user_request_body_is_a_bad_request(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let response = app
        .post("/api/v1/workspace/users")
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

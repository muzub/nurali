mod support;

use app::http::handlers::projects;
use app::models::Project;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::testing::prelude::*;
use support::{create_member, create_role, demo_id, principal, seed_demo};

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/projects").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn admin_sees_all_workspace_projects_including_archived(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.get("/projects")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Projects/Index")
        .has_count("projects", 3)
        .equals("abilities.create", true)
        .equals("abilities.update", true)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("projects.1.id", DEMO_PROJECT_KEMAHASISWAAN_ID)
        .equals("projects.2.id", DEMO_PROJECT_ARSIP_ID)
        .equals("projects.2.is_archived", true);

    Ok(())
}

#[laravel::test]
async fn editor_sees_only_assigned_projects(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/projects")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Projects/Index")
        .has_count("projects", 1)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("abilities.create", true)
        .equals("abilities.update", false);

    Ok(())
}

#[laravel::test]
async fn admin_creates_project_with_trimmed_name_and_default_color(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/projects")
        .acting_as(&admin)
        .form([("name", " Alpha "), ("description", "  Proyek baru  ")])
        .await
        .assert_redirect_to(route!(projects::index)?);

    let project = Project::query()
        .filter(Project::name.eq("Alpha"))
        .first_or_fail()
        .await?;
    assert_eq!(project.workspace_id, demo_id(DEMO_WORKSPACE_ID));
    assert_eq!(project.description, "Proyek baru");
    assert_eq!(project.color, "#10b981");
    assert!(!project.is_archived);

    let project_id = project.id;
    let user_id = demo_id(DEMO_ADMIN_ID);
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let membership_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM project_memberships
         WHERE project_id = {project_id} AND user_id = {user_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as()
    .await?;
    assert_eq!(membership_count, Some(1));

    Ok(())
}

#[laravel::test]
async fn blank_project_name_is_rejected(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/projects")
        .acting_as(&admin)
        .from("/projects")
        .form([("name", "   ")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.assert_database_count("projects", 3).await;

    Ok(())
}

#[laravel::test]
async fn field_staff_without_create_permission_is_forbidden(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let staff = create_member(workspace_id, "staff@nuralink.test", "Field Staff", "field_staff", &[]).await?;

    app.post("/projects")
        .acting_as(&staff)
        .json(json!({ "name": "Nope" }))
        .await
        .assert_forbidden();

    app.assert_database_count("projects", 3).await;

    Ok(())
}

#[laravel::test]
async fn editor_without_settings_permission_cannot_update(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.put(format!("/projects/{DEMO_PROJECT_PRODI_ID}"))
        .acting_as(&editor)
        .json(json!({ "name": "Renamed" }))
        .await
        .assert_forbidden();

    let project = Project::find_or_fail(demo_id(DEMO_PROJECT_PRODI_ID)).await?;
    assert_eq!(project.name, "Program Studi");

    Ok(())
}

#[laravel::test]
async fn unassigned_project_is_forbidden_even_with_settings_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "project_settings", "Project Settings", &["settings"]).await?;
    let member = create_member(
        workspace_id,
        "custom@nuralink.test",
        "Custom Member",
        "project_settings",
        &[],
    )
    .await?;

    app.put(format!("/projects/{DEMO_PROJECT_PRODI_ID}"))
        .acting_as(&member)
        .json(json!({ "name": "Hijacked" }))
        .await
        .assert_forbidden();

    let project = Project::find_or_fail(demo_id(DEMO_PROJECT_PRODI_ID)).await?;
    assert_eq!(project.name, "Program Studi");

    Ok(())
}

#[laravel::test]
async fn admin_updates_archives_and_restores_project(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let project_id = DEMO_PROJECT_PRODI_ID;

    app.put(format!("/projects/{project_id}"))
        .acting_as(&admin)
        .json(json!({
            "name": " Program Studi Baru ",
            "description": " Deskripsi ",
            "color": "#ef4444"
        }))
        .await
        .assert_redirect_to(route!(projects::index)?);

    let project = Project::find_or_fail(demo_id(project_id)).await?;
    assert_eq!(project.name, "Program Studi Baru");
    assert_eq!(project.description, "Deskripsi");
    assert_eq!(project.color, "#ef4444");

    app.post(format!("/projects/{project_id}/archive"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(route!(projects::index)?);
    let project = Project::find_or_fail(demo_id(project_id)).await?;
    assert!(project.is_archived);

    app.delete(format!("/projects/{project_id}/archive"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(route!(projects::index)?);
    let project = Project::find_or_fail(demo_id(project_id)).await?;
    assert!(!project.is_archived);

    Ok(())
}

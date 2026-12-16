mod support;

use app::models::Project;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::testing::prelude::*;
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, seed_demo};

#[laravel::test]
async fn api_requires_a_bearer_token(app: Application) {
    app.get("/api/v1/projects")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));
}

#[laravel::test]
async fn bearer_token_lists_visible_projects_and_honors_archive_filter(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("projects", 3)
        .assert_json_path("projects.0.name", "Program Studi")
        .assert_json_path("projects.1.name", "Kemahasiswaan")
        .assert_json_path("projects.2.is_archived", true);

    app.get("/api/v1/projects?include_archived=false")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("projects", 2)
        .assert_json_path("projects.1.name", "Kemahasiswaan");

    Ok(())
}

#[laravel::test]
async fn token_is_scoped_to_the_members_role_and_projects(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    create_api_token(demo_id(DEMO_EDITOR_ID), demo_id(DEMO_WORKSPACE_ID), "editor-token").await?;

    app.get("/api/v1/projects")
        .token("editor-token")
        .await
        .assert_ok()
        .assert_json_count_at("projects", 1)
        .assert_json_path("projects.0.id", DEMO_PROJECT_PRODI_ID);

    Ok(())
}

#[laravel::test]
async fn projects_from_another_workspace_are_not_visible(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other Workspace", "other-workspace").await?;
    let other_project = Project::factory().for_workspace(other_workspace).create().await?;

    app.get("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("projects", 3);

    app.get(format!("/api/v1/projects/{}", other_project.id))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json(json!({ "code": "PROJECT_NOT_FOUND" }));

    Ok(())
}

#[laravel::test]
async fn api_creates_project_and_assigns_creator(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": " Alpha ", "description": " Proyek API " }))
        .await
        .assert_created()
        .assert_json(json!({
            "name": "Alpha",
            "description": "Proyek API",
            "color": "#10b981",
            "is_archived": false,
            "workspace_id": DEMO_WORKSPACE_ID,
        }));

    let project = Project::query()
        .filter(Project::name.eq("Alpha"))
        .first_or_fail()
        .await?;
    let project_id = project.id;
    let user_id = demo_id(DEMO_ADMIN_ID);
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM project_memberships
         WHERE project_id = {project_id} AND user_id = {user_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as()
    .await?;
    assert_eq!(count, Some(1));

    Ok(())
}

#[laravel::test]
async fn api_rejects_blank_project_name_with_field_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/projects")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "   " }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.name", "The name field is required.");

    app.assert_database_count("projects", 3).await;

    Ok(())
}

#[laravel::test]
async fn api_rejects_malformed_project_id(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.put("/api/v1/projects/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Renamed" }))
        .await
        .assert_bad_request()
        .assert_json(json!({
            "code": "INVALID_ID",
            "message": "Invalid identifier.",
        }));

    Ok(())
}

#[laravel::test]
async fn api_updates_project_and_enforces_project_scope(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_role(workspace_id, "project_settings", "Project Settings", &["settings"]).await?;
    let unassigned = create_member(
        workspace_id,
        "custom@nuralink.test",
        "Custom Member",
        "project_settings",
        &[],
    )
    .await?;
    create_api_token(unassigned.user.id, workspace_id, "unassigned-token").await?;

    app.put(format!("/api/v1/projects/{DEMO_PROJECT_PRODI_ID}"))
        .token("unassigned-token")
        .json(json!({ "name": "Hijacked" }))
        .await
        .assert_forbidden()
        .assert_json(json!({ "code": "FORBIDDEN" }));

    app.put(format!("/api/v1/projects/{DEMO_PROJECT_PRODI_ID}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "name": " Program Studi Unggulan ",
            "description": "",
            "color": "#ef4444"
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "name": "Program Studi Unggulan",
            "description": "",
            "color": "#ef4444",
        }));

    let project = Project::find_or_fail(demo_id(DEMO_PROJECT_PRODI_ID)).await?;
    assert_eq!(project.name, "Program Studi Unggulan");

    Ok(())
}

#[laravel::test]
async fn api_archives_and_restores_project(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post(format!("/api/v1/projects/{DEMO_PROJECT_PRODI_ID}/archive"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "is_archived": true }));

    app.get("/api/v1/projects?include_archived=false")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("projects", 1)
        .assert_json_path("projects.0.name", "Kemahasiswaan");

    app.delete(format!("/api/v1/projects/{DEMO_PROJECT_PRODI_ID}/archive"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "is_archived": false }));

    Ok(())
}

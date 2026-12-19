mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::testing::prelude::*;
use serde_json::json;
use support::{create_published_page, demo_id, principal, seed_demo, set_feature_enabled, submit_public_page};

async fn create_asset(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/assets").token(token).json(body).await;
    response.assert_created();
    response.json()
}

#[laravel::test]
async fn shared_props_expose_effective_workspace_feature_flags(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    set_feature_enabled(workspace_id, "pages", false).await?;
    set_feature_enabled(workspace_id, "reports", false).await?;
    set_feature_enabled(workspace_id, "links", false).await?;

    app.get("/projects")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Projects/Index")
        .equals("features.pages", false)
        .equals("features.reports", false)
        .equals("features.links", false)
        .equals("features.master", true)
        .equals("features.microsites", true)
        .equals("features.planner", false)
        .equals("features.googleSignIn", false);

    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login");

    Ok(())
}

#[laravel::test]
async fn pages_feature_gate_blocks_management_and_public_access(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (page_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Feature Gate Page",
            "slug": "feature-gate-page",
        }),
    )
    .await;

    app.get(format!("/api/v1/public/pages/{slug}")).await.assert_ok();

    set_feature_enabled(workspace_id, "pages", false).await?;

    app.get("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({ "title": "Disabled Page" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/pages/{page_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/pages/{page_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Disabled" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{page_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/pages/{page_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/assets/{page_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/public/pages/{slug}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");
    app.post(format!("/api/v1/public/pages/{slug}/unlock"))
        .json(json!({ "password": "x" }))
        .await
        .assert_not_found();
    app.post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({ "answers": { "f_name": "Blocked" } }))
        .await
        .assert_not_found();
    app.get("/pages").acting_as(&admin).await.assert_forbidden();

    set_feature_enabled(workspace_id, "pages", true).await?;
    app.get(format!("/api/v1/public/pages/{slug}")).await.assert_ok();
    app.get("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("pages", 1);

    Ok(())
}

#[laravel::test]
async fn approval_feature_gate_blocks_approve_and_reject_decisions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Approval Gate Page",
            "slug": "approval-gate-page",
            "initial_draft": { "settings": { "approval": true } },
        }),
    )
    .await;
    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Approval Gate" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();

    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();

    set_feature_enabled(workspace_id, "approval", false).await?;
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "reject", "expected_revision": 2, "reason": "Blocked" }))
        .await
        .assert_forbidden();

    set_feature_enabled(workspace_id, "approval", true).await?;
    app.patch(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_ok()
        .assert_json_path("status", "approved");

    Ok(())
}

#[laravel::test]
async fn links_feature_gate_blocks_management_public_redirects_and_qr(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let created = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "type": "link",
            "title": "Feature Gate Link",
            "slug": "feature-gate-link",
            "initial_draft": { "link": { "target": "https://example.com/feature-gate" } },
        }),
    )
    .await;
    let link_id = created["asset"]["id"].as_str().expect("link id").to_owned();
    app.post(format!("/api/v1/assets/{link_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    app.get("/api/v1/public/links/feature-gate-link").await.assert_ok();

    set_feature_enabled(workspace_id, "links", false).await?;

    app.get("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .json(json!({ "type": "link", "title": "Disabled Link" }))
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/assets/{link_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/assets/{link_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Disabled" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/assets/{link_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.get("/api/v1/public/links/feature-gate-link")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post("/api/v1/public/links/feature-gate-link/unlock")
        .json(json!({ "password": "x" }))
        .await
        .assert_not_found();
    app.post("/api/v1/public/links/feature-gate-link/resolve")
        .json(json!({}))
        .await
        .assert_not_found();
    app.get("/api/v1/public/qr/feature-gate-link").await.assert_not_found();
    app.get("/links").acting_as(&admin).await.assert_forbidden();

    set_feature_enabled(workspace_id, "links", true).await?;
    app.get("/api/v1/public/links/feature-gate-link").await.assert_ok();
    app.get("/api/v1/assets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 1);

    Ok(())
}

#[laravel::test]
async fn reports_and_assets_feature_gates_block_management_endpoints(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (page_id, _) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Reports Gate Page",
            "slug": "reports-gate-page",
        }),
    )
    .await;

    let upload = app
        .post("/api/v1/library-assets?name=gate.txt")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/octet-stream")
        .body(b"gate payload\n".to_vec())
        .await;
    upload.assert_created();
    let library_id = upload.json()["id"].as_str().expect("library id").to_owned();

    set_feature_enabled(workspace_id, "reports", false).await?;
    app.get(format!("/api/v1/assets/{page_id}/exports"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/assets/{page_id}/exports"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "csv" }))
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/assets/{page_id}/submissions/export"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.get("/reports").acting_as(&admin).await.assert_forbidden();
    set_feature_enabled(workspace_id, "reports", true).await?;
    app.get(format!("/api/v1/assets/{page_id}/exports"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    set_feature_enabled(workspace_id, "assets", false).await?;
    app.get("/api/v1/library-assets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/library-assets?name=blocked.txt")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/octet-stream")
        .body(b"blocked".to_vec())
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/library-assets/{library_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/library-assets/{library_id}/download"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.delete(format!("/api/v1/library-assets/{library_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.get("/library").acting_as(&admin).await.assert_forbidden();

    set_feature_enabled(workspace_id, "assets", true).await?;
    app.get("/api/v1/library-assets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 1);

    Ok(())
}

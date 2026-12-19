mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{create_member, create_role, demo_id, principal, seed_demo};

async fn create_page_api(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn create_published(app: &Application, body: serde_json::Value) -> (String, String) {
    let created = create_page_api(app, body).await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published.assert_ok();
    let slug = published.json()["asset"]["slug"].as_str().expect("slug").to_owned();
    (asset_id, slug)
}

async fn submit_ok(app: &Application, slug: &str, answers: serde_json::Value) -> serde_json::Value {
    let response = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({ "answers": answers }))
        .await;
    response.assert_created();
    response.json()["receipt"].clone()
}

#[laravel::test]
async fn web_pages_and_responses_guests_redirect_to_login_but_public_page_is_guest_accessible(app: Application) {
    let page_id = laravel::str::uuid7();
    app.get("/pages").await.assert_redirect_to("/login");
    app.get(format!("/pages/{page_id}")).await.assert_redirect_to("/login");
    app.get("/responses").await.assert_redirect_to("/login");

    app.get("/p/public-form")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Public")
        .equals("slug", "public-form");
}

#[laravel::test]
async fn web_pages_index_and_show_render_props_abilities_and_selected_detail(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let created = create_page_api(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Form",
            "slug": "web-form"
        }),
    )
    .await;
    let page_id = created["asset"]["id"].as_str().expect("page id");

    app.get("/pages")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .has_count("pages", 1)
        .equals("pages.0.id", page_id)
        .equals("pages.0.title", "Web Form")
        .equals("selected", json!(null))
        .has_count("projects", 3)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    app.get(format!("/pages/{page_id}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .has_count("pages", 1)
        .equals("selected.asset.id", page_id)
        .equals("selected.asset.title", "Web Form")
        .equals("selected.draft.asset_id", page_id)
        .equals("selected.draft.revision", 1)
        .has_count("selected.draft.fields", 2)
        .equals("selected.draft.fields.0.id", "f_name")
        .equals("selected.draft.fields.0.label", "Full Name")
        .equals("selected.draft.fields.1.id", "f_email")
        .equals("selected.draft.fields.1.label", "Email Address")
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    Ok(())
}

#[laravel::test]
async fn web_pages_access_and_abilities_follow_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let created = create_page_api(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Shared Web Form",
            "slug": "shared-web-form"
        }),
    )
    .await;
    let page_id = created["asset"]["id"].as_str().expect("page id");

    app.get("/pages")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .has_count("pages", 1)
        .equals("pages.0.id", page_id)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    create_role(
        workspace_id,
        "web_pages_create_only",
        "Web Pages Create Only",
        &["create"],
    )
    .await?;
    create_role(workspace_id, "web_pages_none", "Web Pages None", &[]).await?;
    create_role(
        workspace_id,
        "web_pages_responses_only",
        "Web Pages Responses Only",
        &["responses"],
    )
    .await?;
    let create_only = create_member(
        workspace_id,
        "web.pages.create@nuralink.test",
        "Web Pages Create",
        "web_pages_create_only",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "web.pages.none@nuralink.test",
        "Web Pages None",
        "web_pages_none",
        &[prodi],
    )
    .await?;
    let field_staff = create_member(
        workspace_id,
        "web.pages.field@nuralink.test",
        "Web Pages Field",
        "field_staff",
        &[prodi],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "web.pages.responses@nuralink.test",
        "Web Pages Responses",
        "web_pages_responses_only",
        &[prodi],
    )
    .await?;

    app.get("/pages")
        .acting_as(&create_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .equals("abilities.create", true)
        .equals("abilities.edit", false)
        .equals("abilities.publish", false);
    app.get(format!("/pages/{page_id}"))
        .acting_as(&create_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .equals("selected.asset.id", page_id);

    app.get("/pages").acting_as(&no_permissions).await.assert_forbidden();
    app.get(format!("/pages/{page_id}"))
        .acting_as(&no_permissions)
        .await
        .assert_forbidden();
    app.get("/pages").acting_as(&field_staff).await.assert_forbidden();
    app.get("/pages")
        .acting_as(&responses_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .has_count("pages", 1)
        .equals("abilities.create", false)
        .equals("abilities.edit", false)
        .equals("abilities.publish", false);

    Ok(())
}

#[laravel::test]
async fn web_pages_mutations_redirect_flash_and_persist_through_api(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let created = app
        .post("/pages")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "  Web Created  ",
            "description": " desc ",
            "slug": "web-created",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Nama", "required": true }
                ]
            }
        }))
        .await;
    let page_id: Option<Uuid> = db::query!("SELECT id FROM assets WHERE title = 'Web Created'")
        .select_one_as::<Uuid>()
        .await?;
    let page_id = page_id.expect("web created page");
    let page_path = format!("/pages/{page_id}");
    created.assert_redirect_to(&page_path);

    app.get(&page_path)
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .equals("selected.asset.id", page_id.to_string())
        .equals("selected.asset.title", "Web Created")
        .equals("selected.asset.description", "desc")
        .equals("selected.draft.revision", 1)
        .has_count("selected.draft.fields", 1)
        .equals("selected.draft.fields.0.id", "f_name")
        .equals("selected.draft.fields.0.label", "Nama")
        .flash("toast", "Page created.");

    let updated = app
        .put(format!("/pages/{page_id}/draft"))
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 1,
            "title": "  Web Updated  ",
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_email", "type": "email", "label": "Email" }
            ],
            "settings": { "collect_responses": false }
        }))
        .await;
    updated.assert_redirect_to(&page_path);
    app.get(&page_path)
        .acting_as(&admin)
        .with_cookies_from(&updated)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .equals("selected.asset.title", "Web Updated")
        .equals("selected.asset.revision", 2)
        .equals("selected.draft.revision", 2)
        .equals("selected.draft.settings.collect_responses", false)
        .has_count("selected.draft.fields", 2)
        .flash("toast", "Draft saved.");
    app.assert_database_has(
        "assets",
        json!({
            "id": page_id.to_string(),
            "title": "Web Updated",
            "revision": 2,
        }),
    )
    .await;

    let published = app.post(format!("/pages/{page_id}/publish")).acting_as(&admin).await;
    published.assert_redirect_to(&page_path);
    app.get(&page_path)
        .acting_as(&admin)
        .with_cookies_from(&published)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .equals("selected.asset.status", "Published")
        .flash("toast", "Page published.");
    let status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {page_id}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(status.as_deref(), Some("Published"));
    let active_versions: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM asset_published_versions
         WHERE asset_id = {page_id} AND status = 'active'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(active_versions, Some(1));

    let deactivated = app.post(format!("/pages/{page_id}/deactivate")).acting_as(&admin).await;
    deactivated.assert_redirect_to(&page_path);
    app.get(&page_path)
        .acting_as(&admin)
        .with_cookies_from(&deactivated)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .equals("selected.asset.status", "Inactive")
        .flash("toast", "Page deactivated.");
    let status: Option<String> = db::query!("SELECT status FROM assets WHERE id = {page_id}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(status.as_deref(), Some("Inactive"));

    Ok(())
}

#[laravel::test]
async fn web_pages_mutations_validate_json_and_enforce_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.post("/pages")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    app.post("/pages")
        .acting_as(&admin)
        .from("/pages")
        .form([("title", "Form Body")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.post("/pages")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Invalid Web Fields",
            "initial_draft": {
                "fields": [{ "id": "f1", "type": "short", "label": "" }]
            }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.fields", |message: String| !message.is_empty());

    let created = create_page_api(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Admin Protected Page",
            "slug": "admin-protected-page"
        }),
    )
    .await;
    let page_id = created["asset"]["id"].as_str().expect("page id");

    app.put(format!("/pages/{page_id}/draft"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    create_role(
        workspace_id,
        "web_perm_create_only",
        "Web Perm Create Only",
        &["create"],
    )
    .await?;
    create_role(workspace_id, "web_perm_none", "Web Perm None", &[]).await?;
    let create_only = create_member(
        workspace_id,
        "web.perm.create@nuralink.test",
        "Web Perm Create",
        "web_perm_create_only",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "web.perm.none@nuralink.test",
        "Web Perm None",
        "web_perm_none",
        &[prodi],
    )
    .await?;

    let created_by_custom = app
        .post("/pages")
        .acting_as(&create_only)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Custom Create"
        }))
        .await;
    created_by_custom.assert_redirect_contains("/pages/");

    app.post("/pages")
        .acting_as(&no_permissions)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Denied"
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(format!("/pages/{page_id}/draft"))
        .acting_as(&create_only)
        .json(json!({ "expected_revision": 1, "title": "Denied" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put(format!("/pages/{page_id}/draft"))
        .acting_as(&editor)
        .json(json!({ "expected_revision": 1, "title": "Editor Hijack" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/pages/{page_id}/publish"))
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post(format!("/pages/{page_id}/deactivate"))
        .acting_as(&editor)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn web_responses_index_lists_submissions_props_abilities_and_redaction(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let (asset_id, slug) = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Responses",
            "slug": "web-responses",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true },
                    { "id": "f_email", "type": "email", "label": "Email", "sensitive": true }
                ]
            }
        }),
    )
    .await;
    let receipt1 = submit_ok(
        &app,
        &slug,
        json!({ "f_name": "Alice", "f_email": "alice@example.test" }),
    )
    .await;
    let receipt2 = submit_ok(&app, &slug, json!({ "f_name": "Bob", "f_email": "bob@example.test" })).await;
    let sid1 = receipt1["submission_id"].as_str().expect("id");
    let _sid2 = receipt2["submission_id"].as_str().expect("id");

    app.get("/responses")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .has_count("pages", 1)
        .equals("pages.0.id", asset_id.as_str())
        .equals("selected_page_id", json!(null))
        .has_count("submissions", 0)
        .equals("pagination.page", 1)
        .equals("pagination.limit", 20)
        .equals("pagination.total", 0)
        .equals("pagination.total_pages", 1)
        .equals("selected", json!(null))
        .equals("abilities.review", true)
        .equals("abilities.decide", true);

    app.get(format!("/responses?page={asset_id}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("selected_page_id", asset_id.as_str())
        .has_count("submissions", 2)
        .equals("pagination.page", 1)
        .equals("pagination.limit", 20)
        .equals("pagination.total", 2)
        .equals("pagination.total_pages", 1)
        .equals("selected", json!(null));

    app.get(format!("/responses?page={asset_id}&submission={sid1}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("selected_page_id", asset_id.as_str())
        .equals("selected.id", sid1)
        .equals("selected.asset_id", asset_id.as_str())
        .equals("selected.answers.f_name.value", "Alice")
        .equals("selected.answers.f_email.value", "alice@example.test")
        .equals("selected.answers.f_email.sensitive", true)
        .equals("pagination.total", 2);

    let editor_view = app
        .get(format!("/responses?page={asset_id}&submission={sid1}"))
        .acting_as(&editor)
        .await;
    editor_view
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("selected.id", sid1)
        .equals("selected.answers.f_name.value", "Alice")
        .equals("selected.answers.f_email.value", "[REDACTED]")
        .equals("selected.answers.f_email.sensitive", true)
        .equals("abilities.review", true)
        .equals("abilities.decide", true);
    assert!(!editor_view.text().contains("alice@example.test"));

    create_role(workspace_id, "web_responses_only", "Web Responses Only", &["responses"]).await?;
    create_role(
        workspace_id,
        "web_responses_create",
        "Web Responses Create",
        &["create"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "web.responses.only@nuralink.test",
        "Web Responses Only",
        "web_responses_only",
        &[prodi],
    )
    .await?;
    let create_only = create_member(
        workspace_id,
        "web.responses.create@nuralink.test",
        "Web Responses Create",
        "web_responses_create",
        &[prodi],
    )
    .await?;

    app.get(format!("/responses?page={asset_id}&submission={sid1}"))
        .acting_as(&responses_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("abilities.review", true)
        .equals("abilities.decide", false)
        .equals("selected.answers.f_email.value", "[REDACTED]");

    app.get("/responses").acting_as(&create_only).await.assert_forbidden();
    app.get(format!("/responses?page={asset_id}"))
        .acting_as(&create_only)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn web_responses_status_patch_redirects_flash_and_enforces_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let (asset_id, slug) = create_published(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Review",
            "slug": "web-review",
            "initial_draft": {
                "fields": [
                    { "id": "f_name", "type": "short", "label": "Name", "required": true }
                ]
            }
        }),
    )
    .await;
    let receipt1 = submit_ok(&app, &slug, json!({ "f_name": "Alice" })).await;
    let receipt2 = submit_ok(&app, &slug, json!({ "f_name": "Bob" })).await;
    let sid1 = receipt1["submission_id"].as_str().expect("id").to_owned();
    let sid2 = receipt2["submission_id"].as_str().expect("id").to_owned();

    let redirect_path = format!("/responses?page={asset_id}&submission={sid1}");
    let started = app
        .patch(format!("/responses/{sid1}/status"))
        .acting_as(&admin)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await;
    started.assert_redirect_to(&redirect_path);
    app.get(&redirect_path)
        .acting_as(&admin)
        .with_cookies_from(&started)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("selected_page_id", asset_id.as_str())
        .equals("selected.id", sid1.as_str())
        .equals("selected.status", "pending")
        .equals("selected.review_stage", "in_review")
        .equals("selected.review_revision", 2)
        .equals("pagination.total", 2)
        .flash("toast", "Submission updated.");

    let approved = app
        .patch(format!("/responses/{sid1}/status"))
        .acting_as(&admin)
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await;
    approved.assert_redirect_to(&redirect_path);
    app.get(&redirect_path)
        .acting_as(&admin)
        .with_cookies_from(&approved)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("selected.status", "approved")
        .equals("selected.review_stage", "approved")
        .equals("selected.review_revision", 3)
        .flash("toast", "Submission updated.");

    app.patch(format!("/responses/{sid2}/status"))
        .acting_as(&admin)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_redirect_to(format!("/responses?page={asset_id}&submission={sid2}"));
    app.patch(format!("/responses/{sid2}/status"))
        .acting_as(&admin)
        .json(json!({ "action": "reject", "expected_revision": 2 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "REJECTION_BASIS_REQUIRED");
    let rejected = app
        .patch(format!("/responses/{sid2}/status"))
        .acting_as(&admin)
        .json(json!({
            "action": "reject",
            "expected_revision": 2,
            "reason": "Missing docs"
        }))
        .await;
    rejected.assert_redirect_to(format!("/responses?page={asset_id}&submission={sid2}"));
    app.get(format!("/responses?page={asset_id}&submission={sid2}"))
        .acting_as(&admin)
        .with_cookies_from(&rejected)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("selected.status", "rejected")
        .equals("selected.review_stage", "rejected")
        .equals("selected.review_revision", 3)
        .equals("selected.review_reason", "Missing docs")
        .flash("toast", "Submission updated.");

    create_role(
        workspace_id,
        "web_review_responses",
        "Web Review Responses",
        &["responses"],
    )
    .await?;
    create_role(workspace_id, "web_review_create", "Web Review Create", &["create"]).await?;
    let responses_only = create_member(
        workspace_id,
        "web.review.responses@nuralink.test",
        "Web Review Responses",
        "web_review_responses",
        &[prodi],
    )
    .await?;
    let create_only = create_member(
        workspace_id,
        "web.review.create@nuralink.test",
        "Web Review Create",
        "web_review_create",
        &[prodi],
    )
    .await?;

    app.patch(format!("/responses/{sid1}/status"))
        .acting_as(&responses_only)
        .json(json!({ "action": "approve", "expected_revision": 3 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.patch(format!("/responses/{sid1}/status"))
        .acting_as(&create_only)
        .json(json!({ "action": "start", "expected_revision": 3 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.patch(format!("/responses/{sid1}/status"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    let missing = laravel::str::uuid7();
    app.patch(format!("/responses/{missing}/status"))
        .acting_as(&admin)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn web_pages_index_exposes_active_master_datasets_and_lookup_binding_metadata(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let dataset = app
        .post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Builder Lookup Dataset",
            "columns": ["NIM", "Name", "Email"],
            "key_column": "NIM",
            "rows": [{ "NIM": "A123", "Name": "Alice", "Email": "alice@example.test" }]
        }))
        .await;
    dataset.assert_created();
    let dataset_id = dataset.json()["dataset"]["id"].as_str().expect("dataset id").to_owned();

    let archived = app
        .post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Archived Builder Dataset",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "X" }]
        }))
        .await;
    archived.assert_created();
    let archived_id = archived.json()["dataset"]["id"]
        .as_str()
        .expect("archived dataset id")
        .to_owned();
    app.delete(format!("/api/v1/datasets/{archived_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();

    let created = create_page_api(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Lookup Builder Page",
            "slug": "lookup-builder-page",
            "initial_draft": {
                "fields": [
                    {
                        "id": "f_nim",
                        "type": "lookup",
                        "label": "NIM",
                        "required": true,
                        "master_id": dataset_id,
                        "master_version": 1,
                        "key_column": "NIM"
                    },
                    {
                        "id": "f_nama",
                        "type": "short",
                        "label": "Nama",
                        "lookup_field": "f_nim",
                        "lookup_column": "Name"
                    }
                ]
            }
        }),
    )
    .await;
    let page_id = created["asset"]["id"].as_str().expect("page id");

    let detail = app.get(format!("/pages/{page_id}")).acting_as(&admin).await;
    detail
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .has_count("datasets", 1)
        .equals("datasets.0.id", dataset_id.as_str())
        .equals("datasets.0.key_column", "NIM")
        .equals("datasets.0.columns.0", "NIM")
        .equals("datasets.0.columns.1", "Name")
        .equals("datasets.0.columns.2", "Email")
        .equals("selected.draft.fields.0.master_id", dataset_id.as_str())
        .equals("selected.draft.fields.0.master_version", 1)
        .equals("selected.draft.fields.0.key_column", "NIM")
        .equals("selected.draft.fields.1.lookup_field", "f_nim")
        .equals("selected.draft.fields.1.lookup_column", "Name");

    // Content editors without master permission still load the editor, with an empty dataset list.
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    app.get(format!("/pages/{page_id}"))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .has_count("datasets", 0);

    Ok(())
}

#[laravel::test]
async fn web_pages_lookup_dataset_endpoint_creates_dataset_for_project_and_enforces_master_access(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let created = app
        .post("/pages/lookup-dataset")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Smart Paste Mahasiswa",
            "key_column": "NIM",
            "columns": ["NIM", "Nama", "Email", "Telepon"],
            "rows": [
                { "NIM": "A123", "Nama": "Alice", "Email": "alice@example.test", "Telepon": "08123456789" },
                { "NIM": "B456", "Nama": "Bob", "Email": "bob@example.test", "Telepon": "08129876543" }
            ]
        }))
        .await;
    created.assert_ok();
    let body = created.json();
    let dataset_id = body["id"].as_str().expect("dataset id").to_owned();
    assert_eq!(body["title"], "Smart Paste Mahasiswa");
    assert_eq!(body["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(body["key_column"], "NIM");
    assert_eq!(body["columns"], json!(["NIM", "Nama", "Email", "Telepon"]));
    assert_eq!(body["version"], 1);
    assert_eq!(body["row_count"], 2);
    assert_eq!(body["archived"], false);

    app.get("/pages")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .has_count("datasets", 1)
        .equals("datasets.0.id", dataset_id.as_str())
        .equals("datasets.0.title", "Smart Paste Mahasiswa");

    // Blank or duplicate keys are rejected by the shared dataset validator.
    app.post("/pages/lookup-dataset")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Blank Key",
            "key_column": "NIM",
            "columns": ["NIM", "Nama"],
            "rows": [{ "NIM": " ", "Nama": "Blank" }]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.rows", "key values must not be blank");
    app.post("/pages/lookup-dataset")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Duplicate Key",
            "key_column": "NIM",
            "columns": ["NIM", "Nama"],
            "rows": [
                { "NIM": "A1", "Nama": "Satu" },
                { "NIM": "A1", "Nama": "Dua" }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.rows", "duplicate key: A1");

    // Content editors without the master permission cannot create datasets.
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    app.post("/pages/lookup-dataset")
        .acting_as(&editor)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Forbidden Editor Dataset",
            "key_column": "NIM",
            "columns": ["NIM", "Nama"],
            "rows": [{ "NIM": "C1", "Nama": "C" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_role, demo_id, principal, seed_demo};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

fn inertia_page_json(response: &laravel::testing::TestResponse) -> Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

#[laravel::test]
async fn page_template_catalog_apply_permissions_and_optimistic_revision(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-08T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);

    // Authentication and catalog shape.
    app.get("/api/v1/page-templates").await.assert_unauthorized();
    let catalog = app.get("/api/v1/page-templates").token(DEMO_API_TOKEN).await;
    catalog.assert_ok();
    let templates = catalog.json()["templates"].as_array().expect("templates").clone();
    let template_ids: Vec<&str> = templates.iter().filter_map(|item| item["id"].as_str()).collect();
    assert_eq!(
        template_ids,
        vec![
            "seminar-akademik",
            "pendaftaran-acara",
            "mentoring-karier",
            "survei-layanan"
        ]
    );
    for template in &templates {
        assert!(!template["title"].as_str().unwrap_or("").is_empty());
        assert!(!template["short_title"].as_str().unwrap_or("").is_empty());
        assert!(!template["description"].as_str().unwrap_or("").is_empty());
        assert!(matches!(
            template["category"].as_str(),
            Some("Academic" | "Events" | "Career" | "Quality")
        ));
        assert!(template["color"].as_str().is_some_and(|color| color.starts_with('#')));
        assert!(template["highlights"].as_array().is_some_and(|items| items.len() >= 3));
        assert!(template["fields"].as_array().is_some_and(|fields| fields.len() >= 5));
        assert!(template["settings"].is_object());
    }

    // A member without pages permissions cannot read the catalog or apply templates.
    create_role(workspace_id, "template_none", "Template None", &[]).await?;
    let nobody = create_member(
        workspace_id,
        "template.none@example.test",
        "Template None",
        "template_none",
        &[project_id],
    )
    .await?;
    create_api_token(nobody.user.id, workspace_id, "template-none-token").await?;
    app.get("/api/v1/page-templates")
        .token("template-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Create page with legacy field/settings that a template replacement must handle safely.
    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Halaman Lama",
            "slug": "halaman-lama",
            "initial_draft": {
                "fields": [
                    { "id": "f_old", "type": "short", "label": "Field Lama", "required": true }
                ],
                "settings": {
                    "protected": true,
                    "password": "rahasia-lama",
                    "unique_key": true,
                    "unique_field_id": "f_old",
                    "shared_report": { "enabled": true, "visible_fields": ["f_old"] }
                }
            }
        }))
        .await;
    created.assert_created();
    let page_id = created.json()["asset"]["id"].as_str().expect("page id").to_owned();

    let apply_url = format!("/api/v1/pages/{page_id}/template");
    app.post(&apply_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.template_id", "template_id is required");
    app.post(&apply_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": "tidak-ada", "expected_revision": 1 }))
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_TEMPLATE_NOT_FOUND");

    // A responses-only member cannot apply a template.
    create_role(workspace_id, "template_responses", "Template Responses", &["responses"]).await?;
    let responses_only = create_member(
        workspace_id,
        "template.responses@example.test",
        "Template Responses",
        "template_responses",
        &[project_id],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "template-responses-token").await?;
    app.post(&apply_url)
        .token("template-responses-token")
        .json(json!({ "template_id": "seminar-akademik", "expected_revision": 1 }))
        .await
        .assert_forbidden();

    // Apply the academic seminar template: fields and template settings replace the draft.
    let applied = app
        .post(&apply_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": "seminar-akademik", "expected_revision": 1 }))
        .await;
    applied
        .assert_ok()
        .assert_json_path("asset.id", page_id.as_str())
        .assert_json_path("asset.title", "Halaman Lama")
        .assert_json_path("asset.slug", "halaman-lama")
        .assert_json_path("asset.revision", 2)
        .assert_json_path("draft.revision", 2)
        .assert_json_path("draft.settings.collect_responses", true)
        .assert_json_path("draft.settings.receipt", true)
        .assert_json_path("draft.settings.approval", true)
        .assert_json_path("draft.settings.ticket", true)
        .assert_json_path("draft.settings.show_tracking_stages", true)
        .assert_json_path("draft.settings.enable_sla_tracking", true)
        .assert_json_path("draft.settings.sla_hours", 48)
        .assert_json_path("draft.settings.unique_key", false)
        .assert_json_path("draft.settings.shared_report.visible_fields", json!([]))
        .assert_json_path("draft.settings.protected", true)
        .assert_json_path("draft.settings.password_set", true)
        .assert_json_path("draft.settings.review_criteria.0.id", "identitas")
        .assert_json_path("draft.settings.review_criteria.1.id", "berkas")
        .assert_json_path("draft.settings.review_criteria.1.allow_not_applicable", true);
    let applied_json = applied.json();
    let fields = applied_json["draft"]["fields"].as_array().expect("fields");
    let field_ids: Vec<&str> = fields.iter().filter_map(|field| field["id"].as_str()).collect();
    assert_eq!(
        field_ids,
        vec![
            "f_heading_identity",
            "f_name",
            "f_email",
            "f_institution",
            "f_role",
            "f_attendance",
            "f_file",
            "f_notes",
            "f_terms"
        ]
    );
    assert!(fields.iter().all(|field| field["id"] != "f_old"));
    let page_uuid = Uuid::parse_str(&page_id).expect("uuid");
    let stored_revision: Option<i32> = db::query!("SELECT revision FROM asset_drafts WHERE asset_id = {page_uuid}")
        .scalar::<i32>()
        .await?;
    assert_eq!(stored_revision, Some(2));

    // Stale revision is rejected with 409, then applying another template works from revision 2.
    app.post(&apply_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": "survei-layanan", "expected_revision": 1 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");
    let survey = app
        .post(&apply_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": "survei-layanan", "expected_revision": 2 }))
        .await;
    survey
        .assert_ok()
        .assert_json_path("asset.revision", 3)
        .assert_json_path("draft.revision", 3)
        .assert_json_path("draft.fields.0.id", "f_respondent")
        .assert_json_path("draft.fields.1.id", "f_rating_service")
        .assert_json_path("draft.settings.approval", false)
        .assert_json_path("draft.settings.receipt", false)
        .assert_json_path("draft.settings.ticket", false)
        .assert_json_path("draft.settings.review_criteria", json!([]));
    let survey_fields = survey.json()["draft"]["fields"]
        .as_array()
        .expect("survey fields")
        .clone();
    assert_eq!(survey_fields.len(), 6);
    Ok(())
}

#[laravel::test]
async fn web_page_editor_exposes_template_catalog_and_applies_template(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-08T11:00:00Z"));
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Template",
            "slug": "web-template"
        }))
        .await;
    created.assert_created();
    let page_id = created.json()["asset"]["id"].as_str().expect("page id").to_owned();
    let page_url = format!("/pages/{page_id}");

    let initial = app.get(&page_url).acting_as(&admin).await;
    initial.assert_ok().assert_inertia().component("Pages/Index");
    let initial_json = inertia_page_json(&initial);
    assert_eq!(
        initial_json["props"]["page_templates"].as_array().map(Vec::len),
        Some(4)
    );
    assert_eq!(initial_json["props"]["page_templates"][2]["id"], "mentoring-karier");

    let applied = app
        .post(format!("/pages/{page_id}/template"))
        .acting_as(&admin)
        .json(json!({ "template_id": "mentoring-karier", "expected_revision": 1 }))
        .await;
    applied.assert_redirect_to(&page_url);
    let after = app.get(&page_url).acting_as(&admin).with_cookies_from(&applied).await;
    after
        .assert_ok()
        .assert_inertia()
        .component("Pages/Index")
        .flash("toast", "Template halaman diterapkan.")
        .equals("selected.draft.revision", 2)
        .equals("selected.draft.settings.approval", true)
        .equals("selected.draft.settings.enable_sla_tracking", true)
        .equals("selected.draft.settings.sla_hours", 72)
        .equals("selected.draft.settings.review_criteria.0.id", "kontak");
    let after_json = inertia_page_json(&after);
    let fields = after_json["props"]["selected"]["draft"]["fields"]
        .as_array()
        .expect("fields");
    assert_eq!(fields.len(), 7);
    assert_eq!(fields[0]["id"], "f_name");
    assert_eq!(fields[5]["id"], "f_motivation");

    // Invalid template errors are surfaced to the web form without redirecting.
    let invalid = app
        .post(format!("/pages/{page_id}/template"))
        .acting_as(&admin)
        .json(json!({ "template_id": "tidak-ada", "expected_revision": 2 }))
        .await;
    assert!(invalid.status().is_client_error());
    Ok(())
}

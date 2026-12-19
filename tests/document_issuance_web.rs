mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{
    create_document_template_api, create_member, create_published_submission, create_role, demo_id,
    issue_document_request, principal, seed_demo,
};

fn simple_page(title: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": title,
        "initial_draft": {
            "fields": [{ "id": "x", "type": "short", "label": "Kode" }]
        }
    })
}

#[laravel::test]
async fn web_document_endpoints_require_session_and_enforce_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Web View Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Web Template", "asset_id": asset_id }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let documents_url = format!("/responses/{asset_id}/{submission_id}/documents");
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get(&documents_url).await.assert_redirect_to("/login");
    app.get(&documents_url)
        .header("accept", "application/json")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post(&documents_url)
        .json(json!({ "format": "print" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.get(&documents_url)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_count_at("templates", 1)
        .assert_json_count_at("issued_documents", 0)
        .assert_json_path("templates.0.id", template_id.as_str())
        .assert_json_path("settings.default_city", "Jakarta")
        .assert_json_path("settings.revision", 0)
        .assert_json_path("include_sensitive", true)
        .assert_json_path("recommended_template_id", template_id.as_str());

    for path in [
        format!("/responses/not-a-uuid/{submission_id}/documents"),
        format!("/responses/{asset_id}/not-a-uuid/documents"),
    ] {
        app.get(&path)
            .acting_as(&admin)
            .header("accept", "application/json")
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_ID");
        app.post(&path)
            .acting_as(&admin)
            .json(json!({ "format": "print" }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_ID");
    }

    create_role(workspace_id, "web_docs_responses", "Web Docs Responses", &["responses"]).await?;
    let responses_only = create_member(
        workspace_id,
        "web.docs.responses@nuralink.test",
        "Web Docs Responses",
        "web_docs_responses",
        &[prodi],
    )
    .await?;
    create_role(workspace_id, "web_docs_none", "Web Docs None", &["create"]).await?;
    let no_permissions = create_member(
        workspace_id,
        "web.docs.none@nuralink.test",
        "Web Docs None",
        "web_docs_none",
        &[prodi],
    )
    .await?;
    let preview_body = json!({
        "template_id": template_id,
        "format": "print",
        "record_issuance": false
    });

    app.get(&documents_url)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_path("include_sensitive", false);
    app.get(&documents_url)
        .acting_as(&responses_only)
        .await
        .assert_ok()
        .assert_json_path("include_sensitive", false);
    app.get(&documents_url)
        .acting_as(&no_permissions)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(&documents_url)
        .acting_as(&responses_only)
        .json(preview_body.clone())
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(&documents_url)
        .acting_as(&editor)
        .json(preview_body)
        .await
        .assert_ok()
        .assert_json_missing_path("record");
    app.post(&documents_url)
        .acting_as(&admin)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    Ok(())
}

#[laravel::test]
async fn web_issue_endpoint_records_documents_and_returns_blocked_conflicts(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Web Issue Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Web Issue Template",
            "asset_id": asset_id,
            "blocks": [{ "type": "paragraph", "body": "Halo {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let documents_url = format!("/responses/{asset_id}/{submission_id}/documents");
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let admin_issue = app
        .post(&documents_url)
        .acting_as(&admin)
        .json(json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "WEB-1"
        }))
        .await;
    admin_issue
        .assert_ok()
        .assert_json_path("record.letter_number", "WEB-1")
        .assert_json_path("record.format", "print")
        .assert_json_path("record.issued_by", DEMO_ADMIN_ID)
        .assert_json_path("record.issued_by_name", "Admin Nuralink")
        .assert_json_missing_path("record.metadata.request_sha256")
        .assert_json_missing_path("record.metadata.render_sha256");
    app.assert_database_count("issued_documents", 1).await;

    let editor_issue = app
        .post(&documents_url)
        .acting_as(&editor)
        .json(json!({
            "templateId": template_id,
            "format": "print",
            "recordIssuance": true,
            "letterNumber": "WEB-2"
        }))
        .await;
    editor_issue
        .assert_ok()
        .assert_json_path("record.letter_number", "WEB-2")
        .assert_json_path("record.issued_by", DEMO_EDITOR_ID)
        .assert_json_path("record.issued_by_name", "Editor Nuralink")
        .assert_json_path("rendered_blocks.0.body", "Halo GO");
    app.assert_database_count("issued_documents", 2).await;

    app.post(&documents_url)
        .acting_as(&admin)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.assert_database_count("issued_documents", 2).await;

    let submission_uuid = Uuid::parse_str(&submission_id).expect("uuid");
    db::query!("UPDATE submissions SET anonymized_at = now() WHERE id = {submission_uuid}")
        .update()
        .await?;
    app.post(&documents_url)
        .acting_as(&admin)
        .json(json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": false
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "SUBMISSION_ANONYMIZED");
    app.assert_database_count("issued_documents", 2).await;

    Ok(())
}

#[laravel::test]
async fn web_issue_rate_limit_is_shared_per_user_and_recovers_after_a_minute(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Rate Limit Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Rate Limit Template", "asset_id": asset_id }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let body = json!({
        "template_id": template_id,
        "format": "print",
        "record_issuance": false
    });
    let documents_url = format!("/responses/{asset_id}/{submission_id}/documents");

    // The limiter is a token bucket that refills during the loop on a slow run; freeze the
    // application clock so the 30-per-minute boundary is deterministic.
    app.freeze_time();

    for _ in 0..15 {
        issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, body.clone())
            .await
            .assert_ok()
            .assert_json_missing_path("record");
    }
    for _ in 0..15 {
        app.post(&documents_url)
            .acting_as(&admin)
            .json(body.clone())
            .await
            .assert_ok()
            .assert_json_missing_path("record");
    }

    app.post(&documents_url)
        .acting_as(&admin)
        .json(body.clone())
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");
    issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, body.clone())
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.post(&documents_url)
        .acting_as(&editor)
        .json(body.clone())
        .await
        .assert_ok()
        .assert_json_missing_path("record");

    app.travel(std::time::Duration::from_secs(120));
    app.post(&documents_url)
        .acting_as(&admin)
        .json(body)
        .await
        .assert_ok()
        .assert_json_missing_path("record");

    Ok(())
}

#[laravel::test]
async fn web_frontend_assets_public_page_and_responses_index_render(app: Application) -> laravel::Result<()> {
    app.get("/p/public-form")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Public")
        .equals("slug", "public-form");

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in [
        "resources/js/pages/Responses/Index.tsx",
        "resources/js/components/documents/DocumentIssueModal.tsx",
        "resources/js/components/documents/DocumentPaperPreview.tsx",
        "resources/js/lib/documentPrint.ts",
        "resources/js/lib/documentIssuance.ts",
        "resources/js/types/documentIssuance.ts",
    ] {
        assert!(root.join(path).exists(), "missing frontend asset: {path}");
    }

    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    app.get("/responses")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index");

    Ok(())
}

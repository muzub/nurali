mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::document_docx;
use laravel::db;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{
    assert_docx_download, create_api_token, create_document_page, create_document_template_api, create_member,
    create_published_submission, create_role, create_workspace, demo_id, docx_document_xml_from_response, principal,
    seed_demo, set_feature_enabled,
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

async fn total_audit_events() -> laravel::Result<i64> {
    let count: Option<i64> = db::query!("SELECT COUNT(*) AS count FROM audit_events")
        .scalar::<i64>()
        .await?;
    Ok(count.unwrap_or(0))
}

#[laravel::test]
async fn api_preview_docx_renders_saved_inline_and_validates_template_lookup(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Preview Docx Page", Some(DEMO_PROJECT_PRODI_ID)).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Preview Template Resmi",
            "asset_id": page_id,
            "blocks": [{
                "type": "paragraph",
                "body": "Halo {{x}} / {{workspace_name}} / {{field:s}}"
            }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let audit_before = total_audit_events().await?;

    let saved = app
        .post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": template_id }))
        .await;
    assert_docx_download(&saved, "preview-template-resmi_preview.docx");
    saved.assert_header_missing("x-document-record-id");
    let saved_doc = docx_document_xml_from_response(&saved);
    assert!(saved_doc.contains("Halo ____________________ / PSB FEB UI / ____________________"));
    assert!(!saved_doc.contains("{{x}}"));
    assert!(!saved_doc.contains("{{field:s}}"));
    app.assert_database_count("issued_documents", 0).await;
    assert_eq!(total_audit_events().await?, audit_before, "preview must not audit");

    // CamelCase aliases are accepted, including a matching asset id.
    let aliased = app
        .post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({ "templateId": template_id, "assetId": page_id }))
        .await;
    assert_docx_download(&aliased, "preview-template-resmi_preview.docx");
    assert_eq!(aliased.text(), saved.text(), "preview output is deterministic");

    // Inline template wins over template_id and works with or without asset_id.
    let inline = app
        .post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "template_id": laravel::str::uuid7().to_string(),
            "asset_id": page_id,
            "template": {
                "name": "Inline Menang",
                "blocks": [{ "type": "paragraph", "body": "Inline {{x}} {{workspace_name}}" }]
            }
        }))
        .await;
    assert_docx_download(&inline, "inline-menang_preview.docx");
    let inline_doc = docx_document_xml_from_response(&inline);
    assert!(inline_doc.contains("Inline ____________________ PSB FEB UI"));
    assert!(inline_doc.contains("PSB FEB UI"));

    let inline_without_asset = app
        .post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "template": {
                "name": "Tanpa Asset",
                "blocks": [{ "type": "paragraph", "body": "Hi {{x}} {{workspace_name}}" }]
            }
        }))
        .await;
    assert_docx_download(&inline_without_asset, "tanpa-asset_preview.docx");
    assert!(docx_document_xml_from_response(&inline_without_asset).contains("Hi ____________________ PSB FEB UI"));

    // Inline validation errors surface as INVALID_INPUT.
    app.post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "template": {
                "name": "Bad Inline",
                "blocks": [{ "type": "bogus" }]
            }
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "template": {
                "name": "Unknown Required",
                "required_fields": ["x"],
                "blocks": [{ "type": "paragraph", "body": "Hi" }]
            }
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    // Reference-purpose templates are hidden from preview.
    let reference = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Reference Preview",
            "asset_id": page_id,
            "purpose": "reference",
            "blocks": [{ "type": "paragraph", "body": "Reference" }]
        }),
    )
    .await;
    let reference_id = reference["template"]["id"].as_str().expect("reference id").to_owned();
    app.post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": reference_id }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Soft-deleted, unknown, and foreign-workspace templates are not found.
    let deleted = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Deleted Preview", "asset_id": page_id }),
    )
    .await;
    let deleted_id = deleted["template"]["id"].as_str().expect("deleted id").to_owned();
    let deleted_uuid = demo_id(&deleted_id);
    db::query!("UPDATE document_templates SET deleted_at = now() WHERE id = {deleted_uuid}")
        .update()
        .await?;
    for missing in [deleted_id, laravel::str::uuid7().to_string()] {
        app.post("/api/v1/document-templates/preview-docx")
            .token(DEMO_API_TOKEN)
            .json(json!({ "template_id": missing }))
            .await
            .assert_not_found()
            .assert_json_path("code", "NOT_FOUND");
    }

    let other_workspace = create_workspace("Other Preview Workspace", "other-preview-workspace").await?;
    let other_admin = create_member(
        other_workspace,
        "other.preview.admin@nuralink.test",
        "Other Preview Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-preview-token").await?;
    let other_page = app
        .post("/api/v1/pages")
        .token("other-preview-token")
        .json(json!({ "title": "Foreign Preview Page" }))
        .await;
    other_page.assert_created();
    let other_asset = other_page.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    let other_template = create_document_template_api(
        &app,
        "other-preview-token",
        json!({ "name": "Foreign Preview", "asset_id": other_asset }),
    )
    .await;
    let other_template_id = other_template["template"]["id"].as_str().expect("id").to_owned();
    app.post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": other_template_id }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Saved template with a mismatched asset id is not found.
    let other_page_id = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Mismatch Preview Page",
        Some(DEMO_PROJECT_PRODI_ID),
    )
    .await;
    app.post("/api/v1/document-templates/preview-docx")
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": template_id, "asset_id": other_page_id }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Inline templates require page access when an asset id is supplied.
    let kem_page = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Kem Preview Page",
        Some(app::seeders::DEMO_PROJECT_KEMAHASISWAAN_ID),
    )
    .await;
    let kem_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Kem Saved Preview",
            "asset_id": kem_page,
            "blocks": [{ "type": "paragraph", "body": "Kem {{x}}" }]
        }),
    )
    .await;
    let kem_template_id = kem_template["template"]["id"].as_str().expect("id").to_owned();
    create_role(
        workspace_id,
        "preview_docx_editor_only",
        "Preview Editor Only",
        &["edit"],
    )
    .await?;
    let restricted_editor = create_member(
        workspace_id,
        "preview.editor@nuralink.test",
        "Preview Editor",
        "preview_docx_editor_only",
        &[prodi],
    )
    .await?;
    create_api_token(restricted_editor.user.id, workspace_id, "preview-editor-token").await?;
    app.post("/api/v1/document-templates/preview-docx")
        .token("preview-editor-token")
        .json(json!({
            "asset_id": kem_page,
            "template": {
                "name": "Restricted Inline",
                "blocks": [{ "type": "paragraph", "body": "Hi" }]
            }
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/document-templates/preview-docx")
        .token("preview-editor-token")
        .json(json!({ "template_id": kem_template_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn api_preview_docx_enforces_auth_inputs_permissions_feature_and_rate_limit(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Preview Rules Page", Some(DEMO_PROJECT_PRODI_ID)).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Rules Preview Template",
            "asset_id": page_id,
            "blocks": [{ "type": "paragraph", "body": "Hi {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let preview_url = "/api/v1/document-templates/preview-docx";

    app.post(preview_url)
        .json(json!({ "template_id": template_id }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.post(preview_url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.post(preview_url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    let oversized = format!("{{\"template\":{{\"name\":\"{}\"}}}}", "x".repeat(512 * 1024));
    app.post(preview_url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(oversized)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    app.post(preview_url)
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.post(preview_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": "not-a-uuid" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    // Responses-only can view responses but cannot preview; approve and edit can.
    create_role(
        workspace_id,
        "preview_rules_responses",
        "Preview Rules Responses",
        &["responses"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "preview.rules.responses@nuralink.test",
        "Preview Rules Responses",
        "preview_rules_responses",
        &[prodi],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "preview-rules-responses-token").await?;
    app.post(preview_url)
        .token("preview-rules-responses-token")
        .json(json!({ "template_id": template_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(
        workspace_id,
        "preview_rules_approve",
        "Preview Rules Approve",
        &["approve"],
    )
    .await?;
    let approve_only = create_member(
        workspace_id,
        "preview.rules.approve@nuralink.test",
        "Preview Rules Approve",
        "preview_rules_approve",
        &[prodi],
    )
    .await?;
    create_api_token(approve_only.user.id, workspace_id, "preview-rules-approve-token").await?;
    app.post(preview_url)
        .token("preview-rules-approve-token")
        .json(json!({ "template_id": template_id }))
        .await
        .assert_ok();

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "preview-rules-editor-token").await?;
    app.post(preview_url)
        .token("preview-rules-editor-token")
        .json(json!({ "template_id": template_id }))
        .await
        .assert_ok();

    // Per-user rate limit: 20 per minute, shared by bucket key.
    let rate_token = "preview-rules-approve-token";
    for _ in 0..19 {
        app.post(preview_url)
            .token(rate_token)
            .json(json!({ "template_id": template_id }))
            .await
            .assert_ok();
    }
    app.post(preview_url)
        .token(rate_token)
        .json(json!({ "template_id": template_id }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");
    app.travel(std::time::Duration::from_secs(120));
    app.post(preview_url)
        .token(rate_token)
        .json(json!({ "template_id": template_id }))
        .await
        .assert_ok();

    set_feature_enabled(workspace_id, "documentStudio", false).await?;
    app.post(preview_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "template_id": template_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");

    Ok(())
}

#[laravel::test]
async fn web_preview_and_issuance_docx_session_flows_and_frontend_markers(app: Application) -> laravel::Result<()> {
    // Guest preview attempts are rejected.
    app.post("/documents/preview-docx")
        .json(json!({
            "template": {
                "name": "Guest",
                "blocks": [{ "type": "paragraph", "body": "Hi" }]
            }
        }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let page_id = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Web Preview Docx Page",
        Some(DEMO_PROJECT_PRODI_ID),
    )
    .await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Web Preview Template",
            "asset_id": page_id,
            "blocks": [{ "type": "paragraph", "body": "Hi {{x}} {{workspace_name}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();

    let preview = app
        .post("/documents/preview-docx")
        .acting_as(&admin)
        .json(json!({ "template_id": template_id }))
        .await;
    assert_docx_download(&preview, "web-preview-template_preview.docx");
    assert!(docx_document_xml_from_response(&preview).contains("Hi ____________________ PSB FEB UI"));

    let aliased = app
        .post("/documents/preview-docx")
        .acting_as(&editor)
        .json(json!({ "templateId": template_id, "assetId": page_id }))
        .await;
    assert_docx_download(&aliased, "web-preview-template_preview.docx");

    create_role(workspace_id, "web_docx_responses", "Web Docx Responses", &["responses"]).await?;
    let responses_only = create_member(
        workspace_id,
        "web.docx.responses@nuralink.test",
        "Web Docx Responses",
        "web_docx_responses",
        &[prodi],
    )
    .await?;
    create_role(workspace_id, "web_docx_approve", "Web Docx Approve", &["approve"]).await?;
    let approve_only = create_member(
        workspace_id,
        "web.docx.approve@nuralink.test",
        "Web Docx Approve",
        "web_docx_approve",
        &[prodi],
    )
    .await?;
    app.post("/documents/preview-docx")
        .acting_as(&responses_only)
        .header("accept", "application/json")
        .json(json!({ "template_id": template_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    let approve_inline = app
        .post("/documents/preview-docx")
        .acting_as(&approve_only)
        .json(json!({
            "asset_id": page_id,
            "template": {
                "name": "Inline Approve",
                "blocks": [{ "type": "paragraph", "body": "Hi {{x}}" }]
            }
        }))
        .await;
    assert_docx_download(&approve_inline, "inline-approve_preview.docx");

    app.post("/documents/preview-docx")
        .acting_as(&admin)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.post("/documents/preview-docx")
        .acting_as(&admin)
        .header("accept", "application/json")
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    set_feature_enabled(workspace_id, "documentStudio", false).await?;
    app.post("/documents/preview-docx")
        .acting_as(&admin)
        .header("accept", "application/json")
        .json(json!({ "template_id": template_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    set_feature_enabled(workspace_id, "documentStudio", true).await?;

    let (asset_id, _slug, submission_id, receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Web Issuance Docx Page"), json!({ "x": "GO" })).await;
    let issue_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Web Issuance Docx",
            "asset_id": asset_id,
            "blocks": [{ "type": "paragraph", "body": "Halo {{x}}" }]
        }),
    )
    .await;
    let issue_template_id = issue_template["template"]["id"].as_str().expect("id").to_owned();
    let issue_url = format!("/responses/{asset_id}/{submission_id}/documents");
    let expected_name = document_docx::docx_issue_file_name("Web Issuance Docx", &receipt_number);

    app.post(&issue_url)
        .json(json!({
            "template_id": issue_template_id,
            "format": "docx",
            "record_issuance": false
        }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post(&issue_url)
        .acting_as(&responses_only)
        .header("accept", "application/json")
        .json(json!({
            "template_id": issue_template_id,
            "format": "docx",
            "record_issuance": false
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let editor_preview = app
        .post(&issue_url)
        .acting_as(&editor)
        .json(json!({
            "template_id": issue_template_id,
            "format": "docx",
            "record_issuance": false
        }))
        .await;
    assert_docx_download(&editor_preview, &expected_name);
    editor_preview.assert_header_missing("x-document-record-id");
    app.assert_database_count("issued_documents", 0).await;

    app.post(&issue_url)
        .acting_as(&editor)
        .json(json!({
            "template_id": issue_template_id,
            "format": "print",
            "record_issuance": false
        }))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/json")
        .assert_json_path("rendered_blocks.0.body", "Halo GO")
        .assert_json_missing_path("record");

    let recorded = app
        .post(&issue_url)
        .acting_as(&admin)
        .json(json!({
            "template_id": issue_template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "WEB-DOCX-1"
        }))
        .await;
    assert_docx_download(&recorded, &expected_name);
    recorded.assert_header_present("x-document-record-id");
    let recorded_doc = docx_document_xml_from_response(&recorded);
    assert!(recorded_doc.contains("Halo GO"));
    app.assert_database_count("issued_documents", 1).await;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let issuance_lib = std::fs::read_to_string(root.join("resources/js/lib/documentIssuance.ts"))
        .expect("documentIssuance library exists");
    for marker in [
        "parseContentDispositionFilename",
        "downloadBinaryResponse",
        "isJsonResponse",
        "parseErrorResponse",
        "X-Document-Record-Id",
    ] {
        assert!(issuance_lib.contains(marker), "documentIssuance.ts missing {marker}");
    }
    let issue_modal = std::fs::read_to_string(root.join("resources/js/components/documents/DocumentIssueModal.tsx"))
        .expect("DocumentIssueModal exists");
    for marker in [
        "value: 'print'",
        "value: 'docx'",
        "Pratinjau Word",
        "Terbitkan & Unduh Word",
        "Word (.docx)",
    ] {
        assert!(issue_modal.contains(marker), "DocumentIssueModal.tsx missing {marker}");
    }
    let editor_component =
        std::fs::read_to_string(root.join("resources/js/components/documents/DocumentTemplateEditor.tsx"))
            .expect("DocumentTemplateEditor exists");
    for marker in ["/documents/preview-docx", "Pratinjau Word", "document_preview.docx"] {
        assert!(
            editor_component.contains(marker),
            "DocumentTemplateEditor.tsx missing {marker}"
        );
    }

    Ok(())
}

mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::document_docx;
use app::services::document_issuance::deterministic_issue_id;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    assert_docx_download, create_api_token, create_document_template_api, create_member, create_published_submission,
    create_role, demo_id, docx_document_xml_from_response, issue_document_request, reject_submission, seed_demo,
    update_document_settings_api,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

fn simple_page(title: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": title,
        "initial_draft": {
            "fields": [{ "id": "x", "type": "short", "label": "Kode" }]
        }
    })
}

async fn count_action(action: &str) -> laravel::Result<i64> {
    let count: Option<i64> = db::query!("SELECT COUNT(*) AS count FROM audit_events WHERE action = {action}")
        .scalar::<i64>()
        .await?;
    Ok(count.unwrap_or(0))
}

async fn total_audit_events() -> laravel::Result<i64> {
    let count: Option<i64> = db::query!("SELECT COUNT(*) AS count FROM audit_events")
        .scalar::<i64>()
        .await?;
    Ok(count.unwrap_or(0))
}

#[laravel::test]
async fn api_issue_docx_preview_downloads_binary_without_recording(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Docx Preview Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Surat Keterangan (Resmi)",
            "asset_id": asset_id,
            "blocks": [
                {
                    "type": "title_number",
                    "title": "Surat {{page_title}}",
                    "numberTemplate": "{{letter_number}}"
                },
                { "type": "paragraph", "body": "Halo {{x}} dari {{workspace_name}}" }
            ]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    app.travel_to(ts("2026-05-17T03:00:00Z"));

    let expected_name = document_docx::docx_issue_file_name("Surat Keterangan (Resmi)", &receipt_number);
    assert!(expected_name.starts_with("surat-keterangan-resmi-"));
    assert!(expected_name.ends_with(".docx"));
    assert!(
        expected_name.contains(&document_docx::sanitize_docx_filename_component(&receipt_number)),
        "issued file name must include the sanitized receipt"
    );
    let audit_before = total_audit_events().await?;

    let response = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "  DOCX  ",
            "record_issuance": false,
            "letter_number": " PREVIEW-1 ",
            "issue_city": "Bandung"
        }),
    )
    .await;
    assert_docx_download(&response, &expected_name);
    response.assert_header_missing("x-document-record-id");
    let document = docx_document_xml_from_response(&response);
    assert!(document.contains("SURAT DOCX PREVIEW PAGE"));
    assert!(document.contains("PREVIEW-1"));
    assert!(document.contains("Halo GO dari PSB FEB UI"));
    assert!(!document.contains("{{x}}"));

    app.assert_database_count("issued_documents", 0).await;
    assert_eq!(count_action("document_issued").await?, 0);
    assert_eq!(
        total_audit_events().await?,
        audit_before,
        "preview must not add audit events"
    );

    // Print issuance remains JSON.
    let print = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": false,
            "letter_number": "PREVIEW-PRINT"
        }),
    )
    .await;
    print
        .assert_ok()
        .assert_header_contains("content-type", "application/json")
        .assert_json_path("rendered_blocks.0.title", "Surat Docx Preview Page")
        .assert_json_path("rendered_blocks.1.body", "Halo GO dari PSB FEB UI")
        .assert_json_missing_path("record");
    app.assert_database_count("issued_documents", 0).await;

    Ok(())
}

#[laravel::test]
async fn api_issue_docx_records_document_history_audit_and_replays_idempotently(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Docx Replay Page",
        "initial_draft": {
            "fields": [
                { "id": "x", "type": "short", "label": "Kode" },
                { "id": "tpl", "type": "short", "label": "Template" }
            ]
        }
    });
    let (asset_id, _slug, submission_id, receipt_number, _receipt) =
        create_published_submission(&app, page_body, json!({ "x": "GO", "tpl": "{{workspace_name}}" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Berita Acara Resmi",
            "asset_id": asset_id,
            "blocks": [{
                "type": "paragraph",
                "body": "Nomor {{letter_number}} untuk {{x}} tpl {{tpl}} ws {{workspace_name}}"
            }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    app.travel_to(ts("2026-06-15T03:00:00Z"));

    let issue_key = "00000000-0000-4000-8000-0000000000a1";
    let expected_id = deterministic_issue_id(
        demo_id(DEMO_WORKSPACE_ID),
        demo_id(&asset_id),
        demo_id(&submission_id),
        demo_id(DEMO_ADMIN_ID),
        demo_id(issue_key),
    );
    let expected_name = document_docx::docx_issue_file_name("Berita Acara Resmi", &receipt_number);
    let body = json!({
        "template_id": template_id,
        "format": "docx",
        "record_issuance": true,
        "expected_settings_revision": 0,
        "issue_key": issue_key,
        "letter_number": "DOCX-REC-1",
        "issue_city": "Bandung",
        "signer_name": "Signer One",
        "signer_title": "Lead",
        "signer_nip": "NIP-1"
    });

    let first = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, body.clone()).await;
    assert_docx_download(&first, &expected_name);
    first.assert_header("x-document-record-id", &expected_id.to_string());
    let first_text = first.text();
    let document = docx_document_xml_from_response(&first);
    assert!(document.contains("Nomor DOCX-REC-1 untuk GO tpl {{workspace_name}} ws PSB FEB UI"));
    app.assert_database_count("issued_documents", 1).await;

    let record_uuid = expected_id;
    let stored_format: Option<String> = db::query!("SELECT format FROM issued_documents WHERE id = {record_uuid}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(stored_format.as_deref(), Some("docx"));
    let stored_letter: Option<String> =
        db::query!("SELECT letter_number FROM issued_documents WHERE id = {record_uuid}")
            .select_one_as::<String>()
            .await?;
    assert_eq!(stored_letter.as_deref(), Some("DOCX-REC-1"));
    let metadata_text: Option<String> =
        db::query!("SELECT metadata::text AS metadata FROM issued_documents WHERE id = {record_uuid}")
            .select_one_as::<String>()
            .await?;
    let metadata: Value = serde_json::from_str(&metadata_text.expect("stored metadata")).expect("metadata json");
    assert_eq!(metadata["document_settings_revision"], 0);
    assert_eq!(metadata["page_size"], "A4");
    assert_eq!(metadata["matched_automatically"], false);
    assert_eq!(metadata["signature_image_confirmed"], false);
    let request_digest = metadata["request_sha256"].as_str().expect("request digest stored");
    let render_digest = metadata["render_sha256"].as_str().expect("render digest stored");
    assert_eq!(request_digest.len(), 64);
    assert_eq!(render_digest.len(), 64);
    assert!(request_digest.chars().all(|character| character.is_ascii_hexdigit()));
    assert!(render_digest.chars().all(|character| character.is_ascii_hexdigit()));

    assert_eq!(count_action("document_issued").await?, 1);
    let expected_id_text = expected_id.to_string();
    let audit_metadata: Option<String> = db::query!(
        "SELECT metadata::text AS metadata FROM audit_events
         WHERE action = 'document_issued' AND target_id = {expected_id_text}"
    )
    .select_one_as::<String>()
    .await?;
    let audit_metadata: Value = serde_json::from_str(&audit_metadata.expect("audit metadata")).expect("json");
    assert_eq!(
        audit_metadata,
        json!({ "letter_number": "DOCX-REC-1", "format": "docx" })
    );

    let view = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/documents"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    view.assert_ok()
        .assert_json_count_at("issued_documents", 1)
        .assert_json_path("issued_documents.0.id", expected_id.to_string().as_str())
        .assert_json_path("issued_documents.0.format", "docx")
        .assert_json_path("issued_documents.0.letter_number", "DOCX-REC-1")
        .assert_json_path("issued_documents.0.metadata.page_size", "A4")
        .assert_json_missing_path("issued_documents.0.metadata.request_sha256")
        .assert_json_missing_path("issued_documents.0.metadata.render_sha256");
    let view_text = view.text();
    assert!(!view_text.contains("request_sha256"));
    assert!(!view_text.contains("render_sha256"));

    // Stable replay with the same issue key and inputs: same bytes and record, no new rows/audit.
    app.travel_to(ts("2026-06-16T03:00:00Z"));
    let replay = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, body.clone()).await;
    assert_docx_download(&replay, &expected_name);
    replay.assert_header("x-document-record-id", &expected_id.to_string());
    assert_eq!(replay.text(), first_text, "replay must return identical DOCX bytes");
    app.assert_database_count("issued_documents", 1).await;
    assert_eq!(count_action("document_issued").await?, 1);

    // Changed replay inputs are rejected.
    let mut changed = body.clone();
    changed["letter_number"] = json!("DOCX-REC-2");
    issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, changed)
        .await
        .assert_status(409)
        .assert_json_path("code", "ISSUANCE_INPUTS_CHANGED");
    app.assert_database_count("issued_documents", 1).await;
    assert_eq!(count_action("document_issued").await?, 1);

    // Manual letter number collisions are case-insensitive for DOCX as well.
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": " docx-rec-1 "
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "LETTER_NUMBER_IN_USE");
    app.assert_database_count("issued_documents", 1).await;

    // Same request and issue key with a changed template render is rejected.
    app.put(format!("/api/v1/document-templates/{template_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "name": "Berita Acara Resmi",
            "blocks": [{ "type": "paragraph", "body": "Diubah {{letter_number}}" }]
        }))
        .await
        .assert_ok();
    let replay_after_edit = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, body).await;
    replay_after_edit
        .assert_status(409)
        .assert_json_path("code", "ISSUANCE_INPUTS_CHANGED");
    app.assert_database_count("issued_documents", 1).await;
    assert_eq!(count_action("document_issued").await?, 1);

    Ok(())
}

#[laravel::test]
async fn api_issue_docx_enforces_permissions_formats_revision_and_docx_settings_gates(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, _slug, submission_id, receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Docx Gate Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Gate Template",
            "asset_id": asset_id,
            "blocks": [{ "type": "paragraph", "body": "Hi {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let issue_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");

    create_role(
        workspace_id,
        "docx_issue_responses",
        "Docx Issue Responses",
        &["responses"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "docx.issue.responses@nuralink.test",
        "Docx Issue Responses",
        "docx_issue_responses",
        &[prodi],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "docx-responses-token").await?;
    create_role(workspace_id, "docx_issue_approve", "Docx Issue Approve", &["approve"]).await?;
    let approve_only = create_member(
        workspace_id,
        "docx.issue.approve@nuralink.test",
        "Docx Issue Approve",
        "docx_issue_approve",
        &[prodi],
    )
    .await?;
    create_api_token(approve_only.user.id, workspace_id, "docx-approve-token").await?;

    for token in ["docx-responses-token", "docx-approve-token"] {
        issue_document_request(
            &app,
            token,
            &asset_id,
            &submission_id,
            json!({
                "template_id": template_id,
                "format": "docx",
                "record_issuance": false
            }),
        )
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    }
    issue_document_request(
        &app,
        "docx-responses-token",
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "NO-PERM-1"
        }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    for path in [
        format!("/api/v1/assets/not-a-uuid/submissions/{submission_id}/documents"),
        format!("/api/v1/assets/{asset_id}/submissions/not-a-uuid/documents"),
    ] {
        app.post(&path)
            .token(DEMO_API_TOKEN)
            .json(json!({ "format": "docx", "record_issuance": false, "template_id": template_id }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_ID");
    }
    app.post(&issue_url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.post(&issue_url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    for format in ["pdf", "", "doc", "word"] {
        issue_document_request(
            &app,
            DEMO_API_TOKEN,
            &asset_id,
            &submission_id,
            json!({
                "template_id": template_id,
                "format": format,
                "record_issuance": false
            }),
        )
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORMAT_DISABLED");
    }

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": false,
            "expected_settings_revision": 99
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "REVISION_CONFLICT");

    // Inline templates remain preview-only for every format including DOCX.
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "format": "docx",
            "record_issuance": true,
            "letter_number": "INLINE-1",
            "template": { "name": "Inline Docx", "blocks": [{ "type": "paragraph", "body": "Hi" }] }
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");

    let expected_name = document_docx::docx_issue_file_name("Gate Template", &receipt_number);
    let settings = update_document_settings_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "allow_docx_export": false, "allow_docx_preview_when_disabled": false }),
    )
    .await;
    assert_eq!(settings["allow_docx_export"], false);
    assert_eq!(settings["allow_docx_preview_when_disabled"], false);
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "GATE-1"
        }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORMAT_DISABLED");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": false
        }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORMAT_DISABLED");
    app.assert_database_count("issued_documents", 0).await;

    let settings = update_document_settings_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "allow_docx_export": false, "allow_docx_preview_when_disabled": true }),
    )
    .await;
    assert_eq!(settings["allow_docx_export"], false);
    assert_eq!(settings["allow_docx_preview_when_disabled"], true);
    let preview = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": false
        }),
    )
    .await;
    assert_docx_download(&preview, &expected_name);
    preview.assert_header_missing("x-document-record-id");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "GATE-2"
        }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORMAT_DISABLED");
    app.assert_database_count("issued_documents", 0).await;

    update_document_settings_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "allow_docx_export": true, "allow_docx_preview_when_disabled": false }),
    )
    .await;
    let recorded = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "GATE-3"
        }),
    )
    .await;
    assert_docx_download(&recorded, &expected_name);
    recorded.assert_header_present("x-document-record-id");
    app.assert_database_count("issued_documents", 1).await;

    Ok(())
}

#[laravel::test]
async fn api_issue_docx_blocked_submissions_follow_priority(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Blocked Docx Page",
        "initial_draft": {
            "fields": [{ "id": "x", "type": "short", "label": "Kode" }],
            "settings": { "approval": true }
        }
    });
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, page_body, json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Blocked Docx Template",
            "asset_id": asset_id,
            "blocks": [{ "type": "paragraph", "body": "Hi {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    update_document_settings_api(&app, DEMO_API_TOKEN, json!({ "require_approved_before_issue": true })).await;

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": false
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "APPROVAL_REQUIRED");

    reject_submission(&app, DEMO_API_TOKEN, &asset_id, &submission_id, "Tidak lengkap").await;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "BLOCK-1"
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "SUBMISSION_REJECTED");

    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");
    db::query!("UPDATE submissions SET anonymized_at = now() WHERE id = {submission_uuid}")
        .update()
        .await?;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": false
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "SUBMISSION_ANONYMIZED");
    app.assert_database_count("issued_documents", 0).await;

    Ok(())
}

#[laravel::test]
async fn api_issue_docx_renders_auto_number_signature_verified_rows_conditions_and_masking(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "docx-render-editor-token").await?;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Rendering Docx Page",
        "initial_draft": {
            "fields": [
                { "id": "x", "type": "short", "label": "Kode" },
                { "id": "s", "type": "short", "label": "Rahasia", "sensitive": true },
                { "id": "p", "type": "pin", "label": "PIN" },
                { "id": "tpl", "type": "short", "label": "Template" }
            ]
        }
    });
    let (asset_id, _slug, submission_id, receipt_number, _receipt) = create_published_submission(
        &app,
        page_body,
        json!({ "x": "GO", "s": "Secret Value", "p": "1234", "tpl": "{{workspace_name}}" }),
    )
    .await;
    let image_id = "01900000-0000-7000-8000-0000000000d2";
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Rendering Docx",
            "asset_id": asset_id,
            "default_number_pattern": "{seq}/DOCX/{roman_month}/{year}",
            "blocks": [
                {
                    "type": "title_number",
                    "title": "Surat {{page_title}}",
                    "numberTemplate": "{{letter_number}}"
                },
                {
                    "type": "paragraph",
                    "body": "Visible {{x}} / secret {{s}} / pin {{p}} / tpl {{tpl}} / ws {{workspace_name}}"
                },
                {
                    "type": "paragraph",
                    "body": "Hidden block",
                    "condition": { "fieldId": "x", "operator": "equals", "value": "NO" }
                },
                {
                    "type": "field_table",
                    "rows": [
                        {
                            "label": "Kode",
                            "valueTemplate": "{{field:x}}",
                            "condition": { "fieldId": "x", "operator": "equals", "value": "GO" }
                        },
                        { "label": "Rahasia", "valueTemplate": "{{s}}" },
                        {
                            "label": "Hidden Row",
                            "valueTemplate": "{{x}}",
                            "condition": { "fieldId": "x", "operator": "equals", "value": "NO" }
                        }
                    ]
                },
                {
                    "type": "grid_table",
                    "columns": ["Nama", "Kode"],
                    "cells": [],
                    "use_verified_rows": true
                },
                {
                    "type": "signature",
                    "layout": "right",
                    "roleTitle": "Head",
                    "signerName": "Fallback Name",
                    "signerNip": "NIP-1",
                    "signatureImageAssetId": image_id
                },
                { "type": "tembusan", "items": ["{{x}}", "{{s}}"] },
                { "type": "paragraph", "body": "Lampiran", "start_new_page": true }
            ]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let missing_signer = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Missing Signer Docx",
            "asset_id": asset_id,
            "blocks": [{ "type": "signature", "layout": "right" }]
        }),
    )
    .await;
    let missing_signer_id = missing_signer["template"]["id"].as_str().expect("id").to_owned();
    app.travel_to(ts("2026-12-17T05:00:00Z"));

    // Verified rows are still required and validated for DOCX recordings.
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "ERR-ROWS"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "ERR-WIDTH",
            "verified_rows": [["only-one"]],
            "confirm_signature_image": true,
            "signer_name": "Dr. Signer",
            "signer_title": "Dean"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");

    // Signer presence and signature image confirmation remain enforced.
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": missing_signer_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "ERR-SIGNER"
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "SIGNER_REQUIRED");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "letter_number": "ERR-CONFIRM",
            "verified_rows": [["Alice", "A1"]],
            "signer_name": "Dr. Signer",
            "signer_title": "Dean",
            "confirm_signature_image": false
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "SIGNATURE_CONFIRM_REQUIRED");
    app.assert_database_count("issued_documents", 0).await;

    let expected_name = document_docx::docx_issue_file_name("Rendering Docx", &receipt_number);
    let recorded = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": true,
            "auto_letter_number": true,
            "verified_rows": [["  Alice  ", " A1 "], ["Bob", "B2"]],
            "confirm_signature_image": true,
            "signer_name": "Dr. Signer",
            "signer_title": "Dean",
            "signer_nip": "1"
        }),
    )
    .await;
    assert_docx_download(&recorded, &expected_name);
    recorded.assert_header_present("x-document-record-id");
    let document = docx_document_xml_from_response(&recorded);
    assert!(document.contains("SURAT RENDERING DOCX PAGE"));
    assert!(document.contains("001/DOCX/XII/2026"));
    assert!(document.contains("Visible GO / secret Secret Value / pin \u{2022}\u{2022}\u{2022}\u{2022} / tpl {{workspace_name}} / ws PSB FEB UI"));
    assert!(!document.contains("Hidden block"));
    assert!(document.contains("Kode"));
    assert!(document.contains("Rahasia"));
    assert!(!document.contains("Hidden Row"));
    assert!(document.contains("Alice"));
    assert!(document.contains("A1"));
    assert!(document.contains("Bob"));
    assert!(document.contains("B2"));
    assert!(document.contains("Dean"));
    assert!(document.contains("Dr. Signer"));
    assert!(document.contains("NIP. 1"));
    assert!(!document.contains("Fallback Name"));
    assert!(document.contains("1. GO"));
    assert!(document.contains("2. Secret Value"));
    assert!(document.contains("<w:br w:type=\"page\"/>"));
    let break_pos = document.find("<w:br w:type=\"page\"/>").expect("page break present");
    let attachment_pos = document.find("Lampiran").expect("attachment paragraph present");
    assert!(break_pos < attachment_pos);
    app.assert_database_count("issued_documents", 1).await;

    // Editor preview without sensitive permission masks sensitive fields and PIN values.
    let preview = issue_document_request(
        &app,
        "docx-render-editor-token",
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "docx",
            "record_issuance": false,
            "letter_number": "EDIT-1",
            "verified_rows": [["Carol", "C3"]],
            "signer_name": "Dr. Signer",
            "signer_title": "Dean",
            "signer_nip": "1"
        }),
    )
    .await;
    assert_docx_download(&preview, &expected_name);
    preview.assert_header_missing("x-document-record-id");
    let preview_doc = docx_document_xml_from_response(&preview);
    assert!(!preview_doc.contains("Secret Value"));
    assert!(preview_doc.contains("\u{2022}\u{2022}\u{2022}\u{2022}"));
    assert!(preview_doc.contains("Visible GO"));
    assert!(preview_doc.contains("tpl {{workspace_name}}"));
    assert!(preview_doc.contains("PSB FEB UI"));
    assert!(preview_doc.contains("Carol"));
    assert!(preview_doc.contains("C3"));
    app.assert_database_count("issued_documents", 1).await;

    Ok(())
}

#[laravel::test]
async fn api_issue_docx_rate_limit_is_shared_with_print_and_recovers(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    // Pin the application clock so the 30-request burst cannot straddle a wall-clock minute boundary.
    app.travel_to(ts("2026-06-20T03:00:00Z"));
    let (asset_id, _slug, submission_id, receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Rate Limit Docx Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Rate Limit Docx Template",
            "asset_id": asset_id,
            "blocks": [{ "type": "paragraph", "body": "Hi {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let docx_body = json!({
        "template_id": template_id,
        "format": "docx",
        "record_issuance": false
    });
    let print_body = json!({
        "template_id": template_id,
        "format": "print",
        "record_issuance": false
    });

    app.freeze_time();
    for _ in 0..15 {
        issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, docx_body.clone())
            .await
            .assert_ok();
    }
    for _ in 0..15 {
        issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, print_body.clone())
            .await
            .assert_ok();
    }
    issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, docx_body.clone())
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");
    issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, print_body)
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.travel(std::time::Duration::from_secs(120));
    let recovered = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, docx_body).await;
    assert_docx_download(
        &recovered,
        &document_docx::docx_issue_file_name("Rate Limit Docx Template", &receipt_number),
    );
    app.assert_database_count("issued_documents", 0).await;

    Ok(())
}

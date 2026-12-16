mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::document_issuance::deterministic_issue_id;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_document_template_api, create_member, create_published_submission, create_role, demo_id,
    issue_document_request, reject_submission, seed_demo, submit_public_page, update_document_settings_api,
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

#[laravel::test]
async fn document_issue_checks_permissions_formats_bodies_and_inline_templates(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Issue Validation"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Validation Template", "asset_id": asset_id }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();

    create_role(
        workspace_id,
        "issuance_print_responses",
        "Issuance Print Responses",
        &["responses"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "issuance.print.responses@nuralink.test",
        "Issuance Print Responses",
        "issuance_print_responses",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "issuance-print-responses-token").await?;

    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/documents"
    ))
    .token("issuance-print-responses-token")
    .json(json!({
        "format": "print",
        "record_issuance": false,
        "template_id": template_id
    }))
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    for format in ["", "pdf"] {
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
    // DOCX is now a supported issuance format; preview returns a binary Word download.
    let docx_preview = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": " DOCX ",
            "record_issuance": false
        }),
    )
    .await;
    docx_preview
        .assert_ok()
        .assert_header(
            "content-type",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store")
        .assert_header_missing("x-document-record-id");
    assert!(docx_preview.text().as_bytes().starts_with(&[0x50, 0x4b, 0x03, 0x04]));
    app.assert_database_count("issued_documents", 0).await;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": template_id, "record_issuance": false }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORMAT_DISABLED");

    // Fixture DOCUMENT-ISSUANCE-005: inline recording is rejected before format gating.
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template": { "name": "Sample" },
            "format": "docx",
            "record_issuance": true,
            "letter_number": "A-2"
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
            "template": { "name": "Sample" },
            "format": "print",
            "record_issuance": true,
            "letter_number": "A-2"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");

    let issue_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");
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
    let oversized = "x".repeat(512 * 1024 + 1);
    app.post(&issue_url)
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(oversized)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": template_id, "format": "PRINT" }),
    )
    .await
    .assert_ok()
    .assert_json_missing_path("record");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": template_id, "format": "  print  " }),
    )
    .await
    .assert_ok()
    .assert_json_missing_path("record");

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "expected_settings_revision": 5
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "REVISION_CONFLICT");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "expected_settings_revision": 0
        }),
    )
    .await
    .assert_ok();

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "format": "print",
            "record_issuance": false,
            "template": {
                "name": "Inline Sample",
                "blocks": [{ "type": "paragraph", "body": "Hi {{x}}" }]
            }
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.name", "Inline Sample")
    .assert_json_path("rendered_blocks.0.body", "Hi GO")
    .assert_json_missing_path("record");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "format": "print",
            "record_issuance": false,
            "template": {
                "name": "Bad Inline",
                "blocks": [{ "type": "bogus" }]
            }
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
            "format": "print",
            "record_issuance": false,
            "template": {
                "name": "Bad Required Inline",
                "required_fields": ["missing"]
            }
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");
    app.assert_database_count("issued_documents", 0).await;

    Ok(())
}

#[laravel::test]
async fn document_issue_blocked_submissions_return_conflict_codes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Blocked Issue Page",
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
        json!({ "name": "Blocked Issue Template", "asset_id": asset_id }),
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
            "format": "print",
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
            "format": "print",
            "record_issuance": true,
            "letter_number": "R-1"
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "SUBMISSION_REJECTED");

    let submission_uuid = Uuid::parse_str(&submission_id).expect("uuid");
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
            "format": "print",
            "record_issuance": true,
            "letter_number": "R-2"
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "SUBMISSION_ANONYMIZED");

    let (plain_asset, _plain_slug, plain_submission, _plain_receipt_number, _plain_receipt) =
        create_published_submission(&app, simple_page("Plain Approval Page"), json!({ "x": "GO" })).await;
    let plain_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Plain Template", "asset_id": plain_asset }),
    )
    .await;
    let plain_template_id = plain_template["template"]["id"]
        .as_str()
        .expect("template id")
        .to_owned();
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &plain_asset,
        &plain_submission,
        json!({
            "template_id": plain_template_id,
            "format": "print",
            "record_issuance": false
        }),
    )
    .await
    .assert_ok()
    .assert_json_missing_path("record");
    app.assert_database_count("issued_documents", 0).await;

    Ok(())
}

#[laravel::test]
async fn document_issue_resolves_templates_recommendation_and_matched_auto(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Template Resolution Page",
        "initial_draft": {
            "fields": [{ "id": "x", "type": "short", "label": "Kode" }]
        }
    });
    let (asset_id, slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, page_body, json!({ "x": "GO" })).await;
    let default_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Default Resolution",
            "asset_id": asset_id,
            "is_default": true,
            "priority": 1
        }),
    )
    .await;
    let match_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Match Resolution",
            "asset_id": asset_id,
            "priority": 5,
            "match_rule": { "fieldId": "x", "operator": "equals", "value": "GO" }
        }),
    )
    .await;
    let inactive_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Inactive Resolution", "asset_id": asset_id, "is_active": false }),
    )
    .await;
    let supporting_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Supporting Resolution", "asset_id": asset_id, "purpose": "supporting" }),
    )
    .await;
    let other_page =
        create_published_submission(&app, simple_page("Other Resolution Page"), json!({ "x": "GO" })).await;
    let other_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Other Page Resolution", "asset_id": other_page.0 }),
    )
    .await;
    let default_id = default_template["template"]["id"]
        .as_str()
        .expect("default id")
        .to_owned();
    let match_id = match_template["template"]["id"].as_str().expect("match id").to_owned();
    let inactive_id = inactive_template["template"]["id"]
        .as_str()
        .expect("inactive id")
        .to_owned();
    let supporting_id = supporting_template["template"]["id"]
        .as_str()
        .expect("supporting id")
        .to_owned();
    let other_id = other_template["template"]["id"].as_str().expect("other id").to_owned();

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": match_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.id", match_id.as_str())
    .assert_json_path("matched_auto", true)
    .assert_json_missing_path("record");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": default_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.id", default_id.as_str())
    .assert_json_path("matched_auto", false);
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.id", match_id.as_str())
    .assert_json_path("matched_auto", true);

    for template_id in [
        inactive_id.clone(),
        supporting_id,
        other_id,
        laravel::str::uuid7().to_string(),
    ] {
        issue_document_request(
            &app,
            DEMO_API_TOKEN,
            &asset_id,
            &submission_id,
            json!({ "template_id": template_id, "format": "print", "record_issuance": false }),
        )
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    }

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": "00000000-0000-0000-0000-000000000000",
            "format": "print",
            "record_issuance": false
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.id", match_id.as_str());
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": default_id,
            "template": { "name": "Ignored Inline" },
            "format": "print",
            "record_issuance": false
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.name", "Default Resolution");

    let no_match_receipt = submit_public_page(&app, &slug, json!({ "x": "NO" })).await;
    let no_match_submission = no_match_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &no_match_submission,
        json!({ "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.id", default_id.as_str())
    .assert_json_path("matched_auto", false);
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &no_match_submission,
        json!({ "template_id": match_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("template.id", match_id.as_str())
    .assert_json_path("matched_auto", false);

    let (empty_asset, _empty_slug, empty_submission, _empty_receipt_number, _empty_receipt) =
        create_published_submission(&app, simple_page("No Template Issue"), json!({ "x": "GO" })).await;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &empty_asset,
        &empty_submission,
        json!({ "format": "print", "record_issuance": false }),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn document_issue_letter_number_rules_manual_duplicate_and_receipt_fallback(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Letter Number Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Letter Number Template", "asset_id": asset_id }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();

    for letter_number in ["", "   "] {
        issue_document_request(
            &app,
            DEMO_API_TOKEN,
            &asset_id,
            &submission_id,
            json!({
                "template_id": template_id,
                "format": "print",
                "record_issuance": true,
                "letter_number": letter_number
            }),
        )
        .await
        .assert_unprocessable()
        .assert_json_path("code", "LETTER_NUMBER_REQUIRED");
    }

    let issued = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "  A-1  "
        }),
    )
    .await;
    issued
        .assert_ok()
        .assert_json_path("settings_revision", 0)
        .assert_json_path("record.letter_number", "A-1")
        .assert_json_path("record.issue_city", "Jakarta")
        .assert_json_path("record.signer_name", "")
        .assert_json_path("record.signer_nip", "")
        .assert_json_path("record.signer_title", "")
        .assert_json_path("record.template_name", "Letter Number Template")
        .assert_json_path("record.format", "print")
        .assert_json_path("record.issued_by", DEMO_ADMIN_ID)
        .assert_json_path("record.issued_by_name", "Admin Nuralink")
        .assert_json_path_where("record.letter_date", |date: String| !date.is_empty())
        .assert_json_path_where("record.issued_at", |date: String| !date.is_empty())
        .assert_json_missing_path("record.metadata.request_sha256")
        .assert_json_missing_path("record.metadata.render_sha256");
    app.assert_database_count("issued_documents", 1).await;

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "  a-1  "
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "LETTER_NUMBER_IN_USE");
    app.assert_database_count("issued_documents", 1).await;

    update_document_settings_api(&app, DEMO_API_TOKEN, json!({ "require_letter_number": false })).await;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("settings_revision", 1)
    .assert_json_path("record.letter_number", receipt_number.as_str());
    app.assert_database_count("issued_documents", 2).await;

    Ok(())
}

#[laravel::test]
async fn document_issue_automatic_numbers_skip_collisions_and_exhaust_retry_budget(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Auto Number Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Auto Number Template",
            "asset_id": asset_id,
            "default_number_pattern": "{seq}/AUTO/{roman_month}/{year}"
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    app.travel_to(ts("2026-12-17T05:00:00Z"));

    let first = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "auto_letter_number": true
        }),
    )
    .await;
    first
        .assert_ok()
        .assert_json_path("record.letter_number", "001/AUTO/XII/2026")
        .assert_json_path("record.letter_date", "December 17, 2026");
    let first_id = Uuid::parse_str(first.json()["record"]["id"].as_str().expect("record id")).expect("uuid");
    let colliding_number = "002/AUTO/XII/2026";
    db::query!("UPDATE issued_documents SET letter_number = {colliding_number} WHERE id = {first_id}")
        .update()
        .await?;

    let second = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "auto_letter_number": true
        }),
    )
    .await;
    second
        .assert_ok()
        .assert_json_path("record.letter_number", "003/AUTO/XII/2026");
    app.assert_database_count("issued_documents", 2).await;

    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");
    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");
    let template_uuid = Some(Uuid::parse_str(&template_id).expect("template uuid"));
    let issued_by = Some(demo_id(DEMO_ADMIN_ID));
    let issued_by_name = "Admin Nuralink";
    let issued_at = ts("2026-12-17T05:00:00Z");
    let format_value = "print";
    let metadata_text = "{}";
    for seq in 8..=12 {
        let record_id = laravel::str::uuid7();
        let letter_number = format!("{seq:03}/AUTO/XII/2026");
        db::query!(
            "INSERT INTO issued_documents
             (id, workspace_id, asset_id, submission_id, document_template_id, template_name, letter_number,
              letter_date, issue_city, signer_name, signer_nip, signer_title, format, issued_by, issued_by_name,
              issued_at, metadata)
             VALUES ({record_id}, {workspace_id}, {asset_uuid}, {submission_uuid}, {template_uuid},
                     'Auto Number Template', {letter_number}, 'December 17, 2026', 'Jakarta', '', '', '',
                     {format_value}, {issued_by}, {issued_by_name}, {issued_at}, {metadata_text}::jsonb)"
        )
        .insert()
        .await?;
    }
    app.assert_database_count("issued_documents", 7).await;

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "auto_letter_number": true
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "LETTER_NUMBER_IN_USE");
    app.assert_database_count("issued_documents", 7).await;

    Ok(())
}

#[laravel::test]
async fn document_issue_signature_validation_overrides_hidden_blocks_and_required_fields(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "print-editor-token").await?;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Signer Page",
        "initial_draft": {
            "fields": [
                { "id": "x", "type": "short", "label": "Kode" },
                { "id": "s", "type": "short", "label": "Rahasia", "sensitive": true },
                { "id": "opt", "type": "short", "label": "Opsional" }
            ]
        }
    });
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, page_body, json!({ "x": "GO", "s": "Secret" })).await;
    let image_id = "01900000-0000-7000-8000-0000000000d1";

    let missing_signer = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Missing Signer",
            "asset_id": asset_id,
            "blocks": [{ "type": "signature", "layout": "right" }]
        }),
    )
    .await;
    let image_signer = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Image Signer",
            "asset_id": asset_id,
            "blocks": [{
                "type": "signature",
                "layout": "right",
                "roleTitle": "Head",
                "signerName": "Fallback Name",
                "signerNip": "NIP-1",
                "signatureImageAssetId": image_id
            }]
        }),
    )
    .await;
    let hidden_signer = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Hidden Signer",
            "asset_id": asset_id,
            "blocks": [{
                "type": "signature",
                "layout": "right",
                "signatureImageAssetId": image_id,
                "condition": { "fieldId": "x", "operator": "equals", "value": "NO" }
            }]
        }),
    )
    .await;
    let required_sensitive = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Required Sensitive",
            "asset_id": asset_id,
            "required_fields": ["s"]
        }),
    )
    .await;
    let required_optional = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Required Optional",
            "asset_id": asset_id,
            "required_fields": ["opt"]
        }),
    )
    .await;
    let missing_id = missing_signer["template"]["id"].as_str().expect("id").to_owned();
    let image_id_template = image_signer["template"]["id"].as_str().expect("id").to_owned();
    let hidden_id = hidden_signer["template"]["id"].as_str().expect("id").to_owned();
    let required_sensitive_id = required_sensitive["template"]["id"].as_str().expect("id").to_owned();
    let required_optional_id = required_optional["template"]["id"].as_str().expect("id").to_owned();

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": missing_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-1"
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
            "template_id": missing_id,
            "format": "print",
            "record_issuance": false
        }),
    )
    .await
    .assert_ok()
    .assert_json_missing_path("record");

    // Fixture DOCUMENT-ISSUANCE-004: active signature image requires confirmation.
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": image_id_template,
            "format": "print",
            "record_issuance": true,
            "letter_number": "A-1",
            "signer_title": "Lead",
            "signer_name": "Sample",
            "confirm_signature_image": false
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "SIGNATURE_CONFIRM_REQUIRED");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": image_id_template,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-2"
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "SIGNATURE_CONFIRM_REQUIRED");

    let fallback = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": image_id_template,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-3",
            "confirm_signature_image": true
        }),
    )
    .await;
    fallback
        .assert_ok()
        .assert_json_path("record.signer_name", "Fallback Name")
        .assert_json_path("record.signer_title", "Head")
        .assert_json_path("record.signer_nip", "NIP-1")
        .assert_json_path("record.metadata.signature_image_confirmed", true);
    app.assert_database_count("issued_documents", 1).await;

    let overridden = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": image_id_template,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-4",
            "confirm_signature_image": true,
            "signer_name": "Override Name",
            "signer_title": "Lead",
            "signer_nip": "NIP-2"
        }),
    )
    .await;
    overridden.assert_ok();
    let overridden_json = overridden.json();
    assert_eq!(overridden_json["record"]["signer_name"], "Override Name");
    assert_eq!(overridden_json["record"]["signer_title"], "Lead");
    assert_eq!(overridden_json["record"]["signer_nip"], "NIP-2");
    assert_eq!(overridden_json["rendered_blocks"][0]["signer_name"], "Override Name");
    assert_eq!(overridden_json["rendered_blocks"][0]["role_title"], "Lead");
    assert_eq!(overridden_json["rendered_blocks"][0]["signer_nip"], "NIP-2");
    assert_eq!(overridden_json["variables"]["signer_name"], "Override Name");
    assert_eq!(overridden_json["variables"]["signer_title"], "Lead");
    assert_eq!(overridden_json["variables"]["signer_nip"], "NIP-2");
    app.assert_database_count("issued_documents", 2).await;

    let hidden = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": hidden_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-5"
        }),
    )
    .await;
    hidden
        .assert_ok()
        .assert_json_path("record.signer_name", "")
        .assert_json_path("record.signer_title", "")
        .assert_json_count_at("rendered_blocks", 0);
    app.assert_database_count("issued_documents", 3).await;

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": required_sensitive_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-6"
        }),
    )
    .await
    .assert_ok();
    app.assert_database_count("issued_documents", 4).await;
    issue_document_request(
        &app,
        "print-editor-token",
        &asset_id,
        &submission_id,
        json!({
            "template_id": required_sensitive_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-7"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");
    app.assert_database_count("issued_documents", 4).await;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": required_optional_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "S-8"
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");
    app.assert_database_count("issued_documents", 4).await;

    Ok(())
}

#[laravel::test]
async fn document_issue_verified_rows_validation_trimming_and_rendering(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Verified Rows Page"), json!({ "x": "GO" })).await;
    let grid_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Verified Grid",
            "asset_id": asset_id,
            "blocks": [
                {
                    "type": "grid_table",
                    "columns": ["Nama", "Kode"],
                    "cells": [["TEMPLATE", "T"]],
                    "use_verified_rows": true
                },
                { "type": "paragraph", "body": "Primary {{verified_row:0:1}}" }
            ]
        }),
    )
    .await;
    let plain_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Unverified Grid",
            "asset_id": asset_id,
            "blocks": [{
                "type": "grid_table",
                "columns": ["A", "B"],
                "cells": [["1", "2"]],
                "use_verified_rows": false
            }]
        }),
    )
    .await;
    let hidden_grid_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Hidden Grid",
            "asset_id": asset_id,
            "blocks": [{
                "type": "grid_table",
                "columns": ["A", "B"],
                "cells": [],
                "use_verified_rows": true,
                "condition": { "fieldId": "x", "operator": "equals", "value": "NO" }
            }]
        }),
    )
    .await;
    let grid_id = grid_template["template"]["id"].as_str().expect("grid id").to_owned();
    let plain_id = plain_template["template"]["id"].as_str().expect("plain id").to_owned();
    let hidden_id = hidden_grid_template["template"]["id"]
        .as_str()
        .expect("hidden id")
        .to_owned();

    let preview_without = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": grid_id, "format": "print", "record_issuance": false }),
    )
    .await;
    preview_without
        .assert_ok()
        .assert_json_path("rendered_blocks.0.cells", json!([["TEMPLATE", "T"]]))
        .assert_json_missing_path("variables.verified_row:0:0");

    let preview_with = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": grid_id,
            "format": "print",
            "record_issuance": false,
            "verified_rows": [["  Alice  ", " A1 "], ["Bob", "B2"]]
        }),
    )
    .await;
    let preview_json = preview_with.json();
    assert_eq!(
        preview_json["rendered_blocks"][0]["cells"],
        json!([["Alice", "A1"], ["Bob", "B2"]])
    );
    assert_eq!(preview_json["rendered_blocks"][1]["body"], "Primary A1");
    assert_eq!(preview_json["variables"]["verified_row:0:0"], "Alice");
    assert_eq!(preview_json["variables"]["verified_row:0:1"], "A1");
    assert_eq!(preview_json["variables"]["verified_row:1:1"], "B2");
    assert_eq!(
        preview_json["template"]["blocks"][0]["cells"],
        json!([["TEMPLATE", "T"]])
    );

    for (letter_number, verified_rows) in [
        ("V-1", Value::Null),
        ("V-2", json!([["only-one"]])),
        ("V-3", json!([["a", "b", "c"]])),
        ("V-4", json!([["x".repeat(501), "b"]])),
        (
            "V-5",
            json!(
                (0..101)
                    .map(|_| vec!["a".to_owned(), "b".to_owned()])
                    .collect::<Vec<_>>()
            ),
        ),
        ("V-6", json!([])),
    ] {
        let mut body = json!({
            "template_id": grid_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": letter_number
        });
        if !verified_rows.is_null() {
            body["verified_rows"] = verified_rows;
        }
        issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT");
    }

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": plain_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "V-7",
            "verified_rows": [["a", "b"]]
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
            "template_id": hidden_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "V-8",
            "verified_rows": [["a", "b"]]
        }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_INPUT");
    app.assert_database_count("issued_documents", 0).await;

    let recorded = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": grid_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "V-9",
            "verified_rows": [["  Alice  ", " A1 "]]
        }),
    )
    .await;
    let recorded_json = recorded.json();
    assert_eq!(recorded_json["record"]["letter_number"], "V-9");
    assert_eq!(recorded_json["rendered_blocks"][0]["cells"], json!([["Alice", "A1"]]));
    assert_eq!(recorded_json["rendered_blocks"][1]["body"], "Primary A1");
    assert_eq!(recorded_json["variables"]["verified_row:0:0"], "Alice");
    assert_eq!(recorded_json["variables"]["verified_row:0:1"], "A1");
    app.assert_database_count("issued_documents", 1).await;

    Ok(())
}

#[laravel::test]
async fn document_issue_renders_blocks_variables_conditions_masking_and_footer(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "render-editor-token").await?;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Rendering Page",
        "initial_draft": {
            "fields": [
                { "id": "x", "type": "short", "label": "Kode" },
                { "id": "s", "type": "short", "label": "Rahasia", "sensitive": true },
                { "id": "p", "type": "pin", "label": "PIN" },
                { "id": "h", "type": "heading", "label": "Bagian" },
                { "id": "m", "type": "markdown", "label": "Catatan" },
                { "id": "b", "type": "break", "label": "" },
                { "id": "tpl", "type": "short", "label": "Template" },
                { "id": "n", "type": "number", "label": "Jumlah" },
                { "id": "d", "type": "date", "label": "Tanggal" }
            ]
        }
    });
    let (asset_id, _slug, submission_id, receipt_number, _receipt) = create_published_submission(
        &app,
        page_body,
        json!({
            "x": "GO",
            "s": "Secret Value",
            "p": "1234",
            "tpl": "{{workspace_name}}",
            "n": "42.5",
            "d": "2026-05-17"
        }),
    )
    .await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Rendering Template",
            "asset_id": asset_id,
            "blocks": [
                {
                    "type": "title_number",
                    "title": "Surat {{page_title}}",
                    "numberTemplate": "{{letter_number}}"
                },
                {
                    "type": "letter_meta",
                    "subject": "Untuk {{project_name}}",
                    "recipientBlock": "Kota {{issue_city}}"
                },
                {
                    "type": "paragraph",
                    "body": "Hi {{field:x}} / {{x}} / tpl {{tpl}} / missing {{nope}} / single {x} / secret {{s}} / pin {{p}} / number {{n}} / date {{d}} / workspace {{workspace_name}} / receipt {{receipt_number}} / status {{status}} / review {{review_status}} / submitted {{submitted_at}} / signer {{signer_name}} / nip {{signer_nip}} / title {{signer_title}} / letter {{letter_number}}"
                },
                {
                    "type": "paragraph",
                    "body": "Visible {{x}}",
                    "condition": { "fieldId": "x", "operator": "equals", "value": "GO" }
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
                            "id": "r1",
                            "label": "Kode",
                            "valueTemplate": "{{field:x}}",
                            "condition": { "fieldId": "x", "operator": "equals", "value": "GO" }
                        },
                        {
                            "id": "r2",
                            "label": "Rahasia",
                            "valueTemplate": "{{s}}"
                        },
                        {
                            "id": "r3",
                            "label": "Hidden Row",
                            "valueTemplate": "{{x}}",
                            "condition": { "fieldId": "x", "operator": "equals", "value": "NO" }
                        }
                    ]
                },
                {
                    "type": "signature",
                    "layout": "right",
                    "roleTitle": "Head",
                    "signerName": "Default Signer",
                    "signerNip": "NIP9"
                },
                {
                    "type": "tembusan",
                    "items": ["{{x}}", "{{s}}"]
                }
            ]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    app.travel_to(ts("2026-12-17T05:00:00Z"));

    let preview = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": false,
            "letter_number": "L-1",
            "signer_name": "Dr. Signer",
            "signer_title": "Dean",
            "signer_nip": "NIP-1"
        }),
    )
    .await;
    let mask = "\u{2022}\u{2022}\u{2022}\u{2022}";
    preview
        .assert_ok()
        .assert_json_path("settings_revision", 0)
        .assert_json_path("matched_auto", false)
        .assert_json_missing_path("record")
        .assert_json_path("variables.receipt_number", receipt_number.as_str())
        .assert_json_path("variables.review_status", "pending")
        .assert_json_path("variables.status", "pending")
        .assert_json_path("variables.page_title", "Rendering Page")
        .assert_json_path("variables.form_title", "Rendering Page")
        .assert_json_path("variables.project_name", "Program Studi")
        .assert_json_path("variables.workspace_name", "PSB FEB UI")
        .assert_json_path("variables.letter_number", "L-1")
        .assert_json_path("variables.nomor_surat", "L-1")
        .assert_json_path("variables.letter_date", "December 17, 2026")
        .assert_json_path("variables.tanggal_surat", "December 17, 2026")
        .assert_json_path("variables.issue_city", "Jakarta")
        .assert_json_path("variables.kota_terbit", "Jakarta")
        .assert_json_path("variables.signer_name", "Dr. Signer")
        .assert_json_path("variables.signer_title", "Dean")
        .assert_json_path("variables.signer_nip", "NIP-1")
        .assert_json_path("variables.x", "GO")
        .assert_json_path("variables.field:x", "GO")
        .assert_json_path("variables.s", "Secret Value")
        .assert_json_path("variables.field:s", "Secret Value")
        .assert_json_path("variables.p", mask)
        .assert_json_path("variables.field:p", mask)
        .assert_json_path("variables.tpl", "{{workspace_name}}")
        .assert_json_path("variables.n", "42.5")
        .assert_json_path("variables.d", "2026-05-17")
        .assert_json_missing_path("variables.h")
        .assert_json_missing_path("variables.field:h")
        .assert_json_missing_path("variables.m")
        .assert_json_missing_path("variables.b")
        .assert_json_path("footer_text", format!("PSB FEB UI \u{00b7} Receipt {receipt_number}"));
    let preview_json = preview.json();
    let variables = preview_json["variables"].as_object().expect("variables");
    assert!(
        variables
            .get("submitted_at")
            .and_then(Value::as_str)
            .is_some_and(|value| !value.is_empty())
    );
    assert_eq!(variables.get("absent_never"), None);
    let blocks = preview_json["rendered_blocks"].as_array().expect("rendered blocks");
    assert_eq!(blocks.len(), 7);
    assert_eq!(blocks[0]["title"], "Surat Rendering Page");
    assert_eq!(blocks[0]["number_template"], "L-1");
    assert_eq!(blocks[1]["subject"], "Untuk Program Studi");
    assert_eq!(blocks[1]["recipient_block"], "Kota Jakarta");
    let expected_body = format!(
        "Hi GO / GO / tpl {{{{workspace_name}}}} / missing  / single {{x}} / secret Secret Value / pin {mask} / number 42.5 / date 2026-05-17 / workspace PSB FEB UI / receipt {receipt_number} / status pending / review pending / submitted {submitted_at} / signer Dr. Signer / nip NIP-1 / title Dean / letter L-1",
        submitted_at = variables["submitted_at"].as_str().expect("submitted_at")
    );
    assert_eq!(blocks[2]["body"], expected_body);
    assert_eq!(blocks[3]["body"], "Visible GO");
    let rows = blocks[4]["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["label"], "Kode");
    assert_eq!(rows[0]["value_template"], "GO");
    assert_eq!(rows[1]["label"], "Rahasia");
    assert_eq!(rows[1]["value_template"], "Secret Value");
    assert_eq!(blocks[5]["signer_name"], "Dr. Signer");
    assert_eq!(blocks[5]["role_title"], "Dean");
    assert_eq!(blocks[5]["signer_nip"], "NIP-1");
    assert_eq!(blocks[6]["items"], json!(["GO", "Secret Value"]));

    let template_blocks = preview_json["template"]["blocks"].as_array().expect("template blocks");
    assert_eq!(template_blocks.len(), 7);
    assert_eq!(template_blocks[0]["title"], "Surat {{page_title}}");
    assert!(
        template_blocks[2]["body"]
            .as_str()
            .expect("body")
            .contains("{{field:x}}")
    );
    assert_eq!(template_blocks[4]["rows"].as_array().expect("rows").len(), 2);
    assert_eq!(template_blocks[4]["rows"][0]["value_template"], "{{field:x}}");

    let editor_preview = issue_document_request(
        &app,
        "render-editor-token",
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": false,
            "letter_number": "L-2",
            "signer_name": "Dr. Signer",
            "signer_title": "Dean",
            "signer_nip": "NIP-1"
        }),
    )
    .await;
    editor_preview.assert_ok();
    let editor_json = editor_preview.json();
    assert_eq!(editor_json["variables"]["s"], mask);
    assert_eq!(editor_json["variables"]["field:s"], mask);
    assert_eq!(editor_json["variables"]["p"], mask);
    assert!(
        editor_json["rendered_blocks"][2]["body"]
            .as_str()
            .expect("body")
            .contains(&format!("secret {mask} / pin {mask}"))
    );
    assert_eq!(editor_json["rendered_blocks"][4]["rows"][1]["value_template"], mask);
    assert_eq!(editor_json["rendered_blocks"][6]["items"], json!(["GO", mask]));
    app.assert_database_count("issued_documents", 0).await;

    Ok(())
}

#[laravel::test]
async fn document_issue_defaults_date_locale_city_and_request_overrides(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Date Locale Page"), json!({ "x": "GO" })).await;
    let en_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "English Template", "asset_id": asset_id, "date_locale": "en" }),
    )
    .await;
    let id_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Indonesian Template", "asset_id": asset_id, "date_locale": "id" }),
    )
    .await;
    let en_id = en_template["template"]["id"].as_str().expect("en id").to_owned();
    let id_id = id_template["template"]["id"].as_str().expect("id id").to_owned();
    app.travel_to(ts("2026-12-17T18:30:00Z"));

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": en_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("variables.letter_date", "December 18, 2026")
    .assert_json_path("variables.issue_city", "Jakarta");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": id_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("variables.letter_date", "18 Desember 2026")
    .assert_json_path("variables.tanggal_surat", "18 Desember 2026");

    update_document_settings_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "default_date_locale": "id", "default_city": "Surabaya" }),
    )
    .await;
    let inherited_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Inherited Date Template", "asset_id": asset_id }),
    )
    .await;
    assert_eq!(inherited_template["template"]["date_locale"], "id");
    let inherited_id = inherited_template["template"]["id"].as_str().expect("id").to_owned();
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": inherited_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("variables.letter_date", "18 Desember 2026")
    .assert_json_path("variables.issue_city", "Surabaya");

    let inherited_uuid = Uuid::parse_str(&inherited_id).expect("uuid");
    db::query!("UPDATE document_templates SET date_locale = '' WHERE id = {inherited_uuid}")
        .update()
        .await?;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": inherited_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("variables.letter_date", "18 Desember 2026")
    .assert_json_path("variables.issue_city", "Surabaya");

    update_document_settings_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "default_date_locale": "en", "default_city": "Bandung" }),
    )
    .await;
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": inherited_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("variables.letter_date", "December 18, 2026")
    .assert_json_path("variables.issue_city", "Bandung");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": en_id,
            "format": "print",
            "record_issuance": false,
            "letter_date": " 2026-12-31 ",
            "issue_city": "  Depok  "
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("variables.letter_date", "2026-12-31")
    .assert_json_path("variables.issue_city", "Depok");

    Ok(())
}

#[laravel::test]
async fn document_issue_recording_replay_changed_inputs_and_render_digest(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Replay Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Replay Template",
            "asset_id": asset_id,
            "date_locale": "id",
            "default_number_pattern": "{seq}/DOC/{year}",
            "blocks": [{ "type": "paragraph", "body": "Hi {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let issue_key = "00000000-0000-4000-8000-000000000001";
    let first_body = json!({
        "template_id": template_id,
        "format": "print",
        "record_issuance": true,
        "expected_settings_revision": 0,
        "issue_key": issue_key,
        "auto_letter_number": true,
        "issue_city": "Bandung",
        "signer_name": "Signer One",
        "signer_title": "Lead",
        "signer_nip": "NIP-1"
    });
    app.travel_to(ts("2026-06-15T03:00:00Z"));
    let first = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, first_body.clone()).await;
    first
        .assert_ok()
        .assert_json_path("settings_revision", 0)
        .assert_json_path("matched_auto", false)
        .assert_json_path("record.letter_number", "001/DOC/2026")
        .assert_json_path("record.letter_date", "15 Juni 2026")
        .assert_json_path("record.issue_city", "Bandung")
        .assert_json_path("record.signer_name", "Signer One")
        .assert_json_path("record.signer_title", "Lead")
        .assert_json_path("record.signer_nip", "NIP-1")
        .assert_json_path("record.template_name", "Replay Template")
        .assert_json_path("record.format", "print")
        .assert_json_path("record.issued_by", DEMO_ADMIN_ID)
        .assert_json_path("record.issued_by_name", "Admin Nuralink")
        .assert_json_missing_path("record.metadata.request_sha256")
        .assert_json_missing_path("record.metadata.render_sha256");
    let first_json = first.json();
    let expected_id = deterministic_issue_id(
        demo_id(DEMO_WORKSPACE_ID),
        demo_id(&asset_id),
        demo_id(&submission_id),
        demo_id(DEMO_ADMIN_ID),
        demo_id(issue_key),
    );
    assert_eq!(first_json["record"]["id"], expected_id.to_string());
    let issued_at = first_json["record"]["issued_at"]
        .as_str()
        .expect("issued at")
        .parse::<Timestamp>()
        .expect("timestamp");
    assert_eq!(issued_at, ts("2026-06-15T03:00:00Z"));
    app.assert_database_count("issued_documents", 1).await;
    let record_id = Uuid::parse_str(first_json["record"]["id"].as_str().expect("id")).expect("uuid");
    let stored_metadata: Option<String> =
        db::query!("SELECT metadata::text AS metadata FROM issued_documents WHERE id = {record_id}")
            .select_one_as::<String>()
            .await?;
    let stored_metadata: Value = serde_json::from_str(&stored_metadata.expect("metadata")).expect("metadata json");
    assert!(stored_metadata["request_sha256"].is_string());
    assert!(stored_metadata["render_sha256"].is_string());

    app.travel_to(ts("2026-06-15T04:00:00Z"));
    let second = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "auto_letter_number": true,
            "issue_city": "Surabaya",
            "signer_name": "Signer Two",
            "signer_title": "Other",
            "signer_nip": "NIP-2"
        }),
    )
    .await;
    second
        .assert_ok()
        .assert_json_path("record.letter_number", "002/DOC/2026");
    app.assert_database_count("issued_documents", 2).await;

    app.travel_to(ts("2026-06-16T03:00:00Z"));
    let replay_body = json!({
        "templateId": template_id,
        "format": "print",
        "recordIssuance": true,
        "expectedSettingsRevision": 0,
        "issueKey": issue_key,
        "autoLetterNumber": true,
        "issueCity": "Bandung",
        "signerName": "Signer One",
        "signerTitle": "Lead",
        "signerNip": "NIP-1"
    });
    let replay = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, replay_body).await;
    replay
        .assert_ok()
        .assert_json_path("record.id", expected_id.to_string().as_str())
        .assert_json_path("record.letter_number", "001/DOC/2026")
        .assert_json_path("record.letter_date", "15 Juni 2026")
        .assert_json_path("record.issue_city", "Bandung")
        .assert_json_path("record.signer_name", "Signer One")
        .assert_json_missing_path("record.metadata.request_sha256")
        .assert_json_missing_path("record.metadata.render_sha256");
    app.assert_database_count("issued_documents", 2).await;

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "expected_settings_revision": 0,
            "issue_key": issue_key,
            "auto_letter_number": true,
            "issue_city": "Bandung",
            "signer_name": "Signer One",
            "signer_title": "Lead",
            "signer_nip": "NIP-1",
            "letter_number": "DIFFERENT"
        }),
    )
    .await
    .assert_status(409)
    .assert_json_path("code", "ISSUANCE_INPUTS_CHANGED");

    let updated = app
        .put(format!("/api/v1/document-templates/{template_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "name": "Replay Template",
            "date_locale": "id",
            "default_number_pattern": "{seq}/DOC/{year}",
            "blocks": [{ "type": "paragraph", "body": "Changed {{x}}" }]
        }))
        .await;
    updated.assert_ok().assert_json_path("template.revision", 2);
    issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, first_body)
        .await
        .assert_status(409)
        .assert_json_path("code", "ISSUANCE_INPUTS_CHANGED");
    app.assert_database_count("issued_documents", 2).await;

    let view = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/documents"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    view.assert_ok().assert_json_count_at("issued_documents", 2);
    assert!(!view.text().contains("request_sha256"));
    assert!(!view.text().contains("render_sha256"));
    let history = view.json()["issued_documents"].clone();
    assert_eq!(history[0]["letter_number"], "002/DOC/2026");
    assert_eq!(history[1]["letter_number"], "001/DOC/2026");

    Ok(())
}

#[laravel::test]
async fn document_issue_preview_omits_record_and_does_not_touch_history(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Preview Page"), json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Preview Template",
            "asset_id": asset_id,
            "blocks": [{ "type": "paragraph", "body": "Hello {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();

    let preview = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": false,
            "letter_number": "L-1"
        }),
    )
    .await;
    preview
        .assert_ok()
        .assert_json_missing_path("record")
        .assert_json_path("settings_revision", 0)
        .assert_json_path("template.id", template_id.as_str())
        .assert_json_path("matched_auto", false)
        .assert_json_path("rendered_blocks.0.body", "Hello GO")
        .assert_json_path("variables.x", "GO")
        .assert_json_path("variables.letter_number", "L-1")
        .assert_json_path("footer_text", format!("PSB FEB UI \u{00b7} Receipt {receipt_number}"));
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": template_id, "format": "print" }),
    )
    .await
    .assert_ok()
    .assert_json_missing_path("record")
    .assert_json_path("variables.letter_number", receipt_number.as_str());
    app.assert_database_count("issued_documents", 0).await;
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_count_at("issued_documents", 0);

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "L-1"
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("record.letter_number", "L-1");
    app.assert_database_count("issued_documents", 1).await;
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_count_at("issued_documents", 1)
    .assert_json_missing_path("issued_documents.0.metadata.request_sha256")
    .assert_json_missing_path("issued_documents.0.metadata.render_sha256");

    Ok(())
}

#[laravel::test]
async fn document_issue_conditions_omit_fields_marked_sensitive_in_current_draft(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, simple_page("Draft Sensitive Page"), json!({ "x": "GO" })).await;
    let match_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Draft Sensitive Match",
            "asset_id": asset_id,
            "priority": 1,
            "match_rule": { "fieldId": "x", "operator": "equals", "value": "GO" },
            "default_number_pattern": "{seq}/MATCH/{year}",
            "blocks": [{
                "type": "paragraph",
                "body": "Visible {{x}}",
                "condition": { "fieldId": "x", "operator": "equals", "value": "GO" }
            }]
        }),
    )
    .await;
    let default_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Draft Sensitive Default",
            "asset_id": asset_id,
            "is_default": true,
            "priority": 2,
            "default_number_pattern": "{seq}/DEF/{year}"
        }),
    )
    .await;
    let match_id = match_template["template"]["id"].as_str().expect("match id").to_owned();
    let default_id = default_template["template"]["id"]
        .as_str()
        .expect("default id")
        .to_owned();
    app.travel_to(ts("2026-12-17T05:00:00Z"));

    let view_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");
    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("recommended_template_id", match_id.as_str())
        .assert_json_path("matched_rule_summary", "x equals \"GO\"")
        .assert_json_path("suggested_letter_number", "001/MATCH/2026");
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": match_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("matched_auto", true)
    .assert_json_path("rendered_blocks.0.body", "Visible GO");

    let updated = app
        .put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "fields": [{ "id": "x", "type": "short", "label": "Kode", "sensitive": true }]
        }))
        .await;
    updated.assert_ok();

    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("recommended_template_id", default_id.as_str())
        .assert_json_missing_path("matched_rule_summary")
        .assert_json_path("suggested_letter_number", "001/DEF/2026")
        .assert_json_path("include_sensitive", true);
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "template_id": match_id, "format": "print", "record_issuance": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("matched_auto", false)
    .assert_json_count_at("rendered_blocks", 0)
    .assert_json_count_at("template.blocks", 0);

    Ok(())
}

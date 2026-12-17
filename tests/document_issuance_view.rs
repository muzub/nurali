mod support;

use std::collections::BTreeMap;

use app::dto::pages::{FieldDto, SubmissionAnswerDto};
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use app::services::document_issuance::{
    build_condition_answers, build_safe_condition_answers, deterministic_issue_id, format_document_date,
    format_field_answer, redacted_document_metadata,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    approve_submission, create_api_token, create_document_template_api, create_member, create_published_submission,
    create_role, create_workspace, demo_id, issue_document_request, reject_submission, seed_demo, set_feature_enabled,
    submit_public_page, update_document_settings_api,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

fn field(id: &str, field_type: &str, sensitive: bool) -> FieldDto {
    FieldDto {
        id: id.to_owned(),
        field_type: field_type.to_owned(),
        label: id.to_owned(),
        sensitive,
        ..Default::default()
    }
}

fn answer(id: &str, field_type: &str, value: Value, pin_protected: bool, sensitive: bool) -> SubmissionAnswerDto {
    SubmissionAnswerDto {
        field_id: id.to_owned(),
        field_type: field_type.to_owned(),
        label: id.to_owned(),
        value,
        pin_protected,
        sensitive,
    }
}

fn simple_page(title: &str, project_id: &str) -> Value {
    json!({
        "project_id": project_id,
        "title": title,
        "initial_draft": {
            "fields": [
                { "id": "x", "type": "short", "label": "Kode" }
            ]
        }
    })
}

async fn set_template_created_at(template_id: &str, timestamp: &str) -> laravel::Result<()> {
    let template_id = Uuid::parse_str(template_id).expect("valid template id");
    db::query!("UPDATE document_templates SET created_at = {timestamp}::timestamptz WHERE id = {template_id}")
        .update()
        .await?;
    Ok(())
}

#[laravel::test]
fn issuance_helpers_format_dates_answers_ids_and_redact_metadata() {
    let workspace = Uuid::parse_str(DEMO_WORKSPACE_ID).expect("workspace");
    let asset = Uuid::parse_str(DEMO_PROJECT_PRODI_ID).expect("asset");
    let submission = laravel::str::uuid7();
    let user = Uuid::parse_str(DEMO_ADMIN_ID).expect("user");
    let key = Uuid::parse_str("00000000-0000-4000-8000-000000000001").expect("issue key");

    let first = deterministic_issue_id(workspace, asset, submission, user, key);
    let second = deterministic_issue_id(workspace, asset, submission, user, key);
    assert_eq!(first, second);
    assert_eq!(first.to_string().len(), 36);
    assert_eq!(Uuid::parse_str(&first.to_string()).expect("valid uuid"), first);
    assert_ne!(
        first,
        deterministic_issue_id(workspace, asset, submission, user, laravel::str::uuid7())
    );
    assert_ne!(
        first,
        deterministic_issue_id(workspace, asset, submission, laravel::str::uuid7(), key)
    );

    assert_eq!(format_document_date(2026, 12, 17, "en"), "December 17, 2026");
    assert_eq!(format_document_date(2026, 12, 17, "id"), "17 Desember 2026");
    assert_eq!(format_document_date(2026, 12, 17, "ID"), "17 Desember 2026");
    assert_eq!(format_document_date(2026, 13, 17, "en"), "2026-13-17");

    assert_eq!(format_field_answer(&json!("hello")), "hello");
    assert_eq!(format_field_answer(&json!(true)), "true");
    assert_eq!(format_field_answer(&json!(false)), "false");
    assert_eq!(format_field_answer(&json!(42)), "42");
    assert_eq!(format_field_answer(&json!(-3.5)), "-3.5");
    assert_eq!(format_field_answer(&json!(["a", "", "b", true])), "a, b, true");
    assert_eq!(
        format_field_answer(&json!({ "name": "Dokumen", "value": "lain" })),
        "Dokumen"
    );
    assert_eq!(
        format_field_answer(&json!({ "file_name": "lampiran.pdf" })),
        "lampiran.pdf"
    );
    assert_eq!(format_field_answer(&json!({ "value": "nilai" })), "nilai");
    assert_eq!(
        format_field_answer(&json!({ "other": 1 })),
        json!({ "other": 1 }).to_string()
    );
    assert_eq!(format_field_answer(&Value::Null), "");

    let metadata = json!({
        "request_sha256": "abc",
        "render_sha256": "def",
        "page_size": "A4",
        "nested": { "request_sha256": "keep" }
    });
    let redacted = redacted_document_metadata(&metadata);
    assert!(redacted.get("request_sha256").is_none());
    assert!(redacted.get("render_sha256").is_none());
    assert_eq!(redacted["page_size"], "A4");
    assert_eq!(redacted["nested"]["request_sha256"], "keep");
    assert_eq!(redacted_document_metadata(&Value::Null), json!({}));
}

#[laravel::test]
fn condition_answers_always_omit_pin_sensitive_and_content_fields() {
    let fields = vec![
        field("x", "short", false),
        field("y", "short", false),
        field("w", "short", false),
        field("s", "short", true),
        field("pin", "pin", false),
        field("sens", "sensitive", false),
        field("h", "heading", false),
        field("m", "markdown", false),
        field("b", "break", false),
    ];
    let mut answers = BTreeMap::new();
    answers.insert("x".to_owned(), answer("x", "short", json!("GO"), false, false));
    answers.insert("w".to_owned(), answer("w", "short", json!("flagged"), false, true));
    answers.insert("s".to_owned(), answer("s", "short", json!("Secret"), false, false));
    answers.insert("pin".to_owned(), answer("pin", "pin", json!("hash"), false, false));
    answers.insert(
        "sens".to_owned(),
        answer("sens", "sensitive", json!("Sensitive"), false, false),
    );
    answers.insert("h".to_owned(), answer("h", "heading", json!("H"), false, false));
    answers.insert("m".to_owned(), answer("m", "markdown", json!("M"), false, false));
    answers.insert("b".to_owned(), answer("b", "break", json!("B"), false, false));
    answers.insert(
        "unknown".to_owned(),
        answer("unknown", "short", json!("ignored"), false, false),
    );

    let result = build_condition_answers(&fields, &answers, true);
    assert_eq!(result.len(), 2);
    assert_eq!(result.get("x"), Some(&json!("GO")));
    assert_eq!(result.get("y"), Some(&json!("")));
    for omitted in ["w", "s", "pin", "sens", "h", "m", "b", "unknown"] {
        assert!(!result.contains_key(omitted), "field {omitted} must be omitted");
    }

    let published = vec![
        field("x", "short", false),
        field("w", "short", false),
        field("s", "short", false),
        field("pin", "pin", false),
        field("gone", "short", false),
    ];
    let current = vec![
        field("x", "short", false),
        field("w", "short", true),
        field("s", "short", true),
        field("pin", "pin", false),
        field("gone", "heading", false),
        field("new_only", "short", true),
    ];
    let mut safe_answers = BTreeMap::new();
    safe_answers.insert("x".to_owned(), answer("x", "short", json!("GO"), false, false));
    safe_answers.insert("w".to_owned(), answer("w", "short", json!("W"), false, false));
    safe_answers.insert("s".to_owned(), answer("s", "short", json!("S"), false, false));
    safe_answers.insert("pin".to_owned(), answer("pin", "pin", json!("P"), false, false));
    safe_answers.insert("gone".to_owned(), answer("gone", "short", json!("G"), false, false));
    let safe = build_safe_condition_answers(&published, &current, &safe_answers);
    assert_eq!(safe.len(), 1);
    assert_eq!(safe.get("x"), Some(&json!("GO")));
    assert!(!safe.contains_key("w"));
    assert!(!safe.contains_key("s"));
    assert!(!safe.contains_key("pin"));
    assert!(!safe.contains_key("gone"));
}

#[laravel::test]
async fn document_views_require_auth_validate_paths_and_respect_feature_flag(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) = create_published_submission(
        &app,
        simple_page("View Paths", DEMO_PROJECT_PRODI_ID),
        json!({ "x": "GO" }),
    )
    .await;
    let view_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");

    app.get(&view_url)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED")
        .assert_json_path("message", "Unauthenticated.");
    app.post(&view_url)
        .json(json!({ "format": "print" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED")
        .assert_json_path("message", "Unauthenticated.");

    for path in [
        format!("/api/v1/assets/not-a-uuid/submissions/{submission_id}/documents"),
        format!("/api/v1/assets/{asset_id}/submissions/not-a-uuid/documents"),
    ] {
        app.get(&path)
            .token(DEMO_API_TOKEN)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_ID");
        app.post(&path)
            .token(DEMO_API_TOKEN)
            .json(json!({ "format": "print" }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_ID");
    }

    let missing_asset = laravel::str::uuid7();
    app.get(format!(
        "/api/v1/assets/{missing_asset}/submissions/{submission_id}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.post(format!(
        "/api/v1/assets/{missing_asset}/submissions/{submission_id}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "format": "print" }))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    let missing_submission = laravel::str::uuid7();
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{missing_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{missing_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "format": "print" }))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    let (other_asset, _other_slug, other_submission, _other_receipt_number, _other_receipt) =
        create_published_submission(
            &app,
            simple_page("Other Page", DEMO_PROJECT_PRODI_ID),
            json!({ "x": "GO" }),
        )
        .await;
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{other_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{other_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "format": "print" }))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    let other_workspace = create_workspace("Other Issuance View", "other-issuance-view").await?;
    let other_admin = create_member(
        other_workspace,
        "other.issuance.view@nuralink.test",
        "Other Issuance Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-issuance-view-token").await?;
    let other_page = app
        .post("/api/v1/pages")
        .token("other-issuance-view-token")
        .json(json!({ "title": "Foreign Page" }))
        .await;
    other_page.assert_created();
    let foreign_asset = other_page.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    let foreign_published = app
        .post(format!("/api/v1/pages/{foreign_asset}/publish"))
        .token("other-issuance-view-token")
        .await;
    foreign_published.assert_ok();
    let foreign_slug = foreign_published.json()["asset"]["slug"]
        .as_str()
        .expect("slug")
        .to_owned();
    let foreign_receipt = submit_public_page(&app, &foreign_slug, json!({ "f_name": "Foreign" })).await;
    let foreign_submission = foreign_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    app.get(format!(
        "/api/v1/assets/{foreign_asset}/submissions/{foreign_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{foreign_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    set_feature_enabled(demo_id(DEMO_WORKSPACE_ID), "documentStudio", false).await?;
    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    app.post(&view_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "format": "print" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");

    let _ = other_asset;
    Ok(())
}

#[laravel::test]
async fn document_views_enforce_permissions_and_project_access(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) = create_published_submission(
        &app,
        simple_page("View Permissions", DEMO_PROJECT_PRODI_ID),
        json!({ "x": "GO" }),
    )
    .await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "View Template", "asset_id": asset_id }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let view_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");
    let issue_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");
    let preview_body = json!({
        "format": "print",
        "record_issuance": false,
        "template_id": template_id
    });

    create_role(
        workspace_id,
        "issuance_view_responses",
        "Issuance View Responses",
        &["responses"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "issuance.view.responses@nuralink.test",
        "Issuance View Responses",
        "issuance_view_responses",
        &[prodi],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "issuance-view-responses-token").await?;

    create_role(
        workspace_id,
        "issuance_view_approve",
        "Issuance View Approve",
        &["approve"],
    )
    .await?;
    let approve_only = create_member(
        workspace_id,
        "issuance.view.approve@nuralink.test",
        "Issuance View Approve",
        "issuance_view_approve",
        &[prodi],
    )
    .await?;
    create_api_token(approve_only.user.id, workspace_id, "issuance-view-approve-token").await?;

    create_role(workspace_id, "issuance_view_none", "Issuance View None", &["create"]).await?;
    let no_permissions = create_member(
        workspace_id,
        "issuance.view.none@nuralink.test",
        "Issuance View None",
        "issuance_view_none",
        &[prodi],
    )
    .await?;
    create_api_token(no_permissions.user.id, workspace_id, "issuance-view-none-token").await?;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "issuance-view-editor-token").await?;

    app.get(&view_url)
        .token("issuance-view-responses-token")
        .await
        .assert_ok()
        .assert_json_path("include_sensitive", false)
        .assert_json_count_at("templates", 1)
        .assert_json_count_at("issued_documents", 0);
    app.post(&issue_url)
        .token("issuance-view-responses-token")
        .json(preview_body.clone())
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(&view_url)
        .token("issuance-view-approve-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(&issue_url)
        .token("issuance-view-approve-token")
        .json(preview_body.clone())
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(&view_url)
        .token("issuance-view-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(&issue_url)
        .token("issuance-view-none-token")
        .json(preview_body.clone())
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get(&view_url)
        .token("issuance-view-editor-token")
        .await
        .assert_ok()
        .assert_json_path("include_sensitive", false);
    app.post(&issue_url)
        .token("issuance-view-editor-token")
        .json(preview_body.clone())
        .await
        .assert_ok()
        .assert_json_missing_path("record");

    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("include_sensitive", true);

    let (kem_asset, _kem_slug, kem_submission, _kem_receipt_number, _kem_receipt) = create_published_submission(
        &app,
        simple_page("Kemahasiswaan Page", DEMO_PROJECT_KEMAHASISWAAN_ID),
        json!({ "x": "GO" }),
    )
    .await;
    let kem_view = format!("/api/v1/assets/{kem_asset}/submissions/{kem_submission}/documents");
    let kem_issue = format!("/api/v1/assets/{kem_asset}/submissions/{kem_submission}/documents");
    let kem_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Kem Template", "asset_id": kem_asset }),
    )
    .await;
    let kem_template_id = kem_template["template"]["id"].as_str().expect("template id").to_owned();
    let kem_preview = json!({
        "format": "print",
        "record_issuance": false,
        "template_id": kem_template_id
    });

    app.get(&kem_view)
        .token("issuance-view-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(&kem_issue)
        .token("issuance-view-editor-token")
        .json(kem_preview.clone())
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(&kem_view)
        .token("issuance-view-responses-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(&kem_view).token(DEMO_API_TOKEN).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn document_view_lists_active_templates_sorted_and_redacts_history_metadata(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) = create_published_submission(
        &app,
        simple_page("View History", DEMO_PROJECT_PRODI_ID),
        json!({ "x": "GO" }),
    )
    .await;
    let view_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");

    let template_a = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Template A", "asset_id": asset_id, "priority": 20 }),
    )
    .await;
    let template_b = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Template B", "asset_id": asset_id, "priority": 10 }),
    )
    .await;
    let template_c = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Template C", "asset_id": asset_id, "priority": 10 }),
    )
    .await;
    create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Inactive", "asset_id": asset_id, "is_active": false, "priority": 1 }),
    )
    .await;
    create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Supporting", "asset_id": asset_id, "purpose": "supporting", "priority": 1 }),
    )
    .await;
    create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Reference", "asset_id": asset_id, "purpose": "reference", "priority": 1 }),
    )
    .await;
    let other_page = create_published_submission(
        &app,
        simple_page("Other Template Page", DEMO_PROJECT_PRODI_ID),
        json!({ "x": "GO" }),
    )
    .await;
    create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Other Page", "asset_id": other_page.0 }),
    )
    .await;

    let id_a = template_a["template"]["id"].as_str().expect("id").to_owned();
    let id_b = template_b["template"]["id"].as_str().expect("id").to_owned();
    let id_c = template_c["template"]["id"].as_str().expect("id").to_owned();
    set_template_created_at(&id_a, "2026-01-01T00:00:03Z").await?;
    set_template_created_at(&id_b, "2026-01-01T00:00:02Z").await?;
    set_template_created_at(&id_c, "2026-01-01T00:00:01Z").await?;

    let initial = app.get(&view_url).token(DEMO_API_TOKEN).await;
    initial
        .assert_ok()
        .assert_json_count_at("templates", 3)
        .assert_json_count_at("issued_documents", 0)
        .assert_json_path("settings.default_city", "Jakarta")
        .assert_json_path("settings.revision", 0)
        .assert_json_path("include_sensitive", true)
        .assert_json_path("recommended_template_id", id_c.as_str());
    let initial_json = initial.json();
    let names: Vec<&str> = initial_json["templates"]
        .as_array()
        .expect("templates")
        .iter()
        .map(|template| template["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names, vec!["Template C", "Template B", "Template A"]);
    assert!(initial_json.get("blocked_reason").is_none());
    assert!(initial_json.get("blocked_message").is_none());

    app.travel_to(ts("2026-05-01T01:00:00Z"));
    let first = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": id_c,
            "format": "print",
            "record_issuance": true,
            "letter_number": "HIST-1",
            "expected_settings_revision": 0
        }),
    )
    .await;
    first.assert_ok();
    let first_json = first.json();
    assert_eq!(first_json["record"]["letter_number"], "HIST-1");
    assert!(first_json["record"]["metadata"].get("request_sha256").is_none());
    assert!(first_json["record"]["metadata"].get("render_sha256").is_none());
    assert_eq!(first_json["record"]["metadata"]["page_size"], "A4");
    assert_eq!(first_json["record"]["metadata"]["template_revision"], 1);
    assert_eq!(first_json["record"]["metadata"]["document_settings_revision"], 0);
    assert_eq!(first_json["record"]["metadata"]["matched_automatically"], false);
    assert_eq!(first_json["record"]["metadata"]["signature_image_confirmed"], false);

    app.travel_to(ts("2026-05-02T01:00:00Z"));
    let second = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": id_c,
            "format": "print",
            "record_issuance": true,
            "letter_number": "HIST-2"
        }),
    )
    .await;
    second.assert_ok();

    let view = app.get(&view_url).token(DEMO_API_TOKEN).await;
    view.assert_ok().assert_json_count_at("issued_documents", 2);
    let text = view.text();
    assert!(!text.contains("request_sha256"));
    assert!(!text.contains("render_sha256"));
    let json = view.json();
    let history = json["issued_documents"].as_array().expect("history");
    assert_eq!(history[0]["letter_number"], "HIST-2");
    assert_eq!(history[1]["letter_number"], "HIST-1");
    for record in history {
        let metadata = record["metadata"].as_object().expect("metadata object");
        assert!(!metadata.contains_key("request_sha256"));
        assert!(!metadata.contains_key("render_sha256"));
        assert_eq!(metadata.get("page_size"), Some(&json!("A4")));
        assert_eq!(metadata.get("matched_automatically"), Some(&json!(false)));
        assert_eq!(metadata.get("signature_image_confirmed"), Some(&json!(false)));
    }

    app.assert_database_count("issued_documents", 2).await;
    let record_id = Uuid::parse_str(first_json["record"]["id"].as_str().expect("record id")).expect("uuid");
    let stored: Option<String> =
        db::query!("SELECT metadata::text AS metadata FROM issued_documents WHERE id = {record_id}")
            .select_one_as::<String>()
            .await?;
    let stored: Value = serde_json::from_str(&stored.expect("metadata")).expect("metadata json");
    let request_digest = stored["request_sha256"].as_str().expect("request digest stored");
    let render_digest = stored["render_sha256"].as_str().expect("render digest stored");
    assert_eq!(request_digest.len(), 64);
    assert_eq!(render_digest.len(), 64);
    assert!(request_digest.chars().all(|character| character.is_ascii_hexdigit()));
    assert!(render_digest.chars().all(|character| character.is_ascii_hexdigit()));
    assert_eq!(stored["document_settings_revision"], 0);

    Ok(())
}

#[laravel::test]
async fn document_view_recommends_template_and_suggests_workspace_year_number(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-12-17T05:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "view-reco-editor-token").await?;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Recommendation Page",
        "initial_draft": {
            "fields": [
                { "id": "x", "type": "short", "label": "Kode" },
                { "id": "s", "type": "short", "label": "Rahasia", "sensitive": true }
            ]
        }
    });
    let (asset_id, slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, page_body, json!({ "x": "GO", "s": "Secret" })).await;
    let default_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Default Template",
            "asset_id": asset_id,
            "is_default": true,
            "priority": 1,
            "default_number_pattern": "{seq}/DEF/{year}"
        }),
    )
    .await;
    let match_template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Match Template",
            "asset_id": asset_id,
            "priority": 5,
            "match_rule": { "fieldId": "x", "operator": "equals", "value": "GO" },
            "default_number_pattern": "{seq}/GO/{roman_month}/{year}"
        }),
    )
    .await;
    let default_id = default_template["template"]["id"]
        .as_str()
        .expect("default id")
        .to_owned();
    let match_id = match_template["template"]["id"].as_str().expect("match id").to_owned();

    let view_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");
    let admin_view = app.get(&view_url).token(DEMO_API_TOKEN).await;
    admin_view
        .assert_ok()
        .assert_json_path("recommended_template_id", match_id.as_str())
        .assert_json_path("matched_rule_summary", "x equals \"GO\"")
        .assert_json_path("suggested_letter_number", "001/GO/XII/2026")
        .assert_json_path("include_sensitive", true);
    app.get(&view_url)
        .token("view-reco-editor-token")
        .await
        .assert_ok()
        .assert_json_path("recommended_template_id", match_id.as_str())
        .assert_json_path("suggested_letter_number", "001/GO/XII/2026")
        .assert_json_path("include_sensitive", false);

    let second_receipt = submit_public_page(&app, &slug, json!({ "x": "GO", "s": "Secret" })).await;
    let second_submission = second_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &second_submission,
        json!({
            "template_id": match_id,
            "format": "print",
            "record_issuance": true,
            "letter_number": "OTHER-1"
        }),
    )
    .await
    .assert_ok();

    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("suggested_letter_number", "002/GO/XII/2026")
        .assert_json_count_at("issued_documents", 0);
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{second_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_count_at("issued_documents", 1)
    .assert_json_path("issued_documents.0.letter_number", "OTHER-1");

    let third_receipt = submit_public_page(&app, &slug, json!({ "x": "NO", "s": "Secret" })).await;
    let third_submission = third_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();
    let fallback = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{third_submission}/documents"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    fallback
        .assert_ok()
        .assert_json_path("recommended_template_id", default_id.as_str())
        .assert_json_missing_path("matched_rule_summary")
        .assert_json_path("suggested_letter_number", "002/DEF/2026");

    let (no_template_asset, _no_template_slug, no_template_submission, _no_template_receipt_number, _) =
        create_published_submission(
            &app,
            simple_page("No Templates Page", DEMO_PROJECT_PRODI_ID),
            json!({ "x": "GO" }),
        )
        .await;
    app.get(format!(
        "/api/v1/assets/{no_template_asset}/submissions/{no_template_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_count_at("templates", 0)
    .assert_json_missing_path("recommended_template_id")
    .assert_json_missing_path("matched_rule_summary")
    .assert_json_path("suggested_letter_number", "002/DOC/2026");

    Ok(())
}

#[laravel::test]
async fn document_view_blocked_reasons_follow_priority_and_stay_200(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Approval Page",
        "initial_draft": {
            "fields": [{ "id": "x", "type": "short", "label": "Kode" }],
            "settings": { "approval": true }
        }
    });
    let (asset_id, slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, page_body, json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Blocked Template", "asset_id": asset_id }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    update_document_settings_api(&app, DEMO_API_TOKEN, json!({ "require_approved_before_issue": true })).await;
    let view_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");
    let issue_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");

    let blocked = app.get(&view_url).token(DEMO_API_TOKEN).await;
    blocked
        .assert_ok()
        .assert_json_path("blocked_reason", "approval_required")
        .assert_json_path_where("blocked_message", |message: String| !message.is_empty());
    app.post(&issue_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "format": "print",
            "record_issuance": false,
            "template_id": template_id,
            "expected_settings_revision": 99
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "APPROVAL_REQUIRED");

    approve_submission(&app, DEMO_API_TOKEN, &asset_id, &submission_id).await;
    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_missing_path("blocked_reason")
        .assert_json_missing_path("blocked_message");
    app.post(&issue_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "format": "print",
            "record_issuance": false,
            "template_id": template_id
        }))
        .await
        .assert_ok()
        .assert_json_missing_path("record");

    let receipt = submit_public_page(&app, &slug, json!({ "x": "GO" })).await;
    let second_submission = receipt["submission_id"].as_str().expect("submission id").to_owned();
    reject_submission(&app, DEMO_API_TOKEN, &asset_id, &second_submission, "Data tidak valid").await;
    let second_url = format!("/api/v1/assets/{asset_id}/submissions/{second_submission}/documents");
    app.get(&second_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("blocked_reason", "rejected")
        .assert_json_path_where("blocked_message", |message: String| !message.is_empty());

    let second_id = Uuid::parse_str(&second_submission).expect("submission uuid");
    db::query!("UPDATE submissions SET status = 'pending', review_stage = 'REJECTED' WHERE id = {second_id}")
        .update()
        .await?;
    app.get(&second_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("blocked_reason", "rejected");
    db::query!("UPDATE submissions SET status = 'rejected', review_stage = 'in_review' WHERE id = {second_id}")
        .update()
        .await?;
    app.get(&second_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("blocked_reason", "rejected");

    db::query!("UPDATE submissions SET status = 'pending', review_stage = 'received' WHERE id = {second_id}")
        .update()
        .await?;
    app.get(&second_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("blocked_reason", "approval_required");
    db::query!(
        "UPDATE submissions SET status = 'rejected', review_stage = 'rejected', anonymized_at = now()
         WHERE id = {second_id}"
    )
    .update()
    .await?;
    app.get(&second_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("blocked_reason", "anonymized");
    db::query!("UPDATE submissions SET anonymized_at = NULL WHERE id = {second_id}")
        .update()
        .await?;
    app.get(&second_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("blocked_reason", "rejected");

    let first_id = Uuid::parse_str(&submission_id).expect("submission uuid");
    db::query!("UPDATE submissions SET status = 'Approved', review_stage = 'in_review' WHERE id = {first_id}")
        .update()
        .await?;
    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_missing_path("blocked_reason");

    let (plain_asset, _plain_slug, plain_submission, _plain_receipt_number, _plain_receipt) =
        create_published_submission(
            &app,
            simple_page("No Approval Snapshot", DEMO_PROJECT_PRODI_ID),
            json!({ "x": "GO" }),
        )
        .await;
    app.get(format!(
        "/api/v1/assets/{plain_asset}/submissions/{plain_submission}/documents"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_missing_path("blocked_reason");

    Ok(())
}

#[laravel::test]
async fn document_view_suggested_number_uses_workspace_local_year(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) = create_published_submission(
        &app,
        simple_page("Local Year Page", DEMO_PROJECT_PRODI_ID),
        json!({ "x": "GO" }),
    )
    .await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Local Year Template",
            "asset_id": asset_id,
            "date_locale": "id",
            "default_number_pattern": "{seq}/DOC/{year}"
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();
    let view_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/documents");

    app.travel_to(ts("2026-12-31T16:59:00Z"));
    let issued = issue_document_request(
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
    issued
        .assert_ok()
        .assert_json_path("record.letter_number", "001/DOC/2026")
        .assert_json_path("record.letter_date", "31 Desember 2026");
    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("suggested_letter_number", "002/DOC/2026");

    app.travel_to(ts("2026-12-31T17:01:00Z"));
    app.get(&view_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("suggested_letter_number", "001/DOC/2027");
    let preview = issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": false,
            "auto_letter_number": true
        }),
    )
    .await;
    preview
        .assert_ok()
        .assert_json_path("variables.letter_number", "001/DOC/2027")
        .assert_json_path("variables.tanggal_surat", "1 Januari 2027")
        .assert_json_missing_path("record");
    app.assert_database_count("issued_documents", 1).await;

    Ok(())
}

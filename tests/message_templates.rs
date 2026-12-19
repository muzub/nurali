mod support;

use app::dto::message_templates::{SaveMessageTemplatesRequest, TemplateDto, TemplateGroupDto};
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::message_templates;
use app::support::AppError;
use laravel::db;
use laravel::testing::prelude::*;
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

type ExpectedGroup = (
    &'static str,
    &'static str,
    bool,
    &'static [&'static str],
    &'static [&'static str],
);

const EXPECTED_GROUPS: &[ExpectedGroup] = &[
    (
        "discussion_reply",
        "discussion",
        true,
        &["receipt_number", "form_title", "officer_name", "status"],
        &[],
    ),
    (
        "officer_whatsapp",
        "whatsapp",
        true,
        &[
            "officer_name",
            "form_title",
            "receipt_number",
            "status",
            "response_url",
            "message_body",
        ],
        &["response_url", "message_body"],
    ),
    (
        "respondent_whatsapp",
        "whatsapp",
        true,
        &[
            "respondent_name",
            "form_title",
            "receipt_number",
            "status",
            "officer_message",
            "reply_url",
        ],
        &["officer_message", "reply_url"],
    ),
    (
        "respondent_confirmation",
        "whatsapp",
        false,
        &["respondent_name", "form_title", "receipt_number"],
        &["receipt_number"],
    ),
    (
        "officer_notification",
        "email",
        false,
        &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "response_url",
        ],
        &["receipt_number", "response_details", "response_url"],
    ),
    (
        "channel_whatsapp",
        "whatsapp",
        false,
        &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "response_url",
        ],
        &["receipt_number", "response_details", "response_url"],
    ),
    (
        "channel_telegram",
        "telegram",
        false,
        &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "response_url",
        ],
        &["receipt_number", "response_details", "response_url"],
    ),
    (
        "respondent_receipt",
        "email",
        false,
        &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "verify_url",
        ],
        &["receipt_number", "response_details", "verify_url"],
    ),
    (
        "draft_resume",
        "email",
        false,
        &["form_title", "resume_url", "expires_at"],
        &["resume_url", "expires_at"],
    ),
    (
        "discussion_link",
        "email",
        false,
        &["form_title", "receipt_number", "status", "response_url", "expires_at"],
        &["response_url"],
    ),
    (
        "discussion_message",
        "email",
        false,
        &["form_title", "receipt_number", "author_name", "response_url"],
        &["response_url"],
    ),
    (
        "clarification_dispatched",
        "email",
        false,
        &[
            "form_title",
            "receipt_number",
            "officer_name",
            "respondent_name",
            "respondent_phone",
            "officer_message",
            "response_url",
        ],
        &["receipt_number", "officer_message", "response_url"],
    ),
    (
        "clarification_replied",
        "email",
        false,
        &[
            "form_title",
            "receipt_number",
            "respondent_name",
            "reply_text",
            "file_count",
            "response_url",
        ],
        &["receipt_number", "reply_text", "response_url"],
    ),
    (
        "invitation",
        "email",
        false,
        &[
            "workspace_name",
            "inviter_name",
            "role_name",
            "invite_url",
            "expires_at",
        ],
        &["invite_url", "expires_at"],
    ),
];

fn token(name: &str) -> String {
    format!("{}{}{}", "{{", name, "}}")
}

fn catalog_group(id: &str) -> TemplateGroupDto {
    message_templates::catalog()
        .into_iter()
        .find(|group| group.id == id)
        .unwrap_or_else(|| panic!("catalog group {id} present"))
}

fn replace_template(templates: &mut [TemplateDto], id: &str, update: impl FnOnce(&mut TemplateDto)) {
    let template = templates
        .iter_mut()
        .find(|template| template.id == id)
        .unwrap_or_else(|| panic!("template {id} present"));
    update(template);
}

fn valid_custom_template(id: &str, group_id: &str) -> TemplateDto {
    let definition = catalog_group(group_id);
    let body = if definition.required.is_empty() {
        if let Some(first) = definition.variables.first() {
            format!("Custom body {}", token(first))
        } else {
            "Custom body".to_owned()
        }
    } else {
        definition
            .required
            .iter()
            .map(|variable| token(variable))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let subject = if definition.channel == "email" {
        if definition.variables.iter().any(|variable| variable == "form_title") {
            format!("Subject {}", token("form_title"))
        } else if let Some(first) = definition.variables.first() {
            format!("Subject {}", token(first))
        } else {
            "Subject".to_owned()
        }
    } else {
        String::new()
    };

    TemplateDto {
        id: id.to_owned(),
        group: group_id.to_owned(),
        name: format!("Template {id}"),
        subject,
        body,
    }
}

fn document_with_extra_selectable(extra_count: usize) -> Vec<TemplateDto> {
    let mut templates = message_templates::stock_templates();
    for index in 0..extra_count {
        let id = format!("custom_extra_{index}");
        let mut template = valid_custom_template(&id, "discussion_reply");
        template.body = "Extra body".to_owned();
        templates.push(template);
    }
    templates
}

fn stock_json() -> serde_json::Value {
    serde_json::to_value(message_templates::stock_templates()).expect("stock templates serialize")
}

#[laravel::test]
async fn catalog_exposes_documented_groups_variables_and_required(_app: Application) {
    let groups = message_templates::catalog();
    assert_eq!(groups.len(), 14);
    assert_eq!(groups.iter().filter(|group| group.selectable).count(), 3);

    for (index, (id, channel, selectable, variables, required)) in EXPECTED_GROUPS.iter().enumerate() {
        let group = &groups[index];
        assert_eq!(group.id, *id, "group id at {index}");
        assert!(!group.label.trim().is_empty(), "label for {id}");
        assert_eq!(group.channel, *channel, "channel for {id}");
        assert_eq!(group.selectable, *selectable, "selectable for {id}");
        assert_eq!(
            group.variables,
            variables.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>(),
            "variables for {id}"
        );
        assert_eq!(
            group.required,
            required.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>(),
            "required for {id}"
        );
    }
}

#[laravel::test]
async fn stock_templates_cover_every_group_and_validate(_app: Application) {
    let catalog = message_templates::catalog();
    let stock = message_templates::stock_templates();
    assert_eq!(stock.len(), 14);
    assert_eq!(stock.len(), catalog.len());

    for group in &catalog {
        let entries: Vec<_> = stock.iter().filter(|template| template.group == group.id).collect();
        assert_eq!(entries.len(), 1, "stock entry count for {}", group.id);
        let template = entries[0];
        assert_eq!(template.id, group.id, "stock id for {}", group.id);
        assert!(!template.name.trim().is_empty(), "stock name for {}", group.id);
        assert!(!template.body.trim().is_empty(), "stock body for {}", group.id);
        if group.channel == "email" {
            assert!(
                !template.subject.trim().is_empty(),
                "email stock subject for {}",
                group.id
            );
        } else {
            assert!(template.subject.is_empty(), "non-email stock subject for {}", group.id);
        }
    }

    assert!(message_templates::validate_document(&stock).is_ok());
}

#[laravel::test]
async fn validate_document_accepts_selectable_custom_templates_and_empty_selectable_groups(_app: Application) {
    let stock = message_templates::stock_templates();
    assert!(message_templates::validate_document(&stock).is_ok());

    let non_selectable_only: Vec<TemplateDto> = stock
        .iter()
        .filter(|template| !catalog_group(&template.group).selectable)
        .cloned()
        .collect();
    assert_eq!(non_selectable_only.len(), 11);
    assert!(message_templates::validate_document(&non_selectable_only).is_ok());

    let mut multiple = non_selectable_only;
    multiple.extend([
        valid_custom_template("custom_reply_1", "discussion_reply"),
        valid_custom_template("custom_reply_2", "discussion_reply"),
        valid_custom_template("custom_wa_1", "officer_whatsapp"),
        valid_custom_template("custom-respondent.wa_2", "respondent_whatsapp"),
    ]);
    assert!(message_templates::validate_document(&multiple).is_ok());

    let mut with_boundary = stock;
    let mut boundary = valid_custom_template(&"a".repeat(80), "discussion_reply");
    boundary.body = "Use {single} braces and ._- characters".to_owned();
    with_boundary.push(boundary);
    assert!(message_templates::validate_document(&with_boundary).is_ok());
}

#[laravel::test]
async fn validate_document_rejects_more_than_100_templates_fixture_002(_app: Application) {
    let stock_len = message_templates::stock_templates().len();
    let exactly_100 = document_with_extra_selectable(100 - stock_len);
    assert_eq!(exactly_100.len(), 100);
    assert!(message_templates::validate_document(&exactly_100).is_ok());

    let over_limit = document_with_extra_selectable(101 - stock_len);
    assert_eq!(over_limit.len(), 101);
    let error = message_templates::validate_document(&over_limit).expect_err("101 templates rejected");
    assert!(matches!(error, AppError::InvalidRequest(_)));
}

#[laravel::test]
async fn validate_document_requires_required_tokens_in_body_not_subject_fixture_003(_app: Application) {
    let mut templates = message_templates::stock_templates();
    replace_template(&mut templates, "discussion_link", |template| {
        template.subject = "{{response_url}}".to_owned();
        template.body = "{{expires_at}}".to_owned();
    });
    let error = message_templates::validate_document(&templates).expect_err("required token in subject only");
    assert!(matches!(error, AppError::InvalidRequest(_)));

    let mut valid = message_templates::stock_templates();
    replace_template(&mut valid, "discussion_link", |template| {
        template.subject = "{{form_title}}".to_owned();
        template.body = "{{expires_at}} {{response_url}}".to_owned();
    });
    assert!(message_templates::validate_document(&valid).is_ok());
}

#[laravel::test]
async fn validate_document_requires_every_catalog_required_variable_in_body(_app: Application) {
    for group in message_templates::catalog()
        .into_iter()
        .filter(|group| !group.required.is_empty())
    {
        let missing = group.required.last().expect("required variable");
        let remaining_body = group
            .required
            .iter()
            .filter(|variable| *variable != missing)
            .map(|variable| token(variable))
            .collect::<Vec<_>>()
            .join("\n");
        let body = if remaining_body.is_empty() {
            "Body without required values".to_owned()
        } else {
            remaining_body
        };

        let mut templates = message_templates::stock_templates();
        replace_template(&mut templates, &group.id, |template| {
            template.body = body;
        });
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "missing required variable {missing} for {}",
            group.id
        );
    }
}

#[laravel::test]
async fn validate_document_rejects_invalid_ids_unknown_groups_and_automatic_group_violations(_app: Application) {
    let stock = message_templates::stock_templates();
    let long_id = "a".repeat(81);

    for invalid_id in ["bad id!", "", long_id.as_str(), "témplate", "slash/id"] {
        let mut templates = stock.clone();
        let mut custom = valid_custom_template("placeholder", "discussion_reply");
        custom.id = invalid_id.to_owned();
        templates.push(custom);
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "invalid id {invalid_id:?} rejected"
        );
    }

    let mut duplicate = stock.clone();
    duplicate.extend([
        valid_custom_template("custom_dup", "discussion_reply"),
        valid_custom_template("custom_dup", "officer_whatsapp"),
    ]);
    assert!(message_templates::validate_document(&duplicate).is_err());

    let mut unknown_group = stock.clone();
    let mut custom = valid_custom_template("custom_unknown_group", "discussion_reply");
    custom.group = "not_a_group".to_owned();
    unknown_group.push(custom);
    assert!(message_templates::validate_document(&unknown_group).is_err());

    let mut moved_selectable_builtin = stock.clone();
    moved_selectable_builtin.retain(|template| template.id != "discussion_reply");
    moved_selectable_builtin.push(valid_custom_template("discussion_reply", "officer_whatsapp"));
    assert!(message_templates::validate_document(&moved_selectable_builtin).is_err());

    let mut moved_automatic_builtin = stock.clone();
    replace_template(&mut moved_automatic_builtin, "respondent_confirmation", |template| {
        template.group = "discussion_reply".to_owned();
    });
    assert!(message_templates::validate_document(&moved_automatic_builtin).is_err());

    let mut extra_in_automatic = stock.clone();
    extra_in_automatic.push(valid_custom_template("custom_confirmation", "respondent_confirmation"));
    assert!(message_templates::validate_document(&extra_in_automatic).is_err());

    let mut replaced_automatic_stock = stock.clone();
    replaced_automatic_stock.retain(|template| template.id != "respondent_confirmation");
    replaced_automatic_stock.push(valid_custom_template("custom_confirmation", "respondent_confirmation"));
    assert!(message_templates::validate_document(&replaced_automatic_stock).is_err());

    let mut missing_automatic = stock;
    missing_automatic.retain(|template| template.id != "respondent_confirmation");
    assert!(message_templates::validate_document(&missing_automatic).is_err());
}

#[laravel::test]
async fn validate_document_enforces_name_and_body_rules(_app: Application) {
    let stock = message_templates::stock_templates();

    for blank in ["", "   ", "\n\t"] {
        let mut templates = stock.clone();
        replace_template(&mut templates, "discussion_reply", |template| {
            template.name = blank.to_owned();
        });
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "blank name rejected"
        );
    }

    let mut max_name = stock.clone();
    replace_template(&mut max_name, "discussion_reply", |template| {
        template.name = "a".repeat(100);
    });
    assert!(message_templates::validate_document(&max_name).is_ok());

    let mut too_long_name = stock.clone();
    replace_template(&mut too_long_name, "discussion_reply", |template| {
        template.name = "a".repeat(101);
    });
    assert!(message_templates::validate_document(&too_long_name).is_err());

    let mut multibyte_name_ok = stock.clone();
    replace_template(&mut multibyte_name_ok, "discussion_reply", |template| {
        template.name = "é".repeat(50);
    });
    assert_eq!("é".repeat(50).len(), 100);
    assert!(message_templates::validate_document(&multibyte_name_ok).is_ok());

    let mut multibyte_name_too_long = stock.clone();
    replace_template(&mut multibyte_name_too_long, "discussion_reply", |template| {
        template.name = "é".repeat(51);
    });
    assert!(message_templates::validate_document(&multibyte_name_too_long).is_err());

    for blank in ["", "   ", "\n"] {
        let mut templates = stock.clone();
        replace_template(&mut templates, "discussion_reply", |template| {
            template.body = blank.to_owned();
        });
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "blank body rejected"
        );
    }

    let mut max_body = stock.clone();
    replace_template(&mut max_body, "discussion_reply", |template| {
        template.body = "a".repeat(5000);
    });
    assert!(message_templates::validate_document(&max_body).is_ok());

    let mut too_long_body = stock.clone();
    replace_template(&mut too_long_body, "discussion_reply", |template| {
        template.body = "a".repeat(5001);
    });
    assert!(message_templates::validate_document(&too_long_body).is_err());

    let mut multibyte_body_ok = stock.clone();
    replace_template(&mut multibyte_body_ok, "discussion_reply", |template| {
        template.body = "é".repeat(2500);
    });
    assert_eq!("é".repeat(2500).len(), 5000);
    assert!(message_templates::validate_document(&multibyte_body_ok).is_ok());

    let mut multibyte_body_too_long = stock;
    replace_template(&mut multibyte_body_too_long, "discussion_reply", |template| {
        template.body = "é".repeat(2501);
    });
    assert!(message_templates::validate_document(&multibyte_body_too_long).is_err());
}

#[laravel::test]
async fn validate_document_enforces_subject_channel_and_telegram_rules(_app: Application) {
    let stock = message_templates::stock_templates();

    for blank in ["", "   "] {
        let mut templates = stock.clone();
        replace_template(&mut templates, "discussion_link", |template| {
            template.subject = blank.to_owned();
        });
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "blank email subject {blank:?} rejected"
        );
    }

    let mut max_subject = stock.clone();
    replace_template(&mut max_subject, "discussion_link", |template| {
        template.subject = "s".repeat(200);
    });
    assert!(message_templates::validate_document(&max_subject).is_ok());

    let mut too_long_subject = stock.clone();
    replace_template(&mut too_long_subject, "discussion_link", |template| {
        template.subject = "s".repeat(201);
    });
    assert!(message_templates::validate_document(&too_long_subject).is_err());

    let mut multibyte_subject_ok = stock.clone();
    replace_template(&mut multibyte_subject_ok, "discussion_link", |template| {
        template.subject = "é".repeat(100);
    });
    assert_eq!("é".repeat(100).len(), 200);
    assert!(message_templates::validate_document(&multibyte_subject_ok).is_ok());

    let mut multibyte_subject_too_long = stock.clone();
    replace_template(&mut multibyte_subject_too_long, "discussion_link", |template| {
        template.subject = "é".repeat(101);
    });
    assert!(message_templates::validate_document(&multibyte_subject_too_long).is_err());

    for subject in [
        "line\nbreak".to_owned(),
        "line\rbreak".to_owned(),
        format!("{}\n", "s".repeat(200)),
    ] {
        let mut templates = stock.clone();
        replace_template(&mut templates, "discussion_link", |template| {
            template.subject = subject.clone();
        });
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "subject line break rejected"
        );
    }

    for (id, subject) in [("respondent_confirmation", "x"), ("discussion_reply", " ")] {
        let mut templates = stock.clone();
        replace_template(&mut templates, id, |template| {
            template.subject = subject.to_owned();
        });
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "non-email subject must be empty for {id}"
        );
    }

    let telegram = catalog_group("channel_telegram");
    let required_tokens = telegram
        .required
        .iter()
        .map(|variable| token(variable))
        .collect::<Vec<_>>()
        .join("");
    let padding_len = 4096 - required_tokens.chars().count();

    let mut telegram_max = stock.clone();
    replace_template(&mut telegram_max, "channel_telegram", |template| {
        template.body = format!("{}{}", "a".repeat(padding_len), required_tokens);
    });
    let telegram_body = telegram_max
        .iter()
        .find(|template| template.id == "channel_telegram")
        .expect("telegram stock template");
    assert_eq!(telegram_body.body.chars().count(), 4096);
    assert!(message_templates::validate_document(&telegram_max).is_ok());

    let mut telegram_too_long = stock;
    replace_template(&mut telegram_too_long, "channel_telegram", |template| {
        template.body = format!("{}{}", "a".repeat(padding_len + 1), required_tokens);
    });
    assert!(message_templates::validate_document(&telegram_too_long).is_err());
}

#[laravel::test]
async fn validate_document_rejects_unknown_and_unbalanced_placeholders(_app: Application) {
    let stock = message_templates::stock_templates();
    let cases = [
        ("unknown body variable", "discussion_reply", "", "Hello {{unknown}}"),
        (
            "unknown subject variable",
            "discussion_link",
            "{{unknown}}",
            "{{response_url}}",
        ),
        (
            "unclosed body placeholder",
            "discussion_reply",
            "",
            "Hello {{officer_name",
        ),
        (
            "unclosed subject placeholder",
            "discussion_link",
            "Hello {{form_title",
            "{{response_url}}",
        ),
        (
            "stray closing braces in body",
            "discussion_reply",
            "",
            "Hello officer_name}}",
        ),
        (
            "stray closing braces in subject",
            "discussion_link",
            "form_title}}",
            "{{response_url}}",
        ),
        ("empty placeholder", "discussion_reply", "", "Hello {{}}"),
        ("nested braces", "discussion_reply", "", "{{{officer_name}}}"),
    ];

    for (label, id, subject, body) in cases {
        let mut templates = stock.clone();
        replace_template(&mut templates, id, |template| {
            template.subject = subject.to_owned();
            template.body = body.to_owned();
        });
        assert!(
            message_templates::validate_document(&templates).is_err(),
            "{label} should be rejected"
        );
    }
}

#[laravel::test]
async fn service_load_and_save_enforce_permissions_validation_and_revision(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await.auth_user();
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await.auth_user();

    let initial = message_templates::load(&admin).await.expect("initial load");
    assert_eq!(initial.revision, 0);
    assert_eq!(initial.groups, message_templates::catalog());
    assert_eq!(initial.templates, message_templates::stock_templates());

    let mut templates = message_templates::stock_templates();
    replace_template(&mut templates, "discussion_reply", |template| {
        template.name = "Service Reply".to_owned();
        template.body = "Service body {{officer_name}}".to_owned();
    });

    let editor_error = message_templates::save(
        &editor,
        SaveMessageTemplatesRequest {
            revision: 0,
            templates: templates.clone(),
        },
    )
    .await
    .expect_err("editor cannot save");
    assert!(matches!(editor_error, AppError::Forbidden));

    let negative = message_templates::save(
        &admin,
        SaveMessageTemplatesRequest {
            revision: -1,
            templates: templates.clone(),
        },
    )
    .await
    .expect_err("negative revision rejected");
    assert!(matches!(negative, AppError::InvalidRequest(_)));

    let invalid = message_templates::save(
        &admin,
        SaveMessageTemplatesRequest {
            revision: 0,
            templates: Vec::new(),
        },
    )
    .await
    .expect_err("empty list rejected");
    assert!(matches!(invalid, AppError::InvalidRequest(_)));

    let saved = message_templates::save(
        &admin,
        SaveMessageTemplatesRequest {
            revision: 0,
            templates: templates.clone(),
        },
    )
    .await
    .expect("save revision 1");
    assert_eq!(saved.revision, 1);
    assert_eq!(saved.groups, message_templates::catalog());
    assert_eq!(saved.templates, templates);

    let reloaded = message_templates::load(&admin).await.expect("reload");
    assert_eq!(reloaded.revision, 1);
    assert_eq!(reloaded.templates, templates);

    let stale = message_templates::save(
        &admin,
        SaveMessageTemplatesRequest {
            revision: 0,
            templates: message_templates::stock_templates(),
        },
    )
    .await
    .expect_err("stale revision rejected");
    assert!(matches!(stale, AppError::TemplatesNotSaved));

    let after_stale = message_templates::load(&admin).await.expect("load after stale");
    assert_eq!(after_stale.revision, 1);
    assert_eq!(after_stale.templates, templates);

    let mut templates_v2 = templates.clone();
    replace_template(&mut templates_v2, "discussion_reply", |template| {
        template.name = "Service Reply V2".to_owned();
    });
    let saved_v2 = message_templates::save(
        &admin,
        SaveMessageTemplatesRequest {
            revision: 1,
            templates: templates_v2.clone(),
        },
    )
    .await
    .expect("save revision 2");
    assert_eq!(saved_v2.revision, 2);
    assert_eq!(saved_v2.templates, templates_v2);

    let mut missing_workspace = admin;
    missing_workspace.workspace_id = laravel::str::uuid7();
    let unavailable = message_templates::load(&missing_workspace)
        .await
        .expect_err("missing workspace cannot load");
    assert!(matches!(unavailable, AppError::TemplatesUnavailable));

    let save_unavailable = message_templates::save(
        &missing_workspace,
        SaveMessageTemplatesRequest {
            revision: 0,
            templates: templates_v2,
        },
    )
    .await
    .expect_err("missing workspace cannot save");
    assert!(matches!(save_unavailable, AppError::TemplatesUnavailable));

    Ok(())
}

#[laravel::test]
async fn api_message_templates_require_bearer_token_and_serve_stock_with_no_store(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/v1/workspace/message-templates")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    app.put("/api/v1/workspace/message-templates")
        .json(json!({ "revision": 0, "templates": stock_json() }))
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-templates-token").await?;
    create_role(workspace_id, "templates_reader", "Templates Reader", &[]).await?;
    let reader = create_member(
        workspace_id,
        "reader.templates@nuralink.test",
        "Reader Templates",
        "templates_reader",
        &[],
    )
    .await?;
    create_api_token(reader.user.id, workspace_id, "reader-templates-token").await?;

    let expected_groups = serde_json::to_value(message_templates::catalog()).expect("catalog serializes");
    let expected_templates = stock_json();

    for token in [DEMO_API_TOKEN, "editor-templates-token", "reader-templates-token"] {
        let response = app.get("/api/v1/workspace/message-templates").token(token).await;
        response
            .assert_ok()
            .assert_header_contains("cache-control", "no-store")
            .assert_json_path("revision", 0)
            .assert_json_count_at("groups", 14)
            .assert_json_count_at("templates", 14);
        let body = response.json();
        assert_eq!(body["groups"], expected_groups);
        assert_eq!(body["templates"], expected_templates);
    }

    Ok(())
}

#[laravel::test]
async fn api_message_templates_return_503_when_stored_document_is_unavailable(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let broken = json!({ "revision": 1 });
    db::query!("UPDATE workspaces SET message_templates = {broken} WHERE id = {workspace_id}")
        .update()
        .await?;

    app.get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(503)
        .assert_json_path("code", "TEMPLATES_UNAVAILABLE")
        .assert_json_path("message", "Message templates could not be loaded");

    Ok(())
}

#[laravel::test]
async fn api_admin_saves_templates_atomically_and_rejects_stale_revision(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-templates-token").await?;

    let mut templates = message_templates::stock_templates();
    replace_template(&mut templates, "discussion_reply", |template| {
        template.name = "Reply v1".to_owned();
        template.body = "Reply body {{officer_name}}".to_owned();
    });
    let templates_json = serde_json::to_value(&templates).expect("templates serialize");

    app.put("/api/v1/workspace/message-templates")
        .token("editor-templates-token")
        .json(json!({ "revision": 0, "templates": templates_json.clone() }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN")
        .assert_json_path("message", "You are not allowed to perform this action.");

    app.put("/api/v1/workspace/message-templates")
        .token("editor-templates-token")
        .json(json!({ "revision": 0 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put("/api/v1/workspace/message-templates")
        .token("editor-templates-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let saved = app
        .put("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 0, "templates": templates_json.clone() }))
        .await;
    saved
        .assert_ok()
        .assert_header_contains("cache-control", "no-store")
        .assert_json_path("revision", 1)
        .assert_json_count_at("groups", 14)
        .assert_json_count_at("templates", 14);
    assert_eq!(
        saved.json()["groups"],
        serde_json::to_value(message_templates::catalog()).expect("catalog serializes")
    );
    assert_eq!(saved.json()["templates"], templates_json);

    let fetched = app
        .get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await;
    fetched.assert_ok().assert_json_path("revision", 1);
    assert_eq!(fetched.json()["templates"], templates_json);
    assert_ne!(fetched.json()["templates"], stock_json());

    let stored: Option<String> =
        db::query!("SELECT message_templates::text AS message_templates FROM workspaces WHERE id = {workspace_id}")
            .select_one_as::<String>()
            .await?;
    let stored: serde_json::Value = serde_json::from_str(&stored.expect("workspace exists")).expect("stored json");
    assert_eq!(stored["revision"], 1);
    assert_eq!(stored["templates"], templates_json);

    app.put("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 0, "templates": templates_json.clone() }))
        .await
        .assert_status(409)
        .assert_json_path("code", "TEMPLATES_NOT_SAVED")
        .assert_json_path("message", "Message templates could not be saved");

    let after_stale = app
        .get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await;
    after_stale.assert_ok().assert_json_path("revision", 1);
    assert_eq!(after_stale.json()["templates"], templates_json);

    let mut templates_v2 = templates.clone();
    replace_template(&mut templates_v2, "discussion_reply", |template| {
        template.name = "Reply v2".to_owned();
    });
    let templates_v2_json = serde_json::to_value(&templates_v2).expect("v2 templates serialize");
    app.put("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 1, "templates": templates_v2_json }))
        .await
        .assert_ok()
        .assert_json_path("revision", 2);

    let mut templates_v3 = templates_v2;
    replace_template(&mut templates_v3, "discussion_reply", |template| {
        template.name = "Reply v3".to_owned();
    });
    let templates_v3_json = serde_json::to_value(&templates_v3).expect("v3 templates serialize");
    app.put("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 2, "templates": templates_v3_json }))
        .await
        .assert_ok()
        .assert_json_path("revision", 3)
        .assert_json_path("templates.0.name", "Reply v3");

    let stored: Option<String> =
        db::query!("SELECT message_templates::text AS message_templates FROM workspaces WHERE id = {workspace_id}")
            .select_one_as::<String>()
            .await?;
    let stored: serde_json::Value = serde_json::from_str(&stored.expect("workspace exists")).expect("stored json");
    assert_eq!(stored["revision"], 3);
    assert_eq!(stored["templates"][0]["name"], "Reply v3");

    Ok(())
}

#[laravel::test]
async fn api_save_accepts_and_loads_custom_selectable_template(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await.auth_user();

    let mut templates = message_templates::stock_templates();
    let mut custom = valid_custom_template("custom_wa_1", "officer_whatsapp");
    custom.name = "Custom WA".to_owned();
    custom.body = "Halo {{officer_name}}, buka {{response_url}} untuk {{message_body}}".to_owned();
    templates.push(custom.clone());
    let templates_json = serde_json::to_value(&templates).expect("templates serialize");

    app.put("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 0, "templates": templates_json.clone() }))
        .await
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_count_at("templates", 15)
        .assert_json_fragment(json!({
            "id": "custom_wa_1",
            "group": "officer_whatsapp",
            "name": "Custom WA",
            "subject": "",
            "body": "Halo {{officer_name}}, buka {{response_url}} untuk {{message_body}}",
        }));

    let fetched = app
        .get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await;
    fetched
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_count_at("templates", 15)
        .assert_json_fragment(json!({ "id": "custom_wa_1", "name": "Custom WA" }));

    let loaded = message_templates::load(&admin)
        .await
        .expect("load saved custom template");
    assert_eq!(loaded.revision, 1);
    assert!(loaded.templates.contains(&custom));

    Ok(())
}

#[laravel::test]
async fn api_save_rejects_malformed_unknown_oversized_and_invalid_documents(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let path = "/api/v1/workspace/message-templates";

    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 1, "groups": [], "templates": [] }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    let mut foreign_field = stock_json();
    foreign_field[0]["extra"] = json!("unexpected");
    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 0, "templates": foreign_field }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    app.put(path)
        .token(DEMO_API_TOKEN)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    let oversized = format!("{{\"revision\":0,\"templates\":[]}}{}", " ".repeat(1024 * 1024));
    app.put(path)
        .token(DEMO_API_TOKEN)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body(oversized)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST")
        .assert_json_path_where("message", |message: String| message.contains("too large"));

    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": -1, "templates": stock_json() }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    let stock_len = message_templates::stock_templates().len();
    let too_many = document_with_extra_selectable(101 - stock_len);
    assert_eq!(too_many.len(), 101);
    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "revision": 0,
            "templates": serde_json::to_value(too_many).expect("too many serialize"),
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    let mut required_only_in_subject = message_templates::stock_templates();
    replace_template(&mut required_only_in_subject, "discussion_link", |template| {
        template.subject = "{{response_url}}".to_owned();
        template.body = "{{expires_at}}".to_owned();
    });
    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "revision": 0,
            "templates": serde_json::to_value(required_only_in_subject).expect("serialize"),
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    let mut unknown_placeholder = message_templates::stock_templates();
    replace_template(&mut unknown_placeholder, "discussion_reply", |template| {
        template.body = "Hello {{unknown_variable}}".to_owned();
    });
    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "revision": 0,
            "templates": serde_json::to_value(unknown_placeholder).expect("serialize"),
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 0, "templates": [] }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    app.put(path)
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": "zero", "templates": stock_json() }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    let stored: Option<String> =
        db::query!("SELECT message_templates::text AS message_templates FROM workspaces WHERE id = {workspace_id}")
            .select_one_as::<String>()
            .await?;
    let stored: serde_json::Value = serde_json::from_str(&stored.expect("workspace exists")).expect("stored json");
    assert_eq!(stored, json!({}));

    Ok(())
}

#[laravel::test]
async fn api_revisions_are_isolated_per_workspace(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other Templates", "other-templates").await?;
    let other_member = create_member(
        other_workspace,
        "other.templates@nuralink.test",
        "Other Templates",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_member.user.id, other_workspace, "other-templates-token").await?;

    let mut workspace_a_templates = message_templates::stock_templates();
    replace_template(&mut workspace_a_templates, "discussion_reply", |template| {
        template.name = "Workspace A Reply".to_owned();
    });
    let workspace_a_json = serde_json::to_value(&workspace_a_templates).expect("workspace A serialize");

    app.put("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": 0, "templates": workspace_a_json }))
        .await
        .assert_ok()
        .assert_json_path("revision", 1);

    let other_get = app
        .get("/api/v1/workspace/message-templates")
        .token("other-templates-token")
        .await;
    other_get
        .assert_ok()
        .assert_json_path("revision", 0)
        .assert_json_count_at("groups", 14)
        .assert_json_count_at("templates", 14)
        .assert_json_path("templates.0.name", "Balasan diskusi");
    assert_eq!(other_get.json()["templates"], stock_json());

    let mut workspace_b_templates = message_templates::stock_templates();
    replace_template(&mut workspace_b_templates, "discussion_reply", |template| {
        template.name = "Workspace B Reply".to_owned();
    });
    let workspace_b_json = serde_json::to_value(&workspace_b_templates).expect("workspace B serialize");
    app.put("/api/v1/workspace/message-templates")
        .token("other-templates-token")
        .json(json!({ "revision": 0, "templates": workspace_b_json }))
        .await
        .assert_ok()
        .assert_json_path("revision", 1);

    let a_after = app
        .get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await;
    a_after
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_path("templates.0.name", "Workspace A Reply");

    let b_after = app
        .get("/api/v1/workspace/message-templates")
        .token("other-templates-token")
        .await;
    b_after
        .assert_ok()
        .assert_json_path("revision", 1)
        .assert_json_path("templates.0.name", "Workspace B Reply");

    Ok(())
}

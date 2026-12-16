mod support;

use app::dto::documents::{DocumentSettingsDto, DocumentSettingsInput, LetterheadDto, MarginsMm, SignatoryPresetDto};
use app::seeders::{DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::documents;
use app::support::AppError;
use laravel::db;
use laravel::testing::prelude::*;
use support::{
    create_api_token, create_member, create_role, create_workspace, demo_id, seed_demo, set_feature_enabled,
};

fn allowed_input() -> DocumentSettingsInput {
    DocumentSettingsInput {
        allow_print_export: true,
        ..Default::default()
    }
}

fn default_margins() -> MarginsMm {
    MarginsMm {
        top: 20.0,
        right: 20.0,
        bottom: 20.0,
        left: 25.0,
    }
}

fn assert_invalid(result: Result<DocumentSettingsDto, AppError>, label: &str) {
    let error = match result {
        Ok(settings) => panic!("{label} should be rejected, got {settings:?}"),
        Err(error) => error,
    };
    assert!(matches!(error, AppError::InvalidInput(_)), "{label}: {error:?}");
    assert_eq!(error.code(), "INVALID_INPUT", "{label}");
}

fn signer(id: &str, role: &str, name: &str) -> SignatoryPresetDto {
    SignatoryPresetDto {
        id: id.to_owned(),
        label: String::new(),
        role_title: role.to_owned(),
        signer_name: name.to_owned(),
        signer_nip: String::new(),
        signature_image_asset_id: None,
        is_default: false,
    }
}

#[laravel::test]
fn default_settings_match_the_contract() {
    let settings = documents::default_settings();
    assert_eq!(settings.revision, 0);
    assert_eq!(settings.default_city, "Jakarta");
    assert_eq!(settings.default_number_pattern, "{seq}/DOC/{year}");
    assert_eq!(settings.default_date_locale, "en");
    assert_eq!(
        settings.footer_template,
        "{{workspace_name}} · Receipt {{receipt_number}}"
    );
    assert_eq!(settings.default_page_size, "A4");
    assert_eq!(settings.default_font_family, "Times New Roman");
    assert_eq!(settings.default_font_size_pt, 12);
    assert_eq!(settings.default_margins_mm, default_margins());
    assert_eq!(settings.default_letterhead, LetterheadDto::default());
    assert_eq!(settings.default_letterhead.layout, "left");
    assert_eq!(settings.default_letterhead.logo_size, "md");
    assert_eq!(settings.default_letterhead.border_style, "double");
    assert_eq!(settings.default_letterhead.preset, None);
    assert_eq!(settings.default_letterhead.line1, "");
    assert!(settings.default_signatories.is_empty());
    assert!(!settings.require_approved_before_issue);
    assert!(settings.require_letter_number);
    assert!(settings.allow_print_export);
    assert!(settings.allow_docx_export);
    assert!(!settings.allow_docx_preview_when_disabled);
}

#[laravel::test]
fn normalize_settings_fills_defaults_for_blank_and_zero_values() {
    let input = DocumentSettingsInput {
        default_city: "   ".to_owned(),
        default_number_pattern: "  ".to_owned(),
        default_date_locale: "  ".to_owned(),
        footer_template: "  ".to_owned(),
        default_page_size: " ".to_owned(),
        default_font_family: " ".to_owned(),
        default_font_size_pt: 0,
        default_margins_mm: MarginsMm::default(),
        default_letterhead: LetterheadDto::default(),
        default_signatories: Vec::new(),
        require_approved_before_issue: true,
        require_letter_number: true,
        allow_print_export: true,
        allow_docx_export: false,
        allow_docx_preview_when_disabled: true,
    };

    let settings = documents::normalize_and_validate_settings(input, 7).expect("normalizes defaults");
    assert_eq!(settings.revision, 7);
    assert_eq!(settings.default_city, "Jakarta");
    assert_eq!(settings.default_number_pattern, "{seq}/DOC/{year}");
    assert_eq!(settings.default_date_locale, "en");
    assert_eq!(settings.footer_template, "");
    assert_eq!(settings.default_page_size, "A4");
    assert_eq!(settings.default_font_family, "Times New Roman");
    assert_eq!(settings.default_font_size_pt, 12);
    assert_eq!(settings.default_margins_mm, default_margins());
    assert_eq!(settings.default_letterhead, LetterheadDto::default());
    assert!(settings.default_signatories.is_empty());
    assert!(settings.require_approved_before_issue);
    assert!(settings.require_letter_number);
    assert!(settings.allow_print_export);
    assert!(!settings.allow_docx_export);
    assert!(settings.allow_docx_preview_when_disabled);

    let custom = DocumentSettingsInput {
        default_city: "  Bandung  ".to_owned(),
        default_number_pattern: "  {seq}/X/{year}  ".to_owned(),
        default_date_locale: " ID ".to_owned(),
        footer_template: "  Footer  ".to_owned(),
        default_page_size: "F4".to_owned(),
        default_font_family: "Arial".to_owned(),
        default_font_size_pt: 11,
        default_margins_mm: MarginsMm {
            top: 5.0,
            right: 60.0,
            bottom: 15.0,
            left: 25.0,
        },
        allow_print_export: false,
        allow_docx_export: true,
        ..Default::default()
    };
    let settings = documents::normalize_and_validate_settings(custom, 0).expect("custom accepted");
    assert_eq!(settings.default_city, "Bandung");
    assert_eq!(settings.default_number_pattern, "{seq}/X/{year}");
    assert_eq!(settings.default_date_locale, "id");
    assert_eq!(settings.footer_template, "Footer");
    assert_eq!(settings.default_page_size, "F4");
    assert_eq!(settings.default_font_family, "Arial");
    assert_eq!(settings.default_font_size_pt, 11);
    assert_eq!(settings.default_margins_mm.top, 5.0);
    assert_eq!(settings.default_margins_mm.right, 60.0);
    assert!(!settings.allow_print_export);
    assert!(settings.allow_docx_export);
}

#[laravel::test]
fn normalize_settings_rejects_invalid_values_and_margins() {
    let invalid_cases: Vec<(&str, DocumentSettingsInput)> = vec![
        (
            "city too long",
            DocumentSettingsInput {
                default_city: "a".repeat(101),
                ..allowed_input()
            },
        ),
        (
            "pattern too long",
            DocumentSettingsInput {
                default_number_pattern: "a".repeat(121),
                ..allowed_input()
            },
        ),
        (
            "footer too long",
            DocumentSettingsInput {
                footer_template: "a".repeat(201),
                ..allowed_input()
            },
        ),
        (
            "locale fr",
            DocumentSettingsInput {
                default_date_locale: "fr".to_owned(),
                ..allowed_input()
            },
        ),
        (
            "page letter",
            DocumentSettingsInput {
                default_page_size: "Letter".to_owned(),
                ..allowed_input()
            },
        ),
        (
            "font comic",
            DocumentSettingsInput {
                default_font_family: "Comic Sans MS".to_owned(),
                ..allowed_input()
            },
        ),
        (
            "size 13",
            DocumentSettingsInput {
                default_font_size_pt: 13,
                ..allowed_input()
            },
        ),
        (
            "size 10",
            DocumentSettingsInput {
                default_font_size_pt: 10,
                ..allowed_input()
            },
        ),
        (
            "both exports off",
            DocumentSettingsInput {
                allow_print_export: false,
                allow_docx_export: false,
                ..Default::default()
            },
        ),
        (
            "margin above max",
            DocumentSettingsInput {
                default_margins_mm: MarginsMm {
                    top: 20.0,
                    right: 20.0,
                    bottom: 20.0,
                    left: 60.5,
                },
                ..allowed_input()
            },
        ),
        (
            "margin below min",
            DocumentSettingsInput {
                default_margins_mm: MarginsMm {
                    top: 4.9,
                    right: 20.0,
                    bottom: 20.0,
                    left: 25.0,
                },
                ..allowed_input()
            },
        ),
        (
            "partial zero margins",
            DocumentSettingsInput {
                default_margins_mm: MarginsMm {
                    top: 0.0,
                    right: 20.0,
                    bottom: 20.0,
                    left: 25.0,
                },
                ..allowed_input()
            },
        ),
    ];

    for (label, input) in invalid_cases {
        assert_invalid(documents::normalize_and_validate_settings(input, 0), label);
    }

    let boundary = DocumentSettingsInput {
        default_city: "a".repeat(100),
        default_number_pattern: "a".repeat(120),
        footer_template: "a".repeat(200),
        default_margins_mm: MarginsMm {
            top: 5.0,
            right: 60.0,
            bottom: 5.0,
            left: 60.0,
        },
        ..allowed_input()
    };
    documents::normalize_and_validate_settings(boundary, 0).expect("boundary values accepted");
}

#[laravel::test]
fn normalize_settings_validates_and_normalizes_signatories() {
    let image_id = "01900000-0000-7000-8000-00000000ABCD";
    let input = DocumentSettingsInput {
        default_signatories: vec![
            SignatoryPresetDto {
                id: "  ".to_owned(),
                label: "   ".to_owned(),
                role_title: "  Kepala  ".to_owned(),
                signer_name: "  Budi  ".to_owned(),
                signer_nip: "  123  ".to_owned(),
                signature_image_asset_id: Some(format!("  {image_id}  ")),
                is_default: true,
            },
            SignatoryPresetDto {
                id: " wakil ".to_owned(),
                label: " Wakil ".to_owned(),
                role_title: " Wakil Kepala ".to_owned(),
                signer_name: " Siti ".to_owned(),
                signer_nip: String::new(),
                signature_image_asset_id: Some(String::new()),
                is_default: false,
            },
        ],
        ..allowed_input()
    };
    let settings = documents::normalize_and_validate_settings(input, 0).expect("signatories accepted");
    assert_eq!(settings.default_signatories.len(), 2);
    let first = &settings.default_signatories[0];
    assert!(first.id.starts_with("sig_"));
    assert_eq!(first.id.len(), 12);
    assert!(first.id[4..].chars().all(|character| character.is_ascii_hexdigit()));
    assert_eq!(first.label, "Kepala");
    assert_eq!(first.role_title, "Kepala");
    assert_eq!(first.signer_name, "Budi");
    assert_eq!(first.signer_nip, "123");
    assert_eq!(
        first.signature_image_asset_id.as_deref(),
        Some("01900000-0000-7000-8000-00000000abcd")
    );
    assert!(first.is_default);
    let second = &settings.default_signatories[1];
    assert_eq!(second.id, "wakil");
    assert_eq!(second.label, "Wakil");
    assert_eq!(second.signature_image_asset_id, None);

    let mut invalid: Vec<(&str, Vec<SignatoryPresetDto>)> = Vec::new();
    invalid.push((
        "more than 20",
        (0..21)
            .map(|index| signer(&format!("sig-{index}"), "Role", "Name"))
            .collect(),
    ));
    invalid.push((
        "duplicate ids",
        vec![signer("dup", "Role", "One"), signer("dup", "Role", "Two")],
    ));
    let mut first_default = signer("a", "Role", "One");
    first_default.is_default = true;
    let mut second_default = signer("b", "Role", "Two");
    second_default.is_default = true;
    invalid.push(("two defaults", vec![first_default, second_default]));
    invalid.push(("missing role", vec![signer("a", "  ", "Name")]));
    invalid.push(("missing name", vec![signer("a", "Role", "  ")]));
    invalid.push(("role too long", vec![signer("a", &"r".repeat(121), "Name")]));
    invalid.push(("name too long", vec![signer("a", "Role", &"n".repeat(121))]));
    let mut long_label = signer("a", "Role", "Name");
    long_label.label = "l".repeat(121);
    invalid.push(("label too long", vec![long_label]));
    let mut long_nip = signer("a", "Role", "Name");
    long_nip.signer_nip = "1".repeat(65);
    invalid.push(("nip too long", vec![long_nip]));
    invalid.push(("id too long", vec![signer(&"i".repeat(65), "Role", "Name")]));
    let mut bad_image = signer("a", "Role", "Name");
    bad_image.signature_image_asset_id = Some("not-a-uuid".to_owned());
    invalid.push(("bad image uuid", vec![bad_image]));

    for (label, signatories) in invalid {
        let input = DocumentSettingsInput {
            default_signatories: signatories,
            ..allowed_input()
        };
        assert_invalid(documents::normalize_and_validate_settings(input, 0), label);
    }
}

#[laravel::test]
fn normalize_letterhead_covers_layouts_banner_rules_and_clearing() {
    let default = documents::normalize_letterhead(&LetterheadDto::default()).expect("default letterhead");
    assert_eq!(default.layout, "left");
    assert_eq!(default.logo_size, "md");
    assert_eq!(default.border_style, "double");
    assert_eq!(default.preset, None);

    for layout in ["left", "center", "dual", "none", "header"] {
        let input = LetterheadDto {
            layout: format!("  {}  ", layout.to_ascii_uppercase()),
            logo_size: "SM".to_owned(),
            border_style: "SINGLE".to_owned(),
            preset: Some("feb-ui".to_owned()),
            banner_width_mm: Some(100.0),
            banner_height_mm: Some(20.0),
            banner_top_mm: Some(4.0),
            first_page_only: Some(true),
            line1: "  Line 1  ".to_owned(),
            line2: " Line 2 ".to_owned(),
            line3: " Line 3 ".to_owned(),
            ..Default::default()
        };
        let normalized = documents::normalize_letterhead(&input).expect("layout accepted");
        assert_eq!(normalized.layout, layout);
        assert_eq!(normalized.logo_size, "sm");
        assert_eq!(normalized.border_style, "single");
        assert_eq!(normalized.preset, None, "non-banner clears preset for {layout}");
        assert_eq!(normalized.line1, "Line 1");
        assert_eq!(normalized.line2, "Line 2");
        assert_eq!(normalized.line3, "Line 3");
        assert_eq!(normalized.first_page_only, Some(true));
    }

    let invalid_letterheads: Vec<(&str, LetterheadDto)> = vec![
        (
            "invalid layout",
            LetterheadDto {
                layout: "sidebar".to_owned(),
                ..Default::default()
            },
        ),
        (
            "invalid logo size",
            LetterheadDto {
                logo_size: "xl".to_owned(),
                ..Default::default()
            },
        ),
        (
            "invalid border",
            LetterheadDto {
                border_style: "dashed".to_owned(),
                ..Default::default()
            },
        ),
        (
            "invalid left logo",
            LetterheadDto {
                logo_left_asset_id: Some("nope".to_owned()),
                ..Default::default()
            },
        ),
        (
            "invalid right logo",
            LetterheadDto {
                logo_right_asset_id: Some("nope".to_owned()),
                ..Default::default()
            },
        ),
    ];
    for (label, input) in invalid_letterheads {
        let error = documents::normalize_letterhead(&input).expect_err(label);
        assert!(matches!(error, AppError::InvalidInput(_)), "{label}");
    }

    let left_logo = "01900000-0000-7000-8000-0000000000a1";
    let right_logo = "01900000-0000-7000-8000-0000000000a2";
    let banner_preset = documents::normalize_letterhead(&LetterheadDto {
        layout: "BANNER".to_owned(),
        preset: Some("  feb-ui  ".to_owned()),
        logo_left_asset_id: Some(left_logo.to_owned()),
        logo_right_asset_id: Some(right_logo.to_owned()),
        first_page_only: Some(true),
        ..Default::default()
    })
    .expect("banner preset accepted");
    assert_eq!(banner_preset.preset.as_deref(), Some("feb-ui"));
    assert_eq!(banner_preset.banner_width_mm, Some(188.65));
    assert_eq!(banner_preset.banner_height_mm, Some(22.05));
    assert_eq!(banner_preset.banner_top_mm, Some(4.0));
    assert_eq!(banner_preset.layout, "banner");
    assert_eq!(banner_preset.logo_left_asset_id.as_deref(), Some(left_logo));
    assert_eq!(banner_preset.logo_right_asset_id, None, "banner clears right logo");
    assert_eq!(banner_preset.first_page_only, Some(true));

    let banner_logo = documents::normalize_letterhead(&LetterheadDto {
        layout: "banner".to_owned(),
        logo_left_asset_id: Some(left_logo.to_owned()),
        banner_width_mm: Some(210.0),
        banner_height_mm: Some(48.0),
        banner_top_mm: Some(7.0),
        ..Default::default()
    })
    .expect("banner with left logo accepted");
    assert_eq!(banner_logo.preset, None);
    assert_eq!(banner_logo.banner_width_mm, Some(210.0));
    assert_eq!(banner_logo.banner_height_mm, Some(48.0));
    assert_eq!(banner_logo.banner_top_mm, Some(7.0));

    let invalid_banners: Vec<(&str, LetterheadDto)> = vec![
        (
            "banner without preset or logo",
            LetterheadDto {
                layout: "banner".to_owned(),
                ..Default::default()
            },
        ),
        (
            "banner unknown preset",
            LetterheadDto {
                layout: "banner".to_owned(),
                preset: Some("other-preset".to_owned()),
                ..Default::default()
            },
        ),
        (
            "banner width zero",
            LetterheadDto {
                layout: "banner".to_owned(),
                preset: Some("feb-ui".to_owned()),
                banner_width_mm: Some(0.0),
                ..Default::default()
            },
        ),
        (
            "banner width above max",
            LetterheadDto {
                layout: "banner".to_owned(),
                preset: Some("feb-ui".to_owned()),
                banner_width_mm: Some(210.5),
                ..Default::default()
            },
        ),
        (
            "banner height zero",
            LetterheadDto {
                layout: "banner".to_owned(),
                preset: Some("feb-ui".to_owned()),
                banner_height_mm: Some(0.0),
                ..Default::default()
            },
        ),
        (
            "banner height above max",
            LetterheadDto {
                layout: "banner".to_owned(),
                preset: Some("feb-ui".to_owned()),
                banner_height_mm: Some(48.5),
                ..Default::default()
            },
        ),
        (
            "banner negative top",
            LetterheadDto {
                layout: "banner".to_owned(),
                preset: Some("feb-ui".to_owned()),
                banner_top_mm: Some(-0.1),
                ..Default::default()
            },
        ),
        (
            "banner top does not fit",
            LetterheadDto {
                layout: "banner".to_owned(),
                preset: Some("feb-ui".to_owned()),
                banner_height_mm: Some(48.0),
                banner_top_mm: Some(8.0),
                ..Default::default()
            },
        ),
    ];
    for (label, input) in invalid_banners {
        let error = documents::normalize_letterhead(&input).expect_err(label);
        assert!(matches!(error, AppError::InvalidInput(_)), "{label}");
    }

    let ignored_for_non_banner = documents::normalize_letterhead(&LetterheadDto {
        layout: "left".to_owned(),
        preset: Some("unknown-preset".to_owned()),
        ..Default::default()
    })
    .expect("non-banner ignores preset");
    assert_eq!(ignored_for_non_banner.preset, None);
}

#[laravel::test]
async fn api_document_settings_require_token_and_enforce_read_and_feature_gates(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/v1/workspace/document-settings")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED")
        .assert_json_path("message", "Unauthenticated.");
    app.put("/api/v1/workspace/document-settings")
        .json(json!({ "expected_revision": 0, "allow_print_export": true }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let admin = app
        .get("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .await;
    admin
        .assert_ok()
        .assert_json_path("settings.revision", 0)
        .assert_json_path("settings.default_city", "Jakarta")
        .assert_json_path("settings.default_number_pattern", "{seq}/DOC/{year}")
        .assert_json_path("settings.default_date_locale", "en")
        .assert_json_path(
            "settings.footer_template",
            "{{workspace_name}} · Receipt {{receipt_number}}",
        )
        .assert_json_path("settings.default_page_size", "A4")
        .assert_json_path("settings.default_font_family", "Times New Roman")
        .assert_json_path("settings.default_font_size_pt", 12)
        .assert_json_path("settings.default_margins_mm.top", 20.0)
        .assert_json_path("settings.default_margins_mm.right", 20.0)
        .assert_json_path("settings.default_margins_mm.bottom", 20.0)
        .assert_json_path("settings.default_margins_mm.left", 25.0)
        .assert_json_path("settings.default_letterhead.layout", "left")
        .assert_json_path("settings.default_letterhead.logo_size", "md")
        .assert_json_path("settings.default_letterhead.border_style", "double")
        .assert_json_path("settings.default_letterhead.line1", "")
        .assert_json_missing_path("settings.default_letterhead.preset")
        .assert_json_path("settings.default_signatories", json!([]))
        .assert_json_path("settings.require_approved_before_issue", false)
        .assert_json_path("settings.require_letter_number", true)
        .assert_json_path("settings.allow_print_export", true)
        .assert_json_path("settings.allow_docx_export", true)
        .assert_json_path("settings.allow_docx_preview_when_disabled", false);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "doc-settings-editor-token").await?;
    app.get("/api/v1/workspace/document-settings")
        .token("doc-settings-editor-token")
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 0);

    for (role_id, permissions) in [
        ("doc_settings_responses", &["responses"][..]),
        ("doc_settings_approve", &["approve"][..]),
        ("doc_settings_settings", &["settings"][..]),
        ("doc_settings_edit", &["edit"][..]),
        ("doc_settings_users", &["users"][..]),
    ] {
        create_role(workspace_id, role_id, role_id, permissions).await?;
        let member = create_member(workspace_id, &format!("{role_id}@nuralink.test"), role_id, role_id, &[]).await?;
        create_api_token(member.user.id, workspace_id, &format!("{role_id}-token")).await?;
    }

    for token in [
        "doc_settings_responses-token",
        "doc_settings_approve-token",
        "doc_settings_settings-token",
        "doc_settings_edit-token",
    ] {
        app.get("/api/v1/workspace/document-settings")
            .token(token)
            .await
            .assert_ok()
            .assert_json_path("settings.revision", 0);
    }
    app.get("/api/v1/workspace/document-settings")
        .token("doc_settings_users-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put("/api/v1/workspace/document-settings")
        .token("doc_settings_settings-token")
        .json(json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "require_letter_number": true,
            "allow_docx_export": true,
            "default_city": "Depok"
        }))
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 1)
        .assert_json_path("settings.default_city", "Depok");

    set_feature_enabled(workspace_id, "documentStudio", false).await?;
    app.get("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    app.put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "allow_print_export": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    app.get("/api/v1/workspace/document-settings")
        .token("doc_settings_edit-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");

    Ok(())
}

#[laravel::test]
async fn api_admin_updates_document_settings_with_camel_aliases_and_revisions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "doc-settings-editor-token").await?;

    app.put("/api/v1/workspace/document-settings")
        .token("doc-settings-editor-token")
        .json(json!({ "expected_revision": 0, "allow_print_export": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    for body in [
        json!({ "allowPrintExport": true }),
        json!({ "expectedRevision": null, "allowPrintExport": true }),
    ] {
        app.put("/api/v1/workspace/document-settings")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT");
    }

    let minimal = app
        .put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "expectedRevision": 0, "allowPrintExport": true }))
        .await;
    minimal
        .assert_ok()
        .assert_json_path("settings.revision", 1)
        .assert_json_path("settings.default_city", "Jakarta")
        .assert_json_path("settings.default_number_pattern", "{seq}/DOC/{year}")
        .assert_json_path("settings.default_date_locale", "en")
        .assert_json_path("settings.default_page_size", "A4")
        .assert_json_path("settings.default_font_family", "Times New Roman")
        .assert_json_path("settings.default_font_size_pt", 12)
        .assert_json_path("settings.default_margins_mm.top", 20.0)
        .assert_json_path("settings.default_margins_mm.left", 25.0)
        .assert_json_path("settings.allow_print_export", true)
        .assert_json_path("settings.allow_docx_export", false);
    assert_eq!(minimal.json()["settings"]["default_letterhead"]["layout"], "left");

    app.get("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 1);

    let stored: Option<String> =
        db::query!("SELECT document_settings::text AS document_settings FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    let stored: serde_json::Value = serde_json::from_str(&stored.expect("workspace settings")).expect("valid json");
    assert_eq!(stored["revision"], 1);
    assert_eq!(stored["default_city"], "Jakarta");

    let image_id = "01900000-0000-7000-8000-0000000000b1";
    let rich = app
        .put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expectedRevision": 1,
            "defaultCity": "  Bandung  ",
            "defaultNumberPattern": "{seq}/UND/{roman_month}/{year}",
            "defaultDateLocale": "ID",
            "footerTemplate": "  {{workspace_name}} · Hai  ",
            "defaultPageSize": "F4",
            "defaultFontFamily": "Arial",
            "defaultFontSizePt": 11,
            "defaultMarginsMm": { "top": 5, "right": 60, "bottom": 15, "left": 25 },
            "defaultLetterhead": {
                "layout": "banner",
                "preset": "feb-ui",
                "bannerWidthMm": 188.65,
                "bannerHeightMm": 22.05,
                "bannerTopMm": 4,
                "firstPageOnly": true,
                "logoSize": "lg",
                "logoLeftAssetId": image_id,
                "logoRightAssetId": image_id,
                "line1": "  Pemkot  ",
                "line2": "  Dinas  ",
                "line3": "  Kota  ",
                "borderStyle": "single"
            },
            "defaultSignatories": [{
                "id": "",
                "label": "",
                "roleTitle": "  Kepala  ",
                "signerName": "  Budi  ",
                "signerNip": "  123  ",
                "signatureImageAssetId": image_id,
                "isDefault": true
            }],
            "requireApprovedBeforeIssue": true,
            "requireLetterNumber": true,
            "allowPrintExport": true,
            "allowDocxExport": false,
            "allowDocxPreviewWhenDisabled": true
        }))
        .await;
    rich.assert_ok()
        .assert_json_path("settings.revision", 2)
        .assert_json_path("settings.default_city", "Bandung")
        .assert_json_path("settings.default_number_pattern", "{seq}/UND/{roman_month}/{year}")
        .assert_json_path("settings.default_date_locale", "id")
        .assert_json_path("settings.footer_template", "{{workspace_name}} · Hai")
        .assert_json_path("settings.default_page_size", "F4")
        .assert_json_path("settings.default_font_family", "Arial")
        .assert_json_path("settings.default_font_size_pt", 11)
        .assert_json_path("settings.default_margins_mm.top", 5.0)
        .assert_json_path("settings.default_margins_mm.right", 60.0)
        .assert_json_path("settings.default_margins_mm.bottom", 15.0)
        .assert_json_path("settings.default_margins_mm.left", 25.0)
        .assert_json_path("settings.default_letterhead.layout", "banner")
        .assert_json_path("settings.default_letterhead.preset", "feb-ui")
        .assert_json_path("settings.default_letterhead.banner_width_mm", 188.65)
        .assert_json_path("settings.default_letterhead.banner_height_mm", 22.05)
        .assert_json_path("settings.default_letterhead.banner_top_mm", 4.0)
        .assert_json_path("settings.default_letterhead.first_page_only", true)
        .assert_json_path("settings.default_letterhead.logo_size", "lg")
        .assert_json_path("settings.default_letterhead.logo_left_asset_id", image_id)
        .assert_json_missing_path("settings.default_letterhead.logo_right_asset_id")
        .assert_json_path("settings.default_letterhead.line1", "Pemkot")
        .assert_json_path("settings.default_letterhead.line2", "Dinas")
        .assert_json_path("settings.default_letterhead.line3", "Kota")
        .assert_json_path("settings.default_letterhead.border_style", "single")
        .assert_json_path("settings.default_signatories.0.label", "Kepala")
        .assert_json_path("settings.default_signatories.0.role_title", "Kepala")
        .assert_json_path("settings.default_signatories.0.signer_name", "Budi")
        .assert_json_path("settings.default_signatories.0.signer_nip", "123")
        .assert_json_path("settings.default_signatories.0.signature_image_asset_id", image_id)
        .assert_json_path("settings.default_signatories.0.is_default", true)
        .assert_json_path("settings.require_approved_before_issue", true)
        .assert_json_path("settings.require_letter_number", true)
        .assert_json_path("settings.allow_print_export", true)
        .assert_json_path("settings.allow_docx_export", false)
        .assert_json_path("settings.allow_docx_preview_when_disabled", true);
    let body = rich.json();
    let signatory_id = body["settings"]["default_signatories"][0]["id"]
        .as_str()
        .expect("signatory id");
    assert!(signatory_id.starts_with("sig_"));
    assert_eq!(signatory_id.len(), 12);

    app.put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "allow_print_export": true }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");

    Ok(())
}

#[laravel::test]
async fn api_document_settings_rejects_invalid_payloads_and_malformed_json(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let many_signers: Vec<serde_json::Value> = (0..21)
        .map(|index| {
            json!({
                "id": format!("sig-{index}"),
                "role_title": "Role",
                "signer_name": "Name"
            })
        })
        .collect();
    let long_signatory_label = {
        let mut value = json!({
            "id": "a",
            "role_title": "Role",
            "signer_name": "Name"
        });
        value["label"] = json!("l".repeat(121));
        value
    };
    let cases = vec![
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_margins_mm": { "top": 999, "right": 20, "bottom": 20, "left": 25 }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_date_locale": "fr"
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": false,
            "allow_docx_export": false
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_page_size": "Letter"
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_font_family": "Comic Sans MS"
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_font_size_pt": 13
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_city": "a".repeat(101)
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_number_pattern": "a".repeat(121)
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "footer_template": "a".repeat(201)
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_letterhead": { "layout": "banner" }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_letterhead": { "layout": "banner", "preset": "feb-ui", "banner_width_mm": 211 }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_letterhead": { "layout": "banner", "preset": "feb-ui", "banner_height_mm": 49 }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_letterhead": { "layout": "banner", "preset": "feb-ui", "banner_height_mm": 48, "banner_top_mm": 8 }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_letterhead": { "layout": "sidebar" }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_letterhead": { "layout": "left", "logo_size": "xl" }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_letterhead": { "layout": "left", "border_style": "dashed" }
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_signatories": many_signers
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_signatories": [
                { "id": "dup", "role_title": "Role", "signer_name": "One" },
                { "id": "dup", "role_title": "Role", "signer_name": "Two" }
            ]
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_signatories": [
                { "id": "a", "role_title": "Role", "signer_name": "One", "is_default": true },
                { "id": "b", "role_title": "Role", "signer_name": "Two", "is_default": true }
            ]
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_signatories": [{ "id": "a", "role_title": " ", "signer_name": "Name" }]
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_signatories": [{ "id": "a", "role_title": "Role", "signer_name": " " }]
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_signatories": [long_signatory_label]
        }),
        json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "default_signatories": [{
                "id": "a",
                "role_title": "Role",
                "signer_name": "Name",
                "signature_image_asset_id": "not-a-uuid"
            }]
        }),
    ];

    for body in cases {
        app.put("/api/v1/workspace/document-settings")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT")
            .assert_json_path_where("message", |message: String| !message.is_empty());
    }

    app.put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    app.get("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 0);
    let stored: Option<String> =
        db::query!("SELECT document_settings::text AS document_settings FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored.as_deref(), Some("{}"));

    Ok(())
}

#[laravel::test]
async fn api_document_settings_are_isolated_per_workspace(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other Docs", "other-docs-settings").await?;
    let other_admin = create_member(other_workspace, "other.docs@nuralink.test", "Other Docs", "admin", &[]).await?;
    create_api_token(other_admin.user.id, other_workspace, "other-docs-settings-token").await?;

    app.put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "allow_docx_export": true,
            "default_city": "Bandung",
            "require_letter_number": true
        }))
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 1)
        .assert_json_path("settings.default_city", "Bandung");

    app.get("/api/v1/workspace/document-settings")
        .token("other-docs-settings-token")
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 0)
        .assert_json_path("settings.default_city", "Jakarta");

    app.put("/api/v1/workspace/document-settings")
        .token("other-docs-settings-token")
        .json(json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "allow_docx_export": true,
            "default_city": "Surabaya",
            "require_letter_number": true
        }))
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 1)
        .assert_json_path("settings.default_city", "Surabaya");

    app.get("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 1)
        .assert_json_path("settings.default_city", "Bandung");

    Ok(())
}

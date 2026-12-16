mod support;

use std::collections::HashSet;

use app::dto::documents::{
    DocumentBlockDto, DocumentTemplateDto, DocumentTemplateInput, FieldConditionDto, FieldRowDto, LetterheadDto,
    MarginsMm,
};
use app::dto::pages::FieldDto;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use app::services::documents;
use app::support::AppError;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{
    create_api_token, create_document_page, create_member, create_role, create_workspace, demo_id, seed_demo,
    set_feature_enabled,
};

fn fields() -> Vec<FieldDto> {
    let make = |id: &str, field_type: &str, sensitive: bool| FieldDto {
        id: id.to_owned(),
        field_type: field_type.to_owned(),
        label: id.to_owned(),
        sensitive,
        ..Default::default()
    };
    vec![
        make("x", "short", false),
        make("s", "short", true),
        make("h", "heading", false),
        make("m", "markdown", false),
        make("b", "break", false),
        make("p", "pin", false),
        make("d", "date", false),
        make("n", "number", false),
    ]
}

fn condition(field_id: &str, operator: &str, value: &str) -> FieldConditionDto {
    FieldConditionDto {
        field_id: field_id.to_owned(),
        operator: operator.to_owned(),
        value: value.to_owned(),
    }
}

fn block(block_type: &str) -> DocumentBlockDto {
    DocumentBlockDto {
        block_type: block_type.to_owned(),
        ..Default::default()
    }
}

fn base_input(name: &str, asset_id: Uuid) -> DocumentTemplateInput {
    DocumentTemplateInput {
        name: Some(name.to_owned()),
        asset_id: Some(asset_id),
        ..Default::default()
    }
}

fn assert_invalid_template(result: Result<DocumentTemplateDto, AppError>, label: &str) {
    let error = match result {
        Ok(template) => panic!("{label} should be rejected, got {template:?}"),
        Err(error) => error,
    };
    assert!(matches!(error, AppError::InvalidInput(_)), "{label}: {error:?}");
    assert_eq!(error.code(), "INVALID_INPUT", "{label}");
}

fn assert_blocks_invalid(blocks: Vec<DocumentBlockDto>, label: &str) {
    let asset_id = Uuid::nil();
    let mut input = base_input("Invalid blocks", asset_id);
    input.blocks = Some(blocks);
    let result = documents::normalize_and_validate_template(input, &documents::default_settings(), asset_id, &fields());
    assert_invalid_template(result, label);
}

async fn create_template(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/document-templates").token(token).json(body).await;
    response.assert_created();
    response.json()
}

fn template_id(response: &serde_json::Value) -> String {
    response["template"]["id"].as_str().expect("template id").to_owned()
}

async fn set_created_at(template_id: &str, timestamp: &str) -> laravel::Result<()> {
    let template_id = Uuid::parse_str(template_id).expect("valid template id");
    db::query!("UPDATE document_templates SET created_at = {timestamp}::timestamptz WHERE id = {template_id}")
        .update()
        .await?;
    Ok(())
}

#[laravel::test]
fn normalize_template_fills_defaults_from_settings() {
    let asset_id = Uuid::parse_str("00000000-0000-4000-8000-000000000001").expect("asset uuid");
    let settings = documents::default_settings();

    let template = documents::normalize_and_validate_template(
        base_input("  Surat Undangan  ", asset_id),
        &settings,
        asset_id,
        &fields(),
    )
    .expect("minimal template accepted");
    assert_eq!(template.workspace_id, Uuid::nil());
    assert_eq!(template.asset_id, asset_id);
    assert_eq!(template.owner_id, None);
    assert_eq!(template.name, "Surat Undangan");
    assert!(!template.is_default);
    assert!(template.is_active);
    assert_eq!(template.priority, 100);
    assert_eq!(template.purpose, "");
    assert_eq!(template.match_rule, None);
    assert_eq!(template.page_size, "A4");
    assert_eq!(template.font_family, "Times New Roman");
    assert_eq!(template.font_size_pt, 12);
    assert_eq!(
        template.margins_mm,
        MarginsMm {
            top: 20.0,
            right: 20.0,
            bottom: 20.0,
            left: 25.0
        }
    );
    assert_eq!(template.default_number_pattern, "{seq}/DOC/{year}");
    assert_eq!(template.letterhead, settings.default_letterhead);
    assert_eq!(template.letterhead_source, "workspace");
    assert_eq!(template.date_locale, "en");
    assert!(template.required_fields.is_empty());
    assert!(template.blocks.is_empty());
    assert_eq!(template.revision, 1);
    assert_eq!(template.updated_by, None);

    let mut custom = settings.clone();
    custom.default_page_size = "F4".to_owned();
    custom.default_font_family = "Arial".to_owned();
    custom.default_font_size_pt = 11;
    custom.default_margins_mm = MarginsMm {
        top: 10.0,
        right: 11.0,
        bottom: 12.0,
        left: 13.0,
    };
    custom.default_number_pattern = "{seq}/CUSTOM/{year}".to_owned();
    custom.default_date_locale = "id".to_owned();
    custom.default_letterhead = LetterheadDto {
        layout: "center".to_owned(),
        line1: "Kop Workspace".to_owned(),
        ..Default::default()
    };

    let template = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            name: Some("Ikut Settings".to_owned()),
            page_size: Some("   ".to_owned()),
            font_family: Some(String::new()),
            font_size_pt: Some(0),
            margins_mm: Some(MarginsMm::default()),
            default_number_pattern: Some(" ".to_owned()),
            date_locale: Some(String::new()),
            letterhead_source: Some(String::new()),
            ..base_input("", asset_id)
        },
        &custom,
        asset_id,
        &fields(),
    )
    .expect("settings inherited");
    assert_eq!(template.page_size, "F4");
    assert_eq!(template.font_family, "Arial");
    assert_eq!(template.font_size_pt, 11);
    assert_eq!(
        template.margins_mm,
        MarginsMm {
            top: 10.0,
            right: 11.0,
            bottom: 12.0,
            left: 13.0
        }
    );
    assert_eq!(template.default_number_pattern, "{seq}/CUSTOM/{year}");
    assert_eq!(template.date_locale, "id");
    assert_eq!(template.letterhead, custom.default_letterhead);
    assert_eq!(template.letterhead_source, "workspace");

    let overridden = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            name: Some("Override".to_owned()),
            page_size: Some("A4".to_owned()),
            font_family: Some("Times New Roman".to_owned()),
            font_size_pt: Some(12),
            margins_mm: Some(MarginsMm {
                top: 5.0,
                right: 6.0,
                bottom: 7.0,
                left: 8.0,
            }),
            default_number_pattern: Some("{seq}/OV/{year}".to_owned()),
            date_locale: Some("EN".to_owned()),
            ..base_input("", asset_id)
        },
        &custom,
        asset_id,
        &fields(),
    )
    .expect("explicit overrides accepted");
    assert_eq!(overridden.page_size, "A4");
    assert_eq!(overridden.font_family, "Times New Roman");
    assert_eq!(overridden.font_size_pt, 12);
    assert_eq!(overridden.margins_mm.top, 5.0);
    assert_eq!(overridden.margins_mm.left, 8.0);
    assert_eq!(overridden.default_number_pattern, "{seq}/OV/{year}");
    assert_eq!(overridden.date_locale, "en");
}

#[laravel::test]
fn normalize_template_validates_name_purpose_priority_and_scalars() {
    let asset_id = Uuid::nil();
    let settings = documents::default_settings();
    let run = |input: DocumentTemplateInput| {
        documents::normalize_and_validate_template(input, &settings, asset_id, &fields())
    };

    for (label, input) in [
        ("blank name", base_input("   ", asset_id)),
        ("long name", base_input(&"a".repeat(201), asset_id)),
    ] {
        assert_invalid_template(run(input), label);
    }

    let input = DocumentTemplateInput {
        purpose: Some(" SUPPORTING ".to_owned()),
        is_active: Some(true),
        is_default: Some(true),
        ..base_input("Lampiran", asset_id)
    };
    let template = run(input).expect("supporting accepted");
    assert_eq!(template.purpose, "supporting");
    assert!(!template.is_active);
    assert!(!template.is_default);

    let input = DocumentTemplateInput {
        purpose: Some("Reference".to_owned()),
        is_active: Some(true),
        is_default: Some(true),
        ..base_input("Referensi", asset_id)
    };
    let template = run(input).expect("reference accepted");
    assert_eq!(template.purpose, "reference");
    assert!(!template.is_active);
    assert!(!template.is_default);

    let input = DocumentTemplateInput {
        purpose: Some("attachment".to_owned()),
        ..base_input("Bad Purpose", asset_id)
    };
    assert_invalid_template(run(input), "invalid purpose");

    for (priority, expected) in [(None, 100), (Some(0), 100), (Some(1), 1), (Some(10_000), 10_000)] {
        let input = DocumentTemplateInput {
            priority,
            ..base_input("Priority", asset_id)
        };
        assert_eq!(run(input).expect("priority accepted").priority, expected);
    }
    for priority in [Some(-1), Some(10_001)] {
        let input = DocumentTemplateInput {
            priority,
            ..base_input("Bad Priority", asset_id)
        };
        assert_invalid_template(run(input), "priority out of range");
    }

    let invalid_cases: Vec<(&str, DocumentTemplateInput)> = vec![
        (
            "invalid page size",
            DocumentTemplateInput {
                page_size: Some("Letter".to_owned()),
                ..base_input("Bad Page", asset_id)
            },
        ),
        (
            "invalid font",
            DocumentTemplateInput {
                font_family: Some("Comic Sans".to_owned()),
                ..base_input("Bad Font", asset_id)
            },
        ),
        (
            "invalid font size",
            DocumentTemplateInput {
                font_size_pt: Some(13),
                ..base_input("Bad Size", asset_id)
            },
        ),
        (
            "invalid date locale",
            DocumentTemplateInput {
                date_locale: Some("fr".to_owned()),
                ..base_input("Bad Locale", asset_id)
            },
        ),
        (
            "partial zero margins",
            DocumentTemplateInput {
                margins_mm: Some(MarginsMm {
                    top: 0.0,
                    right: 20.0,
                    bottom: 20.0,
                    left: 25.0,
                }),
                ..base_input("Bad Margins", asset_id)
            },
        ),
        (
            "margin below range",
            DocumentTemplateInput {
                margins_mm: Some(MarginsMm {
                    top: 4.9,
                    right: 20.0,
                    bottom: 20.0,
                    left: 25.0,
                }),
                ..base_input("Low Margin", asset_id)
            },
        ),
        (
            "margin above range",
            DocumentTemplateInput {
                margins_mm: Some(MarginsMm {
                    top: 20.0,
                    right: 20.0,
                    bottom: 20.0,
                    left: 60.1,
                }),
                ..base_input("High Margin", asset_id)
            },
        ),
        (
            "pattern too long",
            DocumentTemplateInput {
                default_number_pattern: Some("a".repeat(121)),
                ..base_input("Long Pattern", asset_id)
            },
        ),
        (
            "invalid letterhead source",
            DocumentTemplateInput {
                letterhead_source: Some("media".to_owned()),
                ..base_input("Bad Head Source", asset_id)
            },
        ),
    ];
    for (label, input) in invalid_cases {
        assert_invalid_template(run(input), label);
    }
}

#[laravel::test]
fn normalize_template_handles_custom_letterhead_source() {
    let asset_id = Uuid::nil();
    let mut settings = documents::default_settings();
    settings.default_letterhead = LetterheadDto {
        layout: "header".to_owned(),
        line1: "Workspace Head".to_owned(),
        ..Default::default()
    };

    let workspace = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            letterhead_source: Some(" WORKSPACE ".to_owned()),
            letterhead: Some(LetterheadDto {
                layout: "bogus".to_owned(),
                ..Default::default()
            }),
            ..base_input("Workspace Source", asset_id)
        },
        &settings,
        asset_id,
        &fields(),
    )
    .expect("workspace source ignores input letterhead");
    assert_eq!(workspace.letterhead_source, "workspace");
    assert_eq!(workspace.letterhead, settings.default_letterhead);

    let custom = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            letterhead_source: Some("CUSTOM".to_owned()),
            letterhead: Some(LetterheadDto {
                layout: "center".to_owned(),
                logo_size: "sm".to_owned(),
                border_style: "none".to_owned(),
                line1: "  Kop Custom  ".to_owned(),
                ..Default::default()
            }),
            ..base_input("Custom Source", asset_id)
        },
        &settings,
        asset_id,
        &fields(),
    )
    .expect("custom source normalized");
    assert_eq!(custom.letterhead_source, "custom");
    assert_eq!(custom.letterhead.layout, "center");
    assert_eq!(custom.letterhead.logo_size, "sm");
    assert_eq!(custom.letterhead.border_style, "none");
    assert_eq!(custom.letterhead.line1, "Kop Custom");

    let invalid = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            letterhead_source: Some("custom".to_owned()),
            letterhead: Some(LetterheadDto {
                layout: "banner".to_owned(),
                ..Default::default()
            }),
            ..base_input("Bad Custom", asset_id)
        },
        &settings,
        asset_id,
        &fields(),
    );
    assert_invalid_template(invalid, "custom invalid banner");

    let default_custom = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            letterhead_source: Some("custom".to_owned()),
            ..base_input("Default Custom", asset_id)
        },
        &settings,
        asset_id,
        &fields(),
    )
    .expect("custom with missing letterhead uses defaults");
    assert_eq!(default_custom.letterhead, LetterheadDto::default());
}

#[laravel::test]
fn normalize_template_validates_required_fields_and_match_rule() {
    let asset_id = Uuid::nil();
    let settings = documents::default_settings();
    let input = DocumentTemplateInput {
        required_fields: Some(vec![" x ".to_owned(), String::new(), "   ".to_owned(), "n".to_owned()]),
        match_rule: Some(condition("  x ", " EQUALS ", "  GO  ")),
        ..base_input("Required", asset_id)
    };
    let template = documents::normalize_and_validate_template(input, &settings, asset_id, &fields())
        .expect("required fields and rule accepted");
    assert_eq!(template.required_fields, vec!["x".to_owned(), "n".to_owned()]);
    assert_eq!(
        template.match_rule,
        Some(FieldConditionDto {
            field_id: "x".to_owned(),
            operator: "equals".to_owned(),
            value: "GO".to_owned(),
        })
    );

    let blank_rule = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            match_rule: Some(condition("   ", "equals", "x")),
            ..base_input("No Rule", asset_id)
        },
        &settings,
        asset_id,
        &fields(),
    )
    .expect("blank match rule clears");
    assert_eq!(blank_rule.match_rule, None);

    let stale_rule = documents::normalize_and_validate_template(
        DocumentTemplateInput {
            match_rule: Some(condition("removed_field", "is_empty", "")),
            ..base_input("Stale Rule", asset_id)
        },
        &settings,
        asset_id,
        &fields(),
    )
    .expect("stale match rule allowed");
    assert_eq!(stale_rule.match_rule.expect("rule").field_id, "removed_field");

    for (label, required_fields, match_rule) in [
        ("unknown required field", Some(vec!["missing".to_owned()]), None),
        (
            "too many required fields",
            Some((0..61).map(|index| format!("f{index}")).collect()),
            None,
        ),
        ("invalid match operator", None, Some(condition("x", "between", "1"))),
        (
            "long match value",
            None,
            Some(condition("x", "equals", &"a".repeat(501))),
        ),
        ("sensitive match field", None, Some(condition("s", "is_empty", ""))),
        ("pin match field", None, Some(condition("p", "is_empty", ""))),
        ("heading match field", None, Some(condition("h", "is_empty", ""))),
        ("markdown match field", None, Some(condition("m", "is_empty", ""))),
        ("break match field", None, Some(condition("b", "is_empty", ""))),
    ] {
        let mut draft_fields = fields();
        let input = DocumentTemplateInput {
            required_fields,
            match_rule,
            ..base_input("Bad Rule", asset_id)
        };
        if matches!(label, "too many required fields") {
            draft_fields = (0..61)
                .map(|index| FieldDto {
                    id: format!("f{index}"),
                    field_type: "short".to_owned(),
                    label: "Field".to_owned(),
                    ..Default::default()
                })
                .collect();
        }
        let result = documents::normalize_and_validate_template(input, &settings, asset_id, &draft_fields);
        assert_invalid_template(result, label);
    }
}

#[laravel::test]
fn normalize_template_accepts_all_block_types_and_generates_unique_ids() {
    let asset_id = Uuid::nil();
    let settings = documents::default_settings();
    let signature_image = "01900000-0000-7000-8000-0000000000c1";

    let blocks = vec![
        DocumentBlockDto {
            id: "  custom  ".to_owned(),
            title: Some("  Judul  ".to_owned()),
            number_template: Some("  {seq}/X  ".to_owned()),
            attachment_label: Some("  Lampiran  ".to_owned()),
            condition: Some(condition(" x ", " EQUALS ", " go ")),
            ..block("title_number")
        },
        DocumentBlockDto {
            subject: Some("  Subjek  ".to_owned()),
            recipient_block: Some("  Yth.  ".to_owned()),
            show_date_right: Some(true),
            ..block("letter_meta")
        },
        DocumentBlockDto {
            body: Some("  Isi paragraf  ".to_owned()),
            start_new_page: Some(true),
            ..block("paragraph")
        },
        DocumentBlockDto {
            body: Some("Paragraf kedua".to_owned()),
            ..block("paragraph")
        },
        DocumentBlockDto {
            columns: Some(vec![" A ".to_owned(), " B ".to_owned()]),
            cells: Some(vec![vec!["1".to_owned(), "2".to_owned()]]),
            ..block("grid_table")
        },
        DocumentBlockDto {
            rows: Some(vec![FieldRowDto {
                id: String::new(),
                label: "  Baris  ".to_owned(),
                value_template: "{{x}}".to_owned(),
                condition: Some(condition("x", "contains", " a ")),
            }]),
            ..block("field_table")
        },
        DocumentBlockDto {
            role_title: Some("  Kepala  ".to_owned()),
            signer_name: Some("  Budi  ".to_owned()),
            signer_nip: Some("  123  ".to_owned()),
            city_template: Some("  {{issue_city}}  ".to_owned()),
            signature_image_asset_id: Some(format!("  {signature_image}  ")),
            omit_signature_date: Some(true),
            ..block("signature")
        },
        DocumentBlockDto {
            library_asset_id: Some(signature_image.to_owned()),
            caption: Some("  Foto  ".to_owned()),
            ..block("image")
        },
        DocumentBlockDto {
            items: Some(vec![" A ".to_owned(), String::new(), " B ".to_owned()]),
            ..block("tembusan")
        },
        block("spacer"),
    ];

    let input = DocumentTemplateInput {
        blocks: Some(blocks),
        ..base_input("Semua Blok", asset_id)
    };
    let template =
        documents::normalize_and_validate_template(input, &settings, asset_id, &fields()).expect("all blocks valid");
    assert_eq!(template.blocks.len(), 10);

    let mut ids: HashSet<String> = HashSet::new();
    for block in &template.blocks {
        assert!(!block.id.is_empty());
        assert!(ids.insert(block.id.clone()), "duplicate block id {}", block.id);
        if block.id.starts_with("blk-") {
            assert_eq!(block.id.len(), 12);
            assert!(block.id[4..].chars().all(|character| character.is_ascii_hexdigit()));
        }
    }
    assert_eq!(template.blocks[0].id, "custom");
    assert_eq!(template.blocks[0].title.as_deref(), Some("Judul"));
    assert_eq!(template.blocks[0].number_template.as_deref(), Some("{seq}/X"));
    assert_eq!(template.blocks[0].attachment_label.as_deref(), Some("Lampiran"));
    assert_eq!(
        template.blocks[0].condition.as_ref().expect("condition").operator,
        "equals"
    );
    assert_eq!(template.blocks[1].subject.as_deref(), Some("Subjek"));
    assert_eq!(template.blocks[1].recipient_block.as_deref(), Some("Yth."));
    assert_eq!(template.blocks[1].show_date_right, Some(true));
    assert_eq!(template.blocks[2].align.as_deref(), Some("justify"));
    assert_eq!(template.blocks[2].start_new_page, Some(true));
    assert!(template.blocks[3].id.starts_with("blk-"));
    assert_ne!(template.blocks[2].id, template.blocks[3].id);
    assert_eq!(
        template.blocks[4].columns.as_deref(),
        Some(&["A".to_owned(), "B".to_owned()][..])
    );
    assert_eq!(
        template.blocks[4].cells.as_deref(),
        Some(&[vec!["1".to_owned(), "2".to_owned()]][..])
    );
    let rows = template.blocks[5].rows.as_ref().expect("rows");
    assert_eq!(rows.len(), 1);
    assert!(rows[0].id.starts_with("row-"));
    assert_eq!(rows[0].id.len(), 12);
    assert!(rows[0].id[4..].chars().all(|character| character.is_ascii_hexdigit()));
    assert_eq!(rows[0].label, "Baris");
    assert_eq!(rows[0].condition.as_ref().expect("row condition").operator, "contains");
    assert_eq!(rows[0].condition.as_ref().expect("row condition").value, "a");
    assert_eq!(template.blocks[6].layout.as_deref(), Some("right"));
    assert_eq!(template.blocks[6].role_title.as_deref(), Some("Kepala"));
    assert_eq!(template.blocks[6].signer_name.as_deref(), Some("Budi"));
    assert_eq!(template.blocks[6].signer_nip.as_deref(), Some("123"));
    assert_eq!(template.blocks[6].city_template.as_deref(), Some("{{issue_city}}"));
    assert_eq!(template.blocks[6].omit_signature_date, Some(true));
    assert_eq!(
        template.blocks[6].signature_image_asset_id.as_deref(),
        Some(signature_image)
    );
    assert_eq!(template.blocks[7].library_asset_id.as_deref(), Some(signature_image));
    assert_eq!(template.blocks[7].caption.as_deref(), Some("Foto"));
    assert_eq!(template.blocks[7].width_mm, Some(50.0));
    assert_eq!(template.blocks[7].align.as_deref(), Some("center"));
    assert_eq!(
        template.blocks[8].items.as_deref(),
        Some(&["A".to_owned(), "B".to_owned()][..])
    );
    assert_eq!(template.blocks[9].size_mm, Some(8.0));

    let valid_choices = vec![
        DocumentBlockDto {
            align: Some("LEFT".to_owned()),
            ..block("paragraph")
        },
        DocumentBlockDto {
            align: Some("right".to_owned()),
            ..block("paragraph")
        },
        DocumentBlockDto {
            align: Some("center".to_owned()),
            ..block("paragraph")
        },
        DocumentBlockDto {
            layout: Some("left".to_owned()),
            ..block("signature")
        },
        DocumentBlockDto {
            layout: Some("dual".to_owned()),
            ..block("signature")
        },
        DocumentBlockDto {
            width_mm: Some(10.0),
            align: Some("right".to_owned()),
            ..block("image")
        },
        DocumentBlockDto {
            width_mm: Some(160.0),
            align: Some("left".to_owned()),
            ..block("image")
        },
        DocumentBlockDto {
            size_mm: Some(2.0),
            ..block("spacer")
        },
        DocumentBlockDto {
            size_mm: Some(60.0),
            ..block("spacer")
        },
    ];
    let input = DocumentTemplateInput {
        blocks: Some(valid_choices),
        ..base_input("Batas Blok", asset_id)
    };
    documents::normalize_and_validate_template(input, &settings, asset_id, &fields()).expect("boundaries accepted");
}

#[laravel::test]
fn normalize_template_rejects_invalid_blocks_and_conditions() {
    let mut many_blocks = Vec::new();
    for _ in 0..61 {
        many_blocks.push(block("paragraph"));
    }
    assert_blocks_invalid(many_blocks, "more than 60 blocks");

    assert_blocks_invalid(vec![block("video")], "unknown block type");
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            align: Some("middle".to_owned()),
            ..block("paragraph")
        }],
        "invalid paragraph align",
    );

    assert_blocks_invalid(vec![block("grid_table")], "grid missing columns");
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            columns: Some(vec!["A".to_owned()]),
            ..block("grid_table")
        }],
        "grid one column",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            columns: Some(vec![
                "A".to_owned(),
                "B".to_owned(),
                "C".to_owned(),
                "D".to_owned(),
                "E".to_owned(),
                "F".to_owned(),
                "G".to_owned(),
            ]),
            ..block("grid_table")
        }],
        "grid seven columns",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            columns: Some(vec!["A".to_owned(), " ".to_owned()]),
            ..block("grid_table")
        }],
        "grid empty column",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            columns: Some(vec!["A".to_owned(), "B".to_owned()]),
            cells: Some(vec![vec!["a".to_owned()]]),
            ..block("grid_table")
        }],
        "fixture 005 ragged grid row",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            columns: Some(vec!["A".to_owned(), "B".to_owned()]),
            cells: Some(vec![vec!["a".to_owned(), "b".to_owned()]; 101]),
            ..block("grid_table")
        }],
        "grid more than 100 rows",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            columns: Some(vec!["A".to_owned(), "B".to_owned()]),
            cells: Some(vec![vec!["a".repeat(501), "b".to_owned()]]),
            ..block("grid_table")
        }],
        "grid cell too large",
    );

    let fifty_one_rows: Vec<FieldRowDto> = (0..51)
        .map(|index| FieldRowDto {
            id: format!("r{index}"),
            label: "Label".to_owned(),
            value_template: String::new(),
            condition: None,
        })
        .collect();
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            rows: Some(fifty_one_rows),
            ..block("field_table")
        }],
        "field table more than 50 rows",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            rows: Some(vec![FieldRowDto {
                id: "r".to_owned(),
                label: "   ".to_owned(),
                value_template: String::new(),
                condition: None,
            }]),
            ..block("field_table")
        }],
        "field table blank label",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            rows: Some(vec![FieldRowDto {
                id: "r".to_owned(),
                label: "Label".to_owned(),
                value_template: String::new(),
                condition: Some(condition("s", "is_empty", "")),
            }]),
            ..block("field_table")
        }],
        "field table sensitive row condition",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            rows: Some(vec![FieldRowDto {
                id: "r".to_owned(),
                label: "Label".to_owned(),
                value_template: String::new(),
                condition: Some(condition("x", "bad-op", "")),
            }]),
            ..block("field_table")
        }],
        "field table invalid row condition operator",
    );

    assert_blocks_invalid(
        vec![DocumentBlockDto {
            layout: Some("middle".to_owned()),
            ..block("signature")
        }],
        "invalid signature layout",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            signature_image_asset_id: Some("not-a-uuid".to_owned()),
            ..block("signature")
        }],
        "signature invalid image uuid",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            width_mm: Some(9.9),
            ..block("image")
        }],
        "image width below min",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            width_mm: Some(160.1),
            ..block("image")
        }],
        "image width above max",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            align: Some("justify".to_owned()),
            ..block("image")
        }],
        "invalid image align",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            library_asset_id: Some("not-a-uuid".to_owned()),
            ..block("image")
        }],
        "image invalid library uuid",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            items: Some((0..31).map(|index| format!("Item {index}")).collect()),
            ..block("tembusan")
        }],
        "tembusan more than 30 items",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            size_mm: Some(1.9),
            ..block("spacer")
        }],
        "spacer below min",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            size_mm: Some(60.1),
            ..block("spacer")
        }],
        "spacer above max",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            condition: Some(condition("x", "between", "1")),
            ..block("paragraph")
        }],
        "invalid block condition operator",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            condition: Some(condition("x", "equals", &"a".repeat(501))),
            ..block("paragraph")
        }],
        "long block condition value",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            condition: Some(condition("x", "is_empty", &"a".repeat(501))),
            ..block("paragraph")
        }],
        "long is_empty condition value",
    );
    assert_blocks_invalid(
        vec![DocumentBlockDto {
            condition: Some(condition("s", "is_empty", "")),
            ..block("paragraph")
        }],
        "sensitive block condition fixture 004",
    );
    for restricted in ["s", "p", "h", "m", "b"] {
        assert_blocks_invalid(
            vec![DocumentBlockDto {
                condition: Some(condition(restricted, "equals", "x")),
                ..block("paragraph")
            }],
            "restricted condition field",
        );
    }
}

#[laravel::test]
async fn api_document_template_endpoints_require_token_and_enforce_permissions_and_feature_flag(
    app: Application,
) -> laravel::Result<()> {
    let missing_id = laravel::str::uuid7();
    app.get("/api/v1/document-templates").await.assert_unauthorized();
    app.post("/api/v1/document-templates")
        .json(json!({ "name": "No Token", "asset_id": missing_id }))
        .await
        .assert_unauthorized();
    app.get(format!("/api/v1/document-templates/{missing_id}"))
        .await
        .assert_unauthorized();
    app.put(format!("/api/v1/document-templates/{missing_id}"))
        .json(json!({ "name": "No Token", "expected_revision": 1 }))
        .await
        .assert_unauthorized();
    app.delete(format!("/api/v1/document-templates/{missing_id}?expected_revision=1"))
        .await
        .assert_unauthorized();

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let page_id = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Template Permissions",
        Some(DEMO_PROJECT_PRODI_ID),
    )
    .await;
    let admin_template = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Admin Template", "asset_id": page_id }),
    )
    .await;
    let admin_template_id = template_id(&admin_template);

    for (role_id, permissions) in [
        ("doc_tpl_responses", &["responses"][..]),
        ("doc_tpl_approve", &["approve"][..]),
        ("doc_tpl_edit", &["edit"][..]),
        ("doc_tpl_users", &["users"][..]),
    ] {
        create_role(workspace_id, role_id, role_id, permissions).await?;
        let member = create_member(
            workspace_id,
            &format!("{role_id}@nuralink.test"),
            role_id,
            role_id,
            &[prodi],
        )
        .await?;
        create_api_token(member.user.id, workspace_id, &format!("{role_id}-token")).await?;
    }

    app.get(format!("/api/v1/document-templates?asset_id={page_id}"))
        .token("doc_tpl_responses-token")
        .await
        .assert_ok()
        .assert_json_path("templates.0.id", admin_template_id.as_str());
    app.get(format!("/api/v1/document-templates/{admin_template_id}"))
        .token("doc_tpl_responses-token")
        .await
        .assert_ok()
        .assert_json_path("template.id", admin_template_id.as_str());
    app.post("/api/v1/document-templates")
        .token("doc_tpl_responses-token")
        .json(json!({ "name": "Nope", "asset_id": page_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(format!("/api/v1/document-templates/{admin_template_id}"))
        .token("doc_tpl_responses-token")
        .json(json!({ "name": "Nope", "expected_revision": 1 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!(
        "/api/v1/document-templates/{admin_template_id}?expected_revision=1"
    ))
    .token("doc_tpl_responses-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/document-templates")
        .token("doc_tpl_approve-token")
        .await
        .assert_ok();
    app.get(format!("/api/v1/document-templates/{admin_template_id}"))
        .token("doc_tpl_approve-token")
        .await
        .assert_ok();
    app.post("/api/v1/document-templates")
        .token("doc_tpl_approve-token")
        .json(json!({ "name": "Nope", "asset_id": page_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let edit_created = create_template(
        &app,
        "doc_tpl_edit-token",
        json!({ "name": "Edit Role Template", "asset_id": page_id }),
    )
    .await;
    let edit_template_id = template_id(&edit_created);
    app.put(format!("/api/v1/document-templates/{edit_template_id}"))
        .token("doc_tpl_edit-token")
        .json(json!({ "name": "Edited", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("template.name", "Edited")
        .assert_json_path("template.revision", 2);
    app.delete(format!(
        "/api/v1/document-templates/{edit_template_id}?expected_revision=2"
    ))
    .token("doc_tpl_edit-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/document-templates")
        .token("doc_tpl_users-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/document-templates/{admin_template_id}"))
        .token("doc_tpl_users-token")
        .await
        .assert_forbidden();
    app.post("/api/v1/document-templates")
        .token("doc_tpl_users-token")
        .json(json!({ "name": "Nope", "asset_id": page_id }))
        .await
        .assert_forbidden();

    set_feature_enabled(workspace_id, "documentStudio", false).await?;
    app.get("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    app.post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Off", "asset_id": page_id }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    app.get(format!("/api/v1/document-templates/{admin_template_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    app.put(format!("/api/v1/document-templates/{admin_template_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Off", "expected_revision": 1 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FEATURE_DISABLED");
    app.delete(format!(
        "/api/v1/document-templates/{admin_template_id}?expected_revision=1"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_forbidden()
    .assert_json_path("code", "FEATURE_DISABLED");

    Ok(())
}

#[laravel::test]
async fn api_creates_document_template_fixture_001_with_defaults_and_normalization(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Template Create", Some(DEMO_PROJECT_PRODI_ID)).await;

    let created = app
        .post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "  Sample  ", "assetId": page_id }))
        .await;
    created
        .assert_created()
        .assert_json_path("template.name", "Sample")
        .assert_json_path("template.workspace_id", DEMO_WORKSPACE_ID)
        .assert_json_path("template.asset_id", page_id.as_str())
        .assert_json_path("template.owner_id", DEMO_ADMIN_ID)
        .assert_json_path("template.updated_by", DEMO_ADMIN_ID)
        .assert_json_path("template.revision", 1)
        .assert_json_path("template.is_default", false)
        .assert_json_path("template.is_active", true)
        .assert_json_path("template.priority", 100)
        .assert_json_path("template.purpose", "")
        .assert_json_path("template.page_size", "A4")
        .assert_json_path("template.font_family", "Times New Roman")
        .assert_json_path("template.font_size_pt", 12)
        .assert_json_path("template.margins_mm.top", 20.0)
        .assert_json_path("template.margins_mm.right", 20.0)
        .assert_json_path("template.margins_mm.bottom", 20.0)
        .assert_json_path("template.margins_mm.left", 25.0)
        .assert_json_path("template.default_number_pattern", "{seq}/DOC/{year}")
        .assert_json_path("template.letterhead_source", "workspace")
        .assert_json_path("template.letterhead.layout", "left")
        .assert_json_path("template.letterhead.logo_size", "md")
        .assert_json_path("template.letterhead.border_style", "double")
        .assert_json_path("template.date_locale", "en")
        .assert_json_path("template.required_fields", json!([]))
        .assert_json_path("template.blocks", json!([]))
        .assert_json_missing_path("template.match_rule");
    let json = created.json();
    assert!(json["template"]["id"].is_string());
    assert!(json["template"]["created_at"].is_string());
    assert!(json["template"]["updated_at"].is_string());

    let created_lookup_id = Uuid::parse_str(template_id(&json).as_str()).expect("uuid");
    let stored_owner: Option<Option<Uuid>> =
        db::query!("SELECT owner_id FROM document_templates WHERE id = {created_lookup_id}")
            .select_one_as()
            .await?;
    assert_eq!(stored_owner, Some(Some(demo_id(DEMO_ADMIN_ID))));

    for (_label, body) in [
        ("missing asset", json!({ "name": "No Asset" })),
        (
            "invalid asset uuid",
            json!({ "name": "Bad Asset", "asset_id": "not-a-uuid" }),
        ),
        ("blank name", json!({ "name": "   ", "asset_id": page_id })),
        ("long name", json!({ "name": "a".repeat(201), "asset_id": page_id })),
        (
            "invalid purpose",
            json!({ "name": "Bad Purpose", "asset_id": page_id, "purpose": "attachment" }),
        ),
        (
            "priority too high",
            json!({ "name": "High", "asset_id": page_id, "priority": 10001 }),
        ),
        (
            "priority negative",
            json!({ "name": "Low", "asset_id": page_id, "priority": -1 }),
        ),
        (
            "unknown required field",
            json!({ "name": "Req", "asset_id": page_id, "required_fields": ["missing"] }),
        ),
        (
            "invalid letterhead source",
            json!({ "name": "Head", "asset_id": page_id, "letterhead_source": "media" }),
        ),
    ] {
        app.post("/api/v1/document-templates")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT");
    }

    let missing_asset = laravel::str::uuid7();
    app.post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Missing Asset", "asset_id": missing_asset }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    let supporting = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Lampiran",
            "asset_id": page_id,
            "purpose": " SUPPORTING ",
            "is_active": true,
            "is_default": true,
            "priority": 0
        }),
    )
    .await;
    assert_eq!(supporting["template"]["purpose"], "supporting");
    assert_eq!(supporting["template"]["is_active"], false);
    assert_eq!(supporting["template"]["is_default"], false);
    assert_eq!(supporting["template"]["priority"], 100);

    let reference = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Referensi",
            "asset_id": page_id,
            "purpose": "reference",
            "is_default": true,
            "priority": 5
        }),
    )
    .await;
    assert_eq!(reference["template"]["purpose"], "reference");
    assert_eq!(reference["template"]["is_active"], false);
    assert_eq!(reference["template"]["is_default"], false);
    assert_eq!(reference["template"]["priority"], 5);

    let required = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Required",
            "asset_id": page_id,
            "required_fields": [" x ", "", "n"]
        }),
    )
    .await;
    assert_eq!(required["template"]["required_fields"], json!(["x", "n"]));

    let custom_head = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Custom Head",
            "asset_id": page_id,
            "letterhead_source": "custom",
            "letterhead": {
                "layout": "center",
                "logo_size": "sm",
                "border_style": "none",
                "line1": "Kop Custom"
            }
        }),
    )
    .await;
    assert_eq!(custom_head["template"]["letterhead_source"], "custom");
    assert_eq!(custom_head["template"]["letterhead"]["layout"], "center");
    assert_eq!(custom_head["template"]["letterhead"]["line1"], "Kop Custom");

    app.post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "name": "Bad Custom Head",
            "asset_id": page_id,
            "letterhead_source": "custom",
            "letterhead": { "layout": "banner" }
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    let workspace_head = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Workspace Head",
            "asset_id": page_id,
            "letterhead_source": "workspace",
            "letterhead": { "layout": "bogus" }
        }),
    )
    .await;
    assert_eq!(workspace_head["template"]["letterhead"]["layout"], "left");

    let first_default = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Default One", "asset_id": page_id, "is_default": true }),
    )
    .await;
    let first_default_id = template_id(&first_default);
    assert_eq!(first_default["template"]["is_default"], true);

    let second_default = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Default Two", "asset_id": page_id, "is_default": true }),
    )
    .await;
    assert_eq!(second_default["template"]["is_default"], true);
    app.get(format!("/api/v1/document-templates/{first_default_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.is_default", false)
        .assert_json_path("template.revision", 2);

    Ok(())
}

#[laravel::test]
async fn api_creates_template_with_all_blocks_aliases_and_conditions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Template Blocks", Some(DEMO_PROJECT_PRODI_ID)).await;
    let image_id = "01900000-0000-7000-8000-0000000000d1";

    let created = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "All Blocks",
            "asset_id": page_id,
            "matchRule": { "fieldId": " x ", "operator": " EQUALS ", "value": " GO " },
            "requiredFields": [" x ", " n ", ""],
            "priority": 7,
            "blocks": [
                {
                    "type": "title_number",
                    "title": " Judul ",
                    "numberTemplate": " {seq}/X/{year} ",
                    "attachmentLabel": " Lampiran "
                },
                {
                    "type": "letter_meta",
                    "subject": " Subjek ",
                    "recipientBlock": " Yth. ",
                    "showDateRight": true
                },
                {
                    "type": "paragraph",
                    "body": " Isi ",
                    "align": "",
                    "startNewPage": true,
                    "condition": { "fieldId": "x", "operator": " equals ", "value": " go " }
                },
                {
                    "type": "grid_table",
                    "columns": [" A ", " B "],
                    "cells": [["1", "2"]]
                },
                {
                    "type": "field_table",
                    "rows": [{
                        "label": " Baris ",
                        "valueTemplate": "{{x}}",
                        "condition": { "fieldId": "x", "operator": "equals", "value": "GO" }
                    }]
                },
                {
                    "type": "signature",
                    "roleTitle": " Kepala ",
                    "signerName": " Budi ",
                    "signerNip": " 123 ",
                    "cityTemplate": " {{issue_city}} ",
                    "omitSignatureDate": true
                },
                {
                    "type": "image",
                    "libraryAssetId": image_id,
                    "caption": " Foto ",
                    "widthMm": 80,
                    "align": "left"
                },
                {
                    "type": "tembusan",
                    "items": [" A ", "", " B "]
                },
                {
                    "type": "spacer",
                    "sizeMm": 12
                }
            ]
        }),
    )
    .await;
    assert_eq!(created["template"]["match_rule"]["field_id"], "x");
    assert_eq!(created["template"]["match_rule"]["operator"], "equals");
    assert_eq!(created["template"]["match_rule"]["value"], "GO");
    assert_eq!(created["template"]["required_fields"], json!(["x", "n"]));
    assert_eq!(created["template"]["priority"], 7);
    let blocks = created["template"]["blocks"].as_array().expect("blocks");
    assert_eq!(blocks.len(), 9);
    let mut ids = HashSet::new();
    for block in blocks {
        let id = block["id"].as_str().expect("block id");
        assert!(!id.is_empty());
        assert!(ids.insert(id.to_owned()), "duplicate block id {id}");
    }
    assert!(blocks[0]["id"].as_str().expect("id").starts_with("blk-"));
    assert_eq!(blocks[0]["title"], "Judul");
    assert_eq!(blocks[0]["number_template"], "{seq}/X/{year}");
    assert_eq!(blocks[0]["attachment_label"], "Lampiran");
    assert_eq!(blocks[1]["subject"], "Subjek");
    assert_eq!(blocks[1]["recipient_block"], "Yth.");
    assert_eq!(blocks[1]["show_date_right"], true);
    assert_eq!(blocks[2]["align"], "justify");
    assert_eq!(blocks[2]["start_new_page"], true);
    assert_eq!(blocks[2]["condition"]["operator"], "equals");
    assert_eq!(blocks[3]["columns"], json!(["A", "B"]));
    assert_eq!(blocks[3]["cells"], json!([["1", "2"]]));
    let row = &blocks[4]["rows"][0];
    assert!(row["id"].as_str().expect("row id").starts_with("row-"));
    assert_eq!(row["label"], "Baris");
    assert_eq!(row["condition"]["operator"], "equals");
    assert_eq!(blocks[5]["layout"], "right");
    assert_eq!(blocks[5]["role_title"], "Kepala");
    assert_eq!(blocks[5]["signer_name"], "Budi");
    assert_eq!(blocks[5]["omit_signature_date"], true);
    assert_eq!(blocks[6]["library_asset_id"], image_id);
    assert_eq!(blocks[6]["width_mm"], 80.0);
    assert_eq!(blocks[6]["align"], "left");
    assert_eq!(blocks[7]["items"], json!(["A", "B"]));
    assert_eq!(blocks[8]["size_mm"], 12.0);

    let no_rule = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "No Rule",
            "asset_id": page_id,
            "match_rule": { "field_id": "   ", "operator": "equals", "value": "x" }
        }),
    )
    .await;
    assert!(no_rule["template"].get("match_rule").is_none());

    let custom_rule = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Custom Rule",
            "asset_id": page_id,
            "match_rule": { "field_id": "x", "operator": "CONTAINS", "value": " a " }
        }),
    )
    .await;
    assert_eq!(custom_rule["template"]["match_rule"]["operator"], "contains");
    assert_eq!(custom_rule["template"]["match_rule"]["value"], "a");

    Ok(())
}

#[laravel::test]
async fn api_create_template_rejects_invalid_blocks_and_conditions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Template Invalid", Some(DEMO_PROJECT_PRODI_ID)).await;

    let mut cases: Vec<(&str, serde_json::Value)> = Vec::new();
    cases.push((
        "unknown block type",
        json!({ "name": "A", "asset_id": page_id, "blocks": [{ "type": "video" }] }),
    ));
    cases.push((
        "ragged grid",
        json!({
            "name": "B",
            "asset_id": page_id,
            "blocks": [{
                "type": "grid_table",
                "columns": ["A", "B"],
                "cells": [["a"]]
            }]
        }),
    ));
    let many_blocks: Vec<serde_json::Value> = (0..61).map(|_| json!({ "type": "paragraph" })).collect();
    cases.push((
        "too many blocks",
        json!({ "name": "C", "asset_id": page_id, "blocks": many_blocks }),
    ));
    cases.push((
        "cell too large",
        json!({
            "name": "D",
            "asset_id": page_id,
            "blocks": [{
                "type": "grid_table",
                "columns": ["A", "B"],
                "cells": [["a".repeat(501), "b"]]
            }]
        }),
    ));
    cases.push((
        "image width low",
        json!({ "name": "E", "asset_id": page_id, "blocks": [{ "type": "image", "width_mm": 9.5 }] }),
    ));
    cases.push((
        "image width high",
        json!({ "name": "F", "asset_id": page_id, "blocks": [{ "type": "image", "width_mm": 160.5 }] }),
    ));
    cases.push((
        "spacer too small",
        json!({ "name": "G", "asset_id": page_id, "blocks": [{ "type": "spacer", "size_mm": 1.5 }] }),
    ));
    cases.push((
        "spacer too large",
        json!({ "name": "H", "asset_id": page_id, "blocks": [{ "type": "spacer", "size_mm": 61 }] }),
    ));
    let many_items: Vec<String> = (0..31).map(|index| format!("Item {index}")).collect();
    cases.push((
        "too many tembusan",
        json!({ "name": "I", "asset_id": page_id, "blocks": [{ "type": "tembusan", "items": many_items }] }),
    ));
    cases.push((
        "invalid condition operator",
        json!({
            "name": "J",
            "asset_id": page_id,
            "blocks": [{ "type": "paragraph", "condition": { "field_id": "x", "operator": "between", "value": "1" } }]
        }),
    ));
    cases.push((
        "condition value too long",
        json!({
            "name": "K",
            "asset_id": page_id,
            "blocks": [{ "type": "paragraph", "condition": { "field_id": "x", "operator": "equals", "value": "a".repeat(501) } }]
        }),
    ));
    cases.push((
        "sensitive condition field",
        json!({
            "name": "L",
            "asset_id": page_id,
            "blocks": [{ "type": "paragraph", "condition": { "field_id": "s", "operator": "is_empty", "value": "" } }]
        }),
    ));
    cases.push((
        "sensitive row condition field",
        json!({
            "name": "M",
            "asset_id": page_id,
            "blocks": [{
                "type": "field_table",
                "rows": [{
                    "label": "Baris",
                    "condition": { "field_id": "s", "operator": "equals", "value": "x" }
                }]
            }]
        }),
    ));
    cases.push((
        "paragraph align invalid",
        json!({ "name": "N", "asset_id": page_id, "blocks": [{ "type": "paragraph", "align": "middle" }] }),
    ));
    cases.push((
        "grid columns invalid",
        json!({ "name": "O", "asset_id": page_id, "blocks": [{ "type": "grid_table", "columns": ["A"] }] }),
    ));
    cases.push((
        "field row label blank",
        json!({
            "name": "P",
            "asset_id": page_id,
            "blocks": [{ "type": "field_table", "rows": [{ "label": "   " }] }]
        }),
    ));
    cases.push((
        "signature layout invalid",
        json!({ "name": "Q", "asset_id": page_id, "blocks": [{ "type": "signature", "layout": "middle" }] }),
    ));

    for (_label, body) in cases {
        app.post("/api/v1/document-templates")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT");
    }

    app.assert_database_count("document_templates", 0).await;
    Ok(())
}

#[laravel::test]
async fn api_template_defaults_follow_latest_workspace_settings(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Template Settings", Some(DEMO_PROJECT_PRODI_ID)).await;

    app.put("/api/v1/workspace/document-settings")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 0,
            "allow_print_export": true,
            "allow_docx_export": true,
            "require_letter_number": true,
            "default_city": "Bandung",
            "default_page_size": "F4",
            "default_font_family": "Arial",
            "default_font_size_pt": 11,
            "default_margins_mm": { "top": 10, "right": 11, "bottom": 12, "left": 13 },
            "default_number_pattern": "{seq}/NEW/{year}",
            "default_date_locale": "id",
            "default_letterhead": {
                "layout": "center",
                "line1": "Kop Baru",
                "logo_size": "sm",
                "border_style": "single"
            }
        }))
        .await
        .assert_ok()
        .assert_json_path("settings.revision", 1);

    let inherited = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Ikut Settings", "asset_id": page_id }),
    )
    .await;
    assert_eq!(inherited["template"]["page_size"], "F4");
    assert_eq!(inherited["template"]["font_family"], "Arial");
    assert_eq!(inherited["template"]["font_size_pt"], 11);
    assert_eq!(inherited["template"]["margins_mm"]["top"], 10.0);
    assert_eq!(inherited["template"]["margins_mm"]["right"], 11.0);
    assert_eq!(inherited["template"]["margins_mm"]["bottom"], 12.0);
    assert_eq!(inherited["template"]["margins_mm"]["left"], 13.0);
    assert_eq!(inherited["template"]["default_number_pattern"], "{seq}/NEW/{year}");
    assert_eq!(inherited["template"]["date_locale"], "id");
    assert_eq!(inherited["template"]["letterhead_source"], "workspace");
    assert_eq!(inherited["template"]["letterhead"]["layout"], "center");
    assert_eq!(inherited["template"]["letterhead"]["line1"], "Kop Baru");
    assert_eq!(inherited["template"]["letterhead"]["logo_size"], "sm");
    assert_eq!(inherited["template"]["letterhead"]["border_style"], "single");

    let zero_margins = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Zero Margins",
            "asset_id": page_id,
            "margins_mm": { "top": 0, "right": 0, "bottom": 0, "left": 0 }
        }),
    )
    .await;
    assert_eq!(zero_margins["template"]["margins_mm"]["top"], 10.0);

    let overridden = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Override",
            "asset_id": page_id,
            "page_size": "A4",
            "font_family": "Times New Roman",
            "font_size_pt": 12,
            "margins_mm": { "top": 5, "right": 6, "bottom": 7, "left": 8 },
            "default_number_pattern": "{seq}/OV/{year}",
            "date_locale": "en",
            "letterhead_source": "custom",
            "letterhead": {
                "layout": "header",
                "line1": "Kop Custom",
                "logo_size": "lg",
                "border_style": "none"
            },
            "priority": 7
        }),
    )
    .await;
    assert_eq!(overridden["template"]["page_size"], "A4");
    assert_eq!(overridden["template"]["font_family"], "Times New Roman");
    assert_eq!(overridden["template"]["font_size_pt"], 12);
    assert_eq!(overridden["template"]["margins_mm"]["top"], 5.0);
    assert_eq!(overridden["template"]["margins_mm"]["left"], 8.0);
    assert_eq!(overridden["template"]["default_number_pattern"], "{seq}/OV/{year}");
    assert_eq!(overridden["template"]["date_locale"], "en");
    assert_eq!(overridden["template"]["letterhead_source"], "custom");
    assert_eq!(overridden["template"]["letterhead"]["layout"], "header");
    assert_eq!(overridden["template"]["letterhead"]["line1"], "Kop Custom");
    assert_eq!(overridden["template"]["priority"], 7);

    Ok(())
}

#[laravel::test]
async fn api_lists_templates_ordered_filtered_scoped_and_isolated(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let page1 = create_document_page(&app, DEMO_API_TOKEN, "List Prodi", Some(DEMO_PROJECT_PRODI_ID)).await;
    let page2 = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "List Kemahasiswaan",
        Some(DEMO_PROJECT_KEMAHASISWAAN_ID),
    )
    .await;

    let a = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "A Late", "asset_id": page1, "priority": 200 }),
    )
    .await;
    let b = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "B Tie", "asset_id": page1, "priority": 50 }),
    )
    .await;
    let d = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "D Tie Supporting",
            "asset_id": page1,
            "priority": 50,
            "purpose": "supporting"
        }),
    )
    .await;
    let c = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "C Later", "asset_id": page1, "priority": 50 }),
    )
    .await;
    let e = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "E Other Page", "asset_id": page2, "priority": 10 }),
    )
    .await;

    let a_id = template_id(&a);
    let b_id = template_id(&b);
    let c_id = template_id(&c);
    let d_id = template_id(&d);
    let e_id = template_id(&e);
    set_created_at(&b_id, "2026-01-01T00:00:00Z").await?;
    set_created_at(&d_id, "2026-01-01T00:00:00Z").await?;
    set_created_at(&c_id, "2026-01-02T00:00:00Z").await?;

    let (tie_first, tie_second) = if b_id < d_id {
        ("B Tie", "D Tie Supporting")
    } else {
        ("D Tie Supporting", "B Tie")
    };
    let all_names = [tie_first, tie_second, "C Later", "A Late"];
    let active_names = [
        if tie_first == "B Tie" { "B Tie" } else { tie_second },
        "C Later",
        "A Late",
    ];

    let page1_list = app
        .get(format!("/api/v1/document-templates?asset_id={page1}"))
        .token(DEMO_API_TOKEN)
        .await;
    page1_list
        .assert_ok()
        .assert_json_path("templates.0.name", all_names[0])
        .assert_json_path("templates.1.name", all_names[1])
        .assert_json_path("templates.2.name", all_names[2])
        .assert_json_path("templates.3.name", all_names[3]);
    assert_eq!(page1_list.json()["templates"].as_array().expect("templates").len(), 4);

    app.get(format!("/api/v1/document-templates?assetId={page1}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("templates.0.name", all_names[0])
        .assert_json_path("templates.3.name", all_names[3]);

    for query in ["active_only=true", "active_only=1", "active_only=TRUE"] {
        let response = app
            .get(format!("/api/v1/document-templates?asset_id={page1}&{query}"))
            .token(DEMO_API_TOKEN)
            .await;
        response
            .assert_ok()
            .assert_json_path("templates.0.name", active_names[0])
            .assert_json_path("templates.1.name", active_names[1])
            .assert_json_path("templates.2.name", active_names[2]);
        assert_eq!(response.json()["templates"].as_array().expect("templates").len(), 3);
    }

    let unscoped = app.get("/api/v1/document-templates").token(DEMO_API_TOKEN).await;
    unscoped
        .assert_ok()
        .assert_json_path("templates.0.name", "E Other Page")
        .assert_json_path("templates.0.id", e_id.as_str());
    assert_eq!(unscoped.json()["templates"].as_array().expect("templates").len(), 5);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "doc-tpl-editor-token").await?;
    let editor_unscoped = app
        .get("/api/v1/document-templates")
        .token("doc-tpl-editor-token")
        .await;
    editor_unscoped.assert_ok();
    assert_eq!(
        editor_unscoped.json()["templates"].as_array().expect("templates").len(),
        4
    );
    assert!(
        !editor_unscoped.text().contains("E Other Page"),
        "editor does not see kemahasiswaan page template"
    );
    app.get(format!("/api/v1/document-templates?asset_id={page2}"))
        .token("doc-tpl-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get("/api/v1/document-templates?asset_id=not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing_asset = laravel::str::uuid7();
    app.get(format!("/api/v1/document-templates?asset_id={missing_asset}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let other_workspace = create_workspace("Other Templates", "other-templates").await?;
    let other_admin = create_member(
        other_workspace,
        "other.templates@nuralink.test",
        "Other Templates",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-templates-token").await?;
    let other_page = create_document_page(&app, "other-templates-token", "Other Page", None).await;
    let other_template = create_template(
        &app,
        "other-templates-token",
        json!({ "name": "Other WS Template", "asset_id": other_page }),
    )
    .await;
    let other_template_id = template_id(&other_template);

    let demo_unscoped = app.get("/api/v1/document-templates").token(DEMO_API_TOKEN).await;
    assert!(demo_unscoped.json()["templates"].as_array().expect("templates").len() == 5);
    assert!(!demo_unscoped.text().contains("Other WS Template"));
    app.get(format!("/api/v1/document-templates?asset_id={other_page}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post("/api/v1/document-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Foreign Asset", "asset_id": other_page }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/document-templates/{other_template_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/document-templates?asset_id={page1}"))
        .token("other-templates-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/document-templates/{c_id}"))
        .token("other-templates-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.delete(format!("/api/v1/document-templates/{a_id}?expected_revision=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("deleted", true);
    let after_delete = app
        .get(format!("/api/v1/document-templates?asset_id={page1}"))
        .token(DEMO_API_TOKEN)
        .await;
    after_delete.assert_ok();
    assert_eq!(after_delete.json()["templates"].as_array().expect("templates").len(), 3);
    assert!(!after_delete.text().contains("A Late"));
    let active_after_delete = app
        .get(format!("/api/v1/document-templates?asset_id={page1}&active_only=true"))
        .token(DEMO_API_TOKEN)
        .await;
    assert_eq!(
        active_after_delete.json()["templates"]
            .as_array()
            .expect("templates")
            .len(),
        2
    );

    Ok(())
}

#[laravel::test]
async fn api_gets_template_detail_and_enforces_ids_and_project_access(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let page_prodi = create_document_page(&app, DEMO_API_TOKEN, "Detail Prodi", Some(DEMO_PROJECT_PRODI_ID)).await;
    let page_kemahasiswaan = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Detail Kemahasiswaan",
        Some(DEMO_PROJECT_KEMAHASISWAAN_ID),
    )
    .await;

    let prodi_template = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Prodi Template", "asset_id": page_prodi }),
    )
    .await;
    let prodi_template_id = template_id(&prodi_template);
    let kemahasiswaan_template = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Kemahasiswaan Template", "asset_id": page_kemahasiswaan }),
    )
    .await;
    let kemahasiswaan_template_id = template_id(&kemahasiswaan_template);

    app.get(format!("/api/v1/document-templates/{prodi_template_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.id", prodi_template_id.as_str())
        .assert_json_path("template.name", "Prodi Template")
        .assert_json_path("template.asset_id", page_prodi.as_str());

    app.get("/api/v1/document-templates/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.put("/api/v1/document-templates/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Nope", "expected_revision": 1 }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.delete("/api/v1/document-templates/not-a-uuid?expected_revision=1")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing_id = laravel::str::uuid7();
    app.get(format!("/api/v1/document-templates/{missing_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.put(format!("/api/v1/document-templates/{missing_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Nope", "expected_revision": 1 }))
        .await
        .assert_not_found();
    app.delete(format!("/api/v1/document-templates/{missing_id}?expected_revision=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found();

    app.put(format!("/api/v1/document-templates/{prodi_template_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Missing Revision" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.put(format!("/api/v1/document-templates/{prodi_template_id}"))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "doc-tpl-editor-token").await?;
    app.get(format!("/api/v1/document-templates/{prodi_template_id}"))
        .token("doc-tpl-editor-token")
        .await
        .assert_ok();
    app.get(format!("/api/v1/document-templates/{kemahasiswaan_template_id}"))
        .token("doc-tpl-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/document-templates?asset_id={page_kemahasiswaan}"))
        .token("doc-tpl-editor-token")
        .await
        .assert_forbidden();
    app.post("/api/v1/document-templates")
        .token("doc-tpl-editor-token")
        .json(json!({ "name": "Forbidden Page", "asset_id": page_kemahasiswaan }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(format!("/api/v1/document-templates/{kemahasiswaan_template_id}"))
        .token("doc-tpl-editor-token")
        .json(json!({ "name": "Forbidden Update", "expected_revision": 1 }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!(
        "/api/v1/document-templates/{kemahasiswaan_template_id}?expected_revision=1"
    ))
    .token("doc-tpl-editor-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    let editor_template = create_template(
        &app,
        "doc-tpl-editor-token",
        json!({ "name": "Editor Own", "asset_id": page_prodi }),
    )
    .await;
    let editor_template_id = template_id(&editor_template);
    assert_eq!(editor_template["template"]["owner_id"], DEMO_EDITOR_ID);
    app.put(format!("/api/v1/document-templates/{editor_template_id}"))
        .token("doc-tpl-editor-token")
        .json(json!({ "name": "Editor Updated", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("template.name", "Editor Updated")
        .assert_json_path("template.revision", 2)
        .assert_json_path("template.updated_by", DEMO_EDITOR_ID)
        .assert_json_path("template.owner_id", DEMO_EDITOR_ID);

    app.put(format!("/api/v1/document-templates/{prodi_template_id}"))
        .token("doc-tpl-editor-token")
        .json(json!({ "name": "Admin Template Updated", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("template.revision", 2)
        .assert_json_path("template.updated_by", DEMO_EDITOR_ID)
        .assert_json_path("template.owner_id", DEMO_ADMIN_ID);

    app.delete(format!(
        "/api/v1/document-templates/{prodi_template_id}?expected_revision=2"
    ))
    .token("doc-tpl-editor-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/document-templates/{prodi_template_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.name", "Admin Template Updated");

    app.delete(format!(
        "/api/v1/document-templates/{editor_template_id}?expected_revision=2"
    ))
    .token("doc-tpl-editor-token")
    .await
    .assert_ok()
    .assert_json_path("deleted", true);

    Ok(())
}

#[laravel::test]
async fn api_updates_template_fixture_002_003_default_switching_and_asset_locking(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page1 = create_document_page(&app, DEMO_API_TOKEN, "Update Prodi", Some(DEMO_PROJECT_PRODI_ID)).await;
    let page2 = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Update Kemahasiswaan",
        Some(DEMO_PROJECT_KEMAHASISWAAN_ID),
    )
    .await;

    let a = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "A", "asset_id": page1, "is_default": true, "priority": 1 }),
    )
    .await;
    let a_id = template_id(&a);
    for (expected, name) in [(1, "A2"), (2, "A3"), (3, "A4")] {
        app.put(format!("/api/v1/document-templates/{a_id}"))
            .token(DEMO_API_TOKEN)
            .json(json!({ "expected_revision": expected, "name": name, "is_default": true, "priority": 1 }))
            .await
            .assert_ok()
            .assert_json_path("template.revision", expected + 1)
            .assert_json_path("template.is_default", true);
    }
    app.get(format!("/api/v1/document-templates/{a_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.revision", 4)
        .assert_json_path("template.is_default", true);

    let b = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "B", "asset_id": page1, "priority": 2 }),
    )
    .await;
    let b_id = template_id(&b);
    app.put(format!("/api/v1/document-templates/{b_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "name": "B2", "priority": 2 }))
        .await
        .assert_ok()
        .assert_json_path("template.revision", 2)
        .assert_json_path("template.is_default", false);

    app.put(format!("/api/v1/document-templates/{b_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expectedRevision": 2, "isDefault": true, "name": "Next" }))
        .await
        .assert_ok()
        .assert_json_path("template.revision", 3)
        .assert_json_path("template.is_default", true)
        .assert_json_path("template.name", "Next")
        .assert_json_path("template.updated_by", DEMO_ADMIN_ID);
    app.get(format!("/api/v1/document-templates/{a_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.is_default", false)
        .assert_json_path("template.revision", 5);

    let c = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Other Page Default", "asset_id": page2, "is_default": true }),
    )
    .await;
    let c_id = template_id(&c);
    assert_eq!(c["template"]["is_default"], true);

    let d = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Page One Default", "asset_id": page1, "is_default": true }),
    )
    .await;
    let _d_id = template_id(&d);
    app.get(format!("/api/v1/document-templates/{b_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.is_default", false)
        .assert_json_path("template.revision", 4);
    app.get(format!("/api/v1/document-templates/{c_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.is_default", true)
        .assert_json_path("template.revision", 1);

    let e = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "E", "asset_id": page1, "priority": 3 }),
    )
    .await;
    let e_id = template_id(&e);
    app.put(format!("/api/v1/document-templates/{e_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "name": "E2", "priority": 3 }))
        .await
        .assert_ok()
        .assert_json_path("template.revision", 2);
    app.put(format!("/api/v1/document-templates/{e_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "name": "Stale", "priority": 3 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");

    app.put(format!("/api/v1/document-templates/{e_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "   ", "expected_revision": 2 }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    let moved = app
        .put(format!("/api/v1/document-templates/{e_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "name": "E3",
            "priority": 3,
            "asset_id": page2
        }))
        .await;
    moved
        .assert_ok()
        .assert_json_path("template.name", "E3")
        .assert_json_path("template.revision", 3)
        .assert_json_path("template.asset_id", page1.as_str());

    Ok(())
}

#[laravel::test]
async fn api_deletes_template_with_soft_delete_revisions_and_aliases(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Delete Template", Some(DEMO_PROJECT_PRODI_ID)).await;

    let t1 = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Delete Query", "asset_id": page_id, "is_default": true, "is_active": true }),
    )
    .await;
    let t1_id = template_id(&t1);
    app.delete(format!("/api/v1/document-templates/{t1_id}?expected_revision=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "deleted": true }));
    app.get(format!("/api/v1/document-templates/{t1_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.delete(format!("/api/v1/document-templates/{t1_id}?expected_revision=2"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found();
    let t1_uuid = Uuid::parse_str(&t1_id).expect("uuid");
    let deleted_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM document_templates WHERE id = {t1_uuid} AND deleted_at IS NOT NULL")
            .select_one_as()
            .await?;
    assert_eq!(deleted_count, Some(1));
    let stored_deleted_by: Option<Option<Uuid>> =
        db::query!("SELECT deleted_by FROM document_templates WHERE id = {t1_uuid}")
            .select_one_as()
            .await?;
    assert_eq!(stored_deleted_by, Some(Some(demo_id(DEMO_ADMIN_ID))));
    let stored_default: Option<bool> = db::query!("SELECT is_default FROM document_templates WHERE id = {t1_uuid}")
        .select_one_as()
        .await?;
    let stored_active: Option<bool> = db::query!("SELECT is_active FROM document_templates WHERE id = {t1_uuid}")
        .select_one_as()
        .await?;
    let stored_revision: Option<i32> = db::query!("SELECT revision FROM document_templates WHERE id = {t1_uuid}")
        .select_one_as()
        .await?;
    assert_eq!(stored_default, Some(false));
    assert_eq!(stored_active, Some(false));
    assert_eq!(stored_revision, Some(2));
    let listed = app
        .get(format!("/api/v1/document-templates?asset_id={page_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    listed.assert_ok().assert_json_path("templates", json!([]));

    let t2 = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Delete Camel Query", "asset_id": page_id }),
    )
    .await;
    app.delete(format!(
        "/api/v1/document-templates/{}?expectedRevision=1",
        template_id(&t2)
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok();

    let t3 = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Delete Body", "asset_id": page_id }),
    )
    .await;
    app.delete(format!("/api/v1/document-templates/{}", template_id(&t3)))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expectedRevision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("deleted", true);

    let t4 = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Delete Snake Body", "asset_id": page_id }),
    )
    .await;
    app.delete(format!("/api/v1/document-templates/{}", template_id(&t4)))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1 }))
        .await
        .assert_ok();

    for (label, request) in [
        ("no revision", "none"),
        ("empty body", "empty"),
        ("null revision", "null"),
        ("bad query", "bad"),
    ] {
        let t = create_template(
            &app,
            DEMO_API_TOKEN,
            json!({ "name": format!("Missing Revision {label}"), "asset_id": page_id }),
        )
        .await;
        let id = template_id(&t);
        let response = match request {
            "none" => {
                app.delete(format!("/api/v1/document-templates/{id}"))
                    .token(DEMO_API_TOKEN)
                    .await
            }
            "empty" => {
                app.delete(format!("/api/v1/document-templates/{id}"))
                    .token(DEMO_API_TOKEN)
                    .json(json!({}))
                    .await
            }
            "null" => {
                app.delete(format!("/api/v1/document-templates/{id}"))
                    .token(DEMO_API_TOKEN)
                    .json(json!({ "expectedRevision": null }))
                    .await
            }
            _ => {
                app.delete(format!("/api/v1/document-templates/{id}?expectedRevision=abc"))
                    .token(DEMO_API_TOKEN)
                    .await
            }
        };
        response.assert_bad_request().assert_json_path("code", "INVALID_INPUT");
    }

    let stale = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Stale Delete", "asset_id": page_id }),
    )
    .await;
    let stale_id = template_id(&stale);
    app.put(format!("/api/v1/document-templates/{stale_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Stale Delete Updated", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("template.revision", 2);
    app.delete(format!("/api/v1/document-templates/{stale_id}?expected_revision=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");
    app.get(format!("/api/v1/document-templates/{stale_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("template.revision", 2);

    let legacy = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Legacy Negative", "asset_id": page_id }),
    )
    .await;
    app.delete(format!(
        "/api/v1/document-templates/{}?expected_revision=-1",
        template_id(&legacy)
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("deleted", true);

    app.delete("/api/v1/document-templates/not-a-uuid?expected_revision=1")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing_id = laravel::str::uuid7();
    app.delete(format!("/api/v1/document-templates/{missing_id}?expected_revision=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn api_delete_template_enforces_ownership_and_delete_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let page_id = create_document_page(&app, DEMO_API_TOKEN, "Delete Ownership", Some(DEMO_PROJECT_PRODI_ID)).await;
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "doc-tpl-editor-token").await?;

    let admin_template = create_template(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Admin Owned", "asset_id": page_id }),
    )
    .await;
    let admin_template_id = template_id(&admin_template);
    app.delete(format!(
        "/api/v1/document-templates/{admin_template_id}?expected_revision=1"
    ))
    .token("doc-tpl-editor-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/document-templates/{admin_template_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let editor_template = create_template(
        &app,
        "doc-tpl-editor-token",
        json!({ "name": "Editor Owned", "asset_id": page_id }),
    )
    .await;
    let editor_template_id = template_id(&editor_template);
    app.delete(format!(
        "/api/v1/document-templates/{editor_template_id}?expected_revision=1"
    ))
    .token("doc-tpl-editor-token")
    .await
    .assert_ok()
    .assert_json_path("deleted", true);

    let editor_template_two = create_template(
        &app,
        "doc-tpl-editor-token",
        json!({ "name": "Editor Owned Two", "asset_id": page_id }),
    )
    .await;
    app.delete(format!(
        "/api/v1/document-templates/{}?expected_revision=1",
        template_id(&editor_template_two)
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("deleted", true);

    create_role(workspace_id, "doc_tpl_delete_own", "Delete Own", &["deleteOwn"]).await?;
    let custom = create_member(
        workspace_id,
        "delete.own@nuralink.test",
        "Delete Own",
        "doc_tpl_delete_own",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(custom.user.id, workspace_id, "doc-tpl-delete-own-token").await?;
    app.delete(format!(
        "/api/v1/document-templates/{admin_template_id}?expected_revision=1"
    ))
    .token("doc-tpl-delete-own-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    let other_workspace = create_workspace("Other Delete", "other-delete").await?;
    let other_admin = create_member(
        other_workspace,
        "other.delete@nuralink.test",
        "Other Delete",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-delete-token").await?;
    app.delete(format!(
        "/api/v1/document-templates/{admin_template_id}?expected_revision=1"
    ))
    .token("other-delete-token")
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

use std::collections::BTreeMap;

use app::dto::documents::{DocumentTemplateDto, FieldConditionDto, LetterheadDto, MarginsMm};
use app::dto::pages::FieldDto;
use app::services::documents;
use app::support::AppError;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Value, json};

fn condition(field_id: &str, operator: &str, value: &str) -> FieldConditionDto {
    FieldConditionDto {
        field_id: field_id.to_owned(),
        operator: operator.to_owned(),
        value: value.to_owned(),
    }
}

fn answers(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn timestamp(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

fn template(id: &str, priority: i32, created_at: &str) -> DocumentTemplateDto {
    DocumentTemplateDto {
        id: Uuid::parse_str(id).expect("valid template uuid"),
        workspace_id: Uuid::nil(),
        asset_id: Uuid::nil(),
        owner_id: None,
        name: format!("Template {id}"),
        is_default: false,
        is_active: true,
        priority,
        match_rule: None,
        page_size: "A4".to_owned(),
        font_family: "Times New Roman".to_owned(),
        font_size_pt: 12,
        margins_mm: MarginsMm {
            top: 20.0,
            right: 20.0,
            bottom: 20.0,
            left: 25.0,
        },
        default_number_pattern: "{seq}/DOC/{year}".to_owned(),
        letterhead: LetterheadDto::default(),
        letterhead_source: "workspace".to_owned(),
        date_locale: "en".to_owned(),
        purpose: String::new(),
        required_fields: Vec::new(),
        blocks: Vec::new(),
        revision: 1,
        created_at: timestamp(created_at),
        updated_at: timestamp(created_at),
        updated_by: None,
    }
}

fn template_ids(selected: &Option<documents::RecommendedTemplate>) -> Option<(String, bool)> {
    selected
        .as_ref()
        .map(|recommended| (recommended.template.id.to_string(), recommended.matched))
}

fn normalize_condition(
    condition: &FieldConditionDto,
    fields: &[FieldDto],
) -> Result<Option<FieldConditionDto>, AppError> {
    documents::normalize_condition(condition, fields)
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

#[laravel::test]
fn normalize_condition_handles_blank_fields_operators_values_and_security() {
    let fields = vec![
        field("x", "short", false),
        field("s", "short", true),
        field("pin", "pin", false),
        field("note", "markdown", false),
        field("head", "heading", false),
        field("gap", "break", false),
        field("secret", "sensitive", false),
        field("upload", "file", false),
    ];

    assert_eq!(
        normalize_condition(&condition("  ", "equals", "x"), &fields).expect("blank"),
        None
    );
    assert_eq!(
        normalize_condition(&condition("", "broken-op", ""), &fields).expect("blank ignores op"),
        None
    );

    let normalized = normalize_condition(&condition("  x  ", "  EQUALS ", "  GO  "), &fields)
        .expect("valid condition")
        .expect("rule");
    assert_eq!(normalized.field_id, "x");
    assert_eq!(normalized.operator, "equals");
    assert_eq!(normalized.value, "GO");

    let cleared = normalize_condition(&condition("x", "IS_EMPTY", " ignored "), &fields)
        .expect("empty operator valid")
        .expect("rule");
    assert_eq!(cleared.operator, "is_empty");
    assert_eq!(cleared.value, "");

    for (operator, value) in [("not_equals", "no"), ("contains", "ab"), ("is_not_empty", "")] {
        let rule = normalize_condition(&condition("x", operator, value), &fields)
            .expect("operator accepted")
            .expect("rule present");
        assert_eq!(rule.operator, operator);
    }

    for operator in ["between", "equals_ci", ""] {
        let error = normalize_condition(&condition("x", operator, "v"), &fields).expect_err("bad operator");
        assert!(matches!(error, AppError::InvalidInput(_)), "operator {operator:?}");
    }

    let too_long = "a".repeat(501);
    for operator in ["equals", "not_equals", "contains", "is_empty", "is_not_empty"] {
        let error = normalize_condition(&condition("x", operator, &too_long), &fields).expect_err("long value");
        assert!(matches!(error, AppError::InvalidInput(_)), "operator {operator:?}");
    }
    assert!(
        normalize_condition(&condition("x", "equals", &"a".repeat(500)), &fields).is_ok(),
        "500 bytes accepted"
    );

    for restricted in ["s", "pin", "note", "head", "gap", "secret", "upload"] {
        let error = normalize_condition(&condition(restricted, "is_empty", ""), &fields)
            .expect_err("restricted field rejected");
        assert!(matches!(error, AppError::InvalidInput(_)), "field {restricted}");
    }

    let stale = normalize_condition(&condition("removed_field", "equals", "v"), &fields)
        .expect("stale field allowed")
        .expect("rule");
    assert_eq!(stale.field_id, "removed_field");
}

#[laravel::test]
fn normalize_condition_rejects_fixture_004_sensitive_field() {
    let fields = vec![FieldDto {
        id: "x".to_owned(),
        field_type: "short".to_owned(),
        sensitive: true,
        ..Default::default()
    }];
    let error = normalize_condition(&condition("x", "is_empty", ""), &fields).expect_err("sensitive rejected");
    assert!(matches!(error, AppError::InvalidInput(_)));
    assert_eq!(error.code(), "INVALID_INPUT");
}

#[laravel::test]
fn evaluate_condition_covers_fixtures_and_answer_shapes() {
    let empty = BTreeMap::new();
    assert!(documents::evaluate_condition(&condition("x", "equals", ""), &empty));
    assert!(!documents::evaluate_condition(&condition("x", "equals", "go"), &empty));
    assert!(documents::evaluate_condition(
        &condition("x", "not_equals", "go"),
        &empty
    ));
    assert!(!documents::evaluate_condition(
        &condition("x", "not_equals", ""),
        &empty
    ));
    assert!(documents::evaluate_condition(&condition("x", "is_empty", ""), &empty));
    assert!(!documents::evaluate_condition(
        &condition("x", "is_not_empty", ""),
        &empty
    ));
    assert!(documents::evaluate_condition(
        &condition("", "equals", "missing"),
        &empty
    ));
    assert!(documents::evaluate_condition(
        &condition("  ", "equals", "missing"),
        &empty
    ));
    assert!(!documents::evaluate_condition(&condition("x", "between", "a"), &empty));

    let abc = answers(&[("x", json!("abc"))]);
    assert!(!documents::evaluate_condition(&condition("x", "contains", ""), &abc));
    assert!(documents::evaluate_condition(&condition("x", "contains", "B"), &abc));
    assert!(documents::evaluate_condition(
        &condition("x", "equals", "  ABC  "),
        &abc
    ));
    assert!(documents::evaluate_condition(&condition(" x ", "EQUALS", "abc"), &abc));
    assert!(documents::evaluate_condition(
        &condition("x", "not_equals", "abd"),
        &abc
    ));
    assert!(!documents::evaluate_condition(
        &condition("x", "not_equals", "ABC"),
        &abc
    ));
    assert!(!documents::evaluate_condition(&condition("x", "is_empty", ""), &abc));
    assert!(documents::evaluate_condition(&condition("x", "is_not_empty", ""), &abc));

    let whitespace = answers(&[("x", json!("   "))]);
    assert!(documents::evaluate_condition(
        &condition("x", "is_empty", ""),
        &whitespace
    ));
    assert!(!documents::evaluate_condition(
        &condition("x", "is_not_empty", ""),
        &whitespace
    ));
    assert!(documents::evaluate_condition(
        &condition("x", "equals", ""),
        &whitespace
    ));

    let null_answer = answers(&[("x", Value::Null)]);
    assert!(documents::evaluate_condition(
        &condition("x", "is_empty", ""),
        &null_answer
    ));
    assert!(documents::evaluate_condition(
        &condition("x", "equals", ""),
        &null_answer
    ));

    let array = answers(&[("x", json!(["Alpha", "Beta", " "]))]);
    assert!(documents::evaluate_condition(&condition("x", "equals", "beta"), &array));
    assert!(documents::evaluate_condition(
        &condition("x", "contains", "alp"),
        &array
    ));
    assert!(!documents::evaluate_condition(
        &condition("x", "equals", "gamma"),
        &array
    ));

    let empty_array = answers(&[("x", json!([]))]);
    assert!(documents::evaluate_condition(
        &condition("x", "is_empty", ""),
        &empty_array
    ));
    assert!(documents::evaluate_condition(
        &condition("x", "equals", ""),
        &empty_array
    ));

    let booleans = answers(&[("x", json!(true)), ("y", json!(false))]);
    assert!(documents::evaluate_condition(
        &condition("x", "equals", "TRUE"),
        &booleans
    ));
    assert!(documents::evaluate_condition(
        &condition("y", "equals", "false"),
        &booleans
    ));
    assert!(documents::evaluate_condition(
        &condition("y", "is_not_empty", ""),
        &booleans
    ));

    let numbers = answers(&[("x", json!(42)), ("y", json!(3.5))]);
    assert!(documents::evaluate_condition(&condition("x", "equals", "42"), &numbers));
    assert!(documents::evaluate_condition(
        &condition("y", "contains", "3.5"),
        &numbers
    ));

    let objects = answers(&[
        ("name", json!({ "name": "Dokumen", "nested": { "value": "dalam" } })),
        ("file", json!({ "file_name": "lampiran.pdf" })),
        ("items", json!({ "items": ["satu", "dua"] })),
    ]);
    assert!(documents::evaluate_condition(
        &condition("name", "equals", "Dokumen"),
        &objects
    ));
    assert!(documents::evaluate_condition(
        &condition("file", "contains", "LAMPIRAN"),
        &objects
    ));
    assert!(documents::evaluate_condition(
        &condition("items", "equals", "dua"),
        &objects
    ));
}

#[laravel::test]
fn template_rule_matches_requires_rule_field_and_matching_condition() {
    let answers = answers(&[("x", json!("GO"))]);
    let mut with_rule = template("00000000-0000-4000-8000-000000000001", 10, "2026-01-01T00:00:00Z");
    assert!(!documents::template_rule_matches(&with_rule, &answers));

    with_rule.match_rule = Some(condition("x", "equals", "go"));
    assert!(documents::template_rule_matches(&with_rule, &answers));

    with_rule.match_rule = Some(condition("  ", "equals", "go"));
    assert!(!documents::template_rule_matches(&with_rule, &answers));

    with_rule.match_rule = Some(condition("x", "equals", "stop"));
    assert!(!documents::template_rule_matches(&with_rule, &answers));

    with_rule.match_rule = Some(condition("x", "unknown", "go"));
    assert!(!documents::template_rule_matches(&with_rule, &answers));
}

#[laravel::test]
fn select_recommended_template_matches_fixture_001_and_prefers_rules_over_defaults() {
    let a_id = "00000000-0000-4000-8000-00000000000a";
    let b_id = "00000000-0000-4000-8000-00000000000b";
    let mut a = template(a_id, 1, "2026-01-01T00:00:00Z");
    a.is_default = true;
    let mut b = template(b_id, 2, "2026-01-01T00:00:00Z");
    b.match_rule = Some(condition("x", "equals", "go"));

    let selected = documents::select_recommended_template(&[a, b], &answers(&[("x", json!("GO"))])).expect("selected");
    assert_eq!(selected.template.id.to_string(), b_id);
    assert!(selected.matched);
}

#[laravel::test]
fn select_recommended_template_falls_back_to_default_then_first_candidate() {
    let first_id = "00000000-0000-4000-8000-000000000001";
    let second_id = "00000000-0000-4000-8000-000000000002";

    let first = template(first_id, 1, "2026-01-01T00:00:00Z");
    let mut second = template(second_id, 2, "2026-01-01T00:00:00Z");
    second.is_default = true;
    let selected =
        documents::select_recommended_template(&[second.clone(), first.clone()], &BTreeMap::new()).expect("selected");
    assert_eq!(selected.template.id.to_string(), second_id);
    assert!(!selected.matched);

    let selected =
        documents::select_recommended_template(&[first.clone(), second], &BTreeMap::new()).expect("selected");
    assert_eq!(selected.template.id.to_string(), second_id);

    let only_regular = documents::select_recommended_template(&[first], &BTreeMap::new()).expect("selected");
    assert_eq!(only_regular.template.id.to_string(), first_id);
    assert!(!only_regular.matched);

    assert!(documents::select_recommended_template(&[], &BTreeMap::new()).is_none());
}

#[laravel::test]
fn select_recommended_template_orders_candidates_and_excludes_non_issuable_templates() {
    let low_id = "00000000-0000-4000-8000-000000000010";
    let high_id = "00000000-0000-4000-8000-000000000020";
    let inactive_id = "00000000-0000-4000-8000-000000000001";
    let supporting_id = "00000000-0000-4000-8000-000000000002";
    let reference_id = "00000000-0000-4000-8000-000000000003";

    let low = template(low_id, 10, "2026-01-02T00:00:00Z");
    let high = template(high_id, 5, "2026-01-02T00:00:00Z");
    let mut inactive = template(inactive_id, 1, "2026-01-01T00:00:00Z");
    inactive.is_active = false;
    let mut supporting = template(supporting_id, 1, "2026-01-01T00:00:00Z");
    supporting.purpose = "supporting".to_owned();
    let mut reference = template(reference_id, 1, "2026-01-01T00:00:00Z");
    reference.purpose = "reference".to_owned();

    let selected = documents::select_recommended_template(
        &[low.clone(), inactive, supporting, reference, high.clone()],
        &BTreeMap::new(),
    )
    .expect("selected");
    assert_eq!(selected.template.id.to_string(), high_id);
    assert!(!selected.matched);

    let mismatch = answers(&[("x", json!("no"))]);
    let mut rule_on_low = low.clone();
    rule_on_low.match_rule = Some(condition("x", "equals", "go"));
    let mut rule_on_high = high.clone();
    rule_on_high.match_rule = Some(condition("x", "equals", "go"));
    let selected =
        documents::select_recommended_template(&[rule_on_low, rule_on_high], &BTreeMap::new()).expect("selected");
    assert_eq!(selected.template.id.to_string(), high_id);
    assert!(!selected.matched);
    let selected = documents::select_recommended_template(
        &[
            {
                let mut value = low.clone();
                value.match_rule = Some(condition("x", "equals", "go"));
                value
            },
            {
                let mut value = high.clone();
                value.match_rule = Some(condition("x", "equals", "go"));
                value
            },
        ],
        &answers(&[("x", json!("go"))]),
    )
    .expect("selected");
    assert_eq!(selected.template.id.to_string(), high_id);
    assert!(selected.matched);
    assert_eq!(template_ids(&Some(selected)), Some((high_id.to_owned(), true)));
    let _ = mismatch;
}

#[laravel::test]
fn select_recommended_template_uses_created_at_then_id_for_ties() {
    let early_id = "00000000-0000-4000-8000-000000000002";
    let late_id = "00000000-0000-4000-8000-000000000001";
    let early = template(early_id, 10, "2026-01-01T00:00:00Z");
    let late = template(late_id, 10, "2026-01-02T00:00:00Z");
    let selected =
        documents::select_recommended_template(&[late.clone(), early.clone()], &BTreeMap::new()).expect("selected");
    assert_eq!(selected.template.id.to_string(), early_id);

    let same_time_late = template(late_id, 10, "2026-01-01T00:00:00Z");
    let selected =
        documents::select_recommended_template(&[same_time_late, early], &BTreeMap::new()).expect("selected");
    assert_eq!(selected.template.id.to_string(), late_id);
}

#[laravel::test]
fn format_number_pattern_covers_fixture_006_padding_month_and_roman_months() {
    assert_eq!(
        documents::format_number_pattern("{seq}/DOC/{year}", 0, 2026, 9),
        "001/DOC/2026"
    );
    assert_eq!(
        documents::format_number_pattern("{seq}/DOC/{year}", 5, 2026, 9),
        "005/DOC/2026"
    );
    assert_eq!(
        documents::format_number_pattern("{seq}/DOC/{year}", 1234, 2026, 9),
        "1234/DOC/2026"
    );
    assert_eq!(documents::format_number_pattern("", 0, 2026, 9), "001/DOC/2026");
    assert_eq!(documents::format_number_pattern("   ", 2, 2026, 9), "002/DOC/2026");
    assert_eq!(
        documents::format_number_pattern("SURAT-{seq}/{roman_month}/{month}/{year}", 7, 2026, 2),
        "SURAT-007/II/02/2026"
    );
    for (month, roman) in [
        (1, "I"),
        (2, "II"),
        (3, "III"),
        (4, "IV"),
        (5, "V"),
        (6, "VI"),
        (7, "VII"),
        (8, "VIII"),
        (9, "IX"),
        (10, "X"),
        (11, "XI"),
        (12, "XII"),
    ] {
        assert_eq!(documents::format_number_pattern("{roman_month}", 1, 2026, month), roman);
        assert_eq!(
            documents::format_number_pattern("{month}", 1, 2026, month),
            format!("{month:02}")
        );
    }
    assert_eq!(
        documents::format_number_pattern("Tetap/{seq}", 1, 1999, 12),
        "Tetap/001"
    );
}

#[laravel::test]
fn substitute_placeholders_is_single_pass_trims_keys_and_drops_unknown_tokens() {
    let mut values = BTreeMap::new();
    values.insert("name".to_owned(), "Dokumen {{other}}".to_owned());
    values.insert(" other ".to_owned(), "nilai".to_owned());
    values.insert("empty".to_owned(), String::new());

    assert_eq!(
        documents::substitute_placeholders("{{name}} / {{ other }} / {{missing}} / {{empty}}", &values),
        "Dokumen {{other}} / nilai /  / "
    );
    assert_eq!(
        documents::substitute_placeholders("Tanpa token {single} dan {{ unclosed", &values),
        "Tanpa token {single} dan {{ unclosed"
    );
    assert_eq!(
        documents::substitute_placeholders("{{name}} {{name}}", &values),
        "Dokumen {{other}} Dokumen {{other}}"
    );
    assert_eq!(documents::substitute_placeholders("{{  }}!", &values), "!");
    assert_eq!(documents::substitute_placeholders("{{key}}}}", &values), "}}");
    let mut hash_map = std::collections::HashMap::new();
    hash_map.insert("a".to_owned(), "A");
    assert_eq!(documents::substitute_placeholders("{{a}}", &hash_map), "A");
    let borrowed = BTreeMap::from([("a", "A")]);
    assert_eq!(documents::substitute_placeholders("[{{a}}]", &borrowed), "[A]");
    let mut empty_key = BTreeMap::new();
    empty_key.insert("   ".to_owned(), "ignored".to_owned());
    assert_eq!(documents::substitute_placeholders("{{}}", &empty_key), "");
}

mod support;

use std::collections::BTreeMap;

use app::dto::master_data::CreateDatasetInput;
use app::seeders::{DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::master_data::{parse_delimited, preview_import, validate_dataset, validate_dataset_parts};
use app::support::AppError;
use laravel::testing::prelude::*;
use support::{create_api_token, demo_id, seed_demo};

fn row(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

#[laravel::test]
fn import_parse_fixture_001_quotes_commas_and_preserves_leading_zeros() {
    let raw = "ID,Name\n001,\"A,B\"";
    let parsed = parse_delimited(raw).expect("fixture 001 parses");

    assert!(parsed.has_header);
    assert_eq!(parsed.columns, vec!["ID".to_owned(), "Name".to_owned()]);
    assert_eq!(parsed.rows, vec![row(&[("ID", "001"), ("Name", "A,B")])]);
    assert_eq!(parsed.detected_key, "ID");
    assert_eq!(parsed.delimiter, ",");
    assert_eq!(parsed.blank_keys, 0);
    assert!(parsed.duplicates.is_empty());

    let preview = preview_import(raw).expect("preview 001");
    assert_eq!(preview.columns, vec!["ID".to_owned(), "Name".to_owned()]);
    assert_eq!(preview.sample_rows, vec![row(&[("ID", "001"), ("Name", "A,B")])]);
    assert_eq!(preview.total_rows, 1);
    assert_eq!(preview.detected_key, "ID");
    assert!(preview.duplicates.is_empty());
    assert_eq!(preview.blank_keys, 0);
    assert!(preview.has_header);
    assert_eq!(preview.delimiter, ",");
}

#[laravel::test]
fn import_parse_fixture_002_reports_blank_keys_and_duplicates() {
    let parsed = parse_delimited("ID,Name\nA,X\nA,Y\n,Z").expect("fixture 002 parses");

    assert!(parsed.has_header);
    assert_eq!(parsed.rows.len(), 3);
    assert_eq!(parsed.detected_key, "ID");
    assert_eq!(parsed.blank_keys, 1);
    assert_eq!(parsed.duplicates.len(), 1);
    assert_eq!(parsed.duplicates[0].key, "A");
    assert_eq!(parsed.duplicates[0].count, 2);

    let preview = preview_import("ID,Name\nA,X\nA,Y\n,Z").expect("preview 002");
    assert_eq!(preview.total_rows, 3);
    assert_eq!(preview.blank_keys, 1);
    assert_eq!(preview.duplicates.len(), 1);
    assert_eq!(preview.duplicates[0].key, "A");
    assert_eq!(preview.duplicates[0].count, 2);
    assert_eq!(preview.sample_rows[2], row(&[("ID", ""), ("Name", "Z")]));
}

#[laravel::test]
fn import_parse_fixture_003_rejects_inputs_over_five_mebibytes() {
    let input = "a".repeat(5_242_881);
    let error = parse_delimited(&input).expect_err("fixture 003 must fail");
    assert!(
        matches!(&error, AppError::ParseFailed(_)),
        "unexpected error: {error:?}"
    );
    assert_eq!(error.code(), "PARSE_FAILED");

    let preview_error = preview_import(&input).expect_err("preview must fail too");
    assert_eq!(preview_error.code(), "PARSE_FAILED");
}

#[laravel::test]
fn import_parse_rejects_unclosed_misplaced_quotes_and_reserved_headers() {
    for raw in ["ID,Name\n1,\"bad", "ID,Name\n1,a\"b", "ID,Name\n1,\"ok\"x"] {
        let error = parse_delimited(raw).expect_err("malformed csv must fail");
        assert!(
            matches!(&error, AppError::ParseFailed(_)),
            "unexpected error for {raw:?}: {error:?}"
        );
        assert_eq!(error.code(), "PARSE_FAILED");
    }

    for raw in ["ID,Constructor\n1,x", "ID,__proto__\n1,x", "ID,PROTOTYPE\n1,x"] {
        let error = parse_delimited(raw).expect_err("reserved header must fail");
        assert!(
            matches!(&error, AppError::ParseFailed(_)),
            "unexpected error for {raw:?}: {error:?}"
        );
        assert_eq!(error.code(), "PARSE_FAILED");
    }
}

#[laravel::test]
fn import_parse_detects_delimiters_and_prefers_tab_then_comma_then_semicolon() {
    let tab = preview_import("ID\tName\n1\tA").expect("tab separated");
    assert_eq!(tab.delimiter, "\t");
    assert_eq!(tab.columns, vec!["ID".to_owned(), "Name".to_owned()]);
    assert_eq!(tab.sample_rows, vec![row(&[("ID", "1"), ("Name", "A")])]);

    let comma = preview_import("ID,Name\n1,A").expect("comma separated");
    assert_eq!(comma.delimiter, ",");

    let semicolon = preview_import("ID;Name\n1;A").expect("semicolon separated");
    assert_eq!(semicolon.delimiter, ";");
    assert_eq!(semicolon.columns, vec!["ID".to_owned(), "Name".to_owned()]);

    let tab_wins = preview_import("A\tB,C;D").expect("tab tie");
    assert_eq!(tab_wins.delimiter, "\t");
    assert_eq!(tab_wins.columns, vec!["Column 1".to_owned(), "Column 2".to_owned()]);
    assert_eq!(
        tab_wins.sample_rows,
        vec![row(&[("Column 1", "A"), ("Column 2", "B,C;D")])]
    );

    let comma_wins = preview_import("A,B;C").expect("comma tie");
    assert_eq!(comma_wins.delimiter, ",");

    let quoted_ignored = preview_import("\"A,B\";C").expect("quoted delimiter ignored");
    assert_eq!(quoted_ignored.delimiter, ";");
    assert_eq!(
        quoted_ignored.sample_rows,
        vec![row(&[("Column 1", "A,B"), ("Column 2", "C")])]
    );
}

#[laravel::test]
fn import_parse_strips_bom_and_leading_blank_lines_and_preserves_values() {
    let preview = preview_import("\u{feff}\r\n\nID,Code\n001,007\n 2 , A ").expect("bom and newlines");

    assert!(preview.has_header);
    assert_eq!(preview.columns, vec!["ID".to_owned(), "Code".to_owned()]);
    assert_eq!(preview.sample_rows.len(), 2);
    assert_eq!(preview.sample_rows[0], row(&[("ID", "001"), ("Code", "007")]));
    assert_eq!(preview.sample_rows[1], row(&[("ID", "2"), ("Code", "A")]));
    assert_eq!(preview.total_rows, 2);
    assert_eq!(preview.detected_key, "ID");
}

#[laravel::test]
fn import_parse_handles_quoted_newlines_doubled_quotes_and_discards_empty_rows() {
    let preview = preview_import("ID,Note\n\n1,\"Line1\nLine2 \"\"quoted\"\"\"\n\n2,Plain\n").expect("quoted newline");
    assert!(preview.has_header);
    assert_eq!(preview.total_rows, 2);
    assert_eq!(
        preview.sample_rows[0],
        row(&[("ID", "1"), ("Note", "Line1\nLine2 \"quoted\"")])
    );
    assert_eq!(preview.sample_rows[1], row(&[("ID", "2"), ("Note", "Plain")]));
}

#[laravel::test]
fn import_parse_duplicate_headers_receive_numeric_suffixes() {
    let preview = preview_import("ID,Name,Name,NAME\n1,a,b,c").expect("duplicate headers");

    assert_eq!(
        preview.columns,
        vec![
            "ID".to_owned(),
            "Name".to_owned(),
            "Name 2".to_owned(),
            "NAME 3".to_owned()
        ]
    );
    assert_eq!(preview.sample_rows.len(), 1);
    assert_eq!(preview.sample_rows[0]["Name"], "a");
    assert_eq!(preview.sample_rows[0]["Name 2"], "b");
    assert_eq!(preview.sample_rows[0]["NAME 3"], "c");
}

#[laravel::test]
fn import_parse_accepts_10001_headerless_rows_and_rejects_10002() {
    let accepted: String = (0..10_001)
        .map(|index| index.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let parsed = parse_delimited(&accepted).expect("10001 headerless rows accepted by preview parser");
    assert!(!parsed.has_header);
    assert_eq!(parsed.rows.len(), 10_001);
    assert_eq!(parsed.columns, vec!["Column 1".to_owned()]);
    assert_eq!(parsed.detected_key, "Column 1");

    let rejected: String = (0..10_002)
        .map(|index| index.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let error = parse_delimited(&rejected).expect_err("10002 headerless rows rejected");
    assert!(matches!(&error, AppError::ParseFailed(_)));
    assert_eq!(error.code(), "PARSE_FAILED");
}

#[laravel::test]
fn import_parse_header_heuristics_and_key_detection() {
    let data_like = preview_import("ID,EMP-001\nX,Y").expect("data-like first row");
    assert!(!data_like.has_header);
    assert_eq!(data_like.columns, vec!["Column 1".to_owned(), "Column 2".to_owned()]);
    assert_eq!(data_like.total_rows, 2);

    let zero_padded = preview_import("ID,0001\nX,Y").expect("zero padded first row");
    assert!(!zero_padded.has_header);
    assert_eq!(zero_padded.total_rows, 2);

    let by_code = preview_import("Name,Code\nA,B").expect("code key");
    assert_eq!(by_code.detected_key, "Code");

    let by_id_part = preview_import("Name,EmployeeID\nA,B").expect("id substring key");
    assert_eq!(by_id_part.detected_key, "EmployeeID");

    let by_nip = preview_import("Name,NIP\nA,B").expect("nip key");
    assert_eq!(by_nip.detected_key, "NIP");

    let fallback = preview_import("Name,City\nA,B").expect("fallback key");
    assert_eq!(fallback.detected_key, "Name");
}

#[laravel::test]
fn import_preview_empty_text_succeeds_with_no_data() {
    let parsed = parse_delimited("").expect("empty text parses");
    assert!(parsed.columns.is_empty());
    assert!(parsed.rows.is_empty());
    assert!(!parsed.has_header);
    assert_eq!(parsed.detected_key, "");
    assert_eq!(parsed.delimiter, ",");

    let preview = preview_import("").expect("empty preview");
    assert_eq!(preview.total_rows, 0);
    assert!(preview.sample_rows.is_empty());
    assert!(preview.columns.is_empty());
    assert!(!preview.has_header);
    assert_eq!(preview.delimiter, ",");
}

#[laravel::test]
fn import_preview_sample_rows_are_capped_at_twenty_but_diagnostics_cover_all_rows() {
    let mut lines = vec!["ID,Name".to_owned()];
    for index in 0..25 {
        lines.push(format!("{index:03},Name {index}"));
    }
    lines.push("001,Duplicate".to_owned());
    let raw = lines.join("\n");
    let preview = preview_import(&raw).expect("preview many rows");

    assert_eq!(preview.total_rows, 26);
    assert_eq!(preview.sample_rows.len(), 20);
    assert_eq!(preview.duplicates.len(), 1);
    assert_eq!(preview.duplicates[0].key, "001");
    assert_eq!(preview.duplicates[0].count, 2);
}

#[laravel::test]
fn validate_dataset_parts_enforces_all_write_rules() -> laravel::Result<()> {
    let valid_rows = vec![row(&[("ID", "001"), ("Name", "Alpha")])];
    let valid = validate_dataset_parts(
        "  Catalog  ",
        "  Description  ",
        " ID ",
        &[" ID ".to_owned(), " Name ".to_owned()],
        &valid_rows,
    )
    .expect("valid dataset");
    assert_eq!(valid.title, "Catalog");
    assert_eq!(valid.description, "Description");
    assert_eq!(valid.key_column, "ID");
    assert_eq!(valid.columns, vec!["ID".to_owned(), "Name".to_owned()]);
    assert_eq!(valid.row_count, 1);
    assert_eq!(valid.rows[0].key_value, "001");
    assert_eq!(valid.rows[0].data.get("ID").map(String::as_str), Some("001"));

    let input = CreateDatasetInput {
        project_id: None,
        title: "Catalog".to_owned(),
        description: "Desc".to_owned(),
        key_column: "ID".to_owned(),
        columns: vec!["ID".to_owned(), "Name".to_owned()],
        rows: vec![row(&[("ID", "007")])],
    };
    let validated = validate_dataset(&input).expect("validate_dataset wrapper");
    assert_eq!(validated.rows.len(), 1);
    assert_eq!(validated.rows[0].key_value, "007");
    assert_eq!(validated.rows[0].data.get("Name").map(String::as_str), Some(""));

    let cases = vec![
        (
            "   ",
            "",
            "ID",
            vec!["ID".to_owned()],
            vec![row(&[("ID", "1")])],
            "title",
        ),
        ("Catalog", "", "ID", Vec::new(), vec![row(&[("ID", "1")])], "columns"),
        (
            "Catalog",
            "",
            "ID",
            vec!["ID".to_owned(), "ID".to_owned()],
            vec![row(&[("ID", "1")])],
            "columns",
        ),
        (
            "Catalog",
            "",
            "ID",
            vec!["ID".to_owned(), "   ".to_owned()],
            vec![row(&[("ID", "1")])],
            "columns",
        ),
        (
            "Catalog",
            "",
            "ID",
            vec!["ID".to_owned(), "a".repeat(201)],
            vec![row(&[("ID", "1")])],
            "columns",
        ),
        (
            "Catalog",
            "",
            "Missing",
            vec!["ID".to_owned()],
            vec![row(&[("ID", "1")])],
            "key_column",
        ),
        ("Catalog", "", "ID", vec!["ID".to_owned()], Vec::new(), "rows"),
        (
            "Catalog",
            "",
            "ID",
            vec!["ID".to_owned()],
            vec![row(&[("ID", "   ")])],
            "rows",
        ),
        (
            "Catalog",
            "",
            "ID",
            vec!["ID".to_owned()],
            vec![row(&[("ID", "A")]), row(&[("ID", " A ")])],
            "rows",
        ),
    ];

    for (title, description, key_column, columns, rows, expected_field) in cases {
        let error = validate_dataset_parts(title, description, key_column, &columns, &rows)
            .expect_err("invalid dataset must be rejected");
        assert_eq!(error.code(), "VALIDATION_FAILED");
        match error {
            AppError::ValidationFailed { field, message } => {
                assert_eq!(field, expected_field);
                assert!(!message.is_empty());
            }
            other => panic!("unexpected validation error: {other:?}"),
        }
    }

    let too_many_columns: Vec<String> = (0..101).map(|index| format!("C{index}")).collect();
    let error = validate_dataset_parts("Wide", "", "C0", &too_many_columns, &[row(&[("C0", "1")])])
        .expect_err("too many columns");
    assert!(matches!(&error, AppError::ValidationFailed { field, .. } if field == "columns"));

    let too_many_rows: Vec<BTreeMap<String, String>> =
        (0..10_001).map(|index| row(&[("ID", &index.to_string())])).collect();
    let error =
        validate_dataset_parts("Long", "", "ID", &["ID".to_owned()], &too_many_rows).expect_err("too many rows");
    assert!(matches!(&error, AppError::ValidationFailed { field, .. } if field == "rows"));

    let huge_value = "a".repeat(5 * 1024 * 1024);
    let error = validate_dataset_parts(
        "Huge",
        "",
        "ID",
        &["ID".to_owned(), "Name".to_owned()],
        &[row(&[("ID", "1"), ("Name", &huge_value)])],
    )
    .expect_err("over byte limit");
    assert!(matches!(&error, AppError::ValidationFailed { field, .. } if field == "rows"));

    Ok(())
}

#[laravel::test]
async fn api_preview_requires_authentication(app: Application) {
    app.post("/api/v1/datasets/preview")
        .json(json!({ "text": "ID" }))
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));
}

#[laravel::test]
async fn api_preview_handles_fixtures_fallbacks_and_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/datasets/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "raw_text": "ID,Name\n001,\"A,B\"" }))
        .await
        .assert_ok()
        .assert_json_path("has_header", true)
        .assert_json_path("detected_key", "ID")
        .assert_json_path("total_rows", 1)
        .assert_json_path("blank_keys", 0)
        .assert_json_path("delimiter", ",")
        .assert_json_path("columns", json!(["ID", "Name"]))
        .assert_json_path("sample_rows", json!([{ "ID": "001", "Name": "A,B" }]))
        .assert_json_path("duplicates", json!([]));

    app.post("/api/v1/datasets/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "raw_text": "", "text": "ID,Name\nA,X\nA,Y\n,Z" }))
        .await
        .assert_ok()
        .assert_json_path("total_rows", 3)
        .assert_json_path("blank_keys", 1)
        .assert_json_path("duplicates", json!([{ "key": "A", "count": 2 }]));

    app.post("/api/v1/datasets/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("total_rows", 0)
        .assert_json_path("sample_rows", json!([]))
        .assert_json_path("columns", json!([]))
        .assert_json_path("has_header", false);

    app.post("/api/v1/datasets/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "raw_text": "ID,Name\n1,\"bad" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "PARSE_FAILED");

    app.post("/api/v1/datasets/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "text": "ID,Constructor\n1,x" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "PARSE_FAILED");

    app.post("/api/v1/datasets/preview")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Failed to parse JSON body")
        .assert_json_path_where("request_id", |request_id: String| !request_id.is_empty());

    app.post("/api/v1/datasets/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "raw_text": "a".repeat(5_242_881) }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "PARSE_FAILED");

    create_api_token(
        demo_id(DEMO_EDITOR_ID),
        demo_id(DEMO_WORKSPACE_ID),
        "editor-preview-token",
    )
    .await?;
    app.post("/api/v1/datasets/preview")
        .token("editor-preview-token")
        .json(json!({ "raw_text": "ID,Name\n1,A" }))
        .await
        .assert_ok()
        .assert_json_path("detected_key", "ID");

    app.assert_database_empty("datasets").await;

    Ok(())
}

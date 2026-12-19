mod support;

use app::dto::html_sandbox::ValidateHtmlInput;
use app::seeders::DEMO_API_TOKEN;
use app::services::html_sandbox::validate_html;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::seed_demo;

async fn validate(app: &Application, body: Value) -> laravel::testing::TestResponse {
    app.post("/api/v1/assets/validate-html")
        .token(DEMO_API_TOKEN)
        .json(body)
        .await
}

fn input(html: &str) -> ValidateHtmlInput {
    ValidateHtmlInput {
        html: Some(html.to_owned()),
        session_token: None,
    }
}

#[laravel::test]
async fn html_validate_rejects_unauthenticated_invalid_payload_blank_oversize_pollution_and_too_many_fields(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/assets/validate-html")
        .json(json!({ "html": "<form></form>" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.post("/api/v1/assets/validate-html")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{not-json")
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_PAYLOAD");
    validate(&app, json!({}))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_PAYLOAD");
    validate(&app, json!({ "html": 42 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_PAYLOAD");
    validate(&app, json!({ "html": "   \n\t  " }))
        .await
        .assert_status(400)
        .assert_json_path("code", "VALIDATION_FAILED");

    // Raw input > 512000 bytes (fixture 001).
    let oversized = "a".repeat(512_001);
    validate(&app, json!({ "html": oversized }))
        .await
        .assert_status(400)
        .assert_json_path("code", "HTML_TOO_LARGE");

    // Reserved names are rejected case-insensitively (fixture 003).
    for html in [
        r#"<input name="Constructor">"#,
        r#"<input name="__PROTO__">"#,
        r#"<input id="Prototype">"#,
        r#"<select name="constructor"></select>"#,
        r#"<textarea name="__proto__"></textarea>"#,
    ] {
        validate(&app, json!({ "html": html }))
            .await
            .assert_status(400)
            .assert_json_path("code", "PROTOTYPE_POLLUTION");
    }

    // Too many distinct controls (fixture 004): 101 rejected, 100 accepted.
    let too_many: String = (0..101).map(|index| format!(r#"<input name="f{index}">"#)).collect();
    validate(&app, json!({ "html": too_many }))
        .await
        .assert_status(400)
        .assert_json_path("code", "TOO_MANY_FIELDS");
    let exactly_hundred: String = (0..100).map(|index| format!(r#"<input name="f{index}">"#)).collect();
    let hundred = validate(&app, json!({ "html": exactly_hundred })).await;
    hundred.assert_ok().assert_json_path("fields.99.name", "f99");
    assert_eq!(hundred.json()["fields"].as_array().map(Vec::len), Some(100));

    // Duplicate names do not count twice; 101 controls with 100 distinct names are accepted.
    let duplicate: String = (0..101)
        .map(|index| format!(r#"<input name="d{}">"#, index.min(99)))
        .collect();
    let duplicate_response = validate(&app, json!({ "html": duplicate })).await;
    duplicate_response.assert_ok();
    assert_eq!(duplicate_response.json()["fields"].as_array().map(Vec::len), Some(100));

    Ok(())
}

#[laravel::test]
async fn html_validate_form_alone_and_returns_structure_fields_and_size(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    // Fixture 005: form alone counts as inputs.
    let form_only = validate(&app, json!({ "html": "<form></form>" })).await;
    form_only
        .assert_ok()
        .assert_json_path("form_count", 1)
        .assert_json_path("has_inputs", true)
        .assert_json_path("fields", json!([]));
    let body = form_only.json();
    let clean = body["clean_html"].as_str().expect("clean html");
    assert!(clean.contains(r#"<form action="about:blank">"#), "clean={clean}");
    assert!(clean.contains("Content-Security-Policy"));
    assert!(clean.contains("default-src 'none'"));
    assert!(clean.contains("connect-src 'none'"));
    assert!(clean.contains("form-action 'none'"));
    assert!(clean.contains("base-uri 'none'"));
    assert!(clean.contains(r#"<meta name="viewport" content="width=device-width, initial-scale=1">"#));
    assert!(clean.starts_with("<html><head>"), "clean={clean}");
    assert!(clean.contains("<body><form action=\"about:blank\"></form></body></html>"));
    assert_eq!(body["size_bytes"], clean.len() as i64);
    assert!(body.get("warnings").is_none());

    // Fragment without html/head is wrapped and keeps scripts/styles untouched.
    let fragment = validate(
        &app,
        json!({
            "html": r#"<input name="judul" required><script>console.log(1)</script><style>p{color:red}</style>"#
        }),
    )
    .await;
    fragment
        .assert_ok()
        .assert_json_path("fields.0.id", "html-0")
        .assert_json_path("fields.0.name", "judul")
        .assert_json_path("fields.0.type", "text")
        .assert_json_path("fields.0.required", true)
        .assert_json_path("fields.0.sensitive", false)
        .assert_json_path("has_inputs", true)
        .assert_json_path("form_count", 0);
    let clean_fragment = fragment.json()["clean_html"]
        .as_str()
        .expect("clean fragment")
        .to_owned();
    assert!(clean_fragment.contains("<script>console.log(1)</script>"));
    assert!(clean_fragment.contains("<style>p{color:red}</style>"));

    // Doctype fragment keeps doctype first and wraps the body.
    let doctype_fragment = validate(&app, json!({ "html": "<!DOCTYPE html><p>Halo</p>" })).await;
    doctype_fragment.assert_ok();
    let clean_doctype = doctype_fragment.json()["clean_html"]
        .as_str()
        .expect("clean doctype")
        .to_owned();
    assert!(
        clean_doctype.starts_with("<!DOCTYPE html><html><head>"),
        "clean={clean_doctype}"
    );
    assert!(clean_doctype.contains("<body><p>Halo</p></body></html>"));

    // Existing html/head keeps head content and inserts metas at the start of head.
    let document = validate(
        &app,
        json!({
            "html": "<!DOCTYPE html><html><head><title>Judul</title></head><body><p>Isi</p></body></html>"
        }),
    )
    .await;
    document.assert_ok();
    let clean_document = document.json()["clean_html"]
        .as_str()
        .expect("clean document")
        .to_owned();
    let head_position = clean_document.find("<head>").expect("head");
    let csp_position = clean_document.find("Content-Security-Policy").expect("csp");
    let title_position = clean_document.find("<title>Judul</title>").expect("title");
    assert!(head_position < csp_position && csp_position < title_position);
    assert_eq!(document.json()["size_bytes"], clean_document.len() as i64);

    // Fallback names use trimmed ID, then field_<position>, and controls keep server-side sensitivity.
    let controls = validate(
        &app,
        json!({
            "html": r#"<form><input><input id=" code "><input name="API_Token"><input type="HIDDEN" name="h"><input type="password" name="p"><select name="choice"></select><textarea name="notes" required></textarea></form>"#
        }),
    )
    .await;
    controls
        .assert_ok()
        .assert_json_path("fields.0.id", "html-0")
        .assert_json_path("fields.0.name", "field_1")
        .assert_json_path("fields.0.type", "text")
        .assert_json_path("fields.1.name", "code")
        .assert_json_path("fields.2.name", "API_Token")
        .assert_json_path("fields.2.sensitive", true)
        .assert_json_path("fields.3.sensitive", true)
        .assert_json_path("fields.4.sensitive", true)
        .assert_json_path("fields.5.type", "select")
        .assert_json_path("fields.6.type", "textarea")
        .assert_json_path("fields.6.required", true);

    Ok(())
}

#[laravel::test]
async fn html_validate_neutralizes_unsafe_markup_and_forms(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let html = r#"<!DOCTYPE html>
<html>
<head>
<title>Halaman</title>
<base href="https://evil.example/">
<meta http-equiv="refresh" content="0;url=https://evil.example/">
<meta name="description" content="ok">
</head>
<body>
<form action="https://evil.example/submit" method="post" class="form">
  <input name="full_name" required>
  <input id="email" type="email">
  <input type="password" name="pass">
  <input type="hidden" name="csrf">
  <input name="api_token">
  <input type="submit" name="go">
  <input type="button" name="btn">
  <input type="reset" name="rst">
  <input type="image" name="img">
  <select name="choice"><option>A</option></select>
  <textarea name="notes" required></textarea>
  <input name="full_name">
  <input>
</form>
<object data="https://evil.example/object"><p>object-body</p></object>
<embed src="https://evil.example/embed">
<iframe src="https://evil.example/frame">iframe-fallback</iframe>
<a href="https://allowed.example/path" target="_blank">Tautan</a>
<!-- komentar dipertahankan -->
</body>
</html>"#;
    let response = validate(&app, json!({ "html": html })).await;
    response
        .assert_ok()
        .assert_json_path("form_count", 1)
        .assert_json_path("has_inputs", true)
        .assert_json_path("fields.0.id", "html-0")
        .assert_json_path("fields.0.name", "full_name")
        .assert_json_path("fields.0.type", "text")
        .assert_json_path("fields.0.required", true)
        .assert_json_path("fields.0.sensitive", false)
        .assert_json_path("fields.1.name", "email")
        .assert_json_path("fields.1.type", "email")
        .assert_json_path("fields.2.name", "pass")
        .assert_json_path("fields.2.sensitive", true)
        .assert_json_path("fields.3.name", "csrf")
        .assert_json_path("fields.3.type", "hidden")
        .assert_json_path("fields.3.sensitive", true)
        .assert_json_path("fields.4.name", "api_token")
        .assert_json_path("fields.4.sensitive", true)
        .assert_json_path("fields.5.name", "choice")
        .assert_json_path("fields.5.type", "select")
        .assert_json_path("fields.6.name", "notes")
        .assert_json_path("fields.6.type", "textarea")
        .assert_json_path("fields.6.required", true)
        .assert_json_path("fields.7.name", "field_9");
    let body = response.json();
    assert_eq!(body["fields"].as_array().map(Vec::len), Some(8));
    let clean = body["clean_html"].as_str().expect("clean html");
    assert!(!clean.contains("<base"), "base must be removed");
    assert!(
        !clean.contains("http-equiv=\"refresh\""),
        "http-equiv meta must be removed"
    );
    assert!(clean.contains(r#"<meta name="description" content="ok">"#));
    assert!(!clean.contains("<object"), "object must be removed");
    assert!(!clean.contains("object-body"), "object content must be removed");
    assert!(!clean.contains("<embed"), "embed must be removed");
    assert!(!clean.contains("<iframe"), "iframe must be removed");
    assert!(!clean.contains("iframe-fallback"), "iframe content must be removed");
    assert!(
        !clean.contains("https://evil.example"),
        "unsafe URLs must be neutralized"
    );
    assert!(
        clean.contains(r#"<form method="post" class="form" action="about:blank">"#),
        "clean={clean}"
    );
    assert!(clean.contains(r#"<a href="https://allowed.example/path" target="_blank">Tautan</a>"#));
    assert!(clean.contains("<!-- komentar dipertahankan -->"));
    assert!(clean.contains("Content-Security-Policy"));
    assert!(clean.contains("frame-src 'none'"));
    assert!(clean.contains("object-src 'none'"));
    assert!(clean.contains(r#"img-src data: blob:"#));
    assert!(clean.contains(r#"font-src data:"#));
    assert_eq!(body["size_bytes"], clean.len() as i64);

    // Multiple unsafe forms are all rewritten and counted; form without action receives one.
    let multi = validate(
        &app,
        json!({ "html": r#"<form><input name="a"></form><form action="/x"><input name="b"></form>"# }),
    )
    .await;
    multi
        .assert_ok()
        .assert_json_path("form_count", 2)
        .assert_json_path("has_inputs", true);
    let clean_multi = multi.json()["clean_html"].as_str().expect("clean multi").to_owned();
    assert_eq!(clean_multi.matches(r#"action="about:blank""#).count(), 2);
    assert!(!clean_multi.contains(r#"action="/x""#));

    // Pure service validation rejects missing html.
    let error = validate_html(&ValidateHtmlInput::default()).expect_err("missing html");
    assert_eq!(error.code(), "INVALID_PAYLOAD");
    let blank = validate_html(&input("  ")).expect_err("blank html");
    assert_eq!(blank.code(), "VALIDATION_FAILED");

    Ok(())
}

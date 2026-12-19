mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_role, demo_id, seed_demo};

#[derive(db::FromRow)]
struct ChallengeDbRow {
    key_digest: String,
    code_digest: String,
    attempts: i32,
    expires_at: Timestamp,
    used_at: Option<Timestamp>,
}

async fn create_dataset(app: &Application, body: Value) -> Value {
    let response = app.post("/api/v1/datasets").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn create_page(app: &Application, body: Value) -> Value {
    let response = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn publish_page(app: &Application, page_id: &str) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/pages/{page_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
}

fn dataset_body(project_id: &str, title: &str) -> Value {
    json!({
        "project_id": project_id,
        "title": title,
        "columns": ["NIM", "Name", "Email"],
        "key_column": "NIM",
        "rows": [
            { "NIM": "A123", "Name": "Alice", "Email": "alice@example.test" },
            { "NIM": "B456", "Name": "Bob", "Email": "not-an-email" },
            { "NIM": "C789", "Name": "Carol", "Email": "carol@example.test" },
            { "NIM": "D012", "Name": "Dina", "Email": "dina@example.test" }
        ]
    })
}

fn base_lookup_field(dataset_id: &str, version: i32) -> Value {
    json!({
        "id": "f_nim",
        "type": "lookup",
        "label": "NIM",
        "required": true,
        "master_id": dataset_id,
        "master_version": version,
        "key_column": "NIM"
    })
}

fn name_dependent() -> Value {
    json!({
        "id": "f_nama",
        "type": "short",
        "label": "Nama",
        "lookup_field": "f_nim",
        "lookup_column": "Name"
    })
}

fn email_dependent(sensitive: bool) -> Value {
    json!({
        "id": "f_email",
        "type": "email",
        "label": "Email",
        "sensitive": sensitive,
        "lookup_field": "f_nim",
        "lookup_column": "Email"
    })
}

fn page_body(project_id: &str, title: &str, slug: &str, fields: Value) -> Value {
    json!({
        "project_id": project_id,
        "title": title,
        "slug": slug,
        "initial_draft": { "fields": fields }
    })
}

async fn challenge_row(id: Uuid) -> laravel::Result<Option<ChallengeDbRow>> {
    db::query!(
        "SELECT key_digest, code_digest, attempts, expires_at, used_at
         FROM lookup_email_challenges
         WHERE id = {id}"
    )
    .select_one_as::<ChallengeDbRow>()
    .await
}

fn extract_code(body_text: &str) -> String {
    let bytes = body_text.as_bytes();
    for start in 0..bytes.len().saturating_sub(5) {
        if bytes[start..start + 6].iter().all(u8::is_ascii_digit) {
            return body_text[start..start + 6].to_owned();
        }
    }
    panic!("six digit OTP code not found in email body: {body_text}");
}

async fn lookup_outbox_body(recipient: &str) -> laravel::Result<Option<String>> {
    db::query!(
        "SELECT body_text FROM email_outbox
         WHERE purpose = 'lookup_otp' AND recipient = {recipient}
         ORDER BY created_at DESC, id DESC
         LIMIT 1"
    )
    .select_one_as::<String>()
    .await
}

#[laravel::test]
async fn publish_validates_pinned_master_lookup_bindings_project_activity_and_key_column(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Lookup Dataset")).await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("dataset id").to_owned();
    let other = create_dataset(&app, dataset_body(DEMO_PROJECT_KEMAHASISWAAN_ID, "Other Project")).await;
    let other_id = other["dataset"]["id"].as_str().expect("other dataset id").to_owned();
    let archived = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Archived Dataset")).await;
    let archived_id = archived["dataset"]["id"].as_str().expect("archived id").to_owned();
    app.delete(format!("/api/v1/datasets/{archived_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();

    // Drafts may retain an unavailable binding until publication.
    let page = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Missing Version",
            "missing-version",
            json!([base_lookup_field(&dataset_id, 2)]),
        ),
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &page_id)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.fields", |message: String| !message.is_empty());

    let cases = [
        ("wrong-project", json!([base_lookup_field(&other_id, 1)])),
        ("archived-dataset", json!([base_lookup_field(&archived_id, 1)])),
        (
            "wrong-key",
            json!([{
                "id": "f_nim",
                "type": "lookup",
                "label": "NIM",
                "required": true,
                "master_id": dataset_id,
                "master_version": 1,
                "key_column": "Name"
            }]),
        ),
    ];
    for (slug, fields) in cases {
        let created = create_page(&app, page_body(DEMO_PROJECT_PRODI_ID, "Invalid Binding", slug, fields)).await;
        let id = created["asset"]["id"].as_str().expect("page id").to_owned();
        publish_page(&app, &id)
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path_where("field_errors.fields", |message: String| !message.is_empty());
    }

    let valid = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Valid Binding",
            "valid-binding",
            json!([base_lookup_field(&dataset_id, 1), name_dependent()]),
        ),
    )
    .await;
    let valid_id = valid["asset"]["id"].as_str().expect("valid page id").to_owned();
    publish_page(&app, &valid_id).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn public_lookup_projects_only_mapped_fields_and_rejects_unavailable_bindings(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Public Lookup")).await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("dataset id").to_owned();
    let page = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Public Lookup Page",
            "public-lookup-page",
            json!([base_lookup_field(&dataset_id, 1), name_dependent()]),
        ),
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &page_id).await.assert_ok();

    let base = "/api/v1/public/pages/public-lookup-page/lookup";
    let get = app.get(format!("{base}?field_id=f_nim&key=%20a123%20")).await;
    get.assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("found", true)
        .assert_json_path("key", " a123 ")
        .assert_json_path("dataset_id", dataset_id.as_str())
        .assert_json_path("version", 1)
        .assert_json_path("field_values.f_nama", "Alice")
        .assert_json_missing_path("data")
        .assert_json_missing_path("field_values.f_email");
    assert!(!get.text().contains("alice@example.test"), "raw row must not leak");

    let post = app.post(base).json(json!({ "field_id": "f_nim", "key": "A123" })).await;
    post.assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("field_values.f_nama", "Alice")
        .assert_json_missing_path("data");

    app.post(base)
        .json(json!({ "field_id": "f_nim", "key": "MISSING" }))
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("key", "MISSING")
        .assert_json_path("dataset_id", dataset_id.as_str())
        .assert_json_path("version", 1)
        .assert_json_missing_path("field_values")
        .assert_json_missing_path("data");

    // Empty field ID or blank key returns a zero-valued miss before resolving the lookup field.
    app.post(base)
        .json(json!({ "field_id": "", "key": "A123" }))
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("version", 0)
        .assert_json_missing_path("field_values");
    app.post(base)
        .json(json!({ "field_id": "f_nim", "key": "  " }))
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("version", 0);

    // A dependent field is not itself a lookup trigger.
    app.post(base)
        .json(json!({ "field_id": "f_nama", "key": "A123" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FIELD");
    app.get("/api/v1/public/pages/missing-page/lookup?field_id=f_nim&key=A123")
        .await
        .assert_not_found()
        .assert_json_path("code", "PAGE_NOT_FOUND");

    let oversized = "x".repeat(8193);
    app.post(base)
        .json(json!({ "field_id": "f_nim", "key": oversized }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");
    app.post(base).body("{not-json").await.assert_bad_request();

    // Updating the dataset creates version 2, but the published page keeps its pinned version 1.
    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Public Lookup Updated",
            "columns": ["NIM", "Name", "Email"],
            "key_column": "NIM",
            "rows": [{ "NIM": "A123", "Name": "Alice Updated", "Email": "new@example.test" }],
            "expected_version": 1
        }))
        .await
        .assert_ok()
        .assert_json_path("dataset.version", 2);
    app.post(base)
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_ok()
        .assert_json_path("version", 1)
        .assert_json_path("field_values.f_nama", "Alice");

    // Removing the dataset makes the published lookup unavailable (503), never a raw error.
    let dataset_uuid = Uuid::parse_str(&dataset_id).expect("dataset uuid");
    let page_uuid = Uuid::parse_str(&page_id).expect("page uuid");
    db::query!("DELETE FROM dataset_rows WHERE version_id IN (SELECT id FROM dataset_versions WHERE dataset_id = {dataset_uuid})")
        .delete()
        .await?;
    db::query!("DELETE FROM dataset_versions WHERE dataset_id = {dataset_uuid}")
        .delete()
        .await?;
    db::query!("DELETE FROM datasets WHERE id = {dataset_uuid}")
        .delete()
        .await?;
    app.post(base)
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_status(503)
        .assert_json_path("code", "LOOKUP_UNAVAILABLE");
    let _ = page_uuid;

    Ok(())
}

#[laravel::test]
async fn sensitive_or_email_mapped_public_lookup_requires_grant_or_privileged_staff(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "Sensitive Lookup")).await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("dataset id").to_owned();

    let sensitive_page = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Sensitive Lookup Page",
            "sensitive-lookup",
            json!([
                base_lookup_field(&dataset_id, 1),
                name_dependent(),
                email_dependent(true)
            ]),
        ),
    )
    .await;
    let sensitive_id = sensitive_page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &sensitive_id).await.assert_ok();

    let email_only_page = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "Email Mapped Page",
            "email-mapped-lookup",
            json!([base_lookup_field(&dataset_id, 1), email_dependent(false)]),
        ),
    )
    .await;
    let email_only_id = email_only_page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &email_only_id).await.assert_ok();

    app.post("/api/v1/public/pages/sensitive-lookup/lookup")
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "LOOKUP_AUTH_REQUIRED");
    app.post("/api/v1/public/pages/email-mapped-lookup/lookup")
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "LOOKUP_AUTH_REQUIRED");

    // Staff without the sensitive permission do not bypass the email proof gate.
    create_role(workspace_id, "staff_basic", "Staff Basic", &["master"]).await?;
    let basic = create_member(
        workspace_id,
        "lookup.basic@nuralink.test",
        "Basic Staff",
        "staff_basic",
        &[prodi],
    )
    .await?;
    create_api_token(basic.user.id, workspace_id, "lookup-basic-token").await?;
    app.post("/api/v1/public/pages/sensitive-lookup/lookup")
        .token("lookup-basic-token")
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "LOOKUP_AUTH_REQUIRED");

    // A sensitive-permitted staff member with project access sees mapped fields through the public API.
    create_role(workspace_id, "staff_sensitive", "Staff Sensitive", &["sensitive"]).await?;
    let sensitive = create_member(
        workspace_id,
        "lookup.sensitive@nuralink.test",
        "Sensitive Staff",
        "staff_sensitive",
        &[prodi],
    )
    .await?;
    create_api_token(sensitive.user.id, workspace_id, "lookup-sensitive-token").await?;
    let allowed = app
        .post("/api/v1/public/pages/sensitive-lookup/lookup")
        .token("lookup-sensitive-token")
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await;
    allowed
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("field_values.f_nama", "Alice")
        .assert_json_path("field_values.f_email", "alice@example.test")
        .assert_json_missing_path("data");

    // Sensitive staff assigned to another project are denied.
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    let other_scope = create_member(
        workspace_id,
        "lookup.other@nuralink.test",
        "Other Scope",
        "staff_sensitive",
        &[kemahasiswaan],
    )
    .await?;
    create_api_token(other_scope.user.id, workspace_id, "lookup-other-token").await?;
    app.post("/api/v1/public/pages/sensitive-lookup/lookup")
        .token("lookup-other-token")
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "LOOKUP_AUTH_REQUIRED");

    Ok(())
}

#[laravel::test]
async fn otp_verification_issues_scoped_single_use_grant_and_counts_attempts_and_expiry(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "OTP Lookup")).await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("dataset id").to_owned();
    let page = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "OTP Lookup Page",
            "otp-lookup",
            json!([
                base_lookup_field(&dataset_id, 1),
                name_dependent(),
                email_dependent(true)
            ]),
        ),
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &page_id).await.assert_ok();

    let lookup_url = "/api/v1/public/pages/otp-lookup/lookup";
    let start_url = "/api/v1/public/pages/otp-lookup/lookup/otp";
    let verify_url = "/api/v1/public/pages/otp-lookup/lookup/verify";

    app.post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "   " }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");
    let overlong = "K".repeat(257);
    app.post(start_url)
        .json(json!({ "field_id": "f_nim", "key": overlong }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");
    app.post(start_url).body("{").await.assert_bad_request();
    app.post(verify_url)
        .json(json!({ "field_id": "f_nim", "key": "A123", "challenge_id": Uuid::nil().to_string(), "code": "123456" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");
    app.post(verify_url)
        .json(json!({ "field_id": "f_nim", "key": "A123", "challenge_id": Uuid::nil().to_string(), "code": "" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    let start = app
        .post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await;
    start.assert_ok().assert_json_path(
        "message",
        "Jika data cocok, kode verifikasi telah dikirim ke email terdaftar.",
    );
    let challenge_id = start.json()["challenge_id"].as_str().expect("challenge id").to_owned();
    let challenge_uuid = Uuid::parse_str(&challenge_id).expect("challenge uuid");
    let challenge = challenge_row(challenge_uuid).await?.expect("challenge row");
    assert_eq!(challenge.attempts, 0);
    assert!(challenge.used_at.is_none());
    assert_eq!(challenge.key_digest.len(), 64);
    assert_eq!(challenge.code_digest.len(), 64);
    assert_ne!(challenge.key_digest, "A123");
    let now_seconds = laravel::now().timestamp().as_second();
    let ttl = challenge.expires_at.as_second() - now_seconds;
    assert!((599..=600).contains(&ttl), "ttl={ttl}");

    let body = lookup_outbox_body("alice@example.test")
        .await?
        .expect("lookup_otp email enqueued");
    let code = extract_code(&body);
    assert_eq!(code.len(), 6);
    assert!(body.contains("10 menit"));
    assert_ne!(challenge.code_digest, code);

    app.post(lookup_url)
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "LOOKUP_AUTH_REQUIRED");

    let wrong_code = if code == "000000" { "000001" } else { "000000" };
    app.post(verify_url)
        .json(json!({
            "field_id": "f_nim",
            "key": "A123",
            "challenge_id": challenge_id,
            "code": wrong_code
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "INVALID_CODE");
    assert_eq!(challenge_row(challenge_uuid).await?.expect("challenge").attempts, 1);

    let verified = app
        .post(verify_url)
        .json(json!({
            "field_id": "f_nim",
            "key": "A123",
            "challenge_id": challenge_id,
            "code": code
        }))
        .await;
    verified.assert_ok().assert_json_path("verified", true);
    let set_cookies: Vec<String> = verified
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .map(str::to_owned)
        .collect();
    let cookie_header = set_cookies
        .iter()
        .find(|value| value.starts_with("nuralink_lookup_"))
        .expect("lookup grant Set-Cookie");
    assert!(cookie_header.contains("Path=/"), "{cookie_header}");
    assert!(cookie_header.contains("HttpOnly"), "{cookie_header}");
    assert!(cookie_header.contains("SameSite=Strict"), "{cookie_header}");
    assert!(cookie_header.contains("Max-Age=600"), "{cookie_header}");
    assert!(!cookie_header.contains("Secure"), "{cookie_header}");
    let after_valid = challenge_row(challenge_uuid).await?.expect("challenge");
    assert!(after_valid.used_at.is_some());
    assert_eq!(after_valid.attempts, 1);

    let granted = app
        .post(lookup_url)
        .with_cookies_from(&verified)
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await;
    granted
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("field_values.f_nama", "Alice")
        .assert_json_path("field_values.f_email", "alice@example.test")
        .assert_json_missing_path("data");

    // The grant is bound to the normalized key.
    app.post(lookup_url)
        .with_cookies_from(&verified)
        .json(json!({ "field_id": "f_nim", "key": "B456" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "LOOKUP_AUTH_REQUIRED");

    // A consumed challenge can never be replayed and each invalid comparison increments attempts.
    app.post(verify_url)
        .json(json!({
            "field_id": "f_nim",
            "key": "A123",
            "challenge_id": challenge_id,
            "code": code
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "INVALID_CODE");
    let replayed = challenge_row(challenge_uuid).await?.expect("challenge");
    assert_eq!(replayed.attempts, 2);
    assert!(replayed.used_at.is_some());

    // Attempts == 4 still allows final verification; attempts >= 5 rejects even the right code.
    let final_start = app
        .post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "C789" }))
        .await;
    final_start.assert_ok();
    let final_id = final_start.json()["challenge_id"]
        .as_str()
        .expect("challenge id")
        .to_owned();
    let final_uuid = Uuid::parse_str(&final_id).expect("uuid");
    let final_code = extract_code(
        &lookup_outbox_body("carol@example.test")
            .await?
            .expect("carol otp email"),
    );
    db::query!("UPDATE lookup_email_challenges SET attempts = 4 WHERE id = {final_uuid}")
        .update()
        .await?;
    app.post(verify_url)
        .json(json!({
            "field_id": "f_nim",
            "key": "C789",
            "challenge_id": final_id,
            "code": final_code
        }))
        .await
        .assert_ok()
        .assert_json_path("verified", true);
    assert!(challenge_row(final_uuid).await?.expect("challenge").used_at.is_some());

    // Expired at equality (now == expires_at) is invalid and increments attempts.
    let expiry_start = app
        .post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "D012" }))
        .await;
    expiry_start.assert_ok();
    let expiry_id = expiry_start.json()["challenge_id"]
        .as_str()
        .expect("challenge id")
        .to_owned();
    let expiry_uuid = Uuid::parse_str(&expiry_id).expect("uuid");
    let expiry_code = extract_code(&lookup_outbox_body("dina@example.test").await?.expect("dina otp email"));
    app.travel(10.minutes());
    app.post(verify_url)
        .json(json!({
            "field_id": "f_nim",
            "key": "D012",
            "challenge_id": expiry_id,
            "code": expiry_code
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "INVALID_CODE");
    let expired = challenge_row(expiry_uuid).await?.expect("challenge");
    assert_eq!(expired.attempts, 1);
    assert!(expired.used_at.is_none());

    // A missing challenge is INVALID_CODE without creating a row.
    let missing_challenge = laravel::str::uuid7();
    app.post(verify_url)
        .json(json!({
            "field_id": "f_nim",
            "key": "A123",
            "challenge_id": missing_challenge.to_string(),
            "code": code
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "INVALID_CODE");
    assert!(challenge_row(missing_challenge).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn otp_start_is_generic_for_missing_or_invalid_email_and_enforces_ip_and_key_limits(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let dataset = create_dataset(&app, dataset_body(DEMO_PROJECT_PRODI_ID, "OTP Limits")).await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("dataset id").to_owned();
    let page = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "OTP Limits Page",
            "otp-limits",
            json!([base_lookup_field(&dataset_id, 1), email_dependent(true)]),
        ),
    )
    .await;
    let page_id = page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &page_id).await.assert_ok();

    let start_url = "/api/v1/public/pages/otp-limits/lookup/otp";
    let generic = "Jika data cocok, kode verifikasi telah dikirim ke email terdaftar.";

    // Invalid email and missing key still create a challenge and return the same generic answer.
    let invalid_email = app
        .post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "B456" }))
        .await;
    invalid_email
        .assert_ok()
        .assert_json_path("message", generic)
        .assert_json_path_where("challenge_id", |id: String| Uuid::parse_str(&id).is_ok());
    assert!(lookup_outbox_body("not-an-email").await?.is_none());
    let missing = app
        .post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "NO-SUCH-KEY" }))
        .await;
    missing.assert_ok().assert_json_path("message", generic);
    let otp_count = db::query!("SELECT count(*) AS count FROM email_outbox WHERE purpose = 'lookup_otp'")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(otp_count, 0);

    // Email verification is unavailable when the lookup has no unambiguous mapped email field.
    let no_email_page = create_page(
        &app,
        page_body(
            DEMO_PROJECT_PRODI_ID,
            "No Email Page",
            "otp-no-email",
            json!([base_lookup_field(&dataset_id, 1), name_dependent()]),
        ),
    )
    .await;
    let no_email_id = no_email_page["asset"]["id"].as_str().expect("page id").to_owned();
    publish_page(&app, &no_email_id).await.assert_ok();
    app.post("/api/v1/public/pages/otp-no-email/lookup/otp")
        .json(json!({ "field_id": "f_nim", "key": "A123" }))
        .await
        .assert_status(503)
        .assert_json_path("code", "LOOKUP_UNAVAILABLE");

    // Five starts are allowed per bound key per ten minutes; the sixth is rate limited.
    for _ in 0..5 {
        app.post(start_url)
            .json(json!({ "field_id": "f_nim", "key": "RL-1" }))
            .await
            .assert_ok();
    }
    app.post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "RL-1" }))
        .await
        .assert_status(429)
        .assert_json_path("code", "RATE_LIMITED")
        .assert_header("retry-after", "60");

    // IP limit counts every start attempt (including key-limited and unavailable lookups):
    // invalid email, missing key and no-email page used 3, five RL-1 starts used 5, the sixth
    // key-limited RL-1 used 1, so only RL-2 fits in the 10-per-minute IP bucket.
    app.post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "RL-2" }))
        .await
        .assert_ok();
    app.post(start_url)
        .json(json!({ "field_id": "f_nim", "key": "RL-3" }))
        .await
        .assert_status(429)
        .assert_json_path("code", "RATE_LIMITED");

    Ok(())
}

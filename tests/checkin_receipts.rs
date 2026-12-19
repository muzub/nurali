mod support;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use app::services::checkin::{check_in_eligible, checkin_pin_format_valid, hash_ticket_token, pin_expiry_is_valid};
use app::services::pages::StoredPageSettings;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{
    approve_submission, create_api_token, create_member, create_published_page, create_role, demo_id, principal,
    reject_submission, seed_demo, set_feature_enabled, submit_public_page,
};

fn future_timestamp(hours: i64) -> String {
    laravel::now().plus(hours.hours()).format("%Y-%m-%dT%H:%M:%SZ")
}

fn ts(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

fn ticket_page_body(
    title: &str,
    slug: &str,
    project_id: &str,
    approval: bool,
    pin: Option<&str>,
    pin_expires: Option<&str>,
) -> Value {
    let mut settings = json!({
        "ticket": true,
        "approval": approval,
    });
    if let Some(pin) = pin {
        settings["checkin_pin"] = json!(pin);
    }
    if let Some(expires) = pin_expires {
        settings["pin_expires"] = json!(expires);
    }
    json!({
        "project_id": project_id,
        "title": title,
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Name", "required": true },
                { "id": "f_email", "type": "email", "label": "Email", "sensitive": true }
            ],
            "settings": settings
        }
    })
}

async fn published_ticket_page(
    app: &Application,
    title: &str,
    slug: &str,
    project_id: &str,
    approval: bool,
    pin: &str,
    pin_expires: &str,
) -> (String, String) {
    let body = ticket_page_body(title, slug, project_id, approval, Some(pin), Some(pin_expires));
    create_published_page(app, body).await
}

async fn submit_named(app: &Application, slug: &str, name: &str) -> Value {
    let receipt = submit_public_page(app, slug, json!({ "f_name": name })).await;
    assert!(
        receipt["ticket_token"]
            .as_str()
            .is_some_and(|token| token.starts_with("tt_"))
    );
    receipt
}

async fn draft_settings_json(asset_uuid: Uuid) -> Value {
    let raw: Option<String> =
        db::query!("SELECT settings::text AS settings FROM asset_drafts WHERE asset_id = {asset_uuid}")
            .select_one_as::<String>()
            .await
            .expect("draft settings query");
    serde_json::from_str::<Value>(&raw.expect("draft settings")).expect("valid settings json")
}

async fn checkin_ticket(
    app: &Application,
    token: &str,
    asset_id: &str,
    ticket_token: &str,
    pin: &str,
) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/assets/{asset_id}/tickets/checkin"))
        .token(token)
        .json(json!({ "pin": pin, "ticket_token": ticket_token }))
        .await
}

#[test]
fn checkin_policy_helpers_match_acceptance_fixtures() {
    assert!(check_in_eligible(false, "pending"));
    assert!(!check_in_eligible(true, "pending"));
    assert!(check_in_eligible(true, "approved"));
    assert!(check_in_eligible(false, "approved"));
    assert!(!check_in_eligible(false, "rejected"));
    assert!(!check_in_eligible(true, "rejected"));

    let now = ts("2026-05-01T00:00:00Z");
    assert!(!pin_expiry_is_valid(Some("2026-05-01T00:00:00Z"), now));
    assert!(!pin_expiry_is_valid(Some("2026-05-01T00:00:00+00:00"), now));
    assert!(pin_expiry_is_valid(Some("2026-05-01T00:00:01Z"), now));
    assert!(pin_expiry_is_valid(Some("2026-05-01T00:00:01.000Z"), now));
    assert!(!pin_expiry_is_valid(Some("2026-05-01T01:00:00+01:00"), now));
    assert!(pin_expiry_is_valid(Some("2026-05-01T01:00:01+01:00"), now));
    assert!(!pin_expiry_is_valid(Some("2026-04-30T23:59:59Z"), now));
    assert!(!pin_expiry_is_valid(Some("not-a-timestamp"), now));
    assert!(!pin_expiry_is_valid(Some("   "), now));
    assert!(!pin_expiry_is_valid(None, now));

    assert!(checkin_pin_format_valid("1234"));
    assert!(checkin_pin_format_valid("12345"));
    assert!(checkin_pin_format_valid("123456"));
    assert!(!checkin_pin_format_valid("123"));
    assert!(!checkin_pin_format_valid("1234567"));
    assert!(!checkin_pin_format_valid("12ab"));
    assert!(!checkin_pin_format_valid("12 4"));
    assert!(!checkin_pin_format_valid(""));
    assert!(!checkin_pin_format_valid("１２３４"));

    let first = hash_ticket_token("tt_example-token_123");
    let second = hash_ticket_token("tt_example-token_123");
    assert_eq!(first, second);
    assert_eq!(first.len(), 64);
    assert!(first.chars().all(|character| character.is_ascii_hexdigit()));
    assert_eq!(first, hex::encode(Sha256::digest(b"tt_example-token_123")));
    assert_ne!(first, hash_ticket_token("tt_other"));
}

#[laravel::test]
async fn verify_checkin_pin_checks_hash_and_expiry(_app: Application) -> laravel::Result<()> {
    let pin_hash = laravel::hash::make(&app::services::checkin::checkin_pin_input("1234"))
        .await?
        .into_string();
    let settings = StoredPageSettings {
        ticket: true,
        checkin_pin_hash: Some(pin_hash),
        pin_expires: Some("2026-05-01T00:00:00Z".to_owned()),
        ..StoredPageSettings::default()
    };
    assert!(app::services::checkin::verify_checkin_pin("1234", &settings, ts("2026-04-30T23:59:59Z")).await);
    assert!(!app::services::checkin::verify_checkin_pin("1234", &settings, ts("2026-05-01T00:00:00Z")).await);
    assert!(!app::services::checkin::verify_checkin_pin("1234", &settings, ts("2026-05-01T00:00:01Z")).await);
    assert!(!app::services::checkin::verify_checkin_pin("0000", &settings, ts("2026-04-30T23:59:59Z")).await);
    assert!(!app::services::checkin::verify_checkin_pin("1234567", &settings, ts("2026-04-30T23:59:59Z")).await);
    let no_expiry = StoredPageSettings {
        pin_expires: None,
        ..settings.clone()
    };
    assert!(!app::services::checkin::verify_checkin_pin("1234", &no_expiry, ts("2026-04-30T23:59:59Z")).await);
    let no_hash = StoredPageSettings {
        checkin_pin_hash: None,
        ..settings
    };
    assert!(!app::services::checkin::verify_checkin_pin("1234", &no_hash, ts("2026-04-30T23:59:59Z")).await);
    Ok(())
}

#[laravel::test]
async fn page_settings_checkin_pin_validation_retention_and_public_redaction(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let expires = future_timestamp(3);

    let created = app
        .post("/api/v1/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "PIN Settings",
            "slug": "pin-settings",
            "initial_draft": {
                "settings": {
                    "ticket": true,
                    "checkin_pin": " 1234 ",
                    "pin_expires": format!("  {expires}  ")
                }
            }
        }))
        .await;
    created
        .assert_created()
        .assert_json_path("draft.settings.ticket", true)
        .assert_json_path("draft.settings.checkin_pin_set", true)
        .assert_json_path("draft.settings.pin_expires", expires.as_str())
        .assert_json_missing_path("draft.settings.checkin_pin")
        .assert_json_missing_path("draft.settings.checkin_pin_hash");
    let created_text = created.text();
    assert!(!created_text.contains("1234"));
    assert!(!created_text.contains("checkin_pin_hash"));
    assert!(!created_text.contains("nuralink-checkin-pin-v1"));
    let asset_id = created.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");

    let first_settings = draft_settings_json(asset_uuid).await;
    let first_hash = first_settings["checkin_pin_hash"]
        .as_str()
        .expect("pin hash stored")
        .to_owned();
    assert_ne!(first_hash, "1234");
    assert!(!first_hash.contains("1234"));
    assert_eq!(first_settings["ticket"], true);

    for bad_pin in ["12", "1234567", "12ab", "123 4", "١٢٣٤"] {
        app.put(format!("/api/v1/pages/{asset_id}/draft"))
            .token(DEMO_API_TOKEN)
            .json(json!({
                "expected_revision": 1,
                "settings": { "checkin_pin": bad_pin }
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path("field_errors.checkin_pin", "Check-in PIN must be 4 to 6 digits.");
    }
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "pin_expires": "not-a-timestamp" }
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path(
            "field_errors.pin_expires",
            "PIN expiry must be a valid RFC3339 timestamp.",
        );

    let blank_retained = app
        .put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "checkin_pin": "  ", "pin_expires": "" }
        }))
        .await;
    blank_retained
        .assert_ok()
        .assert_json_path("draft.revision", 2)
        .assert_json_path("draft.settings.checkin_pin_set", true)
        .assert_json_missing_path("draft.settings.pin_expires")
        .assert_json_missing_path("draft.settings.checkin_pin_hash");
    assert_eq!(draft_settings_json(asset_uuid).await["checkin_pin_hash"], first_hash);

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "settings": { "checkin_pin": "654321" }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 3)
        .assert_json_path("draft.settings.checkin_pin_set", true);
    let second_hash = draft_settings_json(asset_uuid).await["checkin_pin_hash"]
        .as_str()
        .expect("second pin hash")
        .to_owned();
    assert_ne!(second_hash, first_hash);
    assert!(!second_hash.contains("654321"));

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 3,
            "settings": { "collect_responses": true, "pin_expires": expires }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 4)
        .assert_json_path("draft.settings.checkin_pin_set", true)
        .assert_json_path("draft.settings.pin_expires", expires.as_str());

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 4,
            "settings": { "receipt": true, "locale": "en" }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 5)
        .assert_json_path("draft.settings.checkin_pin_set", true)
        .assert_json_path("draft.settings.pin_expires", expires.as_str())
        .assert_json_path("draft.settings.locale", "en");

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 5,
            "settings": { "pin_expires": null }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 6)
        .assert_json_missing_path("draft.settings.pin_expires")
        .assert_json_path("draft.settings.checkin_pin_set", true);
    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 6,
            "settings": { "pin_expires": expires }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.revision", 7)
        .assert_json_path("draft.settings.pin_expires", expires.as_str());

    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    published
        .assert_ok()
        .assert_json_path("draft.settings.checkin_pin_set", true)
        .assert_json_path("draft.settings.pin_expires", expires.as_str());

    let public = app.get("/api/v1/public/pages/pin-settings").await;
    public
        .assert_ok()
        .assert_json_path("settings.ticket", true)
        .assert_json_missing_path("settings.checkin_pin_set")
        .assert_json_missing_path("settings.pin_expires")
        .assert_json_missing_path("settings.checkin_pin")
        .assert_json_missing_path("settings.checkin_pin_hash");
    let public_text = public.text();
    assert!(!public_text.contains("checkin_pin"));
    assert!(!public_text.contains("pin_expires"));
    assert!(!public_text.contains("654321"));
    assert!(!public_text.contains("nuralink-checkin-pin-v1"));

    let stored_snapshot: Option<String> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_uuid} AND status = 'active'
         LIMIT 1"
    )
    .select_one_as::<String>()
    .await?;
    let snapshot: Value = serde_json::from_str(&stored_snapshot.expect("published snapshot")).expect("json");
    assert_eq!(snapshot["ticket"], true);
    assert_eq!(snapshot["pin_expires"], expires.as_str());
    assert_eq!(snapshot["checkin_pin_hash"], second_hash.as_str());

    Ok(())
}

#[laravel::test]
async fn public_receipt_and_ticket_verification_is_safe_and_scoped(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let expires = future_timestamp(2);
    let (asset_id, slug) = published_ticket_page(
        &app,
        "Receipt Event",
        "receipt-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let receipt = submit_named(&app, &slug, "Alice Secret").await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number").to_owned();
    let ticket_token = receipt["ticket_token"].as_str().expect("ticket token").to_owned();

    let submission_uuid = Uuid::parse_str(&submission_id).expect("uuid");
    let stored_hash: Option<Option<String>> =
        db::query!("SELECT ticket_hash FROM submissions WHERE id = {submission_uuid}")
            .select_one_as()
            .await?;
    let stored_hash = stored_hash.flatten();
    assert_eq!(stored_hash.as_deref(), Some(hash_ticket_token(&ticket_token).as_str()));

    let by_receipt = app
        .get(format!("/api/v1/public/pages/{slug}/receipts/{receipt_number}"))
        .await;
    by_receipt
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("receipt.status_label", "Pending")
        .assert_json_path("receipt.status_category", "pending")
        .assert_json_path("receipt.receipt_number", receipt_number.as_str())
        .assert_json_path("receipt.asset_title", "Receipt Event")
        .assert_json_path("receipt.slug", slug.as_str())
        .assert_json_path("receipt.version", 1)
        .assert_json_path("receipt.status", "pending")
        .assert_json_path_where("receipt.submitted_at", |value: String| !value.is_empty())
        .assert_json_missing_path("receipt.answers")
        .assert_json_missing_path("receipt.ticket_token")
        .assert_json_missing_path("receipt.submission_id")
        .assert_json_missing_path("receipt.id")
        .assert_json_missing_path("receipt_number")
        .assert_json_missing_path("ticket_token");
    let receipt_text = by_receipt.text();
    assert!(!receipt_text.contains("Alice Secret"));
    assert!(!receipt_text.contains("alice"));
    assert!(!receipt_text.contains(&submission_id));
    assert!(!receipt_text.contains(&ticket_token));
    assert!(!receipt_text.contains("answers"));

    let by_ticket = app
        .get(format!("/api/v1/public/pages/{slug}/tickets/{ticket_token}"))
        .await;
    by_ticket
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("ticket.status_label", "Pending")
        .assert_json_path("ticket.status_category", "pending")
        .assert_json_path("ticket.receipt_number", receipt_number.as_str())
        .assert_json_path("ticket.asset_title", "Receipt Event")
        .assert_json_path("ticket.slug", slug.as_str())
        .assert_json_path("ticket.version", 1)
        .assert_json_path("ticket.status", "pending")
        .assert_json_path_where("ticket.submitted_at", |value: String| !value.is_empty())
        .assert_json_missing_path("ticket.ticket_token")
        .assert_json_missing_path("ticket.submission_id")
        .assert_json_missing_path("receipt");
    let ticket_text = by_ticket.text();
    assert!(!ticket_text.contains("Alice Secret"));
    assert!(!ticket_text.contains(&submission_id));
    assert!(!ticket_text.contains(&ticket_token));

    // Restored legacy/backup rows may have only the raw token; verification must still succeed.
    db::query!("UPDATE submissions SET ticket_hash = NULL WHERE id = {submission_uuid}")
        .statement()
        .await?;
    app.get(format!("/api/v1/public/pages/{slug}/tickets/{ticket_token}"))
        .await
        .assert_ok()
        .assert_json_path("ticket.receipt_number", receipt_number.as_str())
        .assert_json_missing_path("ticket.ticket_token")
        .assert_json_missing_path("ticket.submission_id");

    app.get(format!("/api/v1/public/pages/{slug}/receipts/RC-2026-UNKNOWN"))
        .await
        .assert_not_found()
        .assert_json_path("code", "RECEIPT_NOT_FOUND")
        .assert_json_path("message", "Receipt not found");
    app.get(format!("/api/v1/public/pages/{slug}/tickets/tt_unknown"))
        .await
        .assert_not_found()
        .assert_json_path("code", "TICKET_NOT_FOUND")
        .assert_json_path("message", "Ticket not found");
    app.get(format!("/api/v1/public/pages/no-such-page/receipts/{receipt_number}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "RECEIPT_NOT_FOUND");
    app.get(format!("/api/v1/public/pages/no-such-page/tickets/{ticket_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "TICKET_NOT_FOUND");

    let (_other_asset, other_slug) = published_ticket_page(
        &app,
        "Other Event",
        "other-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    app.get(format!("/api/v1/public/pages/{other_slug}/receipts/{receipt_number}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "RECEIPT_NOT_FOUND");
    app.get(format!("/api/v1/public/pages/{other_slug}/tickets/{ticket_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "TICKET_NOT_FOUND");

    let second = submit_named(&app, &slug, "Bob").await;
    let second_submission_id = second["submission_id"].as_str().expect("submission id").to_owned();
    let second_receipt = second["receipt_number"].as_str().expect("receipt").to_owned();
    let second_token = second["ticket_token"].as_str().expect("token").to_owned();
    let second_submission_uuid = Uuid::parse_str(&second_submission_id).expect("uuid");
    db::query!("UPDATE submissions SET anonymized_at = now() WHERE id = {second_submission_uuid}")
        .update()
        .await?;
    app.get(format!("/api/v1/public/pages/{slug}/receipts/{second_receipt}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "RECEIPT_NOT_FOUND");
    app.get(format!("/api/v1/public/pages/{slug}/tickets/{second_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "TICKET_NOT_FOUND");

    let revoked = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/ticket/revoke"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    revoked
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("revoked", true);
    app.get(format!("/api/v1/public/pages/{slug}/receipts/{receipt_number}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "RECEIPT_NOT_FOUND");
    app.get(format!("/api/v1/public/pages/{slug}/tickets/{ticket_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "TICKET_NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn api_check_in_ticket_and_submission_success_and_error_cases(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let expires = future_timestamp(2);
    let (asset_id, slug) = published_ticket_page(
        &app,
        "Check-in Flow",
        "checkin-flow",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let first = submit_named(&app, &slug, "Alice").await;
    let second = submit_named(&app, &slug, "Bob").await;
    let first_id = first["submission_id"].as_str().expect("id").to_owned();
    let first_token = first["ticket_token"].as_str().expect("token").to_owned();
    let second_id = second["submission_id"].as_str().expect("id").to_owned();

    let valid_body = json!({ "pin": "1234", "ticket_token": first_token });
    app.post(format!("/api/v1/assets/{asset_id}/tickets/checkin"))
        .json(valid_body.clone())
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.post("/api/v1/assets/not-a-uuid/tickets/checkin")
        .token(DEMO_API_TOKEN)
        .json(valid_body.clone())
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    app.post(format!("/api/v1/assets/{asset_id}/tickets/checkin"))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.post(format!("/api/v1/assets/{asset_id}/tickets/checkin"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "ticket_token": first_token }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.pin", "PIN is required.");

    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &first_token, "0000")
        .await
        .assert_forbidden()
        .assert_json_path("code", "CHECKIN_PIN_INVALID")
        .assert_json_path("message", "The staff PIN is invalid or expired");
    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, "tt_missing-token", "1234")
        .await
        .assert_not_found()
        .assert_json_path("code", "TICKET_NOT_FOUND")
        .assert_json_path("message", "Ticket not found");
    app.post(format!("/api/v1/assets/{asset_id}/tickets/checkin"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "pin": "1234" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_TICKET")
        .assert_json_path("message", "A submission UUID or ticket token is required");
    app.post(format!("/api/v1/assets/{asset_id}/submissions/{second_id}/checkin"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "pin": "1234", "ticket_token": first_token }))
        .await
        .assert_not_found()
        .assert_json_path("code", "TICKET_NOT_FOUND");

    let checked_in = checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &first_token, "1234").await;
    checked_in
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("submission_id", first_id.as_str())
        .assert_json_path_where("checked_in_at", |value: String| !value.is_empty());

    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &first_token, "1234")
        .await
        .assert_status(409)
        .assert_json_path("code", "ALREADY_CHECKED_IN")
        .assert_json_path("message", "This registration has already been checked in");

    let by_submission = app
        .post(format!("/api/v1/assets/{asset_id}/submissions/{second_id}/checkin"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "pin": "1234" }))
        .await;
    by_submission
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("submission_id", second_id.as_str());
    let detail = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{second_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    detail
        .assert_ok()
        .assert_json_path("id", second_id.as_str())
        .assert_json_path("has_ticket", true)
        .assert_json_path_where("checked_in_at", |value: String| !value.is_empty())
        .assert_json_missing_path("ticket_revoked_at");
    let list = app
        .get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await;
    list.assert_ok()
        .assert_json_path("total", 2)
        .assert_json_path("submissions.0.has_ticket", true)
        .assert_json_path_where("submissions.0.checked_in_at", |value: String| !value.is_empty());

    let missing_id = laravel::str::uuid7();
    app.post(format!("/api/v1/assets/{asset_id}/submissions/{missing_id}/checkin"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "pin": "1234" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "Submission not found for this event");

    let audit_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM audit_events WHERE action = 'checkin_completed'")
            .scalar::<i64>()
            .await?;
    assert_eq!(audit_count, Some(2));

    Ok(())
}

#[laravel::test]
async fn api_check_in_enforces_approval_pin_expiry_and_ticket_policy(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let expires = future_timestamp(2);

    let (approval_asset, approval_slug) = published_ticket_page(
        &app,
        "Approval Event",
        "approval-event",
        DEMO_PROJECT_PRODI_ID,
        true,
        "1234",
        &expires,
    )
    .await;
    let pending = submit_named(&app, &approval_slug, "Alice").await;
    let pending_id = pending["submission_id"].as_str().expect("id").to_owned();
    let pending_token = pending["ticket_token"].as_str().expect("token").to_owned();
    checkin_ticket(&app, DEMO_API_TOKEN, &approval_asset, &pending_token, "1234")
        .await
        .assert_status(409)
        .assert_json_path("code", "NOT_APPROVED")
        .assert_json_path(
            "message",
            "The registration is not eligible for check-in under its original form policy",
        );
    approve_submission(&app, DEMO_API_TOKEN, &approval_asset, &pending_id).await;
    checkin_ticket(&app, DEMO_API_TOKEN, &approval_asset, &pending_token, "1234")
        .await
        .assert_ok()
        .assert_json_path("success", true);

    let rejected = submit_named(&app, &approval_slug, "Bob").await;
    let rejected_id = rejected["submission_id"].as_str().expect("id").to_owned();
    let rejected_token = rejected["ticket_token"].as_str().expect("token").to_owned();
    reject_submission(&app, DEMO_API_TOKEN, &approval_asset, &rejected_id, "Incomplete").await;
    checkin_ticket(&app, DEMO_API_TOKEN, &approval_asset, &rejected_token, "1234")
        .await
        .assert_status(409)
        .assert_json_path("code", "NOT_APPROVED");

    let (expired_asset, expired_slug) = published_ticket_page(
        &app,
        "Expired PIN",
        "expired-pin",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        "2020-01-01T00:00:00Z",
    )
    .await;
    let expired = submit_named(&app, &expired_slug, "Carol").await;
    checkin_ticket(
        &app,
        DEMO_API_TOKEN,
        &expired_asset,
        expired["ticket_token"].as_str().expect("token"),
        "1234",
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "CHECKIN_PIN_INVALID");

    let no_expiry_body = ticket_page_body(
        "No Expiry PIN",
        "no-expiry-pin",
        DEMO_PROJECT_PRODI_ID,
        false,
        Some("1234"),
        None,
    );
    let (no_expiry_asset, no_expiry_slug) = create_published_page(&app, no_expiry_body).await;
    let no_expiry = submit_named(&app, &no_expiry_slug, "Dana").await;
    checkin_ticket(
        &app,
        DEMO_API_TOKEN,
        &no_expiry_asset,
        no_expiry["ticket_token"].as_str().expect("token"),
        "1234",
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "CHECKIN_PIN_INVALID");

    let no_pin_body = ticket_page_body("No PIN", "no-pin", DEMO_PROJECT_PRODI_ID, false, None, Some(&expires));
    let (no_pin_asset, no_pin_slug) = create_published_page(&app, no_pin_body).await;
    let no_pin = submit_named(&app, &no_pin_slug, "Eve").await;
    checkin_ticket(
        &app,
        DEMO_API_TOKEN,
        &no_pin_asset,
        no_pin["ticket_token"].as_str().expect("token"),
        "1234",
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "CHECKIN_PIN_INVALID");

    let (policy_asset, policy_slug) = published_ticket_page(
        &app,
        "Policy Event",
        "policy-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let policy_receipt = submit_named(&app, &policy_slug, "Frank").await;
    let policy_id = policy_receipt["submission_id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/pages/{policy_asset}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Policy Event v2" }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/pages/{policy_asset}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    let policy_asset_uuid = Uuid::parse_str(&policy_asset).expect("uuid");
    db::query!(
        "UPDATE asset_published_versions
         SET settings_snapshot = jsonb_set(settings_snapshot, ARRAY['ticket'], 'false'::jsonb)
         WHERE asset_id = {policy_asset_uuid} AND version = 1"
    )
    .update()
    .await?;
    app.post(format!("/api/v1/assets/{policy_asset}/submissions/{policy_id}/checkin"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "pin": "1234" }))
        .await
        .assert_status(409)
        .assert_json_path("code", "TICKET_POLICY_UNAVAILABLE")
        .assert_json_path(
            "message",
            "The original form version does not contain a verifiable ticket policy. Ask an administrator to review the registration.",
        );

    Ok(())
}

#[laravel::test]
async fn checkin_event_mismatch_reports_actual_event_and_hides_inaccessible_title(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let expires = future_timestamp(2);

    let (asset_a, slug_a) = published_ticket_page(
        &app,
        "Event A",
        "event-a",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let (asset_b, slug_b) = published_ticket_page(
        &app,
        "Event B",
        "event-b",
        DEMO_PROJECT_KEMAHASISWAAN_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let _receipt_a = submit_named(&app, &slug_a, "Alice").await;
    let receipt_b = submit_named(&app, &slug_b, "Bob").await;
    let token_b = receipt_b["ticket_token"].as_str().expect("token").to_owned();

    checkin_ticket(&app, DEMO_API_TOKEN, &asset_a, &token_b, "1234")
        .await
        .assert_status(409)
        .assert_json_path("code", "TICKET_EVENT_MISMATCH")
        .assert_json_path("message", "Ticket belongs to a different event")
        .assert_json_path("actual_asset_id", asset_b.as_str())
        .assert_json_path("event_title", "Event B");

    let staff = create_member(
        workspace_id,
        "checkin.staff@nuralink.test",
        "Checkin Staff",
        "field_staff",
        &[prodi],
    )
    .await?;
    let staff_token = "checkin-staff-token";
    create_api_token(staff.user.id, workspace_id, staff_token).await?;

    let hidden = checkin_ticket(&app, staff_token, &asset_a, &token_b, "1234").await;
    hidden
        .assert_status(409)
        .assert_json_path("code", "TICKET_EVENT_MISMATCH")
        .assert_json_path("actual_asset_id", asset_b.as_str())
        .assert_json_missing_path("event_title");
    assert!(!hidden.text().contains("Event B"));

    checkin_ticket(&app, staff_token, &asset_b, &token_b, "1234")
        .await
        .assert_forbidden()
        .assert_json_path("code", "CHECKIN_DISABLED")
        .assert_json_path("message", "Check-in is not available for this event");

    create_role(workspace_id, "checkin_missing", "Checkin Missing", &["responses"]).await?;
    let missing_permission = create_member(
        workspace_id,
        "checkin.missing@nuralink.test",
        "Checkin Missing",
        "checkin_missing",
        &[prodi],
    )
    .await?;
    create_api_token(missing_permission.user.id, workspace_id, "checkin-missing-token").await?;
    let receipt_a = submit_named(&app, &slug_a, "Cara").await;
    checkin_ticket(
        &app,
        "checkin-missing-token",
        &asset_a,
        receipt_a["ticket_token"].as_str().expect("token"),
        "1234",
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn checkin_feature_gates_and_unpublished_assets_are_disabled(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let expires = future_timestamp(2);
    let (asset_id, slug) = published_ticket_page(
        &app,
        "Gated Event",
        "gated-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let receipt = submit_named(&app, &slug, "Alice").await;
    let token = receipt["ticket_token"].as_str().expect("token").to_owned();

    set_feature_enabled(workspace_id, "checkin", false).await?;
    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &token, "1234")
        .await
        .assert_forbidden()
        .assert_json_path("code", "CHECKIN_DISABLED");
    set_feature_enabled(workspace_id, "checkin", true).await?;

    set_feature_enabled(workspace_id, "pages", false).await?;
    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &token, "1234")
        .await
        .assert_forbidden()
        .assert_json_path("code", "CHECKIN_DISABLED");
    set_feature_enabled(workspace_id, "pages", true).await?;

    let draft_body = ticket_page_body(
        "Draft Event",
        "draft-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        Some("1234"),
        Some(&expires),
    );
    let draft = app.post("/api/v1/pages").token(DEMO_API_TOKEN).json(draft_body).await;
    draft.assert_created();
    let draft_asset_id = draft.json()["asset"]["id"].as_str().expect("asset id").to_owned();
    checkin_ticket(&app, DEMO_API_TOKEN, &draft_asset_id, &token, "1234")
        .await
        .assert_forbidden()
        .assert_json_path("code", "CHECKIN_DISABLED");

    let missing_asset = laravel::str::uuid7();
    checkin_ticket(&app, DEMO_API_TOKEN, &missing_asset.to_string(), &token, "1234")
        .await
        .assert_forbidden()
        .assert_json_path("code", "CHECKIN_DISABLED");

    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &token, "1234")
        .await
        .assert_ok()
        .assert_json_path("success", true);

    app.put(format!("/api/v1/pages/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "ticket": false }
        }))
        .await
        .assert_ok()
        .assert_json_path("draft.settings.ticket", false);
    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &token, "1234")
        .await
        .assert_forbidden()
        .assert_json_path("code", "CHECKIN_DISABLED");

    Ok(())
}

#[laravel::test]
async fn checkin_rate_limit_allows_thirty_attempts_per_minute_with_retry_after(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let expires = future_timestamp(2);
    let (asset_id, slug) = published_ticket_page(
        &app,
        "Rate Event",
        "rate-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let receipt = submit_named(&app, &slug, "Alice").await;
    let token = receipt["ticket_token"].as_str().expect("token").to_owned();

    // Freeze the test clock so the token bucket cannot refill during the 30-attempt burst.
    app.freeze_time();
    for _ in 0..30 {
        checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &token, "0000")
            .await
            .assert_forbidden()
            .assert_json_path("code", "CHECKIN_PIN_INVALID");
    }
    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &token, "1234")
        .await
        .assert_too_many_requests()
        .assert_header("retry-after", "60")
        .assert_json_path("code", "RATE_LIMITED");

    app.travel(61.seconds());
    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &token, "1234")
        .await
        .assert_ok()
        .assert_json_path("success", true);

    Ok(())
}

#[laravel::test]
async fn ticket_revoke_api_rules_permissions_and_effects(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let expires = future_timestamp(2);
    let (asset_id, slug) = published_ticket_page(
        &app,
        "Revoke Event",
        "revoke-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let first = submit_named(&app, &slug, "Alice").await;
    let first_id = first["submission_id"].as_str().expect("id").to_owned();
    let first_token = first["ticket_token"].as_str().expect("token").to_owned();
    let second = submit_named(&app, &slug, "Bob").await;
    let second_id = second["submission_id"].as_str().expect("id").to_owned();
    let second_token = second["ticket_token"].as_str().expect("token").to_owned();
    let revoke_url = format!("/api/v1/assets/{asset_id}/submissions/{first_id}/ticket/revoke");

    app.post(&revoke_url)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post("/api/v1/assets/not-a-uuid/submissions/whatever/ticket/revoke")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/not-a-uuid/ticket/revoke"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_ID");

    let missing_asset = laravel::str::uuid7();
    app.post(format!(
        "/api/v1/assets/{missing_asset}/submissions/{first_id}/ticket/revoke"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    let missing_submission = laravel::str::uuid7();
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{missing_submission}/ticket/revoke"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "TICKET_NOT_FOUND")
    .assert_json_path("message", "Ticket not found");

    let no_ticket_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "No Ticket Event",
        "slug": "no-ticket-event",
        "initial_draft": {
            "fields": [{ "id": "f_name", "type": "short", "label": "Name", "required": true }]
        }
    });
    let (no_ticket_asset, no_ticket_slug) = create_published_page(&app, no_ticket_body).await;
    let no_ticket_receipt = submit_public_page(&app, &no_ticket_slug, json!({ "f_name": "No Ticket" })).await;
    let no_ticket_id = no_ticket_receipt["submission_id"].as_str().expect("id").to_owned();
    app.post(format!(
        "/api/v1/assets/{no_ticket_asset}/submissions/{no_ticket_id}/ticket/revoke"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "TICKET_NOT_FOUND");

    create_role(
        workspace_id,
        "revoke_responses_only",
        "Revoke Responses Only",
        &["responses"],
    )
    .await?;
    create_role(workspace_id, "revoke_approve_only", "Revoke Approve Only", &["approve"]).await?;
    create_role(workspace_id, "revoke_both", "Revoke Both", &["responses", "approve"]).await?;
    let responses_only = create_member(
        workspace_id,
        "revoke.responses@nuralink.test",
        "Revoke Responses",
        "revoke_responses_only",
        &[prodi],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "revoke-responses-token").await?;
    let approve_only = create_member(
        workspace_id,
        "revoke.approve@nuralink.test",
        "Revoke Approve",
        "revoke_approve_only",
        &[prodi],
    )
    .await?;
    create_api_token(approve_only.user.id, workspace_id, "revoke-approve-token").await?;
    let no_project = create_member(
        workspace_id,
        "revoke.noproject@nuralink.test",
        "Revoke No Project",
        "revoke_both",
        &[],
    )
    .await?;
    create_api_token(no_project.user.id, workspace_id, "revoke-noproject-token").await?;

    for token in [
        "revoke-responses-token",
        "revoke-approve-token",
        "revoke-noproject-token",
    ] {
        app.post(&revoke_url)
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    let revoked = app.post(&revoke_url).token(DEMO_API_TOKEN).await;
    revoked
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("revoked", true);
    let first_uuid = Uuid::parse_str(&first_id).expect("uuid");
    let revoked_at: Option<Option<Timestamp>> =
        db::query!("SELECT ticket_revoked_at FROM submissions WHERE id = {first_uuid}")
            .select_one_as()
            .await?;
    assert!(revoked_at.flatten().is_some());

    app.post(&revoke_url)
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(409)
        .assert_json_path("code", "TICKET_REVOKED")
        .assert_json_path("message", "Ticket has already been revoked");
    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &first_token, "1234")
        .await
        .assert_status(410)
        .assert_json_path("code", "TICKET_REVOKED")
        .assert_json_path("message", "Ticket has been revoked");
    app.post(format!("/api/v1/assets/{asset_id}/submissions/{first_id}/checkin"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "pin": "1234" }))
        .await
        .assert_status(410)
        .assert_json_path("code", "TICKET_REVOKED");

    let detail = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{first_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    detail
        .assert_ok()
        .assert_json_path("has_ticket", true)
        .assert_json_path_where("ticket_revoked_at", |value: String| !value.is_empty());

    checkin_ticket(&app, DEMO_API_TOKEN, &asset_id, &second_token, "1234")
        .await
        .assert_ok()
        .assert_json_path("submission_id", second_id.as_str());

    let audit_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM audit_events WHERE action = 'ticket_revoked'")
            .scalar::<i64>()
            .await?;
    assert_eq!(audit_count, Some(1));

    Ok(())
}

#[laravel::test]
async fn web_checkin_and_ticket_revoke_routes_render_and_handle_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let expires = future_timestamp(2);
    let (asset_id, slug) = published_ticket_page(
        &app,
        "Web Check-in Event",
        "web-checkin-event",
        DEMO_PROJECT_PRODI_ID,
        false,
        "1234",
        &expires,
    )
    .await;
    let first = submit_named(&app, &slug, "Alice").await;
    let first_id = first["submission_id"].as_str().expect("id").to_owned();
    let first_token = first["ticket_token"].as_str().expect("token").to_owned();
    let second = submit_named(&app, &slug, "Bob").await;
    let second_token = second["ticket_token"].as_str().expect("token").to_owned();

    app.get("/check-in").await.assert_redirect_to("/login");

    app.get("/check-in")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("CheckIn/Index")
        .equals("can_checkin", true)
        .equals("initial_asset_id", json!(null))
        .has_count("events", 1)
        .equals("events.0.asset_id", asset_id.as_str())
        .equals("events.0.title", "Web Check-in Event")
        .equals("events.0.slug", slug.as_str())
        .equals("events.0.project_id", DEMO_PROJECT_PRODI_ID);

    app.get(format!("/check-in?asset={asset_id}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("CheckIn/Index")
        .equals("initial_asset_id", asset_id.as_str());

    app.get("/check-in")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("CheckIn/Index")
        .equals("can_checkin", false)
        .has_count("events", 0);

    let staff = create_member(
        workspace_id,
        "web.checkin.staff@nuralink.test",
        "Web Checkin Staff",
        "field_staff",
        &[prodi],
    )
    .await?;
    app.get("/check-in")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_inertia()
        .component("CheckIn/Index")
        .equals("can_checkin", true)
        .has_count("events", 1);

    let success = app
        .post("/check-in")
        .acting_as(&admin)
        .json(json!({
            "asset_id": asset_id,
            "reference": first_token,
            "pin": "1234"
        }))
        .await;
    success.assert_redirect_to("/check-in");
    app.get("/check-in")
        .acting_as(&admin)
        .with_cookies_from(&success)
        .await
        .assert_ok()
        .assert_inertia()
        .component("CheckIn/Index")
        .flash("toast", "Check-in berhasil.");
    let first_uuid = Uuid::parse_str(&first_id).expect("uuid");
    let checked_in_at: Option<Option<Timestamp>> =
        db::query!("SELECT checked_in_at FROM submissions WHERE id = {first_uuid}")
            .select_one_as()
            .await?;
    assert!(checked_in_at.flatten().is_some());

    let wrong_pin = app
        .post("/check-in")
        .acting_as(&admin)
        .from("/check-in")
        .header("content-type", "application/json")
        .header("accept", "text/html")
        .body(
            json!({
                "asset_id": asset_id,
                "reference": second_token,
                "pin": "0000"
            })
            .to_string(),
        )
        .await;
    wrong_pin.assert_redirect_back_with_errors(&["general"]);
    app.get("/check-in")
        .acting_as(&admin)
        .with_cookies_from(&wrong_pin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("CheckIn/Index")
        .equals("errors.general", "PIN petugas tidak valid atau kedaluwarsa.");

    let wrong_pin_json = app
        .post("/check-in")
        .acting_as(&admin)
        .json(json!({
            "asset_id": asset_id,
            "reference": second_token,
            "pin": "0000"
        }))
        .await;
    wrong_pin_json
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "PIN petugas tidak valid atau kedaluwarsa.");

    let by_submission = app
        .post("/check-in")
        .acting_as(&admin)
        .json(json!({
            "asset_id": asset_id,
            "reference": second["submission_id"].as_str().expect("submission id"),
            "pin": "1234"
        }))
        .await;
    by_submission.assert_redirect_to("/check-in");

    create_role(
        workspace_id,
        "web_revoke_responses",
        "Web Revoke Responses",
        &["responses"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "web.revoke.responses@nuralink.test",
        "Web Revoke Responses",
        "web_revoke_responses",
        &[prodi],
    )
    .await?;
    let revoke_url = format!("/responses/{asset_id}/{first_id}/ticket/revoke");
    app.post(&revoke_url)
        .acting_as(&responses_only)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let revoke_body = json!({});
    let revoked = app.post(&revoke_url).acting_as(&admin).json(revoke_body).await;
    revoked.assert_redirect_to(format!("/responses?asset={asset_id}&submission={first_id}"));
    app.get(format!("/responses?asset={asset_id}&submission={first_id}"))
        .acting_as(&admin)
        .with_cookies_from(&revoked)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Responses/Index")
        .equals("selected.id", first_id.as_str())
        .flash("toast", "Tiket berhasil dicabut.");

    let repeat = app.post(&revoke_url).acting_as(&admin).json(json!({})).await;
    repeat
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Tiket sudah dicabut.");

    Ok(())
}

mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::seed_demo;

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

async fn create_microsite(app: &Application, title: &str, slug: &str, bio: &str, body: &str) -> Value {
    let response = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": title,
            "description": "Deskripsi rahasia",
            "slug": slug,
            "content": {
                "profile": { "display_name": title, "bio": bio },
                "theme": { "accent": "#0f7a4f", "style": "minimal" },
                "blocks": [{ "id": "b1", "type": "text", "title": "Info", "body": body }]
            }
        }))
        .await;
    response.assert_created();
    response.json()
}

async fn unlock(app: &Application, slug: &str, ip: [u8; 4], body: Value) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/public/microsites/{slug}/unlock"))
        .with_ip(ip)
        .json(body)
        .await
}

#[laravel::test]
async fn protected_microsite_locks_shell_unlocks_with_signed_cookie_and_republish_invalidates(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-05T10:00:00Z"));

    let created = create_microsite(&app, "Rahasia", "rahasia", "Bio rahasia", "Isi rahasia").await;
    let id = created["microsite"]["id"].as_str().expect("microsite id").to_owned();
    let microsite_uuid = Uuid::parse_str(&id).expect("microsite uuid");
    assert_eq!(created["protected"], false);
    assert_eq!(created["password_set"], false);
    assert!(created["content"]["profile"]["bio"] == "Bio rahasia");

    // Protecting without a password is rejected.
    let missing_password = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "protected": true }))
        .await;
    missing_password
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_eq!(
        missing_password.json()["field_errors"]["password"].as_str(),
        Some("password is required")
    );

    // Enable protection with a password.
    let updated = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "protected": true, "password": "sandi-rahasia" }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("protected", true)
        .assert_json_path("password_set", true)
        .assert_json_path("microsite.revision", 2);
    assert!(!updated.text().contains("password_hash"));
    assert!(!updated.text().contains("sandi-rahasia"));

    let stored_hash: Option<String> =
        db::query!("SELECT password_hash FROM microsite_drafts WHERE microsite_id = {microsite_uuid}")
            .select_one_as::<String>()
            .await?;
    let stored_hash = stored_hash.expect("password hash");
    assert_ne!(stored_hash, "sandi-rahasia");
    assert!(stored_hash.starts_with("$2"), "password must be bcrypt hashed");

    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("protected", true)
        .assert_json_path("password_set", true);

    // Locked shell hides profile bio and blocks.
    let locked = app.get("/api/v1/public/microsites/rahasia").await;
    locked
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("locked", true)
        .assert_json_path("protected", true)
        .assert_json_path("title", "Rahasia")
        .assert_json_path("content.profile.bio", "")
        .assert_json_path("content.profile.display_name", "Rahasia");
    let locked_json = locked.json();
    assert!(locked_json["content"]["blocks"].as_array().expect("blocks").is_empty());
    assert!(!locked.text().contains("Bio rahasia"));
    assert!(!locked.text().contains("Isi rahasia"));

    // Locked counter and click are refused without a grant.
    app.get("/api/v1/public/microsites/rahasia/visitor-count")
        .await
        .assert_forbidden()
        .assert_json_path("code", "MICROSITE_LOCKED");
    app.post("/api/v1/public/microsites/rahasia/clicks")
        .json(json!({ "blockId": "b1" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "MICROSITE_LOCKED");

    // Invalid unlock payloads and wrong passwords.
    app.post("/api/v1/public/microsites/rahasia/unlock")
        .with_ip([203, 0, 113, 90])
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");
    unlock(&app, "rahasia", [203, 0, 113, 91], json!({ "password": "salah" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "INVALID_PASSWORD");
    unlock(&app, "rahasia", [203, 0, 113, 92], json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "INVALID_PASSWORD");

    // Correct password returns unlocked DTO and sets the signed HttpOnly cookie.
    let unlocked = unlock(
        &app,
        "rahasia",
        [203, 0, 113, 93],
        json!({ "password": "sandi-rahasia" }),
    )
    .await;
    unlocked
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("locked", false)
        .assert_json_path("protected", true)
        .assert_json_path("content.profile.bio", "Bio rahasia")
        .assert_json_path("content.blocks.0.body", "Isi rahasia");
    let set_cookie = unlocked.header("set-cookie").expect("set-cookie header").to_owned();
    let cookie_name = format!("tautan_micro_{}", id.replace('-', ""));
    assert!(set_cookie.starts_with(&format!("{cookie_name}=")));
    assert!(set_cookie.contains("Path=/api/v1/public/microsites/rahasia"));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    assert!(set_cookie.contains("Max-Age=3600"));
    let cookie_value = unlocked.cookie(&cookie_name).expect("microsite grant cookie");
    assert_eq!(cookie_value.matches('.').count(), 1, "grant has expiry.signature");

    // Valid grant opens the full page, visitor counter and clicks.
    let opened = app
        .get("/api/v1/public/microsites/rahasia")
        .cookie(&cookie_name, &cookie_value)
        .await;
    opened
        .assert_ok()
        .assert_json_path("locked", false)
        .assert_json_path("protected", true)
        .assert_json_path("content.blocks.0.body", "Isi rahasia");
    app.get("/api/v1/public/microsites/rahasia/visitor-count")
        .cookie(&cookie_name, &cookie_value)
        .await
        .assert_ok()
        .assert_json_path("views", 2);
    app.post("/api/v1/public/microsites/rahasia/clicks")
        .cookie(&cookie_name, &cookie_value)
        .json(json!({ "blockId": "b1" }))
        .await
        .assert_ok()
        .assert_json_path("accepted", true);

    // Tampered grant is rejected.
    let tampered = app
        .get("/api/v1/public/microsites/rahasia")
        .cookie(&cookie_name, "9999999999.deadbeef")
        .await;
    tampered
        .assert_ok()
        .assert_json_path("locked", true)
        .assert_json_path("protected", true);

    // Changing the password and republishing invalidates the previous grant.
    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "protected": true, "password": "sandi-baru" }))
        .await
        .assert_ok()
        .assert_json_path("microsite.revision", 3)
        .assert_json_path("password_set", true);
    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/api/v1/public/microsites/rahasia")
        .cookie(&cookie_name, &cookie_value)
        .await
        .assert_ok()
        .assert_json_path("locked", true)
        .assert_json_path("protected", true);
    app.get("/api/v1/public/microsites/rahasia/visitor-count")
        .cookie(&cookie_name, &cookie_value)
        .await
        .assert_forbidden()
        .assert_json_path("code", "MICROSITE_LOCKED");
    unlock(
        &app,
        "rahasia",
        [203, 0, 113, 94],
        json!({ "password": "sandi-rahasia" }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "INVALID_PASSWORD");
    unlock(&app, "rahasia", [203, 0, 113, 95], json!({ "password": "sandi-baru" }))
        .await
        .assert_ok()
        .assert_json_path("locked", false);

    // Turning protection off clears the password; next publish is public.
    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "protected": false }))
        .await
        .assert_ok()
        .assert_json_path("protected", false)
        .assert_json_path("password_set", false);
    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    let public = app.get("/api/v1/public/microsites/rahasia").await;
    public
        .assert_ok()
        .assert_json_path("locked", false)
        .assert_json_path("protected", false)
        .assert_json_path("content.blocks.0.body", "Isi rahasia");
    app.get("/api/v1/public/microsites/rahasia/visitor-count")
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn protected_microsite_unlock_is_rate_limited_per_slug_and_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-05T11:00:00Z"));

    let created = create_microsite(&app, "Batas", "batas", "", "Isi").await;
    let id = created["microsite"]["id"].as_str().expect("microsite id").to_owned();
    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "protected": true, "password": "sandi-batas" }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let ip = [203, 0, 113, 100];
    for _ in 0..30 {
        app.post("/api/v1/public/microsites/batas/unlock")
            .with_ip(ip)
            .header("content-type", "application/json")
            .body("")
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BODY");
    }
    unlock(&app, "batas", ip, json!({ "password": "sandi-batas" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    // Other IPs remain unaffected.
    unlock(&app, "batas", [203, 0, 113, 101], json!({ "password": "sandi-batas" }))
        .await
        .assert_ok()
        .assert_json_path("locked", false);

    Ok(())
}

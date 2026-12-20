mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::Digest;
use support::seed_demo;

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

async fn create_base(app: &Application, slug: &str) -> Value {
    let response = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Blok Terkunci",
            "slug": slug,
            "content": {
                "profile": { "display_name": "Blok Terkunci" },
                "theme": { "accent": "#0f7a4f", "style": "minimal" },
                "blocks": [
                    { "id": "b1", "type": "text", "title": "Rahasia", "body": "Isi blok rahasia" },
                    { "id": "b2", "type": "text", "title": "Publik", "body": "Isi publik" }
                ]
            }
        }))
        .await;
    response.assert_created();
    response.json()
}

async fn unlock_block(
    app: &Application,
    slug: &str,
    block_id: &str,
    ip: [u8; 4],
    body: Value,
) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/public/microsites/{slug}/blocks/{block_id}/unlock"))
        .with_ip(ip)
        .json(body)
        .await
}

#[laravel::test]
async fn protected_text_block_requires_passcode_and_unlocks_with_block_cookie(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-07T10:00:00Z"));
    let created = create_base(&app, "blok-rahasia").await;
    let id = created["microsite"]["id"].as_str().expect("microsite id").to_owned();
    let microsite_uuid = Uuid::parse_str(&id).expect("uuid");

    let mut content = created["content"].clone();
    content["blocks"][0]["protected"] = json!(true);
    content["blocks"][0]["passcode"] = json!("kode-blok");

    // Missing passcode when enabling protection is rejected.
    let mut missing = content.clone();
    missing["blocks"][0].as_object_mut().expect("block").remove("passcode");
    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "content": missing }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");

    let updated = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "content": content }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("content.blocks.0.protected", true)
        .assert_json_path("content.blocks.0.protectedKeySet", true)
        .assert_json_path("content.blocks.1.protected", false);
    assert!(!updated.text().contains("protectedKeyHash"));
    assert!(!updated.text().contains("kode-blok"));

    let stored_hash: Option<String> = db::query!(
        "SELECT content->'blocks'->0->>'protectedKeyHash' AS hash FROM microsite_drafts WHERE microsite_id = {microsite_uuid}"
    )
    .select_one_as::<String>()
    .await?;
    let stored_hash = stored_hash.expect("stored block hash");
    assert!(stored_hash.starts_with("$2"), "block passcode must be bcrypt hashed");

    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    // Locked block hides title/body; normal block remains visible; hashes/passcodes are never exposed.
    let shown = app.get("/api/v1/public/microsites/blok-rahasia").await;
    shown
        .assert_ok()
        .assert_json_path("locked", false)
        .assert_json_path("content.blocks.0.protected", true)
        .assert_json_path("content.blocks.0.protectedKeySet", true)
        .assert_json_path("content.blocks.0.locked", true)
        .assert_json_path("content.blocks.0.title", "")
        .assert_json_path("content.blocks.0.body", "")
        .assert_json_path("content.blocks.1.locked", false)
        .assert_json_path("content.blocks.1.body", "Isi publik");
    assert!(!shown.text().contains("Isi blok rahasia"));
    assert!(!shown.text().contains("protectedKeyHash"));
    assert!(!shown.text().contains("kode-blok"));

    // Wrong/missing passcode, malformed body, missing block and unknown slug.
    unlock_block(&app, "blok-rahasia", "b1", [203, 0, 113, 130], json!({}))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_PASSCODE");
    unlock_block(
        &app,
        "blok-rahasia",
        "b1",
        [203, 0, 113, 131],
        json!({ "passcode": "salah" }),
    )
    .await
    .assert_unauthorized()
    .assert_json_path("code", "INVALID_PASSCODE");
    unlock_block(
        &app,
        "blok-rahasia",
        "b2",
        [203, 0, 113, 132],
        json!({ "passcode": "kode-blok" }),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    unlock_block(
        &app,
        "blok-rahasia",
        "b999",
        [203, 0, 113, 133],
        json!({ "passcode": "kode-blok" }),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.post("/api/v1/public/microsites/blok-rahasia/blocks/b1/unlock")
        .with_ip([203, 0, 113, 134])
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");
    unlock_block(
        &app,
        "tidak-ada",
        "b1",
        [203, 0, 113, 135],
        json!({ "passcode": "kode-blok" }),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "MICROSITE_NOT_FOUND");

    // Correct passcode returns text content and sets the signed block cookie.
    let unlocked = unlock_block(
        &app,
        "blok-rahasia",
        "b1",
        [203, 0, 113, 136],
        json!({ "passcode": "kode-blok" }),
    )
    .await;
    unlocked
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("content", "Isi blok rahasia");
    let set_cookie = unlocked.header("set-cookie").expect("set-cookie").to_owned();
    let cookie_name = format!(
        "tautan_mblk_{}",
        &hex::encode(sha2::Sha256::digest(format!("{id}:b1").as_bytes()))[..16]
    );
    assert!(set_cookie.starts_with(&format!("{cookie_name}=")));
    assert!(set_cookie.contains("Path=/api/v1/public/microsites/blok-rahasia"));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    assert!(set_cookie.contains("Max-Age=3600"));
    let cookie_value = unlocked.cookie(&cookie_name).expect("block cookie");

    // Cookie unlocks that block only.
    let with_cookie = app
        .get("/api/v1/public/microsites/blok-rahasia")
        .cookie(&cookie_name, &cookie_value)
        .await;
    with_cookie
        .assert_ok()
        .assert_json_path("content.blocks.0.locked", false)
        .assert_json_path("content.blocks.0.title", "Rahasia")
        .assert_json_path("content.blocks.0.body", "Isi blok rahasia");
    assert!(!with_cookie.text().contains("protectedKeyHash"));

    let tampered = app
        .get("/api/v1/public/microsites/blok-rahasia")
        .cookie(&cookie_name, "9999999999.deadbeef")
        .await;
    tampered
        .assert_ok()
        .assert_json_path("content.blocks.0.locked", true)
        .assert_json_path("content.blocks.0.body", "");

    // Block unlock limiter: 10 attempts/minute per slug + IP, other IP remains unaffected.
    let limited_ip = [203, 0, 113, 140];
    for _ in 0..10 {
        app.post("/api/v1/public/microsites/blok-rahasia/blocks/b1/unlock")
            .with_ip(limited_ip)
            .header("content-type", "application/json")
            .body("")
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BODY");
    }
    unlock_block(
        &app,
        "blok-rahasia",
        "b1",
        limited_ip,
        json!({ "passcode": "kode-blok" }),
    )
    .await
    .assert_too_many_requests()
    .assert_json_path("code", "RATE_LIMITED");
    unlock_block(
        &app,
        "blok-rahasia",
        "b1",
        [203, 0, 113, 141],
        json!({ "passcode": "kode-blok" }),
    )
    .await
    .assert_ok()
    .assert_json_path("content", "Isi blok rahasia");

    Ok(())
}

#[laravel::test]
async fn block_unlock_keeps_existing_hash_site_lock_and_block_grant_composition(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-07T11:00:00Z"));
    let created = create_base(&app, "blok-ganda").await;
    let id = created["microsite"]["id"].as_str().expect("microsite id").to_owned();

    let mut content = created["content"].clone();
    content["blocks"][0]["protected"] = json!(true);
    content["blocks"][0]["passcode"] = json!("kode-blok");
    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "content": content }))
        .await
        .assert_ok();

    // Enabling site protection without resending the block passcode retains the stored hash.
    let detail = app.get(format!("/api/v1/microsites/{id}")).token(DEMO_API_TOKEN).await;
    detail.assert_ok();
    let refreshed_content = detail.json()["content"].clone();
    let updated = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "protected": true,
            "password": "sandi-situs",
            "content": refreshed_content
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("protected", true)
        .assert_json_path("content.blocks.0.protectedKeySet", true);
    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    // Without a site grant the shell hides blocks and block unlock is locked.
    app.get("/api/v1/public/microsites/blok-ganda")
        .await
        .assert_ok()
        .assert_json_path("locked", true);
    unlock_block(
        &app,
        "blok-ganda",
        "b1",
        [203, 0, 113, 150],
        json!({ "passcode": "kode-blok" }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "MICROSITE_LOCKED");

    // Site unlock returns sanitized content: protected block still locked without its block cookie.
    let site_unlocked = app
        .post("/api/v1/public/microsites/blok-ganda/unlock")
        .with_ip([203, 0, 113, 151])
        .json(json!({ "password": "sandi-situs" }))
        .await;
    site_unlocked
        .assert_ok()
        .assert_json_path("locked", false)
        .assert_json_path("content.blocks.0.locked", true)
        .assert_json_path("content.blocks.0.body", "");
    let site_cookie_name = format!("tautan_micro_{}", id.replace('-', ""));
    let site_cookie = site_unlocked.cookie(&site_cookie_name).expect("site cookie");

    // Block unlock needs the site grant, then succeeds and issues the block cookie.
    let block_unlocked = app
        .post("/api/v1/public/microsites/blok-ganda/blocks/b1/unlock")
        .with_ip([203, 0, 113, 152])
        .cookie(&site_cookie_name, &site_cookie)
        .json(json!({ "passcode": "kode-blok" }))
        .await;
    block_unlocked
        .assert_ok()
        .assert_json_path("content", "Isi blok rahasia");
    let block_cookie_name = format!(
        "tautan_mblk_{}",
        &hex::encode(sha2::Sha256::digest(format!("{id}:b1").as_bytes()))[..16]
    );
    let block_cookie = block_unlocked.cookie(&block_cookie_name).expect("block cookie");

    app.get("/api/v1/public/microsites/blok-ganda")
        .cookie(&site_cookie_name, &site_cookie)
        .cookie(&block_cookie_name, &block_cookie)
        .await
        .assert_ok()
        .assert_json_path("locked", false)
        .assert_json_path("content.blocks.0.locked", false)
        .assert_json_path("content.blocks.0.body", "Isi blok rahasia");

    Ok(())
}

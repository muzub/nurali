mod support;

use std::path::Path;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{create_published_page, seed_demo, submit_public_page};

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

fn files_page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Lampiran Lifecycle",
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_file", "type": "file", "label": "Berkas", "required": true }
            ],
            "settings": {}
        }
    })
}

fn test_hmac_hex(key: &[u8], message: &[u8]) -> String {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        let hashed = Sha256::digest(key);
        block[..32].copy_from_slice(&hashed);
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; 64];
    let mut outer_pad = [0x5cu8; 64];
    for index in 0..64 {
        inner_pad[index] ^= block[index];
        outer_pad[index] ^= block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(message);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_hash);
    hex::encode(outer.finalize())
}

async fn upload_png(app: &Application, slug: &str, name: &str, ip: [u8; 4]) -> String {
    let response = app
        .post(format!("/api/v1/public/pages/{slug}/upload"))
        .with_ip(ip)
        .form([("field_id", "f_file")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), name).mime("image/png"),
        )
        .await;
    response.assert_created();
    response.json()["file"]["id"].as_str().expect("file id").to_owned()
}

#[laravel::test]
async fn signed_download_token_issue_verify_mismatch_and_expiry(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-10T10:00:00Z"));
    let (asset_id, slug) = create_published_page(&app, files_page_body("signed-a")).await;
    let (_other_asset_id, other_slug) = create_published_page(&app, files_page_body("signed-b")).await;
    let _ = other_slug;
    let file_id = upload_png(&app, &slug, "signed.png", [203, 0, 113, 180]).await;
    submit_public_page(&app, &slug, json!({ "f_name": "Budi", "f_file": file_id })).await;

    // Issuing requires auth + responses permission.
    app.post(format!("/api/v1/files/{file_id}/signed-token"))
        .await
        .assert_unauthorized();
    let issued = app
        .post(format!("/api/v1/files/{file_id}/signed-token"))
        .token(DEMO_API_TOKEN)
        .await;
    issued
        .assert_ok()
        .assert_json_path("expires_at", "2026-06-10T10:15:00Z");
    let payload = issued.json();
    let token = payload["token"].as_str().expect("token").to_owned();
    let url = payload["url"].as_str().expect("url").to_owned();
    assert_eq!(url, format!("/api/v1/public/files/signed/{token}"));

    // Public signed download streams bytes always as attachment and ignores staff auth.
    let downloaded = app.get(&url).await;
    downloaded
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert!(
        downloaded
            .header("content-disposition")
            .unwrap_or("")
            .starts_with("attachment;")
    );
    let bytes = downloaded.bytes();
    assert_eq!(bytes.as_ref(), PNG_BYTES);

    // Malformed and tampered tokens.
    app.get("/api/v1/public/files/signed/not-a-token")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_TOKEN");
    let mut tampered = token.clone();
    let last = tampered.pop().unwrap_or('0');
    tampered.push(if last == '0' { '1' } else { '0' });
    app.get(format!("/api/v1/public/files/signed/{tampered}"))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_TOKEN");

    // Valid signature for a different submission/asset payload is rejected as TOKEN_MISMATCH.
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts.len(), 6);
    let app_key = laravel::config().app.key.clone().unwrap_or_default().into_bytes();
    let expiry = parts[4];
    let file_uuid = Uuid::parse_str(parts[1]).expect("file uuid");
    let asset_uuid = Uuid::parse_str(parts[2]).expect("asset uuid");
    let wrong_submission = Uuid::parse_str("00000000-0000-4000-8000-000000000123").expect("uuid");
    let sig = test_hmac_hex(
        &app_key,
        format!("file-download:v1:{file_uuid}:{asset_uuid}:{wrong_submission}:{expiry}").as_bytes(),
    );
    let mismatch_token = format!("v1.{file_uuid}.{asset_uuid}.{wrong_submission}.{expiry}.{sig}");
    app.get(format!("/api/v1/public/files/signed/{mismatch_token}"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "TOKEN_MISMATCH");

    // Valid signature with a nonexistent asset -> 404 NOT_FOUND (asset workspace check).
    let missing_asset = Uuid::parse_str("00000000-0000-7000-8000-000000000998").expect("uuid");
    let sig_missing = test_hmac_hex(
        &app_key,
        format!("file-download:v1:{file_uuid}:{missing_asset}:-:{expiry}").as_bytes(),
    );
    let missing_asset_token = format!("v1.{file_uuid}.{missing_asset}.-.{expiry}.{sig_missing}");
    app.get(format!("/api/v1/public/files/signed/{missing_asset_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Expired valid token -> 410 TOKEN_EXPIRED.
    app.travel_to(ts("2026-06-10T10:15:01Z"));
    app.get(&url)
        .await
        .assert_status(410)
        .assert_json_path("code", "TOKEN_EXPIRED");

    // Keep the original asset referenced for clarity.
    assert!(!asset_id.is_empty());

    Ok(())
}

#[laravel::test]
async fn orphan_cleanup_removes_only_old_unclaimed_files_and_blobs(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-10T12:00:00Z"));
    let (_asset_id, slug) = create_published_page(&app, files_page_body("cleanup-a")).await;
    let old_orphan = upload_png(&app, &slug, "old-orphan.png", [203, 0, 113, 190]).await;
    let fresh_orphan = upload_png(&app, &slug, "fresh-orphan.png", [203, 0, 113, 191]).await;
    let claimed = upload_png(&app, &slug, "claimed.png", [203, 0, 113, 192]).await;
    submit_public_page(&app, &slug, json!({ "f_name": "Budi", "f_file": claimed })).await;

    let old_uuid = Uuid::parse_str(&old_orphan).expect("uuid");
    let fresh_uuid = Uuid::parse_str(&fresh_orphan).expect("uuid");
    let claimed_uuid = Uuid::parse_str(&claimed).expect("uuid");
    let old_path: Option<String> = db::query!("SELECT storage_path FROM submission_files WHERE id = {old_uuid}")
        .scalar::<String>()
        .await?;
    let old_path = old_path.expect("old storage path");
    let fresh_path: Option<String> = db::query!("SELECT storage_path FROM submission_files WHERE id = {fresh_uuid}")
        .scalar::<String>()
        .await?;
    let fresh_path = fresh_path.expect("fresh storage path");
    let old_disk = Path::new("uploads").join(&old_path);
    let fresh_disk = Path::new("uploads").join(&fresh_path);
    assert!(old_disk.exists());
    assert!(fresh_disk.exists());

    // Backdate old orphan and claimed file beyond the 24h retention.
    db::query!(
        "UPDATE submission_files SET created_at = '2026-06-09T10:00:00Z'::timestamptz
         WHERE id = {old_uuid} OR id = {claimed_uuid}"
    )
    .update()
    .await?;

    let first = app::services::submission_files::cleanup_orphan_files().await?;
    assert_eq!(first, 1);
    assert!(!old_disk.exists(), "old orphan blob must be removed");
    assert!(fresh_disk.exists(), "fresh orphan must remain");
    let remaining: Option<i64> = db::query!(
        "SELECT count(*) AS total FROM submission_files WHERE id IN ({old_uuid}, {fresh_uuid}, {claimed_uuid})"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(remaining.unwrap_or(0), 2);
    let claimed_still: Option<Uuid> =
        db::query!("SELECT submission_id FROM submission_files WHERE id = {claimed_uuid}")
            .scalar::<Option<Uuid>>()
            .await?
            .flatten();
    assert!(claimed_still.is_some());

    // Repeating immediately removes nothing.
    assert_eq!(app::services::submission_files::cleanup_orphan_files().await?, 0);

    // After 24h the fresh orphan becomes eligible.
    app.travel_to(ts("2026-06-11T12:00:01Z"));
    assert_eq!(app::services::submission_files::cleanup_orphan_files().await?, 1);
    assert!(!fresh_disk.exists());
    assert_eq!(app::services::submission_files::cleanup_orphan_files().await?, 0);
    let claimed_blob_exists = db::query!("SELECT storage_path FROM submission_files WHERE id = {claimed_uuid}")
        .scalar::<String>()
        .await?
        .is_some_and(|path| Path::new("uploads").join(path).exists());
    assert!(claimed_blob_exists, "claimed files are never swept");

    Ok(())
}

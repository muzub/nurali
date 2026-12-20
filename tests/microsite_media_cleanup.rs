mod support;

use std::fs::{self, File, FileTimes};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::microsite_media;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{demo_id, seed_demo};

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

async fn create_microsite_asset(app: &Application) -> String {
    let response = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Media Cleanup QA",
            "slug": "media-cleanup-qa"
        }))
        .await;
    response.assert_created();
    response.json()["microsite"]["id"].as_str().expect("id").to_owned()
}

async fn upload(app: &Application, asset_id: &str, name: &str) -> (String, String) {
    let response = app
        .post(format!("/api/v1/assets/{asset_id}/media"))
        .token(DEMO_API_TOKEN)
        .form([("kind", "image")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), name).mime("image/png"),
        )
        .await;
    response.assert_created();
    let media_id = response.json()["media"]["id"].as_str().expect("media id").to_owned();
    let media_uuid = Uuid::parse_str(&media_id).expect("uuid");
    let storage_path: Option<String> = db::query!("SELECT storage_path FROM microsite_media WHERE id = {media_uuid}")
        .scalar::<String>()
        .await
        .expect("storage path query");
    (media_id, storage_path.expect("storage path"))
}

#[laravel::test]
async fn cleanup_removes_soft_deleted_and_old_orphan_media_and_clears_paths(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-15T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let asset_id = create_microsite_asset(&app).await;
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");

    let (deleted_id, deleted_path) = upload(&app, &asset_id, "deleted.png").await;
    let (live_id, live_path) = upload(&app, &asset_id, "live.png").await;
    let (missing_id, missing_path) = upload(&app, &asset_id, "missing.png").await;

    let deleted_file = Path::new("uploads").join(&deleted_path);
    let live_file = Path::new("uploads").join(&live_path);
    let missing_file = Path::new("uploads").join(&missing_path);
    assert!(deleted_file.exists());
    assert!(live_file.exists());
    assert!(missing_file.exists());

    for media_id in [&deleted_id, &missing_id] {
        app.delete(format!("/api/v1/assets/{asset_id}/media/{media_id}"))
            .token(DEMO_API_TOKEN)
            .await
            .assert_status(204);
    }
    // One soft-deleted row already lost its blob: cleanup must clear its path without counting it.
    fs::remove_file(&missing_file).expect("remove missing blob");

    // A soft-deleted row with a traversal path must never touch files outside the media directory.
    let escape_file = Path::new("uploads").join("escape-cleanup.bin");
    fs::write(&escape_file, b"safe").expect("write escape guard");
    let unsafe_row = laravel::str::uuid7();
    db::query!(
        "INSERT INTO microsite_media
         (id, workspace_id, asset_id, kind, original_name, stored_name, mime_type, size_bytes, storage_path,
          deleted_at)
         VALUES ({unsafe_row}, {workspace_id}, {asset_uuid}, 'image', 'escape.bin', 'escape.bin', 'image/png',
                 4, '../escape-cleanup.bin', now())"
    )
    .insert()
    .await?;

    // Orphan files: one stale (>24h) should be removed, a fresh one must remain.
    let orphan_dir: PathBuf = Path::new("uploads").join("microsite-media").join("qa-cleanup-orphans");
    fs::create_dir_all(&orphan_dir).expect("create orphan dir");
    let old_orphan = orphan_dir.join("old-orphan.bin");
    let fresh_orphan = orphan_dir.join("fresh-orphan.bin");
    fs::write(&old_orphan, b"old").expect("write old orphan");
    fs::write(&fresh_orphan, b"fresh").expect("write fresh orphan");
    let old_time = SystemTime::now()
        .checked_sub(Duration::from_secs(25 * 60 * 60))
        .expect("old time");
    let handle = File::options().write(true).open(&old_orphan).expect("open old orphan");
    handle
        .set_times(FileTimes::new().set_modified(old_time))
        .expect("backdate orphan");
    drop(handle);

    let removed = microsite_media::cleanup_media_files().await?;
    assert!(removed >= 2, "expected at least 2 removed files, got {removed}");
    assert!(!deleted_file.exists());
    assert!(!old_orphan.exists());
    assert!(fresh_orphan.exists());
    assert!(live_file.exists());
    assert!(escape_file.exists(), "path traversal file must stay untouched");

    let deleted_id_uuid = Uuid::parse_str(&deleted_id).expect("uuid");
    let live_id_uuid = Uuid::parse_str(&live_id).expect("uuid");
    let missing_id_uuid = Uuid::parse_str(&missing_id).expect("uuid");
    let deleted_after: Option<String> =
        db::query!("SELECT storage_path FROM microsite_media WHERE id = {deleted_id_uuid}")
            .scalar::<String>()
            .await?;
    let live_after: Option<String> = db::query!("SELECT storage_path FROM microsite_media WHERE id = {live_id_uuid}")
        .scalar::<String>()
        .await?;
    let missing_after: Option<String> =
        db::query!("SELECT storage_path FROM microsite_media WHERE id = {missing_id_uuid}")
            .scalar::<String>()
            .await?;
    let unsafe_after: Option<String> = db::query!("SELECT storage_path FROM microsite_media WHERE id = {unsafe_row}")
        .scalar::<String>()
        .await?;
    let live_deleted_at: Option<Option<Timestamp>> =
        db::query!("SELECT deleted_at FROM microsite_media WHERE id = {live_id_uuid}")
            .scalar::<Option<Timestamp>>()
            .await?;
    assert_eq!(deleted_after.as_deref(), Some(""));
    assert_eq!(missing_after.as_deref(), Some(""));
    assert_eq!(unsafe_after.as_deref(), Some(""));
    assert_eq!(live_after, Some(live_path.clone()));
    assert!(live_deleted_at.flatten().is_none());

    // Repeated cleanup is idempotent and leaves the fresh orphan and live media untouched.
    let second = microsite_media::cleanup_media_files().await?;
    assert_eq!(second, 0);
    assert!(fresh_orphan.exists());
    assert!(live_file.exists());
    assert!(escape_file.exists());

    // Cleanup local test artifacts that are expected to survive cleanup.
    let _ = fs::remove_file(&fresh_orphan);
    let _ = fs::remove_file(&live_file);
    let _ = fs::remove_file(&escape_file);
    let _ = fs::remove_dir(&orphan_dir);
    Ok(())
}

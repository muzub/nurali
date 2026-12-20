mod support;

use std::path::Path;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{create_api_token, create_member, create_published_page, demo_id, principal, seed_demo};

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];
const MP4_BYTES: &[u8] = &[
    0x00, 0x00, 0x00, 0x18, b'f', b't', b'y', b'p', b'm', b'p', b'4', b'2', 0x00, 0x00, 0x00, 0x00,
];

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

async fn create_microsite_asset(app: &Application, title: &str, slug: &str) -> String {
    let response = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": title, "slug": slug }))
        .await;
    response.assert_created();
    response.json()["microsite"]["id"].as_str().expect("id").to_owned()
}

async fn upload(
    app: &Application,
    token: &str,
    asset_id: &str,
    kind: &str,
    name: &str,
    bytes: &[u8],
) -> laravel::testing::TestResponse {
    app.post(format!("/api/v1/assets/{asset_id}/media"))
        .token(token)
        .form([("kind", kind)])
        .attach(
            "file",
            Attachment::from_data(bytes.to_vec(), name).mime("application/octet-stream"),
        )
        .await
}

#[laravel::test]
async fn microsite_media_upload_fetch_delete_permissions_and_validation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-13T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let asset_id = create_microsite_asset(&app, "Media QA", "media-qa").await;
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");
    let upload_url = format!("/api/v1/assets/{asset_id}/media");

    // Auth and permission gates.
    app.post(&upload_url)
        .form([("kind", "image")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "foto.png").mime("image/png"),
        )
        .await
        .assert_unauthorized();
    let analyst = create_member(
        workspace_id,
        "media.analyst@example.test",
        "Media Analyst",
        "data_analyst",
        &[project_id],
    )
    .await?;
    create_api_token(analyst.user.id, workspace_id, "media-analyst-token").await?;
    upload(&app, "media-analyst-token", &asset_id, "image", "foto.png", PNG_BYTES)
        .await
        .assert_forbidden();
    let editor = create_member(
        workspace_id,
        "media.editor@example.test",
        "Media Editor",
        "content_editor",
        &[project_id],
    )
    .await?;
    create_api_token(editor.user.id, workspace_id, "media-editor-token").await?;
    upload(&app, "media-editor-token", &asset_id, "image", "foto.png", PNG_BYTES)
        .await
        .assert_forbidden();

    // ID / asset type checks.
    app.post("/api/v1/assets/not-a-uuid/media")
        .token(DEMO_API_TOKEN)
        .form([("kind", "image")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "foto.png").mime("image/png"),
        )
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing_asset = Uuid::parse_str("00000000-0000-7000-8000-000000000997").expect("uuid");
    upload(
        &app,
        DEMO_API_TOKEN,
        &missing_asset.to_string(),
        "image",
        "foto.png",
        PNG_BYTES,
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    let page_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Bukan Microsite",
        "slug": "bukan-microsite",
        "initial_draft": { "fields": [{ "id": "f1", "type": "short", "label": "Nama" }] }
    });
    let (page_id, _slug) = create_published_page(&app, page_body).await;
    upload(&app, DEMO_API_TOKEN, &page_id, "image", "foto.png", PNG_BYTES)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ASSET_TYPE");

    // Kind/file/type/size validation.
    upload(&app, DEMO_API_TOKEN, &asset_id, "pdf", "foto.png", PNG_BYTES)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_KIND");
    app.post(&upload_url)
        .token(DEMO_API_TOKEN)
        .form([("kind", "image")])
        .await
        .assert_bad_request()
        .assert_json_path("code", "MISSING_FILE");
    upload(&app, DEMO_API_TOKEN, &asset_id, "image", "fake.jpg", PNG_BYTES)
        .await
        .assert_status(415)
        .assert_json_path("code", "UNSUPPORTED_MEDIA_TYPE");
    upload(&app, DEMO_API_TOKEN, &asset_id, "image", "evil.png", b"<svg></svg>")
        .await
        .assert_status(415)
        .assert_json_path("code", "UNSUPPORTED_MEDIA_TYPE");
    let mut big = PNG_BYTES.to_vec();
    big.resize(5 * 1024 * 1024 + 1, 0);
    upload(&app, DEMO_API_TOKEN, &asset_id, "image", "big.png", &big)
        .await
        .assert_status(413)
        .assert_json_path("code", "FILE_TOO_LARGE");

    // Valid image upload, metadata response, DB row and private GET.
    let uploaded = upload(&app, DEMO_API_TOKEN, &asset_id, " IMAGE ", "foto.png", PNG_BYTES).await;
    uploaded
        .assert_created()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("media.kind", "image")
        .assert_json_path("media.original_name", "foto.png")
        .assert_json_path("media.mime_type", "image/png")
        .assert_json_path("media.size", PNG_BYTES.len() as i64)
        .assert_json_path("media.asset_id", asset_id.as_str());
    assert!(!uploaded.text().contains("storage_path"));
    assert!(!uploaded.text().contains("stored_name"));
    let payload = uploaded.json();
    let media_id = payload["media"]["id"].as_str().expect("media id").to_owned();
    let media_uuid = Uuid::parse_str(&media_id).expect("uuid");
    let stored_path: Option<String> = db::query!("SELECT storage_path FROM microsite_media WHERE id = {media_uuid}")
        .scalar::<String>()
        .await?;
    assert!(Path::new("uploads").join(stored_path.expect("storage path")).exists());

    let fetched = app
        .get(format!("/api/v1/assets/{asset_id}/media/{media_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    fetched
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "private, max-age=300")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("etag", &format!("\"{media_id}\""));
    let bytes = fetched.bytes();
    assert_eq!(bytes.as_ref(), PNG_BYTES);

    // Malformed/unknown media IDs.
    app.get(format!("/api/v1/assets/{asset_id}/media/not-a-uuid"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    let unknown_media = Uuid::parse_str("00000000-0000-7000-8000-000000000996").expect("uuid");
    app.get(format!("/api/v1/assets/{asset_id}/media/{unknown_media}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found();

    // Valid video upload.
    let video = upload(&app, DEMO_API_TOKEN, &asset_id, "video", "clip.mp4", MP4_BYTES).await;
    video
        .assert_created()
        .assert_json_path("media.kind", "video")
        .assert_json_path("media.mime_type", "video/mp4");

    // Delete soft-deletes and repeated access/delete returns 404.
    app.delete(format!("/api/v1/assets/{asset_id}/media/{media_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(204);
    app.get(format!("/api/v1/assets/{asset_id}/media/{media_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found();
    app.delete(format!("/api/v1/assets/{asset_id}/media/{media_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found();
    let deleted_at: Option<Option<Timestamp>> =
        db::query!("SELECT deleted_at FROM microsite_media WHERE id = {media_uuid}")
            .scalar::<Option<Timestamp>>()
            .await?;
    assert!(deleted_at.flatten().is_some());

    // Quota: 60 live media rows block further uploads.
    let quota_asset_id = create_microsite_asset(&app, "Kuota Media", "kuota-media").await;
    let quota_asset_uuid = Uuid::parse_str(&quota_asset_id).expect("uuid");
    for _ in 0..60 {
        let row_id = laravel::str::uuid7();
        db::query!(
            "INSERT INTO microsite_media
             (id, workspace_id, asset_id, kind, original_name, stored_name, mime_type, size_bytes, storage_path)
             VALUES ({row_id}, {workspace_id}, {quota_asset_uuid}, 'image', 'x.png', 'x.png', 'image/png', 1, 'x')"
        )
        .insert()
        .await?;
    }
    upload(&app, DEMO_API_TOKEN, &quota_asset_id, "image", "foto.png", PNG_BYTES)
        .await
        .assert_status(413)
        .assert_json_path("code", "QUOTA_EXCEEDED");

    // Quota: total bytes cap blocks further uploads.
    let size_asset_id = create_microsite_asset(&app, "Kuota Ukuran", "kuota-ukuran").await;
    let size_asset_uuid = Uuid::parse_str(&size_asset_id).expect("uuid");
    let row_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO microsite_media
         (id, workspace_id, asset_id, kind, original_name, stored_name, mime_type, size_bytes, storage_path)
         VALUES ({row_id}, {workspace_id}, {size_asset_uuid}, 'image', 'x.png', 'x.png', 'image/png', 262144000, 'x')"
    )
    .insert()
    .await?;
    upload(&app, DEMO_API_TOKEN, &size_asset_id, "image", "foto.png", PNG_BYTES)
        .await
        .assert_status(413)
        .assert_json_path("code", "QUOTA_EXCEEDED");

    let _ = asset_uuid;
    Ok(())
}

#[laravel::test]
async fn web_microsite_media_routes_use_session_auth_and_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-14T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let asset_id = create_microsite_asset(&app, "Media Web", "media-web").await;
    let asset_uuid = Uuid::parse_str(&asset_id).expect("uuid");
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let analyst = create_member(
        workspace_id,
        "web.media.analyst@example.test",
        "Media Web Analyst",
        "data_analyst",
        &[project_id],
    )
    .await?;
    let upload_url = format!("/microsites/{asset_id}/media");

    // Guests are redirected to login for web media routes.
    app.post(&upload_url)
        .form([("kind", "image")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "web.png").mime("image/png"),
        )
        .await
        .assert_redirect_to("/login");
    app.get(format!("/microsites/{asset_id}/media/not-a-uuid"))
        .await
        .assert_redirect_to("/login");

    // A member without edit permission cannot upload.
    app.post(&upload_url)
        .acting_as(&analyst)
        .form([("kind", "image")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "web.png").mime("image/png"),
        )
        .await
        .assert_forbidden();

    // Session-authenticated admin uploads through the web route and gets JSON metadata.
    let uploaded = app
        .post(&upload_url)
        .acting_as(&admin)
        .form([("kind", "image")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "web.png").mime("image/png"),
        )
        .await;
    uploaded
        .assert_created()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("media.kind", "image")
        .assert_json_path("media.original_name", "web.png")
        .assert_json_path("media.mime_type", "image/png")
        .assert_json_path("media.asset_id", asset_id.as_str());
    let media_id = uploaded.json()["media"]["id"].as_str().expect("media id").to_owned();
    let media_uuid = Uuid::parse_str(&media_id).expect("uuid");
    let storage_path: Option<String> = db::query!("SELECT storage_path FROM microsite_media WHERE id = {media_uuid}")
        .scalar::<String>()
        .await?;
    assert!(
        storage_path
            .as_deref()
            .is_some_and(|path| Path::new("uploads").join(path).exists())
    );

    // Authenticated preview/download returns the stored bytes with private caching.
    let shown = app
        .get(format!("/microsites/{asset_id}/media/{media_id}"))
        .acting_as(&admin)
        .await;
    shown
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "private, max-age=300")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(shown.bytes().as_ref(), PNG_BYTES);

    // Read access also requires edit permission.
    app.get(format!("/microsites/{asset_id}/media/{media_id}"))
        .acting_as(&analyst)
        .await
        .assert_forbidden();

    // A different microsite asset cannot read this media ID.
    let other_asset_id = create_microsite_asset(&app, "Media Lain", "media-lain").await;
    app.get(format!("/microsites/{other_asset_id}/media/{media_id}"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Delete soft-deletes and subsequent preview returns JSON 404.
    app.delete(format!("/microsites/{asset_id}/media/{media_id}"))
        .acting_as(&admin)
        .await
        .assert_status(204);
    app.get(format!("/microsites/{asset_id}/media/{media_id}"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    if let Some(path) = storage_path {
        let _ = std::fs::remove_file(Path::new("uploads").join(path));
    }
    let _ = asset_uuid;
    Ok(())
}

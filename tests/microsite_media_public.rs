mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::seed_demo;

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

async fn create_microsite(app: &Application, title: &str, slug: &str) -> String {
    let response = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": title, "slug": slug }))
        .await;
    response.assert_created();
    response.json()["microsite"]["id"].as_str().expect("id").to_owned()
}

async fn upload_png(app: &Application, asset_id: &str, name: &str) -> String {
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
    response.json()["media"]["id"].as_str().expect("media id").to_owned()
}

#[laravel::test]
async fn public_microsite_media_requires_published_reference_site_grant_and_live_row(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-14T10:00:00Z"));
    let asset_id = create_microsite(&app, "Media Publik", "media-publik").await;
    let avatar_id = upload_png(&app, &asset_id, "avatar.png").await;
    let unreferenced_id = upload_png(&app, &asset_id, "unused.png").await;
    let background_id = upload_png(&app, &asset_id, "bg.png").await;

    // Publish content referencing avatar + background media IDs, with an unrelated upload left unreferenced.
    let updated = app
        .put(format!("/api/v1/microsites/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "content": {
                "profile": { "display_name": "Media Publik", "avatarMediaId": avatar_id },
                "theme": { "accent": "#0f7a4f", "style": "minimal", "backgroundMediaId": background_id },
                "blocks": []
            }
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("content.profile.avatarMediaId", avatar_id.as_str())
        .assert_json_path("content.theme.backgroundMediaId", background_id.as_str());
    app.post(format!("/api/v1/microsites/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    // Public delivery works without auth for referenced live media.
    let served = app
        .get(format!("/api/v1/public/microsites/media-publik/media/{avatar_id}"))
        .await;
    served
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    let bytes = served.bytes();
    assert_eq!(bytes.as_ref(), PNG_BYTES);

    app.get(format!("/api/v1/public/microsites/media-publik/media/{background_id}"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");

    // Unreferenced media and malformed IDs are hidden.
    app.get(format!(
        "/api/v1/public/microsites/media-publik/media/{unreferenced_id}"
    ))
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/public/microsites/media-publik/media/not-a-uuid")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Unknown/draft slug -> microsite not found.
    app.get(format!("/api/v1/public/microsites/tidak-ada/media/{avatar_id}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");
    let draft_asset = create_microsite(&app, "Media Draft", "media-draft").await;
    let draft_media = upload_png(&app, &draft_asset, "draft.png").await;
    app.put(format!("/api/v1/microsites/{draft_asset}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "content": {
                "profile": { "display_name": "Media Draft", "avatarMediaId": draft_media },
                "theme": { "accent": "#0f7a4f", "style": "minimal" },
                "blocks": []
            }
        }))
        .await
        .assert_ok();
    app.get(format!("/api/v1/public/microsites/media-draft/media/{draft_media}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    // Site password protection blocks public media until unlock cookie is supplied.
    app.put(format!("/api/v1/microsites/{asset_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 2,
            "protected": true,
            "password": "sandi-media",
            "content": {
                "profile": { "display_name": "Media Publik", "avatarMediaId": avatar_id },
                "theme": { "accent": "#0f7a4f", "style": "minimal", "backgroundMediaId": background_id },
                "blocks": []
            }
        }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/microsites/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get(format!("/api/v1/public/microsites/media-publik/media/{avatar_id}"))
        .await
        .assert_forbidden()
        .assert_json_path("code", "MICROSITE_LOCKED");
    let unlocked = app
        .post("/api/v1/public/microsites/media-publik/unlock")
        .with_ip([203, 0, 113, 200])
        .json(json!({ "password": "sandi-media" }))
        .await;
    unlocked.assert_ok();
    let cookie_name = format!("tautan_micro_{}", asset_id.replace('-', ""));
    let cookie = unlocked.cookie(&cookie_name).expect("site cookie");
    app.get(format!("/api/v1/public/microsites/media-publik/media/{avatar_id}"))
        .cookie(&cookie_name, &cookie)
        .await
        .assert_ok();
    app.get(format!("/api/v1/public/microsites/media-publik/media/{background_id}"))
        .cookie(&cookie_name, &cookie)
        .await
        .assert_ok();

    // Soft-deleted media disappears from public delivery even with a valid site grant.
    app.delete(format!("/api/v1/assets/{asset_id}/media/{avatar_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(204);
    app.get(format!("/api/v1/public/microsites/media-publik/media/{avatar_id}"))
        .cookie(&cookie_name, &cookie)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/public/microsites/media-publik/media/{background_id}"))
        .cookie(&cookie_name, &cookie)
        .await
        .assert_ok();

    Ok(())
}

mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_role, demo_id, load_principal, seed_demo};

const PNG_DATA: &[u8] = b"\x89PNG\r\n\x1a\nfake-png-payload-for-shares";
const PDF_DATA: &[u8] = b"%PDF-1.4\nfake pdf\n%%EOF\n";

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

async fn upload_asset(app: &Application, token: &str, name: &str, data: &[u8]) -> Value {
    let response = app
        .post(format!("/api/v1/library-assets?name={name}"))
        .token(token)
        .header("content-type", "application/octet-stream")
        .body(data.to_vec())
        .await;
    response.assert_created();
    response.json()
}

fn asset_id(payload: &Value) -> String {
    payload["id"].as_str().expect("asset id").to_owned()
}

#[laravel::test]
async fn library_shares_metadata_public_lifecycle_password_downloads_and_web_proxies(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-08T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let asset = upload_asset(&app, DEMO_API_TOKEN, "laporan.png", PNG_DATA).await;
    let id = asset_id(&asset);

    // Public slug validation and auth gates.
    app.get("/api/v1/public/library/INVALID_SLUG")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_SLUG");
    app.get("/api/v1/public/library/not-found")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/library-assets/no-uuid/shares")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.get(format!("/api/v1/library-assets/{id}/shares"))
        .await
        .assert_unauthorized();
    app.get(format!("/api/v1/library-assets/{id}/shares"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("shares", json!([]));

    // Metadata update validation and optimistic revision.
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "title": "No Revision" }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 99, "title": "Stale" }))
        .await
        .assert_status(409)
        .assert_json_path("code", "REVISION_CONFLICT");
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "max_downloads": -1 }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "visibility": "secret" }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");

    let updated = app
        .patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "Laporan QA",
            "description": "Deskripsi laporan QA",
            "alt_text": "Gambar laporan",
            "folder": "laporan/2026",
            "tags": ["qa", "laporan", "QA"],
            "visibility": "public_link",
            "allow_download": true,
            "password": "rahasia-file",
            "expires_at": "2026-12-31T00:00:00Z",
            "max_downloads": 2
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("asset.id", id.as_str())
        .assert_json_path("asset.name", "Laporan QA")
        .assert_json_path("asset.description", "Deskripsi laporan QA")
        .assert_json_path("asset.alt_text", "Gambar laporan")
        .assert_json_path("asset.folder", "laporan/2026")
        .assert_json_path("asset.tags", json!(["qa", "laporan"]))
        .assert_json_path("asset.visibility", "public_link")
        .assert_json_path("asset.slug", "laporan-qa")
        .assert_json_path("asset.password_set", true)
        .assert_json_path("asset.public_url", "/f/laporan-qa")
        .assert_json_path("asset.max_downloads", 2)
        .assert_json_path("asset.revision", 2)
        .assert_json_path("asset.allow_download", true);
    let updated_body = updated.json();
    assert_eq!(updated_body["asset"]["expires_at"], "2026-12-31T00:00:00Z");

    // Slug uniqueness.
    let second = upload_asset(&app, DEMO_API_TOKEN, "second.png", PNG_DATA).await;
    let second_id = asset_id(&second);
    app.patch(format!("/api/v1/library-assets/{second_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1, "visibility": "public_link", "slug": "laporan-qa", "title": "Second"
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "SLUG_TAKEN");

    // Public metadata is visible while locked; content requires unlock.
    let meta = app.get("/api/v1/public/library/laporan-qa").await;
    meta.assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("slug", "laporan-qa")
        .assert_json_path("title", "Laporan QA")
        .assert_json_path("category", "image")
        .assert_json_path("mime_type", "image/png")
        .assert_json_path("file_ext", "png")
        .assert_json_path("size_bytes", PNG_DATA.len() as i64)
        .assert_json_path("original_name", "laporan.png")
        .assert_json_path("allow_download", true)
        .assert_json_path("password_required", true)
        .assert_json_path("unlocked", false)
        .assert_json_path("expired", false)
        .assert_json_path("downloads_left", 2)
        .assert_json_path("version", 1);
    assert!(
        meta.json()["workspace_name"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    assert!(
        meta.json()["owner_name"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    app.get("/api/v1/public/library/laporan-qa/content")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED");
    app.get("/api/v1/public/library/laporan-qa/thumb")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED");
    app.post("/api/v1/public/library/laporan-qa/unlock")
        .json(json!({ "password": "" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED");
    app.post("/api/v1/public/library/laporan-qa/unlock")
        .json(json!({ "password": "salah-password" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_PASSWORD");

    let unlock = app
        .post("/api/v1/public/library/laporan-qa/unlock")
        .json(json!({ "password": "rahasia-file" }))
        .await;
    unlock
        .assert_ok()
        .assert_json_path("unlocked", true)
        .assert_header("cache-control", "private, no-store");
    let cookie = unlock.header("set-cookie").expect("set-cookie header").to_owned();
    assert!(cookie.contains("tautan_file_laporanqa="), "cookie={cookie}");
    assert!(cookie.contains("HttpOnly"), "cookie={cookie}");
    assert!(cookie.contains("SameSite=Lax"), "cookie={cookie}");
    assert!(
        cookie.contains("Path=/api/v1/public/library/laporan-qa"),
        "cookie={cookie}"
    );
    assert!(cookie.contains("Max-Age=43200"), "cookie={cookie}");

    // Unlock rate limit: 5 attempts per minute per IP+slug.
    let limited_ip = [203, 0, 113, 55];
    for _ in 0..5 {
        app.post("/api/v1/public/library/laporan-qa/unlock")
            .with_ip(limited_ip)
            .json(json!({ "password": "wrong" }))
            .await
            .assert_unauthorized();
    }
    app.post("/api/v1/public/library/laporan-qa/unlock")
        .with_ip(limited_ip)
        .json(json!({ "password": "wrong" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    let unlocked_meta = app
        .get("/api/v1/public/library/laporan-qa")
        .with_cookies_from(&unlock)
        .await;
    unlocked_meta.assert_ok().assert_json_path("unlocked", true);

    // Preview content (inline, increments view) and thumbnail.
    let preview = app
        .get("/api/v1/public/library/laporan-qa/content")
        .with_cookies_from(&unlock)
        .await;
    preview
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    let disposition = preview.header("content-disposition").unwrap_or("");
    assert!(disposition.starts_with("inline;"), "disposition={disposition}");
    let etag = preview.header("etag").expect("etag").to_owned();
    assert!(etag.starts_with('"') && etag.ends_with('"'), "etag={etag}");
    assert_eq!(preview.bytes().as_ref(), PNG_DATA);
    let thumb = app
        .get("/api/v1/public/library/laporan-qa/thumb")
        .with_cookies_from(&unlock)
        .await;
    thumb.assert_ok().assert_header("content-type", "image/png");
    assert!(thumb.header("content-disposition").unwrap_or("").starts_with("inline;"));
    let after_views = app
        .get("/api/v1/public/library/laporan-qa")
        .with_cookies_from(&unlock)
        .await;
    after_views.assert_ok().assert_json_path("view_count", 2);

    // Download cap: two downloads allowed, third rejected with DOWNLOAD_LIMIT.
    let download_one = app
        .get("/api/v1/public/library/laporan-qa/content?download=1")
        .with_cookies_from(&unlock)
        .await;
    download_one.assert_ok().assert_header("content-type", "image/png");
    assert!(
        download_one
            .header("content-disposition")
            .unwrap_or("")
            .starts_with("attachment;")
    );
    assert_eq!(download_one.bytes().as_ref(), PNG_DATA);
    app.get("/api/v1/public/library/laporan-qa/content?download=1")
        .with_cookies_from(&unlock)
        .await
        .assert_ok();
    app.get("/api/v1/public/library/laporan-qa/content?download=1")
        .with_cookies_from(&unlock)
        .await
        .assert_status(410)
        .assert_json_path("code", "DOWNLOAD_LIMIT");
    let exhausted = app
        .get("/api/v1/public/library/laporan-qa")
        .with_cookies_from(&unlock)
        .await;
    exhausted
        .assert_ok()
        .assert_json_path("download_count", 2)
        .assert_json_path("downloads_left", 0);
    // Preview still works after download cap.
    app.get("/api/v1/public/library/laporan-qa/content")
        .with_cookies_from(&unlock)
        .await
        .assert_ok();

    // Disable download; old prefixed cookie behaviour is honoured for preview.
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "allow_download": false }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 3)
        .assert_json_path("asset.allow_download", false);
    app.get("/api/v1/public/library/laporan-qa/content?download=1")
        .with_cookies_from(&unlock)
        .await
        .assert_forbidden()
        .assert_json_path("code", "DOWNLOAD_DISABLED");

    // Password rotation invalidates previous grant cookies.
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "password": "password-baru" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 4);
    app.get("/api/v1/public/library/laporan-qa/content")
        .with_cookies_from(&unlock)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "PASSWORD_REQUIRED");
    let unlock_new = app
        .post("/api/v1/public/library/laporan-qa/unlock")
        .json(json!({ "password": "password-baru" }))
        .await;
    unlock_new.assert_ok().assert_json_path("unlocked", true);

    // Expiry blocks content and marks metadata.
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 4, "expires_at": "2026-06-01T00:00:00Z" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 5);
    app.get("/api/v1/public/library/laporan-qa")
        .with_cookies_from(&unlock_new)
        .await
        .assert_ok()
        .assert_json_path("expired", true);
    app.get("/api/v1/public/library/laporan-qa/content")
        .with_cookies_from(&unlock_new)
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");

    // Shares: validation, replace, preserve supplied IDs, grant view/edit access, clear.
    create_role(workspace_id, "shares_noop", "Shares Noop", &["responses"]).await?;
    let viewer = create_member(
        workspace_id,
        "shares.viewer@example.test",
        "Shares Viewer",
        "shares_noop",
        &[],
    )
    .await?;
    create_api_token(viewer.user.id, workspace_id, "shares-viewer-token").await?;
    let viewer_id = viewer.user.id.to_string();

    // Private asset second: viewer cannot see before grant.
    app.get(format!("/api/v1/library-assets/{second_id}"))
        .token("shares-viewer-token")
        .await
        .assert_not_found();
    app.get(format!("/api/v1/library-assets/{second_id}/share-access"))
        .token("shares-viewer-token")
        .await
        .assert_ok()
        .assert_json_path("can_view", false)
        .assert_json_path("can_edit", false)
        .assert_json_path("level", "none");

    app.put(format!("/api/v1/library-assets/{second_id}/shares"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "shares": [
            { "principalType": "user", "principalId": viewer_id, "accessLevel": "view" }
        ] }))
        .await
        .assert_status(400); // snake_case wire is required
    let invalid_cases = [
        json!({ "shares": vec![json!({"principal_type":"role","principal_id":"r","access_level":"view"}); 201] }),
        json!({ "shares": [
            {"principal_type":"role","principal_id":"reviewer","access_level":"view"},
            {"principal_type":"role","principal_id":"reviewer","access_level":"use"}
        ]}),
        json!({ "shares": [{"principal_type":"user","principal_id":"bad","access_level":"view"}] }),
        json!({ "shares": [{"principal_type":"user","principal_id":viewer_id,"access_level":"owner"}] }),
    ];
    for body in invalid_cases {
        app.put(format!("/api/v1/library-assets/{second_id}/shares"))
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_status(400)
            .assert_json_path("code", "INVALID_INPUT");
    }
    let replaced = app
        .put(format!("/api/v1/library-assets/{second_id}/shares"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "shares": [
            { "principal_type": "user", "principal_id": viewer_id, "access_level": "view", "expires_at": "2026-12-31T00:00:00Z" },
            { "principal_type": "role", "principal_id": "shares_noop", "access_level": "use" },
            { "principal_type": "project", "principal_id": DEMO_PROJECT_PRODI_ID, "access_level": "edit" }
        ] }))
        .await;
    replaced.assert_ok();
    let shares = replaced.json()["shares"].as_array().expect("shares").clone();
    assert_eq!(shares.len(), 3);
    let user_share = shares
        .iter()
        .find(|share| share["principal_type"] == "user")
        .expect("user share");
    assert_eq!(user_share["principal_id"], viewer_id.as_str());
    assert_eq!(user_share["access_level"], "view");
    assert!(user_share["granted_by"].as_str().is_some());
    let preserved_id = user_share["id"].as_str().expect("share id").to_owned();
    let preserved_created = user_share["created_at"].clone();
    assert!(
        shares
            .iter()
            .any(|share| share["principal_type"] == "role" && share["access_level"] == "use")
    );
    assert!(
        shares
            .iter()
            .any(|share| share["principal_type"] == "project" && share["access_level"] == "edit")
    );

    // Viewer has view access via grant and cannot edit/replace shares.
    app.get(format!("/api/v1/library-assets/{second_id}"))
        .token("shares-viewer-token")
        .await
        .assert_ok()
        .assert_json_path("id", second_id.as_str())
        .assert_json_path("visibility", "private");
    app.get(format!("/api/v1/library-assets/{second_id}/share-access"))
        .token("shares-viewer-token")
        .await
        .assert_ok()
        .assert_json_path("can_view", true)
        .assert_json_path("can_use", true)
        .assert_json_path("can_edit", false)
        .assert_json_path("can_share", false)
        .assert_json_path("level", "use");
    app.put(format!("/api/v1/library-assets/{second_id}/shares"))
        .token("shares-viewer-token")
        .json(json!({ "shares": [] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Replace preserves supplied existing share ID/grantor/created_at and bumps revision.
    let replaced_again = app
        .put(format!("/api/v1/library-assets/{second_id}/shares"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "shares": [
            { "id": preserved_id, "principal_type": "user", "principal_id": viewer_id, "access_level": "use" }
        ] }))
        .await;
    replaced_again.assert_ok();
    let one = replaced_again.json()["shares"][0].clone();
    assert_eq!(one["id"], preserved_id.as_str());
    assert_eq!(one["access_level"], "use");
    assert_eq!(one["created_at"], preserved_created);
    app.get(format!("/api/v1/library-assets/{second_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("revision", 3);
    let cleared = app
        .put(format!("/api/v1/library-assets/{second_id}/shares"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "shares": [] }))
        .await;
    cleared.assert_ok().assert_json_path("shares", json!([]));
    app.get(format!("/api/v1/library-assets/{second_id}"))
        .token("shares-viewer-token")
        .await
        .assert_not_found();

    // Transfer ownership and web JSON proxies.
    app.post(format!("/api/v1/library-assets/{second_id}/transfer"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "new_owner_id": "00000000-0000-0000-0000-000000000000" }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    let missing_user = Uuid::parse_str("00000000-0000-7000-8000-000000000999").expect("uuid");
    app.post(format!("/api/v1/library-assets/{second_id}/transfer"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "new_owner_id": missing_user.to_string() }))
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_INPUT");
    app.post(format!("/api/v1/library-assets/{second_id}/transfer"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "new_owner_id": viewer_id }))
        .await
        .assert_ok()
        .assert_json_path("asset.uploaded_by", viewer_id.as_str())
        .assert_json_path("asset.revision", 5);
    app.get(format!("/api/v1/library-assets/{second_id}"))
        .token("shares-viewer-token")
        .await
        .assert_ok();

    // Web proxy endpoints use the same service.
    let owner = load_principal(viewer.user.id, workspace_id).await;
    app.get(format!("/library-assets/{second_id}/shares"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("shares", json!([]));
    let web_updated = app
        .patch(format!("/library-assets/{second_id}"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({
            "expected_revision": 5,
            "title": "Web Library Share",
            "visibility": "public_link",
            "slug": "web-library-share",
            "allow_download": true
        }))
        .await;
    web_updated
        .assert_ok()
        .assert_json_path("asset.name", "Web Library Share")
        .assert_json_path("asset.public_url", "/f/web-library-share")
        .assert_json_path("asset.revision", 6);
    app.put(format!("/library-assets/{second_id}/shares"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({ "shares": [{
            "principal_type": "user", "principal_id": viewer_id, "access_level": "edit"
        }] }))
        .await
        .assert_ok()
        .assert_json_path("shares.0.access_level", "edit");
    app.get(format!("/library-assets/{second_id}/share-access"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("can_share", true)
        .assert_json_path("level", "edit");

    // Guest public page is accessible and renders the Inertia shell.
    app.get("/f/web-library-share")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Library/Public")
        .equals("slug", "web-library-share");

    // PDF fixture remains downloadable via public link (non-image thumbnail is unavailable).
    let pdf_asset = upload_asset(&app, DEMO_API_TOKEN, "docs.pdf", PDF_DATA).await;
    let pdf_id = asset_id(&pdf_asset);
    app.patch(format!("/api/v1/library-assets/{pdf_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Dokumen PDF", "visibility": "public_link", "slug": "dokumen-pdf" }))
        .await
        .assert_ok();
    app.get("/api/v1/public/library/dokumen-pdf/thumb")
        .await
        .assert_not_found();
    let pdf_content = app.get("/api/v1/public/library/dokumen-pdf/content").await;
    pdf_content.assert_ok().assert_header("content-type", "application/pdf");
    assert!(
        pdf_content
            .header("content-disposition")
            .unwrap_or("")
            .starts_with("inline;")
    );

    Ok(())
}

#[laravel::test]
async fn public_library_unprotected_link_without_password_allows_access_and_reports_usage(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-08T11:00:00Z"));
    let asset = upload_asset(&app, DEMO_API_TOKEN, "open.txt", b"hello public library\n").await;
    let id = asset_id(&asset);
    let updated = app
        .patch(format!("/api/v1/library-assets/{id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "Teks Publik",
            "visibility": "public_link",
            "slug": "teks-publik",
            "allow_download": true,
            "max_downloads": 1
        }))
        .await;
    updated.assert_ok();
    let meta = app.get("/api/v1/public/library/teks-publik").await;
    meta.assert_ok()
        .assert_json_path("password_required", false)
        .assert_json_path("unlocked", true)
        .assert_json_path("category", "document")
        .assert_json_path("file_ext", "txt");
    let unlock = app
        .post("/api/v1/public/library/teks-publik/unlock")
        .json(json!({}))
        .await;
    unlock.assert_ok().assert_json_path("unlocked", true);
    assert!(unlock.header("set-cookie").is_none());
    let content = app.get("/api/v1/public/library/teks-publik/content").await;
    content
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8");
    assert!(
        content
            .header("content-disposition")
            .unwrap_or("")
            .starts_with("inline;")
    );
    assert!(content.text().starts_with("hello public library"));
    app.get("/api/v1/public/library/teks-publik/content?download=1")
        .await
        .assert_ok();
    app.get("/api/v1/public/library/teks-publik/content?download=1")
        .await
        .assert_status(410)
        .assert_json_path("code", "DOWNLOAD_LIMIT");
    let meta_after = app.get("/api/v1/public/library/teks-publik").await;
    meta_after
        .assert_ok()
        .assert_json_path("view_count", 1)
        .assert_json_path("download_count", 1)
        .assert_json_path("downloads_left", 0);
    // A stale / mismatched cookie is simply ignored for unprotected links.
    let response: TestResponse = app
        .get("/api/v1/public/library/teks-publik/content?download=1")
        .header("cookie", "tautan_file_tekspublik=bad.value")
        .await;
    response.assert_status(410).assert_json_path("code", "DOWNLOAD_LIMIT");
    Ok(())
}

#[laravel::test]
async fn library_share_access_transfer_expiry_and_clamp_edges(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-08T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "edge-editor-token").await?;
    let asset = upload_asset(&app, "edge-editor-token", "akses.png", PNG_DATA).await;
    let id = asset_id(&asset);

    create_role(workspace_id, "edge_noop", "Edge Noop", &["responses"]).await?;
    let assigned = create_member(
        workspace_id,
        "edge.assigned@example.test",
        "Edge Assigned",
        "edge_noop",
        &[prodi],
    )
    .await?;
    let unassigned = create_member(
        workspace_id,
        "edge.unassigned@example.test",
        "Edge Unassigned",
        "edge_noop",
        &[],
    )
    .await?;
    let admin_member = create_member(workspace_id, "edge.admin@example.test", "Edge Admin", "admin", &[]).await?;
    create_api_token(assigned.user.id, workspace_id, "edge-assigned-token").await?;
    create_api_token(unassigned.user.id, workspace_id, "edge-unassigned-token").await?;
    create_api_token(admin_member.user.id, workspace_id, "edge-admin-token").await?;
    let assigned_id = assigned.user.id.to_string();

    // Expired grants are ignored; a role grant gives use; highest matching grant wins.
    app.put(format!("/api/v1/library-assets/{id}/shares"))
        .token("edge-editor-token")
        .json(json!({ "shares": [{
            "principal_type": "user",
            "principal_id": assigned_id,
            "access_level": "view",
            "expires_at": "2026-06-01T00:00:00Z"
        }] }))
        .await
        .assert_ok();
    app.get(format!("/api/v1/library-assets/{id}/share-access"))
        .token("edge-assigned-token")
        .await
        .assert_ok()
        .assert_json_path("can_view", false)
        .assert_json_path("can_use", false)
        .assert_json_path("level", "none");
    app.get(format!("/api/v1/library-assets/{id}/shares"))
        .token("edge-assigned-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put(format!("/api/v1/library-assets/{id}/shares"))
        .token("edge-editor-token")
        .json(json!({ "shares": [{
            "principal_type": "role",
            "principal_id": "edge_noop",
            "access_level": "use"
        }] }))
        .await
        .assert_ok();
    app.get(format!("/api/v1/library-assets/{id}/share-access"))
        .token("edge-assigned-token")
        .await
        .assert_ok()
        .assert_json_path("can_view", true)
        .assert_json_path("can_use", true)
        .assert_json_path("can_edit", false)
        .assert_json_path("can_share", false)
        .assert_json_path("is_owner", false)
        .assert_json_path("level", "use");
    app.get(format!("/api/v1/library-assets/{id}/shares"))
        .token("edge-assigned-token")
        .await
        .assert_forbidden();

    app.put(format!("/api/v1/library-assets/{id}/shares"))
        .token("edge-editor-token")
        .json(json!({ "shares": [
            { "principal_type": "user", "principal_id": assigned_id, "access_level": "edit" },
            { "principal_type": "role", "principal_id": "edge_noop", "access_level": "edit" }
        ] }))
        .await
        .assert_ok();
    app.get(format!("/api/v1/library-assets/{id}/share-access"))
        .token("edge-assigned-token")
        .await
        .assert_ok()
        .assert_json_path("can_view", true)
        .assert_json_path("can_use", true)
        .assert_json_path("can_edit", true)
        .assert_json_path("can_share", true)
        .assert_json_path("level", "edit");
    app.get(format!("/api/v1/library-assets/{id}/shares"))
        .token("edge-assigned-token")
        .await
        .assert_ok();

    // Workspace visibility returns use early and ignores explicit edit grants.
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token("edge-editor-token")
        .json(json!({ "expected_revision": 4, "visibility": "workspace" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 5);
    app.get(format!("/api/v1/library-assets/{id}/share-access"))
        .token("edge-assigned-token")
        .await
        .assert_ok()
        .assert_json_path("can_use", true)
        .assert_json_path("can_edit", false)
        .assert_json_path("can_share", false)
        .assert_json_path("level", "use");

    // Public link visibility returns view early.
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token("edge-editor-token")
        .json(json!({ "expected_revision": 5, "visibility": "public_link", "slug": "edge-public" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 6);
    app.get(format!("/api/v1/library-assets/{id}/share-access"))
        .token("edge-assigned-token")
        .await
        .assert_ok()
        .assert_json_path("can_view", true)
        .assert_json_path("can_use", false)
        .assert_json_path("can_edit", false)
        .assert_json_path("level", "view");

    // Project visibility returns use only for assigned members and none otherwise,
    // even when an explicit role grant exists.
    app.patch(format!("/api/v1/library-assets/{id}"))
        .token("edge-editor-token")
        .json(json!({ "expected_revision": 6, "visibility": "project" }))
        .await
        .assert_ok()
        .assert_json_path("asset.revision", 7);
    app.get(format!("/api/v1/library-assets/{id}/share-access"))
        .token("edge-assigned-token")
        .await
        .assert_ok()
        .assert_json_path("can_use", true)
        .assert_json_path("can_edit", false)
        .assert_json_path("level", "use");
    app.get(format!("/api/v1/library-assets/{id}/share-access"))
        .token("edge-unassigned-token")
        .await
        .assert_ok()
        .assert_json_path("can_view", false)
        .assert_json_path("can_use", false)
        .assert_json_path("level", "none");

    // Expiry at exact equality blocks content with LINK_EXPIRED and clamps downloads left to zero.
    let open = upload_asset(&app, "edge-editor-token", "open.png", PNG_DATA).await;
    let open_id = asset_id(&open);
    let open_uuid = Uuid::parse_str(&open_id).expect("asset uuid");
    app.patch(format!("/api/v1/library-assets/{open_id}"))
        .token("edge-editor-token")
        .json(json!({
            "expected_revision": 1,
            "title": "Open Edge",
            "visibility": "public_link",
            "slug": "edge-open",
            "allow_download": true,
            "expires_at": "2026-06-08T10:00:00Z",
            "max_downloads": 2
        }))
        .await
        .assert_ok();
    app.get("/api/v1/public/library/edge-open")
        .await
        .assert_ok()
        .assert_json_path("expired", true)
        .assert_json_path("downloads_left", 2);
    app.get("/api/v1/public/library/edge-open/content?download=1")
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");
    db::query!("UPDATE library_assets SET download_count = 4, max_downloads = 2 WHERE id = {open_uuid}")
        .update()
        .await?;
    app.get("/api/v1/public/library/edge-open")
        .await
        .assert_ok()
        .assert_json_path("downloads_left", 0);
    app.post("/api/v1/public/library/edge-open/unlock")
        .header("content-type", "application/json")
        .body(vec![b'x'; 5000])
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    // A non-super admin cannot transfer another owner's private asset to themselves.
    let private = upload_asset(&app, "edge-editor-token", "private.png", PNG_DATA).await;
    let private_id = asset_id(&private);
    app.post(format!("/api/v1/library-assets/{private_id}/transfer"))
        .token("edge-admin-token")
        .json(json!({ "new_owner_id": admin_member.user.id.to_string() }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/library-assets/{private_id}"))
        .token("edge-editor-token")
        .await
        .assert_ok()
        .assert_json_path("uploaded_by", DEMO_EDITOR_ID);

    Ok(())
}

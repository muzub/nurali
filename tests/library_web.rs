mod support;

use std::path::{Path, PathBuf};

use app::auth::Principal;
use app::dto::library::LibraryAssetDto;
use app::http::handlers::library_support;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use app::services::library::MAX_LIBRARY_BYTES;
use laravel::db;
use laravel::http::StatusCode;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use sha2::{Digest, Sha256};
use support::{create_member, create_role, create_workspace, demo_id, principal, seed_demo};

const PNG_DATA: &[u8] = b"\x89PNG\r\n\x1a\nfake-png-payload";
const PDF_DATA: &[u8] = b"%PDF-1.4\nfake pdf\n%%EOF\n";
const TEXT_DATA: &[u8] = b"Baris pertama\nBaris kedua\n";

fn encode_query(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn asset_id(payload: &Value) -> (String, Uuid) {
    let raw = payload["id"].as_str().expect("asset id").to_owned();
    let uuid = Uuid::parse_str(&raw).expect("valid asset uuid");
    (raw, uuid)
}

fn stored_file(storage_path: &str) -> PathBuf {
    Path::new("uploads").join(storage_path)
}

async fn stored_storage_path(asset_id: Uuid) -> laravel::Result<String> {
    let storage_path: Option<String> = db::query!("SELECT storage_path FROM library_assets WHERE id = {asset_id}")
        .select_one_as()
        .await?;
    Ok(storage_path.expect("library asset storage path"))
}

async fn cleanup_all_library_files() -> laravel::Result<()> {
    let storage_paths: Vec<String> = db::query!("SELECT storage_path FROM library_assets")
        .select_as::<String>()
        .await?;
    for storage_path in storage_paths {
        let _ = std::fs::remove_file(stored_file(&storage_path));
    }
    Ok(())
}

async fn active_asset_count(asset_id: Uuid) -> laravel::Result<Option<i64>> {
    db::query!(
        "SELECT count(*) AS count FROM library_assets
         WHERE id = {asset_id} AND deleted_at IS NULL"
    )
    .scalar::<i64>()
    .await
}

async fn deleted_asset_count(asset_id: Uuid) -> laravel::Result<Option<i64>> {
    db::query!(
        "SELECT count(*) AS count FROM library_assets
         WHERE id = {asset_id} AND deleted_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await
}

async fn upload_web(app: &Application, user: &Principal, name: Option<&str>, data: &[u8]) -> TestResponse {
    let path = match name {
        Some(name) => format!("/library-assets?name={}", encode_query(name)),
        None => "/library-assets".to_owned(),
    };

    app.post(path)
        .acting_as(user)
        .header("accept", "application/json")
        .header("content-type", "application/octet-stream")
        .body(data.to_vec())
        .await
}

async fn create_web_asset(app: &Application, user: &Principal, name: Option<&str>, data: &[u8]) -> Value {
    let response = upload_web(app, user, name, data).await;
    response.assert_created();
    response.json()
}

#[laravel::test]
fn library_safe_header_filename_and_file_response_sanitize_headers() {
    assert_eq!(
        library_support::safe_header_filename("laporan \"final\"\\x.pdf"),
        "laporan _final__x.pdf"
    );
    assert_eq!(
        library_support::safe_header_filename("résumé 2026.pdf"),
        "r_sum_ 2026.pdf"
    );
    assert_eq!(library_support::safe_header_filename("bad\nname.txt"), "bad_name.txt");
    assert_eq!(library_support::safe_header_filename("   "), "file");
    assert_eq!(library_support::safe_header_filename(""), "file");

    let asset = LibraryAssetDto {
        id: Uuid::nil(),
        workspace_id: Uuid::nil(),
        project_id: Uuid::nil(),
        uploaded_by: Some(Uuid::nil()),
        uploaded_by_name: Some("Tester".to_owned()),
        name: "laporan.pdf".to_owned(),
        original_name: "laporan \"final\".pdf".to_owned(),
        description: String::new(),
        alt_text: String::new(),
        folder: String::new(),
        tags: Vec::new(),
        mime_type: "application/pdf".to_owned(),
        size_bytes: 5,
        sha256: "0".repeat(64),
        is_image: false,
        download_url: "/api/v1/library-assets/00000000-0000-0000-0000-000000000000/download".to_owned(),
        web_download_url: "/library-assets/00000000-0000-0000-0000-000000000000/download".to_owned(),
        visibility: "private".to_owned(),
        allow_download: true,
        slug: String::new(),
        password_set: false,
        public_url: None,
        expires_at: None,
        max_downloads: None,
        download_count: 0,
        view_count: 0,
        scan_status: "clean".to_owned(),
        revision: 1,
        version: 1,
        created_at: "2026-01-01T00:00:00Z".parse::<Timestamp>().expect("timestamp"),
        updated_at: None,
    };
    let response = library_support::file_response(&asset, b"hello".to_vec());
    assert_eq!(response.status(), StatusCode::OK);
    let header = |name: &str| response.headers().get(name).and_then(|value| value.to_str().ok());
    assert_eq!(header("content-type"), Some("application/pdf"));
    assert_eq!(
        header("content-disposition"),
        Some("attachment; filename=\"laporan _final_.pdf\"")
    );
    assert_eq!(header("x-content-type-options"), Some("nosniff"));
    assert_eq!(header("cache-control"), Some("private, no-store"));
    assert_eq!(header("content-length"), Some("5"));
}

#[laravel::test]
async fn web_library_guests_are_redirected_and_cannot_mutate(app: Application) -> laravel::Result<()> {
    let asset_id = laravel::str::uuid7();

    app.get("/library").await.assert_redirect_to("/login");
    app.post("/library-assets?name=guest.txt")
        .header("content-type", "application/octet-stream")
        .body(b"hello".to_vec())
        .await
        .assert_redirect_to("/login");
    app.post("/library-assets?name=guest.txt")
        .header("accept", "application/json")
        .header("content-type", "application/octet-stream")
        .body(b"hello".to_vec())
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED")
        .assert_json_path("message", "Unauthenticated.");
    app.get(format!("/library-assets/{asset_id}/download"))
        .await
        .assert_redirect_to("/login");
    app.delete(format!("/library-assets/{asset_id}"))
        .await
        .assert_redirect_to("/login");

    app.assert_database_count("library_assets", 0).await;
    app.assert_database_count("audit_events", 0).await;
    Ok(())
}

#[laravel::test]
async fn web_library_index_renders_assets_abilities_and_max_size_with_project_scope(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let admin_asset = create_web_asset(&app, &admin, Some("admin-index.txt"), b"admin index").await;
    let (admin_id, admin_uuid) = asset_id(&admin_asset);
    let editor_asset = create_web_asset(&app, &editor, Some("editor-index.txt"), b"editor index").await;
    let (editor_id, editor_uuid) = asset_id(&editor_asset);

    let kem_member = create_member(
        workspace_id,
        "web.library.kem@nuralink.test",
        "Web Kem Member",
        "content_editor",
        &[kemahasiswaan],
    )
    .await?;
    let kem_asset = create_web_asset(&app, &kem_member, Some("kem-index.txt"), b"kem index").await;
    let (kem_id, kem_uuid) = asset_id(&kem_asset);

    let t1: Timestamp = "2026-06-01T10:00:00Z".parse().expect("t1");
    let t2: Timestamp = "2026-06-01T11:00:00Z".parse().expect("t2");
    let t3: Timestamp = "2026-06-01T12:00:00Z".parse().expect("t3");
    db::query!("UPDATE library_assets SET created_at = {t1} WHERE id = {admin_uuid}")
        .update()
        .await?;
    db::query!("UPDATE library_assets SET created_at = {t2} WHERE id = {editor_uuid}")
        .update()
        .await?;
    db::query!("UPDATE library_assets SET created_at = {t3} WHERE id = {kem_uuid}")
        .update()
        .await?;

    let admin_page = app.get("/library").acting_as(&admin).await;
    admin_page
        .assert_ok()
        .assert_inertia()
        .component("Library/Index")
        .has_count("assets", 3)
        .equals("assets.0.id", kem_id.as_str())
        .equals("assets.0.workspace_id", DEMO_WORKSPACE_ID)
        .equals("assets.0.project_id", DEMO_PROJECT_KEMAHASISWAAN_ID)
        .equals("assets.0.uploaded_by", kem_member.user.id.to_string())
        .equals("assets.0.uploaded_by_name", "Web Kem Member")
        .equals("assets.0.name", "kem-index.txt")
        .equals("assets.0.original_name", "kem-index.txt")
        .equals("assets.0.mime_type", "text/plain; charset=utf-8")
        .equals("assets.0.size_bytes", 9)
        .equals("assets.0.sha256", sha256_hex(b"kem index"))
        .equals("assets.0.is_image", false)
        .equals(
            "assets.0.download_url",
            format!("/api/v1/library-assets/{kem_id}/download"),
        )
        .equals(
            "assets.0.web_download_url",
            format!("/library-assets/{kem_id}/download"),
        )
        .has("assets.0.created_at")
        .missing("assets.0.storage_path")
        .equals("assets.1.id", editor_id.as_str())
        .equals("assets.2.id", admin_id.as_str())
        .equals("abilities.upload", true)
        .equals("abilities.delete", true)
        .equals("max_size_bytes", 10_485_760);

    app.get("/library")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Library/Index")
        .has_count("assets", 2)
        .equals("assets.0.id", editor_id.as_str())
        .equals("assets.1.id", admin_id.as_str())
        .equals("abilities.upload", true)
        .equals("abilities.delete", true)
        .equals("max_size_bytes", 10_485_760);

    create_role(
        workspace_id,
        "web_library_readonly",
        "Web Library Readonly",
        &["responses"],
    )
    .await?;
    let readonly = create_member(
        workspace_id,
        "web.library.readonly@nuralink.test",
        "Web Library Readonly",
        "web_library_readonly",
        &[prodi],
    )
    .await?;
    app.get("/library")
        .acting_as(&readonly)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Library/Index")
        .has_count("assets", 2)
        .equals("abilities.upload", false)
        .equals("abilities.delete", false)
        .equals("max_size_bytes", 10_485_760);

    let other_workspace = create_workspace("Other Web Library", "other-web-library").await?;
    let other_admin = create_member(
        other_workspace,
        "other.web.library@nuralink.test",
        "Other Web Library",
        "admin",
        &[],
    )
    .await?;
    app.get("/library")
        .acting_as(&other_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Library/Index")
        .has_count("assets", 0)
        .equals("abilities.upload", true)
        .equals("abilities.delete", true)
        .equals("max_size_bytes", 10_485_760);

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in [
        "resources/js/pages/Library/Index.tsx",
        "resources/js/components/library/LibraryUploadPanel.tsx",
        "resources/js/components/library/LibraryAssetCard.tsx",
        "resources/js/types/library.ts",
    ] {
        assert!(root.join(path).exists(), "expected frontend file {path}");
    }

    cleanup_all_library_files().await?;
    Ok(())
}

#[laravel::test]
async fn web_library_upload_raw_binary_returns_201_sanitizes_and_stores_file(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let response = upload_web(&app, &admin, Some("../laporan-harian.txt"), TEXT_DATA).await;
    response.assert_created();
    let body = response.json();
    let (raw_id, asset_uuid) = asset_id(&body);
    assert_eq!(body["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(body["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(body["uploaded_by"], DEMO_ADMIN_ID);
    assert_eq!(body["uploaded_by_name"], "Admin Nuralink");
    assert_eq!(body["name"], "laporan-harian.txt");
    assert_eq!(body["original_name"], "laporan-harian.txt");
    assert_eq!(body["mime_type"], "text/plain; charset=utf-8");
    assert_eq!(body["size_bytes"], TEXT_DATA.len() as i64);
    assert_eq!(body["sha256"], sha256_hex(TEXT_DATA));
    assert_eq!(body["is_image"], false);
    assert_eq!(
        body["download_url"],
        format!("/api/v1/library-assets/{raw_id}/download")
    );
    assert_eq!(body["web_download_url"], format!("/library-assets/{raw_id}/download"));
    let storage_path = stored_storage_path(asset_uuid).await?;
    assert_eq!(storage_path, format!("library/{raw_id}.txt"));
    assert_eq!(
        std::fs::read(stored_file(&storage_path)).expect("stored web file"),
        TEXT_DATA
    );

    let fallback = create_web_asset(&app, &admin, None, PNG_DATA).await;
    let (fallback_id, fallback_uuid) = asset_id(&fallback);
    assert_eq!(fallback["name"], "file");
    assert_eq!(fallback["original_name"], "file");
    assert_eq!(fallback["mime_type"], "image/png");
    assert_eq!(fallback["is_image"], true);
    let fallback_storage = stored_storage_path(fallback_uuid).await?;
    assert_eq!(fallback_storage, format!("library/{fallback_id}.png"));
    assert_eq!(
        std::fs::read(stored_file(&fallback_storage)).expect("fallback web file"),
        PNG_DATA
    );

    let editor_asset = create_web_asset(&app, &editor, Some("editor.txt"), b"editor data").await;
    assert_eq!(editor_asset["uploaded_by"], DEMO_EDITOR_ID);
    assert_eq!(editor_asset["uploaded_by_name"], "Editor Nuralink");
    assert_eq!(editor_asset["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(editor_asset["name"], "editor.txt");
    assert_eq!(editor_asset["mime_type"], "text/plain; charset=utf-8");

    app.assert_database_count("library_assets", 3).await;
    let upload_events: Option<i64> =
        db::query!("SELECT count(*) AS count FROM audit_events WHERE action = 'library_asset_uploaded'")
            .scalar::<i64>()
            .await?;
    assert_eq!(upload_events, Some(3));

    cleanup_all_library_files().await?;
    Ok(())
}

#[laravel::test]
async fn web_library_upload_rejects_empty_unsupported_and_oversized(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let unsupported = upload_web(&app, &admin, Some("evil.html"), b"<html><body>x</body></html>").await;
    unsupported
        .assert_bad_request()
        .assert_json_path("code", "UNSUPPORTED_FILE_TYPE")
        .assert_json_path("message", "unsupported file type");

    let empty = upload_web(&app, &admin, Some("kosong.txt"), b"").await;
    empty
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT")
        .assert_json_path("message", "file is empty");

    let oversized = vec![b'a'; MAX_LIBRARY_BYTES + 1];
    let response = upload_web(&app, &admin, Some("besar.txt"), &oversized).await;
    response
        .assert_status(413)
        .assert_json_path("code", "FILE_TOO_LARGE")
        .assert_json_path("message", "file is too large");
    drop(oversized);

    app.assert_database_count("library_assets", 0).await;
    app.assert_database_count("audit_events", 0).await;
    Ok(())
}

#[laravel::test]
async fn web_library_download_returns_bytes_headers_and_enforces_project_and_workspace_isolation(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let admin_asset = create_web_asset(&app, &admin, Some("laporan-web.txt"), TEXT_DATA).await;
    let (admin_id, _admin_uuid) = asset_id(&admin_asset);
    let unicode_asset = create_web_asset(&app, &admin, Some("résumé 2026.pdf"), PDF_DATA).await;
    let (unicode_id, unicode_uuid) = asset_id(&unicode_asset);
    assert_eq!(unicode_asset["name"], "résumé 2026.pdf");
    let unicode_storage = stored_storage_path(unicode_uuid).await?;
    assert_eq!(unicode_storage, format!("library/{unicode_id}.pdf"));

    let kem_member = create_member(
        workspace_id,
        "web.library.download.kem@nuralink.test",
        "Web Download Kem",
        "content_editor",
        &[kemahasiswaan],
    )
    .await?;
    let kem_asset = create_web_asset(&app, &kem_member, Some("kem-web.txt"), b"kem file").await;
    let (kem_id, _kem_uuid) = asset_id(&kem_asset);
    assert_eq!(kem_asset["project_id"], DEMO_PROJECT_KEMAHASISWAAN_ID);

    let download = app
        .get(format!("/library-assets/{admin_id}/download"))
        .acting_as(&editor)
        .await;
    download
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8")
        .assert_header("content-disposition", "attachment; filename=\"laporan-web.txt\"")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store")
        .assert_header("content-length", TEXT_DATA.len().to_string().as_str());
    assert_eq!(download.text(), String::from_utf8_lossy(TEXT_DATA));

    let unicode_download = app
        .get(format!("/library-assets/{unicode_id}/download"))
        .acting_as(&admin)
        .await;
    unicode_download
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header("content-disposition", "attachment; filename=\"r_sum_ 2026.pdf\"")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store")
        .assert_header("content-length", PDF_DATA.len().to_string().as_str());
    assert_eq!(unicode_download.text(), String::from_utf8_lossy(PDF_DATA));

    app.get(format!("/library-assets/{kem_id}/download"))
        .acting_as(&editor)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "file not found");
    app.get(format!("/library-assets/{kem_id}/download"))
        .acting_as(&editor)
        .await
        .assert_not_found();
    app.get(format!("/library-assets/{kem_id}/download"))
        .acting_as(&admin)
        .await
        .assert_ok();

    let other_workspace = create_workspace("Other Web Download", "other-web-download").await?;
    let other_admin = create_member(
        other_workspace,
        "other.web.download@nuralink.test",
        "Other Web Download",
        "admin",
        &[],
    )
    .await?;
    app.get(format!("/library-assets/{admin_id}/download"))
        .acting_as(&other_admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.get("/library-assets/not-a-uuid/download")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid identifier.");
    app.get(format!("/library-assets/{}/download", laravel::str::uuid7()))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "file not found");

    cleanup_all_library_files().await?;
    Ok(())
}

#[laravel::test]
async fn web_library_delete_redirects_flashes_soft_deletes_and_enforces_ownership(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let admin_asset = create_web_asset(&app, &admin, Some("admin-web.txt"), b"admin web").await;
    let (admin_a_id, admin_a_uuid) = asset_id(&admin_asset);
    let editor_asset = create_web_asset(&app, &editor, Some("editor-web.txt"), b"editor web").await;
    let (editor_b_id, editor_b_uuid) = asset_id(&editor_asset);
    let editor_other = create_web_asset(&app, &editor, Some("editor-other-web.txt"), b"editor other").await;
    let (editor_d_id, editor_d_uuid) = asset_id(&editor_other);

    create_role(
        workspace_id,
        "web_library_no_delete",
        "Web Library No Delete",
        &["responses", "create"],
    )
    .await?;
    let readonly = create_member(
        workspace_id,
        "web.library.delete.readonly@nuralink.test",
        "Web Library Delete Readonly",
        "web_library_no_delete",
        &[prodi],
    )
    .await?;
    let readonly_asset = create_web_asset(&app, &readonly, Some("readonly-web.txt"), b"readonly web").await;
    let (readonly_n_id, readonly_n_uuid) = asset_id(&readonly_asset);

    let admin_a_storage = stored_storage_path(admin_a_uuid).await?;
    let editor_b_storage = stored_storage_path(editor_b_uuid).await?;
    let editor_d_storage = stored_storage_path(editor_d_uuid).await?;
    let readonly_n_storage = stored_storage_path(readonly_n_uuid).await?;

    app.delete(format!("/library-assets/{admin_a_id}"))
        .acting_as(&editor)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN")
        .assert_json_path("message", "You are not allowed to perform this action.");
    app.delete(format!("/library-assets/{readonly_n_id}"))
        .acting_as(&readonly)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    assert_eq!(active_asset_count(admin_a_uuid).await?, Some(1));
    assert_eq!(active_asset_count(readonly_n_uuid).await?, Some(1));
    assert!(stored_file(&admin_a_storage).exists());
    assert!(stored_file(&readonly_n_storage).exists());

    let deleted = app
        .delete(format!("/library-assets/{editor_b_id}"))
        .acting_as(&editor)
        .await;
    deleted.assert_redirect_to("/library");
    app.get("/library")
        .acting_as(&editor)
        .with_cookies_from(&deleted)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Library/Index")
        .has_count("assets", 3)
        .flash("toast", "File deleted.");
    assert_eq!(deleted_asset_count(editor_b_uuid).await?, Some(1));
    assert!(!stored_file(&editor_b_storage).exists());
    app.get(format!("/api/v1/library-assets/{editor_b_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{editor_b_id}/download"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let admin_deleted = app
        .delete(format!("/library-assets/{editor_d_id}"))
        .acting_as(&admin)
        .await;
    admin_deleted.assert_redirect_to("/library");
    app.get("/library")
        .acting_as(&admin)
        .with_cookies_from(&admin_deleted)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Library/Index")
        .has_count("assets", 2)
        .flash("toast", "File deleted.");
    assert_eq!(deleted_asset_count(editor_d_uuid).await?, Some(1));
    assert!(!stored_file(&editor_d_storage).exists());
    app.get(format!("/api/v1/library-assets/{editor_d_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.delete("/library-assets/not-a-uuid")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid identifier.");
    app.delete(format!("/library-assets/{}", laravel::str::uuid7()))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "file not found");
    app.delete(format!("/library-assets/{editor_b_id}"))
        .acting_as(&editor)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.delete("/library-assets/not-a-uuid")
        .acting_as(&admin)
        .await
        .assert_bad_request();
    app.delete(format!("/library-assets/{}", laravel::str::uuid7()))
        .acting_as(&admin)
        .await
        .assert_not_found();

    assert_eq!(active_asset_count(admin_a_uuid).await?, Some(1));
    assert_eq!(active_asset_count(readonly_n_uuid).await?, Some(1));

    let audit_response = app.get("/api/v1/workspace/audit").token(DEMO_API_TOKEN).await;
    audit_response.assert_ok();
    let audit_body = audit_response.json();
    let events = audit_body["events"].as_array().expect("events array");
    let delete_events: Vec<&Value> = events
        .iter()
        .filter(|event| event["action"] == "library_asset_deleted")
        .collect();
    assert_eq!(delete_events.len(), 2);
    let editor_delete = delete_events
        .iter()
        .find(|event| event["target_id"].as_str() == Some(editor_b_id.as_str()))
        .expect("editor delete audit event");
    assert_eq!(editor_delete["target_type"], "library_asset");
    assert_eq!(editor_delete["user_id"], DEMO_EDITOR_ID);
    assert_eq!(editor_delete["actor_name"], "Editor Nuralink");
    assert_eq!(
        editor_delete["metadata"],
        serde_json::json!({ "name": "editor-web.txt" })
    );
    let admin_delete = delete_events
        .iter()
        .find(|event| event["target_id"].as_str() == Some(editor_d_id.as_str()))
        .expect("admin delete audit event");
    assert_eq!(admin_delete["user_id"], DEMO_ADMIN_ID);
    assert_eq!(admin_delete["actor_name"], "Admin Nuralink");
    assert_eq!(
        admin_delete["metadata"],
        serde_json::json!({ "name": "editor-other-web.txt" })
    );
    assert!(
        delete_events
            .iter()
            .all(|event| event["target_id"].as_str() != Some(admin_a_id.as_str())
                && event["target_id"].as_str() != Some(readonly_n_id.as_str()))
    );

    cleanup_all_library_files().await?;
    Ok(())
}

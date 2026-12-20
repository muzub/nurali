mod support;

use std::path::{Path, PathBuf};

use app::dto::library::LibraryAbilitiesDto;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use app::services::library::{self, MAX_LIBRARY_BYTES};
use app::support::AppError;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{
    DOCX_CONTENT_TYPE, create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo,
};

const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const PNG_DATA: &[u8] = b"\x89PNG\r\n\x1a\nfake-png-payload";
const JPEG_DATA: &[u8] = b"\xFF\xD8\xFF\xE0fake-jpeg-payload";
const PDF_DATA: &[u8] = b"%PDF-1.4\nfake pdf\n%%EOF\n";
const ZIP_DOCX: &[u8] = b"PK\x03\x04fake-docx-archive";
const ZIP_XLSX: &[u8] = b"PK\x03\x04fake-xlsx-archive";
const TEXT_DATA: &[u8] = b"Baris pertama\nBaris kedua\n";

struct UploadCase<'a> {
    name: &'a str,
    data: &'a [u8],
    mime: &'a str,
    extension: &'a str,
    is_image: bool,
    expected_name: &'a str,
}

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

async fn upload_api(app: &Application, token: &str, name: Option<&str>, data: &[u8]) -> TestResponse {
    let path = match name {
        Some(name) => format!("/api/v1/library-assets?name={}", encode_query(name)),
        None => "/api/v1/library-assets".to_owned(),
    };

    app.post(path)
        .token(token)
        .header("content-type", "application/octet-stream")
        .body(data.to_vec())
        .await
}

async fn create_asset(app: &Application, token: &str, name: Option<&str>, data: &[u8]) -> Value {
    let response = upload_api(app, token, name, data).await;
    response.assert_created();
    response.json()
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

#[laravel::test]
fn library_sanitize_file_name_and_mime_detection_helpers() {
    assert_eq!(MAX_LIBRARY_BYTES, 10 * 1024 * 1024);
    assert_eq!(library::MAX_LIBRARY_BYTES, 10_485_760);

    assert_eq!(library::sanitize_file_name(None), "file");
    assert_eq!(library::sanitize_file_name(Some("")), "file");
    assert_eq!(library::sanitize_file_name(Some("   ")), "file");
    assert_eq!(library::sanitize_file_name(Some(".")), "file");
    assert_eq!(library::sanitize_file_name(Some("..")), "file");
    assert_eq!(library::sanitize_file_name(Some("...")), "file");
    assert_eq!(library::sanitize_file_name(Some("dir/...")), "file");
    assert_eq!(library::sanitize_file_name(Some("../evil.txt")), "evil.txt");
    assert_eq!(library::sanitize_file_name(Some("..\\..\\evil.txt")), "evil.txt");
    assert_eq!(library::sanitize_file_name(Some("/var/tmp/report.pdf")), "report.pdf");
    assert_eq!(
        library::sanitize_file_name(Some("C:\\fakepath\\photo.png")),
        "photo.png"
    );
    assert_eq!(
        library::sanitize_file_name(Some("  laporan akhir.txt  ")),
        "laporan akhir.txt"
    );
    assert_eq!(
        library::sanitize_file_name(Some("bad\u{0000}\u{001f}name\n\t.txt")),
        "badname.txt"
    );

    let long_name = "a".repeat(250);
    let sanitized = library::sanitize_file_name(Some(&long_name));
    assert_eq!(sanitized.chars().count(), 200);
    assert_eq!(sanitized, "a".repeat(200));
    let long_unicode = "é".repeat(250);
    let sanitized = library::sanitize_file_name(Some(&long_unicode));
    assert_eq!(sanitized.chars().count(), 200);

    let detect = library::detect_mime_and_extension;

    assert_eq!(
        detect(PNG_DATA, "whatever.bin").expect("png magic"),
        ("image/png".to_owned(), "png".to_owned())
    );
    assert_eq!(
        detect(JPEG_DATA, "photo.jpeg").expect("jpeg magic"),
        ("image/jpeg".to_owned(), "jpg".to_owned())
    );
    assert_eq!(
        detect(PDF_DATA, "document").expect("pdf magic"),
        ("application/pdf".to_owned(), "pdf".to_owned())
    );
    assert_eq!(
        detect(ZIP_DOCX, "surat.DOCX").expect("docx zip"),
        (DOCX_CONTENT_TYPE.to_owned(), "docx".to_owned())
    );
    assert_eq!(
        detect(ZIP_XLSX, "laporan.xlsx").expect("xlsx zip"),
        (XLSX_MIME.to_owned(), "xlsx".to_owned())
    );
    assert_eq!(
        detect(b"nama,nilai\nA,1\n", "data.CSV").expect("csv"),
        ("text/csv".to_owned(), "csv".to_owned())
    );
    assert_eq!(
        detect(b"halo dunia", "catatan.txt").expect("txt"),
        ("text/plain; charset=utf-8".to_owned(), "txt".to_owned())
    );

    let rejected: &[(&str, &[u8])] = &[
        ("archive.zip", ZIP_DOCX),
        ("archive.pdf", ZIP_DOCX),
        ("dokumen.docx", b"not a zip archive"),
        ("index.html", b"<html><body>hi</body></html>"),
        ("vector.svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"),
        ("app.js", b"alert('x')"),
        ("blob.bin", b"\x00\x01\x02\x03"),
        ("data.csv", b"a\x00b"),
        ("notes.txt", b"a\x00b"),
        ("empty.txt", b""),
        ("empty.csv", b""),
        ("empty.png", b""),
    ];
    for (name, data) in rejected {
        let error = detect(data, name).expect_err("unsupported type rejected");
        assert!(
            matches!(&error, AppError::UnsupportedFileType),
            "unexpected error for {name}: {error:?}"
        );
        assert_eq!(error.code(), "UNSUPPORTED_FILE_TYPE");
    }
}

#[laravel::test]
async fn library_api_endpoints_require_bearer_token(app: Application) -> laravel::Result<()> {
    let asset_id = laravel::str::uuid7();

    app.get("/api/v1/library-assets")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED")
        .assert_json_path("message", "Unauthenticated.");

    app.post("/api/v1/library-assets?name=guest.txt")
        .header("content-type", "application/octet-stream")
        .body(b"hello".to_vec())
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.get(format!("/api/v1/library-assets/{asset_id}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.get(format!("/api/v1/library-assets/{asset_id}/download"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.delete(format!("/api/v1/library-assets/{asset_id}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.assert_database_count("library_assets", 0).await;
    Ok(())
}

#[laravel::test]
async fn library_api_upload_returns_contract_for_all_allowed_types_and_sanitizes_names(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let cases = [
        UploadCase {
            name: "Foto Kegiatan.PNG",
            data: PNG_DATA,
            mime: "image/png",
            extension: "png",
            is_image: true,
            expected_name: "Foto Kegiatan.PNG",
        },
        UploadCase {
            name: "../evil.jpg",
            data: JPEG_DATA,
            mime: "image/jpeg",
            extension: "jpg",
            is_image: true,
            expected_name: "evil.jpg",
        },
        UploadCase {
            name: "dokumen.pdf",
            data: PDF_DATA,
            mime: "application/pdf",
            extension: "pdf",
            is_image: false,
            expected_name: "dokumen.pdf",
        },
        UploadCase {
            name: "surat.docx",
            data: ZIP_DOCX,
            mime: DOCX_CONTENT_TYPE,
            extension: "docx",
            is_image: false,
            expected_name: "surat.docx",
        },
        UploadCase {
            name: "laporan.xlsx",
            data: ZIP_XLSX,
            mime: XLSX_MIME,
            extension: "xlsx",
            is_image: false,
            expected_name: "laporan.xlsx",
        },
        UploadCase {
            name: "data.csv",
            data: b"nama,nilai\nA,1\n",
            mime: "text/csv",
            extension: "csv",
            is_image: false,
            expected_name: "data.csv",
        },
        UploadCase {
            name: "catatan.txt",
            data: b"halo dunia\n",
            mime: "text/plain; charset=utf-8",
            extension: "txt",
            is_image: false,
            expected_name: "catatan.txt",
        },
    ];

    for case in &cases {
        let response = upload_api(&app, DEMO_API_TOKEN, Some(case.name), case.data).await;
        response.assert_created();
        let body = response.json();
        let (raw_id, asset_uuid) = asset_id(&body);

        assert_eq!(body["workspace_id"], DEMO_WORKSPACE_ID);
        assert_eq!(body["project_id"], DEMO_PROJECT_PRODI_ID);
        assert_eq!(body["uploaded_by"], DEMO_ADMIN_ID);
        assert_eq!(body["uploaded_by_name"], "Admin Nuralink");
        assert_eq!(body["name"], case.expected_name);
        assert_eq!(body["original_name"], case.expected_name);
        assert_eq!(body["mime_type"], case.mime);
        assert_eq!(body["size_bytes"], json!(case.data.len() as i64));
        assert_eq!(body["sha256"], sha256_hex(case.data));
        assert_eq!(body["is_image"], case.is_image);
        assert_eq!(
            body["download_url"],
            format!("/api/v1/library-assets/{raw_id}/download")
        );
        assert_eq!(body["web_download_url"], format!("/library-assets/{raw_id}/download"));
        assert!(body.get("storage_path").is_none());
        let created_at: Timestamp = body["created_at"]
            .as_str()
            .expect("created_at")
            .parse()
            .expect("valid created_at");
        assert!(created_at.as_second() > 0);

        let storage_path = stored_storage_path(asset_uuid).await?;
        assert_eq!(storage_path, format!("library/{raw_id}.{}", case.extension));
        let full_path = stored_file(&storage_path);
        assert_eq!(std::fs::read(&full_path).expect("stored file readable"), case.data);

        app.assert_database_has(
            "library_assets",
            json!({
                "id": raw_id,
                "workspace_id": DEMO_WORKSPACE_ID,
                "project_id": DEMO_PROJECT_PRODI_ID,
                "uploaded_by": DEMO_ADMIN_ID,
                "name": case.expected_name,
                "original_name": case.expected_name,
                "mime_type": case.mime,
                "size_bytes": case.data.len(),
                "sha256": sha256_hex(case.data),
                "storage_path": storage_path,
            }),
        )
        .await;
    }

    for name in [Some(".."), None] {
        let body = create_asset(&app, DEMO_API_TOKEN, name, PNG_DATA).await;
        let (raw_id, asset_uuid) = asset_id(&body);
        assert_eq!(body["name"], "file");
        assert_eq!(body["original_name"], "file");
        assert_eq!(body["mime_type"], "image/png");
        assert_eq!(body["is_image"], true);
        let storage_path = stored_storage_path(asset_uuid).await?;
        assert_eq!(storage_path, format!("library/{raw_id}.png"));
        assert_eq!(
            std::fs::read(stored_file(&storage_path)).expect("fallback file"),
            PNG_DATA
        );
    }

    let long_name = format!("{}.txt", "x".repeat(250));
    let body = create_asset(&app, DEMO_API_TOKEN, Some(&long_name), PNG_DATA).await;
    let name = body["name"].as_str().expect("long name");
    assert_eq!(name.chars().count(), 200);
    assert_eq!(name, "x".repeat(200));
    assert_eq!(body["original_name"], name);
    assert_eq!(body["mime_type"], "image/png");

    app.assert_database_count("library_assets", 10).await;
    cleanup_all_library_files().await?;
    Ok(())
}

#[laravel::test]
async fn library_api_upload_rejects_empty_unsupported_and_oversized_without_side_effects(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let empty = upload_api(&app, DEMO_API_TOKEN, Some("kosong.txt"), b"").await;
    empty
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT")
        .assert_json_path("message", "file is empty");

    let unsupported: &[(&str, &[u8])] = &[
        ("index.html", b"<html><body>x</body></html>"),
        ("vector.svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"),
        ("app.js", b"alert('x')"),
        ("archive.zip", ZIP_DOCX),
        ("data.docx", b"plain text pretending to be docx"),
        ("blob.bin", b"random binary"),
        ("data.csv", b"a\x00b"),
        ("notes.txt", b"a\x00b"),
    ];
    for &(name, data) in unsupported {
        let response = upload_api(&app, DEMO_API_TOKEN, Some(name), data).await;
        response
            .assert_bad_request()
            .assert_json_path("code", "UNSUPPORTED_FILE_TYPE")
            .assert_json_path("message", "unsupported file type");
    }

    let oversized = vec![b'a'; MAX_LIBRARY_BYTES + 1];
    let response = upload_api(&app, DEMO_API_TOKEN, Some("besar.txt"), &oversized).await;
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
async fn library_api_list_scopes_projects_workspaces_soft_deletes_and_orders_newest_first(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "api-list-editor").await?;
    create_role(
        workspace_id,
        "api_list_kem",
        "API List Kemahasiswaan",
        &["create", "edit", "deleteOwn"],
    )
    .await?;
    let kem_member = create_member(
        workspace_id,
        "api.list.kem@nuralink.test",
        "API List Kemahasiswaan",
        "api_list_kem",
        &[kemahasiswaan],
    )
    .await?;
    create_api_token(kem_member.user.id, workspace_id, "api-list-kem").await?;

    create_role(workspace_id, "api_list_nil", "API List Nil", &["create"]).await?;
    let nil_member = create_member(
        workspace_id,
        "api.list.nil@nuralink.test",
        "API List Nil",
        "api_list_nil",
        &[],
    )
    .await?;
    create_api_token(nil_member.user.id, workspace_id, "api-list-nil").await?;

    let other_workspace = create_workspace("Other Library", "other-library").await?;
    let other_admin = create_member(
        other_workspace,
        "other.library@nuralink.test",
        "Other Library Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "api-list-other").await?;

    let admin_a = create_asset(&app, DEMO_API_TOKEN, Some("admin-prodi.txt"), b"admin a").await;
    let (admin_a_id, admin_a_uuid) = asset_id(&admin_a);
    let editor_b = create_asset(&app, "api-list-editor", Some("editor-prodi.txt"), b"editor b").await;
    let (editor_b_id, editor_b_uuid) = asset_id(&editor_b);
    let kem_c = create_asset(&app, "api-list-kem", Some("kem.txt"), b"kem c").await;
    let (kem_c_id, kem_c_uuid) = asset_id(&kem_c);
    let nil_d = create_asset(&app, "api-list-nil", Some("nil.txt"), b"nil d").await;
    let (nil_d_id, nil_d_uuid) = asset_id(&nil_d);
    assert_eq!(kem_c["project_id"], DEMO_PROJECT_KEMAHASISWAAN_ID);
    assert_eq!(nil_d["project_id"], Uuid::nil().to_string());

    let other_e = create_asset(&app, "api-list-other", Some("other.txt"), b"other e").await;
    let (other_e_id, _other_e_uuid) = asset_id(&other_e);
    assert_eq!(other_e["workspace_id"], other_workspace.to_string());

    let deleted_f = create_asset(&app, DEMO_API_TOKEN, Some("dihapus.txt"), b"deleted f").await;
    let (deleted_f_id, deleted_f_uuid) = asset_id(&deleted_f);
    app.delete(format!("/api/v1/library-assets/{deleted_f_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));

    let t1: Timestamp = "2026-06-01T10:00:00Z".parse().expect("t1");
    let t2: Timestamp = "2026-06-01T11:00:00Z".parse().expect("t2");
    let t3: Timestamp = "2026-06-01T12:00:00Z".parse().expect("t3");
    let t4: Timestamp = "2026-06-01T13:00:00Z".parse().expect("t4");
    db::query!("UPDATE library_assets SET created_at = {t1} WHERE id = {admin_a_uuid}")
        .update()
        .await?;
    db::query!("UPDATE library_assets SET created_at = {t2} WHERE id = {editor_b_uuid}")
        .update()
        .await?;
    db::query!("UPDATE library_assets SET created_at = {t3} WHERE id = {kem_c_uuid}")
        .update()
        .await?;
    db::query!("UPDATE library_assets SET created_at = {t4} WHERE id = {nil_d_uuid}")
        .update()
        .await?;

    let admin_list = app.get("/api/v1/library-assets").token(DEMO_API_TOKEN).await;
    admin_list
        .assert_ok()
        .assert_json_count_at("assets", 4)
        .assert_json_path("assets.0.id", nil_d_id.as_str())
        .assert_json_path("assets.1.id", kem_c_id.as_str())
        .assert_json_path("assets.2.id", editor_b_id.as_str())
        .assert_json_path("assets.3.id", admin_a_id.as_str())
        .assert_json_path("assets.0.name", "nil.txt");
    assert!(!admin_list.text().contains(&other_e_id));
    assert!(!admin_list.text().contains(&deleted_f_id));

    let editor_list = app.get("/api/v1/library-assets").token("api-list-editor").await;
    editor_list
        .assert_ok()
        .assert_json_count_at("assets", 3)
        .assert_json_path("assets.0.id", nil_d_id.as_str())
        .assert_json_path("assets.1.id", editor_b_id.as_str())
        .assert_json_path("assets.2.id", admin_a_id.as_str());
    assert!(!editor_list.text().contains(&kem_c_id));
    assert!(!editor_list.text().contains(&other_e_id));
    assert!(!editor_list.text().contains(&deleted_f_id));

    let kem_list = app.get("/api/v1/library-assets").token("api-list-kem").await;
    kem_list
        .assert_ok()
        .assert_json_count_at("assets", 2)
        .assert_json_path("assets.0.id", nil_d_id.as_str())
        .assert_json_path("assets.1.id", kem_c_id.as_str());

    let nil_list = app.get("/api/v1/library-assets").token("api-list-nil").await;
    nil_list
        .assert_ok()
        .assert_json_count_at("assets", 1)
        .assert_json_path("assets.0.id", nil_d_id.as_str());

    let other_list = app.get("/api/v1/library-assets").token("api-list-other").await;
    other_list
        .assert_ok()
        .assert_json_count_at("assets", 1)
        .assert_json_path("assets.0.id", other_e_id.as_str());
    assert!(!other_list.text().contains(&admin_a_id));

    app.get(format!("/api/v1/library-assets/{admin_a_id}"))
        .token("api-list-editor")
        .await
        .assert_ok()
        .assert_json_path("id", admin_a_id.as_str());
    app.get(format!("/api/v1/library-assets/{nil_d_id}"))
        .token("api-list-editor")
        .await
        .assert_ok()
        .assert_json_path("project_id", Uuid::nil().to_string());
    app.get(format!("/api/v1/library-assets/{kem_c_id}"))
        .token("api-list-editor")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "file not found");
    app.get(format!("/api/v1/library-assets/{deleted_f_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{other_e_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{other_e_id}"))
        .token("api-list-editor")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{}", laravel::str::uuid7()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/library-assets/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid identifier.");

    app.get(format!("/api/v1/library-assets/{admin_a_id}/download"))
        .token("api-list-editor")
        .await
        .assert_ok();
    app.get(format!("/api/v1/library-assets/{nil_d_id}/download"))
        .token("api-list-editor")
        .await
        .assert_ok();
    app.get(format!("/api/v1/library-assets/{kem_c_id}/download"))
        .token("api-list-editor")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{deleted_f_id}/download"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{other_e_id}/download"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/library-assets/not-a-uuid/download")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    assert_eq!(deleted_asset_count(deleted_f_uuid).await?, Some(1));
    assert_eq!(active_asset_count(kem_c_uuid).await?, Some(1));
    cleanup_all_library_files().await?;
    Ok(())
}

#[laravel::test]
async fn library_api_download_returns_exact_bytes_headers_and_404_when_file_missing(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let body = create_asset(&app, DEMO_API_TOKEN, Some("laporan.txt"), TEXT_DATA).await;
    let (raw_id, _uuid) = asset_id(&body);
    let download = app
        .get(format!("/api/v1/library-assets/{raw_id}/download"))
        .token(DEMO_API_TOKEN)
        .await;
    download
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8")
        .assert_header("content-disposition", "attachment; filename=\"laporan.txt\"")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store")
        .assert_header("content-length", TEXT_DATA.len().to_string().as_str());
    assert_eq!(download.text(), String::from_utf8_lossy(TEXT_DATA));

    let missing_body = create_asset(&app, DEMO_API_TOKEN, Some("hilang.pdf"), PDF_DATA).await;
    let (missing_id, missing_uuid) = asset_id(&missing_body);
    let storage_path = stored_storage_path(missing_uuid).await?;
    let full_path = stored_file(&storage_path);
    std::fs::remove_file(&full_path).expect("remove stored file");
    assert!(!full_path.exists());

    app.get(format!("/api/v1/library-assets/{missing_id}/download"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "file not found");
    app.get(format!("/api/v1/library-assets/{missing_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("id", missing_id.as_str());
    app.get("/api/v1/library-assets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("assets", 2);

    app.delete(format!("/api/v1/library-assets/{missing_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));
    assert_eq!(deleted_asset_count(missing_uuid).await?, Some(1));

    app.get("/api/v1/library-assets/not-a-uuid/download")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.get(format!("/api/v1/library-assets/{}/download", laravel::str::uuid7()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    cleanup_all_library_files().await?;
    Ok(())
}

#[laravel::test]
async fn library_api_delete_enforces_permissions_removes_files_and_records_audit(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "api-delete-editor").await?;

    create_role(
        workspace_id,
        "api_delete_others_only",
        "API Delete Others Only",
        &["deleteOthers"],
    )
    .await?;
    let delete_others = create_member(
        workspace_id,
        "api.delete.others@nuralink.test",
        "API Delete Others",
        "api_delete_others_only",
        &[prodi],
    )
    .await?;
    create_api_token(delete_others.user.id, workspace_id, "api-delete-others").await?;

    create_role(workspace_id, "api_delete_none", "API Delete None", &["create", "edit"]).await?;
    let delete_none = create_member(
        workspace_id,
        "api.delete.none@nuralink.test",
        "API Delete None",
        "api_delete_none",
        &[prodi],
    )
    .await?;
    create_api_token(delete_none.user.id, workspace_id, "api-delete-none").await?;

    let foreign_workspace = create_workspace("Foreign Delete", "foreign-delete").await?;
    let foreign_admin = create_member(
        foreign_workspace,
        "foreign.delete@nuralink.test",
        "Foreign Delete",
        "admin",
        &[],
    )
    .await?;
    create_api_token(foreign_admin.user.id, foreign_workspace, "api-delete-foreign").await?;

    let admin_a = create_asset(&app, DEMO_API_TOKEN, Some("admin-a.txt"), b"admin a").await;
    let (admin_a_id, admin_a_uuid) = asset_id(&admin_a);
    let editor_e1 = create_asset(&app, "api-delete-editor", Some("editor-own.txt"), b"editor own").await;
    let (editor_e1_id, editor_e1_uuid) = asset_id(&editor_e1);
    let editor_e2 = create_asset(&app, "api-delete-editor", Some("editor-for-admin.txt"), b"editor e2").await;
    let (editor_e2_id, editor_e2_uuid) = asset_id(&editor_e2);
    let others_o1 = create_asset(&app, DEMO_API_TOKEN, Some("admin-for-others.txt"), b"others o1").await;
    let (others_o1_id, others_o1_uuid) = asset_id(&others_o1);
    let none_n1 = create_asset(&app, "api-delete-none", Some("none-own.txt"), b"none n1").await;
    let (none_n1_id, none_n1_uuid) = asset_id(&none_n1);
    let foreign_f = create_asset(&app, "api-delete-foreign", Some("foreign.txt"), b"foreign f").await;
    let (foreign_f_id, foreign_f_uuid) = asset_id(&foreign_f);
    assert_eq!(foreign_f["workspace_id"], foreign_workspace.to_string());

    let admin_a_storage = stored_storage_path(admin_a_uuid).await?;
    let editor_e1_storage = stored_storage_path(editor_e1_uuid).await?;
    let editor_e2_storage = stored_storage_path(editor_e2_uuid).await?;
    let others_o1_storage = stored_storage_path(others_o1_uuid).await?;
    let none_n1_storage = stored_storage_path(none_n1_uuid).await?;
    let foreign_f_storage = stored_storage_path(foreign_f_uuid).await?;

    app.delete("/api/v1/library-assets/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid identifier.");
    app.delete(format!("/api/v1/library-assets/{}", laravel::str::uuid7()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.delete(format!("/api/v1/library-assets/{admin_a_id}"))
        .token("api-delete-foreign")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.delete(format!("/api/v1/library-assets/{foreign_f_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    assert_eq!(active_asset_count(admin_a_uuid).await?, Some(1));
    assert_eq!(active_asset_count(foreign_f_uuid).await?, Some(1));
    assert!(stored_file(&admin_a_storage).exists());
    assert!(stored_file(&foreign_f_storage).exists());

    app.delete(format!("/api/v1/library-assets/{admin_a_id}"))
        .token("api-delete-editor")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN")
        .assert_json_path("message", "You are not allowed to perform this action.");
    app.delete(format!("/api/v1/library-assets/{none_n1_id}"))
        .token("api-delete-editor")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!("/api/v1/library-assets/{none_n1_id}"))
        .token("api-delete-none")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!("/api/v1/library-assets/{admin_a_id}"))
        .token("api-delete-none")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    assert_eq!(active_asset_count(admin_a_uuid).await?, Some(1));
    assert_eq!(active_asset_count(none_n1_uuid).await?, Some(1));
    assert!(stored_file(&admin_a_storage).exists());
    assert!(stored_file(&none_n1_storage).exists());

    app.delete(format!("/api/v1/library-assets/{others_o1_id}"))
        .token("api-delete-others")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));
    assert_eq!(deleted_asset_count(others_o1_uuid).await?, Some(1));
    assert!(!stored_file(&others_o1_storage).exists());
    app.get(format!("/api/v1/library-assets/{others_o1_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{others_o1_id}/download"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.delete(format!("/api/v1/library-assets/{editor_e1_id}"))
        .token("api-delete-editor")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));
    assert_eq!(deleted_asset_count(editor_e1_uuid).await?, Some(1));
    assert!(!stored_file(&editor_e1_storage).exists());
    app.get(format!("/api/v1/library-assets/{editor_e1_id}"))
        .token("api-delete-editor")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/library-assets/{editor_e1_id}/download"))
        .token("api-delete-editor")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.delete(format!("/api/v1/library-assets/{editor_e1_id}"))
        .token("api-delete-editor")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.delete(format!("/api/v1/library-assets/{editor_e2_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));
    assert_eq!(deleted_asset_count(editor_e2_uuid).await?, Some(1));
    assert!(!stored_file(&editor_e2_storage).exists());
    app.get(format!("/api/v1/library-assets/{editor_e2_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    assert_eq!(active_asset_count(admin_a_uuid).await?, Some(1));
    assert_eq!(active_asset_count(foreign_f_uuid).await?, Some(1));

    let audit_response = app.get("/api/v1/workspace/audit").token(DEMO_API_TOKEN).await;
    audit_response.assert_ok();
    let audit_body = audit_response.json();
    let events = audit_body["events"].as_array().expect("events array");

    let upload_event = events
        .iter()
        .find(|event| {
            event["action"] == "library_asset_uploaded" && event["target_id"].as_str() == Some(admin_a_id.as_str())
        })
        .expect("library_asset_uploaded audit event");
    assert_eq!(upload_event["target_type"], "library_asset");
    assert_eq!(upload_event["user_id"], DEMO_ADMIN_ID);
    assert_eq!(upload_event["actor_name"], "Admin Nuralink");
    assert_eq!(
        upload_event["metadata"],
        json!({
            "name": "admin-a.txt",
            "mime_type": "text/plain; charset=utf-8",
            "size_bytes": 7,
        })
    );

    let delete_events: Vec<&Value> = events
        .iter()
        .filter(|event| event["action"] == "library_asset_deleted")
        .collect();
    assert_eq!(delete_events.len(), 3);
    assert!(delete_events.iter().all(|event| {
        event["target_type"] == "library_asset"
            && event["target_id"].as_str() != Some(admin_a_id.as_str())
            && event["target_id"].as_str() != Some(none_n1_id.as_str())
    }));

    let editor_delete = delete_events
        .iter()
        .find(|event| event["target_id"].as_str() == Some(editor_e1_id.as_str()))
        .expect("editor delete event");
    assert_eq!(editor_delete["user_id"], DEMO_EDITOR_ID);
    assert_eq!(editor_delete["actor_name"], "Editor Nuralink");
    assert_eq!(editor_delete["metadata"], json!({ "name": "editor-own.txt" }));

    let admin_delete = delete_events
        .iter()
        .find(|event| event["target_id"].as_str() == Some(editor_e2_id.as_str()))
        .expect("admin delete event");
    assert_eq!(admin_delete["user_id"], DEMO_ADMIN_ID);
    assert_eq!(admin_delete["actor_name"], "Admin Nuralink");
    assert_eq!(admin_delete["metadata"], json!({ "name": "editor-for-admin.txt" }));

    let others_delete = delete_events
        .iter()
        .find(|event| event["target_id"].as_str() == Some(others_o1_id.as_str()))
        .expect("deleteOthers event");
    assert_eq!(others_delete["user_id"], delete_others.user.id.to_string());
    assert_eq!(others_delete["actor_name"], "API Delete Others");
    assert_eq!(others_delete["metadata"], json!({ "name": "admin-for-others.txt" }));
    assert!(
        delete_events
            .iter()
            .all(|event| event["target_id"].as_str() != Some(foreign_f_id.as_str()))
    );

    cleanup_all_library_files().await?;
    Ok(())
}

#[laravel::test]
async fn library_service_abilities_and_oversize_validation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let admin_auth = admin.auth_user();
    let editor_auth = editor.auth_user();

    assert_eq!(
        library::abilities(&admin_auth),
        LibraryAbilitiesDto {
            upload: true,
            delete: true,
            share: true,
        }
    );
    assert_eq!(
        library::abilities(&editor_auth),
        LibraryAbilitiesDto {
            upload: true,
            delete: true,
            share: true,
        }
    );

    create_role(
        workspace_id,
        "svc_library_readonly",
        "Service Library Readonly",
        &["responses"],
    )
    .await?;
    let readonly = create_member(
        workspace_id,
        "svc.library.readonly@nuralink.test",
        "Service Library Readonly",
        "svc_library_readonly",
        &[prodi],
    )
    .await?;
    assert_eq!(
        library::abilities(&readonly.auth_user()),
        LibraryAbilitiesDto {
            upload: false,
            delete: false,
            share: false,
        }
    );

    let empty = library::upload_asset(&admin_auth, Some("kosong.txt"), &[])
        .await
        .expect_err("empty upload rejected");
    assert!(matches!(&empty, AppError::InvalidInput(_)));
    assert_eq!(empty.code(), "INVALID_INPUT");

    let oversized = vec![b'a'; MAX_LIBRARY_BYTES + 1];
    let too_large = library::upload_asset(&admin_auth, Some("besar.txt"), &oversized)
        .await
        .expect_err("oversize upload rejected");
    drop(oversized);
    assert!(matches!(&too_large, AppError::FileTooLarge));
    assert_eq!(too_large.code(), "FILE_TOO_LARGE");

    app.assert_database_count("library_assets", 0).await;
    app.assert_database_count("audit_events", 0).await;
    Ok(())
}

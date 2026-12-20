mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, seed_demo, submit_public_page,
};

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn files_page_body(slug: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Halaman Lampiran",
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_file", "type": "file", "label": "Berkas", "required": true },
                { "id": "f_private", "type": "file", "label": "Berkas Rahasia", "sensitive": true }
            ],
            "settings": {}
        }
    })
}

#[laravel::test]
async fn public_upload_claim_and_staff_download_with_sensitive_gate(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-08T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let (asset_id, slug) = create_published_page(&app, files_page_body("lampiran-a")).await;
    let upload_url = format!("/api/v1/public/pages/{slug}/upload");

    // Missing field_id, invalid field, missing file and disallowed type.
    app.post(&upload_url)
        .with_ip([203, 0, 113, 160])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await
        .assert_bad_request()
        .assert_json_path("code", "MISSING_FIELD_ID");
    app.post(&upload_url)
        .with_ip([203, 0, 113, 161])
        .form([("field_id", "f_name")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FIELD");
    app.post(&upload_url)
        .with_ip([203, 0, 113, 162])
        .form([("field_id", "f_file")])
        .await
        .assert_bad_request()
        .assert_json_path("code", "MISSING_FILE");
    app.post(&upload_url)
        .with_ip([203, 0, 113, 163])
        .form([("field_id", "f_file")])
        .attach(
            "file",
            Attachment::from_data(b"<html><script>alert(1)</script></html>".to_vec(), "payload.html").mime("text/html"),
        )
        .await
        .assert_bad_request()
        .assert_json_path("code", "PROHIBITED_FILE_TYPE");

    // Valid upload returns 201 {file} and stores an unclaimed row.
    let uploaded = app
        .post(&upload_url)
        .with_ip([203, 0, 113, 164])
        .form([("field_id", "f_file")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await;
    uploaded
        .assert_created()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("file.original_name", "proof.png")
        .assert_json_path("file.mime_type", "image/png")
        .assert_json_path("file.file_size", PNG_BYTES.len() as i64);
    let file_id = uploaded.json()["file"]["id"].as_str().expect("file id").to_owned();
    let file_uuid = Uuid::parse_str(&file_id).expect("file uuid");
    let claimed: Option<Uuid> = db::query!("SELECT submission_id FROM submission_files WHERE id = {file_uuid}")
        .scalar::<Option<Uuid>>()
        .await?
        .flatten();
    assert!(claimed.is_none());

    let private_upload = app
        .post(&upload_url)
        .with_ip([203, 0, 113, 165])
        .form([("field_id", "f_private")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "rahasia.png").mime("image/png"),
        )
        .await;
    private_upload.assert_created();
    let private_id = private_upload.json()["file"]["id"]
        .as_str()
        .expect("private id")
        .to_owned();

    // Submitting the form claims the uploaded files.
    let receipt = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Budi", "f_file": file_id, "f_private": private_id }),
    )
    .await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id).expect("uuid");
    let linked: Option<Uuid> = db::query!("SELECT submission_id FROM submission_files WHERE id = {file_uuid}")
        .scalar::<Option<Uuid>>()
        .await?
        .flatten();
    assert_eq!(linked, Some(submission_uuid));

    // A claimed file cannot be reused by another submission.
    let reuse = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(json!({ "answers": { "f_name": "Siti", "f_file": file_id } }))
        .await;
    reuse.assert_bad_request().assert_json_path("code", "INVALID_FIELD");

    // Staff download requires auth and returns bytes with safe inline headers.
    app.get(format!("/api/v1/files/{file_id}")).await.assert_unauthorized();
    app.get("/api/v1/files/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing = Uuid::parse_str("00000000-0000-7000-8000-000000000777").expect("uuid");
    app.get(format!("/api/v1/files/{missing}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    let downloaded = app.get(format!("/api/v1/files/{file_id}")).token(DEMO_API_TOKEN).await;
    downloaded
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert!(
        downloaded
            .header("content-disposition")
            .unwrap_or("")
            .starts_with("inline;")
    );
    let downloaded_bytes = downloaded.bytes();
    assert_eq!(downloaded_bytes.as_ref(), PNG_BYTES);

    // Sensitive file requires sensitive permission; responses-only member is forbidden.
    create_role(workspace_id, "files_reader", "Files Reader", &["responses"]).await?;
    let reader = create_member(
        workspace_id,
        "files.reader@example.test",
        "Files Reader",
        "files_reader",
        &[project_id],
    )
    .await?;
    create_api_token(reader.user.id, workspace_id, "files-reader-token").await?;
    app.get(format!("/api/v1/files/{file_id}"))
        .token("files-reader-token")
        .await
        .assert_ok();
    app.get(format!("/api/v1/files/{private_id}"))
        .token("files-reader-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/files/{private_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    // Unclaimed (orphan) file cannot be downloaded by staff.
    let orphan = app
        .post(&upload_url)
        .with_ip([203, 0, 113, 166])
        .form([("field_id", "f_file")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "orphan.png").mime("image/png"),
        )
        .await;
    orphan.assert_created();
    let orphan_id = orphan.json()["file"]["id"].as_str().expect("orphan id").to_owned();
    app.get(format!("/api/v1/files/{orphan_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    // Ensure the asset scope is still intact (sanity).
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");
    let asset_ok: Option<Uuid> =
        db::query!("SELECT id FROM assets WHERE id = {asset_uuid} AND workspace_id = {workspace_id}")
            .select_one_as::<Uuid>()
            .await?;
    assert!(asset_ok.is_some());

    Ok(())
}

#[laravel::test]
async fn public_upload_is_rate_limited_per_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-08T11:00:00Z"));
    let (_asset_id, slug) = create_published_page(&app, files_page_body("lampiran-b")).await;
    let upload_url = format!("/api/v1/public/pages/{slug}/upload");
    let ip = [203, 0, 113, 170];
    for _ in 0..15 {
        app.post(&upload_url)
            .with_ip(ip)
            .form([("field_id", "f_file")])
            .await
            .assert_bad_request()
            .assert_json_path("code", "MISSING_FILE");
    }
    app.post(&upload_url)
        .with_ip(ip)
        .form([("field_id", "f_file")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");
    app.post(&upload_url)
        .with_ip([203, 0, 113, 171])
        .form([("field_id", "f_file")])
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "proof.png").mime("image/png"),
        )
        .await
        .assert_created();
    Ok(())
}

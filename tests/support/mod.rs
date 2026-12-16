#![allow(dead_code)]

use std::collections::BTreeMap;

use app::auth::{NuralinkUsers, Principal};
use app::seeders;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

pub async fn seed_demo(app: &Application) {
    app.seed(seeders::database).await;
}

pub fn demo_id(raw: &str) -> Uuid {
    Uuid::parse_str(raw).expect("valid demo UUID")
}

pub async fn principal(user_id: &str, workspace_id: &str) -> Principal {
    load_principal(demo_id(user_id), demo_id(workspace_id)).await
}

pub async fn load_principal(user_id: Uuid, workspace_id: Uuid) -> Principal {
    NuralinkUsers
        .find_in_workspace(user_id, workspace_id)
        .await
        .expect("principal lookup succeeds")
        .expect("principal exists")
}

pub async fn create_role(workspace_id: Uuid, role_id: &str, name: &str, permissions: &[&str]) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO roles (id, name, description, is_builtin, workspace_id)
         VALUES ({role_id}, {name}, '', false, {workspace_id})"
    )
    .insert()
    .await?;

    for permission in permissions {
        let permission = *permission;
        db::query!("INSERT INTO role_permissions (role_id, permission) VALUES ({role_id}, {permission})")
            .insert()
            .await?;
    }

    Ok(())
}

pub async fn create_member(
    workspace_id: Uuid,
    email: &str,
    name: &str,
    role_id: &str,
    assigned_projects: &[Uuid],
) -> laravel::Result<Principal> {
    let user_id = laravel::str::uuid7();
    let password_hash = laravel::hash::make("password").await?.into_string();

    db::query!(
        "INSERT INTO users (id, email, name, created_at, updated_at)
         VALUES ({user_id}, {email}, {name}, now(), now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO password_credentials (user_id, password_hash, updated_at)
         VALUES ({user_id}, {password_hash}, now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
         VALUES ({workspace_id}, {user_id}, {role_id}, true, now())"
    )
    .insert()
    .await?;

    for project_id in assigned_projects {
        let project_id = *project_id;
        db::query!(
            "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
             VALUES ({project_id}, {user_id}, {workspace_id}, now())"
        )
        .insert()
        .await?;
    }

    Ok(load_principal(user_id, workspace_id).await)
}

pub async fn create_workspace(name: &str, slug: &str) -> laravel::Result<Uuid> {
    let workspace_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO workspaces (id, name, slug, default_role_id, timezone, created_at, updated_at)
         VALUES ({workspace_id}, {name}, {slug}, 'content_editor', 'Asia/Jakarta', now(), now())"
    )
    .insert()
    .await?;

    Ok(workspace_id)
}

pub async fn set_feature_enabled(workspace_id: Uuid, feature_key: &str, enabled: bool) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO workspace_features (workspace_id, feature_key, is_enabled, updated_at)
         VALUES ({workspace_id}, {feature_key}, {enabled}, now())
         ON CONFLICT (workspace_id, feature_key)
         DO UPDATE SET is_enabled = EXCLUDED.is_enabled, updated_at = now()"
    )
    .insert()
    .await?;

    Ok(())
}

pub async fn create_api_token(user_id: Uuid, workspace_id: Uuid, token: &str) -> laravel::Result<()> {
    let token_id = laravel::str::uuid7();
    let token_hash = hex::encode(Sha256::digest(token.as_bytes()));
    let token_name = "Test token";

    db::query!(
        "INSERT INTO api_tokens (id, user_id, workspace_id, name, token_hash, created_at)
         VALUES ({token_id}, {user_id}, {workspace_id}, {token_name}, {token_hash}, now())"
    )
    .insert()
    .await?;

    Ok(())
}

pub async fn create_page_api(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/pages").token(token).json(body).await;
    response.assert_created();
    response.json()
}

pub fn document_draft_fields() -> serde_json::Value {
    serde_json::json!([
        { "id": "x", "type": "short", "label": "Kode" },
        { "id": "s", "type": "short", "label": "Rahasia", "sensitive": true },
        { "id": "h", "type": "heading", "label": "Bagian" },
        { "id": "m", "type": "markdown", "label": "Catatan" },
        { "id": "b", "type": "break", "label": "" },
        { "id": "p", "type": "pin", "label": "PIN" },
        { "id": "d", "type": "date", "label": "Tanggal" },
        { "id": "n", "type": "number", "label": "Jumlah" }
    ])
}

pub async fn create_document_page(app: &Application, token: &str, title: &str, project_id: Option<&str>) -> String {
    let mut body = serde_json::json!({
        "title": title,
        "initial_draft": { "fields": document_draft_fields() }
    });
    if let Some(project_id) = project_id {
        body["project_id"] = serde_json::Value::String(project_id.to_owned());
    }
    let created = create_page_api(app, token, body).await;
    created["asset"]["id"].as_str().expect("page id").to_owned()
}

pub async fn create_published_page(app: &Application, body: serde_json::Value) -> (String, String) {
    let created = create_page_api(app, app::seeders::DEMO_API_TOKEN, body).await;
    let asset_id = created["asset"]["id"].as_str().expect("asset id").to_owned();
    let published = app
        .post(format!("/api/v1/pages/{asset_id}/publish"))
        .token(app::seeders::DEMO_API_TOKEN)
        .await;
    published.assert_ok();
    let slug = published.json()["asset"]["slug"].as_str().expect("slug").to_owned();
    (asset_id, slug)
}

pub async fn submit_public_page(app: &Application, slug: &str, answers: serde_json::Value) -> serde_json::Value {
    let response = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .json(serde_json::json!({ "answers": answers }))
        .await;
    response.assert_created().assert_json_path("success", true);
    response.json()["receipt"].clone()
}

/// Creates and publishes a page, submits one public response, and returns
/// `(asset_id, slug, submission_id, receipt_number, receipt)`.
pub async fn create_published_submission(
    app: &Application,
    page_body: serde_json::Value,
    answers: serde_json::Value,
) -> (String, String, String, String, serde_json::Value) {
    let (asset_id, slug) = create_published_page(app, page_body).await;
    let receipt = submit_public_page(app, &slug, answers).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number").to_owned();
    (asset_id, slug, submission_id, receipt_number, receipt)
}

pub async fn approve_submission(app: &Application, token: &str, asset_id: &str, submission_id: &str) {
    let status_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status");
    app.patch(&status_url)
        .token(token)
        .json(serde_json::json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    app.patch(&status_url)
        .token(token)
        .json(serde_json::json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_ok();
}

pub async fn reject_submission(app: &Application, token: &str, asset_id: &str, submission_id: &str, reason: &str) {
    let status_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/status");
    app.patch(&status_url)
        .token(token)
        .json(serde_json::json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    app.patch(&status_url)
        .token(token)
        .json(serde_json::json!({
            "action": "reject",
            "expected_revision": 2,
            "reason": reason,
        }))
        .await
        .assert_ok();
}

pub async fn update_document_settings_api(
    app: &Application,
    token: &str,
    overrides: serde_json::Value,
) -> serde_json::Value {
    let current = app.get("/api/v1/workspace/document-settings").token(token).await;
    current.assert_ok();
    let mut settings = current.json()["settings"].clone();
    let revision = settings["revision"].as_i64().expect("document settings revision");
    let object = settings.as_object_mut().expect("document settings object");
    object.remove("revision");
    object.insert("expected_revision".to_owned(), serde_json::json!(revision));
    if let Some(overrides) = overrides.as_object() {
        for (key, value) in overrides {
            object.insert(key.clone(), value.clone());
        }
    }
    let saved = app
        .put("/api/v1/workspace/document-settings")
        .token(token)
        .json(settings)
        .await;
    saved.assert_ok();
    saved.json()["settings"].clone()
}

pub async fn create_document_template_api(
    app: &Application,
    token: &str,
    body: serde_json::Value,
) -> serde_json::Value {
    let response = app.post("/api/v1/document-templates").token(token).json(body).await;
    response.assert_created();
    response.json()
}

pub async fn issue_document_request(
    app: &Application,
    token: &str,
    asset_id: &str,
    submission_id: &str,
    body: serde_json::Value,
) -> laravel::testing::TestResponse {
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/documents"
    ))
    .token(token)
    .json(body)
    .await
}

pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(character) = chars.next() {
        if in_quotes {
            if character == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cell.push(character);
            }
            continue;
        }

        match character {
            '"' => in_quotes = true,
            ',' => row.push(std::mem::take(&mut cell)),
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            '\r' => {}
            other => cell.push(other),
        }
    }

    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }

    rows
}

pub const DOCX_CONTENT_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

/// Parses the uncompressed entries of a DOCX/zip archive built by the app's stored-zip writer.
pub fn zip_stored_entries(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut entries = BTreeMap::new();
    let mut offset = 0usize;
    while offset + 30 <= bytes.len() && bytes[offset..offset + 4] == [0x50, 0x4b, 0x03, 0x04] {
        let flags = u16::from_le_bytes([bytes[offset + 6], bytes[offset + 7]]);
        let method = u16::from_le_bytes([bytes[offset + 8], bytes[offset + 9]]);
        assert_eq!(method, 0, "stored zip entries are uncompressed");
        assert_eq!(flags & 0x08, 0, "stored zip entries do not use data descriptors");
        let compressed_size = u32::from_le_bytes([
            bytes[offset + 18],
            bytes[offset + 19],
            bytes[offset + 20],
            bytes[offset + 21],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[offset + 26], bytes[offset + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[offset + 28], bytes[offset + 29]]) as usize;
        let name_start = offset + 30;
        let name_end = name_start + name_len;
        let data_start = name_end + extra_len;
        let data_end = data_start + compressed_size;
        assert!(data_end <= bytes.len(), "zip entry lies within the archive");
        let name = String::from_utf8(bytes[name_start..name_end].to_vec()).expect("zip entry name is UTF-8");
        entries.insert(name, bytes[data_start..data_end].to_vec());
        offset = data_end;
    }
    entries
}

/// Extracts the `word/document.xml` body from the lossy text rendering of a DOCX response.
pub fn docx_document_xml(text: &str) -> String {
    let chunk = text
        .split("<?xml")
        .find(|chunk| chunk.contains("<w:document") && chunk.contains("</w:document>"))
        .expect("docx contains word/document.xml");
    let end = chunk.find("</w:document>").expect("document xml closes") + "</w:document>".len();
    format!("<?xml{}", &chunk[..end])
}

pub fn docx_document_xml_from_response(response: &laravel::testing::TestResponse) -> String {
    docx_document_xml(&response.text())
}

pub fn assert_docx_download(response: &laravel::testing::TestResponse, expected_file_name: &str) {
    response
        .assert_ok()
        .assert_header("content-type", DOCX_CONTENT_TYPE)
        .assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{expected_file_name}\""),
        )
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    let text = response.text();
    assert!(
        text.as_bytes().starts_with(&[0x50, 0x4b, 0x03, 0x04]),
        "expected DOCX zip magic, got {:?}",
        text.as_bytes().get(..4)
    );
    for entry in ["[Content_Types].xml", "_rels/.rels", "word/document.xml"] {
        assert!(text.contains(entry), "DOCX response is missing {entry}");
    }
}

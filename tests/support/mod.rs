#![allow(dead_code)]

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

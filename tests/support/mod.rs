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

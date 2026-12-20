use laravel::db;
use laravel::db::seeder;
use laravel::hash;
use laravel::str::Uuid;
use sha2::{Digest, Sha256};

mod production;
pub use production::{BootstrapInput, bootstrap, production};

const BUILTIN_ROLES: &[(&str, &str, &[&str])] = &[
    (
        "super_admin",
        "Super Admin",
        &[
            "create",
            "edit",
            "publish",
            "deleteOwn",
            "deleteOthers",
            "responses",
            "export",
            "approve",
            "master",
            "users",
            "settings",
            "features",
            "sensitive",
            "checkin",
        ],
    ),
    (
        "admin",
        "Admin",
        &[
            "create",
            "edit",
            "publish",
            "deleteOwn",
            "deleteOthers",
            "responses",
            "export",
            "approve",
            "master",
            "users",
            "settings",
            "features",
            "sensitive",
            "checkin",
        ],
    ),
    (
        "content_editor",
        "Content Editor",
        &["create", "edit", "publish", "deleteOwn", "responses", "approve"],
    ),
    ("data_analyst", "Data Analyst", &["responses", "export", "sensitive"]),
    ("field_staff", "Field Staff", &["checkin"]),
];

pub const DEMO_WORKSPACE_ID: &str = "01900000-0000-7000-8000-000000000001";
pub const DEMO_ADMIN_ID: &str = "01900000-0000-7000-8000-000000000011";
pub const DEMO_EDITOR_ID: &str = "01900000-0000-7000-8000-000000000012";
pub const DEMO_PROJECT_PRODI_ID: &str = "01900000-0000-7000-8000-000000000101";
pub const DEMO_PROJECT_KEMAHASISWAAN_ID: &str = "01900000-0000-7000-8000-000000000102";
pub const DEMO_PROJECT_ARSIP_ID: &str = "01900000-0000-7000-8000-000000000103";
pub const DEMO_API_TOKEN: &str = "nuralink-demo-token";

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    seed_roles().await?;
    seed_demo_workspace().await?;

    Ok(())
}

/// Ensures the built-in roles and their permissions exist. Safe to call repeatedly.
pub async fn ensure_builtin_roles() -> laravel::Result<()> {
    seed_roles().await
}

pub(super) async fn seed_roles() -> laravel::Result<()> {
    for (role_id, name, permissions) in BUILTIN_ROLES {
        let role_id = *role_id;
        let name = *name;

        db::query!(
            "INSERT INTO roles (id, name, description, is_builtin, workspace_id)
             VALUES ({role_id}, {name}, '', true, NULL)
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        for permission in *permissions {
            let permission = *permission;

            db::query!(
                "INSERT INTO role_permissions (role_id, permission) VALUES ({role_id}, {permission})
                 ON CONFLICT (role_id, permission) DO NOTHING"
            )
            .insert()
            .await?;
        }
    }

    Ok(())
}

async fn seed_demo_workspace() -> laravel::Result<()> {
    let workspace_id = Uuid::parse_str(DEMO_WORKSPACE_ID).expect("valid demo workspace UUID");
    let admin_id = Uuid::parse_str(DEMO_ADMIN_ID).expect("valid demo admin UUID");
    let editor_id = Uuid::parse_str(DEMO_EDITOR_ID).expect("valid demo editor UUID");
    let prodi_id = Uuid::parse_str(DEMO_PROJECT_PRODI_ID).expect("valid demo project UUID");
    let kemahasiswaan_id = Uuid::parse_str(DEMO_PROJECT_KEMAHASISWAAN_ID).expect("valid demo project UUID");
    let arsip_id = Uuid::parse_str(DEMO_PROJECT_ARSIP_ID).expect("valid demo project UUID");

    db::transaction(async |_| {
        let workspace_name = "PSB FEB UI";
        let workspace_slug = "psb-feb-ui";
        db::query!(
            "INSERT INTO workspaces (id, name, slug, default_role_id, timezone, created_at, updated_at)
             VALUES ({workspace_id}, {workspace_name}, {workspace_slug}, 'content_editor', 'Asia/Jakarta', now(), now())
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        let admin_email = "admin@nuralink.test";
        let admin_name = "Admin Nuralink";
        let admin_role = "admin";
        db::query!(
            "INSERT INTO users (id, email, name, created_at, updated_at)
             VALUES ({admin_id}, {admin_email}, {admin_name}, now(), now())
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        let editor_email = "editor@nuralink.test";
        let editor_name = "Editor Nuralink";
        let editor_role = "content_editor";
        db::query!(
            "INSERT INTO users (id, email, name, created_at, updated_at)
             VALUES ({editor_id}, {editor_email}, {editor_name}, now(), now())
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        let password_hash = hash::make("password").await?.into_string();
        for user_id in [admin_id, editor_id] {
            db::query!(
                "INSERT INTO password_credentials (user_id, password_hash, updated_at)
                 VALUES ({user_id}, {password_hash}, now())
                 ON CONFLICT (user_id) DO NOTHING"
            )
            .insert()
            .await?;
        }

        for (user_id, role_id) in [(admin_id, admin_role), (editor_id, editor_role)] {
            db::query!(
                "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
                 VALUES ({workspace_id}, {user_id}, {role_id}, true, now())
                 ON CONFLICT (workspace_id, user_id) DO NOTHING"
            )
            .insert()
            .await?;
        }

        let prodi_name = "Program Studi";
        let prodi_description = "Layanan akademik dan program studi.";
        let prodi_color = "#10b981";
        db::query!(
            "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
             VALUES ({prodi_id}, {workspace_id}, {prodi_name}, {prodi_description}, {prodi_color}, false, now(), now())
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        let kemahasiswaan_name = "Kemahasiswaan";
        let kemahasiswaan_description = "Kegiatan mahasiswa, beasiswa, dan organisasi.";
        let kemahasiswaan_color = "#3b82f6";
        db::query!(
            "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
             VALUES ({kemahasiswaan_id}, {workspace_id}, {kemahasiswaan_name}, {kemahasiswaan_description}, {kemahasiswaan_color}, false, now(), now())
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        let arsip_name = "Arsip 2025";
        let arsip_description = "Proyek yang sudah diarsipkan.";
        let arsip_color = "#64748b";
        db::query!(
            "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
             VALUES ({arsip_id}, {workspace_id}, {arsip_name}, {arsip_description}, {arsip_color}, true, now(), now())
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        for (project_id, user_id) in [
            (prodi_id, admin_id),
            (kemahasiswaan_id, admin_id),
            (arsip_id, admin_id),
            (prodi_id, editor_id),
        ] {
            db::query!(
                "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
                 VALUES ({project_id}, {user_id}, {workspace_id}, now())
                 ON CONFLICT (project_id, user_id) DO NOTHING"
            )
            .insert()
            .await?;
        }

        let token = DEMO_API_TOKEN;
        let token_hash = hex::encode(Sha256::digest(token.as_bytes()));
        let token_name = "Local demo token";
        let token_id = laravel::str::uuid7();
        db::query!(
            "INSERT INTO api_tokens (id, user_id, workspace_id, name, token_hash, created_at)
             VALUES ({token_id}, {admin_id}, {workspace_id}, {token_name}, {token_hash}, now())
             ON CONFLICT (token_hash) DO NOTHING"
        )
        .insert()
        .await?;

        Ok(())
    })
    .await
}

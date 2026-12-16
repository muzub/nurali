use laravel::db;
use laravel::db::seeder;
use laravel::hash;
use laravel::str::Uuid;

use super::seed_roles;

/// Input for the production bootstrap seeder. It creates only the built-in roles, one workspace,
/// and one active super admin. No demo workspace, projects, users, or API tokens are created.
#[derive(Debug, Clone)]
pub struct BootstrapInput {
    pub workspace_name: String,
    pub workspace_slug: String,
    pub admin_name: String,
    pub admin_email: String,
    pub admin_password: String,
}

impl BootstrapInput {
    pub fn from_env() -> laravel::Result<Self> {
        Ok(Self {
            workspace_name: std::env::var("BOOTSTRAP_WORKSPACE_NAME")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "Nuralink".to_owned()),
            workspace_slug: std::env::var("BOOTSTRAP_WORKSPACE_SLUG").unwrap_or_default(),
            admin_name: std::env::var("BOOTSTRAP_ADMIN_NAME")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| "Super Admin".to_owned()),
            admin_email: std::env::var("BOOTSTRAP_ADMIN_EMAIL").unwrap_or_default(),
            admin_password: std::env::var("BOOTSTRAP_ADMIN_PASSWORD").unwrap_or_default(),
        })
    }
}

/// Production seeder: `./nuralink db:seed production --force`.
///
/// Required environment variables:
/// - `BOOTSTRAP_ADMIN_EMAIL`
/// - `BOOTSTRAP_ADMIN_PASSWORD` (8-72 bytes)
///
/// Optional: `BOOTSTRAP_ADMIN_NAME` (default "Super Admin"), `BOOTSTRAP_WORKSPACE_NAME`
/// (default "Nuralink"), `BOOTSTRAP_WORKSPACE_SLUG` (derived from the workspace name).
///
/// The operation is idempotent: rerunning it with the same workspace slug and admin email keeps
/// existing rows, promotes the existing user to active `super_admin`, and keeps an existing
/// password hash untouched. If the existing user has no password credential yet, the env password
/// is hashed and stored.
#[seeder(without_events)]
pub async fn production() -> laravel::Result<()> {
    bootstrap(BootstrapInput::from_env()?).await
}

pub async fn bootstrap(input: BootstrapInput) -> laravel::Result<()> {
    let workspace_name = input.workspace_name.trim().to_owned();
    if workspace_name.is_empty() {
        return Err(laravel::Error::msg("BOOTSTRAP_WORKSPACE_NAME is required"));
    }
    if workspace_name.chars().count() > 255 {
        return Err(laravel::Error::msg(
            "BOOTSTRAP_WORKSPACE_NAME may not be greater than 255 characters",
        ));
    }

    let workspace_slug = {
        let raw = input.workspace_slug.trim();
        if raw.is_empty() {
            slugify(&workspace_name)
        } else {
            slugify(raw)
        }
    };
    if workspace_slug.is_empty() {
        return Err(laravel::Error::msg(
            "BOOTSTRAP_WORKSPACE_SLUG must contain at least one letter or digit",
        ));
    }

    let admin_name = input.admin_name.trim().to_owned();
    if admin_name.is_empty() {
        return Err(laravel::Error::msg("BOOTSTRAP_ADMIN_NAME is required"));
    }
    if admin_name.chars().count() > 255 {
        return Err(laravel::Error::msg(
            "BOOTSTRAP_ADMIN_NAME may not be greater than 255 characters",
        ));
    }

    let admin_email = input.admin_email.trim().to_lowercase();
    if !is_valid_email(&admin_email) {
        return Err(laravel::Error::msg(
            "BOOTSTRAP_ADMIN_EMAIL must be a valid email address",
        ));
    }

    let password_bytes = input.admin_password.len();
    if !(8..=72).contains(&password_bytes) {
        return Err(laravel::Error::msg(
            "BOOTSTRAP_ADMIN_PASSWORD must be between 8 and 72 bytes",
        ));
    }

    let password_hash = hash::make(&input.admin_password).await?.into_string();
    seed_roles().await?;

    let new_workspace_id: Uuid = laravel::str::uuid7();
    let new_user_id: Uuid = laravel::str::uuid7();

    db::transaction(async |_| {
        let existing_workspace: Option<Uuid> =
            db::query!("SELECT id FROM workspaces WHERE slug = {workspace_slug}")
                .select_one_as()
                .await?;
        let workspace_id = match existing_workspace {
            Some(workspace_id) => workspace_id,
            None => {
                db::query!(
                    "INSERT INTO workspaces (id, name, slug, default_role_id, timezone, created_at, updated_at)
                     VALUES ({new_workspace_id}, {workspace_name}, {workspace_slug}, 'content_editor', 'Asia/Jakarta', now(), now())"
                )
                .insert()
                .await?;
                new_workspace_id
            }
        };

        let existing_user: Option<Uuid> =
            db::query!("SELECT id FROM users WHERE lower(email) = {admin_email}")
                .select_one_as()
                .await?;
        let user_id = match existing_user {
            Some(user_id) => user_id,
            None => {
                db::query!(
                    "INSERT INTO users (id, email, name, color, is_active, phone, created_at, updated_at)
                     VALUES ({new_user_id}, {admin_email}, {admin_name}, '#10b981', true, '', now(), now())"
                )
                .insert()
                .await?;
                db::query!(
                    "INSERT INTO password_credentials (user_id, password_hash, updated_at)
                     VALUES ({new_user_id}, {password_hash}, now())"
                )
                .insert()
                .await?;
                new_user_id
            }
        };

        let existing_credential: Option<String> =
            db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
                .select_one_as()
                .await?;
        if existing_credential.is_none() {
            db::query!(
                "INSERT INTO password_credentials (user_id, password_hash, updated_at)
                 VALUES ({user_id}, {password_hash}, now())"
            )
            .insert()
            .await?;
        }

        db::query!(
            "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
             VALUES ({workspace_id}, {user_id}, 'super_admin', true, now())
             ON CONFLICT (workspace_id, user_id) DO UPDATE
             SET role_id = 'super_admin', is_active = true"
        )
        .insert()
        .await?;

        tracing::info!(
            workspace_id = %workspace_id,
            user_id = %user_id,
            email = %admin_email,
            "production bootstrap completed"
        );

        Ok(())
    })
    .await
}

fn is_valid_email(email: &str) -> bool {
    if email.len() > 255 || email.chars().any(char::is_whitespace) {
        return false;
    }
    match email.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !local.contains('@')
                && !domain.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        }
        None => false,
    }
}

fn slugify(raw: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = false;

    for character in raw.trim().chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
            last_was_dash = false;
        } else if !last_was_dash && !slug.is_empty() {
            slug.push('-');
            last_was_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }
    while slug.len() > 64 {
        slug.pop();
    }
    while slug.ends_with('-') {
        slug.pop();
    }

    slug
}

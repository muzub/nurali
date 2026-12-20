use laravel::db;
use laravel::hash;
use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

use crate::seeders;
use crate::support::AppError;

const BOOTSTRAP_ADVISORY_LOCK: i64 = 1_910_202_601;
const DEFAULT_ADMIN_COLOR: &str = "#10b981";
const DEFAULT_PROJECT_NAME: &str = "General Workspace";
const DEFAULT_PROJECT_DESCRIPTION: &str = "Default project workspace";

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BootstrapRequest {
    #[serde(default)]
    pub workspace_name: Option<String>,
    #[serde(default)]
    pub workspace_slug: Option<String>,
    #[serde(default)]
    pub admin_email: Option<String>,
    #[serde(default)]
    pub admin_name: Option<String>,
    #[serde(default)]
    pub admin_password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BootstrapStatusDto {
    pub bootstrap_needed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BootstrapProfileDto {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    pub color: String,
    pub workspace_id: Uuid,
    pub workspace_name: String,
    pub workspace_timezone: String,
    pub role_id: String,
    pub role_name: String,
    pub permissions: Option<Vec<String>>,
    pub assigned_project_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BootstrapResponseDto {
    pub message: String,
    pub user: BootstrapProfileDto,
    pub csrf_token: String,
}

#[derive(Debug, Clone)]
pub struct BootstrapCreated {
    pub workspace_id: Uuid,
    pub workspace_name: String,
    pub user_id: Uuid,
    pub admin_email: String,
    pub admin_name: String,
}

fn validation(field: &'static str, message: &str) -> AppError {
    AppError::BootstrapValidation {
        field,
        message: message.to_owned(),
    }
}

fn valid_email(email: &str) -> bool {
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

pub async fn bootstrap_needed() -> Result<bool, AppError> {
    let total: Option<i64> = db::query!("SELECT COUNT(*) AS total FROM users")
        .scalar::<i64>()
        .await
        .map_err(|_| AppError::InternalError)?;
    Ok(total.unwrap_or(0) == 0)
}

pub async fn bootstrap(request: BootstrapRequest) -> Result<BootstrapCreated, AppError> {
    let workspace_name = request.workspace_name.unwrap_or_default().trim().to_owned();
    if workspace_name.is_empty() {
        return Err(validation("workspace_name", "Workspace name is required."));
    }
    if workspace_name.chars().count() > 255 {
        return Err(validation(
            "workspace_name",
            "Workspace name may not be greater than 255 characters.",
        ));
    }

    let workspace_slug = request.workspace_slug.unwrap_or_default().trim().to_owned();
    if workspace_slug.is_empty() {
        return Err(validation("workspace_slug", "Workspace slug is required."));
    }
    if workspace_slug.len() > 100 {
        return Err(validation(
            "workspace_slug",
            "Workspace slug may not be greater than 100 characters.",
        ));
    }

    let admin_email = request.admin_email.unwrap_or_default().trim().to_lowercase();
    if admin_email.is_empty() {
        return Err(validation("admin_email", "Admin email is required."));
    }
    if !valid_email(&admin_email) {
        return Err(validation("admin_email", "Admin email must be a valid email address."));
    }

    let admin_password = request.admin_password.unwrap_or_default();
    if admin_password.is_empty() {
        return Err(validation("admin_password", "Admin password is required."));
    }
    if admin_password.len() < 8 {
        return Err(validation("admin_password", "Admin password must be at least 8 bytes."));
    }
    if admin_password.len() > 72 {
        return Err(validation(
            "admin_password",
            "Admin password may not be greater than 72 bytes.",
        ));
    }

    let admin_name = {
        let trimmed = request.admin_name.unwrap_or_default().trim().to_owned();
        if trimmed.is_empty() {
            "Super Admin".to_owned()
        } else if trimmed.chars().count() > 255 {
            return Err(validation(
                "admin_name",
                "Admin name may not be greater than 255 characters.",
            ));
        } else {
            trimmed
        }
    };

    if !bootstrap_needed().await? {
        return Err(AppError::AlreadyInitialized);
    }

    seeders::ensure_builtin_roles()
        .await
        .map_err(|_| AppError::BootstrapFailed)?;
    let password_hash = hash::make(&admin_password)
        .await
        .map_err(|_| AppError::BootstrapFailed)?
        .into_string();

    let workspace_id = laravel::str::uuid7();
    let user_id = laravel::str::uuid7();
    let project_id = laravel::str::uuid7();
    let workspace_slug_ref = workspace_slug.as_str();
    let workspace_name_ref = workspace_name.as_str();
    let admin_email_ref = admin_email.as_str();
    let admin_name_ref = admin_name.as_str();
    let password_hash_ref = password_hash.as_str();

    let locked_key: i32 = BOOTSTRAP_ADVISORY_LOCK as i32;
    let outcome: Result<Result<(), AppError>, laravel::Error> = db::transaction(async |_| {
        let _: Option<i32> =
            db::query!("SELECT 1 AS locked FROM (SELECT pg_advisory_xact_lock({locked_key})) AS bootstrap_lock")
                .select_one_as::<i32>()
                .await?;
        let users_exist: Option<bool> = db::query!("SELECT EXISTS(SELECT 1 FROM users) AS exists")
            .select_one_as::<bool>()
            .await?;
        if users_exist.unwrap_or(false) {
            return Ok(Err(AppError::AlreadyInitialized));
        }

        db::query!(
            "INSERT INTO workspaces (id, name, slug, default_role_id, timezone, created_at, updated_at)
             VALUES ({workspace_id}, {workspace_name_ref}, {workspace_slug_ref}, 'content_editor',
                     'Asia/Jakarta', now(), now())"
        )
        .insert()
        .await?;
        for (feature_key, is_enabled) in [("html", false), ("randomSvg", true)] {
            db::query!(
                "INSERT INTO workspace_features (workspace_id, feature_key, is_enabled, updated_at)
                 VALUES ({workspace_id}, {feature_key}, {is_enabled}, now())
                 ON CONFLICT (workspace_id, feature_key) DO NOTHING"
            )
            .insert()
            .await?;
        }

        db::query!(
            "INSERT INTO users (id, email, name, color, is_active, phone, created_at, updated_at)
             VALUES ({user_id}, {admin_email_ref}, {admin_name_ref}, {DEFAULT_ADMIN_COLOR}, true, '',
                     now(), now())"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO password_credentials (user_id, password_hash, updated_at)
             VALUES ({user_id}, {password_hash_ref}, now())"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
             VALUES ({workspace_id}, {user_id}, 'super_admin', true, now())"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
             VALUES ({project_id}, {workspace_id}, {DEFAULT_PROJECT_NAME}, {DEFAULT_PROJECT_DESCRIPTION},
                     {DEFAULT_ADMIN_COLOR}, false, now(), now())"
        )
        .insert()
        .await?;

        Ok(Ok(()))
    })
    .await;

    match outcome {
        Ok(Ok(())) => Ok(BootstrapCreated {
            workspace_id,
            workspace_name,
            user_id,
            admin_email,
            admin_name,
        }),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(AppError::BootstrapFailed),
    }
}

impl BootstrapCreated {
    pub fn into_response(self) -> BootstrapResponseDto {
        BootstrapResponseDto {
            message: "Bootstrap completed successfully".to_owned(),
            user: BootstrapProfileDto {
                id: self.user_id,
                email: self.admin_email,
                name: self.admin_name,
                phone: None,
                color: DEFAULT_ADMIN_COLOR.to_owned(),
                workspace_id: self.workspace_id,
                workspace_name: self.workspace_name,
                workspace_timezone: "Asia/Jakarta".to_owned(),
                role_id: "super_admin".to_owned(),
                role_name: "Super Admin".to_owned(),
                permissions: None,
                assigned_project_ids: None,
            },
            csrf_token: String::new(),
        }
    }
}

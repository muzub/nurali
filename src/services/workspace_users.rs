use laravel::db;
use laravel::hash;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::auth::{AuthUser, PERM_USERS, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::workspace_users::{
    CreateWorkspaceUserInput, UpdateWorkspaceUserInput, WorkspaceUserAbilitiesDto, WorkspaceUserDto,
    WorkspaceUserListDto,
};
use crate::support::AppError;

pub const DEFAULT_USER_COLOR: &str = "#10b981";

#[derive(db::FromRow)]
struct MemberRow {
    id: Uuid,
    email: String,
    name: String,
    phone: String,
    color: String,
    role_id: String,
    role_name: String,
    is_active: bool,
    joined_at: Timestamp,
}

pub async fn list(auth: &AuthUser) -> Result<WorkspaceUserListDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT u.id, u.email, u.name, u.phone, u.color, m.role_id, r.name AS role_name,
                m.is_active, m.joined_at
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         JOIN roles r ON r.id = m.role_id
         WHERE m.workspace_id = {workspace_id}
         ORDER BY m.joined_at ASC, u.id ASC"
    )
    .select_as::<MemberRow>()
    .await?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        users.push(build_user_dto(workspace_id, row).await?);
    }

    Ok(WorkspaceUserListDto { users })
}

pub async fn create(auth: &AuthUser, input: CreateWorkspaceUserInput) -> Result<WorkspaceUserDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let CreateWorkspaceUserInput {
        email,
        name,
        phone,
        color,
        role_id,
        password,
        project_ids,
    } = input;

    let email = normalize_email(&email)?;
    let name = normalize_user_name(&name)?;
    let phone_db = match phone.as_deref() {
        Some(raw) => normalize_phone(raw)?,
        None => String::new(),
    };
    let color = normalize_color(color.as_deref())?;
    if let Some(raw) = password.as_deref().filter(|raw| !raw.is_empty()) {
        validate_password_bytes(raw)?;
    }

    let role_id = role_id.trim().to_owned();
    let role_permissions = find_role_permissions(auth.workspace_id, &role_id)
        .await?
        .ok_or_else(|| AppError::Validation {
            field: "role_id",
            message: "role not found".to_owned(),
        })?;
    can_assign_role(auth, &role_id, &role_permissions)?;

    let project_ids = validate_project_ids(auth.workspace_id, &project_ids).await?;

    let existing: Option<Uuid> = db::query!("SELECT id FROM users WHERE lower(email) = {email}")
        .select_one_as()
        .await?;
    if existing.is_some() {
        return Err(AppError::Validation {
            field: "email",
            message: "email has already been taken".to_owned(),
        });
    }

    let password_hash = match password.as_deref().filter(|raw| !raw.is_empty()) {
        Some(raw) => Some(hash::make(raw).await?.into_string()),
        None => None,
    };

    let workspace_id = auth.workspace_id;
    let user_id = laravel::str::uuid7();
    db::transaction(async |_| {
        db::query!(
            "INSERT INTO users (id, email, name, phone, color, is_active, created_at, updated_at)
             VALUES ({user_id}, {email}, {name}, {phone_db}, {color}, true, now(), now())"
        )
        .insert()
        .await?;

        if let Some(password_hash) = password_hash.as_deref() {
            db::query!(
                "INSERT INTO password_credentials (user_id, password_hash, updated_at)
                 VALUES ({user_id}, {password_hash}, now())"
            )
            .insert()
            .await?;
        }

        db::query!(
            "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
             VALUES ({workspace_id}, {user_id}, {role_id}, true, now())"
        )
        .insert()
        .await?;

        for project_id in &project_ids {
            let project_id = *project_id;
            db::query!(
                "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
                 VALUES ({project_id}, {user_id}, {workspace_id}, now())"
            )
            .insert()
            .await?;
        }

        Ok(())
    })
    .await?;

    load_user(workspace_id, user_id)
        .await?
        .ok_or(AppError::WorkspaceUserNotFound)
}

pub async fn update(
    auth: &AuthUser,
    user_id: Uuid,
    input: UpdateWorkspaceUserInput,
) -> Result<WorkspaceUserDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let Some(current) = find_member(workspace_id, user_id).await? else {
        return Err(AppError::WorkspaceUserNotFound);
    };

    if current.role_id == ROLE_SUPER_ADMIN && auth.role_id != ROLE_SUPER_ADMIN {
        return Err(AppError::Forbidden);
    }
    if current.role_id == ROLE_ADMIN && !matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN) {
        return Err(AppError::Forbidden);
    }

    let UpdateWorkspaceUserInput {
        name,
        phone,
        color,
        role_id,
        is_active,
        project_ids,
        password,
    } = input;

    let new_name = match name.as_deref() {
        Some(raw) => normalize_user_name(raw)?,
        None => current.name.clone(),
    };
    let new_phone = match phone.as_deref() {
        Some(raw) => normalize_phone(raw)?,
        None => current.phone.clone(),
    };
    let new_color = match color.as_deref() {
        Some(raw) => normalize_color(Some(raw))?,
        None => current.color.clone(),
    };

    let mut new_role_id = current.role_id.clone();
    if let Some(raw_role_id) = role_id.as_deref() {
        let candidate = raw_role_id.trim().to_owned();
        let role_permissions =
            find_role_permissions(workspace_id, &candidate)
                .await?
                .ok_or_else(|| AppError::Validation {
                    field: "role_id",
                    message: "role not found".to_owned(),
                })?;
        can_assign_role(auth, &candidate, &role_permissions)?;
        new_role_id = candidate;
    }

    let new_is_active = is_active.unwrap_or(current.is_active);
    let project_ids_update = match project_ids {
        Some(ids) => Some(validate_project_ids(workspace_id, &ids).await?),
        None => None,
    };
    let password_hash = match password.as_deref() {
        Some(raw) => {
            validate_password_bytes(raw)?;
            Some(hash::make(raw).await?.into_string())
        }
        None => None,
    };

    if current.role_id == ROLE_SUPER_ADMIN && current.is_active {
        let demoting = role_id.is_some() && new_role_id != ROLE_SUPER_ADMIN;
        let deactivating = is_active == Some(false);
        if demoting || deactivating {
            let active_super_admins: i64 = db::query!(
                "SELECT count(*) AS count FROM memberships
                 WHERE workspace_id = {workspace_id} AND role_id = 'super_admin' AND is_active = true"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
            if active_super_admins <= 1 {
                return Err(AppError::Validation {
                    field: if demoting { "role_id" } else { "is_active" },
                    message: "at least one super admin must remain".to_owned(),
                });
            }
        }
    }

    db::transaction(async |_| {
        db::query!(
            "UPDATE users
             SET name = {new_name}, phone = {new_phone}, color = {new_color}, updated_at = now()
             WHERE id = {user_id}"
        )
        .update()
        .await?;

        db::query!(
            "UPDATE memberships SET role_id = {new_role_id}, is_active = {new_is_active}
             WHERE workspace_id = {workspace_id} AND user_id = {user_id}"
        )
        .update()
        .await?;

        if let Some(ids) = &project_ids_update {
            db::query!("DELETE FROM project_memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}")
                .delete()
                .await?;

            for project_id in ids {
                let project_id = *project_id;
                db::query!(
                    "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
                     VALUES ({project_id}, {user_id}, {workspace_id}, now())"
                )
                .insert()
                .await?;
            }
        }

        if let Some(password_hash) = password_hash.as_deref() {
            db::query!(
                "INSERT INTO password_credentials (user_id, password_hash, updated_at)
                 VALUES ({user_id}, {password_hash}, now())
                 ON CONFLICT (user_id) DO UPDATE
                 SET password_hash = EXCLUDED.password_hash, updated_at = now()"
            )
            .insert()
            .await?;
        }

        Ok(())
    })
    .await?;

    load_user(workspace_id, user_id)
        .await?
        .ok_or(AppError::WorkspaceUserNotFound)
}

pub async fn set_password(auth: &AuthUser, user_id: Uuid, password: String) -> Result<(), AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let Some(target) = find_member(workspace_id, user_id).await? else {
        return Err(AppError::WorkspaceUserNotFound);
    };
    if target.role_id == ROLE_SUPER_ADMIN && auth.role_id != ROLE_SUPER_ADMIN {
        return Err(AppError::Forbidden);
    }
    if target.role_id == ROLE_ADMIN && !matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN) {
        return Err(AppError::Forbidden);
    }

    validate_password_bytes(&password)?;
    let password_hash = hash::make(&password).await?.into_string();
    let password_hash = password_hash.as_str();

    db::query!(
        "INSERT INTO password_credentials (user_id, password_hash, updated_at)
         VALUES ({user_id}, {password_hash}, now())
         ON CONFLICT (user_id) DO UPDATE
         SET password_hash = EXCLUDED.password_hash, updated_at = now()"
    )
    .insert()
    .await?;

    Ok(())
}

pub fn abilities(auth: &AuthUser) -> WorkspaceUserAbilitiesDto {
    let manage = auth.has_permission(PERM_USERS);

    WorkspaceUserAbilitiesDto {
        create: manage,
        update: manage,
    }
}

async fn find_member(workspace_id: Uuid, user_id: Uuid) -> Result<Option<MemberRow>, AppError> {
    let member = db::query!(
        "SELECT u.id, u.email, u.name, u.phone, u.color, m.role_id, r.name AS role_name,
                m.is_active, m.joined_at
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         JOIN roles r ON r.id = m.role_id
         WHERE m.workspace_id = {workspace_id} AND m.user_id = {user_id}"
    )
    .select_one_as::<MemberRow>()
    .await?;

    Ok(member)
}

async fn load_user(workspace_id: Uuid, user_id: Uuid) -> Result<Option<WorkspaceUserDto>, AppError> {
    let Some(row) = find_member(workspace_id, user_id).await? else {
        return Ok(None);
    };

    Ok(Some(build_user_dto(workspace_id, row).await?))
}

async fn build_user_dto(workspace_id: Uuid, row: MemberRow) -> Result<WorkspaceUserDto, AppError> {
    let user_id = row.id;
    let project_ids: Vec<Uuid> = db::query!(
        "SELECT project_id FROM project_memberships
         WHERE workspace_id = {workspace_id} AND user_id = {user_id}
         ORDER BY project_id"
    )
    .select_as::<Uuid>()
    .await?;

    let phone = row.phone.trim().to_owned();

    Ok(WorkspaceUserDto {
        id: user_id,
        email: row.email,
        name: row.name,
        phone: if phone.is_empty() { None } else { Some(phone) },
        color: row.color,
        role_id: row.role_id,
        role_name: row.role_name,
        is_active: row.is_active,
        joined_at: row.joined_at,
        project_ids,
    })
}

pub(crate) async fn find_role_permissions(workspace_id: Uuid, role_id: &str) -> Result<Option<Vec<String>>, AppError> {
    let found: Option<String> = db::query!(
        "SELECT id FROM roles
         WHERE id = {role_id} AND (workspace_id IS NULL OR workspace_id = {workspace_id})"
    )
    .select_one_as()
    .await?;
    if found.is_none() {
        return Ok(None);
    }

    let permissions: Vec<String> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = {role_id} ORDER BY permission")
            .select_as::<String>()
            .await?;

    Ok(Some(permissions))
}

pub(crate) fn can_assign_role(auth: &AuthUser, role_id: &str, role_permissions: &[String]) -> Result<(), AppError> {
    if role_id == ROLE_SUPER_ADMIN {
        if auth.role_id != ROLE_SUPER_ADMIN {
            return Err(AppError::Forbidden);
        }
    } else if role_id == ROLE_ADMIN {
        if !matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN) {
            return Err(AppError::Forbidden);
        }
    } else if auth.role_id != ROLE_SUPER_ADMIN
        && role_permissions
            .iter()
            .any(|permission| !auth.has_permission(permission))
    {
        return Err(AppError::Forbidden);
    }

    Ok(())
}

async fn validate_project_ids(workspace_id: Uuid, raw: &[Uuid]) -> Result<Vec<Uuid>, AppError> {
    let mut project_ids = Vec::new();
    for project_id in raw {
        if !project_ids.contains(project_id) {
            project_ids.push(*project_id);
        }
    }

    for project_id in &project_ids {
        let project_id = *project_id;
        let found: Option<Uuid> =
            db::query!("SELECT id FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as()
                .await?;
        if found.is_none() {
            return Err(AppError::Validation {
                field: "project_ids",
                message: "project not found in this workspace".to_owned(),
            });
        }
    }

    Ok(project_ids)
}

fn normalize_email(raw: &str) -> Result<String, AppError> {
    let email = raw.trim().to_lowercase();
    let valid = email.len() <= 255
        && !email.chars().any(char::is_whitespace)
        && match email.split_once('@') {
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
        };

    if !valid {
        return Err(AppError::Validation {
            field: "email",
            message: "a valid email address is required".to_owned(),
        });
    }

    Ok(email)
}

fn normalize_user_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(AppError::Validation {
            field: "name",
            message: "name is required".to_owned(),
        });
    }
    if name.chars().count() > 255 {
        return Err(AppError::Validation {
            field: "name",
            message: "name may not be greater than 255 characters".to_owned(),
        });
    }

    Ok(name.to_owned())
}

fn normalize_phone(raw: &str) -> Result<String, AppError> {
    let phone = raw.trim();
    if phone.chars().count() > 64 {
        return Err(AppError::Validation {
            field: "phone",
            message: "phone may not be greater than 64 characters".to_owned(),
        });
    }

    Ok(phone.to_owned())
}

fn normalize_color(raw: Option<&str>) -> Result<String, AppError> {
    let color = raw.unwrap_or_default().trim();
    if color.is_empty() {
        return Ok(DEFAULT_USER_COLOR.to_owned());
    }
    if !is_hex_color(color) {
        return Err(AppError::Validation {
            field: "color",
            message: "color must be a hex color such as #10b981".to_owned(),
        });
    }

    Ok(color.to_owned())
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|character| character.is_ascii_hexdigit())
}

fn validate_password_bytes(password: &str) -> Result<(), AppError> {
    let bytes = password.len();
    if bytes < 8 {
        return Err(AppError::Validation {
            field: "password",
            message: "password must be at least 8 characters long".to_owned(),
        });
    }
    if bytes > 72 {
        return Err(AppError::Validation {
            field: "password",
            message: "password may not be greater than 72 bytes".to_owned(),
        });
    }

    Ok(())
}

use laravel::db;
use laravel::str::Uuid;

use crate::auth::{AuthUser, PERM_FEATURES, PERM_USERS, PERMISSION_CATALOG, ROLE_SUPER_ADMIN, canonical_permission};
use crate::dto::roles::{CreateRoleInput, PermissionDto, RoleAbilitiesDto, RoleDto, RoleListDto, UpdateRoleInput};
use crate::support::AppError;

const BUILTIN_ROLE_ORDER: &[&str] = &["super_admin", "admin", "content_editor", "data_analyst", "field_staff"];

#[derive(db::FromRow)]
struct RoleRow {
    id: String,
    name: String,
    description: String,
    is_builtin: bool,
    workspace_id: Option<Uuid>,
}

#[derive(db::FromRow)]
struct WorkspaceRoleRow {
    default_role_id: Option<String>,
}

pub async fn list(auth: &AuthUser) -> Result<RoleListDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT id, name, description, is_builtin, workspace_id
         FROM roles
         WHERE workspace_id IS NULL OR workspace_id = {workspace_id}"
    )
    .select_as::<RoleRow>()
    .await?;

    let mut builtin = Vec::new();
    let mut custom = Vec::new();
    for row in rows {
        if row.workspace_id.is_none() {
            builtin.push(row);
        } else {
            custom.push(row);
        }
    }

    builtin.sort_by(|a, b| {
        builtin_rank(&a.id)
            .cmp(&builtin_rank(&b.id))
            .then_with(|| a.id.cmp(&b.id))
    });
    custom.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut roles = Vec::with_capacity(builtin.len() + custom.len());
    for row in builtin.into_iter().chain(custom) {
        let permissions = permissions_for_role(&row.id).await?;
        roles.push(row_to_dto(row, permissions));
    }

    let permission_catalog = PERMISSION_CATALOG
        .iter()
        .map(|(id, label)| PermissionDto {
            id: (*id).to_owned(),
            label: (*label).to_owned(),
        })
        .collect();

    Ok(RoleListDto {
        roles,
        permission_catalog,
    })
}

pub async fn create(auth: &AuthUser, input: CreateRoleInput) -> Result<RoleDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let role_id = input.id.trim().to_owned();
    let name = input.name.trim().to_owned();
    if role_id.is_empty() || name.is_empty() {
        let field = if role_id.is_empty() { "id" } else { "name" };
        return Err(AppError::Validation {
            field,
            message: "role ID and name are required".to_owned(),
        });
    }
    validate_role_id(&role_id)?;

    let existing: Option<String> = db::query!("SELECT id FROM roles WHERE id = {role_id}")
        .select_one_as()
        .await?;
    if existing.is_some() {
        return Err(AppError::Validation {
            field: "id",
            message: "role ID is already in use".to_owned(),
        });
    }

    if name.chars().count() > 100 {
        return Err(AppError::Validation {
            field: "name",
            message: "role name may not be greater than 100 characters".to_owned(),
        });
    }

    let description = normalize_description(input.description.as_deref())?;
    let permissions = normalize_permissions(input.permissions)?;
    enforce_role_escalation(auth, &permissions)?;

    let workspace_id = auth.workspace_id;
    let role_id_for_return = role_id.clone();
    let name_for_return = name.clone();
    let description_for_return = description.clone();
    let permissions_for_return = permissions.clone();

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO roles (id, name, description, is_builtin, workspace_id)
             VALUES ({role_id}, {name}, {description}, false, {workspace_id})"
        )
        .insert()
        .await?;

        for permission in &permissions {
            let permission = permission.as_str();
            db::query!("INSERT INTO role_permissions (role_id, permission) VALUES ({role_id}, {permission})")
                .insert()
                .await?;
        }

        Ok(())
    })
    .await?;

    Ok(RoleDto {
        id: role_id_for_return,
        workspace_id: Some(workspace_id),
        name: name_for_return,
        description: description_for_return,
        is_builtin: false,
        permissions: permissions_for_return,
    })
}

pub async fn update(auth: &AuthUser, role_id: &str, input: UpdateRoleInput) -> Result<RoleDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let role_id = role_id.trim();
    let role = find_visible_role(role_id, workspace_id)
        .await?
        .ok_or(AppError::RoleNotFound)?;
    if is_builtin_role(&role) {
        return Err(AppError::Validation {
            field: "role",
            message: "built-in roles cannot be modified".to_owned(),
        });
    }

    let name = input.name.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::Validation {
            field: "name",
            message: "role name is required".to_owned(),
        });
    }
    if name.chars().count() > 100 {
        return Err(AppError::Validation {
            field: "name",
            message: "role name may not be greater than 100 characters".to_owned(),
        });
    }

    let description = normalize_description(input.description.as_deref())?;
    let permissions = normalize_permissions(input.permissions)?;
    enforce_role_escalation(auth, &permissions)?;

    let role_id_for_return = role_id.to_owned();
    let name_for_return = name.clone();
    let description_for_return = description.clone();
    let permissions_for_return = permissions.clone();

    db::transaction(async |_| {
        db::query!("UPDATE roles SET name = {name}, description = {description} WHERE id = {role_id}")
            .update()
            .await?;

        db::query!("DELETE FROM role_permissions WHERE role_id = {role_id}")
            .delete()
            .await?;

        for permission in &permissions {
            let permission = permission.as_str();
            db::query!("INSERT INTO role_permissions (role_id, permission) VALUES ({role_id}, {permission})")
                .insert()
                .await?;
        }

        Ok(())
    })
    .await?;

    Ok(RoleDto {
        id: role_id_for_return,
        workspace_id: Some(workspace_id),
        name: name_for_return,
        description: description_for_return,
        is_builtin: false,
        permissions: permissions_for_return,
    })
}

pub async fn delete(auth: &AuthUser, role_id: &str) -> Result<(), AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let role_id = role_id.trim();
    let role = find_visible_role(role_id, workspace_id)
        .await?
        .ok_or(AppError::RoleNotFound)?;
    if is_builtin_role(&role) {
        return Err(AppError::Validation {
            field: "role",
            message: "built-in roles cannot be deleted".to_owned(),
        });
    }

    let workspace: Option<WorkspaceRoleRow> =
        db::query!("SELECT default_role_id FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
    if workspace.and_then(|row| row.default_role_id).as_deref() == Some(role_id) {
        return Err(AppError::Validation {
            field: "role",
            message: "default workspace role cannot be deleted".to_owned(),
        });
    }

    let assigned: Option<bool> =
        db::query!("SELECT EXISTS(SELECT 1 FROM memberships WHERE role_id = {role_id}) AS assigned")
            .select_one_as::<bool>()
            .await?;
    if assigned.unwrap_or(false) {
        return Err(AppError::Validation {
            field: "role",
            message: "role is still assigned to workspace users".to_owned(),
        });
    }

    db::query!("DELETE FROM roles WHERE id = {role_id}").delete().await?;

    Ok(())
}

pub fn abilities(auth: &AuthUser) -> RoleAbilitiesDto {
    RoleAbilitiesDto {
        manage: auth.has_permission(PERM_USERS),
    }
}

async fn find_visible_role(role_id: &str, workspace_id: Uuid) -> Result<Option<RoleRow>, AppError> {
    let role = db::query!(
        "SELECT id, name, description, is_builtin, workspace_id
         FROM roles
         WHERE id = {role_id} AND (workspace_id IS NULL OR workspace_id = {workspace_id})"
    )
    .select_one_as::<RoleRow>()
    .await?;

    Ok(role)
}

async fn permissions_for_role(role_id: &str) -> Result<Vec<String>, AppError> {
    let permissions: Vec<String> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = {role_id} ORDER BY permission")
            .select_as::<String>()
            .await?;

    Ok(permissions)
}

fn row_to_dto(row: RoleRow, mut permissions: Vec<String>) -> RoleDto {
    permissions.sort();

    RoleDto {
        id: row.id,
        workspace_id: row.workspace_id,
        name: row.name,
        description: row.description,
        is_builtin: row.is_builtin,
        permissions,
    }
}

fn builtin_rank(id: &str) -> usize {
    BUILTIN_ROLE_ORDER
        .iter()
        .position(|builtin| *builtin == id)
        .unwrap_or(usize::MAX)
}

fn is_builtin_role(role: &RoleRow) -> bool {
    role.is_builtin || role.workspace_id.is_none()
}

fn validate_role_id(role_id: &str) -> Result<(), AppError> {
    let valid_length = (1..=64).contains(&role_id.len());
    let valid_first = role_id
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_lowercase() || character.is_ascii_digit());
    let valid_chars = role_id.chars().all(|character| {
        character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_' || character == '-'
    });

    if !(valid_length && valid_first && valid_chars) {
        return Err(AppError::Validation {
            field: "id",
            message: "role ID must be 1-64 lowercase letters, numbers, underscores, or hyphens and start with a letter or number"
                .to_owned(),
        });
    }

    Ok(())
}

fn normalize_description(raw: Option<&str>) -> Result<String, AppError> {
    let description = raw.unwrap_or_default().trim();
    if description.chars().count() > 1000 {
        return Err(AppError::Validation {
            field: "description",
            message: "role description may not be greater than 1000 characters".to_owned(),
        });
    }

    Ok(description.to_owned())
}

fn normalize_permissions(raw: Vec<String>) -> Result<Vec<String>, AppError> {
    let mut permissions: Vec<String> = Vec::new();
    for entry in raw {
        let canonical = canonical_permission(&entry).ok_or_else(|| AppError::Validation {
            field: "permissions",
            message: format!("unknown permission: {}", entry.trim()),
        })?;
        if !permissions.iter().any(|existing| existing == canonical) {
            permissions.push(canonical.to_owned());
        }
    }
    permissions.sort();

    Ok(permissions)
}

fn enforce_role_escalation(auth: &AuthUser, permissions: &[String]) -> Result<(), AppError> {
    if auth.role_id == ROLE_SUPER_ADMIN {
        return Ok(());
    }
    if permissions.iter().any(|permission| permission == PERM_FEATURES) {
        return Err(AppError::Forbidden);
    }
    if permissions.iter().any(|permission| !auth.has_permission(permission)) {
        return Err(AppError::Forbidden);
    }

    Ok(())
}

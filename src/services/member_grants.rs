use std::collections::HashSet;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::json;

use crate::auth::{AuthUser, PERM_USERS};
use crate::dto::member_grants::{GrantInput, ServiceGrantDto, ServiceGrantListDto};
use crate::services::audit;
use crate::support::AppError;

#[derive(db::FromRow)]
struct GrantRow {
    id: Uuid,
    member_id: Uuid,
    member_name: String,
    member_email: String,
    department_code: String,
    service_keys: String,
    created_at: Timestamp,
    revoked_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct RevokeRow {
    member_id: Uuid,
    department_code: String,
}

fn row_to_dto(row: GrantRow) -> Result<ServiceGrantDto, AppError> {
    let service_keys: Vec<String> = serde_json::from_str(&row.service_keys)
        .map_err(|error| AppError::Internal(format!("invalid service grant keys: {error}")))?;
    Ok(ServiceGrantDto {
        id: row.id,
        member_id: row.member_id,
        member_name: row.member_name,
        member_email: row.member_email,
        department_code: row.department_code,
        service_keys,
        created_at: row.created_at,
        revoked_at: row.revoked_at,
    })
}

pub async fn list_grants(auth: &AuthUser, member_id_raw: Option<&str>) -> Result<ServiceGrantListDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }
    let filter = match member_id_raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => None,
        Some(raw) => {
            let id = Uuid::parse_str(raw).map_err(|_| AppError::InvalidMember)?;
            if id == Uuid::nil() { None } else { Some(id) }
        }
    };
    let workspace_id = auth.workspace_id;
    let rows: Vec<GrantRow> = if let Some(member_id) = filter {
        db::query!(
            "SELECT g.id, g.member_id, u.name AS member_name, u.email AS member_email, g.department_code,
                    g.service_keys::text AS service_keys, g.created_at, g.revoked_at
             FROM member_service_grants g
             JOIN users u ON u.id = g.member_id
             WHERE g.workspace_id = {workspace_id} AND g.member_id = {member_id}
             ORDER BY g.created_at DESC, g.id ASC"
        )
        .select_as::<GrantRow>()
        .await?
    } else {
        db::query!(
            "SELECT g.id, g.member_id, u.name AS member_name, u.email AS member_email, g.department_code,
                    g.service_keys::text AS service_keys, g.created_at, g.revoked_at
             FROM member_service_grants g
             JOIN users u ON u.id = g.member_id
             WHERE g.workspace_id = {workspace_id}
             ORDER BY g.created_at DESC, g.id ASC"
        )
        .select_as::<GrantRow>()
        .await?
    };
    let mut grants = Vec::with_capacity(rows.len());
    for row in rows {
        grants.push(row_to_dto(row)?);
    }
    Ok(ServiceGrantListDto { grants })
}

fn has_forbidden_whitespace(value: &str) -> bool {
    value.chars().any(|character| matches!(character, '\r' | '\n' | '\t'))
}

pub async fn upsert_grant(auth: &AuthUser, input: GrantInput) -> Result<ServiceGrantDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }
    let Some(member_id) = input.member_id else {
        return Err(AppError::InvalidMember);
    };
    if member_id == Uuid::nil() {
        return Err(AppError::InvalidMember);
    }
    let workspace_id = auth.workspace_id;
    let member_exists: Option<i32> = db::query!(
        "SELECT 1 AS ok
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         WHERE m.workspace_id = {workspace_id} AND m.user_id = {member_id} AND m.is_active = true
         LIMIT 1"
    )
    .select_one_as::<i32>()
    .await?;
    if member_exists.is_none() {
        return Err(AppError::InvalidMember);
    }
    let department_code = input.department_code.unwrap_or_default().trim().to_owned();
    if department_code.is_empty() || department_code.len() > 160 || has_forbidden_whitespace(&department_code) {
        return Err(AppError::MemberGrantInvalid);
    }
    let raw_keys = input.service_keys.unwrap_or_default();
    if raw_keys.len() > 50 {
        return Err(AppError::MemberGrantInvalid);
    }
    let mut seen = HashSet::new();
    let mut service_keys = Vec::with_capacity(raw_keys.len());
    for raw in raw_keys {
        let trimmed = raw.trim().to_owned();
        if trimmed.is_empty()
            || trimmed.len() > 120
            || has_forbidden_whitespace(&trimmed)
            || !seen.insert(trimmed.clone())
        {
            return Err(AppError::MemberGrantInvalid);
        }
        service_keys.push(trimmed);
    }
    let keys_json = serde_json::to_string(&service_keys)
        .map_err(|error| AppError::Internal(format!("grant keys serialization failed: {error}")))?;
    let actor_id = auth.id;
    let department_ref = department_code.as_str();
    let outcome: Result<Result<ServiceGrantDto, AppError>, laravel::Error> = db::transaction(async |_| {
        let existing: Option<Uuid> = db::query!(
            "SELECT id FROM member_service_grants
             WHERE workspace_id = {workspace_id} AND member_id = {member_id} AND department_code = {department_ref}
             FOR UPDATE"
        )
        .select_one_as::<Uuid>()
        .await?;
        let grant_id = match existing {
            Some(grant_id) => {
                db::query!(
                    "UPDATE member_service_grants
                     SET service_keys = CAST({keys_json} AS jsonb), updated_by = {actor_id}, updated_at = now(),
                         revoked_at = NULL
                     WHERE id = {grant_id}"
                )
                .update()
                .await?;
                grant_id
            }
            None => {
                let grant_id = laravel::str::uuid7();
                db::query!(
                    "INSERT INTO member_service_grants
                     (id, workspace_id, member_id, department_code, service_keys, created_by, updated_by,
                      created_at, updated_at, revoked_at)
                     VALUES ({grant_id}, {workspace_id}, {member_id}, {department_ref}, CAST({keys_json} AS jsonb),
                             {actor_id}, {actor_id}, now(), now(), NULL)"
                )
                .insert()
                .await?;
                grant_id
            }
        };
        let row: Option<GrantRow> = db::query!(
            "SELECT g.id, g.member_id, u.name AS member_name, u.email AS member_email, g.department_code,
                    g.service_keys::text AS service_keys, g.created_at, g.revoked_at
             FROM member_service_grants g
             JOIN users u ON u.id = g.member_id
             WHERE g.id = {grant_id}"
        )
        .select_one_as::<GrantRow>()
        .await?;
        let Some(row) = row else {
            return Ok(Err(AppError::Internal(
                "member grant row missing after save".to_owned(),
            )));
        };
        let dto = match row_to_dto(row) {
            Ok(dto) => dto,
            Err(error) => return Ok(Err(error)),
        };
        audit::record_for(
            auth,
            "member_service_grant_saved",
            "member_service_grant",
            &grant_id.to_string(),
            json!({
                "member_id": member_id,
                "department_code": department_code,
                "service_keys": service_keys,
            }),
        )
        .await?;
        Ok(Ok(dto))
    })
    .await;
    match outcome {
        Ok(Ok(dto)) => Ok(dto),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(AppError::MemberGrantInvalid),
    }
}

pub async fn revoke_grant(auth: &AuthUser, grant_id: Uuid) -> Result<(), AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }
    if grant_id == Uuid::nil() {
        return Err(AppError::MemberGrantNotFound);
    }
    let workspace_id = auth.workspace_id;
    let actor_id = auth.id;
    let outcome: Result<Result<(), AppError>, laravel::Error> = db::transaction(async |_| {
        let row: Option<RevokeRow> = db::query!(
            "SELECT member_id, department_code FROM member_service_grants
             WHERE id = {grant_id} AND workspace_id = {workspace_id} AND revoked_at IS NULL
             FOR UPDATE"
        )
        .select_one_as::<RevokeRow>()
        .await?;
        let Some(row) = row else {
            return Ok(Err(AppError::MemberGrantNotFound));
        };
        db::query!(
            "UPDATE member_service_grants
             SET revoked_at = now(), updated_by = {actor_id}, updated_at = now()
             WHERE id = {grant_id}"
        )
        .update()
        .await?;
        audit::record_for(
            auth,
            "member_service_grant_revoked",
            "member_service_grant",
            &grant_id.to_string(),
            json!({
                "member_id": row.member_id,
                "department_code": row.department_code,
            }),
        )
        .await?;
        Ok(Ok(()))
    })
    .await;
    match outcome {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(AppError::InternalError),
    }
}

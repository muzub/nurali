use std::collections::HashMap;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::auth::{AuthUser, PERM_DELETE_OTHERS, PERM_DELETE_OWN, PERM_EDIT, PERM_MASTER, ROLE_SUPER_ADMIN};
use crate::dto::recycle_bin::{
    DeleteAssetResultDto, RecycleActionDto, RecycleBinPageDto, RecycleItemDto, RecycleProjectDto, TrashActionDto,
    TrashActionInput, TrashItemDto, TrashPageDto, TrashPolicyDto, TrashPolicyInput,
};
use crate::services::{audit, workspace_settings};
use crate::support::AppError;

pub const TRASH_PAGE_SIZE: usize = 25;
pub const RECYCLE_BIN_PAGE_SIZE: usize = 50;
pub const TRASH_PURGE_PHRASE: &str = "DELETE PERMANENTLY";
pub const GOVERNANCE_PURGE_PHRASE: &str = "PERMANENT DELETE";
pub const RESTORE_MESSAGE: &str = "Item berhasil dipulihkan.";
pub const PURGE_MESSAGE: &str = "Item dihapus permanen.";

const DEFAULT_RETENTION_DAYS: i32 = 30;
const MIN_RETENTION_DAYS: i64 = 7;
const MAX_RETENTION_DAYS: i64 = 365;
const MAX_CURSOR_BYTES: usize = 512;
const CONTENT_EDITOR_ROLE: &str = "content_editor";
const BASE64_URL_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecycleModule {
    Page,
    Link,
    Microsite,
    Dataset,
}

impl RecycleModule {
    fn asset_type(self) -> Option<&'static str> {
        match self {
            Self::Page => Some("page"),
            Self::Link => Some("link"),
            Self::Microsite => Some("microsite"),
            Self::Dataset => None,
        }
    }

    fn origin_module(self) -> &'static str {
        match self {
            Self::Page => "pages",
            Self::Link => "links",
            Self::Microsite => "microsites",
            Self::Dataset => "masters",
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct TrashCursor {
    at: Timestamp,
    id: Uuid,
}

#[derive(Debug, Clone, Copy)]
struct GovernanceCursor {
    at: Timestamp,
    id: Uuid,
}

#[derive(db::FromRow)]
struct TrashPolicyRow {
    auto_purge: bool,
    retention_days: i32,
    updated_at: Timestamp,
}

#[derive(db::FromRow)]
struct AssetBasicsRow {
    project_id: Option<Uuid>,
    owner_id: Uuid,
    asset_type: String,
    title: String,
    slug: String,
    revision: i32,
}

#[derive(db::FromRow)]
struct TrashedAssetRow {
    id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    asset_type: String,
    title: String,
    slug: String,
    revision: i32,
    deleted_at: Option<Timestamp>,
    deleted_by: Option<Uuid>,
    purge_after: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct ProjectInfoRow {
    id: Uuid,
    is_archived: bool,
}

#[derive(db::FromRow)]
struct ProjectSummaryRow {
    id: Uuid,
    name: String,
}

#[derive(db::FromRow)]
struct ResponseCountRow {
    asset_id: Uuid,
    response_count: i64,
}

#[derive(db::FromRow)]
struct GovernanceAssetRow {
    id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    asset_type: String,
    title: String,
    slug: String,
    deleted_at: Option<Timestamp>,
    deleted_by: Option<Uuid>,
    purge_after: Option<Timestamp>,
    project_name: Option<String>,
    project_color: Option<String>,
    project_archived: Option<bool>,
    deleted_by_name: Option<String>,
}

#[derive(db::FromRow)]
struct GovernanceDatasetRow {
    id: Uuid,
    project_id: Uuid,
    title: String,
    deleted_at: Option<Timestamp>,
    deleted_by: Option<Uuid>,
    purge_after: Option<Timestamp>,
    project_name: Option<String>,
    project_color: Option<String>,
    project_archived: Option<bool>,
    deleted_by_name: Option<String>,
}

#[derive(db::FromRow)]
struct GovernanceAssetActionRow {
    project_id: Option<Uuid>,
    owner_id: Uuid,
    asset_type: String,
    title: String,
    slug: String,
    project_archived: Option<bool>,
}

#[derive(db::FromRow)]
struct DatasetActionRow {
    project_id: Uuid,
    title: String,
    project_archived: Option<bool>,
}

#[derive(db::FromRow)]
struct DatasetPurgeRow {
    title: String,
    project_id: Uuid,
}

#[derive(db::FromRow)]
struct AssetPurgeRow {
    title: String,
    asset_type: String,
    slug: String,
    project_id: Option<Uuid>,
}

fn invalid_input(message: &str) -> AppError {
    AppError::InvalidInput(message.to_owned())
}

fn trash_db_error(error: laravel::Error) -> AppError {
    tracing::error!(%error, "trash database operation failed");
    AppError::TrashUnavailable
}

async fn db_result<T>(future: impl std::future::Future<Output = laravel::Result<T>>) -> Result<T, AppError> {
    future.await.map_err(trash_db_error)
}

fn clean_opt(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim).filter(|value| !value.is_empty())
}

fn is_super_admin(auth: &AuthUser) -> bool {
    auth.role_id == ROLE_SUPER_ADMIN
}

pub fn can_manage_policy(auth: &AuthUser) -> bool {
    is_super_admin(auth)
}

fn can_view_trash(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_DELETE_OWN) || auth.has_permission(PERM_DELETE_OTHERS) || is_super_admin(auth)
}

fn can_view_recycle_bin(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_DELETE_OWN)
        || auth.has_permission(PERM_DELETE_OTHERS)
        || auth.has_permission(PERM_MASTER)
        || is_super_admin(auth)
}

fn can_manage_asset_owner(auth: &AuthUser, owner_id: Uuid) -> bool {
    auth.has_permission(PERM_DELETE_OTHERS) || (owner_id == auth.id && auth.has_permission(PERM_DELETE_OWN))
}

fn can_see_governance_asset(auth: &AuthUser, owner_id: Uuid) -> bool {
    auth.has_permission(PERM_DELETE_OTHERS) || (owner_id == auth.id && auth.has_permission(PERM_DELETE_OWN))
}

fn content_editor_allowed(auth: &AuthUser, owner_id: Uuid) -> bool {
    auth.role_id != CONTENT_EDITOR_ROLE || owner_id == auth.id
}

fn can_access_asset_project(auth: &AuthUser, project_id: Option<Uuid>, owner_id: Uuid) -> bool {
    match project_id {
        Some(project_id) if project_id != Uuid::nil() => auth.can_access_project(project_id),
        _ => auth.has_all_projects() || owner_id == auth.id,
    }
}

fn project_accessible(auth: &AuthUser, project_id: Option<Uuid>) -> bool {
    match project_id {
        Some(project_id) if project_id != Uuid::nil() => auth.can_access_project(project_id),
        _ => true,
    }
}

fn normalize_module(raw: Option<&str>) -> Result<Option<RecycleModule>, AppError> {
    let Some(raw) = clean_opt(raw) else {
        return Ok(None);
    };
    let normalized = raw.to_ascii_lowercase();
    let module = match normalized.as_str() {
        "" | "all" => None,
        "page" | "pages" => Some(RecycleModule::Page),
        "link" | "links" => Some(RecycleModule::Link),
        "microsite" | "microsites" => Some(RecycleModule::Microsite),
        "masters" | "master" | "masterdata" | "dataset" | "datasets" => Some(RecycleModule::Dataset),
        _ => return Err(invalid_input("Invalid module filter.")),
    };
    Ok(module)
}

fn require_module(raw: &str) -> Result<RecycleModule, AppError> {
    normalize_module(Some(raw))?.ok_or_else(|| invalid_input("Invalid module."))
}

fn parse_project_filter(raw: Option<&str>) -> Result<Option<Uuid>, AppError> {
    let Some(raw) = clean_opt(raw) else {
        return Ok(None);
    };
    let parsed = Uuid::parse_str(raw).map_err(|_| invalid_input("Invalid project filter."))?;
    Ok((parsed != Uuid::nil()).then_some(parsed))
}

fn silent_project_filter(raw: Option<&str>) -> Option<Uuid> {
    clean_opt(raw)
        .and_then(|raw| Uuid::parse_str(raw).ok())
        .filter(|parsed| *parsed != Uuid::nil())
}

fn base64_url_encode(input: &[u8]) -> String {
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = u32::from(chunk[0]);
        let second = u32::from(*chunk.get(1).unwrap_or(&0));
        let third = u32::from(*chunk.get(2).unwrap_or(&0));
        let combined = (first << 16) | (second << 8) | third;
        output.push(BASE64_URL_ALPHABET[((combined >> 18) & 63) as usize] as char);
        output.push(BASE64_URL_ALPHABET[((combined >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            output.push(BASE64_URL_ALPHABET[((combined >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            output.push(BASE64_URL_ALPHABET[(combined & 63) as usize] as char);
        }
    }
    output
}

/// Accepts unpadded URL-safe base64 as well as standard or padded variants.
fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let trimmed = input.trim_end_matches('=');
    let padding = input.len() - trimmed.len();
    if padding > 2 || trimmed.len() % 4 == 1 {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut output = Vec::with_capacity(bytes.len() / 4 * 3 + 2);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in bytes {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        } as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push(((buffer >> bits) & 0xFF) as u8);
        }
    }
    if bits > 0 && (buffer & ((1 << bits) - 1)) != 0 {
        return None;
    }
    Some(output)
}

fn encode_trash_cursor(at: Timestamp, id: Uuid) -> Option<String> {
    let bytes = serde_json::to_vec(&TrashCursor { at, id }).ok()?;
    Some(base64_url_encode(&bytes))
}

fn decode_trash_cursor(raw: Option<&str>) -> Result<Option<TrashCursor>, AppError> {
    let Some(raw) = clean_opt(raw) else {
        return Ok(None);
    };
    if raw.len() > MAX_CURSOR_BYTES {
        return Err(invalid_input("Invalid cursor."));
    }
    let bytes = base64_decode(raw).ok_or_else(|| invalid_input("Invalid cursor."))?;
    let cursor: TrashCursor = serde_json::from_slice(&bytes).map_err(|_| invalid_input("Invalid cursor."))?;
    if cursor.at <= Timestamp::UNIX_EPOCH || cursor.id == Uuid::nil() {
        return Err(invalid_input("Invalid cursor."));
    }
    Ok(Some(cursor))
}

fn encode_governance_cursor(at: Timestamp, id: Uuid) -> String {
    base64_url_encode(format!("{at}|{id}").as_bytes())
}

fn decode_governance_cursor(raw: Option<&str>) -> Result<Option<GovernanceCursor>, AppError> {
    let Some(raw) = clean_opt(raw) else {
        return Ok(None);
    };
    if raw.len() > MAX_CURSOR_BYTES {
        return Err(invalid_input("Invalid cursor."));
    }
    let bytes = base64_decode(raw).ok_or_else(|| invalid_input("Invalid cursor."))?;
    let text = String::from_utf8(bytes).map_err(|_| invalid_input("Invalid cursor."))?;
    let (at_raw, id_raw) = text.split_once('|').ok_or_else(|| invalid_input("Invalid cursor."))?;
    let at = at_raw
        .parse::<Timestamp>()
        .map_err(|_| invalid_input("Invalid cursor."))?;
    let id = Uuid::parse_str(id_raw).map_err(|_| invalid_input("Invalid cursor."))?;
    if at <= Timestamp::UNIX_EPOCH || id == Uuid::nil() {
        return Err(invalid_input("Invalid cursor."));
    }
    Ok(Some(GovernanceCursor { at, id }))
}

fn feature_key_for_asset_type(asset_type: &str) -> Option<&'static str> {
    match asset_type {
        "page" => Some("pages"),
        "link" => Some("links"),
        "microsite" => Some("microsites"),
        _ => None,
    }
}

fn origin_module_for_asset_type(asset_type: &str) -> &'static str {
    match asset_type {
        "page" => "pages",
        "link" => "links",
        "microsite" => "microsites",
        _ => "assets",
    }
}

async fn asset_type_feature_enabled(
    workspace_id: Uuid,
    asset_type: &str,
    cache: &mut HashMap<&'static str, bool>,
) -> Result<bool, AppError> {
    let Some(key) = feature_key_for_asset_type(asset_type) else {
        return Ok(false);
    };
    if let Some(enabled) = cache.get(key) {
        return Ok(*enabled);
    }
    let enabled = workspace_settings::is_feature_enabled(workspace_id, key).await?;
    cache.insert(key, enabled);
    Ok(enabled)
}

fn purge_deadline(retention_days: i32) -> Timestamp {
    laravel::now().plus(i64::from(retention_days).days()).timestamp()
}

pub async fn load_policy(workspace_id: Uuid) -> Result<TrashPolicyDto, AppError> {
    let row: Option<TrashPolicyRow> = db::query!(
        "SELECT auto_purge, retention_days, updated_at FROM trash_policies WHERE workspace_id = {workspace_id}"
    )
    .select_one_as::<TrashPolicyRow>()
    .await
    .map_err(trash_db_error)?;

    Ok(match row {
        Some(row) => TrashPolicyDto {
            auto_purge: row.auto_purge,
            retention_days: row.retention_days,
            updated_at: Some(row.updated_at),
        },
        None => TrashPolicyDto {
            auto_purge: false,
            retention_days: DEFAULT_RETENTION_DAYS,
            updated_at: None,
        },
    })
}

pub(crate) async fn policy_purge_after(workspace_id: Uuid) -> Result<Option<Timestamp>, AppError> {
    let policy = load_policy(workspace_id).await?;
    Ok(if policy.auto_purge {
        Some(purge_deadline(policy.retention_days))
    } else {
        None
    })
}

async fn load_projects(workspace_id: Uuid) -> Result<HashMap<Uuid, ProjectInfoRow>, AppError> {
    let rows = db::query!("SELECT id, is_archived FROM projects WHERE workspace_id = {workspace_id}")
        .select_as::<ProjectInfoRow>()
        .await
        .map_err(trash_db_error)?;

    Ok(rows.into_iter().map(|row| (row.id, row)).collect())
}

async fn project_archived(workspace_id: Uuid, project_id: Option<Uuid>) -> Result<bool, AppError> {
    let Some(project_id) = project_id.filter(|project_id| *project_id != Uuid::nil()) else {
        return Ok(false);
    };
    let archived: Option<bool> =
        db::query!("SELECT is_archived FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
            .select_one_as::<bool>()
            .await
            .map_err(trash_db_error)?;
    Ok(archived.unwrap_or(false))
}

async fn load_deleted_response_counts(workspace_id: Uuid) -> Result<HashMap<Uuid, i64>, AppError> {
    let rows = db::query!(
        "SELECT s.asset_id, COUNT(*)::bigint AS response_count
         FROM submissions s
         JOIN assets a ON a.id = s.asset_id
         WHERE s.workspace_id = {workspace_id} AND a.deleted_at IS NOT NULL
         GROUP BY s.asset_id"
    )
    .select_as::<ResponseCountRow>()
    .await
    .map_err(trash_db_error)?;

    Ok(rows.into_iter().map(|row| (row.asset_id, row.response_count)).collect())
}

async fn purge_audit_exists(workspace_id: Uuid, asset_id: Uuid, actions: &[&str]) -> Result<bool, AppError> {
    let target_id = asset_id.to_string();
    for action in actions {
        let action = *action;
        let exists: Option<bool> = db::query!(
            "SELECT EXISTS(
                SELECT 1 FROM audit_events
                WHERE workspace_id = {workspace_id} AND action = {action} AND target_id = {target_id}
             ) AS exists"
        )
        .select_one_as::<bool>()
        .await
        .map_err(trash_db_error)?;
        if exists.unwrap_or(false) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub async fn soft_delete_asset(
    auth: &AuthUser,
    asset_id: Uuid,
    expected_revision: Option<i64>,
) -> Result<DeleteAssetResultDto, AppError> {
    if !can_view_trash(auth) {
        return Err(AppError::Forbidden);
    }
    let expected = expected_revision
        .filter(|value| *value >= 1)
        .ok_or_else(|| invalid_input("expected_revision is required."))?;
    let expected_revision = i32::try_from(expected).map_err(|_| AppError::RevisionConflict)?;
    let workspace_id = auth.workspace_id;

    let row: Option<AssetBasicsRow> = db::query!(
        "SELECT project_id, owner_id, type AS asset_type, title, slug, revision
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<AssetBasicsRow>()
    .await
    .map_err(trash_db_error)?;
    let row = row.ok_or(AppError::AssetNotFound)?;

    if !can_manage_asset_owner(auth, row.owner_id) || !can_access_asset_project(auth, row.project_id, row.owner_id) {
        return Err(AppError::Forbidden);
    }
    if row.revision != expected_revision {
        return Err(AppError::RevisionConflict);
    }

    let purge_after = policy_purge_after(workspace_id).await?;
    let actor_id = auth.id;
    let target_id = asset_id.to_string();
    let outcome: Result<(Timestamp, Option<Timestamp>), AppError> = db_result(db::transaction(async |_| {
        let updated: Option<Timestamp> = db::query!(
            "UPDATE assets
             SET deleted_at = now(), deleted_by = {actor_id}, purge_after = {purge_after}
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL
               AND revision = {expected_revision}
             RETURNING deleted_at"
        )
        .update_returning_as::<Timestamp>()
        .await?;
        let Some(deleted_at) = updated else {
            let still_live: Option<i32> = db::query!(
                "SELECT revision FROM assets
                 WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
            )
            .select_one_as::<i32>()
            .await?;
            return Ok(Err(if still_live.is_some() {
                AppError::RevisionConflict
            } else {
                AppError::AssetNotFound
            }));
        };
        if let Err(error) = audit::record_for(
            auth,
            "asset_trashed",
            "asset",
            &target_id,
            json!({
                "title": &row.title,
                "type": &row.asset_type,
                "slug": &row.slug,
                "project_id": row.project_id,
            }),
        )
        .await
        {
            tracing::warn!(%error, "asset trash audit record failed");
        }
        Ok(Ok((deleted_at, purge_after)))
    }))
    .await?;
    let (deleted_at, purge_after) = outcome?;

    Ok(DeleteAssetResultDto {
        success: true,
        id: asset_id,
        deleted_at,
        purge_after,
    })
}

pub async fn list_trash(
    auth: &AuthUser,
    project_id_raw: Option<&str>,
    cursor_raw: Option<&str>,
) -> Result<TrashPageDto, AppError> {
    if !can_view_trash(auth) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let project_filter = parse_project_filter(project_id_raw)?;
    let cursor = decode_trash_cursor(cursor_raw)?;

    let projects = load_projects(workspace_id).await?;
    if let Some(project_id) = project_filter {
        if !projects.contains_key(&project_id) {
            return Err(invalid_input("Invalid project filter."));
        }
        if !auth.can_access_project(project_id) {
            return Err(AppError::Forbidden);
        }
    }

    let rows = db::query!(
        "SELECT id, project_id, owner_id, type AS asset_type, title, slug, revision, deleted_at, deleted_by, purge_after
         FROM assets
         WHERE workspace_id = {workspace_id} AND deleted_at IS NOT NULL
         ORDER BY deleted_at DESC, id DESC"
    )
    .select_as::<TrashedAssetRow>()
    .await
    .map_err(trash_db_error)?;
    let response_counts = load_deleted_response_counts(workspace_id).await?;
    let policy = load_policy(workspace_id).await?;
    let can_purge = is_super_admin(auth);
    let mut features: HashMap<&'static str, bool> = HashMap::new();
    let mut items = Vec::new();

    for row in rows {
        let Some(deleted_at) = row.deleted_at else {
            continue;
        };
        if let Some(project_id) = project_filter
            && row.project_id != Some(project_id)
        {
            continue;
        }
        if !can_manage_asset_owner(auth, row.owner_id) || !can_access_asset_project(auth, row.project_id, row.owner_id)
        {
            continue;
        }
        let feature_enabled = asset_type_feature_enabled(workspace_id, &row.asset_type, &mut features).await?;
        let archived = row
            .project_id
            .and_then(|project_id| projects.get(&project_id))
            .is_some_and(|project| project.is_archived);
        let can_restore = feature_enabled
            && !archived
            && auth.has_permission(PERM_EDIT)
            && content_editor_allowed(auth, row.owner_id);
        let responses = response_counts.get(&row.id).copied().unwrap_or(0);
        items.push(TrashItemDto {
            id: row.id,
            project_id: row.project_id.unwrap_or(Uuid::nil()),
            owner_id: row.owner_id,
            title: row.title,
            asset_type: row.asset_type,
            slug: row.slug,
            revision: row.revision,
            deleted_at,
            deleted_by: row.deleted_by,
            purge_after: row.purge_after,
            responses,
            attachments: 0,
            can_restore,
            can_purge,
        });
    }

    if let Some(cursor) = cursor {
        items.retain(|item| (item.deleted_at, item.id) < (cursor.at, cursor.id));
    }
    items.sort_by_key(|left| std::cmp::Reverse((left.deleted_at, left.id)));
    let has_more = items.len() > TRASH_PAGE_SIZE;
    let next_cursor = if has_more {
        items
            .get(TRASH_PAGE_SIZE - 1)
            .and_then(|boundary| encode_trash_cursor(boundary.deleted_at, boundary.id))
    } else {
        None
    };
    if has_more {
        items.truncate(TRASH_PAGE_SIZE);
    }

    Ok(TrashPageDto {
        items,
        next_cursor,
        policy,
        can_manage_policy: can_manage_policy(auth),
    })
}

pub async fn set_trash_policy(auth: &AuthUser, input: TrashPolicyInput) -> Result<TrashPolicyDto, AppError> {
    if !is_super_admin(auth) {
        return Err(AppError::Forbidden);
    }
    if !(MIN_RETENTION_DAYS..=MAX_RETENTION_DAYS).contains(&input.retention_days) {
        return Err(invalid_input("retention_days must be between 7 and 365."));
    }
    if input.auto_purge && !input.acknowledge_permanent_deletion {
        return Err(invalid_input(
            "acknowledge_permanent_deletion must be true when auto purge is enabled.",
        ));
    }
    let retention_days =
        i32::try_from(input.retention_days).map_err(|_| invalid_input("retention_days must be between 7 and 365."))?;
    let auto_purge = input.auto_purge;
    let workspace_id = auth.workspace_id;
    let actor_id = auth.id;
    let updated_at = laravel::now().timestamp();
    let purge_after: Option<Timestamp> = if auto_purge {
        Some(purge_deadline(retention_days))
    } else {
        None
    };

    let outcome: Result<(), AppError> = db_result(db::transaction(async |_| {
        db::query!(
            "INSERT INTO trash_policies (workspace_id, auto_purge, retention_days, updated_at, updated_by)
             VALUES ({workspace_id}, {auto_purge}, {retention_days}, {updated_at}, {actor_id})
             ON CONFLICT (workspace_id) DO UPDATE
             SET auto_purge = EXCLUDED.auto_purge,
                 retention_days = EXCLUDED.retention_days,
                 updated_at = EXCLUDED.updated_at,
                 updated_by = EXCLUDED.updated_by"
        )
        .insert()
        .await?;
        db::query!(
            "UPDATE assets SET purge_after = {purge_after}
             WHERE workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
        )
        .update()
        .await?;
        db::query!(
            "UPDATE datasets SET purge_after = {purge_after}
             WHERE workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
        )
        .update()
        .await?;
        let workspace_text = workspace_id.to_string();
        if let Err(error) = audit::record_for(
            auth,
            "trash_policy_updated",
            "trash_policy",
            &workspace_text,
            json!({ "auto_purge": auto_purge, "retention_days": retention_days }),
        )
        .await
        {
            tracing::warn!(%error, "trash policy audit record failed");
        }
        Ok(Ok(()))
    }))
    .await?;
    outcome?;

    Ok(TrashPolicyDto {
        auto_purge,
        retention_days,
        updated_at: Some(updated_at),
    })
}

pub async fn trash_action(
    auth: &AuthUser,
    asset_id: Uuid,
    action: &str,
    input: TrashActionInput,
) -> Result<TrashActionDto, AppError> {
    let action = action.trim().to_ascii_lowercase();
    if !matches!(action.as_str(), "restore" | "purge") {
        return Err(invalid_input("Invalid trash action."));
    }
    let expected = input
        .expected_revision
        .filter(|value| *value >= 1)
        .ok_or_else(|| invalid_input("expected_revision is required."))?;
    let expected_revision = i32::try_from(expected).map_err(|_| AppError::RevisionConflict)?;
    let workspace_id = auth.workspace_id;
    let actor_id = auth.id;
    let target_id = asset_id.to_string();

    if action == "purge" {
        if !is_super_admin(auth) {
            return Err(AppError::Forbidden);
        }
        if input.acknowledge_permanent_deletion != Some(true) {
            return Err(invalid_input("Permanent deletion must be acknowledged."));
        }
        if input.confirmation_phrase.as_deref() != Some(TRASH_PURGE_PHRASE) {
            return Err(invalid_input("Confirmation phrase must match DELETE PERMANENTLY."));
        }
        let row: Option<AssetBasicsRow> = db::query!(
            "SELECT project_id, owner_id, type AS asset_type, title, slug, revision
             FROM assets
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
        )
        .select_one_as::<AssetBasicsRow>()
        .await
        .map_err(trash_db_error)?;
        let Some(row) = row else {
            if purge_audit_exists(workspace_id, asset_id, &["asset_purged"]).await? {
                return Ok(TrashActionDto { success: true });
            }
            return Err(AppError::AssetNotFound);
        };
        if row.revision != expected_revision {
            return Err(AppError::RevisionConflict);
        }
        let outcome: Result<(), AppError> = db_result(db::transaction(async |_| {
            let deleted = db::query!(
                "DELETE FROM assets
                 WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL
                   AND revision = {expected_revision}"
            )
            .delete()
            .await?;
            if deleted == 0 {
                return Ok(Err(AppError::RevisionConflict));
            }
            if let Err(error) = audit::record_for(
                auth,
                "asset_purged",
                "asset",
                &target_id,
                json!({
                    "title": &row.title,
                    "type": &row.asset_type,
                    "slug": &row.slug,
                    "project_id": row.project_id,
                }),
            )
            .await
            {
                tracing::warn!(%error, "asset purge audit record failed");
            }
            Ok(Ok(()))
        }))
        .await?;
        outcome?;
        return Ok(TrashActionDto { success: true });
    }

    let row: Option<AssetBasicsRow> = db::query!(
        "SELECT project_id, owner_id, type AS asset_type, title, slug, revision
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
    )
    .select_one_as::<AssetBasicsRow>()
    .await
    .map_err(trash_db_error)?;
    let row = row.ok_or(AppError::AssetNotFound)?;

    if !can_access_asset_project(auth, row.project_id, row.owner_id)
        || !can_manage_asset_owner(auth, row.owner_id)
        || !content_editor_allowed(auth, row.owner_id)
        || !auth.has_permission(PERM_EDIT)
    {
        return Err(AppError::Forbidden);
    }
    if project_archived(workspace_id, row.project_id).await? {
        return Err(AppError::Forbidden);
    }
    let mut features: HashMap<&'static str, bool> = HashMap::new();
    if !asset_type_feature_enabled(workspace_id, &row.asset_type, &mut features).await? {
        return Err(AppError::Forbidden);
    }
    if row.revision != expected_revision {
        return Err(AppError::RevisionConflict);
    }

    let outcome: Result<(), AppError> = db_result(db::transaction(async |_| {
        let updated: Option<i32> = db::query!(
            "UPDATE assets
             SET deleted_at = NULL, deleted_by = NULL, purge_after = NULL, status = 'Inactive',
                 revision = revision + 1, updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL
               AND revision = {expected_revision}
             RETURNING revision"
        )
        .update_returning_as::<i32>()
        .await?;
        if updated.is_none() {
            let still_deleted: Option<Uuid> = db::query!(
                "SELECT id FROM assets
                 WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
            )
            .select_one_as::<Uuid>()
            .await?;
            return Ok(Err(if still_deleted.is_some() {
                AppError::RevisionConflict
            } else {
                AppError::AssetNotFound
            }));
        }
        db::query!(
            "UPDATE asset_drafts
             SET revision = revision + 1, updated_by = {actor_id}, updated_at = now()
             WHERE asset_id = {asset_id}"
        )
        .update()
        .await?;
        if let Err(error) = audit::record_for(
            auth,
            "asset_restored",
            "asset",
            &target_id,
            json!({
                "title": &row.title,
                "type": &row.asset_type,
                "slug": &row.slug,
                "project_id": row.project_id,
            }),
        )
        .await
        {
            tracing::warn!(%error, "asset restore audit record failed");
        }
        Ok(Ok(()))
    }))
    .await?;
    outcome?;

    Ok(TrashActionDto { success: true })
}

pub async fn list_recycle_bin(
    auth: &AuthUser,
    module_raw: Option<&str>,
    project_id_raw: Option<&str>,
    cursor_raw: Option<&str>,
) -> Result<RecycleBinPageDto, AppError> {
    if !can_view_recycle_bin(auth) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let module = normalize_module(module_raw)?;
    let project_filter = silent_project_filter(project_id_raw);
    let cursor = decode_governance_cursor(cursor_raw)?;
    let policy = load_policy(workspace_id).await?;
    let can_purge = is_super_admin(auth);
    let mut features: HashMap<&'static str, bool> = HashMap::new();
    let mut entries: Vec<(Timestamp, Uuid, RecycleItemDto)> = Vec::new();

    let include_assets = !matches!(module, Some(RecycleModule::Dataset));
    if include_assets && (auth.has_permission(PERM_DELETE_OTHERS) || auth.has_permission(PERM_DELETE_OWN)) {
        let rows = db::query!(
            "SELECT a.id, a.project_id, a.owner_id, a.type AS asset_type, a.title, a.slug,
                    a.deleted_at, a.deleted_by, a.purge_after,
                    p.name AS project_name, p.color AS project_color, p.is_archived AS project_archived,
                    u.name AS deleted_by_name
             FROM assets a
             LEFT JOIN projects p ON p.id = a.project_id AND p.workspace_id = a.workspace_id
             LEFT JOIN users u ON u.id = a.deleted_by
             WHERE a.workspace_id = {workspace_id} AND a.deleted_at IS NOT NULL
             ORDER BY a.deleted_at DESC, a.id DESC"
        )
        .select_as::<GovernanceAssetRow>()
        .await
        .map_err(trash_db_error)?;
        let response_counts = if rows.is_empty() {
            HashMap::new()
        } else {
            load_deleted_response_counts(workspace_id).await?
        };
        for row in rows {
            let Some(deleted_at) = row.deleted_at else {
                continue;
            };
            if let Some(module) = module {
                let Some(expected_type) = module.asset_type() else {
                    continue;
                };
                if row.asset_type != expected_type {
                    continue;
                }
            }
            if let Some(project_id) = project_filter
                && row.project_id != Some(project_id)
            {
                continue;
            }
            if !can_see_governance_asset(auth, row.owner_id) || !project_accessible(auth, row.project_id) {
                continue;
            }
            let feature_enabled = asset_type_feature_enabled(workspace_id, &row.asset_type, &mut features).await?;
            let archived = row.project_archived == Some(true);
            let can_restore = feature_enabled
                && !archived
                && auth.has_permission(PERM_EDIT)
                && content_editor_allowed(auth, row.owner_id);
            let origin_module = origin_module_for_asset_type(&row.asset_type);
            let responses = response_counts.get(&row.id).copied().unwrap_or(0);
            let attachments = 0_i64;
            let deleted_name = row.deleted_by_name.clone();
            entries.push((
                deleted_at,
                row.id,
                RecycleItemDto {
                    id: row.id.to_string(),
                    origin_module: origin_module.to_owned(),
                    title: row.title,
                    slug: Some(row.slug),
                    project_id: row.project_id,
                    project_name: row.project_name,
                    project_color: row.project_color,
                    deleted_at,
                    deleted_by: row.deleted_by,
                    deleted_name,
                    deleted_by_name: row.deleted_by_name,
                    purge_after: row.purge_after,
                    responses,
                    attachments,
                    child_count: responses + attachments,
                    can_restore,
                    can_purge,
                },
            ));
        }
    }

    let include_datasets = !matches!(
        module,
        Some(RecycleModule::Page) | Some(RecycleModule::Link) | Some(RecycleModule::Microsite)
    );
    if include_datasets && auth.has_permission(PERM_MASTER) {
        let rows = db::query!(
            "SELECT d.id, d.project_id, d.title, d.deleted_at, d.deleted_by, d.purge_after,
                    p.name AS project_name, p.color AS project_color, p.is_archived AS project_archived,
                    u.name AS deleted_by_name
             FROM datasets d
             LEFT JOIN projects p ON p.id = d.project_id AND p.workspace_id = d.workspace_id
             LEFT JOIN users u ON u.id = d.deleted_by
             WHERE d.workspace_id = {workspace_id} AND d.deleted_at IS NOT NULL
             ORDER BY d.deleted_at DESC, d.id DESC"
        )
        .select_as::<GovernanceDatasetRow>()
        .await
        .map_err(trash_db_error)?;
        for row in rows {
            let Some(deleted_at) = row.deleted_at else {
                continue;
            };
            if let Some(project_id) = project_filter
                && row.project_id != project_id
            {
                continue;
            }
            if !project_accessible(auth, Some(row.project_id)) {
                continue;
            }
            let archived = row.project_archived == Some(true);
            let can_restore = !archived;
            let deleted_name = row.deleted_by_name.clone();
            entries.push((
                deleted_at,
                row.id,
                RecycleItemDto {
                    id: row.id.to_string(),
                    origin_module: "masters".to_owned(),
                    title: row.title,
                    slug: None,
                    project_id: Some(row.project_id),
                    project_name: row.project_name,
                    project_color: row.project_color,
                    deleted_at,
                    deleted_by: row.deleted_by,
                    deleted_name,
                    deleted_by_name: row.deleted_by_name,
                    purge_after: row.purge_after,
                    responses: 0,
                    attachments: 0,
                    child_count: 0,
                    can_restore,
                    can_purge,
                },
            ));
        }
    }

    entries.sort_by_key(|left| std::cmp::Reverse((left.0, left.1)));
    let total_count = i64::try_from(entries.len()).unwrap_or(i64::MAX);
    if let Some(cursor) = cursor {
        entries.retain(|(deleted_at, id, _)| (*deleted_at, *id) < (cursor.at, cursor.id));
    }
    let has_more = entries.len() > RECYCLE_BIN_PAGE_SIZE;
    let next_cursor = if has_more {
        entries
            .get(RECYCLE_BIN_PAGE_SIZE - 1)
            .map(|(deleted_at, id, _)| encode_governance_cursor(*deleted_at, *id))
    } else {
        None
    };
    let items = entries
        .into_iter()
        .take(RECYCLE_BIN_PAGE_SIZE)
        .map(|(_, _, item)| item)
        .collect();

    Ok(RecycleBinPageDto {
        items,
        next_cursor,
        policy,
        can_manage_policy: can_manage_policy(auth),
        total_count,
    })
}

pub async fn governance_restore(auth: &AuthUser, module_raw: &str, id: Uuid) -> Result<RecycleActionDto, AppError> {
    let module = require_module(module_raw)?;
    match module {
        RecycleModule::Dataset => restore_governance_dataset(auth, id).await,
        _ => restore_governance_asset(auth, module, id).await,
    }
}

async fn restore_governance_dataset(auth: &AuthUser, dataset_id: Uuid) -> Result<RecycleActionDto, AppError> {
    if !auth.has_permission(PERM_MASTER) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let row: Option<DatasetActionRow> = db::query!(
        "SELECT d.project_id, d.title, p.is_archived AS project_archived
         FROM datasets d
         LEFT JOIN projects p ON p.id = d.project_id AND p.workspace_id = d.workspace_id
         WHERE d.id = {dataset_id} AND d.workspace_id = {workspace_id} AND d.deleted_at IS NOT NULL"
    )
    .select_one_as::<DatasetActionRow>()
    .await
    .map_err(trash_db_error)?;
    let row = row.ok_or(AppError::DatasetNotFound)?;
    if !project_accessible(auth, Some(row.project_id)) || row.project_archived == Some(true) {
        return Err(AppError::Forbidden);
    }

    let target_id = dataset_id.to_string();
    let outcome: Result<(), AppError> = db_result(db::transaction(async |_| {
        let updated = db::query!(
            "UPDATE datasets
             SET deleted_at = NULL, deleted_by = NULL, purge_after = NULL, archived = false, updated_at = now()
             WHERE id = {dataset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
        )
        .update()
        .await?;
        if updated == 0 {
            return Ok(Err(AppError::DatasetNotFound));
        }
        if let Err(error) = audit::record_for(
            auth,
            "recycle_item_restored",
            "dataset",
            &target_id,
            json!({ "module": "masters", "title": &row.title, "project_id": row.project_id }),
        )
        .await
        {
            tracing::warn!(%error, "governance dataset restore audit record failed");
        }
        Ok(Ok(()))
    }))
    .await?;
    outcome?;

    Ok(RecycleActionDto {
        success: true,
        message: RESTORE_MESSAGE.to_owned(),
    })
}

async fn restore_governance_asset(
    auth: &AuthUser,
    module: RecycleModule,
    asset_id: Uuid,
) -> Result<RecycleActionDto, AppError> {
    let workspace_id = auth.workspace_id;
    let row: Option<GovernanceAssetActionRow> = db::query!(
        "SELECT a.project_id, a.owner_id, a.type AS asset_type, a.title, a.slug,
                p.is_archived AS project_archived
         FROM assets a
         LEFT JOIN projects p ON p.id = a.project_id AND p.workspace_id = a.workspace_id
         WHERE a.id = {asset_id} AND a.workspace_id = {workspace_id} AND a.deleted_at IS NOT NULL"
    )
    .select_one_as::<GovernanceAssetActionRow>()
    .await
    .map_err(trash_db_error)?;
    let row = row.ok_or(AppError::AssetNotFound)?;
    let expected_type = module.asset_type().ok_or_else(|| invalid_input("Invalid module."))?;
    if row.asset_type != expected_type {
        return Err(AppError::AssetNotFound);
    }
    if !project_accessible(auth, row.project_id)
        || row.project_archived == Some(true)
        || !can_manage_asset_owner(auth, row.owner_id)
        || !content_editor_allowed(auth, row.owner_id)
        || !auth.has_permission(PERM_EDIT)
    {
        return Err(AppError::Forbidden);
    }
    let mut features: HashMap<&'static str, bool> = HashMap::new();
    if !asset_type_feature_enabled(workspace_id, &row.asset_type, &mut features).await? {
        return Err(AppError::Forbidden);
    }

    let actor_id = auth.id;
    let target_id = asset_id.to_string();
    let module_name = module.origin_module();
    let outcome: Result<(), AppError> = db_result(db::transaction(async |_| {
        let updated: Option<i32> = db::query!(
            "UPDATE assets
             SET deleted_at = NULL, deleted_by = NULL, purge_after = NULL, status = 'Inactive',
                 revision = revision + 1, updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL
             RETURNING revision"
        )
        .update_returning_as::<i32>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::AssetNotFound));
        }
        db::query!(
            "UPDATE asset_drafts
             SET revision = revision + 1, updated_by = {actor_id}, updated_at = now()
             WHERE asset_id = {asset_id}"
        )
        .update()
        .await?;
        if let Err(error) = audit::record_for(
            auth,
            "recycle_item_restored",
            "asset",
            &target_id,
            json!({
                "module": module_name,
                "title": &row.title,
                "type": &row.asset_type,
                "slug": &row.slug,
            }),
        )
        .await
        {
            tracing::warn!(%error, "governance asset restore audit record failed");
        }
        Ok(Ok(()))
    }))
    .await?;
    outcome?;

    Ok(RecycleActionDto {
        success: true,
        message: RESTORE_MESSAGE.to_owned(),
    })
}

pub async fn governance_purge(
    auth: &AuthUser,
    module_raw: &str,
    id: Uuid,
    confirmation_phrase: &str,
) -> Result<RecycleActionDto, AppError> {
    if !is_super_admin(auth) {
        return Err(AppError::Forbidden);
    }
    let module = require_module(module_raw)?;
    if confirmation_phrase.trim() != GOVERNANCE_PURGE_PHRASE {
        return Err(AppError::PhraseMismatch);
    }
    let workspace_id = auth.workspace_id;
    let target_id = id.to_string();

    match module {
        RecycleModule::Dataset => {
            let row: Option<DatasetPurgeRow> = db::query!(
                "SELECT title, project_id FROM datasets
                 WHERE id = {id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
            )
            .select_one_as::<DatasetPurgeRow>()
            .await
            .map_err(trash_db_error)?;
            let Some(row) = row else {
                if purge_audit_exists(workspace_id, id, &["recycle_item_purged"]).await? {
                    return Ok(RecycleActionDto {
                        success: true,
                        message: PURGE_MESSAGE.to_owned(),
                    });
                }
                return Err(AppError::DatasetNotFound);
            };
            let outcome: Result<(), AppError> = db_result(db::transaction(async |_| {
                let deleted = db::query!(
                    "DELETE FROM datasets
                     WHERE id = {id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
                )
                .delete()
                .await?;
                if deleted == 0 {
                    return Ok(Err(AppError::DatasetNotFound));
                }
                if let Err(error) = audit::record_for(
                    auth,
                    "recycle_item_purged",
                    "dataset",
                    &target_id,
                    json!({
                        "module": "masters",
                        "title": &row.title,
                        "project_id": row.project_id,
                    }),
                )
                .await
                {
                    tracing::warn!(%error, "governance dataset purge audit record failed");
                }
                Ok(Ok(()))
            }))
            .await?;
            outcome?;
            Ok(RecycleActionDto {
                success: true,
                message: PURGE_MESSAGE.to_owned(),
            })
        }
        _ => {
            let row: Option<AssetPurgeRow> = db::query!(
                "SELECT title, type AS asset_type, slug, project_id FROM assets
                 WHERE id = {id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
            )
            .select_one_as::<AssetPurgeRow>()
            .await
            .map_err(trash_db_error)?;
            let Some(row) = row else {
                if purge_audit_exists(workspace_id, id, &["recycle_item_purged", "asset_purged"]).await? {
                    return Ok(RecycleActionDto {
                        success: true,
                        message: PURGE_MESSAGE.to_owned(),
                    });
                }
                return Err(AppError::AssetNotFound);
            };
            let origin_module = origin_module_for_asset_type(&row.asset_type);
            let outcome: Result<(), AppError> = db_result(db::transaction(async |_| {
                let deleted = db::query!(
                    "DELETE FROM assets
                     WHERE id = {id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
                )
                .delete()
                .await?;
                if deleted == 0 {
                    return Ok(Err(AppError::AssetNotFound));
                }
                if let Err(error) = audit::record_for(
                    auth,
                    "recycle_item_purged",
                    "asset",
                    &target_id,
                    json!({
                        "module": origin_module,
                        "title": &row.title,
                        "type": &row.asset_type,
                        "slug": &row.slug,
                        "project_id": row.project_id,
                    }),
                )
                .await
                {
                    tracing::warn!(%error, "governance asset purge audit record failed");
                }
                Ok(Ok(()))
            }))
            .await?;
            outcome?;
            Ok(RecycleActionDto {
                success: true,
                message: PURGE_MESSAGE.to_owned(),
            })
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrashSweepOutcome {
    pub assets: usize,
    pub datasets: usize,
}

async fn workspace_in_maintenance(workspace_id: Uuid) -> Result<bool, AppError> {
    let active: Option<bool> = db::query!(
        "SELECT EXISTS(
            SELECT 1 FROM maintenance_states
            WHERE status = 'active' AND (scope = 'server' OR workspace_id = {workspace_id})
         ) AS active"
    )
    .select_one_as::<bool>()
    .await
    .map_err(trash_db_error)?;
    Ok(active.unwrap_or(false))
}

async fn sweep_due_asset(workspace_id: Uuid, asset_id: Uuid, now_ts: Timestamp) -> Result<bool, AppError> {
    let target_id = asset_id.to_string();
    let outcome: Result<Result<bool, AppError>, laravel::Error> = db::transaction(async |_| {
        let locked: Option<AssetPurgeRow> = db::query!(
            "SELECT title, type AS asset_type, slug, project_id FROM assets
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL
               AND purge_after IS NOT NULL AND purge_after <= {now_ts}
             FOR UPDATE SKIP LOCKED"
        )
        .select_one_as::<AssetPurgeRow>()
        .await?;
        let Some(row) = locked else {
            return Ok(Ok(false));
        };
        let deleted = db::query!(
            "DELETE FROM assets
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
        )
        .delete()
        .await?;
        if deleted == 0 {
            return Ok(Ok(false));
        }
        let origin_module = origin_module_for_asset_type(&row.asset_type);
        if let Err(error) = audit::record_event(
            workspace_id,
            None,
            "asset_purged",
            "asset",
            &target_id,
            json!({
                "module": origin_module,
                "title": &row.title,
                "type": &row.asset_type,
                "slug": &row.slug,
                "project_id": row.project_id,
                "automatic": true,
            }),
        )
        .await
        {
            tracing::warn!(%error, "automatic asset purge audit record failed");
        }
        Ok(Ok(true))
    })
    .await;
    match outcome {
        Ok(Ok(purged)) => Ok(purged),
        Ok(Err(error)) => Err(error),
        Err(error) => {
            tracing::warn!(%error, "automatic asset purge failed");
            Err(trash_db_error(error))
        }
    }
}

async fn sweep_due_dataset(workspace_id: Uuid, dataset_id: Uuid, now_ts: Timestamp) -> Result<bool, AppError> {
    let target_id = dataset_id.to_string();
    let outcome: Result<Result<bool, AppError>, laravel::Error> = db::transaction(async |_| {
        let locked: Option<DatasetPurgeRow> = db::query!(
            "SELECT title, project_id FROM datasets
             WHERE id = {dataset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL
               AND purge_after IS NOT NULL AND purge_after <= {now_ts}
             FOR UPDATE SKIP LOCKED"
        )
        .select_one_as::<DatasetPurgeRow>()
        .await?;
        let Some(row) = locked else {
            return Ok(Ok(false));
        };
        let deleted = db::query!(
            "DELETE FROM datasets
             WHERE id = {dataset_id} AND workspace_id = {workspace_id} AND deleted_at IS NOT NULL"
        )
        .delete()
        .await?;
        if deleted == 0 {
            return Ok(Ok(false));
        }
        if let Err(error) = audit::record_event(
            workspace_id,
            None,
            "recycle_item_purged",
            "dataset",
            &target_id,
            json!({
                "module": "masters",
                "title": &row.title,
                "project_id": row.project_id,
                "automatic": true,
            }),
        )
        .await
        {
            tracing::warn!(%error, "automatic dataset purge audit record failed");
        }
        Ok(Ok(true))
    })
    .await;
    match outcome {
        Ok(Ok(purged)) => Ok(purged),
        Ok(Err(error)) => Err(error),
        Err(error) => {
            tracing::warn!(%error, "automatic dataset purge failed");
            Err(trash_db_error(error))
        }
    }
}

/// Permanently removes trashed assets and datasets whose `purge_after` deadline has passed for
/// workspaces with auto-purge enabled. Active server or workspace maintenance pauses the sweep.
pub async fn sweep_expired_trash() -> Result<TrashSweepOutcome, AppError> {
    const MAX_PASSES: usize = 10;
    let batch: i64 = 100;
    let now_ts = laravel::now().timestamp();
    let workspaces: Vec<Uuid> =
        db::query!("SELECT workspace_id FROM trash_policies WHERE auto_purge = true ORDER BY workspace_id")
            .select_as::<Uuid>()
            .await
            .map_err(trash_db_error)?;
    let mut outcome = TrashSweepOutcome::default();
    for workspace_id in workspaces {
        if workspace_in_maintenance(workspace_id).await? {
            continue;
        }
        for _ in 0..MAX_PASSES {
            let asset_ids: Vec<Uuid> = db::query!(
                "SELECT id FROM assets
                 WHERE workspace_id = {workspace_id} AND deleted_at IS NOT NULL
                   AND purge_after IS NOT NULL AND purge_after <= {now_ts}
                 ORDER BY purge_after ASC, id ASC
                 LIMIT {batch}"
            )
            .select_as::<Uuid>()
            .await
            .map_err(trash_db_error)?;
            let dataset_ids: Vec<Uuid> = db::query!(
                "SELECT id FROM datasets
                 WHERE workspace_id = {workspace_id} AND deleted_at IS NOT NULL
                   AND purge_after IS NOT NULL AND purge_after <= {now_ts}
                 ORDER BY purge_after ASC, id ASC
                 LIMIT {batch}"
            )
            .select_as::<Uuid>()
            .await
            .map_err(trash_db_error)?;
            if asset_ids.is_empty() && dataset_ids.is_empty() {
                break;
            }
            let mut purged_any = false;
            for asset_id in asset_ids {
                if sweep_due_asset(workspace_id, asset_id, now_ts).await? {
                    outcome.assets += 1;
                    purged_any = true;
                }
            }
            for dataset_id in dataset_ids {
                if sweep_due_dataset(workspace_id, dataset_id, now_ts).await? {
                    outcome.datasets += 1;
                    purged_any = true;
                }
            }
            if !purged_any {
                break;
            }
        }
    }
    Ok(outcome)
}

pub async fn accessible_projects(auth: &AuthUser) -> Result<Vec<RecycleProjectDto>, AppError> {
    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT id, name FROM projects
         WHERE workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<ProjectSummaryRow>()
    .await
    .map_err(trash_db_error)?;

    Ok(rows
        .into_iter()
        .filter(|row| auth.can_access_project(row.id))
        .map(|row| RecycleProjectDto {
            id: row.id,
            name: row.name,
        })
        .collect())
}

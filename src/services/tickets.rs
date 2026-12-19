use std::collections::BTreeMap;

use laravel::config;
use laravel::db;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, PERM_SETTINGS};
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
use crate::dto::tickets::{
    PublicTrackRecoveryResponse, RequestTrackingDto, StageTagCatalogDto, StageTagDetailDto, StageTagDto,
    StageTagUpdateRequest, TrackingEventDto, TrackingStageDto,
};
use crate::services::{job_center, message_templates, notifications, pages, ticket_sla, workspace_settings};
use crate::support::AppError;

const STAGE_TAG_COLORS: &[&str] = &["amber", "blue", "emerald", "rose", "slate", "violet"];
const MAX_STAGE_TAGS: usize = 64;
const TRACKING_LIFETIME_DAYS: i64 = 30;
const TRACKING_RATE_LIMIT_PER_MINUTE: u32 = 30;
const RECOVERY_RATE_LIMIT_PER_MINUTE: u32 = 5;
const HMAC_BLOCK_SIZE: usize = 64;

#[derive(db::FromRow)]
struct PageScopeRow {
    project_id: Option<Uuid>,
    asset_type: String,
}

#[derive(db::FromRow)]
struct StageTagRow {
    id: Uuid,
    name: String,
    color: String,
    position: i32,
    active: bool,
    require_note: bool,
    pause_sla: bool,
}

impl StageTagRow {
    fn into_dto(self, in_use: Option<i64>) -> StageTagDto {
        StageTagDto {
            id: self.id,
            name: self.name,
            color: self.color,
            position: self.position,
            active: self.active,
            require_note: self.require_note,
            pause_sla: self.pause_sla,
            in_use,
        }
    }
}

#[derive(db::FromRow)]
struct PublicPageScopeRow {
    asset_id: Uuid,
    workspace_id: Uuid,
    title: String,
    fields_snapshot: String,
    settings_snapshot: String,
}

#[derive(db::FromRow)]
struct RecoverySubmissionRow {
    id: Uuid,
    receipt_number: String,
    tracking_hash: Option<String>,
    tracking_rotated_at: Option<Timestamp>,
    created_at: Timestamp,
    anonymized_at: Option<Timestamp>,
    answers: String,
}

#[derive(db::FromRow)]
struct TrackingSubmissionRow {
    id: Uuid,
    status: String,
    review_stage: String,
    review_reason: String,
    receipt_number: String,
    created_at: Timestamp,
    updated_at: Timestamp,
    tracking_hash: Option<String>,
    tracking_rotated_at: Option<Timestamp>,
    anonymized_at: Option<Timestamp>,
    stage_tag_id: Option<Uuid>,
}

async fn require_feature_or_unavailable(workspace_id: Uuid, key: &str, unavailable: AppError) -> Result<(), AppError> {
    match workspace_settings::is_feature_enabled(workspace_id, key).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(AppError::Forbidden),
        Err(_) => Err(unavailable),
    }
}

async fn ensure_stage_tag_access(auth: &AuthUser, asset_id: Uuid, write: bool) -> Result<Uuid, AppError> {
    if !auth.has_permission(PERM_RESPONSES) || !auth.has_permission(PERM_APPROVE) {
        return Err(AppError::Forbidden);
    }
    if write && !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }
    require_feature_or_unavailable(auth.workspace_id, "pages", AppError::StageTagsUnavailable).await?;
    require_feature_or_unavailable(auth.workspace_id, "approval", AppError::StageTagsUnavailable).await?;

    let workspace_id = auth.workspace_id;
    let row: Option<PageScopeRow> = db::query!(
        "SELECT project_id, type AS asset_type
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<PageScopeRow>()
    .await
    .map_err(|_| AppError::StageTagsUnavailable)?;
    let Some(row) = row else {
        return Err(AppError::AssetNotFound);
    };
    if row.asset_type != "page" {
        return Err(AppError::AssetNotFound);
    }
    if let Some(project_id) = row.project_id
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    Ok(workspace_id)
}

async fn load_catalog(workspace_id: Uuid, asset_id: Uuid) -> Result<StageTagCatalogDto, AppError> {
    let revision: Option<i64> = db::query!("SELECT stage_tags_revision FROM asset_drafts WHERE asset_id = {asset_id}")
        .scalar::<i64>()
        .await
        .map_err(|_| AppError::StageTagsUnavailable)?;
    let rows = db::query!(
        "SELECT id, name, color, position, active, require_note, pause_sla
         FROM stage_tags
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id}
         ORDER BY position ASC, created_at ASC, id ASC"
    )
    .select_as::<StageTagRow>()
    .await
    .map_err(|_| AppError::StageTagsUnavailable)?;

    Ok(StageTagCatalogDto {
        revision: revision.unwrap_or(1),
        tags: rows.into_iter().map(|row| row.into_dto(None)).collect(),
    })
}

pub async fn list_stage_tags(auth: &AuthUser, asset_id: Uuid) -> Result<StageTagCatalogDto, AppError> {
    let workspace_id = ensure_stage_tag_access(auth, asset_id, false).await?;
    load_catalog(workspace_id, asset_id).await
}

async fn in_use_count(workspace_id: Uuid, tag_id: Uuid) -> Result<i64, AppError> {
    db::query!(
        "SELECT count(*) AS count FROM submissions
         WHERE workspace_id = {workspace_id} AND stage_tag_id = {tag_id}"
    )
    .scalar::<i64>()
    .await
    .map_err(|_| AppError::StageTagsUnavailable)
    .map(|value| value.unwrap_or(0))
}

pub async fn get_stage_tag(auth: &AuthUser, asset_id: Uuid, tag_id: Uuid) -> Result<StageTagDetailDto, AppError> {
    let workspace_id = ensure_stage_tag_access(auth, asset_id, false).await?;
    let revision: Option<i64> = db::query!("SELECT stage_tags_revision FROM asset_drafts WHERE asset_id = {asset_id}")
        .scalar::<i64>()
        .await
        .map_err(|_| AppError::StageTagsUnavailable)?;
    let row: Option<StageTagRow> = db::query!(
        "SELECT id, name, color, position, active, require_note, pause_sla
         FROM stage_tags
         WHERE id = {tag_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
    )
    .select_one_as::<StageTagRow>()
    .await
    .map_err(|_| AppError::StageTagsUnavailable)?;
    let Some(row) = row else {
        return Err(AppError::StageTagNotFound);
    };
    let used = in_use_count(workspace_id, tag_id).await?;
    Ok(StageTagDetailDto {
        tag: row.into_dto(Some(used)),
        revision: revision.unwrap_or(1),
    })
}

fn normalize_tag_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(AppError::InvalidStageTag);
    }
    Ok(name.to_owned())
}

fn normalize_tag_color(raw: &str) -> Result<String, AppError> {
    let color = raw.trim().to_ascii_lowercase();
    if !STAGE_TAG_COLORS.contains(&color.as_str()) {
        return Err(AppError::InvalidStageTag);
    }
    Ok(color)
}

fn ensure_unique_name(tags: &[StageTagRow], name: &str, exclude: Option<Uuid>) -> Result<(), AppError> {
    let folded = name.to_lowercase();
    if tags
        .iter()
        .any(|tag| Some(tag.id) != exclude && tag.name.trim().to_lowercase() == folded)
    {
        return Err(AppError::TagNameInUse);
    }
    Ok(())
}

async fn persist_order_and_revision(
    tags: &mut [StageTagRow],
    workspace_id: Uuid,
    asset_id: Uuid,
    next_revision: i64,
) -> Result<(), AppError> {
    for (index, tag) in tags.iter_mut().enumerate() {
        let position = i32::try_from(index + 1).unwrap_or(i32::MAX);
        tag.position = position;
        let tag_id = tag.id;
        db::query!("UPDATE stage_tags SET position = {position} WHERE id = {tag_id}")
            .update()
            .await
            .map_err(|_| AppError::StageTagsUnavailable)?;
    }
    db::query!(
        "UPDATE asset_drafts SET stage_tags_revision = {next_revision}
         WHERE asset_id = {asset_id} AND stage_tags_revision >= 0"
    )
    .update()
    .await
    .map_err(|_| AppError::StageTagsUnavailable)?;
    let _ = workspace_id;
    Ok(())
}

async fn lock_revision(asset_id: Uuid) -> Result<Option<i64>, AppError> {
    let revision: Option<i64> =
        db::query!("SELECT stage_tags_revision FROM asset_drafts WHERE asset_id = {asset_id} FOR UPDATE")
            .scalar::<i64>()
            .await
            .map_err(|_| AppError::StageTagsUnavailable)?;
    Ok(revision)
}

async fn load_tags_for_update(workspace_id: Uuid, asset_id: Uuid) -> Result<Vec<StageTagRow>, AppError> {
    db::query!(
        "SELECT id, name, color, position, active, require_note, pause_sla
         FROM stage_tags
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id}
         ORDER BY position ASC, created_at ASC, id ASC"
    )
    .select_as::<StageTagRow>()
    .await
    .map_err(|_| AppError::StageTagsUnavailable)
}

pub async fn create_stage_tag(
    auth: &AuthUser,
    asset_id: Uuid,
    input: StageTagUpdateRequest,
) -> Result<StageTagCatalogDto, AppError> {
    let workspace_id = ensure_stage_tag_access(auth, asset_id, true).await?;
    let expected_revision = input
        .expected_revision
        .filter(|value| *value >= 1)
        .ok_or(AppError::StageTagBadRequest)?;
    let name = normalize_tag_name(input.name.as_deref().unwrap_or_default())?;
    let color = match input.color.as_deref() {
        Some(raw) if !raw.trim().is_empty() => normalize_tag_color(raw)?,
        Some(_) => return Err(AppError::InvalidStageTag),
        None => "slate".to_owned(),
    };

    let outcome: Result<Result<StageTagCatalogDto, AppError>, laravel::Error> = db::transaction(async |_| {
        let revision = match lock_revision(asset_id).await {
            Ok(Some(revision)) => revision,
            Ok(None) => return Ok(Err(AppError::StageTagsUnavailable)),
            Err(error) => return Ok(Err(error)),
        };
        if revision != expected_revision {
            return Ok(Err(AppError::StageTagConflict));
        }
        let mut tags = match load_tags_for_update(workspace_id, asset_id).await {
            Ok(tags) => tags,
            Err(error) => return Ok(Err(error)),
        };
        let new_count = tags.len() + 1;
        if tags.len() >= MAX_STAGE_TAGS || new_count > MAX_STAGE_TAGS {
            return Ok(Err(AppError::InvalidStageTag));
        }
        if let Err(error) = ensure_unique_name(&tags, &name, None) {
            return Ok(Err(error));
        }
        let position = input.position.unwrap_or(new_count as i32);
        if position < 1 || position > new_count as i32 {
            return Ok(Err(AppError::InvalidStageTag));
        }
        let tag_id = laravel::str::uuid7();
        let active = input.active.unwrap_or(true);
        let require_note = input.require_note.unwrap_or(false);
        let pause_sla = input.pause_sla.unwrap_or(false);
        if db::query!(
            "INSERT INTO stage_tags
             (id, workspace_id, asset_id, name, color, position, active, require_note, pause_sla, created_at, updated_at)
             VALUES ({tag_id}, {workspace_id}, {asset_id}, {name}, {color}, {position}, {active}, {require_note},
                     {pause_sla}, now(), now())"
        )
        .insert()
        .await
        .is_err()
        {
            return Ok(Err(AppError::StageTagsUnavailable));
        }
        let inserted = StageTagRow {
            id: tag_id,
            name,
            color,
            position,
            active,
            require_note,
            pause_sla,
        };
        tags.insert((position - 1) as usize, inserted);
        if persist_order_and_revision(&mut tags, workspace_id, asset_id, revision + 1)
            .await
            .is_err()
        {
            return Ok(Err(AppError::StageTagsUnavailable));
        }
        Ok(Ok(StageTagCatalogDto {
            revision: revision + 1,
            tags: tags.into_iter().map(|row| row.into_dto(None)).collect(),
        }))
    })
    .await;
    outcome.map_err(|_| AppError::StageTagsUnavailable)?
}

pub async fn update_stage_tag(
    auth: &AuthUser,
    asset_id: Uuid,
    tag_id: Uuid,
    input: StageTagUpdateRequest,
) -> Result<StageTagCatalogDto, AppError> {
    let workspace_id = ensure_stage_tag_access(auth, asset_id, true).await?;
    let expected_revision = input
        .expected_revision
        .filter(|value| *value >= 1)
        .ok_or(AppError::StageTagBadRequest)?;

    let outcome: Result<Result<StageTagCatalogDto, AppError>, laravel::Error> = db::transaction(async |_| {
        let revision = match lock_revision(asset_id).await {
            Ok(Some(revision)) => revision,
            Ok(None) => return Ok(Err(AppError::StageTagsUnavailable)),
            Err(error) => return Ok(Err(error)),
        };
        if revision != expected_revision {
            return Ok(Err(AppError::StageTagConflict));
        }
        let mut tags = match load_tags_for_update(workspace_id, asset_id).await {
            Ok(tags) => tags,
            Err(error) => return Ok(Err(error)),
        };
        let Some(index) = tags.iter().position(|tag| tag.id == tag_id) else {
            return Ok(Err(AppError::StageTagNotFound));
        };

        if let Some(raw) = input.name.as_deref() {
            let name = match normalize_tag_name(raw) {
                Ok(name) => name,
                Err(error) => return Ok(Err(error)),
            };
            if let Err(error) = ensure_unique_name(&tags, &name, Some(tag_id)) {
                return Ok(Err(error));
            }
            tags[index].name = name;
        }
        if let Some(raw) = input.color.as_deref() {
            let color = match normalize_tag_color(raw) {
                Ok(color) => color,
                Err(error) => return Ok(Err(error)),
            };
            tags[index].color = color;
        }
        if let Some(active) = input.active {
            tags[index].active = active;
        }
        if let Some(require_note) = input.require_note {
            tags[index].require_note = require_note;
        }
        if let Some(pause_sla) = input.pause_sla {
            tags[index].pause_sla = pause_sla;
        }
        if let Some(position) = input.position {
            if position < 1 || position > tags.len() as i32 {
                return Ok(Err(AppError::InvalidStageTag));
            }
            let moved = tags.remove(index);
            tags.insert((position - 1) as usize, moved);
        }

        let target = &tags[tags.iter().position(|tag| tag.id == tag_id).unwrap_or(index)];
        let (name, color, active, require_note, pause_sla) = (
            target.name.clone(),
            target.color.clone(),
            target.active,
            target.require_note,
            target.pause_sla,
        );
        if db::query!(
            "UPDATE stage_tags
             SET name = {name}, color = {color}, active = {active}, require_note = {require_note},
                 pause_sla = {pause_sla}, updated_at = now()
             WHERE id = {tag_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
        )
        .update()
        .await
        .is_err()
        {
            return Ok(Err(AppError::StageTagsUnavailable));
        }
        if persist_order_and_revision(&mut tags, workspace_id, asset_id, revision + 1)
            .await
            .is_err()
        {
            return Ok(Err(AppError::StageTagsUnavailable));
        }
        Ok(Ok(StageTagCatalogDto {
            revision: revision + 1,
            tags: tags.into_iter().map(|row| row.into_dto(None)).collect(),
        }))
    })
    .await;
    let catalog = outcome.map_err(|_| AppError::StageTagsUnavailable)??;
    if let Ok(submission_ids) = db::query!(
        "SELECT id FROM submissions
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND stage_tag_id = {tag_id}"
    )
    .select_as::<Uuid>()
    .await
    {
        for submission_id in submission_ids {
            ticket_sla::sync_ticket_sla_state(workspace_id, asset_id, submission_id).await;
        }
    }
    Ok(catalog)
}

pub async fn delete_stage_tag(
    auth: &AuthUser,
    asset_id: Uuid,
    tag_id: Uuid,
    input: StageTagUpdateRequest,
) -> Result<StageTagCatalogDto, AppError> {
    let workspace_id = ensure_stage_tag_access(auth, asset_id, true).await?;
    let expected_revision = input
        .expected_revision
        .filter(|value| *value >= 1)
        .ok_or(AppError::StageTagBadRequest)?;

    let outcome: Result<Result<StageTagCatalogDto, AppError>, laravel::Error> = db::transaction(async |_| {
        let revision = match lock_revision(asset_id).await {
            Ok(Some(revision)) => revision,
            Ok(None) => return Ok(Err(AppError::StageTagsUnavailable)),
            Err(error) => return Ok(Err(error)),
        };
        if revision != expected_revision {
            return Ok(Err(AppError::StageTagConflict));
        }
        let mut tags = match load_tags_for_update(workspace_id, asset_id).await {
            Ok(tags) => tags,
            Err(error) => return Ok(Err(error)),
        };
        let Some(index) = tags.iter().position(|tag| tag.id == tag_id) else {
            return Ok(Err(AppError::StageTagNotFound));
        };
        let used = match in_use_count(workspace_id, tag_id).await {
            Ok(count) => count,
            Err(error) => return Ok(Err(error)),
        };
        if used > 0 {
            return Ok(Err(AppError::TagInUse));
        }
        if db::query!(
            "DELETE FROM stage_tags WHERE id = {tag_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
        )
        .delete()
        .await
        .is_err()
        {
            return Ok(Err(AppError::StageTagsUnavailable));
        }
        tags.remove(index);
        if persist_order_and_revision(&mut tags, workspace_id, asset_id, revision + 1)
            .await
            .is_err()
        {
            return Ok(Err(AppError::StageTagsUnavailable));
        }
        Ok(Ok(StageTagCatalogDto {
            revision: revision + 1,
            tags: tags.into_iter().map(|row| row.into_dto(None)).collect(),
        }))
    })
    .await;
    outcome.map_err(|_| AppError::StageTagsUnavailable)?
}

fn signing_key() -> Result<Vec<u8>, AppError> {
    let key = config().app.key.clone().unwrap_or_default();
    let bytes = key.trim().as_bytes().to_vec();
    if bytes.len() < 32 {
        return Err(AppError::TrackingUnavailable);
    }
    Ok(bytes)
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut block = [0u8; HMAC_BLOCK_SIZE];
    if key.len() > HMAC_BLOCK_SIZE {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; HMAC_BLOCK_SIZE];
    let mut outer_pad = [0x5cu8; HMAC_BLOCK_SIZE];
    for index in 0..HMAC_BLOCK_SIZE {
        inner_pad[index] ^= block[index];
        outer_pad[index] ^= block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(data);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

pub fn hash_tracking_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn tracking_payload(workspace_id: Uuid, asset_id: Uuid, submission_id: Uuid, rotated_at: Option<Timestamp>) -> String {
    let base = format!("nuralink-request-tracking:v1:{workspace_id}:{asset_id}:{submission_id}");
    match rotated_at {
        Some(at) => format!("{base}:{}", at.format("%Y-%m-%dT%H:%M:%SZ")),
        None => base,
    }
}

pub fn request_tracking_token_with_rotation(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    receipt_number: &str,
    rotated_at: Option<Timestamp>,
) -> Result<String, AppError> {
    let key = signing_key()?;
    let payload = tracking_payload(workspace_id, asset_id, submission_id, rotated_at);
    let signature = job_center::base64_url_encode(&hmac_sha256(&key, payload.as_bytes()));
    Ok(format!("tr_{receipt_number}.{signature}"))
}

pub fn request_tracking_token(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    receipt_number: &str,
) -> Result<String, AppError> {
    request_tracking_token_with_rotation(workspace_id, asset_id, submission_id, receipt_number, None)
}

async fn enforce_tracking_limit(key: &str, limit: Limit) -> Result<(), AppError> {
    match rate_limit::attempt(key, limit).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(_) => Err(AppError::RateLimitUnavailable),
    }
}

async fn find_public_page_scope(slug: &str) -> Result<Option<PublicPageScopeRow>, AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Ok(None);
    }
    let row: Option<PublicPageScopeRow> = db::query!(
        "SELECT v.asset_id, a.workspace_id, v.title, v.fields_snapshot::text AS fields_snapshot,
                v.settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND a.deleted_at IS NULL AND a.type = 'page'
           AND a.status = 'Published'
         ORDER BY v.published_at DESC, v.id DESC
         LIMIT 1"
    )
    .select_one_as::<PublicPageScopeRow>()
    .await
    .map_err(|_| AppError::TrackingUnavailable)?;
    if let Some(row) = row.as_ref() {
        match workspace_settings::is_feature_enabled(row.workspace_id, "pages").await {
            Ok(true) => {}
            Ok(false) => return Ok(None),
            Err(_) => return Err(AppError::TrackingUnavailable),
        }
    }
    Ok(row)
}

fn tracking_stages(tags: &[StageTagRow], current_tag_id: Option<Uuid>, rejected: bool) -> Vec<TrackingStageDto> {
    let mut stages = vec![TrackingStageDto {
        name: "Request received".to_owned(),
        color: None,
        state: "done".to_owned(),
    }];
    let current_index = current_tag_id.and_then(|id| tags.iter().position(|tag| tag.id == id));

    for (index, tag) in tags.iter().enumerate() {
        let state = if rejected {
            if current_index.is_some_and(|current| index <= current) {
                "done"
            } else {
                "stopped"
            }
        } else if let Some(current) = current_index {
            if index < current {
                "done"
            } else if index == current {
                "current"
            } else {
                "upcoming"
            }
        } else {
            "upcoming"
        };
        stages.push(TrackingStageDto {
            name: tag.name.clone(),
            color: Some(tag.color.clone()),
            state: state.to_owned(),
        });
    }

    stages
}

pub async fn track_request(slug: &str, token: &str, client_ip: &str) -> Result<RequestTrackingDto, AppError> {
    enforce_tracking_limit(
        &format!("request-track:{client_ip}"),
        Limit::per_minute(TRACKING_RATE_LIMIT_PER_MINUTE),
    )
    .await?;

    let token = token.trim();
    let Some(rest) = token.strip_prefix("tr_") else {
        return Err(AppError::TrackingNotFound);
    };
    let Some((reference, signature)) = rest.split_once('.') else {
        return Err(AppError::TrackingNotFound);
    };
    if reference.is_empty()
        || reference.len() > 100
        || signature.len() != 43
        || !signature
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(AppError::TrackingNotFound);
    }

    let Some(page) = find_public_page_scope(slug).await? else {
        return Err(AppError::TrackingNotFound);
    };
    let asset_id = page.asset_id;
    let workspace_id = page.workspace_id;
    let row: Option<TrackingSubmissionRow> = db::query!(
        "SELECT id, status, review_stage, review_reason, receipt_number,
                created_at, updated_at, tracking_hash, tracking_rotated_at, anonymized_at, stage_tag_id
         FROM submissions
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND lower(receipt_number) = lower({reference})
         LIMIT 1"
    )
    .select_one_as::<TrackingSubmissionRow>()
    .await
    .map_err(|_| AppError::TrackingUnavailable)?;
    let Some(row) = row else {
        return Err(AppError::TrackingNotFound);
    };
    if row.anonymized_at.is_some() {
        return Err(AppError::TrackingNotFound);
    }
    let Some(stored_hash) = row.tracking_hash.as_deref().filter(|hash| !hash.is_empty()) else {
        return Err(AppError::TrackingNotFound);
    };
    let base = row.tracking_rotated_at.unwrap_or(row.created_at);
    let expiry = base.plus(TRACKING_LIFETIME_DAYS.days()).as_second();
    let now = laravel::now().timestamp().as_second();
    if now >= expiry {
        return Err(AppError::TrackingNotFound);
    }
    let expected = request_tracking_token_with_rotation(
        workspace_id,
        asset_id,
        row.id,
        &row.receipt_number,
        row.tracking_rotated_at,
    )?;
    if !constant_time_eq(&expected, token) || hash_tracking_token(token) != stored_hash {
        return Err(AppError::TrackingNotFound);
    }

    let show_stages = serde_json::from_str::<Value>(&page.settings_snapshot)
        .ok()
        .and_then(|value| value.get("show_tracking_stages").and_then(Value::as_bool))
        .unwrap_or(false);
    let tags = if show_stages {
        db::query!(
            "SELECT id, name, color, position, active, require_note, pause_sla
             FROM stage_tags
             WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND active = true
             ORDER BY position ASC, created_at ASC, id ASC"
        )
        .select_as::<StageTagRow>()
        .await
        .map_err(|_| AppError::TrackingUnavailable)?
    } else {
        Vec::new()
    };
    let rejected = row.status == "rejected";
    let stages = if show_stages && !tags.is_empty() {
        tracking_stages(&tags, row.stage_tag_id, rejected)
    } else {
        Vec::new()
    };
    let stage = tags
        .iter()
        .find(|tag| Some(tag.id) == row.stage_tag_id)
        .map(|tag| tag.name.clone());

    let mut events = vec![TrackingEventDto {
        label: "Request received".to_owned(),
        at: row.created_at,
    }];
    if row.updated_at.as_second() > row.created_at.as_second() {
        let label = if row.status == "pending" && row.review_stage != "received" {
            "Review in progress"
        } else {
            "Status updated"
        };
        events.push(TrackingEventDto {
            label: label.to_owned(),
            at: row.updated_at,
        });
    }
    let decision = if matches!(row.status.as_str(), "approved" | "rejected") && !row.review_reason.trim().is_empty() {
        Some(row.review_reason.clone())
    } else {
        None
    };

    Ok(RequestTrackingDto {
        title: page.title,
        reference: row.receipt_number,
        status: pages::status_label(&row.status),
        stage,
        category: pages::status_category(&row.status),
        submitted_at: row.created_at,
        updated_at: row.updated_at,
        decision,
        reply_token: None,
        events,
        messages: Vec::new(),
        stages,
    })
}

pub async fn recover_tracking(
    slug: &str,
    reference: &str,
    contact: &str,
    client_ip: &str,
) -> Result<PublicTrackRecoveryResponse, AppError> {
    enforce_tracking_limit(
        &format!("request-track-recover:{client_ip}"),
        Limit::per_minute(RECOVERY_RATE_LIMIT_PER_MINUTE),
    )
    .await?;
    let Some(page) = find_public_page_scope(slug).await? else {
        return Err(AppError::PageNotFound);
    };
    let reference = reference.trim();
    let contact = contact.trim();
    if reference.is_empty() || reference.len() > 100 || contact.is_empty() || contact.len() > 254 {
        return Err(AppError::InvalidBodyMessage(
            "Enter a reference and original contact".to_owned(),
        ));
    }

    let asset_id = page.asset_id;
    let workspace_id = page.workspace_id;
    let row: Option<RecoverySubmissionRow> = db::query!(
        "SELECT id, receipt_number, tracking_hash, tracking_rotated_at, created_at, anonymized_at,
                answers::text AS answers
         FROM submissions
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND lower(receipt_number) = lower({reference})
         LIMIT 1"
    )
    .select_one_as::<RecoverySubmissionRow>()
    .await
    .map_err(|_| AppError::TrackingUnavailable)?;
    let Some(row) = row else {
        return Ok(PublicTrackRecoveryResponse { accepted: true });
    };
    if row.anonymized_at.is_some() || row.tracking_hash.as_deref().is_none_or(str::is_empty) {
        return Ok(PublicTrackRecoveryResponse { accepted: true });
    }
    let now = laravel::now();
    let now_ts = now.timestamp().as_second();
    let base = row.tracking_rotated_at.unwrap_or(row.created_at);
    if now_ts >= base.plus(TRACKING_LIFETIME_DAYS.days()).as_second() {
        return Ok(PublicTrackRecoveryResponse { accepted: true });
    }
    if let Some(rotated) = row.tracking_rotated_at
        && now_ts - rotated.as_second() < 300
    {
        return Ok(PublicTrackRecoveryResponse { accepted: true });
    }

    let fields: Vec<FieldDto> = serde_json::from_str(&page.fields_snapshot).unwrap_or_default();
    let answers: BTreeMap<String, SubmissionAnswerDto> = serde_json::from_str(&row.answers).unwrap_or_default();
    let mut destination: Option<String> = None;
    for field in &fields {
        if field.field_type != "email" {
            continue;
        }
        let Some(answer) = answers.get(&field.id) else {
            continue;
        };
        let Some(email) = answer.value.as_str().map(str::trim) else {
            continue;
        };
        if email.eq_ignore_ascii_case(contact) && notifications::validate_email(email) {
            destination = Some(email.to_owned());
            break;
        }
    }
    let Some(recipient) = destination else {
        return Ok(PublicTrackRecoveryResponse { accepted: true });
    };

    let rotated_at = now.timestamp();
    let new_token =
        request_tracking_token_with_rotation(workspace_id, asset_id, row.id, &row.receipt_number, Some(rotated_at))?;
    let new_hash = hash_tracking_token(&new_token);
    let app_base = config().app.url.trim().trim_end_matches('/').to_owned();
    let slug_trimmed = slug.trim();
    let link = if app_base.starts_with("http://") || app_base.starts_with("https://") {
        format!("{app_base}/track/{slug_trimmed}/{new_token}")
    } else {
        format!("/track/{slug_trimmed}/{new_token}")
    };
    let body_text = format!(
        "Halo,\n\nBerikut tautan tracking terbaru untuk permintaan {} ({}):\n{}\n\nTautan ini berlaku selama 30 hari sejak dibuat. Jika Anda tidak meminta pemulihan tautan, abaikan email ini.",
        page.title, row.receipt_number, link
    );
    let input = EnqueueEmailInput {
        recipient,
        subject: "Tautan tracking permintaan Anda".to_owned(),
        body_html: message_templates::render_email_html(&body_text),
        body_text: Some(body_text),
        purpose: Some("tracking_recovery".to_owned()),
    };
    let submission_id = row.id;
    let transaction: laravel::Result<()> = db::transaction(async |_| {
        db::query!(
            "UPDATE submissions
             SET tracking_hash = {new_hash}, tracking_rotated_at = {rotated_at}
             WHERE id = {submission_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
        )
        .update()
        .await?;
        notifications::enqueue_for_workspace(workspace_id, None, input).await?;
        Ok(())
    })
    .await;
    if let Err(error) = transaction {
        tracing::warn!(%error, "tracking recovery rotation failed");
    }
    Ok(PublicTrackRecoveryResponse { accepted: true })
}

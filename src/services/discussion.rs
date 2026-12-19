use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};

use laravel::db;
use laravel::http::UploadedFile;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, PERM_SENSITIVE};
use crate::dto::discussion::{
    DiscussionActionRequest, DiscussionActionResultDto, DiscussionAttachmentDto, DiscussionCapabilitiesDto,
    DiscussionMentionDto, DiscussionMessageDto, DiscussionThreadDto, MarkReadResponseDto, WhatsAppIntentRequest,
    WhatsAppIntentResponseDto,
};
use crate::dto::message_templates::TemplateDto;
use crate::dto::notifications::EnqueueEmailInput;
use crate::services::pages::StoredPageSettings;
use crate::services::{audit, clarifications, message_templates, notifications, workspace_settings};
use crate::support::AppError;

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 100;
const MAX_BODY_BYTES: usize = 5000;
const MAX_ACTION_ID_BYTES: usize = 100;
const MAX_MENTIONS: usize = 20;
const MAX_WHATSAPP_MESSAGE_BYTES: usize = 5000;
const MAX_TARGET_BYTES: usize = 200;
const MAX_NOTIFY_RECIPIENTS: usize = 50;
pub(crate) const MAX_ATTACHMENTS_PER_MESSAGE: usize = 5;
const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
const ORPHAN_ATTACHMENT_AGE_SECONDS: i64 = 24 * 60 * 60;
pub const DISCUSSION_ATTACHMENT_REQUEST_LIMIT_BYTES: usize = MAX_ATTACHMENT_BYTES + 512 * 1024;
const DISCUSSION_STORAGE_ROOT: &str = "uploads";
const DISCUSSION_SUBDIR: &str = "discussion";
const DISCUSSION_TEMPLATE_GROUPS: &[&str] = &["discussion_reply", "officer_whatsapp", "respondent_whatsapp"];

#[derive(db::FromRow, Clone)]
pub struct DiscussionFileRow {
    pub id: Uuid,
    pub original_filename: String,
    pub file_size: i64,
    pub mime_type: String,
    storage_path: String,
}

#[derive(db::FromRow)]
struct PendingAttachmentRow {
    id: Uuid,
    original_filename: String,
    file_size: i64,
    mime_type: String,
}

#[derive(Debug, Clone)]
pub(crate) struct AssetScope {
    pub(crate) project_id: Option<Uuid>,
    pub(crate) title: String,
}

#[derive(db::FromRow)]
struct AssetRow {
    project_id: Option<Uuid>,
    title: String,
}

#[derive(db::FromRow)]
struct SubmissionScopeRow {
    status: String,
    receipt_number: String,
    assigned_officer_id: Option<String>,
    assigned_officer_name: Option<String>,
    assigned_officer_email: Option<String>,
}

#[derive(db::FromRow)]
struct DraftSettingsRow {
    settings: String,
}

#[derive(db::FromRow)]
pub(crate) struct UserRow {
    pub(crate) name: String,
    pub(crate) email: String,
}

#[derive(db::FromRow, Clone)]
struct MessageRow {
    id: Uuid,
    submission_id: Uuid,
    author_name: String,
    role_label: String,
    kind: String,
    body: String,
    mentions: String,
    metadata: String,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct MemberCandidateRow {
    id: Uuid,
    name: String,
}

struct AccessScope {
    workspace_id: Uuid,
    asset_id: Uuid,
    asset: AssetScope,
    submission: SubmissionScopeRow,
    settings: StoredPageSettings,
    viewer_id: Uuid,
    capabilities: DiscussionCapabilitiesDto,
}

pub(crate) fn non_empty_option(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

async fn require_pages_feature(workspace_id: Uuid) -> Result<(), AppError> {
    workspace_settings::require_feature(workspace_id, "pages").await
}

pub(crate) async fn load_settings(asset_id: Uuid) -> Result<StoredPageSettings, AppError> {
    let row: Option<DraftSettingsRow> =
        db::query!("SELECT settings::text AS settings FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<DraftSettingsRow>()
            .await
            .map_err(|_| AppError::DiscussionUnavailable)?;
    let Some(row) = row else {
        return Ok(StoredPageSettings::default());
    };
    serde_json::from_str::<StoredPageSettings>(&row.settings).map_err(|_| AppError::DiscussionUnavailable)
}

pub(crate) async fn load_asset_scope(workspace_id: Uuid, asset_id: Uuid) -> Result<Option<AssetScope>, AppError> {
    let row: Option<AssetRow> = db::query!(
        "SELECT project_id, title
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<AssetRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    Ok(row.map(|row| AssetScope {
        project_id: row.project_id,
        title: row.title,
    }))
}

pub(crate) async fn load_user(auth_id: Uuid) -> Option<UserRow> {
    db::query!("SELECT name, email FROM users WHERE id = {auth_id}")
        .select_one_as::<UserRow>()
        .await
        .ok()
        .flatten()
}

fn is_active_officer_for_viewer(settings: &StoredPageSettings, viewer_id: Uuid, viewer_email: Option<&str>) -> bool {
    let viewer_id = viewer_id.to_string();
    settings.officers.iter().any(|officer| {
        if !officer.active {
            return false;
        }
        if let Some(user_id) = officer
            .user_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            return user_id == viewer_id;
        }
        viewer_email.is_some_and(|email| officer.email.trim().eq_ignore_ascii_case(email))
    })
}

fn can_access_project(auth: &AuthUser, project_id: Option<Uuid>) -> bool {
    match project_id {
        Some(project_id) => auth.can_access_project(project_id),
        None => true,
    }
}

async fn load_scope(auth: &AuthUser, asset_id: Uuid, submission_id: Uuid) -> Result<AccessScope, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let asset = load_asset_scope(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    let submission: Option<SubmissionScopeRow> = db::query!(
        "SELECT status, receipt_number, assigned_officer_id, assigned_officer_name, assigned_officer_email
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {auth.workspace_id}"
    )
    .select_one_as::<SubmissionScopeRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let submission = submission.ok_or(AppError::SubmissionNotFound)?;
    let settings = load_settings(asset_id).await?;
    let viewer = load_user(auth.id).await;
    let viewer_email = viewer.as_ref().map(|row| row.email.as_str());
    let active_officer = is_active_officer_for_viewer(&settings, auth.id, viewer_email);
    let project_access = can_access_project(auth, asset.project_id);
    let can_read = active_officer || (project_access && auth.has_permission(PERM_APPROVE));
    if !can_read {
        return Err(AppError::Forbidden);
    }
    let approval_feature = workspace_settings::is_feature_enabled(auth.workspace_id, "approval")
        .await
        .unwrap_or(false);
    let can_change_status = project_access && auth.has_permission(PERM_APPROVE) && approval_feature;
    Ok(AccessScope {
        workspace_id: auth.workspace_id,
        asset_id,
        asset,
        submission,
        settings,
        viewer_id: auth.id,
        capabilities: DiscussionCapabilitiesDto {
            can_view_answers: true,
            can_read_thread: true,
            can_send_message: true,
            can_change_status,
            can_view_sensitive: auth.has_permission(PERM_SENSITIVE),
        },
    })
}

pub fn parse_limit(raw: Option<&str>) -> i64 {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_LIMIT;
    };
    let Ok(parsed) = value.parse::<i64>() else {
        return DEFAULT_LIMIT;
    };
    if parsed <= 0 {
        DEFAULT_LIMIT
    } else {
        parsed.min(MAX_LIMIT)
    }
}

pub fn parse_cursor(raw: Option<&str>) -> Result<Option<(Timestamp, Uuid)>, AppError> {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let (timestamp_raw, id_raw) = value.split_once('|').ok_or(AppError::InvalidCursor)?;
    let timestamp = timestamp_raw
        .trim()
        .parse::<Timestamp>()
        .map_err(|_| AppError::InvalidCursor)?;
    let id = Uuid::parse_str(id_raw.trim()).map_err(|_| AppError::InvalidCursor)?;
    Ok(Some((timestamp, id)))
}

pub fn sanitize_mentions(raw: &[DiscussionMentionDto]) -> Vec<DiscussionMentionDto> {
    let mut seen = HashSet::new();
    let mut sanitized = Vec::new();
    for mention in raw {
        let name = mention.name.trim();
        if name.is_empty() {
            continue;
        }
        let user_id = non_empty_option(mention.user_id.as_deref());
        let officer_id = non_empty_option(mention.officer_id.as_deref());
        if user_id.is_none() && officer_id.is_none() {
            continue;
        }
        let key = (
            user_id.clone().unwrap_or_default(),
            officer_id.clone().unwrap_or_default(),
        );
        if !seen.insert(key) {
            continue;
        }
        sanitized.push(DiscussionMentionDto {
            user_id,
            officer_id,
            name: name.to_owned(),
        });
        if sanitized.len() >= MAX_MENTIONS {
            break;
        }
    }
    sanitized
}

pub fn normalize_whatsapp_phone(raw: &str) -> Result<String, AppError> {
    let digits: String = raw.chars().filter(|character| character.is_ascii_digit()).collect();
    let normalized = match digits.strip_prefix('0') {
        Some(rest) => format!("62{rest}"),
        None => digits,
    };
    if !(9..=15).contains(&normalized.len()) {
        return Err(AppError::ValidationFailed {
            field: "phone".to_owned(),
            message: "Phone number must contain 9 to 15 digits.".to_owned(),
        });
    }
    Ok(normalized)
}

fn discussion_storage_file_path(storage_path: &str) -> Option<PathBuf> {
    let relative = Path::new(storage_path);
    if storage_path.trim().is_empty() || relative.is_absolute() {
        return None;
    }
    let mut components = relative.components();
    match components.next() {
        Some(Component::Normal(first)) if first == DISCUSSION_SUBDIR => {}
        _ => return None,
    }
    let mut has_file = false;
    for component in components {
        if !matches!(component, Component::Normal(_)) {
            return None;
        }
        has_file = true;
    }
    if !has_file {
        return None;
    }
    Some(Path::new(DISCUSSION_STORAGE_ROOT).join(relative))
}

fn store_discussion_blob(storage_path: &str, data: &[u8]) -> Result<(), AppError> {
    let full_path = discussion_storage_file_path(storage_path).ok_or(AppError::ClarificationUploadFailed)?;
    let Some(directory) = full_path.parent() else {
        return Err(AppError::ClarificationUploadFailed);
    };
    std::fs::create_dir_all(directory).map_err(|_| AppError::ClarificationUploadFailed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700));
    }
    let Some(file_name) = full_path.file_name().and_then(|name| name.to_str()) else {
        return Err(AppError::ClarificationUploadFailed);
    };
    let temp_path = directory.join(format!(".{file_name}.tmp"));
    if std::fs::write(&temp_path, data).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::ClarificationUploadFailed);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o600));
    }
    if std::fs::rename(&temp_path, &full_path).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::ClarificationUploadFailed);
    }
    Ok(())
}

pub(crate) fn remove_discussion_blob(storage_path: &str) {
    if let Some(path) = discussion_storage_file_path(storage_path) {
        let _ = std::fs::remove_file(path);
    }
}

pub(crate) async fn store_staged_attachment(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    uploaded_by_user_id: Option<Uuid>,
    uploaded_by_token_id: Option<Uuid>,
    uploaded: UploadedFile,
) -> Result<DiscussionAttachmentDto, AppError> {
    if uploaded.size() > MAX_ATTACHMENT_BYTES as u64 {
        return Err(AppError::ClarificationFileTooLarge);
    }
    let bytes = uploaded
        .bytes()
        .await
        .map_err(|_| AppError::ClarificationUploadFailed)?;
    if bytes.is_empty() {
        return Err(AppError::ClarificationInvalidFile);
    }
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(AppError::ClarificationFileTooLarge);
    }
    let (mime_type, extension) =
        clarifications::detect_public_file(&bytes, uploaded.client_content_type(), uploaded.client_name())?;
    let original_filename = clarifications::sanitize_original_filename(uploaded.client_name());
    let file_id = laravel::str::uuid7();
    let storage_path = format!("{DISCUSSION_SUBDIR}/{submission_id}/{file_id}.{extension}");
    store_discussion_blob(&storage_path, &bytes)?;
    let file_size = i64::try_from(bytes.len()).unwrap_or(0);
    let inserted = db::query!(
        "INSERT INTO submission_discussion_files
         (id, workspace_id, asset_id, submission_id, message_id, uploaded_by_user_id, uploaded_by_token_id,
          original_filename, file_size, mime_type, storage_path, created_at)
         VALUES ({file_id}, {workspace_id}, {asset_id}, {submission_id}, NULL, {uploaded_by_user_id},
                 {uploaded_by_token_id}, {original_filename}, {file_size}, {mime_type}, {storage_path}, now())"
    )
    .insert()
    .await;
    if inserted.is_err() {
        remove_discussion_blob(&storage_path);
        return Err(AppError::ClarificationUploadFailed);
    }
    Ok(DiscussionAttachmentDto {
        id: file_id,
        name: original_filename,
        size: file_size,
        mime_type,
    })
}

pub async fn upload_attachment(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    uploaded: UploadedFile,
) -> Result<DiscussionAttachmentDto, AppError> {
    let scope = load_scope(auth, asset_id, submission_id).await?;
    if !scope.capabilities.can_send_message {
        return Err(AppError::Forbidden);
    }
    store_staged_attachment(
        scope.workspace_id,
        asset_id,
        submission_id,
        Some(auth.id),
        None,
        uploaded,
    )
    .await
}

/// Removes staged discussion attachments that were uploaded but never attached to a message
/// within the retention window.
pub async fn cleanup_orphan_attachments() -> Result<usize, AppError> {
    #[derive(db::FromRow)]
    struct OrphanRow {
        id: Uuid,
        storage_path: String,
    }
    let cutoff = laravel::now()
        .timestamp()
        .checked_sub(std::time::Duration::from_secs(
            u64::try_from(ORPHAN_ATTACHMENT_AGE_SECONDS).unwrap_or(0),
        ))
        .unwrap_or(Timestamp::MIN);
    let rows: Vec<OrphanRow> = db::query!(
        "SELECT id, storage_path FROM submission_discussion_files
         WHERE message_id IS NULL AND created_at < {cutoff}
         ORDER BY created_at ASC
         LIMIT 500"
    )
    .select_as::<OrphanRow>()
    .await?;
    let mut removed = 0usize;
    for row in rows {
        let id = row.id;
        let deleted: Option<Uuid> = db::query!(
            "DELETE FROM submission_discussion_files
             WHERE id = {id} AND message_id IS NULL
             RETURNING id"
        )
        .delete_returning_as::<Uuid>()
        .await?;
        if deleted.is_some() {
            remove_discussion_blob(&row.storage_path);
            removed += 1;
        }
    }
    Ok(removed)
}

pub(crate) async fn load_attachment_for_scope(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    file_id_raw: &str,
) -> Result<(DiscussionFileRow, Vec<u8>), AppError> {
    let file_id = Uuid::parse_str(file_id_raw.trim()).map_err(|_| AppError::DiscussionAttachmentNotFound)?;
    let row: Option<DiscussionFileRow> = db::query!(
        "SELECT id, original_filename, file_size, mime_type, storage_path
         FROM submission_discussion_files
         WHERE id = {file_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
           AND submission_id = {submission_id} AND message_id IS NOT NULL
         LIMIT 1"
    )
    .select_one_as::<DiscussionFileRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let Some(row) = row else {
        return Err(AppError::DiscussionAttachmentNotFound);
    };
    let path = discussion_storage_file_path(&row.storage_path).ok_or(AppError::DiscussionAttachmentNotFound)?;
    let bytes = std::fs::read(path).map_err(|_| AppError::DiscussionAttachmentNotFound)?;
    Ok((row, bytes))
}

pub async fn download_staff_attachment(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    file_id_raw: &str,
) -> Result<(DiscussionFileRow, Vec<u8>), AppError> {
    let scope = load_scope(auth, asset_id, submission_id).await?;
    load_attachment_for_scope(scope.workspace_id, asset_id, submission_id, file_id_raw).await
}

fn message_row_to_dto(row: MessageRow) -> Result<DiscussionMessageDto, AppError> {
    let mentions: Vec<DiscussionMentionDto> = serde_json::from_str(&row.mentions).unwrap_or_default();
    let metadata: Value = serde_json::from_str(&row.metadata).unwrap_or(Value::Null);
    let mentions = if mentions.is_empty() { None } else { Some(mentions) };
    let metadata = match &metadata {
        Value::Null => None,
        Value::Object(map) if map.is_empty() => None,
        Value::Array(items) if items.is_empty() => None,
        _ => Some(metadata),
    };
    let role_label = if row.role_label.trim().is_empty() {
        None
    } else {
        Some(row.role_label)
    };
    let kind = if row.kind.trim().is_empty() {
        None
    } else {
        Some(row.kind)
    };
    let attachments = metadata
        .as_ref()
        .and_then(|value| value.get("attachments"))
        .cloned()
        .and_then(|value| serde_json::from_value::<Vec<DiscussionAttachmentDto>>(value).ok())
        .filter(|items| !items.is_empty());
    Ok(DiscussionMessageDto {
        id: row.id,
        submission_id: row.submission_id,
        author_name: row.author_name,
        role_label,
        kind,
        body: row.body,
        mentions,
        attachments,
        metadata,
        created_at: row.created_at,
    })
}

async fn load_messages(
    workspace_id: Uuid,
    submission_id: Uuid,
    cursor: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> Result<Vec<MessageRow>, AppError> {
    let mut rows: Vec<MessageRow> = match cursor {
        Some((timestamp, id)) => db::query!(
            "SELECT id, submission_id, author_name, role_label, kind, body, mentions::text AS mentions,
                    metadata::text AS metadata, created_at
             FROM submission_discussion_messages
             WHERE workspace_id = {workspace_id} AND submission_id = {submission_id}
               AND (created_at, id) < ({timestamp}, {id})
             ORDER BY created_at DESC, id DESC
             LIMIT {limit}"
        )
        .select_as::<MessageRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?,
        None => db::query!(
            "SELECT id, submission_id, author_name, role_label, kind, body, mentions::text AS mentions,
                    metadata::text AS metadata, created_at
             FROM submission_discussion_messages
             WHERE workspace_id = {workspace_id} AND submission_id = {submission_id}
             ORDER BY created_at DESC, id DESC
             LIMIT {limit}"
        )
        .select_as::<MessageRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?,
    };
    rows.reverse();
    Ok(rows)
}

async fn load_messages_dto(
    workspace_id: Uuid,
    submission_id: Uuid,
    cursor: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> Result<Vec<DiscussionMessageDto>, AppError> {
    let rows = load_messages(workspace_id, submission_id, cursor, limit).await?;
    rows.into_iter().map(message_row_to_dto).collect()
}

async fn unread_count(workspace_id: Uuid, submission_id: Uuid, viewer_id: Uuid) -> Result<i64, AppError> {
    let last_read: Option<Timestamp> = db::query!(
        "SELECT last_read_at FROM submission_discussion_reads
         WHERE submission_id = {submission_id} AND user_id = {viewer_id}"
    )
    .select_one_as::<Timestamp>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let count: Option<i64> = match last_read {
        Some(last_read_at) => db::query!(
            "SELECT count(*) FROM submission_discussion_messages
             WHERE workspace_id = {workspace_id} AND submission_id = {submission_id}
               AND created_at > {last_read_at}
               AND (author_user_id IS NULL OR author_user_id <> {viewer_id})"
        )
        .scalar::<i64>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?,
        None => db::query!(
            "SELECT count(*) FROM submission_discussion_messages
             WHERE workspace_id = {workspace_id} AND submission_id = {submission_id}
               AND (author_user_id IS NULL OR author_user_id <> {viewer_id})"
        )
        .scalar::<i64>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?,
    };
    Ok(count.unwrap_or(0))
}

pub(crate) async fn load_recent_messages(
    workspace_id: Uuid,
    submission_id: Uuid,
    limit: i64,
) -> Result<(Vec<DiscussionMessageDto>, Option<String>), AppError> {
    let rows = load_messages(workspace_id, submission_id, None, limit).await?;
    let next_before = rows.first().map(|row| format!("{}|{}", row.created_at, row.id));
    let messages = rows
        .into_iter()
        .map(message_row_to_dto)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((messages, next_before))
}

async fn thread_templates(workspace_id: Uuid) -> Vec<TemplateDto> {
    message_templates::templates_for_workspace(workspace_id)
        .await
        .into_iter()
        .filter(|template| DISCUSSION_TEMPLATE_GROUPS.contains(&template.group.as_str()))
        .collect()
}

pub async fn list_thread(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    before: Option<&str>,
    limit_raw: Option<&str>,
) -> Result<DiscussionThreadDto, AppError> {
    let scope = load_scope(auth, asset_id, submission_id).await?;
    let cursor = parse_cursor(before)?;
    let limit = parse_limit(limit_raw);
    let rows = load_messages(scope.workspace_id, submission_id, cursor, limit).await?;
    let next_before = rows.first().map(|row| format!("{}|{}", row.created_at, row.id));
    let messages = rows
        .into_iter()
        .map(message_row_to_dto)
        .collect::<Result<Vec<_>, _>>()?;
    let unread = unread_count(scope.workspace_id, submission_id, scope.viewer_id).await?;
    let templates = thread_templates(scope.workspace_id).await;
    Ok(DiscussionThreadDto {
        message_templates: templates,
        messages,
        capabilities: scope.capabilities,
        status: scope.submission.status,
        receipt: scope.submission.receipt_number.trim().to_owned(),
        page_title: scope.asset.title.trim().to_owned(),
        assigned_officer_id: non_empty_option(scope.submission.assigned_officer_id.as_deref()),
        assigned_officer_name: non_empty_option(scope.submission.assigned_officer_name.as_deref()),
        unread_count: unread,
        next_before,
    })
}

async fn resolve_recipient(workspace_id: Uuid, user_id: Uuid) -> Option<(Uuid, String)> {
    let row: Option<UserRow> = db::query!(
        "SELECT u.name, u.email
         FROM users u
         JOIN memberships m ON m.user_id = u.id
         WHERE u.id = {user_id} AND m.workspace_id = {workspace_id} AND m.is_active = true
         LIMIT 1"
    )
    .select_one_as::<UserRow>()
    .await
    .ok()
    .flatten();
    row.map(|row| (user_id, row.email.trim().to_owned()))
}

async fn collect_recipients(
    scope: &AccessScope,
    auth: &AuthUser,
    sender_email: Option<&str>,
    mentions: &[DiscussionMentionDto],
) -> Vec<String> {
    let mut candidates: Vec<(Option<Uuid>, String)> = Vec::new();
    let mut push_email = |user_id: Option<Uuid>, email: String| {
        let trimmed = email.trim().to_owned();
        if !trimmed.is_empty() {
            candidates.push((user_id, trimmed));
        }
    };

    if !mentions.is_empty() {
        for mention in mentions {
            if let Some(user_id) = mention
                .user_id
                .as_deref()
                .and_then(|value| Uuid::parse_str(value.trim()).ok())
                && let Some((id, email)) = resolve_recipient(scope.workspace_id, user_id).await
            {
                push_email(Some(id), email);
            }
            if let Some(officer_id) = mention.officer_id.as_deref()
                && let Some(officer) = scope
                    .settings
                    .officers
                    .iter()
                    .find(|officer| officer.id == officer_id.trim() && officer.active)
                && let Some(user_id) = officer
                    .user_id
                    .as_deref()
                    .and_then(|value| Uuid::parse_str(value.trim()).ok())
                && let Some((id, email)) = resolve_recipient(scope.workspace_id, user_id).await
            {
                push_email(Some(id), email);
            }
        }
    } else {
        let assigned_id = non_empty_option(scope.submission.assigned_officer_id.as_deref());
        let assigned_email = non_empty_option(scope.submission.assigned_officer_email.as_deref());
        let mut resolved_assigned = false;
        if let Some(assigned_id) = assigned_id.as_deref()
            && let Some(officer) = scope
                .settings
                .officers
                .iter()
                .find(|officer| officer.id == assigned_id && officer.active)
        {
            if let Some(user_id) = officer
                .user_id
                .as_deref()
                .and_then(|value| Uuid::parse_str(value.trim()).ok())
            {
                if let Some((id, email)) = resolve_recipient(scope.workspace_id, user_id).await {
                    push_email(Some(id), email);
                    resolved_assigned = true;
                }
            } else if notifications::validate_email(officer.email.trim()) {
                push_email(None, officer.email.trim().to_owned());
                resolved_assigned = true;
            }
        }
        if let Some(email) = assigned_email.as_deref()
            && notifications::validate_email(email)
        {
            push_email(None, email.to_owned());
            resolved_assigned = true;
        }
        if !resolved_assigned {
            for officer in scope.settings.officers.iter().filter(|officer| officer.active) {
                if let Some(user_id) = officer
                    .user_id
                    .as_deref()
                    .and_then(|value| Uuid::parse_str(value.trim()).ok())
                {
                    if let Some((id, email)) = resolve_recipient(scope.workspace_id, user_id).await {
                        push_email(Some(id), email);
                    }
                } else if notifications::validate_email(officer.email.trim()) {
                    push_email(None, officer.email.trim().to_owned());
                }
            }
        }
    }

    let sender_email_lower = sender_email.map(str::trim).map(str::to_ascii_lowercase);
    let mut seen = HashSet::new();
    let mut recipients = Vec::new();
    for (user_id, email) in candidates {
        if user_id == Some(auth.id) {
            continue;
        }
        let lower = email.to_ascii_lowercase();
        if sender_email_lower.as_deref() == Some(lower.as_str()) {
            continue;
        }
        if !notifications::validate_email(&email) {
            continue;
        }
        if !seen.insert(lower) {
            continue;
        }
        recipients.push(email);
        if recipients.len() >= MAX_NOTIFY_RECIPIENTS {
            break;
        }
    }
    recipients
}

pub async fn perform_action(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    input: DiscussionActionRequest,
) -> Result<DiscussionActionResultDto, AppError> {
    let scope = load_scope(auth, asset_id, submission_id).await?;
    if !scope.capabilities.can_send_message {
        return Err(AppError::Forbidden);
    }
    let body = input.body.unwrap_or_default().trim().to_owned();
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::ValidationFailed {
            field: "body".to_owned(),
            message: "Body must be 1 to 5000 bytes.".to_owned(),
        });
    }
    let action_id = input.client_action_id.unwrap_or_default().trim().to_owned();
    if action_id.is_empty() || action_id.len() > MAX_ACTION_ID_BYTES {
        return Err(AppError::ValidationFailed {
            field: "client_action_id".to_owned(),
            message: "client_action_id must be 1 to 100 bytes.".to_owned(),
        });
    }
    if input.status.as_deref().is_some_and(|status| !status.trim().is_empty()) {
        return Err(AppError::ValidationFailed {
            field: "status".to_owned(),
            message: "Status changes are not supported in discussion actions.".to_owned(),
        });
    }
    let mentions = sanitize_mentions(input.mentions.as_deref().unwrap_or_default());
    let notify_emails = input.notify_emails.unwrap_or(true);
    let attachment_ids = input.attachment_ids.unwrap_or_default();
    let now_ts = laravel::now().timestamp();
    let author = load_user(auth.id).await;
    let author_name = author
        .as_ref()
        .map(|user| user.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Petugas".to_owned());
    let role_label = auth.role_id.clone();
    let workspace_id = scope.workspace_id;
    let mentions_json = serde_json::to_value(&mentions).unwrap_or_else(|_| json!([]));

    let existing: Option<MessageRow> = db::query!(
        "SELECT id, submission_id, author_name, role_label, kind, body, mentions::text AS mentions,
                metadata::text AS metadata, created_at
         FROM submission_discussion_messages
         WHERE submission_id = {submission_id} AND author_user_id = {auth.id} AND client_action_id = {action_id}
         LIMIT 1"
    )
    .select_one_as::<MessageRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;

    let message_row = if let Some(row) = existing {
        row
    } else {
        if attachment_ids.len() > MAX_ATTACHMENTS_PER_MESSAGE {
            return Err(AppError::DiscussionInvalidAttachments);
        }
        let mut seen_attachments = HashSet::new();
        for attachment_id in &attachment_ids {
            if !seen_attachments.insert(*attachment_id) {
                return Err(AppError::DiscussionInvalidAttachments);
            }
        }
        let mut pending_attachments: Vec<PendingAttachmentRow> = Vec::with_capacity(attachment_ids.len());
        for attachment_id in &attachment_ids {
            let row: Option<PendingAttachmentRow> = db::query!(
                "SELECT id, original_filename, file_size, mime_type
                 FROM submission_discussion_files
                 WHERE id = {attachment_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
                   AND submission_id = {submission_id} AND uploaded_by_user_id = {auth.id}
                   AND uploaded_by_token_id IS NULL AND message_id IS NULL
                 LIMIT 1"
            )
            .select_one_as::<PendingAttachmentRow>()
            .await
            .map_err(|_| AppError::DiscussionUnavailable)?;
            let Some(row) = row else {
                return Err(AppError::DiscussionInvalidAttachments);
            };
            pending_attachments.push(row);
        }
        let attachment_dtos: Vec<DiscussionAttachmentDto> = pending_attachments
            .iter()
            .map(|row| DiscussionAttachmentDto {
                id: row.id,
                name: row.original_filename.clone(),
                size: row.file_size,
                mime_type: row.mime_type.clone(),
            })
            .collect();
        let metadata_json = if attachment_dtos.is_empty() {
            json!({})
        } else {
            json!({ "attachments": attachment_dtos })
        };
        let metadata_text = metadata_json.to_string();
        let message_id = laravel::str::uuid7();
        let outcome: Result<Result<MessageRow, AppError>, laravel::Error> = db::transaction(async |_| {
            for file in &pending_attachments {
                let file_id = file.id;
                let locked: Option<Uuid> = db::query!(
                    "SELECT id FROM submission_discussion_files
                     WHERE id = {file_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
                       AND submission_id = {submission_id} AND uploaded_by_user_id = {auth.id}
                       AND uploaded_by_token_id IS NULL AND message_id IS NULL
                     FOR UPDATE"
                )
                .select_one_as::<Uuid>()
                .await?;
                if locked.is_none() {
                    return Ok(Err(AppError::DiscussionInvalidAttachments));
                }
            }
            let inserted = db::query!(
                "INSERT INTO submission_discussion_messages
                 (id, workspace_id, asset_id, submission_id, author_user_id, author_name, role_label, kind,
                  body, mentions, metadata, client_action_id, created_at)
                 VALUES ({message_id}, {workspace_id}, {asset_id}, {submission_id}, {auth.id}, {author_name},
                         {role_label}, 'message', {body}, {mentions_json}, {metadata_json}, {action_id},
                         {now_ts})"
            )
            .insert()
            .await;
            if inserted.is_err() {
                return Ok(Err(AppError::DiscussionFailed));
            }
            for file in &pending_attachments {
                let file_id = file.id;
                let linked: Option<Uuid> = db::query!(
                    "UPDATE submission_discussion_files SET message_id = {message_id}
                     WHERE id = {file_id} AND message_id IS NULL
                     RETURNING id"
                )
                .update_returning_as::<Uuid>()
                .await?;
                if linked.is_none() {
                    return Ok(Err(AppError::DiscussionInvalidAttachments));
                }
            }
            let updated: Option<Uuid> = db::query!(
                "UPDATE submissions SET updated_at = {now_ts}
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                 RETURNING id"
            )
            .update_returning_as::<Uuid>()
            .await?;
            if updated.is_none() {
                return Ok(Err(AppError::SubmissionNotFound));
            }
            Ok(Ok(MessageRow {
                id: message_id,
                submission_id,
                author_name: author_name.clone(),
                role_label: role_label.clone(),
                kind: "message".to_owned(),
                body: body.clone(),
                mentions: mentions_json.to_string(),
                metadata: metadata_text.clone(),
                created_at: now_ts,
            }))
        })
        .await;
        match outcome {
            Ok(Ok(row)) => row,
            Ok(Err(error)) => return Err(error),
            Err(_) => {
                let retry: Option<MessageRow> = db::query!(
                    "SELECT id, submission_id, author_name, role_label, kind, body, mentions::text AS mentions,
                            metadata::text AS metadata, created_at
                     FROM submission_discussion_messages
                     WHERE submission_id = {submission_id} AND author_user_id = {auth.id}
                       AND client_action_id = {action_id}
                     LIMIT 1"
                )
                .select_one_as::<MessageRow>()
                .await
                .map_err(|_| AppError::DiscussionFailed)?;
                retry.ok_or(AppError::DiscussionFailed)?
            }
        }
    };

    let message_dto = message_row_to_dto(message_row)?;
    let notified_count = if notify_emails {
        notify_recipients_for_action(&scope, auth, &author_name, &body, &mentions, submission_id).await
    } else {
        0
    };
    let _ = audit::record_for(
        auth,
        "discussion_message_sent",
        "submission",
        &submission_id.to_string(),
        json!({
            "asset_id": asset_id,
            "message_id": message_dto.id,
            "mentioned": mentions.len(),
            "notified": notified_count,
        }),
    )
    .await;
    let latest = load_messages_dto(workspace_id, submission_id, None, MAX_LIMIT).await?;
    Ok(DiscussionActionResultDto {
        message: Some(message_dto),
        status: Some(scope.submission.status),
        status_changed: false,
        notified_count: Some(notified_count),
        messages: latest,
    })
}

#[allow(clippy::too_many_arguments)]
async fn notify_recipients_for_action(
    scope: &AccessScope,
    auth: &AuthUser,
    author_name: &str,
    body: &str,
    mentions: &[DiscussionMentionDto],
    submission_id: Uuid,
) -> i64 {
    let sender_email = load_user(auth.id).await.map(|user| user.email);
    let recipients = collect_recipients(scope, auth, sender_email.as_deref(), mentions).await;
    if recipients.is_empty() {
        return 0;
    }
    let templates = message_templates::templates_for_workspace(scope.workspace_id).await;
    let template = templates
        .into_iter()
        .find(|template| template.group == "discussion_message" || template.id == "discussion_message")
        .or_else(|| {
            message_templates::stock_templates()
                .into_iter()
                .find(|template| template.group == "discussion_message")
        })
        .unwrap_or(TemplateDto {
            id: "discussion_message".to_owned(),
            group: "discussion_message".to_owned(),
            name: "Pesan diskusi".to_owned(),
            subject: "Pesan baru: {{form_title}} (#{{receipt_number}})".to_owned(),
            body: "{{author_name}} menulis pesan baru:\n\n{{message_body}}\n\nBuka: {{response_url}}".to_owned(),
        });
    let response_url = notifications::absolute_app_url(&format!(
        "/responses?page={}&submission={submission_id}",
        scope.asset_id
    ));
    let mut values = BTreeMap::new();
    values.insert("form_title".to_owned(), scope.asset.title.trim().to_owned());
    values.insert(
        "receipt_number".to_owned(),
        scope.submission.receipt_number.trim().to_owned(),
    );
    values.insert("author_name".to_owned(), author_name.to_owned());
    values.insert("response_url".to_owned(), response_url);
    values.insert("status".to_owned(), scope.submission.status.clone());
    values.insert("message_body".to_owned(), body.to_owned());
    let subject = notifications::sanitize_subject(&message_templates::render_subject(&template.subject, &values));
    let mut body_text = message_templates::render_body(&template.id, &template.body, &values);
    if body_text.trim().is_empty() {
        body_text = format!(
            "Pesan baru pada {} (#{}):\n\n{}",
            scope.asset.title.trim(),
            scope.submission.receipt_number.trim(),
            body
        );
    }
    let body_html = message_templates::render_email_html(&body_text);
    let mut sent = 0i64;
    for recipient in recipients {
        let input = EnqueueEmailInput {
            recipient,
            subject: subject.clone(),
            body_html: body_html.clone(),
            body_text: Some(body_text.clone()),
            purpose: Some("discussion_message".to_owned()),
        };
        if notifications::enqueue_for_workspace(scope.workspace_id, Some(auth.id), input)
            .await
            .is_ok()
        {
            sent += 1;
        }
    }
    sent
}

pub async fn mark_read(auth: &AuthUser, asset_id: Uuid, submission_id: Uuid) -> Result<MarkReadResponseDto, AppError> {
    let scope = load_scope(auth, asset_id, submission_id).await?;
    let now_ts = laravel::now().timestamp();
    db::query!(
        "INSERT INTO submission_discussion_reads (submission_id, user_id, workspace_id, last_read_at)
         VALUES ({submission_id}, {scope.viewer_id}, {scope.workspace_id}, {now_ts})
         ON CONFLICT (submission_id, user_id)
         DO UPDATE SET last_read_at = GREATEST(submission_discussion_reads.last_read_at, EXCLUDED.last_read_at)"
    )
    .insert()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    Ok(MarkReadResponseDto { ok: true })
}

pub async fn record_whatsapp_intent(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    input: WhatsAppIntentRequest,
) -> Result<WhatsAppIntentResponseDto, AppError> {
    let scope = load_scope(auth, asset_id, submission_id).await?;
    if !scope.capabilities.can_send_message {
        return Err(AppError::Forbidden);
    }
    let phone = normalize_whatsapp_phone(input.phone.as_deref().unwrap_or_default())?;
    let target_name = input.target_name.as_deref().unwrap_or_default().trim().to_owned();
    let target_name = if target_name.is_empty() {
        "Officer".to_owned()
    } else if target_name.len() > MAX_TARGET_BYTES {
        return Err(AppError::ValidationFailed {
            field: "target_name".to_owned(),
            message: "target_name may not be greater than 200 bytes.".to_owned(),
        });
    } else {
        target_name
    };
    let message = input.message.as_deref().unwrap_or_default().trim().to_owned();
    if message.len() > MAX_WHATSAPP_MESSAGE_BYTES {
        return Err(AppError::ValidationFailed {
            field: "message".to_owned(),
            message: "message may not be greater than 5000 bytes.".to_owned(),
        });
    }
    let link = if message.is_empty() {
        format!("https://wa.me/{phone}")
    } else {
        let encoded: String = url::form_urlencoded::byte_serialize(message.as_bytes()).collect();
        format!("https://wa.me/{phone}?text={encoded}")
    };
    let author = load_user(auth.id).await;
    let author_name = author
        .as_ref()
        .map(|user| user.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Petugas".to_owned());
    let role_label = auth.role_id.clone();
    let message_id = laravel::str::uuid7();
    let now_ts = laravel::now().timestamp();
    let metadata_json = json!({
        "type": "whatsapp_intent",
        "phone": phone,
        "target_name": target_name,
        "message": message,
        "link": link,
    });
    let mentions_json = json!([]);
    let body = format!("Menyiapkan draf WhatsApp untuk {target_name}");
    let workspace_id = scope.workspace_id;
    db::query!(
        "INSERT INTO submission_discussion_messages
         (id, workspace_id, asset_id, submission_id, author_user_id, author_name, role_label, kind,
          body, mentions, metadata, client_action_id, created_at)
         VALUES ({message_id}, {workspace_id}, {asset_id}, {submission_id}, {auth.id}, {author_name},
                 {role_label}, 'whatsapp_intent', {body}, {mentions_json}, {metadata_json}, NULL, {now_ts})"
    )
    .insert()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let _ = db::query!(
        "UPDATE submissions SET updated_at = {now_ts}
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .update()
    .await;
    let _ = audit::record_for(
        auth,
        "discussion_whatsapp_intent",
        "submission",
        &submission_id.to_string(),
        json!({ "asset_id": asset_id, "target_name": target_name }),
    )
    .await;
    Ok(WhatsAppIntentResponseDto { ok: true, link, phone })
}

pub async fn mention_candidates(auth: &AuthUser, asset_id: Uuid) -> Result<Vec<DiscussionMentionDto>, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let asset = load_asset_scope(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    let settings = load_settings(asset_id).await?;
    let viewer = load_user(auth.id).await;
    let viewer_email = viewer.as_ref().map(|row| row.email.as_str());
    let active_officer = is_active_officer_for_viewer(&settings, auth.id, viewer_email);
    let project_access = can_access_project(auth, asset.project_id);
    if !(active_officer || (project_access && auth.has_permission(PERM_APPROVE))) {
        return Err(AppError::Forbidden);
    }
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    for officer in settings.officers.iter().filter(|officer| officer.active) {
        let user_id = non_empty_option(officer.user_id.as_deref());
        let officer_id = Some(officer.id.clone());
        let name = non_empty_option(officer.name.as_deref()).unwrap_or_else(|| officer.email.trim().to_owned());
        if name.is_empty() {
            continue;
        }
        let key = (
            user_id.clone().unwrap_or_default(),
            officer_id.clone().unwrap_or_default(),
        );
        if !seen.insert(key) {
            continue;
        }
        candidates.push(DiscussionMentionDto {
            user_id,
            officer_id,
            name,
        });
        if candidates.len() >= MAX_NOTIFY_RECIPIENTS {
            break;
        }
    }
    let workspace_id = auth.workspace_id;
    let members: Vec<MemberCandidateRow> = db::query!(
        "SELECT u.id, u.name
         FROM users u
         JOIN memberships m ON m.user_id = u.id
         WHERE m.workspace_id = {workspace_id} AND m.is_active = true
         ORDER BY lower(u.name) ASC, u.id ASC
         LIMIT 50"
    )
    .select_as::<MemberCandidateRow>()
    .await
    .unwrap_or_default();
    for member in members {
        let user_id = Some(member.id.to_string());
        let key = (user_id.clone().unwrap_or_default(), String::new());
        if !seen.insert(key) {
            continue;
        }
        let name = member.name.trim().to_owned();
        if name.is_empty() {
            continue;
        }
        candidates.push(DiscussionMentionDto {
            user_id,
            officer_id: None,
            name,
        });
        if candidates.len() >= MAX_NOTIFY_RECIPIENTS {
            break;
        }
    }
    Ok(candidates)
}

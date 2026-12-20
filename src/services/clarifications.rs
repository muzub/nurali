use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};

use laravel::db;
use laravel::http::UploadedFile;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES};
use crate::dto::clarifications::{
    ClarificationFileDto, ClarificationListDto, ClarificationViewDto, CreateClarificationRequest,
    CreateClarificationResponseDto, PublicClarificationDto, PublicReplyDto, ReplyClarificationResponseDto,
    ReviewStateDto, StaffClarificationDto,
};
use crate::dto::message_templates::TemplateDto;
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
use crate::dto::tickets::StageTagDto;
use crate::services::{audit, discussion, message_templates, notifications, ticket_sla, workspace_settings};
use crate::support::AppError;

const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
pub const CLARIFICATION_UPLOAD_REQUEST_LIMIT_BYTES: usize = MAX_FILE_BYTES + 512 * 1024;
const MAX_TOKEN_CHARS: usize = 200;
const MAX_MESSAGE_BYTES: usize = 2000;
const MAX_NAME_BYTES: usize = 200;
const MAX_FILENAME_CHARS: usize = 200;
const CLARIFICATION_ROOT: &str = "uploads";
const CLARIFICATIONS_SUBDIR: &str = "clarifications";
const LIBRARY_SUBDIR: &str = "library";
const DEFAULT_TTL_DAYS: i64 = 7;
const MAX_TTL_DAYS: i64 = 7;
const SUBMITTED_GRACE_SECONDS: i64 = 24 * 60 * 60;
const DETAIL_RATE_LIMIT: u32 = 60;
const VIEW_RATE_LIMIT: u32 = 30;
const UPLOAD_RATE_LIMIT: u32 = 30;
const REPLY_RATE_LIMIT: u32 = 15;
const FILE_RATE_LIMIT: u32 = 60;

#[derive(Debug, Clone)]
struct AssetScope {
    project_id: Option<Uuid>,
}

#[derive(db::FromRow)]
struct AssetScopeRow {
    project_id: Option<Uuid>,
}

#[derive(db::FromRow, Clone)]
struct SubmissionStateRow {
    id: Uuid,
    asset_id: Uuid,
    status: String,
    review_stage: String,
    review_revision: i64,
    review_reason: String,
    review_owner_id: Option<Uuid>,
    stage_tag_id: Option<Uuid>,
    anonymized_at: Option<Timestamp>,
}

#[derive(db::FromRow, Clone)]
struct ReviewLockRow {
    status: String,
    review_stage: String,
    review_revision: i64,
    review_owner_id: Option<Uuid>,
    anonymized_at: Option<Timestamp>,
}

#[derive(db::FromRow, Clone)]
struct ClarificationRow {
    id: Uuid,
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    #[allow(dead_code)]
    token_hash: String,
    status: String,
    recipient_phone: String,
    recipient_name: String,
    officer_user_id: Option<Uuid>,
    officer_name: String,
    officer_message: String,
    reply_text: String,
    reply_file_ids: String,
    criterion_ids: String,
    expires_at: Timestamp,
    submitted_at: Option<Timestamp>,
    viewed_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(db::FromRow, Clone)]
struct PublicClarificationRow {
    id: Uuid,
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    status: String,
    recipient_phone: String,
    recipient_name: String,
    officer_name: String,
    officer_message: String,
    reply_text: String,
    #[allow(dead_code)]
    reply_file_ids: String,
    #[allow(dead_code)]
    criterion_ids: String,
    expires_at: Timestamp,
    submitted_at: Option<Timestamp>,
    viewed_at: Option<Timestamp>,
    created_at: Timestamp,
    anonymized_at: Option<Timestamp>,
    asset_deleted_at: Option<Timestamp>,
    form_title: String,
    page_slug: String,
    receipt_number: String,
}

#[derive(db::FromRow, Clone)]
struct LockedClarificationRow {
    status: String,
    expires_at: Timestamp,
}

#[derive(db::FromRow, Clone)]
pub struct FileRow {
    pub id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    clarification_id: Uuid,
    pub kind: String,
    pub original_filename: String,
    pub file_size: i64,
    pub mime_type: String,
    pub storage_path: String,
}

#[derive(db::FromRow)]
struct LibraryFileRow {
    id: Uuid,
    project_id: Uuid,
    original_name: String,
    mime_type: String,
    size_bytes: i64,
    storage_path: String,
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

#[derive(db::FromRow)]
struct UserContactRow {
    name: String,
    email: String,
}

struct PreparedAttachment {
    file_id: Uuid,
    library_asset_id: Uuid,
    original_filename: String,
    file_size: i64,
    mime_type: String,
    extension: String,
    bytes: Vec<u8>,
}

struct PendingGuidanceFile {
    file_id: Uuid,
    library_asset_id: Uuid,
    original_filename: String,
    file_size: i64,
    mime_type: String,
    storage_path: String,
}

fn random_token() -> Result<String, AppError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| AppError::Internal(format!("random source unavailable: {error}")))?;
    Ok(hex::encode(bytes))
}

pub fn generate_clarification_token() -> Result<String, AppError> {
    random_token()
}

pub fn hash_clarification_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn public_clarification_link(token: &str) -> Result<String, AppError> {
    let config = laravel::config();
    let base = config.app.url.trim().trim_end_matches('/').to_owned();
    let parsed = url::Url::parse(&base).map_err(|_| AppError::ClarificationLinkUnavailable)?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(AppError::ClarificationLinkUnavailable);
    }
    Ok(format!("{base}/clarify/{}", token.trim()))
}

async fn enforce_public_limit(key: &str, limit: Limit) -> Result<(), AppError> {
    match rate_limit::attempt(key, limit).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(_) => Err(AppError::RateLimitUnavailable),
    }
}

async fn require_pages_feature(workspace_id: Uuid) -> Result<(), AppError> {
    workspace_settings::require_feature(workspace_id, "pages").await
}

async fn require_approval_feature(workspace_id: Uuid) -> Result<(), AppError> {
    workspace_settings::require_feature(workspace_id, "approval").await
}

async fn load_asset_scope(workspace_id: Uuid, asset_id: Uuid) -> Result<Option<AssetScope>, AppError> {
    let row: Option<AssetScopeRow> = db::query!(
        "SELECT project_id
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<AssetScopeRow>()
    .await?;
    Ok(row.map(|row| AssetScope {
        project_id: row.project_id,
    }))
}

fn ensure_project_access(auth: &AuthUser, asset: &AssetScope) -> Result<(), AppError> {
    match asset.project_id {
        Some(project_id) if !auth.can_access_project(project_id) => Err(AppError::Forbidden),
        _ => Ok(()),
    }
}

async fn load_submission_state(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<Option<SubmissionStateRow>, AppError> {
    db::query!(
        "SELECT id, asset_id, status, review_stage, review_revision, review_reason, review_owner_id,
                stage_tag_id, anonymized_at
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<SubmissionStateRow>()
    .await
    .map_err(|_| AppError::InternalError)
}

async fn load_user_contact(user_id: Uuid) -> Option<UserContactRow> {
    db::query!("SELECT name, email FROM users WHERE id = {user_id}")
        .select_one_as::<UserContactRow>()
        .await
        .ok()
        .flatten()
}

pub(crate) fn sanitize_original_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|character| {
            if character.is_control() || character == '/' || character == '\\' {
                '_'
            } else {
                character
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    let taken: String = trimmed.chars().take(MAX_FILENAME_CHARS).collect();
    if taken.is_empty() { "file".to_owned() } else { taken }
}

fn storage_path_for(clarification_id: Uuid, file_id: Uuid, extension: &str) -> String {
    let safe_extension: String = extension
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    let ext = if safe_extension.is_empty() {
        "bin".to_owned()
    } else {
        safe_extension
    };
    format!("{CLARIFICATIONS_SUBDIR}/{clarification_id}/{file_id}.{ext}")
}

fn storage_file_path(storage_path: &str) -> Option<PathBuf> {
    let relative = Path::new(storage_path);
    if storage_path.trim().is_empty() || relative.is_absolute() {
        return None;
    }
    let mut components = relative.components();
    match components.next() {
        Some(Component::Normal(first)) if first == CLARIFICATIONS_SUBDIR => {}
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
    Some(Path::new(CLARIFICATION_ROOT).join(relative))
}

fn library_storage_file_path(storage_path: &str) -> Option<PathBuf> {
    let relative = Path::new(storage_path);
    if storage_path.trim().is_empty() || relative.is_absolute() {
        return None;
    }
    let mut components = relative.components();
    match components.next() {
        Some(Component::Normal(first)) if first == LIBRARY_SUBDIR => {}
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
    Some(Path::new(CLARIFICATION_ROOT).join(relative))
}

fn store_clarification_blob(storage_path: &str, data: &[u8]) -> Result<(), AppError> {
    let full_path = storage_file_path(storage_path).ok_or(AppError::ClarificationUploadFailed)?;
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

pub(crate) fn remove_clarification_blob(storage_path: &str) {
    if let Some(path) = storage_file_path(storage_path) {
        let _ = std::fs::remove_file(path);
    }
}

fn cleanup_blobs(paths: &[String]) {
    for path in paths {
        remove_clarification_blob(path);
    }
}

fn looks_like_text(bytes: &[u8]) -> bool {
    if bytes.contains(&0) {
        return false;
    }
    let prefix = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(prefix);
    !text
        .chars()
        .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
}

pub(crate) fn detect_public_file(
    bytes: &[u8],
    declared_mime: Option<&str>,
    client_name: &str,
) -> Result<(String, String), AppError> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok(("image/jpeg".to_owned(), "jpg".to_owned()));
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Ok(("image/png".to_owned(), "png".to_owned()));
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(("image/webp".to_owned(), "webp".to_owned()));
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Ok(("image/gif".to_owned(), "gif".to_owned()));
    }
    if bytes.starts_with(b"%PDF-") {
        return Ok(("application/pdf".to_owned(), "pdf".to_owned()));
    }

    let declared = declared_mime
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if declared == "text/plain" {
        if looks_like_text(bytes) {
            return Ok(("text/plain".to_owned(), "txt".to_owned()));
        }
        return Err(AppError::ClarificationUnsupportedMedia);
    }
    if declared == "application/octet-stream" || declared.is_empty() {
        let extension = Path::new(client_name)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match extension.as_str() {
            "jpg" | "jpeg" => return Ok(("image/jpeg".to_owned(), "jpg".to_owned())),
            "png" => return Ok(("image/png".to_owned(), "png".to_owned())),
            "webp" => return Ok(("image/webp".to_owned(), "webp".to_owned())),
            "pdf" => return Ok(("application/pdf".to_owned(), "pdf".to_owned())),
            _ => {}
        }
    }
    Err(AppError::ClarificationUnsupportedMedia)
}

fn extension_for_mime(mime_type: &str) -> String {
    match mime_type.trim().to_ascii_lowercase().as_str() {
        "image/jpeg" => "jpg".to_owned(),
        "image/png" => "png".to_owned(),
        "image/webp" => "webp".to_owned(),
        "image/gif" => "gif".to_owned(),
        "application/pdf" => "pdf".to_owned(),
        "text/plain" => "txt".to_owned(),
        _ => "bin".to_owned(),
    }
}

fn parse_uuid_list(raw: &str) -> Vec<Uuid> {
    serde_json::from_str::<Vec<Uuid>>(raw).unwrap_or_default()
}

fn parse_string_list(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

fn staff_file_preview_url(asset_id: Uuid, submission_id: Uuid, file_id: Uuid) -> String {
    format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/clarifications/files/{file_id}")
}

fn public_file_preview_url(token: &str, file_id: Uuid) -> String {
    format!("/api/v1/public/clarifications/{}/files/{file_id}", token.trim())
}

fn file_dto(file: &FileRow, preview_url: String) -> ClarificationFileDto {
    ClarificationFileDto {
        file_id: file.id,
        original_filename: file.original_filename.clone(),
        file_size: file.file_size,
        mime_type: file.mime_type.clone(),
        preview_url,
    }
}

async fn load_clarification_files(clarification_id: Uuid) -> Result<Vec<FileRow>, AppError> {
    db::query!(
        "SELECT id, asset_id, submission_id, clarification_id, kind, original_filename, file_size, mime_type,
                storage_path
         FROM clarification_files
         WHERE clarification_id = {clarification_id} AND deleted_at IS NULL
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<FileRow>()
    .await
    .map_err(|_| AppError::InternalError)
}

fn staff_files(files: &[FileRow], asset_id: Uuid, submission_id: Uuid) -> Vec<ClarificationFileDto> {
    files
        .iter()
        .map(|file| file_dto(file, staff_file_preview_url(asset_id, submission_id, file.id)))
        .collect()
}

fn public_files(files: &[FileRow], token: &str, kind: &str) -> Vec<ClarificationFileDto> {
    files
        .iter()
        .filter(|file| file.kind == kind)
        .map(|file| file_dto(file, public_file_preview_url(token, file.id)))
        .collect()
}

fn clarification_row_to_staff_dto(
    row: ClarificationRow,
    files: Option<Vec<ClarificationFileDto>>,
) -> StaffClarificationDto {
    StaffClarificationDto {
        criterion_ids: parse_string_list(&row.criterion_ids),
        id: row.id,
        submission_id: row.submission_id,
        workspace_id: row.workspace_id,
        asset_id: row.asset_id,
        recipient_phone: row.recipient_phone,
        recipient_name: row.recipient_name,
        officer_user_id: row.officer_user_id,
        officer_name: row.officer_name,
        officer_message: row.officer_message,
        reply_text: row.reply_text,
        reply_file_ids: parse_uuid_list(&row.reply_file_ids),
        status: row.status,
        expires_at: row.expires_at,
        submitted_at: row.submitted_at,
        created_at: row.created_at,
        viewed_at: row.viewed_at,
        files,
    }
}

async fn load_staff_clarification(workspace_id: Uuid, clarification_id: Uuid) -> Result<ClarificationRow, AppError> {
    let row: Option<ClarificationRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, token_hash, status, recipient_phone, recipient_name,
                officer_user_id, officer_name, officer_message, reply_text, reply_file_ids::text AS reply_file_ids,
                criterion_ids::text AS criterion_ids, expires_at, submitted_at, viewed_at, created_at
         FROM submission_clarifications
         WHERE id = {clarification_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<ClarificationRow>()
    .await
    .map_err(|_| AppError::InternalError)?;
    row.ok_or(AppError::ClarificationNotFound)
}

pub async fn list_clarifications(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<ClarificationListDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let asset = load_asset_scope(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_project_access(auth, &asset)?;
    let submission = load_submission_state(auth.workspace_id, asset_id, submission_id)
        .await?
        .ok_or(AppError::SubmissionNotFound)?;

    let rows: Vec<ClarificationRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, token_hash, status, recipient_phone, recipient_name,
                officer_user_id, officer_name, officer_message, reply_text, reply_file_ids::text AS reply_file_ids,
                criterion_ids::text AS criterion_ids, expires_at, submitted_at, viewed_at, created_at
         FROM submission_clarifications
         WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {auth.workspace_id}
         ORDER BY created_at DESC, id DESC"
    )
    .select_as::<ClarificationRow>()
    .await
    .map_err(|_| AppError::InternalError)?;

    let mut clarifications = Vec::with_capacity(rows.len());
    for row in rows {
        let reply_ids = parse_uuid_list(&row.reply_file_ids);
        let files = load_clarification_files(row.id).await?;
        let files: Vec<FileRow> = files
            .into_iter()
            .filter(|file| file.kind == "guidance" || reply_ids.contains(&file.id))
            .collect();
        let files = staff_files(&files, submission.asset_id, submission.id);
        clarifications.push(clarification_row_to_staff_dto(row, Some(files)));
    }
    Ok(ClarificationListDto { clarifications })
}

pub async fn get_review_state(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<ReviewStateDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let asset = load_asset_scope(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_project_access(auth, &asset)?;
    let submission = load_submission_state(auth.workspace_id, asset_id, submission_id)
        .await?
        .ok_or(AppError::SubmissionNotFound)?;
    let owner_id = submission.review_owner_id.unwrap_or(auth.id);
    build_review_state(auth, asset_id, submission_id, owner_id, submission.stage_tag_id).await
}

fn normalize_recipient_name(raw: Option<&str>) -> Result<String, AppError> {
    let trimmed = raw.unwrap_or_default().trim();
    if trimmed.is_empty() {
        return Ok("Respondent".to_owned());
    }
    if trimmed.len() > MAX_NAME_BYTES {
        return Err(AppError::InvalidInformationRequest);
    }
    Ok(trimmed.to_owned())
}

fn normalize_recipient_phone(raw: Option<&str>) -> Result<String, AppError> {
    let trimmed = raw.unwrap_or_default().trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() < 7 || trimmed.len() > 32 {
        return Err(AppError::InvalidInformationRequest);
    }
    if !trimmed
        .chars()
        .all(|character| character.is_ascii_digit() || matches!(character, '+' | ' ' | '-'))
    {
        return Err(AppError::InvalidInformationRequest);
    }
    Ok(trimmed.to_owned())
}

async fn resolve_criteria(asset_id: Uuid, raw: Option<&[String]>) -> Result<Vec<String>, AppError> {
    let settings = crate::services::discussion::load_settings(asset_id).await?;
    let available: Vec<String> = settings
        .review_criteria
        .iter()
        .map(|criterion| criterion.id.trim().to_owned())
        .filter(|id| !id.is_empty())
        .collect();
    let requested: Vec<String> = raw.unwrap_or(&[]).iter().map(|id| id.trim().to_owned()).collect();
    if requested.is_empty() {
        return Ok(available);
    }
    let mut seen = HashSet::new();
    let mut resolved = Vec::with_capacity(requested.len());
    for id in requested {
        if id.is_empty() || !seen.insert(id.clone()) || !available.contains(&id) {
            return Err(AppError::InvalidReviewCriterion);
        }
        resolved.push(id);
    }
    Ok(resolved)
}

async fn lock_and_validate_submission(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    expected_revision: i64,
) -> Result<Result<(String, Option<Uuid>, i64), AppError>, laravel::Error> {
    let locked: Option<ReviewLockRow> = db::query!(
        "SELECT status, review_stage, review_revision, review_owner_id, anonymized_at
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {auth.workspace_id}
         FOR UPDATE"
    )
    .select_one_as::<ReviewLockRow>()
    .await?;
    let Some(row) = locked else {
        return Ok(Err(AppError::SubmissionNotFound));
    };
    if row.anonymized_at.is_some() {
        return Ok(Err(AppError::SubmissionAnonymized));
    }
    if matches!(row.review_stage.as_str(), "approved" | "rejected" | "reviewed")
        || matches!(row.status.as_str(), "approved" | "rejected")
    {
        return Ok(Err(AppError::ReviewFinal));
    }
    if row.review_revision != expected_revision {
        return Ok(Err(AppError::ReviewConflict));
    }
    if let Some(owner) = row.review_owner_id
        && owner != auth.id
    {
        return Ok(Err(AppError::ReviewNotOwner));
    }
    if !matches!(row.review_stage.as_str(), "in_review" | "reply_received") {
        return Ok(Err(AppError::ReviewNotStarted));
    }
    Ok(Ok((row.status, row.review_owner_id, row.review_revision)))
}

fn validate_create_fields(input: &CreateClarificationRequest) -> Result<(i64, String, String, String, i64), AppError> {
    let expected_revision = input.expected_revision.ok_or(AppError::InvalidInformationRequest)?;
    let message = input.officer_message.as_deref().unwrap_or_default().trim().to_owned();
    if message.is_empty() || message.len() > MAX_MESSAGE_BYTES {
        return Err(AppError::InvalidInformationRequest);
    }
    let recipient_name = normalize_recipient_name(input.recipient_name.as_deref())?;
    let recipient_phone = normalize_recipient_phone(input.recipient_phone.as_deref())?;
    let ttl_days = match input.ttl_days.unwrap_or(0) {
        0 => DEFAULT_TTL_DAYS,
        days if (1..=MAX_TTL_DAYS).contains(&days) => days,
        _ => return Err(AppError::InvalidInformationRequest),
    };
    if let Some(attachments) = input.attachment_ids.as_deref() {
        let mut seen = HashSet::new();
        for attachment in attachments {
            if !seen.insert(*attachment) {
                return Err(AppError::InvalidInformationRequest);
            }
        }
    }
    Ok((expected_revision, message, recipient_name, recipient_phone, ttl_days))
}

async fn load_stage_tag(auth: &AuthUser, asset_id: Uuid, tag_id: Uuid) -> Result<Option<StageTagRow>, AppError> {
    db::query!(
        "SELECT id, name, color, position, active, require_note, pause_sla
         FROM stage_tags
         WHERE id = {tag_id} AND workspace_id = {auth.workspace_id} AND asset_id = {asset_id}"
    )
    .select_one_as::<StageTagRow>()
    .await
    .map_err(|_| AppError::StageTagsUnavailable)
}

async fn prepare_attachments(auth: &AuthUser, attachment_ids: &[Uuid]) -> Result<Vec<PreparedAttachment>, AppError> {
    let mut prepared = Vec::with_capacity(attachment_ids.len());
    for attachment_id in attachment_ids {
        let row: Option<LibraryFileRow> = db::query!(
            "SELECT id, project_id, original_name, mime_type, size_bytes, storage_path
             FROM library_assets
             WHERE id = {attachment_id} AND workspace_id = {auth.workspace_id} AND deleted_at IS NULL"
        )
        .select_one_as::<LibraryFileRow>()
        .await
        .map_err(|_| AppError::InvalidInformationRequest)?;
        let Some(row) = row else {
            return Err(AppError::InvalidInformationRequest);
        };
        if row.project_id != Uuid::nil() && !auth.can_access_project(row.project_id) {
            return Err(AppError::InvalidInformationRequest);
        }
        let path = library_storage_file_path(&row.storage_path).ok_or(AppError::InvalidInformationRequest)?;
        let bytes = std::fs::read(&path).map_err(|_| AppError::InvalidInformationRequest)?;
        let extension = Path::new(&row.storage_path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(extension_for_mime_from_extension)
            .unwrap_or_else(|| extension_for_mime(&row.mime_type));
        prepared.push(PreparedAttachment {
            file_id: laravel::str::uuid7(),
            library_asset_id: row.id,
            original_filename: sanitize_original_filename(&row.original_name),
            file_size: if row.size_bytes >= 0 {
                row.size_bytes
            } else {
                i64::try_from(bytes.len()).unwrap_or(0)
            },
            mime_type: row
                .mime_type
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase(),
            extension,
            bytes,
        });
    }
    Ok(prepared)
}

fn extension_for_mime_from_extension(raw: &str) -> String {
    let lowered = raw.trim().to_ascii_lowercase();
    match lowered.as_str() {
        "jpeg" => "jpg".to_owned(),
        other => other.to_owned(),
    }
}

fn expand_clarification_criteria(raw: &str, all_criteria: &[String]) -> Vec<String> {
    let parsed: Vec<String> = serde_json::from_str::<Vec<String>>(raw)
        .unwrap_or_default()
        .into_iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect();
    if parsed.is_empty() {
        return all_criteria.to_vec();
    }
    let mut seen = HashSet::new();
    parsed
        .into_iter()
        .filter(|criterion_id| all_criteria.contains(criterion_id) && seen.insert(criterion_id.clone()))
        .collect()
}

async fn build_review_state(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    owner_id: Uuid,
    stage_tag_id: Option<Uuid>,
) -> Result<ReviewStateDto, AppError> {
    let submission = load_submission_state(auth.workspace_id, asset_id, submission_id)
        .await?
        .ok_or(AppError::SubmissionNotFound)?;
    let owner = load_user_contact(owner_id).await;
    let owner_name = owner
        .as_ref()
        .map(|row| row.name.clone())
        .unwrap_or_else(|| "Petugas".to_owned());
    let owner_email = owner.map(|row| row.email);
    let blocking_requests: i64 = db::query!(
        "SELECT count(*) FROM submission_clarifications
         WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {auth.workspace_id}
           AND status = 'pending'"
    )
    .scalar::<i64>()
    .await
    .ok()
    .flatten()
    .unwrap_or(0);
    let stage_tag = match stage_tag_id {
        Some(tag_id) => load_stage_tag(auth, asset_id, tag_id).await?.map(|tag| StageTagDto {
            id: tag.id,
            name: tag.name,
            color: tag.color,
            position: tag.position,
            active: tag.active,
            require_note: tag.require_note,
            pause_sla: tag.pause_sla,
            in_use: None,
        }),
        None => None,
    };
    let sla = ticket_sla::evaluate_ticket_sla_for_submission(auth.workspace_id, asset_id, submission_id).await;
    let page_settings = discussion::load_settings(asset_id).await.unwrap_or_default();
    let mut criteria_values = Vec::new();
    for criterion in &page_settings.review_criteria {
        let mut item = serde_json::Map::new();
        item.insert("id".to_owned(), serde_json::Value::String(criterion.id.clone()));
        item.insert("label".to_owned(), serde_json::Value::String(criterion.label.clone()));
        if !criterion.field_ids.is_empty() {
            item.insert(
                "field_ids".to_owned(),
                serde_json::to_value(&criterion.field_ids).unwrap_or_else(|_| serde_json::json!([])),
            );
        }
        if let Some(allow_not_applicable) = criterion.allow_not_applicable {
            item.insert(
                "allow_not_applicable".to_owned(),
                serde_json::Value::Bool(allow_not_applicable),
            );
        }
        criteria_values.push(serde_json::Value::Object(item));
    }
    #[derive(db::FromRow)]
    struct DraftFieldsRow {
        fields: String,
    }
    let draft_fields: Option<DraftFieldsRow> =
        db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<DraftFieldsRow>()
            .await
            .ok()
            .flatten();
    let fields: Vec<FieldDto> = draft_fields
        .and_then(|row| serde_json::from_str::<Vec<FieldDto>>(&row.fields).ok())
        .unwrap_or_default();
    let mut evidence_values = Vec::new();
    for field in &fields {
        let field_id = field.id.trim();
        let field_type = field.field_type.trim().to_ascii_lowercase();
        if field_id.is_empty() || !crate::services::pages::is_input_field(&field_type) || field_type == "pin" {
            continue;
        }
        let label = if field.label.trim().is_empty() {
            field_id.to_owned()
        } else {
            field.label.trim().to_owned()
        };
        let criterion_ids: Vec<String> = page_settings
            .review_criteria
            .iter()
            .filter(|criterion| criterion.field_ids.is_empty() || criterion.field_ids.iter().any(|id| id == field_id))
            .map(|criterion| criterion.id.clone())
            .collect();
        let mut entry = serde_json::Map::new();
        if !criterion_ids.is_empty() {
            entry.insert(
                "criterion_ids".to_owned(),
                serde_json::to_value(&criterion_ids).unwrap_or_else(|_| serde_json::json!([])),
            );
        }
        entry.insert("id".to_owned(), serde_json::Value::String(format!("answer:{field_id}")));
        entry.insert("label".to_owned(), serde_json::Value::String(label.clone()));
        entry.insert("field_id".to_owned(), serde_json::Value::String(field_id.to_owned()));
        evidence_values.push(serde_json::Value::Object(entry));
        if field.master_id.is_some() {
            let mut master_entry = serde_json::Map::new();
            if !criterion_ids.is_empty() {
                master_entry.insert(
                    "criterion_ids".to_owned(),
                    serde_json::to_value(&criterion_ids).unwrap_or_else(|_| serde_json::json!([])),
                );
            }
            master_entry.insert("id".to_owned(), serde_json::Value::String(format!("master:{field_id}")));
            master_entry.insert("label".to_owned(), serde_json::Value::String(label));
            master_entry.insert("field_id".to_owned(), serde_json::Value::String(field_id.to_owned()));
            evidence_values.push(serde_json::Value::Object(master_entry));
        }
    }
    let workspace_id = auth.workspace_id;
    let all_criterion_ids: Vec<String> = page_settings
        .review_criteria
        .iter()
        .map(|criterion| criterion.id.clone())
        .collect();
    #[derive(db::FromRow)]
    struct ReviewClarificationRow {
        id: Uuid,
        criterion_ids: String,
        status: String,
        submitted_at: Option<Timestamp>,
    }
    let review_clarifications: Vec<ReviewClarificationRow> = db::query!(
        "SELECT id, criterion_ids::text AS criterion_ids, status, submitted_at
         FROM submission_clarifications
         WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<ReviewClarificationRow>()
    .await
    .unwrap_or_default();
    let mut criteria_by_clarification: BTreeMap<Uuid, Vec<String>> = BTreeMap::new();
    let mut reply_evidence = Vec::new();
    let mut required_evidence: BTreeMap<String, String> = BTreeMap::new();
    for clarification in &review_clarifications {
        let criteria = expand_clarification_criteria(&clarification.criterion_ids, &all_criterion_ids);
        criteria_by_clarification.insert(clarification.id, criteria.clone());
        if clarification.status != "submitted" && clarification.submitted_at.is_none() {
            continue;
        }
        let reply_id = format!("reply:{}", clarification.id);
        let mut entry = serde_json::Map::new();
        if !criteria.is_empty() {
            entry.insert(
                "criterion_ids".to_owned(),
                serde_json::to_value(&criteria).unwrap_or_else(|_| serde_json::json!([])),
            );
        }
        entry.insert("id".to_owned(), serde_json::Value::String(reply_id.clone()));
        entry.insert(
            "label".to_owned(),
            serde_json::Value::String("Balasan klarifikasi".to_owned()),
        );
        reply_evidence.push(serde_json::Value::Object(entry));
        for criterion_id in &criteria {
            required_evidence.insert(criterion_id.clone(), reply_id.clone());
        }
    }
    #[derive(db::FromRow)]
    struct ReviewClarificationFileRow {
        id: Uuid,
        clarification_id: Uuid,
        original_filename: String,
    }
    let review_files: Vec<ReviewClarificationFileRow> = db::query!(
        "SELECT id, clarification_id, original_filename
         FROM clarification_files
         WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND deleted_at IS NULL
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<ReviewClarificationFileRow>()
    .await
    .unwrap_or_default();
    for file in review_files {
        let criteria = criteria_by_clarification
            .get(&file.clarification_id)
            .cloned()
            .unwrap_or_else(|| all_criterion_ids.clone());
        let trimmed_label = file.original_filename.trim();
        let label = if trimmed_label.is_empty() {
            "Lampiran".to_owned()
        } else {
            trimmed_label.to_owned()
        };
        let mut entry = serde_json::Map::new();
        if !criteria.is_empty() {
            entry.insert(
                "criterion_ids".to_owned(),
                serde_json::to_value(&criteria).unwrap_or_else(|_| serde_json::json!([])),
            );
        }
        entry.insert("id".to_owned(), serde_json::Value::String(format!("file:{}", file.id)));
        entry.insert("label".to_owned(), serde_json::Value::String(label));
        evidence_values.push(serde_json::Value::Object(entry));
    }
    evidence_values.extend(reply_evidence);
    #[derive(db::FromRow)]
    struct ReviewCheckRow {
        criterion_id: String,
        result: String,
        evidence: String,
        note: String,
        checked_by: Option<Uuid>,
        checked_at: Timestamp,
        evidence_revision: i64,
        invalidated: bool,
    }
    let stored_checks: Vec<ReviewCheckRow> = db::query!(
        "SELECT criterion_id, result, evidence::text AS evidence, note, checked_by, checked_at,
                evidence_revision, invalidated
         FROM submission_review_checks
         WHERE submission_id = {submission_id}
         ORDER BY checked_at ASC, criterion_id ASC"
    )
    .select_as::<ReviewCheckRow>()
    .await
    .unwrap_or_default();
    let checks: Vec<serde_json::Value> = stored_checks
        .into_iter()
        .map(|row| {
            let evidence: Vec<String> = serde_json::from_str(&row.evidence).unwrap_or_default();
            let mut entry = serde_json::Map::new();
            entry.insert("criterion_id".to_owned(), serde_json::Value::String(row.criterion_id));
            entry.insert("result".to_owned(), serde_json::Value::String(row.result));
            entry.insert(
                "evidence".to_owned(),
                serde_json::to_value(evidence).unwrap_or_default(),
            );
            entry.insert("note".to_owned(), serde_json::Value::String(row.note));
            if let Some(checked_by) = row.checked_by {
                entry.insert(
                    "checked_by".to_owned(),
                    serde_json::Value::String(checked_by.to_string()),
                );
            }
            entry.insert(
                "checked_at".to_owned(),
                serde_json::to_value(row.checked_at).unwrap_or(serde_json::Value::Null),
            );
            entry.insert(
                "evidence_revision".to_owned(),
                serde_json::Value::from(row.evidence_revision),
            );
            entry.insert("invalidated".to_owned(), serde_json::Value::Bool(row.invalidated));
            serde_json::Value::Object(entry)
        })
        .collect();
    Ok(ReviewStateDto {
        required_evidence,
        revision: submission.review_revision,
        data_revision: submission.review_revision,
        stage: submission.review_stage,
        status: submission.status,
        owner_id: owner_id.to_string(),
        owner_name,
        owner_email,
        checks,
        criteria: criteria_values,
        evidence: evidence_values,
        blocking_requests,
        reason: submission.review_reason,
        can_take_over: false,
        can_delegate: false,
        checked_in: false,
        can_act: true,
        current_actor_id: auth.id.to_string(),
        can_notify_applicant: applicant_notification_target(auth.workspace_id, asset_id, submission_id)
            .await
            .is_some(),
        identity_source: "session".to_owned(),
        stage_tag,
        sla,
    })
}

pub async fn create_clarification(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    input: CreateClarificationRequest,
) -> Result<CreateClarificationResponseDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    require_approval_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) || !auth.has_permission(PERM_APPROVE) {
        return Err(AppError::Forbidden);
    }
    let asset = load_asset_scope(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_project_access(auth, &asset)?;
    let (expected_revision, message, recipient_name, recipient_phone, ttl_days) = validate_create_fields(&input)?;
    let submission = load_submission_state(auth.workspace_id, asset_id, submission_id)
        .await?
        .ok_or(AppError::SubmissionNotFound)?;
    if submission.anonymized_at.is_some() {
        return Err(AppError::SubmissionAnonymized);
    }
    if matches!(submission.review_stage.as_str(), "approved" | "rejected" | "reviewed")
        || matches!(submission.status.as_str(), "approved" | "rejected")
    {
        return Err(AppError::ReviewFinal);
    }
    if submission.review_revision != expected_revision {
        return Err(AppError::ReviewConflict);
    }
    if let Some(owner) = submission.review_owner_id
        && owner != auth.id
    {
        return Err(AppError::ReviewNotOwner);
    }
    if !matches!(submission.review_stage.as_str(), "in_review" | "reply_received") {
        return Err(AppError::ReviewNotStarted);
    }

    let stage_tag_id = input.stage_tag_id;
    if let Some(tag_id) = stage_tag_id
        && load_stage_tag(auth, asset_id, tag_id).await?.is_none()
    {
        return Err(AppError::InvalidInformationRequest);
    }
    let resolved_criteria = resolve_criteria(asset_id, input.criterion_ids.as_deref()).await?;
    let attachment_ids = input.attachment_ids.clone().unwrap_or_default();
    let prepared = prepare_attachments(auth, &attachment_ids).await?;

    let clarification_id = laravel::str::uuid7();
    let token = generate_clarification_token()?;
    let token_hash = hash_clarification_token(&token);
    let now_ts = laravel::now().timestamp();
    let expires_at = now_ts.plus((ttl_days * 24).hours());

    let mut written_paths: Vec<String> = Vec::new();
    let mut guidance_rows: Vec<PendingGuidanceFile> = Vec::with_capacity(prepared.len());
    for attachment in &prepared {
        let storage_path = storage_path_for(clarification_id, attachment.file_id, &attachment.extension);
        if store_clarification_blob(&storage_path, &attachment.bytes).is_err() {
            cleanup_blobs(&written_paths);
            return Err(AppError::ClarificationCreateFailed);
        }
        written_paths.push(storage_path.clone());
        guidance_rows.push(PendingGuidanceFile {
            file_id: attachment.file_id,
            library_asset_id: attachment.library_asset_id,
            original_filename: attachment.original_filename.clone(),
            file_size: attachment.file_size,
            mime_type: attachment.mime_type.clone(),
            storage_path,
        });
    }

    let officer_name = load_user_contact(auth.id)
        .await
        .map(|row| row.name)
        .unwrap_or_else(|| "Petugas".to_owned());
    let workspace_id = auth.workspace_id;
    let officer_user_id = auth.id;
    let criterion_ids_json =
        serde_json::to_value(&resolved_criteria).unwrap_or_else(|_| serde_json::Value::Array(Vec::new()));
    let reply_file_ids_json = serde_json::Value::Array(Vec::new());
    let expires_at_param = expires_at;

    let outcome: Result<Result<(), AppError>, laravel::Error> = db::transaction(async |_| {
        if let Err(error) = lock_and_validate_submission(auth, asset_id, submission_id, expected_revision).await? {
            return Ok(Err(error));
        }
        let inserted = db::query!(
            "INSERT INTO submission_clarifications
             (id, workspace_id, asset_id, submission_id, token_hash, status, recipient_phone, recipient_name,
              officer_user_id, officer_name, officer_message, reply_text, reply_file_ids, criterion_ids,
              expires_at, created_at, updated_at)
             VALUES ({clarification_id}, {workspace_id}, {asset_id}, {submission_id}, {token_hash}, 'pending',
                     {recipient_phone}, {recipient_name}, {officer_user_id}, {officer_name}, {message}, '',
                     {reply_file_ids_json}, {criterion_ids_json}, {expires_at_param}, {now_ts}, {now_ts})"
        )
        .insert()
        .await;
        if inserted.is_err() {
            return Ok(Err(AppError::ClarificationCreateFailed));
        }
        for guidance in &guidance_rows {
            let file_id = guidance.file_id;
            let library_asset_id = Some(guidance.library_asset_id);
            let original_filename = &guidance.original_filename;
            let file_size = guidance.file_size;
            let mime_type = &guidance.mime_type;
            let storage_path = &guidance.storage_path;
            let inserted = db::query!(
                "INSERT INTO clarification_files
                 (id, workspace_id, asset_id, submission_id, clarification_id, kind, uploaded_by_public,
                  library_asset_id, original_filename, file_size, mime_type, storage_path, created_at, updated_at)
                 VALUES ({file_id}, {workspace_id}, {asset_id}, {submission_id}, {clarification_id}, 'guidance', false,
                         {library_asset_id}, {original_filename}, {file_size}, {mime_type}, {storage_path}, now(), now())"
            )
            .insert()
            .await;
            if inserted.is_err() {
                return Ok(Err(AppError::ClarificationCreateFailed));
            }
        }
        let updated: Option<Uuid> = if let Some(tag_id) = stage_tag_id {
            db::query!(
                "UPDATE submissions
                 SET review_stage = 'waiting_for_sender', review_revision = review_revision + 1,
                     review_owner_id = COALESCE(review_owner_id, {officer_user_id}), stage_tag_id = {tag_id},
                     updated_at = now()
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                   AND review_revision = {expected_revision}
                 RETURNING id"
            )
            .update_returning_as::<Uuid>()
            .await?
        } else {
            db::query!(
                "UPDATE submissions
                 SET review_stage = 'waiting_for_sender', review_revision = review_revision + 1,
                     review_owner_id = COALESCE(review_owner_id, {officer_user_id}), updated_at = now()
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                   AND review_revision = {expected_revision}
                 RETURNING id"
            )
            .update_returning_as::<Uuid>()
            .await?
        };
        if updated.is_none() {
            return Ok(Err(AppError::ReviewConflict));
        }
        Ok(Ok(()))
    })
    .await;

    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            cleanup_blobs(&written_paths);
            return Err(error);
        }
        Err(_) => {
            cleanup_blobs(&written_paths);
            return Err(AppError::ClarificationCreateFailed);
        }
    }

    ticket_sla::sync_ticket_sla_state(workspace_id, asset_id, submission_id).await;
    let link = match public_clarification_link(&token) {
        Ok(link) => link,
        Err(error) => return Err(error),
    };
    if let Some((email, receipt_number, form_title)) =
        applicant_notification_target(workspace_id, asset_id, submission_id).await
    {
        let officer_name = load_user_contact(officer_user_id)
            .await
            .map(|row| row.name)
            .unwrap_or_else(|| "Petugas".to_owned());
        let display_recipient_name = if recipient_name.trim().is_empty() {
            "Respondent".to_owned()
        } else {
            recipient_name.clone()
        };
        send_clarification_email(
            workspace_id,
            Some(officer_user_id),
            email,
            form_title,
            receipt_number,
            officer_name,
            display_recipient_name,
            recipient_phone.clone(),
            message.clone(),
            link.clone(),
        )
        .await;
    }

    let row = load_staff_clarification(workspace_id, clarification_id).await?;
    let files = load_clarification_files(clarification_id).await?;
    let files = staff_files(&files, asset_id, submission_id);
    let updated_submission = load_submission_state(workspace_id, asset_id, submission_id)
        .await?
        .ok_or(AppError::SubmissionNotFound)?;
    let effective_owner = updated_submission.review_owner_id.unwrap_or(auth.id);
    let review_state = build_review_state(
        auth,
        asset_id,
        submission_id,
        effective_owner,
        updated_submission.stage_tag_id,
    )
    .await?;
    let _ = audit::record_for(
        auth,
        "clarification_requested",
        "submission",
        &submission_id.to_string(),
        serde_json::json!({
            "clarification_id": clarification_id,
            "asset_id": asset_id,
            "ttl_days": ttl_days,
            "attachment_count": guidance_rows.len(),
        }),
    )
    .await;

    Ok(CreateClarificationResponseDto {
        clarification: clarification_row_to_staff_dto(row, Some(files)),
        token,
        link,
        review_state,
    })
}

#[derive(db::FromRow)]
struct ApplicantEmailRow {
    receipt_number: String,
    title: String,
    answers: String,
    fields: Option<String>,
}

async fn applicant_notification_target(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Option<(String, String, String)> {
    let settings = notifications::load_settings_for_workspace(workspace_id).await.ok()?;
    if !settings.respondent_receipt_enabled {
        return None;
    }
    let signing_key = laravel::config().app.key.clone().unwrap_or_default();
    if signing_key.trim().len() < 32 {
        return None;
    }
    let row: Option<ApplicantEmailRow> = db::query!(
        "SELECT s.receipt_number, a.title, s.answers::text AS answers,
                COALESCE(v.fields_snapshot::text, d.fields::text) AS fields
         FROM submissions s
         JOIN assets a ON a.id = s.asset_id AND a.workspace_id = s.workspace_id
         LEFT JOIN asset_published_versions v ON v.asset_id = s.asset_id AND v.version = s.version
         LEFT JOIN asset_drafts d ON d.asset_id = s.asset_id
         WHERE s.id = {submission_id} AND s.asset_id = {asset_id} AND s.workspace_id = {workspace_id}
         LIMIT 1"
    )
    .select_one_as::<ApplicantEmailRow>()
    .await
    .ok()
    .flatten();
    let row = row?;
    let fields: Vec<FieldDto> = row
        .fields
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();
    let answers: BTreeMap<String, SubmissionAnswerDto> = serde_json::from_str(&row.answers).unwrap_or_default();
    let email = notifications::respondent_email_from_answers(&fields, &answers)?;
    Some((email, row.receipt_number, row.title))
}

#[allow(clippy::too_many_arguments)]
async fn send_clarification_email(
    workspace_id: Uuid,
    sender_user_id: Option<Uuid>,
    recipient: String,
    form_title: String,
    receipt_number: String,
    officer_name: String,
    respondent_name: String,
    respondent_phone: String,
    officer_message: String,
    link: String,
) {
    let templates = message_templates::templates_for_workspace(workspace_id).await;
    let template = templates
        .into_iter()
        .find(|template| template.group == "clarification_dispatched" || template.id == "clarification_dispatched")
        .or_else(|| {
            message_templates::stock_templates()
                .into_iter()
                .find(|template| template.group == "clarification_dispatched")
        })
        .unwrap_or(TemplateDto {
            id: "clarification_dispatched".to_owned(),
            group: "clarification_dispatched".to_owned(),
            name: "Klarifikasi dikirim".to_owned(),
            subject: "Permintaan klarifikasi: {{form_title}} (#{{receipt_number}})".to_owned(),
            body: "Halo {{respondent_name}},\n\nPetugas {{officer_name}} mengirimkan permintaan klarifikasi untuk {{form_title}} (#{{receipt_number}}).\n\nPesan:\n{{officer_message}}\n\nKontak terdaftar: {{respondent_phone}}\n\nTanggapi melalui: {{response_url}}".to_owned(),
        });
    let mut values = BTreeMap::new();
    values.insert("form_title".to_owned(), form_title);
    values.insert("receipt_number".to_owned(), receipt_number);
    values.insert("officer_name".to_owned(), officer_name);
    values.insert("respondent_name".to_owned(), respondent_name);
    values.insert("respondent_phone".to_owned(), respondent_phone);
    values.insert("officer_message".to_owned(), officer_message);
    values.insert("response_url".to_owned(), link);
    let subject = notifications::sanitize_subject(&message_templates::render_subject(&template.subject, &values));
    let body_text = message_templates::render_body(&template.id, &template.body, &values);
    if subject.trim().is_empty() || body_text.trim().is_empty() {
        return;
    }
    let input = EnqueueEmailInput {
        recipient,
        subject,
        body_html: message_templates::render_email_html(&body_text),
        body_text: Some(body_text),
        purpose: Some("clarification_dispatched".to_owned()),
    };
    if let Err(error) = notifications::enqueue_for_workspace(workspace_id, sender_user_id, input).await {
        tracing::warn!(%error, "clarification email could not be enqueued");
    }
}

#[derive(db::FromRow)]
struct ClarificationReplyEmailRow {
    receipt_number: String,
    title: String,
    review_owner_id: Option<Uuid>,
}

fn push_unique_recipient(recipients: &mut Vec<String>, seen: &mut HashSet<String>, raw: &str) {
    let candidate = raw.trim().to_ascii_lowercase();
    if candidate.is_empty() || !notifications::validate_email(&candidate) || !seen.insert(candidate.clone()) {
        return;
    }
    recipients.push(candidate);
}

async fn clarification_reply_recipients(
    workspace_id: Uuid,
    asset_id: Uuid,
    review_owner_id: Option<Uuid>,
) -> Vec<String> {
    let mut recipients = Vec::new();
    let mut seen = HashSet::new();
    if let Some(owner_id) = review_owner_id
        && let Some(owner) = load_user_contact(owner_id).await
    {
        push_unique_recipient(&mut recipients, &mut seen, &owner.email);
    }
    if let Ok(page_settings) = discussion::load_settings(asset_id).await {
        for officer in page_settings.officers.iter().filter(|officer| officer.active) {
            push_unique_recipient(&mut recipients, &mut seen, &officer.email);
        }
    }
    if recipients.is_empty() {
        for email in notifications::officer_notification_recipients(workspace_id).await {
            push_unique_recipient(&mut recipients, &mut seen, &email);
        }
    }
    recipients
}

async fn notify_clarification_replied(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    respondent_name: String,
    reply_text: String,
    file_count: i64,
) {
    let Ok(settings) = notifications::load_settings_for_workspace(workspace_id).await else {
        return;
    };
    if !settings.officer_notifications_enabled {
        return;
    }
    let context: Option<ClarificationReplyEmailRow> = db::query!(
        "SELECT s.receipt_number, a.title, s.review_owner_id
         FROM submissions s
         JOIN assets a ON a.id = s.asset_id AND a.workspace_id = s.workspace_id
         WHERE s.id = {submission_id} AND s.asset_id = {asset_id} AND s.workspace_id = {workspace_id}
         LIMIT 1"
    )
    .select_one_as::<ClarificationReplyEmailRow>()
    .await
    .ok()
    .flatten();
    let Some(context) = context else {
        return;
    };
    let recipients = clarification_reply_recipients(workspace_id, asset_id, context.review_owner_id).await;
    if recipients.is_empty() {
        return;
    }
    let templates = message_templates::templates_for_workspace(workspace_id).await;
    let template = templates
        .into_iter()
        .find(|template| template.group == "clarification_replied" || template.id == "clarification_replied")
        .or_else(|| {
            message_templates::stock_templates()
                .into_iter()
                .find(|template| template.group == "clarification_replied")
        })
        .unwrap_or(TemplateDto {
            id: "clarification_replied".to_owned(),
            group: "clarification_replied".to_owned(),
            name: "Balasan klarifikasi".to_owned(),
            subject: "Balasan klarifikasi diterima: {{form_title}} (#{{receipt_number}})".to_owned(),
            body: "Halo,\n\nBalasan klarifikasi dari {{respondent_name}} untuk {{form_title}} (#{{receipt_number}}) telah diterima dengan {{file_count}} berkas.\n\nBalasan:\n{{reply_text}}\n\nLihat di: {{response_url}}".to_owned(),
        });
    let respondent_name = if respondent_name.trim().is_empty() {
        "Respondent".to_owned()
    } else {
        respondent_name.trim().to_owned()
    };
    let reply_text = if reply_text.trim().is_empty() {
        "-".to_owned()
    } else {
        reply_text.trim().to_owned()
    };
    let response_url =
        notifications::absolute_app_url(&format!("/responses?asset={asset_id}&submission={submission_id}"));
    let mut values = BTreeMap::new();
    values.insert("form_title".to_owned(), context.title.trim().to_owned());
    values.insert("receipt_number".to_owned(), context.receipt_number.trim().to_owned());
    values.insert("respondent_name".to_owned(), respondent_name);
    values.insert("reply_text".to_owned(), reply_text);
    values.insert("file_count".to_owned(), file_count.to_string());
    values.insert("response_url".to_owned(), response_url);
    let subject = notifications::sanitize_subject(&message_templates::render_subject(&template.subject, &values));
    let body_text = message_templates::render_body(&template.id, &template.body, &values);
    if subject.trim().is_empty() || body_text.trim().is_empty() {
        return;
    }
    let body_html = message_templates::render_email_html(&body_text);
    for recipient in recipients {
        let input = EnqueueEmailInput {
            recipient,
            subject: subject.clone(),
            body_html: body_html.clone(),
            body_text: Some(body_text.clone()),
            purpose: Some("clarification_replied".to_owned()),
        };
        if let Err(error) = notifications::enqueue_for_workspace(workspace_id, None, input).await {
            tracing::warn!(%error, "clarification reply email could not be enqueued");
        }
    }
}

async fn resolve_public_clarification(token: &str) -> Result<PublicClarificationRow, AppError> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(AppError::ClarificationMissingToken);
    }
    if trimmed.len() > MAX_TOKEN_CHARS {
        return Err(AppError::ClarificationNotFound);
    }
    let token_hash = hash_clarification_token(trimmed);
    let row: Option<PublicClarificationRow> = db::query!(
        "SELECT c.id, c.workspace_id, c.asset_id, c.submission_id, c.status, c.recipient_phone, c.recipient_name,
                c.officer_name, c.officer_message, c.reply_text,
                c.reply_file_ids::text AS reply_file_ids, c.criterion_ids::text AS criterion_ids,
                c.expires_at, c.submitted_at, c.viewed_at, c.created_at,
                s.anonymized_at, a.deleted_at AS asset_deleted_at, a.title AS form_title, a.slug AS page_slug,
                s.receipt_number
         FROM submission_clarifications c
         JOIN submissions s ON s.id = c.submission_id
         JOIN assets a ON a.id = c.asset_id
         WHERE c.token_hash = {token_hash}
         LIMIT 1"
    )
    .select_one_as::<PublicClarificationRow>()
    .await
    .map_err(|_| AppError::ClarificationServerError)?;
    let Some(row) = row else {
        return Err(AppError::ClarificationNotFound);
    };
    if row.anonymized_at.is_some()
        || row.asset_deleted_at.is_some()
        || !matches!(row.status.as_str(), "pending" | "submitted")
    {
        return Err(AppError::ClarificationNotFound);
    }
    Ok(row)
}

fn effective_expiry_seconds(row: &PublicClarificationRow) -> i64 {
    let base = row.expires_at.as_second();
    if row.status == "submitted" {
        base.saturating_add(SUBMITTED_GRACE_SECONDS)
    } else {
        base
    }
}

fn ensure_public_not_expired(row: &PublicClarificationRow, now: Timestamp) -> Result<(), AppError> {
    if now.as_second() > effective_expiry_seconds(row) {
        return Err(AppError::ClarificationExpired);
    }
    Ok(())
}

fn ensure_public_pending_and_unexpired(row: &PublicClarificationRow, now: Timestamp) -> Result<(), AppError> {
    if row.status != "pending" {
        return Err(AppError::ClarificationAlreadyUsed);
    }
    if now.as_second() > row.expires_at.as_second() {
        return Err(AppError::ClarificationExpired);
    }
    Ok(())
}

async fn confirmation_template_for(workspace_id: Uuid) -> Option<TemplateDto> {
    let templates = message_templates::templates_for_workspace(workspace_id).await;
    templates
        .into_iter()
        .find(|template| template.group == "respondent_confirmation" || template.id == "respondent_confirmation")
        .or_else(|| {
            message_templates::stock_templates()
                .into_iter()
                .find(|template| template.group == "respondent_confirmation")
        })
}

fn public_reply_dto(row: &PublicClarificationRow, files: Vec<ClarificationFileDto>) -> PublicReplyDto {
    PublicReplyDto {
        id: row.id,
        status: row.status.clone(),
        form_title: row.form_title.trim().to_owned(),
        page_slug: row.page_slug.trim().to_owned(),
        receipt_number: row.receipt_number.trim().to_owned(),
        recipient_name: row.recipient_name.trim().to_owned(),
        recipient_phone: row.recipient_phone.trim().to_owned(),
        officer_name: row.officer_name.trim().to_owned(),
        officer_message: row.officer_message.clone(),
        created_at: row.created_at,
        expires_at: row.expires_at,
        submitted_at: row.submitted_at,
        reply_text: row.reply_text.clone(),
        files,
        officer_phone: String::new(),
    }
}

async fn build_public_reply_from_row(row: &PublicClarificationRow, token: &str) -> Result<PublicReplyDto, AppError> {
    let linked_ids = parse_uuid_list(&row.reply_file_ids);
    let files = load_clarification_files(row.id).await?;
    let reply_files: Vec<ClarificationFileDto> = files
        .iter()
        .filter(|file| file.kind == "reply" && linked_ids.contains(&file.id))
        .map(|file| file_dto(file, public_file_preview_url(token, file.id)))
        .collect();
    Ok(public_reply_dto(row, reply_files))
}

pub async fn get_public_clarification(token: &str, client_ip: &str) -> Result<PublicClarificationDto, AppError> {
    enforce_public_limit(
        &format!("clarification-detail:{client_ip}"),
        Limit::per_minute(DETAIL_RATE_LIMIT),
    )
    .await?;
    let row = resolve_public_clarification(token).await?;
    ensure_public_not_expired(&row, laravel::now().timestamp())?;
    let files = load_clarification_files(row.id).await?;
    let linked_ids = parse_uuid_list(&row.reply_file_ids);
    let reply_files: Vec<ClarificationFileDto> = files
        .iter()
        .filter(|file| file.kind == "reply" && linked_ids.contains(&file.id))
        .map(|file| file_dto(file, public_file_preview_url(token, file.id)))
        .collect();
    let guidance = public_files(&files, token, "guidance");
    let guidance_files = if guidance.is_empty() { None } else { Some(guidance) };
    let confirmation_template = confirmation_template_for(row.workspace_id).await;
    let reply = public_reply_dto(&row, reply_files);
    Ok(PublicClarificationDto {
        reply,
        is_new: row.viewed_at.is_none(),
        guidance_files,
        confirmation_template,
    })
}

pub async fn mark_public_clarification_viewed(token: &str, client_ip: &str) -> Result<ClarificationViewDto, AppError> {
    enforce_public_limit(
        &format!("clarification-view:{client_ip}"),
        Limit::per_minute(VIEW_RATE_LIMIT),
    )
    .await?;
    let row = resolve_public_clarification(token).await?;
    ensure_public_not_expired(&row, laravel::now().timestamp())?;
    let clarification_id = row.id;
    let updated: Option<Uuid> = db::query!(
        "UPDATE submission_clarifications
         SET viewed_at = now()
         WHERE id = {clarification_id} AND viewed_at IS NULL
         RETURNING id"
    )
    .update_returning_as::<Uuid>()
    .await
    .map_err(|_| AppError::ClarificationServerError)?;
    Ok(ClarificationViewDto {
        is_new: updated.is_some(),
    })
}

pub async fn upload_public_clarification_file(
    token: &str,
    client_ip: &str,
    uploaded: UploadedFile,
) -> Result<ClarificationFileDto, AppError> {
    enforce_public_limit(
        &format!("clarification-upload:{client_ip}"),
        Limit::per_minute(UPLOAD_RATE_LIMIT),
    )
    .await?;
    let row = resolve_public_clarification(token).await?;
    ensure_public_pending_and_unexpired(&row, laravel::now().timestamp())?;
    if uploaded.size() > MAX_FILE_BYTES as u64 {
        return Err(AppError::ClarificationFileTooLarge);
    }
    let bytes = uploaded
        .bytes()
        .await
        .map_err(|_| AppError::ClarificationUploadFailed)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(AppError::ClarificationFileTooLarge);
    }
    let (mime_type, extension) = detect_public_file(&bytes, uploaded.client_content_type(), uploaded.client_name())?;
    let original_filename = sanitize_original_filename(uploaded.client_name());
    let file_id = laravel::str::uuid7();
    let storage_path = storage_path_for(row.id, file_id, &extension);
    store_clarification_blob(&storage_path, &bytes).map_err(|_| AppError::ClarificationUploadFailed)?;
    let file_size = i64::try_from(bytes.len()).unwrap_or(0);
    let workspace_id = row.workspace_id;
    let asset_id = row.asset_id;
    let submission_id = row.submission_id;
    let clarification_id = row.id;
    let inserted = db::query!(
        "INSERT INTO clarification_files
         (id, workspace_id, asset_id, submission_id, clarification_id, kind, uploaded_by_public,
          library_asset_id, original_filename, file_size, mime_type, storage_path, created_at, updated_at)
         VALUES ({file_id}, {workspace_id}, {asset_id}, {submission_id}, {clarification_id}, 'reply', true,
                 NULL, {original_filename}, {file_size}, {mime_type}, {storage_path}, now(), now())"
    )
    .insert()
    .await;
    if inserted.is_err() {
        remove_clarification_blob(&storage_path);
        return Err(AppError::ClarificationUploadFailed);
    }
    Ok(ClarificationFileDto {
        file_id,
        original_filename,
        file_size,
        mime_type,
        preview_url: public_file_preview_url(token, file_id),
    })
}

pub async fn download_public_clarification_file(
    token: &str,
    file_id_raw: &str,
    client_ip: &str,
) -> Result<(FileRow, Vec<u8>), AppError> {
    enforce_public_limit(
        &format!("clarification-file:{client_ip}"),
        Limit::per_minute(FILE_RATE_LIMIT),
    )
    .await?;
    let row = resolve_public_clarification(token).await?;
    ensure_public_not_expired(&row, laravel::now().timestamp())?;
    let file_id = Uuid::parse_str(file_id_raw.trim()).map_err(|_| AppError::InvalidId)?;
    let file: Option<FileRow> = db::query!(
        "SELECT id, asset_id, submission_id, clarification_id, kind, original_filename, file_size, mime_type,
                storage_path
         FROM clarification_files
         WHERE id = {file_id} AND deleted_at IS NULL"
    )
    .select_one_as::<FileRow>()
    .await
    .map_err(|_| AppError::ClarificationServerError)?;
    let Some(file) = file else {
        return Err(AppError::ClarificationNotFound);
    };
    if file.clarification_id != row.id || file.asset_id != row.asset_id || file.submission_id != row.submission_id {
        return Err(AppError::Forbidden);
    }
    let path = storage_file_path(&file.storage_path).ok_or(AppError::ClarificationNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::ClarificationNotFound)?;
    Ok((file, bytes))
}

fn decode_reply_request(body: &[u8]) -> Result<(String, Vec<Uuid>), AppError> {
    if body.is_empty() || body.len() > 64 * 1024 {
        return Err(AppError::InvalidPayload);
    }
    let request: crate::dto::clarifications::PublicReplyRequest =
        serde_json::from_slice(body).map_err(|_| AppError::InvalidPayload)?;
    let reply_text = request.reply_text.unwrap_or_default().trim().to_owned();
    let mut file_ids = Vec::new();
    if let Some(raw_ids) = request.file_ids {
        for raw in raw_ids {
            let parsed = Uuid::parse_str(raw.trim()).map_err(|_| AppError::InvalidFileId)?;
            file_ids.push(parsed);
        }
    }
    if reply_text.is_empty() && file_ids.is_empty() {
        return Err(AppError::ValidationFailed {
            field: "reply_text".to_owned(),
            message: "Reply text or at least one file is required.".to_owned(),
        });
    }
    Ok((reply_text, file_ids))
}

pub async fn reply_public_clarification(
    token: &str,
    client_ip: &str,
    body: &[u8],
) -> Result<ReplyClarificationResponseDto, AppError> {
    enforce_public_limit(
        &format!("clarification-reply:{client_ip}"),
        Limit::per_minute(REPLY_RATE_LIMIT),
    )
    .await?;
    let (reply_text, file_ids) = decode_reply_request(body)?;
    let row = resolve_public_clarification(token).await?;
    ensure_public_pending_and_unexpired(&row, laravel::now().timestamp())?;

    // Duplicate ids would make the transactional update count differ from the supplied count.
    let mut seen_files = HashSet::new();
    for file_id in &file_ids {
        if !seen_files.insert(*file_id) {
            return Err(AppError::Forbidden);
        }
    }

    let clarification_id = row.id;
    let workspace_id = row.workspace_id;
    let asset_id = row.asset_id;
    let submission_id = row.submission_id;
    let now_ts = laravel::now().timestamp();
    let reply_text_for_tx = reply_text.clone();
    let file_ids_json = serde_json::json!(file_ids);
    let reply_file_ids_text = serde_json::to_string(&file_ids).unwrap_or_else(|_| "[]".to_owned());
    let file_ids_for_tx = file_ids.clone();

    let outcome: Result<Result<(), AppError>, laravel::Error> = db::transaction(async |_| {
        let locked: Option<LockedClarificationRow> = db::query!(
            "SELECT status, expires_at
             FROM submission_clarifications
             WHERE id = {clarification_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
             FOR UPDATE"
        )
        .select_one_as::<LockedClarificationRow>()
        .await?;
        let Some(locked) = locked else {
            return Ok(Err(AppError::ClarificationNotFound));
        };
        if locked.status != "pending" {
            return Ok(Err(AppError::ClarificationAlreadyUsed));
        }
        if now_ts.as_second() > locked.expires_at.as_second() {
            return Ok(Err(AppError::ClarificationExpired));
        }
        let submission_lock: Option<ReviewLockRow> = db::query!(
            "SELECT status, review_stage, review_revision, review_owner_id, anonymized_at
             FROM submissions
             WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
             FOR UPDATE"
        )
        .select_one_as::<ReviewLockRow>()
        .await?;
        let Some(submission_lock) = submission_lock else {
            return Ok(Err(AppError::ClarificationNotFound));
        };
        if matches!(submission_lock.status.as_str(), "approved" | "rejected")
            || matches!(
                submission_lock.review_stage.as_str(),
                "approved" | "rejected" | "reviewed"
            )
        {
            return Ok(Err(AppError::ReviewFinal));
        }
        for file_id in &file_ids_for_tx {
            let matched: Option<Uuid> = db::query!(
                "SELECT id FROM clarification_files
                 WHERE id = {file_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
                   AND submission_id = {submission_id} AND clarification_id = {clarification_id}
                   AND kind = 'reply' AND uploaded_by_public = true AND deleted_at IS NULL
                 FOR UPDATE"
            )
            .select_one_as::<Uuid>()
            .await?;
            if matched.is_none() {
                return Ok(Err(AppError::Forbidden));
            }
        }
        let updated: Option<Uuid> = db::query!(
            "UPDATE submission_clarifications
             SET status = 'submitted', reply_text = {reply_text_for_tx}, reply_file_ids = {file_ids_json},
                 submitted_at = {now_ts}, viewed_at = COALESCE(viewed_at, {now_ts}), updated_at = now()
             WHERE id = {clarification_id} AND status = 'pending'
             RETURNING id"
        )
        .update_returning_as::<Uuid>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::ClarificationAlreadyUsed));
        }
        let submission_updated: Option<Uuid> = db::query!(
            "UPDATE submissions
             SET review_revision = review_revision + 1, review_stage = 'in_review', updated_at = now()
             WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
             RETURNING id"
        )
        .update_returning_as::<Uuid>()
        .await?;
        if submission_updated.is_none() {
            return Ok(Err(AppError::ClarificationSubmitFailed));
        }
        Ok(Ok(()))
    })
    .await;

    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(error),
        Err(_) => return Err(AppError::ClarificationSubmitFailed),
    }

    ticket_sla::sync_ticket_sla_state(workspace_id, asset_id, submission_id).await;
    let mut updated_row = row.clone();
    updated_row.status = "submitted".to_owned();
    updated_row.reply_text = reply_text;
    updated_row.reply_file_ids = reply_file_ids_text;
    updated_row.submitted_at = Some(now_ts);
    updated_row.viewed_at = Some(row.viewed_at.unwrap_or(now_ts));
    let clarification = build_public_reply_from_row(&updated_row, token).await?;
    let _ = audit::record_event(
        workspace_id,
        None,
        "clarification_replied",
        "submission",
        &submission_id.to_string(),
        serde_json::json!({
            "clarification_id": clarification_id,
            "asset_id": asset_id,
            "file_count": file_ids.len(),
        }),
    )
    .await;
    notify_clarification_replied(
        workspace_id,
        asset_id,
        submission_id,
        updated_row.recipient_name.clone(),
        updated_row.reply_text.trim().to_owned(),
        i64::try_from(file_ids.len()).unwrap_or(i64::MAX),
    )
    .await;

    Ok(ReplyClarificationResponseDto {
        success: true,
        clarification,
    })
}

pub async fn download_staff_clarification_file(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    file_id: Uuid,
) -> Result<(FileRow, Vec<u8>), AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let asset = load_asset_scope(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_project_access(auth, &asset)?;
    let workspace_id = auth.workspace_id;
    let file: Option<FileRow> = db::query!(
        "SELECT id, asset_id, submission_id, clarification_id, kind, original_filename, file_size, mime_type,
                storage_path
         FROM clarification_files
         WHERE id = {file_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
           AND submission_id = {submission_id} AND deleted_at IS NULL"
    )
    .select_one_as::<FileRow>()
    .await
    .map_err(|_| AppError::InternalError)?;
    let Some(file) = file else {
        return Err(AppError::ClarificationNotFound);
    };
    let path = storage_file_path(&file.storage_path).ok_or(AppError::ClarificationNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::ClarificationNotFound)?;
    Ok((file, bytes))
}

pub fn decode_create_clarification_request(body: &[u8]) -> Result<CreateClarificationRequest, AppError> {
    if body.is_empty() || body.len() > 64 * 1024 {
        return Err(AppError::InvalidPayload);
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidPayload)
}

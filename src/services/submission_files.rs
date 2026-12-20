use std::path::{Component, Path, PathBuf};

use laravel::db;
use laravel::http::UploadedFile;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_RESPONSES, PERM_SENSITIVE};
use crate::services::{clarifications, library, pages};
use crate::support::AppError;

pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
pub const UPLOAD_REQUEST_LIMIT_BYTES: usize = MAX_FILE_BYTES + 512 * 1024;
const ROOT: &str = "uploads";
const SUBDIR: &str = "submission-files";
const ORPHAN_AGE_SECONDS: i64 = 24 * 60 * 60;
const SIGNED_TOKEN_TTL_SECONDS: i64 = 15 * 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SignedDownloadDto {
    pub token: String,
    pub url: String,
    pub expires_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UploadedSubmissionFileDto {
    pub id: Uuid,
    pub original_name: String,
    pub file_size: i64,
    pub mime_type: String,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone)]
pub struct SubmissionFileRow {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    pub submission_id: Option<Uuid>,
    pub field_id: String,
    pub original_name: String,
    pub file_size: i64,
    pub mime_type: String,
    pub storage_path: String,
}

fn storage_file_path(storage_path: &str) -> Option<PathBuf> {
    let relative = Path::new(storage_path);
    if storage_path.trim().is_empty() || relative.is_absolute() {
        return None;
    }
    let mut components = relative.components();
    if !matches!(components.next(), Some(Component::Normal(first)) if first == SUBDIR) {
        return None;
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
    Some(Path::new(ROOT).join(relative))
}

fn store_blob(storage_path: &str, data: &[u8]) -> Result<(), AppError> {
    let full_path = storage_file_path(storage_path).ok_or(AppError::SubmissionUploadFailed)?;
    let Some(directory) = full_path.parent() else {
        return Err(AppError::SubmissionUploadFailed);
    };
    std::fs::create_dir_all(directory).map_err(|_| AppError::SubmissionUploadFailed)?;
    let temp_path = directory.join(format!(
        ".{}.tmp",
        full_path.file_name().and_then(|name| name.to_str()).unwrap_or("file")
    ));
    if std::fs::write(&temp_path, data).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::SubmissionUploadFailed);
    }
    if std::fs::rename(&temp_path, &full_path).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::SubmissionUploadFailed);
    }
    Ok(())
}

pub async fn upload_public_file(
    slug: &str,
    field_id_raw: &str,
    uploaded: UploadedFile,
) -> Result<UploadedSubmissionFileDto, AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Err(AppError::InvalidSlug);
    }
    let (_page, settings, fields, asset_id, workspace_id, _project_id, _owner, _version, _title) =
        pages::load_public_page(slug).await?;
    if settings.protected {
        return Err(AppError::PageLocked);
    }
    if !settings.collect_responses {
        return Err(AppError::FormClosed);
    }
    if settings.require_ui_sign_in {
        return Err(AppError::VisitorSignInRequired);
    }
    let field_id = field_id_raw.trim();
    if field_id.is_empty() {
        return Err(AppError::MissingSubmissionFieldId);
    }
    let Some(field) = fields
        .iter()
        .find(|field| field.id == field_id && field.field_type == "file")
    else {
        return Err(AppError::InvalidSubmissionFileField);
    };
    let _ = field;
    if uploaded.size() > MAX_FILE_BYTES as u64 {
        return Err(AppError::FileTooLarge);
    }
    let bytes = uploaded.bytes().await.map_err(|_| AppError::InvalidSubmissionFile)?;
    if bytes.is_empty() {
        return Err(AppError::InvalidSubmissionFile);
    }
    if bytes.len() > MAX_FILE_BYTES {
        return Err(AppError::FileTooLarge);
    }
    let original_name = clarifications::sanitize_original_filename(uploaded.client_name());
    let (mime_type, extension) = library::detect_mime_and_extension(&bytes, &original_name)
        .map_err(|_| AppError::ProhibitedSubmissionFileType)?;
    let file_id = laravel::str::uuid7();
    let stored_name = format!("{file_id}.{extension}");
    let storage_path = format!("{SUBDIR}/{asset_id}/{stored_name}");
    store_blob(&storage_path, &bytes)?;
    let file_size = i64::try_from(bytes.len()).unwrap_or(0);
    let created_at = laravel::now().timestamp();
    let inserted = db::query!(
        "INSERT INTO submission_files
         (id, workspace_id, asset_id, submission_id, field_id, original_name, stored_name, file_size, mime_type,
          storage_path, created_at)
         VALUES ({file_id}, {workspace_id}, {asset_id}, NULL, {field_id}, {original_name}, {stored_name},
                 {file_size}, {mime_type}, {storage_path}, {created_at})"
    )
    .insert()
    .await;
    if inserted.is_err() {
        if let Some(path) = storage_file_path(&storage_path) {
            let _ = std::fs::remove_file(path);
        }
        return Err(AppError::SubmissionUploadFailed);
    }
    Ok(UploadedSubmissionFileDto {
        id: file_id,
        original_name,
        file_size,
        mime_type,
        created_at,
    })
}

pub async fn validate_files(workspace_id: Uuid, asset_id: Uuid, file_ids: &[Uuid]) -> Result<(), AppError> {
    for file_id in file_ids {
        let exists: Option<Uuid> = db::query!(
            "SELECT id FROM submission_files
             WHERE id = {file_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
               AND submission_id IS NULL AND deleted_at IS NULL"
        )
        .select_one_as::<Uuid>()
        .await?;
        if exists.is_none() {
            return Err(AppError::InvalidSubmissionFileField);
        }
    }
    Ok(())
}

pub async fn claim_files(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    file_ids: &[Uuid],
) -> Result<(), AppError> {
    for file_id in file_ids {
        let updated = db::query!(
            "UPDATE submission_files SET submission_id = {submission_id}
             WHERE id = {file_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
               AND submission_id IS NULL AND deleted_at IS NULL"
        )
        .update()
        .await?;
        if updated != 1 {
            return Err(AppError::InvalidSubmissionFileField);
        }
    }
    Ok(())
}

#[derive(db::FromRow)]
struct FileRow {
    id: Uuid,
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Option<Uuid>,
    field_id: String,
    original_name: String,
    file_size: i64,
    mime_type: String,
    storage_path: String,
}

fn app_key_bytes() -> Result<Vec<u8>, AppError> {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    if key.trim().is_empty() {
        return Err(AppError::ActionConfigError);
    }
    Ok(key.into_bytes())
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        let hashed = Sha256::digest(key);
        block[..32].copy_from_slice(&hashed);
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; 64];
    let mut outer_pad = [0x5cu8; 64];
    for index in 0..64 {
        inner_pad[index] ^= block[index];
        outer_pad[index] ^= block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(message);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_hash);
    let output = outer.finalize();
    let mut result = [0u8; 32];
    result.copy_from_slice(&output);
    result
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

fn signed_token_signature(
    key: &[u8],
    file_id: Uuid,
    asset_id: Uuid,
    submission_id: Option<Uuid>,
    expiry: i64,
) -> String {
    let submission = submission_id.map(|id| id.to_string()).unwrap_or_else(|| "-".to_owned());
    let payload = format!("file-download:v1:{file_id}:{asset_id}:{submission}:{expiry}");
    hex::encode(hmac_sha256(key, payload.as_bytes()))
}

pub async fn issue_signed_download(auth: &AuthUser, file_id_raw: &str) -> Result<SignedDownloadDto, AppError> {
    let (row, _) = download_staff_file(auth, file_id_raw).await?;
    let key = app_key_bytes()?;
    let expiry = laravel::now().timestamp().as_second() + SIGNED_TOKEN_TTL_SECONDS;
    let signature = signed_token_signature(&key, row.id, row.asset_id, row.submission_id, expiry);
    let submission = row
        .submission_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "-".to_owned());
    let token = format!("v1.{}.{}.{submission}.{expiry}.{signature}", row.id, row.asset_id);
    Ok(SignedDownloadDto {
        url: format!("/api/v1/public/files/signed/{token}"),
        token,
        expires_at: Timestamp::from_second(expiry).map_err(|_| AppError::ActionConfigError)?,
    })
}

pub async fn signed_download(token_raw: &str) -> Result<(SubmissionFileRow, Vec<u8>), AppError> {
    let token = token_raw.trim();
    if token.is_empty() {
        return Err(AppError::MissingActionToken);
    }
    let key = app_key_bytes()?;
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 6 || parts[0] != "v1" {
        return Err(AppError::InvalidToken);
    }
    let file_id = Uuid::parse_str(parts[1]).map_err(|_| AppError::InvalidToken)?;
    let token_asset = Uuid::parse_str(parts[2]).map_err(|_| AppError::InvalidToken)?;
    let token_submission = if parts[3] == "-" {
        None
    } else {
        Some(Uuid::parse_str(parts[3]).map_err(|_| AppError::InvalidToken)?)
    };
    let expiry = parts[4].parse::<i64>().map_err(|_| AppError::InvalidToken)?;
    let expected = signed_token_signature(&key, file_id, token_asset, token_submission, expiry);
    if !constant_time_eq(parts[5].as_bytes(), expected.as_bytes()) {
        return Err(AppError::InvalidToken);
    }
    if expiry <= laravel::now().timestamp().as_second() {
        return Err(AppError::TokenExpired);
    }
    let row: Option<FileRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, field_id, original_name, file_size, mime_type,
                storage_path
         FROM submission_files
         WHERE id = {file_id} AND deleted_at IS NULL"
    )
    .select_one_as::<FileRow>()
    .await?;
    let Some(row) = row else {
        return Err(AppError::SubmissionFileNotFound);
    };
    let workspace_id = row.workspace_id;
    let asset_ok: Option<Uuid> = db::query!(
        "SELECT id FROM assets WHERE id = {token_asset} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<Uuid>()
    .await?;
    if asset_ok.is_none() {
        return Err(AppError::SubmissionFileNotFound);
    }
    if row.asset_id != token_asset {
        return Err(AppError::TokenMismatch);
    }
    if token_submission.is_some() && row.submission_id != token_submission {
        return Err(AppError::TokenMismatch);
    }
    let path = storage_file_path(&row.storage_path).ok_or(AppError::SubmissionFileNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::SubmissionFileNotFound)?;
    Ok((
        SubmissionFileRow {
            id: row.id,
            workspace_id: row.workspace_id,
            asset_id: row.asset_id,
            submission_id: row.submission_id,
            field_id: row.field_id,
            original_name: row.original_name,
            file_size: row.file_size,
            mime_type: row.mime_type,
            storage_path: row.storage_path,
        },
        bytes,
    ))
}

pub async fn cleanup_orphan_files() -> Result<usize, AppError> {
    #[derive(db::FromRow)]
    struct OrphanRow {
        id: Uuid,
        storage_path: String,
    }
    let cutoff = laravel::now()
        .timestamp()
        .checked_sub(std::time::Duration::from_secs(ORPHAN_AGE_SECONDS as u64))
        .unwrap_or(Timestamp::MIN);
    let rows: Vec<OrphanRow> = db::query!(
        "SELECT id, storage_path FROM submission_files
         WHERE submission_id IS NULL AND deleted_at IS NULL AND created_at < {cutoff}
         ORDER BY created_at ASC
         LIMIT 100"
    )
    .select_as::<OrphanRow>()
    .await?;
    let mut removed = 0usize;
    for row in rows {
        if let Some(path) = storage_file_path(&row.storage_path) {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => continue,
            }
        }
        let id = row.id;
        let deleted: Option<Uuid> = db::query!(
            "DELETE FROM submission_files
             WHERE id = {id} AND submission_id IS NULL
             RETURNING id"
        )
        .delete_returning_as::<Uuid>()
        .await?;
        if deleted.is_some() {
            removed += 1;
        }
    }
    Ok(removed)
}

pub async fn download_staff_file(auth: &AuthUser, file_id_raw: &str) -> Result<(SubmissionFileRow, Vec<u8>), AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let file_id = Uuid::parse_str(file_id_raw.trim()).map_err(|_| AppError::InvalidId)?;
    let workspace_id = auth.workspace_id;
    let row: Option<FileRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, field_id, original_name, file_size, mime_type,
                storage_path
         FROM submission_files
         WHERE id = {file_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL
           AND submission_id IS NOT NULL"
    )
    .select_one_as::<FileRow>()
    .await?;
    let Some(row) = row else {
        return Err(AppError::SubmissionFileNotFound);
    };
    let asset_id = row.asset_id;
    let project_id: Option<Option<Uuid>> = db::query!(
        "SELECT project_id FROM assets WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<Option<Uuid>>()
    .await?;
    if project_id
        .flatten()
        .is_some_and(|project_id| !auth.can_access_project(project_id))
    {
        return Err(AppError::Forbidden);
    }
    if !auth.has_permission(PERM_SENSITIVE) {
        #[derive(db::FromRow)]
        struct FieldsRow {
            fields: String,
        }
        let draft: Option<FieldsRow> =
            db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
                .select_one_as::<FieldsRow>()
                .await?;
        let sensitive = draft
            .and_then(|row| serde_json::from_str::<Vec<serde_json::Value>>(&row.fields).ok())
            .is_some_and(|fields| {
                fields.iter().any(|field| {
                    field.get("id").and_then(|value| value.as_str()) == Some(row.field_id.as_str())
                        && field
                            .get("sensitive")
                            .and_then(|value| value.as_bool())
                            .unwrap_or(false)
                })
            });
        if sensitive {
            return Err(AppError::Forbidden);
        }
    }
    let path = storage_file_path(&row.storage_path).ok_or(AppError::SubmissionFileNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::SubmissionFileNotFound)?;
    Ok((
        SubmissionFileRow {
            id: row.id,
            workspace_id: row.workspace_id,
            asset_id: row.asset_id,
            submission_id: row.submission_id,
            field_id: row.field_id,
            original_name: row.original_name,
            file_size: row.file_size,
            mime_type: row.mime_type,
            storage_path: row.storage_path,
        },
        bytes,
    ))
}

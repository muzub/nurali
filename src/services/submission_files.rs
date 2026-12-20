use std::path::{Component, Path, PathBuf};

use laravel::db;
use laravel::http::UploadedFile;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::auth::{AuthUser, PERM_RESPONSES, PERM_SENSITIVE};
use crate::services::{clarifications, library, pages};
use crate::support::AppError;

pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
pub const UPLOAD_REQUEST_LIMIT_BYTES: usize = MAX_FILE_BYTES + 512 * 1024;
const ROOT: &str = "uploads";
const SUBDIR: &str = "submission-files";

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

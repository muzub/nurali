use std::path::{Component, Path, PathBuf};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::auth::{
    AuthUser, PERM_APPROVE, PERM_CREATE, PERM_DELETE_OTHERS, PERM_DELETE_OWN, PERM_EDIT, PERM_MASTER, PERM_PUBLISH,
    PERM_RESPONSES,
};
use crate::dto::library::{LibraryAbilitiesDto, LibraryAssetDto, LibraryAssetListDto};
use crate::services::audit;
use crate::services::workspace_settings;
use crate::support::AppError;

pub const MAX_LIBRARY_BYTES: usize = 10 * 1024 * 1024;
const MAX_FILE_NAME_CHARS: usize = 200;
const LIBRARY_ROOT: &str = "uploads";
const LIBRARY_SUBDIR: &str = "library";

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const JPEG_MAGIC: [u8; 3] = [0xFF, 0xD8, 0xFF];
const ZIP_MAGIC: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];
const DOCX_MIME: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[derive(db::FromRow)]
struct LibraryAssetRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Uuid,
    uploaded_by: Option<Uuid>,
    uploaded_by_name: Option<String>,
    name: String,
    original_name: String,
    mime_type: String,
    size_bytes: i64,
    sha256: String,
    storage_path: String,
    created_at: Timestamp,
}

pub fn sanitize_file_name(raw: Option<&str>) -> String {
    let Some(raw) = raw else {
        return "file".to_owned();
    };
    let basename = raw.trim().rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = basename
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_FILE_NAME_CHARS)
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() || cleaned.chars().all(|character| character == '.') {
        "file".to_owned()
    } else {
        cleaned.to_owned()
    }
}

fn lowercase_extension(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map(|(_, extension)| extension.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn detect_mime_and_extension(data: &[u8], file_name: &str) -> Result<(String, String), AppError> {
    if data.is_empty() {
        return Err(AppError::UnsupportedFileType);
    }
    if data.starts_with(&PNG_MAGIC) {
        return Ok(("image/png".to_owned(), "png".to_owned()));
    }
    if data.starts_with(&JPEG_MAGIC) {
        return Ok(("image/jpeg".to_owned(), "jpg".to_owned()));
    }
    if data.starts_with(b"%PDF-") {
        return Ok(("application/pdf".to_owned(), "pdf".to_owned()));
    }

    let extension = lowercase_extension(file_name);
    if data.starts_with(&ZIP_MAGIC) {
        return match extension.as_str() {
            "docx" => Ok((DOCX_MIME.to_owned(), "docx".to_owned())),
            "xlsx" => Ok((XLSX_MIME.to_owned(), "xlsx".to_owned())),
            _ => Err(AppError::UnsupportedFileType),
        };
    }

    match extension.as_str() {
        "csv" => {
            if data.contains(&0) {
                Err(AppError::UnsupportedFileType)
            } else {
                Ok(("text/csv".to_owned(), "csv".to_owned()))
            }
        }
        "txt" => {
            if data.contains(&0) {
                Err(AppError::UnsupportedFileType)
            } else {
                Ok(("text/plain; charset=utf-8".to_owned(), "txt".to_owned()))
            }
        }
        _ => Err(AppError::UnsupportedFileType),
    }
}

pub fn abilities(auth: &AuthUser) -> LibraryAbilitiesDto {
    LibraryAbilitiesDto {
        upload: can_upload_library(auth),
        delete: auth.has_permission(PERM_DELETE_OWN) || auth.has_permission(PERM_DELETE_OTHERS),
    }
}

fn can_upload_library(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_CREATE) || auth.has_permission(PERM_EDIT)
}

fn can_view_library(auth: &AuthUser) -> bool {
    can_upload_library(auth)
        || auth.has_permission(PERM_PUBLISH)
        || auth.has_permission(PERM_RESPONSES)
        || auth.has_permission(PERM_APPROVE)
        || auth.has_permission(PERM_MASTER)
        || auth.has_permission(PERM_DELETE_OWN)
        || auth.has_permission(PERM_DELETE_OTHERS)
}

fn can_view_project(auth: &AuthUser, project_id: Uuid) -> bool {
    project_id == Uuid::nil() || auth.has_all_projects() || auth.assigned_project_ids.contains(&project_id)
}

fn is_image_mime(mime_type: &str) -> bool {
    matches!(mime_type, "image/png" | "image/jpeg")
}

fn row_into_dto(row: LibraryAssetRow) -> LibraryAssetDto {
    let id = row.id;
    let is_image = is_image_mime(&row.mime_type);
    LibraryAssetDto {
        id,
        workspace_id: row.workspace_id,
        project_id: row.project_id,
        uploaded_by: row.uploaded_by,
        uploaded_by_name: row.uploaded_by_name,
        name: row.name,
        original_name: row.original_name,
        mime_type: row.mime_type,
        size_bytes: row.size_bytes,
        sha256: row.sha256,
        is_image,
        download_url: format!("/api/v1/library-assets/{id}/download"),
        web_download_url: format!("/library-assets/{id}/download"),
        created_at: row.created_at,
    }
}

async fn fetch_asset_row(workspace_id: Uuid, asset_id: Uuid) -> Result<Option<LibraryAssetRow>, AppError> {
    let row: Option<LibraryAssetRow> = db::query!(
        "SELECT a.id, a.workspace_id, a.project_id, a.uploaded_by,
                u.name AS uploaded_by_name, a.name, a.original_name, a.mime_type,
                a.size_bytes, a.sha256, a.storage_path, a.created_at
         FROM library_assets a
         LEFT JOIN users u ON u.id = a.uploaded_by
         WHERE a.id = {asset_id} AND a.workspace_id = {workspace_id} AND a.deleted_at IS NULL"
    )
    .select_one_as::<LibraryAssetRow>()
    .await?;
    Ok(row)
}

fn storage_file_path(storage_path: &str) -> Option<PathBuf> {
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
    Some(Path::new(LIBRARY_ROOT).join(relative))
}

pub(crate) fn remove_library_blob(storage_path: &str) {
    if let Some(path) = storage_file_path(storage_path) {
        let _ = std::fs::remove_file(path);
    }
}

fn store_library_file(asset_id: Uuid, extension: &str, data: &[u8]) -> Result<String, AppError> {
    let directory = Path::new(LIBRARY_ROOT).join(LIBRARY_SUBDIR);
    std::fs::create_dir_all(&directory).map_err(|_| AppError::InternalError)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700));
    }

    let file_name = format!("{asset_id}.{extension}");
    let storage_path = format!("{LIBRARY_SUBDIR}/{file_name}");
    let full_path = directory.join(&file_name);
    let temp_path = directory.join(format!(".{file_name}.tmp"));

    if std::fs::write(&temp_path, data).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::InternalError);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o600));
    }
    if std::fs::rename(&temp_path, &full_path).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::InternalError);
    }

    Ok(storage_path)
}

async fn require_assets_feature(workspace_id: Uuid) -> Result<(), AppError> {
    workspace_settings::require_feature(workspace_id, "assets").await
}

pub async fn list_assets(auth: &AuthUser) -> Result<LibraryAssetListDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    if !can_view_library(auth) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let rows: Vec<LibraryAssetRow> = db::query!(
        "SELECT a.id, a.workspace_id, a.project_id, a.uploaded_by,
                u.name AS uploaded_by_name, a.name, a.original_name, a.mime_type,
                a.size_bytes, a.sha256, a.storage_path, a.created_at
         FROM library_assets a
         LEFT JOIN users u ON u.id = a.uploaded_by
         WHERE a.workspace_id = {workspace_id} AND a.deleted_at IS NULL
         ORDER BY a.created_at DESC, a.id DESC"
    )
    .select_as::<LibraryAssetRow>()
    .await?;

    let assets = rows
        .into_iter()
        .filter(|row| can_view_project(auth, row.project_id))
        .map(row_into_dto)
        .collect();

    Ok(LibraryAssetListDto { assets })
}

pub async fn upload_asset(auth: &AuthUser, file_name: Option<&str>, data: &[u8]) -> Result<LibraryAssetDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    if !can_upload_library(auth) {
        return Err(AppError::Forbidden);
    }
    if data.is_empty() {
        return Err(AppError::InvalidInput("file is empty".to_owned()));
    }
    if data.len() > MAX_LIBRARY_BYTES {
        return Err(AppError::FileTooLarge);
    }

    let name = sanitize_file_name(file_name);
    let (mime_type, extension) = detect_mime_and_extension(data, &name)?;
    let sha256 = hex::encode(Sha256::digest(data));
    let project_id = auth.assigned_project_ids.first().copied().unwrap_or(Uuid::nil());
    let asset_id = laravel::str::uuid7();
    let storage_path = store_library_file(asset_id, &extension, data)?;

    let workspace_id = auth.workspace_id;
    let uploaded_by = Some(auth.id);
    let size_bytes = i64::try_from(data.len()).unwrap_or(i64::MAX);
    let insert_result = db::query!(
        "INSERT INTO library_assets
         (id, workspace_id, project_id, uploaded_by, name, original_name, mime_type,
          size_bytes, sha256, storage_path, created_at, updated_at)
         VALUES ({asset_id}, {workspace_id}, {project_id}, {uploaded_by}, {name}, {name}, {mime_type},
                 {size_bytes}, {sha256}, {storage_path}, clock_timestamp(), clock_timestamp())"
    )
    .insert()
    .await;
    if let Err(error) = insert_result {
        if let Some(path) = storage_file_path(&storage_path) {
            let _ = std::fs::remove_file(path);
        }
        return Err(error.into());
    }

    let row = match fetch_asset_row(workspace_id, asset_id).await {
        Ok(Some(row)) => row,
        Ok(None) => {
            if let Some(path) = storage_file_path(&storage_path) {
                let _ = std::fs::remove_file(path);
            }
            return Err(AppError::InternalError);
        }
        Err(error) => {
            if let Some(path) = storage_file_path(&storage_path) {
                let _ = std::fs::remove_file(path);
            }
            return Err(error);
        }
    };
    let dto = row_into_dto(row);

    let _ = audit::record_for(
        auth,
        "library_asset_uploaded",
        "library_asset",
        &asset_id.to_string(),
        serde_json::json!({
            "name": &dto.name,
            "mime_type": &dto.mime_type,
            "size_bytes": dto.size_bytes,
        }),
    )
    .await;

    Ok(dto)
}

pub async fn get_asset(auth: &AuthUser, asset_id: Uuid) -> Result<LibraryAssetDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    if !can_view_library(auth) {
        return Err(AppError::Forbidden);
    }
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    if !can_view_project(auth, row.project_id) {
        return Err(AppError::LibraryAssetNotFound);
    }
    Ok(row_into_dto(row))
}

pub async fn download_asset(auth: &AuthUser, asset_id: Uuid) -> Result<(LibraryAssetDto, Vec<u8>), AppError> {
    require_assets_feature(auth.workspace_id).await?;
    if !can_view_library(auth) {
        return Err(AppError::Forbidden);
    }
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    if !can_view_project(auth, row.project_id) {
        return Err(AppError::LibraryAssetNotFound);
    }
    let path = storage_file_path(&row.storage_path).ok_or(AppError::LibraryAssetNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::LibraryAssetNotFound)?;
    Ok((row_into_dto(row), bytes))
}

pub async fn delete_asset(auth: &AuthUser, asset_id: Uuid) -> Result<(), AppError> {
    require_assets_feature(auth.workspace_id).await?;
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;

    let is_uploader = row.uploaded_by == Some(auth.id);
    let allowed = auth.has_permission(PERM_DELETE_OTHERS) || (is_uploader && auth.has_permission(PERM_DELETE_OWN));
    if !allowed {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    db::query!(
        "UPDATE library_assets
         SET deleted_at = clock_timestamp(), updated_at = clock_timestamp()
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .update()
    .await?;

    if let Some(path) = storage_file_path(&row.storage_path) {
        let _ = std::fs::remove_file(path);
    }

    let _ = audit::record_for(
        auth,
        "library_asset_deleted",
        "library_asset",
        &asset_id.to_string(),
        serde_json::json!({ "name": row.name }),
    )
    .await;

    Ok(())
}

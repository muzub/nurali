use std::path::{Component, Path, PathBuf};

use std::collections::{HashMap, HashSet};

use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::{db, hash};
use sha2::{Digest, Sha256};

use crate::auth::{
    AuthUser, PERM_APPROVE, PERM_CREATE, PERM_DELETE_OTHERS, PERM_DELETE_OWN, PERM_EDIT, PERM_MASTER, PERM_PUBLISH,
    PERM_RESPONSES,
};
use crate::dto::library::{
    LibraryAbilitiesDto, LibraryAssetDto, LibraryAssetEnvelopeDto, LibraryAssetListDto, LibraryAssetShareDto,
    LibraryShareAccessDto, LibraryShareInput, LibraryShareListDto, LibraryShareTargetDto, LibraryShareTargetsDto,
    LibraryUnlockResponse, PublicLibraryAssetDto, ReplaceLibrarySharesRequest, TransferLibraryAssetRequest,
    UpdateLibraryAssetRequest,
};
use crate::dto::projects::ListProjectsInput;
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
    description: String,
    alt_text: String,
    folder: String,
    tags: String,
    visibility: String,
    allow_download: bool,
    slug: Option<String>,
    password_hash: Option<String>,
    expires_at: Option<Timestamp>,
    max_downloads: Option<i64>,
    download_count: i64,
    view_count: i64,
    scan_status: String,
    revision: i32,
    version: i32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(db::FromRow)]
struct LibraryShareRow {
    id: Uuid,
    workspace_id: Uuid,
    file_asset_id: Uuid,
    principal_type: String,
    principal_id: String,
    access_level: String,
    granted_by: Option<Uuid>,
    granted_by_name: Option<String>,
    expires_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct PublicLibraryRow {
    id: Uuid,
    slug: String,
    name: String,
    description: String,
    original_name: String,
    mime_type: String,
    size_bytes: i64,
    storage_path: String,
    workspace_name: String,
    owner_name: String,
    allow_download: bool,
    password_hash: Option<String>,
    expires_at: Option<Timestamp>,
    max_downloads: Option<i64>,
    download_count: i64,
    view_count: i64,
    version: i32,
}

pub struct PublicLibraryBytes {
    pub asset: PublicLibraryAssetDto,
    pub bytes: Vec<u8>,
    pub etag: String,
    pub inline: bool,
    pub sandbox: bool,
}

pub struct PublicLibraryUnlock {
    pub response: LibraryUnlockResponse,
    pub set_cookie: Option<String>,
}

#[derive(db::FromRow)]
struct ShareGrantRow {
    principal_type: String,
    principal_id: String,
    access_level: String,
    expires_at: Option<Timestamp>,
}

fn tags_from_json(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

pub fn file_extension(original_name: &str) -> String {
    original_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn library_category(mime_type: &str, extension: &str) -> &'static str {
    let mime = mime_type.trim().to_ascii_lowercase();
    if mime.starts_with("image/") {
        "image"
    } else if mime.starts_with("video/") {
        "video"
    } else if mime.starts_with("audio/") {
        "audio"
    } else if matches!(extension, "docx" | "pdf" | "xlsx" | "csv" | "txt") || mime.starts_with("text/") {
        "document"
    } else if matches!(extension, "zip" | "rar" | "7z") {
        "archive"
    } else {
        "other"
    }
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
        share: can_upload_library(auth)
            || auth.has_permission(PERM_DELETE_OWN)
            || auth.has_permission(PERM_DELETE_OTHERS),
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
    let slug = row.slug.unwrap_or_default();
    let public_url = (row.visibility == "public_link" && !slug.is_empty()).then(|| format!("/f/{slug}"));
    LibraryAssetDto {
        id,
        workspace_id: row.workspace_id,
        project_id: row.project_id,
        uploaded_by: row.uploaded_by,
        uploaded_by_name: row.uploaded_by_name,
        name: row.name,
        original_name: row.original_name,
        description: row.description,
        alt_text: row.alt_text,
        folder: row.folder,
        tags: tags_from_json(&row.tags),
        mime_type: row.mime_type,
        size_bytes: row.size_bytes,
        sha256: row.sha256,
        is_image,
        download_url: format!("/api/v1/library-assets/{id}/download"),
        web_download_url: format!("/library-assets/{id}/download"),
        visibility: row.visibility,
        allow_download: row.allow_download,
        slug,
        password_set: row.password_hash.as_deref().is_some_and(|value| !value.is_empty()),
        public_url,
        expires_at: row.expires_at,
        max_downloads: row.max_downloads,
        download_count: row.download_count,
        view_count: row.view_count,
        scan_status: row.scan_status,
        revision: row.revision,
        version: row.version,
        created_at: row.created_at,
        updated_at: Some(row.updated_at),
    }
}

async fn fetch_asset_row(workspace_id: Uuid, asset_id: Uuid) -> Result<Option<LibraryAssetRow>, AppError> {
    let row: Option<LibraryAssetRow> = db::query!(
        "SELECT a.id, a.workspace_id, a.project_id, a.uploaded_by,
                u.name AS uploaded_by_name, a.name, a.original_name, a.mime_type,
                a.size_bytes, a.sha256, a.storage_path, a.description, a.alt_text, a.folder,
                a.tags::text AS tags, a.visibility, a.allow_download, a.slug, a.password_hash,
                a.expires_at, a.max_downloads, a.download_count, a.view_count, a.scan_status,
                a.revision, a.version, a.created_at, a.updated_at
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
                a.size_bytes, a.sha256, a.storage_path, a.description, a.alt_text, a.folder,
                a.tags::text AS tags, a.visibility, a.allow_download, a.slug, a.password_hash,
                a.expires_at, a.max_downloads, a.download_count, a.view_count, a.scan_status,
                a.revision, a.version, a.created_at, a.updated_at
         FROM library_assets a
         LEFT JOIN users u ON u.id = a.uploaded_by
         WHERE a.workspace_id = {workspace_id} AND a.deleted_at IS NULL
         ORDER BY a.created_at DESC, a.id DESC"
    )
    .select_as::<LibraryAssetRow>()
    .await?;

    let mut assets = Vec::new();
    for row in rows {
        if can_view_asset(auth, &row).await? {
            assets.push(row_into_dto(row));
        }
    }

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
    if !can_view_asset(auth, &row).await? {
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
    if !can_view_asset(auth, &row).await? {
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

#[derive(db::FromRow)]
struct ShareTargetRow {
    id: String,
    label: String,
    detail: String,
}

pub async fn share_targets(auth: &AuthUser) -> Result<LibraryShareTargetsDto, AppError> {
    let workspace_id = auth.workspace_id;
    let user_rows: Vec<ShareTargetRow> = db::query!(
        "SELECT u.id::text AS id, u.name AS label, COALESCE(r.name, m.role_id) AS detail
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         LEFT JOIN roles r ON r.id = m.role_id
         WHERE m.workspace_id = {workspace_id} AND m.is_active = true
         ORDER BY u.name ASC, u.id ASC"
    )
    .select_as::<ShareTargetRow>()
    .await?;
    let role_rows: Vec<ShareTargetRow> = db::query!(
        "SELECT id, name AS label, description AS detail
         FROM roles
         WHERE workspace_id IS NULL OR workspace_id = {workspace_id}
         ORDER BY name ASC, id ASC"
    )
    .select_as::<ShareTargetRow>()
    .await?;
    let projects = crate::services::projects::list(auth, ListProjectsInput { include_archived: true }).await?;
    Ok(LibraryShareTargetsDto {
        users: user_rows
            .into_iter()
            .map(|row| LibraryShareTargetDto {
                id: row.id,
                label: row.label,
                detail: row.detail,
            })
            .collect(),
        roles: role_rows
            .into_iter()
            .map(|row| LibraryShareTargetDto {
                id: row.id,
                label: row.label,
                detail: row.detail,
            })
            .collect(),
        projects: projects
            .projects
            .into_iter()
            .map(|project| LibraryShareTargetDto {
                id: project.id.to_string(),
                label: project.name,
                detail: project.description,
            })
            .collect(),
    })
}

async fn share_grants_for_file(file_asset_id: Uuid) -> Result<Vec<ShareGrantRow>, AppError> {
    let rows: Vec<ShareGrantRow> = db::query!(
        "SELECT principal_type, principal_id, access_level, expires_at
         FROM library_asset_shares WHERE file_asset_id = {file_asset_id}"
    )
    .select_as::<ShareGrantRow>()
    .await?;
    Ok(rows)
}

fn grant_matches_actor(
    auth: &AuthUser,
    row: &LibraryAssetRow,
    grant: &ShareGrantRow,
    min_level: &str,
    now: Timestamp,
) -> bool {
    if grant.expires_at.is_some_and(|expiry| expiry <= now) {
        return false;
    }
    let rank = |level: &str| match level {
        "edit" => 3,
        "use" => 2,
        "view" => 1,
        _ => 0,
    };
    if rank(&grant.access_level) < rank(min_level) {
        return false;
    }
    match grant.principal_type.as_str() {
        "user" => grant.principal_id.eq_ignore_ascii_case(&auth.id.to_string()),
        "role" => grant.principal_id.eq_ignore_ascii_case(&auth.role_id),
        "project" => {
            let row_project = row.project_id.to_string();
            grant.principal_id.eq_ignore_ascii_case(&row_project)
                && (auth.assigned_project_ids.contains(&row.project_id) || auth.has_all_projects())
        }
        _ => false,
    }
}

pub async fn share_access(auth: &AuthUser, asset_id: Uuid) -> Result<LibraryShareAccessDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    if !can_view_library(auth) {
        return Err(AppError::Forbidden);
    }
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    let is_owner = row.uploaded_by == Some(auth.id);
    let manager = can_manage_asset(auth, &row);
    let now = laravel::now().timestamp();
    let mut level = if manager {
        "edit"
    } else {
        match row.visibility.as_str() {
            "workspace" => "use",
            "project" => {
                if can_view_project(auth, row.project_id) {
                    "use"
                } else {
                    "none"
                }
            }
            "public_link" => "view",
            _ => "none",
        }
    };
    if !manager && !matches!(row.visibility.as_str(), "workspace" | "project" | "public_link") {
        for grant in share_grants_for_file(row.id).await? {
            if grant_matches_actor(auth, &row, &grant, "view", now) {
                let grant_rank = match grant.access_level.as_str() {
                    "edit" => 3,
                    "use" => 2,
                    _ => 1,
                };
                let current_rank = match level {
                    "edit" => 3,
                    "use" => 2,
                    "view" => 1,
                    _ => 0,
                };
                if grant_rank > current_rank {
                    level = match grant_rank {
                        3 => "edit",
                        2 => "use",
                        _ => "view",
                    };
                }
            }
        }
    }
    let can_edit = level == "edit";
    Ok(LibraryShareAccessDto {
        can_view: level != "none",
        can_use: can_edit || level == "use",
        can_edit,
        is_owner,
        can_share: can_edit,
        level: level.to_owned(),
    })
}

fn can_manage_asset(auth: &AuthUser, row: &LibraryAssetRow) -> bool {
    auth.role_id == crate::auth::ROLE_SUPER_ADMIN
        || row.uploaded_by == Some(auth.id)
        || (auth.role_id == crate::auth::ROLE_ADMIN && row.visibility != "private")
}

async fn can_view_asset(auth: &AuthUser, row: &LibraryAssetRow) -> Result<bool, AppError> {
    if can_manage_asset(auth, row) || can_view_project(auth, row.project_id) {
        return Ok(true);
    }
    if matches!(row.visibility.as_str(), "workspace" | "public_link") {
        return Ok(true);
    }
    let now = laravel::now().timestamp();
    for grant in share_grants_for_file(row.id).await? {
        if grant_matches_actor(auth, row, &grant, "view", now) {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn can_edit_asset(auth: &AuthUser, row: &LibraryAssetRow) -> Result<bool, AppError> {
    if can_manage_asset(auth, row) {
        return Ok(true);
    }
    let now = laravel::now().timestamp();
    for grant in share_grants_for_file(row.id).await? {
        if grant_matches_actor(auth, row, &grant, "edit", now) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn share_row_into_dto(row: LibraryShareRow) -> LibraryAssetShareDto {
    LibraryAssetShareDto {
        id: row.id,
        workspace_id: row.workspace_id,
        file_asset_id: row.file_asset_id,
        principal_type: row.principal_type,
        principal_id: row.principal_id,
        access_level: row.access_level,
        granted_by: row.granted_by,
        granted_by_name: row.granted_by_name,
        expires_at: row.expires_at,
        created_at: row.created_at,
    }
}

async fn fetch_shares(asset_id: Uuid) -> Result<Vec<LibraryAssetShareDto>, AppError> {
    let rows: Vec<LibraryShareRow> = db::query!(
        "SELECT s.id, s.workspace_id, s.file_asset_id, s.principal_type, s.principal_id, s.access_level,
                s.granted_by, u.name AS granted_by_name, s.expires_at, s.created_at
         FROM library_asset_shares s
         LEFT JOIN users u ON u.id = s.granted_by
         WHERE s.file_asset_id = {asset_id}
         ORDER BY s.created_at ASC, s.id ASC"
    )
    .select_as::<LibraryShareRow>()
    .await?;
    Ok(rows.into_iter().map(share_row_into_dto).collect())
}

pub async fn list_asset_shares(auth: &AuthUser, asset_id: Uuid) -> Result<LibraryShareListDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    if !can_view_asset(auth, &row).await? {
        return Err(AppError::LibraryAssetNotFound);
    }
    if !can_edit_asset(auth, &row).await? {
        return Err(AppError::Forbidden);
    }
    Ok(LibraryShareListDto {
        shares: fetch_shares(asset_id).await?,
    })
}

struct ValidatedShare {
    id: Option<Uuid>,
    principal_type: String,
    principal_id: String,
    access_level: String,
    expires_at: Option<Timestamp>,
}

fn validate_share_input(input: LibraryShareInput) -> Result<ValidatedShare, AppError> {
    let principal_type = input.principal_type.unwrap_or_default().trim().to_owned();
    if !matches!(principal_type.as_str(), "user" | "project" | "role") {
        return Err(AppError::InvalidInput("Invalid share principal type".to_owned()));
    }
    let principal_id = input.principal_id.unwrap_or_default().trim().to_owned();
    if principal_id.is_empty() || principal_id.len() > 128 || principal_id.chars().any(char::is_control) {
        return Err(AppError::InvalidInput("Invalid share principal".to_owned()));
    }
    if matches!(principal_type.as_str(), "user" | "project") {
        let parsed =
            Uuid::parse_str(&principal_id).map_err(|_| AppError::InvalidInput("Invalid share principal".to_owned()))?;
        if parsed == Uuid::nil() {
            return Err(AppError::InvalidInput("Invalid share principal".to_owned()));
        }
        return Ok(ValidatedShare {
            id: input.id,
            principal_type: principal_type.clone(),
            principal_id: parsed.to_string(),
            access_level: validate_share_level(input.access_level)?,
            expires_at: validate_optional_timestamp(input.expires_at.as_deref())?,
        });
    }
    Ok(ValidatedShare {
        id: input.id,
        principal_type,
        principal_id,
        access_level: validate_share_level(input.access_level)?,
        expires_at: validate_optional_timestamp(input.expires_at.as_deref())?,
    })
}

fn validate_share_level(raw: Option<String>) -> Result<String, AppError> {
    let level = raw.unwrap_or_default().trim().to_owned();
    if !matches!(level.as_str(), "view" | "use" | "edit") {
        return Err(AppError::InvalidInput("Invalid share access level".to_owned()));
    }
    Ok(level)
}

fn validate_optional_timestamp(raw: Option<&str>) -> Result<Option<Timestamp>, AppError> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    raw.parse::<Timestamp>()
        .map(Some)
        .map_err(|_| AppError::InvalidInput("expiresAt must be an RFC3339 timestamp".to_owned()))
}

pub async fn replace_asset_shares(
    auth: &AuthUser,
    asset_id: Uuid,
    request: ReplaceLibrarySharesRequest,
) -> Result<LibraryShareListDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    if request.shares.len() > 200 {
        return Err(AppError::InvalidInput("At most 200 shares are allowed".to_owned()));
    }
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    if !can_view_asset(auth, &row).await? {
        return Err(AppError::LibraryAssetNotFound);
    }
    if !can_edit_asset(auth, &row).await? {
        return Err(AppError::Forbidden);
    }
    let mut validated = Vec::with_capacity(request.shares.len());
    let mut seen = HashSet::new();
    for input in request.shares {
        let share = validate_share_input(input)?;
        if !seen.insert((share.principal_type.clone(), share.principal_id.clone())) {
            return Err(AppError::InvalidInput("Duplicate share principal".to_owned()));
        }
        validated.push(share);
    }
    let existing_rows: Vec<LibraryShareRow> = db::query!(
        "SELECT s.id, s.workspace_id, s.file_asset_id, s.principal_type, s.principal_id, s.access_level,
                s.granted_by, u.name AS granted_by_name, s.expires_at, s.created_at
         FROM library_asset_shares s LEFT JOIN users u ON u.id = s.granted_by
         WHERE s.file_asset_id = {asset_id}"
    )
    .select_as::<LibraryShareRow>()
    .await?;
    let existing: HashMap<Uuid, LibraryShareRow> = existing_rows.into_iter().map(|row| (row.id, row)).collect();
    let workspace_id = auth.workspace_id;
    let actor_id = auth.id;
    let new_revision = row.revision + 1;
    let outcome: Result<(), AppError> = db::transaction(async |_| {
        db::query!("DELETE FROM library_asset_shares WHERE file_asset_id = {asset_id}")
            .delete()
            .await?;
        for share in &validated {
            let existing_row = share.id.and_then(|id| existing.get(&id));
            let share_id = existing_row.map(|existing| existing.id).unwrap_or_else(laravel::str::uuid7);
            let granted_by = existing_row.map(|existing| existing.granted_by).unwrap_or(Some(actor_id));
            let created_at = existing_row.map(|existing| existing.created_at).unwrap_or_else(|| laravel::now().timestamp());
            let principal_type = share.principal_type.clone();
            let principal_id = share.principal_id.clone();
            let access_level = share.access_level.clone();
            let expires_at = share.expires_at;
            db::query!(
                "INSERT INTO library_asset_shares
                 (id, workspace_id, file_asset_id, principal_type, principal_id, access_level, granted_by, expires_at, created_at)
                 VALUES ({share_id}, {workspace_id}, {asset_id}, {principal_type}, {principal_id}, {access_level},
                         {granted_by}, {expires_at}, {created_at})"
            )
            .insert()
            .await?;
        }
        db::query!(
            "UPDATE library_assets SET revision = {new_revision}, updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await?;
    outcome?;
    let _ = audit::record_for(
        auth,
        "library_asset_shares_replaced",
        "library_asset",
        &asset_id.to_string(),
        serde_json::json!({ "share_count": validated.len() }),
    )
    .await;
    Ok(LibraryShareListDto {
        shares: fetch_shares(asset_id).await?,
    })
}

pub fn slugify_library_title(raw: &str, fallback_id: Uuid) -> String {
    let mut output = String::new();
    let mut pending = false;
    for character in raw.trim().chars() {
        let lower = character.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            if pending && !output.is_empty() {
                output.push('-');
            }
            pending = false;
            if output.len() < 60 {
                output.push(lower);
            }
        } else if matches!(character, ' ' | '-' | '_' | '.') && !output.is_empty() {
            pending = true;
        }
    }
    let truncated = output.chars().take(60).collect::<String>();
    let trimmed = truncated.trim_matches('-').to_owned();
    if trimmed.is_empty() {
        fallback_id.to_string().chars().take(8).collect()
    } else {
        trimmed
    }
}

pub fn valid_public_library_slug(raw: &str) -> bool {
    let trimmed = raw.trim();
    (1..=120).contains(&trimmed.len())
        && trimmed
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
}

fn normalize_public_slug(raw: Option<&str>) -> Result<String, AppError> {
    let slug = raw.unwrap_or_default().trim();
    if slug.is_empty() {
        return Err(AppError::LibraryInvalidSlug);
    }
    if !valid_public_library_slug(slug) {
        return Err(AppError::LibraryInvalidSlug);
    }
    Ok(slug.to_owned())
}

fn normalize_visibility(raw: &str) -> Result<String, AppError> {
    let value = raw.trim().to_owned();
    if matches!(
        value.as_str(),
        "private" | "shared_users" | "project" | "workspace" | "public_link"
    ) {
        Ok(value)
    } else {
        Err(AppError::InvalidInput("Invalid visibility".to_owned()))
    }
}

pub async fn update_asset(
    auth: &AuthUser,
    asset_id: Uuid,
    input: UpdateLibraryAssetRequest,
) -> Result<LibraryAssetEnvelopeDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    if !can_view_asset(auth, &row).await? {
        return Err(AppError::LibraryAssetNotFound);
    }
    if !can_edit_asset(auth, &row).await? {
        return Err(AppError::Forbidden);
    }
    let expected_revision = input
        .expected_revision
        .ok_or_else(|| AppError::InvalidInput("expectedRevision is required".to_owned()))?;
    if expected_revision != i64::from(row.revision) {
        return Err(AppError::RevisionConflict);
    }

    let title = match input.title.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 255 {
                return Err(AppError::InvalidInput("title is required".to_owned()));
            }
            trimmed.to_owned()
        }
        None => row.name.clone(),
    };
    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .unwrap_or(row.description.trim())
        .chars()
        .take(5000)
        .collect::<String>();
    let alt_text = input
        .alt_text
        .as_deref()
        .map(str::trim)
        .unwrap_or(row.alt_text.trim())
        .chars()
        .take(500)
        .collect::<String>();
    let folder = input
        .folder
        .as_deref()
        .map(str::trim)
        .unwrap_or(row.folder.trim())
        .chars()
        .take(255)
        .collect::<String>();
    let tags: Vec<String> = match input.tags.as_ref() {
        Some(raw) => {
            let mut seen = HashSet::new();
            let mut list = Vec::new();
            for item in raw {
                let trimmed = item.trim();
                if trimmed.is_empty() || trimmed.chars().count() > 64 {
                    continue;
                }
                if seen.insert(trimmed.to_lowercase()) {
                    list.push(trimmed.to_owned());
                }
                if list.len() >= 50 {
                    break;
                }
            }
            list
        }
        None => tags_from_json(&row.tags),
    };
    let visibility = match input.visibility.as_deref() {
        Some(raw) => normalize_visibility(raw)?,
        None => row.visibility.clone(),
    };
    if visibility == "project" && row.project_id == Uuid::nil() {
        return Err(AppError::InvalidInput(
            "Project visibility requires a project".to_owned(),
        ));
    }
    let allow_download = input.allow_download.unwrap_or(row.allow_download);
    let mut slug = row.slug.clone();
    if let Some(raw) = input.slug.as_deref() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            slug = None;
        } else {
            if !valid_public_library_slug(trimmed) {
                return Err(AppError::InvalidInput(
                    "Slug must be 1-120 URL-safe characters".to_owned(),
                ));
            }
            slug = Some(trimmed.to_owned());
        }
    }
    if visibility == "public_link" && slug.is_none() {
        slug = Some(slugify_library_title(&title, asset_id));
    }
    let mut password_hash = row.password_hash.clone();
    if let Some(raw) = input.password.as_deref() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            password_hash = None;
        } else {
            if trimmed.chars().count() > 128 {
                return Err(AppError::InvalidInput("password is too long".to_owned()));
            }
            password_hash = Some(hash_library_password(trimmed).await?);
        }
    }
    let expires_at = match input.expires_at {
        Some(inner) => validate_optional_timestamp(inner.as_deref())?,
        None => row.expires_at,
    };
    let max_downloads = match input.max_downloads {
        Some(Some(value)) => {
            if value < 0 {
                return Err(AppError::InvalidInput(
                    "maxDownloads must be a non-negative integer".to_owned(),
                ));
            }
            Some(value)
        }
        Some(None) => None,
        None => row.max_downloads,
    };
    let tags_json = serde_json::to_string(&tags).map_err(|_| AppError::InternalError)?;
    let new_revision = row.revision + 1;
    let workspace_id = auth.workspace_id;
    let update_result: Result<Option<i32>, _> = db::query!(
        "UPDATE library_assets
         SET name = {title}, description = {description}, alt_text = {alt_text}, folder = {folder},
             tags = {tags_json}::jsonb, visibility = {visibility}, allow_download = {allow_download},
             slug = {slug}, password_hash = {password_hash}, expires_at = {expires_at},
             max_downloads = {max_downloads}, revision = {new_revision}, updated_at = now()
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND revision = {expected_revision}
           AND deleted_at IS NULL
         RETURNING revision"
    )
    .update_returning_as::<i32>()
    .await;
    match update_result {
        Ok(Some(_)) => {}
        Ok(None) => return Err(AppError::RevisionConflict),
        Err(error) => {
            if error.to_string().contains("uq_library_assets_public_slug") {
                return Err(AppError::LibrarySlugTaken);
            }
            return Err(error.into());
        }
    }
    let updated = fetch_asset_row(workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    let _ = audit::record_for(
        auth,
        "library_asset_updated",
        "library_asset",
        &asset_id.to_string(),
        serde_json::json!({ "visibility": &updated.visibility, "revision": updated.revision }),
    )
    .await;
    Ok(LibraryAssetEnvelopeDto {
        asset: row_into_dto(updated),
    })
}

pub async fn transfer_asset(
    auth: &AuthUser,
    asset_id: Uuid,
    request: TransferLibraryAssetRequest,
) -> Result<LibraryAssetEnvelopeDto, AppError> {
    require_assets_feature(auth.workspace_id).await?;
    let row = fetch_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    if !can_manage_asset(auth, &row) && auth.role_id != crate::auth::ROLE_ADMIN {
        return Err(AppError::Forbidden);
    }
    let new_owner_id = request
        .new_owner_id
        .filter(|id| *id != Uuid::nil())
        .ok_or_else(|| AppError::InvalidInput("newOwnerId must be a valid user ID".to_owned()))?;
    if auth.role_id == crate::auth::ROLE_ADMIN
        && row.uploaded_by != Some(auth.id)
        && row.visibility == "private"
        && new_owner_id == auth.id
    {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let member: Option<Uuid> = db::query!(
        "SELECT u.id FROM users u
         JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id}
         WHERE u.id = {new_owner_id} AND m.is_active = true
         LIMIT 1"
    )
    .select_one_as::<Uuid>()
    .await?;
    if member.is_none() {
        return Err(AppError::InvalidInput(
            "The target user is not a member of this workspace".to_owned(),
        ));
    }
    let new_revision = row.revision + 1;
    db::query!(
        "UPDATE library_assets SET uploaded_by = {new_owner_id}, revision = {new_revision}, updated_at = now()
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .update()
    .await?;
    let updated = fetch_asset_row(workspace_id, asset_id)
        .await?
        .ok_or(AppError::LibraryAssetNotFound)?;
    Ok(LibraryAssetEnvelopeDto {
        asset: row_into_dto(updated),
    })
}

fn app_key_bytes() -> Vec<u8> {
    laravel::config()
        .app
        .key
        .clone()
        .unwrap_or_else(|| std::env::var("APP_KEY").unwrap_or_default())
        .into_bytes()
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

fn password_digest(password: &str) -> String {
    hex::encode(Sha256::digest(format!("tautan-file-v1:{password}").as_bytes()))
}

async fn hash_library_password(password: &str) -> Result<String, AppError> {
    let digest = password_digest(password);
    let hashed = hash::make(&digest).await?.into_string();
    Ok(format!("bcrypt-sha256-v1${hashed}"))
}

async fn verify_library_password(password: &str, stored: &str) -> bool {
    if let Some(hash_part) = stored.strip_prefix("bcrypt-sha256-v1$") {
        hash::check(&password_digest(password), hash_part).await
    } else {
        hash::check(password, stored).await
    }
}

pub fn file_grant_cookie_name(slug: &str) -> String {
    format!("tautan_file_{}", slug.replace('-', ""))
}

fn file_grant_signature(slug: &str, password_hash: &str, expiry: i64) -> String {
    let payload = format!("file-share-unlock:v1:{slug}:{password_hash}:{expiry}");
    hex::encode(hmac_sha256(&app_key_bytes(), payload.as_bytes()))
}

fn cookie_value(cookie_header: &str, name: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        if key.trim() == name {
            let value = value.trim().trim_matches('"');
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}

fn grant_is_valid(cookie_header: Option<&str>, slug: &str, password_hash: &str) -> bool {
    let Some(cookie_header) = cookie_header else {
        return false;
    };
    let name = file_grant_cookie_name(slug);
    let Some(value) = cookie_value(cookie_header, &name) else {
        return false;
    };
    let Some((expiry_raw, signature)) = value.split_once('.') else {
        return false;
    };
    if signature.is_empty() || signature.contains('.') {
        return false;
    }
    let Ok(expiry) = expiry_raw.parse::<i64>() else {
        return false;
    };
    if expiry <= laravel::now().timestamp().as_second() {
        return false;
    }
    let expected = file_grant_signature(slug, password_hash, expiry);
    constant_time_eq(signature.as_bytes(), expected.as_bytes())
}

fn file_unlock_cookie_header(slug: &str, password_hash: &str, expiry: i64) -> String {
    let signature = file_grant_signature(slug, password_hash, expiry);
    let secure = if laravel::config().app.url.trim().starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{}={expiry}.{signature}; Path=/api/v1/public/library/{slug}; HttpOnly; SameSite=Lax; Max-Age=43200{secure}",
        file_grant_cookie_name(slug)
    )
}

async fn find_public_library(slug: &str) -> Result<PublicLibraryRow, AppError> {
    let row: Option<PublicLibraryRow> = db::query!(
        "SELECT a.id, a.slug, a.name, a.description, a.original_name, a.mime_type, a.size_bytes,
                a.storage_path, w.name AS workspace_name, u.name AS owner_name, a.allow_download,
                a.password_hash, a.expires_at, a.max_downloads, a.download_count, a.view_count, a.version
         FROM library_assets a
         JOIN workspaces w ON w.id = a.workspace_id
         LEFT JOIN users u ON u.id = a.uploaded_by
         WHERE a.slug = {slug} AND a.visibility = 'public_link' AND a.deleted_at IS NULL
           AND a.scan_status NOT IN ('pending', 'quarantined')
         LIMIT 1"
    )
    .select_one_as::<PublicLibraryRow>()
    .await?;
    row.ok_or(AppError::LibraryAssetNotFound)
}

fn public_asset_dto(row: &PublicLibraryRow, unlocked: bool, now: Timestamp) -> PublicLibraryAssetDto {
    let extension = file_extension(&row.original_name);
    let password_required = row.password_hash.as_deref().is_some_and(|value| !value.is_empty());
    let expired = row.expires_at.is_some_and(|expiry| expiry <= now);
    let downloads_left = row.max_downloads.map(|max| (max - row.download_count).max(0));
    PublicLibraryAssetDto {
        slug: row.slug.clone(),
        title: row.name.clone(),
        description: row.description.clone(),
        category: library_category(&row.mime_type, &extension).to_owned(),
        mime_type: row.mime_type.clone(),
        file_ext: extension,
        size_bytes: row.size_bytes,
        original_name: row.original_name.clone(),
        workspace_name: row.workspace_name.clone(),
        owner_name: row.owner_name.clone(),
        allow_download: row.allow_download,
        password_required,
        unlocked: unlocked || !password_required,
        expired,
        downloads_left,
        expires_at: row.expires_at,
        download_count: row.download_count,
        view_count: row.view_count,
        version: row.version,
    }
}

pub async fn public_library_meta(slug: &str, cookie_header: Option<&str>) -> Result<PublicLibraryAssetDto, AppError> {
    let slug = normalize_public_slug(Some(slug))?;
    let row = find_public_library(&slug).await?;
    let now = laravel::now().timestamp();
    let unlocked = match row.password_hash.as_deref().filter(|value| !value.is_empty()) {
        Some(hash) => grant_is_valid(cookie_header, &slug, hash),
        None => true,
    };
    Ok(public_asset_dto(&row, unlocked, now))
}

pub async fn unlock_public_library(
    slug: &str,
    password: Option<&str>,
    cookie_header: Option<&str>,
) -> Result<PublicLibraryUnlock, AppError> {
    let slug = normalize_public_slug(Some(slug))?;
    let row = find_public_library(&slug).await?;
    let now = laravel::now().timestamp();
    let Some(stored) = row.password_hash.as_deref().filter(|value| !value.is_empty()) else {
        return Ok(PublicLibraryUnlock {
            response: LibraryUnlockResponse { unlocked: true },
            set_cookie: None,
        });
    };
    if grant_is_valid(cookie_header, &slug, stored) {
        return Ok(PublicLibraryUnlock {
            response: LibraryUnlockResponse { unlocked: true },
            set_cookie: None,
        });
    }
    let Some(password) = password.filter(|value| !value.trim().is_empty()) else {
        return Err(AppError::LibraryPasswordRequired);
    };
    if !verify_library_password(password, stored).await {
        return Err(AppError::LibraryInvalidPassword);
    }
    let expiry = now.as_second() + 43200;
    let set_cookie = file_unlock_cookie_header(&slug, stored, expiry);
    Ok(PublicLibraryUnlock {
        response: LibraryUnlockResponse { unlocked: true },
        set_cookie: Some(set_cookie),
    })
}

fn is_inline_public_mime(mime_type: &str) -> bool {
    let mime = mime_type.trim().to_ascii_lowercase();
    mime.starts_with("image/")
        || mime.starts_with("video/")
        || mime.starts_with("audio/")
        || mime == "application/pdf"
        || mime.starts_with("text/")
}

pub async fn public_library_content(
    slug: &str,
    download: bool,
    cookie_header: Option<&str>,
    thumb_only: bool,
) -> Result<PublicLibraryBytes, AppError> {
    let slug = normalize_public_slug(Some(slug))?;
    let mut row = find_public_library(&slug).await?;
    let now = laravel::now().timestamp();
    if row.expires_at.is_some_and(|expiry| expiry <= now) {
        return Err(AppError::LibraryLinkExpired);
    }
    if let Some(hash) = row.password_hash.as_deref().filter(|value| !value.is_empty())
        && !grant_is_valid(cookie_header, &slug, hash)
    {
        return Err(AppError::LibraryPasswordRequired);
    }
    if download && !row.allow_download {
        return Err(AppError::LibraryDownloadDisabled);
    }
    let asset_id = row.id;
    if download {
        let remaining: Option<i64> = db::query!(
            "UPDATE library_assets
             SET download_count = download_count + 1
             WHERE id = {asset_id} AND deleted_at IS NULL
               AND (max_downloads IS NULL OR download_count < max_downloads)
             RETURNING download_count"
        )
        .update_returning_as::<i64>()
        .await?;
        if remaining.is_none() {
            return Err(AppError::LibraryDownloadLimit);
        }
        row.download_count = remaining.unwrap_or(row.download_count + 1);
    }
    let path = storage_file_path(&row.storage_path).ok_or(AppError::LibraryAssetNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::LibraryAssetNotFound)?;
    let extension = file_extension(&row.original_name);
    if thumb_only && library_category(&row.mime_type, &extension) != "image" {
        return Err(AppError::LibraryAssetNotFound);
    }
    if !download {
        let incremented: Option<i64> = db::query!(
            "UPDATE library_assets SET view_count = view_count + 1
             WHERE id = {asset_id} AND deleted_at IS NULL RETURNING view_count"
        )
        .update_returning_as::<i64>()
        .await?;
        if let Some(views) = incremented {
            row.view_count = views;
        }
    }
    let is_svg = extension == "svg" || row.mime_type.to_ascii_lowercase().contains("svg");
    let inline = !download && !is_svg && is_inline_public_mime(&row.mime_type);
    let asset = public_asset_dto(&row, true, now);
    Ok(PublicLibraryBytes {
        asset,
        bytes,
        etag: format!("\"{}v{}\"", row.id, row.version),
        inline,
        sandbox: is_svg,
    })
}

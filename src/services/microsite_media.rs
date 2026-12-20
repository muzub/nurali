use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use laravel::db;
use laravel::http::UploadedFile;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::auth::{AuthUser, PERM_EDIT};
use crate::dto::microsite_media::MicrositeMediaDto;
use crate::services::{library, microsites};
use crate::support::AppError;

pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_VIDEO_BYTES: usize = 20 * 1024 * 1024;
pub const UPLOAD_REQUEST_LIMIT_BYTES: usize = MAX_VIDEO_BYTES + 1024 * 1024;
const MAX_MEDIA_PER_ASSET: i64 = 60;
const MAX_ASSET_MEDIA_BYTES: i64 = 250 * 1024 * 1024;
const ROOT: &str = "uploads";
const SUBDIR: &str = "microsite-media";
const CLEANUP_BATCH: i64 = 100;
const ORPHAN_AGE_SECONDS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone)]
pub struct MicrositeMediaFile {
    pub media: MicrositeMediaDto,
    pub bytes: Vec<u8>,
}

#[derive(db::FromRow)]
struct MediaRow {
    id: Uuid,
    workspace_id: Uuid,
    asset_id: Uuid,
    kind: String,
    original_name: String,
    mime_type: String,
    size_bytes: i64,
    storage_path: String,
    created_at: Timestamp,
    deleted_at: Option<Timestamp>,
}

impl MediaRow {
    fn into_dto(self) -> MicrositeMediaDto {
        MicrositeMediaDto {
            id: self.id,
            workspace_id: self.workspace_id,
            asset_id: self.asset_id,
            kind: self.kind,
            original_name: self.original_name,
            mime_type: self.mime_type,
            size: self.size_bytes,
            created_at: self.created_at,
            deleted_at: self.deleted_at,
        }
    }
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
        full_path.file_name().and_then(|name| name.to_str()).unwrap_or("media")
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

#[derive(db::FromRow)]
struct MicrositeRow {
    project_id: Option<Uuid>,
    owner_id: Uuid,
}

async fn authorize_asset(auth: &AuthUser, asset_id: Uuid) -> Result<(), AppError> {
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }
    if !microsites::feature_enabled(auth.workspace_id).await {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let microsite: Option<MicrositeRow> = db::query!(
        "SELECT project_id, owner_id FROM microsites
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<MicrositeRow>()
    .await?;
    let Some(microsite) = microsite else {
        let other_asset: Option<Uuid> = db::query!(
            "SELECT id FROM assets WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .select_one_as::<Uuid>()
        .await?;
        if other_asset.is_some() {
            return Err(AppError::InvalidMicrositeAssetType);
        }
        return Err(AppError::MicrositeMediaNotFound);
    };
    if microsite
        .project_id
        .is_some_and(|project_id| project_id != Uuid::nil() && !auth.can_access_project(project_id))
    {
        return Err(AppError::Forbidden);
    }
    if auth.role_id == "content_editor" && microsite.owner_id != auth.id {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

fn normalize_kind(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "image" => Ok("image"),
        "video" => Ok("video"),
        _ => Err(AppError::InvalidMicrositeMediaKind),
    }
}

fn detect_media(data: &[u8], original_name: &str, kind: &str) -> Result<(String, String), AppError> {
    let extension = original_name
        .rsplit_once('.')
        .map(|(_, extension)| extension.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let png = data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let jpeg = data.starts_with(&[0xFF, 0xD8, 0xFF]);
    let webp = data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP";
    let mp4 = data.len() >= 12 && &data[4..8] == b"ftyp";
    let webm = data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]);
    match (kind, extension.as_str()) {
        ("image", "png") if png => Ok(("image/png".to_owned(), "png".to_owned())),
        ("image", "jpg" | "jpeg") if jpeg => Ok(("image/jpeg".to_owned(), "jpg".to_owned())),
        ("image", "webp") if webp => Ok(("image/webp".to_owned(), "webp".to_owned())),
        ("video", "mp4") if mp4 => Ok(("video/mp4".to_owned(), "mp4".to_owned())),
        ("video", "webm") if webm => Ok(("video/webm".to_owned(), "webm".to_owned())),
        _ => Err(AppError::UnsupportedMicrositeMedia),
    }
}

pub async fn upload_media(
    auth: &AuthUser,
    asset_id: Uuid,
    kind_raw: &str,
    uploaded: Option<UploadedFile>,
) -> Result<MicrositeMediaDto, AppError> {
    authorize_asset(auth, asset_id).await?;
    let kind = normalize_kind(kind_raw)?;
    let Some(uploaded) = uploaded else {
        return Err(AppError::MissingMicrositeMediaFile);
    };
    let limit = if kind == "image" {
        MAX_IMAGE_BYTES
    } else {
        MAX_VIDEO_BYTES
    };
    if uploaded.size() > limit as u64 {
        return Err(AppError::FileTooLarge);
    }
    let bytes = uploaded.bytes().await.map_err(|_| AppError::SubmissionUploadFailed)?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(AppError::FileTooLarge);
    }
    let original_name = library::sanitize_file_name(Some(uploaded.client_name()));
    let (mime_type, extension) = detect_media(&bytes, &original_name, kind)?;
    let size = i64::try_from(bytes.len()).unwrap_or(0);

    let workspace_id = auth.workspace_id;
    #[derive(db::FromRow)]
    struct QuotaRow {
        total: i64,
        total_bytes: i64,
    }
    let quota: Option<QuotaRow> = db::query!(
        "SELECT COUNT(*) AS total, COALESCE(SUM(size_bytes), 0)::bigint AS total_bytes
         FROM microsite_media
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<QuotaRow>()
    .await?;
    let quota = quota.unwrap_or(QuotaRow {
        total: 0,
        total_bytes: 0,
    });
    if quota.total >= MAX_MEDIA_PER_ASSET || quota.total_bytes + size > MAX_ASSET_MEDIA_BYTES {
        return Err(AppError::MicrositeMediaQuotaExceeded);
    }

    let media_id = laravel::str::uuid7();
    let stored_name = format!("{media_id}.{extension}");
    let storage_path = format!("{SUBDIR}/{asset_id}/{stored_name}");
    store_blob(&storage_path, &bytes)?;
    let created_at = laravel::now().timestamp();
    let inserted = db::query!(
        "INSERT INTO microsite_media
         (id, workspace_id, asset_id, kind, original_name, stored_name, mime_type, size_bytes, storage_path,
          created_at)
         VALUES ({media_id}, {workspace_id}, {asset_id}, {kind}, {original_name}, {stored_name}, {mime_type},
                 {size}, {storage_path}, {created_at})"
    )
    .insert()
    .await;
    if inserted.is_err() {
        if let Some(path) = storage_file_path(&storage_path) {
            let _ = std::fs::remove_file(path);
        }
        return Err(AppError::SubmissionUploadFailed);
    }
    Ok(MicrositeMediaDto {
        id: media_id,
        workspace_id,
        asset_id,
        kind: kind.to_owned(),
        original_name,
        mime_type,
        size,
        created_at,
        deleted_at: None,
    })
}

pub async fn get_media(auth: &AuthUser, asset_id: Uuid, media_id_raw: &str) -> Result<MicrositeMediaFile, AppError> {
    authorize_asset(auth, asset_id).await?;
    let media_id = Uuid::parse_str(media_id_raw.trim()).map_err(|_| AppError::MicrositeMediaNotFound)?;
    let workspace_id = auth.workspace_id;
    let row: Option<MediaRow> = db::query!(
        "SELECT id, workspace_id, asset_id, kind, original_name, mime_type, size_bytes, storage_path, created_at,
                deleted_at
         FROM microsite_media
         WHERE id = {media_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<MediaRow>()
    .await?;
    let Some(row) = row else {
        return Err(AppError::MicrositeMediaNotFound);
    };
    let path = storage_file_path(&row.storage_path).ok_or(AppError::MicrositeMediaNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::MicrositeMediaNotFound)?;
    Ok(MicrositeMediaFile {
        media: row.into_dto(),
        bytes,
    })
}

fn contains_media_reference(content: &serde_json::Value, target: &str) -> bool {
    fn walk(value: &serde_json::Value, target: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => {
                for key in [
                    "avatarMediaId",
                    "avatar_media_id",
                    "backgroundMediaId",
                    "background_media_id",
                    "mediaId",
                    "media_id",
                    "posterMediaId",
                    "poster_media_id",
                ] {
                    if map.get(key).and_then(|value| value.as_str()).map(str::trim) == Some(target) {
                        return true;
                    }
                }
                for (key, nested) in map {
                    if key == "blocks"
                        && let Some(items) = nested.as_array()
                    {
                        for item in items {
                            if item.get("active").and_then(|value| value.as_bool()) == Some(false) {
                                continue;
                            }
                            if walk(item, target) {
                                return true;
                            }
                        }
                        continue;
                    }
                    if walk(nested, target) {
                        return true;
                    }
                }
                false
            }
            serde_json::Value::Array(items) => items.iter().any(|item| walk(item, target)),
            _ => false,
        }
    }
    walk(content, target)
}

pub async fn get_public_media(
    slug: &str,
    media_id_raw: &str,
    cookie_header: Option<&str>,
) -> Result<MicrositeMediaFile, AppError> {
    let media_id = Uuid::parse_str(media_id_raw.trim()).map_err(|_| AppError::MicrositeMediaNotFound)?;
    let context = microsites::public_microsite_media_context(slug, cookie_header).await?;
    let target = media_id.to_string();
    if !contains_media_reference(&context.content, &target) {
        return Err(AppError::MicrositeMediaNotFound);
    }
    let microsite_id = context.microsite_id;
    let workspace_id = context.workspace_id;
    let row: Option<MediaRow> = db::query!(
        "SELECT id, workspace_id, asset_id, kind, original_name, mime_type, size_bytes, storage_path, created_at,
                deleted_at
         FROM microsite_media
         WHERE id = {media_id} AND asset_id = {microsite_id} AND workspace_id = {workspace_id}
           AND deleted_at IS NULL"
    )
    .select_one_as::<MediaRow>()
    .await?;
    let Some(row) = row else {
        return Err(AppError::MicrositeMediaNotFound);
    };
    let path = storage_file_path(&row.storage_path).ok_or(AppError::MicrositeMediaNotFound)?;
    let bytes = std::fs::read(&path).map_err(|_| AppError::MicrositeMediaNotFound)?;
    Ok(MicrositeMediaFile {
        media: row.into_dto(),
        bytes,
    })
}

pub async fn delete_media(auth: &AuthUser, asset_id: Uuid, media_id_raw: &str) -> Result<(), AppError> {
    authorize_asset(auth, asset_id).await?;
    let media_id = Uuid::parse_str(media_id_raw.trim()).map_err(|_| AppError::MicrositeMediaNotFound)?;
    let workspace_id = auth.workspace_id;
    let updated = db::query!(
        "UPDATE microsite_media SET deleted_at = now()
         WHERE id = {media_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND deleted_at IS NULL"
    )
    .update()
    .await?;
    if updated == 0 {
        return Err(AppError::MicrositeMediaNotFound);
    }
    Ok(())
}

fn collect_media_files(directory: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            collect_media_files(&path, out);
        } else if file_type.is_file() {
            out.push(path);
        }
    }
}

pub async fn cleanup_media_files() -> Result<usize, AppError> {
    #[derive(db::FromRow)]
    struct DeletedMediaRow {
        id: Uuid,
        storage_path: String,
    }

    let rows: Vec<DeletedMediaRow> = db::query!(
        "SELECT id, storage_path FROM microsite_media
         WHERE deleted_at IS NOT NULL AND storage_path <> ''
         ORDER BY deleted_at ASC, id ASC
         LIMIT {CLEANUP_BATCH}"
    )
    .select_as::<DeletedMediaRow>()
    .await?;
    let mut removed = 0usize;
    for row in rows {
        let id = row.id;
        let storage_path = row.storage_path;
        let other_reference: Option<Uuid> = db::query!(
            "SELECT id FROM microsite_media
             WHERE storage_path = {storage_path} AND id <> {id}
             LIMIT 1"
        )
        .select_one_as::<Uuid>()
        .await?;
        if other_reference.is_some() {
            continue;
        }
        let mut removed_file = false;
        if let Some(path) = storage_file_path(&storage_path) {
            match std::fs::remove_file(&path) {
                Ok(()) => removed_file = true,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => continue,
            }
        }
        let updated = db::query!(
            "UPDATE microsite_media SET storage_path = ''
             WHERE id = {id} AND deleted_at IS NOT NULL AND storage_path = {storage_path}"
        )
        .update()
        .await?;
        if removed_file && updated == 1 {
            removed += 1;
        }
    }

    let referenced: Vec<String> = db::query!("SELECT storage_path FROM microsite_media WHERE storage_path <> ''")
        .select_as::<String>()
        .await?;
    let referenced: HashSet<String> = referenced.into_iter().map(|path| path.replace('\\', "/")).collect();
    let directory = Path::new(ROOT).join(SUBDIR);
    let mut files = Vec::new();
    collect_media_files(&directory, &mut files);
    if let Some(cutoff) = SystemTime::now().checked_sub(Duration::from_secs(ORPHAN_AGE_SECONDS)) {
        files.sort();
        let mut orphan_removed = 0usize;
        for file in files {
            if orphan_removed >= CLEANUP_BATCH as usize {
                break;
            }
            let Ok(relative) = file.strip_prefix(Path::new(ROOT)) else {
                continue;
            };
            let relative = relative.to_string_lossy().replace('\\', "/");
            if referenced.contains(&relative) {
                continue;
            }
            let Ok(metadata) = std::fs::metadata(&file) else {
                continue;
            };
            let Ok(modified) = metadata.modified() else {
                continue;
            };
            if modified >= cutoff {
                continue;
            }
            if std::fs::remove_file(&file).is_ok() {
                removed += 1;
                orphan_removed += 1;
            }
        }
    }

    Ok(removed)
}

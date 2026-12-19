use std::collections::HashSet;

use laravel::db;
use laravel::str::Uuid;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_EDIT};
use crate::dto::page_readiness::{PageReadinessDto, PageReadinessRequest, ReadinessIssueDto};
use crate::dto::pages::FieldDto;
use crate::services::pages::StoredPageSettings;
use crate::services::shortlinks::{self, StoredLinkSettings};
use crate::services::{google_auth, workspace_settings};
use crate::support::AppError;

const ALLOWED_FIELD_TYPES: &[&str] = &[
    "short",
    "paragraph",
    "lookup",
    "dropdown",
    "choice",
    "checkboxes",
    "date",
    "email",
    "number",
    "phone",
    "rating",
    "pin",
    "heading",
    "markdown",
    "break",
    "terms",
];
const CONTENT_BLOCK_TYPES: &[&str] = &["heading", "markdown", "break"];

#[derive(db::FromRow)]
struct ReadinessAssetRow {
    id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    asset_type: String,
    title: String,
    description: String,
    slug: String,
}

#[derive(db::FromRow)]
struct ReadinessDraftRow {
    fields: String,
    settings: String,
    link: String,
    revision: i32,
}

#[derive(db::FromRow)]
struct ReadinessDatasetRow {
    project_id: Uuid,
    archived: bool,
    key_column: String,
    version: i32,
    columns: String,
}

fn issue(
    code: &str,
    severity: &str,
    message: &str,
    field_id: Option<String>,
    resource_type: Option<&str>,
    resource_id: Option<String>,
    fix_target: String,
) -> ReadinessIssueDto {
    ReadinessIssueDto {
        code: code.to_owned(),
        severity: severity.to_owned(),
        message: message.to_owned(),
        field_id,
        block_id: None,
        resource_type: resource_type.map(str::to_owned),
        resource_id,
        fix_target,
    }
}

fn valid_field_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}

pub fn catalog_number_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        return String::new();
    }
    let stripped = trimmed.trim_start_matches('0');
    if stripped.is_empty() {
        "0".to_owned()
    } else {
        stripped.to_owned()
    }
}

pub fn catalog_number_valid(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty() && trimmed.len() <= 3 && trimmed.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn validate_catalog_block(number: &str) -> bool {
    if number.trim().is_empty() {
        true
    } else {
        catalog_number_valid(number)
    }
}

fn columns_contains(raw: &str, column: &str) -> Option<bool> {
    let value: Value = serde_json::from_str(raw).ok()?;
    let array = value.as_array()?;
    let mut parsed_any = false;
    for item in array {
        if let Some(text) = item.as_str() {
            parsed_any = true;
            if text == column {
                return Some(true);
            }
        } else if let Some(object) = item.as_object() {
            for key in ["name", "key", "id", "column"] {
                if let Some(text) = object.get(key).and_then(Value::as_str) {
                    parsed_any = true;
                    if text == column {
                        return Some(true);
                    }
                }
            }
        }
    }
    if parsed_any { Some(false) } else { None }
}

async fn check_dataset_field(
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    field: &FieldDto,
    field_id: Option<String>,
    issues: &mut Vec<ReadinessIssueDto>,
) -> Result<(), AppError> {
    let Some(master_id) = field.master_id else {
        return Ok(());
    };
    let target = field_id
        .as_deref()
        .map(|id| format!("field:{id}"))
        .unwrap_or_else(|| "fields".to_owned());
    let row: Option<ReadinessDatasetRow> = db::query!(
        "SELECT project_id, archived, key_column, version, columns::text AS columns
         FROM datasets
         WHERE id = {master_id} AND workspace_id = {workspace_id}
         LIMIT 1"
    )
    .select_one_as::<ReadinessDatasetRow>()
    .await
    .map_err(|_| AppError::ReadinessUnavailable)?;
    let Some(row) = row else {
        issues.push(issue(
            "MASTER_UNAVAILABLE",
            "blocker",
            "Dataset referensi tidak ditemukan di workspace.",
            field_id,
            Some("dataset"),
            Some(master_id.to_string()),
            target,
        ));
        return Ok(());
    };
    if row.archived || (row.project_id != Uuid::nil() && project_id != Some(row.project_id)) {
        issues.push(issue(
            "MASTER_UNAVAILABLE",
            "blocker",
            "Dataset referensi tidak aktif untuk proyek halaman ini.",
            field_id,
            Some("dataset"),
            Some(master_id.to_string()),
            target,
        ));
        return Ok(());
    }
    if row.key_column.trim().is_empty() {
        issues.push(issue(
            "LOOKUP_BINDING_INVALID",
            "blocker",
            "Kolom kunci dataset belum diatur.",
            field_id,
            Some("dataset"),
            Some(master_id.to_string()),
            target,
        ));
        return Ok(());
    }
    let pinned_version = field.master_version.unwrap_or(row.version);
    let version_exists: Option<i32> = db::query!(
        "SELECT version FROM dataset_versions
         WHERE dataset_id = {master_id} AND version = {pinned_version}
         LIMIT 1"
    )
    .scalar::<i32>()
    .await
    .map_err(|_| AppError::ReadinessUnavailable)?;
    if version_exists.is_none() {
        issues.push(issue(
            "MASTER_UNAVAILABLE",
            "blocker",
            "Versi dataset yang dipakai field tidak tersedia.",
            field_id,
            Some("dataset"),
            Some(master_id.to_string()),
            target,
        ));
        return Ok(());
    }
    let lookup_column = field.lookup_column.trim();
    if !lookup_column.is_empty() && columns_contains(&row.columns, lookup_column) == Some(false) {
        issues.push(issue(
            "AUTOFILL_COLUMN_INVALID",
            "blocker",
            "Kolom autofill tidak ditemukan pada dataset.",
            field_id,
            Some("dataset"),
            Some(master_id.to_string()),
            target,
        ));
    }
    Ok(())
}

pub async fn check_readiness(
    auth: &AuthUser,
    asset_id: Uuid,
    input: PageReadinessRequest,
) -> Result<PageReadinessDto, AppError> {
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }
    let expected_revision = input.expected_revision.unwrap_or(0);
    if expected_revision <= 0 {
        return Err(AppError::InvalidInput(
            "Save the draft and provide its current revision".to_owned(),
        ));
    }
    let workspace_id = auth.workspace_id;
    let asset: Option<ReadinessAssetRow> = db::query!(
        "SELECT id, project_id, owner_id, type AS asset_type, title, description, slug
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL
         LIMIT 1"
    )
    .select_one_as::<ReadinessAssetRow>()
    .await
    .map_err(|_| AppError::ReadinessUnavailable)?;
    let Some(asset) = asset else {
        return Err(AppError::InvalidInput("Invalid asset identifier".to_owned()));
    };
    if !matches!(asset.asset_type.as_str(), "page" | "link") {
        return Err(AppError::InvalidInput("Invalid asset identifier".to_owned()));
    }
    let project_access = match asset.project_id {
        Some(project_id) => auth.can_access_project(project_id),
        None => auth.has_all_projects() || asset.owner_id == auth.id,
    };
    if !project_access || (auth.role_id == "content_editor" && asset.owner_id != auth.id) {
        return Err(AppError::Forbidden);
    }
    let draft: Option<ReadinessDraftRow> = db::query!(
        "SELECT fields::text AS fields, settings::text AS settings, link::text AS link, revision
         FROM asset_drafts
         WHERE asset_id = {asset_id}
         LIMIT 1"
    )
    .select_one_as::<ReadinessDraftRow>()
    .await
    .map_err(|_| AppError::ReadinessUnavailable)?;
    let Some(draft) = draft else {
        return Err(AppError::InvalidInput(
            "Save the draft and provide its current revision".to_owned(),
        ));
    };
    if expected_revision != i64::from(draft.revision) {
        return Err(AppError::RevisionConflict);
    }

    let mut issues: Vec<ReadinessIssueDto> = Vec::new();
    let feature_key = if asset.asset_type == "page" { "pages" } else { "links" };
    let feature_enabled = workspace_settings::is_feature_enabled(workspace_id, feature_key)
        .await
        .map_err(|_| AppError::ReadinessUnavailable)?;
    if !feature_enabled {
        issues.push(issue(
            "FEATURE_DISABLED",
            "blocker",
            "Modul untuk aset ini sedang dinonaktifkan di workspace.",
            None,
            None,
            None,
            "settings".to_owned(),
        ));
    }

    let fields_value: Value = serde_json::from_str(&draft.fields).unwrap_or(Value::Null);
    let settings_value: Value = serde_json::from_str(&draft.settings).unwrap_or(Value::Null);
    let link_value: Value = serde_json::from_str(&draft.link).unwrap_or(Value::Null);

    if asset.asset_type == "page" {
        match serde_json::from_str::<Vec<FieldDto>>(&draft.fields) {
            Err(_) => issues.push(issue(
                "ASSET_INVALID",
                "blocker",
                "Draft field halaman tidak dapat dibaca.",
                None,
                None,
                None,
                "asset".to_owned(),
            )),
            Ok(fields) => {
                let mut seen_ids: HashSet<String> = HashSet::new();
                let mut input_fields = 0usize;
                for field in &fields {
                    let id = field.id.trim().to_owned();
                    let field_id = if id.is_empty() { None } else { Some(id.clone()) };
                    let target = field_id
                        .as_deref()
                        .map(|value| format!("field:{value}"))
                        .unwrap_or_else(|| "fields".to_owned());
                    let mut invalid = false;
                    if !valid_field_id(&id) {
                        issues.push(issue(
                            "FIELD_INVALID",
                            "blocker",
                            "ID field tidak valid.",
                            field_id.clone(),
                            None,
                            None,
                            target.clone(),
                        ));
                        invalid = true;
                    } else if !seen_ids.insert(id.clone()) {
                        issues.push(issue(
                            "DUPLICATE_FIELD_ID",
                            "blocker",
                            "ID field duplikat.",
                            Some(id.clone()),
                            None,
                            None,
                            target.clone(),
                        ));
                        invalid = true;
                    }
                    let field_type = field.field_type.trim().to_ascii_lowercase();
                    if !ALLOWED_FIELD_TYPES.contains(&field_type.as_str()) {
                        issues.push(issue(
                            "FIELD_INVALID",
                            "blocker",
                            "Tipe field tidak dikenali.",
                            field_id.clone(),
                            None,
                            None,
                            target.clone(),
                        ));
                        invalid = true;
                    } else {
                        if !CONTENT_BLOCK_TYPES.contains(&field_type.as_str()) {
                            input_fields += 1;
                        }
                        if matches!(field_type.as_str(), "dropdown" | "choice" | "checkboxes")
                            && field.options.is_empty()
                        {
                            issues.push(issue(
                                "FIELD_INVALID",
                                "blocker",
                                "Field pilihan tidak memiliki opsi.",
                                field_id.clone(),
                                None,
                                None,
                                target.clone(),
                            ));
                        }
                    }
                    if field.label.trim().is_empty() && !invalid {
                        issues.push(issue(
                            "FIELD_INVALID",
                            "blocker",
                            "Label field wajib diisi.",
                            field_id.clone(),
                            None,
                            None,
                            target.clone(),
                        ));
                    }
                    if !invalid {
                        check_dataset_field(workspace_id, asset.project_id, field, field_id, &mut issues).await?;
                    }
                }
                if input_fields == 0 {
                    issues.push(issue(
                        "EMPTY_PAGE",
                        "blocker",
                        "Halaman belum memiliki field input apa pun.",
                        None,
                        None,
                        None,
                        "fields".to_owned(),
                    ));
                }
            }
        }
        match serde_json::from_str::<StoredPageSettings>(&draft.settings) {
            Err(_) => issues.push(issue(
                "SETTINGS_INVALID",
                "blocker",
                "Pengaturan halaman tidak dapat dibaca.",
                None,
                None,
                None,
                "settings".to_owned(),
            )),
            Ok(settings) => {
                if settings.protected
                    && settings
                        .password_hash
                        .as_deref()
                        .is_none_or(|value| value.trim().is_empty())
                {
                    issues.push(issue(
                        "PASSWORD_REQUIRED",
                        "blocker",
                        "Halaman terproteksi membutuhkan kata sandi.",
                        None,
                        None,
                        None,
                        "settings".to_owned(),
                    ));
                }
                if settings.require_ui_sign_in {
                    let google_feature = workspace_settings::is_feature_enabled(workspace_id, "googleSignIn")
                        .await
                        .map_err(|_| AppError::ReadinessUnavailable)?;
                    let provider_ready = if google_feature {
                        google_auth::resolve_provider().await.ok().flatten().is_some()
                    } else {
                        false
                    };
                    if !provider_ready {
                        issues.push(issue(
                            "GOOGLE_AUTH_NOT_CONFIGURED",
                            "blocker",
                            "Halaman mewajibkan login Google tetapi penyedianya belum tersedia.",
                            None,
                            None,
                            None,
                            "settings".to_owned(),
                        ));
                    }
                }
            }
        }
    } else {
        match serde_json::from_str::<StoredLinkSettings>(&draft.link) {
            Err(_) => issues.push(issue(
                "SETTINGS_INVALID",
                "blocker",
                "Pengaturan tautan tidak dapat dibaca.",
                None,
                None,
                None,
                "link".to_owned(),
            )),
            Ok(settings) => {
                if settings.target.trim().is_empty() || shortlinks::validate_destination(&settings.target).is_err() {
                    issues.push(issue(
                        "LINK_TARGET_INVALID",
                        "blocker",
                        "Tautan tujuan tidak valid.",
                        None,
                        None,
                        None,
                        "link".to_owned(),
                    ));
                }
                if !settings.fallback_url.trim().is_empty()
                    && shortlinks::validate_destination(&settings.fallback_url).is_err()
                {
                    issues.push(issue(
                        "LINK_FALLBACK_INVALID",
                        "blocker",
                        "URL cadangan tautan tidak valid.",
                        None,
                        None,
                        None,
                        "link".to_owned(),
                    ));
                }
                if settings.protected
                    && settings
                        .password_hash
                        .as_deref()
                        .is_none_or(|value| value.trim().is_empty())
                {
                    issues.push(issue(
                        "PASSWORD_REQUIRED",
                        "blocker",
                        "Tautan terproteksi membutuhkan kata sandi.",
                        None,
                        None,
                        None,
                        "link".to_owned(),
                    ));
                }
            }
        }
    }

    if asset.asset_type == "page" {
        #[derive(db::FromRow)]
        struct WhatsAppChannelRow {
            whatsapp_enabled: bool,
            whatsapp_gateway_url: String,
        }
        let channel: Option<WhatsAppChannelRow> = db::query!(
            "SELECT whatsapp_enabled, COALESCE(whatsapp_gateway_url, '') AS whatsapp_gateway_url
             FROM workspace_notification_settings
             WHERE workspace_id = {workspace_id}"
        )
        .select_one_as::<WhatsAppChannelRow>()
        .await
        .ok()
        .flatten();
        if let Some(channel) = channel
            && channel.whatsapp_enabled
            && channel.whatsapp_gateway_url.trim().is_empty()
        {
            issues.push(issue(
                "WHATSAPP_GATEWAY_MISSING",
                "warning",
                "Gateway WhatsApp belum dikonfigurasi. Notifikasi WhatsApp tidak akan terkirim.",
                None,
                None,
                None,
                "settings".to_owned(),
            ));
        }
    }

    let fingerprint_source = json!({
        "id": asset.id,
        "workspace_id": workspace_id,
        "project_id": asset.project_id,
        "title": asset.title,
        "description": asset.description,
        "slug": asset.slug,
        "type": asset.asset_type,
        "revision": draft.revision,
        "fields": fields_value,
        "settings": settings_value,
        "link": link_value,
        "issues": issues,
    });
    let canonical = serde_json::to_vec(&fingerprint_source).map_err(|_| AppError::ReadinessUnavailable)?;
    let fingerprint = hex::encode(Sha256::digest(&canonical));
    if let Some(supplied) = input
        .fingerprint
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        && !supplied.eq_ignore_ascii_case(&fingerprint)
    {
        return Err(AppError::RevisionConflict);
    }

    let status = if issues.iter().any(|item| item.severity == "blocker") {
        "blocked"
    } else {
        "ready"
    };
    Ok(PageReadinessDto {
        revision: draft.revision,
        status: status.to_owned(),
        fingerprint,
        checked_at: laravel::now().timestamp(),
        issues,
    })
}

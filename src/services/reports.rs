use std::collections::BTreeMap;
use std::path::Path;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::Serialize;
use serde_json::Value;

use crate::auth::{AuthUser, PERM_EXPORT, PERM_RESPONSES, PERM_SENSITIVE};
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
pub use crate::dto::reports::ReportDownloadDto;
use crate::dto::reports::{ExportJobDto, ExportJobInput, ExportJobListDto, ExportJobResponseDto, ReportAbilitiesDto};
use crate::dto::shortlinks::AssetDto;
use crate::jobs::ProcessExportJob;
use crate::services::pages as page_service;
use crate::services::shortlinks as shortlink_service;
use crate::services::workspace_settings;
use crate::support::AppError;

const EXPORT_ADMISSION_LOCK: i64 = 1_910_202_602;
const MAX_PENDING_PER_REQUESTER: i64 = 64;
const MAX_PENDING_PER_WORKSPACE: i64 = 128;
const MAX_PENDING_GLOBAL: i64 = 1024;
const MAX_EXPORT_ROWS: usize = 10_000;
const MAX_EXPORT_CELLS: usize = 200_000;
const MAX_EXPORT_CELL_BYTES: usize = 8 * 1024 * 1024;
const MAX_EXPORT_OUTPUT_BYTES: usize = 32 * 1024 * 1024;
const TOO_LARGE_ERROR: &str = "export too large";
const EXPORT_FAILED_MESSAGE: &str = "Failed to export submissions";
const EXPORT_FILE_DIR: &str = "uploads/exports";
const PDF_ROWS_PER_PAGE: usize = 22;
const PDF_FIELD_LIMIT: usize = 4;
const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn sanitize_csv_cell(value: &str) -> String {
    let first = value.chars().next();
    let trimmed_first = value
        .trim_start_matches(&[' ', '\t', '\r', '\n', '\u{feff}'][..])
        .chars()
        .next();
    let dangerous = matches!(first, Some('\t' | '\r' | '\n')) || matches!(trimmed_first, Some('=' | '+' | '-' | '@'));
    if dangerous {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

pub fn archive_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let sanitized: String = base
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') {
                character
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    let trimmed = sanitized.trim_matches(&['.', '_'][..]);
    if trimmed.is_empty() {
        "file".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn unique_export_headers(labels: &[String], include_review: bool) -> Vec<String> {
    let mut headers: Vec<String> = Vec::new();
    for label in labels {
        push_unique_header(&mut headers, label);
    }
    for reserved in ["Submitted", "Receipt", "Form version"] {
        push_unique_header(&mut headers, reserved);
    }
    if include_review {
        push_unique_header(&mut headers, "Review status");
    }
    headers
}

fn push_unique_header(headers: &mut Vec<String>, base: &str) {
    if !headers.iter().any(|existing| existing == base) {
        headers.push(base.to_owned());
        return;
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base} [{suffix}]");
        if !headers.iter().any(|existing| existing == &candidate) {
            headers.push(candidate);
            return;
        }
        suffix += 1;
    }
}

fn ensure_export_permissions(auth: &AuthUser) -> Result<(), AppError> {
    if auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_EXPORT) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

async fn require_reports_feature(workspace_id: Uuid) -> Result<(), AppError> {
    workspace_settings::require_feature(workspace_id, "reports").await
}

fn ensure_project_access(auth: &AuthUser, project_id: Option<Uuid>) -> Result<(), AppError> {
    match project_id {
        Some(project_id) if project_id != Uuid::nil() && !auth.can_access_project(project_id) => {
            Err(AppError::Forbidden)
        }
        _ => Ok(()),
    }
}

fn is_exportable_field(field: &FieldDto) -> bool {
    !matches!(
        field.field_type.trim().to_ascii_lowercase().as_str(),
        "heading" | "markdown" | "break"
    )
}

pub fn abilities(auth: &AuthUser) -> ReportAbilitiesDto {
    ReportAbilitiesDto {
        export: auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_EXPORT),
        sensitive: auth.has_permission(PERM_SENSITIVE),
    }
}

pub async fn list_report_pages(auth: &AuthUser) -> Result<Vec<AssetDto>, AppError> {
    require_reports_feature(auth.workspace_id).await?;
    ensure_export_permissions(auth)?;
    let workspace_id = auth.workspace_id;
    let rows: Vec<shortlink_service::AssetRow> = db::query!(
        "SELECT id, workspace_id, project_id, owner_id, type AS asset_type, title, description, slug, status, color,
                revision, clicks, views, created_at, updated_at
         FROM assets
         WHERE workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL
         ORDER BY updated_at DESC, id ASC"
    )
    .select_as::<shortlink_service::AssetRow>()
    .await?;

    let mut pages = Vec::new();
    for row in rows {
        let mut asset = AssetDto::from(row);
        asset.project_id = asset.project_id.filter(|project_id| *project_id != Uuid::nil());
        let visible = auth.has_all_projects()
            || asset.owner_id == auth.id
            || asset.project_id.is_none()
            || asset
                .project_id
                .is_some_and(|project_id| auth.assigned_project_ids.contains(&project_id));
        if visible {
            pages.push(asset);
        }
    }
    Ok(pages)
}

#[derive(db::FromRow)]
struct ExportJobRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    requester_id: Uuid,
    format: String,
    status: String,
    download_token: Option<String>,
    file_name: String,
    file_size: i64,
    row_count: i32,
    error_message: String,
    expires_at: Timestamp,
    created_at: Timestamp,
    updated_at: Timestamp,
}

fn export_job_row_to_dto(row: ExportJobRow) -> ExportJobDto {
    ExportJobDto {
        id: row.id,
        workspace_id: row.workspace_id,
        project_id: row.project_id.filter(|project_id| *project_id != Uuid::nil()),
        asset_id: row.asset_id,
        requester_id: row.requester_id,
        format: row.format,
        status: row.status,
        download_token: row.download_token.filter(|token| !token.is_empty()),
        file_name: row.file_name,
        file_size: row.file_size,
        row_count: row.row_count,
        error_message: if row.error_message.trim().is_empty() {
            None
        } else {
            Some(row.error_message)
        },
        expires_at: row.expires_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

async fn load_export_asset(workspace_id: Uuid, asset_id: Uuid) -> Result<AssetDto, AppError> {
    let row: Option<shortlink_service::AssetRow> = db::query!(
        "SELECT id, workspace_id, project_id, owner_id, type AS asset_type, title, description, slug, status, color,
                revision, clicks, views, created_at, updated_at
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<shortlink_service::AssetRow>()
    .await?;
    let mut asset = AssetDto::from(row.ok_or(AppError::AssetNotFound)?);
    asset.project_id = asset.project_id.filter(|project_id| *project_id != Uuid::nil());
    Ok(asset)
}

#[derive(db::FromRow)]
struct FieldsTextRow {
    fields: String,
}

#[derive(db::FromRow)]
struct PublishedSnapshotRow {
    fields_snapshot: String,
    settings_snapshot: String,
}

fn parse_fields_json(text: &str) -> Result<Vec<FieldDto>, AppError> {
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid page fields: {error}")))
}

async fn load_draft_fields(asset_id: Uuid) -> Result<Vec<FieldDto>, AppError> {
    let row: Option<FieldsTextRow> =
        db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<FieldsTextRow>()
            .await?;
    match row {
        Some(row) => parse_fields_json(&row.fields),
        None => Ok(Vec::new()),
    }
}

async fn load_published_active_snapshot(asset_id: Uuid) -> Result<Option<PublishedSnapshotRow>, AppError> {
    let row: Option<PublishedSnapshotRow> = db::query!(
        "SELECT fields_snapshot::text AS fields_snapshot, settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND status = 'active'
         ORDER BY version DESC
         LIMIT 1"
    )
    .select_one_as::<PublishedSnapshotRow>()
    .await?;
    Ok(row)
}

fn published_exports_blocked(settings_text: &str) -> bool {
    let Ok(settings) = serde_json::from_str::<Value>(settings_text) else {
        return false;
    };
    let report = settings.get("report").or_else(|| settings.get("shared_report"));
    let enabled = report
        .and_then(|value| {
            value
                .get("enabled")
                .or_else(|| value.get("report_enabled"))
                .or_else(|| value.get("reportEnabled"))
        })
        .or_else(|| settings.get("report_enabled"))
        .or_else(|| settings.get("reportEnabled"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let allow = report
        .and_then(|value| value.get("allow_export").or_else(|| value.get("allowExport")))
        .or_else(|| settings.get("allow_export"))
        .or_else(|| settings.get("allowExport"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    enabled && !allow
}

fn normalize_status_filter(raw: Option<&str>) -> String {
    let trimmed = raw.unwrap_or_default().trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        String::new()
    } else {
        trimmed.to_owned()
    }
}

fn parse_optional_timestamp(raw: Option<&str>) -> Option<Timestamp> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<Timestamp>().ok()
}

pub async fn create_export_job(
    auth: &AuthUser,
    asset_id: Uuid,
    request: impl Into<ExportJobInput>,
) -> Result<ExportJobResponseDto, AppError> {
    require_reports_feature(auth.workspace_id).await?;
    ensure_export_permissions(auth)?;
    let input = request.into();
    let asset = load_export_asset(auth.workspace_id, asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;

    let requested_format = input
        .format
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let format = if requested_format.is_empty() {
        "csv".to_owned()
    } else if matches!(requested_format.as_str(), "csv" | "xlsx" | "pdf" | "zip") {
        requested_format
    } else {
        return Err(AppError::UnsupportedFormat);
    };

    let status_filter = normalize_status_filter(input.status_filter.as_deref());
    let date_from = parse_optional_timestamp(input.date_from.as_deref());
    let date_to = parse_optional_timestamp(input.date_to.as_deref());
    if let (Some(from), Some(to)) = (date_from, date_to)
        && from > to
    {
        return Err(AppError::ValidationFailed {
            field: "date_to".to_owned(),
            message: "date_to must be after date_from".to_owned(),
        });
    }

    let published_snapshot = if asset.status == "Published" {
        load_published_active_snapshot(asset_id).await?
    } else {
        None
    };
    let (raw_fields, exports_blocked) = match published_snapshot {
        Some(snapshot) => (
            parse_fields_json(&snapshot.fields_snapshot)?,
            published_exports_blocked(&snapshot.settings_snapshot),
        ),
        None => (load_draft_fields(asset_id).await?, false),
    };
    if format != "zip" && exports_blocked {
        return Err(AppError::ExportDisabled);
    }
    let export_fields: Vec<FieldDto> = raw_fields.into_iter().filter(is_exportable_field).collect();
    let fields_snapshot_json =
        serde_json::to_value(&export_fields).map_err(|error| AppError::Internal(error.to_string()))?;

    let job_id = laravel::str::uuid7();
    let job_simple = job_id.to_string().replace('-', "");
    let short_id: String = job_simple.chars().take(8).collect();
    let token_simple = laravel::str::uuid().to_string().replace('-', "");
    let download_token = format!("dl_{short_id}_{token_simple}");
    let slug = page_service::normalize_slug(&asset.slug);
    let slug = if slug.is_empty() { "page".to_owned() } else { slug };
    let file_name = format!("{slug}-export-{short_id}.{format}");
    let now_zoned = laravel::now();
    let expires_at = now_zoned.plus(24.hours()).timestamp();
    let include_sensitive = auth.has_permission(PERM_SENSITIVE);
    let workspace_id = auth.workspace_id;
    let project_id = asset.project_id;
    let requester_id = auth.id;
    let admission_lock = EXPORT_ADMISSION_LOCK;

    let admitted = db::transaction(async |_| {
        db::query!("SELECT pg_advisory_xact_lock({admission_lock})")
            .select_one()
            .await?;
        let requester_pending: i64 = db::query!(
            "SELECT COUNT(*) FROM export_jobs
             WHERE workspace_id = {workspace_id} AND requester_id = {requester_id}
               AND status IN ('queued', 'processing')"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        let workspace_pending: i64 = db::query!(
            "SELECT COUNT(*) FROM export_jobs
             WHERE workspace_id = {workspace_id} AND status IN ('queued', 'processing')"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        let global_pending: i64 =
            db::query!("SELECT COUNT(*) FROM export_jobs WHERE status IN ('queued', 'processing')")
                .scalar::<i64>()
                .await?
                .unwrap_or(0);
        if requester_pending >= MAX_PENDING_PER_REQUESTER
            || workspace_pending >= MAX_PENDING_PER_WORKSPACE
            || global_pending >= MAX_PENDING_GLOBAL
        {
            return Ok(false);
        }
        db::query!(
            "INSERT INTO export_jobs
             (id, workspace_id, project_id, asset_id, requester_id, format, status, download_token, storage_path,
              file_name, file_size, row_count, error_message, expires_at, created_at, updated_at, status_filter,
              date_from, date_to, include_sensitive, fields_snapshot)
             VALUES ({job_id}, {workspace_id}, {project_id}, {asset_id}, {requester_id}, {format}, 'queued',
                     {download_token}, '', {file_name}, 0, 0, '', {expires_at}, clock_timestamp(), clock_timestamp(),
                     {status_filter}, {date_from}, {date_to}, {include_sensitive}, {fields_snapshot_json})"
        )
        .insert()
        .await?;
        Ok(true)
    })
    .await?;
    if !admitted {
        return Err(AppError::ExportQueueFull);
    }

    if let Err(error) = (ProcessExportJob { job_id }).dispatch().await {
        let _ = mark_export_failed(job_id, EXPORT_FAILED_MESSAGE).await;
        return Err(AppError::from(error));
    }
    let job = find_export_job_by_id(job_id)
        .await?
        .ok_or_else(|| AppError::Internal("export job missing after creation".to_owned()))?;
    Ok(ExportJobResponseDto { job })
}

pub async fn create_export_job_web(
    auth: &AuthUser,
    asset_id: Uuid,
    request: impl Into<ExportJobInput>,
) -> Result<ExportJobResponseDto, AppError> {
    create_export_job(auth, asset_id, request).await
}

async fn find_export_job_by_id(job_id: Uuid) -> Result<Option<ExportJobDto>, AppError> {
    let row: Option<ExportJobRow> = db::query!(
        "SELECT id, workspace_id, project_id, asset_id, requester_id, format, status, download_token, file_name,
                file_size, row_count, error_message, expires_at, created_at, updated_at
         FROM export_jobs
         WHERE id = {job_id}"
    )
    .select_one_as::<ExportJobRow>()
    .await?;
    Ok(row.map(export_job_row_to_dto))
}

pub async fn list_export_jobs(auth: &AuthUser, asset_id: Uuid) -> Result<ExportJobListDto, AppError> {
    require_reports_feature(auth.workspace_id).await?;
    ensure_export_permissions(auth)?;
    let asset = load_export_asset(auth.workspace_id, asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;
    let workspace_id = auth.workspace_id;
    let rows: Vec<ExportJobRow> = db::query!(
        "SELECT id, workspace_id, project_id, asset_id, requester_id, format, status, download_token, file_name,
                file_size, row_count, error_message, expires_at, created_at, updated_at
         FROM export_jobs
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id}
         ORDER BY created_at DESC, id DESC
         LIMIT 20"
    )
    .select_as::<ExportJobRow>()
    .await?;
    Ok(ExportJobListDto {
        jobs: rows.into_iter().map(export_job_row_to_dto).collect(),
    })
}

pub async fn list_jobs_for_page(auth: &AuthUser, asset_id: Uuid) -> Result<ExportJobListDto, AppError> {
    list_export_jobs(auth, asset_id).await
}

pub async fn get_export_job(auth: &AuthUser, asset_id: Uuid, job_id: Uuid) -> Result<ExportJobResponseDto, AppError> {
    require_reports_feature(auth.workspace_id).await?;
    ensure_export_permissions(auth)?;
    let asset = load_export_asset(auth.workspace_id, asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;
    let workspace_id = auth.workspace_id;
    let row: Option<ExportJobRow> = db::query!(
        "SELECT id, workspace_id, project_id, asset_id, requester_id, format, status, download_token, file_name,
                file_size, row_count, error_message, expires_at, created_at, updated_at
         FROM export_jobs
         WHERE id = {job_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
    )
    .select_one_as::<ExportJobRow>()
    .await?;
    let job = export_job_row_to_dto(row.ok_or(AppError::ExportJobNotFound)?);
    Ok(ExportJobResponseDto { job })
}

#[derive(db::FromRow)]
struct DownloadJobRow {
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    format: String,
    status: String,
    storage_path: String,
    file_name: String,
    include_sensitive: bool,
    expires_at: Timestamp,
}

fn safe_storage_basename(storage_path: &str) -> Option<&str> {
    let trimmed = storage_path.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        None
    } else {
        Some(trimmed)
    }
}

fn content_type_for_format(format: &str) -> &'static str {
    match format {
        "csv" => "text/csv; charset=utf-8",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

pub async fn download_export(auth: &AuthUser, token_raw: &str) -> Result<ReportDownloadDto, AppError> {
    let token = token_raw.trim();
    if token.is_empty() {
        return Err(AppError::InvalidToken);
    }
    let row: Option<DownloadJobRow> = db::query!(
        "SELECT workspace_id, project_id, asset_id, format, status, storage_path, file_name, include_sensitive,
                expires_at
         FROM export_jobs
         WHERE download_token = {token}
         LIMIT 1"
    )
    .select_one_as::<DownloadJobRow>()
    .await?;
    let job = row.ok_or(AppError::ExportFileNotFound)?;
    if job.workspace_id != auth.workspace_id {
        return Err(AppError::ExportFileNotFound);
    }
    ensure_export_permissions(auth)?;
    require_reports_feature(auth.workspace_id).await?;
    if let Some(project_id) = job.project_id.filter(|project_id| *project_id != Uuid::nil())
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    if laravel::now().timestamp() > job.expires_at {
        return Err(AppError::TokenExpired);
    }
    let asset_id = job.asset_id;
    let workspace_id = job.workspace_id;
    let asset_exists: Option<Uuid> = db::query!(
        "SELECT id FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<Uuid>()
    .await?;
    if asset_exists.is_none() {
        return Err(AppError::ExportFileNotFound);
    }
    if job.include_sensitive && !auth.has_permission(PERM_SENSITIVE) {
        return Err(AppError::ExportDownloadForbidden);
    }
    if job.status != "completed" {
        return Err(AppError::ExportFileNotFound);
    }
    let Some(basename) = safe_storage_basename(&job.storage_path) else {
        return Err(AppError::ExportFileNotFound);
    };
    let path = Path::new(EXPORT_FILE_DIR).join(basename);
    let bytes = std::fs::read(&path).map_err(|_| AppError::ExportFileNotFound)?;
    Ok(ReportDownloadDto {
        file_name: job.file_name,
        content_type: content_type_for_format(&job.format).to_owned(),
        bytes,
    })
}

async fn load_direct_fields(asset_id: Uuid) -> Result<Vec<FieldDto>, AppError> {
    let draft: Option<FieldsTextRow> =
        db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<FieldsTextRow>()
            .await?;
    if let Some(row) = draft {
        return parse_fields_json(&row.fields);
    }
    match load_published_active_snapshot(asset_id).await? {
        Some(snapshot) => parse_fields_json(&snapshot.fields_snapshot),
        None => Ok(Vec::new()),
    }
}

#[derive(db::FromRow)]
struct ExportSubmissionRow {
    id: Uuid,
    receipt_number: String,
    status: String,
    answers: String,
    created_at: Timestamp,
}

fn format_json_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(flag) => {
            if *flag {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(format_json_value).collect::<Vec<_>>().join(", "),
        Value::Object(_) => serde_json::to_string(value).unwrap_or_default(),
    }
}

fn answer_export_text(answer: Option<&SubmissionAnswerDto>, field_sensitive: bool, include_sensitive: bool) -> String {
    let Some(answer) = answer else {
        return String::new();
    };
    if answer.pin_protected {
        return String::new();
    }
    if (field_sensitive || answer.sensitive) && !include_sensitive {
        return String::new();
    }
    format_json_value(&answer.value)
}

fn direct_answer_value<'a>(
    field: &FieldDto,
    answer: &'a SubmissionAnswerDto,
    include_sensitive: bool,
) -> Option<&'a Value> {
    if answer.value.is_null()
        || answer.pin_protected
        || field.field_type.eq_ignore_ascii_case("pin")
        || answer.field_type.eq_ignore_ascii_case("pin")
        || ((field.sensitive || answer.sensitive) && !include_sensitive)
    {
        None
    } else {
        Some(&answer.value)
    }
}

#[derive(Serialize)]
struct DirectExportItem {
    id: Uuid,
    receipt_number: String,
    status: String,
    created_at: String,
    answers: serde_json::Map<String, Value>,
}

fn build_direct_export_item(
    row: &ExportSubmissionRow,
    answers: &BTreeMap<String, SubmissionAnswerDto>,
    export_fields: &[FieldDto],
    include_sensitive: bool,
) -> DirectExportItem {
    let mut exported = serde_json::Map::new();
    for field in export_fields {
        let Some(answer) = answers.get(&field.id) else {
            continue;
        };
        let Some(value) = direct_answer_value(field, answer, include_sensitive) else {
            continue;
        };
        exported.insert(field.id.clone(), value.clone());
    }
    DirectExportItem {
        id: row.id,
        receipt_number: row.receipt_number.clone(),
        status: row.status.clone(),
        created_at: row.created_at.to_string(),
        answers: exported,
    }
}

pub async fn export_submissions_direct(
    auth: &AuthUser,
    asset_id: Uuid,
    format: Option<&str>,
) -> Result<ReportDownloadDto, AppError> {
    require_reports_feature(auth.workspace_id).await?;
    ensure_export_permissions(auth)?;
    let asset = load_export_asset(auth.workspace_id, asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;
    let want_json = format
        .map(str::trim)
        .is_some_and(|value| value.eq_ignore_ascii_case("json"));
    let raw_fields = load_direct_fields(asset_id).await.map_err(|_| AppError::ExportFailed)?;
    let export_fields: Vec<FieldDto> = raw_fields.into_iter().filter(is_exportable_field).collect();
    let workspace_id = auth.workspace_id;
    let rows: Vec<ExportSubmissionRow> = db::query!(
        "SELECT id, receipt_number, status, answers::text AS answers, created_at
         FROM submissions
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC
         LIMIT 10001"
    )
    .select_as::<ExportSubmissionRow>()
    .await
    .map_err(|_| AppError::ExportFailed)?;
    if rows.len() > MAX_EXPORT_ROWS {
        return Err(AppError::ExportTooLarge);
    }

    let asset_simple = asset_id.to_string().replace('-', "");
    let short_id: String = asset_simple.chars().take(8).collect();

    if want_json {
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let answers: BTreeMap<String, SubmissionAnswerDto> =
                serde_json::from_str(&row.answers).map_err(|_| AppError::ExportFailed)?;
            items.push(build_direct_export_item(&row, &answers, &export_fields, false));
        }
        let body = serde_json::to_string_pretty(&items).map_err(|_| AppError::ExportFailed)?;
        if body.len() > MAX_EXPORT_CELL_BYTES {
            return Err(AppError::ExportTooLarge);
        }
        return Ok(ReportDownloadDto {
            file_name: format!("submissions-{short_id}.json"),
            content_type: "application/json".to_owned(),
            bytes: body.into_bytes(),
        });
    }

    let mut headers: Vec<String> = vec![
        "Receipt Number".to_owned(),
        "Submission Date".to_owned(),
        "Status".to_owned(),
        "Assigned Officer".to_owned(),
        "SLA Status".to_owned(),
    ];
    headers.extend(export_fields.iter().map(|field| field.label.clone()));
    let mut output = csv_line(headers.iter().map(String::as_str));
    let mut total_bytes = output.len();
    for row in rows {
        let answers: BTreeMap<String, SubmissionAnswerDto> =
            serde_json::from_str(&row.answers).map_err(|_| AppError::ExportFailed)?;
        let date_text = row.created_at.to_string();
        let mut cells: Vec<String> = vec![row.receipt_number, date_text, row.status, String::new(), String::new()];
        for field in &export_fields {
            let value = answers
                .get(&field.id)
                .and_then(|answer| direct_answer_value(field, answer, false))
                .map(format_json_value)
                .unwrap_or_default();
            cells.push(value);
        }
        let line = csv_line(cells.iter().map(String::as_str));
        total_bytes = total_bytes.saturating_add(line.len());
        if total_bytes > MAX_EXPORT_CELL_BYTES {
            return Err(AppError::ExportTooLarge);
        }
        output.push_str(&line);
    }
    if output.len() > MAX_EXPORT_CELL_BYTES {
        return Err(AppError::ExportTooLarge);
    }
    Ok(ReportDownloadDto {
        file_name: format!("submissions-{short_id}.csv"),
        content_type: "text/csv; charset=utf-8".to_owned(),
        bytes: output.into_bytes(),
    })
}

#[derive(db::FromRow)]
struct ExportJobProcessRow {
    format: String,
    asset_id: Uuid,
    workspace_id: Uuid,
    status_filter: String,
    date_from: Option<Timestamp>,
    date_to: Option<Timestamp>,
    include_sensitive: bool,
    fields_snapshot: String,
}

#[derive(db::FromRow)]
struct ExportAssetRow {
    title: String,
    slug: String,
}

#[derive(Serialize)]
struct ZipManifestField<'a> {
    id: &'a str,
    label: &'a str,
    #[serde(rename = "type")]
    field_type: &'a str,
}

#[derive(Serialize)]
struct ZipManifest<'a> {
    schema_version: u8,
    generated_at: String,
    workspace_id: Uuid,
    asset_id: Uuid,
    asset_title: &'a str,
    asset_slug: &'a str,
    format: &'a str,
    include_sensitive: bool,
    status_filter: &'a str,
    date_from: Option<String>,
    date_to: Option<String>,
    row_count: i32,
    fields: Vec<ZipManifestField<'a>>,
}

const ZIP_README: &str = "Nuralink Export Archive
=======================

Arsip ZIP ini berisi / This ZIP archive contains:
- manifest.json    : metadata ekspor (workspace, halaman, filter, jumlah baris) / export metadata
- submissions.csv  : data submission dalam format CSV / submissions as CSV
- submissions.json : data submission dalam format JSON / submissions as JSON

Lampiran file submission belum tersedia pada build ini.
Submission file attachments are not available in this build.
";

pub(crate) struct ExportRenderRow {
    pub(crate) receipt_number: String,
    pub(crate) created_at: Timestamp,
    pub(crate) status: String,
    pub(crate) values: Vec<String>,
}

enum ExportOutcome {
    Ready { bytes: Vec<u8>, row_count: i32 },
    Failed(String),
}

fn valid_export_artifact_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.starts_with('.') {
        return false;
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return false;
    }
    let Some((_, extension)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(extension.to_ascii_lowercase().as_str(), "csv" | "xlsx" | "pdf" | "zip")
}

pub async fn cleanup_expired_exports() -> Result<usize, AppError> {
    #[derive(db::FromRow)]
    struct PathRow {
        storage_path: String,
    }
    let now = laravel::now().timestamp();
    let rows: Vec<PathRow> = db::query!(
        "SELECT DISTINCT storage_path FROM export_jobs
         WHERE storage_path <> '' AND expires_at < {now} AND status IN ('completed', 'failed')
         ORDER BY storage_path ASC
         LIMIT 100"
    )
    .select_as::<PathRow>()
    .await?;
    let mut removed = 0usize;
    for row in rows {
        let name = row.storage_path.trim();
        if !valid_export_artifact_name(name) {
            continue;
        }
        let storage_path = name.to_owned();
        let referenced: Option<bool> = db::query!(
            "SELECT EXISTS(
                SELECT 1 FROM export_jobs
                WHERE storage_path = {storage_path}
                  AND (expires_at >= {now} OR status IN ('queued', 'processing'))
             ) AS exists"
        )
        .scalar::<bool>()
        .await?;
        if referenced.unwrap_or(false) {
            continue;
        }
        let path = Path::new(EXPORT_FILE_DIR).join(name);
        match std::fs::remove_file(&path) {
            Ok(()) => removed += 1,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => continue,
        }
        db::query!(
            "UPDATE export_jobs SET storage_path = '', updated_at = now()
             WHERE storage_path = {storage_path} AND expires_at < {now}
               AND status IN ('completed', 'failed')"
        )
        .update()
        .await?;
    }
    Ok(removed)
}

pub async fn process_export_job(job_id: Uuid) -> Result<(), AppError> {
    let claimed = db::query!(
        "UPDATE export_jobs
         SET status = 'processing',
             updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
         WHERE id = {job_id} AND status IN ('queued', 'processing')"
    )
    .update()
    .await?;
    if claimed == 0 {
        return Ok(());
    }
    let job: Option<ExportJobProcessRow> = db::query!(
        "SELECT format, asset_id, workspace_id, status_filter, date_from, date_to, include_sensitive,
                fields_snapshot::text AS fields_snapshot
         FROM export_jobs
         WHERE id = {job_id}"
    )
    .select_one_as::<ExportJobProcessRow>()
    .await?;
    let Some(job) = job else {
        return Ok(());
    };
    match generate_export(&job).await {
        Ok(ExportOutcome::Ready { bytes, row_count }) => {
            let format = job.format.clone();
            match save_export_file(job_id, &format, &bytes) {
                Ok(storage_path) => {
                    let file_size = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
                    db::query!(
                        "UPDATE export_jobs
                         SET status = 'completed', file_size = {file_size}, row_count = {row_count},
                             storage_path = {storage_path}, error_message = '',
                             updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
                         WHERE id = {job_id} AND status = 'processing'"
                    )
                    .update()
                    .await?;
                }
                Err(()) => mark_export_failed(job_id, EXPORT_FAILED_MESSAGE).await?,
            }
        }
        Ok(ExportOutcome::Failed(message)) => mark_export_failed(job_id, &message).await?,
        Err(_) => mark_export_failed(job_id, EXPORT_FAILED_MESSAGE).await?,
    }
    Ok(())
}

async fn mark_export_failed(job_id: Uuid, message: &str) -> Result<(), AppError> {
    db::query!(
        "UPDATE export_jobs
         SET status = 'failed', error_message = {message}, storage_path = '', file_size = 0, row_count = 0,
             updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
         WHERE id = {job_id} AND status IN ('queued', 'processing')"
    )
    .update()
    .await?;
    Ok(())
}

fn save_export_file(job_id: Uuid, format: &str, bytes: &[u8]) -> Result<String, ()> {
    let directory = Path::new(EXPORT_FILE_DIR);
    std::fs::create_dir_all(directory).map_err(|_| ())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700));
    }
    let storage_path = format!("{job_id}.{format}");
    let full_path = directory.join(&storage_path);
    std::fs::write(&full_path, bytes).map_err(|_| ())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&full_path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(storage_path)
}

async fn generate_export(job: &ExportJobProcessRow) -> Result<ExportOutcome, AppError> {
    let fields: Vec<FieldDto> = match serde_json::from_str(&job.fields_snapshot) {
        Ok(fields) => fields,
        Err(_) => return Ok(ExportOutcome::Failed(EXPORT_FAILED_MESSAGE.to_owned())),
    };
    let asset_id = job.asset_id;
    let workspace_id = job.workspace_id;
    let rows: Vec<ExportSubmissionRow> = db::query!(
        "SELECT id, receipt_number, status, answers::text AS answers, created_at
         FROM submissions
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
         ORDER BY created_at DESC, id DESC"
    )
    .select_as::<ExportSubmissionRow>()
    .await?;

    let status_filter = job.status_filter.trim();
    let has_status_filter = !status_filter.is_empty() && !status_filter.eq_ignore_ascii_case("all");
    let mut filtered = Vec::new();
    for row in rows {
        if has_status_filter && row.status != status_filter {
            continue;
        }
        if job.date_from.as_ref().is_some_and(|from| row.created_at < *from) {
            continue;
        }
        if job.date_to.as_ref().is_some_and(|to| row.created_at > *to) {
            continue;
        }
        filtered.push(row);
        if filtered.len() > MAX_EXPORT_ROWS {
            return Ok(ExportOutcome::Failed(TOO_LARGE_ERROR.to_owned()));
        }
    }

    let column_count = 3usize.saturating_add(fields.len());
    if filtered.len().saturating_mul(column_count) > MAX_EXPORT_CELLS {
        return Ok(ExportOutcome::Failed(TOO_LARGE_ERROR.to_owned()));
    }

    let mut headers = vec![
        "Receipt Number".to_owned(),
        "Submission Date".to_owned(),
        "Status".to_owned(),
    ];
    headers.extend(fields.iter().map(|field| field.label.clone()));
    let mut total_cell_bytes: usize = headers.iter().map(String::len).sum();

    let mut render_rows = Vec::with_capacity(filtered.len());
    let mut zip_items: Vec<DirectExportItem> = Vec::new();
    for row in filtered {
        let answers: BTreeMap<String, SubmissionAnswerDto> = match serde_json::from_str(&row.answers) {
            Ok(answers) => answers,
            Err(_) => return Ok(ExportOutcome::Failed(EXPORT_FAILED_MESSAGE.to_owned())),
        };
        let mut values = Vec::with_capacity(fields.len());
        for field in &fields {
            let value = answer_export_text(answers.get(&field.id), field.sensitive, job.include_sensitive);
            total_cell_bytes = total_cell_bytes.saturating_add(value.len());
            values.push(value);
        }
        let date_text = row.created_at.to_string();
        total_cell_bytes = total_cell_bytes
            .saturating_add(row.receipt_number.len())
            .saturating_add(row.status.len())
            .saturating_add(date_text.len());
        if total_cell_bytes > MAX_EXPORT_CELL_BYTES {
            return Ok(ExportOutcome::Failed(TOO_LARGE_ERROR.to_owned()));
        }
        if job.format == "zip" {
            zip_items.push(build_direct_export_item(&row, &answers, &fields, job.include_sensitive));
        }
        render_rows.push(ExportRenderRow {
            receipt_number: row.receipt_number,
            created_at: row.created_at,
            status: row.status,
            values,
        });
    }

    let now = laravel::now().timestamp();
    let asset_row: Option<ExportAssetRow> = db::query!("SELECT title, slug FROM assets WHERE id = {asset_id}")
        .select_one_as::<ExportAssetRow>()
        .await?;
    let (asset_title, asset_slug) = asset_row.map(|row| (row.title, row.slug)).unwrap_or_default();
    let date_from_text = job.date_from.as_ref().map(ToString::to_string).unwrap_or_default();
    let date_to_text = job.date_to.as_ref().map(ToString::to_string).unwrap_or_default();
    let bytes = match job.format.as_str() {
        "csv" => build_csv(&headers, &render_rows),
        "xlsx" => {
            let context = XlsxContext {
                page_title: &asset_title,
                asset_id,
                format: &job.format,
                row_count: render_rows.len(),
                status_filter: &job.status_filter,
                date_from: date_from_text,
                date_to: date_to_text,
                include_sensitive: job.include_sensitive,
                generated_at: now,
            };
            build_xlsx(&headers, &render_rows, &context)
        }
        "pdf" => build_pdf(&asset_title, &fields, &render_rows, now),
        "zip" => {
            let row_count = i32::try_from(render_rows.len()).unwrap_or(i32::MAX);
            let manifest = ZipManifest {
                schema_version: 1,
                generated_at: now.to_string(),
                workspace_id,
                asset_id,
                asset_title: &asset_title,
                asset_slug: &asset_slug,
                format: &job.format,
                include_sensitive: job.include_sensitive,
                status_filter: &job.status_filter,
                date_from: job.date_from.as_ref().map(ToString::to_string),
                date_to: job.date_to.as_ref().map(ToString::to_string),
                row_count,
                fields: fields
                    .iter()
                    .map(|field| ZipManifestField {
                        id: &field.id,
                        label: &field.label,
                        field_type: &field.field_type,
                    })
                    .collect(),
            };
            let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|_| AppError::ExportFailed)?;
            let submissions_csv = build_csv(&headers, &render_rows);
            let submissions_json = serde_json::to_string_pretty(&zip_items).map_err(|_| AppError::ExportFailed)?;
            let entries: Vec<(&str, Vec<u8>)> = vec![
                ("manifest.json", manifest_json.into_bytes()),
                ("submissions.csv", submissions_csv),
                ("submissions.json", submissions_json.into_bytes()),
                ("README.txt", ZIP_README.as_bytes().to_vec()),
            ];
            build_zip(&entries)
        }
        _ => return Ok(ExportOutcome::Failed(EXPORT_FAILED_MESSAGE.to_owned())),
    };
    if bytes.len() > MAX_EXPORT_OUTPUT_BYTES {
        return Ok(ExportOutcome::Failed(TOO_LARGE_ERROR.to_owned()));
    }
    let row_count = i32::try_from(render_rows.len()).unwrap_or(i32::MAX);
    Ok(ExportOutcome::Ready { bytes, row_count })
}

fn csv_cell(raw: &str) -> String {
    let safe = sanitize_csv_cell(raw);
    if safe.contains(',') || safe.contains('"') || safe.contains('\r') || safe.contains('\n') {
        let mut quoted = String::with_capacity(safe.len() + 2);
        quoted.push('"');
        for character in safe.chars() {
            if character == '"' {
                quoted.push('"');
            }
            quoted.push(character);
        }
        quoted.push('"');
        quoted
    } else {
        safe
    }
}

fn csv_line<'a>(cells: impl IntoIterator<Item = &'a str>) -> String {
    let mut line = cells.into_iter().map(csv_cell).collect::<Vec<_>>().join(",");
    line.push('\n');
    line
}

pub(crate) fn build_csv(headers: &[String], rows: &[ExportRenderRow]) -> Vec<u8> {
    let mut output = csv_line(headers.iter().map(String::as_str));
    for row in rows {
        let date_text = row.created_at.to_string();
        let mut cells: Vec<&str> = Vec::with_capacity(3 + row.values.len());
        cells.push(row.receipt_number.as_str());
        cells.push(date_text.as_str());
        cells.push(row.status.as_str());
        cells.extend(row.values.iter().map(String::as_str));
        output.push_str(&csv_line(cells));
    }
    output.into_bytes()
}

const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn escape_xml(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            control if (control as u32) < 0x20 && !matches!(control, '\t' | '\n' | '\r') => {}
            other => escaped.push(other),
        }
    }
    escaped
}

fn xlsx_sheet_title(raw: &str, fallback: &str) -> String {
    let mapped: String = raw
        .chars()
        .map(|character| match character {
            ':' | '/' | '\\' | '?' | '*' => ' ',
            '[' => '(',
            ']' => ')',
            control if control.is_control() => ' ',
            other => other,
        })
        .collect();
    let limited: String = mapped.chars().take(31).collect();
    let trimmed = limited.trim().trim_matches('\'').trim();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn column_name(index: usize) -> String {
    let mut value = index + 1;
    let mut name = String::new();
    while value > 0 {
        let remainder = (value - 1) % 26;
        name.insert(0, (b'A' + remainder as u8) as char);
        value = (value - 1) / 26;
    }
    name
}

fn append_xlsx_row(xml: &mut String, row_index: usize, cells: &[String]) {
    xml.push_str(&format!("<row r=\"{row_index}\">"));
    for (column_index, cell) in cells.iter().enumerate() {
        let column = column_name(column_index);
        xml.push_str(&format!(
            "<c r=\"{column}{row_index}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            escape_xml(cell)
        ));
    }
    xml.push_str("</row>");
}

pub(crate) struct XlsxContext<'a> {
    pub(crate) page_title: &'a str,
    pub(crate) asset_id: Uuid,
    pub(crate) format: &'a str,
    pub(crate) row_count: usize,
    pub(crate) status_filter: &'a str,
    pub(crate) date_from: String,
    pub(crate) date_to: String,
    pub(crate) include_sensitive: bool,
    pub(crate) generated_at: Timestamp,
}

pub(crate) fn build_xlsx(headers: &[String], rows: &[ExportRenderRow], context: &XlsxContext<'_>) -> Vec<u8> {
    let sheet1_title = {
        let candidate = xlsx_sheet_title(context.page_title, "Responses");
        if candidate.eq_ignore_ascii_case("Report context") {
            "Responses".to_owned()
        } else {
            candidate
        }
    };

    let mut sheet1 = String::from(XML_DECL);
    sheet1.push_str("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>");
    append_xlsx_row(&mut sheet1, 1, headers);
    for (row_index, row) in rows.iter().enumerate() {
        let date_text = row.created_at.to_string();
        let mut cells = Vec::with_capacity(3 + row.values.len());
        cells.push(row.receipt_number.clone());
        cells.push(date_text);
        cells.push(row.status.clone());
        cells.extend(row.values.iter().cloned());
        append_xlsx_row(&mut sheet1, row_index + 2, &cells);
    }
    sheet1.push_str("</sheetData></worksheet>");

    let context_rows: Vec<(String, String)> = vec![
        ("Page".to_owned(), context.page_title.to_owned()),
        ("Page ID".to_owned(), context.asset_id.to_string()),
        ("Data as of".to_owned(), context.generated_at.to_string()),
        ("Format".to_owned(), context.format.to_ascii_lowercase()),
        ("Rows".to_owned(), context.row_count.to_string()),
        (
            "Status filter".to_owned(),
            if context.status_filter.trim().is_empty() {
                "All".to_owned()
            } else {
                context.status_filter.to_owned()
            },
        ),
        ("Date from".to_owned(), context.date_from.clone()),
        ("Date to".to_owned(), context.date_to.clone()),
        (
            "Sensitive data".to_owned(),
            if context.include_sensitive {
                "Included".to_owned()
            } else {
                "Excluded".to_owned()
            },
        ),
    ];
    let mut sheet2 = String::from(XML_DECL);
    sheet2.push_str("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>");
    for (row_index, (label, value)) in context_rows.iter().enumerate() {
        let cells = vec![label.clone(), value.clone()];
        append_xlsx_row(&mut sheet2, row_index + 1, &cells);
    }
    sheet2.push_str("</sheetData></worksheet>");

    let workbook = format!(
        "{XML_DECL}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/><sheet name=\"Report context\" sheetId=\"2\" r:id=\"rId2\"/></sheets></workbook>",
        escape_xml(&sheet1_title)
    );
    let content_types = format!(
        "{XML_DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/worksheets/sheet2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>"
    );
    let root_rels = format!(
        "{XML_DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
    );
    let workbook_rels = format!(
        "{XML_DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet2.xml\"/></Relationships>"
    );
    let entries: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", content_types.into_bytes()),
        ("_rels/.rels", root_rels.into_bytes()),
        ("xl/workbook.xml", workbook.into_bytes()),
        ("xl/_rels/workbook.xml.rels", workbook_rels.into_bytes()),
        ("xl/worksheets/sheet1.xml", sheet1.into_bytes()),
        ("xl/worksheets/sheet2.xml", sheet2.into_bytes()),
    ];
    build_zip(&entries)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = if crc & 1 != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

pub(crate) fn build_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut output = Vec::new();
    let mut offsets = Vec::with_capacity(entries.len());
    for (name, data) in entries {
        offsets.push(output.len() as u32);
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        output.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        output.extend_from_slice(&20u16.to_le_bytes());
        output.extend_from_slice(&0x0800u16.to_le_bytes());
        output.extend_from_slice(&0u16.to_le_bytes());
        output.extend_from_slice(&0u16.to_le_bytes());
        output.extend_from_slice(&0u16.to_le_bytes());
        output.extend_from_slice(&crc.to_le_bytes());
        output.extend_from_slice(&size.to_le_bytes());
        output.extend_from_slice(&size.to_le_bytes());
        output.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        output.extend_from_slice(&0u16.to_le_bytes());
        output.extend_from_slice(name_bytes);
        output.extend_from_slice(data);
    }
    let central_offset = output.len() as u32;
    let mut central = Vec::new();
    for ((name, data), offset) in entries.iter().zip(offsets.iter()) {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let central_size = central.len() as u32;
    output.extend_from_slice(&central);
    output.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    output.extend_from_slice(&0u16.to_le_bytes());
    output.extend_from_slice(&0u16.to_le_bytes());
    output.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    output.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    output.extend_from_slice(&central_size.to_le_bytes());
    output.extend_from_slice(&central_offset.to_le_bytes());
    output.extend_from_slice(&0u16.to_le_bytes());
    output
}

fn utc_date_label(timestamp: Timestamp) -> String {
    let raw = timestamp.format("%d|%m|%Y|%H|%M");
    let parts: Vec<&str> = raw.split('|').collect();
    if parts.len() != 5 {
        return raw;
    }
    let month = parts[1]
        .parse::<usize>()
        .ok()
        .and_then(|value| value.checked_sub(1))
        .and_then(|index| MONTH_NAMES.get(index))
        .copied()
        .unwrap_or("Jan");
    format!("{} {} {} {}:{} UTC", parts[0], month, parts[2], parts[3], parts[4])
}

fn pdf_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '(' => escaped.push_str("\\("),
            ')' => escaped.push_str("\\)"),
            '\r' | '\n' | '\t' => escaped.push(' '),
            printable if (printable as u32) >= 0x20 && (printable as u32) <= 0x7E => escaped.push(printable),
            _ => escaped.push('?'),
        }
    }
    escaped
}

fn fit_pdf_column(value: &str, width: usize) -> String {
    let mut fitted: String = value.chars().take(width).collect();
    let length = fitted.chars().count();
    if length < width {
        fitted.push_str(&" ".repeat(width - length));
    }
    fitted
}

fn pdf_row_line(cells: &[String], widths: &[usize]) -> String {
    let mut parts = Vec::with_capacity(widths.len());
    for (index, width) in widths.iter().enumerate() {
        let value = cells.get(index).map(String::as_str).unwrap_or_default();
        parts.push(fit_pdf_column(value, *width));
    }
    parts.join(" ")
}

pub(crate) fn build_pdf(
    page_title: &str,
    fields: &[FieldDto],
    rows: &[ExportRenderRow],
    generated_at: Timestamp,
) -> Vec<u8> {
    let trimmed_title = page_title.trim();
    let title_source = if trimmed_title.is_empty() {
        "Export"
    } else {
        trimmed_title
    };
    let title: String = title_source.chars().take(55).collect();
    let pdf_fields: Vec<&FieldDto> = fields.iter().take(PDF_FIELD_LIMIT).collect();
    let mut headers = vec!["Receipt".to_owned(), "Date".to_owned(), "Status".to_owned()];
    headers.extend(pdf_fields.iter().map(|field| field.label.clone()));
    let mut widths = vec![17usize, 23, 9];
    widths.extend(std::iter::repeat_n(15usize, pdf_fields.len()));

    let page_count = rows.len().div_ceil(PDF_ROWS_PER_PAGE).max(1);
    let mut contents = Vec::with_capacity(page_count);
    for page_index in 0..page_count {
        let mut content = String::new();
        content.push_str(&format!("BT /F1 15 Tf 36 806 Td ({}) Tj ET\n", pdf_escape(&title)));
        content.push_str(&format!(
            "BT /F1 9 Tf 36 784 Td (Data as of {}  |  Rows: {}  |  Format: PDF) Tj ET\n",
            pdf_escape(&utc_date_label(generated_at)),
            rows.len()
        ));
        content.push_str("BT /F2 6.5 Tf 36 752 Td\n");
        let header_line = pdf_row_line(&headers, &widths);
        content.push_str(&format!("({}) Tj\n", pdf_escape(&header_line)));
        let start = page_index * PDF_ROWS_PER_PAGE;
        let end = (start + PDF_ROWS_PER_PAGE).min(rows.len());
        if start < end {
            for row in &rows[start..end] {
                let mut cells = vec![
                    row.receipt_number.clone(),
                    utc_date_label(row.created_at),
                    row.status.clone(),
                ];
                cells.extend(row.values.iter().take(pdf_fields.len()).cloned());
                let line = pdf_row_line(&cells, &widths);
                content.push_str(&format!("0 -12 Td ({}) Tj\n", pdf_escape(&line)));
            }
        }
        content.push_str("ET\n");
        content.push_str(&format!(
            "BT /F1 8 Tf 36 30 Td (Page {} of {}) Tj ET\n",
            page_index + 1,
            page_count
        ));
        contents.push(content);
    }

    let first_page_object = 5usize;
    let kids: Vec<String> = (0..page_count)
        .map(|index| format!("{} 0 R", first_page_object + index * 2))
        .collect();
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_owned());
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        page_count
    ));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned());
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_owned());
    for (index, content) in contents.iter().enumerate() {
        let content_object = first_page_object + index * 2 + 1;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_object} 0 R >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        ));
    }

    let mut pdf: Vec<u8> = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

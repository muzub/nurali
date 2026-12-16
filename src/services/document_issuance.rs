use std::collections::{BTreeMap, HashSet};

use laravel::db;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::{Timestamp, ZonedDateTime};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, PERM_SENSITIVE};
pub use crate::dto::document_issuance::DocxIssueDownloadDto;
use crate::dto::document_issuance::{
    IssueDocumentRequest, IssueResponseDto, IssuedDocumentDto, SubmissionDocumentsViewDto,
    redacted_document_metadata as redact_metadata_value,
};
use crate::dto::documents::{DocumentBlockDto, DocumentSettingsDto, DocumentTemplateDto, FieldRowDto};
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
use crate::dto::shortlinks::AssetDto;
use crate::services::audit;
use crate::services::document_docx;
pub use crate::services::document_docx::{docx_substitute_placeholders, mm_to_twips, render_docx, sanitize_xml_string};
use crate::services::documents;
use crate::services::shortlinks as shortlink_service;
use crate::support::AppError;

const ISSUE_RATE_LIMIT_PER_MINUTE: u32 = 30;
const MAX_VERIFIED_ROWS: usize = 100;
const MAX_GRID_CELL_BYTES: usize = 500;
const MASK_BULLETS: &str = "••••";
const INLINE_RECORD_ERROR: &str = "inline template cannot be recorded";
const VERIFIED_NOT_USED_ERROR: &str = "verified rows are not used by this template";
const VERIFIED_REQUIRED_ERROR: &str = "verified rows are required";

const EN_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const ID_MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

#[derive(db::FromRow)]
struct WorkspaceRow {
    name: String,
    timezone: String,
}

#[derive(db::FromRow)]
struct SubmissionRecord {
    version: i32,
    status: String,
    review_stage: String,
    review_revision: i64,
    receipt_number: String,
    answers: String,
    created_at: Timestamp,
    anonymized_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct LockedSubmissionRow {
    version: i32,
    status: String,
    review_stage: String,
    review_revision: i64,
    anonymized_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct DraftFieldsRow {
    fields: String,
    revision: i32,
}

#[derive(db::FromRow)]
struct PublishedVersionRow {
    version: i32,
    fields_snapshot: String,
    settings_snapshot: String,
}

#[derive(db::FromRow)]
struct IssuedDocumentRow {
    id: Uuid,
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    document_template_id: Option<Uuid>,
    template_name: String,
    letter_number: String,
    letter_date: String,
    issue_city: String,
    signer_name: String,
    signer_nip: String,
    signer_title: String,
    format: String,
    issued_by: Option<Uuid>,
    issued_by_name: String,
    issued_at: Timestamp,
    metadata: String,
}

#[derive(db::FromRow)]
struct UserNameRow {
    name: String,
    email: String,
}

struct IssuanceContext {
    asset: AssetDto,
    workspace_name: String,
    workspace_timezone: String,
    submission: SubmissionRecord,
    settings: DocumentSettingsDto,
    published_fields: Vec<FieldDto>,
    draft_fields: Vec<FieldDto>,
    draft_revision: Option<i32>,
    active_published_version: Option<i32>,
    published_approval: bool,
    answers: BTreeMap<String, SubmissionAnswerDto>,
    safe_answers: BTreeMap<String, Value>,
    include_sensitive: bool,
}

struct RenderingInputs<'a> {
    context: &'a IssuanceContext,
    template: &'a DocumentTemplateDto,
    project_name: &'a str,
    visible_blocks: &'a [DocumentBlockDto],
    verified_rows: Option<&'a [Vec<String>]>,
    letter_number: &'a str,
    letter_date: &'a str,
    issue_city: &'a str,
    signer_name: &'a str,
    signer_title: &'a str,
    signer_nip: &'a str,
    request_signer_name: Option<&'a str>,
    request_signer_title: Option<&'a str>,
    request_signer_nip: Option<&'a str>,
    matched_auto: bool,
}

struct RenderedIssuance {
    template: DocumentTemplateDto,
    rendered_blocks: Vec<DocumentBlockDto>,
    variables: BTreeMap<String, String>,
    footer_text: Option<String>,
    render_sha256: String,
}

enum RecordOutcome {
    Inserted(Box<IssuedDocumentRow>),
    UniqueConflict,
}

#[derive(Clone, Copy)]
enum IssuanceFormat {
    Print,
    Docx,
}

impl IssuanceFormat {
    fn as_str(self) -> &'static str {
        match self {
            Self::Print => "print",
            Self::Docx => "docx",
        }
    }
}

enum IssuedDocumentPayload {
    Print(Box<IssueResponseDto>),
    Docx(DocxIssueDownloadDto),
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn invalid_input(message: impl Into<String>) -> AppError {
    AppError::InvalidInput(message.into())
}

pub fn redacted_document_metadata(metadata: &Value) -> Value {
    redact_metadata_value(metadata)
}

/// Deterministic registration identifier for an idempotent issue key.
pub fn deterministic_issue_id(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    user_id: Uuid,
    issue_key: Uuid,
) -> Uuid {
    let payload = format!("nuralink-issued-doc-v1:{workspace_id}:{asset_id}:{submission_id}:{user_id}:{issue_key}");
    let digest = Sha256::digest(payload.as_bytes());
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    let formatted = format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    );
    Uuid::parse_str(&formatted).unwrap_or_else(|_| Uuid::nil())
}

/// Formats a civil date for document letter dates (`en` or `id`).
pub fn format_document_date(year: i32, month: u32, day: u32, locale: &str) -> String {
    let index = month
        .checked_sub(1)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value < 12);
    let Some(index) = index else {
        return format!("{year:04}-{month:02}-{day:02}");
    };
    if locale.trim().eq_ignore_ascii_case("id") {
        format!("{day} {} {year:04}", ID_MONTHS[index])
    } else {
        format!("{} {day}, {year:04}", EN_MONTHS[index])
    }
}

/// Converts an answer value into its printable string form.
pub fn format_field_answer(value: &Value) -> String {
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
        Value::Array(items) => items
            .iter()
            .map(format_field_answer)
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(map) => {
            for key in ["name", "file_name", "value"] {
                if let Some(inner) = map.get(key)
                    && !inner.is_null()
                {
                    let formatted = format_field_answer(inner);
                    if !formatted.is_empty() {
                        return formatted;
                    }
                }
            }
            value.to_string()
        }
    }
}

fn is_content_field_type(field_type: &str) -> bool {
    matches!(field_type, "heading" | "markdown" | "break")
}

fn field_type_restricted(field_type: &str) -> bool {
    matches!(field_type, "pin" | "sensitive")
}

/// Builds the condition answer map. Restricted fields are always omitted, even when
/// `include_sensitive` is true.
pub fn build_condition_answers(
    fields: &[FieldDto],
    answers: &BTreeMap<String, SubmissionAnswerDto>,
    _include_sensitive: bool,
) -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    for field in fields {
        let field_type = field.field_type.trim().to_ascii_lowercase();
        if is_content_field_type(&field_type) || field.sensitive || field_type_restricted(&field_type) {
            continue;
        }
        if let Some(answer) = answers.get(&field.id) {
            if answer.pin_protected || answer.sensitive {
                continue;
            }
            result.insert(field.id.clone(), answer.value.clone());
        } else {
            result.insert(field.id.clone(), Value::String(String::new()));
        }
    }
    result
}

/// Builds safe condition answers using published fields and the current draft metadata, so a
/// field marked sensitive in either schema never feeds conditions.
pub fn build_safe_condition_answers(
    published_fields: &[FieldDto],
    current_fields: &[FieldDto],
    answers: &BTreeMap<String, SubmissionAnswerDto>,
) -> BTreeMap<String, Value> {
    let current_restricted: HashSet<&str> = current_fields
        .iter()
        .filter(|field| {
            let field_type = field.field_type.trim().to_ascii_lowercase();
            field.sensitive || field_type_restricted(&field_type) || is_content_field_type(&field_type)
        })
        .map(|field| field.id.as_str())
        .collect();
    let mut result = build_condition_answers(published_fields, answers, false);
    result.retain(|field_id, _| !current_restricted.contains(field_id.as_str()));
    result
}

async fn ensure_feature_enabled(workspace_id: Uuid) -> Result<(), AppError> {
    let enabled: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = 'documentStudio'"
    )
    .select_one_as::<bool>()
    .await
    .unwrap_or(None);
    if enabled == Some(false) {
        Err(AppError::FeatureDisabled)
    } else {
        Ok(())
    }
}

async fn enforce_issue_rate_limit(auth: &AuthUser) -> Result<(), AppError> {
    let key = format!("document-issue:{}", auth.id);
    match rate_limit::attempt(&key, Limit::per_minute(ISSUE_RATE_LIMIT_PER_MINUTE)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}

async fn load_page_asset(workspace_id: Uuid, asset_id: Uuid) -> Result<AssetDto, AppError> {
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

fn ensure_project_access(auth: &AuthUser, project_id: Option<Uuid>) -> Result<(), AppError> {
    match project_id {
        Some(project_id) if !auth.can_access_project(project_id) => Err(AppError::Forbidden),
        _ => Ok(()),
    }
}

async fn load_submission_record(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<SubmissionRecord, AppError> {
    let row: Option<SubmissionRecord> = db::query!(
        "SELECT version, status, review_stage, review_revision, receipt_number, answers::text AS answers,
                created_at, anonymized_at
         FROM submissions
         WHERE id = {submission_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
    )
    .select_one_as::<SubmissionRecord>()
    .await?;
    row.ok_or(AppError::SubmissionNotFound)
}

async fn load_workspace_row(workspace_id: Uuid) -> Result<WorkspaceRow, AppError> {
    let row: Option<WorkspaceRow> = db::query!("SELECT name, timezone FROM workspaces WHERE id = {workspace_id}")
        .select_one_as::<WorkspaceRow>()
        .await?;
    row.ok_or(AppError::WorkspaceNotFound)
}

async fn load_project_name(workspace_id: Uuid, project_id: Option<Uuid>) -> Result<String, AppError> {
    let Some(project_id) = project_id else {
        return Ok(String::new());
    };
    let name: Option<String> =
        db::query!("SELECT name FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
            .select_one_as::<String>()
            .await?;
    Ok(name.unwrap_or_default())
}

fn parse_fields(text: &str, label: &str) -> Result<Vec<FieldDto>, AppError> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid {label}: {error}")))
}

fn parse_answers(text: &str) -> Result<BTreeMap<String, SubmissionAnswerDto>, AppError> {
    if text.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid submission answers: {error}")))
}

fn parse_metadata(text: &str) -> Result<Value, AppError> {
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid issued document metadata: {error}")))
}

async fn load_context(auth: &AuthUser, asset_id: Uuid, submission_id: Uuid) -> Result<IssuanceContext, AppError> {
    let workspace_id = auth.workspace_id;
    let asset = load_page_asset(workspace_id, asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;
    let submission = load_submission_record(workspace_id, asset_id, submission_id).await?;
    let settings = documents::get_document_settings(auth).await?;
    let workspace = load_workspace_row(workspace_id).await?;

    let draft_row: Option<DraftFieldsRow> =
        db::query!("SELECT fields::text AS fields, revision FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<DraftFieldsRow>()
            .await?;
    let (draft_fields, draft_revision) = match draft_row {
        Some(row) => (parse_fields(&row.fields, "page fields")?, Some(row.revision)),
        None => (Vec::new(), None),
    };

    let active: Option<PublishedVersionRow> = db::query!(
        "SELECT version, fields_snapshot::text AS fields_snapshot, settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND status = 'active'
         ORDER BY version DESC
         LIMIT 1"
    )
    .select_one_as::<PublishedVersionRow>()
    .await?;
    let active_published_version = active.as_ref().map(|row| row.version);
    let published_row = match active {
        Some(row) => Some(row),
        None => {
            let submission_version = submission.version;
            db::query!(
                "SELECT version, fields_snapshot::text AS fields_snapshot, settings_snapshot::text AS settings_snapshot
                 FROM asset_published_versions
                 WHERE asset_id = {asset_id} AND version = {submission_version}
                 ORDER BY published_at DESC, id DESC
                 LIMIT 1"
            )
            .select_one_as::<PublishedVersionRow>()
            .await?
        }
    };
    let (published_fields, published_approval) = match published_row {
        Some(row) => {
            let fields = parse_fields(&row.fields_snapshot, "page fields snapshot")?;
            let approval = serde_json::from_str::<Value>(&row.settings_snapshot)
                .ok()
                .and_then(|value| value.get("approval").and_then(Value::as_bool))
                .unwrap_or(false);
            (fields, approval)
        }
        None => (draft_fields.clone(), false),
    };

    let answers = parse_answers(&submission.answers)?;
    let safe_answers = build_safe_condition_answers(&published_fields, &draft_fields, &answers);
    let include_sensitive = auth.has_permission(PERM_SENSITIVE);

    Ok(IssuanceContext {
        asset,
        workspace_name: workspace.name,
        workspace_timezone: workspace.timezone,
        submission,
        settings,
        published_fields,
        draft_fields,
        draft_revision,
        active_published_version,
        published_approval,
        answers,
        safe_answers,
        include_sensitive,
    })
}

async fn load_issuable_templates(auth: &AuthUser, asset_id: Uuid) -> Result<Vec<DocumentTemplateDto>, AppError> {
    let response = documents::list_templates(auth, Some(&asset_id.to_string()), true).await?;
    let mut templates: Vec<DocumentTemplateDto> = response
        .templates
        .into_iter()
        .filter(|template| template.is_active && template.purpose.trim().is_empty())
        .collect();
    templates.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.created_at.cmp(&right.created_at))
            .then_with(|| left.id.to_string().cmp(&right.id.to_string()))
    });
    Ok(templates)
}

fn status_matches(status: &str, review_stage: &str, target: &str) -> bool {
    status.trim().eq_ignore_ascii_case(target) || review_stage.trim().eq_ignore_ascii_case(target)
}

fn is_rejected(status: &str, review_stage: &str) -> bool {
    status_matches(status, review_stage, "rejected")
}

fn is_approved(status: &str, review_stage: &str) -> bool {
    status_matches(status, review_stage, "approved")
}

fn blocked_reason(context: &IssuanceContext) -> Option<(&'static str, &'static str)> {
    if context.submission.anonymized_at.is_some() {
        return Some(("anonymized", "Submission has been anonymized."));
    }
    if is_rejected(&context.submission.status, &context.submission.review_stage) {
        return Some(("rejected", "Submission has been rejected."));
    }
    if context.settings.require_approved_before_issue
        && context.published_approval
        && !is_approved(&context.submission.status, &context.submission.review_stage)
    {
        return Some(("approval_required", "Submission must be approved before issuing."));
    }
    None
}

async fn list_issued_documents(workspace_id: Uuid, submission_id: Uuid) -> Result<Vec<IssuedDocumentRow>, AppError> {
    let rows: Vec<IssuedDocumentRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, document_template_id, template_name, letter_number,
                letter_date, issue_city, signer_name, signer_nip, signer_title, format, issued_by, issued_by_name,
                issued_at, metadata::text AS metadata
         FROM issued_documents
         WHERE workspace_id = {workspace_id} AND submission_id = {submission_id}
         ORDER BY issued_at DESC, id DESC"
    )
    .select_as::<IssuedDocumentRow>()
    .await?;
    Ok(rows)
}

async fn load_issued_document(workspace_id: Uuid, record_id: Uuid) -> Result<Option<IssuedDocumentRow>, AppError> {
    let row: Option<IssuedDocumentRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, document_template_id, template_name, letter_number,
                letter_date, issue_city, signer_name, signer_nip, signer_title, format, issued_by, issued_by_name,
                issued_at, metadata::text AS metadata
         FROM issued_documents
         WHERE id = {record_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<IssuedDocumentRow>()
    .await?;
    Ok(row)
}

fn issued_document_to_dto(row: IssuedDocumentRow) -> Result<IssuedDocumentDto, AppError> {
    let metadata = parse_metadata(&row.metadata)?;
    Ok(IssuedDocumentDto {
        id: row.id,
        workspace_id: row.workspace_id,
        asset_id: row.asset_id,
        submission_id: row.submission_id,
        document_template_id: row.document_template_id,
        template_name: row.template_name,
        letter_number: row.letter_number,
        letter_date: row.letter_date,
        issue_city: row.issue_city,
        signer_name: row.signer_name,
        signer_nip: row.signer_nip,
        signer_title: row.signer_title,
        format: row.format,
        issued_by: row.issued_by,
        issued_by_name: row.issued_by_name,
        issued_at: row.issued_at,
        metadata: redact_metadata_value(&metadata),
    })
}

async fn load_issuer_name(user_id: Uuid) -> Result<String, AppError> {
    let row: Option<UserNameRow> = db::query!("SELECT name, email FROM users WHERE id = {user_id}")
        .select_one_as::<UserNameRow>()
        .await?;
    let Some(row) = row else {
        return Ok(String::new());
    };
    let name = row.name.trim();
    if !name.is_empty() {
        Ok(name.to_owned())
    } else {
        Ok(row.email.trim().to_owned())
    }
}

fn local_year_bounds(now: &ZonedDateTime, timezone: &str, year: i32) -> Result<(Timestamp, Timestamp), AppError> {
    let requested = local_zone_name(timezone);
    let zone = if now.in_tz(requested).is_ok() { requested } else { "UTC" };
    let start_year = i16::try_from(year).map_err(|_| AppError::Internal(format!("invalid local year: {year}")))?;
    let next_year = year
        .checked_add(1)
        .and_then(|value| i16::try_from(value).ok())
        .ok_or_else(|| AppError::Internal(format!("invalid local year: {year}")))?;
    let start = laravel::time::civil::date(start_year, 1, 1)
        .at(0, 0, 0, 0)
        .in_tz(zone)
        .map_err(|error| AppError::Internal(error.to_string()))?
        .timestamp();
    let end = laravel::time::civil::date(next_year, 1, 1)
        .at(0, 0, 0, 0)
        .in_tz(zone)
        .map_err(|error| AppError::Internal(error.to_string()))?
        .timestamp();
    Ok((start, end))
}

async fn count_issued_documents_in_year(
    workspace_id: Uuid,
    now: &ZonedDateTime,
    timezone: &str,
    year: i32,
) -> Result<i64, AppError> {
    let (start, end) = local_year_bounds(now, timezone, year)?;
    let count: Option<i64> = db::query!(
        "SELECT COUNT(*) AS count FROM issued_documents
         WHERE workspace_id = {workspace_id} AND issued_at >= {start} AND issued_at < {end}"
    )
    .scalar::<i64>()
    .await?;
    Ok(count.unwrap_or(0))
}

async fn letter_number_exists(workspace_id: Uuid, letter_number: &str) -> Result<bool, AppError> {
    let needle = letter_number.trim().to_lowercase();
    let existing: Option<Uuid> = db::query!(
        "SELECT id FROM issued_documents
         WHERE workspace_id = {workspace_id} AND lower(trim(letter_number)) = {needle}
         LIMIT 1"
    )
    .select_one_as::<Uuid>()
    .await?;
    Ok(existing.is_some())
}

fn validate_required_fields(
    template: &DocumentTemplateDto,
    variables: &BTreeMap<String, String>,
) -> Result<(), AppError> {
    for required in &template.required_fields {
        let field_id = required.trim();
        if field_id.is_empty() {
            continue;
        }
        let alias = format!("field:{field_id}");
        let value = variables
            .get(field_id)
            .or_else(|| variables.get(&alias))
            .map(|value| value.trim())
            .unwrap_or_default();
        if value.is_empty() || value == MASK_BULLETS {
            return Err(invalid_input(format!("required field {field_id} is missing or masked")));
        }
    }
    Ok(())
}

fn resolve_date_locale(template: &DocumentTemplateDto, settings: &DocumentSettingsDto) -> String {
    let template_locale = template.date_locale.trim().to_ascii_lowercase();
    if !template_locale.is_empty() {
        return template_locale;
    }
    let settings_locale = settings.default_date_locale.trim().to_ascii_lowercase();
    if settings_locale.is_empty() {
        "en".to_owned()
    } else {
        settings_locale
    }
}

fn local_zone_name(timezone: &str) -> &str {
    let zone = timezone.trim();
    if zone.is_empty() { "Asia/Jakarta" } else { zone }
}

fn local_date_parts(now: &ZonedDateTime, timezone: &str) -> (i32, u32, u32) {
    let local = now.in_tz(local_zone_name(timezone)).unwrap_or_else(|_| now.clone());
    (
        i32::from(local.year()),
        u32::try_from(local.month()).unwrap_or(1),
        u32::try_from(local.day()).unwrap_or(1),
    )
}

fn nonempty_trimmed(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn filter_visible_blocks(template: &DocumentTemplateDto, answers: &BTreeMap<String, Value>) -> Vec<DocumentBlockDto> {
    let mut visible = Vec::new();
    for block in &template.blocks {
        if let Some(condition) = block.condition.as_ref()
            && !documents::evaluate_condition(condition, answers)
        {
            continue;
        }
        let mut filtered = block.clone();
        if let Some(rows) = filtered.rows.take() {
            let mut visible_rows = Vec::with_capacity(rows.len());
            for row in rows {
                let keep = row
                    .condition
                    .as_ref()
                    .is_none_or(|condition| documents::evaluate_condition(condition, answers));
                if keep {
                    visible_rows.push(row);
                }
            }
            filtered.rows = Some(visible_rows);
        }
        visible.push(filtered);
    }
    visible
}

fn validate_verified_rows(
    visible_blocks: &[DocumentBlockDto],
    verified_rows: Option<&[Vec<String>]>,
    recording: bool,
) -> Result<Option<Vec<Vec<String>>>, AppError> {
    let grids: Vec<&DocumentBlockDto> = visible_blocks
        .iter()
        .filter(|block| block.block_type == "grid_table" && block.use_verified_rows == Some(true))
        .collect();
    let provided = verified_rows.filter(|rows| !rows.is_empty());
    if let Some(rows) = provided {
        if grids.is_empty() {
            return Err(invalid_input(VERIFIED_NOT_USED_ERROR));
        }
        if rows.len() > MAX_VERIFIED_ROWS {
            return Err(invalid_input("verified rows may not have more than 100 rows"));
        }
        for grid in &grids {
            let width = grid.columns.as_ref().map(Vec::len).unwrap_or(0);
            if width == 0 {
                return Err(invalid_input("grid_table columns are required"));
            }
            for row in rows {
                if row.len() != width {
                    return Err(invalid_input("verified row width must match columns"));
                }
            }
        }
        let mut trimmed = Vec::with_capacity(rows.len());
        for row in rows {
            let mut cells = Vec::with_capacity(row.len());
            for cell in row {
                if cell.len() > MAX_GRID_CELL_BYTES {
                    return Err(invalid_input("grid_table cell must be at most 500 bytes"));
                }
                cells.push(cell.trim().to_owned());
            }
            trimmed.push(cells);
        }
        return Ok(Some(trimmed));
    }
    if recording && !grids.is_empty() {
        return Err(invalid_input(VERIFIED_REQUIRED_ERROR));
    }
    Ok(None)
}

fn trim_replay_verified_rows(verified_rows: Option<&[Vec<String>]>) -> Option<Vec<Vec<String>>> {
    let rows = verified_rows.filter(|rows| !rows.is_empty())?;
    Some(
        rows.iter()
            .map(|row| row.iter().map(|cell| cell.trim().to_owned()).collect())
            .collect(),
    )
}

fn apply_signer_override(target: &mut Option<String>, value: Option<&str>) {
    if let Some(value) = nonempty_trimmed(value) {
        *target = Some(value.to_owned());
    }
}

fn substitute_optional(value: Option<String>, variables: &BTreeMap<String, String>) -> Option<String> {
    value.map(|text| documents::substitute_placeholders(&text, variables))
}

fn render_visible_blocks(
    visible_blocks: &[DocumentBlockDto],
    variables: &BTreeMap<String, String>,
    verified_rows: Option<&[Vec<String>]>,
    request_signer_name: Option<&str>,
    request_signer_title: Option<&str>,
    request_signer_nip: Option<&str>,
) -> Vec<DocumentBlockDto> {
    let mut rendered = Vec::with_capacity(visible_blocks.len());
    for block in visible_blocks {
        let mut out = block.clone();
        if out.block_type == "signature" {
            apply_signer_override(&mut out.role_title, request_signer_title);
            apply_signer_override(&mut out.signer_name, request_signer_name);
            apply_signer_override(&mut out.signer_nip, request_signer_nip);
        }
        if out.block_type == "grid_table"
            && out.use_verified_rows == Some(true)
            && let Some(rows) = verified_rows
        {
            out.cells = Some(rows.to_vec());
        }

        out.title = substitute_optional(out.title.take(), variables);
        out.number_template = substitute_optional(out.number_template.take(), variables);
        out.attachment_label = substitute_optional(out.attachment_label.take(), variables);
        out.subject = substitute_optional(out.subject.take(), variables);
        out.recipient_block = substitute_optional(out.recipient_block.take(), variables);
        out.body = substitute_optional(out.body.take(), variables);
        out.intro = substitute_optional(out.intro.take(), variables);
        out.city_template = substitute_optional(out.city_template.take(), variables);
        out.role_title = substitute_optional(out.role_title.take(), variables);
        out.signer_name = substitute_optional(out.signer_name.take(), variables);
        out.signer_nip = substitute_optional(out.signer_nip.take(), variables);
        out.secondary_role_title = substitute_optional(out.secondary_role_title.take(), variables);
        out.secondary_signer_name = substitute_optional(out.secondary_signer_name.take(), variables);
        out.secondary_signer_nip = substitute_optional(out.secondary_signer_nip.take(), variables);
        out.caption = substitute_optional(out.caption.take(), variables);

        if let Some(rows) = out.rows.take() {
            let rows: Vec<FieldRowDto> = rows
                .into_iter()
                .map(|mut row| {
                    row.label = documents::substitute_placeholders(&row.label, variables);
                    row.value_template = documents::substitute_placeholders(&row.value_template, variables);
                    row
                })
                .collect();
            out.rows = Some(rows);
        }
        if let Some(columns) = out.columns.take() {
            out.columns = Some(
                columns
                    .into_iter()
                    .map(|column| documents::substitute_placeholders(&column, variables))
                    .collect(),
            );
        }
        if let Some(cells) = out.cells.take() {
            out.cells = Some(
                cells
                    .into_iter()
                    .map(|row| {
                        row.into_iter()
                            .map(|cell| documents::substitute_placeholders(&cell, variables))
                            .collect()
                    })
                    .collect(),
            );
        }
        if let Some(items) = out.items.take() {
            out.items = Some(
                items
                    .into_iter()
                    .map(|item| documents::substitute_placeholders(&item, variables))
                    .collect(),
            );
        }
        rendered.push(out);
    }
    rendered
}

fn insert_variable_alias(variables: &mut BTreeMap<String, String>, key: &str, alias: &str, value: &str) {
    variables.insert(key.to_owned(), value.to_owned());
    variables.insert(alias.to_owned(), value.to_owned());
}

fn build_variables(input: &RenderingInputs<'_>) -> BTreeMap<String, String> {
    let context = input.context;
    let template = input.template;
    let date_locale = resolve_date_locale(template, &context.settings);
    let submitted_at = context.submission.created_at.to_string();
    let mut variables = BTreeMap::new();

    insert_variable_alias(
        &mut variables,
        "receipt_number",
        "nomor_tiket",
        &context.submission.receipt_number,
    );
    variables.insert("submitted_at".to_owned(), submitted_at.clone());
    variables.insert("tanggal_pengajuan".to_owned(), submitted_at);
    variables.insert("review_status".to_owned(), context.submission.status.clone());
    variables.insert("status".to_owned(), context.submission.status.clone());
    variables.insert("page_title".to_owned(), context.asset.title.clone());
    variables.insert("form_title".to_owned(), context.asset.title.clone());
    variables.insert("project_name".to_owned(), input.project_name.to_owned());
    variables.insert("workspace_name".to_owned(), context.workspace_name.clone());
    variables.insert("workspace_timezone".to_owned(), context.workspace_timezone.clone());
    variables.insert("date_locale".to_owned(), date_locale);
    insert_variable_alias(&mut variables, "letter_number", "nomor_surat", input.letter_number);
    insert_variable_alias(&mut variables, "letter_date", "tanggal_surat", input.letter_date);
    insert_variable_alias(&mut variables, "issue_city", "kota_terbit", input.issue_city);
    insert_variable_alias(&mut variables, "signer_name", "nama_penandatangan", input.signer_name);
    insert_variable_alias(
        &mut variables,
        "signer_title",
        "jabatan_penandatangan",
        input.signer_title,
    );
    insert_variable_alias(&mut variables, "signer_nip", "nip_penandatangan", input.signer_nip);
    variables.insert("assigned_officer".to_owned(), String::new());

    for field in &context.published_fields {
        let field_type = field.field_type.trim().to_ascii_lowercase();
        if is_content_field_type(&field_type) {
            continue;
        }
        let value = match context.answers.get(&field.id) {
            None => String::new(),
            Some(answer) => {
                let draft_field = context.draft_fields.iter().find(|candidate| candidate.id == field.id);
                let draft_type = draft_field
                    .map(|candidate| candidate.field_type.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let draft_sensitive = draft_field.is_some_and(|candidate| candidate.sensitive);
                let pin_protected = answer.pin_protected || field_type == "pin" || draft_type == "pin";
                let sensitive = field.sensitive
                    || answer.sensitive
                    || field_type == "sensitive"
                    || draft_sensitive
                    || draft_type == "sensitive";
                if pin_protected || (sensitive && !context.include_sensitive) {
                    MASK_BULLETS.to_owned()
                } else {
                    format_field_answer(&answer.value)
                }
            }
        };
        variables.insert(field.id.clone(), value.clone());
        variables.insert(format!("field:{}", field.id), value);
    }

    if let Some(rows) = input.verified_rows {
        for (row_index, row) in rows.iter().enumerate() {
            for (column_index, cell) in row.iter().enumerate() {
                variables.insert(format!("verified_row:{row_index}:{column_index}"), cell.clone());
            }
        }
    }

    variables
}

fn render_issuance(input: &RenderingInputs<'_>) -> Result<RenderedIssuance, AppError> {
    let variables = build_variables(input);
    let rendered_blocks = render_visible_blocks(
        input.visible_blocks,
        &variables,
        input.verified_rows,
        input.request_signer_name,
        input.request_signer_title,
        input.request_signer_nip,
    );
    let footer_text = {
        let footer = input.context.settings.footer_template.trim();
        if footer.is_empty() {
            None
        } else {
            Some(documents::substitute_placeholders(
                &input.context.settings.footer_template,
                &variables,
            ))
        }
    };
    let mut template = input.template.clone();
    template.blocks = input.visible_blocks.to_vec();
    let payload = IssueResponseDto {
        settings_revision: input.context.settings.revision,
        record: None,
        template: template.clone(),
        rendered_blocks: rendered_blocks.clone(),
        variables: variables.clone(),
        footer_text: footer_text.clone(),
        matched_auto: input.matched_auto,
    };
    let bytes = serde_json::to_vec(&payload).map_err(|error| AppError::Internal(error.to_string()))?;
    let render_sha256 = sha256_hex(&bytes);
    Ok(RenderedIssuance {
        template,
        rendered_blocks,
        variables,
        footer_text,
        render_sha256,
    })
}

pub async fn get_submission_documents(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<SubmissionDocumentsViewDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let context = load_context(auth, asset_id, submission_id).await?;
    let templates = load_issuable_templates(auth, asset_id).await?;
    let workspace_id = auth.workspace_id;
    let history_rows = list_issued_documents(workspace_id, submission_id).await?;
    let history_len = i64::try_from(history_rows.len()).unwrap_or(i64::MAX);
    let mut issued_documents = Vec::with_capacity(history_rows.len());
    for row in history_rows {
        issued_documents.push(issued_document_to_dto(row)?);
    }

    let recommended = documents::select_recommended_template(&templates, &context.safe_answers);
    let (recommended_template_id, matched_rule_summary, recommended_pattern) = match &recommended {
        Some(recommended) => {
            let summary = if recommended.matched {
                recommended
                    .template
                    .match_rule
                    .as_ref()
                    .map(|rule| format!("{} {} \"{}\"", rule.field_id, rule.operator, rule.value))
            } else {
                None
            };
            (
                Some(recommended.template.id),
                summary,
                recommended.template.default_number_pattern.trim().to_owned(),
            )
        }
        None => (None, None, String::new()),
    };
    let pattern = if recommended_pattern.is_empty() {
        context.settings.default_number_pattern.clone()
    } else {
        recommended_pattern
    };
    let now = laravel::now();
    let (year, month, _) = local_date_parts(&now, &context.workspace_timezone);
    let count = count_issued_documents_in_year(workspace_id, &now, &context.workspace_timezone, year)
        .await
        .unwrap_or(history_len);
    let suggested_letter_number = documents::format_number_pattern(&pattern, count + 1, year, month);
    let (blocked_reason_value, blocked_message) = match blocked_reason(&context) {
        Some((reason, message)) => (Some(reason.to_owned()), Some(message.to_owned())),
        None => (None, None),
    };

    Ok(SubmissionDocumentsViewDto {
        templates,
        issued_documents,
        recommended_template_id,
        matched_rule_summary,
        suggested_letter_number: Some(suggested_letter_number),
        settings: context.settings,
        blocked_reason: blocked_reason_value,
        blocked_message,
        include_sensitive: context.include_sensitive,
    })
}

pub async fn issue_submission_document(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    request: IssueDocumentRequest,
) -> Result<IssueResponseDto, AppError> {
    match issue_submission_document_core(auth, asset_id, submission_id, request, IssuanceFormat::Print).await? {
        IssuedDocumentPayload::Print(response) => Ok(*response),
        IssuedDocumentPayload::Docx(_) => Err(AppError::FormatDisabled),
    }
}

pub async fn issue_submission_document_docx(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    request: IssueDocumentRequest,
) -> Result<DocxIssueDownloadDto, AppError> {
    match issue_submission_document_core(auth, asset_id, submission_id, request, IssuanceFormat::Docx).await? {
        IssuedDocumentPayload::Docx(download) => Ok(download),
        IssuedDocumentPayload::Print(_) => Err(AppError::FormatDisabled),
    }
}

async fn issue_submission_document_core(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    request: IssueDocumentRequest,
    expected_format: IssuanceFormat,
) -> Result<IssuedDocumentPayload, AppError> {
    let workspace_id = auth.workspace_id;
    ensure_feature_enabled(workspace_id).await?;
    if !(auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_APPROVE)) {
        return Err(AppError::Forbidden);
    }
    let recording = request.record_issuance.unwrap_or(false);
    let explicit_template_id = request.template_id.filter(|id| *id != Uuid::nil());
    if explicit_template_id.is_none() && request.template.is_some() && recording {
        return Err(invalid_input(INLINE_RECORD_ERROR));
    }
    let requested_format = request
        .format
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let format = match (requested_format.as_str(), expected_format) {
        ("print", IssuanceFormat::Print) => IssuanceFormat::Print,
        ("docx", IssuanceFormat::Docx) => IssuanceFormat::Docx,
        _ => return Err(AppError::FormatDisabled),
    };
    enforce_issue_rate_limit(auth).await?;

    let app_now = laravel::now();
    let context = load_context(auth, asset_id, submission_id).await?;
    if let Some((reason, _)) = blocked_reason(&context) {
        return Err(match reason {
            "anonymized" => AppError::SubmissionAnonymized,
            "rejected" => AppError::SubmissionRejected,
            _ => AppError::ApprovalRequired,
        });
    }
    if let Some(expected) = request.expected_settings_revision
        && expected != context.settings.revision
    {
        return Err(AppError::RevisionConflict);
    }
    if matches!(format, IssuanceFormat::Docx) {
        let allowed = if recording {
            context.settings.allow_docx_export
        } else {
            context.settings.allow_docx_export || context.settings.allow_docx_preview_when_disabled
        };
        if !allowed {
            return Err(AppError::FormatDisabled);
        }
    }

    let request_digest = if recording {
        let bytes = serde_json::to_vec(&request).map_err(|error| AppError::Internal(error.to_string()))?;
        Some(sha256_hex(&bytes))
    } else {
        None
    };
    let deterministic_id = if recording {
        request
            .issue_key
            .filter(|key| *key != Uuid::nil())
            .map(|key| deterministic_issue_id(workspace_id, asset_id, submission_id, auth.id, key))
    } else {
        None
    };
    let replay_row = if let (Some(record_id), Some(digest)) = (deterministic_id, request_digest.as_deref()) {
        match load_issued_document(workspace_id, record_id).await? {
            Some(existing) => {
                let metadata = parse_metadata(&existing.metadata)?;
                let stored_request = metadata
                    .get("request_sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if stored_request != digest {
                    return Err(AppError::IssuanceInputsChanged);
                }
                Some(existing)
            }
            None => None,
        }
    } else {
        None
    };

    let templates = load_issuable_templates(auth, asset_id).await?;
    let mut template = if let Some(template_id) = explicit_template_id {
        templates
            .iter()
            .find(|template| template.id == template_id)
            .cloned()
            .ok_or(AppError::DocumentTemplateNotFound)?
    } else if let Some(inline) = request.template.clone() {
        let mut normalized =
            documents::normalize_and_validate_template(inline, &context.settings, asset_id, &context.published_fields)?;
        normalized.workspace_id = workspace_id;
        normalized
    } else {
        documents::select_recommended_template(&templates, &context.safe_answers)
            .map(|recommended| recommended.template)
            .ok_or(AppError::DocumentTemplateNotFound)?
    };
    let letterhead_source = template.letterhead_source.trim();
    if letterhead_source.is_empty() || letterhead_source.eq_ignore_ascii_case("workspace") {
        template.letterhead = context.settings.default_letterhead.clone();
    }
    let matched_auto = template
        .match_rule
        .as_ref()
        .is_some_and(|_| documents::template_rule_matches(&template, &context.safe_answers));
    let visible_blocks = filter_visible_blocks(&template, &context.safe_answers);
    let project_name = load_project_name(workspace_id, context.asset.project_id).await?;

    let request_signer_name = nonempty_trimmed(request.signer_name.as_deref());
    let request_signer_title = nonempty_trimmed(request.signer_title.as_deref());
    let request_signer_nip = nonempty_trimmed(request.signer_nip.as_deref());

    if let Some(existing) = replay_row {
        let verified_rows = trim_replay_verified_rows(request.verified_rows.as_deref());
        let rendered = render_issuance(&RenderingInputs {
            context: &context,
            template: &template,
            project_name: &project_name,
            visible_blocks: &visible_blocks,
            verified_rows: verified_rows.as_deref(),
            letter_number: &existing.letter_number,
            letter_date: &existing.letter_date,
            issue_city: &existing.issue_city,
            signer_name: &existing.signer_name,
            signer_title: &existing.signer_title,
            signer_nip: &existing.signer_nip,
            request_signer_name,
            request_signer_title,
            request_signer_nip,
            matched_auto,
        })?;
        let metadata = parse_metadata(&existing.metadata)?;
        let stored_render = metadata
            .get("render_sha256")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let settings_revision = metadata
            .get("document_settings_revision")
            .and_then(Value::as_i64)
            .unwrap_or(context.settings.revision);
        match format {
            IssuanceFormat::Print => {
                if stored_render != rendered.render_sha256 {
                    return Err(AppError::IssuanceInputsChanged);
                }
                validate_required_fields(&template, &rendered.variables)?;
                let record = issued_document_to_dto(existing)?;
                return Ok(IssuedDocumentPayload::Print(Box::new(IssueResponseDto {
                    settings_revision,
                    record: Some(record),
                    template: rendered.template,
                    rendered_blocks: rendered.rendered_blocks,
                    variables: rendered.variables,
                    footer_text: rendered.footer_text,
                    matched_auto,
                })));
            }
            IssuanceFormat::Docx => {
                let docx_bytes = document_docx::render_prepared_docx(
                    &rendered.template,
                    &rendered.rendered_blocks,
                    &rendered.variables,
                )?;
                let render_digest = sha256_hex(&docx_bytes);
                if stored_render != render_digest {
                    return Err(AppError::IssuanceInputsChanged);
                }
                validate_required_fields(&template, &rendered.variables)?;
                let file_name = document_docx::docx_issue_file_name(&template.name, &context.submission.receipt_number);
                return Ok(IssuedDocumentPayload::Docx(DocxIssueDownloadDto {
                    file_name,
                    bytes: docx_bytes,
                    record_id: Some(existing.id),
                    settings_revision,
                }));
            }
        }
    }

    let verified_rows = validate_verified_rows(&visible_blocks, request.verified_rows.as_deref(), recording)?;

    let visible_signature = visible_blocks.iter().find(|block| block.block_type == "signature");
    let signer_name = request_signer_name
        .map(str::to_owned)
        .or_else(|| {
            visible_signature
                .and_then(|block| nonempty_trimmed(block.signer_name.as_deref()))
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let signer_title = request_signer_title
        .map(str::to_owned)
        .or_else(|| {
            visible_signature
                .and_then(|block| nonempty_trimmed(block.role_title.as_deref()))
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let signer_nip = request_signer_nip
        .map(str::to_owned)
        .or_else(|| {
            visible_signature
                .and_then(|block| nonempty_trimmed(block.signer_nip.as_deref()))
                .map(str::to_owned)
        })
        .unwrap_or_default();

    if recording {
        if visible_signature.is_some() && (signer_name.trim().is_empty() || signer_title.trim().is_empty()) {
            return Err(AppError::SignerRequired);
        }
        let has_signature_image = visible_signature
            .and_then(|block| nonempty_trimmed(block.signature_image_asset_id.as_deref()))
            .is_some();
        if has_signature_image && !request.confirm_signature_image.unwrap_or(false) {
            return Err(AppError::SignatureConfirmRequired);
        }
    }

    let date_locale = resolve_date_locale(&template, &context.settings);
    let (year, month, local_day) = local_date_parts(&app_now, &context.workspace_timezone);
    let default_letter_date = format_document_date(year, month, local_day, &date_locale);
    let letter_date = nonempty_trimmed(request.letter_date.as_deref())
        .map(str::to_owned)
        .unwrap_or(default_letter_date);
    let issue_city = nonempty_trimmed(request.issue_city.as_deref())
        .map(str::to_owned)
        .unwrap_or_else(|| context.settings.default_city.trim().to_owned());

    let pattern = {
        let template_pattern = template.default_number_pattern.trim();
        if template_pattern.is_empty() {
            context.settings.default_number_pattern.trim().to_owned()
        } else {
            template_pattern.to_owned()
        }
    };
    let auto = request.auto_letter_number.unwrap_or(false);

    if !recording {
        let requested_number = nonempty_trimmed(request.letter_number.as_deref());
        let letter_number = if auto {
            let count = count_issued_documents_in_year(workspace_id, &app_now, &context.workspace_timezone, year)
                .await
                .unwrap_or(0);
            documents::format_number_pattern(&pattern, count + 1, year, month)
        } else if let Some(requested_number) = requested_number {
            requested_number.to_owned()
        } else {
            context.submission.receipt_number.clone()
        };
        let rendered = render_issuance(&RenderingInputs {
            context: &context,
            template: &template,
            project_name: &project_name,
            visible_blocks: &visible_blocks,
            verified_rows: verified_rows.as_deref(),
            letter_number: &letter_number,
            letter_date: &letter_date,
            issue_city: &issue_city,
            signer_name: &signer_name,
            signer_title: &signer_title,
            signer_nip: &signer_nip,
            request_signer_name,
            request_signer_title,
            request_signer_nip,
            matched_auto,
        })?;
        return match format {
            IssuanceFormat::Print => Ok(IssuedDocumentPayload::Print(Box::new(IssueResponseDto {
                settings_revision: context.settings.revision,
                record: None,
                template: rendered.template,
                rendered_blocks: rendered.rendered_blocks,
                variables: rendered.variables,
                footer_text: rendered.footer_text,
                matched_auto,
            }))),
            IssuanceFormat::Docx => {
                let bytes = document_docx::render_prepared_docx(
                    &rendered.template,
                    &rendered.rendered_blocks,
                    &rendered.variables,
                )?;
                let file_name = document_docx::docx_issue_file_name(&template.name, &context.submission.receipt_number);
                Ok(IssuedDocumentPayload::Docx(DocxIssueDownloadDto {
                    file_name,
                    bytes,
                    record_id: None,
                    settings_revision: context.settings.revision,
                }))
            }
        };
    }

    let manual_candidate = if auto {
        None
    } else if let Some(requested_number) = nonempty_trimmed(request.letter_number.as_deref()) {
        Some(requested_number.to_owned())
    } else if context.settings.require_letter_number {
        return Err(AppError::LetterNumberRequired);
    } else {
        Some(context.submission.receipt_number.clone())
    };
    let base_seq = if auto {
        count_issued_documents_in_year(workspace_id, &app_now, &context.workspace_timezone, year).await? + 1
    } else {
        0
    };
    let max_attempts: i64 = if auto { 5 } else { 1 };
    let issued_at = app_now.timestamp();
    let issued_by = Some(auth.id);
    let issued_by_name = load_issuer_name(auth.id).await?;
    let request_digest = request_digest.unwrap_or_default();
    let format_literal = format.as_str().to_owned();

    for attempt in 0..max_attempts {
        let letter_number = if auto {
            let candidate = documents::format_number_pattern(&pattern, base_seq + attempt, year, month);
            if letter_number_exists(workspace_id, &candidate).await? {
                if attempt + 1 >= max_attempts {
                    return Err(AppError::LetterNumberInUse);
                }
                continue;
            }
            candidate
        } else {
            let candidate = manual_candidate
                .clone()
                .unwrap_or_else(|| context.submission.receipt_number.clone());
            if letter_number_exists(workspace_id, &candidate).await? {
                return Err(AppError::LetterNumberInUse);
            }
            candidate
        };

        let rendered = render_issuance(&RenderingInputs {
            context: &context,
            template: &template,
            project_name: &project_name,
            visible_blocks: &visible_blocks,
            verified_rows: verified_rows.as_deref(),
            letter_number: &letter_number,
            letter_date: &letter_date,
            issue_city: &issue_city,
            signer_name: &signer_name,
            signer_title: &signer_title,
            signer_nip: &signer_nip,
            request_signer_name,
            request_signer_title,
            request_signer_nip,
            matched_auto,
        })?;
        validate_required_fields(&template, &rendered.variables)?;
        let (render_sha256, docx_bytes) = match format {
            IssuanceFormat::Print => (rendered.render_sha256.clone(), None),
            IssuanceFormat::Docx => {
                let bytes = document_docx::render_prepared_docx(
                    &rendered.template,
                    &rendered.rendered_blocks,
                    &rendered.variables,
                )?;
                let digest = sha256_hex(&bytes);
                (digest, Some(bytes))
            }
        };
        let record_id = deterministic_id.unwrap_or_else(laravel::str::uuid7);
        let metadata = json!({
            "request_sha256": request_digest,
            "render_sha256": &render_sha256,
            "page_size": template.page_size,
            "template_revision": template.revision,
            "document_settings_revision": context.settings.revision,
            "letterhead_asset_id": template.letterhead.logo_left_asset_id,
            "letterhead_preset": template.letterhead.preset,
            "matched_automatically": matched_auto,
            "signature_image_confirmed": request.confirm_signature_image.unwrap_or(false),
        });
        let metadata_text = serde_json::to_string(&metadata).map_err(|error| AppError::Internal(error.to_string()))?;
        let issue_file_name = document_docx::docx_issue_file_name(&template.name, &context.submission.receipt_number);
        let document_template_id = Some(template.id);
        let template_name = template.name.clone();
        let settings_revision = context.settings.revision;
        let initial_version = context.submission.version;
        let initial_status = context.submission.status.clone();
        let initial_review_stage = context.submission.review_stage.clone();
        let initial_review_revision = context.submission.review_revision;
        let initial_draft_revision = context.draft_revision;
        let initial_active_published_version = context.active_published_version;
        let require_approved = context.settings.require_approved_before_issue;
        let published_approval = context.published_approval;
        let issued_by_name_value = issued_by_name.clone();
        let format_literal_value = format_literal.clone();

        let outcome: Result<RecordOutcome, AppError> = db::transaction(async |_| {
            let locked: Option<LockedSubmissionRow> = db::query!(
                "SELECT version, status, review_stage, review_revision, anonymized_at
                 FROM submissions
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                 FOR UPDATE"
            )
            .select_one_as::<LockedSubmissionRow>()
            .await?;
            let Some(locked) = locked else {
                return Ok(Err(AppError::SubmissionNotFound));
            };
            if locked.anonymized_at.is_some() {
                return Ok(Err(AppError::SubmissionAnonymized));
            }
            if is_rejected(&locked.status, &locked.review_stage) {
                return Ok(Err(AppError::SubmissionRejected));
            }
            if require_approved && published_approval && !is_approved(&locked.status, &locked.review_stage) {
                return Ok(Err(AppError::ApprovalRequired));
            }
            if locked.version != initial_version
                || locked.status != initial_status
                || locked.review_stage != initial_review_stage
                || locked.review_revision != initial_review_revision
            {
                return Ok(Err(AppError::RevisionConflict));
            }
            let locked_draft: Option<i32> =
                db::query!("SELECT revision FROM asset_drafts WHERE asset_id = {asset_id} FOR UPDATE")
                    .select_one_as::<i32>()
                    .await?;
            if locked_draft != initial_draft_revision {
                return Ok(Err(AppError::RevisionConflict));
            }
            let active_version: Option<i32> = db::query!(
                "SELECT version FROM asset_published_versions
                 WHERE asset_id = {asset_id} AND status = 'active'
                 ORDER BY version DESC
                 LIMIT 1"
            )
            .select_one_as::<i32>()
            .await?;
            if active_version != initial_active_published_version {
                return Ok(Err(AppError::RevisionConflict));
            }

            let insert_result = db::query!(
                "INSERT INTO issued_documents
                 (id, workspace_id, asset_id, submission_id, document_template_id, template_name, letter_number,
                  letter_date, issue_city, signer_name, signer_nip, signer_title, format, issued_by, issued_by_name,
                  issued_at, metadata)
                 VALUES ({record_id}, {workspace_id}, {asset_id}, {submission_id}, {document_template_id},
                         {template_name}, {letter_number}, {letter_date}, {issue_city}, {signer_name}, {signer_nip},
                         {signer_title}, {format_literal_value}, {issued_by}, {issued_by_name_value}, {issued_at},
                         {metadata_text}::jsonb)"
            )
            .insert()
            .await;
            match insert_result {
                Ok(_) => {
                    let row: Option<IssuedDocumentRow> = db::query!(
                        "SELECT id, workspace_id, asset_id, submission_id, document_template_id, template_name,
                                letter_number, letter_date, issue_city, signer_name, signer_nip, signer_title, format,
                                issued_by, issued_by_name, issued_at, metadata::text AS metadata
                         FROM issued_documents
                         WHERE id = {record_id}"
                    )
                    .select_one_as::<IssuedDocumentRow>()
                    .await?;
                    match row {
                        Some(row) => Ok(Ok(RecordOutcome::Inserted(Box::new(row)))),
                        None => Ok(Err(AppError::Internal(
                            "issued document missing after insert".to_owned(),
                        ))),
                    }
                }
                Err(error) if db::is_unique_violation(&error) => Ok(Ok(RecordOutcome::UniqueConflict)),
                Err(error) => Err(error),
            }
        })
        .await?;
        let outcome = outcome?;

        match outcome {
            RecordOutcome::Inserted(row) => {
                let record = issued_document_to_dto(*row)?;
                let _ = audit::record_for(
                    auth,
                    "document_issued",
                    "issued_document",
                    &record.id.to_string(),
                    json!({ "letter_number": &record.letter_number, "format": format_literal }),
                )
                .await;
                return match format {
                    IssuanceFormat::Print => Ok(IssuedDocumentPayload::Print(Box::new(IssueResponseDto {
                        settings_revision,
                        record: Some(record),
                        template: rendered.template,
                        rendered_blocks: rendered.rendered_blocks,
                        variables: rendered.variables,
                        footer_text: rendered.footer_text,
                        matched_auto,
                    }))),
                    IssuanceFormat::Docx => {
                        let bytes = docx_bytes
                            .ok_or_else(|| AppError::Internal("docx bytes missing after rendering".to_owned()))?;
                        let record_id = Some(record.id);
                        Ok(IssuedDocumentPayload::Docx(DocxIssueDownloadDto {
                            file_name: issue_file_name,
                            bytes,
                            record_id,
                            settings_revision,
                        }))
                    }
                };
            }
            RecordOutcome::UniqueConflict => {
                if let Some(id) = deterministic_id
                    && let Some(existing) = load_issued_document(workspace_id, id).await?
                {
                    let stored_metadata = parse_metadata(&existing.metadata)?;
                    let stored_request = stored_metadata
                        .get("request_sha256")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if stored_request != request_digest {
                        return Err(AppError::IssuanceInputsChanged);
                    }
                    let stored_render = stored_metadata
                        .get("render_sha256")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if stored_render != render_sha256 {
                        return Err(AppError::IssuanceInputsChanged);
                    }
                    let stored_settings_revision = stored_metadata
                        .get("document_settings_revision")
                        .and_then(Value::as_i64)
                        .unwrap_or(settings_revision);
                    return match format {
                        IssuanceFormat::Print => {
                            let record = issued_document_to_dto(existing)?;
                            Ok(IssuedDocumentPayload::Print(Box::new(IssueResponseDto {
                                settings_revision: stored_settings_revision,
                                record: Some(record),
                                template: rendered.template,
                                rendered_blocks: rendered.rendered_blocks,
                                variables: rendered.variables,
                                footer_text: rendered.footer_text,
                                matched_auto,
                            })))
                        }
                        IssuanceFormat::Docx => {
                            let bytes = docx_bytes
                                .ok_or_else(|| AppError::Internal("docx bytes missing after rendering".to_owned()))?;
                            let record_id = Some(existing.id);
                            Ok(IssuedDocumentPayload::Docx(DocxIssueDownloadDto {
                                file_name: issue_file_name,
                                bytes,
                                record_id,
                                settings_revision: stored_settings_revision,
                            }))
                        }
                    };
                }
                if letter_number_exists(workspace_id, &letter_number).await? {
                    if auto && attempt + 1 < max_attempts {
                        continue;
                    }
                    return Err(AppError::LetterNumberInUse);
                }
                if auto && attempt + 1 < max_attempts {
                    continue;
                }
                return Err(AppError::Internal("issued document could not be recorded".to_owned()));
            }
        }
    }

    Err(AppError::LetterNumberInUse)
}

use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::auth::{
    AuthUser, PERM_APPROVE, PERM_CREATE, PERM_DELETE_OTHERS, PERM_DELETE_OWN, PERM_EDIT, PERM_RESPONSES, PERM_SETTINGS,
    ROLE_ADMIN, ROLE_SUPER_ADMIN,
};
use crate::dto::documents::{
    DeleteDocumentTemplateResponse, DocumentBlockDto, DocumentSettingsDto, DocumentSettingsInput, DocumentTemplateDto,
    DocumentTemplateInput, DocumentTemplateListResponse, DocumentTemplateResponse, DocxPreviewDownloadDto,
    FieldConditionDto, LetterheadDto, MarginsMm, PreviewDocxRequest, SignatoryPresetDto, UpdateDocumentSettingsRequest,
    UpdateDocumentTemplateRequest,
};
use crate::dto::pages::FieldDto;
use crate::dto::shortlinks::AssetDto;
use crate::services::audit;
use crate::services::document_docx;
use crate::services::shortlinks as shortlink_service;
use crate::support::AppError;

const DEFAULT_CITY: &str = "Jakarta";
const DEFAULT_NUMBER_PATTERN: &str = "{seq}/DOC/{year}";
const DEFAULT_DATE_LOCALE: &str = "en";
const DEFAULT_PAGE_SIZE: &str = "A4";
const DEFAULT_FONT_FAMILY: &str = "Times New Roman";
const DEFAULT_FONT_SIZE_PT: i32 = 12;
const MAX_BLOCKS: usize = 60;
const MAX_SIGNATORIES: usize = 20;
const MAX_REQUIRED_FIELDS: usize = 60;
const MAX_FIELD_ROWS: usize = 50;
const MAX_GRID_ROWS: usize = 100;
const MAX_GRID_CELL_BYTES: usize = 500;
const MAX_TEMBUSAN_ITEMS: usize = 30;
const DOCX_PREVIEW_RATE_LIMIT_PER_MINUTE: u32 = 20;
const BLOCK_TYPES: &[&str] = &[
    "title_number",
    "letter_meta",
    "paragraph",
    "grid_table",
    "field_table",
    "signature",
    "image",
    "tembusan",
    "spacer",
];

#[derive(db::FromRow)]
struct SettingsRow {
    document_settings: String,
}

#[derive(db::FromRow)]
struct FieldsTextRow {
    fields: String,
}

#[derive(db::FromRow)]
struct PageRefRow {
    id: Uuid,
    project_id: Option<Uuid>,
}

#[derive(db::FromRow)]
struct TemplateRevisionRow {
    revision: i32,
}

#[derive(db::FromRow)]
struct DocumentTemplateRow {
    id: Uuid,
    workspace_id: Uuid,
    asset_id: Uuid,
    owner_id: Option<Uuid>,
    name: String,
    purpose: String,
    is_default: bool,
    is_active: bool,
    priority: i32,
    match_rule: Option<String>,
    page_size: String,
    font_family: String,
    font_size_pt: i32,
    margins_mm: String,
    default_number_pattern: String,
    letterhead: String,
    letterhead_source: String,
    date_locale: String,
    required_fields: String,
    blocks: String,
    revision: i32,
    created_at: Timestamp,
    updated_at: Timestamp,
    updated_by: Option<Uuid>,
}

fn invalid_input(message: impl Into<String>) -> AppError {
    AppError::InvalidInput(message.into())
}

pub fn default_settings() -> DocumentSettingsDto {
    DocumentSettingsDto::default()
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

fn can_read_settings(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_EDIT)
        || auth.has_permission(PERM_APPROVE)
        || auth.has_permission(PERM_RESPONSES)
        || auth.has_permission(PERM_SETTINGS)
}

fn can_read_templates(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_EDIT) || auth.has_permission(PERM_APPROVE) || auth.has_permission(PERM_RESPONSES)
}

fn can_write_templates(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_EDIT) || auth.has_permission(PERM_CREATE)
}

fn can_delete_templates(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_DELETE_OWN) || auth.has_permission(PERM_DELETE_OTHERS)
}

fn ensure_project_access(auth: &AuthUser, project_id: Option<Uuid>) -> Result<(), AppError> {
    match project_id {
        Some(project_id) if !auth.can_access_project(project_id) => Err(AppError::Forbidden),
        _ => Ok(()),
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

async fn load_template_page(workspace_id: Uuid, asset_id: Uuid) -> Result<AssetDto, AppError> {
    match load_page_asset(workspace_id, asset_id).await {
        Ok(asset) => Ok(asset),
        Err(AppError::AssetNotFound) => Err(AppError::DocumentTemplateNotFound),
        Err(error) => Err(error),
    }
}

async fn load_draft_fields(asset_id: Uuid) -> Result<Vec<FieldDto>, AppError> {
    let row: Option<FieldsTextRow> =
        db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<FieldsTextRow>()
            .await?;
    match row {
        Some(row) => serde_json::from_str(&row.fields)
            .map_err(|error| AppError::Internal(format!("invalid page fields: {error}"))),
        None => Ok(Vec::new()),
    }
}

fn parse_stored_settings(text: &str) -> Result<DocumentSettingsDto, AppError> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| AppError::Internal(format!("invalid document settings: {error}")))?;
    let Some(object) = value.as_object() else {
        return Ok(default_settings());
    };
    if object.is_empty() || !object.contains_key("revision") {
        return Ok(default_settings());
    }
    serde_json::from_value::<DocumentSettingsDto>(value)
        .map_err(|error| AppError::Internal(format!("invalid document settings: {error}")))
}

async fn load_workspace_settings(workspace_id: Uuid) -> Result<DocumentSettingsDto, AppError> {
    let row: Option<SettingsRow> =
        db::query!("SELECT document_settings::text AS document_settings FROM workspaces WHERE id = {workspace_id}")
            .select_one_as::<SettingsRow>()
            .await?;
    let row = row.ok_or(AppError::WorkspaceNotFound)?;
    parse_stored_settings(&row.document_settings)
}

fn parse_json_text<T: DeserializeOwned>(text: &str, label: &str) -> Result<T, AppError> {
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid {label}: {error}")))
}

fn to_json_text<T: Serialize>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value).map_err(|error| AppError::Internal(error.to_string()))
}

fn template_row_to_dto(row: DocumentTemplateRow) -> Result<DocumentTemplateDto, AppError> {
    let margins_mm = parse_json_text::<MarginsMm>(&row.margins_mm, "template margins")?;
    let letterhead = parse_json_text::<LetterheadDto>(&row.letterhead, "template letterhead")?;
    let required_fields = parse_json_text::<Vec<String>>(&row.required_fields, "template required fields")?;
    let blocks = parse_json_text::<Vec<DocumentBlockDto>>(&row.blocks, "template blocks")?;
    let match_rule = match row
        .match_rule
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some("null") | None => None,
        Some(text) => Some(parse_json_text::<FieldConditionDto>(text, "template match rule")?),
    };
    Ok(DocumentTemplateDto {
        id: row.id,
        workspace_id: row.workspace_id,
        asset_id: row.asset_id,
        owner_id: row.owner_id,
        name: row.name,
        is_default: row.is_default,
        is_active: row.is_active,
        priority: row.priority,
        match_rule,
        page_size: row.page_size,
        font_family: row.font_family,
        font_size_pt: row.font_size_pt,
        margins_mm,
        default_number_pattern: row.default_number_pattern,
        letterhead,
        letterhead_source: row.letterhead_source,
        date_locale: row.date_locale,
        purpose: row.purpose,
        required_fields,
        blocks,
        revision: row.revision,
        created_at: row.created_at,
        updated_at: row.updated_at,
        updated_by: row.updated_by,
    })
}

async fn load_template_row(workspace_id: Uuid, template_id: Uuid) -> Result<Option<DocumentTemplateRow>, AppError> {
    let row: Option<DocumentTemplateRow> = db::query!(
        "SELECT id, workspace_id, asset_id, owner_id, name, purpose, is_default, is_active, priority,
                match_rule::text AS match_rule, page_size, font_family, font_size_pt, margins_mm::text AS margins_mm,
                default_number_pattern, letterhead::text AS letterhead, letterhead_source, date_locale,
                required_fields::text AS required_fields, blocks::text AS blocks, revision, created_at, updated_at,
                updated_by
         FROM document_templates
         WHERE id = {template_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<DocumentTemplateRow>()
    .await?;
    Ok(row)
}

async fn load_template_dto(workspace_id: Uuid, template_id: Uuid) -> Result<Option<DocumentTemplateDto>, AppError> {
    match load_template_row(workspace_id, template_id).await? {
        Some(row) => Ok(Some(template_row_to_dto(row)?)),
        None => Ok(None),
    }
}

fn normalize_optional_uuid(raw: Option<String>, label: &str) -> Result<Option<String>, AppError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed = Uuid::parse_str(trimmed).map_err(|_| invalid_input(format!("{label} must be a valid UUID")))?;
    Ok(Some(parsed.to_string()))
}

fn normalize_margins(margins: MarginsMm, label: &str) -> Result<MarginsMm, AppError> {
    let all_zero = margins.top == 0.0 && margins.right == 0.0 && margins.bottom == 0.0 && margins.left == 0.0;
    if all_zero {
        return Ok(MarginsMm {
            top: 20.0,
            right: 20.0,
            bottom: 20.0,
            left: 25.0,
        });
    }
    for value in [margins.top, margins.right, margins.bottom, margins.left] {
        if !(5.0..=60.0).contains(&value) {
            return Err(invalid_input(format!("{label} must be between 5 and 60 millimeters")));
        }
    }
    Ok(margins)
}

pub fn normalize_letterhead(input: &LetterheadDto) -> Result<LetterheadDto, AppError> {
    let raw_layout = input.layout.trim().to_ascii_lowercase();
    let layout = if raw_layout.is_empty() {
        "left".to_owned()
    } else if matches!(
        raw_layout.as_str(),
        "left" | "center" | "dual" | "none" | "header" | "banner"
    ) {
        raw_layout
    } else {
        return Err(invalid_input("invalid letterhead layout"));
    };

    let raw_logo_size = input.logo_size.trim().to_ascii_lowercase();
    let logo_size = if raw_logo_size.is_empty() {
        "md".to_owned()
    } else if matches!(raw_logo_size.as_str(), "md" | "sm" | "lg") {
        raw_logo_size
    } else {
        return Err(invalid_input("invalid letterhead logo_size"));
    };

    let raw_border = input.border_style.trim().to_ascii_lowercase();
    let border_style = if raw_border.is_empty() {
        "double".to_owned()
    } else if matches!(raw_border.as_str(), "double" | "single" | "none") {
        raw_border
    } else {
        return Err(invalid_input("invalid letterhead border_style"));
    };

    let logo_left = normalize_optional_uuid(input.logo_left_asset_id.clone(), "logo_left_asset_id")?;
    let mut logo_right = normalize_optional_uuid(input.logo_right_asset_id.clone(), "logo_right_asset_id")?;
    let preset = input
        .preset
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    let (preset, banner_width_mm, banner_height_mm, banner_top_mm) = if layout == "banner" {
        let preset = match preset.as_deref() {
            Some("feb-ui") => Some("feb-ui".to_owned()),
            Some(_) => {
                return Err(invalid_input(
                    "banner letterhead requires the feb-ui preset or a left logo",
                ));
            }
            None => {
                if logo_left.is_none() {
                    return Err(invalid_input(
                        "banner letterhead requires the feb-ui preset or a left logo",
                    ));
                }
                None
            }
        };
        let width = input.banner_width_mm.unwrap_or(188.65);
        if !(width > 0.0 && width <= 210.0) {
            return Err(invalid_input("banner width must be greater than 0 and at most 210 mm"));
        }
        let height = input.banner_height_mm.unwrap_or(22.05);
        if !(height > 0.0 && height <= 48.0) {
            return Err(invalid_input("banner height must be greater than 0 and at most 48 mm"));
        }
        let top = input.banner_top_mm.unwrap_or(4.0);
        if top.is_nan() || top < 0.0 || top + height > 55.0 {
            return Err(invalid_input("banner top must be nonnegative and fit within 55 mm"));
        }
        logo_right = None;
        (preset, Some(width), Some(height), Some(top))
    } else {
        (None, input.banner_width_mm, input.banner_height_mm, input.banner_top_mm)
    };

    Ok(LetterheadDto {
        preset,
        banner_width_mm,
        banner_height_mm,
        banner_top_mm,
        first_page_only: input.first_page_only,
        layout,
        logo_size,
        logo_left_asset_id: logo_left,
        logo_right_asset_id: logo_right,
        line1: input.line1.trim().to_owned(),
        line2: input.line2.trim().to_owned(),
        line3: input.line3.trim().to_owned(),
        border_style,
    })
}

fn generate_unique_id(prefix: &str, seen: &HashSet<String>) -> String {
    loop {
        let raw = laravel::str::uuid7().to_string();
        let compact: String = raw.chars().filter(|character| *character != '-').collect();
        // uuid7 starts with the millisecond timestamp, which stays constant for long stretches;
        // draw the suffix from the random tail so multiple generated IDs in one request differ.
        let split = compact.len().saturating_sub(8);
        let suffix: String = compact[split..].to_owned();
        let candidate = format!("{prefix}{suffix}");
        if !seen.contains(&candidate) {
            return candidate;
        }
    }
}

fn normalize_signatories(raw: Vec<SignatoryPresetDto>) -> Result<Vec<SignatoryPresetDto>, AppError> {
    if raw.len() > MAX_SIGNATORIES {
        return Err(invalid_input("a workspace may not have more than 20 signatory presets"));
    }
    let mut seen = HashSet::new();
    let mut default_count = 0_usize;
    let mut normalized = Vec::with_capacity(raw.len());
    for item in raw {
        let mut id = item.id.trim().to_owned();
        if id.is_empty() {
            id = generate_unique_id("sig_", &seen);
        }
        if id.len() > 64 {
            return Err(invalid_input("signatory id must be at most 64 bytes"));
        }
        if !seen.insert(id.clone()) {
            return Err(invalid_input("signatory ids must be unique"));
        }

        let role_title = item.role_title.trim().to_owned();
        if role_title.is_empty() {
            return Err(invalid_input("signatory role_title is required"));
        }
        if role_title.len() > 120 {
            return Err(invalid_input("signatory role_title must be at most 120 bytes"));
        }

        let signer_name = item.signer_name.trim().to_owned();
        if signer_name.is_empty() {
            return Err(invalid_input("signatory signer_name is required"));
        }
        if signer_name.len() > 120 {
            return Err(invalid_input("signatory signer_name must be at most 120 bytes"));
        }

        let raw_label = item.label.trim();
        let label = if raw_label.is_empty() {
            role_title.clone()
        } else {
            raw_label.to_owned()
        };
        if label.len() > 120 {
            return Err(invalid_input("signatory label must be at most 120 bytes"));
        }

        let signer_nip = item.signer_nip.trim().to_owned();
        if signer_nip.len() > 64 {
            return Err(invalid_input("signatory signer_nip must be at most 64 bytes"));
        }

        let signature_image_asset_id =
            normalize_optional_uuid(item.signature_image_asset_id, "signature_image_asset_id")?;
        let is_default = item.is_default;
        if is_default {
            default_count += 1;
            if default_count > 1 {
                return Err(invalid_input("at most one signatory preset may be default"));
            }
        }

        normalized.push(SignatoryPresetDto {
            id,
            label,
            role_title,
            signer_name,
            signer_nip,
            signature_image_asset_id,
            is_default,
        });
    }
    Ok(normalized)
}

pub fn normalize_and_validate_settings(
    input: DocumentSettingsInput,
    current_revision: i64,
) -> Result<DocumentSettingsDto, AppError> {
    let default_city = {
        let value = input.default_city.trim();
        if value.is_empty() {
            DEFAULT_CITY.to_owned()
        } else if value.len() > 100 {
            return Err(invalid_input("default_city must be at most 100 bytes"));
        } else {
            value.to_owned()
        }
    };

    let default_number_pattern = {
        let value = input.default_number_pattern.trim();
        if value.is_empty() {
            DEFAULT_NUMBER_PATTERN.to_owned()
        } else if value.len() > 120 {
            return Err(invalid_input("default_number_pattern must be at most 120 bytes"));
        } else {
            value.to_owned()
        }
    };

    let footer_template = {
        let value = input.footer_template.trim();
        if value.len() > 200 {
            return Err(invalid_input("footer_template must be at most 200 bytes"));
        }
        value.to_owned()
    };

    let default_date_locale = {
        let value = input.default_date_locale.trim().to_ascii_lowercase();
        let value = if value.is_empty() { "en".to_owned() } else { value };
        if !matches!(value.as_str(), "en" | "id") {
            return Err(invalid_input("default_date_locale must be en or id"));
        }
        value
    };

    let default_page_size = {
        let value = input.default_page_size.trim();
        let value = if value.is_empty() { "A4" } else { value };
        if !matches!(value, "A4" | "F4") {
            return Err(invalid_input("default_page_size must be A4 or F4"));
        }
        value.to_owned()
    };

    let default_font_family = {
        let value = input.default_font_family.trim();
        let value = if value.is_empty() { "Times New Roman" } else { value };
        if !matches!(value, "Times New Roman" | "Arial") {
            return Err(invalid_input("default_font_family must be Times New Roman or Arial"));
        }
        value.to_owned()
    };

    let default_font_size_pt = if input.default_font_size_pt == 0 {
        DEFAULT_FONT_SIZE_PT
    } else {
        input.default_font_size_pt
    };
    if !matches!(default_font_size_pt, 11 | 12) {
        return Err(invalid_input("default_font_size_pt must be 11 or 12"));
    }

    let default_margins_mm = normalize_margins(input.default_margins_mm, "default_margins_mm")?;
    let default_letterhead = normalize_letterhead(&input.default_letterhead)?;
    let default_signatories = normalize_signatories(input.default_signatories)?;

    if !input.allow_print_export && !input.allow_docx_export {
        return Err(invalid_input(
            "at least one of allow_print_export or allow_docx_export must be enabled",
        ));
    }

    Ok(DocumentSettingsDto {
        revision: current_revision,
        default_city,
        default_number_pattern,
        default_date_locale,
        footer_template,
        default_page_size,
        default_font_family,
        default_font_size_pt,
        default_margins_mm,
        default_letterhead,
        default_signatories,
        require_approved_before_issue: input.require_approved_before_issue,
        require_letter_number: input.require_letter_number,
        allow_print_export: input.allow_print_export,
        allow_docx_export: input.allow_docx_export,
        allow_docx_preview_when_disabled: input.allow_docx_preview_when_disabled,
    })
}

pub async fn get_document_settings(auth: &AuthUser) -> Result<DocumentSettingsDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_read_settings(auth) {
        return Err(AppError::Forbidden);
    }
    load_workspace_settings(auth.workspace_id).await
}

pub async fn update_document_settings(
    auth: &AuthUser,
    request: UpdateDocumentSettingsRequest,
) -> Result<DocumentSettingsDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }
    let expected_revision = request
        .expected_revision
        .ok_or_else(|| invalid_input("expected_revision is required"))?;
    let current = load_workspace_settings(auth.workspace_id).await?;
    if expected_revision != current.revision {
        return Err(AppError::RevisionConflict);
    }

    let mut settings = normalize_and_validate_settings(request.settings, current.revision)?;
    settings.revision = current.revision + 1;
    let settings_json = to_json_text(&settings)?;
    let workspace_id = auth.workspace_id;
    let updated: Option<String> = db::query!(
        "UPDATE workspaces
         SET document_settings = {settings_json}::jsonb, updated_at = clock_timestamp()
         WHERE id = {workspace_id}
           AND COALESCE((document_settings->>'revision')::bigint, 0) = {expected_revision}
         RETURNING document_settings::text AS document_settings"
    )
    .update_returning_as::<String>()
    .await?;
    if updated.is_none() {
        return Err(AppError::RevisionConflict);
    }
    let _ = audit::record_for(
        auth,
        "document_settings_updated",
        "workspace",
        &workspace_id.to_string(),
        json!({}),
    )
    .await;
    Ok(settings)
}

fn trim_option(value: &mut Option<String>) {
    if let Some(inner) = value.as_mut() {
        *inner = inner.trim().to_owned();
    }
}

fn normalize_optional_choice(
    raw: Option<&str>,
    default: &str,
    allowed: &[&str],
    error_message: &str,
) -> Result<String, AppError> {
    let value = raw.map(str::trim).unwrap_or_default().to_ascii_lowercase();
    let value = if value.is_empty() { default.to_owned() } else { value };
    if allowed.contains(&value.as_str()) {
        Ok(value)
    } else {
        Err(invalid_input(error_message))
    }
}

pub fn normalize_condition(
    condition: &FieldConditionDto,
    draft_fields: &[FieldDto],
) -> Result<Option<FieldConditionDto>, AppError> {
    let field_id = condition.field_id.trim();
    if field_id.is_empty() {
        return Ok(None);
    }
    let operator = condition.operator.trim().to_ascii_lowercase();
    if !matches!(
        operator.as_str(),
        "equals" | "not_equals" | "contains" | "is_empty" | "is_not_empty"
    ) {
        return Err(invalid_input("invalid condition operator"));
    }
    let trimmed_value = condition.value.trim();
    if trimmed_value.len() > 500 {
        return Err(invalid_input("condition value must be at most 500 bytes"));
    }
    let value = if matches!(operator.as_str(), "is_empty" | "is_not_empty") {
        String::new()
    } else {
        trimmed_value.to_owned()
    };

    if let Some(field) = draft_fields.iter().find(|field| field.id == field_id) {
        let field_type = field.field_type.trim().to_ascii_lowercase();
        if field.sensitive
            || matches!(
                field_type.as_str(),
                "sensitive" | "pin" | "file" | "heading" | "markdown" | "break"
            )
        {
            return Err(invalid_input("condition field is not allowed"));
        }
    }

    Ok(Some(FieldConditionDto {
        field_id: field_id.to_owned(),
        operator,
        value,
    }))
}

fn normalize_blocks(
    blocks: Vec<DocumentBlockDto>,
    draft_fields: &[FieldDto],
) -> Result<Vec<DocumentBlockDto>, AppError> {
    if blocks.len() > MAX_BLOCKS {
        return Err(invalid_input("a template may not have more than 60 blocks"));
    }
    let mut seen_blocks = HashSet::new();
    let mut normalized = Vec::with_capacity(blocks.len());
    for mut block in blocks {
        let raw_id = block.id.trim().to_owned();
        let id = if raw_id.is_empty() {
            generate_unique_id("blk-", &seen_blocks)
        } else {
            raw_id
        };
        seen_blocks.insert(id.clone());
        block.id = id;

        let block_type = block.block_type.trim().to_owned();
        if !BLOCK_TYPES.contains(&block_type.as_str()) {
            return Err(invalid_input(format!("unknown block type: {block_type}")));
        }
        block.block_type = block_type.clone();

        let condition = match block.condition.as_ref() {
            Some(condition) => normalize_condition(condition, draft_fields)?,
            None => None,
        };
        block.condition = condition;

        match block_type.as_str() {
            "title_number" => {
                trim_option(&mut block.title);
                trim_option(&mut block.number_template);
                trim_option(&mut block.attachment_label);
                if block.number_template.as_deref().is_some_and(|value| value.len() > 120) {
                    return Err(invalid_input("number_template must be at most 120 bytes"));
                }
            }
            "letter_meta" => {
                trim_option(&mut block.subject);
                trim_option(&mut block.recipient_block);
            }
            "paragraph" => {
                let align = normalize_optional_choice(
                    block.align.as_deref(),
                    "justify",
                    &["justify", "left", "right", "center"],
                    "invalid paragraph alignment",
                )?;
                block.align = Some(align);
            }
            "grid_table" => {
                let columns = block
                    .columns
                    .take()
                    .ok_or_else(|| invalid_input("grid_table columns are required"))?;
                if !(2..=6).contains(&columns.len()) {
                    return Err(invalid_input("grid_table must have between 2 and 6 columns"));
                }
                let columns: Vec<String> = columns.into_iter().map(|column| column.trim().to_owned()).collect();
                if columns.iter().any(|column| column.is_empty()) {
                    return Err(invalid_input("grid_table columns must not be empty"));
                }
                let cells = block.cells.take().unwrap_or_default();
                if cells.len() > MAX_GRID_ROWS {
                    return Err(invalid_input("grid_table may not have more than 100 rows"));
                }
                for row in &cells {
                    if row.len() != columns.len() {
                        return Err(invalid_input("grid_table row width must match columns"));
                    }
                    for cell in row {
                        if cell.len() > MAX_GRID_CELL_BYTES {
                            return Err(invalid_input("grid_table cell must be at most 500 bytes"));
                        }
                    }
                }
                block.columns = Some(columns);
                block.cells = Some(cells);
            }
            "field_table" => {
                let rows = block.rows.take().unwrap_or_default();
                if rows.len() > MAX_FIELD_ROWS {
                    return Err(invalid_input("field_table may not have more than 50 rows"));
                }
                let mut seen_rows = HashSet::new();
                let mut normalized_rows = Vec::with_capacity(rows.len());
                for mut row in rows {
                    let raw_row_id = row.id.trim().to_owned();
                    let row_id = if raw_row_id.is_empty() {
                        generate_unique_id("row-", &seen_rows)
                    } else {
                        raw_row_id
                    };
                    seen_rows.insert(row_id.clone());
                    row.id = row_id;
                    let label = row.label.trim().to_owned();
                    if label.is_empty() {
                        return Err(invalid_input("field_table row label is required"));
                    }
                    row.label = label;
                    let row_condition = match row.condition.as_ref() {
                        Some(condition) => normalize_condition(condition, draft_fields)?,
                        None => None,
                    };
                    row.condition = row_condition;
                    normalized_rows.push(row);
                }
                block.rows = Some(normalized_rows);
            }
            "signature" => {
                let layout = normalize_optional_choice(
                    block.layout.as_deref(),
                    "right",
                    &["right", "left", "dual"],
                    "invalid signature layout",
                )?;
                block.layout = Some(layout);
                block.signature_image_asset_id =
                    normalize_optional_uuid(block.signature_image_asset_id, "signature_image_asset_id")?;
                trim_option(&mut block.city_template);
                trim_option(&mut block.role_title);
                trim_option(&mut block.signer_name);
                trim_option(&mut block.signer_nip);
                trim_option(&mut block.secondary_role_title);
                trim_option(&mut block.secondary_signer_name);
                trim_option(&mut block.secondary_signer_nip);
            }
            "image" => {
                block.library_asset_id = normalize_optional_uuid(block.library_asset_id, "library_asset_id")?;
                trim_option(&mut block.caption);
                let width = block.width_mm.unwrap_or(50.0);
                if !(10.0..=160.0).contains(&width) {
                    return Err(invalid_input("image width must be between 10 and 160 mm"));
                }
                block.width_mm = Some(width);
                let align = normalize_optional_choice(
                    block.align.as_deref(),
                    "center",
                    &["left", "center", "right"],
                    "invalid image alignment",
                )?;
                block.align = Some(align);
            }
            "tembusan" => {
                if let Some(items) = block.items.take() {
                    let mut cleaned = Vec::new();
                    for item in items {
                        let trimmed = item.trim();
                        if !trimmed.is_empty() {
                            cleaned.push(trimmed.to_owned());
                        }
                    }
                    if cleaned.len() > MAX_TEMBUSAN_ITEMS {
                        return Err(invalid_input("tembusan may not have more than 30 items"));
                    }
                    block.items = Some(cleaned);
                }
            }
            "spacer" => {
                let size = block.size_mm.unwrap_or(8.0);
                if !(2.0..=60.0).contains(&size) {
                    return Err(invalid_input("spacer size must be between 2 and 60 mm"));
                }
                block.size_mm = Some(size);
            }
            _ => unreachable!("validated block type"),
        }

        normalized.push(block);
    }
    Ok(normalized)
}

pub fn normalize_and_validate_template(
    input: DocumentTemplateInput,
    settings: &DocumentSettingsDto,
    asset_id: Uuid,
    draft_fields: &[FieldDto],
) -> Result<DocumentTemplateDto, AppError> {
    let name = input.name.as_deref().map(str::trim).unwrap_or_default();
    if name.is_empty() {
        return Err(invalid_input("template name is required"));
    }
    if name.len() > 200 {
        return Err(invalid_input("template name must be at most 200 bytes"));
    }

    let purpose = input
        .purpose
        .as_deref()
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(purpose.as_str(), "" | "supporting" | "reference") {
        return Err(invalid_input("invalid template purpose"));
    }
    let restricted = !purpose.is_empty();
    let is_active = if restricted {
        false
    } else {
        input.is_active.unwrap_or(true)
    };
    let is_default = if restricted {
        false
    } else {
        input.is_default.unwrap_or(false)
    };

    let priority = match input.priority {
        None | Some(0) => 100,
        Some(value) if (1..=10_000).contains(&value) => value,
        Some(_) => return Err(invalid_input("template priority must be between 1 and 10000")),
    };

    let page_size = match input.page_size.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => settings.default_page_size.trim().to_owned(),
    };
    let page_size = if page_size.is_empty() {
        DEFAULT_PAGE_SIZE.to_owned()
    } else {
        page_size
    };
    if !matches!(page_size.as_str(), "A4" | "F4") {
        return Err(invalid_input("page_size must be A4 or F4"));
    }

    let font_family = match input.font_family.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => settings.default_font_family.trim().to_owned(),
    };
    let font_family = if font_family.is_empty() {
        DEFAULT_FONT_FAMILY.to_owned()
    } else {
        font_family
    };
    if !matches!(font_family.as_str(), "Times New Roman" | "Arial") {
        return Err(invalid_input("font_family must be Times New Roman or Arial"));
    }

    let font_size_pt = match input.font_size_pt {
        None | Some(0) => settings.default_font_size_pt,
        Some(value) => value,
    };
    let font_size_pt = if font_size_pt == 0 {
        DEFAULT_FONT_SIZE_PT
    } else {
        font_size_pt
    };
    if !matches!(font_size_pt, 11 | 12) {
        return Err(invalid_input("font_size_pt must be 11 or 12"));
    }

    let margins_mm = match input.margins_mm {
        None => settings.default_margins_mm.clone(),
        Some(margins) => {
            let all_zero = margins.top == 0.0 && margins.right == 0.0 && margins.bottom == 0.0 && margins.left == 0.0;
            if all_zero {
                settings.default_margins_mm.clone()
            } else {
                for value in [margins.top, margins.right, margins.bottom, margins.left] {
                    if !(5.0..=60.0).contains(&value) {
                        return Err(invalid_input("margins_mm must be between 5 and 60 millimeters"));
                    }
                }
                margins
            }
        }
    };

    let default_number_pattern = match input.default_number_pattern.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => settings.default_number_pattern.trim().to_owned(),
    };
    let default_number_pattern = if default_number_pattern.is_empty() {
        DEFAULT_NUMBER_PATTERN.to_owned()
    } else {
        default_number_pattern
    };
    if default_number_pattern.len() > 120 {
        return Err(invalid_input("default_number_pattern must be at most 120 bytes"));
    }

    let date_locale = match input.date_locale.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.to_ascii_lowercase(),
        _ => settings.default_date_locale.trim().to_ascii_lowercase(),
    };
    let date_locale = if date_locale.is_empty() {
        DEFAULT_DATE_LOCALE.to_owned()
    } else {
        date_locale
    };
    if !matches!(date_locale.as_str(), "en" | "id") {
        return Err(invalid_input("date_locale must be en or id"));
    }

    let raw_letterhead_source = input
        .letterhead_source
        .as_deref()
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let letterhead_source = if raw_letterhead_source.is_empty() {
        "workspace".to_owned()
    } else if matches!(raw_letterhead_source.as_str(), "workspace" | "custom") {
        raw_letterhead_source
    } else {
        return Err(invalid_input("letterhead_source must be workspace or custom"));
    };
    let letterhead = if letterhead_source == "workspace" {
        settings.default_letterhead.clone()
    } else {
        normalize_letterhead(&input.letterhead.unwrap_or_default())?
    };

    let draft_ids: HashSet<&str> = draft_fields.iter().map(|field| field.id.as_str()).collect();
    let mut required_fields = Vec::new();
    if let Some(raw_fields) = input.required_fields {
        for raw in raw_fields {
            let id = raw.trim();
            if id.is_empty() {
                continue;
            }
            if !draft_ids.contains(id) {
                return Err(invalid_input(format!("unknown required field: {id}")));
            }
            required_fields.push(id.to_owned());
        }
        if required_fields.len() > MAX_REQUIRED_FIELDS {
            return Err(invalid_input("required_fields may not contain more than 60 fields"));
        }
    }

    let match_rule = match input.match_rule.as_ref() {
        Some(condition) => normalize_condition(condition, draft_fields)?,
        None => None,
    };

    let blocks = normalize_blocks(input.blocks.unwrap_or_default(), draft_fields)?;

    Ok(DocumentTemplateDto {
        id: laravel::str::uuid7(),
        workspace_id: Uuid::nil(),
        asset_id,
        owner_id: None,
        name: name.to_owned(),
        is_default,
        is_active,
        priority,
        match_rule,
        page_size,
        font_family,
        font_size_pt,
        margins_mm,
        default_number_pattern,
        letterhead,
        letterhead_source,
        date_locale,
        purpose,
        required_fields,
        blocks,
        revision: 1,
        created_at: Timestamp::default(),
        updated_at: Timestamp::default(),
        updated_by: None,
    })
}

fn extract_answer_strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Null => {}
        Value::Bool(flag) => out.push(if *flag { "true" } else { "false" }.to_owned()),
        Value::Number(number) => out.push(number.to_string()),
        Value::String(text) => {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
        }
        Value::Array(items) => {
            for item in items {
                extract_answer_strings(item, out);
            }
        }
        Value::Object(map) => {
            for key in ["name", "file_name", "original_name", "value", "label"] {
                if let Some(inner) = map.get(key) {
                    let before = out.len();
                    extract_answer_strings(inner, out);
                    if out.len() > before {
                        return;
                    }
                }
            }
            for key in ["nested", "files", "items"] {
                if let Some(inner) = map.get(key) {
                    extract_answer_strings(inner, out);
                }
            }
        }
    }
}

pub fn evaluate_condition(condition: &FieldConditionDto, answers: &BTreeMap<String, Value>) -> bool {
    let field_id = condition.field_id.trim();
    if field_id.is_empty() {
        return true;
    }
    let operator = condition.operator.trim().to_ascii_lowercase();
    let target = condition.value.trim().to_lowercase();
    let mut raw_values = Vec::new();
    if let Some(answer) = answers.get(field_id) {
        extract_answer_strings(answer, &mut raw_values);
    }
    let values: Vec<String> = raw_values
        .into_iter()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
        .collect();

    match operator.as_str() {
        "equals" => {
            if values.is_empty() {
                target.is_empty()
            } else {
                values.iter().any(|value| value == &target)
            }
        }
        "not_equals" => {
            let equals = if values.is_empty() {
                target.is_empty()
            } else {
                values.iter().any(|value| value == &target)
            };
            !equals
        }
        "contains" => {
            if target.is_empty() {
                false
            } else {
                values.iter().any(|value| value.contains(&target))
            }
        }
        "is_empty" => values.is_empty() || values.join("").trim().is_empty(),
        "is_not_empty" => !(values.is_empty() || values.join("").trim().is_empty()),
        _ => false,
    }
}

pub fn template_rule_matches(template: &DocumentTemplateDto, answers: &BTreeMap<String, Value>) -> bool {
    template
        .match_rule
        .as_ref()
        .is_some_and(|condition| !condition.field_id.trim().is_empty() && evaluate_condition(condition, answers))
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecommendedTemplate {
    pub template: DocumentTemplateDto,
    pub matched: bool,
}

pub fn select_recommended_template(
    templates: &[DocumentTemplateDto],
    answers: &BTreeMap<String, Value>,
) -> Option<RecommendedTemplate> {
    let mut candidates: Vec<&DocumentTemplateDto> = templates
        .iter()
        .filter(|template| template.is_active && template.purpose.trim().is_empty())
        .collect();
    candidates.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| left.created_at.cmp(&right.created_at))
            .then_with(|| left.id.to_string().cmp(&right.id.to_string()))
    });
    if let Some(template) = candidates
        .iter()
        .find(|template| template_rule_matches(template, answers))
    {
        return Some(RecommendedTemplate {
            template: (*template).clone(),
            matched: true,
        });
    }
    if let Some(template) = candidates.iter().find(|template| template.is_default) {
        return Some(RecommendedTemplate {
            template: (*template).clone(),
            matched: false,
        });
    }
    candidates.first().map(|template| RecommendedTemplate {
        template: (*template).clone(),
        matched: false,
    })
}

fn roman_month(month: u32) -> Option<&'static str> {
    const ROMAN: [&str; 12] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
    if (1..=12).contains(&month) {
        Some(ROMAN[(month - 1) as usize])
    } else {
        None
    }
}

pub fn format_number_pattern(pattern: &str, seq: i64, year: i32, month: u32) -> String {
    let trimmed = pattern.trim();
    let pattern = if trimmed.is_empty() {
        DEFAULT_NUMBER_PATTERN
    } else {
        trimmed
    };
    let seq = seq.max(1);
    let mut output = pattern
        .replace("{seq}", &format!("{seq:03}"))
        .replace("{year}", &format!("{year:04}"))
        .replace("{month}", &format!("{month:02}"));
    if let Some(roman) = roman_month(month) {
        output = output.replace("{roman_month}", roman);
    }
    output
}

pub trait PlaceholderSource {
    fn placeholder_entries(&self) -> Vec<(String, String)>;
}

impl PlaceholderSource for BTreeMap<String, String> {
    fn placeholder_entries(&self) -> Vec<(String, String)> {
        self.iter().map(|(key, value)| (key.clone(), value.clone())).collect()
    }
}

impl PlaceholderSource for HashMap<String, String> {
    fn placeholder_entries(&self) -> Vec<(String, String)> {
        self.iter().map(|(key, value)| (key.clone(), value.clone())).collect()
    }
}

impl PlaceholderSource for BTreeMap<String, &str> {
    fn placeholder_entries(&self) -> Vec<(String, String)> {
        self.iter()
            .map(|(key, value)| (key.clone(), (*value).to_owned()))
            .collect()
    }
}

impl PlaceholderSource for HashMap<String, &str> {
    fn placeholder_entries(&self) -> Vec<(String, String)> {
        self.iter()
            .map(|(key, value)| (key.clone(), (*value).to_owned()))
            .collect()
    }
}

impl PlaceholderSource for BTreeMap<&str, &str> {
    fn placeholder_entries(&self) -> Vec<(String, String)> {
        self.iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }
}

pub fn substitute_placeholders<V: PlaceholderSource + ?Sized>(text: &str, values: &V) -> String {
    let mut lookup: HashMap<String, String> = HashMap::new();
    for (key, value) in values.placeholder_entries() {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            lookup.insert(trimmed.to_owned(), value);
        }
    }
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("}}") {
            let token = after[..end].trim();
            if let Some(value) = lookup.get(token) {
                output.push_str(value);
            }
            rest = &after[end + 2..];
        } else {
            output.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    output.push_str(rest);
    output
}

async fn list_all_template_rows(
    workspace_id: Uuid,
    asset_id: Option<Uuid>,
) -> Result<Vec<DocumentTemplateRow>, AppError> {
    let rows: Vec<DocumentTemplateRow> = match asset_id {
        Some(asset_id) => {
            db::query!(
                "SELECT id, workspace_id, asset_id, owner_id, name, purpose, is_default, is_active, priority,
                        match_rule::text AS match_rule, page_size, font_family, font_size_pt,
                        margins_mm::text AS margins_mm, default_number_pattern, letterhead::text AS letterhead,
                        letterhead_source, date_locale, required_fields::text AS required_fields,
                        blocks::text AS blocks, revision, created_at, updated_at, updated_by
                 FROM document_templates
                 WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND deleted_at IS NULL
                 ORDER BY priority ASC, created_at ASC, id ASC"
            )
            .select_as::<DocumentTemplateRow>()
            .await?
        }
        None => {
            db::query!(
                "SELECT id, workspace_id, asset_id, owner_id, name, purpose, is_default, is_active, priority,
                        match_rule::text AS match_rule, page_size, font_family, font_size_pt,
                        margins_mm::text AS margins_mm, default_number_pattern, letterhead::text AS letterhead,
                        letterhead_source, date_locale, required_fields::text AS required_fields,
                        blocks::text AS blocks, revision, created_at, updated_at, updated_by
                 FROM document_templates
                 WHERE workspace_id = {workspace_id} AND deleted_at IS NULL
                 ORDER BY priority ASC, created_at ASC, id ASC"
            )
            .select_as::<DocumentTemplateRow>()
            .await?
        }
    };
    Ok(rows)
}

pub async fn list_templates(
    auth: &AuthUser,
    asset_id: Option<&str>,
    active_only: bool,
) -> Result<DocumentTemplateListResponse, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_read_templates(auth) {
        return Err(AppError::Forbidden);
    }

    let filter_asset = match asset_id.map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => Some(Uuid::parse_str(raw).map_err(|_| AppError::InvalidId)?),
        None => None,
    };

    if let Some(asset_id) = filter_asset {
        let asset = load_page_asset(auth.workspace_id, asset_id).await?;
        ensure_project_access(auth, asset.project_id)?;
        let rows = list_all_template_rows(auth.workspace_id, Some(asset_id)).await?;
        let mut templates = Vec::new();
        for row in rows {
            if active_only && !row.is_active {
                continue;
            }
            templates.push(template_row_to_dto(row)?);
        }
        return Ok(DocumentTemplateListResponse { templates });
    }

    let workspace_id = auth.workspace_id;
    let page_rows: Vec<PageRefRow> = db::query!(
        "SELECT id, project_id FROM assets
         WHERE workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_as::<PageRefRow>()
    .await?;
    let visibility: HashMap<Uuid, Option<Uuid>> = page_rows
        .into_iter()
        .map(|row| (row.id, row.project_id.filter(|project_id| *project_id != Uuid::nil())))
        .collect();

    let rows = list_all_template_rows(auth.workspace_id, None).await?;
    let mut templates = Vec::new();
    for row in rows {
        let Some(project_id) = visibility.get(&row.asset_id).copied() else {
            continue;
        };
        let visible = auth.has_all_projects()
            || project_id.is_none()
            || project_id.is_some_and(|project_id| auth.assigned_project_ids.contains(&project_id));
        if !visible {
            continue;
        }
        if active_only && !row.is_active {
            continue;
        }
        templates.push(template_row_to_dto(row)?);
    }
    Ok(DocumentTemplateListResponse { templates })
}

pub async fn get_template(auth: &AuthUser, template_id: Uuid) -> Result<DocumentTemplateResponse, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_read_templates(auth) {
        return Err(AppError::Forbidden);
    }
    let template = load_template_dto(auth.workspace_id, template_id)
        .await?
        .ok_or(AppError::DocumentTemplateNotFound)?;
    let asset = load_template_page(auth.workspace_id, template.asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;
    Ok(DocumentTemplateResponse { template })
}

pub async fn create_template(
    auth: &AuthUser,
    input: DocumentTemplateInput,
) -> Result<DocumentTemplateResponse, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_write_templates(auth) {
        return Err(AppError::Forbidden);
    }
    let asset_id = input.asset_id.ok_or_else(|| invalid_input("asset_id is required"))?;
    let asset = load_page_asset(auth.workspace_id, asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;
    let draft_fields = load_draft_fields(asset_id).await?;
    let settings = load_workspace_settings(auth.workspace_id).await?;
    let template = normalize_and_validate_template(input, &settings, asset_id, &draft_fields)?;

    let DocumentTemplateDto {
        id: template_id,
        name,
        is_default,
        is_active,
        priority,
        match_rule,
        page_size,
        font_family,
        font_size_pt,
        margins_mm,
        default_number_pattern,
        letterhead,
        letterhead_source,
        date_locale,
        purpose,
        required_fields,
        blocks,
        ..
    } = template;

    let match_rule_json = match &match_rule {
        Some(rule) => to_json_text(rule)?,
        None => String::new(),
    };
    let margins_json = to_json_text(&margins_mm)?;
    let letterhead_json = to_json_text(&letterhead)?;
    let required_fields_json = to_json_text(&required_fields)?;
    let blocks_json = to_json_text(&blocks)?;
    let workspace_id = auth.workspace_id;
    let owner_id = auth.id;
    let updated_by = auth.id;

    db::transaction(async |_| {
        if is_default {
            db::query!(
                "UPDATE document_templates
                 SET is_default = false, revision = revision + 1, updated_at = clock_timestamp()
                 WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND deleted_at IS NULL
                   AND is_default = true"
            )
            .update()
            .await?;
        }
        db::query!(
            "INSERT INTO document_templates
             (id, workspace_id, asset_id, owner_id, name, purpose, is_default, is_active, priority, match_rule,
              page_size, font_family, font_size_pt, margins_mm, default_number_pattern, letterhead,
              letterhead_source, date_locale, required_fields, blocks, revision, created_at, updated_at, updated_by)
             VALUES ({template_id}, {workspace_id}, {asset_id}, {owner_id}, {name}, {purpose}, {is_default},
                     {is_active}, {priority}, NULLIF({match_rule_json}, '')::jsonb, {page_size}, {font_family},
                     {font_size_pt}, {margins_json}::jsonb, {default_number_pattern}, {letterhead_json}::jsonb,
                     {letterhead_source}, {date_locale}, {required_fields_json}::jsonb, {blocks_json}::jsonb, 1,
                     clock_timestamp(), clock_timestamp(), {updated_by})"
        )
        .insert()
        .await?;
        Ok(())
    })
    .await?;

    let template = load_template_dto(workspace_id, template_id)
        .await?
        .ok_or_else(|| AppError::Internal("document template missing after insert".to_owned()))?;
    let _ = audit::record_for(
        auth,
        "document_template_created",
        "document_template",
        &template.id.to_string(),
        json!({ "name": &template.name }),
    )
    .await;
    Ok(DocumentTemplateResponse { template })
}

pub async fn update_template(
    auth: &AuthUser,
    template_id: Uuid,
    request: UpdateDocumentTemplateRequest,
) -> Result<DocumentTemplateResponse, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_write_templates(auth) {
        return Err(AppError::Forbidden);
    }
    let existing = load_template_dto(auth.workspace_id, template_id)
        .await?
        .ok_or(AppError::DocumentTemplateNotFound)?;
    let asset = load_template_page(auth.workspace_id, existing.asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;

    let expected_revision = request
        .expected_revision
        .ok_or_else(|| invalid_input("expected_revision is required"))?;
    if expected_revision != i64::from(existing.revision) {
        return Err(AppError::RevisionConflict);
    }

    let draft_fields = load_draft_fields(existing.asset_id).await?;
    let settings = load_workspace_settings(auth.workspace_id).await?;
    let template = normalize_and_validate_template(request.input, &settings, existing.asset_id, &draft_fields)?;

    let DocumentTemplateDto {
        name,
        is_default,
        is_active,
        priority,
        match_rule,
        page_size,
        font_family,
        font_size_pt,
        margins_mm,
        default_number_pattern,
        letterhead,
        letterhead_source,
        date_locale,
        purpose,
        required_fields,
        blocks,
        ..
    } = template;

    let match_rule_json = match &match_rule {
        Some(rule) => to_json_text(rule)?,
        None => String::new(),
    };
    let margins_json = to_json_text(&margins_mm)?;
    let letterhead_json = to_json_text(&letterhead)?;
    let required_fields_json = to_json_text(&required_fields)?;
    let blocks_json = to_json_text(&blocks)?;
    let workspace_id = auth.workspace_id;
    let asset_id = existing.asset_id;
    let updated_by = auth.id;

    let outcome: Result<(), AppError> = db::transaction(async |_| {
        let locked: Option<TemplateRevisionRow> = db::query!(
            "SELECT revision FROM document_templates
             WHERE id = {template_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL
             FOR UPDATE"
        )
        .select_one_as::<TemplateRevisionRow>()
        .await?;
        let Some(locked) = locked else {
            return Ok(Err(AppError::DocumentTemplateNotFound));
        };
        if i64::from(locked.revision) != expected_revision {
            return Ok(Err(AppError::RevisionConflict));
        }
        if is_default {
            db::query!(
                "UPDATE document_templates
                 SET is_default = false, revision = revision + 1, updated_at = clock_timestamp()
                 WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND deleted_at IS NULL
                   AND is_default = true AND id <> {template_id}"
            )
            .update()
            .await?;
        }
        let new_revision = locked.revision + 1;
        let locked_revision = locked.revision;
        let affected = db::query!(
            "UPDATE document_templates
             SET name = {name}, purpose = {purpose}, is_default = {is_default}, is_active = {is_active},
                 priority = {priority}, match_rule = NULLIF({match_rule_json}, '')::jsonb, page_size = {page_size},
                 font_family = {font_family}, font_size_pt = {font_size_pt}, margins_mm = {margins_json}::jsonb,
                 default_number_pattern = {default_number_pattern}, letterhead = {letterhead_json}::jsonb,
                 letterhead_source = {letterhead_source}, date_locale = {date_locale},
                 required_fields = {required_fields_json}::jsonb, blocks = {blocks_json}::jsonb,
                 revision = {new_revision}, updated_by = {updated_by}, updated_at = clock_timestamp()
             WHERE id = {template_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL
               AND revision = {locked_revision}"
        )
        .update()
        .await?;
        if affected == 0 {
            return Ok(Err(AppError::RevisionConflict));
        }
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    let template = load_template_dto(workspace_id, template_id)
        .await?
        .ok_or(AppError::DocumentTemplateNotFound)?;
    let _ = audit::record_for(
        auth,
        "document_template_updated",
        "document_template",
        &template.id.to_string(),
        json!({ "name": &template.name }),
    )
    .await;
    Ok(DocumentTemplateResponse { template })
}

async fn delete_template_internal(
    auth: &AuthUser,
    template_id: Uuid,
    expected_revision: Option<i64>,
) -> Result<(Uuid, DeleteDocumentTemplateResponse), AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_delete_templates(auth) {
        return Err(AppError::Forbidden);
    }
    let existing = load_template_dto(auth.workspace_id, template_id)
        .await?
        .ok_or(AppError::DocumentTemplateNotFound)?;
    let asset = load_template_page(auth.workspace_id, existing.asset_id).await?;
    ensure_project_access(auth, asset.project_id)?;

    let is_admin = matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN);
    if !(existing.owner_id == Some(auth.id) || auth.has_permission(PERM_DELETE_OTHERS) || is_admin) {
        return Err(AppError::Forbidden);
    }
    if let Some(revision) = expected_revision
        && revision >= 0
        && revision != i64::from(existing.revision)
    {
        return Err(AppError::RevisionConflict);
    }

    let workspace_id = auth.workspace_id;
    let deleted_by = auth.id;
    let outcome: Result<(), AppError> = db::transaction(async |_| {
        let locked: Option<TemplateRevisionRow> = db::query!(
            "SELECT revision FROM document_templates
             WHERE id = {template_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL
             FOR UPDATE"
        )
        .select_one_as::<TemplateRevisionRow>()
        .await?;
        let Some(locked) = locked else {
            return Ok(Err(AppError::DocumentTemplateNotFound));
        };
        if let Some(revision) = expected_revision
            && revision >= 0
            && revision != i64::from(locked.revision)
        {
            return Ok(Err(AppError::RevisionConflict));
        }
        let affected = db::query!(
            "UPDATE document_templates
             SET deleted_at = clock_timestamp(), deleted_by = {deleted_by}, is_default = false,
                 is_active = false, revision = revision + 1, updated_at = clock_timestamp()
             WHERE id = {template_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        if affected == 0 {
            return Ok(Err(AppError::DocumentTemplateNotFound));
        }
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    let _ = audit::record_for(
        auth,
        "document_template_deleted",
        "document_template",
        &template_id.to_string(),
        json!({ "name": &existing.name }),
    )
    .await;
    Ok((existing.asset_id, DeleteDocumentTemplateResponse { deleted: true }))
}

pub async fn delete_template(
    auth: &AuthUser,
    template_id: Uuid,
    expected_revision: Option<i64>,
) -> Result<DeleteDocumentTemplateResponse, AppError> {
    let (_, response) = delete_template_internal(auth, template_id, expected_revision).await?;
    Ok(response)
}

pub async fn delete_template_web(
    auth: &AuthUser,
    template_id: Uuid,
    expected_revision: Option<i64>,
) -> Result<Uuid, AppError> {
    let (asset_id, _) = delete_template_internal(auth, template_id, expected_revision).await?;
    Ok(asset_id)
}

pub async fn list_studio_pages(auth: &AuthUser) -> Result<Vec<AssetDto>, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_read_templates(auth) {
        return Err(AppError::Forbidden);
    }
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

pub async fn list_templates_for_web(
    auth: &AuthUser,
    asset_id: Option<&str>,
) -> Result<DocumentTemplateListResponse, AppError> {
    list_templates(auth, asset_id, false).await
}

async fn enforce_docx_preview_rate_limit(auth: &AuthUser) -> Result<(), AppError> {
    let key = format!("docx-preview:{}", auth.id);
    match rate_limit::attempt(&key, Limit::per_minute(DOCX_PREVIEW_RATE_LIMIT_PER_MINUTE)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}

async fn load_workspace_name(workspace_id: Uuid) -> Result<String, AppError> {
    let name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as::<String>()
        .await?;
    name.ok_or(AppError::WorkspaceNotFound)
}

pub async fn preview_docx(auth: &AuthUser, request: PreviewDocxRequest) -> Result<DocxPreviewDownloadDto, AppError> {
    let workspace_id = auth.workspace_id;
    ensure_feature_enabled(workspace_id).await?;
    if !(auth.has_permission(PERM_EDIT) || auth.has_permission(PERM_APPROVE)) {
        return Err(AppError::Forbidden);
    }
    enforce_docx_preview_rate_limit(auth).await?;

    let inline_template = request.template;
    let template_id = request.template_id.filter(|id| *id != Uuid::nil());
    if inline_template.is_none() && template_id.is_none() {
        return Err(invalid_input("template or template_id is required"));
    }

    let workspace_settings = load_workspace_settings(workspace_id).await?;
    if !workspace_settings.allow_docx_export && !workspace_settings.allow_docx_preview_when_disabled {
        return Err(AppError::FormatDisabled);
    }

    let template = if let Some(input) = inline_template {
        let requested_asset_id = request.asset_id.filter(|id| *id != Uuid::nil());
        let (settings, draft_fields, asset_id) = match requested_asset_id {
            Some(asset_id) => {
                let asset = load_page_asset(workspace_id, asset_id).await?;
                ensure_project_access(auth, asset.project_id)?;
                let draft_fields = load_draft_fields(asset_id).await?;
                (workspace_settings, draft_fields, asset_id)
            }
            None => (default_settings(), Vec::new(), Uuid::nil()),
        };
        let mut normalized = normalize_and_validate_template(input, &settings, asset_id, &draft_fields)?;
        normalized.workspace_id = workspace_id;
        normalized
    } else {
        let template_id = template_id.ok_or_else(|| invalid_input("template or template_id is required"))?;
        let template = load_template_dto(workspace_id, template_id)
            .await?
            .ok_or(AppError::DocumentTemplateNotFound)?;
        if template.purpose.trim().eq_ignore_ascii_case("reference") {
            return Err(AppError::DocumentTemplateNotFound);
        }
        if let Some(asset_id) = request.asset_id.filter(|id| *id != Uuid::nil())
            && asset_id != template.asset_id
        {
            return Err(AppError::DocumentTemplateNotFound);
        }
        let asset = load_template_page(workspace_id, template.asset_id).await?;
        ensure_project_access(auth, asset.project_id)?;
        template
    };

    let workspace_name = load_workspace_name(workspace_id).await?;
    let blocks = document_docx::prepare_preview_blocks(&template.blocks, &workspace_name);
    let mut variables = BTreeMap::new();
    variables.insert("workspace_name".to_owned(), workspace_name);
    let bytes = document_docx::render_prepared_docx(&template, &blocks, &variables)?;
    let file_name = document_docx::docx_preview_file_name(&template.name);
    Ok(DocxPreviewDownloadDto { file_name, bytes })
}

pub async fn preview_docx_template(
    auth: &AuthUser,
    request: PreviewDocxRequest,
) -> Result<DocxPreviewDownloadDto, AppError> {
    preview_docx(auth, request).await
}

use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::hash;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_CREATE, PERM_EDIT, PERM_PUBLISH, PERM_RESPONSES, PERM_SENSITIVE};
use crate::dto::html_sandbox::{HtmlFieldInfoDto, ValidateHtmlInput};
use crate::dto::officers::ReviewNotificationDto;
use crate::dto::pages::{
    AnonymizeResponseDto, CreatePageInput, FieldDto, PageAbilitiesDto, PageDetailDto, PageDraftDto, PageListDto,
    PageOfficerDto, PageSettingsDto, PageSettingsInput, PublicPageDto, PublicPageHtmlDto, PublicPageSettingsDto,
    ReceiptDto, ReviewActionInput, ReviewCheckInput, ReviewCriterionDto, SharedReportSettingsDto,
    SharedReportSettingsInput, SubmissionAnswerDto, SubmissionDto, SubmissionListDto, SubmissionListQuery,
    SubmitRequest, SubmitResponseDto, UnlockPageResponse, UpdatePageDraftInput,
};
use crate::dto::shortlinks::AssetDto;
use crate::services::master_data;
use crate::services::notifications;
use crate::services::ticket_sla;
use crate::services::tickets;
use crate::services::visitor_sessions;
use crate::services::workspace_settings;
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
    "file",
];
const CONTENT_BLOCK_TYPES: &[&str] = &["heading", "markdown", "break"];
const MAX_FIELDS: usize = 200;
const MAX_TEXT_ANSWER_CHARS: usize = 5000;
const DEFAULT_TITLE: &str = "Untitled page";

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct StoredSharedReportSettings {
    pub enabled: bool,
    pub id_scoped: bool,
    pub protected: bool,
    pub password_hash: Option<String>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub visible_fields: Vec<String>,
    pub allow_export: bool,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct StoredPageSettings {
    pub locale: String,
    pub collect_responses: bool,
    pub allow_manual: bool,
    pub receipt: bool,
    pub approval: bool,
    pub protected: bool,
    pub password_hash: Option<String>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub unique_key: bool,
    pub unique_field_id: Option<String>,
    pub ticket: bool,
    pub show_tracking_stages: bool,
    pub result_mode: String,
    pub checkin_pin_hash: Option<String>,
    pub pin_expires: Option<String>,
    pub shared_report: StoredSharedReportSettings,
    pub review_criteria: Vec<ReviewCriterionDto>,
    pub enable_quick_actions: bool,
    pub require_ui_sign_in: bool,
    pub google_allowed_domains: Option<String>,
    pub officers: Vec<PageOfficerDto>,
    pub notify_officers: bool,
    pub notify_only_on_duty: bool,
    pub assignment_mode: String,
    pub enable_sla_tracking: bool,
    pub sla_hours: i64,
    pub escalate_to_email: Option<String>,
    pub escalation_timeout_hours: i64,
    #[serde(default)]
    pub html_collect: bool,
    #[serde(default)]
    pub html_file_name: Option<String>,
    #[serde(default)]
    pub html_source: Option<String>,
    #[serde(default)]
    pub html_fields: Vec<HtmlFieldInfoDto>,
}

pub type StoredSettings = StoredPageSettings;

impl Default for StoredPageSettings {
    fn default() -> Self {
        Self {
            locale: "id".to_owned(),
            collect_responses: true,
            allow_manual: true,
            receipt: true,
            approval: false,
            protected: false,
            password_hash: None,
            start_at: None,
            end_at: None,
            unique_key: false,
            unique_field_id: None,
            ticket: false,
            show_tracking_stages: false,
            result_mode: "personal".to_owned(),
            checkin_pin_hash: None,
            pin_expires: None,
            shared_report: StoredSharedReportSettings::default(),
            review_criteria: Vec::new(),
            enable_quick_actions: false,
            require_ui_sign_in: false,
            google_allowed_domains: None,
            officers: Vec::new(),
            notify_officers: false,
            notify_only_on_duty: false,
            assignment_mode: "broadcast".to_owned(),
            enable_sla_tracking: false,
            sla_hours: 24,
            escalate_to_email: None,
            escalation_timeout_hours: 0,
            html_collect: false,
            html_file_name: None,
            html_source: None,
            html_fields: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SubmissionContext {
    pub client_ip: String,
    pub user_agent: String,
}

#[derive(db::FromRow)]
struct PageAssetRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    asset_type: String,
    title: String,
    description: String,
    slug: String,
    status: String,
    color: String,
    revision: i32,
    clicks: i64,
    views: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl From<PageAssetRow> for AssetDto {
    fn from(row: PageAssetRow) -> Self {
        Self {
            id: row.id,
            workspace_id: row.workspace_id,
            project_id: row.project_id.filter(|project_id| *project_id != Uuid::nil()),
            owner_id: row.owner_id,
            asset_type: row.asset_type,
            title: row.title,
            description: row.description,
            slug: row.slug,
            status: row.status,
            color: row.color,
            revision: row.revision,
            clicks: row.clicks,
            views: row.views,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(db::FromRow)]
struct PageDraftRow {
    asset_id: Uuid,
    fields: String,
    settings: String,
    revision: i32,
    updated_by: Option<Uuid>,
    updated_at: Timestamp,
}

#[derive(db::FromRow)]
struct PublicPageRow {
    asset_id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    version: i32,
    slug: String,
    fields_snapshot: String,
    settings_snapshot: String,
    title: String,
    description: String,
    color: String,
}

#[derive(db::FromRow)]
struct SubmissionRow {
    id: Uuid,
    asset_id: Uuid,
    workspace_id: Uuid,
    project_id: Uuid,
    version: i32,
    status: String,
    review_stage: String,
    review_revision: i64,
    review_reason: String,
    review_owner_id: Option<Uuid>,
    receipt_number: String,
    idempotency_key: Option<String>,
    unique_key_value: Option<String>,
    answers: String,
    client_ip: String,
    user_agent: String,
    is_sample: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
    has_ticket: bool,
    checked_in_at: Option<Timestamp>,
    ticket_revoked_at: Option<Timestamp>,
    anonymized_at: Option<Timestamp>,
    assigned_officer_id: Option<String>,
    assigned_officer_name: Option<String>,
    assigned_officer_email: Option<String>,
}

#[derive(db::FromRow)]
struct OfficerSequenceRow {
    officer_sequence: i64,
}

#[derive(db::FromRow)]
struct ReplayRow {
    id: Uuid,
    receipt_number: String,
    fingerprint: String,
    status: String,
    ticket_token: Option<String>,
    tracking_hash: Option<String>,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct CreatedAtRow {
    created_at: Timestamp,
}

fn parse_json_column<T: DeserializeOwned>(text: &str, label: &str) -> Result<T, AppError> {
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid {label}: {error}")))
}

fn to_json_value<T: Serialize>(value: &T) -> Result<Value, AppError> {
    serde_json::to_value(value).map_err(|error| AppError::Internal(error.to_string()))
}

fn field_validation(field: &'static str, message: impl Into<String>) -> AppError {
    AppError::ValidationFailed {
        field: field.to_owned(),
        message: message.into(),
    }
}

fn validate_dynamic_field(field: &FieldDto, message: &str) -> AppError {
    AppError::ValidationFailed {
        field: field.id.clone(),
        message: message.to_owned(),
    }
}

fn required_field_error(field: &FieldDto) -> AppError {
    AppError::ValidationFailed {
        field: field.id.clone(),
        message: format!("{} is required", field.label),
    }
}

pub fn is_input_field(field_type: &str) -> bool {
    !CONTENT_BLOCK_TYPES.contains(&field_type)
}

fn valid_field_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}

pub fn validate_fields(fields: Vec<FieldDto>) -> Result<Vec<FieldDto>, AppError> {
    if fields.len() > MAX_FIELDS {
        return Err(field_validation("fields", "a page may not have more than 200 fields"));
    }

    let mut seen_ids = HashSet::new();
    let mut normalized = Vec::with_capacity(fields.len());
    for mut field in fields {
        field.id = field.id.trim().to_owned();
        if field.id.is_empty() || !valid_field_id(&field.id) {
            return Err(field_validation("fields", "invalid field id"));
        }
        if !seen_ids.insert(field.id.clone()) {
            return Err(field_validation("fields", "duplicate field id"));
        }

        field.field_type = field.field_type.trim().to_ascii_lowercase();
        if !ALLOWED_FIELD_TYPES.contains(&field.field_type.as_str()) {
            return Err(field_validation("fields", "invalid field type"));
        }

        field.label = field.label.trim().to_owned();
        if field.field_type != "break" && field.label.is_empty() {
            return Err(field_validation("fields", "field label is required"));
        }
        field.description = field.description.trim().to_owned();
        field.placeholder = field.placeholder.trim().to_owned();
        field.default_value = field.default_value.trim().to_owned();
        field.key_column = field.key_column.trim().to_owned();
        field.lookup_field = field.lookup_field.trim().to_owned();
        field.lookup_column = field.lookup_column.trim().to_owned();
        if let Some(master_id) = field.master_id {
            if master_id == Uuid::nil() {
                return Err(field_validation("fields", "invalid master dataset binding"));
            }
            if let Some(version) = field.master_version
                && version <= 0
            {
                return Err(field_validation("fields", "master version must be positive"));
            }
        } else if field.master_version.is_some() {
            return Err(field_validation("fields", "master version requires a master dataset"));
        }

        for option in &mut field.options {
            option.id = option.id.trim().to_owned();
            option.label = option.label.trim().to_owned();
        }

        let is_choice = matches!(field.field_type.as_str(), "dropdown" | "choice" | "checkboxes");
        if is_choice {
            if field.options.is_empty() {
                return Err(field_validation("fields", "field options are required"));
            }
            let mut option_ids = HashSet::new();
            for option in &field.options {
                if option.id.is_empty() || option.label.is_empty() {
                    return Err(field_validation("fields", "option id and label are required"));
                }
                if !option_ids.insert(option.id.clone()) {
                    return Err(field_validation("fields", "duplicate option id"));
                }
            }
            if !field.default_value.is_empty()
                && !field
                    .options
                    .iter()
                    .any(|option| option.id == field.default_value || option.label == field.default_value)
            {
                return Err(field_validation("fields", "default value must match an option"));
            }
        } else if field.field_type == "rating" && !field.default_value.is_empty() {
            let valid_rating = field
                .default_value
                .parse::<i64>()
                .is_ok_and(|rating| (1..=5).contains(&rating));
            if !valid_rating {
                return Err(field_validation(
                    "fields",
                    "rating default value must be between 1 and 5",
                ));
            }
        }

        normalized.push(field);
    }

    Ok(normalized)
}

fn normalize_basic_settings(settings: &mut StoredPageSettings) {
    let locale = settings.locale.trim().to_ascii_lowercase();
    settings.locale = if matches!(locale.as_str(), "id" | "en") {
        locale
    } else {
        "id".to_owned()
    };
    let result_mode = settings.result_mode.trim().to_ascii_lowercase();
    settings.result_mode = if matches!(result_mode.as_str(), "personal" | "aggregate" | "score") {
        result_mode
    } else {
        "personal".to_owned()
    };
    settings.start_at = settings
        .start_at
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    settings.end_at = settings
        .end_at
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    settings.unique_field_id = settings
        .unique_field_id
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if settings
        .password_hash
        .as_deref()
        .is_some_and(|value| value.trim().is_empty())
    {
        settings.password_hash = None;
    }
    if !settings.protected {
        settings.password_hash = None;
    }
    if settings
        .checkin_pin_hash
        .as_deref()
        .is_some_and(|value| value.trim().is_empty())
    {
        settings.checkin_pin_hash = None;
    }
    if settings
        .pin_expires
        .as_deref()
        .is_some_and(|value| value.trim().is_empty())
    {
        settings.pin_expires = None;
    }
    settings.google_allowed_domains = settings
        .google_allowed_domains
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let assignment_mode = settings.assignment_mode.trim().to_ascii_lowercase();
    settings.assignment_mode = if matches!(assignment_mode.as_str(), "broadcast" | "claim" | "round_robin") {
        assignment_mode
    } else {
        "broadcast".to_owned()
    };
    settings.sla_hours = if settings.sla_hours <= 0 {
        24
    } else {
        settings.sla_hours.clamp(1, 720)
    };
    settings.escalation_timeout_hours = settings.escalation_timeout_hours.clamp(0, 720);
    settings.escalate_to_email = settings
        .escalate_to_email
        .take()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
    settings.html_file_name = settings
        .html_file_name
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    settings.html_source = settings
        .html_source
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if settings.html_source.is_none() {
        settings.html_collect = false;
        settings.html_file_name = None;
        settings.html_fields.clear();
    }
    if settings.html_collect {
        settings.collect_responses = true;
    }
    normalize_shared_report_settings(&mut settings.shared_report);
}

fn valid_officer_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return false;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| index == 2 || byte.is_ascii_digit())
    {
        return false;
    }
    let hour = (bytes[0] - b'0') as u32 * 10 + (bytes[1] - b'0') as u32;
    let minute = (bytes[3] - b'0') as u32 * 10 + (bytes[4] - b'0') as u32;
    hour < 24 && minute < 60
}

fn normalize_officers(raw_officers: Vec<PageOfficerDto>) -> Result<Vec<PageOfficerDto>, AppError> {
    let mut seen_ids = HashSet::new();
    let mut seen_emails = HashSet::new();
    let mut normalized = Vec::with_capacity(raw_officers.len());
    for mut officer in raw_officers {
        officer.id = officer.id.trim().to_owned();
        if officer.id.is_empty() {
            officer.id = laravel::str::uuid7().to_string();
        }
        if !seen_ids.insert(officer.id.clone()) {
            return Err(field_validation("officers", "officer ids must be unique"));
        }
        let email = officer.email.trim().to_ascii_lowercase();
        if !valid_email(&email) {
            return Err(field_validation("officers", "officer email is invalid"));
        }
        if !seen_emails.insert(email.clone()) {
            return Err(field_validation("officers", "officer email must be unique"));
        }
        officer.email = email;
        officer.name = officer
            .name
            .take()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        officer.role = officer
            .role
            .take()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        officer.notes = officer
            .notes
            .take()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        officer.user_id = officer
            .user_id
            .take()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        officer.start_time = officer.start_time.trim().to_owned();
        officer.end_time = officer.end_time.trim().to_owned();
        if (!officer.start_time.is_empty() && !valid_officer_time(&officer.start_time))
            || (!officer.end_time.is_empty() && !valid_officer_time(&officer.end_time))
        {
            return Err(field_validation("officers", "officer duty time must use HH:mm"));
        }
        if !officer.start_time.is_empty() && !officer.end_time.is_empty() && officer.start_time == officer.end_time {
            return Err(field_validation(
                "officers",
                "officer duty start and end times must differ",
            ));
        }
        let mut days: Vec<String> = Vec::new();
        for day in officer.days {
            let day = day.trim().to_ascii_lowercase();
            if !day.is_empty() && !days.contains(&day) {
                days.push(day);
            }
        }
        officer.days = days;
        normalized.push(officer);
    }
    Ok(normalized)
}

fn normalize_review_criteria(raw: Vec<ReviewCriterionDto>) -> Result<Vec<ReviewCriterionDto>, AppError> {
    if raw.len() > 12 {
        return Err(field_validation(
            "review_criteria",
            "at most 12 review criteria are allowed",
        ));
    }
    let mut seen_ids = HashSet::new();
    let mut normalized = Vec::with_capacity(raw.len());
    for mut criterion in raw {
        criterion.id = criterion.id.trim().to_ascii_lowercase();
        if criterion.id.is_empty()
            || criterion.id.len() > 64
            || !criterion
                .id
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
        {
            return Err(field_validation("review_criteria", "review criterion id is invalid"));
        }
        if !seen_ids.insert(criterion.id.clone()) {
            return Err(field_validation(
                "review_criteria",
                "review criterion ids must be unique",
            ));
        }
        criterion.label = criterion.label.trim().to_owned();
        if criterion.label.is_empty() || criterion.label.chars().count() > 200 {
            return Err(field_validation(
                "review_criteria",
                "review criterion label must be 1-200 characters",
            ));
        }
        let mut field_ids = Vec::new();
        for field_id in criterion.field_ids {
            let trimmed = field_id.trim().to_owned();
            if !trimmed.is_empty() && !field_ids.contains(&trimmed) {
                field_ids.push(trimmed);
            }
        }
        criterion.field_ids = field_ids;
        normalized.push(criterion);
    }
    Ok(normalized)
}

fn google_allowed_domains_error() -> AppError {
    AppError::Validation {
        field: "google_allowed_domains",
        message: "Google allowed domains are invalid.".to_owned(),
    }
}

fn validate_google_allowed_domain_entry(entry: &str) -> Result<(), AppError> {
    if entry == "*" {
        return Ok(());
    }
    if entry.len() > 253
        || !entry.contains('.')
        || entry.chars().any(|character| {
            !(character.is_ascii_lowercase() || character.is_ascii_digit() || matches!(character, '.' | '-'))
        })
    {
        return Err(google_allowed_domains_error());
    }
    for label in entry.split('.') {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return Err(google_allowed_domains_error());
        }
    }
    Ok(())
}

pub fn normalize_google_allowed_domains(raw: &str) -> Result<Option<String>, AppError> {
    let mut normalized: Vec<String> = Vec::new();
    for part in raw.split(',') {
        let entry = part.trim().to_ascii_lowercase();
        if entry.is_empty() {
            continue;
        }
        validate_google_allowed_domain_entry(&entry)?;
        if !normalized.contains(&entry) {
            normalized.push(entry);
        }
    }
    if normalized.is_empty() {
        return Ok(None);
    }
    if normalized.len() > 20 {
        return Err(google_allowed_domains_error());
    }
    let joined = normalized.join(",");
    if joined.len() > 1000 {
        return Err(google_allowed_domains_error());
    }
    Ok(Some(joined))
}

fn normalize_shared_report_settings(settings: &mut StoredSharedReportSettings) {
    settings.start_at = settings
        .start_at
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    settings.end_at = settings
        .end_at
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if settings
        .password_hash
        .as_deref()
        .is_some_and(|value| value.trim().is_empty())
    {
        settings.password_hash = None;
    }
    if !settings.protected {
        settings.password_hash = None;
    }
}

fn shared_report_validation(message: impl Into<String>) -> AppError {
    field_validation("shared_report", message)
}

pub(crate) fn shared_report_password_input(password: &str) -> String {
    format!("nuralink-shared-report-v1:{password}")
}

pub(crate) fn shared_report_dto(settings: &StoredSharedReportSettings) -> SharedReportSettingsDto {
    SharedReportSettingsDto {
        enabled: settings.enabled,
        id_scoped: settings.id_scoped,
        protected: settings.protected,
        password_set: settings
            .password_hash
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty()),
        start_at: settings.start_at.clone(),
        end_at: settings.end_at.clone(),
        visible_fields: settings.visible_fields.clone(),
        allow_export: settings.allow_export,
    }
}

async fn apply_shared_report_input(
    settings: &mut StoredSharedReportSettings,
    input: &crate::dto::pages::SharedReportSettingsInput,
) -> Result<(), AppError> {
    if let Some(value) = input.enabled {
        settings.enabled = value;
    }
    if let Some(value) = input.id_scoped {
        settings.id_scoped = value;
    }
    if let Some(value) = input.protected {
        settings.protected = value;
    }
    if let Some(value) = input.allow_export {
        settings.allow_export = value;
    }
    if let Some(raw) = input.start_at.as_ref() {
        let trimmed = raw.as_deref().map(str::trim).unwrap_or_default();
        if trimmed.is_empty() {
            settings.start_at = None;
        } else {
            trimmed
                .parse::<Timestamp>()
                .map_err(|_| shared_report_validation("Shared report schedule must be a valid RFC3339 timestamp."))?;
            settings.start_at = Some(trimmed.to_owned());
        }
    }
    if let Some(raw) = input.end_at.as_ref() {
        let trimmed = raw.as_deref().map(str::trim).unwrap_or_default();
        if trimmed.is_empty() {
            settings.end_at = None;
        } else {
            trimmed
                .parse::<Timestamp>()
                .map_err(|_| shared_report_validation("Shared report schedule must be a valid RFC3339 timestamp."))?;
            settings.end_at = Some(trimmed.to_owned());
        }
    }
    if let Some(fields) = input.visible_fields.as_ref() {
        if fields.len() > 100 {
            return Err(shared_report_validation("Shared report visible fields are invalid."));
        }
        let mut seen = HashSet::new();
        let mut normalized = Vec::with_capacity(fields.len());
        for raw in fields {
            let id = raw.trim();
            if id.is_empty() || !seen.insert(id.to_owned()) {
                return Err(shared_report_validation("Shared report visible fields are invalid."));
            }
            normalized.push(id.to_owned());
        }
        settings.visible_fields = normalized;
    }
    let start = settings
        .start_at
        .as_deref()
        .and_then(|raw| raw.parse::<Timestamp>().ok());
    let end = settings.end_at.as_deref().and_then(|raw| raw.parse::<Timestamp>().ok());
    if let (Some(start), Some(end)) = (start, end)
        && start > end
    {
        return Err(shared_report_validation("Shared report start must be before end."));
    }

    if !settings.protected {
        settings.password_hash = None;
        return Ok(());
    }
    let new_password = input.password.as_deref().filter(|password| !password.trim().is_empty());
    if let Some(password) = new_password {
        if password.chars().count() < 4 {
            return Err(shared_report_validation(
                "Shared report password must be at least 4 characters.",
            ));
        }
        let hashed = hash::make(&shared_report_password_input(password)).await?;
        settings.password_hash = Some(hashed.into_string());
    }
    if settings
        .password_hash
        .as_deref()
        .is_none_or(|value| value.trim().is_empty())
    {
        return Err(shared_report_validation(
            "Shared report password is required when protection is enabled.",
        ));
    }
    Ok(())
}

fn password_required_error() -> AppError {
    field_validation("password", "Use a password with at least 4 characters.")
}

fn page_password_input(password: &str) -> String {
    format!("nuralink-page-v1:{password}")
}

pub async fn prepare_settings(
    existing: StoredPageSettings,
    input: Option<PageSettingsInput>,
    _is_new: bool,
) -> Result<StoredPageSettings, AppError> {
    let mut settings = existing;
    normalize_basic_settings(&mut settings);
    let input = input.as_ref();

    if let Some(input) = input {
        if let Some(locale) = input.locale.as_deref() {
            let normalized = locale.trim().to_ascii_lowercase();
            settings.locale = if matches!(normalized.as_str(), "id" | "en") {
                normalized
            } else {
                "id".to_owned()
            };
        }
        if let Some(value) = input.collect_responses {
            settings.collect_responses = value;
        }
        if let Some(value) = input.allow_manual {
            settings.allow_manual = value;
        }
        if let Some(value) = input.receipt {
            settings.receipt = value;
        }
        if let Some(value) = input.approval {
            settings.approval = value;
        }
        if let Some(value) = input.unique_key {
            settings.unique_key = value;
        }
        if let Some(raw) = input.unique_field_id.as_deref() {
            let trimmed = raw.trim();
            settings.unique_field_id = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            };
        }
        if let Some(raw) = input.start_at.as_deref() {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                settings.start_at = None;
            } else {
                trimmed
                    .parse::<Timestamp>()
                    .map_err(|_| field_validation("start_at", "invalid schedule timestamp"))?;
                settings.start_at = Some(trimmed.to_owned());
            }
        }
        if let Some(raw) = input.end_at.as_deref() {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                settings.end_at = None;
            } else {
                trimmed
                    .parse::<Timestamp>()
                    .map_err(|_| field_validation("end_at", "invalid schedule timestamp"))?;
                settings.end_at = Some(trimmed.to_owned());
            }
        }
        if let Some(value) = input.ticket {
            settings.ticket = value;
        }
        if let Some(value) = input.show_tracking_stages {
            settings.show_tracking_stages = value;
        }
        if let Some(raw) = input.result_mode.as_deref() {
            let normalized = raw.trim().to_ascii_lowercase();
            settings.result_mode = if matches!(normalized.as_str(), "personal" | "aggregate" | "score") {
                normalized
            } else {
                "personal".to_owned()
            };
        }
        if let Some(raw) = input.checkin_pin.as_deref() {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                if !crate::services::checkin::checkin_pin_format_valid(trimmed) {
                    return Err(field_validation("checkin_pin", "Check-in PIN must be 4 to 6 digits."));
                }
                let hashed = hash::make(&crate::services::checkin::checkin_pin_input(trimmed)).await?;
                settings.checkin_pin_hash = Some(hashed.into_string());
            }
        }
        if let Some(raw) = input.pin_expires.as_ref() {
            let trimmed = raw.as_deref().map(str::trim).unwrap_or_default();
            if trimmed.is_empty() {
                settings.pin_expires = None;
            } else {
                trimmed
                    .parse::<Timestamp>()
                    .map_err(|_| field_validation("pin_expires", "PIN expiry must be a valid RFC3339 timestamp."))?;
                settings.pin_expires = Some(trimmed.to_owned());
            }
        }
        if let Some(shared_input) = input.shared_report.as_ref() {
            apply_shared_report_input(&mut settings.shared_report, shared_input).await?;
        }
        if let Some(value) = input.enable_quick_actions {
            settings.enable_quick_actions = value;
        }
        if let Some(value) = input.require_ui_sign_in {
            settings.require_ui_sign_in = value;
        }
        if let Some(raw) = input.google_allowed_domains.as_ref() {
            settings.google_allowed_domains = match raw.as_deref() {
                Some(value) => normalize_google_allowed_domains(value)?,
                None => None,
            };
        }
        if let Some(officers) = input.officers.as_ref() {
            settings.officers = normalize_officers(officers.clone())?;
        }
        if let Some(criteria) = input.review_criteria.as_ref() {
            settings.review_criteria = normalize_review_criteria(criteria.clone())?;
        }
        if let Some(value) = input.notify_officers {
            settings.notify_officers = value;
        }
        if let Some(value) = input.notify_only_on_duty {
            settings.notify_only_on_duty = value;
        }
        if let Some(raw) = input.assignment_mode.as_deref() {
            let normalized = raw.trim().to_ascii_lowercase();
            settings.assignment_mode = if matches!(normalized.as_str(), "broadcast" | "claim" | "round_robin") {
                normalized
            } else {
                "broadcast".to_owned()
            };
        }
        if let Some(value) = input.enable_sla_tracking {
            settings.enable_sla_tracking = value;
        }
        if let Some(hours) = input.sla_hours {
            settings.sla_hours = if hours <= 0 { 24 } else { hours.clamp(1, 720) };
        }
        if let Some(raw) = input.escalate_to_email.as_deref() {
            let trimmed = raw.trim().to_ascii_lowercase();
            if trimmed.is_empty() {
                settings.escalate_to_email = None;
            } else {
                if !valid_email(&trimmed) {
                    return Err(field_validation("escalate_to_email", "invalid escalation email"));
                }
                settings.escalate_to_email = Some(trimmed);
            }
        }
        if let Some(hours) = input.escalation_timeout_hours {
            settings.escalation_timeout_hours = hours.clamp(0, 720);
        }
    }

    let start = match settings.start_at.as_deref() {
        Some(raw) => Some(
            raw.parse::<Timestamp>()
                .map_err(|_| field_validation("start_at", "invalid schedule timestamp"))?,
        ),
        None => None,
    };
    let end = match settings.end_at.as_deref() {
        Some(raw) => Some(
            raw.parse::<Timestamp>()
                .map_err(|_| field_validation("end_at", "invalid schedule timestamp"))?,
        ),
        None => None,
    };
    if let (Some(start), Some(end)) = (start, end)
        && end <= start
    {
        return Err(field_validation("end_at", "end must be after start"));
    }

    let protected = input.and_then(|value| value.protected).unwrap_or(settings.protected);
    if !protected {
        settings.protected = false;
        settings.password_hash = None;
    } else {
        settings.protected = true;
        let new_password = input
            .and_then(|value| value.password.as_deref())
            .filter(|password| !password.trim().is_empty());
        if let Some(password) = new_password {
            if password.chars().count() < 4 {
                return Err(password_required_error());
            }
            let hashed = hash::make(&page_password_input(password)).await?;
            settings.password_hash = Some(hashed.into_string());
        }
        if settings.password_hash.as_deref().is_none_or(|value| value.is_empty()) {
            return Err(password_required_error());
        }
    }

    if !settings.unique_key {
        settings.unique_field_id = None;
    } else {
        let has_field = settings
            .unique_field_id
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
        if !has_field {
            return Err(field_validation("unique_field_id", "unique field is required"));
        }
    }

    Ok(settings)
}

fn validate_shared_report_fields(settings: &StoredPageSettings, fields: &[FieldDto]) -> Result<(), AppError> {
    let visible = &settings.shared_report.visible_fields;
    if visible.is_empty() {
        return Ok(());
    }
    let existing: HashSet<&str> = fields
        .iter()
        .map(|field| field.id.as_str())
        .chain(settings.html_fields.iter().map(|field| field.id.as_str()))
        .collect();
    let mut seen = HashSet::new();
    for id in visible {
        if !existing.contains(id.as_str()) || !seen.insert(id.as_str()) {
            return Err(shared_report_validation("Shared report visible fields are invalid."));
        }
    }
    Ok(())
}

fn validate_review_criteria_fields(settings: &StoredPageSettings, fields: &[FieldDto]) -> Result<(), AppError> {
    if settings.review_criteria.is_empty() {
        return Ok(());
    }
    let existing_fields: HashSet<&str> = fields
        .iter()
        .filter(|field| is_input_field(&field.field_type))
        .map(|field| field.id.as_str())
        .collect();
    for criterion in &settings.review_criteria {
        let mut seen = HashSet::new();
        for field_id in &criterion.field_ids {
            if !existing_fields.contains(field_id.as_str()) || !seen.insert(field_id.as_str()) {
                return Err(field_validation(
                    "review_criteria",
                    "review criterion field ids are invalid",
                ));
            }
        }
    }
    Ok(())
}

fn validate_unique_field(settings: &StoredPageSettings, fields: &[FieldDto]) -> Result<(), AppError> {
    if !settings.unique_key {
        return Ok(());
    }
    let Some(unique_id) = settings.unique_field_id.as_deref() else {
        return Err(field_validation("unique_field_id", "unique field is required"));
    };
    let valid = fields
        .iter()
        .any(|field| field.id == unique_id && is_input_field(&field.field_type))
        || settings.html_fields.iter().any(|field| field.id == unique_id);
    if valid {
        Ok(())
    } else {
        Err(field_validation("unique_field_id", "unique field is required"))
    }
}

pub fn normalize_slug(raw: &str) -> String {
    let mut output = String::new();
    let mut pending_dash = false;
    for character in raw.trim().chars() {
        if character.is_ascii_alphanumeric() {
            if pending_dash && !output.is_empty() {
                output.push('-');
            }
            pending_dash = false;
            output.push(character.to_ascii_lowercase());
        } else if !output.is_empty() {
            pending_dash = true;
        }
    }
    let truncated: String = output.chars().take(64).collect();
    truncated.trim_end_matches('-').to_owned()
}

pub fn slug_is_valid(slug: &str) -> bool {
    if !(3..=64).contains(&slug.len()) {
        return false;
    }
    slug.chars()
        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.contains("--")
}

fn validate_publish_slug(slug: &str) -> Result<(), AppError> {
    if slug_is_valid(slug) {
        Ok(())
    } else {
        Err(field_validation(
            "slug",
            "slug must be 3-64 lowercase letters, numbers, or single hyphens",
        ))
    }
}

fn settings_to_dto(settings: &StoredPageSettings) -> PageSettingsDto {
    PageSettingsDto {
        locale: settings.locale.clone(),
        collect_responses: settings.collect_responses,
        allow_manual: settings.allow_manual,
        receipt: settings.receipt,
        approval: settings.approval,
        protected: settings.protected,
        password_set: settings.password_hash.as_deref().is_some_and(|value| !value.is_empty()),
        start_at: settings.start_at.clone(),
        end_at: settings.end_at.clone(),
        unique_key: settings.unique_key,
        unique_field_id: settings.unique_field_id.clone(),
        ticket: settings.ticket,
        show_tracking_stages: settings.show_tracking_stages,
        result_mode: settings.result_mode.clone(),
        checkin_pin_set: settings
            .checkin_pin_hash
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty()),
        pin_expires: settings.pin_expires.clone(),
        shared_report: shared_report_dto(&settings.shared_report),
        review_criteria: settings.review_criteria.clone(),
        enable_quick_actions: settings.enable_quick_actions,
        require_ui_sign_in: settings.require_ui_sign_in,
        google_allowed_domains: settings.google_allowed_domains.clone(),
        officers: settings.officers.clone(),
        notify_officers: settings.notify_officers,
        notify_only_on_duty: settings.notify_only_on_duty,
        assignment_mode: settings.assignment_mode.clone(),
        enable_sla_tracking: settings.enable_sla_tracking,
        sla_hours: settings.sla_hours,
        escalate_to_email: settings.escalate_to_email.clone(),
        escalation_timeout_hours: settings.escalation_timeout_hours,
        html_collect: settings.html_collect,
        html_file_name: settings.html_file_name.clone(),
        html_source: settings.html_source.clone(),
        html_fields: settings.html_fields.clone(),
    }
}

fn public_html_dto(settings: &StoredPageSettings) -> Option<PublicPageHtmlDto> {
    let source = settings.html_source.as_deref()?.trim();
    if source.is_empty() {
        return None;
    }
    Some(PublicPageHtmlDto {
        file_name: settings
            .html_file_name
            .clone()
            .unwrap_or_else(|| "index.html".to_owned()),
        source: source.to_owned(),
        fields: settings.html_fields.clone(),
        collect: settings.html_collect,
    })
}

fn public_settings_dto(settings: &StoredPageSettings) -> PublicPageSettingsDto {
    PublicPageSettingsDto {
        locale: settings.locale.clone(),
        collect_responses: settings.collect_responses,
        allow_manual: settings.allow_manual,
        receipt: settings.receipt,
        approval: settings.approval,
        protected: settings.protected,
        password_set: settings.password_hash.as_deref().is_some_and(|value| !value.is_empty()),
        start_at: settings.start_at.clone(),
        end_at: settings.end_at.clone(),
        unique_key: settings.unique_key,
        unique_field_id: settings.unique_field_id.clone(),
        ticket: settings.ticket,
        show_tracking_stages: settings.show_tracking_stages,
        result_mode: settings.result_mode.clone(),
    }
}

pub fn abilities(auth: &AuthUser) -> PageAbilitiesDto {
    PageAbilitiesDto {
        create: auth.has_permission(PERM_CREATE),
        edit: auth.has_permission(PERM_EDIT),
        publish: auth.has_permission(PERM_PUBLISH),
    }
}

fn can_view_page(auth: &AuthUser, asset: &AssetDto) -> bool {
    auth.has_all_projects()
        || asset.owner_id == auth.id
        || asset.project_id.is_none()
        || asset
            .project_id
            .is_some_and(|project_id| auth.assigned_project_ids.contains(&project_id))
}

fn ensure_page_view_access(auth: &AuthUser, asset: &AssetDto) -> Result<(), AppError> {
    if can_view_page(auth, asset) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn ensure_page_write_access(auth: &AuthUser, asset: &AssetDto) -> Result<(), AppError> {
    let allowed = match asset.project_id {
        Some(project_id) => auth.can_access_project(project_id),
        None => auth.has_all_projects() || asset.owner_id == auth.id,
    };
    if allowed { Ok(()) } else { Err(AppError::Forbidden) }
}

fn ensure_content_editor_owner(auth: &AuthUser, asset: &AssetDto) -> Result<(), AppError> {
    if auth.role_id == "content_editor" && asset.owner_id != auth.id {
        Err(AppError::Forbidden)
    } else {
        Ok(())
    }
}

fn ensure_response_project_access(auth: &AuthUser, asset: &AssetDto) -> Result<(), AppError> {
    match asset.project_id {
        Some(project_id) if !auth.can_access_project(project_id) => Err(AppError::Forbidden),
        _ => Ok(()),
    }
}

async fn load_page_asset_row(workspace_id: Uuid, asset_id: Uuid) -> Result<Option<AssetDto>, AppError> {
    let row: Option<PageAssetRow> = db::query!(
        "SELECT id, workspace_id, project_id, owner_id, type AS asset_type, title, description, slug, status, color,
                revision, clicks, views, created_at, updated_at
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<PageAssetRow>()
    .await?;
    Ok(row.map(AssetDto::from))
}

async fn find_page_asset(workspace_id: Uuid, asset_id: Uuid) -> Result<AssetDto, AppError> {
    load_page_asset_row(workspace_id, asset_id)
        .await?
        .ok_or(AppError::PageNotFound)
}

async fn find_page_draft(asset_id: Uuid) -> Result<Option<PageDraftRow>, AppError> {
    let row: Option<PageDraftRow> = db::query!(
        "SELECT asset_id, fields::text AS fields, settings::text AS settings, revision, updated_by, updated_at
         FROM asset_drafts
         WHERE asset_id = {asset_id}"
    )
    .select_one_as::<PageDraftRow>()
    .await?;
    Ok(row)
}

async fn load_page_detail_internal(workspace_id: Uuid, asset_id: Uuid) -> Result<PageDetailDto, AppError> {
    let asset = find_page_asset(workspace_id, asset_id).await?;
    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let fields = parse_json_column::<Vec<FieldDto>>(&draft_row.fields, "page fields")?;
    let settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    Ok(PageDetailDto {
        asset,
        draft: PageDraftDto {
            asset_id: draft_row.asset_id,
            fields,
            settings: settings_to_dto(&settings),
            revision: draft_row.revision,
            updated_by: draft_row.updated_by,
            updated_at: draft_row.updated_at,
        },
    })
}

async fn require_pages_feature(workspace_id: Uuid) -> Result<(), AppError> {
    workspace_settings::require_feature(workspace_id, "pages").await
}

pub async fn list_pages(auth: &AuthUser) -> Result<PageListDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !(auth.has_permission(PERM_CREATE)
        || auth.has_permission(PERM_EDIT)
        || auth.has_permission(PERM_PUBLISH)
        || auth.has_permission(PERM_RESPONSES))
    {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT id, workspace_id, project_id, owner_id, type AS asset_type, title, description, slug, status, color,
                revision, clicks, views, created_at, updated_at
         FROM assets
         WHERE workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL
         ORDER BY updated_at DESC, id ASC"
    )
    .select_as::<PageAssetRow>()
    .await?;

    let mut pages = Vec::new();
    for row in rows {
        let asset = AssetDto::from(row);
        if can_view_page(auth, &asset) {
            pages.push(asset);
        }
    }

    Ok(PageListDto { pages })
}

pub async fn get_page(auth: &AuthUser, asset_id: Uuid) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !(auth.has_permission(crate::auth::PERM_CREATE)
        || auth.has_permission(crate::auth::PERM_EDIT)
        || auth.has_permission(crate::auth::PERM_PUBLISH)
        || auth.has_permission(crate::auth::PERM_RESPONSES))
    {
        return Err(AppError::Forbidden);
    }
    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_view_access(auth, &asset)?;
    load_page_detail_internal(auth.workspace_id, asset_id).await
}

async fn resolve_page_project(auth: &AuthUser, requested: Option<Uuid>) -> Result<Uuid, AppError> {
    if let Some(project_id) = requested {
        if project_id == Uuid::nil() {
            return Ok(project_id);
        }
        let workspace_id = auth.workspace_id;
        let found: Option<Uuid> =
            db::query!("SELECT id FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as::<Uuid>()
                .await?;
        if found.is_none() || !auth.can_access_project(project_id) {
            return Err(AppError::Forbidden);
        }
        return Ok(project_id);
    }

    Ok(auth.assigned_project_ids.first().copied().unwrap_or(Uuid::nil()))
}

fn normalize_create_title(raw: Option<&str>) -> Result<String, AppError> {
    let title = raw
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_TITLE);
    if title.chars().count() > 255 {
        return Err(field_validation(
            "title",
            "title may not be greater than 255 characters",
        ));
    }
    Ok(title.to_owned())
}

fn default_page_fields() -> Vec<FieldDto> {
    vec![
        FieldDto {
            id: "f_name".to_owned(),
            field_type: "short".to_owned(),
            label: "Full Name".to_owned(),
            required: true,
            ..FieldDto::default()
        },
        FieldDto {
            id: "f_email".to_owned(),
            field_type: "email".to_owned(),
            label: "Email Address".to_owned(),
            sensitive: true,
            ..FieldDto::default()
        },
    ]
}

fn build_draft_slug(title: &str, raw_slug: Option<&str>, asset_id: Uuid) -> String {
    if let Some(raw) = raw_slug {
        let normalized = normalize_slug(raw);
        if !normalized.is_empty() {
            return normalized;
        }
    }
    let from_title = normalize_slug(title);
    if !from_title.is_empty() {
        return from_title;
    }
    let id_text = asset_id.to_string();
    format!("asset-{}", &id_text[..8.min(id_text.len())])
}

pub async fn create_page(auth: &AuthUser, input: impl Into<CreatePageInput>) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_CREATE) {
        return Err(AppError::Forbidden);
    }

    let input = input.into();
    let project_id = resolve_page_project(auth, input.project_id).await?;
    let asset_id = laravel::str::uuid7();
    let title = normalize_create_title(input.title.as_deref())?;
    let description = input.description.as_deref().unwrap_or_default().trim().to_owned();
    let slug = build_draft_slug(&title, input.slug.as_deref(), asset_id);

    let (raw_fields, settings_input) = match input.initial_draft {
        Some(draft) => (draft.fields, draft.settings),
        None => (None, None),
    };
    let fields = match raw_fields {
        Some(fields) => validate_fields(fields)?,
        None => default_page_fields(),
    };
    let settings = prepare_settings(StoredPageSettings::default(), settings_input, true).await?;
    validate_unique_field(&settings, &fields)?;
    validate_shared_report_fields(&settings, &fields)?;
    validate_review_criteria_fields(&settings, &fields)?;
    let fields_json = to_json_value(&fields)?;
    let settings_json = to_json_value(&settings)?;
    let stored_project_id = if project_id == Uuid::nil() {
        None
    } else {
        Some(project_id)
    };
    let workspace_id = auth.workspace_id;
    let owner_id = auth.id;

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO assets
             (id, workspace_id, project_id, owner_id, type, title, description, slug, status, color, revision, clicks,
              views, created_at, updated_at)
             VALUES ({asset_id}, {workspace_id}, {stored_project_id}, {owner_id}, 'page', {title}, {description}, {slug},
                     'Draft', '#10b981', 1, 0, 0, now(), now())"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO asset_drafts (asset_id, fields, settings, revision, updated_by, updated_at)
             VALUES ({asset_id}, {fields_json}, {settings_json}, 1, {owner_id}, now())"
        )
        .insert()
        .await?;
        Ok(())
    })
    .await?;

    load_page_detail_internal(workspace_id, asset_id).await
}

pub async fn update_draft(
    auth: &AuthUser,
    asset_id: Uuid,
    input: impl Into<UpdatePageDraftInput>,
) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }

    let input = input.into();
    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_write_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let expected_revision = input.expected_revision.ok_or(AppError::RevisionConflict)?;
    if expected_revision != i64::from(draft_row.revision) {
        return Err(AppError::RevisionConflict);
    }

    let mut title = asset.title.clone();
    if let Some(raw) = input.title.as_deref() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(field_validation("title", "title is required"));
        }
        if trimmed.chars().count() > 255 {
            return Err(field_validation(
                "title",
                "title may not be greater than 255 characters",
            ));
        }
        title = trimmed.to_owned();
    }

    let mut description = asset.description.clone();
    if let Some(raw) = input.description.as_deref() {
        description = raw.trim().to_owned();
    }

    let mut slug = asset.slug.clone();
    if let Some(raw) = input.slug.as_deref() {
        slug = normalize_slug(raw);
    }

    let existing_fields = parse_json_column::<Vec<FieldDto>>(&draft_row.fields, "page fields")?;
    let existing_settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    let fields = match input.fields {
        Some(fields) => validate_fields(fields)?,
        None => existing_fields,
    };
    let settings = match input.settings {
        Some(settings_input) => prepare_settings(existing_settings, Some(settings_input), false).await?,
        None => existing_settings,
    };
    validate_unique_field(&settings, &fields)?;
    validate_shared_report_fields(&settings, &fields)?;
    validate_review_criteria_fields(&settings, &fields)?;

    let new_revision = draft_row.revision + 1;
    let fields_json = to_json_value(&fields)?;
    let settings_json = to_json_value(&settings)?;
    let updated_by = auth.id;
    let workspace_id = auth.workspace_id;

    let outcome: Result<(), AppError> = db::transaction(async |_| {
        let updated: Option<i32> = db::query!(
            "UPDATE asset_drafts
             SET fields = {fields_json}, settings = {settings_json}, revision = {new_revision}, updated_by = {updated_by},
                 updated_at = now()
             WHERE asset_id = {asset_id} AND revision = {expected_revision}
             RETURNING revision"
        )
        .update_returning_as::<i32>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::RevisionConflict));
        }
        db::query!(
            "UPDATE assets
             SET title = {title}, description = {description}, slug = {slug}, revision = {new_revision},
                 updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    load_page_detail_internal(workspace_id, asset_id).await
}

pub async fn apply_page_template(
    auth: &AuthUser,
    asset_id: Uuid,
    template_id: Option<&str>,
    expected_revision: Option<i64>,
) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }
    let template_id = template_id.unwrap_or_default().trim();
    if template_id.is_empty() {
        return Err(field_validation("template_id", "template_id is required"));
    }
    let template = crate::services::page_templates::find(template_id).ok_or(AppError::PageTemplateNotFound)?;
    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_write_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let expected_revision = expected_revision.ok_or(AppError::RevisionConflict)?;
    if expected_revision != i64::from(draft_row.revision) {
        return Err(AppError::RevisionConflict);
    }

    let existing_settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    let fields = validate_fields(template.fields)?;
    let settings_input = PageSettingsInput {
        collect_responses: Some(template.settings.collect_responses),
        receipt: Some(template.settings.receipt),
        approval: Some(template.settings.approval),
        unique_key: Some(false),
        unique_field_id: Some(String::new()),
        ticket: Some(template.settings.ticket),
        show_tracking_stages: Some(template.settings.show_tracking_stages),
        shared_report: Some(SharedReportSettingsInput {
            visible_fields: Some(Vec::new()),
            ..SharedReportSettingsInput::default()
        }),
        review_criteria: Some(template.settings.review_criteria),
        enable_sla_tracking: Some(template.settings.enable_sla_tracking),
        sla_hours: Some(template.settings.sla_hours),
        ..PageSettingsInput::default()
    };
    let settings = prepare_settings(existing_settings, Some(settings_input), false).await?;
    validate_unique_field(&settings, &fields)?;
    validate_shared_report_fields(&settings, &fields)?;
    validate_review_criteria_fields(&settings, &fields)?;

    let new_revision = draft_row.revision + 1;
    let fields_json = to_json_value(&fields)?;
    let settings_json = to_json_value(&settings)?;
    let updated_by = auth.id;
    let workspace_id = auth.workspace_id;
    let outcome: Result<(), AppError> = db::transaction(async |_| {
        let updated: Option<i32> = db::query!(
            "UPDATE asset_drafts
             SET fields = {fields_json}, settings = {settings_json}, revision = {new_revision}, updated_by = {updated_by},
                 updated_at = now()
             WHERE asset_id = {asset_id} AND revision = {expected_revision}
             RETURNING revision"
        )
        .update_returning_as::<i32>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::RevisionConflict));
        }
        db::query!(
            "UPDATE assets
             SET revision = {new_revision}, updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    load_page_detail_internal(workspace_id, asset_id).await
}

pub fn html_fields_as_page_fields(fields: &[HtmlFieldInfoDto]) -> Vec<FieldDto> {
    fields
        .iter()
        .map(|field| {
            let field_type = match field.field_type.as_str() {
                "textarea" => "paragraph",
                "email" => "email",
                "tel" | "phone" => "phone",
                "number" => "number",
                "date" => "date",
                _ => "short",
            };
            FieldDto {
                id: field.id.clone(),
                field_type: field_type.to_owned(),
                label: field.name.clone(),
                required: field.required,
                sensitive: field.sensitive,
                ..FieldDto::default()
            }
        })
        .collect()
}

pub fn parse_expected_revision(raw: Option<&str>) -> Result<i64, AppError> {
    raw.map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value > 0)
        .ok_or(AppError::RevisionConflict)
}

fn validate_html_file_name(raw: Option<&str>) -> Result<String, AppError> {
    let name = raw.unwrap_or_default().trim();
    if name.is_empty() || name.chars().count() > 255 || name.contains('/') || name.contains('\\') {
        return Err(field_validation("file_name", "file_name must be a plain file name"));
    }
    let lower = name.to_ascii_lowercase();
    if !(lower.ends_with(".htm") || lower.ends_with(".html")) {
        return Err(field_validation(
            "file_name",
            "file_name must use a .htm or .html extension",
        ));
    }
    Ok(name.to_owned())
}

async fn persist_page_settings(
    asset_id: Uuid,
    workspace_id: Uuid,
    expected_revision: i32,
    fields_json: Value,
    settings_json: Value,
    updated_by: Uuid,
) -> Result<(), AppError> {
    let new_revision = expected_revision + 1;
    let outcome: Result<(), AppError> = db::transaction(async |_| {
        let updated: Option<i32> = db::query!(
            "UPDATE asset_drafts
             SET fields = {fields_json}, settings = {settings_json}, revision = {new_revision}, updated_by = {updated_by},
                 updated_at = now()
             WHERE asset_id = {asset_id} AND revision = {expected_revision}
             RETURNING revision"
        )
        .update_returning_as::<i32>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::RevisionConflict));
        }
        db::query!(
            "UPDATE assets
             SET revision = {new_revision}, updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await?;
    outcome
}

fn prune_html_visible_fields(settings: &mut StoredPageSettings) {
    let html_ids: HashSet<String> = settings.html_fields.iter().map(|field| field.id.clone()).collect();
    if !html_ids.is_empty() {
        settings
            .shared_report
            .visible_fields
            .retain(|field_id| !html_ids.contains(field_id));
    }
}

pub async fn save_page_html(
    auth: &AuthUser,
    asset_id: Uuid,
    expected_revision: Option<i64>,
    file_name: Option<&str>,
    html: Option<&str>,
) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }
    let file_name = validate_html_file_name(file_name)?;
    let html = html.unwrap_or_default();
    if html.len() > crate::services::html_sandbox::MAX_UPLOAD_HTML_BYTES {
        return Err(AppError::HtmlTooLarge);
    }
    let validation = crate::services::html_sandbox::validate_html(&ValidateHtmlInput {
        html: Some(html.to_owned()),
        session_token: None,
    })?;
    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_write_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let expected_revision = expected_revision.ok_or(AppError::RevisionConflict)?;
    if expected_revision != i64::from(draft_row.revision) {
        return Err(AppError::RevisionConflict);
    }
    let mut settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    prune_html_visible_fields(&mut settings);
    settings.html_file_name = Some(file_name);
    settings.html_source = Some(validation.clean_html);
    settings.html_fields = validation.fields;
    settings.html_collect = false;
    normalize_basic_settings(&mut settings);
    let fields = parse_json_column::<Vec<FieldDto>>(&draft_row.fields, "page fields")?;
    validate_shared_report_fields(&settings, &fields)?;

    let fields_json = to_json_value(&fields)?;
    let settings_json = to_json_value(&settings)?;
    persist_page_settings(
        asset_id,
        auth.workspace_id,
        draft_row.revision,
        fields_json,
        settings_json,
        auth.id,
    )
    .await?;
    load_page_detail_internal(auth.workspace_id, asset_id).await
}

pub async fn set_page_html_active(
    auth: &AuthUser,
    asset_id: Uuid,
    expected_revision: Option<i64>,
    active: bool,
) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }
    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_write_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let expected_revision = expected_revision.ok_or(AppError::RevisionConflict)?;
    if expected_revision != i64::from(draft_row.revision) {
        return Err(AppError::RevisionConflict);
    }
    let mut settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    let fields = parse_json_column::<Vec<FieldDto>>(&draft_row.fields, "page fields")?;
    if active {
        if settings
            .html_source
            .as_deref()
            .is_none_or(|source| source.trim().is_empty())
        {
            return Err(field_validation("html", "HTML source is required before activation"));
        }
        settings.html_collect = true;
        settings.collect_responses = true;
        for field in &settings.html_fields {
            if field.sensitive {
                continue;
            }
            if !settings.shared_report.visible_fields.iter().any(|id| id == &field.id) {
                settings.shared_report.visible_fields.push(field.id.clone());
            }
        }
    } else {
        settings.html_collect = false;
    }
    normalize_basic_settings(&mut settings);
    validate_unique_field(&settings, &fields)?;
    validate_shared_report_fields(&settings, &fields)?;
    validate_review_criteria_fields(&settings, &fields)?;

    let fields_json = to_json_value(&fields)?;
    let settings_json = to_json_value(&settings)?;
    persist_page_settings(
        asset_id,
        auth.workspace_id,
        draft_row.revision,
        fields_json,
        settings_json,
        auth.id,
    )
    .await?;
    load_page_detail_internal(auth.workspace_id, asset_id).await
}

pub async fn remove_page_html(
    auth: &AuthUser,
    asset_id: Uuid,
    expected_revision: Option<i64>,
) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }
    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_write_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let expected_revision = expected_revision.ok_or(AppError::RevisionConflict)?;
    if expected_revision != i64::from(draft_row.revision) {
        return Err(AppError::RevisionConflict);
    }
    let mut settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    let fields = parse_json_column::<Vec<FieldDto>>(&draft_row.fields, "page fields")?;
    prune_html_visible_fields(&mut settings);
    settings.html_collect = false;
    settings.html_file_name = None;
    settings.html_source = None;
    settings.html_fields.clear();
    normalize_basic_settings(&mut settings);
    validate_unique_field(&settings, &fields)?;
    validate_shared_report_fields(&settings, &fields)?;
    validate_review_criteria_fields(&settings, &fields)?;

    let fields_json = to_json_value(&fields)?;
    let settings_json = to_json_value(&settings)?;
    persist_page_settings(
        asset_id,
        auth.workspace_id,
        draft_row.revision,
        fields_json,
        settings_json,
        auth.id,
    )
    .await?;
    load_page_detail_internal(auth.workspace_id, asset_id).await
}

pub struct HtmlDocumentSource {
    pub source: String,
    pub fields: Vec<HtmlFieldInfoDto>,
}

pub async fn draft_html_document(auth: &AuthUser, asset_id: Uuid) -> Result<HtmlDocumentSource, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !(auth.has_permission(PERM_CREATE)
        || auth.has_permission(PERM_EDIT)
        || auth.has_permission(PERM_PUBLISH)
        || auth.has_permission(PERM_RESPONSES))
    {
        return Err(AppError::Forbidden);
    }
    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_view_access(auth, &asset)?;
    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    let source = settings
        .html_source
        .filter(|value| !value.trim().is_empty())
        .ok_or(AppError::PageNotFound)?;
    Ok(HtmlDocumentSource {
        source,
        fields: settings.html_fields,
    })
}

pub async fn public_page_html_document(
    slug: &str,
    unlock_token: Option<&str>,
    visitor_token: Option<&str>,
) -> Result<HtmlDocumentSource, AppError> {
    let row = find_public_page_row(slug).await?.ok_or(AppError::PageNotFound)?;
    let settings = parse_json_column::<StoredPageSettings>(&row.settings_snapshot, "page settings snapshot")?;
    check_schedule(&settings)?;
    if settings.require_ui_sign_in
        && visitor_sessions::resolve_visitor_allowed(&settings, row.workspace_id, visitor_token)
            .await?
            .is_none()
    {
        return Err(AppError::VisitorSignInRequired);
    }
    if settings.protected {
        let valid = unlock_token
            .map(str::trim)
            .is_some_and(|token| verify_unlock_token(token, row.asset_id, row.version));
        if !valid {
            return Err(AppError::PageLocked);
        }
    }
    let source = settings
        .html_source
        .filter(|value| !value.trim().is_empty())
        .ok_or(AppError::PageNotFound)?;
    Ok(HtmlDocumentSource {
        source,
        fields: settings.html_fields,
    })
}

pub async fn publish_page(auth: &AuthUser, asset_id: Uuid) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_PUBLISH) {
        return Err(AppError::Forbidden);
    }

    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_write_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_page_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("page draft missing".to_owned()))?;
    let raw_fields = parse_json_column::<Vec<FieldDto>>(&draft_row.fields, "page fields")?;
    let fields = validate_fields(raw_fields)?;
    let raw_settings = parse_json_column::<StoredPageSettings>(&draft_row.settings, "page settings")?;
    let settings = prepare_settings(raw_settings, None, false).await?;
    validate_unique_field(&settings, &fields)?;
    validate_shared_report_fields(&settings, &fields)?;
    validate_review_criteria_fields(&settings, &fields)?;

    let slug = asset.slug.trim().to_owned();
    validate_publish_slug(&slug)?;

    let other_asset: Option<Uuid> = db::query!(
        "SELECT v.asset_id
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND v.asset_id <> {asset_id} AND a.deleted_at IS NULL
         LIMIT 1"
    )
    .select_one_as::<Uuid>()
    .await?;
    if other_asset.is_some() {
        return Err(field_validation("slug", "slug is already in use"));
    }

    let version_id = laravel::str::uuid7();
    let fields_json = to_json_value(&fields)?;
    let settings_json = to_json_value(&settings)?;
    let workspace_id = auth.workspace_id;
    let published_by = auth.id;
    let title = asset.title.clone();
    let description = asset.description.clone();
    let draft_revision = draft_row.revision;
    let page_project_id = asset.project_id;

    #[derive(db::FromRow)]
    struct PublishedSettingsRow {
        settings_snapshot: String,
    }

    let outcome: Result<(), AppError> = db::transaction(async |_| {
        if let Err(error) = master_data::validate_publish_lookup_bindings(workspace_id, page_project_id, &fields).await
        {
            return Ok(Err(error));
        }
        let previous_settings: Option<StoredPageSettings> = {
            let previous: Option<PublishedSettingsRow> = db::query!(
                "SELECT settings_snapshot::text AS settings_snapshot
                 FROM asset_published_versions
                 WHERE asset_id = {asset_id} AND status = 'active'
                 ORDER BY version DESC
                 LIMIT 1"
            )
            .select_one_as::<PublishedSettingsRow>()
            .await?;
            previous.and_then(|row| serde_json::from_str::<StoredPageSettings>(&row.settings_snapshot).ok())
        };
        db::query!(
            "UPDATE asset_published_versions
             SET status = 'superseded'
             WHERE asset_id = {asset_id} AND status = 'active'"
        )
        .update()
        .await?;
        let next_version: Option<i32> = db::query!(
            "SELECT COALESCE(MAX(version), 0) + 1 AS next_version
             FROM asset_published_versions
             WHERE asset_id = {asset_id}"
        )
        .scalar::<i32>()
        .await?;
        let version = next_version.unwrap_or(1);
        let inserted = db::query!(
            "INSERT INTO asset_published_versions
             (id, asset_id, version, title, description, slug, fields_snapshot, settings_snapshot, published_by,
              published_at, status)
             VALUES ({version_id}, {asset_id}, {version}, {title}, {description}, {slug}, {fields_json},
                     {settings_json}, {published_by}, now(), 'active')"
        )
        .insert()
        .await;
        if let Err(error) = inserted {
            if error.to_string().contains("uq_asset_published_active_slug") {
                return Ok(Err(field_validation("slug", "slug is already in use")));
            }
            return Err(error);
        }
        db::query!(
            "UPDATE assets
             SET status = 'Published', revision = {draft_revision}, updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        if version > 1
            && let Some(previous_settings) = previous_settings.as_ref()
        {
            crate::services::officers::propagate_roster_removal(
                workspace_id,
                asset_id,
                previous_settings,
                &settings,
                auth,
            )
            .await?;
        }
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    load_page_detail_internal(workspace_id, asset_id).await
}

pub async fn deactivate_page(auth: &AuthUser, asset_id: Uuid) -> Result<PageDetailDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_PUBLISH) {
        return Err(AppError::Forbidden);
    }

    let asset = find_page_asset(auth.workspace_id, asset_id).await?;
    ensure_page_write_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let workspace_id = auth.workspace_id;
    db::query!(
        "UPDATE assets
         SET status = 'Inactive', updated_at = now()
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .update()
    .await?;

    load_page_detail_internal(workspace_id, asset_id).await
}

fn check_schedule(settings: &StoredPageSettings) -> Result<(), AppError> {
    let start = match settings.start_at.as_deref() {
        Some(raw) => Some(raw.parse::<Timestamp>().map_err(|_| AppError::ScheduleClosed)?),
        None => None,
    };
    let end = match settings.end_at.as_deref() {
        Some(raw) => Some(raw.parse::<Timestamp>().map_err(|_| AppError::ScheduleClosed)?),
        None => None,
    };
    if let (Some(start), Some(end)) = (start, end)
        && end <= start
    {
        return Err(AppError::ScheduleClosed);
    }
    let now = laravel::now().timestamp();
    if let Some(start) = start
        && now < start
    {
        return Err(AppError::ScheduleClosed);
    }
    if let Some(end) = end
        && now >= end
    {
        return Err(AppError::ScheduleClosed);
    }
    Ok(())
}

async fn find_public_page_row(slug: &str) -> Result<Option<PublicPageRow>, AppError> {
    let slug = slug.trim();
    let row: Option<PublicPageRow> = db::query!(
        "SELECT v.asset_id, a.workspace_id, a.project_id, a.owner_id, v.version, v.slug,
                v.fields_snapshot::text AS fields_snapshot, v.settings_snapshot::text AS settings_snapshot,
                v.title, v.description, a.color
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND a.deleted_at IS NULL AND a.type = 'page'
           AND a.status = 'Published'
         ORDER BY v.published_at DESC, v.id DESC
         LIMIT 1"
    )
    .select_one_as::<PublicPageRow>()
    .await?;
    if let Some(row) = row.as_ref()
        && !workspace_settings::is_feature_enabled(row.workspace_id, "pages").await?
    {
        return Ok(None);
    }
    Ok(row)
}

#[derive(Debug, Clone)]
pub struct VisitorPageContext {
    pub workspace_id: Uuid,
    pub slug: String,
    pub title: String,
    pub require_ui_sign_in: bool,
    pub google_allowed_domains: Option<String>,
    pub settings: StoredPageSettings,
}

pub async fn visitor_page_context(slug: &str) -> Result<Option<VisitorPageContext>, AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Ok(None);
    }
    let Some(row) = find_public_page_row(slug).await? else {
        return Ok(None);
    };
    let settings = parse_json_column::<StoredPageSettings>(&row.settings_snapshot, "page settings snapshot")?;
    Ok(Some(VisitorPageContext {
        workspace_id: row.workspace_id,
        slug: row.slug,
        title: row.title,
        require_ui_sign_in: settings.require_ui_sign_in,
        google_allowed_domains: settings.google_allowed_domains.clone(),
        settings,
    }))
}

#[allow(clippy::type_complexity)]
pub async fn load_public_page(
    slug: &str,
) -> Result<
    (
        PublicPageDto,
        StoredPageSettings,
        Vec<FieldDto>,
        Uuid,
        Uuid,
        Uuid,
        Option<Uuid>,
        i32,
        String,
    ),
    AppError,
> {
    let row = find_public_page_row(slug).await?.ok_or(AppError::PageNotFound)?;
    let settings = parse_json_column::<StoredPageSettings>(&row.settings_snapshot, "page settings snapshot")?;
    let fields = parse_json_column::<Vec<FieldDto>>(&row.fields_snapshot, "page fields snapshot")?;
    check_schedule(&settings)?;

    let locked = settings.protected;
    let public_fields = if locked { None } else { Some(fields.clone()) };
    let public_html = if locked { None } else { public_html_dto(&settings) };
    let public_settings = public_settings_dto(&settings);
    let dto = PublicPageDto {
        asset_id: row.asset_id,
        asset_type: "page".to_owned(),
        title: row.title.clone(),
        description: row.description,
        slug: row.slug,
        version: row.version,
        color: row.color,
        locked,
        fields: public_fields,
        html: public_html,
        settings: public_settings,
        require_ui_sign_in: settings.require_ui_sign_in,
        visitor_signed_in: false,
        visitor_email: None,
        visitor_sign_in_configured: false,
    };
    let project_id = row.project_id.unwrap_or(Uuid::nil());
    Ok((
        dto,
        settings,
        fields,
        row.asset_id,
        row.workspace_id,
        project_id,
        Some(row.owner_id),
        row.version,
        row.title,
    ))
}

pub async fn public_page_for_visitor(slug: &str, visitor_token: Option<&str>) -> Result<PublicPageDto, AppError> {
    let (mut page, settings, fields, _asset_id, workspace_id, _project_id, _owner, _version, _title) =
        load_public_page(slug).await?;
    page.require_ui_sign_in = settings.require_ui_sign_in;
    if settings.require_ui_sign_in {
        page.visitor_sign_in_configured = visitor_sessions::visitor_sign_in_available(workspace_id).await;
        match visitor_sessions::resolve_visitor_allowed(&settings, workspace_id, visitor_token).await? {
            Some(visitor) => {
                page.visitor_signed_in = true;
                page.visitor_email = Some(visitor.email);
                page.fields = if settings.protected { None } else { Some(fields) };
                page.html = if settings.protected {
                    None
                } else {
                    public_html_dto(&settings)
                };
            }
            None => {
                page.visitor_signed_in = false;
                page.visitor_email = None;
                page.fields = None;
                page.html = None;
            }
        }
    } else {
        // Sign-in configuration is only reported while the Google gate is active, avoiding a
        // provider lookup on every ordinary page view.
        page.visitor_sign_in_configured = false;
        if let Some(visitor) = visitor_sessions::visitor_for_page(workspace_id, visitor_token).await? {
            page.visitor_signed_in = true;
            page.visitor_email = Some(visitor.email);
        }
    }
    Ok(page)
}

pub async fn public_page(slug: &str) -> Result<PublicPageDto, AppError> {
    public_page_for_visitor(slug, None).await
}

fn app_key() -> String {
    std::env::var("APP_KEY").unwrap_or_default()
}

fn unlock_signature(asset_id: Uuid, version: i32, expiry: i64) -> String {
    let payload = format!("{}|page-unlock|{asset_id}|{version}|{expiry}", app_key());
    hex::encode(Sha256::digest(payload.as_bytes()))
}

pub fn verify_unlock_token(token: &str, asset_id: Uuid, version: i32) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 5 || parts[0] != "v1" {
        return false;
    }
    let Ok(token_asset) = Uuid::parse_str(parts[1]) else {
        return false;
    };
    if token_asset != asset_id {
        return false;
    }
    let Ok(token_version) = parts[2].parse::<i32>() else {
        return false;
    };
    if token_version != version {
        return false;
    }
    let Ok(expiry) = parts[3].parse::<i64>() else {
        return false;
    };
    let now = laravel::now().timestamp().as_second();
    if expiry <= now {
        return false;
    }
    let expected = unlock_signature(asset_id, version, expiry);
    expected == parts[4]
}

pub async fn unlock_page_with_visitor(
    slug: &str,
    password: Option<&str>,
    visitor_token: Option<&str>,
) -> Result<UnlockPageResponse, AppError> {
    let (mut page, settings, fields, asset_id, workspace_id, _project_id, _owner, version, _title) =
        load_public_page(slug).await?;
    let visitor = if settings.require_ui_sign_in {
        match visitor_sessions::resolve_visitor_allowed(&settings, workspace_id, visitor_token).await? {
            Some(visitor) => Some(visitor),
            None => return Err(AppError::VisitorSignInRequired),
        }
    } else {
        visitor_sessions::visitor_for_page(workspace_id, visitor_token).await?
    };
    if settings.require_ui_sign_in {
        page.require_ui_sign_in = true;
        page.visitor_sign_in_configured = visitor_sessions::visitor_sign_in_available(workspace_id).await;
    }
    if let Some(visitor) = visitor {
        page.visitor_signed_in = true;
        page.visitor_email = Some(visitor.email);
    }

    if !settings.protected {
        page.locked = false;
        page.fields = Some(fields);
        page.html = public_html_dto(&settings);
        return Ok(UnlockPageResponse {
            page,
            unlock_token: String::new(),
        });
    }

    let Some(password) = password.filter(|value| !value.trim().is_empty()) else {
        return Err(AppError::PageInvalidPassword);
    };
    let Some(stored_hash) = settings.password_hash.as_deref().filter(|value| !value.is_empty()) else {
        return Err(AppError::PageInvalidPassword);
    };
    if !hash::check(&page_password_input(password), stored_hash).await {
        return Err(AppError::PageInvalidPassword);
    }

    let expiry = laravel::now().timestamp().as_second() + 3600;
    let signature = unlock_signature(asset_id, version, expiry);
    let unlock_token = format!("v1.{asset_id}.{version}.{expiry}.{signature}");
    page.locked = false;
    page.fields = Some(fields);
    page.html = public_html_dto(&settings);
    Ok(UnlockPageResponse { page, unlock_token })
}

pub async fn unlock_page(slug: &str, password: Option<&str>) -> Result<UnlockPageResponse, AppError> {
    unlock_page_with_visitor(slug, password, None).await
}

fn valid_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return false;
    }
    if !local
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '%' | '+' | '-'))
    {
        return false;
    }
    let Some((host, tld)) = domain.rsplit_once('.') else {
        return false;
    };
    if host.is_empty() || tld.len() < 2 || !tld.chars().all(|character| character.is_ascii_alphabetic()) {
        return false;
    }
    host.chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '.')
}

fn valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit())
    {
        return false;
    }
    value.parse::<laravel::time::civil::Date>().is_ok()
}

fn valid_number(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return false;
    }
    let unsigned = trimmed
        .strip_prefix('+')
        .or_else(|| trimmed.strip_prefix('-'))
        .unwrap_or(trimmed);
    let mut parts = unsigned.split('.');
    let Some(integer) = parts.next() else {
        return false;
    };
    if integer.is_empty() || !integer.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(fraction) => {
            !fraction.is_empty() && fraction.bytes().all(|byte| byte.is_ascii_digit()) && parts.next().is_none()
        }
    }
}

fn matches_option(field: &FieldDto, value: &str) -> bool {
    field
        .options
        .iter()
        .any(|option| option.id.trim() == value || option.label.trim() == value)
}

fn parse_rating(raw: &Value) -> Option<i64> {
    let rating = match raw {
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                integer
            } else {
                let float = number.as_f64()?;
                if float.fract() != 0.0 {
                    return None;
                }
                float as i64
            }
        }
        Value::String(text) => text.trim().parse::<i64>().ok()?,
        _ => return None,
    };
    (1..=5).contains(&rating).then_some(rating)
}

fn terms_truthy(raw: &Value) -> Option<bool> {
    match raw {
        Value::Bool(value) => Some(*value),
        Value::Number(number) => match number.as_i64() {
            Some(1) => Some(true),
            Some(0) => Some(false),
            _ => None,
        },
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn valid_phone(value: &str) -> bool {
    let digits = value.strip_prefix('+').unwrap_or(value);
    (7..=15).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn answer_is_missing(field_type: &str, raw: Option<&Value>) -> bool {
    if field_type == "terms" {
        return match raw {
            None | Some(Value::Null) => true,
            Some(value) => terms_truthy(value) == Some(false),
        };
    }
    match raw {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(Value::Array(items)) => items.is_empty(),
        _ => false,
    }
}

fn validate_submission_answers(
    fields: &[FieldDto],
    raw_answers: &BTreeMap<String, Value>,
) -> Result<BTreeMap<String, SubmissionAnswerDto>, AppError> {
    let mut stored = BTreeMap::new();
    for field in fields {
        if !is_input_field(&field.field_type) {
            continue;
        }
        let raw = raw_answers.get(&field.id);
        if answer_is_missing(&field.field_type, raw) {
            if field.required {
                return Err(required_field_error(field));
            }
            continue;
        }
        let Some(raw) = raw else {
            continue;
        };

        let mut pin_protected = false;
        let value = match field.field_type.as_str() {
            "short" | "paragraph" | "lookup" => {
                let Some(text) = raw.as_str() else {
                    return Err(validate_dynamic_field(field, "invalid answer"));
                };
                if text.chars().count() > MAX_TEXT_ANSWER_CHARS {
                    return Err(validate_dynamic_field(field, "answer is too long"));
                }
                Value::String(text.to_owned())
            }
            "email" => {
                let Some(text) = raw.as_str() else {
                    return Err(validate_dynamic_field(field, "invalid email"));
                };
                let text = text.trim();
                if !valid_email(text) {
                    return Err(validate_dynamic_field(field, "invalid email"));
                }
                Value::String(text.to_owned())
            }
            "phone" => {
                let Some(text) = raw.as_str() else {
                    return Err(validate_dynamic_field(field, "invalid phone"));
                };
                let text = text.trim();
                if !valid_phone(text) {
                    return Err(validate_dynamic_field(field, "invalid phone"));
                }
                Value::String(text.to_owned())
            }
            "number" => match raw {
                Value::Number(number) => Value::String(number.to_string()),
                Value::String(text) => {
                    let trimmed = text.trim();
                    if !valid_number(trimmed) {
                        return Err(validate_dynamic_field(field, "invalid number"));
                    }
                    Value::String(trimmed.to_owned())
                }
                _ => return Err(validate_dynamic_field(field, "invalid number")),
            },
            "date" => {
                let Some(text) = raw.as_str() else {
                    return Err(validate_dynamic_field(field, "invalid date"));
                };
                let text = text.trim();
                if !valid_date(text) {
                    return Err(validate_dynamic_field(field, "invalid date"));
                }
                Value::String(text.to_owned())
            }
            "dropdown" | "choice" => {
                let Some(text) = raw.as_str() else {
                    return Err(validate_dynamic_field(field, "invalid option"));
                };
                let text = text.trim();
                if !matches_option(field, text) {
                    return Err(validate_dynamic_field(field, "invalid option"));
                }
                Value::String(text.to_owned())
            }
            "checkboxes" => {
                let Some(items) = raw.as_array() else {
                    return Err(validate_dynamic_field(field, "invalid options"));
                };
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    let Some(text) = item.as_str() else {
                        return Err(validate_dynamic_field(field, "invalid options"));
                    };
                    let text = text.trim();
                    if !matches_option(field, text) {
                        return Err(validate_dynamic_field(field, "invalid options"));
                    }
                    values.push(Value::String(text.to_owned()));
                }
                Value::Array(values)
            }
            "rating" => {
                let Some(rating) = parse_rating(raw) else {
                    return Err(validate_dynamic_field(field, "rating must be between 1 and 5"));
                };
                Value::from(rating)
            }
            "terms" => match terms_truthy(raw) {
                Some(true) => Value::Bool(true),
                _ => return Err(validate_dynamic_field(field, "terms must be accepted")),
            },
            "pin" => {
                let Some(text) = raw.as_str() else {
                    return Err(validate_dynamic_field(field, "invalid pin"));
                };
                if text.trim().is_empty() || text.chars().count() < 4 {
                    return Err(validate_dynamic_field(field, "invalid pin"));
                }
                let digest = hex::encode(Sha256::digest(format!("nuralink-pin-v1:{text}").as_bytes()));
                pin_protected = true;
                Value::String(digest)
            }
            "file" => {
                let Some(text) = raw.as_str() else {
                    return Err(validate_dynamic_field(field, "invalid file"));
                };
                let trimmed = text.trim();
                if Uuid::parse_str(trimmed).is_err() {
                    return Err(validate_dynamic_field(field, "invalid file"));
                }
                Value::String(trimmed.to_owned())
            }
            _ => continue,
        };

        stored.insert(
            field.id.clone(),
            SubmissionAnswerDto {
                field_id: field.id.clone(),
                field_type: field.field_type.clone(),
                label: field.label.clone(),
                value,
                pin_protected,
                sensitive: field.sensitive,
            },
        );
    }
    Ok(stored)
}

fn html_answer_validation(field_id: &str, message: impl Into<String>) -> AppError {
    AppError::ValidationFailed {
        field: field_id.to_owned(),
        message: message.into(),
    }
}

fn validate_html_submission_answers(
    html_fields: &[HtmlFieldInfoDto],
    raw_answers: &BTreeMap<String, Value>,
) -> Result<BTreeMap<String, SubmissionAnswerDto>, AppError> {
    let mut stored = BTreeMap::new();
    for field in html_fields {
        let raw = raw_answers.get(&field.id);
        let missing = match raw {
            None | Some(Value::Null) => true,
            Some(Value::String(text)) => text.trim().is_empty(),
            Some(Value::Array(items)) => items.is_empty(),
            _ => false,
        };
        if missing {
            if field.required {
                return Err(html_answer_validation(&field.id, format!("{} is required", field.name)));
            }
            continue;
        }
        let Some(raw) = raw else {
            continue;
        };
        let value = match raw {
            Value::String(text) => {
                if text.chars().count() > 20_000 {
                    return Err(html_answer_validation(&field.id, "answer is too long"));
                }
                Value::String(text.clone())
            }
            Value::Array(items) => {
                if items.len() > 100 {
                    return Err(html_answer_validation(&field.id, "too many values"));
                }
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    let Some(text) = item.as_str() else {
                        return Err(html_answer_validation(&field.id, "invalid answer"));
                    };
                    if text.chars().count() > 1_000 {
                        return Err(html_answer_validation(&field.id, "answer is too long"));
                    }
                    values.push(Value::String(text.to_owned()));
                }
                Value::Array(values)
            }
            _ => return Err(html_answer_validation(&field.id, "invalid answer")),
        };
        stored.insert(
            field.id.clone(),
            SubmissionAnswerDto {
                field_id: field.id.clone(),
                field_type: field.field_type.clone(),
                label: field.name.clone(),
                value,
                pin_protected: false,
                sensitive: field.sensitive,
            },
        );
    }
    Ok(stored)
}

fn value_to_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn unique_key_candidate(
    settings: &StoredPageSettings,
    answers: &BTreeMap<String, SubmissionAnswerDto>,
) -> Option<String> {
    if !settings.unique_key {
        return None;
    }
    let field_id = settings.unique_field_id.as_deref()?;
    let answer = answers.get(field_id)?;
    let text = match &answer.value {
        Value::Array(items) => items.iter().map(value_to_text).collect::<Vec<_>>().join(","),
        other => value_to_text(other),
    };
    let normalized = text.trim().to_lowercase();
    if normalized.is_empty() { None } else { Some(normalized) }
}

pub(crate) fn status_label(status: &str) -> String {
    match status {
        "approved" => "Approved".to_owned(),
        "rejected" => "Rejected".to_owned(),
        "pending" => "Pending".to_owned(),
        other => other.to_owned(),
    }
}

pub(crate) fn status_category(status: &str) -> String {
    match status {
        "approved" | "rejected" | "pending" => status.to_owned(),
        _ => "pending".to_owned(),
    }
}

fn receipt_from_parts(
    submission_id: Uuid,
    receipt_number: String,
    submitted_at: Timestamp,
    status: &str,
    ticket_token: Option<String>,
    tracking_token: Option<String>,
) -> ReceiptDto {
    ReceiptDto {
        submission_id,
        receipt_number,
        submitted_at,
        status: status.to_owned(),
        status_label: status_label(status),
        status_category: status_category(status),
        ticket_token: ticket_token.filter(|token| !token.is_empty()),
        tracking_token: tracking_token.filter(|token| !token.is_empty()),
    }
}

fn generate_receipt_number() -> String {
    let year = laravel::now().year();
    let raw = laravel::str::uuid7().to_string().replace('-', "").to_ascii_uppercase();
    let suffix: String = raw.chars().take(20).collect();
    format!("RC-{year}-{suffix}")
}

fn generate_ticket_token() -> String {
    let first = laravel::str::uuid7().to_string().replace('-', "");
    let second = laravel::str::uuid7().to_string().replace('-', "");
    let mut payload = first;
    payload.push_str(&second);
    payload.truncate(43);
    format!("tt_{payload}")
}

fn replay_response(existing: ReplayRow, workspace_id: Uuid, asset_id: Uuid) -> SubmitResponseDto {
    let tracking_token = existing
        .tracking_hash
        .as_deref()
        .filter(|hash| !hash.is_empty())
        .and_then(|_| {
            tickets::request_tracking_token(workspace_id, asset_id, existing.id, &existing.receipt_number).ok()
        });
    SubmitResponseDto {
        success: true,
        receipt: receipt_from_parts(
            existing.id,
            existing.receipt_number,
            existing.created_at,
            &existing.status,
            existing.ticket_token,
            tracking_token,
        ),
    }
}

async fn find_replay(asset_id: Uuid, idempotency: &str) -> Result<Option<ReplayRow>, AppError> {
    let existing: Option<ReplayRow> = db::query!(
        "SELECT id, receipt_number, fingerprint, status, ticket_token, tracking_hash, created_at
         FROM submissions
         WHERE asset_id = {asset_id} AND idempotency_key = {idempotency}
         LIMIT 1"
    )
    .select_one_as::<ReplayRow>()
    .await?;
    Ok(existing)
}

fn parse_officer_time(raw: &str) -> Option<(u32, u32)> {
    let bytes = raw.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return None;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| index == 2 || byte.is_ascii_digit())
    {
        return None;
    }
    let hour = u32::from(bytes[0] - b'0') * 10 + u32::from(bytes[1] - b'0');
    let minute = u32::from(bytes[3] - b'0') * 10 + u32::from(bytes[4] - b'0');
    (hour < 24 && minute < 60).then_some((hour, minute))
}

fn officer_day_matches(days: &[String], weekday_lower: &str) -> bool {
    if days.is_empty() {
        return true;
    }
    let short = weekday_lower.get(..3).unwrap_or(weekday_lower);
    let indonesian = match short {
        "mon" => "senin",
        "tue" => "selasa",
        "wed" => "rabu",
        "thu" => "kamis",
        "fri" => "jumat",
        "sat" => "sabtu",
        "sun" => "minggu",
        _ => "",
    };
    days.iter().any(|day| {
        let day = day.trim().to_ascii_lowercase();
        day == weekday_lower
            || day == short
            || (!indonesian.is_empty() && (day == indonesian || day.starts_with(short)))
    })
}

fn officer_on_duty(officer: &PageOfficerDto, hour: u32, minute: u32, weekday_lower: &str) -> bool {
    if !officer_day_matches(&officer.days, weekday_lower) {
        return false;
    }
    let (Some((start_h, start_m)), Some((end_h, end_m))) = (
        parse_officer_time(&officer.start_time),
        parse_officer_time(&officer.end_time),
    ) else {
        return true;
    };
    let now_minutes = hour * 60 + minute;
    let start = start_h * 60 + start_m;
    let end = end_h * 60 + end_m;
    if start <= end {
        now_minutes >= start && now_minutes <= end
    } else {
        now_minutes >= start || now_minutes <= end
    }
}

async fn resolve_round_robin_officer(
    settings: &StoredPageSettings,
    asset_id: Uuid,
) -> Result<Option<(String, String, String, Timestamp)>, AppError> {
    if settings.assignment_mode != "round_robin" {
        return Ok(None);
    }
    let now = laravel::now();
    let weekday_names = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let weekday = weekday_names
        [usize::try_from(now.weekday().to_monday_zero_offset()).unwrap_or(0) % weekday_names.len()]
    .to_owned();
    let hour = u32::try_from(now.hour()).unwrap_or(0);
    let minute = u32::try_from(now.minute()).unwrap_or(0);
    let active: Vec<&PageOfficerDto> = settings.officers.iter().filter(|officer| officer.active).collect();
    let on_duty: Vec<&PageOfficerDto> = active
        .iter()
        .copied()
        .filter(|officer| officer_on_duty(officer, hour, minute, &weekday))
        .collect();
    let pool = if on_duty.is_empty() { active } else { on_duty };
    if pool.is_empty() {
        return Ok(None);
    }
    let Some(sequence) = db::query!(
        "UPDATE assets SET officer_sequence = officer_sequence + 1
         WHERE id = {asset_id}
         RETURNING officer_sequence"
    )
    .update_returning_as::<OfficerSequenceRow>()
    .await?
    else {
        return Ok(None);
    };
    let index =
        usize::try_from((sequence.officer_sequence - 1).rem_euclid(pool.len() as i64)).unwrap_or(0) % pool.len();
    let officer = pool[index];
    let name = officer.name.clone().unwrap_or_else(|| officer.email.clone());
    Ok(Some((officer.id.clone(), name, officer.email.clone(), now.timestamp())))
}

pub async fn submit_page_with_visitor(
    slug: &str,
    request: SubmitRequest,
    idempotency_key: Option<&str>,
    ctx: SubmissionContext,
    visitor_token: Option<&str>,
) -> Result<SubmitResponseDto, AppError> {
    let (public_page, settings, fields, asset_id, workspace_id, project_id, _owner, version, title) =
        load_public_page(slug).await?;
    if settings.require_ui_sign_in
        && visitor_sessions::resolve_visitor_allowed(&settings, workspace_id, visitor_token)
            .await?
            .is_none()
    {
        return Err(AppError::VisitorSignInRequired);
    }
    let html_mode = settings
        .html_source
        .as_deref()
        .is_some_and(|source| !source.trim().is_empty());
    if html_mode && !settings.html_collect {
        return Err(AppError::FormClosed);
    }
    if !settings.collect_responses {
        return Err(AppError::FormClosed);
    }
    if settings.protected {
        let valid = request
            .unlock_token
            .as_deref()
            .is_some_and(|token| verify_unlock_token(token.trim(), asset_id, version));
        if !valid {
            return Err(AppError::PageLocked);
        }
    }

    let key = idempotency_key.map(str::trim).filter(|value| !value.is_empty());
    let fingerprint_version = request.expected_version.unwrap_or(version);
    let fingerprint_value = json!({
        "version": fingerprint_version,
        "answers": &request.answers,
    });
    let fingerprint_json =
        serde_json::to_string(&fingerprint_value).map_err(|error| AppError::Internal(error.to_string()))?;
    let fingerprint = hex::encode(Sha256::digest(fingerprint_json.as_bytes()));

    if let Some(idempotency) = key
        && let Some(existing) = find_replay(asset_id, idempotency).await?
    {
        if existing.fingerprint == fingerprint {
            return Ok(replay_response(existing, workspace_id, asset_id));
        }
        return Err(AppError::IdempotencyConflict);
    }

    if let Some(expected) = request.expected_version
        && expected != 0
        && expected != version
    {
        return Err(AppError::SubmissionConflict);
    }

    let answers_stored = if html_mode {
        validate_html_submission_answers(&settings.html_fields, &request.answers)?
    } else {
        validate_submission_answers(&fields, &request.answers)?
    };
    let unique_key_value = unique_key_candidate(&settings, &answers_stored);
    if let Some(candidate) = unique_key_value.as_deref() {
        let duplicate: Option<Uuid> = db::query!(
            "SELECT id FROM submissions
             WHERE asset_id = {asset_id} AND unique_key_value = {candidate}
             LIMIT 1"
        )
        .select_one_as::<Uuid>()
        .await?;
        if duplicate.is_some() {
            return Err(AppError::UniqueKeyDuplicate);
        }
    }

    let file_id_set: HashSet<Uuid> = answers_stored
        .values()
        .filter(|answer| answer.field_type == "file")
        .filter_map(|answer| answer.value.as_str())
        .filter_map(|value| Uuid::parse_str(value.trim()).ok())
        .collect();
    let file_ids: Vec<Uuid> = file_id_set.into_iter().collect();
    crate::services::submission_files::validate_files(workspace_id, asset_id, &file_ids).await?;

    let assignment = resolve_round_robin_officer(&settings, asset_id).await?;
    let ticket_token = settings.ticket.then(generate_ticket_token);
    let ticket_hash = ticket_token.as_deref().map(crate::services::checkin::hash_ticket_token);
    let idempotency_value = key.map(str::to_owned);
    let answers_json = to_json_value(&answers_stored)?;
    let submission_id = laravel::str::uuid7();
    let client_ip = ctx.client_ip;
    let user_agent = ctx.user_agent;
    let mut last_error = None;
    let mut inserted: Option<(String, Timestamp)> = None;
    let mut inserted_tracking_token: Option<String> = None;
    for _ in 0..3 {
        let receipt_number = generate_receipt_number();
        let tracking_token = tickets::request_tracking_token(workspace_id, asset_id, submission_id, &receipt_number)?;
        let tracking_hash = tickets::hash_tracking_token(&tracking_token);
        let (assigned_officer_id, assigned_officer_name, assigned_officer_email, assigned_at) = match &assignment {
            Some((id, name, email, at)) => (Some(id.clone()), Some(name.clone()), Some(email.clone()), Some(*at)),
            None => (None, None, None, None),
        };
        let result = db::query!(
            "INSERT INTO submissions
             (id, workspace_id, project_id, asset_id, version, status, review_stage, review_revision, review_reason,
              receipt_number, idempotency_key, fingerprint, unique_key_value, answers, client_ip, user_agent,
              ticket_token, ticket_hash, tracking_hash, assigned_officer_id, assigned_officer_name,
              assigned_officer_email, assigned_at, is_sample, created_at, updated_at)
             VALUES ({submission_id}, {workspace_id}, {project_id}, {asset_id}, {version}, 'pending', 'received', 1, '',
                     {receipt_number}, {idempotency_value}, {fingerprint}, {unique_key_value}, {answers_json},
                     {client_ip}, {user_agent}, {ticket_token}, {ticket_hash}, {tracking_hash}, {assigned_officer_id},
                     {assigned_officer_name}, {assigned_officer_email}, {assigned_at}, false, now(), now())
             RETURNING created_at"
        )
        .insert_returning_as::<CreatedAtRow>()
        .await;
        match result {
            Ok(Some(row)) => {
                inserted = Some((receipt_number, row.created_at));
                inserted_tracking_token = Some(tracking_token);
                break;
            }
            Ok(None) => {}
            Err(error) => {
                if let Some(idempotency) = key
                    && let Some(existing) = find_replay(asset_id, idempotency).await?
                {
                    if existing.fingerprint == fingerprint {
                        return Ok(replay_response(existing, workspace_id, asset_id));
                    }
                    return Err(AppError::IdempotencyConflict);
                }
                if let Some(candidate) = unique_key_value.as_deref() {
                    let duplicate: Option<Uuid> = db::query!(
                        "SELECT id FROM submissions
                         WHERE asset_id = {asset_id} AND unique_key_value = {candidate}
                         LIMIT 1"
                    )
                    .select_one_as::<Uuid>()
                    .await?;
                    if duplicate.is_some() {
                        return Err(AppError::UniqueKeyDuplicate);
                    }
                }
                last_error = Some(error);
            }
        }
    }
    let Some((receipt_number, submitted_at)) = inserted else {
        return Err(match last_error {
            Some(error) => AppError::from(error),
            None => AppError::Internal("submission insert failed".to_owned()),
        });
    };
    crate::services::submission_files::claim_files(workspace_id, asset_id, submission_id, &file_ids).await?;

    let broadcast_recipients = crate::services::officers::broadcast_recipients(&settings, laravel::now().timestamp());
    let notification_fields = if html_mode {
        html_fields_as_page_fields(&settings.html_fields)
    } else {
        fields
    };
    if let Err(error) = notifications::notify_submission_created(notifications::SubmissionNotificationContext {
        workspace_id,
        asset_id,
        submission_id,
        page_title: title,
        slug: public_page.slug,
        receipt_number: receipt_number.clone(),
        submitted_at,
        fields: notification_fields,
        answers: answers_stored,
        broadcast_recipients,
    })
    .await
    {
        tracing::warn!(%error, "submission notification failed");
    }

    if settings.notify_officers && !settings.officers.is_empty() {
        let automatic = crate::services::discussion_links::AutomaticDiscussionDelivery {
            workspace_id,
            asset_id,
            submission_id,
            officers: settings.officers.clone(),
            notify_only_on_duty: settings.notify_only_on_duty,
            submitted_at: laravel::now().timestamp(),
        };
        if let Err(error) = crate::services::discussion_links::issue_response_discussion_links(&automatic).await {
            tracing::warn!(%error, "automatic discussion link delivery failed");
        }
    }

    Ok(SubmitResponseDto {
        success: true,
        receipt: receipt_from_parts(
            submission_id,
            receipt_number,
            submitted_at,
            "pending",
            ticket_token,
            inserted_tracking_token,
        ),
    })
}

pub async fn submit_page(
    slug: &str,
    request: SubmitRequest,
    idempotency_key: Option<&str>,
    ctx: SubmissionContext,
) -> Result<SubmitResponseDto, AppError> {
    submit_page_with_visitor(slug, request, idempotency_key, ctx, None).await
}

fn submission_row_to_dto(
    row: SubmissionRow,
    auth: &AuthUser,
    settings: Option<&StoredPageSettings>,
    now: Timestamp,
) -> Result<SubmissionDto, AppError> {
    let mut answers: BTreeMap<String, SubmissionAnswerDto> = parse_json_column(&row.answers, "submission answers")?;
    let can_sensitive = auth.has_permission(PERM_SENSITIVE);
    for answer in answers.values_mut() {
        if answer.pin_protected || (answer.sensitive && !can_sensitive) {
            answer.value = Value::String("[REDACTED]".to_owned());
        }
    }
    let review_reason = if row.review_reason.trim().is_empty() {
        None
    } else {
        Some(row.review_reason)
    };
    let sla = settings
        .filter(|settings| settings.enable_sla_tracking)
        .map(|settings| {
            ticket_sla::check_simple_sla(
                row.created_at,
                now,
                settings.sla_hours,
                settings.escalation_timeout_hours,
            )
        });
    let (sla_status, sla_elapsed_minutes, sla_remaining_minutes, sla_due_at, sla_should_escalate) = match sla {
        Some(sla) => (
            Some(sla.status.to_owned()),
            Some(sla.elapsed_minutes),
            Some(sla.remaining_minutes),
            sla.due_at,
            Some(sla.should_escalate),
        ),
        None => (None, None, None, None, None),
    };
    Ok(SubmissionDto {
        id: row.id,
        asset_id: row.asset_id,
        workspace_id: row.workspace_id,
        project_id: row.project_id,
        version: row.version,
        status: row.status,
        review_stage: row.review_stage,
        review_revision: row.review_revision,
        review_reason,
        receipt_number: row.receipt_number,
        idempotency_key: row.idempotency_key,
        unique_key_value: if can_sensitive { row.unique_key_value } else { None },
        answers,
        client_ip: if can_sensitive { row.client_ip } else { String::new() },
        user_agent: if can_sensitive { row.user_agent } else { String::new() },
        assigned_officer_id: row.assigned_officer_id,
        assigned_officer_name: row.assigned_officer_name,
        assigned_officer_email: row.assigned_officer_email,
        sla_status,
        sla_elapsed_minutes,
        sla_remaining_minutes,
        sla_due_at,
        sla_should_escalate,
        ticket_sla: None,
        is_sample: row.is_sample,
        created_at: row.created_at,
        updated_at: row.updated_at,
        has_ticket: row.has_ticket,
        checked_in_at: row.checked_in_at,
        ticket_revoked_at: row.ticket_revoked_at,
        anonymized_at: row.anonymized_at,
        notes: None,
        success: None,
        review_state: None,
        notifications: None,
    })
}

async fn load_draft_settings(asset_id: Uuid) -> Result<Option<StoredPageSettings>, AppError> {
    let Some(draft_row) = find_page_draft(asset_id).await? else {
        return Ok(None);
    };
    Ok(Some(parse_json_column::<StoredPageSettings>(
        &draft_row.settings,
        "page settings",
    )?))
}

async fn load_submission_row(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<SubmissionRow, AppError> {
    let row: Option<SubmissionRow> = db::query!(
        "SELECT id, asset_id, workspace_id, project_id, version, status, review_stage, review_revision,
                review_reason, review_owner_id, receipt_number, idempotency_key, unique_key_value,
                answers::text AS answers, client_ip, user_agent, is_sample, created_at, updated_at,
                (ticket_token IS NOT NULL AND ticket_token <> '') AS has_ticket,
                checked_in_at, ticket_revoked_at, anonymized_at,
                assigned_officer_id, assigned_officer_name, assigned_officer_email
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<SubmissionRow>()
    .await?;
    row.ok_or(AppError::SubmissionNotFound)
}

pub fn ensure_responses_permission(auth: &AuthUser) -> Result<(), AppError> {
    if auth.has_permission(PERM_RESPONSES) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub async fn list_submissions(
    auth: &AuthUser,
    asset_id: Uuid,
    query: SubmissionListQuery,
) -> Result<SubmissionListDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    ensure_responses_permission(auth)?;
    let asset = load_page_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_response_project_access(auth, &asset)?;

    let page = query.page.filter(|page| *page >= 1).unwrap_or(1);
    let limit = query.limit.filter(|limit| (1..=100).contains(limit)).unwrap_or(20);
    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("all"))
        .map(str::to_owned);

    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT id, asset_id, workspace_id, project_id, version, status, review_stage, review_revision, review_reason,
                review_owner_id, receipt_number, idempotency_key, unique_key_value, answers::text AS answers,
                client_ip, user_agent, is_sample, created_at, updated_at,
                (ticket_token IS NOT NULL AND ticket_token <> '') AS has_ticket,
                checked_in_at, ticket_revoked_at, anonymized_at,
                assigned_officer_id, assigned_officer_name, assigned_officer_email
         FROM submissions
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
         ORDER BY created_at DESC, id DESC"
    )
    .select_as::<SubmissionRow>()
    .await?;

    let filtered: Vec<SubmissionRow> = rows
        .into_iter()
        .filter(|row| status_filter.as_deref().is_none_or(|status| row.status == status))
        .collect();
    let total = i64::try_from(filtered.len()).unwrap_or(i64::MAX);
    let total_pages = if total == 0 {
        1
    } else {
        ((total - 1) / limit + 1).max(1)
    };
    let offset = usize::try_from((page - 1).saturating_mul(limit)).unwrap_or(usize::MAX);
    let take = usize::try_from(limit).unwrap_or(20);
    let settings = load_draft_settings(asset_id).await?;
    let now = laravel::now().timestamp();
    let mut submissions = Vec::new();
    for row in filtered.into_iter().skip(offset).take(take) {
        let mut dto = submission_row_to_dto(row, auth, settings.as_ref(), now)?;
        let ticket_clock = ticket_sla::evaluate_clock_for_subject(
            &ticket_sla::TicketSlaSubject {
                workspace_id: dto.workspace_id,
                asset_id: dto.asset_id,
                submission_id: dto.id,
                created_at: dto.created_at,
                updated_at: dto.updated_at,
                status: &dto.status,
                review_stage: &dto.review_stage,
            },
            settings.as_ref(),
            now,
        )
        .await;
        dto.ticket_sla = ticket_clock;
        if let Some(settings) = settings.as_ref()
            && settings.enable_sla_tracking
            && dto.sla_should_escalate == Some(true)
        {
            let sla = ticket_sla::check_simple_sla(
                dto.created_at,
                now,
                settings.sla_hours,
                settings.escalation_timeout_hours,
            );
            let _ = ticket_sla::maybe_escalate_submission(
                dto.workspace_id,
                dto.asset_id,
                dto.id,
                &dto.receipt_number,
                &dto.status,
                &asset.title,
                dto.assigned_officer_name.as_deref(),
                &sla,
                settings,
            )
            .await;
        }
        submissions.push(dto);
    }

    Ok(SubmissionListDto {
        submissions,
        page,
        limit,
        total,
        total_pages,
    })
}

pub async fn get_submission(auth: &AuthUser, asset_id: Uuid, submission_id: Uuid) -> Result<SubmissionDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let asset = load_page_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_response_project_access(auth, &asset)?;
    let row = load_submission_row(auth.workspace_id, asset_id, submission_id).await?;
    let settings = load_draft_settings(asset_id).await?;
    let now = laravel::now().timestamp();
    let mut dto = submission_row_to_dto(row, auth, settings.as_ref(), now)?;
    let ticket_clock = ticket_sla::evaluate_clock_for_subject(
        &ticket_sla::TicketSlaSubject {
            workspace_id: dto.workspace_id,
            asset_id: dto.asset_id,
            submission_id: dto.id,
            created_at: dto.created_at,
            updated_at: dto.updated_at,
            status: &dto.status,
            review_stage: &dto.review_stage,
        },
        settings.as_ref(),
        now,
    )
    .await;
    dto.ticket_sla = ticket_clock;
    if let Some(settings) = settings.as_ref()
        && settings.enable_sla_tracking
        && dto.sla_should_escalate == Some(true)
    {
        let sla = ticket_sla::check_simple_sla(
            dto.created_at,
            now,
            settings.sla_hours,
            settings.escalation_timeout_hours,
        );
        let _ = ticket_sla::maybe_escalate_submission(
            dto.workspace_id,
            dto.asset_id,
            dto.id,
            &dto.receipt_number,
            &dto.status,
            &asset.title,
            dto.assigned_officer_name.as_deref(),
            &sla,
            settings,
        )
        .await;
    }
    Ok(dto)
}

fn random_anonymize_hash() -> Result<String, AppError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| AppError::Internal(format!("random source unavailable: {error}")))?;
    Ok(hex::encode(bytes))
}

fn collect_answer_file_ids(value: &Value, target: &mut Vec<Uuid>) {
    match value {
        Value::String(raw) => {
            if let Ok(id) = Uuid::parse_str(raw.trim()) {
                target.push(id);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_answer_file_ids(item, target);
            }
        }
        Value::Object(map) => {
            for key in ["file_id", "id"] {
                if let Some(Value::String(raw)) = map.get(key)
                    && let Ok(id) = Uuid::parse_str(raw.trim())
                {
                    target.push(id);
                }
            }
            if let Some(Value::Array(items)) = map.get("files") {
                for item in items {
                    collect_answer_file_ids(item, target);
                }
            }
        }
        _ => {}
    }
}

async fn load_anonymize_actor(auth: &AuthUser) -> (String, String) {
    let user_id = auth.id;
    let workspace_id = auth.workspace_id;
    let email: Option<String> = db::query!("SELECT email FROM users WHERE id = {user_id}")
        .select_one_as::<String>()
        .await
        .ok()
        .flatten();
    let email = email
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Admin".to_owned());
    let role: Option<String> = db::query!(
        "SELECT r.name FROM memberships m
         JOIN roles r ON r.id = m.role_id
         WHERE m.user_id = {user_id} AND m.workspace_id = {workspace_id}
         LIMIT 1"
    )
    .select_one_as::<String>()
    .await
    .ok()
    .flatten();
    let role = role
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| auth.role_id.clone());
    (email, role)
}

/// Permanently anonymizes a submission's subject data: answers, network identity, ticket and
/// tracking hashes, clarification grants/files, discussion thread/attachments/links, and
/// `clarification_replied` actors. Storage blobs are removed best-effort after the transaction
/// commits.
pub async fn anonymize_submission(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    reason: Option<String>,
) -> Result<AnonymizeResponseDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !(auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_APPROVE)) {
        return Err(AppError::Forbidden);
    }
    let asset = load_page_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_response_project_access(auth, &asset)?;

    let raw_reason = reason.unwrap_or_default().trim().to_owned();
    let reason = if raw_reason.is_empty() {
        "Permintaan penghapusan data subjek sesuai UU PDP No. 27/2022".to_owned()
    } else {
        raw_reason
    };
    let workspace_id = auth.workspace_id;
    let (actor_email, role_label) = load_anonymize_actor(auth).await;
    let actor_key = actor_email.as_str();
    let actor_name = actor_email.as_str();
    let now = laravel::now().timestamp();
    let submission_id_text = submission_id.to_string();
    let submission_id_text_ref = submission_id_text.as_str();
    let reason_for_tx = reason.clone();

    #[derive(db::FromRow)]
    struct AnonymizeLockRow {
        status: String,
        answers: String,
    }
    #[derive(db::FromRow)]
    struct StoragePathRow {
        storage_path: String,
    }

    type AnonymizeStoragePaths = (Vec<String>, Vec<String>, Vec<String>);
    let outcome: Result<Result<AnonymizeStoragePaths, AppError>, laravel::Error> = db::transaction(async |_| {
        let locked: Option<AnonymizeLockRow> = db::query!(
            "SELECT status, answers::text AS answers FROM submissions
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                 FOR UPDATE"
        )
        .select_one_as::<AnonymizeLockRow>()
        .await?;
        let Some(locked) = locked else {
            return Ok(Err(AppError::AnonymizeSubmissionNotFound));
        };
        let Ok(mut answers) = serde_json::from_str::<BTreeMap<String, SubmissionAnswerDto>>(&locked.answers) else {
            return Ok(Err(AppError::AnonymizeFailed));
        };
        let mut direct_file_ids = Vec::new();
        for answer in answers.values_mut() {
            if answer.field_type.eq_ignore_ascii_case("file") {
                collect_answer_file_ids(&answer.value, &mut direct_file_ids);
                answer.value = json!({ "file_id": "", "file_name": "[DELETED_FILE]" });
            } else {
                answer.value = Value::String("[ANONYMIZED]".to_owned());
            }
        }
        direct_file_ids.sort();
        direct_file_ids.dedup();
        let mut direct_paths = Vec::new();
        for file_id in &direct_file_ids {
            let path: Option<String> = db::query!(
                "SELECT storage_path FROM library_assets
                     WHERE id = {file_id} AND workspace_id = {workspace_id}"
            )
            .select_one_as::<String>()
            .await?;
            if let Some(path) = path {
                direct_paths.push(path);
            }
        }
        let answers_json = serde_json::to_value(&answers).map_err(|_| AppError::AnonymizeFailed)?;
        let updated: Option<Uuid> = db::query!(
            "UPDATE submissions
                 SET answers = {answers_json}, client_ip = '', user_agent = '', fingerprint = '',
                     ticket_token = NULL, ticket_hash = NULL, tracking_hash = NULL, tracking_rotated_at = NULL,
                     unique_key_value = NULL, updated_at = {now}, anonymized_at = {now}
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                 RETURNING id"
        )
        .update_returning_as::<Uuid>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::AnonymizeSubmissionNotFound));
        }

        let clarification_paths: Vec<String> = db::query!(
            "SELECT storage_path FROM clarification_files
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .select_as::<StoragePathRow>()
        .await?
        .into_iter()
        .map(|row| row.storage_path)
        .collect();
        db::query!(
            "DELETE FROM clarification_files
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .delete()
        .await?;
        let clarification_ids: Vec<Uuid> = db::query!(
            "SELECT id FROM submission_clarifications
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .select_as::<Uuid>()
        .await?;
        for clarification_id in clarification_ids {
            let Ok(token_hash) = random_anonymize_hash() else {
                return Ok(Err(AppError::AnonymizeFailed));
            };
            let token_hash_ref = token_hash.as_str();
            db::query!(
                "UPDATE submission_clarifications
                     SET status = 'revoked', token_hash = {token_hash_ref}, recipient_phone = '', recipient_name = '',
                         officer_message = '', reply_text = '', reply_file_ids = '[]'::jsonb, updated_at = {now}
                     WHERE id = {clarification_id} AND submission_id = {submission_id}
                       AND workspace_id = {workspace_id}"
            )
            .update()
            .await?;
        }

        let discussion_paths: Vec<String> = db::query!(
            "SELECT storage_path FROM submission_discussion_files
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .select_as::<StoragePathRow>()
        .await?
        .into_iter()
        .map(|row| row.storage_path)
        .collect();
        db::query!(
            "DELETE FROM submission_discussion_files
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .delete()
        .await?;
        db::query!(
            "DELETE FROM submission_discussion_messages
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .delete()
        .await?;
        db::query!(
            "DELETE FROM submission_discussion_reads
                 WHERE submission_id = {submission_id} AND workspace_id = {workspace_id}"
        )
        .delete()
        .await?;
        let token_ids: Vec<Uuid> = db::query!(
            "SELECT id FROM submission_discussion_tokens
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .select_as::<Uuid>()
        .await?;
        for token_id in token_ids {
            let Ok(token_hash) = random_anonymize_hash() else {
                return Ok(Err(AppError::AnonymizeFailed));
            };
            let token_hash_ref = token_hash.as_str();
            db::query!(
                "UPDATE submission_discussion_tokens
                     SET token_hash = {token_hash_ref}, token_enc = '', revoked_at = {now}, session_hash = NULL,
                         session_expires_at = NULL, updated_at = {now}
                     WHERE id = {token_id} AND workspace_id = {workspace_id}"
            )
            .update()
            .await?;
        }

        db::query!(
            "UPDATE audit_events
                 SET user_id = NULL, metadata = metadata - 'actor_name' - 'actor_email' - 'actor' - 'actor_role'
                 WHERE workspace_id = {workspace_id} AND action = 'clarification_replied'
                   AND target_type = 'submission' AND target_id = {submission_id_text_ref}"
        )
        .update()
        .await?;
        db::query!(
            "UPDATE submission_events SET actor_key = '', actor_name = ''
                 WHERE submission_id = {submission_id} AND workspace_id = {workspace_id}
                   AND action = 'clarification_replied'"
        )
        .update()
        .await?;
        db::query!(
            "DELETE FROM submission_notes
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                   AND (author_id IS NULL OR audience = 'applicant'
                        OR note LIKE '[Balasan Klarifikasi Responden]%')"
        )
        .delete()
        .await?;

        let event_id = laravel::str::uuid7();
        let metadata_json = json!({ "reason": reason_for_tx, "role": role_label });
        let old_status = locked.status.as_str();
        let new_status = locked.status.as_str();
        db::query!(
            "INSERT INTO submission_events
                 (id, workspace_id, asset_id, submission_id, action, actor_key, actor_name, old_status, new_status,
                  metadata, created_at)
                 VALUES ({event_id}, {workspace_id}, {asset_id}, {submission_id}, 'anonymized', {actor_key},
                         {actor_name}, {old_status}, {new_status}, {metadata_json}, {now})"
        )
        .insert()
        .await?;

        Ok(Ok((direct_paths, clarification_paths, discussion_paths)))
    })
    .await;

    let (direct_paths, clarification_paths, discussion_paths) = match outcome {
        Ok(Ok(paths)) => paths,
        Ok(Err(error)) => return Err(error),
        Err(error) => {
            tracing::error!(%error, "submission anonymization transaction failed");
            return Err(AppError::AnonymizeFailed);
        }
    };

    for path in &direct_paths {
        crate::services::library::remove_library_blob(path);
    }
    for path in &clarification_paths {
        crate::services::clarifications::remove_clarification_blob(path);
    }
    for path in &discussion_paths {
        crate::services::discussion::remove_discussion_blob(path);
    }

    ticket_sla::sync_ticket_sla_state(workspace_id, asset_id, submission_id).await;
    let _ = crate::services::audit::record_event(
        workspace_id,
        Some(auth.id),
        "submission_anonymized",
        "submission",
        &submission_id_text,
        json!({ "asset_id": asset_id, "reason": reason }),
    )
    .await;

    let submission = get_submission(auth, asset_id, submission_id).await?;
    let anonymized_at = submission.anonymized_at.unwrap_or(now);
    Ok(AnonymizeResponseDto {
        success: true,
        submission,
        anonymized_at,
    })
}

pub async fn review_submission(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    input: impl Into<ReviewActionInput>,
) -> Result<SubmissionDto, AppError> {
    require_pages_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let input = input.into();
    let asset = load_page_asset_row(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    ensure_response_project_access(auth, &asset)?;
    let row = load_submission_row(auth.workspace_id, asset_id, submission_id).await?;

    let ReviewActionInput {
        action,
        expected_revision,
        reason,
        acknowledge_impact,
        checks,
    } = input;
    let action = action.unwrap_or_default().trim().to_ascii_lowercase();
    if !matches!(action.as_str(), "start" | "approve" | "reject" | "reopen") {
        return Err(field_validation("action", "unknown review action"));
    }
    let criteria = crate::services::discussion::load_settings(asset_id)
        .await
        .map(|settings| settings.review_criteria)
        .unwrap_or_default();
    let needs_check_context = checks.is_some() || matches!(action.as_str(), "approve" | "reject");
    let check_context = if needs_check_context {
        Some(load_review_check_context(auth.workspace_id, asset_id, submission_id, &criteria).await?)
    } else {
        None
    };
    let validated_checks = match checks {
        Some(raw_checks) => {
            if action == "reopen" {
                return Err(AppError::InvalidReviewChecks);
            }
            let context = check_context.as_ref().ok_or(AppError::InternalError)?;
            Some(validate_review_checks(&raw_checks, &criteria, context)?)
        }
        None => None,
    };
    if matches!(action.as_str(), "approve" | "reject")
        && (!auth.has_permission(PERM_APPROVE)
            || !workspace_settings::is_feature_enabled(auth.workspace_id, "approval").await?)
    {
        return Err(AppError::Forbidden);
    }
    let expected_revision = expected_revision.ok_or(AppError::ReviewConflict)?;
    if expected_revision != row.review_revision {
        return Err(AppError::ReviewConflict);
    }
    let reason = reason.unwrap_or_default().trim().to_owned();
    if reason.len() > 2000 {
        return Err(AppError::InvalidReview);
    }

    if !criteria.is_empty() && matches!(action.as_str(), "approve" | "reject") {
        let effective_checks = effective_review_checks(submission_id, validated_checks.as_deref()).await?;
        let check_for = |criterion_id: &str| effective_checks.iter().find(|check| check.criterion_id == criterion_id);
        if action == "approve" {
            let context = check_context.as_ref().ok_or(AppError::InternalError)?;
            for criterion in &criteria {
                let Some(check) = check_for(&criterion.id) else {
                    return Err(AppError::ReviewIncomplete);
                };
                if check.result == "verified" {
                    if check.evidence.is_empty() {
                        return Err(AppError::ReviewIncomplete);
                    }
                    if context
                        .validate_evidence(criterion, &check.result, &check.evidence)
                        .is_err()
                    {
                        return Err(AppError::ReviewIncomplete);
                    }
                }
                if check.result == "not_applicable"
                    && (!criterion.allow_not_applicable.unwrap_or(false) || check.note.trim().is_empty())
                {
                    return Err(AppError::ReviewIncomplete);
                }
                if matches!(check.result.as_str(), "invalid" | "needs_information" | "unverified") {
                    return Err(AppError::ReviewIncomplete);
                }
            }
        } else {
            let has_basis = effective_checks.iter().any(|check| {
                matches!(check.result.as_str(), "invalid" | "needs_information") && !check.note.trim().is_empty()
            });
            if !has_basis {
                return Err(AppError::RejectionBasisRequired);
            }
        }
    }

    let stored_reason = row.review_reason.clone();
    let new_revision = row.review_revision + 1;
    let (new_stage, new_status, new_reason): (&str, String, String) = match action.as_str() {
        "start" => {
            if row.review_stage != "received" {
                return Err(AppError::InvalidReview);
            }
            let new_reason = if reason.is_empty() { stored_reason } else { reason };
            ("in_review", row.status.clone(), new_reason)
        }
        "approve" => {
            if row.review_stage != "in_review" {
                return Err(AppError::InvalidReview);
            }
            let new_reason = if reason.is_empty() { stored_reason } else { reason };
            ("approved", "approved".to_owned(), new_reason)
        }
        "reject" => {
            if row.review_stage != "in_review" {
                return Err(AppError::InvalidReview);
            }
            if reason.is_empty() {
                return Err(AppError::RejectionBasisRequired);
            }
            ("rejected", "rejected".to_owned(), reason)
        }
        "reopen" => {
            if !matches!(row.review_stage.as_str(), "approved" | "rejected" | "reviewed") {
                return Err(AppError::InvalidReview);
            }
            if acknowledge_impact != Some(true) {
                return Err(AppError::ReopenImpactRequired);
            }
            ("received", "pending".to_owned(), reason)
        }
        _ => return Err(AppError::InvalidReview),
    };

    let new_owner_id: Option<Uuid> = match action.as_str() {
        "start" => Some(auth.id),
        "reopen" => None,
        _ => row.review_owner_id,
    };
    let workspace_id = auth.workspace_id;
    let updated: Option<i64> = db::query!(
        "UPDATE submissions
         SET review_stage = {new_stage}, status = {new_status}, review_revision = {new_revision},
             review_reason = {new_reason}, review_owner_id = {new_owner_id}, updated_at = now()
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND review_revision = {expected_revision}
         RETURNING review_revision"
    )
    .update_returning_as::<i64>()
    .await?;
    if updated.is_none() {
        return Err(AppError::ReviewConflict);
    }
    if action == "reopen" {
        db::query!(
            "UPDATE submission_review_checks SET invalidated = true
             WHERE submission_id = {submission_id} AND invalidated = false"
        )
        .update()
        .await?;
    }
    if let Some(validated) = validated_checks.as_deref() {
        for check in validated {
            let evidence_json = serde_json::to_string(&check.evidence).unwrap_or_else(|_| "[]".to_owned());
            let checked_by = auth.id;
            let evidence_revision = new_revision;
            let criterion_id = check.criterion_id.as_str();
            let result = check.result.as_str();
            let note = check.note.as_str();
            db::query!(
                "INSERT INTO submission_review_checks
                 (submission_id, criterion_id, result, evidence, note, checked_by, checked_at,
                  evidence_revision, invalidated)
                 VALUES ({submission_id}, {criterion_id}, {result}, CAST({evidence_json} AS jsonb), {note},
                         {checked_by}, now(), {evidence_revision}, false)
                 ON CONFLICT (submission_id, criterion_id) DO UPDATE SET
                   result = EXCLUDED.result, evidence = EXCLUDED.evidence, note = EXCLUDED.note,
                   checked_by = EXCLUDED.checked_by, checked_at = now(),
                   evidence_revision = EXCLUDED.evidence_revision, invalidated = false"
            )
            .insert()
            .await?;
        }
    }
    crate::services::ticket_sla::sync_ticket_sla_state(workspace_id, asset_id, submission_id).await;

    let event_id = laravel::str::uuid7();
    let actor_key = auth.id.to_string();
    let actor_name = crate::services::officers::load_actor_name(workspace_id, auth.id).await;
    let old_status = row.status.clone();
    let new_status_event = new_status.clone();
    let event_at = laravel::now().timestamp();
    if let Err(error) = db::query!(
        "INSERT INTO submission_events
         (id, workspace_id, asset_id, submission_id, action, actor_key, actor_name, old_status, new_status,
          metadata, created_at)
         VALUES ({event_id}, {workspace_id}, {asset_id}, {submission_id}, 'status_changed', {actor_key},
                 {actor_name}, {old_status}, {new_status_event}, '{{}}'::jsonb, {event_at})"
    )
    .insert()
    .await
    {
        tracing::warn!(%error, "submission status event could not be recorded");
    }

    let mut notifications = Vec::new();
    if matches!(action.as_str(), "approve" | "reject") {
        let reason = if action == "reject" { new_reason.as_str() } else { "" };
        notifications = notify_review_decision(workspace_id, asset_id, &asset, &row, &new_status, reason).await;
    }

    let mut updated = get_submission(auth, asset_id, submission_id).await?;
    let review_state = crate::services::clarifications::get_review_state(auth, asset_id, submission_id).await?;
    updated.success = Some(true);
    updated.review_state = Some(review_state);
    updated.notifications = Some(notifications);
    Ok(updated)
}

struct ValidatedReviewCheck {
    criterion_id: String,
    result: String,
    evidence: Vec<String>,
    note: String,
}

struct EffectiveReviewCheck {
    criterion_id: String,
    result: String,
    evidence: Vec<String>,
    note: String,
}

async fn effective_review_checks(
    submission_id: Uuid,
    incoming: Option<&[ValidatedReviewCheck]>,
) -> Result<Vec<EffectiveReviewCheck>, AppError> {
    #[derive(db::FromRow)]
    struct CheckRow {
        criterion_id: String,
        result: String,
        evidence: String,
        note: String,
    }
    let rows: Vec<CheckRow> = db::query!(
        "SELECT criterion_id, result, evidence::text AS evidence, note
         FROM submission_review_checks
         WHERE submission_id = {submission_id} AND invalidated = false"
    )
    .select_as::<CheckRow>()
    .await?;
    let mut checks: Vec<EffectiveReviewCheck> = rows
        .into_iter()
        .map(|row| EffectiveReviewCheck {
            criterion_id: row.criterion_id,
            result: row.result,
            evidence: serde_json::from_str(&row.evidence).unwrap_or_default(),
            note: row.note,
        })
        .collect();
    if let Some(incoming) = incoming {
        for check in incoming {
            let next = EffectiveReviewCheck {
                criterion_id: check.criterion_id.clone(),
                result: check.result.clone(),
                evidence: check.evidence.clone(),
                note: check.note.clone(),
            };
            if let Some(existing) = checks.iter_mut().find(|item| item.criterion_id == next.criterion_id) {
                *existing = next;
            } else {
                checks.push(next);
            }
        }
    }
    Ok(checks)
}

struct ReviewCheckContext {
    fields: HashMap<String, FieldDto>,
    clarification_criteria: HashMap<Uuid, Vec<String>>,
    submitted_clarifications: HashSet<Uuid>,
    clarification_files: HashMap<Uuid, Uuid>,
    required_replies: BTreeMap<String, String>,
}

impl ReviewCheckContext {
    fn field_is_evidence(&self, criterion: &ReviewCriterionDto, field_id: &str, require_master: bool) -> bool {
        let Some(field) = self.fields.get(field_id) else {
            return false;
        };
        let field_type = field.field_type.trim().to_ascii_lowercase();
        if !is_input_field(&field_type) || field_type == "pin" {
            return false;
        }
        if require_master && field.master_id.is_none() {
            return false;
        }
        if !criterion.field_ids.is_empty() && !criterion.field_ids.iter().any(|id| id.trim() == field_id) {
            return false;
        }
        true
    }

    fn clarification_applies(&self, clarification_id: Uuid, criterion_id: &str) -> bool {
        self.clarification_criteria
            .get(&clarification_id)
            .is_some_and(|ids| ids.iter().any(|id| id == criterion_id))
    }

    fn evidence_is_allowed(&self, criterion: &ReviewCriterionDto, evidence: &str) -> bool {
        if let Some(field_id) = evidence.strip_prefix("answer:") {
            return self.field_is_evidence(criterion, field_id.trim(), false);
        }
        if let Some(field_id) = evidence.strip_prefix("master:") {
            return self.field_is_evidence(criterion, field_id.trim(), true);
        }
        if let Some(raw_id) = evidence.strip_prefix("file:") {
            let Ok(file_id) = Uuid::parse_str(raw_id.trim()) else {
                return false;
            };
            let Some(clarification_id) = self.clarification_files.get(&file_id) else {
                return false;
            };
            return self.clarification_applies(*clarification_id, &criterion.id);
        }
        if let Some(raw_id) = evidence.strip_prefix("reply:") {
            let Ok(reply_id) = Uuid::parse_str(raw_id.trim()) else {
                return false;
            };
            return self.submitted_clarifications.contains(&reply_id)
                && self.clarification_applies(reply_id, &criterion.id);
        }
        false
    }

    fn validate_evidence(
        &self,
        criterion: &ReviewCriterionDto,
        result: &str,
        evidence: &[String],
    ) -> Result<(), AppError> {
        for item in evidence {
            if !self.evidence_is_allowed(criterion, item) {
                return Err(AppError::InvalidReviewEvidence);
            }
        }
        if result == "verified"
            && let Some(required) = self.required_replies.get(&criterion.id)
            && !evidence.iter().any(|item| item == required)
        {
            return Err(AppError::ReviewLatestReplyRequired);
        }
        Ok(())
    }
}

async fn load_review_check_context(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    criteria: &[ReviewCriterionDto],
) -> Result<ReviewCheckContext, AppError> {
    #[derive(db::FromRow)]
    struct DraftFieldsRow {
        fields: String,
    }
    #[derive(db::FromRow)]
    struct ClarificationEvidenceRow {
        id: Uuid,
        status: String,
        submitted_at: Option<Timestamp>,
        criterion_ids: String,
    }
    #[derive(db::FromRow)]
    struct ClarificationFileEvidenceRow {
        id: Uuid,
        clarification_id: Uuid,
    }

    let draft: Option<DraftFieldsRow> =
        db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<DraftFieldsRow>()
            .await?;
    let fields: HashMap<String, FieldDto> = draft
        .and_then(|row| serde_json::from_str::<Vec<FieldDto>>(&row.fields).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|field| (field.id.clone(), field))
        .collect();

    let all_criteria: Vec<String> = criteria.iter().map(|criterion| criterion.id.clone()).collect();
    let rows: Vec<ClarificationEvidenceRow> = db::query!(
        "SELECT id, status, submitted_at, criterion_ids::text AS criterion_ids
         FROM submission_clarifications
         WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<ClarificationEvidenceRow>()
    .await?;
    let mut clarification_criteria = HashMap::new();
    let mut submitted_clarifications = HashSet::new();
    let mut required_replies = BTreeMap::new();
    for row in rows {
        let raw_ids: Vec<String> = serde_json::from_str(&row.criterion_ids).unwrap_or_default();
        let applicable: Vec<String> = if raw_ids.is_empty() {
            all_criteria.clone()
        } else {
            let mut result = Vec::new();
            for raw in raw_ids {
                let id = raw.trim().to_owned();
                if all_criteria.iter().any(|known| known == &id) && !result.contains(&id) {
                    result.push(id);
                }
            }
            result
        };
        let clarification_id = row.id;
        clarification_criteria.insert(clarification_id, applicable.clone());
        if row.status == "submitted" || row.submitted_at.is_some() {
            submitted_clarifications.insert(clarification_id);
            for criterion_id in applicable {
                required_replies.insert(criterion_id, format!("reply:{clarification_id}"));
            }
        }
    }

    let file_rows: Vec<ClarificationFileEvidenceRow> = db::query!(
        "SELECT id, clarification_id
         FROM clarification_files
         WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND deleted_at IS NULL"
    )
    .select_as::<ClarificationFileEvidenceRow>()
    .await?;
    let clarification_files = file_rows
        .into_iter()
        .map(|row| (row.id, row.clarification_id))
        .collect();

    Ok(ReviewCheckContext {
        fields,
        clarification_criteria,
        submitted_clarifications,
        clarification_files,
        required_replies,
    })
}

fn validate_review_checks(
    checks: &[ReviewCheckInput],
    criteria: &[ReviewCriterionDto],
    context: &ReviewCheckContext,
) -> Result<Vec<ValidatedReviewCheck>, AppError> {
    if criteria.is_empty() || checks.is_empty() || checks.len() > criteria.len() {
        return Err(AppError::InvalidReviewChecks);
    }
    let mut seen = HashSet::new();
    let mut validated = Vec::with_capacity(checks.len());
    for check in checks {
        let criterion_id = check.criterion_id.as_deref().unwrap_or_default().trim().to_owned();
        if criterion_id.is_empty() || !seen.insert(criterion_id.clone()) {
            return Err(AppError::InvalidReviewChecks);
        }
        let Some(criterion) = criteria.iter().find(|criterion| criterion.id == criterion_id) else {
            return Err(AppError::InvalidReviewChecks);
        };
        let result = check.result.as_deref().unwrap_or_default().trim().to_ascii_lowercase();
        if !matches!(
            result.as_str(),
            "verified" | "unverified" | "not_applicable" | "invalid" | "needs_information"
        ) {
            return Err(AppError::InvalidReviewChecks);
        }
        let mut evidence: Vec<String> = check
            .evidence
            .clone()
            .unwrap_or_default()
            .into_iter()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .collect();
        if evidence.len() > 32 || evidence.iter().any(|value| value.len() > 200) {
            return Err(AppError::InvalidReviewChecks);
        }
        let note = check.note.as_deref().unwrap_or_default().trim().to_owned();
        if note.len() > 2000 {
            return Err(AppError::InvalidReviewChecks);
        }
        if result == "unverified" {
            evidence.clear();
        }
        if result == "verified" && evidence.is_empty() {
            return Err(AppError::ReviewEvidenceRequired);
        }
        if !evidence.is_empty() {
            context.validate_evidence(criterion, &result, &evidence)?;
        }
        if result == "not_applicable" {
            if !criterion.allow_not_applicable.unwrap_or(false) {
                return Err(AppError::ReviewNotApplicableForbidden);
            }
            if note.is_empty() {
                return Err(AppError::ReviewCheckNoteRequired);
            }
        }
        if matches!(result.as_str(), "invalid" | "needs_information") && note.is_empty() {
            return Err(AppError::ReviewCheckNoteRequired);
        }
        validated.push(ValidatedReviewCheck {
            criterion_id,
            result,
            evidence,
            note,
        });
    }
    Ok(validated)
}

async fn notify_review_decision(
    workspace_id: Uuid,
    asset_id: Uuid,
    asset: &AssetDto,
    row: &SubmissionRow,
    new_status: &str,
    reason: &str,
) -> Vec<ReviewNotificationDto> {
    match notifications::load_settings_for_workspace(workspace_id).await {
        Ok(settings) if settings.review_notifications_enabled => {}
        Ok(_) => return Vec::new(),
        Err(error) => {
            tracing::warn!(%error, "review notification settings could not be loaded");
            return Vec::new();
        }
    }

    let answers = match parse_json_column::<BTreeMap<String, SubmissionAnswerDto>>(&row.answers, "submission answers") {
        Ok(answers) => answers,
        Err(error) => {
            tracing::warn!(%error, "review notification skipped: submission answers could not be parsed");
            return Vec::new();
        }
    };
    let fields = load_review_notification_fields(asset_id, row.version).await;
    let Some(recipient) = notifications::respondent_email_from_answers(&fields, &answers) else {
        return Vec::new();
    };
    let context = notifications::ReviewNotificationContext {
        workspace_id,
        page_title: asset.title.clone(),
        slug: asset.slug.clone(),
        receipt_number: row.receipt_number.clone(),
        status: new_status.to_owned(),
        reason: reason.to_owned(),
        fields,
        answers,
    };
    match notifications::notify_review_updated(context).await {
        Ok(()) => vec![ReviewNotificationDto {
            recipient,
            status: "queued".to_owned(),
            reason: None,
        }],
        Err(error) => {
            tracing::warn!(%error, "review notification failed");
            vec![ReviewNotificationDto {
                recipient,
                status: "failed".to_owned(),
                reason: Some("enqueue_failed".to_owned()),
            }]
        }
    }
}

#[derive(db::FromRow)]
struct PublishedFieldsRow {
    fields_snapshot: String,
}

async fn load_review_notification_fields(asset_id: Uuid, version: i32) -> Vec<FieldDto> {
    let mut snapshot: Option<String> = match db::query!(
        "SELECT fields_snapshot::text AS fields_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND version = {version}
         LIMIT 1"
    )
    .select_one_as::<PublishedFieldsRow>()
    .await
    {
        Ok(row) => row.map(|row| row.fields_snapshot),
        Err(error) => {
            tracing::warn!(%error, "submitted page version could not be loaded for review notification");
            None
        }
    };
    if snapshot.is_none() {
        snapshot = match db::query!(
            "SELECT fields_snapshot::text AS fields_snapshot
             FROM asset_published_versions
             WHERE asset_id = {asset_id} AND status = 'active'
             ORDER BY published_at DESC, id DESC
             LIMIT 1"
        )
        .select_one_as::<PublishedFieldsRow>()
        .await
        {
            Ok(row) => row.map(|row| row.fields_snapshot),
            Err(error) => {
                tracing::warn!(%error, "active published page could not be loaded for review notification");
                None
            }
        };
    }

    let Some(snapshot) = snapshot else {
        return Vec::new();
    };
    match serde_json::from_str::<Vec<FieldDto>>(&snapshot) {
        Ok(fields) => fields,
        Err(error) => {
            tracing::warn!(%error, "published page fields could not be parsed for review notification");
            Vec::new()
        }
    }
}

pub async fn review_submission_by_id(
    auth: &AuthUser,
    submission_id: Uuid,
    input: impl Into<ReviewActionInput>,
) -> Result<SubmissionDto, AppError> {
    ensure_responses_permission(auth)?;
    let input = input.into();
    let workspace_id = auth.workspace_id;
    let asset_id: Option<Uuid> =
        db::query!("SELECT asset_id FROM submissions WHERE id = {submission_id} AND workspace_id = {workspace_id}")
            .select_one_as::<Uuid>()
            .await?;
    let asset_id = asset_id.ok_or(AppError::SubmissionNotFound)?;
    review_submission(auth, asset_id, submission_id, input).await
}

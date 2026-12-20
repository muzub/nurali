use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::hash;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_RESPONSES};
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
use crate::dto::shared_reports::{
    FieldMetricDto, ProjectedRecordDto, ReportGrantDto, SharedReportDto, SharedReportMetaDto,
    SharedReportMetaSettingsDto,
};
use crate::services::pages::{self, StoredPageSettings, StoredSharedReportSettings};
use crate::services::{audit, job_center, reports};
use crate::support::AppError;

const GRANT_DEFAULT_TTL_MINUTES: i64 = 15;
const GRANT_MAX_TTL_MINUTES: i64 = 1440;
const PASSWORD_ATTEMPTS_PER_MINUTE: u32 = 10;

struct PublishedReportContext {
    asset_id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    title: String,
    description: String,
    slug: String,
    fields: Vec<FieldDto>,
    settings: StoredPageSettings,
}

pub struct UnlockOutcome {
    pub grant: Option<String>,
    pub report: SharedReportDto,
}

pub struct PublicExportFile {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
    pub file_name: String,
}

#[derive(db::FromRow)]
struct PublishedReportRow {
    asset_id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    title: String,
    description: String,
    slug: String,
    fields_snapshot: String,
    settings_snapshot: String,
}

#[derive(db::FromRow)]
struct SubmissionProjectionRow {
    id: Uuid,
    version: i32,
    status: String,
    receipt_number: String,
    answers: String,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct ValidatedGrantRow {
    workspace_id: Uuid,
    project_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    expires_at: Timestamp,
    revoked_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct IdentitySubmissionRow {
    id: Uuid,
    status: String,
    answers: String,
    anonymized_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct GrantAssetRow {
    project_id: Option<Uuid>,
    asset_type: String,
    status: String,
}

#[derive(db::FromRow)]
struct GrantAssetProjectRow {
    project_id: Option<Uuid>,
}

async fn load_published_report(slug: &str) -> Result<Option<PublishedReportContext>, AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Err(AppError::InvalidSlug);
    }
    let row: Option<PublishedReportRow> = db::query!(
        "SELECT v.asset_id, a.workspace_id, a.project_id, v.title, v.description, v.slug,
                v.fields_snapshot::text AS fields_snapshot,
                v.settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND a.deleted_at IS NULL AND a.type = 'page'
           AND a.status = 'Published'
         ORDER BY v.published_at DESC, v.id DESC
         LIMIT 1"
    )
    .select_one_as::<PublishedReportRow>()
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut fields = serde_json::from_str::<Vec<FieldDto>>(&row.fields_snapshot)
        .map_err(|error| AppError::Internal(format!("invalid report fields snapshot: {error}")))?;
    let settings = serde_json::from_str::<StoredPageSettings>(&row.settings_snapshot)
        .map_err(|error| AppError::Internal(format!("invalid report settings snapshot: {error}")))?;
    append_html_report_fields(&mut fields, &settings);
    Ok(Some(PublishedReportContext {
        asset_id: row.asset_id,
        workspace_id: row.workspace_id,
        project_id: row.project_id,
        title: row.title,
        description: row.description,
        slug: row.slug,
        fields,
        settings,
    }))
}

async fn check_password_rate_limit(client_ip: &str) -> Result<(), AppError> {
    let key = format!("report-password:{}", client_ip.trim());
    match rate_limit::attempt(&key, Limit::per_minute(PASSWORD_ATTEMPTS_PER_MINUTE)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => {
            tracing::warn!(%error, "shared report password rate limiter unavailable");
            Err(AppError::ServiceUnavailable)
        }
    }
}

fn schedule_allows(settings: &StoredSharedReportSettings, now: Timestamp) -> Result<(), AppError> {
    let start = settings
        .start_at
        .as_deref()
        .and_then(|raw| raw.trim().parse::<Timestamp>().ok());
    let end = settings
        .end_at
        .as_deref()
        .and_then(|raw| raw.trim().parse::<Timestamp>().ok());
    if let Some(start) = start
        && now < start
    {
        return Err(AppError::ScheduleRestricted);
    }
    if let Some(end) = end
        && now > end
    {
        return Err(AppError::ScheduleRestricted);
    }
    Ok(())
}

async fn verify_report_password(
    password: Option<&str>,
    settings: &StoredSharedReportSettings,
    required_error: AppError,
) -> Result<(), AppError> {
    if !settings.protected {
        return Ok(());
    }
    let Some(password) = password.filter(|value| !value.trim().is_empty()) else {
        return Err(required_error);
    };
    let Some(stored_hash) = settings
        .password_hash
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    else {
        return Err(required_error);
    };
    if !hash::check(&pages::shared_report_password_input(password), stored_hash).await {
        return Err(AppError::ReportInvalidPassword);
    }
    Ok(())
}

fn sensitive_or_pin_ids(fields: &[FieldDto]) -> HashSet<String> {
    fields
        .iter()
        .filter(|field| field.sensitive || field.field_type.eq_ignore_ascii_case("pin"))
        .map(|field| field.id.clone())
        .collect()
}

fn field_is_public_reportable(field: &FieldDto) -> bool {
    let field_type = field.field_type.trim().to_ascii_lowercase();
    !field.sensitive && field_type != "pin" && !matches!(field_type.as_str(), "heading" | "markdown" | "break")
}

fn allowed_report_fields(ctx: &PublishedReportContext) -> Vec<FieldDto> {
    let visible = &ctx.settings.shared_report.visible_fields;
    if visible.is_empty() {
        return ctx
            .fields
            .iter()
            .filter(|field| field_is_public_reportable(field))
            .cloned()
            .collect();
    }
    let by_id: HashMap<&str, &FieldDto> = ctx.fields.iter().map(|field| (field.id.as_str(), field)).collect();
    let mut seen = HashSet::new();
    let mut allowed = Vec::new();
    for id in visible {
        if !seen.insert(id.as_str()) {
            continue;
        }
        let Some(field) = by_id.get(id.as_str()) else {
            continue;
        };
        if field_is_public_reportable(field) {
            allowed.push((*field).clone());
        }
    }
    allowed
}

fn submission_status_allowed(status: &str, approval_enabled: bool) -> bool {
    let normalized = status.trim().to_ascii_lowercase();
    if normalized == "rejected" {
        return false;
    }
    if approval_enabled {
        matches!(normalized.as_str(), "pending" | "approved")
    } else {
        true
    }
}

fn append_html_report_fields(fields: &mut Vec<FieldDto>, settings: &StoredPageSettings) {
    if settings
        .html_source
        .as_deref()
        .is_none_or(|source| source.trim().is_empty())
    {
        return;
    }
    let existing: HashSet<String> = fields.iter().map(|field| field.id.clone()).collect();
    for field in pages::html_fields_as_page_fields(&settings.html_fields) {
        if !existing.contains(&field.id) {
            fields.push(field);
        }
    }
}

async fn load_historical_redacted_ids(
    asset_id: Uuid,
    version: i32,
    cache: &mut HashMap<i32, HashSet<String>>,
) -> Result<HashSet<String>, AppError> {
    if let Some(cached) = cache.get(&version) {
        return Ok(cached.clone());
    }
    #[derive(db::FromRow)]
    struct SnapshotRow {
        fields_snapshot: String,
        settings_snapshot: String,
    }
    let snapshot: Option<SnapshotRow> = db::query!(
        "SELECT fields_snapshot::text AS fields_snapshot, settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND version = {version}
         LIMIT 1"
    )
    .select_one_as::<SnapshotRow>()
    .await?;
    let ids = match snapshot {
        Some(row) => {
            let mut fields = serde_json::from_str::<Vec<FieldDto>>(&row.fields_snapshot)
                .map_err(|error| AppError::Internal(format!("invalid report version fields snapshot: {error}")))?;
            if let Ok(settings) = serde_json::from_str::<StoredPageSettings>(&row.settings_snapshot) {
                append_html_report_fields(&mut fields, &settings);
            }
            sensitive_or_pin_ids(&fields)
        }
        None => HashSet::new(),
    };
    cache.insert(version, ids.clone());
    Ok(ids)
}

fn stringify_answer_value(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => {
            if text.is_empty() {
                None
            } else {
                Some(text.clone())
            }
        }
        Value::Bool(flag) => Some(if *flag { "Ya".to_owned() } else { "Tidak".to_owned() }),
        Value::Number(number) => Some(number.to_string()),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().filter_map(stringify_answer_value).collect();
            if parts.is_empty() { None } else { Some(parts.join(", ")) }
        }
        Value::Object(_) => Some(value.to_string()),
    }
}

fn parse_finite_number(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

struct FieldMetricBuilder {
    field: FieldDto,
    total_answers: i64,
    option_counts: Option<BTreeMap<String, i64>>,
    numeric_sum: f64,
    numeric_count: i64,
}

impl FieldMetricBuilder {
    fn new(field: &FieldDto) -> Self {
        let field_type = field.field_type.trim().to_ascii_lowercase();
        let option_counts = if matches!(field_type.as_str(), "dropdown" | "choice" | "checkboxes") {
            Some(BTreeMap::new())
        } else {
            None
        };
        Self {
            field: field.clone(),
            total_answers: 0,
            option_counts,
            numeric_sum: 0.0,
            numeric_count: 0,
        }
    }

    fn record(&mut self, raw: &Value, text: &str) {
        self.total_answers += 1;
        let field_type = self.field.field_type.trim().to_ascii_lowercase();
        match field_type.as_str() {
            "dropdown" | "choice" => {
                if let Some(counts) = self.option_counts.as_mut() {
                    *counts.entry(text.to_owned()).or_insert(0) += 1;
                }
            }
            "checkboxes" => {
                if let Some(counts) = self.option_counts.as_mut() {
                    match raw {
                        Value::Array(items) => {
                            for item in items {
                                if let Some(value) = stringify_answer_value(item) {
                                    *counts.entry(value).or_insert(0) += 1;
                                }
                            }
                        }
                        Value::String(text) => {
                            for part in text.split(',').map(str::trim).filter(|part| !part.is_empty()) {
                                *counts.entry(part.to_owned()).or_insert(0) += 1;
                            }
                        }
                        _ => {
                            *counts.entry(text.to_owned()).or_insert(0) += 1;
                        }
                    }
                }
            }
            "rating" | "number" => {
                if let Some(number) = parse_finite_number(raw) {
                    self.numeric_sum += number;
                    self.numeric_count += 1;
                }
            }
            _ => {}
        }
    }

    fn finish(self) -> FieldMetricDto {
        let field_type = self.field.field_type.trim().to_ascii_lowercase();
        let rating_average = if matches!(field_type.as_str(), "rating" | "number") && self.numeric_count > 0 {
            Some((10.0 * self.numeric_sum / self.numeric_count as f64).round() / 10.0)
        } else {
            None
        };
        FieldMetricDto {
            field_id: self.field.id,
            label: self.field.label,
            field_type: self.field.field_type,
            total_answers: self.total_answers,
            option_counts: self.option_counts,
            rating_average,
        }
    }
}

async fn build_report(
    ctx: &PublishedReportContext,
    scope_submission: Option<Uuid>,
) -> Result<SharedReportDto, AppError> {
    let shared_settings = &ctx.settings.shared_report;
    let allowed_fields = allowed_report_fields(ctx);
    let current_redacted = sensitive_or_pin_ids(&ctx.fields);
    let asset_id = ctx.asset_id;
    let workspace_id = ctx.workspace_id;
    let rows: Vec<SubmissionProjectionRow> = db::query!(
        "SELECT id, version, status, receipt_number, answers::text AS answers, created_at
         FROM submissions
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<SubmissionProjectionRow>()
    .await?;

    let mut metric_builders: Vec<FieldMetricBuilder> = allowed_fields.iter().map(FieldMetricBuilder::new).collect();
    let metric_index: HashMap<&str, usize> = allowed_fields
        .iter()
        .enumerate()
        .map(|(index, field)| (field.id.as_str(), index))
        .collect();
    let mut historical_cache: HashMap<i32, HashSet<String>> = HashMap::new();
    let mut records = Vec::new();
    for row in rows {
        if let Some(scope) = scope_submission
            && row.id != scope
        {
            continue;
        }
        if !submission_status_allowed(&row.status, ctx.settings.approval) {
            continue;
        }
        let answers: BTreeMap<String, SubmissionAnswerDto> = serde_json::from_str(&row.answers)
            .map_err(|error| AppError::Internal(format!("invalid submission answers: {error}")))?;
        let historical = load_historical_redacted_ids(asset_id, row.version, &mut historical_cache).await?;
        let mut projected = BTreeMap::new();
        for field in &allowed_fields {
            let Some(answer) = answers.get(&field.id) else {
                continue;
            };
            if answer.pin_protected || answer.sensitive {
                continue;
            }
            if historical.contains(&field.id) || current_redacted.contains(&field.id) {
                continue;
            }
            let Some(text) = stringify_answer_value(&answer.value) else {
                continue;
            };
            if let Some(&index) = metric_index.get(field.id.as_str()) {
                metric_builders[index].record(&answer.value, &text);
            }
            projected.insert(field.id.clone(), Value::String(text));
        }
        let id_text = row.id.to_string();
        records.push(ProjectedRecordDto {
            id: id_text.chars().take(8).collect(),
            receipt: row.receipt_number,
            submitted_at: row.created_at,
            answers: projected,
        });
    }

    let mut metrics = BTreeMap::new();
    for builder in metric_builders {
        let metric = builder.finish();
        metrics.insert(metric.field_id.clone(), metric);
    }
    let total_submissions = i64::try_from(records.len()).unwrap_or(i64::MAX);
    Ok(SharedReportDto {
        asset_id: ctx.asset_id,
        title: ctx.title.clone(),
        description: ctx.description.clone(),
        slug: ctx.slug.clone(),
        total_submissions,
        metrics,
        records,
        settings: pages::shared_report_dto(shared_settings),
    })
}

fn generate_grant_token() -> Result<String, AppError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| AppError::Internal(format!("random source unavailable: {error}")))?;
    Ok(job_center::base64_url_encode(&bytes))
}

fn hash_grant_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

async fn issue_grant_row(
    workspace_id: Uuid,
    project_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    ttl_minutes: i64,
    created_by: Option<Uuid>,
) -> Result<(String, ReportGrantDto), AppError> {
    let token = generate_grant_token()?;
    let token_hash = hash_grant_token(&token);
    let grant_id = laravel::str::uuid7();
    let now = laravel::now();
    let created_at = now.timestamp();
    let expires_at = now.plus(ttl_minutes.minutes()).timestamp();
    db::query!(
        "INSERT INTO report_grants
         (id, workspace_id, project_id, asset_id, submission_id, token_hash, expires_at, created_by, created_at)
         VALUES ({grant_id}, {workspace_id}, {project_id}, {asset_id}, {submission_id}, {token_hash}, {expires_at},
                 {created_by}, {created_at})"
    )
    .insert()
    .await?;
    let grant = ReportGrantDto {
        id: grant_id,
        workspace_id,
        project_id,
        asset_id,
        submission_id,
        expires_at,
        revoked_at: None,
        created_at,
    };
    Ok((token, grant))
}

async fn validate_grant(
    token: &str,
    ctx: &PublishedReportContext,
    now: Timestamp,
) -> Result<ValidatedGrantRow, AppError> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(AppError::GrantInvalid);
    }
    let token_hash = hash_grant_token(trimmed);
    let row: Option<ValidatedGrantRow> = db::query!(
        "SELECT workspace_id, project_id, asset_id, submission_id, expires_at, revoked_at
         FROM report_grants
         WHERE token_hash = {token_hash}"
    )
    .select_one_as::<ValidatedGrantRow>()
    .await?;
    let Some(row) = row else {
        return Err(AppError::GrantInvalid);
    };
    let Some(project_id) = ctx.project_id.filter(|project_id| *project_id != Uuid::nil()) else {
        return Err(AppError::GrantInvalid);
    };
    if row.workspace_id != ctx.workspace_id || row.project_id != project_id || row.asset_id != ctx.asset_id {
        return Err(AppError::GrantInvalid);
    }
    if row.revoked_at.is_some() {
        return Err(AppError::GrantInvalid);
    }
    if row.expires_at <= now {
        return Err(AppError::GrantInvalid);
    }
    let submission_id = row.submission_id;
    let asset_id = ctx.asset_id;
    let workspace_id = ctx.workspace_id;
    let found: Option<Uuid> = db::query!(
        "SELECT id FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND project_id = {project_id}"
    )
    .select_one_as::<Uuid>()
    .await?;
    if found.is_none() {
        return Err(AppError::GrantInvalid);
    }
    Ok(row)
}

fn normalize_identity_token(raw: &str) -> String {
    raw.trim().to_lowercase()
}

fn is_identity_field(field: &FieldDto) -> bool {
    let normalize = |value: &str| {
        value
            .trim()
            .to_lowercase()
            .chars()
            .map(|character| {
                if character == '_' || character == '-' {
                    ' '
                } else {
                    character
                }
            })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let label = normalize(&field.label);
    let id = normalize(&field.id);
    let compact_id = id.replace(' ', "");
    label.contains("employee id")
        || label.contains("student id")
        || id.contains("employee id")
        || id.contains("student id")
        || compact_id.contains("employeeid")
        || compact_id.contains("studentid")
}

async fn find_identity_submission(ctx: &PublishedReportContext, normalized_identity: &str) -> Result<Uuid, AppError> {
    let identity_fields: Vec<&FieldDto> = ctx.fields.iter().filter(|field| is_identity_field(field)).collect();
    if identity_fields.is_empty() {
        return Err(AppError::InvalidReportIdentity);
    }
    let asset_id = ctx.asset_id;
    let workspace_id = ctx.workspace_id;
    let rows: Vec<IdentitySubmissionRow> = db::query!(
        "SELECT id, status, answers::text AS answers, anonymized_at
         FROM submissions
         WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<IdentitySubmissionRow>()
    .await?;
    let mut matches = Vec::new();
    for row in rows {
        if row.anonymized_at.is_some() || row.status.trim().eq_ignore_ascii_case("rejected") {
            continue;
        }
        let answers: BTreeMap<String, SubmissionAnswerDto> = serde_json::from_str(&row.answers)
            .map_err(|error| AppError::Internal(format!("invalid submission answers: {error}")))?;
        let mut found = None;
        for field in &identity_fields {
            let Some(answer) = answers.get(&field.id) else {
                continue;
            };
            let value = match &answer.value {
                Value::String(text) => normalize_identity_token(text),
                Value::Number(number) => number.to_string(),
                _ => String::new(),
            };
            if !value.is_empty() {
                found = Some(value);
                break;
            }
        }
        if found.as_deref() == Some(normalized_identity) {
            matches.push(row.id);
        }
    }
    if matches.len() == 1 {
        Ok(matches[0])
    } else {
        Err(AppError::InvalidReportIdentity)
    }
}

pub async fn public_meta(slug: &str) -> Result<SharedReportMetaDto, AppError> {
    let ctx = load_published_report(slug).await?.ok_or(AppError::ReportDisabled)?;
    let shared = &ctx.settings.shared_report;
    if !shared.enabled {
        return Err(AppError::ReportDisabled);
    }
    Ok(SharedReportMetaDto {
        asset_id: ctx.asset_id,
        title: ctx.title,
        description: ctx.description,
        slug: ctx.slug,
        settings: SharedReportMetaSettingsDto {
            enabled: shared.enabled,
            id_scoped: shared.id_scoped,
            protected: shared.protected,
            start_at: shared.start_at.clone(),
            end_at: shared.end_at.clone(),
            visible_fields: shared.visible_fields.clone(),
            allow_export: shared.allow_export,
        },
    })
}

async fn authorize_report_access(
    ctx: &PublishedReportContext,
    password: Option<&str>,
    grant: Option<&str>,
    now: Timestamp,
    password_error: AppError,
) -> Result<Option<Uuid>, AppError> {
    let shared = &ctx.settings.shared_report;
    schedule_allows(shared, now)?;
    verify_report_password(password, shared, password_error).await?;
    let grant_token = grant.map(str::trim).filter(|value| !value.is_empty());
    if shared.id_scoped {
        let Some(token) = grant_token else {
            return Err(AppError::GrantRequired);
        };
        let row = validate_grant(token, ctx, now).await?;
        Ok(Some(row.submission_id))
    } else {
        if let Some(token) = grant_token {
            let _ = validate_grant(token, ctx, now).await?;
        }
        Ok(None)
    }
}

pub async fn public_report(
    slug: &str,
    password: Option<&str>,
    grant: Option<&str>,
    client_ip: &str,
) -> Result<SharedReportDto, AppError> {
    let ctx = load_published_report(slug).await?.ok_or(AppError::ReportNotEnabled)?;
    if !ctx.settings.shared_report.enabled {
        return Err(AppError::ReportNotEnabled);
    }
    if password.is_some_and(|value| !value.trim().is_empty()) {
        check_password_rate_limit(client_ip).await?;
    }
    let now = laravel::now().timestamp();
    let scope = authorize_report_access(&ctx, password, grant, now, AppError::PasswordRequired).await?;
    build_report(&ctx, scope).await
}

pub async fn unlock_report(
    slug: &str,
    password: &str,
    grant: Option<&str>,
    identity: Option<&str>,
    client_ip: &str,
) -> Result<UnlockOutcome, AppError> {
    let ctx = load_published_report(slug).await?.ok_or(AppError::ReportNotEnabled)?;
    if !ctx.settings.shared_report.enabled {
        return Err(AppError::ReportNotEnabled);
    }
    check_password_rate_limit(client_ip).await?;
    let now = laravel::now().timestamp();
    schedule_allows(&ctx.settings.shared_report, now)?;
    let password_value = Some(password).filter(|value| !value.trim().is_empty());
    verify_report_password(
        password_value,
        &ctx.settings.shared_report,
        AppError::UnlockPasswordRequired,
    )
    .await?;

    let grant_token = grant.map(str::trim).filter(|value| !value.is_empty());
    let shared = &ctx.settings.shared_report;
    if identity.is_some() && grant_token.is_none() && shared.protected && shared.id_scoped {
        let normalized = normalize_identity_token(identity.unwrap_or_default());
        if normalized.is_empty() {
            return Err(AppError::InvalidReportIdentity);
        }
        let submission_id = find_identity_submission(&ctx, &normalized).await?;
        let Some(project_id) = ctx.project_id.filter(|project_id| *project_id != Uuid::nil()) else {
            return Err(AppError::InvalidReportIdentity);
        };
        let (token, _) = issue_grant_row(
            ctx.workspace_id,
            project_id,
            ctx.asset_id,
            submission_id,
            GRANT_DEFAULT_TTL_MINUTES,
            None,
        )
        .await?;
        let report = build_report(&ctx, Some(submission_id)).await?;
        return Ok(UnlockOutcome {
            grant: Some(token),
            report,
        });
    }

    let scope = if shared.id_scoped {
        let Some(token) = grant_token else {
            return Err(AppError::GrantRequired);
        };
        let row = validate_grant(token, &ctx, now).await?;
        Some(row.submission_id)
    } else {
        if let Some(token) = grant_token {
            let _ = validate_grant(token, &ctx, now).await?;
        }
        None
    };
    let report = build_report(&ctx, scope).await?;
    Ok(UnlockOutcome { grant: None, report })
}

pub async fn create_grant(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id_raw: Option<&str>,
    expires_in_minutes: Option<i64>,
) -> Result<(String, ReportGrantDto), AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let asset: Option<GrantAssetRow> = db::query!(
        "SELECT project_id, type AS asset_type, status
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<GrantAssetRow>()
    .await?;
    let Some(asset) = asset else {
        return Err(AppError::AssetNotFound);
    };
    if let Some(project_id) = asset.project_id.filter(|project_id| *project_id != Uuid::nil())
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    if asset.asset_type != "page" || asset.status != "Published" {
        return Err(AppError::ReportNotPublished);
    }
    let project_id = asset
        .project_id
        .filter(|project_id| *project_id != Uuid::nil())
        .ok_or(AppError::ReportNotPublished)?;
    let settings_snapshot: Option<String> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND status = 'active'
         ORDER BY published_at DESC, id DESC
         LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(settings_snapshot) = settings_snapshot else {
        return Err(AppError::ReportNotPublished);
    };
    let settings: StoredPageSettings =
        serde_json::from_str(&settings_snapshot).map_err(|_| AppError::ReportNotPublished)?;
    if !settings.shared_report.enabled || !settings.shared_report.id_scoped {
        return Err(AppError::ReportNotPublished);
    }

    let raw_submission_id = submission_id_raw
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::InvalidBodyMessage("submissionId is required".to_owned()))?;
    let submission_id = Uuid::parse_str(raw_submission_id)
        .map_err(|_| AppError::InvalidBodyMessage("submissionId is required".to_owned()))?;
    if submission_id == Uuid::nil() {
        return Err(AppError::InvalidBodyMessage("submissionId is required".to_owned()));
    }
    let eligible: Option<Uuid> = db::query!(
        "SELECT id FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND project_id = {project_id} AND anonymized_at IS NULL"
    )
    .select_one_as::<Uuid>()
    .await?;
    if eligible.is_none() {
        return Err(AppError::SubmissionNotEligible);
    }
    let ttl_minutes = match expires_in_minutes {
        Some(minutes) if minutes > 0 => minutes.min(GRANT_MAX_TTL_MINUTES),
        _ => GRANT_DEFAULT_TTL_MINUTES,
    };
    let (token, grant) = issue_grant_row(
        workspace_id,
        project_id,
        asset_id,
        submission_id,
        ttl_minutes,
        Some(auth.id),
    )
    .await?;
    if let Err(error) = audit::record_for(
        auth,
        "report_grant_created",
        "report_grant",
        &grant.id.to_string(),
        json!({
            "asset_id": asset_id,
            "submission_id": submission_id,
            "expires_at": grant.expires_at,
        }),
    )
    .await
    {
        tracing::warn!(%error, "report grant creation audit event failed");
    }
    Ok((token, grant))
}

pub async fn revoke_grant(auth: &AuthUser, asset_id: Uuid, grant_id: Uuid) -> Result<(), AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let asset: Option<GrantAssetProjectRow> = db::query!(
        "SELECT project_id
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<GrantAssetProjectRow>()
    .await?;
    let Some(asset) = asset else {
        return Err(AppError::AssetNotFound);
    };
    if let Some(project_id) = asset.project_id.filter(|project_id| *project_id != Uuid::nil())
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    let existing: Option<Uuid> = db::query!(
        "SELECT id FROM report_grants
         WHERE id = {grant_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
    )
    .select_one_as::<Uuid>()
    .await?;
    if existing.is_none() {
        return Err(AppError::ReportGrantNotFound);
    }
    let now = laravel::now().timestamp();
    db::query!(
        "UPDATE report_grants
         SET revoked_at = COALESCE(revoked_at, {now})
         WHERE id = {grant_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
    )
    .update()
    .await?;
    if let Err(error) = audit::record_for(
        auth,
        "report_grant_revoked",
        "report_grant",
        &grant_id.to_string(),
        json!({ "asset_id": asset_id }),
    )
    .await
    {
        tracing::warn!(%error, "report grant revoke audit event failed");
    }
    Ok(())
}

fn parse_export_date_bound(raw: Option<&str>) -> Result<Option<Timestamp>, AppError> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    trimmed
        .parse::<Timestamp>()
        .map(Some)
        .map_err(|_| AppError::InvalidDate)
}

pub async fn export_public_report(
    slug: &str,
    password: Option<&str>,
    grant: Option<&str>,
    format: &str,
    date_from: Option<&str>,
    date_to: Option<&str>,
    client_ip: &str,
) -> Result<PublicExportFile, AppError> {
    let ctx = load_published_report(slug).await?.ok_or(AppError::ReportDisabled)?;
    let shared = &ctx.settings.shared_report;
    if !shared.enabled {
        return Err(AppError::ReportDisabled);
    }
    if password.is_some_and(|value| !value.trim().is_empty()) {
        check_password_rate_limit(client_ip).await?;
    }
    let date_from = parse_export_date_bound(date_from)?;
    let date_to = parse_export_date_bound(date_to)?;
    if let (Some(from), Some(to)) = (date_from, date_to)
        && from > to
    {
        return Err(AppError::InvalidDate);
    }
    let now = laravel::now().timestamp();
    let scope = authorize_report_access(&ctx, password, grant, now, AppError::ExportPasswordRequired).await?;
    if !shared.allow_export {
        return Err(AppError::ExportDisabled);
    }
    let format = format.trim().to_ascii_lowercase();
    if !matches!(format.as_str(), "csv" | "xlsx" | "pdf") {
        return Err(AppError::UnsupportedFormat);
    }
    let report = build_report(&ctx, scope).await?;
    let columns: Vec<(String, String)> = if !shared.visible_fields.is_empty() {
        shared
            .visible_fields
            .iter()
            .filter_map(|id| report.metrics.get(id).map(|metric| (id.clone(), metric.label.clone())))
            .collect()
    } else {
        report
            .metrics
            .iter()
            .map(|(id, metric)| (id.clone(), metric.label.clone()))
            .collect()
    };
    let mut headers = vec![
        "Receipt Number".to_owned(),
        "Submission Date".to_owned(),
        "Status".to_owned(),
    ];
    headers.extend(columns.iter().map(|(_, label)| label.clone()));
    let generated_at = laravel::now().timestamp();
    let mut rows = Vec::new();
    for record in &report.records {
        if let Some(from) = date_from
            && record.submitted_at < from
        {
            continue;
        }
        if let Some(to) = date_to
            && record.submitted_at > to
        {
            continue;
        }
        let mut values = Vec::with_capacity(columns.len());
        for (id, _) in &columns {
            let value = record
                .answers
                .get(id)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            values.push(value);
        }
        rows.push(reports::ExportRenderRow {
            receipt_number: record.receipt.clone(),
            created_at: record.submitted_at,
            status: "approved".to_owned(),
            values,
        });
    }
    let slug_lower = ctx.slug.to_ascii_lowercase();
    let (bytes, content_type, extension) = match format.as_str() {
        "csv" => (reports::build_csv(&headers, &rows), "text/csv; charset=utf-8", "csv"),
        "xlsx" => {
            let context = reports::XlsxContext {
                page_title: &ctx.title,
                asset_id: ctx.asset_id,
                format: "xlsx",
                row_count: rows.len(),
                status_filter: "",
                date_from: date_from.map(|value| value.to_string()).unwrap_or_default(),
                date_to: date_to.map(|value| value.to_string()).unwrap_or_default(),
                include_sensitive: false,
                generated_at,
            };
            (
                reports::build_xlsx(&headers, &rows, &context),
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                "xlsx",
            )
        }
        _ => {
            let pdf_fields: Vec<FieldDto> = columns
                .iter()
                .enumerate()
                .map(|(index, (_, label))| FieldDto {
                    id: format!("column_{index}"),
                    field_type: "short".to_owned(),
                    label: label.clone(),
                    ..FieldDto::default()
                })
                .collect();
            (
                reports::build_pdf(&ctx.title, &pdf_fields, &rows, generated_at),
                "application/pdf",
                "pdf",
            )
        }
    };
    Ok(PublicExportFile {
        bytes,
        content_type,
        file_name: format!("{slug_lower}-shared-report.{extension}"),
    })
}

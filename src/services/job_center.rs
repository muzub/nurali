use std::cmp::Ordering;

use laravel::db::{self, col};
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::auth::{AuthUser, PERM_CREATE, PERM_EXPORT, PERM_SENSITIVE, PERM_SETTINGS, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::job_center::{JobActionRequest, JobDto, JobFiltersDto, JobListQuery, JobPageDto, OperationsQuery};
use crate::jobs::{ProcessExportJob, SendOutboxEmailJob};
use crate::services::audit;
use crate::support::AppError;

pub const KIND_SUITE: &str = "suite";
pub const KIND_EMAIL: &str = "email";
pub const KIND_EXPORT: &str = "export";
pub const DEFAULT_PAGE_LIMIT: i64 = 25;
pub const MAX_PAGE_LIMIT: i64 = 50;

const MAX_CURSOR_BYTES: usize = 512;
const ACTION_CANCEL: &str = "cancel";
const ACTION_RETRY: &str = "retry";
const ACTION_RATE_LIMIT_PER_MINUTE: u32 = 30;
const EXPORT_FAILED_MESSAGE: &str = "Failed to export submissions";
const EXPORT_CODE_FAILED: &str = "EXPORT_FAILED";
const EMAIL_CODE_FAILED: &str = "DELIVERY_FAILED";
const EMAIL_CODE_UNKNOWN: &str = "DELIVERY_UNKNOWN";
const RESOURCE_TYPE_ASSET: &str = "asset";
const RESOURCE_TYPE_EMAIL: &str = "email";
const STATUS_DELIVERY_UNKNOWN: &str = "delivery_unknown";
const AUDIT_TARGET_TYPE: &str = "operation_job";
const BASE64_URL_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const VALID_STATUS_FILTERS: &[&str] = &[
    "queued",
    "running",
    "retry_wait",
    "needs_attention",
    "cancel_requested",
    "cancelled",
    "succeeded",
    "pending",
    "processing",
    "sent",
    "failed",
    "delivery_unknown",
    "completed",
];

#[derive(db::FromRow)]
struct ExportViewRow {
    id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    requester_id: Uuid,
    status: String,
    include_sensitive: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
    asset_active: bool,
    project_ok: bool,
}

#[derive(db::FromRow)]
struct EmailJobRow {
    id: Uuid,
    status: String,
    attempts: i32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Debug, Serialize, Deserialize)]
struct JobCursor {
    at: Timestamp,
    kind: String,
    id: Uuid,
}

struct ParsedListQuery {
    kind: Option<String>,
    status: Option<String>,
    project_id: Option<Uuid>,
    from: Option<Timestamp>,
    until: Option<Timestamp>,
    cursor: Option<JobCursor>,
    limit: i64,
}

fn invalid_input() -> AppError {
    AppError::InvalidInput("Invalid input.".to_owned())
}

pub fn parse_job_id(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw.trim()).map_err(|_| invalid_input())
}

fn valid_kind(raw: &str) -> Result<&'static str, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "suite" => Ok(KIND_SUITE),
        "email" => Ok(KIND_EMAIL),
        "export" => Ok(KIND_EXPORT),
        _ => Err(invalid_input()),
    }
}

fn is_admin(auth: &AuthUser) -> bool {
    matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN)
}

fn ensure_monitor_access(auth: &AuthUser) -> Result<(), AppError> {
    if auth.has_permission(PERM_CREATE) || auth.has_permission(PERM_EXPORT) || auth.has_permission(PERM_SETTINGS) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn clean_opt(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim).filter(|value| !value.is_empty())
}

pub(crate) fn base64_url_encode(input: &[u8]) -> String {
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = u32::from(chunk[0]);
        let second = u32::from(*chunk.get(1).unwrap_or(&0));
        let third = u32::from(*chunk.get(2).unwrap_or(&0));
        let combined = (first << 16) | (second << 8) | third;
        output.push(BASE64_URL_ALPHABET[((combined >> 18) & 63) as usize] as char);
        output.push(BASE64_URL_ALPHABET[((combined >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            output.push(BASE64_URL_ALPHABET[((combined >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            output.push(BASE64_URL_ALPHABET[(combined & 63) as usize] as char);
        }
    }
    output
}

pub(crate) fn base64_url_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.len() % 4 == 1 {
        return None;
    }
    let mut output = Vec::with_capacity(bytes.len() / 4 * 3 + 2);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in bytes {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        } as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push(((buffer >> bits) & 0xFF) as u8);
        }
    }
    if bits > 0 && (buffer & ((1 << bits) - 1)) != 0 {
        return None;
    }
    Some(output)
}

fn encode_cursor(at: Timestamp, kind: &str, id: Uuid) -> String {
    let cursor = JobCursor {
        at,
        kind: kind.to_owned(),
        id,
    };
    match serde_json::to_vec(&cursor) {
        Ok(bytes) => base64_url_encode(&bytes),
        Err(error) => {
            tracing::error!(%error, "job cursor could not be serialized");
            String::new()
        }
    }
}

fn decode_cursor(raw: Option<&str>) -> Result<Option<JobCursor>, AppError> {
    let Some(raw) = clean_opt(raw) else {
        return Ok(None);
    };
    if raw.len() > MAX_CURSOR_BYTES {
        return Err(invalid_input());
    }
    let bytes = base64_url_decode(raw).ok_or_else(invalid_input)?;
    let cursor: JobCursor = serde_json::from_slice(&bytes).map_err(|_| invalid_input())?;
    if !matches!(cursor.kind.as_str(), "suite" | "email" | "export") {
        return Err(invalid_input());
    }
    if cursor.at <= Timestamp::UNIX_EPOCH || cursor.id == Uuid::nil() {
        return Err(invalid_input());
    }
    Ok(Some(cursor))
}

fn parse_filter_timestamp(raw: Option<&str>) -> Result<Option<Timestamp>, AppError> {
    match clean_opt(raw) {
        Some(raw) => raw.parse::<Timestamp>().map(Some).map_err(|_| invalid_input()),
        None => Ok(None),
    }
}

fn parse_limit(raw: Option<&str>) -> Result<i64, AppError> {
    match clean_opt(raw) {
        None => Ok(DEFAULT_PAGE_LIMIT),
        Some(raw) => match raw.parse::<i64>() {
            Ok(limit) if (1..=MAX_PAGE_LIMIT).contains(&limit) => Ok(limit),
            _ => Err(invalid_input()),
        },
    }
}

fn parse_list_query(query: &JobListQuery) -> Result<ParsedListQuery, AppError> {
    let kind = match clean_opt(query.kind.as_deref()) {
        Some(raw) => {
            let normalized = raw.to_ascii_lowercase();
            if !matches!(normalized.as_str(), "suite" | "email" | "export") {
                return Err(invalid_input());
            }
            Some(normalized)
        }
        None => None,
    };
    let status = match clean_opt(query.status.as_deref()) {
        Some(raw) => {
            let normalized = raw.to_ascii_lowercase();
            if !VALID_STATUS_FILTERS.contains(&normalized.as_str()) {
                return Err(invalid_input());
            }
            Some(normalized)
        }
        None => None,
    };
    let project_id = match clean_opt(query.project_id.as_deref()) {
        Some(raw) => {
            let parsed = Uuid::parse_str(raw).map_err(|_| invalid_input())?;
            if parsed == Uuid::nil() { None } else { Some(parsed) }
        }
        None => None,
    };
    let from = parse_filter_timestamp(query.from.as_deref())?;
    let until = parse_filter_timestamp(query.until.as_deref())?;
    if let (Some(from), Some(until)) = (&from, &until)
        && from > until
    {
        return Err(invalid_input());
    }
    let limit = parse_limit(query.limit.as_deref())?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    Ok(ParsedListQuery {
        kind,
        status,
        project_id,
        from,
        until,
        cursor,
        limit,
    })
}

pub fn filters_from_query(query: &OperationsQuery) -> JobFiltersDto {
    let clean = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    JobFiltersDto {
        kind: clean(&query.kind),
        status: clean(&query.status),
        project_id: clean(&query.project_id),
        from: clean(&query.from),
        until: clean(&query.until),
        limit: parse_limit(query.limit.as_deref()).unwrap_or(DEFAULT_PAGE_LIMIT),
    }
}

fn export_filter_status(status: &str) -> Option<&'static str> {
    match status {
        "queued" => Some("queued"),
        "processing" | "running" => Some("processing"),
        "completed" | "succeeded" => Some("completed"),
        "failed" => Some("failed"),
        "cancelled" => Some("cancelled"),
        _ => None,
    }
}

fn email_filter_status(status: &str) -> Option<&'static str> {
    match status {
        "pending" | "queued" | "processing" | "running" => Some("pending"),
        "sent" | "succeeded" => Some("sent"),
        "failed" => Some("failed"),
        "cancelled" => Some("cancelled"),
        "delivery_unknown" => Some("delivery_unknown"),
        _ => None,
    }
}

fn effective_project_id(project_id: Option<Uuid>) -> Option<Uuid> {
    project_id.filter(|project_id| *project_id != Uuid::nil())
}

fn export_can_view(auth: &AuthUser, row: &ExportViewRow) -> bool {
    if !auth.has_permission(PERM_EXPORT) || !row.asset_active || !row.project_ok {
        return false;
    }
    if auth.has_all_projects() {
        return true;
    }
    let project_id = effective_project_id(row.project_id);
    row.requester_id == auth.id && project_id.is_none_or(|project_id| auth.can_access_project(project_id))
}

fn export_can_act(auth: &AuthUser, row: &ExportViewRow) -> bool {
    let project_id = effective_project_id(row.project_id);
    row.asset_active
        && row.project_ok
        && row.requester_id == auth.id
        && auth.has_permission(PERM_EXPORT)
        && (!row.include_sensitive || auth.has_permission(PERM_SENSITIVE))
        && project_id.is_none_or(|project_id| auth.can_access_project(project_id))
}

fn export_actions(auth: &AuthUser, row: &ExportViewRow) -> Vec<String> {
    if !export_can_act(auth, row) {
        return Vec::new();
    }
    match row.status.as_str() {
        "queued" | "processing" => vec![ACTION_CANCEL.to_owned()],
        "failed" => vec![ACTION_RETRY.to_owned()],
        _ => Vec::new(),
    }
}

fn export_job_dto(auth: &AuthUser, row: &ExportViewRow) -> JobDto {
    let steps_done = i32::from(matches!(row.status.as_str(), "completed" | "failed" | "cancelled"));
    JobDto {
        kind: KIND_EXPORT.to_owned(),
        id: row.id,
        status: row.status.clone(),
        created_at: row.created_at,
        updated_at: row.updated_at,
        project_id: effective_project_id(row.project_id),
        resource_id: Some(row.asset_id),
        resource_type: RESOURCE_TYPE_ASSET.to_owned(),
        attempts: 1,
        code: (row.status == "failed").then(|| EXPORT_CODE_FAILED.to_owned()),
        steps_done,
        steps_total: 1,
        actions: export_actions(auth, row),
        request_id: None,
    }
}

fn email_actions(auth: &AuthUser, status: &str) -> Vec<String> {
    if !is_admin(auth) {
        return Vec::new();
    }
    match status {
        "pending" => vec![ACTION_CANCEL.to_owned()],
        "failed" => vec![ACTION_RETRY.to_owned()],
        STATUS_DELIVERY_UNKNOWN => vec![ACTION_CANCEL.to_owned(), ACTION_RETRY.to_owned()],
        _ => Vec::new(),
    }
}

fn email_job_dto(auth: &AuthUser, row: &EmailJobRow) -> JobDto {
    let code = match row.status.as_str() {
        "failed" => Some(EMAIL_CODE_FAILED.to_owned()),
        STATUS_DELIVERY_UNKNOWN => Some(EMAIL_CODE_UNKNOWN.to_owned()),
        _ => None,
    };
    let steps_done = i32::from(matches!(row.status.as_str(), "sent" | "failed" | "cancelled"));
    JobDto {
        kind: KIND_EMAIL.to_owned(),
        id: row.id,
        status: row.status.clone(),
        created_at: row.created_at,
        updated_at: row.updated_at,
        project_id: None,
        resource_id: None,
        resource_type: RESOURCE_TYPE_EMAIL.to_owned(),
        attempts: row.attempts,
        code,
        steps_done,
        steps_total: 1,
        actions: email_actions(auth, &row.status),
        request_id: None,
    }
}

fn export_query() -> db::Builder {
    db::table("export_jobs as j")
        .left_join("assets as a", col("a.id").eq(col("j.asset_id")))
        .left_join("projects as p", db::raw!("p.id = COALESCE(j.project_id, a.project_id)"))
        .select((
            "j.id",
            "j.asset_id",
            "j.requester_id",
            "j.status",
            "j.include_sensitive",
            "j.created_at",
            "j.updated_at",
            db::raw!("COALESCE(j.project_id, a.project_id)").alias("project_id"),
            db::raw!("(a.id IS NOT NULL AND a.deleted_at IS NULL AND a.type = 'page')").alias("asset_active"),
            db::raw!("(COALESCE(j.project_id, a.project_id) IS NULL OR (p.id IS NOT NULL AND p.is_archived = false))")
                .alias("project_ok"),
        ))
}

async fn fetch_export_view(workspace_id: Uuid, job_id: Uuid) -> laravel::Result<Option<ExportViewRow>> {
    export_query()
        .filter(col("j.id").eq(job_id) & col("j.workspace_id").eq(workspace_id))
        .first::<ExportViewRow>()
        .await
}

async fn fetch_export_list(
    auth: &AuthUser,
    parsed: &ParsedListQuery,
    fetch_limit: u64,
) -> Result<Vec<ExportViewRow>, AppError> {
    let workspace_id = auth.workspace_id;
    let mut query = export_query()
        .filter(col("j.workspace_id").eq(workspace_id))
        .filter(col("a.id").is_not_null())
        .filter(col("a.deleted_at").is_null())
        .filter(col("a.type").eq("page"))
        .filter(db::raw!(
            "(COALESCE(j.project_id, a.project_id) IS NULL OR (p.id IS NOT NULL AND p.is_archived = false))"
        ));
    if !auth.has_all_projects() {
        query = query.filter(col("j.requester_id").eq(auth.id)).filter(
            db::expr(db::raw!("COALESCE(j.project_id, a.project_id)")).is_null()
                | db::expr(db::raw!("COALESCE(j.project_id, a.project_id)")).is_in(&auth.assigned_project_ids),
        );
    }
    if let Some(status) = parsed.status.as_deref() {
        let Some(raw_status) = export_filter_status(status) else {
            return Ok(Vec::new());
        };
        query = query.filter(col("j.status").eq(raw_status));
    }
    if let Some(project_id) = parsed.project_id {
        query = query.filter(db::expr(db::raw!("COALESCE(j.project_id, a.project_id)")).eq(project_id));
    }
    if let Some(from) = parsed.from {
        query = query.filter(col("j.created_at").ge(from));
    }
    if let Some(until) = parsed.until {
        query = query.filter(col("j.created_at").le(until));
    }
    if let Some(cursor) = &parsed.cursor {
        query = query.filter(match KIND_EXPORT.cmp(cursor.kind.as_str()) {
            Ordering::Less => col("j.created_at").le(cursor.at),
            Ordering::Equal => {
                col("j.created_at").lt(cursor.at) | (col("j.created_at").eq(cursor.at) & col("j.id").lt(cursor.id))
            }
            Ordering::Greater => col("j.created_at").lt(cursor.at),
        });
    }
    let rows = query
        .order_by(col("j.created_at").desc())
        .order_by(col("j.id").desc())
        .limit(fetch_limit)
        .get::<ExportViewRow>()
        .await?;
    Ok(rows)
}

async fn fetch_email_row(workspace_id: Uuid, outbox_id: Uuid) -> laravel::Result<Option<EmailJobRow>> {
    db::table("email_outbox")
        .select(["id", "status", "attempts", "created_at", "updated_at"])
        .filter(col("id").eq(outbox_id) & col("workspace_id").eq(workspace_id))
        .first::<EmailJobRow>()
        .await
}

async fn fetch_email_list(
    workspace_id: Uuid,
    parsed: &ParsedListQuery,
    fetch_limit: u64,
) -> Result<Vec<EmailJobRow>, AppError> {
    let mut query = db::table("email_outbox")
        .select(["id", "status", "attempts", "created_at", "updated_at"])
        .filter(col("workspace_id").eq(workspace_id));
    if let Some(status) = parsed.status.as_deref() {
        let Some(raw_status) = email_filter_status(status) else {
            return Ok(Vec::new());
        };
        query = query.filter(col("status").eq(raw_status));
    }
    if let Some(from) = parsed.from {
        query = query.filter(col("created_at").ge(from));
    }
    if let Some(until) = parsed.until {
        query = query.filter(col("created_at").le(until));
    }
    if let Some(cursor) = &parsed.cursor {
        query = query.filter(match KIND_EMAIL.cmp(cursor.kind.as_str()) {
            Ordering::Less => col("created_at").le(cursor.at),
            Ordering::Equal => {
                col("created_at").lt(cursor.at) | (col("created_at").eq(cursor.at) & col("id").lt(cursor.id))
            }
            Ordering::Greater => col("created_at").lt(cursor.at),
        });
    }
    let rows = query
        .order_by(col("created_at").desc())
        .order_by(col("id").desc())
        .limit(fetch_limit)
        .get::<EmailJobRow>()
        .await?;
    Ok(rows)
}

fn item_below_cursor(item: &JobDto, cursor: &JobCursor) -> bool {
    (item.created_at, item.kind.as_str(), item.id) < (cursor.at, cursor.kind.as_str(), cursor.id)
}

pub async fn list(auth: &AuthUser, query: JobListQuery) -> Result<JobPageDto, AppError> {
    ensure_monitor_access(auth)?;
    let parsed = parse_list_query(&query)?;
    let limit = usize::try_from(parsed.limit).unwrap_or(usize::try_from(DEFAULT_PAGE_LIMIT).unwrap_or(25));
    let fetch_limit = u64::try_from(parsed.limit.saturating_add(1)).unwrap_or(51);

    let include_export = parsed.kind.as_deref().is_none_or(|kind| kind == KIND_EXPORT);
    let include_email = parsed.kind.as_deref().is_none_or(|kind| kind == KIND_EMAIL);
    let mut items = Vec::new();
    if include_export && auth.has_permission(PERM_EXPORT) {
        let rows = fetch_export_list(auth, &parsed, fetch_limit).await?;
        for row in rows {
            if export_can_view(auth, &row) {
                items.push(export_job_dto(auth, &row));
            }
        }
    }
    if include_email && is_admin(auth) && parsed.project_id.is_none() {
        let rows = fetch_email_list(auth.workspace_id, &parsed, fetch_limit).await?;
        for row in rows {
            items.push(email_job_dto(auth, &row));
        }
    }

    if let Some(cursor) = &parsed.cursor {
        items.retain(|item| item_below_cursor(item, cursor));
    }
    items.sort_by(|left, right| {
        (right.created_at, right.kind.as_str(), right.id).cmp(&(left.created_at, left.kind.as_str(), left.id))
    });

    let has_more = items.len() > limit;
    let next_cursor = if has_more {
        let boundary = &items[limit - 1];
        let cursor = encode_cursor(boundary.created_at, &boundary.kind, boundary.id);
        (!cursor.is_empty()).then_some(cursor)
    } else {
        None
    };
    if has_more {
        items.truncate(limit);
    }
    Ok(JobPageDto {
        items,
        next_cursor,
        sheets_jobs_available: false,
    })
}

pub async fn get(auth: &AuthUser, kind_raw: &str, job_id: Uuid) -> Result<JobDto, AppError> {
    let kind = valid_kind(kind_raw)?;
    ensure_monitor_access(auth)?;
    match kind {
        KIND_SUITE => Err(AppError::JobNotFound),
        KIND_EXPORT => {
            if !auth.has_permission(PERM_EXPORT) {
                return Err(AppError::JobNotFound);
            }
            let row = fetch_export_view(auth.workspace_id, job_id)
                .await?
                .ok_or(AppError::JobNotFound)?;
            if !export_can_view(auth, &row) {
                return Err(AppError::JobNotFound);
            }
            Ok(export_job_dto(auth, &row))
        }
        KIND_EMAIL => {
            if !is_admin(auth) {
                return Err(AppError::JobNotFound);
            }
            let row = fetch_email_row(auth.workspace_id, job_id)
                .await?
                .ok_or(AppError::JobNotFound)?;
            Ok(email_job_dto(auth, &row))
        }
        _ => Err(AppError::JobNotFound),
    }
}

async fn enforce_action_rate_limit(auth: &AuthUser) -> Result<(), AppError> {
    let key = format!("operation-jobs:action:{}", auth.id);
    match rate_limit::attempt(&key, Limit::per_minute(ACTION_RATE_LIMIT_PER_MINUTE)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) | Err(_) => Err(AppError::RateLimited),
    }
}

fn require_expected_updated_at(request: &JobActionRequest) -> Result<Timestamp, AppError> {
    match request.expected_updated_at {
        Some(expected) if expected > Timestamp::UNIX_EPOCH => Ok(expected),
        _ => Err(invalid_input()),
    }
}

fn export_state_supports(action: &str, status: &str) -> bool {
    match action {
        ACTION_CANCEL => matches!(status, "queued" | "processing"),
        ACTION_RETRY => status == "failed",
        _ => false,
    }
}

fn email_state_supports(action: &str, status: &str) -> bool {
    match action {
        ACTION_CANCEL => matches!(status, "pending" | STATUS_DELIVERY_UNKNOWN),
        ACTION_RETRY => matches!(status, "failed" | STATUS_DELIVERY_UNKNOWN),
        _ => false,
    }
}

async fn record_job_audit(auth: &AuthUser, action: &str, kind: &str, job_id: Uuid) {
    if let Err(error) = audit::record_for(
        auth,
        action,
        AUDIT_TARGET_TYPE,
        &job_id.to_string(),
        json!({ "kind": kind, "job_id": job_id }),
    )
    .await
    {
        tracing::warn!(%error, "job center audit record failed");
    }
}

async fn mark_export_retry_dispatch_failed(job_id: Uuid) {
    let message = EXPORT_FAILED_MESSAGE;
    if let Err(error) = db::query!(
        "UPDATE export_jobs
         SET status = 'failed', error_message = {message}, storage_path = '', file_size = 0, row_count = 0,
             updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
         WHERE id = {job_id} AND status IN ('queued', 'processing')"
    )
    .update()
    .await
    {
        tracing::warn!(%error, "failed export retry could not be marked failed");
    }
}

pub async fn change(
    auth: &AuthUser,
    kind_raw: &str,
    job_id: Uuid,
    action_raw: &str,
    request: JobActionRequest,
) -> Result<JobDto, AppError> {
    let kind = valid_kind(kind_raw)?;
    ensure_monitor_access(auth)?;
    enforce_action_rate_limit(auth).await?;
    let action = action_raw.trim().to_ascii_lowercase();
    match kind {
        KIND_EXPORT => change_export(auth, job_id, &action, request).await,
        KIND_EMAIL => change_email(auth, job_id, &action, request).await,
        _ => Err(AppError::JobNotFound),
    }
}

async fn change_export(
    auth: &AuthUser,
    job_id: Uuid,
    action: &str,
    request: JobActionRequest,
) -> Result<JobDto, AppError> {
    let workspace_id = auth.workspace_id;
    let row = fetch_export_view(workspace_id, job_id)
        .await?
        .ok_or(AppError::JobNotFound)?;
    if !export_can_view(auth, &row) {
        return Err(AppError::JobNotFound);
    }
    let actions = export_actions(auth, &row);
    if !actions.iter().any(|candidate| candidate == action) {
        return Err(AppError::Forbidden);
    }
    let expected = require_expected_updated_at(&request)?;

    db::transaction(async |_| {
        let locked: Option<Uuid> =
            db::query!("SELECT id FROM export_jobs WHERE id = {job_id} AND workspace_id = {workspace_id} FOR UPDATE")
                .select_one_as::<Uuid>()
                .await?;
        if locked.is_none() {
            return Ok(Err(AppError::JobNotFound));
        }
        let Some(current) = fetch_export_view(workspace_id, job_id).await? else {
            return Ok(Err(AppError::JobNotFound));
        };
        if !export_can_view(auth, &current) {
            return Ok(Err(AppError::JobNotFound));
        }
        if !export_can_act(auth, &current) {
            return Ok(Err(AppError::Forbidden));
        }
        if current.updated_at != expected {
            return Ok(Err(AppError::JobConflict));
        }
        if !export_state_supports(action, &current.status) {
            return Ok(Err(AppError::JobConflict));
        }
        let current_status = current.status.clone();
        let affected = if action == ACTION_CANCEL {
            db::query!(
                "UPDATE export_jobs
                 SET status = 'cancelled',
                     updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
                 WHERE id = {job_id} AND workspace_id = {workspace_id}
                   AND status = {current_status} AND updated_at = {expected}"
            )
            .update()
            .await?
        } else if action == ACTION_RETRY {
            let expires_at = laravel::now().plus(24.hours()).timestamp();
            db::query!(
                "UPDATE export_jobs
                 SET status = 'queued', error_message = '', expires_at = {expires_at},
                     updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
                 WHERE id = {job_id} AND workspace_id = {workspace_id}
                   AND status = {current_status} AND updated_at = {expected}"
            )
            .update()
            .await?
        } else {
            0
        };
        if affected != 1 {
            return Ok(Err(AppError::JobConflict));
        }
        Ok(Ok(()))
    })
    .await??;

    let audit_action = if action == ACTION_CANCEL {
        "job_cancelled"
    } else {
        "job_retried"
    };
    record_job_audit(auth, audit_action, KIND_EXPORT, job_id).await;

    if action == ACTION_RETRY
        && let Err(error) = (ProcessExportJob { job_id }).dispatch().await
    {
        mark_export_retry_dispatch_failed(job_id).await;
        return Err(AppError::from(error));
    }

    let refreshed = fetch_export_view(workspace_id, job_id)
        .await?
        .ok_or(AppError::JobNotFound)?;
    if !export_can_view(auth, &refreshed) {
        return Err(AppError::JobNotFound);
    }
    Ok(export_job_dto(auth, &refreshed))
}

async fn change_email(
    auth: &AuthUser,
    outbox_id: Uuid,
    action: &str,
    request: JobActionRequest,
) -> Result<JobDto, AppError> {
    let workspace_id = auth.workspace_id;
    if !is_admin(auth) {
        return Err(AppError::JobNotFound);
    }
    let row = fetch_email_row(workspace_id, outbox_id)
        .await?
        .ok_or(AppError::JobNotFound)?;
    let actions = email_actions(auth, &row.status);
    if !actions.iter().any(|candidate| candidate == action) {
        return Err(AppError::Forbidden);
    }
    let expected = require_expected_updated_at(&request)?;
    let confirm_duplicate = request.confirm_duplicate_delivery.unwrap_or(false);

    db::transaction(async |_| {
        let locked: Option<EmailJobRow> = db::query!(
            "SELECT id, status, attempts, created_at, updated_at
             FROM email_outbox
             WHERE id = {outbox_id} AND workspace_id = {workspace_id}
             FOR UPDATE"
        )
        .select_one_as::<EmailJobRow>()
        .await?;
        let Some(current) = locked else {
            return Ok(Err(AppError::JobNotFound));
        };
        if current.updated_at != expected {
            return Ok(Err(AppError::JobConflict));
        }
        if !email_state_supports(action, &current.status) {
            return Ok(Err(AppError::JobConflict));
        }
        if action == ACTION_RETRY && current.status == STATUS_DELIVERY_UNKNOWN && !confirm_duplicate {
            return Ok(Err(AppError::DuplicateDeliveryRisk));
        }
        let current_status = current.status.clone();
        let affected = if action == ACTION_CANCEL {
            db::query!(
                "UPDATE email_outbox
                 SET status = 'cancelled',
                     updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
                 WHERE id = {outbox_id} AND workspace_id = {workspace_id}
                   AND status = {current_status} AND updated_at = {expected}"
            )
            .update()
            .await?
        } else if action == ACTION_RETRY {
            db::query!(
                "UPDATE email_outbox
                 SET status = 'pending', attempts = 0, last_error = NULL, sent_at = NULL,
                     updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
                 WHERE id = {outbox_id} AND workspace_id = {workspace_id}
                   AND status = {current_status} AND updated_at = {expected}"
            )
            .update()
            .await?
        } else {
            0
        };
        if affected != 1 {
            return Ok(Err(AppError::JobConflict));
        }
        Ok(Ok(()))
    })
    .await??;

    let audit_action = if action == ACTION_CANCEL {
        "job_cancelled"
    } else {
        "job_retried"
    };
    record_job_audit(auth, audit_action, KIND_EMAIL, outbox_id).await;

    if action == ACTION_RETRY
        && let Err(error) = (SendOutboxEmailJob { outbox_id }).dispatch().await
    {
        let raw_error = error.to_string();
        let trimmed = raw_error.trim();
        let last_error: String = if trimmed.is_empty() {
            "Email delivery failed".to_owned()
        } else {
            trimmed.chars().take(500).collect()
        };
        if let Err(update_error) = db::query!(
            "UPDATE email_outbox
             SET status = 'failed', last_error = {last_error},
                 updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
             WHERE id = {outbox_id} AND status = 'pending'"
        )
        .update()
        .await
        {
            tracing::warn!(%update_error, "failed email retry could not be marked failed");
        }
        return Err(AppError::from(error));
    }

    let refreshed = fetch_email_row(workspace_id, outbox_id)
        .await?
        .ok_or(AppError::JobNotFound)?;
    Ok(email_job_dto(auth, &refreshed))
}

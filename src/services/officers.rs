use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan, civil};
use serde_json::json;

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::officers::{
    BulkReassignRequest, BulkReassignResultDto, ClaimResultDto, EligibleAssigneesDto, OfficerKpiDto, OfficersKpiQuery,
    OfficersKpiReportDto, ReviewAssigneeDto, ReviewNotificationDto,
};
use crate::dto::pages::PageOfficerDto;
use crate::services::pages::StoredPageSettings;
use crate::services::{audit, message_templates, notifications, ticket_sla, workspace_settings};
use crate::support::AppError;

const MAX_REASSIGN_IDS: usize = 200;
const MAX_REASON_BYTES: usize = 2000;
const MAX_BROADCAST_RECIPIENTS: usize = 50;
const PURPOSE_REASSIGNMENT_SUMMARY: &str = "reassignment_summary";
const BUSINESS_TIMEZONE: &str = "Asia/Jakarta";

fn weekday_names() -> [&'static str; 7] {
    [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ]
}

/// Returns the business-local weekday, previous weekday, hour, minute in WIB (Asia/Jakarta).
pub fn business_local_time(now: Timestamp) -> (String, String, u32, u32) {
    let names = weekday_names();
    let Ok(local) = now.in_tz(BUSINESS_TIMEZONE) else {
        return (names[0].to_owned(), names[6].to_owned(), 0, 0);
    };
    let index = usize::try_from(local.weekday().to_monday_zero_offset()).unwrap_or(0) % names.len();
    let previous = (index + names.len() - 1) % names.len();
    let hour = u32::try_from(local.hour()).unwrap_or(0);
    let minute = u32::try_from(local.minute()).unwrap_or(0);
    (names[index].to_owned(), names[previous].to_owned(), hour, minute)
}

pub fn parse_officer_time(raw: &str) -> Option<(u32, u32)> {
    let bytes = raw.trim().as_bytes();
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

pub fn officer_day_matches(days: &[String], weekday_lower: &str) -> bool {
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

/// Evaluates whether a shift is on duty at the given business-local time.
/// Overnight shifts use the starting weekday for both the evening and post-midnight segments.
pub fn shift_on_duty(
    days: &[String],
    start_time: &str,
    end_time: &str,
    weekday_lower: &str,
    previous_weekday_lower: &str,
    minute_of_day: i64,
) -> bool {
    let (Some((start_h, start_m)), Some((end_h, end_m))) =
        (parse_officer_time(start_time), parse_officer_time(end_time))
    else {
        return officer_day_matches(days, weekday_lower);
    };
    let start = i64::from(start_h) * 60 + i64::from(start_m);
    let end = i64::from(end_h) * 60 + i64::from(end_m);
    let minute_of_day = minute_of_day.clamp(0, 24 * 60 - 1);
    if start == end {
        return false;
    }
    if start < end {
        return officer_day_matches(days, weekday_lower) && minute_of_day >= start && minute_of_day <= end;
    }
    if minute_of_day >= start {
        officer_day_matches(days, weekday_lower)
    } else if minute_of_day <= end {
        officer_day_matches(days, previous_weekday_lower)
    } else {
        false
    }
}

pub fn officer_on_duty_at(officer: &PageOfficerDto, now: Timestamp) -> bool {
    if !officer.active {
        return false;
    }
    let (weekday, previous, hour, minute) = business_local_time(now);
    let minute_of_day = i64::from(hour) * 60 + i64::from(minute);
    shift_on_duty(
        &officer.days,
        &officer.start_time,
        &officer.end_time,
        &weekday,
        &previous,
        minute_of_day,
    )
}

/// Selects page-roster broadcast/claim recipients. `None` means the workspace-level
/// notification configuration should be used instead (non-broadcast mode or no roster).
pub fn broadcast_recipients(settings: &StoredPageSettings, now: Timestamp) -> Option<Vec<String>> {
    let mode = settings.assignment_mode.trim().to_ascii_lowercase();
    if !matches!(mode.as_str(), "broadcast" | "claim") || settings.officers.is_empty() {
        return None;
    }
    let active: Vec<&PageOfficerDto> = settings.officers.iter().filter(|officer| officer.active).collect();
    let on_duty: Vec<&PageOfficerDto> = active
        .iter()
        .copied()
        .filter(|officer| officer_on_duty_at(officer, now))
        .collect();
    let pool: Vec<&PageOfficerDto> = if mode == "broadcast" {
        on_duty
    } else if on_duty.is_empty() {
        active
    } else {
        on_duty
    };
    let mut recipients = Vec::new();
    let mut seen = HashSet::new();
    for officer in pool {
        let candidate = officer.email.trim().to_lowercase();
        if candidate.is_empty() || !notifications::validate_email(&candidate) || !seen.insert(candidate.clone()) {
            continue;
        }
        recipients.push(candidate);
        if recipients.len() >= MAX_BROADCAST_RECIPIENTS {
            break;
        }
    }
    Some(recipients)
}

fn require_review_access(auth: &AuthUser) -> Result<(), AppError> {
    if auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_APPROVE) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn require_bulk_admin(auth: &AuthUser) -> Result<(), AppError> {
    if !matches!(auth.role_id.as_str(), ROLE_ADMIN | ROLE_SUPER_ADMIN) {
        return Err(AppError::Forbidden);
    }
    require_review_access(auth)
}

#[derive(Debug, Clone)]
struct PageScope {
    asset_id: Uuid,
    project_id: Option<Uuid>,
    settings: StoredPageSettings,
}

#[derive(db::FromRow)]
struct PageAssetScopeRow {
    project_id: Option<Uuid>,
    status: String,
    asset_type: String,
    deleted_at: Option<Timestamp>,
    draft_settings: Option<String>,
}

async fn resolve_page_scope(auth: &AuthUser, asset_id: Uuid) -> Result<PageScope, AppError> {
    if !workspace_settings::is_feature_enabled(auth.workspace_id, "pages")
        .await
        .map_err(|error| {
            tracing::warn!(%error, "pages feature lookup failed for eligible assignees");
            AppError::QueryFailed
        })?
    {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let row: Option<PageAssetScopeRow> = db::query!(
        "SELECT a.project_id, a.status, a.type AS asset_type, a.deleted_at,
                d.settings::text AS draft_settings
         FROM assets a
         LEFT JOIN asset_drafts d ON d.asset_id = a.id
         WHERE a.id = {asset_id} AND a.workspace_id = {workspace_id}"
    )
    .select_one_as::<PageAssetScopeRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "page scope lookup failed for eligible assignees");
        AppError::QueryFailed
    })?;
    let Some(row) = row else {
        return Err(AppError::Forbidden);
    };
    if row.asset_type != "page" || row.deleted_at.is_some() || row.status == "Inactive" {
        return Err(AppError::Forbidden);
    }
    let Some(draft_settings) = row.draft_settings else {
        return Err(AppError::Forbidden);
    };
    let settings = serde_json::from_str::<StoredPageSettings>(&draft_settings).map_err(|error| {
        tracing::warn!(%error, "page settings for eligible assignees are invalid");
        AppError::QueryFailed
    })?;
    if let Some(project_id) = row.project_id {
        let project: Option<(bool,)> =
            db::query!("SELECT is_archived FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as::<(bool,)>()
                .await
                .map_err(|_| AppError::QueryFailed)?;
        let Some((is_archived,)) = project else {
            return Err(AppError::Forbidden);
        };
        if is_archived || !auth.can_access_project(project_id) {
            return Err(AppError::Forbidden);
        }
    }
    Ok(PageScope {
        asset_id,
        project_id: row.project_id,
        settings,
    })
}

async fn load_candidates(workspace_id: Uuid) -> Result<Vec<CandidateRow>, AppError> {
    db::query!(
        "SELECT u.id AS user_id, u.name, u.email, u.phone, m.role_id, r.name AS role_name
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         LEFT JOIN roles r ON r.id = m.role_id
         WHERE m.workspace_id = {workspace_id} AND m.is_active = true AND u.is_active = true
         ORDER BY lower(u.name) ASC, u.id ASC"
    )
    .select_as::<CandidateRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "eligible assignee candidates could not be loaded");
        AppError::QueryFailed
    })
}

#[derive(db::FromRow, Clone)]
struct CandidateRow {
    user_id: Uuid,
    name: String,
    email: String,
    phone: String,
    role_id: String,
    role_name: Option<String>,
}

#[derive(db::FromRow)]
struct RolePermissionRow {
    role_id: String,
    permission: String,
}

async fn load_role_grants() -> Result<HashMap<String, HashSet<String>>, AppError> {
    let rows: Vec<RolePermissionRow> = db::query!(
        "SELECT role_id, permission FROM role_permissions
         WHERE lower(permission) IN ('responses', 'approve')"
    )
    .select_as::<RolePermissionRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "role permissions could not be loaded for eligible assignees");
        AppError::QueryFailed
    })?;
    let mut map: HashMap<String, HashSet<String>> = HashMap::new();
    for row in rows {
        map.entry(row.role_id)
            .or_default()
            .insert(row.permission.to_ascii_lowercase());
    }
    Ok(map)
}

fn candidate_allowed(role_id: &str, grants: &HashMap<String, HashSet<String>>) -> bool {
    if role_id == ROLE_SUPER_ADMIN {
        return true;
    }
    grants
        .get(role_id)
        .is_some_and(|permissions| permissions.contains("responses") && permissions.contains("approve"))
}

fn is_admin_role(role_id: &str) -> bool {
    matches!(role_id, ROLE_ADMIN | ROLE_SUPER_ADMIN)
}

#[derive(db::FromRow)]
struct QueueRow {
    assigned_officer_id: Option<String>,
    count: i64,
}

async fn queue_counts_asset(workspace_id: Uuid, asset_id: Uuid) -> Result<HashMap<String, i64>, AppError> {
    let rows: Vec<QueueRow> = db::query!(
        "SELECT assigned_officer_id, CAST(count(*) AS bigint) AS count
         FROM submissions
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id}
           AND anonymized_at IS NULL AND review_stage NOT IN ('approved', 'rejected')
           AND assigned_officer_id IS NOT NULL
         GROUP BY assigned_officer_id"
    )
    .select_as::<QueueRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "active queue by page could not be loaded");
        AppError::QueryFailed
    })?;
    Ok(queue_map(rows))
}

fn queue_map(rows: Vec<QueueRow>) -> HashMap<String, i64> {
    rows.into_iter()
        .filter_map(|row| {
            row.assigned_officer_id
                .map(|id| (id.trim().to_ascii_lowercase(), row.count))
        })
        .collect()
}

async fn accessible_project_ids(auth: &AuthUser) -> Result<Option<Vec<Uuid>>, AppError> {
    if auth.has_all_projects() {
        return Ok(None);
    }
    let workspace_id = auth.workspace_id;
    let mut project_ids = auth.assigned_project_ids.clone();
    project_ids.sort();
    project_ids.dedup();
    if project_ids.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let rows: Vec<Uuid> = db::query!(
        "SELECT id FROM projects
         WHERE workspace_id = {workspace_id} AND is_archived = false AND id IN ({...project_ids})"
    )
    .select_as::<Uuid>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "accessible projects could not be loaded");
        AppError::QueryFailed
    })?;
    Ok(Some(rows))
}

async fn queue_counts_workspace(auth: &AuthUser) -> Result<HashMap<String, i64>, AppError> {
    let workspace_id = auth.workspace_id;
    let Some(project_ids) = accessible_project_ids(auth).await? else {
        let rows: Vec<QueueRow> = db::query!(
            "SELECT assigned_officer_id, CAST(count(*) AS bigint) AS count
             FROM submissions
             WHERE workspace_id = {workspace_id}
               AND anonymized_at IS NULL AND review_stage NOT IN ('approved', 'rejected')
               AND assigned_officer_id IS NOT NULL
             GROUP BY assigned_officer_id"
        )
        .select_as::<QueueRow>()
        .await
        .map_err(|error| {
            tracing::warn!(%error, "workspace active queue could not be loaded");
            AppError::QueryFailed
        })?;
        return Ok(queue_map(rows));
    };
    if project_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<QueueRow> = db::query!(
        "SELECT assigned_officer_id, CAST(count(*) AS bigint) AS count
         FROM submissions
         WHERE workspace_id = {workspace_id} AND project_id IN ({...project_ids})
           AND anonymized_at IS NULL AND review_stage NOT IN ('approved', 'rejected')
           AND assigned_officer_id IS NOT NULL
         GROUP BY assigned_officer_id"
    )
    .select_as::<QueueRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "scoped workspace active queue could not be loaded");
        AppError::QueryFailed
    })?;
    Ok(queue_map(rows))
}

fn matching_officer<'a>(candidate: &CandidateRow, settings: &'a StoredPageSettings) -> Option<&'a PageOfficerDto> {
    let user_id = candidate.user_id.to_string();
    let email = candidate.email.trim();
    settings.officers.iter().find(|officer| {
        if !officer.active {
            return false;
        }
        if let Some(linked) = officer
            .user_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            return linked.eq_ignore_ascii_case(&user_id);
        }
        !email.is_empty() && officer.email.trim().eq_ignore_ascii_case(email)
    })
}

fn build_assignee_dto(
    candidate: &CandidateRow,
    active_queue: i64,
    settings: Option<&StoredPageSettings>,
    now: Timestamp,
) -> ReviewAssigneeDto {
    let matched = settings.and_then(|settings| matching_officer(candidate, settings));
    let on_duty = matched.is_some_and(|officer| officer_on_duty_at(officer, now));
    let role_label = candidate
        .role_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| candidate.role_id.clone());
    ReviewAssigneeDto {
        user_id: candidate.user_id,
        name: candidate.name.trim().to_owned(),
        email: candidate.email.trim().to_owned(),
        phone: candidate.phone.trim().to_owned(),
        role_label,
        active_queue,
        officer_id: matched.map(|officer| officer.id.clone()),
        on_duty,
    }
}

async fn load_project_members(workspace_id: Uuid, project_id: Uuid) -> Result<HashSet<Uuid>, AppError> {
    let rows: Vec<Uuid> = db::query!(
        "SELECT user_id FROM project_memberships WHERE workspace_id = {workspace_id} AND project_id = {project_id}"
    )
    .select_as::<Uuid>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "project members could not be loaded");
        AppError::QueryFailed
    })?;
    Ok(rows.into_iter().collect())
}

pub async fn list_eligible_assignees(
    auth: &AuthUser,
    asset_id: Option<Uuid>,
) -> Result<EligibleAssigneesDto, AppError> {
    require_review_access(auth)?;
    let page_scope = match asset_id {
        Some(asset_id) => Some(resolve_page_scope(auth, asset_id).await?),
        None => None,
    };
    let workspace_id = auth.workspace_id;
    let candidates = load_candidates(workspace_id).await?;
    let grants = load_role_grants().await?;
    let project_members = match page_scope.as_ref().and_then(|scope| scope.project_id) {
        Some(project_id) => Some(load_project_members(workspace_id, project_id).await?),
        None => None,
    };
    let queues = match page_scope.as_ref() {
        Some(scope) => queue_counts_asset(workspace_id, scope.asset_id).await?,
        None => queue_counts_workspace(auth).await?,
    };
    let now = laravel::now().timestamp();
    let mut assignees = Vec::new();
    for candidate in candidates {
        if !candidate_allowed(&candidate.role_id, &grants) {
            continue;
        }
        if let Some(project_id) = page_scope.as_ref().and_then(|scope| scope.project_id)
            && !is_admin_role(&candidate.role_id)
            && !project_members
                .as_ref()
                .is_some_and(|members| members.contains(&candidate.user_id))
        {
            let _ = project_id;
            continue;
        }
        let candidate_key = candidate.user_id.to_string();
        let key = candidate_key.to_ascii_lowercase();
        let mut active_queue = queues.get(&key).copied().unwrap_or(0);
        if let Some(scope) = page_scope.as_ref() {
            for officer in scope.settings.officers.iter().filter(|officer| officer.active) {
                if officer
                    .user_id
                    .as_deref()
                    .map(str::trim)
                    .is_some_and(|linked| linked.eq_ignore_ascii_case(&candidate_key))
                {
                    active_queue += queues
                        .get(&officer.id.trim().to_ascii_lowercase())
                        .copied()
                        .unwrap_or(0);
                }
            }
        }
        assignees.push(build_assignee_dto(
            &candidate,
            active_queue,
            page_scope.as_ref().map(|scope| &scope.settings),
            now,
        ));
    }
    assignees.sort_by(|left, right| {
        left.active_queue
            .cmp(&right.active_queue)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.user_id.cmp(&right.user_id))
    });
    Ok(EligibleAssigneesDto { assignees })
}

async fn load_target_candidate(workspace_id: Uuid, user_id: Uuid) -> Result<Option<CandidateRow>, AppError> {
    db::query!(
        "SELECT u.id AS user_id, u.name, u.email, u.phone, m.role_id, r.name AS role_name
         FROM users u
         JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} AND m.is_active = true
         LEFT JOIN roles r ON r.id = m.role_id
         WHERE u.id = {user_id} AND u.is_active = true
         LIMIT 1"
    )
    .select_one_as::<CandidateRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "reassignment target could not be loaded");
        AppError::ReassignFailed
    })
}

#[derive(db::FromRow, Clone)]
struct ReassignRow {
    id: Uuid,
    asset_id: Uuid,
    project_id: Uuid,
    review_stage: String,
    review_revision: i64,
    assigned_officer_id: Option<String>,
    assigned_officer_name: Option<String>,
    assigned_officer_email: Option<String>,
    receipt_number: String,
    project_archived: bool,
}

#[derive(Debug, Clone)]
struct ChangedRow {
    id: Uuid,
    asset_id: Uuid,
    receipt_number: String,
    previous_officer_id: Option<String>,
    previous_officer_name: Option<String>,
    previous_officer_email: Option<String>,
    new_stage: String,
    new_revision: i64,
}

struct ReassignOutcome {
    reassigned_count: i64,
    skipped_count: i64,
    changed: Vec<ChangedRow>,
    last_stage: Option<String>,
    last_revision: Option<i64>,
}

async fn load_pending_rows_explicit(workspace_id: Uuid, ids: Vec<Uuid>) -> Result<Vec<ReassignRow>, laravel::Error> {
    db::query!(
        "SELECT s.id, s.asset_id, s.project_id, s.review_stage, s.review_revision,
                s.assigned_officer_id, s.assigned_officer_name, s.assigned_officer_email, s.receipt_number,
                p.is_archived AS project_archived
         FROM submissions s
         JOIN assets a ON a.id = s.asset_id
         JOIN projects p ON p.id = s.project_id
         WHERE s.workspace_id = {workspace_id}
           AND s.id IN ({...ids})
           AND s.anonymized_at IS NULL
           AND s.review_stage NOT IN ('approved', 'rejected')
           AND a.deleted_at IS NULL
         ORDER BY s.id ASC
         FOR UPDATE OF s"
    )
    .select_as::<ReassignRow>()
    .await
}

async fn load_pending_rows_source(
    workspace_id: Uuid,
    from_officer_id: &str,
) -> Result<Vec<ReassignRow>, laravel::Error> {
    db::query!(
        "SELECT s.id, s.asset_id, s.project_id, s.review_stage, s.review_revision,
                s.assigned_officer_id, s.assigned_officer_name, s.assigned_officer_email, s.receipt_number,
                p.is_archived AS project_archived
         FROM submissions s
         JOIN assets a ON a.id = s.asset_id
         JOIN projects p ON p.id = s.project_id
         WHERE s.workspace_id = {workspace_id}
           AND s.assigned_officer_id = {from_officer_id}
           AND s.anonymized_at IS NULL
           AND s.review_stage NOT IN ('approved', 'rejected')
           AND a.deleted_at IS NULL
         ORDER BY s.id ASC
         FOR UPDATE OF s"
    )
    .select_as::<ReassignRow>()
    .await
}

pub(crate) async fn load_actor_name(workspace_id: Uuid, user_id: Uuid) -> String {
    #[derive(db::FromRow)]
    struct NameRow {
        name: String,
    }
    let row: Option<NameRow> = db::query!("SELECT name FROM users WHERE id = {user_id} AND is_active = true")
        .select_one_as::<NameRow>()
        .await
        .ok()
        .flatten();
    let _ = workspace_id;
    row.map(|row| row.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Petugas".to_owned())
}

fn reassignment_chat_body(actor_name: &str, previous_name: Option<&str>, target_name: &str, reason: &str) -> String {
    let target = if target_name.trim().is_empty() {
        "petugas baru"
    } else {
        target_name.trim()
    };
    let mut body = match previous_name.map(str::trim).filter(|value| !value.is_empty()) {
        Some(previous) => format!("Penugasan dialihkan dari {previous} ke {target} oleh {actor_name}."),
        None => format!("Penugasan diberikan kepada {target} oleh {actor_name}."),
    };
    if !reason.is_empty() {
        body.push_str(&format!(" Alasan: {reason}"));
    }
    body
}

async fn load_asset_settings(asset_id: Uuid) -> Option<StoredPageSettings> {
    #[derive(db::FromRow)]
    struct DraftRow {
        settings: String,
    }
    let row = db::query!("SELECT settings::text AS settings FROM asset_drafts WHERE asset_id = {asset_id}")
        .select_one_as::<DraftRow>()
        .await
        .ok()
        .flatten()?;
    serde_json::from_str::<StoredPageSettings>(&row.settings).ok()
}

async fn target_assignee_dto(
    workspace_id: Uuid,
    target: &CandidateRow,
    asset_filter: Option<Uuid>,
    now: Timestamp,
) -> Result<ReviewAssigneeDto, AppError> {
    let target_key = target.user_id.to_string();
    let active_queue: i64 = match asset_filter {
        Some(asset_id) => db::query!(
            "SELECT count(*) FROM submissions
             WHERE workspace_id = {workspace_id} AND asset_id = {asset_id}
               AND assigned_officer_id = {target_key}
               AND anonymized_at IS NULL AND review_stage NOT IN ('approved', 'rejected')"
        )
        .scalar::<i64>()
        .await
        .unwrap_or(Some(0))
        .unwrap_or(0),
        None => db::query!(
            "SELECT count(*) FROM submissions
             WHERE workspace_id = {workspace_id}
               AND assigned_officer_id = {target_key}
               AND anonymized_at IS NULL AND review_stage NOT IN ('approved', 'rejected')"
        )
        .scalar::<i64>()
        .await
        .unwrap_or(Some(0))
        .unwrap_or(0),
    };
    let settings = match asset_filter {
        Some(asset_id) => load_asset_settings(asset_id).await,
        None => None,
    };
    Ok(build_assignee_dto(target, active_queue, settings.as_ref(), now))
}

fn validate_uuid(raw: &str) -> Result<Uuid, AppError> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(AppError::InvalidDelegate);
    }
    let parsed = Uuid::parse_str(value).map_err(|_| AppError::InvalidDelegate)?;
    if parsed.is_nil() {
        return Err(AppError::InvalidDelegate);
    }
    Ok(parsed)
}

async fn enqueue_reassignment_summary(
    workspace_id: Uuid,
    actor_id: Uuid,
    actor_name: &str,
    target: &CandidateRow,
    reason: &str,
    changed: &[ChangedRow],
) -> ReviewNotificationDto {
    let recipient = target.email.trim().to_owned();
    if recipient.is_empty() || !recipient.contains('@') {
        return ReviewNotificationDto {
            recipient,
            status: "skipped".to_owned(),
            reason: Some("missing_email".to_owned()),
        };
    }
    let receipts: Vec<String> = changed
        .iter()
        .take(10)
        .map(|row| format!("#{}", row.receipt_number.trim()))
        .collect();
    let overflow = changed.len().saturating_sub(receipts.len());
    let summary = if overflow > 0 {
        format!("{} (+{} lainnya)", receipts.join(", "), overflow)
    } else {
        receipts.join(", ")
    };
    let first = &changed[0];
    let link = notifications::absolute_app_url(&format!("/responses?page={}&submission={}", first.asset_id, first.id));
    let subject = notifications::sanitize_subject(&format!(
        "Penugasan ulang {} respons kepada {}",
        changed.len(),
        target.name.trim()
    ));
    let body_text = format!(
        "Halo {},\n\n{} menugaskan ulang {} respons kepada Anda.\nAlasan: {}\nReceipt: {}\n\nTinjau respons: {}",
        target.name.trim(),
        actor_name,
        changed.len(),
        if reason.is_empty() { "-" } else { reason },
        summary,
        link
    );
    let input = EnqueueEmailInput {
        recipient: recipient.clone(),
        subject,
        body_html: message_templates::render_email_html(&body_text),
        body_text: Some(body_text),
        purpose: Some(PURPOSE_REASSIGNMENT_SUMMARY.to_owned()),
    };
    match notifications::enqueue_for_workspace(workspace_id, Some(actor_id), input).await {
        Ok(_) => ReviewNotificationDto {
            recipient,
            status: "queued".to_owned(),
            reason: None,
        },
        Err(error) => {
            tracing::warn!(%error, "reassignment summary email could not be enqueued");
            ReviewNotificationDto {
                recipient,
                status: "failed".to_owned(),
                reason: Some(error.to_string()),
            }
        }
    }
}

pub async fn bulk_reassign(auth: &AuthUser, request: BulkReassignRequest) -> Result<BulkReassignResultDto, AppError> {
    require_bulk_admin(auth)?;
    let workspace_id = auth.workspace_id;
    let reason = request.reason.unwrap_or_default().trim().to_owned();
    if reason.len() > MAX_REASON_BYTES {
        return Err(AppError::InvalidReview);
    }
    let from_source = request.from_officer_id.unwrap_or_default().trim().to_owned();
    let raw_ids = request.submission_ids.unwrap_or_default();
    if raw_ids.len() > MAX_REASSIGN_IDS {
        return Err(AppError::InvalidDelegate);
    }
    let mut explicit_set = BTreeSet::new();
    for raw in &raw_ids {
        explicit_set.insert(validate_uuid(raw)?);
    }
    let has_explicit = !explicit_set.is_empty();
    if !has_explicit && from_source.is_empty() {
        return Err(AppError::InvalidDelegate);
    }
    let asset_filter = match request
        .asset_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(validate_uuid(raw)?),
        None => None,
    };
    let target_user_id = validate_uuid(request.to_user_id.as_deref().unwrap_or_default())?;
    let target = load_target_candidate(workspace_id, target_user_id)
        .await?
        .ok_or(AppError::InvalidDelegate)?;
    let grants = load_role_grants().await?;
    if !candidate_allowed(&target.role_id, &grants) {
        return Err(AppError::InvalidDelegate);
    }
    let target_is_admin = is_admin_role(&target.role_id);
    let notify_assignee = request.notify_assignee.unwrap_or(true);
    let post_to_team_chat = request.post_to_team_chat.unwrap_or(true);
    let actor_name = load_actor_name(workspace_id, auth.id).await;
    let target_id_text = target.user_id.to_string();
    let target_name_text = target.name.trim().to_owned();
    let target_email_text = target.email.trim().to_owned();
    let explicit_ids: Vec<Uuid> = explicit_set.into_iter().collect();
    let from_source_for_tx = from_source.clone();
    let reason_for_tx = reason.clone();
    let actor_id = auth.id;
    let actor_role = auth.role_id.clone();

    let outcome: Result<Result<ReassignOutcome, AppError>, laravel::Error> = db::transaction(async |_| {
        let mut rows = if has_explicit {
            load_pending_rows_explicit(workspace_id, explicit_ids.clone()).await?
        } else {
            load_pending_rows_source(workspace_id, &from_source_for_tx).await?
        };
        if let Some(filter) = asset_filter {
            rows.retain(|row| row.asset_id == filter);
        }
        let mut skipped_count = 0i64;
        let mut to_change = Vec::new();
        for row in rows {
            let current_id = row.assigned_officer_id.as_deref().map(str::trim).unwrap_or("");
            let current_email = row.assigned_officer_email.as_deref().map(str::trim).unwrap_or("");
            let same_target = current_id.eq_ignore_ascii_case(&target_id_text)
                || (!current_email.is_empty() && current_email.eq_ignore_ascii_case(&target_email_text));
            if same_target {
                skipped_count += 1;
                continue;
            }
            to_change.push(row);
        }
        if to_change.is_empty() {
            return Ok(Ok(ReassignOutcome {
                reassigned_count: 0,
                skipped_count,
                changed: Vec::new(),
                last_stage: None,
                last_revision: None,
            }));
        }
        let mut project_ids = BTreeSet::new();
        for row in &to_change {
            if row.project_archived {
                return Ok(Err(AppError::InvalidDelegate));
            }
            project_ids.insert(row.project_id);
        }
        if !target_is_admin {
            let project_list: Vec<Uuid> = project_ids.into_iter().collect();
            let allowed: Vec<Uuid> = db::query!(
                "SELECT project_id FROM project_memberships
                 WHERE workspace_id = {workspace_id} AND user_id = {target_user_id}
                   AND project_id IN ({...project_list})"
            )
            .select_as::<Uuid>()
            .await?;
            let allowed_set: BTreeSet<Uuid> = allowed.into_iter().collect();
            if !project_list.iter().all(|project_id| allowed_set.contains(project_id)) {
                return Ok(Err(AppError::InvalidDelegate));
            }
        }
        let now = laravel::now().timestamp();
        let mut changed = Vec::new();
        let mut last_stage = None;
        let mut last_revision = None;
        for row in to_change {
            let new_stage = if row.review_stage.trim().is_empty() || row.review_stage.trim() == "received" {
                "in_review".to_owned()
            } else {
                row.review_stage.clone()
            };
            let row_id = row.id;
            let new_revision = db::query!(
                "UPDATE submissions
                 SET assigned_officer_id = {target_id_text}, assigned_officer_name = {target_name_text},
                     assigned_officer_email = {target_email_text}, assigned_at = {now},
                     review_stage = {new_stage}, review_revision = review_revision + 1, updated_at = {now}
                 WHERE id = {row_id} AND workspace_id = {workspace_id}
                 RETURNING review_revision"
            )
            .update_returning_as::<i64>()
            .await?
            .unwrap_or(row.review_revision + 1);
            if post_to_team_chat {
                let message_id = laravel::str::uuid7();
                let previous_name = row
                    .assigned_officer_name
                    .as_deref()
                    .or(row.assigned_officer_email.as_deref());
                let body = reassignment_chat_body(&actor_name, previous_name, &target_name_text, &reason_for_tx);
                let mentions_json = json!([{ "user_id": target_id_text, "name": target_name_text }]);
                let metadata_json = json!({
                    "type": "reassignment",
                    "from_officer_id": row.assigned_officer_id,
                    "to_user_id": target_id_text,
                    "reason": reason_for_tx,
                });
                let asset_id = row.asset_id;
                db::query!(
                    "INSERT INTO submission_discussion_messages
                     (id, workspace_id, asset_id, submission_id, author_user_id, author_name, role_label,
                      kind, body, mentions, metadata, client_action_id, created_at)
                     VALUES ({message_id}, {workspace_id}, {asset_id}, {row_id}, {actor_id}, {actor_name},
                             {actor_role}, 'reassignment', {body}, {mentions_json}, {metadata_json}, NULL, {now})"
                )
                .insert()
                .await?;
            }
            last_stage = Some(new_stage.clone());
            last_revision = Some(new_revision);
            changed.push(ChangedRow {
                id: row.id,
                asset_id: row.asset_id,
                receipt_number: row.receipt_number,
                previous_officer_id: row.assigned_officer_id,
                previous_officer_name: row.assigned_officer_name,
                previous_officer_email: row.assigned_officer_email,
                new_stage,
                new_revision,
            });
        }
        Ok(Ok(ReassignOutcome {
            reassigned_count: i64::try_from(changed.len()).unwrap_or(i64::MAX),
            skipped_count,
            changed,
            last_stage,
            last_revision,
        }))
    })
    .await;
    let outcome = outcome.map_err(|error| {
        tracing::error!(%error, "bulk reassignment transaction failed");
        AppError::ReassignFailed
    })??;

    for row in &outcome.changed {
        let _ = audit::record_for(
            auth,
            "submission_reassigned",
            "submission",
            &row.id.to_string(),
            json!({
                "asset_id": row.asset_id.to_string(),
                "from_officer_id": row.previous_officer_id,
                "from_officer_name": row.previous_officer_name,
                "from_officer_email": row.previous_officer_email,
                "to_user_id": target.user_id.to_string(),
                "to_user_name": target.name.trim(),
                "bulk": true,
                "reason": reason,
                "stage": row.new_stage,
                "revision": row.new_revision,
            }),
        )
        .await;
    }

    let notifications = if outcome.reassigned_count > 0 && notify_assignee {
        if target.user_id == auth.id {
            Some(vec![ReviewNotificationDto {
                recipient: target.email.trim().to_owned(),
                status: "skipped".to_owned(),
                reason: Some("self_assignment".to_owned()),
            }])
        } else {
            Some(vec![
                enqueue_reassignment_summary(workspace_id, auth.id, &actor_name, &target, &reason, &outcome.changed)
                    .await,
            ])
        }
    } else {
        None
    };

    let now = laravel::now().timestamp();
    let target_dto = target_assignee_dto(workspace_id, &target, asset_filter, now).await?;
    Ok(BulkReassignResultDto {
        reassigned_count: outcome.reassigned_count,
        skipped_count: outcome.skipped_count,
        target: target_dto,
        stage: outcome.last_stage,
        revision: outcome.last_revision,
        notifications,
    })
}

const KPI_DEFAULT_DAYS: i64 = 90;

pub fn round_one(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

pub fn is_recorded_decision(key: &str, retired_category: Option<&str>) -> bool {
    let key = key.trim().to_ascii_lowercase();
    if matches!(key.as_str(), "approved" | "rejected") {
        return true;
    }
    if key == "pending" {
        return false;
    }
    retired_category
        .is_some_and(|category| matches!(category.trim().to_ascii_lowercase().as_str(), "approved" | "rejected"))
}

pub fn retired_status_category(key: &str) -> Option<&'static str> {
    match key.trim().to_ascii_lowercase().as_str() {
        "old_denial" | "denied" => Some("rejected"),
        _ => None,
    }
}

pub fn median_and_average(values: &[i64]) -> (f64, Option<f64>) {
    if values.is_empty() {
        return (0.0, None);
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let count = sorted.len();
    let median = if count % 2 == 1 {
        sorted[count / 2] as f64
    } else {
        (sorted[count / 2 - 1] as f64 + sorted[count / 2] as f64) / 2.0
    };
    let average = sorted.iter().map(|value| *value as f64).sum::<f64>() / count as f64;
    (round_one(median), Some(round_one(average)))
}

pub fn sla_compliance_rate(assignments: i64, breaches: i64) -> f64 {
    if assignments <= 0 {
        return 100.0;
    }
    let good = (assignments - breaches).max(0) as f64;
    ((1000.0 * good / assignments as f64).round()) / 10.0
}

fn parse_kpi_timestamp(raw: &str) -> Option<Timestamp> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(timestamp) = trimmed.parse::<Timestamp>() {
        return Some(timestamp);
    }
    let date = trimmed.parse::<civil::Date>().ok()?;
    date.at(0, 0, 0, 0).in_tz("UTC").ok().map(|zoned| zoned.timestamp())
}

fn parse_kpi_to_timestamp(raw: &str) -> Option<Timestamp> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(timestamp) = trimmed.parse::<Timestamp>() {
        return Some(timestamp);
    }
    let date = trimmed.parse::<civil::Date>().ok()?;
    date.at(23, 59, 59, 0).in_tz("UTC").ok().map(|zoned| zoned.timestamp())
}

fn literal_true(raw: Option<&str>) -> bool {
    raw.map(str::trim) == Some("true")
}

fn positive_minutes(later: Timestamp, earlier: Timestamp) -> Option<i64> {
    let minutes = (later.as_second() - earlier.as_second()) / 60;
    (minutes > 0).then_some(minutes)
}

fn touch_last(slot: &mut Option<Timestamp>, at: Timestamp) {
    if slot.is_none_or(|current| at > current) {
        *slot = Some(at);
    }
}

fn update_first_action(candidate: &mut KpiCandidate, submission_id: Uuid, minutes: i64) {
    let entry = candidate.first_minutes.entry(submission_id).or_insert(minutes);
    if minutes < *entry {
        *entry = minutes;
    }
}

#[derive(Clone)]
struct KpiCandidate {
    id: String,
    user_id: Option<Uuid>,
    display_name: String,
    email: String,
    phone: String,
    role_label: String,
    kind: String,
    on_duty: bool,
    duty_schedule: Option<String>,
    assigned_pages: Vec<String>,
    assigned_page_ids: Vec<String>,
    total_assigned: i64,
    active_queue: i64,
    resolved_count: i64,
    total_reviews: i64,
    messages_sent: i64,
    status_breakdown: BTreeMap<String, i64>,
    clarifications_sent: i64,
    clarifications_replied: i64,
    links_issued: i64,
    links_opened: i64,
    sla_breached_count: i64,
    first_minutes: HashMap<Uuid, i64>,
    resolution_minutes: Vec<i64>,
    last_active_at: Option<Timestamp>,
}

impl KpiCandidate {
    fn new(
        id: String,
        user_id: Option<Uuid>,
        display_name: String,
        email: String,
        role_label: String,
        kind: &str,
    ) -> Self {
        let display_name = display_name.trim().to_owned();
        let email = email.trim().to_owned();
        let display_name = if display_name.is_empty() {
            if email.is_empty() { id.clone() } else { email.clone() }
        } else {
            display_name
        };
        Self {
            id,
            user_id,
            display_name,
            email,
            phone: String::new(),
            role_label,
            kind: kind.to_owned(),
            on_duty: false,
            duty_schedule: None,
            assigned_pages: Vec::new(),
            assigned_page_ids: Vec::new(),
            total_assigned: 0,
            active_queue: 0,
            resolved_count: 0,
            total_reviews: 0,
            messages_sent: 0,
            status_breakdown: BTreeMap::new(),
            clarifications_sent: 0,
            clarifications_replied: 0,
            links_issued: 0,
            links_opened: 0,
            sla_breached_count: 0,
            first_minutes: HashMap::new(),
            resolution_minutes: Vec::new(),
            last_active_at: None,
        }
    }

    fn active_within_range(&self) -> bool {
        self.total_assigned > 0
            || self.messages_sent > 0
            || self.total_reviews > 0
            || self.clarifications_sent > 0
            || self.links_issued > 0
    }
}

#[derive(db::FromRow)]
struct KpiPageRow {
    id: Uuid,
    title: String,
    project_id: Option<Uuid>,
    draft_settings: Option<String>,
}

#[derive(Clone)]
struct KpiPage {
    id: Uuid,
    title: String,
    project_id: Option<Uuid>,
    settings: StoredPageSettings,
}

#[derive(db::FromRow)]
struct KpiProjectRow {
    is_archived: bool,
}

#[derive(db::FromRow)]
struct KpiSubmissionRow {
    id: Uuid,
    asset_id: Uuid,
    status: String,
    review_stage: String,
    created_at: Timestamp,
    assigned_officer_id: Option<String>,
    assigned_officer_name: Option<String>,
    assigned_officer_email: Option<String>,
}

#[derive(db::FromRow)]
struct KpiEventRow {
    submission_id: Uuid,
    actor_key: String,
    new_status: String,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct KpiMessageRow {
    submission_id: Uuid,
    author_user_id: Option<Uuid>,
    author_name: String,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct KpiTokenRow {
    asset_id: Uuid,
    page_officer_id: String,
    created_at: Timestamp,
    last_exchanged_at: Option<Timestamp>,
    last_used_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct KpiClarificationRow {
    officer_user_id: Option<Uuid>,
    officer_name: String,
    status: String,
    submitted_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct KpiMembershipProjectRow {
    user_id: Uuid,
    project_id: Uuid,
}

struct KpiIndexes {
    by_user: HashMap<Uuid, usize>,
    by_email: HashMap<String, usize>,
    by_officer: HashMap<String, usize>,
    by_page_officer: HashMap<(Uuid, String), usize>,
    by_name: HashMap<String, usize>,
}

impl KpiIndexes {
    fn new() -> Self {
        Self {
            by_user: HashMap::new(),
            by_email: HashMap::new(),
            by_officer: HashMap::new(),
            by_page_officer: HashMap::new(),
            by_name: HashMap::new(),
        }
    }

    fn register(&mut self, index: usize, candidate: &KpiCandidate) {
        if let Some(user_id) = candidate.user_id {
            self.by_user.insert(user_id, index);
        }
        let email = candidate.email.trim().to_ascii_lowercase();
        if !email.is_empty() {
            self.by_email.entry(email).or_insert(index);
        }
        let name = candidate.display_name.trim().to_ascii_lowercase();
        if !name.is_empty() {
            self.by_name.entry(name).or_insert(index);
        }
    }

    fn resolve_actor(&self, key: &str) -> Option<usize> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Ok(user_id) = Uuid::parse_str(trimmed)
            && let Some(index) = self.by_user.get(&user_id)
        {
            return Some(*index);
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(index) = self.by_email.get(&lower) {
            return Some(*index);
        }
        if let Some(index) = self.by_officer.get(trimmed) {
            return Some(*index);
        }
        self.by_name.get(&lower).copied()
    }
}

fn status_is_active(status: &str, review_stage: &str) -> bool {
    !matches!(status.trim(), "approved" | "rejected")
        && !matches!(review_stage.trim(), "approved" | "rejected" | "reviewed")
}

async fn load_project_for_actor(auth: &AuthUser, project_id: Uuid) -> Result<(), AppError> {
    let workspace_id = auth.workspace_id;
    let row: Option<KpiProjectRow> =
        db::query!("SELECT is_archived FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
            .select_one_as::<KpiProjectRow>()
            .await
            .map_err(|_| AppError::DiscussionUnavailable)?;
    let Some(row) = row else {
        return Err(AppError::Forbidden);
    };
    if row.is_archived || !auth.can_access_project(project_id) {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

fn range_contains(from: Timestamp, to: Option<Timestamp>, at: Timestamp) -> bool {
    at >= from && to.is_none_or(|to| at <= to)
}

pub async fn officers_kpi(auth: &AuthUser, query: OfficersKpiQuery) -> Result<OfficersKpiReportDto, AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let now = laravel::now().timestamp();

    let from_raw = query.from.as_deref().map(str::trim).filter(|value| !value.is_empty());
    let to_raw = query.to.as_deref().map(str::trim).filter(|value| !value.is_empty());
    let from_parsed = from_raw.and_then(parse_kpi_timestamp);
    let to_parsed = to_raw.and_then(parse_kpi_to_timestamp);
    let date_from = if from_parsed.is_some() {
        from_raw.unwrap_or_default().to_owned()
    } else {
        String::new()
    };
    let date_to = if to_parsed.is_some() {
        to_raw.unwrap_or_default().to_owned()
    } else {
        String::new()
    };
    let from_ts = from_parsed.unwrap_or_else(|| now.minus(KPI_DEFAULT_DAYS.days()));
    let to_ts = to_parsed;

    let asset_filter = query
        .asset_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(|value| Uuid::parse_str(value).ok())
        .filter(|id| !id.is_nil());
    let project_filter = query
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(|value| Uuid::parse_str(value).ok())
        .filter(|id| !id.is_nil());

    // Load pages in the workspace with their draft settings, then apply scope rules.
    let raw_pages: Vec<KpiPageRow> = db::query!(
        "SELECT a.id, a.title, a.project_id, d.settings::text AS draft_settings
         FROM assets a
         LEFT JOIN asset_drafts d ON d.asset_id = a.id
         WHERE a.workspace_id = {workspace_id} AND a.type = 'page' AND a.deleted_at IS NULL
         ORDER BY a.title ASC, a.id ASC"
    )
    .select_as::<KpiPageRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let all_pages: Vec<KpiPage> = raw_pages
        .into_iter()
        .map(|row| {
            let settings = row
                .draft_settings
                .as_deref()
                .and_then(|raw| serde_json::from_str::<StoredPageSettings>(raw).ok())
                .unwrap_or_default();
            KpiPage {
                id: row.id,
                title: row.title,
                project_id: row.project_id,
                settings,
            }
        })
        .collect();

    let scope;
    let mut scope_projects_for_members: Option<HashSet<Uuid>> = None;
    let pages: Vec<KpiPage> = if let Some(asset_id) = asset_filter {
        scope = "page";
        let Some(page) = all_pages.into_iter().find(|page| page.id == asset_id) else {
            return Err(AppError::Forbidden);
        };
        if let Some(project_id) = page.project_id {
            load_project_for_actor(auth, project_id).await?;
        }
        vec![page]
    } else {
        scope = "workspace";
        if let Some(project_id) = project_filter {
            load_project_for_actor(auth, project_id).await?;
            scope_projects_for_members = Some(HashSet::from([project_id]));
            all_pages
                .into_iter()
                .filter(|page| page.project_id == Some(project_id))
                .collect()
        } else if auth.has_all_projects() {
            all_pages
        } else {
            let accessible = accessible_project_ids(auth)
                .await
                .map_err(|_| AppError::DiscussionUnavailable)?
                .unwrap_or_default()
                .into_iter()
                .collect::<HashSet<_>>();
            scope_projects_for_members = Some(accessible.clone());
            all_pages
                .into_iter()
                .filter(|page| {
                    page.project_id
                        .is_some_and(|project_id| accessible.contains(&project_id))
                })
                .collect()
        }
    };

    if pages.is_empty() {
        return Ok(OfficersKpiReportDto {
            scope: scope.to_owned(),
            date_from,
            date_to,
            total_officers: 0,
            active_officers: 0,
            internal_officers: 0,
            external_officers: 0,
            on_duty_now: 0,
            total_queue_active: 0,
            total_resolved: 0,
            overall_sla_compliance: 0.0,
            officers: Vec::new(),
        });
    }

    let mut page_settings_by_id: HashMap<Uuid, StoredPageSettings> = HashMap::new();
    for page in &pages {
        page_settings_by_id.insert(page.id, page.settings.clone());
    }
    let page_ids: Vec<Uuid> = pages.iter().map(|page| page.id).collect();

    // Internal response members.
    let members = load_candidates(workspace_id)
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?;
    let grants = load_role_grants().await.map_err(|_| AppError::DiscussionUnavailable)?;
    let membership_projects: HashMap<Uuid, HashSet<Uuid>> = if scope_projects_for_members.is_some() {
        let rows: Vec<KpiMembershipProjectRow> =
            db::query!("SELECT user_id, project_id FROM project_memberships WHERE workspace_id = {workspace_id}")
                .select_as::<KpiMembershipProjectRow>()
                .await
                .map_err(|_| AppError::DiscussionUnavailable)?;
        let mut map: HashMap<Uuid, HashSet<Uuid>> = HashMap::new();
        for row in rows {
            map.entry(row.user_id).or_default().insert(row.project_id);
        }
        map
    } else {
        HashMap::new()
    };

    let mut candidates: Vec<KpiCandidate> = Vec::new();
    let mut indexes = KpiIndexes::new();
    for member in members {
        let has_responses = member.role_id == ROLE_SUPER_ADMIN
            || grants
                .get(&member.role_id)
                .is_some_and(|permissions| permissions.contains("responses"));
        if !has_responses {
            continue;
        }
        if !is_admin_role(&member.role_id)
            && let Some(scope_projects) = scope_projects_for_members.as_ref()
            && !membership_projects
                .get(&member.user_id)
                .is_some_and(|projects| projects.iter().any(|project_id| scope_projects.contains(project_id)))
        {
            continue;
        }
        let role_label = member
            .role_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| member.role_id.clone());
        let mut candidate = KpiCandidate::new(
            member.user_id.to_string(),
            Some(member.user_id),
            member.name.clone(),
            member.email.clone(),
            role_label,
            "internal",
        );
        candidate.phone = member.phone.trim().to_owned();
        candidate.email = member.email.trim().to_owned();
        let index = candidates.len();
        indexes.register(index, &candidate);
        candidates.push(candidate);
    }

    // Merge active roster officers, aliases, page titles and duty state.
    for page in &pages {
        for officer in page.settings.officers.iter().filter(|officer| officer.active) {
            let officer_id = officer.id.trim().to_owned();
            let email = officer.email.trim().to_owned();
            let email_lower = email.to_ascii_lowercase();
            let linked_user = officer
                .user_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .and_then(|value| Uuid::parse_str(value).ok());
            let existing = linked_user
                .and_then(|user_id| indexes.by_user.get(&user_id).copied())
                .or_else(|| {
                    if email_lower.is_empty() {
                        None
                    } else {
                        indexes.by_email.get(&email_lower).copied()
                    }
                })
                .or_else(|| {
                    if officer_id.is_empty() {
                        None
                    } else {
                        indexes.by_officer.get(&officer_id).copied()
                    }
                });
            let index = match existing {
                Some(index) => index,
                None => {
                    let display_name = officer
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned)
                        .unwrap_or_else(|| {
                            if email.is_empty() {
                                officer_id.clone()
                            } else {
                                email.clone()
                            }
                        });
                    let (id, kind, role_label) = if let Some(user_id) = linked_user {
                        (user_id.to_string(), "internal", "Petugas".to_owned())
                    } else {
                        let external_id = if !officer_id.is_empty() {
                            officer_id.clone()
                        } else {
                            email_lower.clone()
                        };
                        (
                            external_id,
                            "external",
                            officer
                                .role
                                .as_deref()
                                .map(str::trim)
                                .filter(|value| !value.is_empty())
                                .unwrap_or("Petugas Eksternal")
                                .to_owned(),
                        )
                    };
                    if id.is_empty() {
                        continue;
                    }
                    let candidate = KpiCandidate::new(id, linked_user, display_name, email.clone(), role_label, kind);
                    let index = candidates.len();
                    indexes.register(index, &candidate);
                    candidates.push(candidate);
                    index
                }
            };
            if !officer_id.is_empty() {
                indexes.by_officer.entry(officer_id.clone()).or_insert(index);
                indexes.by_page_officer.insert((page.id, officer_id.clone()), index);
            }
            if !email_lower.is_empty() {
                indexes.by_email.entry(email_lower).or_insert(index);
            }
            if let Some(name) = officer.name.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
                indexes.by_name.entry(name.to_ascii_lowercase()).or_insert(index);
            }
            let candidate = &mut candidates[index];
            candidate.on_duty |= officer_on_duty_at(officer, now);
            if candidate.duty_schedule.is_none() {
                let start = officer.start_time.trim();
                let end = officer.end_time.trim();
                if !start.is_empty() && !end.is_empty() {
                    candidate.duty_schedule = Some(format!("{start}-{end}"));
                }
            }
            let title = page.title.trim();
            if !title.is_empty() && !candidate.assigned_pages.iter().any(|value| value == title) {
                candidate.assigned_pages.push(title.to_owned());
                candidate.assigned_page_ids.push(page.id.to_string());
            }
        }
    }

    // Submissions created in range.
    let has_to = to_ts.is_some();
    let to_bound = to_ts.unwrap_or(now);
    let submissions: Vec<KpiSubmissionRow> = if has_to {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT id, asset_id, status, review_stage, created_at, assigned_officer_id,
                    assigned_officer_name, assigned_officer_email
             FROM submissions
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND is_sample = false AND created_at >= {from_ts} AND created_at <= {to_bound}"
        )
        .select_as::<KpiSubmissionRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    } else {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT id, asset_id, status, review_stage, created_at, assigned_officer_id,
                    assigned_officer_name, assigned_officer_email
             FROM submissions
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND is_sample = false AND created_at >= {from_ts}"
        )
        .select_as::<KpiSubmissionRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    };
    let mut submission_created: HashMap<Uuid, Timestamp> = HashMap::new();
    for row in submissions {
        submission_created.insert(row.id, row.created_at);
        let attributed = row
            .assigned_officer_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .and_then(|raw| {
                if let Ok(user_id) = Uuid::parse_str(raw) {
                    indexes.by_user.get(&user_id).copied()
                } else {
                    indexes
                        .by_officer
                        .get(raw)
                        .copied()
                        .or_else(|| indexes.resolve_actor(raw))
                }
            })
            .or_else(|| {
                row.assigned_officer_email
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .and_then(|email| indexes.by_email.get(&email.to_ascii_lowercase()).copied())
            })
            .or_else(|| {
                row.assigned_officer_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .and_then(|name| indexes.by_name.get(&name.to_ascii_lowercase()).copied())
            });
        let Some(index) = attributed else {
            continue;
        };
        let candidate = &mut candidates[index];
        candidate.total_assigned += 1;
        if status_is_active(&row.status, &row.review_stage) {
            candidate.active_queue += 1;
        }
        if let Some(settings) = page_settings_by_id.get(&row.asset_id)
            && settings.enable_sla_tracking
        {
            let sla = ticket_sla::check_simple_sla(
                row.created_at,
                now,
                settings.sla_hours,
                settings.escalation_timeout_hours,
            );
            if sla.status == "breached" {
                candidate.sla_breached_count += 1;
            }
        }
    }

    // Status change events on in-range submissions.
    let events: Vec<KpiEventRow> = if has_to {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT submission_id, actor_key, new_status, created_at
             FROM submission_events
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND action = 'status_changed' AND created_at >= {from_ts} AND created_at <= {to_bound}
             ORDER BY created_at ASC, id ASC"
        )
        .select_as::<KpiEventRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    } else {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT submission_id, actor_key, new_status, created_at
             FROM submission_events
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND action = 'status_changed' AND created_at >= {from_ts}
             ORDER BY created_at ASC, id ASC"
        )
        .select_as::<KpiEventRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    };
    for event in events {
        let Some(created_at) = submission_created.get(&event.submission_id).copied() else {
            continue;
        };
        let Some(index) = indexes.resolve_actor(&event.actor_key) else {
            continue;
        };
        let candidate = &mut candidates[index];
        candidate.total_reviews += 1;
        let new_status = event.new_status.trim();
        if !new_status.is_empty() {
            *candidate.status_breakdown.entry(new_status.to_owned()).or_insert(0) += 1;
        }
        if is_recorded_decision(new_status, retired_status_category(new_status)) {
            candidate.resolved_count += 1;
            if let Some(minutes) = positive_minutes(event.created_at, created_at) {
                candidate.resolution_minutes.push(minutes);
            }
        }
        if let Some(minutes) = positive_minutes(event.created_at, created_at) {
            update_first_action(candidate, event.submission_id, minutes);
        }
        touch_last(&mut candidate.last_active_at, event.created_at);
    }

    // Discussion messages.
    let messages: Vec<KpiMessageRow> = if has_to {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT submission_id, author_user_id, author_name, created_at
             FROM submission_discussion_messages
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND created_at >= {from_ts} AND created_at <= {to_bound}"
        )
        .select_as::<KpiMessageRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    } else {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT submission_id, author_user_id, author_name, created_at
             FROM submission_discussion_messages
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND created_at >= {from_ts}"
        )
        .select_as::<KpiMessageRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    };
    for message in messages {
        let index = message
            .author_user_id
            .and_then(|user_id| indexes.by_user.get(&user_id).copied())
            .or_else(|| indexes.resolve_actor(&message.author_name));
        let Some(index) = index else {
            continue;
        };
        let candidate = &mut candidates[index];
        candidate.messages_sent += 1;
        touch_last(&mut candidate.last_active_at, message.created_at);
        if let Some(created_at) = submission_created.get(&message.submission_id).copied()
            && let Some(minutes) = positive_minutes(message.created_at, created_at)
        {
            update_first_action(candidate, message.submission_id, minutes);
        }
    }

    // Discussion link grants.
    let tokens: Vec<KpiTokenRow> = {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT asset_id, page_officer_id, created_at, last_exchanged_at, last_used_at
             FROM submission_discussion_tokens
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})"
        )
        .select_as::<KpiTokenRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    };
    for token in tokens {
        let officer_id = token.page_officer_id.trim().to_owned();
        let index = indexes
            .by_page_officer
            .get(&(token.asset_id, officer_id.clone()))
            .copied()
            .or_else(|| indexes.by_officer.get(&officer_id).copied());
        let Some(index) = index else {
            continue;
        };
        let candidate = &mut candidates[index];
        if range_contains(from_ts, to_ts, token.created_at) {
            candidate.links_issued += 1;
        }
        if let Some(exchanged) = token.last_exchanged_at
            && range_contains(from_ts, to_ts, exchanged)
        {
            candidate.links_opened += 1;
            touch_last(&mut candidate.last_active_at, exchanged);
        } else if let Some(exchanged) = token.last_exchanged_at {
            touch_last(&mut candidate.last_active_at, exchanged);
        }
        if let Some(used) = token.last_used_at
            && range_contains(from_ts, to_ts, used)
        {
            touch_last(&mut candidate.last_active_at, used);
        }
    }

    // Clarifications.
    let clarifications: Vec<KpiClarificationRow> = if has_to {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT officer_user_id, officer_name, status, submitted_at, created_at
             FROM submission_clarifications
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND created_at >= {from_ts} AND created_at <= {to_bound}"
        )
        .select_as::<KpiClarificationRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    } else {
        let page_ids = page_ids.clone();
        db::query!(
            "SELECT officer_user_id, officer_name, status, submitted_at, created_at
             FROM submission_clarifications
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_ids})
               AND created_at >= {from_ts}"
        )
        .select_as::<KpiClarificationRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    };
    for clarification in clarifications {
        let index = clarification
            .officer_user_id
            .and_then(|user_id| indexes.by_user.get(&user_id).copied())
            .or_else(|| indexes.resolve_actor(&clarification.officer_name));
        let Some(index) = index else {
            continue;
        };
        let candidate = &mut candidates[index];
        candidate.clarifications_sent += 1;
        if clarification.status.trim() == "submitted" || clarification.submitted_at.is_some() {
            candidate.clarifications_replied += 1;
        }
        touch_last(&mut candidate.last_active_at, clarification.created_at);
    }

    // Filters.
    let kind_filter = query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| matches!(*value, "internal" | "external"))
        .map(str::to_owned);
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_ascii_lowercase());
    let only_on_duty = literal_true(query.only_on_duty.as_deref()) || literal_true(query.on_duty.as_deref());
    let active_only = literal_true(query.active_only.as_deref()) || literal_true(query.only_active.as_deref());

    let mut rows: Vec<OfficerKpiDto> = Vec::new();
    for candidate in &candidates {
        if candidate.kind == "external" && !candidate.on_duty {
            // External roster entries without a schedule are still valid roster officers.
        }
        if let Some(kind) = kind_filter.as_deref()
            && candidate.kind != kind
        {
            continue;
        }
        if only_on_duty && !candidate.on_duty {
            continue;
        }
        let active = candidate.active_within_range();
        if active_only && !active {
            continue;
        }
        if let Some(needle) = search.as_deref() {
            let haystack = [
                candidate.display_name.to_ascii_lowercase(),
                candidate.email.to_ascii_lowercase(),
                candidate.phone.to_ascii_lowercase(),
                candidate.role_label.to_ascii_lowercase(),
            ]
            .join("\n");
            if !haystack.contains(needle) {
                continue;
            }
        }
        let first_values: Vec<i64> = candidate.first_minutes.values().copied().collect();
        let (median_first, avg_first) = median_and_average(&first_values);
        let avg_resolution = if candidate.resolution_minutes.is_empty() {
            None
        } else {
            let sum: i64 = candidate.resolution_minutes.iter().sum();
            Some(round_one(sum as f64 / candidate.resolution_minutes.len() as f64))
        };
        let compliance = sla_compliance_rate(candidate.total_assigned, candidate.sla_breached_count);
        let email = (!candidate.email.trim().is_empty()).then(|| candidate.email.trim().to_owned());
        let phone = (!candidate.phone.trim().is_empty()).then(|| candidate.phone.trim().to_owned());
        rows.push(OfficerKpiDto {
            id: candidate.id.clone(),
            display_name: candidate.display_name.clone(),
            role_label: candidate.role_label.clone(),
            kind: candidate.kind.clone(),
            email,
            phone,
            on_duty: candidate.on_duty,
            duty_schedule: candidate.duty_schedule.clone(),
            assigned_pages: candidate.assigned_pages.clone(),
            assigned_page_ids: candidate.assigned_page_ids.clone(),
            total_assigned: candidate.total_assigned,
            active_queue: candidate.active_queue,
            resolved_count: candidate.resolved_count,
            total_reviews: candidate.total_reviews,
            messages_sent: candidate.messages_sent,
            total_chat_messages: candidate.messages_sent,
            status_breakdown: candidate.status_breakdown.clone(),
            clarifications_sent: candidate.clarifications_sent,
            clarifications_replied: candidate.clarifications_replied,
            links_issued: candidate.links_issued,
            links_opened: candidate.links_opened,
            median_first_action_minutes: median_first,
            avg_first_response_minutes: avg_first,
            avg_resolution_minutes: avg_resolution,
            sla_breached_count: candidate.sla_breached_count,
            sla_breaches: candidate.sla_breached_count,
            sla_compliance_rate: compliance,
            active_within_range: active,
            last_active_at: candidate.last_active_at,
            last_activity_at: candidate.last_active_at,
        });
    }
    rows.sort_by(|left, right| {
        right
            .on_duty
            .cmp(&left.on_duty)
            .then_with(|| right.total_assigned.cmp(&left.total_assigned))
            .then_with(|| left.display_name.to_lowercase().cmp(&right.display_name.to_lowercase()))
            .then_with(|| left.id.cmp(&right.id))
    });

    let total_officers = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let active_officers = i64::try_from(rows.iter().filter(|row| row.active_within_range).count()).unwrap_or(i64::MAX);
    let internal_officers = i64::try_from(rows.iter().filter(|row| row.kind == "internal").count()).unwrap_or(i64::MAX);
    let external_officers = i64::try_from(rows.iter().filter(|row| row.kind == "external").count()).unwrap_or(i64::MAX);
    let on_duty_now = i64::try_from(rows.iter().filter(|row| row.on_duty).count()).unwrap_or(i64::MAX);
    let total_queue_active: i64 = rows.iter().map(|row| row.active_queue).sum();
    let total_resolved: i64 = rows.iter().map(|row| row.resolved_count).sum();
    let overall_assignments: i64 = rows.iter().map(|row| row.total_assigned).sum();
    let overall_breaches: i64 = rows.iter().map(|row| row.sla_breached_count).sum();
    let overall_sla_compliance = if rows.is_empty() {
        0.0
    } else {
        sla_compliance_rate(overall_assignments, overall_breaches)
    };
    Ok(OfficersKpiReportDto {
        scope: scope.to_owned(),
        date_from,
        date_to,
        total_officers,
        active_officers,
        internal_officers,
        external_officers,
        on_duty_now,
        total_queue_active,
        total_resolved,
        overall_sla_compliance,
        officers: rows,
    })
}

#[derive(db::FromRow)]
struct ClaimAssetRow {
    project_id: Option<Uuid>,
    asset_type: String,
    status: String,
    deleted_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct CallerContactRow {
    name: String,
    email: String,
}

async fn load_caller_contact(user_id: Uuid) -> Option<CallerContactRow> {
    db::query!("SELECT name, email FROM users WHERE id = {user_id} AND is_active = true LIMIT 1")
        .select_one_as::<CallerContactRow>()
        .await
        .ok()
        .flatten()
}

#[derive(db::FromRow)]
struct ClaimSubmissionRow {
    status: String,
    review_stage: String,
    assigned_officer_id: Option<String>,
    anonymized_at: Option<Timestamp>,
}

pub async fn claim_submission(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<ClaimResultDto, AppError> {
    let workspace_id = auth.workspace_id;
    if !workspace_settings::is_feature_enabled(workspace_id, "pages")
        .await
        .map_err(|_| AppError::QueryFailed)?
    {
        return Err(AppError::Forbidden);
    }
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let asset: Option<ClaimAssetRow> = db::query!(
        "SELECT project_id, type AS asset_type, status, deleted_at
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<ClaimAssetRow>()
    .await
    .map_err(|_| AppError::QueryFailed)?;
    let Some(asset) = asset else {
        return Err(AppError::AssetNotFound);
    };
    if asset.asset_type != "page" || asset.deleted_at.is_some() || asset.status == "Inactive" {
        return Err(AppError::Forbidden);
    }
    let caller = load_caller_contact(auth.id).await.ok_or(AppError::Forbidden)?;
    let settings = load_asset_settings(asset_id).await.unwrap_or_default();
    let caller_email_lower = caller.email.trim().to_ascii_lowercase();
    let roster_match = settings.officers.iter().find(|officer| {
        if !officer.active {
            return false;
        }
        if let Some(linked) = officer
            .user_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            return linked.eq_ignore_ascii_case(&auth.id.to_string());
        }
        !caller_email_lower.is_empty() && officer.email.trim().eq_ignore_ascii_case(&caller_email_lower)
    });
    let project_access = asset
        .project_id
        .is_none_or(|project_id| auth.can_access_project(project_id));
    if roster_match.is_none() && !project_access {
        return Err(AppError::Forbidden);
    }
    let (assigned_id, assigned_name, assigned_email) = match roster_match {
        Some(officer) => {
            let officer_id = officer.id.trim().to_owned();
            if officer_id.is_empty() {
                return Err(AppError::InvalidDelegate);
            }
            let name = officer
                .name
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| caller.name.trim().to_owned());
            let email = if officer.email.trim().is_empty() {
                caller.email.trim().to_owned()
            } else {
                officer.email.trim().to_owned()
            };
            (officer_id, name, email)
        }
        None => (
            auth.id.to_string(),
            caller.name.trim().to_owned(),
            caller.email.trim().to_owned(),
        ),
    };
    let submission: Option<ClaimSubmissionRow> = db::query!(
        "SELECT status, review_stage, assigned_officer_id, anonymized_at
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<ClaimSubmissionRow>()
    .await
    .map_err(|_| AppError::QueryFailed)?;
    let Some(submission) = submission else {
        return Err(AppError::SubmissionNotFound);
    };
    if submission.anonymized_at.is_some() {
        return Err(AppError::SubmissionAnonymized);
    }
    let now = laravel::now().timestamp();
    let actor_key = auth.id.to_string();
    let actor_name = caller.name.trim().to_owned();
    let old_status = submission.status.clone();
    let new_status = submission.status.clone();
    let previous_officer_id = submission.assigned_officer_id.clone();
    let metadata_json = json!({
        "from_officer_id": previous_officer_id,
        "claimed_officer_id": assigned_id,
        "claimed_officer_name": assigned_name,
        "review_stage": submission.review_stage,
    });
    let assigned_id_bind = assigned_id.clone();
    let assigned_name_bind = assigned_name.clone();
    let assigned_email_bind = assigned_email.clone();
    let outcome: Result<Result<(), AppError>, laravel::Error> = db::transaction(async |_| {
        let updated: Option<Uuid> = db::query!(
            "UPDATE submissions
             SET assigned_officer_id = {assigned_id_bind}, assigned_officer_name = {assigned_name_bind},
                 assigned_officer_email = {assigned_email_bind}, assigned_at = {now}, updated_at = {now}
             WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
             RETURNING id"
        )
        .update_returning_as::<Uuid>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::SubmissionNotFound));
        }
        let event_id = laravel::str::uuid7();
        db::query!(
            "INSERT INTO submission_events
             (id, workspace_id, asset_id, submission_id, action, actor_key, actor_name, old_status, new_status,
              metadata, created_at)
             VALUES ({event_id}, {workspace_id}, {asset_id}, {submission_id}, 'claimed', {actor_key}, {actor_name},
                     {old_status}, {new_status}, {metadata_json}, {now})"
        )
        .insert()
        .await?;
        Ok(Ok(()))
    })
    .await;
    outcome.map_err(|error| {
        tracing::error!(%error, "submission claim transaction failed");
        AppError::ReassignFailed
    })??;
    let _ = audit::record_for(
        auth,
        "submission_claimed",
        "submission",
        &submission_id.to_string(),
        json!({
            "asset_id": asset_id.to_string(),
            "from_officer_id": previous_officer_id,
            "claimed_officer_id": assigned_id,
        }),
    )
    .await;
    Ok(ClaimResultDto {
        success: true,
        submission_id,
        assigned_officer_id: assigned_id,
        assigned_officer_name: assigned_name,
        assigned_officer_email: assigned_email,
    })
}

#[derive(db::FromRow)]
struct RosterSubmissionRow {
    id: Uuid,
    status: String,
    assigned_officer_id: Option<String>,
    assigned_officer_name: Option<String>,
    assigned_officer_email: Option<String>,
    receipt_number: String,
}

#[derive(Clone)]
struct RosterReplacement {
    user_id_text: String,
    name: String,
    email: String,
}

async fn active_linked_user_exists(workspace_id: Uuid, user_id: Uuid) -> bool {
    let row: Option<Uuid> = db::query!(
        "SELECT u.id
         FROM users u
         JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} AND m.is_active = true
         WHERE u.id = {user_id} AND u.is_active = true
         LIMIT 1"
    )
    .select_one_as::<Uuid>()
    .await
    .ok()
    .flatten();
    row.is_some()
}

/// Propagates officer roster removals to open submissions of the page when a new version is published.
pub async fn propagate_roster_removal(
    workspace_id: Uuid,
    asset_id: Uuid,
    previous: &StoredPageSettings,
    current: &StoredPageSettings,
    actor: &AuthUser,
) -> Result<usize, AppError> {
    let mut current_keys: HashSet<String> = HashSet::new();
    for officer in current.officers.iter().filter(|officer| officer.active) {
        let id = officer.id.trim();
        if !id.is_empty() {
            current_keys.insert(id.to_owned());
            current_keys.insert(id.to_ascii_lowercase());
        }
        let user_id = officer.user_id.as_deref().map(str::trim).unwrap_or("");
        if !user_id.is_empty() {
            current_keys.insert(user_id.to_owned());
            current_keys.insert(user_id.to_ascii_lowercase());
        }
    }
    let mut removed_keys: Vec<String> = Vec::new();
    let mut seen_removed: HashSet<String> = HashSet::new();
    for officer in previous.officers.iter().filter(|officer| officer.active) {
        let id = officer.id.trim();
        if !id.is_empty()
            && !current_keys.contains(id)
            && !current_keys.contains(&id.to_ascii_lowercase())
            && seen_removed.insert(id.to_ascii_lowercase())
        {
            removed_keys.push(id.to_owned());
        }
        let user_id = officer.user_id.as_deref().map(str::trim).unwrap_or("");
        if !user_id.is_empty()
            && !current_keys.contains(user_id)
            && !current_keys.contains(&user_id.to_ascii_lowercase())
            && seen_removed.insert(user_id.to_ascii_lowercase())
        {
            removed_keys.push(user_id.to_owned());
        }
    }
    if removed_keys.is_empty() {
        return Ok(0);
    }
    let mut replacement: Option<RosterReplacement> = None;
    for officer in current.officers.iter().filter(|officer| officer.active) {
        let Some(user_id) = officer
            .user_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .and_then(|value| Uuid::parse_str(value).ok())
        else {
            continue;
        };
        let email = officer.email.trim().to_owned();
        if email.is_empty() || !notifications::validate_email(&email) {
            continue;
        }
        if !active_linked_user_exists(workspace_id, user_id).await {
            continue;
        }
        let name = officer
            .name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| email.clone());
        replacement = Some(RosterReplacement {
            user_id_text: user_id.to_string(),
            name,
            email,
        });
        break;
    }
    let rows: Vec<RosterSubmissionRow> = db::query!(
        "SELECT id, status, assigned_officer_id, assigned_officer_name, assigned_officer_email,
                receipt_number
         FROM submissions
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id}
           AND anonymized_at IS NULL
           AND status NOT IN ('approved', 'rejected')
           AND review_stage NOT IN ('approved', 'rejected', 'reviewed')
           AND assigned_officer_id IN ({...removed_keys})
         ORDER BY id ASC
         FOR UPDATE"
    )
    .select_as::<RosterSubmissionRow>()
    .await?;
    if rows.is_empty() {
        return Ok(0);
    }
    let now = laravel::now().timestamp();
    let actor_key = actor.id.to_string();
    let actor_name = load_actor_name(workspace_id, actor.id).await;
    let mut changed_receipts: Vec<String> = Vec::new();
    let mut first_submission: Option<Uuid> = None;
    for row in rows {
        let row_id = row.id;
        if first_submission.is_none() {
            first_submission = Some(row_id);
        }
        let new_revision: i64 = match replacement.as_ref() {
            Some(target) => {
                let target_id = target.user_id_text.clone();
                let target_name = target.name.clone();
                let target_email = target.email.clone();
                db::query!(
                    "UPDATE submissions
                     SET assigned_officer_id = {target_id}, assigned_officer_name = {target_name},
                         assigned_officer_email = {target_email}, assigned_at = {now}, updated_at = {now},
                         review_revision = review_revision + 1
                     WHERE id = {row_id} AND workspace_id = {workspace_id}
                     RETURNING review_revision"
                )
                .update_returning_as::<i64>()
                .await?
                .unwrap_or(1)
            }
            None => db::query!(
                "UPDATE submissions
                 SET assigned_officer_id = NULL, assigned_officer_name = NULL, assigned_officer_email = NULL,
                     assigned_at = NULL, updated_at = {now}, review_revision = review_revision + 1
                 WHERE id = {row_id} AND workspace_id = {workspace_id}
                 RETURNING review_revision"
            )
            .update_returning_as::<i64>()
            .await?
            .unwrap_or(1),
        };
        let previous_label = row
            .assigned_officer_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .or_else(|| {
                row.assigned_officer_email
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
            })
            .or(row.assigned_officer_id.as_deref())
            .unwrap_or("sebelumnya");
        let body = match replacement.as_ref() {
            Some(target) => format!(
                "Petugas {previous_label} dihapus dari roster halaman. Penugasan dialihkan ke {}.",
                target.name
            ),
            None => format!("Petugas {previous_label} dihapus dari roster halaman. Penugasan dikosongkan."),
        };
        let old_status = row.status.clone();
        let new_status = row.status.clone();
        let metadata_json = json!({
            "type": "reassignment",
            "system": true,
            "reason": "roster_removed",
            "from_officer_id": row.assigned_officer_id,
            "from_officer_name": row.assigned_officer_name,
            "to_user_id": replacement.as_ref().map(|target| target.user_id_text.clone()),
            "to_officer_name": replacement.as_ref().map(|target| target.name.clone()),
            "revision": new_revision,
            "receipt_number": row.receipt_number,
        });
        let event_id = laravel::str::uuid7();
        let event_action = "reassigned";
        db::query!(
            "INSERT INTO submission_events
             (id, workspace_id, asset_id, submission_id, action, actor_key, actor_name, old_status, new_status,
              metadata, created_at)
             VALUES ({event_id}, {workspace_id}, {asset_id}, {row_id}, {event_action}, {actor_key}, {actor_name},
                     {old_status}, {new_status}, {metadata_json}, {now})"
        )
        .insert()
        .await?;
        let message_id = laravel::str::uuid7();
        let author_name = "Sistem";
        let role_label = "Sistem";
        let kind = "reassignment";
        let mentions_json = match replacement.as_ref() {
            Some(target) => json!([{ "user_id": target.user_id_text, "name": target.name }]),
            None => json!([]),
        };
        db::query!(
            "INSERT INTO submission_discussion_messages
             (id, workspace_id, asset_id, submission_id, author_user_id, author_name, role_label, kind, body,
              mentions, metadata, client_action_id, created_at)
             VALUES ({message_id}, {workspace_id}, {asset_id}, {row_id}, NULL, {author_name}, {role_label}, {kind},
                     {body}, {mentions_json}, {metadata_json}, NULL, {now})"
        )
        .insert()
        .await?;
        let _ = audit::record_event(
            workspace_id,
            Some(actor.id),
            "submission_reassigned",
            "submission",
            &row_id.to_string(),
            json!({
                "asset_id": asset_id.to_string(),
                "from_officer_id": row.assigned_officer_id,
                "to_user_id": replacement.as_ref().map(|target| target.user_id_text.clone()),
                "reason": "roster_removed",
                "system": true,
                "revision": new_revision,
            }),
        )
        .await;
        changed_receipts.push(row.receipt_number);
    }
    if let Some(target) = replacement.as_ref()
        && notifications::validate_email(&target.email)
        && !changed_receipts.is_empty()
    {
        let receipts: Vec<String> = changed_receipts
            .iter()
            .take(10)
            .map(|receipt| format!("#{}", receipt.trim()))
            .collect();
        let overflow = changed_receipts.len().saturating_sub(receipts.len());
        let summary = if overflow > 0 {
            format!("{} (+{} lainnya)", receipts.join(", "), overflow)
        } else {
            receipts.join(", ")
        };
        let link = notifications::absolute_app_url(&format!(
            "/responses?page={asset_id}&submission={}",
            first_submission.unwrap_or(asset_id)
        ));
        let subject = notifications::sanitize_subject(&format!(
            "Penugasan roster: {} respons dialihkan kepada {}",
            changed_receipts.len(),
            target.name
        ));
        let body_text = format!(
            "Halo {},\n\nRoster petugas halaman berubah dan {} respons dialihkan kepada Anda.\nReceipt: {}\n\nTinjau respons: {}",
            target.name,
            changed_receipts.len(),
            summary,
            link
        );
        let input = EnqueueEmailInput {
            recipient: target.email.clone(),
            subject,
            body_html: message_templates::render_email_html(&body_text),
            body_text: Some(body_text),
            purpose: Some(PURPOSE_REASSIGNMENT_SUMMARY.to_owned()),
        };
        if let Err(error) = notifications::enqueue_for_workspace(workspace_id, Some(actor.id), input).await {
            tracing::warn!(%error, "roster propagation summary email could not be enqueued");
        }
    }
    Ok(changed_receipts.len())
}

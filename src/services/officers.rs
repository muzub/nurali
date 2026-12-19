use std::collections::{BTreeSet, HashMap, HashSet};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::json;

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::officers::{
    BulkReassignRequest, BulkReassignResultDto, EligibleAssigneesDto, ReviewAssigneeDto, ReviewNotificationDto,
};
use crate::dto::pages::PageOfficerDto;
use crate::services::pages::StoredPageSettings;
use crate::services::{audit, message_templates, notifications, workspace_settings};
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

async fn load_actor_name(workspace_id: Uuid, user_id: Uuid) -> String {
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

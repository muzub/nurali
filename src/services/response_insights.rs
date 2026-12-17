use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::tz::TimeZone;
use laravel::time::{Dates, Timestamp, ToSpan, civil};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES};
use crate::dto::response_insights::{
    AnalyticsPageSummaryDto, AnalyticsProjectDto, OverviewBucketDto, OverviewFiltersDto, ResponseOverviewDto,
};
use crate::services::pages::{StoredPageSettings, status_category};
use crate::services::workspace_settings;
use crate::support::AppError;

const DEFAULT_DAYS: i64 = 30;
const ALLOWED_DAYS: [i64; 3] = [7, 30, 90];
const DEFAULT_TIMEZONE: &str = "UTC";

#[derive(db::FromRow)]
struct ProjectScopeRow {
    id: Uuid,
    is_archived: bool,
}

#[derive(db::FromRow)]
struct PageSettingsRow {
    asset_id: Uuid,
    settings: String,
}

#[derive(db::FromRow)]
struct PublishedSettingsRow {
    asset_id: Uuid,
    settings_snapshot: String,
}

#[derive(db::FromRow)]
struct SubmissionStatusCountRow {
    asset_id: Uuid,
    status: String,
    count: i64,
}

#[derive(db::FromRow)]
struct CreatedAtRow {
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct TrafficEventRow {
    event_type: String,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct ProjectNameRow {
    id: Uuid,
    name: String,
}

#[derive(db::FromRow)]
struct PageSummaryRow {
    id: Uuid,
    title: String,
    slug: String,
}

fn unavailable(error: impl std::fmt::Display) -> AppError {
    tracing::warn!(%error, "response overview is unavailable");
    AppError::OverviewUnavailable
}

fn parse_project_filter(raw: Option<&str>) -> Result<Option<Uuid>, AppError> {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    Uuid::parse_str(value).map(Some).map_err(|_| AppError::InvalidProject)
}

fn parse_days(raw: Option<&str>) -> Result<i64, AppError> {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(DEFAULT_DAYS);
    };
    let Ok(days) = value.parse::<i64>() else {
        return Ok(DEFAULT_DAYS);
    };
    if ALLOWED_DAYS.contains(&days) {
        Ok(days)
    } else {
        Err(AppError::OverviewUnavailable)
    }
}

fn parse_timezone(raw: Option<&str>) -> Result<String, AppError> {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(DEFAULT_TIMEZONE.to_owned());
    };
    if TimeZone::get(value).is_err() {
        return Err(AppError::OverviewUnavailable);
    }
    Ok(value.to_owned())
}

fn settings_approval(raw: &str) -> bool {
    serde_json::from_str::<StoredPageSettings>(raw)
        .map(|settings| settings.approval)
        .unwrap_or(false)
}

fn local_midnight(date: civil::Date, timezone: &str) -> Result<Timestamp, AppError> {
    date.at(0, 0, 0, 0)
        .in_tz(timezone)
        .map(|zoned| zoned.timestamp())
        .map_err(unavailable)
}

fn add_to_bucket(
    buckets: &mut [OverviewBucketDto],
    bucket_index: &HashMap<String, usize>,
    created_at: Timestamp,
    timezone: &str,
    update: impl FnOnce(&mut OverviewBucketDto),
) {
    let Ok(local) = created_at.in_tz(timezone) else {
        return;
    };
    let key = local.date().format("%Y-%m-%d");
    if let Some(index) = bucket_index.get(&key).copied()
        && let Some(bucket) = buckets.get_mut(index)
    {
        update(bucket);
    }
}

async fn scoped_project_ids(auth: &AuthUser, project_filter: Option<Uuid>) -> Result<Vec<Uuid>, AppError> {
    let workspace_id = auth.workspace_id;
    if let Some(project_id) = project_filter {
        let row: Option<ProjectScopeRow> = db::query!(
            "SELECT id, is_archived FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}"
        )
        .select_one_as::<ProjectScopeRow>()
        .await
        .map_err(unavailable)?;
        let Some(row) = row else {
            return Err(AppError::InvalidProject);
        };
        if !auth.can_access_project(row.id) {
            return Err(AppError::InvalidProject);
        }
        if row.is_archived {
            return Ok(Vec::new());
        }
        return Ok(vec![row.id]);
    }

    let rows = db::query!(
        "SELECT id, is_archived FROM projects
         WHERE workspace_id = {workspace_id} AND is_archived = false
         ORDER BY id ASC"
    )
    .select_as::<ProjectScopeRow>()
    .await
    .map_err(unavailable)?;
    Ok(rows
        .into_iter()
        .map(|row| row.id)
        .filter(|project_id| auth.can_access_project(*project_id))
        .collect())
}

async fn approval_eligible_pages(page_ids: &[Uuid]) -> Result<HashSet<Uuid>, AppError> {
    let ids = page_ids.to_vec();
    let draft_rows =
        db::query!("SELECT asset_id, settings::text AS settings FROM asset_drafts WHERE asset_id IN ({...ids})")
            .select_as::<PageSettingsRow>()
            .await
            .map_err(unavailable)?;
    let draft_approved: HashSet<Uuid> = draft_rows
        .into_iter()
        .filter(|row| settings_approval(&row.settings))
        .map(|row| row.asset_id)
        .collect();
    if draft_approved.is_empty() {
        return Ok(HashSet::new());
    }

    let ids = page_ids.to_vec();
    let published_rows = db::query!(
        "SELECT DISTINCT ON (asset_id) asset_id, settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id IN ({...ids}) AND status = 'active'
         ORDER BY asset_id ASC, published_at DESC, id DESC"
    )
    .select_as::<PublishedSettingsRow>()
    .await
    .map_err(unavailable)?;
    let mut eligible = HashSet::new();
    for row in published_rows {
        if draft_approved.contains(&row.asset_id) && settings_approval(&row.settings_snapshot) {
            eligible.insert(row.asset_id);
        }
    }
    Ok(eligible)
}

pub async fn overview(
    auth: &AuthUser,
    project_id: Option<&str>,
    days: Option<&str>,
    timezone: Option<&str>,
) -> Result<ResponseOverviewDto, AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }

    let project_filter = parse_project_filter(project_id)?;
    let days = parse_days(days)?;
    let timezone = parse_timezone(timezone)?;
    let workspace_id = auth.workspace_id;
    let project_ids = scoped_project_ids(auth, project_filter).await?;

    let pages_enabled = workspace_settings::is_feature_enabled(workspace_id, "pages")
        .await
        .map_err(unavailable)?;
    let links_enabled = workspace_settings::is_feature_enabled(workspace_id, "links")
        .await
        .map_err(unavailable)?;

    let now = laravel::now();
    let data_as_of = now.timestamp();
    let today = now.in_tz(&timezone).map_err(unavailable)?.date();
    let bucket_total = usize::try_from(days * 2).unwrap_or(60);
    let bucket_span = i64::try_from(bucket_total.saturating_sub(1)).unwrap_or(59);
    let start_date = today.minus(bucket_span.days());
    let end_date = today.plus(1.days());
    let range_start = local_midnight(start_date, &timezone)?;
    let range_end = local_midnight(end_date, &timezone)?;

    let mut buckets = Vec::with_capacity(bucket_total);
    let mut bucket_index = HashMap::with_capacity(bucket_total);
    let mut cursor = start_date;
    for _ in 0..bucket_total {
        let key = cursor.format("%Y-%m-%d");
        bucket_index.insert(key.clone(), buckets.len());
        buckets.push(OverviewBucketDto {
            date: key,
            views: 0,
            responses: 0,
            clicks: 0,
        });
        cursor = cursor.plus(1.days());
    }

    let page_ids: Vec<Uuid> = if pages_enabled && !project_ids.is_empty() {
        let scoped_projects = project_ids.clone();
        db::query!(
            "SELECT id FROM assets
             WHERE workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL
               AND project_id IN ({...scoped_projects})
             ORDER BY id ASC"
        )
        .select_as::<Uuid>()
        .await
        .map_err(unavailable)?
    } else {
        Vec::new()
    };

    let can_approve = auth.has_permission(PERM_APPROVE);
    let mut page_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut page_pending_counts: BTreeMap<String, i64> = BTreeMap::new();
    for page_id in &page_ids {
        let key = page_id.to_string();
        page_counts.insert(key.clone(), 0);
        page_pending_counts.insert(key, 0);
    }

    if !page_ids.is_empty() {
        let eligible_page_ids = approval_eligible_pages(&page_ids).await?;

        let page_scope = page_ids.clone();
        let status_rows = db::query!(
            "SELECT asset_id, status, CAST(count(*) AS bigint) AS count
             FROM submissions
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_scope}) AND is_sample = false
             GROUP BY asset_id, status"
        )
        .select_as::<SubmissionStatusCountRow>()
        .await
        .map_err(unavailable)?;
        for row in status_rows {
            let key = row.asset_id.to_string();
            if let Some(total) = page_counts.get_mut(&key) {
                *total = total.saturating_add(row.count);
            }
            if can_approve
                && eligible_page_ids.contains(&row.asset_id)
                && status_category(&row.status) == "pending"
                && let Some(pending) = page_pending_counts.get_mut(&key)
            {
                *pending = pending.saturating_add(row.count);
            }
        }

        let page_scope = page_ids.clone();
        let response_rows = db::query!(
            "SELECT created_at FROM submissions
             WHERE workspace_id = {workspace_id} AND asset_id IN ({...page_scope}) AND is_sample = false
               AND created_at >= {range_start} AND created_at < {range_end}"
        )
        .select_as::<CreatedAtRow>()
        .await
        .map_err(unavailable)?;
        for row in response_rows {
            add_to_bucket(&mut buckets, &bucket_index, row.created_at, &timezone, |bucket| {
                bucket.responses = bucket.responses.saturating_add(1);
            });
        }
    }

    if links_enabled && !project_ids.is_empty() {
        let scoped_projects = project_ids.clone();
        let traffic_rows = db::query!(
            "SELECT te.event_type, te.created_at
             FROM traffic_events te
             JOIN assets a ON a.id = te.asset_id
             WHERE te.workspace_id = {workspace_id}
               AND a.workspace_id = {workspace_id}
               AND a.type = 'link' AND a.deleted_at IS NULL
               AND a.project_id IN ({...scoped_projects})
               AND te.event_type IN ('view', 'click', 'redirect')
               AND COALESCE(te.source, 'real') <> 'sample'
               AND te.created_at >= {range_start} AND te.created_at < {range_end}"
        )
        .select_as::<TrafficEventRow>()
        .await
        .map_err(unavailable)?;
        for row in traffic_rows {
            let is_view = row.event_type == "view";
            let is_click = row.event_type == "click" || row.event_type == "redirect";
            if !is_view && !is_click {
                continue;
            }
            add_to_bucket(&mut buckets, &bucket_index, row.created_at, &timezone, |bucket| {
                if is_view {
                    bucket.views = bucket.views.saturating_add(1);
                } else {
                    bucket.clicks = bucket.clicks.saturating_add(1);
                }
            });
        }
    }

    let total_responses = page_counts.values().copied().fold(0_i64, i64::saturating_add);
    let actionable_pending = if can_approve {
        page_pending_counts.values().copied().fold(0_i64, i64::saturating_add)
    } else {
        0
    };

    Ok(ResponseOverviewDto {
        total_responses,
        actionable_pending,
        page_counts,
        page_pending_counts,
        time_series: buckets,
        data_as_of,
        timezone,
    })
}

pub async fn analytics_projects(auth: &AuthUser) -> Result<Vec<AnalyticsProjectDto>, AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT id, name FROM projects
         WHERE workspace_id = {workspace_id} AND is_archived = false
         ORDER BY lower(name) ASC, name ASC, id ASC"
    )
    .select_as::<ProjectNameRow>()
    .await?;
    Ok(rows
        .into_iter()
        .filter(|row| auth.can_access_project(row.id))
        .map(|row| AnalyticsProjectDto {
            id: row.id,
            name: row.name,
        })
        .collect())
}

pub async fn page_summaries(
    workspace_id: Uuid,
    overview: &ResponseOverviewDto,
) -> Result<Vec<AnalyticsPageSummaryDto>, AppError> {
    let page_ids: Vec<Uuid> = overview
        .page_counts
        .keys()
        .filter_map(|key| Uuid::parse_str(key).ok())
        .collect();
    if page_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = db::query!(
        "SELECT id, title, slug FROM assets
         WHERE workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL
           AND id IN ({...page_ids})
         ORDER BY lower(title) ASC, title ASC, id ASC"
    )
    .select_as::<PageSummaryRow>()
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let key = row.id.to_string();
            AnalyticsPageSummaryDto {
                asset_id: row.id,
                title: row.title,
                slug: row.slug,
                responses: overview.page_counts.get(&key).copied().unwrap_or(0),
                pending: overview.page_pending_counts.get(&key).copied().unwrap_or(0),
            }
        })
        .collect())
}

pub fn resolve_filters(
    project_id: Option<&str>,
    days: Option<&str>,
    timezone: Option<&str>,
) -> Result<OverviewFiltersDto, AppError> {
    Ok(OverviewFiltersDto {
        project_id: parse_project_filter(project_id)?,
        days: parse_days(days)?,
        timezone: parse_timezone(timezone)?,
    })
}

pub fn fallback_snapshot(
    project_id: Option<&str>,
    days: Option<&str>,
    timezone: Option<&str>,
    keep_project: bool,
) -> (ResponseOverviewDto, OverviewFiltersDto) {
    let filter_project = if keep_project {
        parse_project_filter(project_id).ok().flatten()
    } else {
        None
    };
    let filter_days = parse_days(days).unwrap_or(DEFAULT_DAYS);
    let filter_timezone = parse_timezone(timezone).unwrap_or_else(|_| DEFAULT_TIMEZONE.to_owned());
    let overview = ResponseOverviewDto {
        total_responses: 0,
        actionable_pending: 0,
        page_counts: BTreeMap::new(),
        page_pending_counts: BTreeMap::new(),
        time_series: Vec::new(),
        data_as_of: laravel::now().timestamp(),
        timezone: DEFAULT_TIMEZONE.to_owned(),
    };
    let filters = OverviewFiltersDto {
        project_id: filter_project,
        days: filter_days,
        timezone: filter_timezone,
    };
    (overview, filters)
}

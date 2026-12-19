use std::collections::HashSet;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::tz::TimeZone;
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::auth::{AuthUser, PERM_SETTINGS};
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::ticket_sla::ServiceCalendarDto;
use crate::services::message_templates;
use crate::services::notifications;
use crate::services::pages::StoredPageSettings;
use crate::support::AppError;

const MAX_CALENDAR_BODY_BYTES: usize = 16_384;
const MAX_HOLIDAYS: usize = 366;
const PURPOSE_SLA_ESCALATION: &str = "sla_escalation";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleSla {
    pub target_hours: i64,
    pub elapsed_minutes: i64,
    pub remaining_minutes: i64,
    pub status: &'static str,
    pub should_escalate: bool,
    pub due_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct CalendarRow {
    ticket_sla_calendar: Option<String>,
    timezone: String,
}

#[derive(db::FromRow)]
struct SlaPageRow {
    asset_id: Uuid,
    workspace_id: Uuid,
    title: String,
    settings: String,
}

#[derive(db::FromRow)]
struct SlaSubmissionRow {
    id: Uuid,
    receipt_number: String,
    status: String,
    created_at: Timestamp,
    assigned_officer_name: Option<String>,
}

pub fn check_simple_sla(created_at: Timestamp, now: Timestamp, sla_hours: i64, escalation_hours: i64) -> SimpleSla {
    if sla_hours <= 0 {
        return SimpleSla {
            target_hours: 0,
            elapsed_minutes: 0,
            remaining_minutes: 0,
            status: "normal",
            should_escalate: false,
            due_at: None,
        };
    }
    let elapsed_minutes = (now.as_second() - created_at.as_second()) / 60;
    let budget_minutes = sla_hours.saturating_mul(60);
    let remaining_minutes = budget_minutes - elapsed_minutes;
    let status = if elapsed_minutes >= budget_minutes {
        "breached"
    } else if elapsed_minutes.saturating_mul(10) >= budget_minutes.saturating_mul(7) {
        "warning"
    } else {
        "normal"
    };
    let should_escalate = if escalation_hours > 0 {
        elapsed_minutes >= escalation_hours.saturating_mul(60)
    } else {
        elapsed_minutes >= budget_minutes
    };
    SimpleSla {
        target_hours: sla_hours,
        elapsed_minutes,
        remaining_minutes,
        status,
        should_escalate,
        due_at: Some(created_at.plus(sla_hours.hours())),
    }
}

fn normalize_calendar(calendar: &ServiceCalendarDto) -> ServiceCalendarDto {
    ServiceCalendarDto {
        enabled: calendar.enabled,
        timezone: calendar.timezone.trim().to_owned(),
        weekdays: calendar.weekdays.clone(),
        opens: calendar.opens.trim().to_owned(),
        closes: calendar.closes.trim().to_owned(),
        holidays: calendar
            .holidays
            .iter()
            .map(|holiday| holiday.trim().to_owned())
            .collect(),
    }
}

fn valid_hhmm(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return false;
    }
    if !bytes[..2].iter().all(u8::is_ascii_digit) || !bytes[3..].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let Ok(hours) = value[..2].parse::<u8>() else {
        return false;
    };
    let Ok(minutes) = value[3..].parse::<u8>() else {
        return false;
    };
    hours <= 23 && minutes <= 59
}

fn valid_holiday(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    value.parse::<laravel::time::civil::Date>().is_ok()
}

pub fn validate_service_calendar(calendar: &ServiceCalendarDto) -> Result<(), AppError> {
    if !calendar.enabled {
        return Ok(());
    }
    if TimeZone::get(calendar.timezone.trim()).is_err() {
        return Err(AppError::InvalidCalendar);
    }
    if !valid_hhmm(calendar.opens.trim()) || !valid_hhmm(calendar.closes.trim()) {
        return Err(AppError::InvalidCalendar);
    }
    if calendar.opens.trim() >= calendar.closes.trim() {
        return Err(AppError::InvalidCalendar);
    }
    if calendar.weekdays.is_empty() || calendar.weekdays.len() > 7 {
        return Err(AppError::InvalidCalendar);
    }
    let mut seen = HashSet::new();
    for weekday in &calendar.weekdays {
        if !(0..=6).contains(weekday) || !seen.insert(*weekday) {
            return Err(AppError::InvalidCalendar);
        }
    }
    if calendar.holidays.len() > MAX_HOLIDAYS {
        return Err(AppError::InvalidCalendar);
    }
    for holiday in &calendar.holidays {
        if !valid_holiday(holiday.trim()) {
            return Err(AppError::InvalidCalendar);
        }
    }
    Ok(())
}

pub async fn get_service_calendar(auth: &AuthUser) -> Result<ServiceCalendarDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let row: Option<CalendarRow> = db::query!(
        "SELECT ticket_sla_calendar::text AS ticket_sla_calendar, timezone
         FROM workspaces
         WHERE id = {workspace_id}"
    )
    .select_one_as::<CalendarRow>()
    .await
    .map_err(|error| {
        tracing::error!(%error, "ticket SLA calendar could not be loaded");
        AppError::CalendarUnavailable
    })?;
    let Some(row) = row else {
        return Err(AppError::CalendarUnavailable);
    };
    match row.ticket_sla_calendar {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str::<ServiceCalendarDto>(&raw).map_err(|error| {
            tracing::error!(%error, "stored ticket SLA calendar is invalid");
            AppError::CalendarUnavailable
        }),
        _ => Ok(ServiceCalendarDto::default_for_timezone(&row.timezone)),
    }
}

pub async fn set_service_calendar(auth: &AuthUser, body: &[u8]) -> Result<ServiceCalendarDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }
    if body.is_empty() || body.len() > MAX_CALENDAR_BODY_BYTES {
        return Err(AppError::InvalidCalendarRequest);
    }
    let decoded: ServiceCalendarDto = serde_json::from_slice(body).map_err(|_| AppError::InvalidCalendarRequest)?;
    let calendar = normalize_calendar(&decoded);
    validate_service_calendar(&calendar)?;
    let value = serde_json::to_value(&calendar).map_err(|_| AppError::InvalidCalendarRequest)?;
    let workspace_id = auth.workspace_id;
    let updated: Option<Uuid> = db::query!(
        "UPDATE workspaces
         SET ticket_sla_calendar = {value}, updated_at = now()
         WHERE id = {workspace_id}
         RETURNING id"
    )
    .update_returning_as::<Uuid>()
    .await
    .map_err(|error| {
        tracing::error!(%error, "ticket SLA calendar could not be saved");
        AppError::CalendarUnavailable
    })?;
    if updated.is_none() {
        return Err(AppError::CalendarUnavailable);
    }
    let _ = crate::services::audit::record_for(
        auth,
        "ticket_sla_calendar_updated",
        "workspace",
        &workspace_id.to_string(),
        serde_json::json!({ "enabled": calendar.enabled }),
    )
    .await;
    Ok(calendar)
}

#[allow(clippy::too_many_arguments)]
pub async fn maybe_escalate_submission(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    receipt_number: &str,
    status: &str,
    page_title: &str,
    assigned_officer_name: Option<&str>,
    sla: &SimpleSla,
    settings: &StoredPageSettings,
) -> bool {
    if !settings.enable_sla_tracking || !sla.should_escalate {
        return false;
    }
    if matches!(status, "approved" | "rejected") {
        return false;
    }
    let Some(recipient) = settings
        .escalate_to_email
        .as_deref()
        .map(str::trim)
        .filter(|value| notifications::validate_email(value))
    else {
        return false;
    };

    let claimed: Option<Uuid> = match db::query!(
        "UPDATE submissions
         SET sla_escalated_at = now()
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND sla_escalated_at IS NULL AND anonymized_at IS NULL AND is_sample = false
           AND status NOT IN ('approved', 'rejected')
         RETURNING id"
    )
    .update_returning_as::<Uuid>()
    .await
    {
        Ok(claimed) => claimed,
        Err(error) => {
            tracing::warn!(%error, "SLA escalation claim failed");
            return false;
        }
    };
    if claimed.is_none() {
        return false;
    }

    let status_label = if sla.status == "breached" {
        "Terlambat (melewati target SLA)"
    } else {
        "Peringatan SLA"
    };
    let due_label = sla
        .due_at
        .map(|at| at.format("%Y-%m-%d %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| "-".to_owned());
    let officer = assigned_officer_name
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("-");
    let link = notifications::absolute_app_url(&format!("/responses?asset={asset_id}&submission={submission_id}"));
    let subject = notifications::sanitize_subject(&format!(
        "Peringatan SLA: {} (#{})",
        page_title.trim(),
        receipt_number.trim()
    ));
    let body_text = format!(
        "Halo,\n\nPermintaan {} (#{}) memerlukan tindak lanjut.\nStatus SLA: {}\nTarget SLA: {} jam\nTerpakai: {} menit\nSisa: {} menit\nJatuh tempo: {}\nPetugas: {}\n\nTinjau permintaan: {}",
        page_title.trim(),
        receipt_number.trim(),
        status_label,
        sla.target_hours,
        sla.elapsed_minutes,
        sla.remaining_minutes,
        due_label,
        officer,
        link
    );
    let input = EnqueueEmailInput {
        recipient: recipient.to_owned(),
        subject,
        body_html: message_templates::render_email_html(&body_text),
        body_text: Some(body_text),
        purpose: Some(PURPOSE_SLA_ESCALATION.to_owned()),
    };
    if let Err(error) = notifications::enqueue_for_workspace(workspace_id, None, input).await {
        tracing::warn!(%error, "SLA escalation email could not be enqueued");
        let _ = db::query!(
            "UPDATE submissions
             SET sla_escalated_at = NULL
             WHERE id = {submission_id} AND workspace_id = {workspace_id}"
        )
        .update()
        .await;
        return false;
    }
    true
}

pub async fn dispatch_due_sla_alerts() -> Result<usize, AppError> {
    let pages: Vec<SlaPageRow> = db::query!(
        "SELECT a.id AS asset_id, a.workspace_id, a.title, d.settings::text AS settings
         FROM assets a
         JOIN asset_drafts d ON d.asset_id = a.id
         WHERE a.type = 'page' AND a.deleted_at IS NULL"
    )
    .select_as::<SlaPageRow>()
    .await?;

    let now = laravel::now().timestamp();
    let mut dispatched = 0usize;
    for page in pages {
        let Ok(settings) = serde_json::from_str::<StoredPageSettings>(&page.settings) else {
            continue;
        };
        if !settings.enable_sla_tracking {
            continue;
        }
        if settings
            .escalate_to_email
            .as_deref()
            .map(str::trim)
            .is_none_or(|value| !notifications::validate_email(value))
        {
            continue;
        }
        let workspace_id = page.workspace_id;
        let asset_id = page.asset_id;
        let rows: Vec<SlaSubmissionRow> = db::query!(
            "SELECT id, receipt_number, status, created_at, assigned_officer_name
             FROM submissions
             WHERE asset_id = {asset_id} AND workspace_id = {workspace_id}
               AND sla_escalated_at IS NULL AND anonymized_at IS NULL AND is_sample = false
               AND status NOT IN ('approved', 'rejected')"
        )
        .select_as::<SlaSubmissionRow>()
        .await?;
        for row in rows {
            let sla = check_simple_sla(
                row.created_at,
                now,
                settings.sla_hours,
                settings.escalation_timeout_hours,
            );
            if maybe_escalate_submission(
                workspace_id,
                asset_id,
                row.id,
                &row.receipt_number,
                &row.status,
                &page.title,
                row.assigned_officer_name.as_deref(),
                &sla,
                &settings,
            )
            .await
            {
                dispatched += 1;
            }
        }
    }
    Ok(dispatched)
}

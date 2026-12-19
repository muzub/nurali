use std::collections::HashSet;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::tz::TimeZone;
use laravel::time::{Dates, Timestamp, ToSpan, civil};

use crate::auth::{AuthUser, PERM_SETTINGS};
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::ticket_sla::{ServiceCalendarDto, TicketSlaDto};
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlaEventInput {
    pub at: Timestamp,
    pub mode: String,
    pub sla_until: Option<Timestamp>,
}

pub struct TicketSlaEvaluation<'a> {
    pub target_hours: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Timestamp,
    pub now: Timestamp,
    pub final_status: bool,
    pub calendar: &'a ServiceCalendarDto,
    pub timeline: &'a [SlaEventInput],
}

pub struct TicketSlaSubject<'a> {
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    pub submission_id: Uuid,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub status: &'a str,
    pub review_stage: &'a str,
}

#[derive(Debug, Clone)]
struct ValidServiceCalendar {
    timezone: String,
    weekdays: HashSet<i64>,
    holidays: HashSet<String>,
    opens_minutes: i64,
    closes_minutes: i64,
}

#[derive(Debug, Clone)]
struct ServiceClock {
    calendar: Option<ValidServiceCalendar>,
}

fn parse_hhmm_minutes(value: &str) -> Option<i64> {
    if !valid_hhmm(value) {
        return None;
    }
    let hours = value[..2].parse::<i64>().ok()?;
    let minutes = value[3..].parse::<i64>().ok()?;
    Some(hours * 60 + minutes)
}

impl ValidServiceCalendar {
    fn is_service_day(&self, date: civil::Date) -> bool {
        let weekday = i64::from(date.weekday().to_sunday_zero_offset());
        if !self.weekdays.contains(&weekday) {
            return false;
        }
        if self.holidays.is_empty() {
            return true;
        }
        !self.holidays.contains(&date.format("%Y-%m-%d").to_string())
    }

    fn local_timestamp(&self, date: civil::Date, minutes: i64) -> Option<Timestamp> {
        let hour = i8::try_from(minutes / 60).ok()?;
        let minute = i8::try_from(minutes % 60).ok()?;
        date.at(hour, minute, 0, 0)
            .in_tz(&self.timezone)
            .ok()
            .map(|zoned| zoned.timestamp())
    }
}

impl ServiceClock {
    fn new(calendar: &ServiceCalendarDto) -> Self {
        if !calendar.enabled || validate_service_calendar(calendar).is_err() {
            return Self { calendar: None };
        }
        let opens_minutes = parse_hhmm_minutes(calendar.opens.trim());
        let closes_minutes = parse_hhmm_minutes(calendar.closes.trim());
        let timezone = calendar.timezone.trim().to_owned();
        let (Some(opens_minutes), Some(closes_minutes)) = (opens_minutes, closes_minutes) else {
            return Self { calendar: None };
        };
        if TimeZone::get(&timezone).is_err() || opens_minutes >= closes_minutes {
            return Self { calendar: None };
        }
        let weekdays = calendar.weekdays.iter().copied().collect::<HashSet<_>>();
        let holidays = calendar
            .holidays
            .iter()
            .map(|holiday| holiday.trim().to_owned())
            .filter(|holiday| !holiday.is_empty())
            .collect::<HashSet<_>>();
        Self {
            calendar: Some(ValidServiceCalendar {
                timezone,
                weekdays,
                holidays,
                opens_minutes,
                closes_minutes,
            }),
        }
    }

    fn elapsed_seconds(&self, start: Timestamp, end: Timestamp) -> i64 {
        let start_second = start.as_second();
        let end_second = end.as_second();
        if end_second <= start_second {
            return 0;
        }
        let Some(calendar) = &self.calendar else {
            return end_second - start_second;
        };
        let (Ok(start_local), Ok(end_local)) = (start.in_tz(&calendar.timezone), end.in_tz(&calendar.timezone)) else {
            return end_second - start_second;
        };
        let end_date = end_local.date();
        let mut date = start_local.date();
        let mut total = 0i64;
        for _ in 0..20_000 {
            if date > end_date {
                break;
            }
            if calendar.is_service_day(date)
                && let (Some(open), Some(close)) = (
                    calendar.local_timestamp(date, calendar.opens_minutes),
                    calendar.local_timestamp(date, calendar.closes_minutes),
                )
            {
                let segment_start = start_second.max(open.as_second());
                let segment_end = end_second.min(close.as_second());
                if segment_end > segment_start {
                    total += segment_end - segment_start;
                }
            }
            let Ok(next) = date.tomorrow() else {
                break;
            };
            date = next;
        }
        total
    }

    fn advance(&self, start: Timestamp, remaining_seconds: i64) -> Option<Timestamp> {
        if remaining_seconds <= 0 {
            return Some(start);
        }
        let Some(calendar) = &self.calendar else {
            return Some(start.plus(remaining_seconds.seconds()));
        };
        let start_local = start.in_tz(&calendar.timezone).ok()?;
        let mut date = start_local.date();
        let mut remaining = remaining_seconds;
        for _ in 0..4000 {
            if calendar.is_service_day(date)
                && let (Some(open), Some(close)) = (
                    calendar.local_timestamp(date, calendar.opens_minutes),
                    calendar.local_timestamp(date, calendar.closes_minutes),
                )
            {
                let segment_start = if start > open { start } else { open };
                let close_second = close.as_second();
                let segment_start_second = segment_start.as_second();
                if close_second > segment_start_second {
                    let available = close_second - segment_start_second;
                    if remaining <= available {
                        return Some(segment_start.plus(remaining.seconds()));
                    }
                    remaining -= available;
                }
            }
            date = date.tomorrow().ok()?;
        }
        None
    }
}

fn accumulate_service_time(
    elapsed: i64,
    clock: &ServiceClock,
    mode: &str,
    until: Option<Timestamp>,
    start: Timestamp,
    end: Timestamp,
) -> i64 {
    if end <= start {
        return elapsed;
    }
    match mode {
        "running" => elapsed + clock.elapsed_seconds(start, end),
        "paused" => match until {
            Some(pause_until) => {
                let resume_at = start.max(pause_until);
                if resume_at < end {
                    elapsed + clock.elapsed_seconds(resume_at, end)
                } else {
                    elapsed
                }
            }
            None => elapsed,
        },
        _ => elapsed,
    }
}

pub fn is_final_sla_status(status: &str, review_stage: &str) -> bool {
    matches!(status.trim(), "approved" | "rejected")
        || matches!(review_stage.trim(), "approved" | "rejected" | "reviewed")
}

pub fn evaluate_ticket_sla(input: &TicketSlaEvaluation<'_>) -> Option<TicketSlaDto> {
    if !(1..=720).contains(&input.target_hours) {
        return None;
    }
    let created_at = input.created_at?;
    let now = input.now;
    let clock = ServiceClock::new(input.calendar);
    let mut mode = "running".to_owned();
    let mut until: Option<Timestamp> = None;
    let mut cursor = created_at;
    let mut elapsed_seconds = 0i64;

    for event in input.timeline {
        let event_mode = event.mode.trim();
        if !matches!(event_mode, "running" | "paused" | "stopped") {
            continue;
        }
        if event.at < cursor || event.at > now {
            continue;
        }
        elapsed_seconds = accumulate_service_time(elapsed_seconds, &clock, &mode, until, cursor, event.at);
        cursor = event.at;
        mode = event_mode.to_owned();
        until = if mode == "paused" { event.sla_until } else { None };
    }

    if input.final_status && mode == "running" && cursor <= input.updated_at && input.updated_at < now {
        elapsed_seconds += clock.elapsed_seconds(cursor, input.updated_at);
        cursor = input.updated_at;
        mode = "stopped".to_owned();
        until = None;
    }

    match mode.as_str() {
        "running" => {
            if cursor < now {
                elapsed_seconds += clock.elapsed_seconds(cursor, now);
            }
        }
        "paused" => {
            if let Some(pause_until) = until {
                let resume_at = cursor.max(pause_until);
                if resume_at < now {
                    elapsed_seconds += clock.elapsed_seconds(resume_at, now);
                    mode = "running".to_owned();
                }
            }
        }
        _ => {}
    }

    let elapsed_minutes = elapsed_seconds.max(0) / 60;
    let budget_minutes = input.target_hours.saturating_mul(60);
    let status = if elapsed_minutes >= budget_minutes {
        "breached"
    } else if elapsed_minutes.saturating_mul(100) >= budget_minutes.saturating_mul(80) {
        "warning"
    } else {
        "normal"
    };
    let due_at = if mode == "running" && elapsed_seconds < budget_minutes.saturating_mul(60) {
        let remaining_seconds = budget_minutes.saturating_mul(60) - elapsed_seconds;
        clock.advance(now, remaining_seconds)
    } else {
        None
    };
    Some(TicketSlaDto {
        target_hours: input.target_hours,
        elapsed_minutes,
        mode,
        status: status.to_owned(),
        due_at,
    })
}

#[derive(db::FromRow)]
struct WorkspaceCalendarRow {
    ticket_sla_calendar: Option<String>,
    timezone: String,
}

async fn load_workspace_calendar(workspace_id: Uuid) -> ServiceCalendarDto {
    let row: Option<WorkspaceCalendarRow> = db::query!(
        "SELECT ticket_sla_calendar::text AS ticket_sla_calendar, timezone
         FROM workspaces
         WHERE id = {workspace_id}"
    )
    .select_one_as::<WorkspaceCalendarRow>()
    .await
    .ok()
    .flatten();
    match row {
        Some(row) => match row.ticket_sla_calendar {
            Some(raw) if !raw.trim().is_empty() => serde_json::from_str::<ServiceCalendarDto>(&raw)
                .unwrap_or_else(|_| ServiceCalendarDto::default_for_timezone(&row.timezone)),
            _ => ServiceCalendarDto::default_for_timezone(&row.timezone),
        },
        None => ServiceCalendarDto::default(),
    }
}

#[derive(db::FromRow)]
struct SlaEventRow {
    created_at: Timestamp,
    sla_mode: String,
    sla_until: Option<Timestamp>,
}

async fn load_timeline(submission_id: Uuid) -> Vec<SlaEventInput> {
    let rows: Vec<SlaEventRow> = db::query!(
        "SELECT created_at, sla_mode, sla_until
         FROM submission_sla_events
         WHERE submission_id = {submission_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<SlaEventRow>()
    .await
    .unwrap_or_default();
    rows.into_iter()
        .map(|row| SlaEventInput {
            at: row.created_at,
            mode: row.sla_mode,
            sla_until: row.sla_until,
        })
        .collect()
}

#[derive(db::FromRow)]
struct DraftSettingsRow {
    settings: String,
}

async fn load_page_settings(asset_id: Uuid) -> Option<StoredPageSettings> {
    let row = db::query!("SELECT settings::text AS settings FROM asset_drafts WHERE asset_id = {asset_id}")
        .select_one_as::<DraftSettingsRow>()
        .await
        .ok()
        .flatten()?;
    serde_json::from_str::<StoredPageSettings>(&row.settings).ok()
}

pub async fn evaluate_clock_for_subject(
    subject: &TicketSlaSubject<'_>,
    settings: Option<&StoredPageSettings>,
    now: Timestamp,
) -> Option<TicketSlaDto> {
    let target_hours = match settings {
        Some(settings) if settings.enable_sla_tracking => settings.sla_hours,
        _ => return None,
    };
    if !(1..=720).contains(&target_hours) {
        return None;
    }
    let calendar = load_workspace_calendar(subject.workspace_id).await;
    let timeline = load_timeline(subject.submission_id).await;
    let evaluation = TicketSlaEvaluation {
        target_hours,
        created_at: Some(subject.created_at),
        updated_at: subject.updated_at,
        now,
        final_status: is_final_sla_status(subject.status, subject.review_stage),
        calendar: &calendar,
        timeline: &timeline,
    };
    evaluate_ticket_sla(&evaluation)
}

#[derive(db::FromRow)]
struct SubmissionClockRow {
    created_at: Timestamp,
    updated_at: Timestamp,
    status: String,
    review_stage: String,
}

pub async fn evaluate_ticket_sla_for_submission(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Option<TicketSlaDto> {
    let row: Option<SubmissionClockRow> = db::query!(
        "SELECT created_at, updated_at, status, review_stage
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<SubmissionClockRow>()
    .await
    .ok()
    .flatten();
    let row = row?;
    let settings = load_page_settings(asset_id).await?;
    let subject = TicketSlaSubject {
        workspace_id,
        asset_id,
        submission_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
        status: &row.status,
        review_stage: &row.review_stage,
    };
    evaluate_clock_for_subject(&subject, Some(&settings), laravel::now().timestamp()).await
}

#[derive(db::FromRow)]
struct SlaStateRow {
    status: String,
    review_stage: String,
    stage_tag_id: Option<Uuid>,
}

#[derive(db::FromRow)]
struct LastSlaEventRow {
    sla_mode: String,
    sla_until: Option<Timestamp>,
}

pub async fn record_ticket_sla_state(workspace_id: Uuid, asset_id: Uuid, submission_id: Uuid) -> Result<(), AppError> {
    let state: Option<SlaStateRow> = db::query!(
        "SELECT status, review_stage, stage_tag_id
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<SlaStateRow>()
    .await?;
    let Some(state) = state else {
        return Ok(());
    };
    let now = laravel::now().timestamp();
    let mut desired_mode = "running";
    let mut desired_until: Option<Timestamp> = None;
    if is_final_sla_status(&state.status, &state.review_stage) {
        desired_mode = "stopped";
    } else if let Some(tag_id) = state.stage_tag_id {
        let pause_enabled: Option<bool> = db::query!(
            "SELECT pause_sla FROM stage_tags
             WHERE id = {tag_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}"
        )
        .scalar::<bool>()
        .await?;
        if pause_enabled.unwrap_or(false) {
            let latest_expiry: Option<Timestamp> = db::query!(
                "SELECT expires_at FROM submission_clarifications
                 WHERE submission_id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                   AND status = 'pending' AND expires_at > {now}
                 ORDER BY expires_at DESC
                 LIMIT 1"
            )
            .select_one_as::<Timestamp>()
            .await?;
            if let Some(expiry) = latest_expiry {
                desired_mode = "paused";
                desired_until = Some(expiry);
            }
        }
    }
    let last: Option<LastSlaEventRow> = db::query!(
        "SELECT sla_mode, sla_until
         FROM submission_sla_events
         WHERE submission_id = {submission_id}
         ORDER BY created_at DESC, id DESC
         LIMIT 1"
    )
    .select_one_as::<LastSlaEventRow>()
    .await?;
    let unchanged = match &last {
        None => desired_mode == "running",
        Some(last) => {
            last.sla_mode == desired_mode
                && (desired_mode != "paused"
                    || match (last.sla_until, desired_until) {
                        (Some(left), Some(right)) => left.as_second() == right.as_second(),
                        (None, None) => true,
                        _ => false,
                    })
        }
    };
    if unchanged {
        return Ok(());
    }
    let event_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO submission_sla_events
         (id, workspace_id, asset_id, submission_id, sla_mode, sla_until, created_at)
         VALUES ({event_id}, {workspace_id}, {asset_id}, {submission_id}, {desired_mode}, {desired_until}, {now})"
    )
    .insert()
    .await?;
    Ok(())
}

pub async fn sync_ticket_sla_state(workspace_id: Uuid, asset_id: Uuid, submission_id: Uuid) {
    if let Err(error) = record_ticket_sla_state(workspace_id, asset_id, submission_id).await {
        tracing::warn!(%error, "ticket SLA state event could not be recorded");
    }
}

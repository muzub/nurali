use laravel::db;
use laravel::hash;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_CHECKIN, PERM_RESPONSES};
use crate::dto::checkin::{
    CheckInResultDto, CheckinEventDto, PublicReceiptVerificationDto, PublicTicketVerificationDto, RevokeTicketResultDto,
};
use crate::services::pages::{self, StoredPageSettings};
use crate::services::{audit, workspace_settings};
use crate::support::AppError;

const CHECKIN_RATE_LIMIT_PER_MINUTE: u32 = 30;

pub fn checkin_pin_input(pin: &str) -> String {
    format!("nuralink-checkin-pin-v1:{pin}")
}

pub fn checkin_pin_format_valid(pin: &str) -> bool {
    (4..=6).contains(&pin.len()) && pin.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn pin_expiry_is_valid(expires_at: Option<&str>, now: Timestamp) -> bool {
    let Some(raw) = expires_at.map(str::trim).filter(|value| !value.is_empty()) else {
        return false;
    };
    match raw.parse::<Timestamp>() {
        Ok(expiry) => expiry > now,
        Err(_) => false,
    }
}

pub async fn verify_checkin_pin(pin: &str, settings: &StoredPageSettings, now: Timestamp) -> bool {
    if !checkin_pin_format_valid(pin) {
        return false;
    }
    if !pin_expiry_is_valid(settings.pin_expires.as_deref(), now) {
        return false;
    }
    let Some(stored_hash) = settings
        .checkin_pin_hash
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return false;
    };
    hash::check(&checkin_pin_input(pin), stored_hash).await
}

pub fn check_in_eligible(approval_required: bool, status: &str) -> bool {
    status == "approved" || (!approval_required && status == "pending")
}

pub fn hash_ticket_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[derive(db::FromRow)]
struct PublicPageRow {
    asset_id: Uuid,
    title: String,
    slug: String,
}

#[derive(db::FromRow)]
struct VerificationRow {
    receipt_number: String,
    version: i32,
    status: String,
    created_at: Timestamp,
}

async fn find_public_page(slug: &str) -> Result<Option<PublicPageRow>, AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Ok(None);
    }
    let row: Option<PublicPageRow> = db::query!(
        "SELECT v.asset_id, v.title, v.slug
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND a.deleted_at IS NULL AND a.type = 'page'
           AND a.status = 'Published'
         ORDER BY v.published_at DESC, v.id DESC
         LIMIT 1"
    )
    .select_one_as::<PublicPageRow>()
    .await?;
    Ok(row)
}

fn verification_dto(page: PublicPageRow, row: VerificationRow) -> PublicReceiptVerificationDto {
    PublicReceiptVerificationDto {
        status_label: pages::status_label(&row.status),
        status_category: pages::status_category(&row.status),
        receipt_number: row.receipt_number,
        asset_title: page.title,
        slug: page.slug,
        version: row.version,
        status: row.status,
        submitted_at: row.created_at,
    }
}

pub async fn verify_public_receipt(slug: &str, receipt: &str) -> Result<PublicReceiptVerificationDto, AppError> {
    let page = match find_public_page(slug).await {
        Ok(page) => page.ok_or(AppError::ReceiptNotFound)?,
        Err(error) => {
            tracing::warn!(%error, "receipt verification page lookup failed");
            return Err(AppError::ReceiptNotFound);
        }
    };
    let receipt = receipt.trim();
    if receipt.is_empty() {
        return Err(AppError::ReceiptNotFound);
    }
    let asset_id = page.asset_id;
    let row: Option<VerificationRow> = db::query!(
        "SELECT receipt_number, version, status, created_at
         FROM submissions
         WHERE asset_id = {asset_id} AND receipt_number = {receipt}
           AND anonymized_at IS NULL AND ticket_revoked_at IS NULL
         LIMIT 1"
    )
    .select_one_as::<VerificationRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "receipt verification lookup failed");
        AppError::ReceiptNotFound
    })?;
    let row = row.ok_or(AppError::ReceiptNotFound)?;
    Ok(verification_dto(page, row))
}

pub async fn verify_public_ticket(slug: &str, token: &str) -> Result<PublicTicketVerificationDto, AppError> {
    let page = match find_public_page(slug).await {
        Ok(page) => page.ok_or(AppError::TicketNotFound)?,
        Err(error) => {
            tracing::warn!(%error, "ticket verification page lookup failed");
            return Err(AppError::TicketNotFound);
        }
    };
    let token = token.trim();
    if token.is_empty() {
        return Err(AppError::TicketNotFound);
    }
    let asset_id = page.asset_id;
    let ticket_hash = hash_ticket_token(token);
    let row: Option<VerificationRow> = db::query!(
        "SELECT receipt_number, version, status, created_at
         FROM submissions
         WHERE asset_id = {asset_id} AND (ticket_hash = {ticket_hash} OR ticket_token = {token})
           AND ticket_token IS NOT NULL AND ticket_token <> ''
           AND anonymized_at IS NULL AND ticket_revoked_at IS NULL
         LIMIT 1"
    )
    .select_one_as::<VerificationRow>()
    .await
    .map_err(|error| {
        tracing::warn!(%error, "ticket verification lookup failed");
        AppError::TicketNotFound
    })?;
    let row = row.ok_or(AppError::TicketNotFound)?;
    Ok(verification_dto(page, row))
}

fn checkin_db_error(error: laravel::Error) -> AppError {
    tracing::error!(%error, "check-in database operation failed");
    AppError::CheckinFailed
}

async fn feature_enabled(workspace_id: Uuid, key: &str) -> Result<bool, AppError> {
    workspace_settings::is_feature_enabled(workspace_id, key)
        .await
        .map_err(|error| {
            tracing::error!(%error, "workspace feature lookup failed");
            AppError::CheckinFailed
        })
}

fn revoke_db_error(error: laravel::Error) -> AppError {
    tracing::error!(%error, "ticket revoke database operation failed");
    AppError::TicketRevokeFailed
}

#[derive(db::FromRow)]
struct CheckinAssetRow {
    project_id: Option<Uuid>,
    asset_type: String,
    status: String,
}

async fn authorize_checkin(auth: &AuthUser, asset_id: Uuid) -> Result<(), AppError> {
    let workspace_id = auth.workspace_id;
    let asset: Option<CheckinAssetRow> = db::query!(
        "SELECT project_id, type AS asset_type, status
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<CheckinAssetRow>()
    .await
    .map_err(checkin_db_error)?;
    let Some(asset) = asset else {
        return Err(AppError::CheckinDisabled);
    };
    if asset.asset_type != "page" || asset.status != "Published" {
        return Err(AppError::CheckinDisabled);
    }
    if let Some(project_id) = asset.project_id
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::CheckinDisabled);
    }
    if !feature_enabled(workspace_id, "pages").await? {
        return Err(AppError::CheckinDisabled);
    }
    if !feature_enabled(workspace_id, "checkin").await? {
        return Err(AppError::CheckinDisabled);
    }
    let settings_snapshot: Option<String> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND status = 'active'
         ORDER BY published_at DESC, id DESC
         LIMIT 1"
    )
    .scalar::<String>()
    .await
    .map_err(checkin_db_error)?;
    let Some(settings_snapshot) = settings_snapshot else {
        return Err(AppError::CheckinDisabled);
    };
    let settings: StoredPageSettings =
        serde_json::from_str(&settings_snapshot).map_err(|_| AppError::CheckinDisabled)?;
    if !settings.ticket {
        return Err(AppError::CheckinDisabled);
    }
    let draft_settings: Option<String> =
        db::query!("SELECT settings::text AS settings FROM asset_drafts WHERE asset_id = {asset_id} LIMIT 1")
            .scalar::<String>()
            .await
            .map_err(checkin_db_error)?;
    let Some(draft_settings) = draft_settings else {
        return Err(AppError::CheckinDisabled);
    };
    let draft_settings: StoredPageSettings =
        serde_json::from_str(&draft_settings).map_err(|_| AppError::CheckinDisabled)?;
    if !draft_settings.ticket {
        return Err(AppError::CheckinDisabled);
    }
    Ok(())
}

async fn enforce_checkin_rate_limit(auth: &AuthUser, client_ip: &str) -> Result<(), AppError> {
    let key = format!("checkin:{}:{}", auth.id, client_ip.trim());
    match rate_limit::attempt(&key, Limit::per_minute(CHECKIN_RATE_LIMIT_PER_MINUTE)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => {
            tracing::warn!(%error, "check-in rate limiter unavailable");
            Err(AppError::RateLimitUnavailable)
        }
    }
}

#[derive(db::FromRow)]
struct CheckinSubmissionRow {
    id: Uuid,
    asset_id: Uuid,
    version: i32,
    status: String,
    ticket_revoked_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct OtherAssetRow {
    title: String,
    project_id: Option<Uuid>,
    owner_id: Uuid,
}

async fn resolve_ticket_submission(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Option<Uuid>,
    token: &str,
) -> Result<CheckinSubmissionRow, AppError> {
    let workspace_id = auth.workspace_id;
    let ticket_hash = hash_ticket_token(token);
    let found: Option<CheckinSubmissionRow> = db::query!(
        "SELECT id, asset_id, version, status, ticket_revoked_at
         FROM submissions
         WHERE workspace_id = {workspace_id}
           AND (ticket_hash = {ticket_hash} OR ticket_token = {token})
           AND ticket_token IS NOT NULL AND ticket_token <> ''
         LIMIT 1"
    )
    .select_one_as::<CheckinSubmissionRow>()
    .await
    .map_err(checkin_db_error)?;
    let Some(found) = found else {
        return Err(AppError::TicketNotFound);
    };
    if found.asset_id != asset_id {
        let other_asset_id = found.asset_id;
        let other: Option<OtherAssetRow> = db::query!(
            "SELECT title, project_id, owner_id
             FROM assets
             WHERE id = {other_asset_id} AND workspace_id = {workspace_id}
             LIMIT 1"
        )
        .select_one_as::<OtherAssetRow>()
        .await
        .map_err(checkin_db_error)?;
        let event_title = other.and_then(|other| {
            let accessible = match other.project_id {
                Some(project_id) => auth.can_access_project(project_id),
                None => auth.has_all_projects() || other.owner_id == auth.id,
            };
            accessible.then_some(other.title)
        });
        return Err(AppError::TicketEventMismatch {
            actual_asset_id: found.asset_id,
            event_title,
        });
    }
    if let Some(path_submission_id) = submission_id
        && path_submission_id != found.id
    {
        return Err(AppError::TicketNotFound);
    }
    if found.ticket_revoked_at.is_some() {
        return Err(AppError::TicketRevoked);
    }
    Ok(found)
}

async fn resolve_submission_by_id(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<CheckinSubmissionRow, AppError> {
    let workspace_id = auth.workspace_id;
    let row: Option<CheckinSubmissionRow> = db::query!(
        "SELECT id, asset_id, version, status, ticket_revoked_at
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<CheckinSubmissionRow>()
    .await
    .map_err(checkin_db_error)?;
    let Some(row) = row else {
        return Err(AppError::CheckinSubmissionNotFound);
    };
    if row.ticket_revoked_at.is_some() {
        return Err(AppError::TicketRevoked);
    }
    Ok(row)
}

#[derive(db::FromRow)]
struct SubmissionStateRow {
    checked_in_at: Option<Timestamp>,
    ticket_revoked_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct CheckedInAtRow {
    checked_in_at: Timestamp,
}

pub async fn check_in(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Option<Uuid>,
    ticket_token: Option<&str>,
    pin: &str,
    client_ip: &str,
) -> Result<CheckInResultDto, AppError> {
    if !auth.has_permission(PERM_CHECKIN) {
        return Err(AppError::Forbidden);
    }
    enforce_checkin_rate_limit(auth, client_ip).await?;
    authorize_checkin(auth, asset_id).await?;

    if pin.trim().is_empty() {
        return Err(AppError::ValidationFailed {
            field: "pin".to_owned(),
            message: "PIN is required.".to_owned(),
        });
    }
    let pin = pin.trim();
    let token = ticket_token.map(str::trim).filter(|value| !value.is_empty());
    let submission = match token {
        Some(token) => resolve_ticket_submission(auth, asset_id, submission_id, token).await?,
        None => {
            let Some(submission_id) = submission_id else {
                return Err(AppError::InvalidTicket);
            };
            resolve_submission_by_id(auth, asset_id, submission_id).await?
        }
    };

    let version = submission.version;
    let settings_snapshot: Option<String> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND version = {version}
         LIMIT 1"
    )
    .scalar::<String>()
    .await
    .map_err(checkin_db_error)?;
    let Some(settings_snapshot) = settings_snapshot else {
        return Err(AppError::TicketPolicyUnavailable);
    };
    let policy: StoredPageSettings =
        serde_json::from_str(&settings_snapshot).map_err(|_| AppError::TicketPolicyUnavailable)?;
    let now = laravel::now().timestamp();
    if !verify_checkin_pin(pin, &policy, now).await {
        return Err(AppError::CheckinPinInvalid);
    }
    if !policy.ticket {
        return Err(AppError::TicketPolicyUnavailable);
    }
    if !check_in_eligible(policy.approval, &submission.status) {
        return Err(AppError::NotApproved);
    }

    let workspace_id = auth.workspace_id;
    let submission_id = submission.id;
    let updated = db::query!(
        "UPDATE submissions
         SET checked_in_at = now(), updated_at = now()
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND checked_in_at IS NULL AND ticket_revoked_at IS NULL
         RETURNING checked_in_at"
    )
    .update_returning_as::<CheckedInAtRow>()
    .await;
    let checked_in_at = match updated {
        Ok(Some(row)) => row.checked_in_at,
        Ok(None) => {
            let current: Option<SubmissionStateRow> = db::query!(
                "SELECT checked_in_at, ticket_revoked_at
                 FROM submissions
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
            )
            .select_one_as::<SubmissionStateRow>()
            .await
            .map_err(checkin_db_error)?;
            let Some(current) = current else {
                return Err(AppError::CheckinSubmissionNotFound);
            };
            if current.ticket_revoked_at.is_some() {
                return Err(AppError::TicketRevoked);
            }
            if current.checked_in_at.is_some() {
                return Err(AppError::AlreadyCheckedIn);
            }
            return Err(AppError::NotApproved);
        }
        Err(error) => {
            tracing::error!(%error, "check-in update failed");
            return Err(AppError::CheckinFailed);
        }
    };

    if let Err(error) = audit::record_for(
        auth,
        "checkin_completed",
        "submission",
        &submission_id.to_string(),
        json!({
            "submission_id": submission_id,
            "asset_id": asset_id,
            "checked_in_at": checked_in_at,
        }),
    )
    .await
    {
        tracing::warn!(%error, "check-in audit event failed");
    }

    Ok(CheckInResultDto {
        success: true,
        submission_id,
        checked_in_at,
    })
}

#[derive(db::FromRow)]
struct RevokeAssetRow {
    project_id: Option<Uuid>,
}

#[derive(db::FromRow)]
struct RevokeSubmissionRow {
    ticket_hash: Option<String>,
    ticket_token: Option<String>,
    ticket_revoked_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct RevokedAtRow {
    ticket_revoked_at: Option<Timestamp>,
}

pub async fn revoke_ticket(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<RevokeTicketResultDto, AppError> {
    if !(auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_APPROVE)) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let asset: Option<RevokeAssetRow> = db::query!(
        "SELECT project_id
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<RevokeAssetRow>()
    .await
    .map_err(revoke_db_error)?;
    let Some(asset) = asset else {
        return Err(AppError::AssetNotFound);
    };
    if let Some(project_id) = asset.project_id
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }

    let row: Option<RevokeSubmissionRow> = db::query!(
        "SELECT ticket_hash, ticket_token, ticket_revoked_at
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<RevokeSubmissionRow>()
    .await
    .map_err(revoke_db_error)?;
    let Some(row) = row else {
        return Err(AppError::TicketNotFound);
    };
    let has_ticket = row.ticket_hash.as_deref().is_some_and(|value| !value.trim().is_empty())
        || row
            .ticket_token
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
    if !has_ticket {
        return Err(AppError::TicketNotFound);
    }
    if row.ticket_revoked_at.is_some() {
        return Err(AppError::TicketAlreadyRevoked);
    }

    let updated: Option<Timestamp> = db::query!(
        "UPDATE submissions
         SET ticket_revoked_at = now(), updated_at = now()
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
           AND ticket_revoked_at IS NULL
         RETURNING ticket_revoked_at"
    )
    .update_returning_as::<Timestamp>()
    .await
    .map_err(revoke_db_error)?;
    if updated.is_none() {
        let current: Option<RevokedAtRow> = db::query!(
            "SELECT ticket_revoked_at
             FROM submissions
             WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
        )
        .select_one_as::<RevokedAtRow>()
        .await
        .map_err(revoke_db_error)?;
        return match current {
            None => Err(AppError::TicketNotFound),
            Some(row) if row.ticket_revoked_at.is_some() => Err(AppError::TicketAlreadyRevoked),
            Some(_) => Err(AppError::TicketRevokeFailed),
        };
    }

    if let Err(error) = audit::record_for(
        auth,
        "ticket_revoked",
        "submission",
        &submission_id.to_string(),
        json!({
            "submission_id": submission_id,
            "asset_id": asset_id,
        }),
    )
    .await
    {
        tracing::warn!(%error, "ticket revoke audit event failed");
    }

    Ok(RevokeTicketResultDto {
        success: true,
        revoked: true,
    })
}

#[derive(db::FromRow)]
struct CheckinEventRow {
    asset_id: Uuid,
    title: String,
    slug: String,
    project_id: Option<Uuid>,
    settings_snapshot: String,
    draft_settings: String,
}

pub async fn list_checkin_events(auth: &AuthUser) -> Result<Vec<CheckinEventDto>, AppError> {
    if !auth.has_permission(PERM_CHECKIN) {
        return Ok(Vec::new());
    }
    let workspace_id = auth.workspace_id;
    if !feature_enabled(workspace_id, "pages").await? || !feature_enabled(workspace_id, "checkin").await? {
        return Ok(Vec::new());
    }
    let rows = db::query!(
        "SELECT v.asset_id, v.title, v.slug, a.project_id,
                v.settings_snapshot::text AS settings_snapshot,
                d.settings::text AS draft_settings
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         JOIN asset_drafts d ON d.asset_id = a.id
         WHERE a.workspace_id = {workspace_id} AND a.type = 'page' AND a.deleted_at IS NULL
           AND a.status = 'Published' AND v.status = 'active'
         ORDER BY v.title ASC, v.asset_id ASC"
    )
    .select_as::<CheckinEventRow>()
    .await?;

    let mut events = Vec::new();
    for row in rows {
        let Ok(settings) = serde_json::from_str::<StoredPageSettings>(&row.settings_snapshot) else {
            continue;
        };
        if !settings.ticket {
            continue;
        }
        let Ok(draft_settings) = serde_json::from_str::<StoredPageSettings>(&row.draft_settings) else {
            continue;
        };
        if !draft_settings.ticket {
            continue;
        }
        let allowed = match row.project_id {
            Some(project_id) => auth.can_access_project(project_id),
            None => true,
        };
        if !allowed {
            continue;
        }
        events.push(CheckinEventDto {
            asset_id: row.asset_id,
            title: row.title,
            slug: row.slug,
            project_id: row.project_id,
        });
    }
    Ok(events)
}

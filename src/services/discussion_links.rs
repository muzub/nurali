use std::collections::{BTreeMap, HashSet};

use laravel::db;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, PERM_SENSITIVE};
use crate::dto::discussion::{
    AccessListDto, DiscussionActionRequest, DiscussionActionResultDto, DiscussionAttachmentDto,
    DiscussionCapabilitiesDto, DiscussionMentionDto, DiscussionMessageDto, IssueDiscussionLinkRequest,
    IssuedDiscussionLinkDto, PublicDiscussionAnswerDto, PublicDiscussionContextDto, PublicDiscussionExchangeRequest,
    PublicDiscussionExchangeResponseDto, PublicDiscussionLogoutResponseDto, PublicDiscussionPageDto,
    PublicDiscussionResponseDto, PublicDiscussionViewerDto,
};
use crate::dto::message_templates::TemplateDto;
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::pages::{FieldDto, PageOfficerDto, SubmissionAnswerDto};
use crate::services::discussion::{self, AssetScope};
use crate::services::pages;
use crate::services::{audit, message_templates, notifications, officers, workspace_settings};
use crate::support::AppError;

const DISCUSSION_TOKEN_TTL_DAYS: i64 = 14;
const DISCUSSION_SESSION_TTL_HOURS: i64 = 12;
const LINK_EXCHANGE_RATE_LIMIT: u32 = 30;
const LINK_ACTION_RATE_LIMIT: u32 = 30;
const LINK_UPLOAD_RATE_LIMIT: u32 = 20;
const MAX_BODY_BYTES: usize = 5000;
const MAX_ACTION_ID_BYTES: usize = 100;
const MAX_MESSAGES: i64 = 100;
const COOKIE_SECURE: &str = "__Host-tautan_discussion";
const COOKIE_PLAIN: &str = "tautan_discussion";
pub(crate) const COOKIE_NAMES: &[&str] = &[COOKIE_SECURE, COOKIE_PLAIN];

#[derive(db::FromRow, Clone)]
struct DiscussionTokenRow {
    id: Uuid,
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    page_officer_id: String,
    token_enc: String,
    expires_at: Timestamp,
    revoked_at: Option<Timestamp>,
    session_expires_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct SubmissionMetaRow {
    status: String,
    receipt_number: String,
    version: i32,
    answers: String,
}

#[derive(db::FromRow)]
struct SubmissionScopeRow {
    status: String,
    receipt_number: String,
}

#[derive(db::FromRow)]
struct PublishedFieldsRow {
    fields_snapshot: String,
}

#[derive(db::FromRow)]
struct DraftFieldsRow {
    fields: String,
}

#[derive(db::FromRow)]
struct MembershipRoleRow {
    role_id: String,
}

#[derive(db::FromRow)]
struct RolePermissionRow {
    permission: String,
}

#[derive(db::FromRow)]
struct ProjectMembershipRow {
    _exists_flag: i32,
}

struct ResolvedPolicy {
    workspace_id: Uuid,
    asset: AssetScope,
    officer: PageOfficerDto,
    viewer_name: String,
    role_label: String,
    is_external: bool,
    capabilities: DiscussionCapabilitiesDto,
}

struct ResolvedPublicSession {
    token: DiscussionTokenRow,
    policy: ResolvedPolicy,
    csrf_token: String,
}

pub struct PublicExchangeOutcome {
    pub response: PublicDiscussionExchangeResponseDto,
    pub session_token: String,
    pub cookie_name: String,
    pub secure: bool,
}

fn random_url_token() -> Result<String, AppError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| AppError::Internal(format!("random source unavailable: {error}")))?;
    Ok(crate::services::job_center::base64_url_encode(&bytes))
}

fn token_hash_hex(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn signing_key() -> Result<Vec<u8>, AppError> {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let bytes = key.trim().as_bytes().to_vec();
    if bytes.len() < 32 {
        return Err(AppError::DiscussionUnavailable);
    }
    Ok(bytes)
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; BLOCK];
    let mut outer_pad = [0x5cu8; BLOCK];
    for index in 0..BLOCK {
        inner_pad[index] ^= block[index];
        outer_pad[index] ^= block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(data);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

fn csrf_for_session_hash(key: &[u8], session_hash: &str) -> String {
    let payload = format!("tautan-discussion:csrf:{session_hash}");
    crate::services::job_center::base64_url_encode(&hmac_sha256(key, payload.as_bytes()))
}

fn public_base_url() -> Result<String, AppError> {
    let config = laravel::config();
    let base = config.app.url.trim().trim_end_matches('/').to_owned();
    let parsed = url::Url::parse(&base).map_err(|_| AppError::DiscussionUnavailable)?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(AppError::DiscussionUnavailable);
    }
    Ok(base)
}

pub fn cookie_name(secure: bool) -> &'static str {
    if secure { COOKIE_SECURE } else { COOKIE_PLAIN }
}

pub fn extract_session_cookie(cookie_header: &str) -> Option<String> {
    for expected in [COOKIE_SECURE, COOKIE_PLAIN] {
        for part in cookie_header.split(';') {
            let Some((name, value)) = part.split_once('=') else {
                continue;
            };
            if name.trim() == expected {
                let value = value.trim().trim_matches('"');
                if !value.is_empty() {
                    return Some(value.to_owned());
                }
            }
        }
    }
    None
}

async fn enforce_limit(key: &str, limit: Limit) -> Result<(), AppError> {
    match rate_limit::attempt(key, limit).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(_) => Err(AppError::RateLimitUnavailable),
    }
}

fn is_secure_request() -> bool {
    laravel::config().app.url.trim().starts_with("https://")
}

async fn load_submission_scope(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<Option<SubmissionScopeRow>, AppError> {
    db::query!(
        "SELECT status, receipt_number FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<SubmissionScopeRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)
}

async fn send_link_email(
    workspace_id: Uuid,
    asset: &AssetScope,
    submission: &SubmissionScopeRow,
    officer: &PageOfficerDto,
    link: &str,
    expires_at: Timestamp,
    deterministic_id: Option<Uuid>,
) -> bool {
    let recipient = officer.email.trim();
    if !notifications::validate_email(recipient) {
        return false;
    }
    let templates = message_templates::templates_for_workspace(workspace_id).await;
    let template = templates
        .into_iter()
        .find(|template| template.group == "discussion_link" || template.id == "discussion_link")
        .or_else(|| {
            message_templates::stock_templates()
                .into_iter()
                .find(|template| template.group == "discussion_link")
        })
        .unwrap_or(TemplateDto {
            id: "discussion_link".to_owned(),
            group: "discussion_link".to_owned(),
            name: "Tautan diskusi".to_owned(),
            subject: "Undangan diskusi: {{form_title}} (#{{receipt_number}})".to_owned(),
            body: "Halo,\n\nAnda diundang berdiskusi tentang {{form_title}} (#{{receipt_number}}).\n\nBuka: {{response_url}}\nBerlaku sampai: {{expires_at}}".to_owned(),
        });
    let expires_label = expires_at.format("%Y-%m-%d %H:%M:%S UTC").to_string();
    let mut values = BTreeMap::new();
    values.insert("form_title".to_owned(), asset.title.trim().to_owned());
    values.insert("receipt_number".to_owned(), submission.receipt_number.trim().to_owned());
    values.insert("status".to_owned(), submission.status.clone());
    values.insert("response_url".to_owned(), link.to_owned());
    values.insert("expires_at".to_owned(), expires_label);
    let subject = notifications::sanitize_subject(&message_templates::render_subject(&template.subject, &values));
    let body_text = message_templates::render_body(&template.id, &template.body, &values);
    if subject.trim().is_empty() || body_text.trim().is_empty() {
        return false;
    }
    let input = EnqueueEmailInput {
        recipient: recipient.to_owned(),
        subject,
        body_html: message_templates::render_email_html(&body_text),
        body_text: Some(body_text),
        purpose: Some("discussion_link".to_owned()),
    };
    let result = match deterministic_id {
        Some(outbox_id) => notifications::enqueue_for_workspace_with_id(workspace_id, None, outbox_id, input).await,
        None => notifications::enqueue_for_workspace(workspace_id, None, input).await,
    };
    match result {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(%error, "discussion link email could not be enqueued");
            false
        }
    }
}

async fn ensure_link_for_officer(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
    officer: &PageOfficerDto,
    base: &str,
) -> Result<(String, Timestamp, bool), AppError> {
    let officer_id = officer.id.trim().to_owned();
    let now_ts = laravel::now().timestamp();
    let existing: Option<DiscussionTokenRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, page_officer_id, token_enc, expires_at, revoked_at, session_expires_at
         FROM submission_discussion_tokens
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND submission_id = {submission_id}
           AND page_officer_id = {officer_id} AND revoked_at IS NULL
         ORDER BY created_at DESC, id DESC
         LIMIT 1"
    )
    .select_one_as::<DiscussionTokenRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;

    if let Some(row) = existing {
        if row.expires_at.as_second() > now_ts.as_second()
            && !row.token_enc.trim().is_empty()
            && let Ok(raw) = laravel::crypt::decrypt_string(&row.token_enc)
            && !raw.trim().is_empty()
        {
            let link = format!("{base}/discussion-access/{}", raw.trim());
            return Ok((link, row.expires_at, true));
        }
        db::query!(
            "UPDATE submission_discussion_tokens
             SET revoked_at = {now_ts}, session_hash = NULL, session_expires_at = NULL, updated_at = {now_ts}
             WHERE workspace_id = {workspace_id} AND submission_id = {submission_id}
               AND page_officer_id = {officer_id} AND revoked_at IS NULL"
        )
        .update()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?;
    }

    let raw_token = random_url_token()?;
    let token_hash = token_hash_hex(&raw_token);
    let token_enc = laravel::crypt::encrypt_string(&raw_token).map_err(|_| AppError::DiscussionUnavailable)?;
    let expires_at = now_ts.plus(DISCUSSION_TOKEN_TTL_DAYS.days());
    let token_id = laravel::str::uuid7();
    let officer_name = discussion::non_empty_option(officer.name.as_deref()).unwrap_or_default();
    let officer_email = officer.email.trim().to_owned();
    db::query!(
        "INSERT INTO submission_discussion_tokens
         (id, workspace_id, asset_id, submission_id, page_officer_id, officer_name, officer_email,
          token_hash, token_enc, expires_at, created_at, updated_at)
         VALUES ({token_id}, {workspace_id}, {asset_id}, {submission_id}, {officer_id}, {officer_name},
                 {officer_email}, {token_hash}, {token_enc}, {expires_at}, {now_ts}, {now_ts})"
    )
    .insert()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    Ok((format!("{base}/discussion-access/{raw_token}"), expires_at, false))
}

#[derive(Debug, Clone)]
pub struct AutomaticDiscussionDelivery {
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    pub submission_id: Uuid,
    pub officers: Vec<PageOfficerDto>,
    pub notify_only_on_duty: bool,
    pub submitted_at: Timestamp,
}

pub fn uuid_v5(namespace: &Uuid, name: &[u8]) -> Uuid {
    let mut hasher = sha1::Sha1::new();
    hasher.update(namespace.as_bytes());
    hasher.update(name);
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

pub fn response_discussion_email_id(submission_id: &Uuid, officer_id: &str) -> Uuid {
    uuid_v5(submission_id, format!("discussion-email:{officer_id}").as_bytes())
}

pub async fn issue_response_discussion_links(request: &AutomaticDiscussionDelivery) -> Result<usize, AppError> {
    let Some(asset) = discussion::load_asset_scope(request.workspace_id, request.asset_id).await? else {
        return Ok(0);
    };
    let Some(submission) = load_submission_scope(request.workspace_id, request.asset_id, request.submission_id).await?
    else {
        return Ok(0);
    };
    let roster_settings = discussion::load_settings(request.asset_id).await?;
    let base = public_base_url()?;
    let _ = signing_key()?;
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut delivered = 0usize;
    for requested in &request.officers {
        if !requested.active {
            continue;
        }
        let officer_id = requested.id.trim();
        if officer_id.is_empty() || !seen_ids.insert(officer_id.to_owned()) {
            continue;
        }
        let email = requested.email.trim();
        if email.is_empty() || !notifications::validate_email(email) {
            continue;
        }
        let Some(roster) = roster_settings.officers.iter().find(|officer| {
            officer.active && officer.id.trim() == officer_id && officer.email.trim().eq_ignore_ascii_case(email)
        }) else {
            continue;
        };
        if request.notify_only_on_duty && !officers::officer_on_duty_at(roster, request.submitted_at) {
            continue;
        }
        let (link, expires_at, reused) = ensure_link_for_officer(
            request.workspace_id,
            request.asset_id,
            request.submission_id,
            roster,
            &base,
        )
        .await?;
        let email_id = response_discussion_email_id(&request.submission_id, roster.id.trim());
        let _ = send_link_email(
            request.workspace_id,
            &asset,
            &submission,
            roster,
            &link,
            expires_at,
            Some(email_id),
        )
        .await;
        if !reused {
            let _ = audit::record_event(
                request.workspace_id,
                None,
                "discussion_link_issued",
                "submission",
                &request.submission_id.to_string(),
                json!({
                    "asset_id": request.asset_id,
                    "page_officer_id": roster.id,
                    "automatic": true,
                }),
            )
            .await;
        }
        delivered += 1;
    }
    Ok(delivered)
}

pub async fn issue_link(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    input: IssueDiscussionLinkRequest,
) -> Result<IssuedDiscussionLinkDto, AppError> {
    workspace_settings::require_feature(auth.workspace_id, "pages").await?;
    if !(auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_APPROVE)) {
        return Err(AppError::Forbidden);
    }
    let asset = discussion::load_asset_scope(auth.workspace_id, asset_id)
        .await?
        .ok_or(AppError::AssetNotFound)?;
    if let Some(project_id) = asset.project_id
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    let submission = load_submission_scope(auth.workspace_id, asset_id, submission_id)
        .await?
        .ok_or(AppError::SubmissionNotFound)?;
    let officer_id = input.page_officer_id.unwrap_or_default().trim().to_owned();
    if officer_id.is_empty() {
        return Err(AppError::ValidationFailed {
            field: "page_officer_id".to_owned(),
            message: "page_officer_id is required".to_owned(),
        });
    }
    let settings = discussion::load_settings(asset_id).await?;
    let Some(officer) = settings
        .officers
        .iter()
        .find(|officer| officer.id == officer_id && officer.active)
        .cloned()
    else {
        return Err(AppError::Forbidden);
    };
    let base = public_base_url()?;
    let _ = signing_key()?;
    let workspace_id = auth.workspace_id;
    let (link, expires_at, reused) =
        ensure_link_for_officer(workspace_id, asset_id, submission_id, &officer, &base).await?;
    if reused {
        return Ok(IssuedDiscussionLinkDto {
            page_officer_id: officer.id.clone(),
            officer_id: officer.id.clone(),
            link,
            expires_at,
            reused: true,
        });
    }
    let _ = send_link_email(workspace_id, &asset, &submission, &officer, &link, expires_at, None).await;
    let _ = audit::record_for(
        auth,
        "discussion_link_issued",
        "submission",
        &submission_id.to_string(),
        json!({ "asset_id": asset_id, "page_officer_id": officer.id }),
    )
    .await;
    Ok(IssuedDiscussionLinkDto {
        page_officer_id: officer.id.clone(),
        officer_id: officer.id.clone(),
        link,
        expires_at,
        reused: false,
    })
}

async fn resolve_policy(token: &DiscussionTokenRow) -> Result<ResolvedPolicy, AppError> {
    let asset = discussion::load_asset_scope(token.workspace_id, token.asset_id)
        .await?
        .ok_or(AppError::LinkInvalid)?;
    if load_submission_scope(token.workspace_id, token.asset_id, token.submission_id)
        .await?
        .is_none()
    {
        return Err(AppError::LinkInvalid);
    }
    let settings = discussion::load_settings(token.asset_id).await?;
    let Some(officer) = settings
        .officers
        .iter()
        .find(|officer| officer.id == token.page_officer_id)
        .cloned()
    else {
        return Err(AppError::Forbidden);
    };
    let officer_active = officer.active;
    let linked_user_id = officer
        .user_id
        .as_deref()
        .and_then(|value| Uuid::parse_str(value.trim()).ok());
    let approval_feature = workspace_settings::is_feature_enabled(token.workspace_id, "approval")
        .await
        .unwrap_or(false);

    if let Some(user_id) = linked_user_id {
        let membership: Option<MembershipRoleRow> = db::query!(
            "SELECT role_id FROM memberships
             WHERE workspace_id = {token.workspace_id} AND user_id = {user_id} AND is_active = true
             LIMIT 1"
        )
        .select_one_as::<MembershipRoleRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?;
        let Some(membership) = membership else {
            return Err(AppError::Forbidden);
        };
        let is_super_admin = membership.role_id == "super_admin";
        let is_admin = matches!(membership.role_id.as_str(), "admin" | "super_admin");
        let permissions: Vec<String> = if is_super_admin {
            Vec::new()
        } else {
            let rows: Vec<RolePermissionRow> =
                db::query!("SELECT permission FROM role_permissions WHERE role_id = {membership.role_id}")
                    .select_as::<RolePermissionRow>()
                    .await
                    .map_err(|_| AppError::DiscussionUnavailable)?;
            rows.into_iter().map(|row| row.permission).collect()
        };
        let has_permission = |permission: &str| -> bool {
            is_super_admin
                || permissions
                    .iter()
                    .any(|granted| granted.eq_ignore_ascii_case(permission))
        };
        let project_access = match asset.project_id {
            None => true,
            Some(project_id) => {
                if is_admin {
                    true
                } else {
                    let row: Option<ProjectMembershipRow> = db::query!(
                        "SELECT 1 AS _exists_flag FROM project_memberships
                         WHERE project_id = {project_id} AND user_id = {user_id}
                           AND workspace_id = {token.workspace_id}
                         LIMIT 1"
                    )
                    .select_one_as::<ProjectMembershipRow>()
                    .await
                    .map_err(|_| AppError::DiscussionUnavailable)?;
                    row.is_some()
                }
            }
        };
        let has_responses = has_permission(PERM_RESPONSES);
        let has_approve = has_permission(PERM_APPROVE);
        let has_sensitive = has_permission(PERM_SENSITIVE);
        if officer_active {
            if !has_responses {
                return Err(AppError::Forbidden);
            }
        } else if !(project_access && has_responses) {
            return Err(AppError::Forbidden);
        }
        let can_send_message = officer_active || has_approve;
        let pinned_approval =
            crate::services::discussion_access::pinned_approval_for_submission(token.asset_id, token.submission_id)
                .await?;
        let can_change_status =
            project_access && has_responses && has_approve && approval_feature && settings.approval && pinned_approval;
        let user = discussion::load_user(user_id).await;
        let viewer_name = user
            .as_ref()
            .map(|row| row.name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .or_else(|| discussion::non_empty_option(officer.name.as_deref()))
            .unwrap_or_else(|| officer.email.trim().to_owned());
        Ok(ResolvedPolicy {
            workspace_id: token.workspace_id,
            asset,
            officer,
            viewer_name,
            role_label: if officer_active || is_super_admin {
                "Petugas".to_owned()
            } else {
                membership.role_id
            },
            is_external: false,
            capabilities: DiscussionCapabilitiesDto {
                can_view_answers: true,
                can_read_thread: true,
                can_send_message,
                can_change_status,
                can_view_sensitive: has_sensitive,
            },
        })
    } else {
        if !officer_active {
            return Err(AppError::Forbidden);
        }
        let viewer_name =
            discussion::non_empty_option(officer.name.as_deref()).unwrap_or_else(|| officer.email.trim().to_owned());
        Ok(ResolvedPolicy {
            workspace_id: token.workspace_id,
            asset,
            officer,
            viewer_name,
            role_label: "Petugas Eksternal".to_owned(),
            is_external: true,
            capabilities: DiscussionCapabilitiesDto {
                can_view_answers: true,
                can_read_thread: true,
                can_send_message: true,
                can_change_status: false,
                can_view_sensitive: false,
            },
        })
    }
}

pub async fn exchange(
    client_ip: &str,
    input: PublicDiscussionExchangeRequest,
) -> Result<PublicExchangeOutcome, AppError> {
    enforce_limit(
        &format!("discussion-exchange:{client_ip}"),
        Limit::per_minute(LINK_EXCHANGE_RATE_LIMIT),
    )
    .await?;
    let raw = input.token.unwrap_or_default();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::LinkInvalid);
    }
    let hash = token_hash_hex(trimmed);
    let now_ts = laravel::now().timestamp();
    let row: Option<DiscussionTokenRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, page_officer_id, token_enc, expires_at, revoked_at, session_expires_at
         FROM submission_discussion_tokens
         WHERE token_hash = {hash}
         LIMIT 1"
    )
    .select_one_as::<DiscussionTokenRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let Some(row) = row else {
        return Err(AppError::LinkInvalid);
    };
    if row.revoked_at.is_some() {
        return Err(AppError::LinkInvalid);
    }
    if now_ts.as_second() >= row.expires_at.as_second() {
        return Err(AppError::LinkExpired);
    }
    let _ = resolve_policy(&row).await?;
    let key = signing_key()?;
    let session_token = random_url_token()?;
    let session_hash = token_hash_hex(&session_token);
    let session_expires_at = now_ts.plus(DISCUSSION_SESSION_TTL_HOURS.hours());
    let token_id = row.id;
    let updated: Option<Uuid> = db::query!(
        "UPDATE submission_discussion_tokens
         SET session_hash = {session_hash}, session_expires_at = {session_expires_at},
             last_exchanged_at = {now_ts}, updated_at = {now_ts}
         WHERE id = {token_id} AND revoked_at IS NULL
         RETURNING id"
    )
    .update_returning_as::<Uuid>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    if updated.is_none() {
        return Err(AppError::LinkInvalid);
    }
    let csrf_token = csrf_for_session_hash(&key, &session_hash);
    let secure = is_secure_request();
    let cookie = cookie_name(secure).to_owned();
    Ok(PublicExchangeOutcome {
        response: PublicDiscussionExchangeResponseDto {
            success: true,
            csrf_token,
            expires_at: session_expires_at,
        },
        session_token,
        cookie_name: cookie,
        secure,
    })
}

async fn resolve_session(cookie_value: Option<&str>) -> Result<ResolvedPublicSession, AppError> {
    let Some(raw_cookie) = cookie_value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Err(AppError::LinkInvalid);
    };
    let session_hash = token_hash_hex(raw_cookie);
    let now_ts = laravel::now().timestamp();
    let row: Option<DiscussionTokenRow> = db::query!(
        "SELECT id, workspace_id, asset_id, submission_id, page_officer_id, token_enc, expires_at, revoked_at, session_expires_at
         FROM submission_discussion_tokens
         WHERE session_hash = {session_hash}
         LIMIT 1"
    )
    .select_one_as::<DiscussionTokenRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let Some(token) = row else {
        return Err(AppError::LinkInvalid);
    };
    if token.revoked_at.is_some() {
        return Err(AppError::LinkInvalid);
    }
    if now_ts.as_second() >= token.expires_at.as_second()
        || token
            .session_expires_at
            .is_none_or(|expires| now_ts.as_second() >= expires.as_second())
    {
        return Err(AppError::LinkExpired);
    }
    let policy = resolve_policy(&token).await?;
    let token_id = token.id;
    let _ = db::query!(
        "UPDATE submission_discussion_tokens SET last_used_at = {now_ts}, updated_at = {now_ts}
         WHERE id = {token_id}"
    )
    .update()
    .await;
    let key = signing_key()?;
    let csrf_token = csrf_for_session_hash(&key, &session_hash);
    Ok(ResolvedPublicSession {
        token,
        policy,
        csrf_token,
    })
}

fn validate_csrf(provided: Option<&str>, expected: &str) -> Result<(), AppError> {
    let Some(provided) = provided.map(str::trim).filter(|value| !value.is_empty()) else {
        return Err(AppError::CsrfError);
    };
    if constant_time_eq(provided, expected) {
        Ok(())
    } else {
        Err(AppError::CsrfError)
    }
}

async fn load_submission_meta(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<SubmissionMetaRow, AppError> {
    let row: Option<SubmissionMetaRow> = db::query!(
        "SELECT status, receipt_number, version, answers::text AS answers
         FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<SubmissionMetaRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    row.ok_or(AppError::LinkInvalid)
}

async fn build_public_answers(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission: &SubmissionMetaRow,
    can_view_sensitive: bool,
) -> Result<Vec<PublicDiscussionAnswerDto>, AppError> {
    let snapshot: Option<PublishedFieldsRow> = db::query!(
        "SELECT fields_snapshot::text AS fields_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND version = {submission.version}
         LIMIT 1"
    )
    .select_one_as::<PublishedFieldsRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let fields: Vec<FieldDto> = if let Some(row) = snapshot {
        serde_json::from_str(&row.fields_snapshot).unwrap_or_default()
    } else {
        let draft: Option<DraftFieldsRow> =
            db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id}")
                .select_one_as::<DraftFieldsRow>()
                .await
                .map_err(|_| AppError::DiscussionUnavailable)?;
        draft
            .and_then(|row| serde_json::from_str::<Vec<FieldDto>>(&row.fields).ok())
            .unwrap_or_default()
    };
    let _ = workspace_id;
    let answers: BTreeMap<String, SubmissionAnswerDto> = serde_json::from_str(&submission.answers).unwrap_or_default();
    let mut public_answers = Vec::new();
    let mut seen = HashSet::new();
    for field in fields {
        if !pages::is_input_field(&field.field_type) || field.field_type == "file" {
            continue;
        }
        if !seen.insert(field.id.clone()) {
            continue;
        }
        let Some(answer) = answers.get(&field.id) else {
            continue;
        };
        if answer.value.is_null() {
            continue;
        }
        if answer.value.as_str().is_some_and(|value| value.trim().is_empty()) {
            continue;
        }
        let redacted = answer.pin_protected || ((field.sensitive || answer.sensitive) && !can_view_sensitive);
        let value = if redacted {
            Value::String("[REDACTED]".to_owned())
        } else {
            answer.value.clone()
        };
        public_answers.push(PublicDiscussionAnswerDto {
            field_id: field.id,
            label: field.label.trim().to_owned(),
            field_type: field.field_type,
            value,
        });
    }
    Ok(public_answers)
}

pub async fn public_access_list(cookie_value: Option<&str>) -> Result<AccessListDto, AppError> {
    let session = resolve_session(cookie_value).await?;
    crate::services::discussion_access::public_response_access_list(
        session.policy.workspace_id,
        session.token.asset_id,
        session.token.submission_id,
    )
    .await
}

pub async fn public_download_attachment(
    cookie_value: Option<&str>,
    file_id_raw: &str,
) -> Result<(discussion::DiscussionFileRow, Vec<u8>), AppError> {
    let session = resolve_session(cookie_value).await?;
    discussion::load_attachment_for_scope(
        session.policy.workspace_id,
        session.token.asset_id,
        session.token.submission_id,
        file_id_raw,
    )
    .await
}

pub async fn public_context(cookie_value: Option<&str>) -> Result<PublicDiscussionContextDto, AppError> {
    let session = resolve_session(cookie_value).await?;
    let workspace_id = session.policy.workspace_id;
    let asset_id = session.token.asset_id;
    let submission_id = session.token.submission_id;
    let templates = message_templates::templates_for_workspace(workspace_id)
        .await
        .into_iter()
        .filter(|template| template.group == "discussion_reply")
        .collect();
    let (messages, next_before) = discussion::load_recent_messages(workspace_id, submission_id, MAX_MESSAGES).await?;
    let submission = load_submission_meta(workspace_id, asset_id, submission_id).await?;
    let answers = build_public_answers(
        workspace_id,
        asset_id,
        &submission,
        session.policy.capabilities.can_view_sensitive,
    )
    .await?;
    Ok(PublicDiscussionContextDto {
        reply_templates: templates,
        page: PublicDiscussionPageDto {
            title: session.policy.asset.title.trim().to_owned(),
            receipt: submission.receipt_number.trim().to_owned(),
        },
        response: PublicDiscussionResponseDto {
            status: submission.status,
            answers,
        },
        viewer: PublicDiscussionViewerDto {
            name: session.policy.viewer_name.clone(),
            role_label: session.policy.role_label.clone(),
            is_external: session.policy.is_external,
        },
        capabilities: (&session.policy.capabilities).into(),
        csrf_token: session.csrf_token.clone(),
        messages,
        next_before,
    })
}

pub async fn public_upload_attachment(
    client_ip: &str,
    cookie_value: Option<&str>,
    csrf_header: Option<&str>,
    uploaded: laravel::http::UploadedFile,
) -> Result<DiscussionAttachmentDto, AppError> {
    enforce_limit(
        &format!("discussion-upload:{client_ip}"),
        Limit::per_minute(LINK_UPLOAD_RATE_LIMIT),
    )
    .await?;
    let session = resolve_session(cookie_value).await?;
    validate_csrf(csrf_header, &session.csrf_token)?;
    if !session.policy.capabilities.can_send_message {
        return Err(AppError::Forbidden);
    }
    let author_user_id = session
        .policy
        .officer
        .user_id
        .as_deref()
        .and_then(|value| Uuid::parse_str(value.trim()).ok());
    discussion::store_staged_attachment(
        session.policy.workspace_id,
        session.token.asset_id,
        session.token.submission_id,
        author_user_id,
        Some(session.token.id),
        uploaded,
    )
    .await
}

pub async fn public_action(
    client_ip: &str,
    cookie_value: Option<&str>,
    csrf_header: Option<&str>,
    body: &[u8],
) -> Result<DiscussionActionResultDto, AppError> {
    enforce_limit(
        &format!("discussion-action:{client_ip}"),
        Limit::per_minute(LINK_ACTION_RATE_LIMIT),
    )
    .await?;
    let session = resolve_session(cookie_value).await?;
    validate_csrf(csrf_header, &session.csrf_token)?;
    if !session.policy.capabilities.can_send_message {
        return Err(AppError::Forbidden);
    }
    if body.is_empty() || body.len() > 64 * 1024 {
        return Err(AppError::InvalidBody);
    }
    let input: DiscussionActionRequest = serde_json::from_slice(body).map_err(|_| AppError::InvalidBody)?;
    let message_body = input.body.unwrap_or_default().trim().to_owned();
    if message_body.is_empty() || message_body.len() > MAX_BODY_BYTES {
        return Err(AppError::ValidationFailed {
            field: "body".to_owned(),
            message: "Body must be 1 to 5000 bytes.".to_owned(),
        });
    }
    let action_id = input.client_action_id.unwrap_or_default().trim().to_owned();
    if action_id.is_empty() || action_id.len() > MAX_ACTION_ID_BYTES {
        return Err(AppError::ValidationFailed {
            field: "client_action_id".to_owned(),
            message: "client_action_id must be 1 to 100 bytes.".to_owned(),
        });
    }
    if input.status.as_deref().is_some_and(|status| !status.trim().is_empty()) {
        return Err(AppError::ValidationFailed {
            field: "status".to_owned(),
            message: "Status changes are not supported in discussion actions.".to_owned(),
        });
    }
    let attachment_ids: Vec<Uuid> = input.attachment_ids.unwrap_or_default();
    let mentions: Vec<DiscussionMentionDto> =
        discussion::sanitize_mentions(input.mentions.as_deref().unwrap_or_default());
    let workspace_id = session.policy.workspace_id;
    let asset_id = session.token.asset_id;
    let submission_id = session.token.submission_id;
    let token_id = session.token.id;
    let author_user_id = session
        .policy
        .officer
        .user_id
        .as_deref()
        .and_then(|value| Uuid::parse_str(value.trim()).ok());
    let author_name = session.policy.viewer_name.clone();
    let role_label = session.policy.role_label.clone();
    let mentions_json = serde_json::to_value(&mentions).unwrap_or_else(|_| json!([]));
    let now_ts = laravel::now().timestamp();

    let existing: Option<MessageRow> = match author_user_id {
        Some(user_id) => db::query!(
            "SELECT id, submission_id, author_name, role_label, kind, body, mentions::text AS mentions,
                    metadata::text AS metadata, created_at
             FROM submission_discussion_messages
             WHERE submission_id = {submission_id} AND author_user_id = {user_id}
               AND client_action_id = {action_id}
             LIMIT 1"
        )
        .select_one_as::<MessageRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?,
        None => db::query!(
            "SELECT id, submission_id, author_name, role_label, kind, body, mentions::text AS mentions,
                    metadata::text AS metadata, created_at
             FROM submission_discussion_messages
             WHERE submission_id = {submission_id} AND author_user_id IS NULL
               AND author_name = {author_name} AND client_action_id = {action_id}
             LIMIT 1"
        )
        .select_one_as::<MessageRow>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?,
    };

    let message_dto = if let Some(row) = existing {
        message_row_to_dto(row)?
    } else {
        let message_id = laravel::str::uuid7();
        if attachment_ids.len() > discussion::MAX_ATTACHMENTS_PER_MESSAGE {
            return Err(AppError::DiscussionInvalidAttachments);
        }
        let mut seen_attachments = HashSet::new();
        for attachment_id in &attachment_ids {
            if !seen_attachments.insert(*attachment_id) {
                return Err(AppError::DiscussionInvalidAttachments);
            }
        }
        #[derive(db::FromRow)]
        struct PendingAttachmentRow {
            id: Uuid,
            original_filename: String,
            file_size: i64,
            mime_type: String,
        }
        let mut pending_attachments: Vec<PendingAttachmentRow> = Vec::with_capacity(attachment_ids.len());
        for attachment_id in &attachment_ids {
            let row: Option<PendingAttachmentRow> = db::query!(
                "SELECT id, original_filename, file_size, mime_type
                 FROM submission_discussion_files
                 WHERE id = {attachment_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
                   AND submission_id = {submission_id} AND uploaded_by_token_id = {token_id}
                   AND message_id IS NULL
                 LIMIT 1"
            )
            .select_one_as::<PendingAttachmentRow>()
            .await
            .map_err(|_| AppError::DiscussionUnavailable)?;
            let Some(row) = row else {
                return Err(AppError::DiscussionInvalidAttachments);
            };
            pending_attachments.push(row);
        }
        let attachment_dtos: Vec<DiscussionAttachmentDto> = pending_attachments
            .iter()
            .map(|row| DiscussionAttachmentDto {
                id: row.id,
                name: row.original_filename.clone(),
                size: row.file_size,
                mime_type: row.mime_type.clone(),
            })
            .collect();
        let metadata_json = if attachment_dtos.is_empty() {
            json!({})
        } else {
            json!({ "attachments": attachment_dtos })
        };
        let metadata_text = metadata_json.to_string();
        let outcome: Result<Result<MessageRow, AppError>, laravel::Error> = db::transaction(async |_| {
            for file in &pending_attachments {
                let file_id = file.id;
                let locked: Option<Uuid> = db::query!(
                    "SELECT id FROM submission_discussion_files
                     WHERE id = {file_id} AND workspace_id = {workspace_id} AND asset_id = {asset_id}
                       AND submission_id = {submission_id} AND uploaded_by_token_id = {token_id}
                       AND message_id IS NULL
                     FOR UPDATE"
                )
                .select_one_as::<Uuid>()
                .await?;
                if locked.is_none() {
                    return Ok(Err(AppError::DiscussionInvalidAttachments));
                }
            }
            let inserted = db::query!(
                "INSERT INTO submission_discussion_messages
                 (id, workspace_id, asset_id, submission_id, author_user_id, author_name, role_label, kind,
                  body, mentions, metadata, client_action_id, created_at)
                 VALUES ({message_id}, {workspace_id}, {asset_id}, {submission_id}, {author_user_id},
                         {author_name}, {role_label}, 'message', {message_body}, {mentions_json},
                         {metadata_json}, {action_id}, {now_ts})"
            )
            .insert()
            .await;
            if inserted.is_err() {
                return Ok(Err(AppError::DiscussionFailed));
            }
            for file in &pending_attachments {
                let file_id = file.id;
                let linked: Option<Uuid> = db::query!(
                    "UPDATE submission_discussion_files SET message_id = {message_id}
                     WHERE id = {file_id} AND message_id IS NULL
                     RETURNING id"
                )
                .update_returning_as::<Uuid>()
                .await?;
                if linked.is_none() {
                    return Ok(Err(AppError::DiscussionInvalidAttachments));
                }
            }
            let updated: Option<Uuid> = db::query!(
                "UPDATE submissions SET updated_at = {now_ts}
                 WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
                 RETURNING id"
            )
            .update_returning_as::<Uuid>()
            .await?;
            if updated.is_none() {
                return Ok(Err(AppError::LinkInvalid));
            }
            Ok(Ok(MessageRow {
                id: message_id,
                submission_id,
                author_name: author_name.clone(),
                role_label: role_label.clone(),
                kind: "message".to_owned(),
                body: message_body.clone(),
                mentions: mentions_json.to_string(),
                metadata: metadata_text.clone(),
                created_at: now_ts,
            }))
        })
        .await;
        match outcome {
            Ok(Ok(row)) => message_row_to_dto(row)?,
            Ok(Err(error)) => return Err(error),
            Err(_) => return Err(AppError::DiscussionFailed),
        }
    };
    let (messages, _) = discussion::load_recent_messages(workspace_id, submission_id, MAX_MESSAGES).await?;
    let submission = load_submission_meta(workspace_id, asset_id, submission_id).await?;
    Ok(DiscussionActionResultDto {
        message: Some(message_dto),
        status: Some(submission.status),
        status_changed: false,
        notified_count: Some(0),
        messages,
    })
}

pub async fn public_logout(
    cookie_value: Option<&str>,
    csrf_header: Option<&str>,
) -> Result<PublicDiscussionLogoutResponseDto, AppError> {
    let session = resolve_session(cookie_value).await?;
    validate_csrf(csrf_header, &session.csrf_token)?;
    let token_id = session.token.id;
    let now_ts = laravel::now().timestamp();
    db::query!(
        "UPDATE submission_discussion_tokens
         SET session_hash = NULL, session_expires_at = NULL, updated_at = {now_ts}
         WHERE id = {token_id}"
    )
    .update()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    Ok(PublicDiscussionLogoutResponseDto {
        success: true,
        cookie_expired: true,
    })
}

// Local lightweight message row + DTO conversion used by public action inserts/reads.
#[derive(db::FromRow, Clone)]
struct MessageRow {
    id: Uuid,
    submission_id: Uuid,
    author_name: String,
    role_label: String,
    kind: String,
    body: String,
    mentions: String,
    metadata: String,
    created_at: Timestamp,
}

fn message_row_to_dto(row: MessageRow) -> Result<DiscussionMessageDto, AppError> {
    let mentions: Vec<DiscussionMentionDto> = serde_json::from_str(&row.mentions).unwrap_or_default();
    let metadata: Value = serde_json::from_str(&row.metadata).unwrap_or(Value::Null);
    let mentions = if mentions.is_empty() { None } else { Some(mentions) };
    let metadata = match &metadata {
        Value::Null => None,
        Value::Object(map) if map.is_empty() => None,
        Value::Array(items) if items.is_empty() => None,
        _ => Some(metadata),
    };
    let role_label = if row.role_label.trim().is_empty() {
        None
    } else {
        Some(row.role_label)
    };
    let kind = if row.kind.trim().is_empty() {
        None
    } else {
        Some(row.kind)
    };
    let attachments = metadata
        .as_ref()
        .and_then(|value| value.get("attachments"))
        .cloned()
        .and_then(|value| serde_json::from_value::<Vec<DiscussionAttachmentDto>>(value).ok())
        .filter(|items| !items.is_empty());
    Ok(DiscussionMessageDto {
        id: row.id,
        submission_id: row.submission_id,
        author_name: row.author_name,
        role_label,
        kind,
        body: row.body,
        mentions,
        attachments,
        metadata,
        created_at: row.created_at,
    })
}

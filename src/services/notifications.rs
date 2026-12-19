use std::collections::{BTreeMap, HashSet};

use laravel::db;
use laravel::mail::{self, Message};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};
use serde_json::Value;

use crate::auth::{AuthUser, PERM_SETTINGS, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::message_templates::TemplateDto;
use crate::dto::notifications::{
    EmailOutboxItemDto, EmailOutboxListDto, EmailSettingsDto, EnqueueEmailInput, NotificationSettingsDto,
    UpdateNotificationSettingsInput,
};
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
use crate::jobs::{SendChannelAlertJob, SendOutboxEmailJob};
use crate::services::audit;
use crate::services::message_templates;
use crate::services::notification_channels::{self, CHANNEL_TELEGRAM, CHANNEL_WHATSAPP};
use crate::services::pages::is_input_field;
use crate::support::AppError;

pub use crate::services::notification_channels::{
    ChannelConfig, format_channel_alert, is_safe_public_https_url, load_channel_settings, send_telegram,
    send_test_channel, send_whatsapp,
};

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 200;
const MAX_RECIPIENT_CHARS: usize = 320;
const MAX_SUBJECT_CHARS: usize = 255;
const MAX_PURPOSE_CHARS: usize = 64;
const MAX_ERROR_CHARS: usize = 500;
const MAX_OFFICER_RECIPIENTS: usize = 50;
const MAX_OFFICER_RECIPIENT_CHARS: usize = 4000;
const MAX_FALLBACK_OFFICER_RECIPIENTS: usize = 20;
const MAX_CHAT_ID_CHARS: usize = 128;
const MAX_CHANNEL_SECRET_CHARS: usize = 500;
const MAX_GATEWAY_URL_CHARS: usize = 1000;
const MAX_TARGET_CHARS: usize = 128;
const STATUS_PENDING: &str = "pending";
const DEFAULT_PURPOSE: &str = "system";
const PURPOSE_SYSTEM_TEST: &str = "system_test";
const PURPOSE_OFFICER_NOTIFICATION: &str = "officer_notification";
const PURPOSE_RESPONDENT_RECEIPT: &str = "respondent_receipt";
const PURPOSE_REVIEW_DECISION: &str = "review_decision";
const TEMPLATE_OFFICER_NOTIFICATION: &str = "officer_notification";
const TEMPLATE_RESPONDENT_RECEIPT: &str = "respondent_receipt";
const REDACTED_SENSITIVE: &str = "[REDACTED]";
const REDACTED_PIN: &str = "••••••";
const TEST_EMAIL_SUBJECT: &str = "Tes email Nuralink";

#[derive(db::FromRow)]
struct OutboxItemRow {
    id: Uuid,
    purpose: String,
    recipient: String,
    subject: String,
    status: String,
    attempts: i32,
    last_error: Option<String>,
    created_at: Timestamp,
    sent_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct OutboxDeliveryRow {
    recipient: String,
    subject: String,
    body_html: String,
    body_text: String,
    status: String,
}

#[derive(db::FromRow)]
struct TestRecipientRow {
    email: String,
    name: String,
    workspace_name: String,
}

#[derive(db::FromRow, Default)]
struct NotificationSettingsRow {
    officer_notifications_enabled: bool,
    respondent_receipt_enabled: bool,
    review_notifications_enabled: bool,
    officer_recipients: String,
    telegram_enabled: bool,
    telegram_bot_token_enc: String,
    telegram_chat_id: String,
    telegram_message_thread_id: Option<i64>,
    whatsapp_enabled: bool,
    whatsapp_gateway_url: String,
    whatsapp_target: String,
    whatsapp_api_key_enc: String,
}

impl NotificationSettingsRow {
    fn into_dto(self) -> NotificationSettingsDto {
        NotificationSettingsDto {
            officer_notifications_enabled: self.officer_notifications_enabled,
            respondent_receipt_enabled: self.respondent_receipt_enabled,
            review_notifications_enabled: self.review_notifications_enabled,
            officer_recipients: self.officer_recipients,
            telegram_enabled: self.telegram_enabled,
            telegram_chat_id: self.telegram_chat_id,
            telegram_message_thread_id: self.telegram_message_thread_id,
            telegram_bot_token_set: !self.telegram_bot_token_enc.trim().is_empty(),
            whatsapp_enabled: self.whatsapp_enabled,
            whatsapp_gateway_url: self.whatsapp_gateway_url,
            whatsapp_target: self.whatsapp_target,
            whatsapp_api_key_set: !self.whatsapp_api_key_enc.trim().is_empty(),
        }
    }
}

struct ResolvedChannelSettings {
    telegram_enabled: bool,
    telegram_bot_token_enc: String,
    telegram_chat_id: String,
    telegram_message_thread_id: Option<i64>,
    whatsapp_enabled: bool,
    whatsapp_gateway_url: String,
    whatsapp_target: String,
    whatsapp_api_key_enc: String,
}

#[derive(db::FromRow)]
struct OfficerRecipientRow {
    email: String,
}

#[derive(Debug, Clone)]
pub struct SubmissionNotificationContext {
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    pub submission_id: Uuid,
    pub page_title: String,
    pub slug: String,
    pub receipt_number: String,
    pub submitted_at: Timestamp,
    pub fields: Vec<FieldDto>,
    pub answers: BTreeMap<String, SubmissionAnswerDto>,
    /// Page-roster broadcast/claim recipients. `None` keeps workspace-level recipient resolution.
    pub broadcast_recipients: Option<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct ReviewNotificationContext {
    pub workspace_id: Uuid,
    pub page_title: String,
    pub slug: String,
    pub receipt_number: String,
    pub status: String,
    pub reason: String,
    pub fields: Vec<FieldDto>,
    pub answers: BTreeMap<String, SubmissionAnswerDto>,
}

impl OutboxItemRow {
    fn into_dto(self) -> EmailOutboxItemDto {
        EmailOutboxItemDto {
            id: self.id,
            purpose: self.purpose,
            recipient: self.recipient,
            subject: self.subject,
            status: self.status,
            attempts: self.attempts,
            last_error: self.last_error,
            created_at: self.created_at,
            sent_at: self.sent_at,
        }
    }
}

/// A non-empty, single-line address with a non-empty local part and domain.
pub fn validate_email(recipient: &str) -> bool {
    if recipient.is_empty() || recipient.chars().count() > MAX_RECIPIENT_CHARS {
        return false;
    }
    if recipient
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return false;
    }

    let mut parts = recipient.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();

    !local.is_empty() && !domain.is_empty() && parts.next().is_none()
}

pub async fn mail_settings() -> EmailSettingsDto {
    let app_name = env_value("APP_NAME").unwrap_or_else(|| "Nuralink".to_owned());
    let from_name = match env_value("MAIL_FROM_NAME") {
        Some(value) if value != "${APP_NAME}" => value,
        _ => app_name,
    };

    EmailSettingsDto {
        mailer: env_value("MAIL_MAILER").unwrap_or_else(|| "log".to_owned()),
        from_address: env_value("MAIL_FROM_ADDRESS").unwrap_or_else(|| "hello@example.com".to_owned()),
        from_name,
        queue_connection: env_value("QUEUE_CONNECTION").unwrap_or_else(|| "database".to_owned()),
    }
}

pub async fn get_settings(auth: &AuthUser) -> Result<NotificationSettingsDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    load_settings_for_workspace(auth.workspace_id).await
}

pub async fn load_settings_for_workspace(workspace_id: Uuid) -> Result<NotificationSettingsDto, AppError> {
    Ok(load_settings_row(workspace_id).await?.unwrap_or_default().into_dto())
}

async fn load_settings_row(workspace_id: Uuid) -> Result<Option<NotificationSettingsRow>, AppError> {
    Ok(db::query!(
        "SELECT officer_notifications_enabled, respondent_receipt_enabled, review_notifications_enabled,
                officer_recipients, telegram_enabled, telegram_bot_token_enc, telegram_chat_id,
                telegram_message_thread_id, whatsapp_enabled, whatsapp_gateway_url, whatsapp_target,
                whatsapp_api_key_enc
         FROM workspace_notification_settings
         WHERE workspace_id = {workspace_id}"
    )
    .select_one_as::<NotificationSettingsRow>()
    .await?)
}

pub async fn update_settings(
    auth: &AuthUser,
    input: UpdateNotificationSettingsInput,
) -> Result<NotificationSettingsDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let officer_recipients = normalize_officer_recipients(&input.officer_recipients)?;
    let recipient_count = if officer_recipients.is_empty() {
        0
    } else {
        officer_recipients.split(',').count()
    };
    let current = load_settings_row(auth.workspace_id).await?.unwrap_or_default();
    let channels = resolve_channel_settings(&current, &input)?;

    let settings = NotificationSettingsDto {
        officer_notifications_enabled: input.officer_notifications_enabled,
        respondent_receipt_enabled: input.respondent_receipt_enabled,
        review_notifications_enabled: input.review_notifications_enabled,
        officer_recipients,
        telegram_enabled: channels.telegram_enabled,
        telegram_chat_id: channels.telegram_chat_id.clone(),
        telegram_message_thread_id: channels.telegram_message_thread_id,
        telegram_bot_token_set: !channels.telegram_bot_token_enc.trim().is_empty(),
        whatsapp_enabled: channels.whatsapp_enabled,
        whatsapp_gateway_url: channels.whatsapp_gateway_url.clone(),
        whatsapp_target: channels.whatsapp_target.clone(),
        whatsapp_api_key_set: !channels.whatsapp_api_key_enc.trim().is_empty(),
    };

    let workspace_id = auth.workspace_id;
    let updated_by = Some(auth.id);
    let officer_notifications_enabled = settings.officer_notifications_enabled;
    let respondent_receipt_enabled = settings.respondent_receipt_enabled;
    let review_notifications_enabled = settings.review_notifications_enabled;
    let officer_recipients = settings.officer_recipients.clone();
    let telegram_enabled = channels.telegram_enabled;
    let telegram_bot_token_enc = channels.telegram_bot_token_enc;
    let telegram_chat_id = channels.telegram_chat_id;
    let telegram_message_thread_id = channels.telegram_message_thread_id;
    let whatsapp_enabled = channels.whatsapp_enabled;
    let whatsapp_gateway_url = channels.whatsapp_gateway_url;
    let whatsapp_target = channels.whatsapp_target;
    let whatsapp_api_key_enc = channels.whatsapp_api_key_enc;

    db::query!(
        "INSERT INTO workspace_notification_settings
         (workspace_id, officer_notifications_enabled, respondent_receipt_enabled, review_notifications_enabled,
          officer_recipients, telegram_enabled, telegram_bot_token_enc, telegram_chat_id,
          telegram_message_thread_id, whatsapp_enabled, whatsapp_gateway_url, whatsapp_target,
          whatsapp_api_key_enc, updated_at, updated_by)
         VALUES ({workspace_id}, {officer_notifications_enabled}, {respondent_receipt_enabled},
                 {review_notifications_enabled}, {officer_recipients}, {telegram_enabled},
                 {telegram_bot_token_enc}, {telegram_chat_id}, {telegram_message_thread_id},
                 {whatsapp_enabled}, {whatsapp_gateway_url}, {whatsapp_target}, {whatsapp_api_key_enc},
                 clock_timestamp(), {updated_by})
         ON CONFLICT (workspace_id) DO UPDATE
         SET officer_notifications_enabled = EXCLUDED.officer_notifications_enabled,
             respondent_receipt_enabled = EXCLUDED.respondent_receipt_enabled,
             review_notifications_enabled = EXCLUDED.review_notifications_enabled,
             officer_recipients = EXCLUDED.officer_recipients,
             telegram_enabled = EXCLUDED.telegram_enabled,
             telegram_bot_token_enc = EXCLUDED.telegram_bot_token_enc,
             telegram_chat_id = EXCLUDED.telegram_chat_id,
             telegram_message_thread_id = EXCLUDED.telegram_message_thread_id,
             whatsapp_enabled = EXCLUDED.whatsapp_enabled,
             whatsapp_gateway_url = EXCLUDED.whatsapp_gateway_url,
             whatsapp_target = EXCLUDED.whatsapp_target,
             whatsapp_api_key_enc = EXCLUDED.whatsapp_api_key_enc,
             updated_at = clock_timestamp(),
             updated_by = EXCLUDED.updated_by"
    )
    .insert()
    .await?;

    let _ = audit::record_for(
        auth,
        "notification_settings_updated",
        "workspace",
        &workspace_id.to_string(),
        serde_json::json!({
            "officer_notifications_enabled": officer_notifications_enabled,
            "respondent_receipt_enabled": respondent_receipt_enabled,
            "review_notifications_enabled": review_notifications_enabled,
            "recipient_count": recipient_count,
            "telegram_enabled": telegram_enabled,
            "whatsapp_enabled": whatsapp_enabled,
        }),
    )
    .await;

    Ok(settings)
}

fn resolve_channel_settings(
    current: &NotificationSettingsRow,
    input: &UpdateNotificationSettingsInput,
) -> Result<ResolvedChannelSettings, AppError> {
    let telegram_enabled = input.telegram_enabled.unwrap_or(current.telegram_enabled);
    let telegram_chat_id = input
        .telegram_chat_id
        .as_deref()
        .map(str::trim)
        .map(str::to_owned)
        .unwrap_or_else(|| current.telegram_chat_id.trim().to_owned());
    if telegram_chat_id.chars().count() > MAX_CHAT_ID_CHARS {
        return Err(validation_error(
            "telegram_chat_id",
            "telegram chat id may not be greater than 128 characters",
        ));
    }
    if telegram_chat_id
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(validation_error("telegram_chat_id", "telegram chat id is invalid"));
    }

    let telegram_bot_token_enc = match nonblank(input.telegram_bot_token.as_deref()) {
        Some(raw) => {
            if raw.chars().count() > MAX_CHANNEL_SECRET_CHARS {
                return Err(validation_error(
                    "telegram_bot_token",
                    "telegram bot token may not be greater than 500 characters",
                ));
            }
            laravel::crypt::encrypt_string(raw)?
        }
        None => current.telegram_bot_token_enc.clone(),
    };

    let telegram_message_thread_id = input.telegram_message_thread_id;
    if let Some(thread_id) = telegram_message_thread_id
        && thread_id <= 0
    {
        return Err(validation_error(
            "telegram_message_thread_id",
            "message thread id must be positive",
        ));
    }

    if telegram_enabled {
        if !secret_is_usable(&telegram_bot_token_enc) {
            return Err(validation_error("telegram_bot_token", "telegram bot token is required"));
        }
        if telegram_chat_id.is_empty() {
            return Err(validation_error("telegram_chat_id", "telegram chat id is required"));
        }
        if !is_valid_telegram_chat_id(&telegram_chat_id) {
            return Err(validation_error("telegram_chat_id", "telegram chat id is invalid"));
        }
    }

    let whatsapp_enabled = input.whatsapp_enabled.unwrap_or(current.whatsapp_enabled);
    let whatsapp_gateway_url = input
        .whatsapp_gateway_url
        .as_deref()
        .map(str::trim)
        .map(str::to_owned)
        .unwrap_or_else(|| current.whatsapp_gateway_url.trim().to_owned());
    if whatsapp_gateway_url.chars().count() > MAX_GATEWAY_URL_CHARS {
        return Err(validation_error(
            "whatsapp_gateway_url",
            "whatsapp gateway url may not be greater than 1000 characters",
        ));
    }
    let whatsapp_target = input
        .whatsapp_target
        .as_deref()
        .map(str::trim)
        .map(str::to_owned)
        .unwrap_or_else(|| current.whatsapp_target.trim().to_owned());
    if whatsapp_target.chars().count() > MAX_TARGET_CHARS {
        return Err(validation_error(
            "whatsapp_target",
            "whatsapp target may not be greater than 128 characters",
        ));
    }
    if whatsapp_target.chars().any(char::is_control) {
        return Err(validation_error("whatsapp_target", "whatsapp target is invalid"));
    }
    let whatsapp_api_key_enc = match nonblank(input.whatsapp_api_key.as_deref()) {
        Some(raw) => {
            if raw.chars().count() > MAX_CHANNEL_SECRET_CHARS {
                return Err(validation_error(
                    "whatsapp_api_key",
                    "whatsapp api key may not be greater than 500 characters",
                ));
            }
            laravel::crypt::encrypt_string(raw)?
        }
        None => current.whatsapp_api_key_enc.clone(),
    };
    if whatsapp_enabled {
        if !notification_channels::is_safe_public_https_url(&whatsapp_gateway_url) {
            return Err(validation_error(
                "whatsapp_gateway_url",
                "whatsapp gateway url must be a safe public https url",
            ));
        }
        if whatsapp_target.is_empty() {
            return Err(validation_error("whatsapp_target", "whatsapp target is required"));
        }
    }

    Ok(ResolvedChannelSettings {
        telegram_enabled,
        telegram_bot_token_enc,
        telegram_chat_id,
        telegram_message_thread_id,
        whatsapp_enabled,
        whatsapp_gateway_url,
        whatsapp_target,
        whatsapp_api_key_enc,
    })
}

fn nonblank(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn secret_is_usable(encrypted: &str) -> bool {
    let encrypted = encrypted.trim();
    !encrypted.is_empty() && laravel::crypt::decrypt_string(encrypted).is_ok_and(|plain| !plain.trim().is_empty())
}

fn is_valid_telegram_chat_id(chat_id: &str) -> bool {
    if let Some(username) = chat_id.strip_prefix('@') {
        return !username.is_empty()
            && username.chars().count() <= 32
            && username
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_');
    }
    let digits = chat_id.strip_prefix('-').unwrap_or(chat_id);
    !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit())
}

fn validation_error(field: &'static str, message: &str) -> AppError {
    AppError::Validation {
        field,
        message: message.to_owned(),
    }
}

fn normalize_officer_recipients(raw: &str) -> Result<String, AppError> {
    if raw.chars().count() > MAX_OFFICER_RECIPIENT_CHARS {
        return Err(officer_recipients_error(
            "officer recipients may not be greater than 4000 characters",
        ));
    }

    let mut seen = HashSet::new();
    let mut recipients = Vec::new();
    for part in raw.split(',') {
        let candidate = part.trim().to_lowercase();
        if candidate.is_empty() {
            continue;
        }
        if !validate_email(&candidate) {
            return Err(officer_recipients_error(
                "officer recipients must be valid email addresses",
            ));
        }
        if !seen.insert(candidate.clone()) {
            continue;
        }
        recipients.push(candidate);
        if recipients.len() > MAX_OFFICER_RECIPIENTS {
            return Err(officer_recipients_error(
                "officer recipients may not contain more than 50 email addresses",
            ));
        }
    }

    let joined = recipients.join(",");
    if joined.chars().count() > MAX_OFFICER_RECIPIENT_CHARS {
        return Err(officer_recipients_error(
            "officer recipients may not be greater than 4000 characters",
        ));
    }

    Ok(joined)
}

fn officer_recipients_error(message: &str) -> AppError {
    AppError::Validation {
        field: "officer_recipients",
        message: message.to_owned(),
    }
}

pub async fn list_outbox(auth: &AuthUser, limit: Option<i64>) -> Result<EmailOutboxListDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let workspace_id = auth.workspace_id;
    let total = db::query!("SELECT count(*) AS count FROM email_outbox WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let rows = db::query!(
        "SELECT id, purpose, recipient, subject, status, attempts, last_error, created_at, sent_at
         FROM email_outbox
         WHERE workspace_id = {workspace_id}
         ORDER BY created_at DESC, id DESC
         LIMIT {limit}"
    )
    .select_as::<OutboxItemRow>()
    .await?;

    Ok(EmailOutboxListDto {
        items: rows.into_iter().map(OutboxItemRow::into_dto).collect(),
        total,
    })
}

pub async fn enqueue(auth: &AuthUser, input: EnqueueEmailInput) -> Result<EmailOutboxItemDto, AppError> {
    enqueue_for_workspace(auth.workspace_id, Some(auth.id), input).await
}

pub async fn enqueue_for_workspace(
    workspace_id: Uuid,
    sender_user_id: Option<Uuid>,
    input: EnqueueEmailInput,
) -> Result<EmailOutboxItemDto, AppError> {
    enqueue_for_workspace_with_optional_id(workspace_id, sender_user_id, input, None).await
}

pub async fn enqueue_for_workspace_with_id(
    workspace_id: Uuid,
    sender_user_id: Option<Uuid>,
    outbox_id: Uuid,
    input: EnqueueEmailInput,
) -> Result<EmailOutboxItemDto, AppError> {
    enqueue_for_workspace_with_optional_id(workspace_id, sender_user_id, input, Some(outbox_id)).await
}

async fn enqueue_for_workspace_with_optional_id(
    workspace_id: Uuid,
    sender_user_id: Option<Uuid>,
    input: EnqueueEmailInput,
    fixed_outbox_id: Option<Uuid>,
) -> Result<EmailOutboxItemDto, AppError> {
    let recipient = input.recipient.trim();
    if recipient.is_empty() {
        return Err(AppError::Validation {
            field: "recipient",
            message: "recipient is required".to_owned(),
        });
    }
    if !validate_email(recipient) {
        return Err(AppError::Validation {
            field: "recipient",
            message: "recipient must be a valid email address".to_owned(),
        });
    }

    if input.subject.chars().any(|character| matches!(character, '\r' | '\n')) {
        return Err(AppError::Validation {
            field: "subject",
            message: "subject must not contain line breaks".to_owned(),
        });
    }
    let subject = input.subject.trim();
    if subject.is_empty() {
        return Err(AppError::Validation {
            field: "subject",
            message: "subject is required".to_owned(),
        });
    }
    if subject.chars().count() > MAX_SUBJECT_CHARS {
        return Err(AppError::Validation {
            field: "subject",
            message: "subject may not be greater than 255 characters".to_owned(),
        });
    }

    if input.body_html.trim().is_empty() {
        return Err(AppError::Validation {
            field: "body_html",
            message: "body_html is required".to_owned(),
        });
    }
    let body_html = input.body_html;
    let body_text = input.body_text.unwrap_or_default();

    let purpose = input
        .purpose
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_PURPOSE)
        .to_owned();
    if purpose.chars().count() > MAX_PURPOSE_CHARS {
        return Err(AppError::Validation {
            field: "purpose",
            message: "purpose may not be greater than 64 characters".to_owned(),
        });
    }

    let outbox_id = fixed_outbox_id.unwrap_or_else(laravel::str::uuid7);
    let inserted: Option<Uuid> = db::query!(
        "INSERT INTO email_outbox
         (id, workspace_id, sender_user_id, purpose, recipient, subject, body_html, body_text,
          status, attempts, created_at, updated_at)
         VALUES ({outbox_id}, {workspace_id}, {sender_user_id}, {purpose}, {recipient}, {subject},
                 {body_html}, {body_text}, 'pending', 0, clock_timestamp(), clock_timestamp())
         ON CONFLICT (id) DO NOTHING
         RETURNING id"
    )
    .insert_returning_as::<Uuid>()
    .await?;
    if inserted.is_none() {
        return load_outbox_item(outbox_id)
            .await?
            .ok_or_else(|| AppError::Internal("Email outbox item is missing after enqueue.".to_owned()));
    }

    if let Err(error) = (SendOutboxEmailJob { outbox_id }).dispatch().await {
        let last_error = truncate_error(&error.to_string());
        let _ = db::query!(
            "UPDATE email_outbox
             SET status = 'failed', last_error = {last_error}, updated_at = clock_timestamp()
             WHERE id = {outbox_id} AND status = 'pending'"
        )
        .update()
        .await;

        return Err(AppError::from(error));
    }

    load_outbox_item(outbox_id)
        .await?
        .ok_or_else(|| AppError::Internal("Email outbox item is missing after enqueue.".to_owned()))
}

pub async fn send_test_email(auth: &AuthUser) -> Result<EmailOutboxItemDto, AppError> {
    let is_admin = matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN);
    if !auth.has_permission(PERM_SETTINGS) || !is_admin {
        return Err(AppError::Forbidden);
    }

    let user_id = auth.id;
    let workspace_id = auth.workspace_id;
    let Some(recipient) = db::query!(
        "SELECT u.email, u.name, w.name AS workspace_name
         FROM users u
         JOIN memberships m ON m.user_id = u.id
         JOIN workspaces w ON w.id = m.workspace_id
         WHERE u.id = {user_id} AND u.is_active = true
           AND m.workspace_id = {workspace_id} AND m.is_active = true"
    )
    .select_one_as::<TestRecipientRow>()
    .await?
    else {
        return Err(AppError::WorkspaceUserNotFound);
    };

    let sent_label = laravel::now().format("%Y-%m-%d %H:%M:%S UTC");
    let safe_name = message_templates::html_escape(&recipient.name);
    let safe_workspace = message_templates::html_escape(&recipient.workspace_name);
    let body_html = format!(
        "<p>Halo {safe_name},</p>\
         <p>Ini adalah email tes dari workspace <strong>{safe_workspace}</strong> yang dikirim pada {sent_label}.</p>\
         <p>Jika Anda menerima email ini, konfigurasi pengiriman email Nuralink sudah berfungsi.</p>"
    );
    let body_text = format!(
        "Halo {},\n\nIni adalah email tes dari workspace {} yang dikirim pada {sent_label}.\n\n\
         Jika Anda menerima email ini, konfigurasi pengiriman email Nuralink sudah berfungsi.",
        recipient.name, recipient.workspace_name
    );

    enqueue(
        auth,
        EnqueueEmailInput {
            recipient: recipient.email,
            subject: TEST_EMAIL_SUBJECT.to_owned(),
            body_html,
            body_text: Some(body_text),
            purpose: Some(PURPOSE_SYSTEM_TEST.to_owned()),
        },
    )
    .await
}

pub async fn notify_submission_created(context: SubmissionNotificationContext) -> Result<(), AppError> {
    let settings = load_settings_for_workspace(context.workspace_id).await?;
    let email_enabled = settings.officer_notifications_enabled || settings.respondent_receipt_enabled;
    let channels = if settings.telegram_enabled || settings.whatsapp_enabled {
        match notification_channels::load_channel_settings(context.workspace_id).await {
            Ok(config) => Some(config),
            Err(error) => {
                tracing::warn!(%error, "notification channel settings could not be loaded");
                None
            }
        }
    } else {
        None
    };
    let telegram_ready = channels.as_ref().is_some_and(|config| {
        config.telegram_enabled
            && config
                .telegram_bot_token
                .as_deref()
                .is_some_and(|token| !token.trim().is_empty())
            && !config.telegram_chat_id.trim().is_empty()
    });
    let whatsapp_ready = channels.as_ref().is_some_and(|config| {
        config.whatsapp_enabled
            && !config.whatsapp_gateway_url.trim().is_empty()
            && !config.whatsapp_target.trim().is_empty()
    });
    if !email_enabled && !telegram_ready && !whatsapp_ready {
        return Ok(());
    }

    let templates = message_templates::templates_for_workspace(context.workspace_id).await;
    let form_title = context.page_title.trim().to_owned();
    let receipt_number = context.receipt_number.trim().to_owned();
    let submitted_at = context.submitted_at.format("%Y-%m-%d %H:%M:%S UTC");
    let detail_lines = build_response_detail_lines(&context.fields, &context.answers);
    let response_details = if detail_lines.is_empty() {
        "-".to_owned()
    } else {
        detail_lines.join("\n")
    };
    let response_url = absolute_app_url(&format!(
        "/responses?asset={}&submission={}",
        context.asset_id, context.submission_id
    ));
    let verify_url = absolute_app_url(&format!("/p/{}?receipt={receipt_number}", context.slug.trim()));

    if telegram_ready {
        let text = notification_channels::format_channel_alert(
            &form_title,
            &receipt_number,
            &submitted_at,
            &detail_lines,
            Some(&response_url),
            true,
        );
        if let Err(error) = (SendChannelAlertJob {
            workspace_id: context.workspace_id,
            channel: CHANNEL_TELEGRAM.to_owned(),
            text,
        })
        .dispatch()
        .await
        {
            tracing::warn!(%error, "telegram alert job could not be dispatched");
        }
    }
    if whatsapp_ready {
        let text = notification_channels::format_channel_alert(
            &form_title,
            &receipt_number,
            &submitted_at,
            &detail_lines,
            Some(&response_url),
            false,
        );
        if let Err(error) = (SendChannelAlertJob {
            workspace_id: context.workspace_id,
            channel: CHANNEL_WHATSAPP.to_owned(),
            text,
        })
        .dispatch()
        .await
        {
            tracing::warn!(%error, "whatsapp alert job could not be dispatched");
        }
    }

    if settings.officer_notifications_enabled {
        let recipients = match context.broadcast_recipients.clone() {
            Some(recipients) => recipients,
            None => match resolve_officer_recipients(context.workspace_id, &settings.officer_recipients).await {
                Ok(recipients) => recipients,
                Err(error) => {
                    tracing::warn!(%error, "officer notification recipients could not be resolved");
                    Vec::new()
                }
            },
        };
        let values = template_values(&[
            ("form_title", form_title.clone()),
            ("receipt_number", receipt_number.clone()),
            ("submitted_at", submitted_at.clone()),
            ("status", "Pending".to_owned()),
            ("response_details", response_details.clone()),
            ("response_url", response_url),
        ]);
        let (subject, body_text) = render_email_template(&templates, TEMPLATE_OFFICER_NOTIFICATION, &values);
        for recipient in recipients {
            enqueue_best_effort(
                context.workspace_id,
                PURPOSE_OFFICER_NOTIFICATION,
                recipient,
                subject.clone(),
                body_text.clone(),
            )
            .await;
        }
    }

    if settings.respondent_receipt_enabled
        && let Some(recipient) = respondent_email_from_answers(&context.fields, &context.answers)
    {
        let values = template_values(&[
            ("form_title", form_title),
            ("receipt_number", receipt_number),
            ("submitted_at", submitted_at),
            ("status", "Pending".to_owned()),
            ("response_details", response_details),
            ("verify_url", verify_url),
        ]);
        let (subject, body_text) = render_email_template(&templates, TEMPLATE_RESPONDENT_RECEIPT, &values);
        enqueue_best_effort(
            context.workspace_id,
            PURPOSE_RESPONDENT_RECEIPT,
            recipient,
            subject,
            body_text,
        )
        .await;
    }

    Ok(())
}

pub async fn notify_review_updated(context: ReviewNotificationContext) -> Result<(), AppError> {
    let settings = load_settings_for_workspace(context.workspace_id).await?;
    if !settings.review_notifications_enabled {
        return Ok(());
    }
    let Some(status_label) = review_status_label(&context.status) else {
        return Ok(());
    };
    let Some(recipient) = respondent_email_from_answers(&context.fields, &context.answers) else {
        return Ok(());
    };

    let form_title = context.page_title.trim();
    let receipt_number = context.receipt_number.trim();
    let verify_url = absolute_app_url(&format!("/p/{}?receipt={receipt_number}", context.slug.trim()));
    let subject = sanitize_subject(&format!("Update pengajuan: {form_title} (#{receipt_number})"));

    let mut body_text =
        format!("Halo,\n\nPengajuan {form_title} (#{receipt_number}) telah diperbarui.\nStatus: {status_label}");
    if context.status == "rejected" {
        let reason = context.reason.trim();
        if !reason.is_empty() {
            body_text.push_str(&format!("\nAlasan: {reason}"));
        }
    }
    body_text.push_str(&format!("\n\nLihat pengajuan: {verify_url}"));

    enqueue_best_effort(
        context.workspace_id,
        PURPOSE_REVIEW_DECISION,
        recipient,
        subject,
        body_text,
    )
    .await;

    Ok(())
}

pub fn respondent_email_from_answers(
    fields: &[FieldDto],
    answers: &BTreeMap<String, SubmissionAnswerDto>,
) -> Option<String> {
    for field in fields {
        if is_input_field(&field.field_type)
            && field.field_type == "email"
            && let Some(email) = answers.get(&field.id).and_then(answer_email)
        {
            return Some(email);
        }
    }

    for field in fields {
        if is_input_field(&field.field_type)
            && field.label.to_lowercase().contains("email")
            && let Some(email) = answers.get(&field.id).and_then(answer_email)
        {
            return Some(email);
        }
    }

    None
}

fn answer_email(answer: &SubmissionAnswerDto) -> Option<String> {
    if answer.pin_protected {
        return None;
    }
    let Value::String(raw) = &answer.value else {
        return None;
    };
    let candidate = raw.trim();
    validate_email(candidate).then(|| candidate.to_owned())
}

async fn resolve_officer_recipients(workspace_id: Uuid, configured: &str) -> Result<Vec<String>, AppError> {
    let mut recipients = Vec::new();
    let mut seen = HashSet::new();
    for part in configured.split(',') {
        let candidate = part.trim().to_lowercase();
        if candidate.is_empty() || !validate_email(&candidate) || !seen.insert(candidate.clone()) {
            continue;
        }
        recipients.push(candidate);
        if recipients.len() >= MAX_OFFICER_RECIPIENTS {
            break;
        }
    }
    if !recipients.is_empty() {
        return Ok(recipients);
    }

    let limit = i64::try_from(MAX_FALLBACK_OFFICER_RECIPIENTS).unwrap_or(20);
    let rows = db::query!(
        "SELECT DISTINCT u.email
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         WHERE m.workspace_id = {workspace_id}
           AND m.is_active = true
           AND u.is_active = true
           AND m.role_id IN ('super_admin', 'admin')
         ORDER BY u.email
         LIMIT {limit}"
    )
    .select_as::<OfficerRecipientRow>()
    .await?;

    let mut fallback = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        let candidate = row.email.trim().to_lowercase();
        if candidate.is_empty() || !validate_email(&candidate) || !seen.insert(candidate.clone()) {
            continue;
        }
        fallback.push(candidate);
        if fallback.len() >= MAX_FALLBACK_OFFICER_RECIPIENTS {
            break;
        }
    }

    Ok(fallback)
}

/// Resolves the current officer notification recipients using the workspace
/// settings (configured recipient list, falling back to active admins).
pub async fn officer_notification_recipients(workspace_id: Uuid) -> Vec<String> {
    let settings = match load_settings_for_workspace(workspace_id).await {
        Ok(settings) => settings,
        Err(error) => {
            tracing::warn!(%error, "officer notification settings could not be loaded");
            return Vec::new();
        }
    };
    match resolve_officer_recipients(workspace_id, &settings.officer_recipients).await {
        Ok(recipients) => recipients,
        Err(error) => {
            tracing::warn!(%error, "officer notification recipients could not be resolved");
            Vec::new()
        }
    }
}

fn build_response_detail_lines(fields: &[FieldDto], answers: &BTreeMap<String, SubmissionAnswerDto>) -> Vec<String> {
    let mut lines = Vec::new();
    for field in fields {
        if !is_input_field(&field.field_type) {
            continue;
        }
        let fallback_label = answers
            .get(&field.id)
            .map(|answer| answer.label.as_str())
            .filter(|label| !label.trim().is_empty())
            .unwrap_or(field.id.as_str());
        let raw_label = if field.label.trim().is_empty() {
            fallback_label
        } else {
            field.label.as_str()
        };
        let label: String = raw_label
            .chars()
            .map(|character| {
                if matches!(character, '\r' | '\n') {
                    ' '
                } else {
                    character
                }
            })
            .collect();
        let label = label.trim();
        let value = match answers.get(&field.id) {
            Some(answer) if answer.pin_protected => REDACTED_PIN.to_owned(),
            Some(answer) if answer.sensitive => REDACTED_SENSITIVE.to_owned(),
            Some(answer) => display_answer_value(&answer.value),
            None => "-".to_owned(),
        };
        lines.push(format!("{label}: {value}"));
    }

    lines
}

fn display_answer_value(value: &Value) -> String {
    let text = match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(true) => "Ya".to_owned(),
        Value::Bool(false) => "Tidak".to_owned(),
        Value::Number(number) => number.to_string(),
        Value::Array(items) => items
            .iter()
            .map(display_answer_value)
            .filter(|item| item.as_str() != "-")
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        "-".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn template_values(entries: &[(&str, String)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn render_email_template(
    templates: &[TemplateDto],
    group_id: &str,
    values: &BTreeMap<String, String>,
) -> (String, String) {
    let template = find_email_template(templates, group_id);
    let rendered_subject = sanitize_subject(&message_templates::render_subject(&template.subject, values));
    let subject = if rendered_subject.is_empty() {
        sanitize_subject(&format!(
            "Notifikasi pengajuan: {} (#{})",
            values.get("form_title").map(String::as_str).unwrap_or_default(),
            values.get("receipt_number").map(String::as_str).unwrap_or_default()
        ))
    } else {
        rendered_subject
    };
    let mut body_text = message_templates::render_body(&template.id, &template.body, values);
    if body_text.trim().is_empty() {
        body_text =
            message_templates::render_template("{{form_title}} (#{{receipt_number}})\n\n{{response_details}}", values);
    }

    (subject, body_text)
}

fn find_email_template(templates: &[TemplateDto], group_id: &str) -> TemplateDto {
    templates
        .iter()
        .find(|template| template.id == group_id)
        .or_else(|| templates.iter().find(|template| template.group == group_id))
        .cloned()
        .or_else(|| {
            message_templates::stock_templates()
                .into_iter()
                .find(|template| template.group == group_id)
        })
        .unwrap_or_else(|| TemplateDto {
            id: group_id.to_owned(),
            group: group_id.to_owned(),
            name: group_id.to_owned(),
            subject: "Notifikasi pengajuan: {{form_title}} (#{{receipt_number}})".to_owned(),
            body: "{{form_title}} (#{{receipt_number}})\n\n{{response_details}}".to_owned(),
        })
}

async fn enqueue_best_effort(
    workspace_id: Uuid,
    purpose: &'static str,
    recipient: String,
    subject: String,
    body_text: String,
) {
    let input = EnqueueEmailInput {
        recipient,
        subject,
        body_html: message_templates::render_email_html(&body_text),
        body_text: Some(body_text),
        purpose: Some(purpose.to_owned()),
    };
    if let Err(error) = enqueue_for_workspace(workspace_id, None, input).await {
        tracing::warn!(%error, purpose, "automatic notification email could not be enqueued");
    }
}

fn review_status_label(status: &str) -> Option<&'static str> {
    match status {
        "approved" => Some("Disetujui"),
        "rejected" => Some("Ditolak"),
        _ => None,
    }
}

pub(crate) fn sanitize_subject(raw: &str) -> String {
    let single_line: String = raw
        .chars()
        .map(|character| {
            if matches!(character, '\r' | '\n') {
                ' '
            } else {
                character
            }
        })
        .collect();
    single_line.trim().chars().take(MAX_SUBJECT_CHARS).collect()
}

pub(crate) fn absolute_app_url(path: &str) -> String {
    let base = laravel::config().app.url.trim().trim_end_matches('/').to_owned();
    if base.starts_with("http://") || base.starts_with("https://") {
        format!("{base}{path}")
    } else {
        path.to_owned()
    }
}

pub async fn send_outbox_item(outbox_id: Uuid) -> Result<(), AppError> {
    let Some(row) = db::query!(
        "SELECT recipient, subject, body_html, body_text, status
         FROM email_outbox
         WHERE id = {outbox_id}"
    )
    .select_one_as::<OutboxDeliveryRow>()
    .await?
    else {
        return Ok(());
    };

    if row.status != STATUS_PENDING {
        return Ok(());
    }

    let message = Message::new()
        .subject(row.subject)
        .html(row.body_html)
        .text(row.body_text);
    match mail::to(row.recipient.as_str()).send(message).await {
        Ok(_) => {
            db::query!(
                "UPDATE email_outbox
                 SET status = 'sent', sent_at = clock_timestamp(), updated_at = clock_timestamp(),
                     attempts = attempts + 1, last_error = NULL
                 WHERE id = {outbox_id} AND status = 'pending'"
            )
            .update()
            .await?;

            Ok(())
        }
        Err(error) => {
            let last_error = truncate_error(&error.to_string());
            db::query!(
                "UPDATE email_outbox
                 SET status = 'failed', last_error = {last_error}, attempts = attempts + 1,
                     updated_at = clock_timestamp()
                 WHERE id = {outbox_id} AND status = 'pending'"
            )
            .update()
            .await?;

            // Delivery failures are recorded on the outbox row instead of failing the job, so the
            // queue doesn't retry content the mailer rejected and the row keeps the visible error.
            Ok(())
        }
    }
}

async fn load_outbox_item(outbox_id: Uuid) -> Result<Option<EmailOutboxItemDto>, AppError> {
    let row = db::query!(
        "SELECT id, purpose, recipient, subject, status, attempts, last_error, created_at, sent_at
         FROM email_outbox
         WHERE id = {outbox_id}"
    )
    .select_one_as::<OutboxItemRow>()
    .await?;

    Ok(row.map(OutboxItemRow::into_dto))
}

fn env_value(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn truncate_error(message: &str) -> String {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return "Email delivery failed".to_owned();
    }

    trimmed.chars().take(MAX_ERROR_CHARS).collect()
}

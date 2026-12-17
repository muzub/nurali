use laravel::db;
use laravel::mail::{self, Message};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};

use crate::auth::{AuthUser, PERM_SETTINGS, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::notifications::{EmailOutboxItemDto, EmailOutboxListDto, EmailSettingsDto, EnqueueEmailInput};
use crate::jobs::SendOutboxEmailJob;
use crate::services::message_templates;
use crate::support::AppError;

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 200;
const MAX_RECIPIENT_CHARS: usize = 320;
const MAX_SUBJECT_CHARS: usize = 255;
const MAX_PURPOSE_CHARS: usize = 64;
const MAX_ERROR_CHARS: usize = 500;
const STATUS_PENDING: &str = "pending";
const DEFAULT_PURPOSE: &str = "system";
const PURPOSE_SYSTEM_TEST: &str = "system_test";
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

    let outbox_id = laravel::str::uuid7();
    let workspace_id = auth.workspace_id;
    let sender_user_id = auth.id;

    db::query!(
        "INSERT INTO email_outbox
         (id, workspace_id, sender_user_id, purpose, recipient, subject, body_html, body_text,
          status, attempts, created_at, updated_at)
         VALUES ({outbox_id}, {workspace_id}, {sender_user_id}, {purpose}, {recipient}, {subject},
                 {body_html}, {body_text}, 'pending', 0, clock_timestamp(), clock_timestamp())"
    )
    .insert()
    .await?;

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

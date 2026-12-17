use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmailOutboxItemDto {
    pub id: Uuid,
    pub purpose: String,
    pub recipient: String,
    pub subject: String,
    pub status: String,
    pub attempts: i32,
    pub last_error: Option<String>,
    pub created_at: Timestamp,
    pub sent_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmailOutboxListDto {
    pub items: Vec<EmailOutboxItemDto>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmailSettingsDto {
    pub mailer: String,
    pub from_address: String,
    pub from_name: String,
    pub queue_connection: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnqueueEmailInput {
    pub recipient: String,
    pub subject: String,
    pub body_html: String,
    pub body_text: Option<String>,
    pub purpose: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotificationSettingsDto {
    pub officer_notifications_enabled: bool,
    pub respondent_receipt_enabled: bool,
    pub review_notifications_enabled: bool,
    pub officer_recipients: String,
    pub telegram_enabled: bool,
    pub telegram_chat_id: String,
    pub telegram_message_thread_id: Option<i64>,
    pub telegram_bot_token_set: bool,
    pub whatsapp_enabled: bool,
    pub whatsapp_gateway_url: String,
    pub whatsapp_target: String,
    pub whatsapp_api_key_set: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UpdateNotificationSettingsRequest {
    pub officer_notifications_enabled: bool,
    pub respondent_receipt_enabled: bool,
    pub review_notifications_enabled: bool,
    pub officer_recipients: String,
    pub telegram_enabled: Option<bool>,
    pub telegram_chat_id: Option<String>,
    pub telegram_message_thread_id: Option<i64>,
    pub telegram_bot_token: Option<String>,
    pub whatsapp_enabled: Option<bool>,
    pub whatsapp_gateway_url: Option<String>,
    pub whatsapp_target: Option<String>,
    pub whatsapp_api_key: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateNotificationSettingsInput {
    pub officer_notifications_enabled: bool,
    pub respondent_receipt_enabled: bool,
    pub review_notifications_enabled: bool,
    pub officer_recipients: String,
    pub telegram_enabled: Option<bool>,
    pub telegram_chat_id: Option<String>,
    pub telegram_message_thread_id: Option<i64>,
    pub telegram_bot_token: Option<String>,
    pub whatsapp_enabled: Option<bool>,
    pub whatsapp_gateway_url: Option<String>,
    pub whatsapp_target: Option<String>,
    pub whatsapp_api_key: Option<String>,
}

impl From<UpdateNotificationSettingsRequest> for UpdateNotificationSettingsInput {
    fn from(request: UpdateNotificationSettingsRequest) -> Self {
        Self {
            officer_notifications_enabled: request.officer_notifications_enabled,
            respondent_receipt_enabled: request.respondent_receipt_enabled,
            review_notifications_enabled: request.review_notifications_enabled,
            officer_recipients: request.officer_recipients,
            telegram_enabled: request.telegram_enabled,
            telegram_chat_id: request.telegram_chat_id,
            telegram_message_thread_id: request.telegram_message_thread_id,
            telegram_bot_token: request.telegram_bot_token,
            whatsapp_enabled: request.whatsapp_enabled,
            whatsapp_gateway_url: request.whatsapp_gateway_url,
            whatsapp_target: request.whatsapp_target,
            whatsapp_api_key: request.whatsapp_api_key,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TestNotificationChannelRequest {
    pub channel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotificationChannelTestResponse {
    pub success: bool,
    pub message: String,
}

#[laravel::query]
pub struct EmailOutboxQuery {
    pub limit: Option<i64>,
}

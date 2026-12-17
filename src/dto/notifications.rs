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

#[laravel::query]
pub struct EmailOutboxQuery {
    pub limit: Option<i64>,
}

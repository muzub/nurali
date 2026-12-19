use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dto::message_templates::TemplateDto;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiscussionMentionDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub officer_id: Option<String>,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscussionMessageDto {
    pub id: Uuid,
    pub submission_id: Uuid,
    pub author_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mentions: Option<Vec<DiscussionMentionDto>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscussionCapabilitiesDto {
    pub can_view_answers: bool,
    pub can_read_thread: bool,
    pub can_send_message: bool,
    pub can_change_status: bool,
    pub can_view_sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscussionThreadDto {
    pub message_templates: Vec<TemplateDto>,
    pub messages: Vec<DiscussionMessageDto>,
    pub capabilities: DiscussionCapabilitiesDto,
    pub status: String,
    pub receipt: String,
    pub page_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_name: Option<String>,
    pub unread_count: i64,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DiscussionActionRequest {
    pub body: Option<String>,
    pub status: Option<String>,
    pub expected_status: Option<String>,
    pub client_action_id: Option<String>,
    pub mentions: Option<Vec<DiscussionMentionDto>>,
    pub notify_emails: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct WhatsAppIntentRequest {
    pub phone: Option<String>,
    pub target_name: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscussionActionResultDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<DiscussionMessageDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub status_changed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notified_count: Option<i64>,
    pub messages: Vec<DiscussionMessageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MarkReadResponseDto {
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WhatsAppIntentResponseDto {
    pub ok: bool,
    pub link: String,
    pub phone: String,
}

#[laravel::query]
#[derive(Debug, Clone, Default)]
pub struct DiscussionThreadQuery {
    pub before: Option<String>,
    pub limit: Option<String>,
}

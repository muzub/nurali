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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscussionAttachmentDto {
    pub id: Uuid,
    pub name: String,
    pub size: i64,
    pub mime_type: String,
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
    pub attachments: Option<Vec<DiscussionAttachmentDto>>,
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
    #[serde(default)]
    pub attachment_ids: Option<Vec<Uuid>>,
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

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct IssueDiscussionLinkRequest {
    pub page_officer_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IssuedDiscussionLinkDto {
    pub page_officer_id: String,
    pub officer_id: String,
    pub link: String,
    pub expires_at: Timestamp,
    pub reused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccessCapabilitiesDto {
    pub view_answers: bool,
    pub send_message: bool,
    pub change_status: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccessActorDto {
    pub display_name: String,
    pub role_label: String,
    pub kind: String,
    pub source: String,
    pub access_state: String,
    pub capabilities: AccessCapabilitiesDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccessListDto {
    pub scope: String,
    pub total: i64,
    pub actors: Vec<AccessActorDto>,
    pub next_cursor: Option<String>,
}

#[laravel::query]
#[derive(Debug, Clone, Default)]
pub struct AccessListQuery {
    pub q: Option<String>,
    pub kind: Option<String>,
    pub capability: Option<String>,
    pub limit: Option<String>,
    pub after: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PublicDiscussionExchangeRequest {
    pub token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicDiscussionExchangeResponseDto {
    pub success: bool,
    #[serde(rename = "csrf_token")]
    pub csrf_token: String,
    #[serde(rename = "expiresAt")]
    pub expires_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicDiscussionPageDto {
    pub title: String,
    pub receipt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PublicDiscussionAnswerDto {
    pub field_id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PublicDiscussionResponseDto {
    pub status: String,
    pub answers: Vec<PublicDiscussionAnswerDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicDiscussionViewerDto {
    pub name: String,
    pub role_label: String,
    pub is_external: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicDiscussionCapabilitiesDto {
    pub can_view_answers: bool,
    pub can_read_thread: bool,
    pub can_send_message: bool,
    pub can_change_status: bool,
    pub can_view_sensitive: bool,
}

impl From<&DiscussionCapabilitiesDto> for PublicDiscussionCapabilitiesDto {
    fn from(value: &DiscussionCapabilitiesDto) -> Self {
        Self {
            can_view_answers: value.can_view_answers,
            can_read_thread: value.can_read_thread,
            can_send_message: value.can_send_message,
            can_change_status: value.can_change_status,
            can_view_sensitive: value.can_view_sensitive,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PublicDiscussionContextDto {
    pub reply_templates: Vec<TemplateDto>,
    pub page: PublicDiscussionPageDto,
    pub response: PublicDiscussionResponseDto,
    pub viewer: PublicDiscussionViewerDto,
    pub capabilities: PublicDiscussionCapabilitiesDto,
    #[serde(rename = "csrf_token")]
    pub csrf_token: String,
    pub messages: Vec<DiscussionMessageDto>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicDiscussionLogoutResponseDto {
    pub success: bool,
    #[serde(rename = "cookieExpired")]
    pub cookie_expired: bool,
}

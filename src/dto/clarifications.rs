use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::dto::message_templates::TemplateDto;
use crate::dto::tickets::StageTagDto;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClarificationFileDto {
    pub file_id: Uuid,
    pub original_filename: String,
    pub file_size: i64,
    pub mime_type: String,
    pub preview_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicReplyDto {
    pub id: Uuid,
    pub status: String,
    pub form_title: String,
    pub page_slug: String,
    pub receipt_number: String,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub officer_name: String,
    pub officer_message: String,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub submitted_at: Option<Timestamp>,
    pub reply_text: String,
    pub files: Vec<ClarificationFileDto>,
    pub officer_phone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicClarificationDto {
    #[serde(flatten)]
    pub reply: PublicReplyDto,
    pub is_new: bool,
    pub guidance_files: Option<Vec<ClarificationFileDto>>,
    pub confirmation_template: Option<TemplateDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClarificationViewDto {
    #[serde(rename = "new")]
    pub is_new: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StaffClarificationDto {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub criterion_ids: Vec<String>,
    pub id: Uuid,
    pub submission_id: Uuid,
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    pub recipient_phone: String,
    pub recipient_name: String,
    pub officer_user_id: Option<Uuid>,
    pub officer_name: String,
    pub officer_message: String,
    pub reply_text: String,
    pub reply_file_ids: Vec<Uuid>,
    pub status: String,
    pub expires_at: Timestamp,
    pub submitted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub viewed_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<ClarificationFileDto>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClarificationListDto {
    pub clarifications: Vec<StaffClarificationDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewStateDto {
    pub required_evidence: BTreeMap<String, String>,
    pub revision: i64,
    pub data_revision: i64,
    pub stage: String,
    pub status: String,
    pub owner_id: String,
    pub owner_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_email: Option<String>,
    pub checks: Vec<serde_json::Value>,
    pub criteria: Vec<serde_json::Value>,
    pub evidence: Vec<serde_json::Value>,
    pub blocking_requests: i64,
    pub reason: String,
    pub can_take_over: bool,
    pub can_delegate: bool,
    pub checked_in: bool,
    pub can_act: bool,
    pub current_actor_id: String,
    pub can_notify_applicant: bool,
    pub identity_source: String,
    #[serde(default)]
    pub stage_tag: Option<StageTagDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla: Option<crate::dto::ticket_sla::TicketSlaDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateClarificationResponseDto {
    pub clarification: StaffClarificationDto,
    pub token: String,
    pub link: String,
    pub review_state: ReviewStateDto,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CreateClarificationRequest {
    pub expected_revision: Option<i64>,
    pub officer_message: Option<String>,
    pub recipient_phone: Option<String>,
    pub recipient_name: Option<String>,
    pub criterion_ids: Option<Vec<String>>,
    pub ttl_days: Option<i64>,
    pub stage_tag_id: Option<Uuid>,
    pub attachment_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PublicReplyRequest {
    pub reply_text: Option<String>,
    pub file_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReplyClarificationResponseDto {
    pub success: bool,
    pub clarification: PublicReplyDto,
}

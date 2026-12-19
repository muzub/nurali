use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StageTagDto {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub position: i32,
    pub active: bool,
    pub require_note: bool,
    pub pause_sla: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_use: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StageTagCatalogDto {
    pub revision: i64,
    pub tags: Vec<StageTagDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StageTagDetailDto {
    pub tag: StageTagDto,
    pub revision: i64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct StageTagUpdateRequest {
    pub expected_revision: Option<i64>,
    pub name: Option<String>,
    pub color: Option<String>,
    pub position: Option<i32>,
    pub active: Option<bool>,
    pub require_note: Option<bool>,
    pub pause_sla: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PublicTrackRequest {
    pub token: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PublicTrackRecoveryRequest {
    pub reference: String,
    pub contact: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicTrackRecoveryResponse {
    pub accepted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackingEventDto {
    pub label: String,
    pub at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TicketAttachmentDto {
    pub id: Uuid,
    pub name: String,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApplicantTicketMessageDto {
    pub id: Uuid,
    pub text: String,
    pub at: Timestamp,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<TicketAttachmentDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackingStageDto {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RequestTrackingDto {
    pub title: String,
    pub reference: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    pub category: String,
    pub submitted_at: Timestamp,
    pub updated_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_token: Option<String>,
    pub events: Vec<TrackingEventDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<ApplicantTicketMessageDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<TrackingStageDto>,
}

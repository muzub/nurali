use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicReceiptVerificationDto {
    pub status_label: String,
    pub status_category: String,
    pub receipt_number: String,
    pub asset_title: String,
    pub slug: String,
    pub version: i32,
    pub status: String,
    pub submitted_at: Timestamp,
}

pub type PublicTicketVerificationDto = PublicReceiptVerificationDto;

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CheckInRequest {
    pub pin: String,
    pub ticket_token: Option<String>,
}

pub type CheckinSubmissionRequest = CheckInRequest;

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct WebCheckInRequest {
    pub asset_id: Option<String>,
    pub reference: Option<String>,
    pub pin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckInResultDto {
    pub success: bool,
    pub submission_id: Uuid,
    pub checked_in_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RevokeTicketResultDto {
    pub success: bool,
    pub revoked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckinEventDto {
    pub asset_id: Uuid,
    pub title: String,
    pub slug: String,
    pub project_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckinPageDto {
    pub events: Vec<CheckinEventDto>,
    pub can_checkin: bool,
}

#[laravel::query]
pub struct CheckinIndexQuery {
    pub asset: Option<String>,
}

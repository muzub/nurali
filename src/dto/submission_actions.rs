use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActionPayload {
    pub sub_id: Uuid,
    pub asset_id: Uuid,
    pub ws_id: Uuid,
    pub action: String,
    pub officer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub officer_user_id: Option<Uuid>,
    pub exp: i64,
    pub nonce: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicActionPreviewDto {
    pub valid: bool,
    pub already_used: bool,
    pub action: String,
    pub target_status: String,
    pub current_status: String,
    pub receipt_number: String,
    pub submission_id: Uuid,
    pub asset_id: Uuid,
    pub officer: String,
    pub expires_at: i64,
}

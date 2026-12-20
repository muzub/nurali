use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MicrositeMediaDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    pub kind: String,
    pub original_name: String,
    pub mime_type: String,
    pub size: i64,
    pub created_at: Timestamp,
    #[serde(default)]
    pub deleted_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MicrositeMediaResponse {
    pub media: MicrositeMediaDto,
}

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GrantInput {
    #[serde(default)]
    pub member_id: Option<Uuid>,
    #[serde(default)]
    pub department_code: Option<String>,
    #[serde(default)]
    pub service_keys: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServiceGrantDto {
    pub id: Uuid,
    pub member_id: Uuid,
    pub member_name: String,
    pub member_email: String,
    pub department_code: String,
    pub service_keys: Vec<String>,
    pub created_at: Timestamp,
    #[serde(default)]
    pub revoked_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServiceGrantListDto {
    pub grants: Vec<ServiceGrantDto>,
}

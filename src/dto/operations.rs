use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaintenanceStateDto {
    pub scope: String,
    pub status: String,
    pub active: bool,
    pub message: String,
    pub revision: i64,
    pub updated_at: Option<Timestamp>,
    pub updated_by: Option<Uuid>,
}

impl MaintenanceStateDto {
    pub fn off(scope: &str) -> Self {
        Self {
            scope: scope.to_owned(),
            status: "off".to_owned(),
            active: false,
            message: String::new(),
            revision: 0,
            updated_at: None,
            updated_by: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaintenanceSnapshotDto {
    pub workspace: MaintenanceStateDto,
    pub server: MaintenanceStateDto,
    pub can_manage_server: bool,
    pub can_manage_workspace: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicMaintenanceDto {
    pub blocked: bool,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthComponentDto {
    pub id: String,
    pub label: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthQueuesDto {
    pub email_pending: i64,
    pub email_failed: i64,
    pub jobs_pending: i64,
    pub jobs_failed: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemHealthDto {
    pub status: String,
    pub observed_at: Timestamp,
    pub version: String,
    pub uptime_seconds: i64,
    pub components: Vec<HealthComponentDto>,
    pub queues: HealthQueuesDto,
    pub maintenance: PublicMaintenanceDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicHealthChecksDto {
    pub database: String,
    pub storage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicHealthDto {
    pub status: String,
    pub timestamp: Timestamp,
    pub version: String,
    pub uptime_seconds: i64,
    pub checks: PublicHealthChecksDto,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnterMaintenanceRequest {
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub acknowledge_write_pause: bool,
    #[serde(default)]
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExitMaintenanceRequest {
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub expected_revision: Option<i64>,
}

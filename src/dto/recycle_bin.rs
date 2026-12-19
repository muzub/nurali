use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrashPolicyDto {
    pub auto_purge: bool,
    pub retention_days: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrashItemDto {
    pub id: Uuid,
    pub project_id: Uuid,
    pub owner_id: Uuid,
    pub title: String,
    #[serde(rename = "type")]
    pub asset_type: String,
    pub slug: String,
    pub revision: i32,
    pub deleted_at: Timestamp,
    pub deleted_by: Option<Uuid>,
    pub purge_after: Option<Timestamp>,
    pub responses: i64,
    pub attachments: i64,
    pub can_restore: bool,
    pub can_purge: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrashPageDto {
    pub items: Vec<TrashItemDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub policy: TrashPolicyDto,
    pub can_manage_policy: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct TrashPolicyInput {
    #[serde(default)]
    pub auto_purge: bool,
    pub retention_days: i64,
    #[serde(default)]
    pub acknowledge_permanent_deletion: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct TrashActionInput {
    #[serde(default)]
    pub expected_revision: Option<i64>,
    #[serde(default)]
    pub acknowledge_permanent_deletion: Option<bool>,
    #[serde(default)]
    pub confirmation_phrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrashActionDto {
    pub success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecycleItemDto {
    pub id: String,
    pub origin_module: String,
    pub title: String,
    pub slug: Option<String>,
    pub project_id: Option<Uuid>,
    pub project_name: Option<String>,
    pub project_color: Option<String>,
    pub deleted_at: Timestamp,
    pub deleted_by: Option<Uuid>,
    pub deleted_name: Option<String>,
    pub deleted_by_name: Option<String>,
    pub purge_after: Option<Timestamp>,
    pub responses: i64,
    pub attachments: i64,
    pub child_count: i64,
    pub can_restore: bool,
    pub can_purge: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecycleBinPageDto {
    pub items: Vec<RecycleItemDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub policy: TrashPolicyDto,
    pub can_manage_policy: bool,
    pub total_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecycleActionDto {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecycleProjectDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecycleBinFiltersDto {
    pub module: Option<String>,
    pub project_id: Option<String>,
}

#[laravel::query]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrashListQuery {
    pub project_id: Option<String>,
    pub cursor: Option<String>,
}

#[laravel::query]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecycleBinQuery {
    pub module: Option<String>,
    pub project_id: Option<String>,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct DeleteAssetInput {
    #[serde(default)]
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeleteAssetResultDto {
    pub success: bool,
    pub id: Uuid,
    pub deleted_at: Timestamp,
    pub purge_after: Option<Timestamp>,
}

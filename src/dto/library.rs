use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

fn deserialize_present_nullable_string<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

fn deserialize_present_nullable_i64<'de, D>(deserializer: D) -> Result<Option<Option<i64>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<i64>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryAssetDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploaded_by: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploaded_by_name: Option<String>,
    pub name: String,
    pub original_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub alt_text: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub mime_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub is_image: bool,
    pub download_url: String,
    pub web_download_url: String,
    #[serde(default = "default_visibility")]
    pub visibility: String,
    #[serde(default = "default_true")]
    pub allow_download: bool,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub password_set: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_downloads: Option<i64>,
    #[serde(default)]
    pub download_count: i64,
    #[serde(default)]
    pub view_count: i64,
    #[serde(default = "default_scan_status")]
    pub scan_status: String,
    #[serde(default = "default_revision")]
    pub revision: i32,
    #[serde(default = "default_revision")]
    pub version: i32,
    pub created_at: Timestamp,
    #[serde(default)]
    pub updated_at: Option<Timestamp>,
}

fn default_visibility() -> String {
    "private".to_owned()
}

fn default_true() -> bool {
    true
}

fn default_scan_status() -> String {
    "clean".to_owned()
}

fn default_revision() -> i32 {
    1
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryAssetListDto {
    pub assets: Vec<LibraryAssetDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryAbilitiesDto {
    pub upload: bool,
    pub delete: bool,
    #[serde(default)]
    pub share: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryAssetEnvelopeDto {
    pub asset: LibraryAssetDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryAssetShareDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub file_asset_id: Uuid,
    pub principal_type: String,
    pub principal_id: String,
    pub access_level: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_by: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_by_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryShareListDto {
    pub shares: Vec<LibraryAssetShareDto>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LibraryShareInput {
    pub id: Option<Uuid>,
    pub principal_type: Option<String>,
    pub principal_id: Option<String>,
    pub access_level: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ReplaceLibrarySharesRequest {
    pub shares: Vec<LibraryShareInput>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateLibraryAssetRequest {
    pub expected_revision: Option<i64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub alt_text: Option<String>,
    pub folder: Option<String>,
    pub tags: Option<Vec<String>>,
    pub visibility: Option<String>,
    pub allow_download: Option<bool>,
    pub slug: Option<String>,
    pub password: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_nullable_string")]
    pub expires_at: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_present_nullable_i64")]
    pub max_downloads: Option<Option<i64>>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TransferLibraryAssetRequest {
    pub new_owner_id: Option<Uuid>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LibraryUnlockRequest {
    pub password: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryUnlockResponse {
    pub unlocked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryShareAccessDto {
    pub can_view: bool,
    pub can_use: bool,
    pub can_edit: bool,
    pub is_owner: bool,
    pub can_share: bool,
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicLibraryAssetDto {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub mime_type: String,
    pub file_ext: String,
    pub size_bytes: i64,
    pub original_name: String,
    pub workspace_name: String,
    pub owner_name: String,
    pub allow_download: bool,
    pub password_required: bool,
    pub unlocked: bool,
    pub expired: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads_left: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<Timestamp>,
    pub download_count: i64,
    pub view_count: i64,
    pub version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryShareTargetDto {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryShareTargetsDto {
    pub users: Vec<LibraryShareTargetDto>,
    pub roles: Vec<LibraryShareTargetDto>,
    pub projects: Vec<LibraryShareTargetDto>,
}

#[laravel::query]
pub struct LibraryUploadQuery {
    pub name: Option<String>,
}

#[laravel::query]
pub struct LibraryPublicContentQuery {
    pub download: Option<String>,
}

use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DatasetDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Uuid,
    pub title: String,
    pub description: String,
    pub key_column: String,
    pub columns: Vec<String>,
    pub version: i32,
    pub archived: bool,
    pub row_count: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DatasetVersionDto {
    pub id: Uuid,
    pub dataset_id: Uuid,
    pub version: i32,
    pub key_column: String,
    pub columns: Vec<String>,
    pub row_count: i32,
    pub rows: Vec<BTreeMap<String, String>>,
    pub created_by: Option<Uuid>,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DatasetDetailDto {
    pub dataset: DatasetDto,
    pub version: DatasetVersionDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DatasetListDto {
    pub datasets: Vec<DatasetDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct OptionListPublicationDto {
    #[serde(default)]
    pub official: bool,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub projects: Vec<Uuid>,
    #[serde(default)]
    pub parents: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OptionListDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub options: Vec<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub publication: OptionListPublicationDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OptionListListDto {
    pub option_lists: Vec<OptionListDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DuplicateEntryDto {
    pub key: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportPreviewDto {
    pub columns: Vec<String>,
    pub sample_rows: Vec<BTreeMap<String, String>>,
    pub total_rows: i64,
    pub detected_key: String,
    pub duplicates: Vec<DuplicateEntryDto>,
    pub blank_keys: i64,
    pub has_header: bool,
    pub delimiter: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LookupResultDto {
    pub found: bool,
    pub key: String,
    pub dataset_id: Uuid,
    pub version: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_values: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PublicLookupRequest {
    pub field_id: String,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LookupOtpStartResponse {
    pub challenge_id: Uuid,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LookupOtpVerifyResponse {
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageLinkDto {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DatasetPageLinksDto {
    pub links: BTreeMap<String, Vec<PageLinkDto>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MasterDataAbilitiesDto {
    pub create: bool,
    pub edit: bool,
    pub delete: bool,
    pub publish: bool,
}

#[derive(Debug, Clone)]
pub struct CreateDatasetInput {
    pub project_id: Option<Uuid>,
    pub title: String,
    pub description: String,
    pub key_column: String,
    pub columns: Vec<String>,
    pub rows: Vec<BTreeMap<String, String>>,
}

#[derive(Debug, Clone)]
pub struct UpdateDatasetInput {
    pub title: String,
    pub description: Option<String>,
    pub key_column: String,
    pub columns: Vec<String>,
    pub rows: Vec<BTreeMap<String, String>>,
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct CreateOptionListInput {
    pub project_id: Option<Uuid>,
    pub name: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateOptionListInput {
    pub expected_updated_at: Option<String>,
    pub name: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PublishOptionListInput {
    pub expected_updated_at: Option<String>,
    pub official: bool,
    pub aliases: Vec<String>,
    pub projects: Vec<Uuid>,
    pub parents: BTreeMap<String, String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateDatasetRequest {
    pub project_id: Option<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub key_column: Option<String>,
    pub columns: Option<Vec<String>>,
    pub rows: Option<Vec<BTreeMap<String, String>>>,
}

impl From<CreateDatasetRequest> for CreateDatasetInput {
    fn from(request: CreateDatasetRequest) -> Self {
        Self {
            project_id: request.project_id,
            title: request.title.unwrap_or_default(),
            description: request.description.unwrap_or_default(),
            key_column: request.key_column.unwrap_or_default(),
            columns: request.columns.unwrap_or_default(),
            rows: request.rows.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateDatasetRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub key_column: Option<String>,
    pub columns: Option<Vec<String>>,
    pub rows: Option<Vec<BTreeMap<String, String>>>,
    pub expected_version: Option<i64>,
}

impl From<UpdateDatasetRequest> for UpdateDatasetInput {
    fn from(request: UpdateDatasetRequest) -> Self {
        Self {
            title: request.title.unwrap_or_default(),
            description: request.description,
            key_column: request.key_column.unwrap_or_default(),
            columns: request.columns.unwrap_or_default(),
            rows: request.rows.unwrap_or_default(),
            expected_version: request.expected_version,
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct PreviewImportRequest {
    pub raw_text: Option<String>,
    pub text: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateOptionListRequest {
    pub project_id: Option<Uuid>,
    pub name: Option<String>,
    pub options: Option<Vec<String>>,
}

impl From<CreateOptionListRequest> for CreateOptionListInput {
    fn from(request: CreateOptionListRequest) -> Self {
        Self {
            project_id: request.project_id,
            name: request.name.unwrap_or_default(),
            options: request.options.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateOptionListRequest {
    pub expected_updated_at: Option<String>,
    pub name: Option<String>,
    pub options: Option<Vec<String>>,
}

impl From<UpdateOptionListRequest> for UpdateOptionListInput {
    fn from(request: UpdateOptionListRequest) -> Self {
        Self {
            expected_updated_at: request.expected_updated_at,
            name: request.name.unwrap_or_default(),
            options: request.options.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct PublishOptionListRequest {
    pub expected_updated_at: Option<String>,
    pub official: Option<bool>,
    pub aliases: Option<Vec<String>>,
    pub projects: Option<Vec<Uuid>>,
    pub parents: Option<BTreeMap<String, String>>,
}

impl From<PublishOptionListRequest> for PublishOptionListInput {
    fn from(request: PublishOptionListRequest) -> Self {
        Self {
            expected_updated_at: request.expected_updated_at,
            official: request.official.unwrap_or(false),
            aliases: request.aliases.unwrap_or_default(),
            projects: request.projects.unwrap_or_default(),
            parents: request.parents.unwrap_or_default(),
        }
    }
}

#[laravel::query]
pub struct DatasetListQuery {
    pub project_id: Option<String>,
    pub dataset: Option<String>,
}

#[laravel::query]
pub struct MasterDataDatasetQuery {
    pub project_id: Option<String>,
}

#[laravel::query]
pub struct OptionListQuery {
    pub project_id: Option<String>,
}

#[laravel::query]
pub struct LookupQuery {
    pub key: Option<String>,
    pub key_column: Option<String>,
    pub version: Option<i64>,
}

#[laravel::query]
pub struct PublicLookupQuery {
    pub field_id: Option<String>,
    pub key: Option<String>,
}

#[laravel::query]
pub struct MasterDataPageQuery {
    pub tab: Option<String>,
    pub project_id: Option<String>,
    pub dataset: Option<String>,
}

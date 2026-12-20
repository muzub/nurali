use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MicrositeAbilitiesDto {
    pub create: bool,
    pub edit: bool,
    pub publish: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MicrositeDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Option<Uuid>,
    pub owner_id: Uuid,
    pub owner_name: Option<String>,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub status: String,
    pub color: String,
    pub revision: i32,
    pub updated_at: Timestamp,
    pub published_version: Option<i32>,
    pub published_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PublishedMicrositeDto {
    pub version: i32,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub content: Value,
    pub published_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MicrositeListDto {
    pub microsites: Vec<MicrositeDto>,
    pub abilities: MicrositeAbilitiesDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MicrositeDetailDto {
    pub microsite: MicrositeDto,
    pub content: Value,
    pub published: Option<PublishedMicrositeDto>,
    pub published_slug: Option<String>,
    #[serde(default)]
    pub protected: bool,
    #[serde(default)]
    pub password_set: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PublicMicrositeDto {
    pub microsite_id: Uuid,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub version: i32,
    pub color: String,
    pub content: Value,
    pub published_at: Timestamp,
    #[serde(default)]
    pub protected: bool,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CreateMicrositeRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub project_id: Option<Uuid>,
    pub color: Option<String>,
    pub content: Option<Value>,
}

#[derive(Debug, Clone, Default)]
pub struct CreateMicrositeInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub project_id: Option<Uuid>,
    pub color: Option<String>,
    pub content: Option<Value>,
}

impl From<CreateMicrositeRequest> for CreateMicrositeInput {
    fn from(value: CreateMicrositeRequest) -> Self {
        Self {
            title: value.title,
            description: value.description,
            slug: value.slug,
            project_id: value.project_id,
            color: value.color,
            content: value.content,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UpdateMicrositeDraftRequest {
    pub expected_revision: Option<i64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub color: Option<String>,
    pub content: Option<Value>,
    pub protected: Option<bool>,
    pub password: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateMicrositeDraftInput {
    pub expected_revision: Option<i64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub color: Option<String>,
    pub content: Option<Value>,
    pub protected: Option<bool>,
    pub password: Option<String>,
}

impl From<UpdateMicrositeDraftRequest> for UpdateMicrositeDraftInput {
    fn from(value: UpdateMicrositeDraftRequest) -> Self {
        Self {
            expected_revision: value.expected_revision,
            title: value.title,
            description: value.description,
            slug: value.slug,
            color: value.color,
            content: value.content,
            protected: value.protected,
            password: value.password,
        }
    }
}

#[laravel::query]
pub struct MicrositeQuery {
    pub project_id: Option<Uuid>,
    pub status: Option<String>,
    pub q: Option<String>,
}

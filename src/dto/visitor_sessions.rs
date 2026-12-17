use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VisitorSessionDto {
    pub email: String,
    pub name: String,
    pub workspace_id: Uuid,
    pub expires_at: Timestamp,
}

#[laravel::query]
pub struct VisitorAuthQuery {
    pub slug: Option<String>,
    pub next: Option<String>,
}

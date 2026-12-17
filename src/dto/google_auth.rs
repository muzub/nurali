use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicGoogleAuthDto {
    pub configured: bool,
    pub enabled: bool,
    pub allowed_domain: String,
}

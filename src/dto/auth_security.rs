use laravel::hash::Password;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChangePasswordResponse {
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RevokeSessionsResponse {
    pub status: String,
    pub revoked_sessions: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ChangePasswordApiRequest {
    #[serde(default)]
    pub old_password: Option<String>,
    #[serde(default)]
    pub new_password: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChangePasswordRequest {
    #[validate(required)]
    pub old_password: Password,
    #[validate(required, confirmed)]
    pub new_password: Password,
    #[validate(required)]
    pub new_password_confirmation: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPasswordRequest {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPasswordRequest {
    #[validate(required)]
    pub token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    pub email: String,
}

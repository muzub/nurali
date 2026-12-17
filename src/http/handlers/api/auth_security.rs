use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::InvalidInput;

use crate::auth::Principal;
use crate::dto::auth_security::{ChangePasswordApiRequest, ChangePasswordResponse, RevokeSessionsResponse};
use crate::services::auth_security;
use crate::support::AppError;

const MAX_CHANGE_PASSWORD_REQUEST_BYTES: usize = 8 * 1024;

pub async fn change_password(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<ChangePasswordResponse>> {
    let auth = principal.auth_user();
    let request = decode_change_password_request(body.as_ref())?;
    let old_password = request.old_password.as_deref().filter(|value| !value.is_empty());
    let new_password = request.new_password.as_deref().filter(|value| !value.is_empty());
    let mut errors = InvalidInput::new();
    if old_password.is_none() {
        errors.add("old_password", "old password is required");
    }
    if new_password.is_none() {
        errors.add("new_password", "new password is required");
    }
    let (Some(old_password), Some(new_password)) = (old_password, new_password) else {
        return Err(errors.into());
    };

    let key = format!("change-password:{}", auth.id);
    match rate_limit::attempt(&key, Limit::per_minute(5)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => return Err(AppError::RateLimited.into()),
    }

    auth_security::change_password_api(&auth, old_password, new_password).await?;

    Ok(Json(ChangePasswordResponse {
        status: "ok".to_owned(),
        message: "Password updated successfully".to_owned(),
    }))
}

pub async fn revoke_sessions(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<RevokeSessionsResponse>> {
    let auth = principal.auth_user();
    let revoked_sessions = auth_security::revoke_other_sessions(&auth, None).await?;

    Ok(Json(RevokeSessionsResponse {
        status: "ok".to_owned(),
        revoked_sessions,
    }))
}

fn decode_change_password_request(body: &[u8]) -> Result<ChangePasswordApiRequest, AppError> {
    if body.is_empty() || body.len() > MAX_CHANGE_PASSWORD_REQUEST_BYTES {
        return Err(AppError::InvalidBody);
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidBody)
}

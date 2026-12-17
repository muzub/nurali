use laravel::db;
use laravel::hash;
use laravel::str::Uuid;
use serde_json::json;

use crate::auth::AuthUser;
use crate::services::audit;
use crate::support::AppError;

pub const MIN_PASSWORD_BYTES: usize = 8;

pub fn validate_new_password(raw: &str) -> Result<(), AppError> {
    if raw.len() < MIN_PASSWORD_BYTES {
        return Err(AppError::Validation {
            field: "new_password",
            message: "new password must be at least 8 characters".to_owned(),
        });
    }

    Ok(())
}

pub async fn change_password_api(auth: &AuthUser, old_password: &str, new_password: &str) -> Result<(), AppError> {
    validate_new_password(new_password)?;

    let user_id = auth.id;
    let current_hash: Option<String> =
        db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as()
            .await?;
    let Some(current_hash) = current_hash else {
        return Err(AppError::InvalidCredentials);
    };

    if !hash::check(old_password, &current_hash).await {
        return Err(AppError::InvalidCredentials);
    }

    let new_hash = hash::make(new_password).await?.into_string();
    let updated: Option<Uuid> = db::query!(
        "UPDATE password_credentials SET password_hash = {new_hash}, updated_at = now()
         WHERE user_id = {user_id} AND password_hash = {current_hash}
         RETURNING user_id"
    )
    .update_returning_as::<Uuid>()
    .await?;
    if updated.is_none() {
        return Err(AppError::InvalidCredentials);
    }

    revoke_sessions_for_user(user_id).await?;
    record_password_changed(auth).await;

    Ok(())
}

pub async fn revoke_sessions_for_user(user_id: Uuid) -> Result<u64, AppError> {
    let revoked = db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
        .delete()
        .await?;

    Ok(revoked)
}

pub async fn revoke_other_sessions(auth: &AuthUser, except_session_id: Option<&str>) -> Result<u64, AppError> {
    let user_id = auth.id;
    let revoked = match except_session_id {
        Some(except) => {
            db::query!("DELETE FROM sessions WHERE user_id = {user_id} AND id <> {except}")
                .delete()
                .await?
        }
        None => {
            db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
                .delete()
                .await?
        }
    };

    let _ = audit::record_for(
        auth,
        "sessions_revoked",
        "user",
        &user_id.to_string(),
        json!({ "count": revoked }),
    )
    .await;

    Ok(revoked)
}

pub async fn record_password_changed(auth: &AuthUser) {
    let _ = audit::record_for(auth, "password_changed", "user", &auth.id.to_string(), json!({})).await;
}

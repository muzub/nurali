use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::auth::Principal;
use crate::dto::notifications::{
    EmailOutboxItemDto, EmailOutboxListDto, EmailOutboxQuery, NotificationChannelTestResponse, NotificationSettingsDto,
    TestNotificationChannelRequest, UpdateNotificationSettingsRequest,
};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::notifications;
use crate::support::AppError;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<EmailOutboxQuery>,
) -> laravel::Result<Json<EmailOutboxListDto>> {
    let auth = principal.auth_user();

    Ok(Json(notifications::list_outbox(&auth, query.limit).await?))
}

pub async fn send_test_email(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<EmailOutboxItemDto>> {
    let auth = principal.auth_user();
    let key = format!("email-test:{}", auth.id);
    match rate_limit::attempt(&key, Limit::per_minute(2)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => return Err(AppError::RateLimited.into()),
    }

    Ok(Json(notifications::send_test_email(&auth).await?))
}

pub async fn notification_settings_show(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<NotificationSettingsDto>> {
    let auth = principal.auth_user();

    Ok(Json(notifications::get_settings(&auth).await?))
}

pub async fn notification_settings_update(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<NotificationSettingsDto>> {
    let auth = principal.auth_user();
    let request: UpdateNotificationSettingsRequest = decode_json(body.as_ref())?;

    Ok(Json(notifications::update_settings(&auth, request.into()).await?))
}

pub async fn test_channel(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<NotificationChannelTestResponse>> {
    let auth = principal.auth_user();
    let request: TestNotificationChannelRequest = decode_json(body.as_ref())?;
    let message = notifications::send_test_channel(&auth, &request.channel).await?;

    Ok(Json(NotificationChannelTestResponse { success: true, message }))
}

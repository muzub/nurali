use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::discussion::{
    DiscussionActionRequest, DiscussionActionResultDto, DiscussionThreadDto, DiscussionThreadQuery,
    MarkReadResponseDto, WhatsAppIntentRequest, WhatsAppIntentResponseDto,
};
use crate::services::discussion as discussion_service;
use crate::support::{AppError, parse_uuid};

const MAX_BODY_BYTES: usize = 64 * 1024;

fn decode_discussion_body<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, AppError> {
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidBody);
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidBody)
}

pub async fn thread(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    Query(query): Query<DiscussionThreadQuery>,
) -> laravel::Result<Json<DiscussionThreadDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        discussion_service::list_thread(
            &auth,
            asset_id,
            submission_id,
            query.before.as_deref(),
            query.limit.as_deref(),
        )
        .await?,
    ))
}

pub async fn action(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<DiscussionActionResultDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: DiscussionActionRequest = decode_discussion_body(body.as_ref())?;
    Ok(Json(
        discussion_service::perform_action(&auth, asset_id, submission_id, request).await?,
    ))
}

pub async fn mark_read(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Json<MarkReadResponseDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        discussion_service::mark_read(&auth, asset_id, submission_id).await?,
    ))
}

pub async fn whatsapp_intent(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<WhatsAppIntentResponseDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: WhatsAppIntentRequest = decode_discussion_body(body.as_ref())?;
    Ok(Json(
        discussion_service::record_whatsapp_intent(&auth, asset_id, submission_id, request).await?,
    ))
}

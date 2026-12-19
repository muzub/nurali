use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::html_sandbox::{HtmlValidationResultDto, ValidateHtmlInput};
use crate::services::html_sandbox as html_sandbox_service;
use crate::support::AppError;

const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

pub async fn validate_html(
    _authenticated: Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<HtmlValidationResultDto>> {
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidPayload.into());
    }
    let input: ValidateHtmlInput = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidPayload)?;
    Ok(Json(html_sandbox_service::validate_html(&input)?))
}

use serde_json::Value;

use crate::dto::sample_data::DeleteSampleDataRequest;
use crate::support::AppError;

pub const MAX_SAMPLE_DATA_BODY_BYTES: usize = 4 * 1024;

/// Generate requests carry no meaningful payload, but Inertia may send `{}` and other clients
/// may send an empty body. Anything else must at least be valid JSON.
pub fn ensure_empty_or_json(body: &[u8]) -> Result<(), AppError> {
    if body.len() > MAX_SAMPLE_DATA_BODY_BYTES {
        return Err(AppError::InvalidBody);
    }
    let Ok(text) = std::str::from_utf8(body) else {
        return Err(AppError::InvalidBody);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    serde_json::from_str::<Value>(trimmed).map_err(|_| AppError::InvalidBody)?;
    Ok(())
}

pub fn decode_api_delete_request(body: &[u8]) -> Result<DeleteSampleDataRequest, AppError> {
    if body.len() > MAX_SAMPLE_DATA_BODY_BYTES {
        return Err(AppError::InvalidBody);
    }
    if body.is_empty() {
        return Ok(DeleteSampleDataRequest::default());
    }
    serde_json::from_slice::<DeleteSampleDataRequest>(body).map_err(|_| AppError::InvalidBody)
}

/// Web delete accepts either an Inertia JSON body (`{"acknowledge":true}`) or an HTML form
/// submission (`acknowledge=true`). Missing or false values return `false` so the handler can
/// surface `AppError::ConfirmationRequired` through `web_validation`.
pub fn decode_web_acknowledge(body: &[u8]) -> Result<bool, AppError> {
    if body.len() > MAX_SAMPLE_DATA_BODY_BYTES {
        return Err(AppError::InvalidBody);
    }
    let Ok(text) = std::str::from_utf8(body) else {
        return Err(AppError::InvalidBody);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(false);
    }
    if trimmed.starts_with('{') {
        return Ok(serde_json::from_str::<DeleteSampleDataRequest>(trimmed)
            .map(|request| request.acknowledge)
            .unwrap_or(false));
    }
    for (key, value) in url::form_urlencoded::parse(trimmed.as_bytes()) {
        if key == "acknowledge" {
            let lowered = value.trim().to_ascii_lowercase();
            return Ok(matches!(lowered.as_str(), "true" | "1" | "on" | "yes"));
        }
    }
    Ok(false)
}

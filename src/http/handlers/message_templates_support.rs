use crate::dto::message_templates::SaveMessageTemplatesRequest;
use crate::support::AppError;

const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;

pub fn decode_save_request(body: &[u8]) -> Result<SaveMessageTemplatesRequest, AppError> {
    if body.len() > MAX_DOCUMENT_BYTES {
        return Err(AppError::InvalidRequest("template document is too large".to_owned()));
    }

    serde_json::from_slice(body)
        .map_err(|error| AppError::InvalidRequest(format!("invalid template document: {error}")))
}

use crate::dto::api_tokens::CreateApiTokenRequest;
use crate::support::AppError;

const MAX_CREATE_REQUEST_BYTES: usize = 8 * 1024;
const INVALID_PAYLOAD: &str = "invalid API token request payload";

pub fn decode_create_request(body: &[u8]) -> Result<CreateApiTokenRequest, AppError> {
    if body.len() > MAX_CREATE_REQUEST_BYTES {
        return Err(AppError::InvalidInput(INVALID_PAYLOAD.to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput(INVALID_PAYLOAD.to_owned()))
}

use serde::de::DeserializeOwned;

use crate::dto::operations::{EnterMaintenanceRequest, ExitMaintenanceRequest};
use crate::support::AppError;

const MAX_OPERATIONS_BODY_BYTES: usize = 8 * 1024;

fn decode_json<T: DeserializeOwned>(body: &[u8]) -> Result<T, AppError> {
    if body.is_empty() || body.len() > MAX_OPERATIONS_BODY_BYTES {
        return Err(AppError::InvalidBody);
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidBody)
}

pub fn decode_enter_request(body: &[u8]) -> Result<EnterMaintenanceRequest, AppError> {
    decode_json(body)
}

pub fn decode_exit_request(body: &[u8]) -> Result<ExitMaintenanceRequest, AppError> {
    decode_json(body)
}

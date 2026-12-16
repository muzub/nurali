use serde::de::DeserializeOwned;

use crate::support::AppError;

pub fn decode_json<T: DeserializeOwned>(body: &[u8]) -> Result<T, AppError> {
    if body.is_empty() {
        return Err(AppError::InvalidBody);
    }

    serde_json::from_slice(body).map_err(|_| AppError::InvalidBody)
}

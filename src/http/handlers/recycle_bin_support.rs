use laravel::str::Uuid;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::dto::recycle_bin::{DeleteAssetInput, TrashActionInput, TrashPolicyInput};
use crate::support::AppError;

const MAX_BODY_BYTES: usize = 8 * 1024;

fn decode_json<T: DeserializeOwned>(body: &[u8]) -> Result<T, AppError> {
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidInput("Invalid request body.".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput("Invalid request body.".to_owned()))
}

pub fn decode_trash_policy(body: &[u8]) -> Result<TrashPolicyInput, AppError> {
    decode_json(body)
}

pub fn decode_trash_action(body: &[u8]) -> Result<TrashActionInput, AppError> {
    decode_json(body)
}

pub fn decode_delete_asset(body: &[u8]) -> Result<DeleteAssetInput, AppError> {
    decode_json(body)
}

#[derive(Deserialize)]
struct GovernancePurgeInput {
    confirmation_phrase: String,
}

pub fn decode_governance_purge(body: &[u8]) -> Result<String, AppError> {
    decode_json::<GovernancePurgeInput>(body).map(|input| input.confirmation_phrase)
}

pub fn parse_uuid_input(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::InvalidInput("Invalid identifier.".to_owned()))
}

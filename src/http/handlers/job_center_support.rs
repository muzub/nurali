use crate::dto::job_center::JobActionRequest;
use crate::support::AppError;

const MAX_JOB_ACTION_BODY_BYTES: usize = 16 * 1024;

pub fn decode_action_request(body: &[u8]) -> Result<JobActionRequest, AppError> {
    if body.is_empty() || body.len() > MAX_JOB_ACTION_BODY_BYTES {
        return Err(AppError::InvalidInput("Invalid input.".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput("Invalid input.".to_owned()))
}

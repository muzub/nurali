pub mod errors;

use laravel::str::Uuid;

pub use errors::AppError;

pub fn parse_uuid(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::InvalidId)
}

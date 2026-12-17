pub mod client_ip;
pub mod errors;

use laravel::str::Uuid;

pub use client_ip::ClientIp;
pub use errors::AppError;

pub fn parse_uuid(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::InvalidId)
}

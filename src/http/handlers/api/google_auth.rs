use laravel::prelude::*;

use crate::dto::google_auth::PublicGoogleAuthDto;
use crate::services::google_auth;

pub async fn status() -> laravel::Result<Json<PublicGoogleAuthDto>> {
    Ok(Json(google_auth::public_status().await?))
}

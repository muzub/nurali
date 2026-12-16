use laravel::db;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_SETTINGS};
use crate::dto::api_tokens::{ApiTokenDto, ApiTokenListDto, CreateApiTokenRequest, CreateApiTokenResponse};
use crate::services::audit;
use crate::support::AppError;

const TOKEN_PREFIX: &str = "nrl_";
const TOKEN_ENTROPY_HEX_LEN: usize = 40;
const TOKEN_DISPLAY_HEX_LEN: usize = 8;
const MAX_NAME_BYTES: usize = 100;
const MAX_EXPIRY_DAYS: i64 = 365;

#[derive(db::FromRow)]
struct ApiTokenRow {
    id: Uuid,
    name: String,
    token_prefix: String,
    user_id: Uuid,
    user_name: Option<String>,
    user_email: Option<String>,
    created_at: Timestamp,
    expires_at: Option<Timestamp>,
    revoked_at: Option<Timestamp>,
    last_used_at: Option<Timestamp>,
}

pub fn generate_api_token() -> (String, String, String) {
    let mut entropy = String::with_capacity(64);
    for _ in 0..2 {
        entropy.push_str(&laravel::str::uuid().to_string().replace('-', ""));
    }
    let hex_token: String = entropy.chars().take(TOKEN_ENTROPY_HEX_LEN).collect();
    let raw_token = format!("{TOKEN_PREFIX}{hex_token}");
    let token_hash = hash_api_token(&raw_token);
    let token_prefix = format!("{TOKEN_PREFIX}{}", &hex_token[..TOKEN_DISPLAY_HEX_LEN]);
    (raw_token, token_hash, token_prefix)
}

pub fn hash_api_token(raw_token: &str) -> String {
    hex::encode(Sha256::digest(raw_token.trim().as_bytes()))
}

pub async fn list_api_tokens(auth: &AuthUser) -> Result<ApiTokenListDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let now = laravel::now().timestamp();
    let rows = db::query!(
        "SELECT t.id, t.name, t.token_prefix, t.user_id,
                u.name AS user_name, u.email AS user_email,
                t.created_at, t.expires_at, t.revoked_at, t.last_used_at
         FROM api_tokens t
         LEFT JOIN users u ON u.id = t.user_id
         WHERE t.workspace_id = {workspace_id}
         ORDER BY t.created_at DESC, t.id DESC"
    )
    .select_as::<ApiTokenRow>()
    .await?;

    Ok(ApiTokenListDto {
        tokens: rows.into_iter().map(|row| row.into_dto(now)).collect(),
    })
}

pub async fn create_api_token(
    auth: &AuthUser,
    request: CreateApiTokenRequest,
) -> Result<CreateApiTokenResponse, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let name = request.name.unwrap_or_default().trim().to_owned();
    if name.is_empty() {
        return Err(AppError::InvalidInput("name is required".to_owned()));
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(AppError::InvalidInput(
            "name may not be greater than 100 characters".to_owned(),
        ));
    }

    let expires_at = match request.expires_in_days {
        Some(days) if !(1..=MAX_EXPIRY_DAYS).contains(&days) => {
            return Err(AppError::InvalidInput(
                "expires_in_days must be between 1 and 365".to_owned(),
            ));
        }
        Some(days) => Some(laravel::now().plus(days.days()).timestamp()),
        None => None,
    };

    let (raw_token, token_hash, token_prefix) = generate_unique_api_token().await?;
    let token_id = laravel::str::uuid7();
    let user_id = auth.id;
    let workspace_id = auth.workspace_id;

    db::query!(
        "INSERT INTO api_tokens
         (id, user_id, workspace_id, name, token_hash, token_prefix, created_at, expires_at)
         VALUES ({token_id}, {user_id}, {workspace_id}, {name}, {token_hash}, {token_prefix},
                 clock_timestamp(), {expires_at})"
    )
    .insert()
    .await?;

    let token = load_api_token(workspace_id, token_id)
        .await?
        .ok_or(AppError::ApiTokenNotFound)?;
    let _ = audit::record_for(
        auth,
        "api_token_created",
        "api_token",
        &token_id.to_string(),
        serde_json::json!({ "name": &name, "token_prefix": &token_prefix }),
    )
    .await;

    Ok(CreateApiTokenResponse { token, raw_token })
}

pub async fn revoke_api_token(auth: &AuthUser, token_id: Uuid) -> Result<(), AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let name: Option<String> = db::query!(
        "SELECT name FROM api_tokens
         WHERE id = {token_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as()
    .await?;
    let Some(name) = name else {
        return Err(AppError::ApiTokenNotFound);
    };

    db::query!(
        "UPDATE api_tokens SET revoked_at = COALESCE(revoked_at, clock_timestamp())
         WHERE id = {token_id} AND workspace_id = {workspace_id}"
    )
    .update()
    .await?;

    let _ = audit::record_for(
        auth,
        "api_token_revoked",
        "api_token",
        &token_id.to_string(),
        serde_json::json!({ "name": name }),
    )
    .await;

    Ok(())
}

async fn generate_unique_api_token() -> Result<(String, String, String), AppError> {
    loop {
        let (raw_token, token_hash, token_prefix) = generate_api_token();
        let candidate_hash = token_hash.as_str();
        let exists: Option<bool> =
            db::query!("SELECT EXISTS(SELECT 1 FROM api_tokens WHERE token_hash = {candidate_hash}) AS exists")
                .select_one_as::<bool>()
                .await?;
        if !exists.unwrap_or(false) {
            return Ok((raw_token, token_hash, token_prefix));
        }
    }
}

async fn load_api_token(workspace_id: Uuid, token_id: Uuid) -> Result<Option<ApiTokenDto>, AppError> {
    let now = laravel::now().timestamp();
    let row: Option<ApiTokenRow> = db::query!(
        "SELECT t.id, t.name, t.token_prefix, t.user_id,
                u.name AS user_name, u.email AS user_email,
                t.created_at, t.expires_at, t.revoked_at, t.last_used_at
         FROM api_tokens t
         LEFT JOIN users u ON u.id = t.user_id
         WHERE t.id = {token_id} AND t.workspace_id = {workspace_id}"
    )
    .select_one_as::<ApiTokenRow>()
    .await?;

    Ok(row.map(|row| row.into_dto(now)))
}

impl ApiTokenRow {
    fn into_dto(self, now: Timestamp) -> ApiTokenDto {
        let is_revoked = self.revoked_at.is_some();
        let is_expired = self.expires_at.is_some_and(|expires_at| expires_at <= now);

        ApiTokenDto {
            id: self.id,
            name: self.name,
            token_prefix: self.token_prefix,
            user_id: self.user_id,
            user_name: self.user_name,
            user_email: self.user_email,
            created_at: self.created_at,
            expires_at: self.expires_at,
            revoked_at: self.revoked_at,
            last_used_at: self.last_used_at,
            is_revoked,
            is_expired,
        }
    }
}

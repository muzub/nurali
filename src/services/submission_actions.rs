use laravel::db;
use laravel::str::Uuid;
use sha2::{Digest, Sha256};

use crate::dto::submission_actions::{ActionPayload, PublicActionPreviewDto};
use crate::services::job_center;
use crate::services::pages::StoredPageSettings;
use crate::services::workspace_settings;
use crate::support::AppError;

const ACTION_TOKEN_PREFIX: &str = "act_";
const DEFAULT_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;
const TOKEN_HASH_BYTES: usize = 32;

#[derive(db::FromRow)]
struct ActionSubmissionRow {
    status: String,
    receipt_number: String,
    version: i32,
    asset_status: String,
    asset_type: String,
    asset_live: bool,
}

#[derive(db::FromRow)]
struct ActionSettingsRow {
    settings: String,
}

#[derive(db::FromRow)]
struct ActionPublishedSettingsRow {
    settings_snapshot: String,
}

struct ActionSubmissionScope {
    status: String,
    receipt_number: String,
}

fn signing_key() -> Result<Vec<u8>, AppError> {
    if let Ok(path) = std::env::var("ACTION_TOKEN_SECRET_FILE") {
        let path = path.trim();
        if path.is_empty() {
            return Err(AppError::ActionConfigError);
        }
        let raw = std::fs::read_to_string(path).map_err(|_| AppError::ActionConfigError)?;
        let trimmed = raw.trim_end_matches(['\r', '\n']);
        if trimmed.trim().is_empty() {
            return Err(AppError::ActionConfigError);
        }
        return Ok(trimmed.as_bytes().to_vec());
    }
    if let Ok(value) = std::env::var("ACTION_TOKEN_SECRET") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.as_bytes().to_vec());
        }
    }
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(AppError::ActionConfigError);
    }
    Ok(trimmed.as_bytes().to_vec())
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; BLOCK];
    let mut outer_pad = [0x5cu8; BLOCK];
    for index in 0..BLOCK {
        inner_pad[index] ^= block[index];
        outer_pad[index] ^= block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(data);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn constant_time_bytes_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

pub fn action_token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn sign_action_payload(payload: &ActionPayload) -> Result<String, AppError> {
    let key = signing_key()?;
    let payload_json = serde_json::to_vec(payload).map_err(|_| AppError::ActionConfigError)?;
    let signature = hmac_sha256(&key, &payload_json);
    Ok(format!(
        "{ACTION_TOKEN_PREFIX}{}.{}",
        job_center::base64_url_encode(&payload_json),
        job_center::base64_url_encode(&signature)
    ))
}

pub fn generate_action_token_with_officer_id(
    submission_id: Uuid,
    asset_id: Uuid,
    workspace_id: Uuid,
    action: &str,
    officer: &str,
    officer_user_id: Option<Uuid>,
    ttl_seconds: i64,
) -> Result<String, AppError> {
    let ttl = if ttl_seconds == 0 {
        DEFAULT_TTL_SECONDS
    } else {
        ttl_seconds
    };
    let now = laravel::now().timestamp().as_second();
    let mut nonce_bytes = [0u8; 16];
    getrandom::fill(&mut nonce_bytes).map_err(|_| AppError::ActionConfigError)?;
    let payload = ActionPayload {
        sub_id: submission_id,
        asset_id,
        ws_id: workspace_id,
        action: action.trim().to_ascii_lowercase(),
        officer: officer.trim().to_owned(),
        officer_user_id,
        exp: now.saturating_add(ttl),
        nonce: hex::encode(nonce_bytes),
    };
    sign_action_payload(&payload)
}

pub fn generate_action_token(
    submission_id: Uuid,
    asset_id: Uuid,
    workspace_id: Uuid,
    action: &str,
    officer: &str,
    ttl_seconds: i64,
) -> Result<String, AppError> {
    generate_action_token_with_officer_id(
        submission_id,
        asset_id,
        workspace_id,
        action,
        officer,
        None,
        ttl_seconds,
    )
}

pub fn verify_action_token_at(token: &str, now_unix: i64) -> Result<ActionPayload, AppError> {
    let key = signing_key()?;
    let Some(rest) = token.strip_prefix(ACTION_TOKEN_PREFIX) else {
        return Err(AppError::InvalidToken);
    };
    let Some((payload_part, signature_part)) = rest.split_once('.') else {
        return Err(AppError::InvalidToken);
    };
    if payload_part.is_empty() || signature_part.is_empty() || signature_part.contains('.') {
        return Err(AppError::InvalidToken);
    }
    let Some(payload_bytes) = job_center::base64_url_decode(payload_part) else {
        return Err(AppError::InvalidToken);
    };
    let Some(signature_bytes) = job_center::base64_url_decode(signature_part) else {
        return Err(AppError::InvalidToken);
    };
    if signature_bytes.len() != TOKEN_HASH_BYTES {
        return Err(AppError::InvalidToken);
    }
    let expected = hmac_sha256(&key, &payload_bytes);
    if !constant_time_bytes_eq(&signature_bytes, &expected) {
        return Err(AppError::InvalidToken);
    }
    let payload: ActionPayload = serde_json::from_slice(&payload_bytes).map_err(|_| AppError::InvalidToken)?;
    if payload.sub_id.is_nil() || payload.asset_id.is_nil() || payload.action.trim().is_empty() {
        return Err(AppError::InvalidToken);
    }
    if now_unix > payload.exp {
        return Err(AppError::TokenExpired);
    }
    Ok(payload)
}

pub fn verify_action_token(token: &str) -> Result<ActionPayload, AppError> {
    verify_action_token_at(token, laravel::now().timestamp().as_second())
}

fn target_status_for_action(action: &str) -> Result<&'static str, AppError> {
    match action.trim().to_ascii_lowercase().as_str() {
        "approve" => Ok("approved"),
        "reject" => Ok("rejected"),
        "reviewed" | "in_progress" | "progress" | "claim" => Ok("reviewed"),
        _ => Err(AppError::InvalidAction),
    }
}

async fn load_action_submission(payload: &ActionPayload) -> Result<ActionSubmissionScope, AppError> {
    let submission_id = payload.sub_id;
    let asset_id = payload.asset_id;
    let workspace_id = payload.ws_id;
    let row: Option<ActionSubmissionRow> = db::query!(
        "SELECT s.status, s.receipt_number, s.version, a.status AS asset_status, a.type AS asset_type,
                (a.deleted_at IS NULL) AS asset_live
         FROM submissions s
         JOIN assets a ON a.id = s.asset_id AND a.workspace_id = s.workspace_id
         WHERE s.id = {submission_id} AND s.asset_id = {asset_id} AND s.workspace_id = {workspace_id}"
    )
    .select_one_as::<ActionSubmissionRow>()
    .await
    .map_err(|_| AppError::LookupFailed)?;
    let Some(row) = row else {
        return Err(AppError::SubmissionNotFound);
    };
    if row.asset_type != "page" || !row.asset_live || row.asset_status != "Published" {
        return Err(AppError::SubmissionNotFound);
    }
    let pages_enabled = workspace_settings::is_feature_enabled(workspace_id, "pages")
        .await
        .map_err(|_| AppError::LookupFailed)?;
    let approval_enabled = workspace_settings::is_feature_enabled(workspace_id, "approval")
        .await
        .map_err(|_| AppError::LookupFailed)?;
    if !pages_enabled || !approval_enabled {
        return Err(AppError::SubmissionNotFound);
    }
    let draft_row: Option<ActionSettingsRow> =
        db::query!("SELECT settings::text AS settings FROM asset_drafts WHERE asset_id = {asset_id}")
            .select_one_as::<ActionSettingsRow>()
            .await
            .map_err(|_| AppError::LookupFailed)?;
    let Some(draft_row) = draft_row else {
        return Err(AppError::SubmissionNotFound);
    };
    let draft = serde_json::from_str::<StoredPageSettings>(&draft_row.settings).map_err(|_| AppError::LookupFailed)?;
    let version = row.version;
    let published_row: Option<ActionPublishedSettingsRow> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND version = {version}
         LIMIT 1"
    )
    .select_one_as::<ActionPublishedSettingsRow>()
    .await
    .map_err(|_| AppError::LookupFailed)?;
    let Some(published_row) = published_row else {
        return Err(AppError::SubmissionNotFound);
    };
    let published = serde_json::from_str::<StoredPageSettings>(&published_row.settings_snapshot)
        .map_err(|_| AppError::LookupFailed)?;
    if !(draft.approval && draft.enable_quick_actions && published.approval && published.enable_quick_actions) {
        return Err(AppError::SubmissionNotFound);
    }
    Ok(ActionSubmissionScope {
        status: row.status,
        receipt_number: row.receipt_number,
    })
}

pub async fn is_action_token_used(token: &str) -> Result<bool, AppError> {
    let hash = action_token_hash(token);
    #[derive(db::FromRow)]
    struct UsageRow {
        _exists_flag: i32,
    }
    let row: Option<UsageRow> =
        db::query!("SELECT 1 AS _exists_flag FROM action_token_uses WHERE token_hash = {hash} LIMIT 1")
            .select_one_as::<UsageRow>()
            .await
            .map_err(|_| AppError::LookupFailed)?;
    Ok(row.is_some())
}

pub async fn record_action_token_use(
    token: &str,
    action: &str,
    submission_id: Uuid,
    officer_user_id: Option<Uuid>,
    officer_name: &str,
    client_ip: &str,
) -> Result<(), AppError> {
    let hash = action_token_hash(token);
    let action_value = action.trim().chars().take(32).collect::<String>();
    let officer_name = officer_name.trim().chars().take(255).collect::<String>();
    let client_ip = client_ip.trim().chars().take(45).collect::<String>();
    let token_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO action_token_uses
         (id, token_hash, action, submission_id, officer_user_id, officer_name, used_at, client_ip)
         VALUES ({token_id}, {hash}, {action_value}, {submission_id}, {officer_user_id}, {officer_name},
                 clock_timestamp(), {client_ip})
         ON CONFLICT (token_hash) DO NOTHING"
    )
    .insert()
    .await
    .map_err(|_| AppError::LookupFailed)?;
    Ok(())
}

pub async fn preview_action(token: Option<&str>) -> Result<PublicActionPreviewDto, AppError> {
    let token = token
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(AppError::MissingActionToken)?;
    let payload = verify_action_token(token)?;
    let scope = load_action_submission(&payload).await?;
    let target_status = target_status_for_action(&payload.action)?;
    let already_used = is_action_token_used(token).await?;
    Ok(PublicActionPreviewDto {
        valid: true,
        already_used,
        action: payload.action,
        target_status: target_status.to_owned(),
        current_status: scope.status,
        receipt_number: scope.receipt_number,
        submission_id: payload.sub_id,
        asset_id: payload.asset_id,
        officer: payload.officer,
        expires_at: payload.exp,
    })
}

pub async fn execute_signed_action(token: Option<&str>) -> Result<(), AppError> {
    let token = token
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(AppError::InvalidToken)?;
    let payload = match verify_action_token(token) {
        Ok(payload) => payload,
        Err(AppError::TokenExpired) | Err(AppError::InvalidToken) => return Err(AppError::InvalidToken),
        Err(error) => return Err(error),
    };
    if load_action_submission(&payload).await.is_err() {
        return Err(AppError::SubmissionNotFound);
    }
    Err(AppError::AuthenticatedReviewRequired)
}

use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_SENSITIVE};
use crate::dto::master_data::{LookupOtpStartResponse, LookupOtpVerifyResponse, LookupResultDto};
use crate::dto::notifications::EnqueueEmailInput;
use crate::dto::pages::FieldDto;
use crate::services::message_templates;
use crate::services::notifications;
use crate::services::pages;
use crate::services::workspace_settings;
use crate::support::AppError;

const MAX_LOOKUP_KEY_BYTES: usize = 256;
const OTP_TTL_MINUTES: i64 = 10;
const OTP_GRANT_MAX_AGE_SECONDS: i64 = 600;
const OTP_MAX_ATTEMPTS: i32 = 5;
const OTP_START_IP_PER_MINUTE: u32 = 10;
const OTP_START_KEY_PER_TEN_MINUTES: u32 = 5;
const OTP_VERIFY_IP_PER_MINUTE: u32 = 30;
const PUBLIC_LOOKUP_PER_MINUTE: u32 = 20;
const OTP_PURPOSE: &str = "lookup_otp";
const OTP_GENERIC_MESSAGE: &str = "Jika data cocok, kode verifikasi telah dikirim ke email terdaftar.";
const HMAC_BLOCK_SIZE: usize = 64;

#[derive(db::FromRow)]
struct PublishDatasetRow {
    project_id: Uuid,
    archived: bool,
    deleted: bool,
}

#[derive(db::FromRow)]
struct PublishVersionRow {
    key_column: String,
    columns: String,
}

#[derive(db::FromRow)]
struct LookupDatasetHeaderRow {
    project_id: Uuid,
    archived: bool,
    deleted: bool,
}

#[derive(db::FromRow)]
struct LookupDatasetVersionRow {
    id: Uuid,
    key_column: String,
    columns: String,
}

#[derive(db::FromRow)]
struct ChallengeRow {
    key_digest: String,
    code_digest: String,
    attempts: i32,
    expires_at: Timestamp,
    used_at: Option<Timestamp>,
}

struct LookupContext {
    workspace_id: Uuid,
    asset_id: Uuid,
    project_id: Uuid,
    page_version: i32,
    fields: Vec<FieldDto>,
    field: FieldDto,
    dataset_id: Uuid,
    dataset_version: i32,
    version_id: Uuid,
    version_columns: Vec<String>,
}

pub struct VerifiedLookupOtp {
    pub response: LookupOtpVerifyResponse,
    pub cookie_name: String,
    pub cookie_value: String,
}

enum VerifyOutcome {
    Valid,
    Invalid,
    Unavailable,
}

fn lookup_validation_error(message: &str) -> AppError {
    AppError::ValidationFailed {
        field: "fields".to_owned(),
        message: message.to_owned(),
    }
}

fn unavailable_error(otp: bool, temporary: bool) -> AppError {
    if otp {
        if temporary {
            AppError::LookupOtpTemporary
        } else {
            AppError::LookupOtpUnavailable
        }
    } else {
        AppError::LookupUnavailable
    }
}

async fn limit_or_error(key: &str, limit: Limit, limiter_error: AppError) -> Result<(), AppError> {
    match rate_limit::attempt(key, limit).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(_) => Err(limiter_error),
    }
}

fn parse_json_columns(raw: &str, otp: bool) -> Result<Vec<String>, AppError> {
    serde_json::from_str::<Vec<String>>(raw).map_err(|_| unavailable_error(otp, true))
}

/// Validates every page-field lookup pin inside the publication transaction. Both the dataset
/// header and the pinned immutable version are locked for shared read.
pub async fn validate_publish_lookup_bindings(
    workspace_id: Uuid,
    page_project_id: Option<Uuid>,
    fields: &[FieldDto],
) -> Result<(), AppError> {
    let page_project = page_project_id.unwrap_or(Uuid::nil());
    for field in fields {
        let Some(master_id) = field.master_id else {
            continue;
        };
        if master_id == Uuid::nil() {
            return Err(lookup_validation_error("invalid master dataset binding"));
        }
        let Some(version_number) = field.master_version.filter(|version| *version > 0) else {
            return Err(lookup_validation_error("master dataset version must be positive"));
        };
        let bound_key = if field.key_column.trim().is_empty() {
            field.lookup_column.trim()
        } else {
            field.key_column.trim()
        };
        if bound_key.is_empty() {
            return Err(lookup_validation_error("master lookup key column is required"));
        }

        let dataset: Option<PublishDatasetRow> = db::query!(
            "SELECT project_id, archived, (deleted_at IS NOT NULL) AS deleted
             FROM datasets
             WHERE id = {master_id} AND workspace_id = {workspace_id}
             FOR SHARE"
        )
        .select_one_as::<PublishDatasetRow>()
        .await?;
        let Some(dataset) = dataset else {
            return Err(lookup_validation_error("master dataset is unavailable"));
        };
        if dataset.archived || dataset.deleted || dataset.project_id != page_project {
            return Err(lookup_validation_error(
                "master dataset is unavailable for this project",
            ));
        }

        let version: Option<PublishVersionRow> = db::query!(
            "SELECT key_column, columns::text AS columns
             FROM dataset_versions
             WHERE dataset_id = {master_id} AND version = {version_number}
             FOR SHARE"
        )
        .select_one_as::<PublishVersionRow>()
        .await?;
        let Some(version) = version else {
            return Err(lookup_validation_error("master dataset version is unavailable"));
        };
        let columns: Vec<String> = serde_json::from_str(&version.columns)
            .map_err(|error| AppError::Internal(format!("invalid dataset version columns: {error}")))?;
        if bound_key != version.key_column.trim() || !columns.iter().any(|column| column == bound_key) {
            return Err(lookup_validation_error(
                "master lookup key column does not match the pinned dataset version",
            ));
        }
    }

    Ok(())
}

fn signing_key() -> Result<Vec<u8>, AppError> {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let bytes = key.trim().as_bytes().to_vec();
    if bytes.len() < 32 {
        return Err(AppError::LookupOtpTemporary);
    }
    Ok(bytes)
}

fn optional_signing_key() -> Option<Vec<u8>> {
    signing_key().ok()
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut block = [0u8; HMAC_BLOCK_SIZE];
    if key.len() > HMAC_BLOCK_SIZE {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }

    let mut inner_pad = [0x36u8; HMAC_BLOCK_SIZE];
    let mut outer_pad = [0x5cu8; HMAC_BLOCK_SIZE];
    for index in 0..HMAC_BLOCK_SIZE {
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

fn hmac_hex(key: &[u8], payload: &str) -> String {
    hex::encode(hmac_sha256(key, payload.as_bytes()))
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

fn normalize_lookup_key(key: &str) -> String {
    key.trim().to_lowercase()
}

fn lookup_key_digest(
    key: &[u8],
    workspace_id: Uuid,
    asset_id: Uuid,
    page_version: i32,
    field_id: &str,
    normalized_key: &str,
) -> String {
    hmac_hex(
        key,
        &format!("lookup-key|{workspace_id}|{asset_id}|{page_version}|{field_id}|{normalized_key}"),
    )
}

fn lookup_code_digest(key: &[u8], challenge_id: Uuid, key_digest: &str, code: &str) -> String {
    hmac_hex(key, &format!("lookup-code|{challenge_id}|{key_digest}|{code}"))
}

fn lookup_grant_signature(
    key: &[u8],
    workspace_id: Uuid,
    asset_id: Uuid,
    page_version: i32,
    field_id: &str,
    key_digest: &str,
    expiry: i64,
) -> String {
    hmac_hex(
        key,
        &format!("lookup-grant|{workspace_id}|{asset_id}|{page_version}|{field_id}|{key_digest}|{expiry}"),
    )
}

fn lookup_cookie_name(asset_id: Uuid, field_id: &str) -> String {
    let digest = hex::encode(Sha256::digest(format!("{asset_id}|{field_id}").as_bytes()));
    format!("nuralink_lookup_{}", &digest[..24])
}

fn cookie_value(cookie_header: &str, expected_name: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        if name.trim() == expected_name {
            let value = value.trim().trim_matches('"');
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}

fn build_lookup_grant(key: &[u8], ctx: &LookupContext, key_digest: &str, expiry: i64) -> (String, String) {
    let signature = lookup_grant_signature(
        key,
        ctx.workspace_id,
        ctx.asset_id,
        ctx.page_version,
        &ctx.field.id,
        key_digest,
        expiry,
    );
    let name = lookup_cookie_name(ctx.asset_id, &ctx.field.id);
    let value = format!("v1.{expiry}.{key_digest}.{signature}");
    (name, value)
}

fn grant_is_valid(key: &[u8], ctx: &LookupContext, normalized_key: &str, cookie_header: &str) -> bool {
    let cookie_name = lookup_cookie_name(ctx.asset_id, &ctx.field.id);
    let Some(value) = cookie_value(cookie_header, &cookie_name) else {
        return false;
    };
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 4 || parts[0] != "v1" {
        return false;
    }
    let Ok(expiry) = parts[1].parse::<i64>() else {
        return false;
    };
    let now = laravel::now().timestamp().as_second();
    if expiry <= now {
        return false;
    }
    let expected_digest = lookup_key_digest(
        key,
        ctx.workspace_id,
        ctx.asset_id,
        ctx.page_version,
        &ctx.field.id,
        normalized_key,
    );
    if !constant_time_eq(parts[2], &expected_digest) {
        return false;
    }
    let expected_signature = lookup_grant_signature(
        key,
        ctx.workspace_id,
        ctx.asset_id,
        ctx.page_version,
        &ctx.field.id,
        &expected_digest,
        expiry,
    );
    constant_time_eq(parts[3], &expected_signature)
}

async fn resolve_lookup_context(slug: &str, field_id: &str, otp: bool) -> Result<LookupContext, AppError> {
    let (_page, _settings, fields, asset_id, workspace_id, page_project_id, _owner, page_version, _title) =
        pages::load_public_page(slug).await?;
    if !workspace_settings::is_feature_enabled(workspace_id, "master")
        .await
        .map_err(|_| unavailable_error(otp, true))?
    {
        return Err(unavailable_error(otp, false));
    }

    let field = fields.iter().find(|field| field.id == field_id).cloned();
    let Some(field) = field else {
        return Err(if otp {
            AppError::LookupOtpUnavailable
        } else {
            AppError::InvalidField
        });
    };
    let Some(dataset_id) = field.master_id.filter(|id| *id != Uuid::nil()) else {
        return Err(if otp {
            AppError::LookupOtpUnavailable
        } else {
            AppError::InvalidField
        });
    };

    let header: Option<LookupDatasetHeaderRow> = db::query!(
        "SELECT project_id, archived, (deleted_at IS NOT NULL) AS deleted
         FROM datasets
         WHERE id = {dataset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<LookupDatasetHeaderRow>()
    .await
    .map_err(|_| unavailable_error(otp, true))?;
    let Some(header) = header else {
        return Err(unavailable_error(otp, false));
    };
    if header.archived || header.deleted || header.project_id != page_project_id {
        return Err(unavailable_error(otp, false));
    }

    let dataset_version = field.master_version.filter(|version| *version > 0).unwrap_or(1);
    let version: Option<LookupDatasetVersionRow> = db::query!(
        "SELECT id, key_column, columns::text AS columns
         FROM dataset_versions
         WHERE dataset_id = {dataset_id} AND version = {dataset_version}"
    )
    .select_one_as::<LookupDatasetVersionRow>()
    .await
    .map_err(|_| unavailable_error(otp, true))?;
    let Some(version) = version else {
        return Err(unavailable_error(otp, false));
    };
    let version_columns = parse_json_columns(&version.columns, otp)?;
    let bound_key = if field.key_column.trim().is_empty() {
        field.lookup_column.trim()
    } else {
        field.key_column.trim()
    };
    if !bound_key.is_empty()
        && (bound_key != version.key_column.trim() || !version_columns.iter().any(|column| column == bound_key))
    {
        return Err(unavailable_error(otp, false));
    }

    Ok(LookupContext {
        workspace_id,
        asset_id,
        project_id: page_project_id,
        page_version,
        fields,
        field,
        dataset_id,
        dataset_version,
        version_id: version.id,
        version_columns,
    })
}

fn linked_fields(ctx: &LookupContext) -> Vec<&FieldDto> {
    ctx.fields
        .iter()
        .filter(|field| {
            field.id == ctx.field.id || (field.id != ctx.field.id && field.lookup_field.trim() == ctx.field.id)
        })
        .collect()
}

fn dependent_fields(ctx: &LookupContext) -> Vec<&FieldDto> {
    ctx.fields
        .iter()
        .filter(|field| field.id != ctx.field.id && field.lookup_field.trim() == ctx.field.id)
        .collect()
}

fn lookup_requires_proof(ctx: &LookupContext) -> bool {
    linked_fields(ctx)
        .into_iter()
        .any(|field| field.sensitive || (field.field_type == "email" && !field.lookup_column.trim().is_empty()))
}

fn otp_email_column(ctx: &LookupContext) -> Result<String, AppError> {
    let mut columns = BTreeSet::new();
    for field in linked_fields(ctx) {
        if field.field_type == "email" && !field.lookup_column.trim().is_empty() {
            columns.insert(field.lookup_column.trim().to_owned());
        }
    }
    if columns.len() != 1 {
        return Err(AppError::LookupOtpUnavailable);
    }
    let column = columns.into_iter().next().unwrap_or_default();
    if !ctx.version_columns.iter().any(|candidate| candidate == &column) {
        return Err(AppError::LookupOtpUnavailable);
    }
    Ok(column)
}

fn staff_can_view_sensitive(ctx: &LookupContext, staff: Option<&AuthUser>) -> bool {
    let Some(user) = staff else {
        return false;
    };
    user.workspace_id == ctx.workspace_id
        && user.has_permission(PERM_SENSITIVE)
        && user.can_access_project(ctx.project_id)
}

async fn fetch_lookup_row(
    ctx: &LookupContext,
    key: &str,
    otp: bool,
) -> Result<Option<BTreeMap<String, String>>, AppError> {
    let version_id = ctx.version_id;
    let lookup_key = key.trim();
    let data_text: Option<String> = db::query!(
        "SELECT data::text AS data
         FROM dataset_rows
         WHERE version_id = {version_id}
           AND lower(btrim(key_value)) = lower(btrim({lookup_key}::text))
         LIMIT 1"
    )
    .select_one_as::<String>()
    .await
    .map_err(|_| unavailable_error(otp, true))?;
    match data_text {
        Some(text) => serde_json::from_str::<BTreeMap<String, String>>(&text)
            .map(Some)
            .map_err(|_| unavailable_error(otp, true)),
        None => Ok(None),
    }
}

fn empty_lookup_result(key: String) -> LookupResultDto {
    LookupResultDto {
        found: false,
        key,
        dataset_id: Uuid::nil(),
        version: 0,
        data: None,
        field_values: None,
    }
}

pub async fn public_lookup(
    slug: &str,
    field_id: &str,
    key: &str,
    cookie_header: Option<&str>,
    staff: Option<&AuthUser>,
    client_ip: &str,
) -> Result<LookupResultDto, AppError> {
    let slug = slug.trim();
    let field_id = field_id.trim();
    if slug.is_empty() || field_id.is_empty() || key.trim().is_empty() {
        return Ok(empty_lookup_result(key.to_owned()));
    }

    limit_or_error(
        &format!("page-lookup:{slug}:{client_ip}"),
        Limit::per_minute(PUBLIC_LOOKUP_PER_MINUTE),
        AppError::LookupUnavailable,
    )
    .await?;

    let ctx = resolve_lookup_context(slug, field_id, false).await?;

    if lookup_requires_proof(&ctx) && !staff_can_view_sensitive(&ctx, staff) {
        let normalized_key = normalize_lookup_key(key);
        let valid_grant = optional_signing_key().is_some_and(|signing_key| {
            grant_is_valid(&signing_key, &ctx, &normalized_key, cookie_header.unwrap_or_default())
        });
        if !valid_grant {
            return Err(AppError::LookupAuthRequired);
        }
    }

    let Some(row) = fetch_lookup_row(&ctx, key, false).await? else {
        return Ok(LookupResultDto {
            found: false,
            key: key.to_owned(),
            dataset_id: ctx.dataset_id,
            version: ctx.dataset_version,
            data: None,
            field_values: None,
        });
    };

    let mut field_values = BTreeMap::new();
    for dependent in dependent_fields(&ctx) {
        let column = dependent.lookup_column.trim();
        if column.is_empty() {
            continue;
        }
        if let Some(value) = row.get(column) {
            field_values.insert(dependent.id.clone(), value.clone());
        }
    }

    Ok(LookupResultDto {
        found: true,
        key: key.to_owned(),
        dataset_id: ctx.dataset_id,
        version: ctx.dataset_version,
        data: None,
        field_values: Some(field_values),
    })
}

fn generate_otp_code() -> Result<String, AppError> {
    const SPACE: u32 = 1_000_000;
    let zone = (u32::MAX / SPACE) * SPACE;
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).map_err(|_| AppError::LookupOtpTemporary)?;
        let value = u32::from_le_bytes(bytes);
        if value < zone {
            return Ok(format!("{:06}", value % SPACE));
        }
    }
}

fn validate_otp_start_request(field_id: &str, key: &str) -> Result<(), AppError> {
    if field_id.trim().is_empty() || key.trim().is_empty() || key.len() > MAX_LOOKUP_KEY_BYTES {
        return Err(AppError::InvalidRequest("Enter a lookup value".to_owned()));
    }
    Ok(())
}

fn validate_otp_verify_request(field_id: &str, key: &str, challenge_id: Uuid, code: &str) -> Result<(), AppError> {
    if field_id.trim().is_empty()
        || key.trim().is_empty()
        || key.len() > MAX_LOOKUP_KEY_BYTES
        || challenge_id == Uuid::nil()
        || code.len() != 6
    {
        return Err(AppError::InvalidRequest("Enter the verification code".to_owned()));
    }
    Ok(())
}

async fn prune_expired_lookup_data(cutoff: Timestamp) -> laravel::Result<()> {
    db::query!(
        "DELETE FROM lookup_email_challenges
         WHERE id IN (
             SELECT id FROM lookup_email_challenges
             WHERE expires_at <= {cutoff}
             ORDER BY created_at ASC
             LIMIT 100
         )"
    )
    .delete()
    .await?;
    db::query!(
        "DELETE FROM email_outbox
         WHERE id IN (
             SELECT id FROM email_outbox
             WHERE purpose = {OTP_PURPOSE}
               AND status IN ('sent', 'failed')
               AND created_at < {cutoff}
             ORDER BY created_at ASC
             LIMIT 100
         )"
    )
    .delete()
    .await?;
    Ok(())
}

pub async fn start_lookup_otp(
    slug: &str,
    field_id: &str,
    key: &str,
    client_ip: &str,
) -> Result<LookupOtpStartResponse, AppError> {
    validate_otp_start_request(field_id, key)?;
    limit_or_error(
        &format!("lookup-otp-start-ip:{client_ip}"),
        Limit::per_minute(OTP_START_IP_PER_MINUTE),
        AppError::LookupOtpTemporary,
    )
    .await?;

    let field_id = field_id.trim();
    let ctx = resolve_lookup_context(slug.trim(), field_id, true).await?;
    let email_column = otp_email_column(&ctx)?;
    let signing_key = signing_key()?;
    let normalized_key = normalize_lookup_key(key);
    let key_digest = lookup_key_digest(
        &signing_key,
        ctx.workspace_id,
        ctx.asset_id,
        ctx.page_version,
        &ctx.field.id,
        &normalized_key,
    );
    limit_or_error(
        &format!("lookup-otp-key:{key_digest}"),
        Limit::per(OTP_START_KEY_PER_TEN_MINUTES, OTP_TTL_MINUTES.minutes()),
        AppError::LookupOtpTemporary,
    )
    .await?;

    let destination = fetch_lookup_row(&ctx, key, true)
        .await?
        .and_then(|row| row.get(&email_column).cloned())
        .map(|email| email.trim().to_owned())
        .filter(|email| notifications::validate_email(email));

    let now = laravel::now();
    let expires_at = now.plus(OTP_TTL_MINUTES.minutes()).timestamp();
    let cutoff = now.minus(1.days()).timestamp();
    let challenge_id = laravel::str::uuid7();
    let code = generate_otp_code()?;
    let code_digest = lookup_code_digest(&signing_key, challenge_id, &key_digest, &code);
    let workspace_id = ctx.workspace_id;
    let asset_id = ctx.asset_id;
    let page_version = ctx.page_version;
    let field_id_owned = ctx.field.id.clone();

    let outcome: Result<(), AppError> = db::transaction(async |_| {
        if prune_expired_lookup_data(cutoff).await.is_err() {
            return Ok(Err(AppError::LookupOtpTemporary));
        }
        let inserted = db::query!(
            "INSERT INTO lookup_email_challenges
             (id, workspace_id, asset_id, page_version, field_id, key_digest, code_digest, attempts, expires_at,
              used_at, created_at)
             VALUES ({challenge_id}, {workspace_id}, {asset_id}, {page_version}, {field_id_owned}, {key_digest},
                     {code_digest}, 0, {expires_at}, NULL, {now})"
        )
        .insert()
        .await;
        if inserted.is_err() {
            return Ok(Err(AppError::LookupOtpTemporary));
        }

        if let Some(recipient) = destination {
            let body_text = format!(
                "Kode verifikasi lookup Anda adalah {code}. Kode ini berlaku selama {OTP_TTL_MINUTES} menit. \
                 Jangan bagikan kode ini kepada siapa pun."
            );
            let input = EnqueueEmailInput {
                recipient,
                subject: "Kode verifikasi lookup Nuralink".to_owned(),
                body_html: message_templates::render_email_html(&body_text),
                body_text: Some(body_text),
                purpose: Some(OTP_PURPOSE.to_owned()),
            };
            if notifications::enqueue_for_workspace(workspace_id, None, input)
                .await
                .is_err()
            {
                return Ok(Err(AppError::LookupOtpTemporary));
            }
        }

        Ok(Ok(()))
    })
    .await
    .map_err(|_| AppError::LookupOtpTemporary)?;
    outcome?;

    Ok(LookupOtpStartResponse {
        challenge_id,
        message: OTP_GENERIC_MESSAGE.to_owned(),
    })
}

pub async fn verify_lookup_otp(
    slug: &str,
    field_id: &str,
    key: &str,
    challenge_id: Uuid,
    code: &str,
    client_ip: &str,
) -> Result<VerifiedLookupOtp, AppError> {
    validate_otp_verify_request(field_id, key, challenge_id, code)?;
    limit_or_error(
        &format!("lookup-otp-verify-ip:{client_ip}"),
        Limit::per_minute(OTP_VERIFY_IP_PER_MINUTE),
        AppError::LookupOtpTemporary,
    )
    .await?;

    let ctx = resolve_lookup_context(slug.trim(), field_id.trim(), true).await?;
    let _email_column = otp_email_column(&ctx)?;
    let signing_key = signing_key()?;
    let normalized_key = normalize_lookup_key(key);
    let key_digest = lookup_key_digest(
        &signing_key,
        ctx.workspace_id,
        ctx.asset_id,
        ctx.page_version,
        &ctx.field.id,
        &normalized_key,
    );
    let code_digest = lookup_code_digest(&signing_key, challenge_id, &key_digest, code);
    let workspace_id = ctx.workspace_id;
    let asset_id = ctx.asset_id;
    let page_version = ctx.page_version;
    let field_id_owned = ctx.field.id.clone();
    let now = laravel::now();
    let now_ts = now.timestamp().as_second();

    let outcome = db::transaction(async |_| {
        let locked: Option<ChallengeRow> = match db::query!(
            "SELECT key_digest, code_digest, attempts, expires_at, used_at
             FROM lookup_email_challenges
             WHERE id = {challenge_id}
               AND workspace_id = {workspace_id}
               AND asset_id = {asset_id}
               AND page_version = {page_version}
               AND field_id = {field_id_owned}
             FOR UPDATE"
        )
        .select_one_as::<ChallengeRow>()
        .await
        {
            Ok(row) => row,
            Err(_) => return Ok(VerifyOutcome::Unavailable),
        };
        let Some(challenge) = locked else {
            return Ok(VerifyOutcome::Invalid);
        };
        let valid = challenge.used_at.is_none()
            && challenge.attempts < OTP_MAX_ATTEMPTS
            && now_ts < challenge.expires_at.as_second()
            && constant_time_eq(&challenge.key_digest, &key_digest)
            && constant_time_eq(&challenge.code_digest, &code_digest);

        if valid {
            let updated = db::query!(
                "UPDATE lookup_email_challenges
                 SET used_at = {now}
                 WHERE id = {challenge_id}"
            )
            .update()
            .await;
            if updated.is_err() {
                return Ok(VerifyOutcome::Unavailable);
            }
            Ok(VerifyOutcome::Valid)
        } else {
            let updated = db::query!(
                "UPDATE lookup_email_challenges
                 SET attempts = attempts + 1
                 WHERE id = {challenge_id}"
            )
            .update()
            .await;
            if updated.is_err() {
                return Ok(VerifyOutcome::Unavailable);
            }
            Ok(VerifyOutcome::Invalid)
        }
    })
    .await
    .map_err(|_| AppError::LookupOtpTemporary)?;

    match outcome {
        VerifyOutcome::Valid => {
            let expiry = now_ts + OTP_GRANT_MAX_AGE_SECONDS;
            let (cookie_name, cookie_value) = build_lookup_grant(&signing_key, &ctx, &key_digest, expiry);
            Ok(VerifiedLookupOtp {
                response: LookupOtpVerifyResponse { verified: true },
                cookie_name,
                cookie_value,
            })
        }
        VerifyOutcome::Invalid | VerifyOutcome::Unavailable => {
            if matches!(outcome, VerifyOutcome::Unavailable) {
                Err(AppError::LookupOtpTemporary)
            } else {
                Err(AppError::InvalidCode)
            }
        }
    }
}

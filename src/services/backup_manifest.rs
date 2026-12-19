use std::collections::HashSet;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_MANIFEST_KEY_ENV: &str = "TAUTAN_BACKUP_MANIFEST_SIGNING_KEY";
pub const DEFAULT_MANIFEST_PREVIOUS_KEYS_ENV: &str = "TAUTAN_BACKUP_MANIFEST_SIGNING_PREVIOUS_KEYS";
pub const DEFAULT_MANIFEST_PREVIOUS_UNTIL_ENV: &str = "TAUTAN_BACKUP_MANIFEST_SIGNING_PREVIOUS_UNTIL";
pub const DEFAULT_AUDIT_KEY_ENV: &str = "TAUTAN_RESTORE_AUDIT_SIGNING_KEY";
pub const DEFAULT_AUDIT_PREVIOUS_KEYS_ENV: &str = "TAUTAN_RESTORE_AUDIT_SIGNING_PREVIOUS_KEYS";
pub const DEFAULT_AUDIT_PREVIOUS_UNTIL_ENV: &str = "TAUTAN_RESTORE_AUDIT_SIGNING_PREVIOUS_UNTIL";

pub const MIN_SIGNING_KEY_BYTES: usize = 32;
const HMAC_BLOCK_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupManifestError {
    InvalidManifest(String),
    SigningKeyConfig(String),
    OutputExists(String),
    OutputPath(String),
    Io(String),
}

impl BackupManifestError {
    pub fn stage(self, stage: &'static str) -> StagedManifestError {
        StagedManifestError { stage, error: self }
    }
}

impl fmt::Display for BackupManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidManifest(reason) => write!(formatter, "invalid backup manifest: {reason}"),
            Self::SigningKeyConfig(reason) => write!(formatter, "invalid signing key configuration: {reason}"),
            Self::OutputExists(path) => write!(formatter, "output exists: {path}"),
            Self::OutputPath(reason) => write!(formatter, "invalid output path: {reason}"),
            Self::Io(reason) => write!(formatter, "i/o error: {reason}"),
        }
    }
}

impl std::error::Error for BackupManifestError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedManifestError {
    pub stage: &'static str,
    pub error: BackupManifestError,
}

impl fmt::Display for StagedManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.stage, self.error)
    }
}

fn invalid(reason: impl Into<String>) -> BackupManifestError {
    BackupManifestError::InvalidManifest(reason.into())
}

fn key_config(reason: impl Into<String>) -> BackupManifestError {
    BackupManifestError::SigningKeyConfig(reason.into())
}

fn io_error(error: impl fmt::Display) -> BackupManifestError {
    BackupManifestError::Io(error.to_string())
}

fn skip_blank_optional(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(|text| text.trim().is_empty())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BackupManifest {
    pub schema_version: i64,
    pub manifest_id: String,
    pub created_at: Timestamp,
    pub source: ManifestSource,
    pub database: DatabaseSnapshot,
    pub objects: ObjectSnapshot,
    pub consistency: Consistency,
    pub retention: RetentionPolicy,
    pub recovery: RecoveryObjectives,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ManifestSource {
    pub deployment: String,
    #[serde(default, skip_serializing_if = "skip_blank_optional")]
    pub region: Option<String>,
    pub environment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DatabaseSnapshot {
    pub provider: String,
    pub snapshot_id: String,
    #[serde(default, skip_serializing_if = "skip_blank_optional")]
    pub wal_start_lsn: Option<String>,
    #[serde(default, skip_serializing_if = "skip_blank_optional")]
    pub wal_stop_lsn: Option<String>,
    pub sha256: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ObjectSnapshot {
    pub provider: String,
    pub bucket: String,
    pub inventory_key: String,
    pub versioned: bool,
    pub encryption: String,
    pub objects: Vec<ObjectDigest>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ObjectDigest {
    pub key: String,
    #[serde(default, skip_serializing_if = "skip_blank_optional")]
    pub version_id: Option<String>,
    pub sha256: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Consistency {
    pub captured_at: Timestamp,
    pub database_commit_lsn: String,
    pub object_inventory_etag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RetentionPolicy {
    pub retain_days: i64,
    pub immutable: bool,
    pub encryption_at_rest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RecoveryObjectives {
    pub rpo_seconds: i64,
    pub rto_seconds: i64,
}

impl BackupManifest {
    pub fn new(created_at: Timestamp, source: ManifestSource) -> Self {
        Self {
            schema_version: 1,
            manifest_id: laravel::str::uuid7().to_string(),
            created_at,
            source,
            database: DatabaseSnapshot {
                provider: String::new(),
                snapshot_id: String::new(),
                wal_start_lsn: None,
                wal_stop_lsn: None,
                sha256: String::new(),
                size_bytes: 0,
            },
            objects: ObjectSnapshot {
                provider: String::new(),
                bucket: String::new(),
                inventory_key: String::new(),
                versioned: true,
                encryption: String::new(),
                objects: Vec::new(),
            },
            consistency: Consistency {
                captured_at: created_at,
                database_commit_lsn: String::new(),
                object_inventory_etag: String::new(),
            },
            retention: RetentionPolicy {
                retain_days: 0,
                immutable: false,
                encryption_at_rest: false,
            },
            recovery: RecoveryObjectives {
                rpo_seconds: 0,
                rto_seconds: 0,
            },
        }
    }
}

pub(crate) fn valid_sha256(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.len() == 64 && trimmed.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn validate_manifest(manifest: &BackupManifest) -> Result<(), BackupManifestError> {
    if manifest.schema_version != 1 {
        return Err(invalid("schema_version must be 1"));
    }
    if Uuid::parse_str(manifest.manifest_id.trim()).is_err() {
        return Err(invalid("manifest_id must be a valid UUID"));
    }
    let created = manifest.created_at.as_second();
    if created == 0 {
        return Err(invalid("created_at must be nonzero"));
    }
    let captured = manifest.consistency.captured_at.as_second();
    if captured == 0 {
        return Err(invalid("captured_at must be nonzero"));
    }
    if captured > created {
        return Err(invalid("captured_at must not be after created_at"));
    }
    if manifest.source.deployment.trim().is_empty() {
        return Err(invalid("source.deployment is required"));
    }
    if manifest.source.environment.trim().is_empty() {
        return Err(invalid("source.environment is required"));
    }
    if manifest.database.provider.trim().is_empty() {
        return Err(invalid("database.provider is required"));
    }
    if manifest.database.snapshot_id.trim().is_empty() {
        return Err(invalid("database.snapshot_id is required"));
    }
    if !valid_sha256(&manifest.database.sha256) {
        return Err(invalid("database.sha256 must be 64 hex digits"));
    }
    if manifest.database.size_bytes < 0 {
        return Err(invalid("database.size_bytes must not be negative"));
    }
    if manifest.objects.provider.trim().is_empty() {
        return Err(invalid("objects.provider is required"));
    }
    if manifest.objects.bucket.trim().is_empty() {
        return Err(invalid("objects.bucket is required"));
    }
    if manifest.objects.inventory_key.trim().is_empty() {
        return Err(invalid("objects.inventory_key is required"));
    }
    if !manifest.objects.versioned {
        return Err(invalid("object inventory must be versioned"));
    }
    let mut identities: HashSet<String> = HashSet::new();
    for object in &manifest.objects.objects {
        let key = object.key.trim();
        if key.is_empty() {
            return Err(invalid("object key is required"));
        }
        if !valid_sha256(&object.sha256) {
            return Err(invalid("object sha256 must be 64 hex digits"));
        }
        if object.size_bytes < 0 {
            return Err(invalid("object size_bytes must not be negative"));
        }
        let version = object.version_id.as_deref().unwrap_or("").trim();
        let identity = format!("{key}\u{0}{version}");
        if !identities.insert(identity) {
            return Err(invalid("duplicate object identity"));
        }
    }
    if manifest.consistency.database_commit_lsn.trim().is_empty() {
        return Err(invalid("consistency.database_commit_lsn is required"));
    }
    if manifest.consistency.object_inventory_etag.trim().is_empty() {
        return Err(invalid("consistency.object_inventory_etag is required"));
    }
    if manifest.retention.retain_days <= 0 {
        return Err(invalid("retention.retain_days must be positive"));
    }
    if !manifest.retention.immutable || !manifest.retention.encryption_at_rest {
        return Err(invalid("retention must be immutable and encrypted at rest"));
    }
    if manifest.recovery.rpo_seconds <= 0 {
        return Err(invalid("recovery.rpo_seconds must be positive"));
    }
    if manifest.recovery.rto_seconds < manifest.recovery.rpo_seconds {
        return Err(invalid(
            "recovery.rto_seconds must be greater than or equal to rpo_seconds",
        ));
    }
    Ok(())
}

pub fn validate_production(manifest: &BackupManifest) -> Result<(), BackupManifestError> {
    validate_manifest(manifest)?;
    let environment = manifest.source.environment.trim().to_ascii_lowercase();
    if matches!(environment.as_str(), "development" | "test") {
        return Err(invalid(
            "production manifests may not use development or test environments",
        ));
    }
    if manifest
        .database
        .wal_start_lsn
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        return Err(invalid("database.wal_start_lsn is required for production manifests"));
    }
    if manifest
        .database
        .wal_stop_lsn
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        return Err(invalid("database.wal_stop_lsn is required for production manifests"));
    }
    if manifest.objects.encryption.trim().is_empty() {
        return Err(invalid("objects.encryption is required for production manifests"));
    }
    Ok(())
}

fn validate_retention_window(manifest: &BackupManifest, now: Timestamp) -> Result<(), BackupManifestError> {
    let now_seconds = now.as_second();
    if now_seconds == 0 {
        return Err(invalid("clock is not set"));
    }
    let created = manifest.created_at.as_second();
    if now_seconds < created {
        return Err(invalid("manifest is not yet valid"));
    }
    let retain_seconds = manifest
        .retention
        .retain_days
        .checked_mul(86_400)
        .ok_or_else(|| invalid("retention window overflows"))?;
    let expires_at = created
        .checked_add(retain_seconds)
        .ok_or_else(|| invalid("retention window overflows"))?;
    if now_seconds >= expires_at {
        return Err(invalid("manifest retention window has expired"));
    }
    Ok(())
}

pub fn validate_at(manifest: &BackupManifest, now: Timestamp) -> Result<(), BackupManifestError> {
    validate_manifest(manifest)?;
    validate_retention_window(manifest, now)
}

pub fn validate_production_at(manifest: &BackupManifest, now: Timestamp) -> Result<(), BackupManifestError> {
    validate_production(manifest)?;
    validate_retention_window(manifest, now)
}

pub fn canonical_bytes(manifest: &BackupManifest) -> Result<Vec<u8>, BackupManifestError> {
    validate_manifest(manifest)?;
    serde_json::to_vec(manifest).map_err(|error| invalid(format!("could not serialize manifest: {error}")))
}

pub fn manifest_checksum(manifest: &BackupManifest) -> Result<String, BackupManifestError> {
    let canonical = canonical_bytes(manifest)?;
    Ok(hex::encode(Sha256::digest(&canonical)))
}

pub(crate) fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; HMAC_BLOCK_BYTES];
    if key.len() > HMAC_BLOCK_BYTES {
        let hashed = Sha256::digest(key);
        block[..32].copy_from_slice(&hashed);
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; HMAC_BLOCK_BYTES];
    let mut outer_pad = [0x5cu8; HMAC_BLOCK_BYTES];
    for index in 0..HMAC_BLOCK_BYTES {
        inner_pad[index] ^= block[index];
        outer_pad[index] ^= block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(message);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_hash);
    let digest = outer.finalize();
    let mut output = [0u8; 32];
    output.copy_from_slice(&digest);
    output
}

pub(crate) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for index in 0..left.len() {
        difference |= left[index] ^ right[index];
    }
    difference == 0
}

pub fn sign_canonical(canonical: &[u8], key: &[u8]) -> Result<String, BackupManifestError> {
    if key.len() < MIN_SIGNING_KEY_BYTES {
        return Err(invalid("signing key must be at least 32 bytes"));
    }
    Ok(hex::encode(hmac_sha256(key, canonical)))
}

pub fn sign_manifest(manifest: &BackupManifest, key: &[u8]) -> Result<String, BackupManifestError> {
    let canonical = canonical_bytes(manifest)?;
    sign_canonical(&canonical, key)
}

pub fn verify_signature(
    keys: &[Vec<u8>],
    canonical: &[u8],
    supplied_signature: &str,
) -> Result<(), BackupManifestError> {
    let trimmed = supplied_signature.trim();
    if trimmed.is_empty() {
        return Err(invalid("signature is empty"));
    }
    let decoded = hex::decode(trimmed).map_err(|_| invalid("manifest signature mismatch"))?;
    if decoded.len() != 32 {
        return Err(invalid("manifest signature mismatch"));
    }
    let mut last_error = invalid("no verification keys are configured");
    for key in keys {
        if key.len() < MIN_SIGNING_KEY_BYTES {
            last_error = invalid("signing key must be at least 32 bytes");
            continue;
        }
        let expected = hmac_sha256(key, canonical);
        if constant_time_eq(&decoded, &expected) {
            return Ok(());
        }
        last_error = invalid("manifest signature mismatch");
    }
    Err(last_error)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedManifest {
    pub manifest: BackupManifest,
    pub canonical: Vec<u8>,
    pub checksum: String,
    pub signature: String,
}

pub fn capture_signed(manifest: &BackupManifest, key: &[u8]) -> Result<SignedManifest, BackupManifestError> {
    let canonical = canonical_bytes(manifest)?;
    let checksum = hex::encode(Sha256::digest(&canonical));
    let signature = sign_canonical(&canonical, key)?;
    Ok(SignedManifest {
        manifest: manifest.clone(),
        canonical,
        checksum,
        signature,
    })
}

pub fn capture_signed_production(manifest: &BackupManifest, key: &[u8]) -> Result<SignedManifest, BackupManifestError> {
    validate_production(manifest)?;
    capture_signed(manifest, key)
}

fn verify_signed_inner(signed: &SignedManifest, keys: &[Vec<u8>]) -> Result<(), BackupManifestError> {
    let canonical = canonical_bytes(&signed.manifest)?;
    if canonical != signed.canonical {
        return Err(invalid("canonical bytes mismatch"));
    }
    let checksum = hex::encode(Sha256::digest(&canonical));
    if checksum != signed.checksum {
        return Err(invalid("checksum mismatch"));
    }
    verify_signature(keys, &canonical, &signed.signature)
}

pub fn verify_signed(signed: &SignedManifest, keys: &[Vec<u8>]) -> Result<(), BackupManifestError> {
    validate_production(&signed.manifest)?;
    verify_signed_inner(signed, keys)
}

pub fn verify_signed_production_at(
    signed: &SignedManifest,
    keys: &[Vec<u8>],
    now: Timestamp,
) -> Result<(), BackupManifestError> {
    validate_production_at(&signed.manifest, now)?;
    verify_signed_inner(signed, keys)
}

pub fn parse_single_manifest(input: &str) -> Result<BackupManifest, BackupManifestError> {
    let mut stream = serde_json::Deserializer::from_str(input).into_iter::<serde_json::Value>();
    let first = match stream.next() {
        None => return Err(invalid("manifest is empty")),
        Some(Ok(value)) => value,
        Some(Err(error)) => return Err(invalid(error.to_string())),
    };
    match stream.next() {
        None => {}
        Some(Ok(_)) => return Err(invalid("manifest contains multiple JSON values")),
        Some(Err(error)) => return Err(invalid(error.to_string())),
    }
    serde_json::from_value::<BackupManifest>(first).map_err(|error| invalid(error.to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigningKeyRing {
    pub active: Vec<u8>,
    pub previous: Vec<Vec<u8>>,
}

impl SigningKeyRing {
    pub fn verification_keys(&self) -> Vec<Vec<u8>> {
        let mut keys = Vec::with_capacity(1 + self.previous.len());
        keys.push(self.active.clone());
        keys.extend(self.previous.iter().cloned());
        keys
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, BackupManifestError> {
    let bytes = input.as_bytes();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if !bytes.len().is_multiple_of(4) {
        return Err(key_config("invalid base64 signing key"));
    }
    let value = |byte: u8| -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut output = Vec::with_capacity(bytes.len() / 4 * 3);
    for (chunk_index, chunk) in bytes.chunks(4).enumerate() {
        let is_last = (chunk_index + 1) * 4 == bytes.len();
        let mut values = [0u8; 4];
        let mut padding = 0usize;
        for (position, &byte) in chunk.iter().enumerate() {
            if byte == b'=' {
                if !is_last || position < 2 {
                    return Err(key_config("invalid base64 signing key"));
                }
                padding += 1;
                values[position] = 0;
            } else {
                if padding > 0 {
                    return Err(key_config("invalid base64 signing key"));
                }
                values[position] = value(byte).ok_or_else(|| key_config("invalid base64 signing key"))?;
            }
        }
        if padding == 2 && chunk[2] != b'=' {
            return Err(key_config("invalid base64 signing key"));
        }
        let combined =
            ((values[0] as u32) << 18) | ((values[1] as u32) << 12) | ((values[2] as u32) << 6) | (values[3] as u32);
        output.push(((combined >> 16) & 0xff) as u8);
        if padding < 2 {
            output.push(((combined >> 8) & 0xff) as u8);
        }
        if padding < 1 {
            output.push((combined & 0xff) as u8);
        }
    }
    Ok(output)
}

pub fn decode_signing_key(raw: &str) -> Result<Vec<u8>, BackupManifestError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(key_config("signing key is empty"));
    }
    let lower = trimmed.to_ascii_lowercase();
    let decoded = if lower.starts_with("hex:") {
        hex::decode(trimmed[4..].trim()).map_err(|_| key_config("invalid hex signing key"))?
    } else if lower.starts_with("base64:") {
        decode_base64(trimmed[7..].trim())?
    } else {
        trimmed.as_bytes().to_vec()
    };
    if decoded.len() < MIN_SIGNING_KEY_BYTES {
        return Err(key_config("signing key must be at least 32 bytes"));
    }
    Ok(decoded)
}

pub fn decode_signing_keyring(
    active_raw: &str,
    previous_raw: Option<&str>,
    previous_until_raw: Option<&str>,
    now: Option<Timestamp>,
) -> Result<SigningKeyRing, BackupManifestError> {
    let active = decode_signing_key(active_raw)?;
    let previous = match previous_raw {
        None => Vec::new(),
        Some(raw) => {
            if raw.trim().is_empty() {
                return Err(key_config("previous signing keys list is empty"));
            }
            let mut keys = Vec::new();
            for item in raw.split(',') {
                let trimmed = item.trim();
                if trimmed.is_empty() {
                    return Err(key_config("previous signing key item is empty"));
                }
                keys.push(decode_signing_key(trimmed)?);
            }
            keys
        }
    };
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    seen.insert(active.clone());
    for key in &previous {
        if !seen.insert(key.clone()) {
            return Err(key_config("duplicate signing key"));
        }
    }
    let deadline_raw = previous_until_raw.map(str::trim).filter(|value| !value.is_empty());
    if let Some(now) = now {
        if !previous.is_empty() {
            let Some(deadline_raw) = deadline_raw else {
                return Err(key_config("previous signing keys require a rotation deadline"));
            };
            let deadline: Timestamp = deadline_raw
                .parse()
                .map_err(|_| key_config("rotation deadline must be RFC3339"))?;
            if now.as_second() == 0 {
                return Err(key_config("clock is not set"));
            }
            if deadline.as_second() <= now.as_second() {
                return Err(key_config("rotation deadline has been reached"));
            }
        } else if deadline_raw.is_some() {
            return Err(key_config("rotation deadline configured without previous keys"));
        }
    }
    Ok(SigningKeyRing { active, previous })
}

pub fn strip_secret_file_trailing(value: &str) -> &str {
    let without_lf = value.strip_suffix('\n').unwrap_or(value);
    without_lf.strip_suffix('\r').unwrap_or(without_lf)
}

pub fn load_secret_value_with<F, R>(
    env_name: &str,
    lookup: &F,
    read_file: &R,
) -> Result<Option<String>, BackupManifestError>
where
    F: Fn(&str) -> Option<String>,
    R: Fn(&str) -> Result<String, String>,
{
    let name = env_name.trim();
    if name.is_empty() {
        return Err(key_config("signing key environment name is blank"));
    }
    let file_name = format!("{name}_FILE");
    if let Some(raw_path) = lookup(&file_name) {
        let path = raw_path.trim();
        if path.is_empty() {
            return Err(key_config("signing key file path is empty"));
        }
        let contents = read_file(path).map_err(|error| key_config(format!("failed to read key file: {error}")))?;
        let stripped = strip_secret_file_trailing(&contents);
        if stripped.trim().is_empty() {
            return Err(key_config("signing key file is blank"));
        }
        return Ok(Some(stripped.to_owned()));
    }
    Ok(lookup(name))
}

pub fn load_keyring_from_env_reader<F, R>(
    active_env: &str,
    previous_env: Option<&str>,
    previous_until_env: Option<&str>,
    now: Option<Timestamp>,
    lookup: &F,
    read_file: &R,
) -> Result<SigningKeyRing, BackupManifestError>
where
    F: Fn(&str) -> Option<String>,
    R: Fn(&str) -> Result<String, String>,
{
    let active_raw = load_secret_value_with(active_env, lookup, read_file)?
        .ok_or_else(|| key_config("signing key is not configured"))?;
    let previous_raw = match previous_env {
        Some(name) => load_secret_value_with(name, lookup, read_file)?,
        None => None,
    };
    let until_raw = match previous_until_env {
        Some(name) => load_secret_value_with(name, lookup, read_file)?,
        None => None,
    };
    decode_signing_keyring(&active_raw, previous_raw.as_deref(), until_raw.as_deref(), now)
}

fn env_lookup(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn env_read_file(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| error.to_string())
}

pub fn load_keyring_from_env(
    active_env: &str,
    previous_env: Option<&str>,
    previous_until_env: Option<&str>,
    now: Option<Timestamp>,
) -> Result<SigningKeyRing, BackupManifestError> {
    load_keyring_from_env_reader(
        active_env,
        previous_env,
        previous_until_env,
        now,
        &env_lookup,
        &env_read_file,
    )
}

pub fn load_signing_key_from_env(active_env: &str) -> Result<Vec<u8>, BackupManifestError> {
    let raw = load_secret_value_with(active_env, &env_lookup, &env_read_file)?
        .ok_or_else(|| key_config("signing key is not configured"))?;
    decode_signing_key(&raw)
}

pub fn clean_output_path(raw: &str) -> Result<PathBuf, BackupManifestError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BackupManifestError::OutputPath("output path is empty".to_owned()));
    }
    let path = PathBuf::from(trimmed);
    if path == Path::new(".") || path.file_name().is_none() {
        return Err(BackupManifestError::OutputPath(
            "output path must name a file".to_owned(),
        ));
    }
    Ok(path)
}

fn ensure_private_parent(parent: &Path) -> Result<(), BackupManifestError> {
    if parent.as_os_str().is_empty() || parent.exists() {
        return Ok(());
    }
    let mut missing: Vec<PathBuf> = Vec::new();
    let mut current = parent.to_path_buf();
    while !current.exists() {
        missing.push(current.clone());
        let Some(next) = current.parent() else {
            break;
        };
        if next.as_os_str().is_empty() {
            break;
        }
        current = next.to_path_buf();
    }
    for directory in missing.into_iter().rev() {
        match fs::create_dir(&directory) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&directory, fs::Permissions::from_mode(0o700));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(io_error(error)),
        }
    }
    Ok(())
}

pub fn write_new_file(path: &Path, bytes: &[u8]) -> Result<(), BackupManifestError> {
    if let Some(parent) = path.parent() {
        ensure_private_parent(parent)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(BackupManifestError::OutputExists(path.display().to_string()));
        }
        Err(error) => return Err(io_error(error)),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
    }
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(io_error(error));
    }
    Ok(())
}

pub fn read_manifest_file(raw_path: &str) -> Result<BackupManifest, BackupManifestError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(invalid("manifest path is empty"));
    }
    let text = fs::read_to_string(trimmed).map_err(|error| io_error(format!("read manifest: {error}")))?;
    parse_single_manifest(&text)
}

pub fn write_signed_manifest(
    manifest: &BackupManifest,
    output_raw: &str,
    signature_output_raw: &str,
    key: &[u8],
) -> Result<String, BackupManifestError> {
    let output_path = clean_output_path(output_raw)?;
    let signature_path = clean_output_path(signature_output_raw)?;
    let canonical = canonical_bytes(manifest)?;
    let checksum = hex::encode(Sha256::digest(&canonical));
    let signature = sign_canonical(&canonical, key)?;
    let mut manifest_payload = canonical;
    manifest_payload.push(b'\n');
    write_new_file(&output_path, &manifest_payload)?;
    let signature_payload = format!("{signature}\n");
    if let Err(error) = write_new_file(&signature_path, signature_payload.as_bytes()) {
        let _ = fs::remove_file(&output_path);
        return Err(error);
    }
    Ok(format!(
        "manifest_id={} checksum={} signature_file={}",
        manifest.manifest_id.trim(),
        checksum,
        signature_path.display()
    ))
}

pub fn validate_manifest_for_verify(
    manifest: &BackupManifest,
    production: bool,
    now: Timestamp,
) -> Result<(), BackupManifestError> {
    if production {
        validate_production_at(manifest, now)
    } else {
        validate_at(manifest, now)
    }
}

pub fn verify_manifest_signature(
    manifest: &BackupManifest,
    supplied_signature: &str,
    keys: &[Vec<u8>],
    production: bool,
    target_deployment: Option<&str>,
) -> Result<String, BackupManifestError> {
    let signature = supplied_signature.trim();
    if signature.is_empty() {
        return Err(invalid("signature is empty"));
    }
    let canonical = canonical_bytes(manifest)?;
    verify_signature(keys, &canonical, signature)?;
    let checksum = hex::encode(Sha256::digest(&canonical));
    let mut line = format!(
        "manifest_id={} checksum={} signature=verified",
        manifest.manifest_id.trim(),
        checksum
    );
    if let Some(raw_target) = target_deployment {
        if !production {
            return Err(invalid("target-deployment requires production mode"));
        }
        let target = raw_target.trim();
        if target.is_empty() {
            return Err(invalid("target deployment is blank"));
        }
        if target == manifest.source.deployment.trim() {
            return Err(invalid("target deployment must differ from source deployment"));
        }
        line.push_str(&format!(
            " restore_plan=ready source_deployment={} target_deployment={} database_snapshot={} object_count={} rpo_seconds={} rto_seconds={}",
            manifest.source.deployment.trim(),
            target,
            manifest.database.snapshot_id.trim(),
            manifest.objects.objects.len(),
            manifest.recovery.rpo_seconds,
            manifest.recovery.rto_seconds
        ));
    }
    Ok(line)
}

pub fn verify_manifest_text(
    manifest_text: &str,
    signature_text: &str,
    keys: &[Vec<u8>],
    production: bool,
    now: Timestamp,
    target_deployment: Option<&str>,
) -> Result<String, BackupManifestError> {
    let manifest = parse_single_manifest(manifest_text)?;
    validate_manifest_for_verify(&manifest, production, now)?;
    verify_manifest_signature(&manifest, signature_text, keys, production, target_deployment)
}

pub struct VerifyManifestRequest<'a> {
    pub manifest_path: &'a str,
    pub signature_path: &'a str,
    pub production: bool,
    pub key_env: Option<&'a str>,
    pub previous_key_env: Option<&'a str>,
    pub previous_until_env: Option<&'a str>,
    pub target_deployment: Option<&'a str>,
    pub now: Timestamp,
}

pub fn verify_manifest_files_with_env(request: VerifyManifestRequest<'_>) -> Result<String, StagedManifestError> {
    let manifest = read_manifest_file(request.manifest_path).map_err(|error| error.stage("read manifest"))?;
    validate_manifest_for_verify(&manifest, request.production, request.now)
        .map_err(|error| error.stage("validate manifest"))?;
    let signature_trimmed = request.signature_path.trim();
    if signature_trimmed.is_empty() {
        return Err(invalid("signature path is empty").stage("read signature"));
    }
    let signature_contents = fs::read_to_string(signature_trimmed)
        .map_err(|error| io_error(format!("read signature: {error}")).stage("read signature"))?;
    let signature = signature_contents.trim();
    if signature.is_empty() {
        return Err(invalid("signature is empty").stage("read signature"));
    }
    let active_env = request.key_env.unwrap_or(DEFAULT_MANIFEST_KEY_ENV);
    let previous_env = request.previous_key_env.unwrap_or(DEFAULT_MANIFEST_PREVIOUS_KEYS_ENV);
    let until_env = request
        .previous_until_env
        .unwrap_or(DEFAULT_MANIFEST_PREVIOUS_UNTIL_ENV);
    let ring = load_keyring_from_env(
        active_env,
        Some(previous_env),
        Some(until_env),
        if request.production { Some(request.now) } else { None },
    )
    .map_err(|error| error.stage("load signing keys"))?;
    verify_manifest_signature(
        &manifest,
        signature,
        &ring.verification_keys(),
        request.production,
        request.target_deployment,
    )
    .map_err(|error| error.stage("verify manifest"))
}

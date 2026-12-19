use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::services::backup_manifest::{self, ObjectDigest};

pub const RESTORE_AUDIT_SCHEMA_VERSION: i64 = 1;
pub const MIN_AUDIT_SIGNING_KEY_BYTES: usize = 32;
pub const RESTORE_ATTEMPT_FAILED_MESSAGE: &str = "restore attempt failed";
const OUTCOME_VERIFIED: &str = "verified";
const OUTCOME_FAILED: &str = "failed";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreAuditError {
    InvalidRestoreAudit(String),
    RestoreAuditSignature(String),
    InvalidAuditKeyring(String),
    RestoreVerification(String),
    AuditAlreadyExist(String),
    AuditNotFound(String),
    AuditSink(String),
    InvalidAuditDurability(String),
}

impl fmt::Display for RestoreAuditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRestoreAudit(reason) => write!(formatter, "invalid restore audit: {reason}"),
            Self::RestoreAuditSignature(reason) => write!(formatter, "invalid restore audit signature: {reason}"),
            Self::InvalidAuditKeyring(reason) => write!(formatter, "invalid audit keyring: {reason}"),
            Self::RestoreVerification(reason) => write!(formatter, "restore verification failed: {reason}"),
            Self::AuditAlreadyExist(path) => write!(formatter, "restore audit already exists: {path}"),
            Self::AuditNotFound(id) => write!(formatter, "restore audit not found: {id}"),
            Self::AuditSink(reason) => write!(formatter, "restore audit sink error: {reason}"),
            Self::InvalidAuditDurability(reason) => write!(formatter, "invalid audit durability policy: {reason}"),
        }
    }
}

impl std::error::Error for RestoreAuditError {}

fn invalid_audit(reason: impl Into<String>) -> RestoreAuditError {
    RestoreAuditError::InvalidRestoreAudit(reason.into())
}

fn invalid_signature(reason: impl Into<String>) -> RestoreAuditError {
    RestoreAuditError::RestoreAuditSignature(reason.into())
}

fn audit_sink(reason: impl Into<String>) -> RestoreAuditError {
    RestoreAuditError::AuditSink(reason.into())
}

fn skip_blank_optional(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(|text| text.trim().is_empty())
}

fn nonblank_optional(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|text| !text.trim().is_empty())
}

fn is_hex_64(raw: &str) -> bool {
    raw.len() == 64 && raw.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parses_uuid(raw: &str) -> bool {
    Uuid::parse_str(raw.trim()).is_ok()
}

fn object_identity(key: &str, version_id: Option<&str>) -> String {
    format!("{}\u{0}{}", key.trim(), version_id.unwrap_or("").trim())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DatabaseRestoreResult {
    pub snapshot_id: String,
    pub commit_lsn: String,
    pub sha256: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ObjectVersionMapping {
    pub key: String,
    pub source_version_id: String,
    pub target_version_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ObjectRestoreResult {
    pub bucket: String,
    pub encryption: String,
    pub objects: Vec<ObjectDigest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub version_mappings: Vec<ObjectVersionMapping>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RestoreAudit {
    pub schema_version: i64,
    pub audit_id: String,
    pub manifest_id: String,
    pub manifest_checksum: String,
    pub source_deployment: String,
    pub target_deployment: String,
    pub started_at: Timestamp,
    pub completed_at: Timestamp,
    pub outcome: String,
    #[serde(default, skip_serializing_if = "skip_blank_optional")]
    pub failure_stage: Option<String>,
    #[serde(default, skip_serializing_if = "skip_blank_optional")]
    pub error: Option<String>,
    pub expected_object_count: i64,
    pub database: DatabaseRestoreResult,
    pub objects: ObjectRestoreResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePlan {
    pub manifest_id: String,
    pub manifest_checksum: String,
    pub source_deployment: String,
    pub target_deployment: String,
    pub database_provider: String,
    pub database_snapshot: String,
    pub database_wal_start_lsn: Option<String>,
    pub database_wal_stop_lsn: Option<String>,
    pub database_commit_lsn: String,
    pub database_sha256: String,
    pub database_size_bytes: i64,
    pub object_provider: String,
    pub object_bucket: String,
    pub object_target_bucket: String,
    pub object_encryption: String,
    pub objects: Vec<ObjectDigest>,
    pub inventory_key: String,
    pub object_count: i64,
    pub requires_pitr: bool,
    pub rpo_seconds: i64,
    pub rto_seconds: i64,
    pub validated_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedRestoreAudit {
    pub audit: RestoreAudit,
    pub verification_error: Option<RestoreAuditError>,
}

fn has_database_result(result: &DatabaseRestoreResult) -> bool {
    !result.snapshot_id.trim().is_empty()
        || !result.commit_lsn.trim().is_empty()
        || !result.sha256.trim().is_empty()
        || result.size_bytes != 0
}

fn has_object_result(result: &ObjectRestoreResult) -> bool {
    !result.bucket.trim().is_empty()
        || !result.encryption.trim().is_empty()
        || !result.objects.is_empty()
        || !result.version_mappings.is_empty()
}

fn validate_database_restore_result(result: &DatabaseRestoreResult) -> Result<(), RestoreAuditError> {
    if result.snapshot_id.trim().is_empty() {
        return Err(invalid_audit("database snapshot_id is required"));
    }
    if result.commit_lsn.trim().is_empty() {
        return Err(invalid_audit("database commit_lsn is required"));
    }
    if !backup_manifest::valid_sha256(&result.sha256) {
        return Err(invalid_audit("database sha256 must be 64 hex digits"));
    }
    if result.size_bytes < 0 {
        return Err(invalid_audit("database size_bytes must not be negative"));
    }
    Ok(())
}

fn validate_object_restore_result(result: &ObjectRestoreResult) -> Result<(), RestoreAuditError> {
    if result.bucket.trim().is_empty() {
        return Err(invalid_audit("object bucket is required"));
    }
    if result.encryption.trim().is_empty() {
        return Err(invalid_audit("object encryption is required"));
    }
    let mut identities: HashSet<String> = HashSet::new();
    for object in &result.objects {
        if object.key.trim().is_empty() {
            return Err(invalid_audit("object key is required"));
        }
        if !backup_manifest::valid_sha256(&object.sha256) {
            return Err(invalid_audit("object sha256 must be 64 hex digits"));
        }
        if object.size_bytes < 0 {
            return Err(invalid_audit("object size_bytes must not be negative"));
        }
        let identity = object_identity(&object.key, object.version_id.as_deref());
        if !identities.insert(identity) {
            return Err(invalid_audit("duplicate object identity"));
        }
    }
    let mut sources: HashSet<String> = HashSet::new();
    let mut targets: HashSet<String> = HashSet::new();
    for mapping in &result.version_mappings {
        let key = mapping.key.trim();
        if key.is_empty() {
            return Err(invalid_audit("object version mapping key is required"));
        }
        let source = mapping.source_version_id.trim();
        let target = mapping.target_version_id.trim();
        if target.is_empty() {
            return Err(invalid_audit("object version mapping target_version_id is required"));
        }
        let source_identity = format!("{key}\u{0}{source}");
        let target_identity = format!("{key}\u{0}{target}");
        if !sources.insert(source_identity) {
            return Err(invalid_audit("duplicate object version mapping source"));
        }
        if !targets.insert(target_identity) {
            return Err(invalid_audit("duplicate object version mapping target"));
        }
    }
    Ok(())
}

pub fn validate_restore_audit(audit: &RestoreAudit) -> Result<(), RestoreAuditError> {
    if audit.schema_version != RESTORE_AUDIT_SCHEMA_VERSION {
        return Err(invalid_audit("schema_version must be 1"));
    }
    if !parses_uuid(&audit.audit_id) {
        return Err(invalid_audit("audit_id must be a valid UUID"));
    }
    if !parses_uuid(&audit.manifest_id) {
        return Err(invalid_audit("manifest_id must be a valid UUID"));
    }
    if !backup_manifest::valid_sha256(&audit.manifest_checksum) {
        return Err(invalid_audit("manifest_checksum must be 64 hex digits"));
    }
    let source = audit.source_deployment.trim();
    let target = audit.target_deployment.trim();
    if source.is_empty() {
        return Err(invalid_audit("source_deployment is required"));
    }
    if target.is_empty() {
        return Err(invalid_audit("target_deployment is required"));
    }
    if source.eq_ignore_ascii_case(target) {
        return Err(invalid_audit("target_deployment must differ from source_deployment"));
    }
    let started = audit.started_at.as_second();
    let completed = audit.completed_at.as_second();
    if started == 0 || completed == 0 {
        return Err(invalid_audit("timestamps must be nonzero"));
    }
    if started > completed {
        return Err(invalid_audit("started_at must not be after completed_at"));
    }
    if audit.expected_object_count < 0 {
        return Err(invalid_audit("expected_object_count must not be negative"));
    }
    match audit.outcome.as_str() {
        OUTCOME_VERIFIED => {
            if nonblank_optional(&audit.failure_stage) || nonblank_optional(&audit.error) {
                return Err(invalid_audit("verified audit must not include failure stage or error"));
            }
            validate_database_restore_result(&audit.database)?;
            validate_object_restore_result(&audit.objects)?;
            let actual_count = i64::try_from(audit.objects.objects.len()).unwrap_or(i64::MAX);
            if actual_count != audit.expected_object_count {
                return Err(invalid_audit(
                    "verified audit object count must match expected_object_count",
                ));
            }
        }
        OUTCOME_FAILED => {
            if !nonblank_optional(&audit.error) {
                return Err(invalid_audit("failed audit requires an error message"));
            }
            if !nonblank_optional(&audit.failure_stage) {
                return Err(invalid_audit("failed audit requires a failure_stage"));
            }
            if has_database_result(&audit.database) {
                validate_database_restore_result(&audit.database)?;
            }
            if has_object_result(&audit.objects) {
                validate_object_restore_result(&audit.objects)?;
            }
        }
        _ => return Err(invalid_audit("unknown restore audit outcome")),
    }
    Ok(())
}

pub fn verify_restore_result(
    plan: &RestorePlan,
    database: &DatabaseRestoreResult,
    objects: &ObjectRestoreResult,
) -> Result<(), RestoreAuditError> {
    let verification = |reason: &str| RestoreAuditError::RestoreVerification(reason.to_owned());
    if database.snapshot_id.trim() != plan.database_snapshot.trim() {
        return Err(verification("database snapshot does not match plan"));
    }
    if database.commit_lsn.trim() != plan.database_commit_lsn.trim() {
        return Err(verification("database commit LSN does not match plan"));
    }
    if !database.sha256.trim().eq_ignore_ascii_case(plan.database_sha256.trim()) {
        return Err(verification("database digest does not match plan"));
    }
    if database.size_bytes != plan.database_size_bytes {
        return Err(verification("database size does not match plan"));
    }
    let expected_bucket = if plan.object_target_bucket.trim().is_empty() {
        plan.object_bucket.trim()
    } else {
        plan.object_target_bucket.trim()
    };
    if objects.bucket.trim() != expected_bucket {
        return Err(verification("object bucket does not match plan"));
    }
    if objects.encryption.trim() != plan.object_encryption.trim() {
        return Err(verification("object encryption does not match plan"));
    }

    let mut planned: HashMap<String, &ObjectDigest> = HashMap::new();
    for object in &plan.objects {
        let identity = object_identity(&object.key, object.version_id.as_deref());
        if planned.insert(identity, object).is_some() {
            return Err(verification("planned object identity is duplicated"));
        }
    }
    let mut actual: HashMap<String, &ObjectDigest> = HashMap::new();
    for object in &objects.objects {
        let identity = object_identity(&object.key, object.version_id.as_deref());
        if actual.insert(identity, object).is_some() {
            return Err(verification("restored object identity is duplicated"));
        }
    }
    if planned.len() != actual.len() {
        return Err(verification("restored object count does not match plan"));
    }

    let mut mappings: HashMap<String, String> = HashMap::new();
    let mut mapped_sources: HashSet<String> = HashSet::new();
    let mut mapped_targets: HashSet<String> = HashSet::new();
    for mapping in &objects.version_mappings {
        let key = mapping.key.trim();
        let source = mapping.source_version_id.trim();
        let target = mapping.target_version_id.trim();
        if key.is_empty() || target.is_empty() {
            return Err(verification("object version mapping is invalid"));
        }
        let source_identity = format!("{key}\u{0}{source}");
        let target_identity = format!("{key}\u{0}{target}");
        if !planned.contains_key(&source_identity) || !actual.contains_key(&target_identity) {
            return Err(verification("object version mapping does not match plan or result"));
        }
        if !mapped_sources.insert(source_identity.clone()) || !mapped_targets.insert(target_identity.clone()) {
            return Err(verification("object version mapping is duplicated"));
        }
        mappings.insert(source_identity, target_identity);
    }

    for (identity, planned_object) in &planned {
        let actual_object = if let Some(object) = actual.get(identity) {
            *object
        } else {
            let Some(target_identity) = mappings.get(identity) else {
                return Err(verification("restored object is missing from result"));
            };
            let Some(object) = actual.get(target_identity) else {
                return Err(verification("mapped restored object is missing from result"));
            };
            *object
        };
        if !actual_object
            .sha256
            .trim()
            .eq_ignore_ascii_case(planned_object.sha256.trim())
            || actual_object.size_bytes != planned_object.size_bytes
        {
            return Err(verification("restored object digest does not match plan"));
        }
    }
    Ok(())
}

pub fn new_restore_audit(
    plan: &RestorePlan,
    started_at: Timestamp,
    completed_at: Timestamp,
    database: &DatabaseRestoreResult,
    objects: &ObjectRestoreResult,
) -> Result<CreatedRestoreAudit, RestoreAuditError> {
    let mut audit = RestoreAudit {
        schema_version: RESTORE_AUDIT_SCHEMA_VERSION,
        audit_id: laravel::str::uuid7().to_string(),
        manifest_id: plan.manifest_id.clone(),
        manifest_checksum: plan.manifest_checksum.clone(),
        source_deployment: plan.source_deployment.clone(),
        target_deployment: plan.target_deployment.clone(),
        started_at,
        completed_at,
        outcome: OUTCOME_VERIFIED.to_owned(),
        failure_stage: None,
        error: None,
        expected_object_count: plan.object_count,
        database: database.clone(),
        objects: objects.clone(),
    };
    match verify_restore_result(plan, database, objects) {
        Ok(()) => {
            validate_restore_audit(&audit)?;
            Ok(CreatedRestoreAudit {
                audit,
                verification_error: None,
            })
        }
        Err(error @ RestoreAuditError::RestoreVerification(_)) => {
            audit.outcome = OUTCOME_FAILED.to_owned();
            audit.failure_stage = Some("verification".to_owned());
            audit.error = Some(error.to_string());
            validate_restore_audit(&audit)?;
            Ok(CreatedRestoreAudit {
                audit,
                verification_error: Some(error),
            })
        }
        Err(other) => Err(other),
    }
}

pub fn new_restore_failure_audit(
    plan: &RestorePlan,
    started_at: Timestamp,
    completed_at: Timestamp,
    stage: &str,
    database: Option<DatabaseRestoreResult>,
    objects: Option<ObjectRestoreResult>,
) -> Result<RestoreAudit, RestoreAuditError> {
    let trimmed_stage = stage.trim();
    if trimmed_stage.is_empty() {
        return Err(invalid_audit("failure stage is required"));
    }
    let audit = RestoreAudit {
        schema_version: RESTORE_AUDIT_SCHEMA_VERSION,
        audit_id: laravel::str::uuid7().to_string(),
        manifest_id: plan.manifest_id.clone(),
        manifest_checksum: plan.manifest_checksum.clone(),
        source_deployment: plan.source_deployment.clone(),
        target_deployment: plan.target_deployment.clone(),
        started_at,
        completed_at,
        outcome: OUTCOME_FAILED.to_owned(),
        failure_stage: Some(trimmed_stage.to_owned()),
        error: Some(RESTORE_ATTEMPT_FAILED_MESSAGE.to_owned()),
        expected_object_count: plan.object_count,
        database: database.unwrap_or_default(),
        objects: objects.unwrap_or_default(),
    };
    validate_restore_audit(&audit)?;
    Ok(audit)
}

pub fn canonical_bytes(audit: &RestoreAudit) -> Result<Vec<u8>, RestoreAuditError> {
    validate_restore_audit(audit)?;
    serde_json::to_vec(audit).map_err(|error| invalid_audit(format!("could not serialize restore audit: {error}")))
}

pub fn checksum(audit: &RestoreAudit) -> Result<String, RestoreAuditError> {
    let canonical = canonical_bytes(audit)?;
    Ok(hex::encode(Sha256::digest(&canonical)))
}

pub fn sign_audit(audit: &RestoreAudit, key: &[u8]) -> Result<String, RestoreAuditError> {
    let canonical = canonical_bytes(audit)?;
    if key.len() < MIN_AUDIT_SIGNING_KEY_BYTES {
        return Err(invalid_signature("audit signing key must be at least 32 bytes"));
    }
    Ok(hex::encode(backup_manifest::hmac_sha256(key, &canonical)))
}

pub fn verify_audit_signature(audit: &RestoreAudit, signature: &str, key: &[u8]) -> Result<(), RestoreAuditError> {
    if key.len() < MIN_AUDIT_SIGNING_KEY_BYTES {
        return Err(invalid_signature("audit signing key must be at least 32 bytes"));
    }
    let canonical = canonical_bytes(audit).map_err(|_| invalid_signature("audit evidence is invalid"))?;
    let trimmed = signature.trim();
    if trimmed.is_empty() {
        return Err(invalid_signature("signature is empty"));
    }
    let decoded = hex::decode(trimmed).map_err(|_| invalid_signature("signature is malformed"))?;
    if decoded.len() != 32 {
        return Err(invalid_signature("signature is malformed"));
    }
    let expected = backup_manifest::hmac_sha256(key, &canonical);
    if backup_manifest::constant_time_eq(&decoded, &expected) {
        Ok(())
    } else {
        Err(invalid_signature("signature mismatch"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSigningKeyring {
    active: Vec<u8>,
    previous: Vec<Vec<u8>>,
}

impl AuditSigningKeyring {
    pub fn key_count(&self) -> usize {
        1 + self.previous.len()
    }

    fn verification_keys(&self) -> Vec<&[u8]> {
        let mut keys: Vec<&[u8]> = Vec::with_capacity(self.key_count());
        keys.push(self.active.as_slice());
        for key in &self.previous {
            keys.push(key.as_slice());
        }
        keys
    }

    pub fn verify(&self, audit: &RestoreAudit, signature: &str) -> Result<(), RestoreAuditError> {
        let canonical = canonical_bytes(audit).map_err(|_| invalid_signature("audit evidence is invalid"))?;
        let trimmed = signature.trim();
        if trimmed.is_empty() {
            return Err(invalid_signature("signature is empty"));
        }
        let decoded = hex::decode(trimmed).map_err(|_| invalid_signature("signature is malformed"))?;
        if decoded.len() != 32 {
            return Err(invalid_signature("signature is malformed"));
        }
        for key in self.verification_keys() {
            let expected = backup_manifest::hmac_sha256(key, &canonical);
            if backup_manifest::constant_time_eq(&decoded, &expected) {
                return Ok(());
            }
        }
        Err(invalid_signature("signature mismatch"))
    }
}

pub fn new_audit_signing_keyring(
    active: Vec<u8>,
    previous: Vec<Vec<u8>>,
) -> Result<AuditSigningKeyring, RestoreAuditError> {
    if active.len() < MIN_AUDIT_SIGNING_KEY_BYTES {
        return Err(RestoreAuditError::InvalidAuditKeyring(
            "active signing key must be at least 32 bytes".to_owned(),
        ));
    }
    let mut seen: HashSet<&[u8]> = HashSet::new();
    seen.insert(active.as_slice());
    for key in &previous {
        if key.len() < MIN_AUDIT_SIGNING_KEY_BYTES {
            return Err(RestoreAuditError::InvalidAuditKeyring(
                "retained signing key must be at least 32 bytes".to_owned(),
            ));
        }
        if !seen.insert(key.as_slice()) {
            return Err(RestoreAuditError::InvalidAuditKeyring(
                "signing keys in the keyring must be distinct".to_owned(),
            ));
        }
    }
    Ok(AuditSigningKeyring { active, previous })
}

pub fn decode_audit_strict(input: &str) -> Result<RestoreAudit, String> {
    let mut stream = serde_json::Deserializer::from_str(input).into_iter::<serde_json::Value>();
    let first = match stream.next() {
        None => return Err("restore audit JSON is empty".to_owned()),
        Some(Ok(value)) => value,
        Some(Err(error)) => return Err(error.to_string()),
    };
    match stream.next() {
        None => {}
        Some(Ok(_)) => return Err("restore audit contains multiple JSON values".to_owned()),
        Some(Err(error)) => return Err(error.to_string()),
    }
    serde_json::from_value::<RestoreAudit>(first).map_err(|error| error.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReceipt {
    pub audit_id: String,
    pub manifest_id: String,
    pub checksum: String,
    pub audit_path: String,
    pub checksum_path: String,
    pub signature: String,
    pub signature_path: String,
}

fn write_exclusive(path: &Path, bytes: &[u8]) -> Result<(), RestoreAuditError> {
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
            return Err(RestoreAuditError::AuditAlreadyExist(path.display().to_string()));
        }
        Err(error) => return Err(audit_sink(format!("open {}: {error}", path.display()))),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
    }
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(audit_sink(format!("write {}: {error}", path.display())));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAuditSink {
    root: PathBuf,
}

impl FileAuditSink {
    pub fn new(raw_root: &str) -> Result<Self, RestoreAuditError> {
        let trimmed = raw_root.trim();
        if trimmed.is_empty() || trimmed == "." {
            return Err(audit_sink("audit directory must not be empty or current directory"));
        }
        let mut path = PathBuf::from(trimmed);
        if path.is_relative() {
            let current =
                std::env::current_dir().map_err(|error| audit_sink(format!("resolve current directory: {error}")))?;
            path = current.join(path);
        }
        if !path.exists() {
            fs::create_dir_all(&path).map_err(|error| audit_sink(format!("create audit directory: {error}")))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o700));
            }
        }
        if !path.is_dir() {
            return Err(audit_sink("audit root is not a directory"));
        }
        let root = path
            .canonicalize()
            .map_err(|error| audit_sink(format!("resolve audit directory: {error}")))?;
        Ok(Self { root })
    }

    fn write_audit_files(
        &self,
        audit: &RestoreAudit,
        signature: Option<&str>,
    ) -> Result<AuditReceipt, RestoreAuditError> {
        let canonical = canonical_bytes(audit)?;
        let computed_checksum = hex::encode(Sha256::digest(&canonical));
        let audit_uuid = Uuid::parse_str(audit.audit_id.trim()).map_err(|_| invalid_audit("audit_id is invalid"))?;
        let stem = audit_uuid.to_string();
        let audit_path = self.root.join(format!("{stem}.json"));
        let checksum_path = self.root.join(format!("{stem}.sha256"));
        let signature_path = signature.map(|_| self.root.join(format!("{stem}.sig")));
        let mut created: Vec<PathBuf> = Vec::new();

        let mut audit_payload = canonical.clone();
        audit_payload.push(b'\n');
        if let Err(error) = write_exclusive(&audit_path, &audit_payload) {
            for path in created {
                let _ = fs::remove_file(path);
            }
            return Err(error);
        }
        created.push(audit_path.clone());

        let checksum_payload = format!("{computed_checksum}\n");
        if let Err(error) = write_exclusive(&checksum_path, checksum_payload.as_bytes()) {
            for path in created {
                let _ = fs::remove_file(path);
            }
            return Err(error);
        }
        created.push(checksum_path.clone());

        let stored_signature = if let Some(signature) = signature {
            let Some(signature_path) = signature_path.as_ref() else {
                for path in created {
                    let _ = fs::remove_file(path);
                }
                return Err(audit_sink("signature path was not derived"));
            };
            let signature_payload = format!("{signature}\n");
            if let Err(error) = write_exclusive(signature_path, signature_payload.as_bytes()) {
                for path in created {
                    let _ = fs::remove_file(path);
                }
                return Err(error);
            }
            signature.to_owned()
        } else {
            String::new()
        };

        Ok(AuditReceipt {
            audit_id: audit.audit_id.trim().to_owned(),
            manifest_id: audit.manifest_id.trim().to_owned(),
            checksum: computed_checksum,
            audit_path: audit_path.display().to_string(),
            checksum_path: checksum_path.display().to_string(),
            signature: stored_signature,
            signature_path: signature_path
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
        })
    }

    pub fn append(&self, audit: &RestoreAudit) -> Result<AuditReceipt, RestoreAuditError> {
        self.write_audit_files(audit, None)
    }

    pub fn append_signed(
        &self,
        audit: &RestoreAudit,
        signature: &str,
        key: &[u8],
    ) -> Result<AuditReceipt, RestoreAuditError> {
        verify_audit_signature(audit, signature, key)?;
        let trimmed_signature = signature.trim();
        self.write_audit_files(audit, Some(trimmed_signature))
    }
}

fn read_text_sidecar(path: &str, label: &str) -> Result<String, RestoreAuditError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(audit_sink(format!("{label} path is empty")));
    }
    fs::read_to_string(trimmed).map_err(|error| audit_sink(format!("read {label}: {error}")))
}

pub fn read_file_audit(audit_path: &str, checksum_path: &str) -> Result<(RestoreAudit, String), RestoreAuditError> {
    let audit_text = read_text_sidecar(audit_path, "audit file")?;
    let audit = decode_audit_strict(&audit_text).map_err(|error| audit_sink(format!("decode audit: {error}")))?;
    validate_restore_audit(&audit)?;
    let checksum_text = read_text_sidecar(checksum_path, "checksum file")?;
    let expected_checksum = checksum_text.trim();
    if !is_hex_64(expected_checksum) {
        return Err(audit_sink("checksum sidecar must contain 64 hex digits"));
    }
    let canonical = canonical_bytes(&audit)?;
    let computed = hex::encode(Sha256::digest(&canonical));
    if !expected_checksum.eq_ignore_ascii_case(&computed) {
        return Err(audit_sink("checksum mismatch"));
    }
    Ok((audit, computed))
}

pub fn read_signed_file_audit(
    audit_path: &str,
    checksum_path: &str,
    signature_path: &str,
    key: &[u8],
) -> Result<(RestoreAudit, String), RestoreAuditError> {
    let (audit, _checksum) = read_file_audit(audit_path, checksum_path)?;
    let signature_text = read_text_sidecar(signature_path, "signature file")?;
    let signature = signature_text.trim();
    if !is_hex_64(signature) {
        return Err(audit_sink("signature sidecar must contain 64 hex digits"));
    }
    verify_audit_signature(&audit, signature, key)?;
    Ok((audit, signature.to_owned()))
}

#[derive(db::FromRow)]
struct StoredRestoreAuditRow {
    payload: String,
    checksum: String,
    signature: String,
}

pub async fn append_postgres_signed(
    audit: &RestoreAudit,
    signature: &str,
    key: &[u8],
) -> Result<AuditReceipt, RestoreAuditError> {
    verify_audit_signature(audit, signature, key)?;
    let trimmed_signature = signature.trim();
    if !is_hex_64(trimmed_signature) {
        return Err(invalid_signature("signature is malformed"));
    }
    let canonical = canonical_bytes(audit)?;
    let computed_checksum = hex::encode(Sha256::digest(&canonical));
    let payload = String::from_utf8(canonical).map_err(|error| audit_sink(format!("encode audit: {error}")))?;
    let audit_id = Uuid::parse_str(audit.audit_id.trim()).map_err(|_| invalid_audit("audit_id is invalid"))?;
    let manifest_id = Uuid::parse_str(audit.manifest_id.trim()).map_err(|_| invalid_audit("manifest_id is invalid"))?;
    let outcome = audit.outcome.as_str();
    let completed_at = audit.completed_at;
    let inserted: Result<Option<Uuid>, _> = db::query!(
        "INSERT INTO restore_audit_records
         (audit_id, manifest_id, outcome, payload, checksum, signature, completed_at, persisted_at)
         VALUES ({audit_id}, {manifest_id}, {outcome}, {payload}::jsonb, {computed_checksum}, {trimmed_signature},
                 {completed_at}, now())
         ON CONFLICT (audit_id) DO NOTHING
         RETURNING audit_id"
    )
    .insert_returning_as::<Uuid>()
    .await;
    match inserted {
        Ok(Some(_)) => {}
        Ok(None) => {
            return Err(RestoreAuditError::AuditAlreadyExist(audit.audit_id.trim().to_owned()));
        }
        Err(error) => {
            tracing::error!(%error, "restore audit insert failed");
            return Err(audit_sink("database insert failed"));
        }
    }
    Ok(AuditReceipt {
        audit_id: audit.audit_id.trim().to_owned(),
        manifest_id: audit.manifest_id.trim().to_owned(),
        checksum: computed_checksum,
        audit_path: String::new(),
        checksum_path: String::new(),
        signature: trimmed_signature.to_owned(),
        signature_path: String::new(),
    })
}

pub async fn read_postgres_signed_with_keyring(
    audit_id_raw: &str,
    keyring: &AuditSigningKeyring,
) -> Result<(RestoreAudit, String), RestoreAuditError> {
    let requested_uuid =
        Uuid::parse_str(audit_id_raw.trim()).map_err(|_| invalid_audit("audit_id must be a valid UUID"))?;
    let row: Option<StoredRestoreAuditRow> = db::query!(
        "SELECT payload::text AS payload, checksum, signature
         FROM restore_audit_records
         WHERE audit_id = {requested_uuid}"
    )
    .select_one_as::<StoredRestoreAuditRow>()
    .await
    .map_err(|error| {
        tracing::error!(%error, "restore audit read failed");
        audit_sink("database read failed")
    })?;
    let Some(row) = row else {
        return Err(RestoreAuditError::AuditNotFound(requested_uuid.to_string()));
    };
    let audit =
        decode_audit_strict(&row.payload).map_err(|error| audit_sink(format!("decode stored audit: {error}")))?;
    validate_restore_audit(&audit).map_err(|error| audit_sink(format!("stored audit is invalid: {error}")))?;
    let payload_uuid = Uuid::parse_str(audit.audit_id.trim()).map_err(|_| audit_sink("stored audit id is invalid"))?;
    if payload_uuid != requested_uuid {
        return Err(audit_sink("stored audit id does not match requested id"));
    }
    let checksum_trimmed = row.checksum.trim();
    let signature_trimmed = row.signature.trim();
    if !is_hex_64(checksum_trimmed) || !is_hex_64(signature_trimmed) {
        return Err(audit_sink("stored checksum or signature format is invalid"));
    }
    let canonical = canonical_bytes(&audit).map_err(|error| audit_sink(format!("canonicalize audit: {error}")))?;
    let computed = hex::encode(Sha256::digest(&canonical));
    if !checksum_trimmed.eq_ignore_ascii_case(&computed) {
        return Err(audit_sink("stored audit checksum mismatch"));
    }
    keyring.verify(&audit, signature_trimmed)?;
    Ok((audit, signature_trimmed.to_owned()))
}

pub async fn read_postgres_signed(audit_id_raw: &str, key: &[u8]) -> Result<(RestoreAudit, String), RestoreAuditError> {
    let keyring = new_audit_signing_keyring(key.to_vec(), Vec::new())?;
    read_postgres_signed_with_keyring(audit_id_raw, &keyring).await
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditDurabilityPolicy {
    pub failure_domain: String,
    pub workload_failure_domain: String,
    pub retention_days: i64,
    pub immutable: bool,
    pub encryption_at_rest: bool,
}

impl AuditDurabilityPolicy {
    pub fn validate_production(&self) -> Result<(), RestoreAuditError> {
        let failure_domain = self.failure_domain.trim();
        let workload_domain = self.workload_failure_domain.trim();
        if failure_domain.is_empty() || workload_domain.is_empty() {
            return Err(RestoreAuditError::InvalidAuditDurability(
                "failure domains must be nonblank".to_owned(),
            ));
        }
        if failure_domain.eq_ignore_ascii_case(workload_domain) {
            return Err(RestoreAuditError::InvalidAuditDurability(
                "audit failure domain must differ from workload failure domain".to_owned(),
            ));
        }
        if self.retention_days <= 0 {
            return Err(RestoreAuditError::InvalidAuditDurability(
                "retention_days must be positive".to_owned(),
            ));
        }
        if !self.immutable || !self.encryption_at_rest {
            return Err(RestoreAuditError::InvalidAuditDurability(
                "audit storage must be immutable and encrypted at rest".to_owned(),
            ));
        }
        Ok(())
    }
}

pub fn validate_production_audit_sink(policy: &AuditDurabilityPolicy) -> Result<(), RestoreAuditError> {
    policy.validate_production()
}

#[derive(Debug, Clone)]
pub enum ProductionAuditSink {
    File(FileAuditSink),
    Postgres,
}

pub async fn persist_production_signed_restore_audit(
    policy: &AuditDurabilityPolicy,
    sink: &ProductionAuditSink,
    audit: &RestoreAudit,
    signature: &str,
    key: &[u8],
) -> Result<AuditReceipt, RestoreAuditError> {
    policy.validate_production()?;
    match sink {
        ProductionAuditSink::File(file) => file.append_signed(audit, signature, key),
        ProductionAuditSink::Postgres => append_postgres_signed(audit, signature, key).await,
    }
}

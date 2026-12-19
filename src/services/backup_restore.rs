use std::fmt;
use std::future::Future;
use std::pin::Pin;

use laravel::time::Timestamp;

use crate::services::backup_manifest::{self, BackupManifestError, SignedManifest};
use crate::services::restore_audit::{
    self, AuditReceipt, DatabaseRestoreResult, ObjectRestoreResult, ProductionAuditSink, RestoreAudit,
    RestoreAuditError, RestorePlan, new_restore_audit, new_restore_failure_audit,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupRestoreError {
    InvalidManifest(String),
    InvalidRestoreAudit(String),
    RestoreAuditSignature(String),
    InvalidAuditKeyring(String),
    RestoreVerification(String),
    AuditAlreadyExist(String),
    AuditNotFound(String),
    AuditSink(String),
    InvalidAuditDurability(String),
    Provider(String),
    Combined(String),
}

impl fmt::Display for BackupRestoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidManifest(reason) => write!(formatter, "invalid backup manifest: {reason}"),
            Self::InvalidRestoreAudit(reason) => write!(formatter, "invalid restore audit: {reason}"),
            Self::RestoreAuditSignature(reason) => write!(formatter, "invalid restore audit signature: {reason}"),
            Self::InvalidAuditKeyring(reason) => write!(formatter, "invalid audit keyring: {reason}"),
            Self::RestoreVerification(reason) => write!(formatter, "restore verification failed: {reason}"),
            Self::AuditAlreadyExist(path) => write!(formatter, "restore audit already exists: {path}"),
            Self::AuditNotFound(id) => write!(formatter, "restore audit not found: {id}"),
            Self::AuditSink(reason) => write!(formatter, "restore audit sink error: {reason}"),
            Self::InvalidAuditDurability(reason) => write!(formatter, "invalid audit durability policy: {reason}"),
            Self::Provider(reason) => write!(formatter, "restore provider failed: {reason}"),
            Self::Combined(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl std::error::Error for BackupRestoreError {}

impl From<BackupManifestError> for BackupRestoreError {
    fn from(error: BackupManifestError) -> Self {
        match error {
            BackupManifestError::InvalidManifest(reason) => Self::InvalidManifest(reason),
            other => Self::InvalidManifest(other.to_string()),
        }
    }
}

impl From<RestoreAuditError> for BackupRestoreError {
    fn from(error: RestoreAuditError) -> Self {
        match error {
            RestoreAuditError::InvalidRestoreAudit(reason) => Self::InvalidRestoreAudit(reason),
            RestoreAuditError::RestoreAuditSignature(reason) => Self::RestoreAuditSignature(reason),
            RestoreAuditError::InvalidAuditKeyring(reason) => Self::InvalidAuditKeyring(reason),
            RestoreAuditError::RestoreVerification(reason) => Self::RestoreVerification(reason),
            RestoreAuditError::AuditAlreadyExist(path) => Self::AuditAlreadyExist(path),
            RestoreAuditError::AuditNotFound(id) => Self::AuditNotFound(id),
            RestoreAuditError::AuditSink(reason) => Self::AuditSink(reason),
            RestoreAuditError::InvalidAuditDurability(reason) => Self::InvalidAuditDurability(reason),
        }
    }
}

fn invalid_manifest(reason: impl Into<String>) -> BackupRestoreError {
    BackupRestoreError::InvalidManifest(reason.into())
}

fn restore_signature(reason: impl Into<String>) -> BackupRestoreError {
    BackupRestoreError::RestoreAuditSignature(reason.into())
}

fn restore_verification(reason: impl Into<String>) -> BackupRestoreError {
    BackupRestoreError::RestoreVerification(reason.into())
}

fn trim_option(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|value| !value.is_empty()).map(str::to_owned)
}

pub fn plan_restore(
    manifest: &backup_manifest::BackupManifest,
    target_deployment: &str,
    now: Timestamp,
) -> Result<RestorePlan, BackupRestoreError> {
    backup_manifest::validate_production_at(manifest, now)?;
    let target = target_deployment.trim();
    if target.is_empty() {
        return Err(invalid_manifest("target deployment is required"));
    }
    if target.eq_ignore_ascii_case(manifest.source.deployment.trim()) {
        return Err(invalid_manifest("target deployment must differ from source deployment"));
    }
    let manifest_checksum = backup_manifest::manifest_checksum(manifest)?;
    let database_sha256 = manifest.database.sha256.trim().to_owned();
    let object_bucket = manifest.objects.bucket.trim().to_owned();
    let wal_start = trim_option(manifest.database.wal_start_lsn.as_deref());
    let wal_stop = trim_option(manifest.database.wal_stop_lsn.as_deref());
    let requires_pitr = wal_start.is_some() || wal_stop.is_some();
    Ok(RestorePlan {
        manifest_id: manifest.manifest_id.trim().to_owned(),
        manifest_checksum,
        source_deployment: manifest.source.deployment.trim().to_owned(),
        target_deployment: target.to_owned(),
        database_provider: manifest.database.provider.trim().to_owned(),
        database_snapshot: manifest.database.snapshot_id.trim().to_owned(),
        database_wal_start_lsn: wal_start,
        database_wal_stop_lsn: wal_stop,
        database_commit_lsn: manifest.consistency.database_commit_lsn.trim().to_owned(),
        database_sha256,
        database_size_bytes: manifest.database.size_bytes,
        object_provider: manifest.objects.provider.trim().to_owned(),
        object_bucket: object_bucket.clone(),
        object_target_bucket: object_bucket,
        object_encryption: manifest.objects.encryption.trim().to_owned(),
        objects: manifest.objects.objects.clone(),
        inventory_key: manifest.objects.inventory_key.trim().to_owned(),
        object_count: i64::try_from(manifest.objects.objects.len()).unwrap_or(i64::MAX),
        requires_pitr,
        rpo_seconds: manifest.recovery.rpo_seconds,
        rto_seconds: manifest.recovery.rto_seconds,
        validated_at: now,
    })
}

pub fn plan_restore_for_target(
    manifest: &backup_manifest::BackupManifest,
    target_deployment: &str,
    target_bucket: &str,
    now: Timestamp,
) -> Result<RestorePlan, BackupRestoreError> {
    let mut plan = plan_restore(manifest, target_deployment, now)?;
    let bucket = target_bucket.trim();
    if bucket.is_empty() {
        return Err(invalid_manifest("target object bucket is required"));
    }
    if bucket.eq_ignore_ascii_case(plan.object_bucket.trim()) {
        return Err(invalid_manifest("target object bucket must differ from source bucket"));
    }
    plan.object_target_bucket = bucket.to_owned();
    Ok(plan)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProviderIdentity {
    pub declared: Option<String>,
    pub expected: Option<String>,
}

pub fn validate_restore_provider_identity(
    identity: &ProviderIdentity,
    require_identity: bool,
) -> Result<(), BackupRestoreError> {
    let declared = trim_option(identity.declared.as_deref());
    let expected = trim_option(identity.expected.as_deref());
    match declared {
        None => {
            if require_identity {
                Err(restore_verification("restore provider identity is required"))
            } else {
                Ok(())
            }
        }
        Some(declared) => match expected {
            Some(expected) if expected.eq_ignore_ascii_case(&declared) => Ok(()),
            _ => Err(restore_verification(
                "restore provider identity does not match expected identity",
            )),
        },
    }
}

pub trait DatabaseRestoreProvider: Send + Sync {
    fn database_identity(&self) -> ProviderIdentity;

    fn restore_database<'a>(
        &'a self,
        plan: &'a RestorePlan,
    ) -> Pin<Box<dyn Future<Output = Result<DatabaseRestoreResult, String>> + Send + 'a>>;
}

pub trait ObjectRestoreProvider: Send + Sync {
    fn object_identity(&self) -> ProviderIdentity;

    fn restore_objects<'a>(
        &'a self,
        plan: &'a RestorePlan,
    ) -> Pin<Box<dyn Future<Output = Result<ObjectRestoreResult, String>> + Send + 'a>>;
}

impl<T: DatabaseRestoreProvider + ?Sized> DatabaseRestoreProvider for &T {
    fn database_identity(&self) -> ProviderIdentity {
        (**self).database_identity()
    }

    fn restore_database<'a>(
        &'a self,
        plan: &'a RestorePlan,
    ) -> Pin<Box<dyn Future<Output = Result<DatabaseRestoreResult, String>> + Send + 'a>> {
        (**self).restore_database(plan)
    }
}

impl<T: ObjectRestoreProvider + ?Sized> ObjectRestoreProvider for &T {
    fn object_identity(&self) -> ProviderIdentity {
        (**self).object_identity()
    }

    fn restore_objects<'a>(
        &'a self,
        plan: &'a RestorePlan,
    ) -> Pin<Box<dyn Future<Output = Result<ObjectRestoreResult, String>> + Send + 'a>> {
        (**self).restore_objects(plan)
    }
}

pub struct RestoreProviderSet<D, O> {
    pub database: D,
    pub objects: O,
    pub require_identity: bool,
}

pub struct RestoreOptions {
    pub target_deployment: String,
    pub target_object_bucket: Option<String>,
    pub now: Timestamp,
    pub manifest_signing_key: Vec<u8>,
    pub audit_signing_key: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreExecution {
    pub plan: RestorePlan,
    pub audit: Option<RestoreAudit>,
    pub audit_signature: Option<String>,
}

fn join_errors(primary: Option<BackupRestoreError>, secondary: BackupRestoreError) -> BackupRestoreError {
    match primary {
        Some(primary) => BackupRestoreError::Combined(format!("{primary}; {secondary}")),
        None => secondary,
    }
}

struct FailureAuditInput<'a> {
    plan: &'a RestorePlan,
    started_at: Timestamp,
    completed_at: Timestamp,
    stage: &'a str,
    database: Option<DatabaseRestoreResult>,
    objects: Option<ObjectRestoreResult>,
    audit_key: &'a [u8],
    primary_error: BackupRestoreError,
}

fn sign_failure_audit(input: FailureAuditInput<'_>) -> (RestoreExecution, Option<BackupRestoreError>) {
    let FailureAuditInput {
        plan,
        started_at,
        completed_at,
        stage,
        database,
        objects,
        audit_key,
        primary_error,
    } = input;
    match new_restore_failure_audit(plan, started_at, completed_at, stage, database, objects) {
        Ok(audit) => match restore_audit::sign_audit(&audit, audit_key) {
            Ok(signature) => (
                RestoreExecution {
                    plan: plan.clone(),
                    audit: Some(audit),
                    audit_signature: Some(signature),
                },
                Some(primary_error),
            ),
            Err(sign_error) => (
                RestoreExecution {
                    plan: plan.clone(),
                    audit: Some(audit),
                    audit_signature: None,
                },
                Some(join_errors(Some(primary_error), sign_error.into())),
            ),
        },
        Err(audit_error) => (
            RestoreExecution {
                plan: plan.clone(),
                audit: None,
                audit_signature: None,
            },
            Some(join_errors(Some(primary_error), audit_error.into())),
        ),
    }
}

pub async fn execute_signed_restore<D, O>(
    signed: &SignedManifest,
    providers: &RestoreProviderSet<D, O>,
    options: &RestoreOptions,
) -> Result<(RestoreExecution, Option<BackupRestoreError>), BackupRestoreError>
where
    D: DatabaseRestoreProvider,
    O: ObjectRestoreProvider,
{
    if options.manifest_signing_key.len() < backup_manifest::MIN_SIGNING_KEY_BYTES {
        return Err(invalid_manifest("manifest signing key must be at least 32 bytes"));
    }
    if options.audit_signing_key.len() < restore_audit::MIN_AUDIT_SIGNING_KEY_BYTES
        || options.audit_signing_key == options.manifest_signing_key
    {
        return Err(restore_signature(
            "audit signing key must be at least 32 bytes and differ from the manifest signing key",
        ));
    }
    if options.now.as_second() == 0 {
        return Err(invalid_manifest("restore clock is not set"));
    }
    backup_manifest::verify_signed_production_at(
        signed,
        std::slice::from_ref(&options.manifest_signing_key),
        options.now,
    )
    .map_err(|error| invalid_manifest(format!("signed manifest verification failed: {error}")))?;

    let plan = match options.target_object_bucket.as_deref() {
        Some(bucket) => plan_restore_for_target(&signed.manifest, &options.target_deployment, bucket, options.now)?,
        None => plan_restore(&signed.manifest, &options.target_deployment, options.now)?,
    };

    validate_restore_provider_identity(&providers.database.database_identity(), providers.require_identity)?;
    validate_restore_provider_identity(&providers.objects.object_identity(), providers.require_identity)?;

    let started_at = options.now;
    let database_result = match providers.database.restore_database(&plan).await {
        Ok(result) => result,
        Err(provider_error) => {
            let (execution, error) = sign_failure_audit(FailureAuditInput {
                plan: &plan,
                started_at,
                completed_at: options.now,
                stage: "provider",
                database: None,
                objects: None,
                audit_key: &options.audit_signing_key,
                primary_error: BackupRestoreError::Provider(provider_error),
            });
            return Ok((execution, error));
        }
    };
    let objects_result = match providers.objects.restore_objects(&plan).await {
        Ok(result) => result,
        Err(provider_error) => {
            let (execution, error) = sign_failure_audit(FailureAuditInput {
                plan: &plan,
                started_at,
                completed_at: options.now,
                stage: "provider",
                database: Some(database_result),
                objects: None,
                audit_key: &options.audit_signing_key,
                primary_error: BackupRestoreError::Provider(provider_error),
            });
            return Ok((execution, error));
        }
    };

    match new_restore_audit(&plan, started_at, options.now, &database_result, &objects_result) {
        Ok(created) => {
            let primary_error = created.verification_error.map(Into::into);
            match restore_audit::sign_audit(&created.audit, &options.audit_signing_key) {
                Ok(signature) => Ok((
                    RestoreExecution {
                        plan,
                        audit: Some(created.audit),
                        audit_signature: Some(signature),
                    },
                    primary_error,
                )),
                Err(sign_error) => Ok((
                    RestoreExecution {
                        plan,
                        audit: Some(created.audit),
                        audit_signature: None,
                    },
                    Some(join_errors(primary_error, sign_error.into())),
                )),
            }
        }
        Err(audit_error) => {
            let primary_error: BackupRestoreError = audit_error.into();
            let (execution, error) = sign_failure_audit(FailureAuditInput {
                plan: &plan,
                started_at,
                completed_at: options.now,
                stage: "verification",
                database: Some(database_result),
                objects: Some(objects_result),
                audit_key: &options.audit_signing_key,
                primary_error,
            });
            Ok((execution, error))
        }
    }
}

pub async fn persist_signed_restore_audit(
    execution: &RestoreExecution,
    sink: Option<&ProductionAuditSink>,
    key: &[u8],
) -> Result<AuditReceipt, BackupRestoreError> {
    let audit = execution
        .audit
        .as_ref()
        .ok_or_else(|| invalid_manifest("execution has no restore audit evidence"))?;
    if audit.audit_id.trim().is_empty() || audit.manifest_id.trim().is_empty() {
        return Err(invalid_manifest("restore audit id and manifest id are required"));
    }
    let signature = execution
        .audit_signature
        .as_deref()
        .ok_or_else(|| restore_signature("restore audit signature is missing"))?;
    let sink = sink.ok_or_else(|| BackupRestoreError::AuditSink("audit sink is not configured".to_owned()))?;
    restore_audit::verify_audit_signature(audit, signature, key)?;
    match sink {
        ProductionAuditSink::File(file) => file.append_signed(audit, signature, key).map_err(Into::into),
        ProductionAuditSink::Postgres => restore_audit::append_postgres_signed(audit, signature, key)
            .await
            .map_err(Into::into),
    }
}

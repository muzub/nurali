use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::services::backup_manifest::{
    self, BackupManifest, Consistency, DatabaseSnapshot, ManifestSource, ObjectDigest, ObjectSnapshot,
    RecoveryObjectives, RetentionPolicy, SignedManifest,
};
use app::services::backup_restore::{
    BackupRestoreError, DatabaseRestoreProvider, ObjectRestoreProvider, ProviderIdentity, RestoreOptions,
    RestoreProviderSet, execute_signed_restore, persist_signed_restore_audit, plan_restore, plan_restore_for_target,
    validate_restore_provider_identity,
};
use app::services::restore_audit::{
    DatabaseRestoreResult, FileAuditSink, ObjectRestoreResult, ObjectVersionMapping, ProductionAuditSink, RestorePlan,
    read_postgres_signed, read_signed_file_audit, validate_restore_audit, verify_audit_signature,
    verify_restore_result,
};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn key(byte: u8) -> Vec<u8> {
    vec![byte; 32]
}

fn sample_digest(key_name: &str, version: &str, digest_byte: char, size: i64) -> ObjectDigest {
    ObjectDigest {
        key: key_name.to_owned(),
        version_id: Some(version.to_owned()),
        sha256: digest_byte.to_string().repeat(64),
        size_bytes: size,
    }
}

fn valid_manifest() -> BackupManifest {
    BackupManifest {
        schema_version: 1,
        manifest_id: "01900000-0000-7000-8000-000000000021".to_owned(),
        created_at: ts("2030-01-01T00:00:00Z"),
        source: ManifestSource {
            deployment: "prod-primary".to_owned(),
            region: Some("ap-southeast-1".to_owned()),
            environment: "production".to_owned(),
        },
        database: DatabaseSnapshot {
            provider: "postgresql".to_owned(),
            snapshot_id: "snap-001".to_owned(),
            wal_start_lsn: Some("0/100".to_owned()),
            wal_stop_lsn: Some("0/200".to_owned()),
            sha256: "b".repeat(64),
            size_bytes: 4096,
        },
        objects: ObjectSnapshot {
            provider: "s3".to_owned(),
            bucket: "archive".to_owned(),
            inventory_key: "inventory.json".to_owned(),
            versioned: true,
            encryption: "AES256".to_owned(),
            objects: vec![sample_digest("a", "v1", 'c', 4)],
        },
        consistency: Consistency {
            captured_at: ts("2029-12-31T23:59:59Z"),
            database_commit_lsn: "0/200".to_owned(),
            object_inventory_etag: "etag-1".to_owned(),
        },
        retention: RetentionPolicy {
            retain_days: 1,
            immutable: true,
            encryption_at_rest: true,
        },
        recovery: RecoveryObjectives {
            rpo_seconds: 300,
            rto_seconds: 3600,
        },
    }
}

fn signed_manifest(manifest: &BackupManifest, manifest_key: &[u8]) -> SignedManifest {
    backup_manifest::capture_signed_production(manifest, manifest_key).expect("signed production manifest")
}

fn db_result() -> DatabaseRestoreResult {
    DatabaseRestoreResult {
        snapshot_id: "snap-001".to_owned(),
        commit_lsn: "0/200".to_owned(),
        sha256: "b".repeat(64),
        size_bytes: 4096,
    }
}

fn object_result(bucket: &str) -> ObjectRestoreResult {
    ObjectRestoreResult {
        bucket: bucket.to_owned(),
        encryption: "AES256".to_owned(),
        objects: vec![sample_digest("a", "v1", 'c', 4)],
        version_mappings: Vec::new(),
    }
}

fn options(manifest_key: Vec<u8>, audit_key: Vec<u8>, now: Timestamp) -> RestoreOptions {
    RestoreOptions {
        target_deployment: "prod-dr".to_owned(),
        target_object_bucket: None,
        now,
        manifest_signing_key: manifest_key,
        audit_signing_key: audit_key,
    }
}

struct MockDatabaseProvider {
    identity: ProviderIdentity,
    result: Result<DatabaseRestoreResult, String>,
    calls: Arc<AtomicUsize>,
}

impl MockDatabaseProvider {
    fn new(result: Result<DatabaseRestoreResult, String>, identity: ProviderIdentity) -> Self {
        Self {
            identity,
            result,
            calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl DatabaseRestoreProvider for MockDatabaseProvider {
    fn database_identity(&self) -> ProviderIdentity {
        self.identity.clone()
    }

    fn restore_database<'a>(
        &'a self,
        _plan: &'a RestorePlan,
    ) -> Pin<Box<dyn Future<Output = Result<DatabaseRestoreResult, String>> + Send + 'a>> {
        let calls = self.calls.clone();
        let result = self.result.clone();
        Box::pin(async move {
            calls.fetch_add(1, Ordering::SeqCst);
            result
        })
    }
}

struct MockObjectProvider {
    identity: ProviderIdentity,
    result: Result<ObjectRestoreResult, String>,
    calls: Arc<AtomicUsize>,
}

impl MockObjectProvider {
    fn new(result: Result<ObjectRestoreResult, String>, identity: ProviderIdentity) -> Self {
        Self {
            identity,
            result,
            calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl ObjectRestoreProvider for MockObjectProvider {
    fn object_identity(&self) -> ProviderIdentity {
        self.identity.clone()
    }

    fn restore_objects<'a>(
        &'a self,
        _plan: &'a RestorePlan,
    ) -> Pin<Box<dyn Future<Output = Result<ObjectRestoreResult, String>> + Send + 'a>> {
        let calls = self.calls.clone();
        let result = self.result.clone();
        Box::pin(async move {
            calls.fetch_add(1, Ordering::SeqCst);
            result
        })
    }
}

fn no_identity() -> ProviderIdentity {
    ProviderIdentity::default()
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nuralink-{label}-{}", laravel::str::uuid7()));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn backup_restore_plan_and_fixture_bucket_rules() {
    let manifest = valid_manifest();
    let now = ts("2030-01-01T00:00:00Z");
    let plan = plan_restore(&manifest, " prod-dr ", now).expect("default plan");
    assert_eq!(plan.manifest_id, manifest.manifest_id);
    assert_eq!(
        plan.manifest_checksum,
        backup_manifest::manifest_checksum(&manifest).expect("checksum")
    );
    assert_eq!(plan.source_deployment, "prod-primary");
    assert_eq!(plan.target_deployment, "prod-dr");
    assert_eq!(plan.database_provider, "postgresql");
    assert_eq!(plan.database_snapshot, "snap-001");
    assert_eq!(plan.database_wal_start_lsn.as_deref(), Some("0/100"));
    assert_eq!(plan.database_wal_stop_lsn.as_deref(), Some("0/200"));
    assert_eq!(plan.database_commit_lsn, "0/200");
    assert_eq!(plan.database_sha256, "b".repeat(64));
    assert_eq!(plan.database_size_bytes, 4096);
    assert_eq!(plan.object_provider, "s3");
    assert_eq!(plan.object_bucket, "archive");
    assert_eq!(plan.object_target_bucket, "archive");
    assert_eq!(plan.object_encryption, "AES256");
    assert_eq!(plan.objects, manifest.objects.objects);
    assert_eq!(plan.inventory_key, "inventory.json");
    assert_eq!(plan.object_count, 1);
    assert!(plan.requires_pitr);
    assert_eq!(plan.rpo_seconds, 300);
    assert_eq!(plan.rto_seconds, 3600);
    assert_eq!(plan.validated_at.as_second(), now.as_second());

    // Same deployment ignoring case and whitespace is rejected.
    assert!(matches!(
        plan_restore(&manifest, " PROD-PRIMARY ", now).expect_err("same deployment rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));
    assert!(matches!(
        plan_restore(&manifest, "   ", now).expect_err("blank target rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));
    // Expired and future manifests are rejected before planning.
    assert!(matches!(
        plan_restore(&manifest, "prod-dr", ts("2030-01-02T00:00:00Z")).expect_err("expired manifest rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));
    assert!(matches!(
        plan_restore(&manifest, "prod-dr", ts("2029-12-31T23:59:59Z")).expect_err("future manifest rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));
    assert!(matches!(
        plan_restore(&manifest, "prod-dr", ts("1970-01-01T00:00:00Z")).expect_err("zero clock rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));

    // BACKUP-RESTORE-001: target bucket equal to source ignoring case is rejected.
    assert!(matches!(
        plan_restore_for_target(&manifest, "prod-dr", "ARCHIVE", now).expect_err("same bucket rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));
    assert!(matches!(
        plan_restore_for_target(&manifest, "prod-dr", " archive ", now).expect_err("same bucket trimmed rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));
    assert!(matches!(
        plan_restore_for_target(&manifest, "prod-dr", "   ", now).expect_err("blank bucket rejected"),
        BackupRestoreError::InvalidManifest(_)
    ));
    let target_plan = plan_restore_for_target(&manifest, "prod-dr", " dr-bucket ", now).expect("target bucket plan");
    assert_eq!(target_plan.object_bucket, "archive");
    assert_eq!(target_plan.object_target_bucket, "dr-bucket");
}

#[test]
fn backup_restore_provider_identity_and_keys_fixtures() {
    // Provider identity validation matrix.
    let matched = ProviderIdentity {
        declared: Some("  DB-A  ".to_owned()),
        expected: Some("db-a".to_owned()),
    };
    validate_restore_provider_identity(&matched, true).expect("case-insensitive identity match");
    validate_restore_provider_identity(&no_identity(), false).expect("missing identity allowed when not required");
    // BACKUP-RESTORE-003: identity required but not declared.
    assert!(matches!(
        validate_restore_provider_identity(&no_identity(), true).expect_err("required identity missing"),
        BackupRestoreError::RestoreVerification(_)
    ));
    assert!(matches!(
        validate_restore_provider_identity(
            &ProviderIdentity {
                declared: Some("db-a".to_owned()),
                expected: Some("db-b".to_owned()),
            },
            true
        )
        .expect_err("identity mismatch"),
        BackupRestoreError::RestoreVerification(_)
    ));
    assert!(matches!(
        validate_restore_provider_identity(
            &ProviderIdentity {
                declared: Some("db-a".to_owned()),
                expected: None,
            },
            false
        )
        .expect_err("declared identity requires expected identity"),
        BackupRestoreError::RestoreVerification(_)
    ));
    validate_restore_provider_identity(
        &ProviderIdentity {
            declared: None,
            expected: Some("db-a".to_owned()),
        },
        false,
    )
    .expect("missing declared identity is allowed");
}

#[laravel::test]
async fn backup_restore_executor_preflight_key_and_identity_fixtures(_app: Application) -> laravel::Result<()> {
    let manifest = valid_manifest();
    let manifest_key = key(1);
    let audit_key = key(2);
    let now = ts("2030-01-01T00:00:00Z");
    let signed = signed_manifest(&manifest, &manifest_key);

    // BACKUP-RESTORE-002: identical signing keys rejected before any provider call.
    let database = MockDatabaseProvider::new(Ok(db_result()), no_identity());
    let objects = MockObjectProvider::new(Ok(object_result("archive")), no_identity());
    let providers = RestoreProviderSet {
        database: &database,
        objects: &objects,
        require_identity: false,
    };
    let error = execute_signed_restore(
        &signed,
        &providers,
        &options(manifest_key.clone(), manifest_key.clone(), now),
    )
    .await
    .expect_err("identical signing keys rejected");
    assert!(matches!(error, BackupRestoreError::RestoreAuditSignature(_)));
    assert_eq!(database.call_count(), 0);
    assert_eq!(objects.call_count(), 0);

    // Short manifest key -> invalid manifest; short audit key -> audit signature error.
    let error = execute_signed_restore(&signed, &providers, &options(vec![1u8; 31], audit_key.clone(), now))
        .await
        .expect_err("short manifest key rejected");
    assert!(matches!(error, BackupRestoreError::InvalidManifest(_)));
    let error = execute_signed_restore(&signed, &providers, &options(manifest_key.clone(), vec![2u8; 31], now))
        .await
        .expect_err("short audit key rejected");
    assert!(matches!(error, BackupRestoreError::RestoreAuditSignature(_)));

    // Zero clock is rejected.
    let error = execute_signed_restore(
        &signed,
        &providers,
        &options(manifest_key.clone(), audit_key.clone(), ts("1970-01-01T00:00:00Z")),
    )
    .await
    .expect_err("zero clock rejected");
    assert!(matches!(error, BackupRestoreError::InvalidManifest(_)));

    // Signed manifest signed by another key is rejected before planning.
    let wrong_signed = signed_manifest(&manifest, &key(9));
    let error = execute_signed_restore(
        &wrong_signed,
        &providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect_err("wrong manifest key rejected");
    assert!(matches!(error, BackupRestoreError::InvalidManifest(_)));

    // Expired signed manifest is rejected during preflight verification.
    let error = execute_signed_restore(
        &signed,
        &providers,
        &options(manifest_key.clone(), audit_key.clone(), ts("2030-01-02T00:00:00Z")),
    )
    .await
    .expect_err("expired signed manifest rejected");
    assert!(matches!(error, BackupRestoreError::InvalidManifest(_)));

    // BACKUP-RESTORE-003: undeclared provider when identity required rejects with zero calls.
    let strict_providers = RestoreProviderSet {
        database: &database,
        objects: &objects,
        require_identity: true,
    };
    let error = execute_signed_restore(
        &signed,
        &strict_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect_err("required identity missing");
    assert!(matches!(error, BackupRestoreError::RestoreVerification(_)));
    assert_eq!(database.call_count(), 0);
    assert_eq!(objects.call_count(), 0);

    // Declared mismatch also rejects before providers.
    let mismatched_identity = ProviderIdentity {
        declared: Some("db-a".to_owned()),
        expected: Some("db-b".to_owned()),
    };
    let mismatched_db = MockDatabaseProvider::new(Ok(db_result()), mismatched_identity);
    let mismatch_providers = RestoreProviderSet {
        database: &mismatched_db,
        objects: &objects,
        require_identity: true,
    };
    let error = execute_signed_restore(
        &signed,
        &mismatch_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect_err("identity mismatch rejected");
    assert!(matches!(error, BackupRestoreError::RestoreVerification(_)));
    assert_eq!(mismatched_db.call_count(), 0);
    assert_eq!(objects.call_count(), 0);

    // Matching identity proceeds, and missing identity is accepted when not required.
    let matched_identity = ProviderIdentity {
        declared: Some(" Database-A ".to_owned()),
        expected: Some("database-a".to_owned()),
    };
    let matched_db = MockDatabaseProvider::new(Ok(db_result()), matched_identity);
    let matched_objects = MockObjectProvider::new(
        Ok(object_result("archive")),
        ProviderIdentity {
            declared: Some("s3-dr".to_owned()),
            expected: Some("S3-DR".to_owned()),
        },
    );
    let matched_providers = RestoreProviderSet {
        database: &matched_db,
        objects: &matched_objects,
        require_identity: true,
    };
    let (execution, error) = execute_signed_restore(
        &signed,
        &matched_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect("matched providers execute");
    assert!(error.is_none());
    assert_eq!(matched_db.call_count(), 1);
    assert_eq!(matched_objects.call_count(), 1);
    assert_eq!(execution.audit.expect("audit").outcome, "verified");

    let loose_db = MockDatabaseProvider::new(Ok(db_result()), no_identity());
    let loose_objects = MockObjectProvider::new(Ok(object_result("archive")), no_identity());
    let loose_providers = RestoreProviderSet {
        database: &loose_db,
        objects: &loose_objects,
        require_identity: false,
    };
    let (execution, error) = execute_signed_restore(&signed, &loose_providers, &options(manifest_key, audit_key, now))
        .await
        .expect("loose providers execute");
    assert!(error.is_none());
    assert_eq!(execution.audit.expect("audit").outcome, "verified");

    Ok(())
}

#[laravel::test]
async fn backup_restore_execution_success_mapping_and_failure_evidence(_app: Application) -> laravel::Result<()> {
    let manifest = valid_manifest();
    let manifest_key = key(3);
    let audit_key = key(4);
    let now = ts("2030-01-01T01:00:00Z");
    let signed = signed_manifest(&manifest, &manifest_key);
    let base = temp_dir("backup-restore-evidence");
    let file_sink = FileAuditSink::new(&base.join("audit").to_string_lossy()).expect("file sink");
    let production_sink = ProductionAuditSink::File(file_sink.clone());

    // Success: verified audit, signed with audit key, persisted and read back.
    let database = MockDatabaseProvider::new(Ok(db_result()), no_identity());
    let objects = MockObjectProvider::new(Ok(object_result("archive")), no_identity());
    let providers = RestoreProviderSet {
        database: &database,
        objects: &objects,
        require_identity: false,
    };
    let (execution, error) = execute_signed_restore(
        &signed,
        &providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect("successful restore execution");
    assert!(error.is_none());
    let audit = execution.audit.as_ref().expect("verified audit");
    validate_restore_audit(audit).expect("valid audit");
    assert_eq!(audit.outcome, "verified");
    assert_eq!(audit.expected_object_count, 1);
    assert_eq!(audit.failure_stage, None);
    assert_eq!(audit.error, None);
    let signature = execution.audit_signature.as_deref().expect("audit signature");
    verify_audit_signature(audit, signature, &audit_key).expect("audit signature valid");
    let receipt = persist_signed_restore_audit(&execution, Some(&production_sink), &audit_key)
        .await
        .expect("persist verified audit");
    assert_eq!(receipt.signature, signature);
    let (read_audit, read_signature) = read_signed_file_audit(
        &receipt.audit_path,
        &receipt.checksum_path,
        &receipt.signature_path,
        &audit_key,
    )
    .expect("read persisted verified audit");
    assert_eq!(&read_audit, audit);
    assert_eq!(read_signature, signature);
    // Duplicate persistence of identical execution is rejected and preserves evidence.
    let duplicate = persist_signed_restore_audit(&execution, Some(&production_sink), &audit_key)
        .await
        .expect_err("duplicate audit rejected");
    assert!(matches!(duplicate, BackupRestoreError::AuditAlreadyExist(_)));

    // BACKUP-RESTORE-004: mapped target digest accepted.
    let mapped_plan = plan_restore(&manifest, "prod-dr", now).expect("mapped plan");
    let mapped_objects = ObjectRestoreResult {
        bucket: "archive".to_owned(),
        encryption: "AES256".to_owned(),
        objects: vec![sample_digest("a", "v2", 'c', 4)],
        version_mappings: vec![ObjectVersionMapping {
            key: "a".to_owned(),
            source_version_id: "v1".to_owned(),
            target_version_id: "v2".to_owned(),
        }],
    };
    verify_restore_result(&mapped_plan, &db_result(), &mapped_objects).expect("mapped digest accepted");
    let mapped_db_provider = MockDatabaseProvider::new(Ok(db_result()), no_identity());
    let mapped_obj_provider = MockObjectProvider::new(Ok(mapped_objects), no_identity());
    let mapped_providers = RestoreProviderSet {
        database: &mapped_db_provider,
        objects: &mapped_obj_provider,
        require_identity: false,
    };
    let (mapped_execution, mapped_error) = execute_signed_restore(
        &signed,
        &mapped_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect("mapped execution");
    assert!(mapped_error.is_none());
    assert_eq!(mapped_execution.audit.expect("audit").outcome, "verified");

    // Target bucket plan used when option supplied; object result bucket must match target bucket.
    let mut target_options = options(manifest_key.clone(), audit_key.clone(), now);
    target_options.target_object_bucket = Some("dr-bucket".to_owned());
    let target_db = MockDatabaseProvider::new(Ok(db_result()), no_identity());
    let target_obj = MockObjectProvider::new(Ok(object_result("dr-bucket")), no_identity());
    let target_providers = RestoreProviderSet {
        database: &target_db,
        objects: &target_obj,
        require_identity: false,
    };
    let (target_execution, target_error) = execute_signed_restore(&signed, &target_providers, &target_options)
        .await
        .expect("target bucket execution");
    assert!(target_error.is_none());
    assert_eq!(target_execution.plan.object_target_bucket, "dr-bucket");
    assert_eq!(target_execution.audit.expect("audit").outcome, "verified");

    // BACKUP-RESTORE-005: size mismatch despite matching digest -> signed failed verification audit + error.
    let mut wrong_size = object_result("archive");
    wrong_size.objects[0].size_bytes = 5;
    let size_db = MockDatabaseProvider::new(Ok(db_result()), no_identity());
    let size_obj = MockObjectProvider::new(Ok(wrong_size), no_identity());
    let size_providers = RestoreProviderSet {
        database: &size_db,
        objects: &size_obj,
        require_identity: false,
    };
    let (size_execution, size_error) = execute_signed_restore(
        &signed,
        &size_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect("verification failure returns evidence");
    assert!(matches!(size_error, Some(BackupRestoreError::RestoreVerification(_))));
    let size_audit = size_execution.audit.as_ref().expect("failed verification audit");
    validate_restore_audit(size_audit).expect("failed verification audit valid");
    assert_eq!(size_audit.outcome, "failed");
    assert_eq!(size_audit.failure_stage.as_deref(), Some("verification"));
    assert!(size_audit.error.as_deref().is_some_and(|error| !error.is_empty()));
    let size_signature = size_execution.audit_signature.as_deref().expect("signed failed audit");
    verify_audit_signature(size_audit, size_signature, &audit_key).expect("failed audit signature valid");
    persist_signed_restore_audit(&size_execution, Some(&production_sink), &audit_key)
        .await
        .expect("persist verification failure");

    // Provider database failure -> failed provider audit, zero object calls, signed and persisted.
    let failing_db = MockDatabaseProvider::new(Err("db unavailable".to_owned()), no_identity());
    let untouched_obj = MockObjectProvider::new(Ok(object_result("archive")), no_identity());
    let failing_providers = RestoreProviderSet {
        database: &failing_db,
        objects: &untouched_obj,
        require_identity: false,
    };
    let (failure_execution, failure_error) = execute_signed_restore(
        &signed,
        &failing_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect("provider failure returns evidence");
    assert!(matches!(failure_error, Some(BackupRestoreError::Provider(_))));
    assert_eq!(failing_db.call_count(), 1);
    assert_eq!(untouched_obj.call_count(), 0);
    let failure_audit = failure_execution.audit.as_ref().expect("provider failure audit");
    validate_restore_audit(failure_audit).expect("provider failure audit valid");
    assert_eq!(failure_audit.outcome, "failed");
    assert_eq!(failure_audit.failure_stage.as_deref(), Some("provider"));
    assert_eq!(failure_audit.error.as_deref(), Some("restore attempt failed"));
    let failure_signature = failure_execution.audit_signature.as_deref().expect("failure signature");
    verify_audit_signature(failure_audit, failure_signature, &audit_key).expect("failure signature valid");
    // BACKUP-RESTORE-006: record signed provider failure in ready sink.
    let failure_receipt = persist_signed_restore_audit(&failure_execution, Some(&production_sink), &audit_key)
        .await
        .expect("persist provider failure");
    let (read_failure, _) = read_signed_file_audit(
        &failure_receipt.audit_path,
        &failure_receipt.checksum_path,
        &failure_receipt.signature_path,
        &audit_key,
    )
    .expect("read persisted provider failure");
    assert_eq!(read_failure.outcome, "failed");
    assert_eq!(read_failure.failure_stage.as_deref(), Some("provider"));

    // Object failure retains the database partial result.
    let partial_db = MockDatabaseProvider::new(Ok(db_result()), no_identity());
    let failing_objects = MockObjectProvider::new(Err("s3 unavailable".to_owned()), no_identity());
    let object_failure_providers = RestoreProviderSet {
        database: &partial_db,
        objects: &failing_objects,
        require_identity: false,
    };
    let (object_failure_execution, object_failure_error) = execute_signed_restore(
        &signed,
        &object_failure_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect("object failure returns evidence");
    assert!(matches!(object_failure_error, Some(BackupRestoreError::Provider(_))));
    assert_eq!(partial_db.call_count(), 1);
    assert_eq!(failing_objects.call_count(), 1);
    let object_failure_audit = object_failure_execution.audit.as_ref().expect("object failure audit");
    assert_eq!(object_failure_audit.outcome, "failed");
    assert_eq!(object_failure_audit.failure_stage.as_deref(), Some("provider"));
    assert_eq!(object_failure_audit.database, db_result());
    assert!(object_failure_audit.objects.objects.is_empty());
    persist_signed_restore_audit(&object_failure_execution, Some(&production_sink), &audit_key)
        .await
        .expect("persist object failure");

    // Structurally invalid provider success results produce plan-only execution with joined errors.
    let mut invalid_db = db_result();
    invalid_db.snapshot_id = String::new();
    let invalid_db_provider = MockDatabaseProvider::new(Ok(invalid_db), no_identity());
    let invalid_obj_provider = MockObjectProvider::new(Ok(object_result("archive")), no_identity());
    let invalid_providers = RestoreProviderSet {
        database: &invalid_db_provider,
        objects: &invalid_obj_provider,
        require_identity: false,
    };
    let (invalid_execution, invalid_error) = execute_signed_restore(
        &signed,
        &invalid_providers,
        &options(manifest_key.clone(), audit_key.clone(), now),
    )
    .await
    .expect("invalid evidence returns plan-only execution");
    assert!(invalid_error.is_some());
    assert_eq!(invalid_execution.audit, None);
    assert_eq!(invalid_execution.audit_signature, None);
    assert_eq!(invalid_execution.plan.target_deployment, "prod-dr");
    let persist_error = persist_signed_restore_audit(&invalid_execution, Some(&production_sink), &audit_key)
        .await
        .expect_err("plan-only execution cannot be persisted");
    assert!(matches!(persist_error, BackupRestoreError::InvalidManifest(_)));

    let _ = fs::remove_dir_all(&base);
    Ok(())
}

#[laravel::test]
async fn backup_restore_persistence_validation_and_postgres_failure(_app: Application) -> laravel::Result<()> {
    let manifest = valid_manifest();
    let manifest_key = key(5);
    let audit_key = key(6);
    let now = ts("2030-01-01T02:00:00Z");
    let signed = signed_manifest(&manifest, &manifest_key);
    let failing_db = MockDatabaseProvider::new(Err("provider down".to_owned()), no_identity());
    let untouched_objects = MockObjectProvider::new(Ok(object_result("archive")), no_identity());
    let providers = RestoreProviderSet {
        database: &failing_db,
        objects: &untouched_objects,
        require_identity: false,
    };
    let (execution, error) =
        execute_signed_restore(&signed, &providers, &options(manifest_key, audit_key.clone(), now))
            .await
            .expect("failure execution");
    assert!(matches!(error, Some(BackupRestoreError::Provider(_))));

    // Persistence preflight checks.
    let missing_audit = nurali_test_execution_without_audit(&execution);
    let error = persist_signed_restore_audit(&missing_audit, None, &audit_key)
        .await
        .expect_err("missing audit rejected");
    assert!(matches!(error, BackupRestoreError::InvalidManifest(_)));

    let mut blank_audit = execution.clone();
    if let Some(audit) = blank_audit.audit.as_mut() {
        audit.audit_id = "  ".to_owned();
    }
    let error = persist_signed_restore_audit(&blank_audit, Some(&ProductionAuditSink::Postgres), &audit_key)
        .await
        .expect_err("blank audit id rejected");
    assert!(matches!(error, BackupRestoreError::InvalidManifest(_)));

    let missing_signature = app::services::backup_restore::RestoreExecution {
        plan: execution.plan.clone(),
        audit: execution.audit.clone(),
        audit_signature: None,
    };
    let error = persist_signed_restore_audit(&missing_signature, Some(&ProductionAuditSink::Postgres), &audit_key)
        .await
        .expect_err("missing signature rejected");
    assert!(matches!(error, BackupRestoreError::RestoreAuditSignature(_)));

    let error = persist_signed_restore_audit(&execution, None, &audit_key)
        .await
        .expect_err("missing sink rejected");
    assert!(matches!(error, BackupRestoreError::AuditSink(_)));

    let error = persist_signed_restore_audit(&execution, Some(&ProductionAuditSink::Postgres), &key(7))
        .await
        .expect_err("wrong key rejected");
    assert!(matches!(error, BackupRestoreError::RestoreAuditSignature(_)));

    // Persist signed provider failure to PostgreSQL and read it back.
    let receipt = persist_signed_restore_audit(&execution, Some(&ProductionAuditSink::Postgres), &audit_key)
        .await
        .expect("persist provider failure in postgres");
    assert_eq!(receipt.signature, execution.audit_signature.clone().unwrap_or_default());
    let (stored_audit, stored_signature) = read_postgres_signed(&receipt.audit_id, &audit_key)
        .await
        .expect("read stored failure audit");
    assert_eq!(stored_audit.outcome, "failed");
    assert_eq!(stored_audit.failure_stage.as_deref(), Some("provider"));
    assert_eq!(stored_audit.error.as_deref(), Some("restore attempt failed"));
    assert_eq!(stored_signature, receipt.signature);
    let duplicate = persist_signed_restore_audit(&execution, Some(&ProductionAuditSink::Postgres), &audit_key)
        .await
        .expect_err("duplicate postgres audit rejected");
    assert!(matches!(duplicate, BackupRestoreError::AuditAlreadyExist(_)));

    Ok(())
}

fn nurali_test_execution_without_audit(
    execution: &app::services::backup_restore::RestoreExecution,
) -> app::services::backup_restore::RestoreExecution {
    app::services::backup_restore::RestoreExecution {
        plan: execution.plan.clone(),
        audit: None,
        audit_signature: execution.audit_signature.clone(),
    }
}

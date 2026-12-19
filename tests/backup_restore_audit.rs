use std::fs;
use std::path::PathBuf;

use app::services::backup_manifest::ObjectDigest;
use app::services::restore_audit::{
    self, AuditDurabilityPolicy, DatabaseRestoreResult, FileAuditSink, ObjectRestoreResult, ObjectVersionMapping,
    ProductionAuditSink, RestoreAudit, RestoreAuditError, RestorePlan, append_postgres_signed, canonical_bytes,
    checksum, new_audit_signing_keyring, new_restore_audit, new_restore_failure_audit,
    persist_production_signed_restore_audit, read_file_audit, read_postgres_signed, read_postgres_signed_with_keyring,
    read_signed_file_audit, sign_audit, validate_production_audit_sink, validate_restore_audit, verify_audit_signature,
    verify_restore_result,
};
use laravel::db;
use laravel::str::Uuid;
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

fn sample_plan() -> RestorePlan {
    RestorePlan {
        manifest_id: "01900000-0000-7000-8000-000000000011".to_owned(),
        manifest_checksum: "a".repeat(64),
        source_deployment: "prod-primary".to_owned(),
        target_deployment: "prod-dr".to_owned(),
        database_provider: "postgresql".to_owned(),
        database_snapshot: "snap-001".to_owned(),
        database_wal_start_lsn: Some("0/100".to_owned()),
        database_wal_stop_lsn: Some("0/200".to_owned()),
        database_commit_lsn: "0/200".to_owned(),
        database_sha256: "b".repeat(64),
        database_size_bytes: 4096,
        object_provider: "s3".to_owned(),
        object_bucket: "backups-source".to_owned(),
        object_target_bucket: "backups-dr".to_owned(),
        object_encryption: "AES256".to_owned(),
        objects: vec![sample_digest("uploads/a.png", "v1", 'c', 10)],
        inventory_key: "inventory.json".to_owned(),
        object_count: 1,
        requires_pitr: true,
        rpo_seconds: 300,
        rto_seconds: 3600,
        validated_at: ts("2030-01-01T00:00:00Z"),
    }
}

fn sample_database_result() -> DatabaseRestoreResult {
    DatabaseRestoreResult {
        snapshot_id: "snap-001".to_owned(),
        commit_lsn: "0/200".to_owned(),
        sha256: "b".repeat(64),
        size_bytes: 4096,
    }
}

fn sample_object_result() -> ObjectRestoreResult {
    ObjectRestoreResult {
        bucket: "backups-dr".to_owned(),
        encryption: "AES256".to_owned(),
        objects: vec![sample_digest("uploads/a.png", "v1", 'c', 10)],
        version_mappings: Vec::new(),
    }
}

fn verified_audit() -> RestoreAudit {
    let plan = sample_plan();
    let created = new_restore_audit(
        &plan,
        ts("2030-01-01T01:00:00Z"),
        ts("2030-01-01T01:00:05Z"),
        &sample_database_result(),
        &sample_object_result(),
    )
    .expect("audit created");
    assert!(created.verification_error.is_none());
    created.audit
}

fn failed_audit() -> RestoreAudit {
    let plan = sample_plan();
    new_restore_failure_audit(
        &plan,
        ts("2030-01-01T01:00:00Z"),
        ts("2030-01-01T01:00:05Z"),
        "provider",
        None,
        None,
    )
    .expect("failure audit")
}

fn is_invalid_audit(error: RestoreAuditError) -> bool {
    matches!(error, RestoreAuditError::InvalidRestoreAudit(_))
}

fn is_signature_error(error: RestoreAuditError) -> bool {
    matches!(error, RestoreAuditError::RestoreAuditSignature(_))
}

fn is_keyring_error(error: RestoreAuditError) -> bool {
    matches!(error, RestoreAuditError::InvalidAuditKeyring(_))
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nuralink-{label}-{}", laravel::str::uuid7()));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn restore_audit_validation_and_creation_fixtures() {
    let plan = sample_plan();

    // BACKUP-RESTORE-AUDIT-001: same instant and empty inventory is valid.
    let mut empty_plan = plan.clone();
    empty_plan.objects = Vec::new();
    empty_plan.object_count = 0;
    let empty_objects = ObjectRestoreResult {
        bucket: "backups-dr".to_owned(),
        encryption: "AES256".to_owned(),
        objects: Vec::new(),
        version_mappings: Vec::new(),
    };
    let created = new_restore_audit(
        &empty_plan,
        ts("2030-01-01T01:00:00Z"),
        ts("2030-01-01T01:00:00Z"),
        &sample_database_result(),
        &empty_objects,
    )
    .expect("same instant audit valid");
    assert!(created.verification_error.is_none());
    assert_eq!(created.audit.outcome, "verified");
    assert_eq!(created.audit.expected_object_count, 0);
    validate_restore_audit(&created.audit).expect("valid audit");

    // BACKUP-RESTORE-AUDIT-002: reversed chronology rejected.
    let error = new_restore_audit(
        &plan,
        ts("2030-01-01T01:00:05Z"),
        ts("2030-01-01T01:00:04Z"),
        &sample_database_result(),
        &sample_object_result(),
    )
    .expect_err("reversed chronology rejected");
    assert!(is_invalid_audit(error));
    let mut reversed = verified_audit();
    reversed.completed_at = ts("2030-01-01T00:59:59Z");
    assert!(is_invalid_audit(
        validate_restore_audit(&reversed).expect_err("validation rejects reversed chronology")
    ));

    // BACKUP-RESTORE-AUDIT-003: provider failure before any result.
    let failure = new_restore_failure_audit(
        &plan,
        ts("2030-01-01T01:00:00Z"),
        ts("2030-01-01T01:00:01Z"),
        "  provider  ",
        None,
        None,
    )
    .expect("failure audit");
    assert_eq!(failure.outcome, "failed");
    assert_eq!(failure.failure_stage.as_deref(), Some("provider"));
    assert_eq!(failure.error.as_deref(), Some("restore attempt failed"));
    validate_restore_audit(&failure).expect("failure audit valid");
    assert!(is_invalid_audit(
        new_restore_failure_audit(
            &plan,
            ts("2030-01-01T01:00:00Z"),
            ts("2030-01-01T01:00:01Z"),
            "  ",
            None,
            None,
        )
        .expect_err("blank stage rejected")
    ));

    // Verification mismatch returns a structurally valid failed audit plus verification error.
    let mut mismatch_objects = sample_object_result();
    mismatch_objects.objects[0].size_bytes = 11;
    let created = new_restore_audit(
        &plan,
        ts("2030-01-01T01:00:00Z"),
        ts("2030-01-01T01:00:01Z"),
        &sample_database_result(),
        &mismatch_objects,
    )
    .expect("mismatch yields audit");
    assert!(matches!(
        created.verification_error,
        Some(RestoreAuditError::RestoreVerification(_))
    ));
    assert_eq!(created.audit.outcome, "failed");
    assert_eq!(created.audit.failure_stage.as_deref(), Some("verification"));
    assert!(created.audit.error.as_deref().is_some_and(|error| !error.is_empty()));
    validate_restore_audit(&created.audit).expect("failed verification audit structurally valid");

    // Version mapping redirects a planned version to an actual version.
    let mut mapped_plan = plan.clone();
    mapped_plan.objects = vec![sample_digest("uploads/a.png", "v1", 'c', 10)];
    let mapped_objects = ObjectRestoreResult {
        bucket: "backups-dr".to_owned(),
        encryption: "AES256".to_owned(),
        objects: vec![sample_digest("uploads/a.png", "v2", 'c', 10)],
        version_mappings: vec![ObjectVersionMapping {
            key: " uploads/a.png ".to_owned(),
            source_version_id: " v1 ".to_owned(),
            target_version_id: " v2 ".to_owned(),
        }],
    };
    verify_restore_result(&mapped_plan, &sample_database_result(), &mapped_objects).expect("mapped version verifies");
    let created = new_restore_audit(
        &mapped_plan,
        ts("2030-01-01T01:00:00Z"),
        ts("2030-01-01T01:00:01Z"),
        &sample_database_result(),
        &mapped_objects,
    )
    .expect("mapped audit");
    assert!(created.verification_error.is_none());
    assert_eq!(created.audit.outcome, "verified");

    let mut missing_mapping = mapped_objects.clone();
    missing_mapping.version_mappings.clear();
    assert!(matches!(
        verify_restore_result(&mapped_plan, &sample_database_result(), &missing_mapping),
        Err(RestoreAuditError::RestoreVerification(_))
    ));
    let mut duplicate_mapping = mapped_objects.clone();
    duplicate_mapping.version_mappings.push(ObjectVersionMapping {
        key: "uploads/a.png".to_owned(),
        source_version_id: "v1".to_owned(),
        target_version_id: "v2".to_owned(),
    });
    assert!(validate_restore_audit(&created.audit).is_ok());
    let mut duplicate_mapping_audit = created.audit.clone();
    duplicate_mapping_audit.objects = duplicate_mapping;
    assert!(is_invalid_audit(
        validate_restore_audit(&duplicate_mapping_audit).expect_err("duplicate mappings rejected")
    ));

    // Empty target bucket falls back to the source bucket contract.
    let mut fallback_plan = plan.clone();
    fallback_plan.object_target_bucket = "  ".to_owned();
    let mut fallback_objects = sample_object_result();
    fallback_objects.bucket = "backups-source".to_owned();
    verify_restore_result(&fallback_plan, &sample_database_result(), &fallback_objects).expect("fallback bucket");

    // Additional validation matrix.
    let base = verified_audit();
    let mut cases: Vec<RestoreAudit> = Vec::new();
    let mut case = base.clone();
    case.schema_version = 2;
    cases.push(case);
    let mut case = base.clone();
    case.audit_id = "bad".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.manifest_id = "bad".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.manifest_checksum = "xyz".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.source_deployment = " ".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.target_deployment = " PROD-PRIMARY ".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.started_at = ts("1970-01-01T00:00:00Z");
    cases.push(case);
    let mut case = base.clone();
    case.expected_object_count = -1;
    cases.push(case);
    let mut case = base.clone();
    case.outcome = "unknown".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.error = Some("should not be present".to_owned());
    cases.push(case);
    let mut case = base.clone();
    case.failure_stage = Some("verification".to_owned());
    cases.push(case);
    let mut case = base.clone();
    case.expected_object_count = 99;
    cases.push(case);
    let mut case = base.clone();
    case.database.snapshot_id = " ".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.database.commit_lsn = String::new();
    cases.push(case);
    let mut case = base.clone();
    case.database.sha256 = "bad".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.database.size_bytes = -1;
    cases.push(case);
    let mut case = base.clone();
    case.objects.bucket = " ".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.objects.encryption = String::new();
    cases.push(case);
    let mut case = base.clone();
    case.objects.objects[0].key = " ".to_owned();
    cases.push(case);
    let mut case = base.clone();
    case.objects.objects[0].size_bytes = -1;
    cases.push(case);
    let mut case = base.clone();
    let duplicate_object = case.objects.objects[0].clone();
    case.objects.objects.push(duplicate_object);
    cases.push(case);
    let mut case = failed_audit();
    case.error = Some(" ".to_owned());
    cases.push(case);
    let mut case = failed_audit();
    case.failure_stage = Some(String::new());
    cases.push(case);
    let mut case = failed_audit();
    case.database.snapshot_id = "partial".to_owned();
    cases.push(case);
    let mut case = failed_audit();
    case.objects.bucket = "partial".to_owned();
    cases.push(case);
    for (index, case) in cases.iter().enumerate() {
        let error = validate_restore_audit(case).expect_err(&format!("case {index} unexpectedly valid"));
        assert!(is_invalid_audit(error), "case {index} should be an invalid audit error");
    }

    // Partial results on failure are valid when structurally complete.
    let partial = new_restore_failure_audit(
        &plan,
        ts("2030-01-01T01:00:00Z"),
        ts("2030-01-01T01:00:02Z"),
        "objects",
        Some(sample_database_result()),
        Some(sample_object_result()),
    )
    .expect("partial failure audit");
    validate_restore_audit(&partial).expect("partial audit valid");
}

#[test]
fn restore_audit_signing_and_keyring_fixtures() {
    let audit = verified_audit();
    let canonical = canonical_bytes(&audit).expect("canonical bytes");
    let text = String::from_utf8(canonical.clone()).expect("utf8");
    assert!(!text.contains('\n'));
    assert!(!text.contains("failure_stage"));
    assert!(!text.contains("error"));
    assert!(!text.contains("\"version_mappings\""));
    assert!(text.find("\"schema_version\"").unwrap() < text.find("\"audit_id\"").unwrap());
    assert!(text.find("\"database\"").unwrap() < text.find("\"objects\"").unwrap());
    let expected_checksum = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(&canonical));
    assert_eq!(checksum(&audit).expect("checksum"), expected_checksum);

    let failed = failed_audit();
    let failed_text = String::from_utf8(canonical_bytes(&failed).expect("failed canonical")).expect("utf8");
    assert!(failed_text.contains("\"failure_stage\":\"provider\""));
    assert!(failed_text.contains("\"error\":\"restore attempt failed\""));

    // BACKUP-RESTORE-AUDIT-004: reject short key.
    let short_key = vec![9u8; 31];
    assert!(is_signature_error(
        sign_audit(&audit, &short_key).expect_err("short signing key")
    ));
    assert!(is_signature_error(
        verify_audit_signature(&audit, &"0".repeat(64), &short_key).expect_err("short verify key")
    ));

    let active = key(1);
    let previous = key(2);
    let signature = sign_audit(&audit, &active).expect("signed");
    assert_eq!(signature.len(), 64);
    verify_audit_signature(&audit, &signature, &active).expect("valid signature");
    verify_audit_signature(&audit, &format!("  {signature}  "), &active).expect("trimmed signature");
    assert!(is_signature_error(
        verify_audit_signature(&audit, "", &active).expect_err("blank signature")
    ));
    assert!(is_signature_error(
        verify_audit_signature(&audit, "zz", &active).expect_err("malformed signature")
    ));
    assert!(is_signature_error(
        verify_audit_signature(&audit, &"0".repeat(64), &active).expect_err("mismatched signature")
    ));
    assert!(is_signature_error(
        verify_audit_signature(&audit, &signature, &previous).expect_err("wrong key")
    ));
    let mut tampered = audit.clone();
    tampered.error = Some("injected".to_owned());
    tampered.outcome = "failed".to_owned();
    tampered.failure_stage = Some("verification".to_owned());
    assert!(is_signature_error(
        verify_audit_signature(&tampered, &signature, &active).expect_err("tampered evidence")
    ));

    // BACKUP-RESTORE-AUDIT-005: rotate active key without losing previous evidence.
    let previous_signature = sign_audit(&audit, &previous).expect("signed by previous");
    let ring = new_audit_signing_keyring(active.clone(), vec![previous.clone()]).expect("keyring");
    assert_eq!(ring.key_count(), 2);
    ring.verify(&audit, &previous_signature).expect("previous key verifies");
    ring.verify(&audit, &signature).expect("active key verifies");
    assert!(is_signature_error(
        ring.verify(&audit, &"0".repeat(64))
            .expect_err("unknown signature rejected")
    ));
    let single = new_audit_signing_keyring(active.clone(), Vec::new()).expect("single keyring");
    assert_eq!(single.key_count(), 1);
    assert!(is_signature_error(
        single
            .verify(&audit, &previous_signature)
            .expect_err("previous key not in single ring")
    ));

    // BACKUP-RESTORE-AUDIT-006: deny duplicated keys and weak keys.
    assert!(is_keyring_error(
        new_audit_signing_keyring(active.clone(), vec![active.clone()]).expect_err("duplicate active key")
    ));
    assert!(is_keyring_error(
        new_audit_signing_keyring(vec![3u8; 31], Vec::new()).expect_err("weak active key")
    ));
    assert!(is_keyring_error(
        new_audit_signing_keyring(active.clone(), vec![vec![4u8; 31]]).expect_err("weak previous key")
    ));
    assert!(is_keyring_error(
        new_audit_signing_keyring(active.clone(), vec![previous.clone(), previous.clone()])
            .expect_err("duplicate previous keys")
    ));
}

#[test]
fn restore_audit_file_sink_roundtrip_and_exclusivity_fixtures() -> laravel::Result<()> {
    let audit = verified_audit();
    let signing_key = key(5);
    let signature = sign_audit(&audit, &signing_key).expect("signature");

    let base = temp_dir("restore-audit-files");
    let root = base.join("nested/audit");
    let root_string = root.to_string_lossy().to_string();
    assert!(matches!(
        FileAuditSink::new("  ").expect_err("blank root"),
        RestoreAuditError::AuditSink(_)
    ));
    assert!(matches!(
        FileAuditSink::new(".").expect_err("dot root"),
        RestoreAuditError::AuditSink(_)
    ));
    let marker = base.join("not-a-directory");
    fs::write(&marker, b"file").expect("seed marker");
    assert!(matches!(
        FileAuditSink::new(&marker.to_string_lossy()).expect_err("file root"),
        RestoreAuditError::AuditSink(_)
    ));

    let sink = FileAuditSink::new(&root_string).expect("file sink");
    let receipt = sink.append(&audit).expect("unsigned append");
    assert_eq!(receipt.audit_id, audit.audit_id);
    assert_eq!(receipt.manifest_id, audit.manifest_id);
    assert_eq!(receipt.signature, "");
    assert_eq!(receipt.signature_path, "");
    assert_eq!(receipt.checksum, checksum(&audit).expect("checksum"));
    assert!(receipt.audit_path.ends_with(".json"));
    assert!(receipt.checksum_path.ends_with(".sha256"));
    let canonical = canonical_bytes(&audit).expect("canonical");
    assert_eq!(
        fs::read(&receipt.audit_path).expect("audit file"),
        [canonical.as_slice(), b"\n"].concat()
    );
    assert_eq!(
        fs::read_to_string(&receipt.checksum_path)
            .expect("checksum file")
            .trim(),
        receipt.checksum
    );
    let (read_audit, read_checksum) =
        read_file_audit(&receipt.audit_path, &receipt.checksum_path).expect("read unsigned audit");
    assert_eq!(read_audit, audit);
    assert_eq!(read_checksum, receipt.checksum);
    assert_eq!(
        fs::read_dir(&root).expect("dir").count(),
        2,
        "unsigned append writes only json and checksum files"
    );

    // Signed append on a second audit with a distinct id.
    let mut signed_audit = failed_audit();
    signed_audit.audit_id = laravel::str::uuid7().to_string();
    let signed_signature = sign_audit(&signed_audit, &signing_key).expect("sign second audit");
    assert!(is_signature_error(
        sink.append_signed(&signed_audit, &"0".repeat(64), &signing_key)
            .expect_err("invalid signature rejected before writing")
    ));
    let signed_receipt = sink
        .append_signed(&signed_audit, &format!("  {signed_signature}\n"), &signing_key)
        .expect("signed append");
    assert_eq!(signed_receipt.signature, signed_signature);
    assert!(signed_receipt.signature_path.ends_with(".sig"));
    assert_eq!(
        fs::read_to_string(&signed_receipt.signature_path)
            .expect("sig file")
            .trim(),
        signed_signature
    );
    let (read_signed, read_signature) = read_signed_file_audit(
        &signed_receipt.audit_path,
        &signed_receipt.checksum_path,
        &signed_receipt.signature_path,
        &signing_key,
    )
    .expect("read signed audit");
    assert_eq!(read_signed, signed_audit);
    assert_eq!(read_signature, signed_signature);
    assert!(is_signature_error(
        read_signed_file_audit(
            &signed_receipt.audit_path,
            &signed_receipt.checksum_path,
            &signed_receipt.signature_path,
            &key(6),
        )
        .expect_err("wrong key rejected")
    ));

    // Tampered checksum/audit/signature sidecars are rejected.
    let tampered_checksum_path = base.join("tampered.sha256");
    fs::write(&tampered_checksum_path, format!("{}\n", "0".repeat(64))).expect("seed checksum");
    assert!(matches!(
        read_file_audit(&receipt.audit_path, &tampered_checksum_path.to_string_lossy()).expect_err("checksum mismatch"),
        RestoreAuditError::AuditSink(_)
    ));
    let malformed_checksum_path = base.join("malformed.sha256");
    fs::write(&malformed_checksum_path, "not-hex\n").expect("seed malformed");
    assert!(matches!(
        read_file_audit(&receipt.audit_path, &malformed_checksum_path.to_string_lossy())
            .expect_err("malformed checksum"),
        RestoreAuditError::AuditSink(_)
    ));
    let malformed_signature_path = base.join("malformed.sig");
    fs::write(&malformed_signature_path, "short\n").expect("seed malformed sig");
    assert!(matches!(
        read_signed_file_audit(
            &signed_receipt.audit_path,
            &signed_receipt.checksum_path,
            &malformed_signature_path.to_string_lossy(),
            &signing_key,
        )
        .expect_err("malformed signature sidecar"),
        RestoreAuditError::AuditSink(_)
    ));
    let trailing_audit_path = base.join("trailing.json");
    fs::write(
        &trailing_audit_path,
        format!(
            "{}\n{}\n",
            String::from_utf8(canonical.clone()).expect("utf8"),
            String::from_utf8(canonical_bytes(&failed_audit()).expect("canonical")).expect("utf8")
        ),
    )
    .expect("seed trailing");
    assert!(matches!(
        read_file_audit(&trailing_audit_path.to_string_lossy(), &receipt.checksum_path,)
            .expect_err("trailing JSON rejected"),
        RestoreAuditError::AuditSink(_)
    ));
    let unknown_field_audit_path = base.join("unknown.json");
    let mut value: serde_json::Value = serde_json::from_slice(&canonical).expect("value");
    value["unexpected"] = serde_json::Value::Bool(true);
    fs::write(
        &unknown_field_audit_path,
        serde_json::to_string(&value).expect("serialize"),
    )
    .expect("seed unknown");
    assert!(matches!(
        read_file_audit(&unknown_field_audit_path.to_string_lossy(), &receipt.checksum_path,)
            .expect_err("unknown field rejected"),
        RestoreAuditError::AuditSink(_)
    ));

    // BACKUP-RESTORE-AUDIT-007: never overwrite existing evidence.
    let original_json = fs::read_to_string(&receipt.audit_path).expect("original json");
    let original_checksum = fs::read_to_string(&receipt.checksum_path).expect("original checksum");
    let error = sink.append(&audit).expect_err("duplicate unsigned append rejected");
    assert!(matches!(error, RestoreAuditError::AuditAlreadyExist(_)));
    assert_eq!(
        fs::read_to_string(&receipt.audit_path).expect("json unchanged"),
        original_json
    );
    assert_eq!(
        fs::read_to_string(&receipt.checksum_path).expect("checksum unchanged"),
        original_checksum
    );
    let signed_duplicate = sink
        .append_signed(&audit, &signature, &signing_key)
        .expect_err("duplicate signed append rejected");
    assert!(matches!(signed_duplicate, RestoreAuditError::AuditAlreadyExist(_)));
    assert_eq!(
        fs::read_to_string(&receipt.audit_path).expect("json unchanged"),
        original_json
    );
    assert!(!root.join(format!("{}.sig", audit.audit_id)).exists());

    // Partial rollback removes only files created by this attempt.
    let mut partial_audit = failed_audit();
    partial_audit.audit_id = laravel::str::uuid7().to_string();
    let existing_checksum = root.join(format!("{}.sha256", partial_audit.audit_id));
    fs::write(&existing_checksum, "preexisting checksum").expect("seed checksum collision");
    let error = sink.append(&partial_audit).expect_err("checksum collision");
    assert!(matches!(error, RestoreAuditError::AuditAlreadyExist(_)));
    assert!(!root.join(format!("{}.json", partial_audit.audit_id)).exists());
    assert_eq!(
        fs::read_to_string(&existing_checksum).expect("preexisting preserved"),
        "preexisting checksum"
    );
    let mut partial_signed = failed_audit();
    partial_signed.audit_id = laravel::str::uuid7().to_string();
    let sig_existing = root.join(format!("{}.sig", partial_signed.audit_id));
    fs::write(&sig_existing, "preexisting signature").expect("seed signature collision");
    let sig = sign_audit(&partial_signed, &signing_key).expect("sign partial");
    let error = sink
        .append_signed(&partial_signed, &sig, &signing_key)
        .expect_err("signature collision");
    assert!(matches!(error, RestoreAuditError::AuditAlreadyExist(_)));
    assert!(!root.join(format!("{}.json", partial_signed.audit_id)).exists());
    assert!(!root.join(format!("{}.sha256", partial_signed.audit_id)).exists());
    assert_eq!(
        fs::read_to_string(&sig_existing).expect("preexisting signature preserved"),
        "preexisting signature"
    );

    // Concurrent appends of the same audit are exclusive.
    let mut concurrent_audit = failed_audit();
    concurrent_audit.audit_id = laravel::str::uuid7().to_string();
    let concurrent_sink = sink.clone();
    let results: Vec<Result<restore_audit::AuditReceipt, RestoreAuditError>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let sink = concurrent_sink.clone();
                let audit = concurrent_audit.clone();
                scope.spawn(move || sink.append(&audit))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("thread"))
            .collect()
    });
    let successes = results.iter().filter(|result| result.is_ok()).count();
    let already_exists = results
        .iter()
        .filter(|result| matches!(result, Err(RestoreAuditError::AuditAlreadyExist(_))))
        .count();
    assert_eq!(successes, 1);
    assert_eq!(already_exists, 3);

    let _ = fs::remove_dir_all(&base);
    Ok(())
}

#[laravel::test]
async fn restore_audit_production_policy_and_persistence(_app: Application) -> laravel::Result<()> {
    let valid_policy = AuditDurabilityPolicy {
        failure_domain: "ZONE_B".to_owned(),
        workload_failure_domain: "ZONE_A".to_owned(),
        retention_days: 1,
        immutable: true,
        encryption_at_rest: true,
    };
    valid_policy.validate_production().expect("valid policy");
    validate_production_audit_sink(&valid_policy).expect("valid policy alias");

    // BACKUP-RESTORE-AUDIT-009: reject shared failure domain.
    let shared = AuditDurabilityPolicy {
        failure_domain: "ZONE_A".to_owned(),
        workload_failure_domain: "zone_a".to_owned(),
        ..valid_policy.clone()
    };
    assert!(matches!(
        shared.validate_production().expect_err("shared failure domain"),
        RestoreAuditError::InvalidAuditDurability(_)
    ));
    for invalid in [
        AuditDurabilityPolicy {
            failure_domain: " ".to_owned(),
            ..valid_policy.clone()
        },
        AuditDurabilityPolicy {
            workload_failure_domain: String::new(),
            ..valid_policy.clone()
        },
        AuditDurabilityPolicy {
            retention_days: 0,
            ..valid_policy.clone()
        },
        AuditDurabilityPolicy {
            immutable: false,
            ..valid_policy.clone()
        },
        AuditDurabilityPolicy {
            encryption_at_rest: false,
            ..valid_policy.clone()
        },
    ] {
        assert!(matches!(
            invalid.validate_production().expect_err("invalid policy"),
            RestoreAuditError::InvalidAuditDurability(_)
        ));
    }

    let base = temp_dir("restore-audit-production");
    let sink = FileAuditSink::new(&base.join("audit").to_string_lossy()).expect("sink");
    let audit = verified_audit();
    let signing_key = key(11);
    let signature = sign_audit(&audit, &signing_key).expect("signature");

    let invalid_policy = AuditDurabilityPolicy {
        failure_domain: "ZONE_A".to_owned(),
        workload_failure_domain: "zone_a".to_owned(),
        ..valid_policy.clone()
    };
    let error = persist_production_signed_restore_audit(
        &invalid_policy,
        &ProductionAuditSink::File(sink.clone()),
        &audit,
        &signature,
        &signing_key,
    )
    .await
    .expect_err("invalid policy must block persistence");
    assert!(matches!(error, RestoreAuditError::InvalidAuditDurability(_)));
    assert_eq!(fs::read_dir(base.join("audit")).expect("dir").count(), 0);

    let receipt = persist_production_signed_restore_audit(
        &valid_policy,
        &ProductionAuditSink::File(sink),
        &audit,
        &signature,
        &signing_key,
    )
    .await
    .expect("persisted production audit");
    assert_eq!(receipt.signature, signature);
    let (read_audit, read_signature) = read_signed_file_audit(
        &receipt.audit_path,
        &receipt.checksum_path,
        &receipt.signature_path,
        &signing_key,
    )
    .expect("read persisted audit");
    assert_eq!(read_audit, audit);
    assert_eq!(read_signature, signature);
    let _ = fs::remove_dir_all(&base);
    Ok(())
}

#[laravel::test]
async fn restore_audit_postgres_sink_roundtrip_and_tamper_checks(_app: Application) -> laravel::Result<()> {
    let plan = sample_plan();
    let audit = verified_audit();
    let active_key = key(21);
    let previous_key = key(22);
    let previous_ring =
        new_audit_signing_keyring(active_key.clone(), vec![previous_key.clone()]).expect("previous ring");
    let previous_signature = sign_audit(&audit, &previous_key).expect("previous signature");
    let receipt = append_postgres_signed(&audit, &previous_signature, &previous_key)
        .await
        .expect("append signed");
    assert_eq!(receipt.signature, previous_signature);
    assert_eq!(receipt.audit_id, audit.audit_id);
    assert_eq!(receipt.manifest_id, audit.manifest_id);
    assert_eq!(receipt.audit_path, "");
    assert_eq!(receipt.checksum_path, "");
    assert_eq!(receipt.signature_path, "");
    assert_eq!(receipt.checksum, checksum(&audit).expect("checksum"));

    let duplicate = append_postgres_signed(&audit, &previous_signature, &previous_key)
        .await
        .expect_err("duplicate audit rejected");
    assert!(matches!(duplicate, RestoreAuditError::AuditAlreadyExist(_)));

    let (read_audit, read_signature) = read_postgres_signed_with_keyring(&audit.audit_id, &previous_ring)
        .await
        .expect("read with rotated ring");
    assert_eq!(read_audit, audit);
    assert_eq!(read_signature, previous_signature);
    let (single_audit, single_signature) = read_postgres_signed(&audit.audit_id, &previous_key)
        .await
        .expect("read single key");
    assert_eq!(single_audit, audit);
    assert_eq!(single_signature, previous_signature);
    let error = read_postgres_signed(&audit.audit_id, &active_key)
        .await
        .expect_err("wrong key rejected");
    assert!(is_signature_error(error));
    let error = read_postgres_signed("not-a-uuid", &active_key)
        .await
        .expect_err("invalid uuid rejected");
    assert!(is_invalid_audit(error));
    let missing = laravel::str::uuid7().to_string();
    let error = read_postgres_signed(&missing, &active_key)
        .await
        .expect_err("missing audit rejected");
    assert!(matches!(error, RestoreAuditError::AuditNotFound(_)));

    // Duplicate key insert with different payload still rejects via conflict and keeps original.
    let duplicate_other = append_postgres_signed(&audit, &sign_audit(&audit, &active_key).expect("sign"), &active_key)
        .await
        .expect_err("conflict rejected");
    assert!(matches!(duplicate_other, RestoreAuditError::AuditAlreadyExist(_)));
    let (re_read, _) = read_postgres_signed_with_keyring(&audit.audit_id, &previous_ring)
        .await
        .expect("original preserved");
    assert_eq!(re_read, audit);

    // Failed outcome audit persists and reads back.
    let failed = failed_audit();
    let failed_signature = sign_audit(&failed, &active_key).expect("sign failed");
    let failed_receipt = append_postgres_signed(&failed, &failed_signature, &active_key)
        .await
        .expect("append failed audit");
    assert_eq!(failed_receipt.signature, failed_signature);
    let (read_failed, _) = read_postgres_signed(&failed.audit_id, &active_key)
        .await
        .expect("read failed audit");
    assert_eq!(read_failed, failed);

    // BACKUP-RESTORE-AUDIT-008: payload substitution with matching checksum is rejected.
    let mut substituted = verified_audit();
    let substituted_id = laravel::str::uuid7().to_string();
    substituted.audit_id = substituted_id.clone();
    let substituted_signature = sign_audit(&substituted, &active_key).expect("sign substituted");
    let substituted_canonical = canonical_bytes(&substituted).expect("canonical");
    let substituted_checksum = checksum(&substituted).expect("checksum");
    let substituted_payload = String::from_utf8(substituted_canonical.clone()).expect("utf8");
    let requested_id = Uuid::parse_str(&substituted_id).expect("uuid");
    let row_id = laravel::str::uuid7();
    let manifest_id = Uuid::parse_str(&substituted.manifest_id).expect("manifest uuid");
    let outcome = "verified";
    let completed_at = substituted.completed_at;
    let payload = substituted_payload;
    let checksum_value = substituted_checksum;
    let signature_value = substituted_signature;
    db::query!(
        "INSERT INTO restore_audit_records
         (audit_id, manifest_id, outcome, payload, checksum, signature, completed_at, persisted_at)
         VALUES ({row_id}, {manifest_id}, {outcome}, {payload}::jsonb, {checksum_value}, {signature_value},
                 {completed_at}, now())"
    )
    .insert()
    .await?;
    let error = read_postgres_signed_with_keyring(&row_id.to_string(), &previous_ring)
        .await
        .expect_err("payload id mismatch rejected");
    assert!(matches!(error, RestoreAuditError::AuditSink(_)));
    let _ = requested_id;

    // Checksum mismatch in stored row is rejected.
    let mut checksum_audit = verified_audit();
    checksum_audit.audit_id = laravel::str::uuid7().to_string();
    let checksum_audit_signature = sign_audit(&checksum_audit, &active_key).expect("sign");
    let checksum_audit_payload = String::from_utf8(canonical_bytes(&checksum_audit).expect("canonical")).expect("utf8");
    let bad_checksum = "0".repeat(64);
    let row_id = Uuid::parse_str(&checksum_audit.audit_id).expect("audit uuid");
    let manifest_id = Uuid::parse_str(&checksum_audit.manifest_id).expect("manifest uuid");
    let completed_at = checksum_audit.completed_at;
    let payload = checksum_audit_payload;
    let signature_value = checksum_audit_signature;
    db::query!(
        "INSERT INTO restore_audit_records
         (audit_id, manifest_id, outcome, payload, checksum, signature, completed_at, persisted_at)
         VALUES ({row_id}, {manifest_id}, {outcome}, {payload}::jsonb, {bad_checksum}, {signature_value},
                 {completed_at}, now())"
    )
    .insert()
    .await?;
    let error = read_postgres_signed_with_keyring(&row_id.to_string(), &previous_ring)
        .await
        .expect_err("checksum mismatch rejected");
    assert!(matches!(error, RestoreAuditError::AuditSink(_)));

    // Signature from an unknown key is rejected with signature error.
    let mut signature_audit = verified_audit();
    signature_audit.audit_id = laravel::str::uuid7().to_string();
    let wrong_key_signature = sign_audit(&signature_audit, &key(23)).expect("sign unknown key");
    let signature_audit_payload =
        String::from_utf8(canonical_bytes(&signature_audit).expect("canonical")).expect("utf8");
    let signature_audit_checksum = checksum(&signature_audit).expect("checksum");
    let row_id = Uuid::parse_str(&signature_audit.audit_id).expect("audit uuid");
    let manifest_id = Uuid::parse_str(&signature_audit.manifest_id).expect("manifest uuid");
    let completed_at = signature_audit.completed_at;
    let payload = signature_audit_payload;
    let checksum_value = signature_audit_checksum;
    let signature_value = wrong_key_signature;
    db::query!(
        "INSERT INTO restore_audit_records
         (audit_id, manifest_id, outcome, payload, checksum, signature, completed_at, persisted_at)
         VALUES ({row_id}, {manifest_id}, {outcome}, {payload}::jsonb, {checksum_value}, {signature_value},
                 {completed_at}, now())"
    )
    .insert()
    .await?;
    let error = read_postgres_signed_with_keyring(&row_id.to_string(), &previous_ring)
        .await
        .expect_err("unknown signature key rejected");
    assert!(is_signature_error(error));

    // Malformed stored signature and corrupt payload are sink errors.
    let mut malformed_audit = verified_audit();
    malformed_audit.audit_id = laravel::str::uuid7().to_string();
    let malformed_payload = String::from_utf8(canonical_bytes(&malformed_audit).expect("canonical")).expect("utf8");
    let malformed_checksum = checksum(&malformed_audit).expect("checksum");
    let malformed_signature = "zz".to_owned();
    let row_id = Uuid::parse_str(&malformed_audit.audit_id).expect("audit uuid");
    let manifest_id = Uuid::parse_str(&malformed_audit.manifest_id).expect("manifest uuid");
    let completed_at = malformed_audit.completed_at;
    let payload = malformed_payload;
    let checksum_value = malformed_checksum;
    let signature_value = malformed_signature;
    db::query!(
        "INSERT INTO restore_audit_records
         (audit_id, manifest_id, outcome, payload, checksum, signature, completed_at, persisted_at)
         VALUES ({row_id}, {manifest_id}, {outcome}, {payload}::jsonb, {checksum_value}, {signature_value},
                 {completed_at}, now())"
    )
    .insert()
    .await?;
    let error = read_postgres_signed_with_keyring(&row_id.to_string(), &previous_ring)
        .await
        .expect_err("malformed stored signature rejected");
    assert!(matches!(error, RestoreAuditError::AuditSink(_)));

    let corrupt_row_id = laravel::str::uuid7();
    let corrupt_canonical = canonical_bytes(&verified_audit()).expect("canonical");
    let mut corrupt_value: serde_json::Value = serde_json::from_slice(&corrupt_canonical).expect("value");
    corrupt_value["unexpected"] = serde_json::Value::Bool(true);
    let corrupt_checksum = "0".repeat(64);
    let corrupt_signature = "0".repeat(64);
    let corrupt_payload = serde_json::to_string(&corrupt_value).expect("serialize corrupt");
    let manifest_id = Uuid::parse_str(&plan.manifest_id).expect("manifest uuid");
    let completed_at = ts("2030-01-01T01:00:00Z");
    let payload = corrupt_payload;
    let checksum_value = corrupt_checksum;
    let signature_value = corrupt_signature;
    db::query!(
        "INSERT INTO restore_audit_records
         (audit_id, manifest_id, outcome, payload, checksum, signature, completed_at, persisted_at)
         VALUES ({corrupt_row_id}, {manifest_id}, {outcome}, {payload}::jsonb, {checksum_value}, {signature_value},
                 {completed_at}, now())"
    )
    .insert()
    .await?;
    let error = read_postgres_signed_with_keyring(&corrupt_row_id.to_string(), &previous_ring)
        .await
        .expect_err("corrupt stored payload rejected");
    assert!(matches!(error, RestoreAuditError::AuditSink(_)));

    // Production persistence through Postgres sink.
    let policy = AuditDurabilityPolicy {
        failure_domain: "ZONE_B".to_owned(),
        workload_failure_domain: "ZONE_A".to_owned(),
        retention_days: 30,
        immutable: true,
        encryption_at_rest: true,
    };
    let mut production_audit = verified_audit();
    production_audit.audit_id = laravel::str::uuid7().to_string();
    let production_signature = sign_audit(&production_audit, &active_key).expect("sign production");
    let production_receipt = persist_production_signed_restore_audit(
        &policy,
        &ProductionAuditSink::Postgres,
        &production_audit,
        &production_signature,
        &active_key,
    )
    .await
    .expect("persist production audit in postgres");
    assert_eq!(production_receipt.signature, production_signature);
    let (read_production, _) = read_postgres_signed(&production_audit.audit_id, &active_key)
        .await
        .expect("read production audit");
    assert_eq!(read_production, production_audit);

    Ok(())
}

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use app::services::backup_manifest::{
    self, BackupManifest, BackupManifestError, Consistency, DatabaseSnapshot, ManifestSource, ObjectDigest,
    ObjectSnapshot, RecoveryObjectives, RetentionPolicy, canonical_bytes, capture_signed, capture_signed_production,
    decode_signing_key, decode_signing_keyring, load_keyring_from_env_reader, manifest_checksum, parse_single_manifest,
    read_manifest_file, sign_canonical, sign_manifest, strip_secret_file_trailing, validate_at, validate_manifest,
    validate_production, verify_manifest_files_with_env, verify_manifest_text, verify_signature, verify_signed,
    verify_signed_production_at, write_new_file, write_signed_manifest,
};
use laravel::time::Timestamp;
use serde_json::Value;

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn valid_manifest() -> BackupManifest {
    BackupManifest {
        schema_version: 1,
        manifest_id: "01900000-0000-7000-8000-000000000099".to_owned(),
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
            sha256: "a".repeat(64),
            size_bytes: 4096,
        },
        objects: ObjectSnapshot {
            provider: "s3".to_owned(),
            bucket: "backups".to_owned(),
            inventory_key: "inventory.json".to_owned(),
            versioned: true,
            encryption: "AES256".to_owned(),
            objects: vec![
                ObjectDigest {
                    key: "uploads/a.png".to_owned(),
                    version_id: Some("v1".to_owned()),
                    sha256: "b".repeat(64),
                    size_bytes: 123,
                },
                ObjectDigest {
                    key: "uploads/a.png".to_owned(),
                    version_id: Some("v2".to_owned()),
                    sha256: "c".repeat(64),
                    size_bytes: 124,
                },
            ],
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

fn key(byte: u8) -> Vec<u8> {
    vec![byte; 32]
}

fn is_invalid(error: BackupManifestError) -> bool {
    matches!(error, BackupManifestError::InvalidManifest(_))
}

fn is_key_config(error: BackupManifestError) -> bool {
    matches!(error, BackupManifestError::SigningKeyConfig(_))
}

#[test]
fn manifest_validation_and_fixture_boundaries() {
    let manifest = valid_manifest();
    validate_manifest(&manifest).expect("valid manifest");
    validate_production(&manifest).expect("valid production manifest");
    validate_at(&manifest, ts("2030-01-01T00:00:00Z")).expect("BACKUP-ARTIFACT-INTEGRITY-001 first instant");
    validate_at(&manifest, ts("2030-01-01T23:59:59Z")).expect("before expiry");
    // BACKUP-ARTIFACT-INTEGRITY-002: expiry is exclusive.
    assert!(is_invalid(
        validate_at(&manifest, ts("2030-01-02T00:00:00Z")).expect_err("expired manifest must fail")
    ));
    assert!(is_invalid(
        validate_at(&manifest, ts("2029-12-31T23:59:59Z")).expect_err("future manifest must fail")
    ));

    // BACKUP-ARTIFACT-INTEGRITY-004: reject non-production environments.
    let mut non_production = manifest.clone();
    non_production.source.environment = " Test ".to_owned();
    assert!(is_invalid(
        validate_production(&non_production).expect_err("test env rejected")
    ));
    non_production.source.environment = "development".to_owned();
    assert!(is_invalid(
        validate_production(&non_production).expect_err("development env rejected")
    ));
    let mut missing_wal = manifest.clone();
    missing_wal.database.wal_start_lsn = Some("  ".to_owned());
    assert!(is_invalid(
        validate_production(&missing_wal).expect_err("wal start required")
    ));
    let mut missing_encryption = manifest.clone();
    missing_encryption.objects.encryption = String::new();
    assert!(is_invalid(
        validate_production(&missing_encryption).expect_err("encryption required")
    ));

    // BACKUP-ARTIFACT-INTEGRITY-003: duplicate object identity after trimming.
    let mut duplicates = manifest.clone();
    duplicates.objects.objects.push(ObjectDigest {
        key: " uploads/a.png ".to_owned(),
        version_id: Some(" v1 ".to_owned()),
        sha256: "d".repeat(64),
        size_bytes: 1,
    });
    let error = validate_manifest(&duplicates).expect_err("duplicate identity rejected");
    assert!(is_invalid(error));
    let mut empty_versions_duplicate = manifest.clone();
    empty_versions_duplicate.objects.objects = vec![
        ObjectDigest {
            key: "same".to_owned(),
            version_id: None,
            sha256: "b".repeat(64),
            size_bytes: 1,
        },
        ObjectDigest {
            key: " same ".to_owned(),
            version_id: Some("  ".to_owned()),
            sha256: "c".repeat(64),
            size_bytes: 1,
        },
    ];
    assert!(is_invalid(
        validate_manifest(&empty_versions_duplicate).expect_err("blank version identity duplicates None")
    ));

    let mut invalid_cases: Vec<BackupManifest> = Vec::new();
    let mut case = manifest.clone();
    case.schema_version = 2;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.manifest_id = "not-a-uuid".to_owned();
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.created_at = ts("1970-01-01T00:00:00Z");
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.consistency.captured_at = ts("2030-01-01T00:00:01Z");
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.source.deployment = " ".to_owned();
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.database.sha256 = "xyz".to_owned();
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.database.size_bytes = -1;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.objects.versioned = false;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.objects.objects[0].key = " ".to_owned();
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.objects.objects[0].sha256 = "A".repeat(64);
    validate_manifest(&case).expect("uppercase hex is accepted");
    case.objects.objects[0].size_bytes = -5;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.consistency.object_inventory_etag = String::new();
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.retention.retain_days = 0;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.retention.immutable = false;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.retention.encryption_at_rest = false;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.recovery.rpo_seconds = 0;
    invalid_cases.push(case);
    let mut case = manifest.clone();
    case.recovery.rpo_seconds = 10;
    case.recovery.rto_seconds = 5;
    invalid_cases.push(case);
    for (index, case) in invalid_cases.iter().enumerate() {
        let error = validate_manifest(case).expect_err(&format!("case {index} should fail"));
        assert!(is_invalid(error));
    }
    let mut zero_clock = manifest.clone();
    zero_clock.created_at = ts("1970-01-01T00:00:00Z");
    assert!(is_invalid(
        validate_at(&zero_clock, ts("2030-01-01T00:00:00Z")).expect_err("zero created_at invalid")
    ));
    assert!(is_invalid(
        validate_at(&manifest, ts("1970-01-01T00:00:00Z")).expect_err("zero clock invalid")
    ));
    let mut env_upper = manifest.clone();
    env_upper.source.environment = " TEST ".to_owned();
    assert!(is_invalid(
        validate_production(&env_upper).expect_err("case-insensitive env")
    ));
}

#[test]
fn manifest_signature_keys_and_rotation() {
    let manifest = valid_manifest();
    // BACKUP-ARTIFACT-INTEGRITY-005: insufficient key length.
    let short_key = vec![1u8; 31];
    let error = sign_manifest(&manifest, &short_key).expect_err("short key rejected");
    assert!(is_invalid(error));
    let canonical = canonical_bytes(&manifest).expect("canonical");
    assert!(is_invalid(
        sign_canonical(&canonical, &short_key).expect_err("short canonical key rejected")
    ));
    assert!(is_invalid(
        capture_signed(&manifest, &short_key).expect_err("short capture key rejected")
    ));

    let active = key(1);
    let previous = key(2);
    let signature_by_previous = sign_manifest(&manifest, &previous).expect("sign with previous");
    // BACKUP-ARTIFACT-INTEGRITY-006: retained key during rotation.
    verify_signature(&[active.clone(), previous.clone()], &canonical, &signature_by_previous)
        .expect("previous key still verifies");
    assert!(is_invalid(
        verify_signature(std::slice::from_ref(&active), &canonical, &signature_by_previous)
            .expect_err("active only rejects")
    ));
    assert!(is_invalid(
        verify_signature(std::slice::from_ref(&active), &canonical, "  ").expect_err("empty signature rejected")
    ));
    assert!(is_invalid(
        verify_signature(std::slice::from_ref(&active), &canonical, "zz").expect_err("malformed signature rejected")
    ));
    assert!(is_invalid(
        verify_signature(&[], &canonical, &signature_by_previous).expect_err("empty ring rejected")
    ));

    let signed = capture_signed_production(&manifest, &active).expect("signed production manifest");
    assert_eq!(signed.checksum, manifest_checksum(&manifest).expect("checksum"));
    verify_signed(&signed, std::slice::from_ref(&active)).expect("signed verification");
    verify_signed_production_at(&signed, std::slice::from_ref(&active), ts("2030-01-01T12:00:00Z"))
        .expect("timed signed verification");
    assert!(is_invalid(
        verify_signed_production_at(&signed, std::slice::from_ref(&active), ts("2030-01-02T00:00:00Z"))
            .expect_err("expired signed manifest")
    ));

    let mut wrong_canonical = signed.clone();
    wrong_canonical.canonical.extend_from_slice(b" ");
    let error = verify_signed(&wrong_canonical, std::slice::from_ref(&active)).expect_err("canonical mismatch");
    assert!(is_invalid(error.clone()));
    assert!(error.to_string().contains("canonical bytes mismatch"));
    let mut wrong_checksum = signed.clone();
    wrong_checksum.checksum = "0".repeat(64);
    assert!(is_invalid(
        verify_signed(&wrong_checksum, std::slice::from_ref(&active)).expect_err("checksum mismatch")
    ));
    let mut wrong_signature = signed.clone();
    wrong_signature.signature = "0".repeat(64);
    assert!(is_invalid(
        verify_signed(&wrong_signature, std::slice::from_ref(&active)).expect_err("signature mismatch")
    ));

    let mut non_production = manifest.clone();
    non_production.source.environment = "test".to_owned();
    assert!(is_invalid(
        capture_signed_production(&non_production, &active).expect_err("production capture validates env")
    ));
    assert!(is_invalid(
        verify_signed(
            &backup_manifest::SignedManifest {
                manifest: non_production.clone(),
                canonical: canonical_bytes(&non_production).expect("canonical"),
                checksum: manifest_checksum(&non_production).expect("checksum"),
                signature: sign_manifest(&non_production, &active).expect("signature"),
            },
            &[active]
        )
        .expect_err("verify requires production validation")
    ));
}

#[test]
fn manifest_canonical_json_checksum_and_rfc4231_hmac_vector() {
    let mut manifest = valid_manifest();
    manifest.source.region = Some("   ".to_owned());
    manifest.database.wal_stop_lsn = Some(String::new());
    manifest.objects.objects = vec![ObjectDigest {
        key: "uploads/only.bin".to_owned(),
        version_id: Some(String::new()),
        sha256: "e".repeat(64),
        size_bytes: 9,
    }];
    let canonical = canonical_bytes(&manifest).expect("canonical bytes");
    let text = String::from_utf8(canonical.clone()).expect("utf8 canonical");
    assert!(!text.contains('\n'));
    assert!(!text.contains("\"region\""));
    assert!(!text.contains("\"wal_stop_lsn\""));
    assert!(!text.contains("\"version_id\""));
    let order = [
        "\"schema_version\"",
        "\"manifest_id\"",
        "\"created_at\"",
        "\"source\"",
        "\"database\"",
        "\"objects\"",
        "\"consistency\"",
        "\"retention\"",
        "\"recovery\"",
    ];
    let mut last = 0usize;
    for token in order {
        let index = text.find(token).unwrap_or_else(|| panic!("missing {token}"));
        assert!(index >= last, "field order broken at {token}");
        last = index;
    }
    let expected_checksum = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(&canonical));
    assert_eq!(manifest_checksum(&manifest).expect("checksum"), expected_checksum);

    let mut normalized = manifest.clone();
    normalized.source.region = None;
    normalized.database.wal_stop_lsn = None;
    normalized.objects.objects[0].version_id = None;
    let parsed = parse_single_manifest(&text).expect("parse single manifest");
    assert_eq!(parsed, normalized);
    let mut unknown: Value = serde_json::from_str(&text).expect("value");
    unknown["unexpected"] = Value::Bool(true);
    let error = parse_single_manifest(&unknown.to_string()).expect_err("unknown field rejected");
    assert!(is_invalid(error));
    let error = parse_single_manifest(&format!("{text}\n{text}")).expect_err("two values rejected");
    assert!(error.to_string().contains("multiple JSON values"));
    assert!(is_invalid(parse_single_manifest("  ").expect_err("empty rejected")));
    assert!(is_invalid(parse_single_manifest("{").expect_err("malformed rejected")));

    // RFC 4231 test case 6: HMAC-SHA256 with a key longer than the block size.
    let long_key = vec![0xaau8; 131];
    let message = b"Test Using Larger Than Block-Size Key - Hash Key First";
    assert_eq!(
        sign_canonical(message, &long_key).expect("long key hmac"),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
}

#[test]
fn signing_key_config_loading_decoding_and_rotation_fixture() {
    let raw_key = "0123456789abcdef0123456789abcdef";
    assert_eq!(decode_signing_key(raw_key).expect("raw 32 bytes"), raw_key.as_bytes());
    assert_eq!(
        decode_signing_key("hex:3031323334353637383961626364656630313233343536373839616263646566").expect("hex key"),
        raw_key.as_bytes()
    );
    assert_eq!(
        decode_signing_key("HEX:3031323334353637383961626364656630313233343536373839616263646566")
            .expect("upper hex prefix"),
        raw_key.as_bytes()
    );
    assert_eq!(
        decode_signing_key("base64:MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=").expect("base64 key"),
        raw_key.as_bytes()
    );
    assert!(is_key_config(decode_signing_key("").expect_err("empty key")));
    assert!(is_key_config(
        decode_signing_key("short-key").expect_err("short raw key")
    ));
    assert!(is_key_config(decode_signing_key("hex:zz").expect_err("bad hex key")));
    assert!(is_key_config(
        decode_signing_key("base64:not-valid-base64!").expect_err("bad base64 key")
    ));
    assert!(is_key_config(
        decode_signing_key("base64:AAAA").expect_err("short decoded base64 key")
    ));

    let active = format!("hex:{}", hex::encode(key(1)));
    let previous = format!("hex:{}", hex::encode(key(2)));
    let previous_list = format!("{previous}, base64:MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=");
    let deadline = "2030-01-01T00:00:00Z";
    let now_before = ts("2029-12-31T23:59:59Z");
    let ring = decode_signing_keyring(&active, Some(&previous_list), Some(deadline), Some(now_before))
        .expect("timed ring loads before deadline");
    assert_eq!(ring.active, key(1));
    assert_eq!(ring.previous, vec![key(2), raw_key.as_bytes().to_vec()]);
    assert_eq!(ring.verification_keys().len(), 3);

    // BACKUP-ARTIFACT-INTEGRITY-007: rotation deadline reached.
    let error = decode_signing_keyring(&active, Some(&previous), Some(deadline), Some(ts(deadline)))
        .expect_err("deadline at now rejected");
    assert!(is_key_config(error));
    assert!(is_key_config(
        decode_signing_keyring(
            &active,
            Some(&previous),
            Some(deadline),
            Some(ts("2030-01-01T00:00:01Z"))
        )
        .expect_err("past deadline rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(&active, Some(&previous), None, Some(now_before))
            .expect_err("previous keys require deadline")
    ));
    assert!(is_key_config(
        decode_signing_keyring(
            &active,
            Some(&previous),
            Some(deadline),
            Some(ts("1970-01-01T00:00:00Z"))
        )
        .expect_err("zero clock rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(&active, None, Some(deadline), Some(now_before))
            .expect_err("deadline without previous keys rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(&active, Some("   "), Some(deadline), Some(now_before))
            .expect_err("empty previous list rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(&active, Some(&format!("{previous},")), Some(deadline), Some(now_before))
            .expect_err("empty previous item rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(
            &active,
            Some(&format!("{previous},{previous}")),
            Some(deadline),
            Some(now_before)
        )
        .expect_err("duplicate previous key rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(&active, Some(&active), Some(deadline), Some(now_before))
            .expect_err("active duplicate rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(&active, Some("short"), Some(deadline), Some(now_before))
            .expect_err("short previous key rejected")
    ));
    assert!(is_key_config(
        decode_signing_keyring(&active, Some(&previous), Some("not-a-date"), Some(now_before))
            .expect_err("bad deadline rejected")
    ));
    let active_only = decode_signing_keyring(&active, None, None, Some(now_before)).expect("active only ring");
    assert_eq!(active_only.previous.len(), 0);
    let untimed = decode_signing_keyring(&active, Some(&previous), None, None).expect("untimed previous keys");
    assert_eq!(untimed.previous.len(), 1);

    let env = HashMap::from([
        ("APP_KEY".to_owned(), active.clone()),
        ("APP_PREV".to_owned(), previous.clone()),
        ("APP_UNTIL".to_owned(), deadline.to_owned()),
    ]);
    let lookup = |name: &str| env.get(name).cloned();
    let reader = |_path: &str| Err("unexpected".to_owned());
    let loaded = load_keyring_from_env_reader(
        "APP_KEY",
        Some("APP_PREV"),
        Some("APP_UNTIL"),
        Some(now_before),
        &lookup,
        &reader,
    )
    .expect("env ring loads");
    assert_eq!(loaded.active, key(1));
    assert_eq!(loaded.previous, vec![key(2)]);

    // APP_KEY_FILE takes precedence and never falls back to APP_KEY.
    let file_env = HashMap::from([
        ("APP_KEY".to_owned(), active.clone()),
        ("APP_KEY_FILE".to_owned(), "secret.key".to_owned()),
    ]);
    let file_lookup = |name: &str| file_env.get(name).cloned();
    let file_reader = |path: &str| {
        assert_eq!(path, "secret.key");
        Ok(format!("{raw_key}\r\n"))
    };
    let from_file = load_keyring_from_env_reader(
        "APP_KEY",
        Some("APP_PREV"),
        Some("APP_UNTIL"),
        None,
        &file_lookup,
        &file_reader,
    )
    .expect("file key loads");
    assert_eq!(from_file.active, raw_key.as_bytes());
    let bad_file_reader = |_path: &str| Err("permission denied".to_owned());
    assert!(is_key_config(
        load_keyring_from_env_reader("APP_KEY", None, None, None, &file_lookup, &bad_file_reader)
            .expect_err("file read failure must not fall back")
    ));
    let blank_file_reader = |_path: &str| Ok("\r\n".to_owned());
    assert!(is_key_config(
        load_keyring_from_env_reader("APP_KEY", None, None, None, &file_lookup, &blank_file_reader)
            .expect_err("blank file rejected")
    ));
    let blank_path_env = HashMap::from([
        ("APP_KEY".to_owned(), active.clone()),
        ("APP_KEY_FILE".to_owned(), "  ".to_owned()),
    ]);
    let blank_path_lookup = |name: &str| blank_path_env.get(name).cloned();
    assert!(is_key_config(
        load_keyring_from_env_reader("APP_KEY", None, None, None, &blank_path_lookup, &file_reader)
            .expect_err("blank file path rejected")
    ));
    let missing_lookup = |_name: &str| None;
    assert!(is_key_config(
        load_keyring_from_env_reader("APP_KEY", None, None, None, &missing_lookup, &file_reader)
            .expect_err("missing active key rejected")
    ));
    assert_eq!(strip_secret_file_trailing("abc\r\n"), "abc");
    assert_eq!(strip_secret_file_trailing("abc\n"), "abc");
    assert_eq!(strip_secret_file_trailing("abc\r"), "abc");
    assert_eq!(strip_secret_file_trailing("abc"), "abc");
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nuralink-{label}-{}", laravel::str::uuid7()));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn manifest_file_outputs_are_exclusive_and_verified() -> laravel::Result<()> {
    let manifest = valid_manifest();
    let signing_key = key(7);
    let dir = temp_dir("backup-manifest");
    let output = dir.join("nested/output/manifest.json");
    let signature = dir.join("nested/output/manifest.sig");
    let line = write_signed_manifest(
        &manifest,
        output.to_str().expect("output utf8"),
        signature.to_str().expect("signature utf8"),
        &signing_key,
    )
    .expect("manifest + sidecar written");
    assert!(line.starts_with("manifest_id=01900000-0000-7000-8000-000000000099 checksum="));
    assert!(line.contains(&format!("signature_file={}", signature.to_string_lossy())));
    let output_text = fs::read_to_string(&output).expect("read output");
    let signature_text = fs::read_to_string(&signature).expect("read signature");
    assert!(output_text.ends_with('\n'));
    let expected_canonical = canonical_bytes(&manifest).expect("canonical");
    assert_eq!(output_text.trim_end_matches('\n').as_bytes(), &expected_canonical[..]);
    assert!(signature_text.ends_with('\n'));
    assert_eq!(signature_text.trim().len(), 64);

    let now = ts("2030-01-01T00:00:00Z");
    let verified = verify_manifest_text(
        &output_text,
        &signature_text,
        std::slice::from_ref(&signing_key),
        true,
        now,
        None,
    )
    .expect("verified manifest");
    assert!(verified.ends_with("signature=verified"));
    let planned = verify_manifest_text(
        &output_text,
        &signature_text,
        std::slice::from_ref(&signing_key),
        true,
        now,
        Some("prod-dr"),
    )
    .expect("verified with restore plan");
    assert!(planned.contains("restore_plan=ready"));
    assert!(planned.contains("source_deployment=prod-primary"));
    assert!(planned.contains("target_deployment=prod-dr"));
    assert!(planned.contains("database_snapshot=snap-001"));
    assert!(planned.contains("object_count=2"));
    assert!(planned.contains("rpo_seconds=300"));
    assert!(planned.contains("rto_seconds=3600"));
    assert!(is_invalid(
        verify_manifest_text(
            &output_text,
            &signature_text,
            std::slice::from_ref(&signing_key),
            false,
            now,
            Some("prod-dr"),
        )
        .expect_err("target deployment requires production")
    ));
    assert!(is_invalid(
        verify_manifest_text(
            &output_text,
            &signature_text,
            std::slice::from_ref(&signing_key),
            true,
            now,
            Some(" prod-primary "),
        )
        .expect_err("target must differ from source")
    ));
    assert!(is_invalid(
        verify_manifest_text(
            &output_text,
            &signature_text,
            std::slice::from_ref(&signing_key),
            true,
            ts("2030-01-02T00:00:00Z"),
            None,
        )
        .expect_err("expired manifest rejected")
    ));
    assert!(is_invalid(
        verify_manifest_text(
            &output_text,
            &signature_text,
            std::slice::from_ref(&signing_key),
            false,
            ts("2030-01-02T00:00:00Z"),
            None,
        )
        .expect_err("non-production verification still enforces retention")
    ));
    assert!(is_invalid(
        verify_manifest_text(
            &output_text,
            "  \n",
            std::slice::from_ref(&signing_key),
            true,
            now,
            None
        )
        .expect_err("empty signature rejected")
    ));
    assert!(is_invalid(
        verify_manifest_text(&output_text, &signature_text, &[key(8)], true, now, None)
            .expect_err("wrong key rejected")
    ));

    // BACKUP-ARTIFACT-INTEGRITY-008: deny replacing an existing immutable output.
    let original = fs::read_to_string(&output).expect("read original");
    let existing = write_new_file(&output, b"replacement").expect_err("existing output rejected");
    assert!(matches!(existing, BackupManifestError::OutputExists(_)));
    assert_eq!(fs::read_to_string(&output).expect("read unchanged"), original);
    let existing_manifest = write_signed_manifest(
        &manifest,
        output.to_str().expect("output utf8"),
        signature.to_str().expect("signature utf8"),
        &signing_key,
    )
    .expect_err("existing manifest output rejected");
    assert!(matches!(existing_manifest, BackupManifestError::OutputExists(_)));
    assert_eq!(fs::read_to_string(&output).expect("read unchanged"), original);

    // Sidecar failure removes the newly written canonical output and preserves the existing sidecar.
    let dir2 = temp_dir("backup-manifest-sidecar");
    let output2 = dir2.join("manifest.json");
    let signature2 = dir2.join("manifest.sig");
    fs::write(&signature2, "existing sidecar").expect("seed sidecar");
    let error = write_signed_manifest(
        &manifest,
        output2.to_str().expect("output utf8"),
        signature2.to_str().expect("signature utf8"),
        &signing_key,
    )
    .expect_err("existing sidecar rejected");
    assert!(matches!(error, BackupManifestError::OutputExists(_)));
    assert!(!output2.exists(), "canonical output must be removed on sidecar failure");
    assert_eq!(
        fs::read_to_string(&signature2).expect("existing sidecar preserved"),
        "existing sidecar"
    );

    // clean output paths.
    assert!(matches!(
        write_signed_manifest(&manifest, " ", "sig", &signing_key).expect_err("blank output"),
        BackupManifestError::OutputPath(_)
    ));
    assert!(matches!(
        write_signed_manifest(&manifest, ".", "sig", &signing_key).expect_err("dot output"),
        BackupManifestError::OutputPath(_)
    ));

    let manifest_path = dir.join("input.json");
    fs::write(&manifest_path, serde_json::to_string(&manifest).expect("serialize")).expect("write input");
    let parsed = read_manifest_file(manifest_path.to_str().expect("path")).expect("read manifest file");
    assert_eq!(parsed, manifest);
    assert!(matches!(
        read_manifest_file("  ").expect_err("blank manifest path"),
        BackupManifestError::InvalidManifest(_)
    ));

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);

    // Exercise verify_manifest_files_with_env against real env names isolated per test run.
    let env_name = format!("NURALINK_TEST_MANIFEST_KEY_{}", laravel::str::uuid7().simple());
    let env_key = format!("hex:{}", hex::encode(&signing_key));
    // SAFETY: unique environment variable name scoped to this test process.
    unsafe {
        std::env::set_var(&env_name, &env_key);
    }
    let dir3 = temp_dir("backup-manifest-env");
    let output3 = dir3.join("manifest.json");
    let signature3 = dir3.join("manifest.sig");
    write_signed_manifest(
        &manifest,
        output3.to_str().expect("output utf8"),
        signature3.to_str().expect("signature utf8"),
        &signing_key,
    )
    .expect("written for env verify");
    let previous_env = format!("{env_name}_UNUSED_PREVIOUS");
    let until_env = format!("{env_name}_UNUSED_UNTIL");
    let verified_line = verify_manifest_files_with_env(backup_manifest::VerifyManifestRequest {
        manifest_path: output3.to_str().expect("manifest path"),
        signature_path: signature3.to_str().expect("signature path"),
        production: true,
        key_env: Some(&env_name),
        previous_key_env: Some(&previous_env),
        previous_until_env: Some(&until_env),
        target_deployment: None,
        now,
    })
    .expect("env verification succeeds");
    assert!(verified_line.contains("signature=verified"));
    unsafe {
        std::env::remove_var(&env_name);
    }
    let _ = fs::remove_dir_all(&dir3);

    Ok(())
}

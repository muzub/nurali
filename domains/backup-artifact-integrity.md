# Backup manifests, canonical signatures and rotation

Backup & recovery · stage 10 · 10 files · 1519 LOC (1519 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md)

## Behavior and critical flows [LOCK]


### Operator interfaces

- Offline operator with explicit local paths AND access to signing material. No browser screen, HTTP status or workspace role at these entry points. Both readers accept ONE JSON Manifest, reject unknown fields, malformed input OR a second value (`manifest contains multiple JSON values`). Fatal paths -> tool-prefixed stderr with stage AND cause -> exit 1. `cmd/backup-manifest/main.go -> main` `cmd/backup-manifest/main.go -> readManifest` `cmd/backup-manifest/main.go -> fatal` `cmd/backup-verify/main.go -> main` `cmd/backup-verify/main.go -> readManifest` `cmd/backup-verify/main.go -> fatal`
- `backup-manifest` requires nonblank string flags `-input`, `-output`, `-signature-output`. `-production` boolean defaults false. Read -> IF production THEN ValidateProductionAt(UTC now) ELSE Validate -> canonicalize -> load active key -> sign -> write canonical JSON + LF then hex signature + LF -> stdout `manifest_id=<id> checksum=<digest> signature_file=<clean path>`. `cmd/backup-manifest/main.go -> main`
- Clean paths, reject empty OR current directory, create missing parents mode 0700 and new files exclusively mode 0600. Existing output -> errOutputExists. Write OR sync error -> attempt file removal. Sidecar failure -> attempt canonical output removal. NEVER replace an existing artifact. `cmd/backup-manifest/main.go -> writeNew` `cmd/backup-manifest/main.go -> errOutputExists` `cmd/backup-manifest/main.go -> main`
- `backup-verify` requires nonblank `-manifest`, `-signature` strings. `-production` defaults true. ValidateProductionAt(now) OR ValidateAt(now) before reading sidecar -> trim signature, reject empty (`signature is empty`) -> load verification keys -> first successful verification wins, else last error -> checksum -> stdout `manifest_id=<id> checksum=<digest> signature=verified`. Empty ring -> ErrInvalidManifest. `cmd/backup-verify/main.go -> main` `cmd/backup-verify/main.go -> readSignature` `cmd/backup-verify/main.go -> verifyManifestSignature`
- Optional nonblank `-target-deployment` string -> ONLY IF production, else `-target-deployment requires -production`. Plan distinct target read-only -> stdout also includes `restore_plan=ready`, source_deployment, target_deployment, database_snapshot, object_count, rpo_seconds and rto_seconds. Plan failure -> `plan restore` fatal. `cmd/backup-verify/main.go -> main`

### Validation and signatures

- NewManifest(now, source) -> schema_version=1, new UUID, created_at=captured_at=UTC(now OR current time), supplied source and empty object list. Fill snapshot evidence before validation. Validation failures wrap ErrInvalidManifest (`invalid backup manifest`). `internal/backup/manifest.go -> NewManifest` `internal/backup/manifest.go -> ErrInvalidManifest`
- Require version 1, parseable trimmed manifest UUID, nonzero UTC created_at AND captured_at <= created_at, nonblank deployment, environment, database provider and snapshot ID, object provider, bucket, inventory key, commit LSN and inventory ETag. Require versioned=true. Region optional. `internal/backup/manifest.go -> Validate`
- Database AND each object require 64 hex SHA-256 digits after trim AND size_bytes >= 0. For each object require trimmed key nonempty AND unique `trim(key) + NUL + trim(version_id)`. Version ID may be empty. Same key with distinct versions is valid. Retain_days > 0 AND immutable AND encryption_at_rest. Require `0 < rpo_seconds <= rto_seconds`. `internal/backup/manifest.go -> Validate` `internal/backup/manifest.go -> validSHA256`
- ValidateProduction adds nonblank WAL start AND stop LSN, nonblank encryption and rejects trimmed, case-insensitive development OR test. Timed variants require nonzero clock AND `created_at <= nowUTC < created_at + retain_days calendar days`. Equality at expiry fails. `internal/backup/manifest.go -> ValidateProduction` `internal/backup/manifest.go -> ValidateAt` `internal/backup/manifest.go -> ValidateProductionAt`
- Canonical = validate -> compact JSON in DTO declaration order, omitting optional empty fields, preserving list order. Checksum = lowercase hex SHA256(canonical). Signature = lowercase hex HMAC-SHA256(key, canonical), key >= 32 bytes. No output LF in either digest. Verify requires key AND nonblank signature -> recompute -> trim and hex-decode supplied signature to exactly 32 bytes -> constant-time match, else ErrInvalidManifest (`manifest signature mismatch` on unequal digests). `internal/backup/manifest.go -> CanonicalBytes` `internal/backup/manifest.go -> Checksum` `internal/backup/manifest.go -> Sign` `internal/backup/manifest.go -> Verify`
- CaptureSignedProduction(context, database provider, object provider, options, signing key bytes) -> production capture -> canonicalize -> checksum -> sign -> `SignedManifest{Manifest:Manifest, Canonical:bytes, Checksum:string, Signature:string}`. Any error -> empty result and cause. Verify -> production validation -> exact canonical bytes -> exact checksum -> signature. Failures include `canonical bytes mismatch` AND `checksum mismatch`. `internal/backup/signed_manifest.go -> SignedManifest` `internal/backup/signed_manifest.go -> CaptureSignedProduction` `internal/backup/signed_manifest.go -> Verify`

### Key selection

- Both commands accept `-key-env`. Verifier adds `-previous-key-env` AND `-previous-key-until-env`. Defaults in order use prefix `TAUTAN_BACKUP_MANIFEST_SIGNING_` with suffixes `KEY`, `PREVIOUS_KEYS`, `PREVIOUS_UNTIL`. Audit defaults use `TAUTAN_RESTORE_AUDIT_SIGNING_` with same suffixes. Values are configuration names only. `cmd/backup-manifest/main.go -> main` `cmd/backup-verify/main.go -> main` `internal/backup/signing_key_config.go -> DefaultManifestSigningKeyEnv` `internal/backup/signing_key_config.go -> DefaultManifestPreviousSigningKeysEnv` `internal/backup/signing_key_config.go -> DefaultManifestPreviousSigningKeyUntilEnv` `internal/backup/signing_key_config.go -> DefaultAuditSigningKeyEnv` `internal/backup/signing_key_config.go -> DefaultAuditPreviousSigningKeysEnv` `internal/backup/signing_key_config.go -> DefaultAuditPreviousSigningKeyUntilEnv`
- IF corresponding `_FILE` configured THEN read it first, strip terminal LF then CR. Empty path, unreadable OR blank file -> fail, NEVER fall back. Require active name, nonblank value and positive minimum decoded length. Decode trimmed case-insensitive `hex:` OR `base64:` prefix with trimmed payload, else preserve raw bytes. Invalid, empty or short value -> ErrSigningKeyConfig (`invalid signing key configuration`). `internal/backup/signing_key_config.go -> loadSecretValue` `internal/backup/signing_key_config.go -> decodeSigningKey` `internal/backup/signing_key_config.go -> LoadSigningKeyFromEnvOrFile` `internal/backup/signing_key_config.go -> ErrSigningKeyConfig`
- Active first -> optional comma-separated previous keys, trim items, reject configured empty list, empty item, insufficient length OR duplicate decoded bytes. Production verification uses timed loader. Previous keys require RFC3339 deadline AND nonzero now AND deadline > now. Nonblank deadline without previous keys also fails. Invalid rotation blocks the whole load. Audit timed loader wraps ring construction errors in ErrSigningKeyConfig. `internal/backup/signing_key_config.go -> LoadSigningKeysFromEnvOrFile` `internal/backup/signing_key_config.go -> LoadSigningKeysFromEnvAt` `internal/backup/signing_key_config.go -> LoadAuditSigningKeyringFromEnvAt` `cmd/backup-verify/main.go -> main`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Manifest` `{schema_version:int, manifest_id:string, created_at:timestamp, source:Source, database:DatabaseSnapshot, objects:ObjectSnapshot, consistency:Consistency, retention:RetentionPolicy, recovery:RecoveryObjectives}` `internal/backup/manifest.go -> Manifest`
- `Source` `{deployment:string, region?:string, environment:string}` `internal/backup/manifest.go -> Source`
- `DatabaseSnapshot` `{provider:string, snapshot_id:string, wal_start_lsn?:string, wal_stop_lsn?:string, sha256:string, size_bytes:int64}` `internal/backup/manifest.go -> DatabaseSnapshot`
- `ObjectSnapshot` `{provider:string, bucket:string, inventory_key:string, versioned:boolean, encryption:string, objects:ObjectDigest[]}` `internal/backup/manifest.go -> ObjectSnapshot`
- `ObjectDigest` `{key:string, version_id?:string, sha256:string, size_bytes:int64}` `internal/backup/manifest.go -> ObjectDigest`
- `Consistency` `{captured_at:timestamp, database_commit_lsn:string, object_inventory_etag:string}` `internal/backup/manifest.go -> Consistency`
- `RetentionPolicy` `{retain_days:int, immutable:boolean, encryption_at_rest:boolean}` `internal/backup/manifest.go -> RetentionPolicy`
- `RecoveryObjectives` `{rpo_seconds:int, rto_seconds:int}` `internal/backup/manifest.go -> RecoveryObjectives`

## Owner decisions

- [LEGACY_QUIRK] Untimed signing can produce an expired manifest. Even nonproduction CLI verification requires an unexpired manifest. `cmd/backup-manifest/main.go -> main` `cmd/backup-verify/main.go -> main`
- [REDESIGN_CANDIDATE] SignedManifest.Verify alone omits the clock check. Time-sensitive callers need a separate timed gate. `internal/backup/signed_manifest.go -> Verify` `internal/backup/manifest.go -> ValidateProductionAt`

## Acceptance scenarios

- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-001](../fixtures/backup-artifact-integrity.json) · First instant of retention · `internal/backup/manifest.go -> ValidateAt`
  - Given `{"manifest":"valid","created_at":"2030-01-01T00:00:00Z","retain_days":1}`
  - When `{"now":"2030-01-01T00:00:00Z"}`
  - Then `valid` · result `{"accepted":true}` · effects `[]`
- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-002](../fixtures/backup-artifact-integrity.json) · Expiry is exclusive · `internal/backup/manifest.go -> ValidateAt`
  - Given `{"manifest":"valid","created_at":"2030-01-01T00:00:00Z","retain_days":1}`
  - When `{"now":"2030-01-02T00:00:00Z"}`
  - Then `ErrInvalidManifest` · result `{"accepted":false}` · effects `[]`
- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-003](../fixtures/backup-artifact-integrity.json) · Repeated identity after trimming · `internal/backup/manifest.go -> Validate`
  - Given `{"manifest":"otherwise-valid"}`
  - When `{"objects":[{"key":"A","version_id":"1"},{"key":" A ","version_id":"1"}]}`
  - Then `ErrInvalidManifest` · result `{"duplicate":true}` · effects `[]`
- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-004](../fixtures/backup-artifact-integrity.json) · Reject nonproduction source · `internal/backup/manifest.go -> ValidateProduction`
  - Given `{"manifest":"valid"}`
  - When `{"environment":" Test "}`
  - Then `ErrInvalidManifest` · result `{"accepted":false}` · effects `[]`
- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-005](../fixtures/backup-artifact-integrity.json) · Insufficient key length · `internal/backup/manifest.go -> Sign`
  - Given `{"manifest":"valid"}`
  - When `{"keyBytes":31}`
  - Then `ErrInvalidManifest` · result `{"signature":""}` · effects `[]`
- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-006](../fixtures/backup-artifact-integrity.json) · Retained key during rotation · `cmd/backup-verify/main.go -> verifyManifestSignature`
  - Given `{"loadedKeys":2}`
  - When `{"signedBy":"previous"}`
  - Then `verified` · result `{"accepted":true}` · effects `[]`
- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-007](../fixtures/backup-artifact-integrity.json) · Rotation deadline reached · `internal/backup/signing_key_config.go -> LoadSigningKeysFromEnvAt`
  - Given `{"previousCount":1,"deadline":"2030-01-01T00:00:00Z"}`
  - When `{"now":"2030-01-01T00:00:00Z"}`
  - Then `ErrSigningKeyConfig` · result `{"loaded":false}` · effects `[]`
- [LOCK] [BACKUP-ARTIFACT-INTEGRITY-008](../fixtures/backup-artifact-integrity.json) · Deny replacement of immutable output · `cmd/backup-manifest/main.go -> writeNew`
  - Given `{"pathExists":true}`
  - When `{"operation":"writeNew"}`
  - Then `errOutputExists` · result `{"unchanged":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `cmd/backup-manifest/main.go` | Primary 1-121 | Entry point · `main`, `readManifest`, `writeNew` |
| `cmd/backup-manifest/main_test.go` | Primary 1-30 | Go checks · `TestReadManifestRejectsUnknownFields`, `TestWriteNewIsExclusiveAndPrivate` |
| `cmd/backup-verify/main.go` | Primary 1-127 | Entry point · `main`, `verifyManifestSignature`, `readManifest` |
| `cmd/backup-verify/main_test.go` | Primary 1-146 | Go checks · `TestReadManifestRejectsUnknownFields`, `TestReadSignatureRejectsEmpty`, `TestVerifyFixture` |
| `internal/backup/manifest.go` | Primary 1-257 | Domain rules · `Manifest`, `Source`, `DatabaseSnapshot` |
| `internal/backup/manifest_test.go` | Primary 1-149 | Go checks · `TestManifestValidateAndChecksum`, `TestManifestRejectsInvalidSnapshotAndDuplicateObject`, `TestManifestProductionValidation` |
| `internal/backup/signed_manifest.go` | Primary 1-69 | Domain rules · `SignedManifest`, `CaptureSignedProduction`, `SignedManifest.Verify` |
| `internal/backup/signed_manifest_test.go` | Primary 1-58 | Go checks · `TestCaptureSignedProductionBindsCanonicalOutput`, `TestCaptureSignedProductionRejectsWeakKeyAndProviderFailure` |
| `internal/backup/signing_key_config.go` | Primary 1-276 | Domain rules · `LoadSigningKeyFromEnv`, `LoadSigningKeyFromEnvOrFile`, `LoadSigningKeysFromEnv` |
| `internal/backup/signing_key_config_test.go` | Primary 1-286 | Go checks · `TestLoadSigningKeyFromEnvSupportsRawBase64AndHex`, `TestLoadSigningKeyFromEnvOrFilePrefersMountedSecret`, `TestLoadSigningKeysFromEnvAtUsesMountedRotationFiles` |

# Restore audit evidence, signing and durable storage

Backup & recovery · stage 10 · 15 files · 1819 LOC (1819 primary) · 0 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [operations-audit](operations-audit.md), [backup-artifact-integrity](backup-artifact-integrity.md)

## Behavior and critical flows [LOCK]


### Actors and outcomes

- Restore operator records each attempt. Offline verifier checks files OR reads PostgreSQL by audit ID. The caller supplies the plan, restore results and signing material. No HTTP session, role check OR browser screen at these interfaces. Storage access and key possession govern writes and verification. `internal/backup/restore_audit.go -> NewRestoreAudit` `internal/backup/audit_sink.go -> ReadFileAudit` `internal/backup/signed_audit_sink.go -> ReadSignedFileAudit` `internal/backup/postgres_audit_sink.go -> ReadSigned` `internal/backup/production_audit_sink.go -> ValidateProductionAuditSink`
- Plan projection `{ManifestID:string UUID, ManifestChecksum:string SHA256, SourceDeployment:string, TargetDeployment:string, ObjectCount:int}`. Create -> schema_version=1, new audit UUID, copy manifest and deployment identity, expected_object_count=ObjectCount, convert both supplied times to UTC and copy result lists. IF result verification succeeds THEN outcome=verified ELSE outcome=failed, failure_stage=verification, error=verification error text. Validate before returning. A structurally valid mismatch returns audit AND ErrRestoreVerification. `internal/backup/restore_audit.go -> RestoreAuditSchemaVersion` `internal/backup/restore_audit.go -> NewRestoreAudit`
- Provider failure -> same identifiers and timestamps, trimmed nonblank stage required, failed outcome, fixed error `restore attempt failed`, optional partial results -> validate. Invalid evidence -> ErrInvalidRestoreAudit. `internal/backup/restore_audit.go -> NewRestoreFailureAudit` `internal/backup/restore_audit.go -> Validate`
- DatabaseRestoreResult `{SnapshotID:string,CommitLSN:string,SHA256:string,SizeBytes:int64}`. ObjectRestoreResult `{bucket:string,encryption:string,objects:ObjectDigest[],version_mappings?:ObjectVersionMapping[]}`. ObjectDigest `{key:string,version_id?:string,sha256:string,size_bytes:int64}`. ObjectVersionMapping `{key:string,source_version_id:string,target_version_id:string}`. `internal/backup/restore_audit.go -> RestoreAudit` `internal/backup/restore_audit.go -> validateDatabaseRestoreResult` `internal/backup/restore_audit.go -> validateObjectRestoreResult` `internal/backup/restore_audit.go -> validateObjectVersionMappings`
- Validate -> require version 1, trimmed UUIDs, SHA256 manifest checksum, trimmed nonempty deployments unequal ignoring case, nonzero UTC start <= UTC completion, expected count >= 0. Unknown outcome -> ErrInvalidRestoreAudit. Verified requires both result groups, no nonblank error OR stage and actual object count = expected. Failed requires nonblank error AND stage. IF failed THEN validate each group ONLY IF any trimmed text nonempty, number nonzero OR list nonempty. `internal/backup/restore_audit.go -> Validate` `internal/backup/restore_audit.go -> hasDatabaseRestoreResult` `internal/backup/restore_audit.go -> hasObjectRestoreResult`
- Database group requires nonblank snapshot AND commit LSN, SHA256 digest AND size >= 0. Object group requires nonblank bucket AND encryption. Each digest requires nonblank key, SHA256, size >= 0 and unique object identity (key, version). For each mapping require trimmed key AND target version, unique trimmed (key, source version) AND unique trimmed (key, target version). Empty source version allowed. `internal/backup/restore_audit.go -> Validate` `internal/backup/restore_audit.go -> validateDatabaseRestoreResult` `internal/backup/restore_audit.go -> validateObjectRestoreResult` `internal/backup/restore_audit.go -> validateObjectVersionMappings`

### Integrity and key rotation

- CanonicalBytes = validate -> compact JSON in field declaration order, omitting tagged empty fields. Checksum = lowercase hex SHA256(canonical bytes). Sign(key:bytes) -> lowercase hex HMAC-SHA256(key, canonical bytes). Require >=32 key bytes. Verify -> trim signature -> decode hex -> require 32 bytes -> constant-time comparison. Weak key, blank, malformed OR mismatched signature OR verification of invalid evidence -> ErrRestoreAuditSignature. `internal/backup/restore_audit.go -> CanonicalBytes` `internal/backup/restore_audit.go -> Checksum` `internal/backup/restore_audit_signing.go -> MinimumAuditSigningKeyBytes` `internal/backup/restore_audit_signing.go -> Sign` `internal/backup/restore_audit_signing.go -> Verify`
- Keyring = active key followed by retained previous keys. At least one, each >=32 bytes and bytewise distinct ELSE ErrInvalidAuditKeyring. KeyCount includes the active key and all previous keys. Verify -> validate ring -> accept first matching key ELSE ErrRestoreAuditSignature. `internal/backup/audit_keyring.go -> NewAuditSigningKeyring` `internal/backup/audit_keyring.go -> validate` `internal/backup/audit_keyring.go -> KeyCount` `internal/backup/audit_keyring.go -> Verify`

### Append and read contracts

- Append(ctx,audit) OR AppendSigned(ctx,audit,signature:string,key:bytes) -> `AuditReceipt{AuditID:string,ManifestID:string,Checksum:string,AuditPath:string,ChecksumPath:string,Signature:string,SignaturePath:string}`. Unused fields remain empty. Validate evidence before writing. Verify signature before signed append and trim stored signature. Canceled context -> context error. `internal/backup/audit_sink.go -> AuditReceipt` `internal/backup/audit_sink.go -> Append` `internal/backup/signed_audit_sink.go -> AppendSigned` `internal/backup/postgres_audit_sink.go -> AppendSigned`
- File sink -> trim root, reject empty OR single dot, resolve absolute directory, create with mode 0700. Nil context selects background. Derive paths directly under root from audit UUID. Exclusively create mode 0600 -> write canonical JSON plus LF to .json, checksum plus LF to .sha256, IF signed THEN signature plus LF to .sig. Sync and close each. Collision -> ErrAuditAlreadyExist. Other configuration, path OR I/O failures -> ErrAuditSink. Remove partial files created by this attempt on failure, preserve preexisting files. `internal/backup/audit_sink.go -> NewFileAuditSink` `internal/backup/audit_sink.go -> Append` `internal/backup/audit_sink.go -> writeExclusive` `internal/backup/signed_audit_sink.go -> AppendSigned`
- ReadFileAudit(ctx,auditPath:string,checksumPath:string) -> strict single JSON object, reject unknown fields and trailing JSON -> validate audit -> trim sidecar -> require 64 hex digits AND case-insensitive canonical checksum match -> return audit AND computed checksum. ReadSignedFileAudit additionally requires signaturePath:string and key:bytes -> require trimmed 64 hex digits -> verify -> return audit AND provided signature. File, decoding, malformed sidecar OR checksum mismatch -> ErrAuditSink. `internal/backup/audit_sink.go -> ReadFileAudit` `internal/backup/signed_audit_sink.go -> ReadSignedFileAudit`
- PostgreSQL requires executor on construction and query support for reads. Missing capability -> ErrAuditSink. Nil operation context -> ErrInvalidManifest. Insert `restore_audit_records{audit_id:UUID,manifest_id:UUID,outcome:verified|failed,payload:JSONB,checksum:64 hex,signature:64 hex,completed_at:timestamptz,persisted_at:timestamptz=now()}` all nonnull. Conflict on audit_id -> no overwrite, ErrAuditAlreadyExist. DB error -> ErrAuditSink. Success -> receipt without file paths. `internal/backup/postgres_audit_sink.go -> NewPostgresSignedAuditSink` `internal/backup/postgres_audit_sink.go -> AppendSigned` `internal/backup/postgres_audit_sink.go -> readSignedWithVerifier` `migrations/000001_initial_schema.up.sql -> restore_audit_records`
- ReadSigned(ctx,auditID:string,key:bytes) -> single-key ring OR ReadSignedWithKeyring(ctx,auditID:string,keyring). Parse trimmed UUID ELSE ErrInvalidRestoreAudit. Missing row -> ErrAuditNotFound. Read payload, checksum, signature -> strict decode -> validate -> match trimmed payload ID to parsed UUID ignoring case -> check checksum and signature format, recompute checksum -> keyring verification -> return audit AND signature. Corrupt encoding, ID mismatch OR checksum mismatch -> ErrAuditSink. `internal/backup/postgres_audit_sink.go -> ReadSigned` `internal/backup/postgres_audit_sink.go -> ReadSignedWithKeyring` `internal/backup/postgres_audit_sink.go -> readSignedWithVerifier`
- Production persistence requires signed append, signed read AND durability declaration ELSE ErrAuditSink. Policy `{FailureDomain:string,WorkloadFailureDomain:string,RetentionDays:int,Immutable:bool,EncryptionAtRest:bool}` requires trimmed nonblank domains distinct ignoring case, days > 0, both flags true ELSE ErrInvalidAuditDurability. Validate sink before handing execution and key to signed persistence. `internal/backup/production_audit_sink.go -> ProductionSignedAuditSink` `internal/backup/production_audit_sink.go -> AuditDurabilityPolicy` `internal/backup/production_audit_sink.go -> ValidateProduction` `internal/backup/production_audit_sink.go -> ValidateProductionAuditSink` `internal/backup/production_audit_sink.go -> PersistProductionSignedRestoreAudit`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `RestoreAudit` `{schema_version:int, audit_id:string, manifest_id:string, manifest_checksum:string, source_deployment:string, target_deployment:string, started_at:timestamp, completed_at:timestamp, outcome:string, failure_stage?:string, error?:string, expected_object_count:int, database:DatabaseRestoreResult, objects:ObjectRestoreResult}` `internal/backup/restore_audit.go -> RestoreAudit`

## Owner decisions

- [REDESIGN_CANDIDATE] Production checks the declared policy and reader interface. This validation performs no test read of a stored record. `internal/backup/production_audit_sink.go -> ValidateProductionAuditSink` `internal/backup/production_audit_sink.go -> PersistProductionSignedRestoreAudit`
- [LEGACY_QUIRK] Context cancellation can be reported after the PostgreSQL insert succeeds. Check the audit ID before retrying. `internal/backup/postgres_audit_sink.go -> AppendSigned`

## Acceptance scenarios

- [LOCK] [BACKUP-RESTORE-AUDIT-001](../fixtures/backup-restore-audit.json) · Same instant and empty inventory · `internal/backup/restore_audit.go -> Validate`
  - Given `{"audit":"valid","expected_object_count":0}`
  - When `{"outcome":"verified","elapsedSeconds":0,"objects":[]}`
  - Then `valid` · result `{"accepted":true}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-002](../fixtures/backup-restore-audit.json) · Reject reversed chronology · `internal/backup/restore_audit.go -> Validate`
  - Given `{"audit":"valid"}`
  - When `{"elapsedSeconds":-1}`
  - Then `ErrInvalidRestoreAudit` · result `{"accepted":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-003](../fixtures/backup-restore-audit.json) · Provider failure before any result · `internal/backup/restore_audit.go -> NewRestoreFailureAudit`
  - Given `{"plan":"valid","times":"orderedUTC"}`
  - When `{"stage":"provider"}`
  - Then `valid` · result `{"outcome":"failed","failure_stage":"provider","error":"restore attempt failed"}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-004](../fixtures/backup-restore-audit.json) · Reject short key · `internal/backup/restore_audit_signing.go -> Sign`
  - Given `{"audit":"valid"}`
  - When `{"keyBytes":31}`
  - Then `ErrRestoreAuditSignature` · result `{"signed":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-005](../fixtures/backup-restore-audit.json) · Rotate active key without losing evidence · `internal/backup/audit_keyring.go -> Verify`
  - Given `{"activeKeyBytes":32,"retained":1,"distinct":true}`
  - When `{"signatureMatches":"previous"}`
  - Then `valid` · result `{"verified":true}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-006](../fixtures/backup-restore-audit.json) · Deny duplicated keys · `internal/backup/audit_keyring.go -> NewAuditSigningKeyring`
  - Given `{"activeKeyBytes":32}`
  - When `{"previousEqualsActive":true}`
  - Then `ErrInvalidAuditKeyring` · result `{"accepted":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-007](../fixtures/backup-restore-audit.json) · Never overwrite evidence · `internal/backup/audit_sink.go -> writeExclusive`
  - Given `{"exists":true}`
  - When `{"operation":"append"}`
  - Then `ErrAuditAlreadyExist` · result `{"originalPreserved":true}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-008](../fixtures/backup-restore-audit.json) · Reject payload substitution · `internal/backup/postgres_audit_sink.go -> readSignedWithVerifier`
  - Given `{"signed":true,"checksumMatches":true}`
  - When `{"requestedIDMatches":false}`
  - Then `ErrAuditSink` · result `{"verified":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-AUDIT-009](../fixtures/backup-restore-audit.json) · Reject shared failure domain · `internal/backup/production_audit_sink.go -> ValidateProduction`
  - Given `{"Immutable":true,"EncryptionAtRest":true,"RetentionDays":1}`
  - When `{"FailureDomain":"ZONE_A","WorkloadFailureDomain":"zone_a"}`
  - Then `ErrInvalidAuditDurability` · result `{"accepted":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/backup/audit_keyring.go` | Primary 1-73 | Domain rules · `AuditSigningKeyring`, `NewAuditSigningKeyring`, `AuditSigningKeyring.validate` |
| `internal/backup/audit_keyring_test.go` | Primary 1-54 | Go checks · `TestAuditSigningKeyringVerifiesActiveAndPreviousKeys`, `TestNewAuditSigningKeyringRejectsWeakAndDuplicateKeys` |
| `internal/backup/audit_sink.go` | Primary 1-186 | Domain rules · `AuditReceipt`, `AuditSink`, `FileAuditSink` |
| `internal/backup/audit_sink_test.go` | Primary 1-214 | Go checks · `TestFileAuditSinkRoundTripAndExclusiveWrite`, `TestFileAuditSinkRejectsTamperedChecksumAndCancellation`, `TestFileAuditSinkConcurrentAppendIsExclusive` |
| `internal/backup/postgres_audit_sink.go` | Primary 1-192 | Domain rules · `SignedAuditExecutor`, `SignedAuditReader`, `PostgresSignedAuditSink` |
| `internal/backup/postgres_audit_sink_integration_test.go` | Primary 1-76 | Go checks · `TestPostgresSignedAuditSinkIntegration` |
| `internal/backup/postgres_audit_sink_test.go` | Primary 1-257 | Go checks · `TestPostgresSignedAuditSinkAppendsCanonicalRecord`, `TestPostgresSignedAuditSinkReadsAndVerifiesRecord`, `TestPostgresSignedAuditSinkReadNotFoundAndDatabaseError` |
| `internal/backup/production_audit_sink.go` | Primary 1-82 | Domain rules · `AuditDurabilityPolicy`, `AuditDurabilityPolicy.ValidateProduction`, `SignedAuditRecordReader` |
| `internal/backup/production_audit_sink_test.go` | Primary 1-109 | Go checks · `TestPersistProductionSignedRestoreAuditRequiresManagedSink`, `TestAuditDurabilityPolicyRejectsWeakProductionPolicies`, `TestPersistProductionSignedRestoreAuditAcceptsManagedPolicy` |
| `internal/backup/restore_audit.go` | Primary 1-241 | Persistence · `RestoreAudit`, `NewRestoreAudit`, `RestoreAudit.Validate` |
| `internal/backup/restore_audit_signing.go` | Primary 1-50 | Persistence · `RestoreAudit.Sign`, `RestoreAudit.Verify`, `MinimumAuditSigningKeyBytes` |
| `internal/backup/restore_audit_signing_test.go` | Primary 1-61 | Go checks · `TestRestoreAuditSigningRoundTripAndTamper`, `TestRestoreAuditSigningRejectsWeakKeyAndMalformedSignature` |
| `internal/backup/restore_audit_test.go` | Primary 1-77 | Go checks · `TestNewRestoreAuditVerifiedIsCanonical`, `TestNewRestoreAuditPersistsProviderFailure`, `TestRestoreAuditRejectsInvalidOrderingAndOutcome` |
| `internal/backup/signed_audit_sink.go` | Primary 1-128 | Domain rules · `SignedAuditSink`, `FileAuditSink.AppendSigned`, `ReadSignedFileAudit` |
| `migrations/000001_initial_schema.up.sql` | Primary 841-859 | Schema change · `restore_audit_records` |

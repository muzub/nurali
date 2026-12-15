# Signed recovery execution and confirmed database replacement

Backup & recovery · stage 10 · 20 files · 2807 LOC (1820 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [backup-transfer](backup-transfer.md), [backup-restore-providers](backup-restore-providers.md)

## Behavior and critical flows [LOCK]


### Operator and signed-plan contract

- Recovery operator supplies signed evidence, distinct signing keys, provider and target. This is a programmatic interface, independent of the authenticated database settings workflow below. ExecuteSignedRestore(ctx,signed,provider,options) -> RestoreExecution AND optional error. Require context, provider, manifest key >=32 bytes ELSE ErrInvalidManifest. Audit key >=32 bytes AND bytewise different ELSE ErrRestoreAuditSignature. Check cancellation, verify signed manifest BEFORE planning, check cancellation again before mutation. `internal/backup/restore_executor.go -> ExecuteSignedRestore` `internal/backup/restore_executor_test.go -> TestExecuteSignedRestoreRejectsSharedManifestAndAuditKey`
- SignedManifest `{Manifest:Manifest,Canonical:bytes,Checksum:string,Signature:string}` authenticates canonical manifest bytes. RestoreOptions `{TargetDeployment:string,TargetObjectBucket?:string,Now?:clock returning timestamp,ManifestSigningKey:bytes,AuditSigningKey:bytes}`. RestoreExecution `{Plan:RestorePlan,Audit:RestoreAudit,AuditSignature:string}`. Clock defaults to system time. Zero initial clock -> ErrInvalidManifest. `internal/backup/restore_executor_test.go -> signedProductionFixture` `internal/backup/restore_executor.go -> RestoreOptions` `internal/backup/restore_executor.go -> RestoreExecution` `internal/backup/restore_executor.go -> ExecuteSignedRestore`
- Manifest `{schema_version:int,manifest_id:string UUID,created_at:timestamp,source:{deployment:string,region?:string,environment:string},database:{provider:string,snapshot_id:string,wal_start_lsn?:string,wal_stop_lsn?:string,sha256:string,size_bytes:int64},objects:{provider:string,bucket:string,inventory_key:string,versioned:bool,encryption:string,objects:ObjectDigest[]},consistency:{captured_at:timestamp,database_commit_lsn:string,object_inventory_etag:string},retention:{retain_days:int,immutable:bool,encryption_at_rest:bool},recovery:{rpo_seconds:int,rto_seconds:int}}`. ObjectDigest `{key:string,version_id?:string,sha256:string,size_bytes:int64}`. `internal/backup/restore.go -> PlanRestore` `internal/backup/restore_executor_test.go -> signedProductionFixture`
- PlanRestore(manifest,targetDeployment,now) -> trim nonblank target -> validate production at supplied instant including created_at <= now < created_at + retain_days calendar days -> reject target equal to trimmed source ignoring case -> compute manifest checksum. Invalid plan -> ErrInvalidManifest. Default target bucket = source bucket. IF nonblank target bucket option THEN PlanRestoreForTarget additionally requires trimmed target bucket nonblank AND distinct ignoring case. `internal/backup/restore.go -> PlanRestore` `internal/backup/restore.go -> PlanRestoreForTarget` `internal/backup/restore_test.go -> TestPlanRestoreRejectsExpiredAndFutureManifest` `internal/backup/restore_executor_test.go -> TestExecuteSignedRestoreRejectsNonProductionBeforeProvider`
- RestorePlan `{ManifestID:string,ManifestChecksum:string,SourceDeployment:string,TargetDeployment:string,DatabaseProvider:string,DatabaseSnapshot:string,DatabaseWALStartLSN:string,DatabaseWALStopLSN:string,DatabaseCommitLSN:string,DatabaseSHA256:string,DatabaseSizeBytes:int64,ObjectProvider:string,ObjectBucket:string,ObjectTargetBucket:string,ObjectEncryption:string,Objects:ObjectDigest[],InventoryKey:string,ObjectCount:int,RequiresPITR:bool,RPOSeconds:int,RTOSeconds:int,ValidatedAt:timestamp}`. Trim provider, storage and LSN values. Copy objects. ObjectCount = inventory length. RequiresPITR = WAL start OR stop present. ValidatedAt = UTC(now). `internal/backup/restore.go -> RestorePlan` `internal/backup/restore.go -> PlanRestore`

### Execution, result verification and evidence

- RestoreProviderSet `{Database:DatabaseRestoreProvider,Objects:ObjectRestoreProvider,RequireIdentity:bool}` requires context AND both providers ELSE ErrInvalidManifest. Before either mutation validate both identities. Missing declaration is allowed ONLY IF RequireIdentity=false. Declared ID AND expected ID must be nonblank and equal ignoring case after trim ELSE ErrRestoreVerification. Check context before database, between providers and after objects. Database failure -> stop with partial database result. Object failure -> retain database AND partial object result. Wrap provider errors. `internal/backup/restore_executor.go -> RestoreProviderSet` `internal/backup/restore_executor.go -> Restore` `internal/backup/restore_executor.go -> validateIdentities` `internal/backup/restore_executor.go -> validateRestoreProviderIdentity`
- DatabaseRestoreResult `{SnapshotID:string,CommitLSN:string,SHA256:string,SizeBytes:int64}`. ObjectRestoreResult `{bucket:string,encryption:string,objects:ObjectDigest[],version_mappings?:{key:string,source_version_id:string,target_version_id:string}[]}`. VerifyRestoreResult -> require exact trimmed snapshot and commit LSN, case-insensitive digest AND exact size. Require trimmed result bucket = trimmed target OR source fallback when target blank, and trimmed encryption = planned value. Any mismatch -> ErrRestoreVerification. `internal/backup/restore.go -> DatabaseRestoreResult` `internal/backup/restore.go -> ObjectRestoreResult` `internal/backup/restore.go -> ObjectVersionMapping` `internal/backup/restore.go -> VerifyRestoreResult`
- Identity = trim(key) + NUL + trim(version). Index planned AND actual digests -> reject duplicates and unequal cardinality. For each mapping require nonblank key AND target version, existing expected source and actual target, unique source AND unique target. For each planned entry first try identical actual identity, ELSE require mapping and its actual target. Compare trimmed digest ignoring case AND exact byte length. Any failure -> ErrRestoreVerification. `internal/backup/restore.go -> objectIdentity` `internal/backup/restore.go -> VerifyRestoreResult`
- Execute -> record UTC start -> provider.Restore(ctx,plan) -> sample UTC end. IF end zero OR earlier than start THEN end=start. IF provider succeeded THEN apply final context error. Provider error -> construct failed audit with stage provider, partial results and generic failure text. Invalid failure evidence -> plan only AND joined errors. Otherwise sign and return evidence together with provider error. `internal/backup/restore_executor.go -> ExecuteSignedRestore` `internal/backup/restore_audit.go -> NewRestoreFailureAudit`
- Provider success -> construct verified audit OR failed verification audit with stage verification and error detail. Attempt signing even on verification failure, append signing error to existing error. Caller receives signed evidence for valid failed attempts. Preflight failure returns no execution evidence. `internal/backup/restore_executor.go -> ExecuteSignedRestore` `internal/backup/restore_audit.go -> NewRestoreAudit`
- PersistSignedRestoreAudit(ctx,execution,sink,key:bytes) -> require context and nonempty audit ID AND manifest ID ELSE ErrInvalidManifest. Missing sink -> ErrAuditSink. Check cancellation -> verify audit signature -> append signed record -> receipt `{AuditID:string,ManifestID:string,Checksum:string,AuditPath:string,ChecksumPath:string,Signature:string,SignaturePath:string}`. Propagate verification and sink errors. Verified AND failed executions may be persisted. `internal/backup/restore_persistence.go -> PersistSignedRestoreAudit` `internal/backup/restore_persistence_test.go -> TestPersistSignedRestoreAuditAppendsVerifiedEvidence` `internal/backup/restore_persistence_test.go -> TestPersistSignedRestoreAuditPersistsFailureEvidence`

### Database settings and authorization

- Settings are restricted to UI role super outside demo mode. All six routes in the database-backups family require session authentication, built-in super_admin AND nonempty session ID. Missing auth -> 401 UNAUTHORIZED. Failed role OR session ID check -> 403 FORBIDDEN. Non-GET and non-DELETE requests share per-user budget 12 per minute, exhaustion OR limiter failure -> 429 RATE_LIMITED. No-store, five-minute read and write deadlines. `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings` `internal/platform/http/database_backup_handler.go -> actor` `internal/platform/http/server.go -> HandleRestore`
- [REDESIGN_CANDIDATE] Base path `/api/v1/database-backups`. GET base -> capabilities. POST `/export` with `{scope:workspace|server,password:string,backup_password:string}`. POST `/imports` with multipart parts. At `/imports/{id}` (id:UUID), DELETE cancels, POST child confirm takes `{sha256:string,acknowledged:bool}`, POST child restore takes `{confirmation_token:string,phrase:string,acknowledged:bool,password:string}`. Export, inspect and restore use a 120000 ms client timeout. `internal/platform/http/server.go -> HandleCapabilities` `internal/platform/http/server.go -> HandleExport` `internal/platform/http/server.go -> HandleInspect` `internal/platform/http/server.go -> HandleCancel` `internal/platform/http/server.go -> HandleConfirm` `internal/platform/http/server.go -> HandleRestore` `web/src/lib/ops-api.ts -> exportDatabaseBackup` `web/src/lib/ops-api.ts -> inspectDatabaseBackup` `web/src/lib/ops-api.ts -> restoreDatabaseBackup`
- Capabilities -> 200 `{available:bool,server_allowed:bool,max_bytes:int64}`. Export requires matching scope, current account password and separate archive password -> 200 binary archive. Inspect multipart `{file:binary,backup_password:string}` -> 200 `{id:UUID,scope:workspace|server,workspace_name:string,created_at:timestamp,expires_at:timestamp,sha256:string,counts:map[string]int,current_counts:map[string]int,admin_accounts:string[] or null,member_data_missing?:bool}`. Busy upload -> 429 BACKUP_BUSY. Cancel reviewed import by UUID -> 204. `internal/platform/http/database_backup_handler.go -> HandleCapabilities` `internal/platform/http/database_backup_handler.go -> HandleExport` `internal/platform/http/database_backup_handler.go -> HandleInspect` `internal/platform/http/database_backup_handler.go -> HandleCancel` `web/src/lib/ops-api.ts -> DatabaseBackupPreview` `web/src/lib/ops-api.ts -> DatabaseBackupCapabilities`
- Choose matching maintenance scope, activate, inspect, review consequences, acknowledge -> confirm preview SHA256 -> 200 `{confirmation_token:string}`. Clear first acknowledgement. Cancel available when idle. Second step requires acknowledgement, exact `RESTORE WORKSPACE` OR `RESTORE SERVER`, nonempty current password, idle action AND active maintenance (server covers both, workspace covers workspace only). Submit ID, confirmation token, phrase, acknowledged=true AND current password. `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings` `internal/platform/http/database_backup_handler.go -> HandleConfirm` `internal/platform/http/database_backup_handler.go -> HandleRestore` `web/src/lib/ops-api.ts -> restoreDatabaseBackup`
- Invalid import ID -> ErrExpired. Malformed confirmation OR restore JSON -> ErrConfirmation. Export decode failure -> 400 INVALID_INPUT. Export AND restore require current password verifier success ELSE 403 PASSWORD_REQUIRED. Service timeout 10 minutes. Missing pool -> ErrUnavailable. Require acknowledgement AND nonempty token. Read actor-bound review -> require confirmed state, matching token digest AND exact scope phrase ELSE ErrConfirmation. Reauthorize role and scope -> open stage -> IF PIN key ID present AND mismatched THEN ErrPINKey. `internal/platform/http/database_backup_handler.go -> HandleConfirm` `internal/platform/http/database_backup_handler.go -> HandleRestore` `internal/platform/http/database_backup_handler.go -> HandleExport` `internal/platform/http/database_backup_handler.go -> reauthenticate` `internal/dbbackup/service.go -> Restore`

### Integrity, staging and replacement transaction

- Archive ownership -> reject malformed draft settings OR publication settings_snapshot, nonstring checkinPin OR nonempty unhashed PIN, duplicate nonempty table IDs and uploaded filenames containing slash OR backslash -> ErrInvalid. Check linked project and asset workspace, asset project AND submission asset. Scope mismatch -> ErrScope. `internal/dbbackup/integrity.go -> validateOwnership`
- Server archive -> require bcrypt password hashes of length 60 and cost 4..16, existing referenced users, workspaces and roles, an active super_admin membership with active password-bearing user in EACH workspace. Missing references OR invalid hashes -> ErrInvalid. Cross-workspace role OR unknown referenced workspace_id -> ErrScope. Built-in role AND permission rows must exactly match current canonical set without extras OR omissions ELSE ErrInvalid. `internal/dbbackup/integrity.go -> validateOwnership` `internal/dbbackup/integrity.go -> validateBuiltinRoles`
- IF scanner configured THEN scan every blob before staging. Stage media then file assets. Map remaining blobs by file ID. For each uploaded_files row -> require storage and valid asset UUID -> save bytes with original name -> insert pending_storage_cleanups entry for new file with time now+15 minutes. Queue insert failure -> attempt direct deletion within 3 seconds independent of cancellation. Require saved size = blob length. Replace storage_path, stored_name, mime_type, file_size and set deleted_at=null. Check context before transaction. `internal/dbbackup/service.go -> Restore`
- Begin -> attempt transaction advisory lock 920261014 ELSE ErrConflict. Reread stage for update -> reject changed file hash OR fingerprint -> repeat confirmation and authorization. IF configured maintenance guard rejects THEN ErrMaintenance. IF server OR guard absent THEN lock catalog tables in SHARE ROW EXCLUSIVE mode ELSE lock current workspace row for update. Reauthorize -> validate workspace accounts -> recalculate current snapshot fingerprint -> mismatch ErrConflict. `internal/dbbackup/service.go -> Restore`
- Queue cleanup for replaced uploads, media, file assets and nonempty thumbnail paths within scope. Server -> truncate workspaces, users and roles with dependents. Workspace -> null active member revisions, delete scoped member profiles, member policies, file assets, projects, email queue, invitations, workspace invitations, health observations, samples, incidents, rules and trash policies. Preserve other workspaces. `internal/dbbackup/service.go -> Restore` `internal/dbbackup/member_restore_test.go -> TestRestoreMemberAndFileAssetBothScopes`
- Insert tables in catalog order with member policy active_revision temporarily null. Protect legacy response PINs for current workspace OR all for server. Restore policy revisions. Constraint OR protection failure -> ErrInvalid and rollback. Workspace import revokes all workspace sessions. Preserve archived pending members, revoked grants, trashed assets, retained attachments, sample ownership and terminal approval state. Auto-purge remains disabled. `internal/dbbackup/service.go -> Restore` `internal/dbbackup/member_restore_test.go -> TestRestoreMemberAndFileAssetBothScopes` `internal/dbbackup/trash_test.go -> TestPostgresBackupRestoresTrashAndAttachmentsWithoutReenablingPurge` `internal/dbbackup/sample_workspace_test.go -> TestPostgresServerBackupPreservesSampleBoundary` `internal/dbbackup/approval_review_test.go -> TestApprovalArchiveDefaultsDoNotInventHistoricalChecks`
- Write audit_events action database_imported, target_type database, target_id import UUID, user_id null, metadata `{scope:string,file_sha256:string,actor_id:string}` in current workspace OR earliest created workspace for server. Mark import completed, empty payload, clear confirmation hash, set completion time and remove staged upload cleanup entries -> commit. Precommit failure -> rollback and clean staged media AND file assets. Commit error -> ErrUnconfirmed, preserve staged media and file assets. `internal/dbbackup/service.go -> Restore`

### HTTP outcomes

- Scan errors use shared scanner handling. ErrForbidden -> 403 FORBIDDEN. ErrMaintenance -> 409 MAINTENANCE_REQUIRED. ErrConfirmation -> 409 CONFIRMATION_REQUIRED. ErrConflict OR ErrMemberBackupIncomplete -> 409 IMPORT_CONFLICT. ErrExpired -> 410 IMPORT_EXPIRED. ErrInvalid -> 400 INVALID_BACKUP. ErrSchema OR ErrScope OR ErrPINKey -> 422 INCOMPATIBLE_BACKUP. ErrLimit -> 413 BACKUP_TOO_LARGE. ErrUnavailable -> 503 DATABASE_UNAVAILABLE. ErrUnconfirmed -> 503 IMPORT_UNCONFIRMED. Other errors -> 500 BACKUP_FAILED. `internal/platform/http/database_backup_handler.go -> backupError`
- Success -> 200 `{restored:true,sign_in_required:true}`. Non-API failure OR IMPORT_UNCONFIRMED -> uncertain outcome, sign in and check before retry. Other 409 OR 410 except MAINTENANCE_REQUIRED -> discard review and token. Always clear restore password. Maintenance remains enabled after success. `internal/platform/http/database_backup_handler.go -> HandleRestore` `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `ObjectVersionMapping` `{key:string, source_version_id:string, target_version_id:string}` `internal/backup/restore.go -> ObjectVersionMapping`
- `ObjectRestoreResult` `{bucket:string, encryption:string, objects:ObjectDigest[], version_mappings?:ObjectVersionMapping[]}` `internal/backup/restore.go -> ObjectRestoreResult`

## Owner decisions

- [LEGACY_QUIRK] Absent maintenance guard skips service maintenance validation and selects broader table locking. `internal/dbbackup/service.go -> Restore`
- [REDESIGN_CANDIDATE] Service timeout exceeds HTTP read and write deadlines. Connection loss can require an independent status check. `internal/dbbackup/service.go -> Restore` `internal/platform/http/database_backup_handler.go -> actor` `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings`

## Acceptance scenarios

- [LOCK] [BACKUP-RESTORE-001](../fixtures/backup-restore.json) · Reject same object bucket ignoring case · `internal/backup/restore.go -> PlanRestoreForTarget`
  - Given `{"sourceBucket":"archive"}`
  - When `{"targetBucket":"ARCHIVE"}`
  - Then `ErrInvalidManifest` · result `{"planCreated":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-002](../fixtures/backup-restore.json) · Reject identical signing keys · `internal/backup/restore_executor.go -> ExecuteSignedRestore`
  - Given `{"manifestKeyBytes":32,"auditKeyBytes":32}`
  - When `{"keysEqual":true}`
  - Then `ErrRestoreAuditSignature` · result `{"providerCalls":0}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-003](../fixtures/backup-restore.json) · Disallow undeclared provider when required · `internal/backup/restore_executor.go -> validateRestoreProviderIdentity`
  - Given `{"RequireIdentity":true}`
  - When `{"identityDeclared":false}`
  - Then `ErrRestoreVerification` · result `{"providerCalls":0}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-004](../fixtures/backup-restore.json) · Accept mapped target digest · `internal/backup/restore.go -> VerifyRestoreResult`
  - Given `{"databaseMatches":true,"sourceVersion":"v1","actualVersion":"v2"}`
  - When `{"mapping":{"key":"a","source_version_id":"v1","target_version_id":"v2"},"sameHashAndSize":true}`
  - Then `verified` · result `{"accepted":true}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-005](../fixtures/backup-restore.json) · Reject size mismatch despite matching digest · `internal/backup/restore.go -> VerifyRestoreResult`
  - Given `{"databaseMatches":true,"digestMatches":true,"expectedBytes":4}`
  - When `{"actualBytes":5}`
  - Then `ErrRestoreVerification` · result `{"accepted":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-006](../fixtures/backup-restore.json) · Record signed provider failure · `internal/backup/restore_persistence.go -> PersistSignedRestoreAudit`
  - Given `{"sink":"ready","signatureValid":true}`
  - When `{"outcome":"failed","failure_stage":"provider"}`
  - Then `success` · result `{"appended":true}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-007](../fixtures/backup-restore.json) · Refuse non-super administrator · `internal/platform/http/database_backup_handler.go -> actor`
  - Given `{"authenticated":true,"role":"admin"}`
  - When `{"operation":"restore"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-008](../fixtures/backup-restore.json) · Reject concurrent restore · `internal/dbbackup/service.go -> Restore`
  - Given `{"confirmed":true,"authorized":true}`
  - When `{"advisoryLockAvailable":false}`
  - Then `409` · result `{"code":"IMPORT_CONFLICT","replaced":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-009](../fixtures/backup-restore.json) · Guard denies import · `internal/dbbackup/service.go -> Restore`
  - Given `{"confirmed":true,"authorized":true,"guardConfigured":true}`
  - When `{"maintenanceActive":false}`
  - Then `409` · result `{"code":"MAINTENANCE_REQUIRED","replaced":false}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-010](../fixtures/backup-restore.json) · Commit status unknown · `internal/dbbackup/service.go -> Restore`
  - Given `{"confirmed":true,"authorized":true,"changesStaged":true}`
  - When `{"commitError":true}`
  - Then `503` · result `{"code":"IMPORT_UNCONFIRMED","keepStagedMedia":true}` · effects `[]`
- [LOCK] [BACKUP-RESTORE-011](../fixtures/backup-restore.json) · Commit confirmed workspace import · `internal/platform/http/database_backup_handler.go -> HandleRestore`
  - Given `{"confirmed":true,"authorized":true,"guardPassed":true,"scope":"workspace"}`
  - When `{"acknowledged":true,"phrase":"RESTORE WORKSPACE","tokenMatches":true,"passwordCorrect":true}`
  - Then `200` · result `{"restored":true,"sign_in_required":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/backup/restore.go` | Primary 1-206 | Persistence · `RestorePlan`, `PlanRestore`, `PlanRestoreForTarget` |
| `internal/backup/restore_executor.go` | Primary 1-200 | Persistence · `RestoreProvider`, `DatabaseRestoreProvider`, `ObjectRestoreProvider` |
| `internal/backup/restore_executor_test.go` | Primary 1-380 | Go checks · `TestExecuteSignedRestoreVerifiesAndSignsAudit`, `TestExecuteSignedRestoreBindsTargetObjectBucket`, `TestExecuteSignedRestoreRejectsNonProductionBeforeProvider` |
| `internal/backup/restore_persistence.go` | Primary 1-29 | Persistence · `PersistSignedRestoreAudit` |
| `internal/backup/restore_persistence_test.go` | Primary 1-119 | Go checks · `TestPersistSignedRestoreAuditAppendsVerifiedEvidence`, `TestPersistSignedRestoreAuditPersistsFailureEvidence`, `TestPersistSignedRestoreAuditRejectsMissingOrTamperedEvidence` |
| `internal/backup/restore_test.go` | Primary 1-120 | Go checks · `TestPlanRestoreBindsVerifiedManifestToDistinctTarget`, `TestPlanRestoreRejectsSameOrEmptyTarget`, `TestPlanRestoreRejectsExpiredAndFutureManifest` |
| `internal/dbbackup/approval_review_test.go` | Primary 1-28 | Go checks · `TestApprovalArchiveDefaultsDoNotInventHistoricalChecks` |
| `internal/dbbackup/integrity.go` | Primary 1-159 | Domain rules · `validateOwnership`, `validateBuiltinRoles` |
| `internal/dbbackup/member_restore_test.go` | Primary 1-126 | Go checks · `TestRestoreMemberAndFileAssetBothScopes` |
| `internal/dbbackup/message_templates_test.go` | Primary 1-44 | Go checks · `TestPreviousArchivesReceiveEmptyWorkspaceTemplateDefaults` |
| `internal/dbbackup/sample_workspace_test.go` | Primary 1-56 | Go checks · `TestPostgresServerBackupPreservesSampleBoundary` |
| `internal/dbbackup/service.go` | Primary 537-794 | Domain rules · `Service.Restore` |
| `internal/dbbackup/trash_test.go` | Primary 1-95 | Go checks · `TestPostgresBackupRestoresTrashAndAttachmentsWithoutReenablingPurge` |
| `internal/backup/provider.go` | Context (backup-restore-providers) 1-128 | Domain rules · `DatabaseCapture`, `ObjectInventoryCapture`, `DatabaseProvider` |
| `internal/backup/restore_audit.go` | Context (backup-restore-audit) 1-241 | Persistence · `RestoreAudit`, `NewRestoreAudit`, `RestoreAudit.Validate` |
| `internal/platform/http/database_backup_handler.go` | Context (backup-transfer) 1-283 | HTTP handling · `databaseBackupAPI`, `passwordVerifier`, `DatabaseBackupHandler` |
| `internal/platform/http/server.go` | Context (backup-transfer) 155-163 | HTTP handling · `GET /api/v1/database-backups`, `POST /api/v1/database-backups/export`, `POST /api/v1/database-backups/imports` |
| `web/src/lib/ops-api.ts` | Context (backup-transfer) 57-82 | Client API · `DatabaseBackupScope`, `DatabaseBackupCapabilities`, `DatabaseBackupPreview` |
| `web/src/views/settings/tab-database.tsx` | Context (backup-transfer) 1-214 | Screen · `DatabaseBackupSettings`, `SampleDataPurgePanel`, `scopeName` |
| `web/tests/backend/database-backup.spec.ts` | Context (backup-transfer) 1-86 | Browser scenarios · `${scope}: encrypted file roundtrip requires both UI confirmations`, `backupPassword`, `login` |

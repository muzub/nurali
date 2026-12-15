# Encrypted database export and import review

Backup & recovery · stage 10 · 17 files · 2907 LOC (2878 primary) · 6 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [backup-artifact-integrity](backup-artifact-integrity.md), [operations-health-maintenance](operations-health-maintenance.md)

## Behavior and critical flows [LOCK]


### Settings and access

- Database settings visible to UI role `super` ONLY IF demo mode is off. Load Capabilities. Available scope choices are workspace and, IF server_allowed, server. Guard duplicate actions and show action errors. Export requires current password AND matching backup password pair, minimum 12 characters -> download .tautan-db -> clear fields. `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings` `web/src/lib/ops-api.ts -> exportDatabaseBackup`
- Client export, inspect and restore requests have a 120000 ms timeout. The preview accepts admin_accounts as a list OR null. `web/src/lib/ops-api.ts -> exportDatabaseBackup` `web/src/lib/ops-api.ts -> inspectDatabaseBackup` `web/src/lib/ops-api.ts -> restoreDatabaseBackup` `web/src/lib/ops-api.ts -> DatabaseBackupPreview`
- All six routes require a session, use no-store and request 5 minute read/write deadlines. Missing authentication -> 401 UNAUTHORIZED. Require built-in super_admin AND nonempty SessionID else 403 FORBIDDEN. Actor = {UserID:UUID, WorkspaceID:UUID, SessionID:string}. POSTs share 12 requests/min per user. Limit OR limiter error -> 429 RATE_LIMITED. GET AND DELETE exempt. `internal/platform/http/database_backup_handler.go -> actor` `internal/dbbackup/archive.go -> Actor`
- Service scope check -> require nonzero actor IDs, session, scope in `workspace|server`, active user AND active super_admin membership in current nonsample workspace. Server additionally requires IsServerSuperAdmin. PostgreSQL pool absent OR configured key material shorter than 32 bytes -> GET 200 Capabilities with available=false, server_allowed=false AND max_bytes=134217728, writes ErrUnavailable. Otherwise GET authorizes workspace and reports server_allowed from server check. `internal/dbbackup/service.go -> authorize` `internal/dbbackup/service.go -> NewService` `internal/dbbackup/service.go -> Capabilities` `internal/platform/http/database_backup_handler.go -> HandleCapabilities`
- Export AND final restore require successful current account password verification after JSON decode. Missing verifier OR failed check -> 403 PASSWORD_REQUIRED. Import review uses a separate backup password. Malformed export JSON -> 400 INVALID_INPUT. Invalid confirm/restore JSON -> ErrConfirmation. Invalid import UUID on confirm, restore OR cancel -> ErrExpired. `internal/platform/http/database_backup_handler.go -> reauthenticate` `internal/platform/http/database_backup_handler.go -> HandleExport` `internal/platform/http/database_backup_handler.go -> HandleInspect` `internal/platform/http/database_backup_handler.go -> HandleConfirm` `internal/platform/http/database_backup_handler.go -> HandleRestore` `internal/platform/http/database_backup_handler.go -> HandleCancel`

### Catalog and snapshot

- Workspace replaces only content tables in original workspace. Include projects, project_memberships, assets, response_presentations, datasets, option_lists, member_profile_policies, member_profile_versions, member_profile_option_lists, member_profiles, member_service_grants, submissions, submission_clarifications, submission_discussion_messages, microsite_media, file_assets, file_asset_shares, file_asset_usages, document_templates, issued_documents, traffic_events by workspace_id. Include asset_drafts, asset_published_versions, page_stage_tags, uploaded_files, microsite_block_clicks via asset, dataset_versions via dataset, dataset_rows via version, submission_notes and action_token_uses via submission. `internal/dbbackup/catalog.go -> contentTables` `internal/dbbackup/catalog.go -> tables` `internal/dbbackup/service.go -> predicate`
- Server includes all workspace content across workspaces plus workspaces, users, password_credentials, workspace_features, roles, role_permissions, memberships and audit_events. Both scopes include ONLY undeleted uploads linked to submission OR clarification. Include undeleted media OR deleted media still referenced by active publication avatar, background, block media, poster OR slide. `internal/dbbackup/catalog.go -> fullPrefix` `internal/dbbackup/catalog.go -> tables` `internal/dbbackup/catalog.go -> activeOrPublishedMediaFilter` `internal/dbbackup/service.go -> predicate`
- Export -> acquire single crypto slot OR context cancellation -> repeatable-read -> authorize selected scope -> require max migration version = SchemaVersion -> snapshot -> bind protected answers to server PIN key ID -> capture attachment bytes -> validate -> Encode -> 200 application/octet-stream with byte length AND attachment `tautan-{scope}-{UTC yyyyMMdd-HHmmss}.tautan-db`. Missing portable storage, unreadable attachments OR size mismatch abort. `internal/dbbackup/service.go -> Export` `internal/dbbackup/service.go -> slot` `internal/platform/http/database_backup_handler.go -> HandleExport`
- Each tables entry is table name -> array of complete database row JSON objects. Snapshot scans in catalog order, rows ordered by JSONB text. Fingerprint = hex SHA256(concatenate for each table: name + NUL + each raw row + NUL). Counts per table = row count. Reject >200000 rows OR >134217728 raw row bytes. `internal/dbbackup/service.go -> snapshot` `internal/dbbackup/service.go -> counts` `internal/dbbackup/archive.go -> maxRows` `internal/dbbackup/archive.go -> MaxArchiveBytes`
- Estimate size = sum(raw row length + 1) + sum(4 * ceil(blob bytes / 3) + 160), shared across uploads, media AND file assets. Reject above 134217728 - 64. Require readable media/file assets with positive declared size matching bytes. Clear storage paths AND stored names including file thumbnail path. Blob.data is JSON base64. `internal/dbbackup/service.go -> Export` `internal/dbbackup/fileassets.go -> fileAssetRecord` `internal/dbbackup/fileassets.go -> captureFileAssets` `internal/dbbackup/media.go -> mediaRecord` `internal/dbbackup/media.go -> captureMedia` `internal/dbbackup/archive.go -> Blob`
- Password length 12..1024 bytes inclusive. Encode v2 JSON <= 134217728 - 64 bytes. Format = ASCII `TAUTAN-DB-1` + LF (magic), random 16-byte salt, random GCM nonce, authenticated ciphertext with tag. Key = Argon2id(password, salt, 3 iterations, 65536 KiB, parallelism 1, 32 bytes). AES-GCM uses magic as associated data. Decode rejects file >134217728 bytes, wrong magic, length < magic length + 44, wrong password, failed authentication, unknown envelope fields OR trailing JSON, then validates archive. `internal/dbbackup/archive.go -> magic` `internal/dbbackup/archive.go -> Encode` `internal/dbbackup/archive.go -> Decode` `internal/dbbackup/archive.go -> encrypt` `internal/dbbackup/archive.go -> decrypt` `internal/dbbackup/service.go -> Export`

### Compatibility and row validation

- Require version 1 OR 2, nonzero workspace UUID and creation timestamp, known scope, nonnil tables. Schema = current migration version OR explicit predecessor. For current 1..14 allow 1 through current-1 plus set H={38,39,53..58}. For 18..21 allow 14 through current-1 plus H. For 46..50 allow 38,39. For 51..52 also allow 50 through current-1. For 53 allow 38,39,52. For 54..58 allow 38,39 and 53 through current-1. All other current versions require equality. NEVER infer transitive compatibility. `internal/dbbackup/archive.go -> SchemaVersion` `internal/dbbackup/catalog.go -> archiveSchemaAccepted` `internal/dbbackup/catalog.go -> archivePredecessorAllowlist` `internal/dbbackup/catalog.go -> validateArchive`
- IF v1 THEN fill the five absent member tables with empty arrays. Fill absent microsite_media for schemas 2..46, clarification/discussion tables for 2..53, file asset trio for <7 OR >=38, document pair for <11 OR >=38. IF schema differs THEN fill missing page_stage_tags, draft stage_tag_revision=1, submission is_sample and collection_only=false and tracking token/subject hashes empty. `internal/dbbackup/catalog.go -> validateArchive` `internal/dbbackup/catalog.go -> memberTables`
- For predecessor rows supply absent document template letterhead_source/date_locale/purpose empty and required_fields=[], option list publication={}, note audience=internal and attachments=[], workspace ticket_sla_calendar/asset_settings/document_settings={}, timezone=Asia/Jakarta and feature updated_at=1970-01-01T00:00:00Z. Schemas 2..55 get absent workspace message_templates={}. `internal/dbbackup/catalog.go -> validateArchive`
- Schemas 2..56 fill absent clarification criterion_ids=[], submission review_revision=review_data_revision=1, review_checks=[], review_reason empty. Derive absent review_stage from received -> approved/rejected if status matches, reviewed -> in_review, honor approved/rejected workflow category. Pending clarification overrides nonterminal stage -> waiting_for_sender. `internal/dbbackup/catalog.go -> validateArchive`
- Require exact catalog, nonempty JSON objects with exact current column names, bounded total rows, in-scope workspace IDs AND referenced parent IDs in archive. Member-option and grant-member references must share workspace. Dashboard widgets must validate against current draft fields and versioned publication schemas. Validate ownership. Server requires workspace AND active super_admin membership linked to active user with email. Built-in roles cannot carry workspace_id. `internal/dbbackup/catalog.go -> validateArchive` `internal/dbbackup/catalog.go -> adminAccounts` `internal/dbbackup/dashboard.go -> validateDashboardConfigurations` `internal/dbbackup/service.go -> validateColumns`
- One Blob per uploaded_files, microsite_media OR file_assets row, keyed by table AND nonzero file_id. Empty table means uploaded_files. Reject missing, duplicate OR extra identity, mismatched hex SHA256 OR size >10 MiB for uploads, >128 MiB for media/file assets. `internal/dbbackup/catalog.go -> validateArchive` `internal/dbbackup/archive.go -> digest`

### Import state machine

- Settings -> select maintenance scope -> request maintenance when off -> wait for active server OR active workspace for workspace choice -> select .tautan-db and backup password -> inspect. HTTP multipart requires exactly one nonempty file part `file` with filename AND `backup_password` without filename. Cap body at 129 MiB, file at 128 MiB, password at 1024 bytes. Unknown parts ignored. Missing password reaches Decode as empty. Duplicate file OR password parts OR malformed body -> ErrInvalid. Single handler upload slot occupied -> 429 BACKUP_BUSY. `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings` `internal/platform/http/database_backup_handler.go -> HandleInspect` `internal/platform/http/database_backup_handler.go -> readBackupUpload` `internal/platform/http/database_backup_handler.go -> NewDatabaseBackupHandler`
- Inspect -> authorize workspace -> crypto slot -> hash encrypted upload -> Decode -> IF pin_key_id present require local match -> repeatable-read -> authorize archive scope -> validate workspace accounts, columns, built-in roles AND live migration version -> current snapshot. Workspace requires original workspace AND every referenced owner_id, updated_by, published_by, author_id, created_by, officer_user_id, user_id and issued_by still a member. IF v1 AND any current member table nonempty THEN ErrMemberBackupIncomplete. `internal/dbbackup/service.go -> Inspect` `internal/dbbackup/service.go -> validateWorkspaceAccounts` `internal/dbbackup/service.go -> slot`
- [INTENTIONAL_RULE] A new review invalidates older open reviews for that user across sessions and workspaces. `internal/dbbackup/service.go -> Inspect`
- Stage key = SHA256(`tautan-database-import-stage-v1:` + server key material). Seal normalized archive with AES-GCM, AAD = `userID:workspaceID:sessionID:reviewID`. Delete expired stages AND this user's review OR confirmed stages -> insert review with new UUID, file digest, fingerprint AND expiry now + 15 minutes -> commit -> 200 Preview including imported and current counts, admin emails and member_data_missing for v1. `internal/dbbackup/service.go -> NewService` `internal/dbbackup/service.go -> aad` `internal/dbbackup/archive.go -> encrypt` `internal/dbbackup/service.go -> Inspect` `internal/dbbackup/catalog.go -> adminAccounts`
- `database_backup_imports{id:UUID,workspace_id:UUID,user_id:UUID,session_id:text,scope:text,state:review|confirmed|completed|cancelled,payload:bytes,file_sha256:text,current_fingerprint:text,confirmation_hash:text?,created_at:timestamp=now,expires_at:timestamp,completed_at:timestamp?}`. Cleanup deletes expires_at < now immediately and every minute with 10 second timeout. Locked reads require matching actor triple AND id, now < expiry AND state != cancelled. `migrations/000001_initial_schema.up.sql -> database_backup_imports` `internal/dbbackup/service.go -> RunCleanup` `internal/dbbackup/service.go -> readStage`
- Preview -> acknowledge consequences -> confirm with acknowledged=true AND exact ciphertext sha256 -> lock review -> require state review AND hash match -> reauthorize scope -> token = hex(32 random bytes) -> store SHA256 hex of token text and state confirmed -> commit -> 200 `{confirmation_token:string}`. Replay fails. UI clears first acknowledgement. `internal/dbbackup/service.go -> Confirm` `internal/dbbackup/archive.go -> digest` `internal/platform/http/database_backup_handler.go -> HandleConfirm` `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings`
- Second acknowledgement AND exact phrase `RESTORE WORKSPACE` OR `RESTORE SERVER` matching scope, current password, token AND active maintenance for preview scope -> request restore. Success 200 `{restored:true,sign_in_required:true}` -> sign in. Network uncertainty OR IMPORT_UNCONFIRMED -> require check before retry. Other 409/410 except MAINTENANCE_REQUIRED -> discard review. Always clear restore password. `internal/dbbackup/archive.go -> ConfirmationPhrase` `internal/platform/http/database_backup_handler.go -> HandleRestore` `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings`
- Cancel -> scoped by review UUID, user, workspace AND session. For review OR confirmed -> cancelled, empty payload and NULL confirmation hash. No row match still 204. No scope reauthorization beyond handler gate for DELETE. `internal/platform/http/database_backup_handler.go -> HandleCancel` `internal/dbbackup/service.go -> Cancel` `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings`

### Shared failures

- Upload scanner errors follow the shared scan handler first. Other failures fall through to 500 BACKUP_FAILED unless classified below. Mapped service errors retain their error text. `internal/platform/http/database_backup_handler.go -> backupError`
- 403 FORBIDDEN -> ErrForbidden. 409 MAINTENANCE_REQUIRED -> ErrMaintenance. 409 IMPORT_CONFLICT -> ErrConflict OR ErrMemberBackupIncomplete. 409 CONFIRMATION_REQUIRED -> ErrConfirmation. 410 IMPORT_EXPIRED -> ErrExpired. `internal/platform/http/database_backup_handler.go -> backupError` `internal/dbbackup/archive.go -> ErrConflict` `internal/dbbackup/service.go -> ErrMaintenance`
- 400 INVALID_BACKUP -> ErrInvalid. 413 BACKUP_TOO_LARGE -> ErrLimit. 422 INCOMPATIBLE_BACKUP -> ErrSchema OR ErrScope OR ErrPINKey. 503 DATABASE_UNAVAILABLE -> ErrUnavailable. 503 IMPORT_UNCONFIRMED -> ErrUnconfirmed. `internal/platform/http/database_backup_handler.go -> backupError` `internal/dbbackup/archive.go -> ErrInvalid` `internal/dbbackup/archive.go -> ErrUnconfirmed`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/database-backups` | session | — | 200 result | `internal/platform/http/server.go -> GET /api/v1/database-backups` `internal/platform/http/database_backup_handler.go -> HandleCapabilities` |
| [REDESIGN_CANDIDATE] `POST /api/v1/database-backups/export` | session | {scope:Scope, password:string, backup_password:string} | 200 | `internal/platform/http/server.go -> POST /api/v1/database-backups/export` `internal/platform/http/database_backup_handler.go -> HandleExport` |
| [REDESIGN_CANDIDATE] `POST /api/v1/database-backups/imports` | session | — | 200 result | `internal/platform/http/server.go -> POST /api/v1/database-backups/imports` `internal/platform/http/database_backup_handler.go -> HandleInspect` |
| [REDESIGN_CANDIDATE] `POST /api/v1/database-backups/imports/{id}/confirm` | session | {sha256:string, acknowledged:boolean} | 200 {confirmation_token} | `internal/platform/http/server.go -> POST /api/v1/database-backups/imports/{id}/confirm` `internal/platform/http/database_backup_handler.go -> HandleConfirm` |
| [REDESIGN_CANDIDATE] `POST /api/v1/database-backups/imports/{id}/restore` | session | {confirmation_token:string, phrase:string, acknowledged:boolean, password:string} | 200 {restored, sign_in_required} | `internal/platform/http/server.go -> POST /api/v1/database-backups/imports/{id}/restore` `internal/platform/http/database_backup_handler.go -> HandleRestore` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/database-backups/imports/{id}` | session | — | 204 | `internal/platform/http/server.go -> DELETE /api/v1/database-backups/imports/{id}` `internal/platform/http/database_backup_handler.go -> HandleCancel` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleExport | 400 `INVALID_INPUT` — Invalid backup request | `internal/platform/http/database_backup_handler.go -> HandleExport` |
| HandleInspect | 429 `BACKUP_BUSY` — A backup file is already being inspected. Try again shortly | `internal/platform/http/database_backup_handler.go -> HandleInspect` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Blob` `{table?:string, file_id:UUID, sha256:string, data:byte[]}` `internal/dbbackup/archive.go -> Blob`
- `Archive` `{version:int, schema:int, scope:Scope, workspace_id:UUID, workspace_name:string, pin_key_id?:string, created_at:timestamp, tables:map[string][]RawMessage, files:Blob[]}` `internal/dbbackup/archive.go -> Archive`
- `Capabilities` `{available:boolean, server_allowed:boolean, max_bytes:int64}` `internal/dbbackup/archive.go -> Capabilities`
- `Preview` `{id:UUID, scope:Scope, workspace_name:string, created_at:timestamp, expires_at:timestamp, sha256:string, counts:map[string]int, current_counts:map[string]int, admin_accounts:string[], member_data_missing?:boolean}` `internal/dbbackup/archive.go -> Preview`

## Owner decisions

- [LEGACY_QUIRK] UI length checks characters while archive logic counts bytes. Multibyte passwords can exceed the server limit. `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings` `internal/dbbackup/archive.go -> Encode`
- [REDESIGN_CANDIDATE] UI gates inspection on maintenance. Inspection itself performs no maintenance check. `web/src/views/settings/tab-database.tsx -> DatabaseBackupSettings` `internal/dbbackup/service.go -> Inspect`

## Acceptance scenarios

- [LOCK] [BACKUP-TRANSFER-001](../fixtures/backup-transfer.json) · Reject non-super administrator · `internal/platform/http/database_backup_handler.go -> actor`
  - Given `{"authenticated":true,"role":"admin"}`
  - When `{"method":"GET"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-002](../fixtures/backup-transfer.json) · Report unavailable service · `internal/dbbackup/service.go -> Capabilities`
  - Given `{"actor":"super_admin","pool":false}`
  - When `{"operation":"capabilities"}`
  - Then `200` · result `{"available":false,"server_allowed":false,"max_bytes":134217728}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-003](../fixtures/backup-transfer.json) · Reject competing inspection · `internal/platform/http/database_backup_handler.go -> HandleInspect`
  - Given `{"actor":"super_admin","slot":"occupied"}`
  - When `{"method":"POST"}`
  - Then `429` · result `{"code":"BACKUP_BUSY"}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-004](../fixtures/backup-transfer.json) · Oversized archive · `internal/dbbackup/archive.go -> Decode`
  - Given `{"actor":"super_admin"}`
  - When `{"bytes":134217729}`
  - Then `413` · result `{"code":"BACKUP_TOO_LARGE"}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-005](../fixtures/backup-transfer.json) · Short backup password · `internal/dbbackup/archive.go -> Encode`
  - Given `{"archive":"valid"}`
  - When `{"passwordBytes":11}`
  - Then `400` · result `{"code":"INVALID_BACKUP"}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-006](../fixtures/backup-transfer.json) · Protect present member data · `internal/dbbackup/service.go -> Inspect`
  - Given `{"memberRows":1,"authorized":true}`
  - When `{"version":1}`
  - Then `409` · result `{"code":"IMPORT_CONFLICT"}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-007](../fixtures/backup-transfer.json) · Confirm the reviewed file · `internal/dbbackup/service.go -> Confirm`
  - Given `{"state":"review","matchingActor":true,"unexpired":true}`
  - When `{"acknowledged":true,"hashMatches":true}`
  - Then `200` · result `{"state":"confirmed","tokenHexLength":64}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-008](../fixtures/backup-transfer.json) · Prevent confirmation replay · `internal/dbbackup/service.go -> Confirm`
  - Given `{"state":"confirmed","matchingActor":true,"unexpired":true}`
  - When `{"acknowledged":true,"hashMatches":true}`
  - Then `409` · result `{"code":"CONFIRMATION_REQUIRED"}` · effects `[]`
- [LOCK] [BACKUP-TRANSFER-009](../fixtures/backup-transfer.json) · Cancel matching review · `internal/dbbackup/service.go -> Cancel`
  - Given `{"matchingActor":true,"state":"review"}`
  - When `{"operation":"cancel"}`
  - Then `204` · result `{"state":"cancelled","payloadBytes":0,"confirmation_hash":null}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/dbbackup/archive.go` | Primary 1-174 | Domain rules · `Scope`, `Actor`, `Blob` |
| `internal/dbbackup/capture_size_test.go` | Primary 1-70 | Go checks · `TestCaptureMediaAndFileAssetsShareArchiveSizeCounter`, `stubMediaStorage`, `stubMediaStorage.Save` |
| `internal/dbbackup/catalog.go` | Primary 1-525 | Domain rules · `tableSpec`, `tables`, `rows` |
| `internal/dbbackup/dashboard.go` | Primary 1-37 | Domain rules · `validateDashboardConfigurations` |
| `internal/dbbackup/fileassets.go` | Primary 1-141 | Domain rules · `fileAssetRecord`, `Service.captureFileAssets`, `Service.stageFileAssets` |
| `internal/dbbackup/media.go` | Primary 1-117 | Domain rules · `mediaRecord`, `Service.captureMedia`, `Service.stageMedia` |
| `internal/dbbackup/media_integration_test.go` | Primary 1-86 | Go checks · `TestReview2110EncryptedBackupRestoresMicrositeBytes` |
| `internal/dbbackup/service.go` | Primary 1-536 | Domain rules · `Service`, `Service.SetUploadScanner`, `Service.SetMediaStorage` |
| `internal/dbbackup/service_test.go` | Primary 1-466 | Go checks · `TestArchiveEncryptionAndValidation`, `TestArchivePredecessorSchemasAreExplicitlyAllowlisted`, `TestStageCipherBindsSessionAndFile` |
| `internal/platform/http/database_backup_handler.go` | Primary 1-283 | HTTP handling · `databaseBackupAPI`, `passwordVerifier`, `DatabaseBackupHandler` |
| `internal/platform/http/database_backup_handler_test.go` | Primary 1-85 | Go checks · `TestBackupInspectReadsLargeMultipartWithoutTempStorage`, `TestDatabaseBackupHandlerRequiresBuiltinSuperAdminAndPassword`, `TestDatabaseBackupHTTPErrorClassification` |
| `internal/platform/http/server.go` | Primary 155-163 | HTTP handling · `GET /api/v1/database-backups`, `POST /api/v1/database-backups/export`, `POST /api/v1/database-backups/imports` |
| `migrations/000001_initial_schema.up.sql` | Primary 337-359 | Schema change · `database_backup_imports` |
| `web/src/lib/ops-api.ts` | Primary 57-82 | Client API · `DatabaseBackupScope`, `DatabaseBackupCapabilities`, `DatabaseBackupPreview` |
| `web/src/views/settings/tab-database.tsx` | Primary 1-214 | Screen · `DatabaseBackupSettings`, `SampleDataPurgePanel`, `scopeName` |
| `web/tests/backend/database-backup.spec.ts` | Primary 1-86 | Browser scenarios · `${scope}: encrypted file roundtrip requires both UI confirmations`, `backupPassword`, `login` |
| `internal/backup/restore_persistence.go` | Context (backup-restore) 1-29 | Persistence · `PersistSignedRestoreAudit` |

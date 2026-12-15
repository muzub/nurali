# Workspace imports, governance controls and factory reset

Operations & governance · stage 9 · 16 files · 2981 LOC (2981 primary) · 3 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [governance-recycle-bin](governance-recycle-bin.md)

## Behavior and critical flows [LOCK]


### Import screen and sample formats

- Authenticated staff download a CSV, choose users or master data, paste or load rows -> preview -> resolve row errors -> commit. Missing session -> 401 UNAUTHORIZED. Governance responses use no-store. `internal/platform/http/server.go -> HandleGetSampleCSV` `internal/platform/http/governance_handler.go -> HandlePreviewStaging` `internal/platform/http/governance_handler.go -> HandleCommitStaging` `web/src/views/governance.tsx -> GovernanceView`
- GET samples/{entity} with no body -> 200 UTF-8 CSV attachment sample_{lowercase trimmed entity}_template.csv. Unsupported -> 400 INVALID_ENTITY. Case-insensitive groups and header order follow. `internal/platform/http/governance_handler.go -> HandleGetSampleCSV` `internal/governance/parser.go -> GetSampleCSV`
- users OR user OR staf -> name,email,role_id,project_slugs,color. masters OR master OR masterdata OR lookup -> nim_nik,nama_lengkap,program_studi,status_aktif. submissions OR submission OR responses -> serial,submitted_at,status,nama_lengkap,nomor_telepon,catatan. [INTENTIONAL_RULE] Lookup alias and submission samples have no matching import mode. `internal/governance/parser.go -> GetSampleCSV` `internal/governance/bulk.go -> CommitBulk`

### Staging and commit

- POST preview requires admin OR super_admin OR create OR edit and nonblank trimmed lowercase entity. Multipart total <=15 MiB with entity string AND file. Invalid form or oversize -> 400 INVALID_FORM, missing file -> FILE_REQUIRED, read failure -> FILE_READ_ERROR. JSON alternative `{entity:string,rows?:string[][],raw_csv?:string}`. Nonempty rows win ELSE require nonblank raw_csv ELSE 400 DATA_REQUIRED. Invalid JSON -> 400 INVALID_JSON. `internal/governance/service.go -> ValidateStaging` `internal/platform/http/governance_handler.go -> HandlePreviewStaging`
- CSV parse -> strip UTF-8 BOM, reject blank input. Count unquoted separators on first record, ignoring escaped quotes. IF tabs exceed both others THEN tab ELSE IF semicolons exceed commas THEN semicolon ELSE comma. Strict quoted values allow embedded newlines, ignore # comments, allow variable widths and trim cells. Parse failure -> 400 PARSE_ERROR. `internal/governance/parser.go -> SniffDelimiter` `internal/governance/parser.go -> ParseRFC4180` `internal/platform/http/governance_handler.go -> HandlePreviewStaging`
- Validate header + 1..5000 data rows. Trim and lowercase headers, reject blank or duplicate headers. Users require name and email columns, nonblank name, parseable email unique after trimming and lowercasing, role_id cannot be super or super_admin. Masters require >=2 columns with nonempty unique trimmed first-column keys. Structural or unsupported entity error -> 400 VALIDATION_ERROR. Denied -> 403 FORBIDDEN. `internal/governance/service.go -> ValidateStaging` `internal/governance/remediation_parser_test.go -> TestReview2110StagingMixedCaseHeadersAndFullRows` `internal/platform/http/governance_handler.go -> HandlePreviewStaging`
- 200 StagingReport even with row errors. First data row = 2. Map headers to values, missing cells become empty strings. Count invalid rows once even with multiple errors. First 100 data rows only in preview_data. Screen blocks empty preview, invalid_rows >0 OR changed target. Parse full input again with normalized headers for commit, missing cells empty. Masters require one active project and title. `internal/governance/model.go -> StagingReport` `internal/governance/model.go -> RowError` `internal/governance/remediation_parser_test.go -> TestReview2110StagingMixedCaseHeadersAndFullRows` `web/src/views/governance.tsx -> GovernanceView`
- POST commit accepts BulkCommitRequest JSON independent of preview. Require admin OR super_admin twice (session and current membership). Entity lowercased. Rows 1..5000 maps. auto_account MUST be false or absent. Use invitations for login. Invalid JSON -> 400 INVALID_JSON. Authorization -> 403 FORBIDDEN. Other failures -> 400 COMMIT_FAILED. `internal/platform/http/governance_handler.go -> HandleCommitStaging` `internal/governance/service.go -> CommitBulk` `internal/governance/bulk.go -> CommitBulk`
- users OR user OR staf -> require exact string keys name and email. Trim name (nonempty), trim and lowercase email, require parsed address equals input AND unique per batch. Trim optional role_id default content_editor. Require global or current workspace role, NEVER super_admin. Insert fresh user and membership. Existing account rejects whole batch. Sample project_slugs/color do not grant access. Result imported=created=row count. `internal/governance/bulk.go -> CommitBulk`
- masters OR master OR masterdata -> require master permission AND enabled master feature (default true) AND nonzero project_id UUID with nonarchived workspace access AND nonblank title. columns default sorted first row keys. key_column defaults first column. Require string in every selected cell. Create dataset with empty description through dataset validation. imported=row count, created=1. `internal/governance/bulk.go -> CommitBulk` `internal/governance/access.go -> checkProject`
- All rows AND bulk_import_committed audit event commit atomically. Any failure rolls back. 200 BulkCommitResult echoes entity, updated=skipped=0. UI clears input and report after success. `internal/governance/bulk.go -> CommitBulk` `internal/governance/access.go -> governanceAudit` `internal/platform/http/governance_handler.go -> HandleCommitStaging` `web/src/views/governance.tsx -> GovernanceView`

### Governance recycle-bin HTTP behavior

- GET list filters by optional module, cursor and project_id. Malformed project_id silently drops project filter. 200 RecycleBinPage, 403 FORBIDDEN denied, 500 INTERNAL_ERROR on other failures. Restore POST requires module and id, no body. Purge POST additionally requires super_admin and `{confirmation_phrase:string}` trimmed to exact "PERMANENT DELETE". UI also requires acknowledgment. `internal/platform/http/governance_handler.go -> HandleListRecycleBin` `internal/platform/http/governance_handler.go -> HandleRestoreRecycleItem` `internal/platform/http/governance_handler.go -> HandlePurgeRecycleItem` `internal/governance/service.go -> PurgeRecycleItem` `web/src/views/governance.tsx -> GovernanceView`
- Mutations require session, 200 `{success:true,message:string}`. Missing module or id -> 400 INVALID_PATH, malformed purge JSON -> 400 INVALID_JSON, wrong phrase -> 400 PHRASE_MISMATCH, permission failure -> 403 FORBIDDEN, otherwise 400 RESTORE_FAILED or PURGE_FAILED. [LEGACY_QUIRK] Restore message says active even for assets restored Inactive. `internal/platform/http/governance_handler.go -> HandleRestoreRecycleItem` `internal/platform/http/governance_handler.go -> HandlePurgeRecycleItem` `internal/governance/remediation_integration_test.go -> TestReview2110RecyclePaginationAndProjectFilter`

### Factory reset

- POST factory-reset requires super_admin in session AND current membership and FactoryResetRequest JSON. Trim phrase, accept "RESET MY WORKSPACE DATA" OR "FACTORY RESET". UI accepts first only. Verify current password. Invalid JSON -> 400 INVALID_JSON, unauthorized role -> 403 FORBIDDEN, wrong phrase -> 400 PHRASE_MISMATCH, bad password OR missing identity service -> 401 INVALID_PASSWORD. Other failure -> 500 RESET_FAILED. `internal/governance/service.go -> FactoryReset` `internal/governance/bulk.go -> FactoryReset` `internal/platform/http/governance_handler.go -> HandleFactoryReset` `web/src/views/governance.tsx -> GovernanceView`
- Transaction in current workspace -> queue cleanup for uploads, microsite media, files AND thumbnails -> unpin profile policy revision -> delete member profiles, policies, file assets, email queue, governance snapshots, projects and memberships EXCEPT actor membership -> create General project and assign actor -> revoke ALL workspace sessions -> audit factory_reset_executed -> commit. Failure rolls back. Return 200 `{success:true,message:"Workspace successfully reset to pristine factory state"}`. `internal/governance/bulk.go -> FactoryReset` `internal/platform/http/governance_handler.go -> HandleFactoryReset`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/governance/samples/{entity}` | session | {entity} | 200 CSV attachment | `internal/platform/http/server.go -> GET /api/v1/governance/samples/{entity}` `internal/platform/http/governance_handler.go -> HandleGetSampleCSV` |
| [REDESIGN_CANDIDATE] `POST /api/v1/governance/staging/preview` | session + admin OR create OR edit | {entity:string,raw_csv?:string,rows?:string[][]} OR multipart entity and file | 200 StagingReport | `internal/platform/http/server.go -> POST /api/v1/governance/staging/preview` `internal/platform/http/governance_handler.go -> HandlePreviewStaging` |
| [REDESIGN_CANDIDATE] `POST /api/v1/governance/staging/commit` | session + admin | BulkCommitRequest | 200 BulkCommitResult | `internal/platform/http/server.go -> POST /api/v1/governance/staging/commit` `internal/platform/http/governance_handler.go -> HandleCommitStaging` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetSampleCSV | 400 `INVALID_ENTITY` — invalid entity | `internal/platform/http/governance_handler.go -> HandleGetSampleCSV` |
| HandlePreviewStaging | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_FORM` — Failed to parse multipart form<br>400 `FILE_REQUIRED` — CSV file is required<br>400 `FILE_READ_ERROR` — Failed to read file<br>400 `PARSE_ERROR` — parse error<br>400 `INVALID_JSON` — Invalid JSON payload<br>400 `DATA_REQUIRED` — Either 'raw_csv' or 'rows' must be provided<br>403 `FORBIDDEN` — forbidden<br>400 `VALIDATION_ERROR` — domain validation fails | `internal/platform/http/governance_handler.go -> HandlePreviewStaging` |
| HandleCommitStaging | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_JSON` — Invalid JSON payload<br>403 `FORBIDDEN` — forbidden<br>400 `COMMIT_FAILED` — commit failed | `internal/platform/http/governance_handler.go -> HandleCommitStaging` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `RowError` `{row:int, column:string, value:string, message:string}` `internal/governance/model.go -> RowError`
- `StagingReport` `{entity:string, total_rows:int, valid_rows:int, invalid_rows:int, warnings:int, headers:string[], errors:RowError[], preview_data:map[string]any[]}` `internal/governance/model.go -> StagingReport`
- `BulkCommitRequest` `{project_id:UUID, title:string, key_column:string, columns:string[], entity:string, auto_account:boolean, rows:map[string]any[]}` `internal/governance/model.go -> BulkCommitRequest`
- `BulkCommitResult` `{entity:string, imported:int, updated:int, created:int, skipped:int}` `internal/governance/model.go -> BulkCommitResult`
- `RecycleItem` `{id:string, origin_module:string, title:string, slug?:string, project_id?:UUID or null, project_name?:string, project_color?:string, deleted_at:timestamp, deleted_by?:UUID or null, deleted_name?:string, deleted_by_name?:string, purge_after?:timestamp or null, responses:int, attachments:int, child_count:int, can_restore:boolean, can_purge:boolean}` `internal/governance/model.go -> RecycleItem`
- `RecycleBinPolicy` `{auto_purge:boolean, retention_days:int, updated_at?:timestamp or null}` `internal/governance/model.go -> RecycleBinPolicy`
- `RecycleBinPage` `{items:RecycleItem[], next_cursor?:string, policy:RecycleBinPolicy, can_manage_policy:boolean, total_count:int}` `internal/governance/model.go -> RecycleBinPage`
- `SnapshotMeta` `{id:UUID, workspace_id:UUID, created_by?:UUID or null, creator_name?:string, kind:string, format:string, filename:string, size_bytes:int64, table_count:int, record_count:int64, sha256:string, status:string, notes:string, created_at:timestamp}` `internal/governance/model.go -> SnapshotMeta`
- `SnapshotStatus` `{database_engine:string, last_snapshot_at?:timestamp or null, last_snapshot_meta?:SnapshotMeta or null, scheduled_enabled:boolean, schedule_cron:string, next_scheduled_at:timestamp, backup_retention_days:int, health:string, recent_snapshots:SnapshotMeta[]}` `internal/governance/model.go -> SnapshotStatus`
- `FactoryResetRequest` `{password:string, phrase:string}` `internal/governance/model.go -> FactoryResetRequest`

## Owner decisions

- [LEGACY_QUIRK] Preview accepts parsed addresses that commit can reject. Commit requires a bare address. `internal/governance/service.go -> ValidateStaging` `internal/governance/bulk.go -> CommitBulk`
- [REDESIGN_CANDIDATE] Browser offers one reset phrase but the server also accepts FACTORY RESET. `internal/governance/service.go -> FactoryReset` `web/src/views/governance.tsx -> GovernanceView`

## Acceptance scenarios

- [LOCK] [GOVERNANCE-LIFECYCLE-001](../fixtures/governance-lifecycle.json) · Mixed-case import exceeds visible preview · `internal/governance/remediation_parser_test.go -> TestReview2110StagingMixedCaseHeadersAndFullRows`
  - Given `{"role":"admin"}`
  - When `{"entity":"masters","headers":["Key","Title"],"uniqueRows":101}`
  - Then `200` · result `{"previewLength":100,"valid_rows":101,"headers":["key","title"]}` · effects `[]`
- [LOCK] [GOVERNANCE-LIFECYCLE-002](../fixtures/governance-lifecycle.json) · Master dataset created from all rows · `internal/governance/bulk.go -> CommitBulk`
  - Given `{"role":"admin","master":true,"projectActive":true}`
  - When `{"entity":"masters","rowCount":101,"title":"Catalog","project_id":"01112233-4455-4677-8899-aabbccddeeff"}`
  - Then `200` · result `{"created":1,"imported":101,"updated":0,"skipped":0}` · effects `[]`
- [LOCK] [GOVERNANCE-LIFECYCLE-003](../fixtures/governance-lifecycle.json) · Too many records · `internal/governance/bulk.go -> CommitBulk`
  - Given `{"role":"admin"}`
  - When `{"entity":"users","rowCount":5001}`
  - Then `400` · result `{"code":"COMMIT_FAILED"}` · effects `[]`
- [LOCK] [GOVERNANCE-LIFECYCLE-004](../fixtures/governance-lifecycle.json) · Reject privileged role · `internal/governance/bulk.go -> CommitBulk`
  - Given `{"role":"super_admin"}`
  - When `{"entity":"users","rows":[{"name":"Example","email":"tester@example.invalid","role_id":"super_admin"}]}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [GOVERNANCE-LIFECYCLE-005](../fixtures/governance-lifecycle.json) · Conflicting existing account rolls back · `internal/governance/bulk.go -> CommitBulk`
  - Given `{"role":"admin","existingAtRow":3}`
  - When `{"entity":"users","rowCount":2}`
  - Then `400` · result `{"code":"COMMIT_FAILED","committed":0}` · effects `[]`
- [LOCK] [GOVERNANCE-LIFECYCLE-006](../fixtures/governance-lifecycle.json) · Wrong phrase for governance · `internal/governance/service.go -> PurgeRecycleItem`
  - Given `{"role":"super_admin"}`
  - When `{"confirmation_phrase":"DELETE PERMANENTLY"}`
  - Then `400` · result `{"code":"PHRASE_MISMATCH"}` · effects `[]`
- [LOCK] [GOVERNANCE-LIFECYCLE-007](../fixtures/governance-lifecycle.json) · Unverified password blocks reset · `internal/governance/service.go -> FactoryReset`
  - Given `{"role":"super_admin","identity":false}`
  - When `{"phrase":"FACTORY RESET"}`
  - Then `401` · result `{"code":"INVALID_PASSWORD","committed":false}` · effects `[]`
- [LOCK] [GOVERNANCE-LIFECYCLE-008](../fixtures/governance-lifecycle.json) · Missing authenticated principal at POST /api/v1/governance/staging/preview · `internal/platform/http/governance_handler.go -> HandlePreviewStaging`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/governance/staging/preview"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/governance/access.go` | Primary 1-50 | Domain rules · `governanceQuery`, `governanceAccess`, `governanceAccess.has` |
| `internal/governance/bulk.go` | Primary 1-188 | Domain rules · `SQLStore.CommitBulk`, `SQLStore.FactoryReset` |
| `internal/governance/model.go` | Primary 1-115 | Domain rules · `RowError`, `StagingReport`, `BulkCommitRequest` |
| `internal/governance/parser.go` | Primary 1-128 | Domain rules · `SniffDelimiter`, `ParseRFC4180`, `ParseRFC4180CSV` |
| `internal/governance/parser_test.go` | Primary 1-93 | Go checks · `TestSniffDelimiter`, `TestParseRFC4180`, `TestParseRFC4180_UTF8_BOM` |
| `internal/governance/remediation_integration_test.go` | Primary 1-202 | Go checks · `TestReview2110GovernanceTransactionsAndScope`, `TestReview2110RecyclePaginationAndProjectFilter`, `TestReview2110DataExportRoundTripAndArtifacts` |
| `internal/governance/remediation_parser_test.go` | Primary 1-35 | Go checks · `TestReview2110StagingMixedCaseHeadersAndFullRows` |
| `internal/governance/service.go` | Primary 1-323 | Domain rules · `Service`, `NewService`, `Service.SetIdentityService` |
| `internal/governance/service_test.go` | Primary 1-116 | Go checks · `TestService_PurgeAuthorization`, `TestService_FactoryResetValidation`, `mockStore` |
| `internal/platform/http/governance_handler.go` | Primary 1-423 | HTTP handling · `GovernanceHandler`, `NewGovernanceHandler`, `GovernanceHandler.HandleDownloadSnapshot` |
| `internal/platform/http/server.go` | Primary 181-184 | HTTP handling · `GET /api/v1/governance/samples/{entity}`, `POST /api/v1/governance/staging/preview`, `POST /api/v1/governance/staging/commit` |
| `web/src/lib/ops-api.ts` | Primary 115-165 | Client API · `StagingRowError`, `StagingReport`, `BulkCommitResult` |
| `web/src/lib/rfc4180.ts` | Primary 1-186 | Client rules · `sniffDelimiter`, `parseRFC4180`, `sanitizeForCSV` |
| `web/src/views/governance.tsx` | Primary 1-985 | Screen · `StagingReport`, `BulkCommitResult`, `RecycleItem` |
| `web/tests/backend/remediation-2110.spec.ts` | Primary 1-19 | Browser scenarios · `GOV-02 and GOV-03: mixed-case CSV commits all 101 rows from the browser`, `suffix`, `response` |
| `web/tests/rfc4180.test.ts` | Primary 1-63 | Client checks · `sniffDelimiter detects comma, semicolon and tab delimiters`, `parseRFC4180 handles quotes, multiline content, and escaped quotes`, `parseRFC4180 strips UTF-8 BOM` |

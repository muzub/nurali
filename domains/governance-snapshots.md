# Governance snapshots and workspace portability

Operations & governance · stage 9 · 16 files · 2764 LOC (701 primary) · 6 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [governance-lifecycle](governance-lifecycle.md)

## Behavior and critical flows [LOCK]


### Server actions

- Governance screen -> inspect history -> choose SQL or JSON -> disable duplicate trigger while running -> display returned filename and refresh status, or show failure. Server routes require a workspace session ELSE 401 UNAUTHORIZED. Snapshot metadata excludes payload. `web/src/views/governance.tsx -> GovernanceView` `internal/platform/http/server.go -> HandleGetSnapshotStatus` `internal/platform/http/governance_handler.go -> HandleTriggerSnapshot` `internal/governance/model.go -> SnapshotMeta`
- GET status, no body, admin OR super_admin. 200 SnapshotStatus `{database_engine:"PostgreSQL 16",last_snapshot_at?:timestamp,last_snapshot_meta?:SnapshotMeta,scheduled_enabled:false,schedule_cron:"Not configured",next_scheduled_at:timestamp,backup_retention_days:0,health:"manual_only",recent_snapshots:SnapshotMeta[]}`. Next time is zero. Latest ten workspace records by created_at DESC, creator defaults System, first populates last fields IF present. Denied -> 403 FORBIDDEN. Read failure -> 500 INTERNAL_ERROR. `internal/governance/service.go -> GetSnapshotStatus` `internal/governance/store.go -> ListSnapshots` `internal/platform/http/governance_handler.go -> HandleGetSnapshotStatus` `internal/governance/model.go -> SnapshotStatus`
- POST trigger, super_admin ONLY. JSON `{kind?:string}` -> trim, lowercase, blank becomes manual -> IF json THEN JSON ELSE SQL. UTC timestamp suffix YYYYMMDD_HHMMSS preceded by first eight workspace UUID characters. SQL filename tautan_backup_{prefix}_{time}.sql, JSON tautan_snapshot_{prefix}_{time}.json. Denied -> 403 FORBIDDEN. Generator missing/error/empty, encryption or persistence failure -> 500 SNAPSHOT_FAILED. `internal/governance/service.go -> TriggerSnapshot` `internal/platform/http/governance_handler.go -> HandleTriggerSnapshot`
- Generate data -> SHA-256 hex and plaintext byte size -> fresh UUID, creator, normalized kind, format, filename, table/record counts, exclusion notes and UTC time -> seal payload -> insert metadata and encrypted bytes together as completed -> 200 SnapshotMeta `{id:UUID,workspace_id:UUID,created_by?:UUID,creator_name?:string,kind:string,format:string,filename:string,size_bytes:int64,table_count:int,record_count:int64,sha256:string,status:string,notes:string,created_at:timestamp}`. `internal/governance/service.go -> TriggerSnapshot` `internal/governance/store.go -> CreateSnapshotRecord` `internal/governance/model.go -> SnapshotMeta`
- Require 32-byte AES key. Store nonce prefix plus authenticated AES-GCM ciphertext with UUID string as associated data. GET {id}/download requires super_admin AND completed snapshot within workspace. Parse UUID -> load -> require nonce -> authenticate and decrypt -> verify SHA-256 hex equality -> 200 attachment using stored filename. JSON application/json, SQL application/octet-stream. private, no-store, nosniff. Malformed ID -> 400 INVALID_ID. Denied -> 403 SNAPSHOT_UNAVAILABLE. Missing, corrupt, checksum mismatch or unavailable key -> 404 SNAPSHOT_UNAVAILABLE. `internal/governance/artifacts.go -> artifactCipher` `internal/governance/artifacts.go -> sealArtifact` `internal/governance/artifacts.go -> DownloadSnapshot` `internal/governance/artifacts.go -> ReadSnapshot` `internal/platform/http/governance_handler.go -> HandleDownloadSnapshot`
- GET export-sql and export-json, no body, super_admin ONLY. Generate fresh data without recording a snapshot. 200 UTF-8 application/sql attachment tautan_pg16_dump_{prefix}_{time}.sql OR application/json with snapshot naming. 403 FORBIDDEN denied, 500 EXPORT_FAILED otherwise. `internal/governance/service.go -> ExportSQLDump` `internal/governance/service.go -> ExportJSONSnapshot` `internal/platform/http/governance_handler.go -> HandleExportSQLDump` `internal/platform/http/governance_handler.go -> HandleExportJSONSnapshot`
- POST factory-reset belongs to governance lifecycle. Session AND super_admin AND verified current password AND trimmed phrase "RESET MY WORKSPACE DATA" OR its accepted alias "FACTORY RESET" under the same gates. JSON `{password:string,phrase:string}` -> 200 `{success:true,message:string}`. This removes workspace snapshot history. Invalid body or phrase -> 400 INVALID_JSON or PHRASE_MISMATCH. Invalid password -> 401 INVALID_PASSWORD. Denied -> 403 FORBIDDEN. Failure -> 500 RESET_FAILED. `internal/platform/http/server.go -> HandleFactoryReset` `internal/governance/service.go -> FactoryReset` `internal/platform/http/governance_handler.go -> HandleFactoryReset`

### Export scope and encoding

- One read-only repeatable-read transaction. For each table sort rows by JSONB text -> accumulate raw JSON bytes and count -> fail IF bytes >33,554,432 OR count >50,000 OR workspace row count !=1. Each row uses database column names. Totals cover source rows, before SQL escaping or JSON duplication. Treat exports as private. `internal/governance/data_export.go -> readWorkspaceData`
- Ordered table set (24) -> users, workspaces, roles, role_permissions, workspace_features, memberships, projects, project_memberships, datasets, dataset_versions, dataset_rows, option_lists, assets, asset_drafts, asset_published_versions, response_presentations, submissions, submission_notes, submission_clarifications, uploaded_files, microsite_media, traffic_events, microsite_block_clicks, audit_events. Include workspace rows and their children, global and workspace roles with permissions. Users limited to membership, asset owner/deleter, draft updater, publisher, dataset creator/deleter, note author, presentation user, audit actor or sample owner references. `internal/governance/data_export.go -> exportTables`
- JSON `{metadata:{schema_version:1,workspace_id:UUID,exported_at:timestamp,scope:"workspace_database_data",excluded:["file_bytes","account_credentials","session_tokens"]},workspace:object,tables:map<string,object[]>}` plus top-level aliases for every table except workspaces. SQL requires matching migrations. BEGIN -> enable standard_conforming_strings -> skip empty tables -> insert each JSON array with single quotes doubled, ON CONFLICT DO NOTHING -> COMMIT. Neither format carries physical files or sessions. `internal/governance/json_generator.go -> GenerateJSONSnapshot` `internal/governance/sql_generator.go -> GeneratePostgres16Dump`

### Browser-only Developer Lab format

- PortableSnapshot `{schema:"tautan-prototype-v2",exportedAt:string,workspace:WorkspaceData,drafts:map<string,Answers>,preferences:map<string,string|boolean>,simulation:SimulationConfig}`. Redact workspace fields before export. Retain assets, responses, masters, projects, users, roles, audit, features, currentUserId, activeProject, workspaceName, workspaceTimezone, optionLists, traffic and defaultRoleId. Include valid drafts for current assets and UI preferences. Skip corrupt local entries. Download tautan-workspace-{YYYY-MM-DD}.json. `web/src/lib/portability.ts -> PortableSnapshot` `web/src/lib/portability.ts -> workspaceData` `web/src/lib/portability.ts -> exportSnapshot` `web/src/lib/portability.ts -> downloadSnapshot`
- SimulationConfig `{latency:0|300|1500,lookupNotFound:boolean,submissionFailure:boolean,clockMode:"live"|"day"|"week"|"custom",customDate:string,sound:boolean}`. Date empty or valid. Preference keys match `^tautan-ui:[a-zA-Z0-9_-]+$` and strings <=200 characters. `web/src/lib/portability.ts -> simulationSchema` `web/src/lib/portability.ts -> envelopeSchema`
- Reject input length >8,000,000, malformed JSON, reserved keys __proto__, prototype or constructor, bad schema, invalid workspace or unknown draft asset. Upgrade tautan-prototype-v1 with existing user or first active super or alex, default project all, empty drafts/preferences and default simulation. `web/src/lib/portability.ts -> parseSnapshot`
- Restore requires current roleId super. Revalidate -> preserve prior respondent, UI, workspace and simulation entries -> replace with workspace version 2, simulation version 0, drafts and preferences. Failure -> attempt storage rollback, report insufficient space or unavailable storage, leave memory unchanged. Success -> update workspace AND simulation and emit tautan-workspace-restored. `web/src/lib/portability.ts -> restoreSnapshot`

### Shared validation for governance imports

- Staging storage requires header + 1..5000 rows. Trim and lowercase headers, reject blank or duplicate names. users/user/staf requires name and email, validates trimmed name and lowercased trimmed email syntax and uniqueness, forbids trimmed lowercase super or super_admin roles. masters/master/masterdata needs >=2 headers, trimmed first key nonblank and unique. Other entities rejected. Fill missing cells with empty strings. First data row = 2. Multiple errors can share row. Preview first 100 including invalid rows. `internal/governance/store.go -> ValidateStaging`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/governance/snapshots/status` | session + admin | No body | 200 SnapshotStatus | `internal/platform/http/server.go -> GET /api/v1/governance/snapshots/status` `internal/platform/http/governance_handler.go -> HandleGetSnapshotStatus` |
| [REDESIGN_CANDIDATE] `GET /api/v1/governance/snapshots/{id}/download` | session + super_admin | {id:UUID} | 200 stored attachment | `internal/platform/http/server.go -> GET /api/v1/governance/snapshots/{id}/download` `internal/platform/http/governance_handler.go -> HandleDownloadSnapshot` |
| [REDESIGN_CANDIDATE] `POST /api/v1/governance/snapshots/trigger` | session + super_admin | {kind?:string} | 200 SnapshotMeta | `internal/platform/http/server.go -> POST /api/v1/governance/snapshots/trigger` `internal/platform/http/governance_handler.go -> HandleTriggerSnapshot` |
| [REDESIGN_CANDIDATE] `GET /api/v1/governance/snapshots/export-sql` | session + super_admin | No body | 200 SQL attachment | `internal/platform/http/server.go -> GET /api/v1/governance/snapshots/export-sql` `internal/platform/http/governance_handler.go -> HandleExportSQLDump` |
| [REDESIGN_CANDIDATE] `GET /api/v1/governance/snapshots/export-json` | session + super_admin | No body | 200 JSON attachment | `internal/platform/http/server.go -> GET /api/v1/governance/snapshots/export-json` `internal/platform/http/governance_handler.go -> HandleExportJSONSnapshot` |
| [REDESIGN_CANDIDATE] `POST /api/v1/governance/factory-reset` | session + super_admin | FactoryResetRequest | 200 {success:true,message:string} | `internal/platform/http/server.go -> POST /api/v1/governance/factory-reset` `internal/platform/http/governance_handler.go -> HandleFactoryReset` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetSnapshotStatus | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — forbidden<br>500 `INTERNAL_ERROR` — Failed to load snapshot status | `internal/platform/http/governance_handler.go -> HandleGetSnapshotStatus` |
| HandleDownloadSnapshot | 400 `INVALID_ID` invalid UUID<br>403 `SNAPSHOT_UNAVAILABLE` denied<br>404 `SNAPSHOT_UNAVAILABLE` missing or unreadable | `internal/platform/http/governance_handler.go -> HandleDownloadSnapshot` |
| HandleTriggerSnapshot | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Only Super Admin can trigger snapshots<br>500 `SNAPSHOT_FAILED` — Failed to trigger snapshot | `internal/platform/http/governance_handler.go -> HandleTriggerSnapshot` |
| HandleExportSQLDump | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Only Super Admin can download SQL database dumps<br>500 `EXPORT_FAILED` — Failed to export workspace snapshot | `internal/platform/http/governance_handler.go -> HandleExportSQLDump` |
| HandleExportJSONSnapshot | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Only Super Admin can download JSON workspace snapshots<br>500 `EXPORT_FAILED` — Failed to export workspace snapshot | `internal/platform/http/governance_handler.go -> HandleExportJSONSnapshot` |
| HandleFactoryReset | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_JSON` — Invalid JSON payload<br>403 `FORBIDDEN` — Only Super Admin can execute factory reset<br>400 `PHRASE_MISMATCH` — Confirmation phrase must be 'RESET MY WORKSPACE DATA'<br>401 `INVALID_PASSWORD` — Invalid administrator password<br>500 `RESET_FAILED` — Failed to reset workspace | `internal/platform/http/governance_handler.go -> HandleFactoryReset` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `FactoryResetRequest` `{password:string, phrase:string}` `internal/governance/model.go -> FactoryResetRequest`

## Owner decisions

- [LEGACY_QUIRK] Trigger ignores JSON decode errors. An empty or malformed request can create a manual SQL snapshot. `internal/platform/http/governance_handler.go -> HandleTriggerSnapshot` `internal/governance/service.go -> TriggerSnapshot`
- [LEGACY_QUIRK] Portable snapshot input checks string length, while its error describes megabytes. `web/src/lib/portability.ts -> parseSnapshot`

## Acceptance scenarios

- [LOCK] [GOVERNANCE-SNAPSHOTS-001](../fixtures/governance-snapshots.json) · No scheduled snapshots · `internal/governance/service.go -> GetSnapshotStatus`
  - Given `{"role":"admin","records":0}`
  - When `{"action":"status"}`
  - Then `200` · result `{"health":"manual_only","scheduled_enabled":false,"backup_retention_days":0}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-002](../fixtures/governance-snapshots.json) · Case-insensitive format · `internal/governance/service.go -> TriggerSnapshot`
  - Given `{"role":"super_admin","generator":true,"storageReady":true}`
  - When `{"kind":"JSON"}`
  - Then `200` · result `{"kind":"json","format":"json","status":"completed"}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-003](../fixtures/governance-snapshots.json) · Manual default uses SQL · `internal/governance/service.go -> TriggerSnapshot`
  - Given `{"role":"super_admin","generator":true,"storageReady":true}`
  - When `{"kind":""}`
  - Then `200` · result `{"kind":"manual","format":"sql"}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-004](../fixtures/governance-snapshots.json) · Malformed snapshot identifier · `internal/platform/http/governance_handler.go -> HandleDownloadSnapshot`
  - Given `{"role":"super_admin"}`
  - When `{"id":"bad"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-005](../fixtures/governance-snapshots.json) · Wrong workspace is hidden · `internal/platform/http/governance_handler.go -> HandleDownloadSnapshot`
  - Given `{"role":"super_admin","targetWorkspace":"other"}`
  - When `{"id":"01112233-4455-4677-8899-aabbccddeeff"}`
  - Then `404` · result `{"code":"SNAPSHOT_UNAVAILABLE"}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-006](../fixtures/governance-snapshots.json) · Administrator cannot download history · `internal/platform/http/governance_handler.go -> HandleDownloadSnapshot`
  - Given `{"role":"admin"}`
  - When `{"id":"01112233-4455-4677-8899-aabbccddeeff"}`
  - Then `403` · result `{"code":"SNAPSHOT_UNAVAILABLE"}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-007](../fixtures/governance-snapshots.json) · Row ceiling exceeded · `internal/governance/data_export.go -> readWorkspaceData`
  - Given `{"workspaceRows":1,"rowCount":50001}`
  - When `{"action":"export-json"}`
  - Then `500` · result `{"code":"EXPORT_FAILED"}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-008](../fixtures/governance-snapshots.json) · Reject overly long local input · `web/src/lib/portability.ts -> parseSnapshot`
  - Given `{"length":8000001}`
  - When `{"action":"parse"}`
  - Then `reject` · result `{"error":"Keep snapshots below 8 MB."}` · effects `[]`
- [LOCK] [GOVERNANCE-SNAPSHOTS-009](../fixtures/governance-snapshots.json) · Missing authenticated principal at GET /api/v1/governance/snapshots/status · `internal/platform/http/governance_handler.go -> HandleGetSnapshotStatus`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/governance/snapshots/status"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/governance/artifacts.go` | Primary 1-76 | Domain rules · `Service.SetArtifactSecret`, `Service.artifactCipher`, `Service.sealArtifact` |
| `internal/governance/data_export.go` | Primary 1-94 | Domain rules · `readWorkspaceData`, `exportTables` |
| `internal/governance/json_generator.go` | Primary 1-67 | Domain rules · `JSONSnapshot`, `JSONGenerator`, `NewJSONGenerator` |
| `internal/governance/snapshot_integration_test.go` | Primary 1-60 | Go checks · `TestSnapshotGenerators_LivePostgres` |
| `internal/governance/sql_generator.go` | Primary 1-74 | Domain rules · `SQLDump`, `SQLGenerator`, `NewSQLGenerator` |
| `internal/governance/store.go` | Primary 1-230 | Persistence · `Store`, `SQLStore`, `NewSQLStore` |
| `internal/platform/http/server.go` | Primary 188-195 | HTTP handling · `GET /api/v1/governance/snapshots/status`, `GET /api/v1/governance/snapshots/{id}/download`, `POST /api/v1/governance/snapshots/trigger` |
| `migrations/000001_initial_schema.up.sql` | Primary 467-488 | Schema change · `governance_snapshots` |
| `web/src/lib/portability.ts` | Primary 1-70 | Client rules · `PortableSnapshot`, `workspaceData`, `exportSnapshot` |
| `internal/governance/access.go` | Context (governance-lifecycle) 1-50 | Domain rules · `governanceQuery`, `governanceAccess`, `governanceAccess.has` |
| `internal/governance/model.go` | Context (governance-lifecycle) 1-115 | Domain rules · `RowError`, `StagingReport`, `BulkCommitRequest` |
| `internal/governance/service.go` | Context (governance-lifecycle) 1-323 | Domain rules · `Service`, `NewService`, `Service.SetIdentityService` |
| `internal/governance/service_test.go` | Context (governance-lifecycle) 1-116 | Go checks · `TestService_PurgeAuthorization`, `TestService_FactoryResetValidation`, `mockStore` |
| `internal/platform/http/governance_handler.go` | Context (governance-lifecycle) 1-423 | HTTP handling · `GovernanceHandler`, `NewGovernanceHandler`, `GovernanceHandler.HandleDownloadSnapshot` |
| `web/src/lib/ops-api.ts` | Context (governance-lifecycle) 115-165 | Client API · `StagingRowError`, `StagingReport`, `BulkCommitResult` |
| `web/src/views/governance.tsx` | Context (governance-lifecycle) 1-985 | Screen · `StagingReport`, `BulkCommitResult`, `RecycleItem` |

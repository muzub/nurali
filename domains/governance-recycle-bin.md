# Workspace trash, restoration and permanent deletion

Operations & governance · stage 9 · 15 files · 2107 LOC (1891 primary) · 6 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-catalog](page-catalog.md)

## Behavior and critical flows [LOCK]


### Trash screen and asset routes

- Recover deleted assets, inspect remaining history and set retention. All routes require an authenticated workspace session ELSE 401 UNAUTHORIZED. Resolve current membership. Super admin receives required grants. Admin OR super_admin bypass project membership ONLY. For trash assets require (owner AND deleteOwn) OR (other owner AND deleteOthers). `internal/platform/http/server.go -> HandleListRecycleBin` `internal/platform/http/trash_handler.go -> Handle` `internal/trash/service.go -> authorize` `internal/trash/service.go -> deletable` `internal/trash/service.go -> admin` `internal/trash/service.go -> lockItem`
- GET trash -> 200 Page. Optional project_id UUID (zero = all), cursor <=512 bytes URL-safe unpadded base64 JSON `{at:timestamp,id:UUID}` both nonzero. Filter deleted workspace assets by access and project. Order (deleted_at,id) DESC, strictly below cursor, fetch 26 -> return 25 AND next cursor from last retained item IF extra. Include submission and undeleted attachment counts. can_manage_policy AND can_purge are super_admin ONLY. `internal/platform/http/trash_handler.go -> Handle` `internal/trash/service.go -> List` `internal/trash/service.go -> pageCursor`
- Delete -> lock live asset and project, verify revision -> transactional soft delete, record actor AND asset_trashed event -> keep slug reserved, public access revoked. Trash shows purge date. Choose action -> confirm -> reload restored detail or refresh list. Restored item requires readiness review to publish. `internal/trash/service.go -> Delete` `web/src/views/trash.tsx -> Trash` `internal/trash/service_test.go -> TestPostgresTrashRetainsHistoryRevokesPublicAccessAndRestoresInactive` `internal/trash/service_test.go -> TestPostgresTrashRestorePurgeRaceAndRetainedBlobGuard`
- POST trash/{id}/{action} UUID, action restore OR purge. JSON `{expected_revision:int>=1,acknowledge_permanent_deletion?:boolean,confirmation_phrase?:string}`. Reauthorize, lock deleted asset and project -> compare exact revision -> change AND audit in one transaction -> 200 `{success:true}`. `internal/platform/http/trash_handler.go -> Handle` `internal/trash/service.go -> Restore` `internal/trash/service.go -> Purge`
- Restore ONLY IF edit AND NOT archived AND enabled feature (pages, microsites or links, absent defaults enabled) AND (NOT content_editor OR owner). Clear deleted_at, deleted_by and purge_after -> status Inactive -> increment asset AND draft revisions, record draft updater. `internal/trash/service.go -> lockItem` `internal/trash/service.go -> Restore` `internal/trash/service.go -> RestoreAssetRow`
- Purge requires super_admin AND acknowledgment true AND exact "DELETE PERMANENTLY". Enqueue cleanup for uploaded files and microsite media, delete trashed workspace asset. IF missing AND existing asset_purged audit in workspace THEN repeat succeeds. `internal/platform/http/trash_handler.go -> Handle` `internal/trash/service.go -> Purge` `internal/trash/service.go -> PurgeAssetRow`
- PUT policy requires super_admin, JSON `{auto_purge:boolean=false,retention_days:int,acknowledge_permanent_deletion?:boolean}`. Default policy off, 30 days. Accept 7..365 inclusive. Enabling requires acknowledgment true. Update policy -> rewrite purge_after on ALL deleted workspace assets and datasets to now+days IF enabled ELSE null -> audit and commit -> 200 Policy. `internal/platform/http/trash_handler.go -> Handle` `internal/trash/service.go -> policy` `internal/trash/service.go -> SetPolicy`
- Sweep up to ten passes. Require auto purge, skip active global/workspace maintenance and locked rows. Select due assets then datasets by deadline, then deleted files by deleted_at + retention. NEVER purge files in published usage. Queue storage cleanup before physical removal. `internal/trash/service.go -> Sweep` `internal/trash/service.go -> PurgeFileAssetRow` `internal/trash/service.go -> PurgeAssetRow`
- Trash errors -> 400 INVALID_INPUT malformed UUID/cursor/body/revision/confirmation/action/policy, 403 FORBIDDEN insufficient rights or blocked restoration, 404 NOT_FOUND absent item, 409 REVISION_CONFLICT stale revision, 503 TRASH_UNAVAILABLE otherwise. Refresh before retry. `internal/platform/http/trash_handler.go -> trashError` `internal/platform/http/trash_handler.go -> Handle`

### Governance recycle-bin routes

- GET governance/recycle-bin requires deleteOwn OR deleteOthers OR master. Optional module page/pages, link/links, microsite/microsites, masters/master/masterdata/dataset/datasets, all or empty. Optional project_id UUID, cursor = raw URL base64 of RFC3339Nano + "|" + UUID. Same descending order as trash. Fetch 51, return 50. `internal/governance/recycle.go -> ListRecycleBin` `internal/governance/recycle.go -> normalizedModule` `web/src/lib/ops-api.ts -> listGovernanceRecycleBin`
- Restrict to workspace and admin OR project member. Assets require deleteOthers OR (owner AND deleteOwn), datasets require master. 200 `{items:RecycleItem[],next_cursor?:string,policy:Policy,can_manage_policy:boolean,total_count:int}`. RecycleItem `{id:string,origin_module:string,title:string,slug?:string,project_id?:UUID,project_name?:string,project_color?:string,deleted_at:timestamp,deleted_by?:UUID,deleted_name?:string,deleted_by_name?:string,purge_after?:timestamp,responses:int,attachments:int,child_count:int,can_restore:boolean,can_purge:boolean}`. child_count = responses + attachments. Dataset counts zero. `internal/governance/recycle.go -> ListRecycleBin` `internal/governance/model.go -> RecycleItem`
- POST restore requires module and UUID, no body. Require active project access. Deleted dataset + master -> clear deletion fields, unarchive. Deleted asset of matching type requires enabled feature AND edit AND (deleteOthers OR owner with deleteOwn) -> restore Inactive. Audit recycle_item_restored. `internal/governance/recycle.go -> RestoreRecycleItem` `internal/trash/service.go -> RestoreAssetRow` `internal/governance/access.go -> checkProject`
- POST purge requires module and UUID, super_admin AND JSON `{confirmation_phrase:string}` with the governance confirmation. Delete one trashed dataset OR asset in workspace, audit recycle_item_purged. No expected revision. `internal/governance/recycle.go -> PurgeRecycleItem` `web/src/lib/ops-api.ts -> purgeGovernanceRecycleItem`
- Both -> 200 `{success:true,message:string}`. The lifecycle contract details confirmation and error keys. `web/src/lib/ops-api.ts -> restoreGovernanceRecycleItem` `web/src/lib/ops-api.ts -> purgeGovernanceRecycleItem`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/trash` | session + deleteOwn OR deleteOthers | ?project_id, ?cursor | 200 Page | `internal/platform/http/server.go -> GET /api/v1/trash` `internal/platform/http/trash_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/trash/policy` | session + super_admin | {auto_purge:boolean,retention_days:int,acknowledge_permanent_deletion?:boolean} | 200 Policy | `internal/platform/http/server.go -> PUT /api/v1/trash/policy` `internal/platform/http/trash_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `POST /api/v1/trash/{id}/{action}` | session + asset access + action checks | {id:UUID}, {action}, {expected_revision:int,confirmation_phrase?:string,acknowledge_permanent_deletion?:boolean} | 200 {success:true} | `internal/platform/http/server.go -> POST /api/v1/trash/{id}/{action}` `internal/platform/http/trash_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `GET /api/v1/governance/recycle-bin` | session + deleteOwn OR deleteOthers OR master | ?module, ?project_id, ?cursor | 200 RecycleBinPage | `internal/platform/http/server.go -> GET /api/v1/governance/recycle-bin` `web/src/lib/ops-api.ts -> listGovernanceRecycleBin` |
| [REDESIGN_CANDIDATE] `POST /api/v1/governance/recycle-bin/{module}/{id}/restore` | session + module and project access | {module}, {id:UUID}, no body | 200 {success:true,message:string} | `internal/platform/http/server.go -> POST /api/v1/governance/recycle-bin/{module}/{id}/restore` `web/src/lib/ops-api.ts -> restoreGovernanceRecycleItem` |
| [REDESIGN_CANDIDATE] `POST /api/v1/governance/recycle-bin/{module}/{id}/purge` | session + super_admin | {module}, {id:UUID}, {confirmation_phrase:string} | 200 {success:true,message:string} | `internal/platform/http/server.go -> POST /api/v1/governance/recycle-bin/{module}/{id}/purge` `web/src/lib/ops-api.ts -> purgeGovernanceRecycleItem` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| Handle | 401 `UNAUTHORIZED` missing session<br>400 `INVALID_INPUT` invalid filter, body, policy, action or confirmation<br>403 `FORBIDDEN` denied<br>404 `NOT_FOUND` absent item<br>409 `REVISION_CONFLICT` stale revision<br>503 `TRASH_UNAVAILABLE` unconfirmed result | `internal/platform/http/trash_handler.go -> Handle` `internal/platform/http/trash_handler.go -> trashError` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Item` `{id:UUID, project_id:UUID, owner_id:UUID, title:string, type:string, slug:string, revision:int, deleted_at:timestamp, deleted_by?:UUID or null, purge_after?:timestamp or null, responses:int, attachments:int, can_restore:boolean, can_purge:boolean}` `internal/trash/service.go -> Item`
- `Policy` `{auto_purge:boolean, retention_days:int, updated_at?:timestamp or null}` `internal/trash/service.go -> Policy`
- `Page` `{items:Item[], next_cursor?:string, policy:Policy, can_manage_policy:boolean}` `internal/trash/service.go -> Page`

## Owner decisions

- [LEGACY_QUIRK] Governance advertises policy management to admins and estimates restore from edit or dataset master. Policy writes and actual restores are stricter. `internal/governance/recycle.go -> ListRecycleBin` `internal/trash/service.go -> SetPolicy` `internal/governance/recycle.go -> RestoreRecycleItem`
- [REDESIGN_CANDIDATE] Governance asset purge checks a recognized module but does not match it against the stored type. `internal/trash/service.go -> Purge` `internal/governance/recycle.go -> PurgeRecycleItem` `web/src/lib/ops-api.ts -> purgeGovernanceRecycleItem`

## Acceptance scenarios

- [LOCK] [GOVERNANCE-RECYCLE-BIN-001](../fixtures/governance-recycle-bin.json) · Restore increments both revisions · `internal/trash/service.go -> RestoreAssetRow`
  - Given `{"deleted":true,"revision":8,"draft_revision":3}`
  - When `{"action":"restore"}`
  - Then `commit` · result `{"status":"Inactive","revision":9,"draft_revision":4,"purge_after":null}` · effects `[]`
- [LOCK] [GOVERNANCE-RECYCLE-BIN-002](../fixtures/governance-recycle-bin.json) · Minimum valid retention · `internal/trash/service.go -> SetPolicy`
  - Given `{"role":"super_admin"}`
  - When `{"retention_days":7,"auto_purge":true,"acknowledge_permanent_deletion":true}`
  - Then `200` · result `{"retention_days":7,"auto_purge":true}` · effects `[]`
- [LOCK] [GOVERNANCE-RECYCLE-BIN-003](../fixtures/governance-recycle-bin.json) · Maximum exceeded · `internal/trash/service.go -> SetPolicy`
  - Given `{"role":"super_admin"}`
  - When `{"retention_days":366,"auto_purge":false}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [GOVERNANCE-RECYCLE-BIN-004](../fixtures/governance-recycle-bin.json) · Wrong confirmation for trash · `internal/trash/service.go -> Purge`
  - Given `{"role":"super_admin","revision":2}`
  - When `{"expected_revision":2,"confirmation_phrase":"PERMANENT DELETE","acknowledge_permanent_deletion":true}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [GOVERNANCE-RECYCLE-BIN-005](../fixtures/governance-recycle-bin.json) · Stale restoration · `internal/trash/service.go -> Restore`
  - Given `{"deleted":true,"revision":5,"can_restore":true}`
  - When `{"expected_revision":4}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [GOVERNANCE-RECYCLE-BIN-006](../fixtures/governance-recycle-bin.json) · Admin cannot purge · `internal/trash/service.go -> Purge`
  - Given `{"role":"admin","deleteOthers":true,"deleted":true}`
  - When `{"expected_revision":2,"confirmation_phrase":"DELETE PERMANENTLY","acknowledge_permanent_deletion":true}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [GOVERNANCE-RECYCLE-BIN-007](../fixtures/governance-recycle-bin.json) · Confirmed retry finds audit · `internal/trash/service.go -> Purge`
  - Given `{"role":"super_admin","missing":true,"asset_purged":true}`
  - When `{"expected_revision":2,"confirmation_phrase":"DELETE PERMANENTLY","acknowledge_permanent_deletion":true}`
  - Then `200` · result `{"success":true}` · effects `[]`
- [LOCK] [GOVERNANCE-RECYCLE-BIN-008](../fixtures/governance-recycle-bin.json) · Missing authenticated principal at GET /api/v1/trash · `internal/platform/http/trash_handler.go -> Handle`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/trash"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 122-127 | API schema · `/api/v1/trash`, `/api/v1/trash/policy`, `/api/v1/trash/{id}/{action}` |
| `internal/governance/recycle.go` | Primary 1-206 | Domain rules · `normalizedModule`, `SQLStore.ListRecycleBin`, `SQLStore.RestoreRecycleItem` |
| `internal/platform/http/server.go` | Primary 175-180, 185-187 | HTTP handling · `GET /api/v1/trash`, `PUT /api/v1/trash/policy`, `POST /api/v1/trash/{id}/{action}` |
| `internal/platform/http/trash_handler.go` | Primary 1-105 | HTTP handling · `TrashHandler`, `NewTrashHandler`, `TrashHandler.Handle` |
| `internal/trash/service.go` | Primary 1-476 | Domain rules · `Actor`, `Item`, `Policy` |
| `internal/trash/service_test.go` | Primary 1-229 | Go checks · `TestPostgresTrashRetainsHistoryRevokesPublicAccessAndRestoresInactive`, `TestPostgresTrashRestorePurgeRaceAndRetainedBlobGuard`, `TestPostgresTrashScopeRevocationRetentionAndConcurrentSweep` |
| `migrations/000001_initial_schema.up.sql` | Primary 1054-1067 | Schema change · `trash_policies` |
| `web/src/lib/go-api.ts` | Primary 1833-1836, 1889-1894 | Client API · `deleteGoAsset`, `TrashItem`, `TrashPage` |
| `web/src/lib/store.ts` | Primary 327-340 | Client rules · store |
| `web/src/views/trash.tsx` | Primary 1-765 | Screen · `TrashItem`, `TrashPage`, `Trash` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 238-280 | Browser scenarios · `delete waits, retains the asset on failure, and stays deleted after reload`, `saved` |
| `web/tests/backend/trash.spec.ts` | Primary 1-14 | Browser scenarios · trash spec |
| `internal/governance/access.go` | Context (governance-lifecycle) 1-50 | Domain rules · `governanceQuery`, `governanceAccess`, `governanceAccess.has` |
| `internal/governance/model.go` | Context (governance-lifecycle) 1-115 | Domain rules · `RowError`, `StagingReport`, `BulkCommitRequest` |
| `web/src/lib/ops-api.ts` | Context (governance-lifecycle) 115-165 | Client API · `StagingRowError`, `StagingReport`, `BulkCommitResult` |

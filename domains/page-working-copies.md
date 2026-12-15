# Shared drafts and private editor recovery

Pages & templates · stage 3 · 24 files · 2380 LOC (2329 primary) · 5 primary HTTP routes · 2 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-fields-templates](page-fields-templates.md)

## Behavior and critical flows [LOCK]

- Editor with session + PermEdit + write access to active workspace asset -> update draft OR read/write own working copy. Missing session -> 401 UNAUTHORIZED. Invalid UUID -> 400 INVALID_INPUT. Recovery service absent -> 503 RECOVERY_UNAVAILABLE. Demo OR read-only editor hides recovery. `internal/platform/http/asset_handler.go -> HandleSaveDraft` `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` `web/src/components/working-copy-recovery.tsx -> WorkingCopyRecovery`
- Draft payload includes editable metadata `{title:string,slug:string,description:string,banner:string,bannerType:string,color:string,favorite:boolean}` plus content and expectedRevision. Normalize supplied title and slug -> validate fields, page settings and microsite design -> prepare page, report, link and microsite protection and check-in PIN. Preserve previous workflow statuses and categories. `web/src/lib/go-api.ts -> draftPayload` `internal/asset/service.go -> SaveDraft` `internal/asset/service.go -> prepareDraft`
- Transaction -> lock active asset in workspace then draft -> require expectedRevision == currentRevision -> new revision = current + 1 for BOTH. Update content and supplied metadata together. Collision OR stale revision -> rollback, 409 SLUG_COLLISION OR REVISION_CONFLICT. Success -> return sanitized draft. `internal/asset/store.go -> SaveDraft` `internal/platform/http/asset_handler.go -> HandleSaveDraft`

### Recovery protocol

- Working copy key = workspace + asset + actor. Require persistent server key input >=32 bytes. Derive AES key from SHA-256 of `tautan/editor-working-copy/v1:` plus key input, GCM with random nonce and colon-separated workspace:asset:user IDs as associated data. `internal/asset/working_copy.go -> NewWorkingCopyService` `internal/asset/working_copy.go -> copyAAD` `internal/asset/working_copy.go -> Put`
- Non-GET body decoded through 300 KiB limit. Malformed OR negative copy_revision -> 400 INVALID_INPUT. PUT requires nested draft.expectedRevision >=1 (base), serialized draft <=262144 bytes. Insert with copy_revision=0 on active asset, ELSE require matching stored revision -> increment and renew expiry for 24 hours. Stale save OR discard -> 409 WORKING_COPY_CONFLICT. `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` `internal/platform/http/working_copy_handler.go -> workingCopyError` `internal/asset/working_copy.go -> Put` `internal/asset/working_copy.go -> Discard`
- GET missing -> zero copy, expired OR discarded -> metadata about copy without draft, live -> sanitized draft plus editable metadata, NEVER return check-in PIN. Cleanup clears expired ciphertext hourly. DELETE with matching revision -> clear ciphertext, increment revision, return `{discarded:true}`. `internal/asset/working_copy.go -> Get` `internal/asset/working_copy.go -> RunCleanup` `internal/asset/working_copy.go -> Cleanup` `internal/asset/working_copy.go -> Discard` `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy`
- [INTENTIONAL_RULE] Review saved version -> POST action apply with copy_revision AND reviewed expected_revision >=1. Lock nonempty copy with matching revision and expires_at > now ELSE 410 WORKING_COPY_EXPIRED. Replace stored base with reviewed revision -> perform ordinary draft save -> clear copy and increment copy revision in SAME transaction. Conflict leaves recovery available. `web/src/components/working-copy-recovery.tsx -> WorkingCopyRecovery` `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` `internal/asset/working_copy.go -> Apply` `internal/platform/http/working_copy_handler.go -> workingCopyError`

### Editor races

- Serialize writes per asset. Queued publish inherits a failed save, successful save exposes new revision. Save failure -> keep input and attempt recovery ONLY IF session unchanged AND error is NOT SESSION_CHANGED, 401, 403 OR 404. Existing unreviewed copy -> block overwrite. Successful direct save tries to discard known copy. Review, restore and reload OR discard. `web/src/lib/asset-writes.ts -> AssetWrites` `web/src/lib/go-api.ts -> saveGoAssetDraft` `web/src/components/working-copy-recovery.tsx -> WorkingCopyRecovery`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `PUT /api/v1/assets/{id}/draft` | session + PermEdit | SaveDraftRequest | 200 {draft} | `internal/platform/http/server.go -> PUT /api/v1/assets/{id}/draft` `internal/platform/http/asset_handler.go -> HandleSaveDraft` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/working-copy` | session + PermEdit | {copy_revision:int64, draft:SaveDraftRequest, expected_revision:int} | 200 c, 200 {draft}, 200 {discarded} | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/working-copy` `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/assets/{id}/working-copy` | session + PermEdit | {copy_revision:int64, draft:SaveDraftRequest, expected_revision:int} | 200 c, 200 {draft}, 200 {discarded} | `internal/platform/http/server.go -> PUT /api/v1/assets/{id}/working-copy` `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/assets/{id}/working-copy` | session + PermEdit | {copy_revision:int64, draft:SaveDraftRequest, expected_revision:int} | 200 c, 200 {draft}, 200 {discarded} | `internal/platform/http/server.go -> DELETE /api/v1/assets/{id}/working-copy` `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/working-copy/{action}` | session + PermEdit | {copy_revision:int64, draft:SaveDraftRequest, expected_revision:int} | 200 c, 200 {draft}, 200 {discarded} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/working-copy/{action}` `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleSaveDraft | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_INPUT` — Invalid asset UUID<br>400 `INVALID_INPUT` — Malformed JSON body<br>409 `SLUG_COLLISION` — slug collision<br>409 `REVISION_CONFLICT` — revision conflict<br>404 `NOT_FOUND` — Asset not found<br>400 `INVALID_INPUT` — invalid input<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/asset_handler.go -> HandleSaveDraft` |
| HandleWorkingCopy | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_INPUT` — Invalid asset identifier<br>503 `RECOVERY_UNAVAILABLE` — Recovery is temporarily unavailable<br>503 `RECOVERY_UNAVAILABLE` — Recovery is not configured<br>400 `INVALID_INPUT` — Invalid working copy request<br>400 `INVALID_INPUT` — Provide the revision you reviewed<br>404 `NOT_FOUND` — Recovery action not found | `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Asset` `{id:UUID, workspaceId:UUID, projectId:UUID, ownerId:UUID, type:AssetType, title:string, description:string, slug:string, status:AssetStatus, banner:string, bannerType:string, color:string, favorite:boolean, revision:int, views:int64, clicks:int64, ticketEnabled?:boolean, approvalEnabled?:boolean, createdAt:timestamp, updatedAt:timestamp}` `internal/asset/model.go -> Asset`
- `AssetDraft` `{assetId:UUID, fields:Field[], settings:PageSettings, micro:MicroDesign, link:ShortLinkSettings, html:string, revision:int, updatedBy:UUID, updatedAt:timestamp}` `internal/asset/model.go -> AssetDraft`
- `SaveDraftRequest` `{fields:Field[], settings:PageSettings, micro:MicroDesign, link:ShortLinkSettings, html:string, expectedRevision:int, metadata?:Metadata or null}` `internal/asset/service.go -> SaveDraftRequest`
- `WorkingCopy` `{copy_revision:int64, base_revision:int, updated_at:timestamp, expires_at:timestamp, draft?:AssetDraft or null, metadata?:Metadata or null}` `internal/asset/working_copy.go -> WorkingCopy`

## Acceptance scenarios

- [LOCK] [PAGE-WORKING-COPIES-001](../fixtures/page-working-copies.json) · Advance shared draft · `internal/asset/store.go -> SaveDraft`
  - Given `{"revision":5}`
  - When `{"expectedRevision":5}`
  - Then `200` · result `{"revision":6}` · effects `[]`
- [LOCK] [PAGE-WORKING-COPIES-002](../fixtures/page-working-copies.json) · Retain concurrent change · `internal/platform/http/asset_handler.go -> HandleSaveDraft`
  - Given `{"revision":6}`
  - When `{"expectedRevision":5}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [PAGE-WORKING-COPIES-003](../fixtures/page-working-copies.json) · No private copy access · `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy`
  - Given `{"session":false}`
  - When `{"method":"GET"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [PAGE-WORKING-COPIES-004](../fixtures/page-working-copies.json) · Reject negative revision · `internal/platform/http/working_copy_handler.go -> HandleWorkingCopy`
  - Given `{}`
  - When `{"copy_revision":-1}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [PAGE-WORKING-COPIES-005](../fixtures/page-working-copies.json) · Encoded draft over limit · `internal/platform/http/working_copy_handler.go -> workingCopyError`
  - Given `{"copy_revision":0}`
  - When `{"draftBytes":262145}`
  - Then `413` · result `{"code":"WORKING_COPY_TOO_LARGE"}` · effects `[]`
- [LOCK] [PAGE-WORKING-COPIES-006](../fixtures/page-working-copies.json) · Consumed copy · `internal/platform/http/working_copy_handler.go -> workingCopyError`
  - Given `{"ciphertext":null}`
  - When `{"action":"apply","expected_revision":2}`
  - Then `410` · result `{"code":"WORKING_COPY_EXPIRED"}` · effects `[]`
- [LOCK] [PAGE-WORKING-COPIES-007](../fixtures/page-working-copies.json) · Discard once · `internal/asset/working_copy.go -> Discard`
  - Given `{"copy_revision":2}`
  - When `{"copy_revision":2}`
  - Then `success` · result `{"copy_revision":3,"ciphertext":null}` · effects `[]`
- [LOCK] [PAGE-WORKING-COPIES-008](../fixtures/page-working-copies.json) · Stale second discard · `internal/platform/http/working_copy_handler.go -> workingCopyError`
  - Given `{"copy_revision":3}`
  - When `{"copy_revision":2}`
  - Then `409` · result `{"code":"WORKING_COPY_CONFLICT"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1136-1167, 2899-3011, 4106-4147, 4279-4316 | API schema · `/api/v1/assets/{id}/draft`, `/api/v1/assets/{id}/working-copy`, `/api/v1/assets/{id}/working-copy/apply` |
| `internal/asset/asset_test.go` | Primary 201-263 | Go checks · `TestOptimisticConcurrencyRevisionConflict` |
| `internal/asset/memory_clone.go` | Primary 1-57 | Domain rules · `cloneMemoryValue`, `cloneMemoryReflect` |
| `internal/asset/memory_clone_test.go` | Primary 1-34 | Go checks · `TestMemoryDraftReadDoesNotExposeStoredMicrositeMaps` |
| `internal/asset/model.go` | Primary 537-549 · Context (page-catalog) 1-27, 513-536 | Domain rules · `AssetDraft`, `AssetType`, `AssetStatus` |
| `internal/asset/service.go` | Primary 26-40, 214-247, 288-368 | Domain rules · `SaveDraftRequest`, `Service.SaveDraft`, `prepareDraft` |
| `internal/asset/store.go` | Primary 165-205, 891-975 | Persistence · `MemoryStore.SaveDraft`, `SQLStore.SaveDraft` |
| `internal/asset/working_copy.go` | Primary 1-195 | Domain rules · `WorkingCopy`, `WorkingCopyService`, `NewWorkingCopyService` |
| `internal/asset/working_copy_test.go` | Primary 1-150 | Go checks · `TestPostgresWorkingCopyEncryptionConflictAndRecovery`, `TestPostgresWorkingCopyConcurrentSavesAndDiscardAreFenced` |
| `internal/platform/http/asset_handler.go` | Primary 288-342 | HTTP handling · `AssetHandler.HandleSaveDraft` |
| `internal/platform/http/server.go` | Primary 290-294 | HTTP handling · `PUT /api/v1/assets/{id}/draft`, `GET /api/v1/assets/{id}/working-copy`, `PUT /api/v1/assets/{id}/working-copy` |
| `internal/platform/http/working_copy_handler.go` | Primary 1-101 | HTTP handling · `AssetHandler.SetWorkingCopies`, `AssetHandler.HandleWorkingCopy`, `workingCopyError` |
| `migrations/000001_initial_schema.up.sql` | Primary 231-251, 278-296 | Schema change · `asset_drafts`, `asset_working_copies` |
| `web/src/components/create-asset.tsx` | Primary 1-65, 84-575 | User actions · `CreationType`, `CreateAssetDialog`, `assetTypes` |
| `web/src/components/working-copy-recovery.tsx` | Primary 1-31 | User actions · `WorkingCopyRecovery`, `actorId`, `status` |
| `web/src/lib/asset-writes.ts` | Primary 1-12 | Client rules · `AssetWrites`, `clear` |
| `web/src/lib/go-api.ts` | Primary 29-64, 377-420, 524-532, 652-726, 1491-1510, 1867-1873 | Client API · `BackendAsset`, `BackendDraft`, `loadGoAssetDetail` |
| `web/src/lib/persistence-status.ts` | Primary 1-18 | Client rules · `AssetPersistence`, `PersistenceStatus`, `usePersistenceStatus` |
| `web/src/lib/store.ts` | Primary 106-187, 233-326, 341-356 | Client rules · `useWorkspace`, `editAuditTimes`, `workspaceWritesBlocked` |
| `web/tests/asset-writes.test.ts` | Primary 1-28 | Client checks · `publication sees the revision returned by an in-flight autosave`, `failed save blocks a publication already queued behind it, and permits explicit retry`, `release` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 212-237, 348-361 | Browser scenarios · `failed creation retains input, retries once, and persists the initial destination`, `edited title and slug persist after publication and reload`, `real external revision conflict stays visible and never publishes a stale draft` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 145-168 | Browser scenarios · `#015 Page template cancel is side-effect free and explicit slug survives a collision` |
| `web/tests/backend/working-copy.spec.ts` | Primary 1-29 | Browser scenarios · `failed save survives reload through a private recovery copy`, `a newer server edit requires review and a changed recovery copy cannot be discarded blindly`, `loss of a committed save response preserves recovery without publishing or duplicate writes` |
| `web/tests/persistence-status.test.ts` | Primary 1-13 | Client checks · `late acknowledgements and unrelated requests cannot label newer asset input Saved` |

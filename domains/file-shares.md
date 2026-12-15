# Asset grants, ownership and public delivery

Files & sharing · stage 2 · 17 files · 2946 LOC (2608 primary) · 9 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [file-library](file-library.md)

## Behavior and critical flows [LOCK]

- Workspace manager -> session, assets feature check, service and valid asset UUID. List or replace shares requires readable asset AND CanShare. GET -> `{shares:FileAssetShare[]}` in ascending creation order. Scope failures -> 404 NOT_FOUND, 403 FORBIDDEN, 503 ASSETS_UNAVAILABLE or 500 INTERNAL_ERROR. `internal/platform/http/file_asset_share_handler.go -> HandleListFileAssetShares` `internal/platform/http/file_asset_share_handler.go -> HandleReplaceFileAssetShares` `internal/platform/http/file_asset_share_handler.go -> HandleTransferFileAsset` `internal/platform/http/file_asset_share_handler.go -> respondShareError` `internal/fileasset/share.go -> ListShares` `internal/fileasset/share.go -> ReplaceShares` `internal/fileasset/store.go -> ListShares`

### Access and ownership

- `manager=super_admin OR owner OR (admin AND visibility!=private)`. Effective rights in order -> manager edit, workspace use, project use ONLY IF assigned ELSE no rights, public_link view, otherwise highest unexpired user, role or assigned-project grant. Expiry absent OR now < expiresAt. Rank view=1, use=2, edit=3. Higher includes lower AND edit enables sharing. IsOwner iff actual owner. `internal/fileasset/store.go -> canManage` `internal/fileasset/store.go -> GetAccess` `internal/fileasset/model.go -> accessRank`
- PUT `{shares:ShareInput[]}` replaces all grants, <=200 entries. Empty set removes all. Trim principalType, principalId and accessLevel. Require user/project with UUID or role with nonempty ID, unique pair of type and trimmed ID, and view/use/edit level. Invalid -> 400 INVALID_INPUT. `internal/fileasset/share.go -> ReplaceShares` `internal/fileasset/store.go -> ReplaceShares` `internal/platform/http/file_asset_share_handler.go -> HandleReplaceFileAssetShares`
- Transaction -> lock file and recheck manager OR unexpired edit grant -> load current grants -> delete and rebuild. IF supplied share ID already belongs to this file THEN preserve ID, grantor and creation time. ELSE allocate UUID, actor and current time. Bump file revision, commit, return `{shares:FileAssetShare[]}`. No expectedRevision comparison. `internal/fileasset/store.go -> ReplaceShares` `internal/fileasset/store.go -> canEditTx`
- Transfer -> POST newOwnerId nonzero UUID for active user with active workspace membership. Manager OR admin may transfer. Nonsuper admin NEVER takes another owner's private asset for self. Lock current file -> check transfer and target -> change owner AND increment revision -> return `{asset:FileAsset}`. Invalid target -> 400 INVALID_INPUT. `internal/fileasset/share.go -> TransferOwnership` `internal/fileasset/store.go -> canTransfer` `internal/fileasset/store.go -> TransferOwnership` `internal/platform/http/file_asset_share_handler.go -> HandleTransferFileAsset`
- [REDESIGN_CANDIDATE] Sharing panel -> add/remove user, role or project grants, transfer, choose visibility and download controls. Metadata save submits displayed expectedRevision, converts local expiry to ISO or null, empty maxDownloads to null, omits empty password/slug. Public URL `/f/{slug}`, downloadable 1024px QR with margin 4 and correction level M. `web/src/views/asset-library.tsx -> SharingPanel`

### Public link lifecycle

- Slug validation -> 1..120 lowercase ASCII letters, digits or hyphens. Public handlers require nonempty slug (400 INVALID_SLUG). SQL resolves global slug ONLY IF public_link, not deleted AND assets not explicitly disabled. Metadata and content require scan status neither pending nor quarantined. Missing or unavailable -> 404 NOT_FOUND, unconfigured -> 503 ASSETS_UNAVAILABLE, other -> 500 INTERNAL_ERROR. `internal/platform/http/file_asset_share_handler.go -> validSlug` `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicLibrary` `internal/fileasset/store.go -> GetPublicBySlug` `internal/fileasset/share.go -> PublicMeta` `internal/fileasset/share.go -> OpenPublic` `internal/fileasset/model.go -> availableAfterScan` `internal/platform/http/file_asset_share_handler.go -> respondPublicError`
- GET metadata -> PublicAsset even for expired or password-protected links. `expired=expiresAt set AND now>=expiresAt`, `unlocked=validGrant OR NOT passwordRequired`, `downloadsLeft=max(0,maxDownloads-downloadCount)` when capped ELSE omit. Expose only public fields including owner/workspace names. `internal/fileasset/share.go -> PublicMeta` `internal/fileasset/model.go -> PublicAsset`
- Unlock -> POST JSON <=4096 bytes. Configured limiter permits 5 attempts per IP and slug each minute, exceeded -> 429 RATE_LIMITED, limiter failure -> 503 SERVICE_UNAVAILABLE. No stored hash -> success. Otherwise blank -> 401 PASSWORD_REQUIRED, mismatch -> 401 INVALID_PASSWORD. Stored format bcrypt-sha256-v1 with domain-prefixed SHA-256 and bcrypt cost 12. Legacy bcrypt 2a/2b/2y accepted. `internal/platform/http/file_asset_share_handler.go -> HandleUnlockPublicLibrary` `internal/platform/http/file_asset_share_handler.go -> allowPublicUnlock` `internal/fileasset/share.go -> UnlockPublic` `internal/fileasset/password.go -> HashPassword` `internal/fileasset/password.go -> verifyBcrypt`
- Success 200 `{unlocked:true}` with cookie `tautan_file_` plus slug minus hyphens, scoped to `/api/v1/public/library/{slug}`, HttpOnly, configured Secure, SameSite Lax, 43200 seconds. Grant valid ONLY IF signing configured, expiry strictly future AND HMAC-SHA256 matches slug, current password hash and expiry. Password rotation invalidates earlier grants. `internal/platform/http/file_asset_share_handler.go -> HandleUnlockPublicLibrary` `internal/platform/http/file_asset_share_handler.go -> publicGrantCookieName` `internal/platform/http/file_asset_share_handler.go -> fileGrantSignature` `internal/platform/http/file_asset_share_handler.go -> publicGrantValid`
- Content and thumb GET -> open public bytes. IF expired THEN 410 LINK_EXPIRED, IF protected and no grant THEN 401 PASSWORD_REQUIRED. `download=1` requires allowDownload ELSE 403 DOWNLOAD_DISABLED. Consume one download atomically ONLY IF file active AND (cap absent OR count<cap). No remaining quota -> 410 DOWNLOAD_LIMIT. Preview -> open bytes then increment view count. `internal/platform/http/file_asset_share_handler.go -> servePublicContent` `internal/fileasset/share.go -> OpenPublic` `internal/fileasset/store.go -> ConsumeDownload`
- Public responses private, no-store. Byte responses set nosniff and quoted `id + 'v' + version` ETag. Download, SVG OR non-inline MIME -> attachment, SVG adds sandbox CSP. Thumb uses original content and requires image category after opening. `internal/platform/http/file_asset_share_handler.go -> servePublicContent` `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicLibrary` `internal/platform/http/file_asset_share_handler.go -> HandleUnlockPublicLibrary`
- Visitor screen -> load metadata, unavailable/retry state, show expiry or exhausted allowance, password prompt if locked. Image thumbnail, video, audio and PDF preview, unsupported fallback. Download eligibility `allowDownload AND NOT expired AND (downloadsLeft omitted OR >0)`. `web/src/views/public-file-share.tsx -> PublicFileShare`

### Scoped delivery

- Published page/microsite GET -> require trimmed slug and file UUID ELSE 400 INVALID_REQUEST. Resolve published target from context OR public service, absent -> 404 NOT_FOUND. Microsite additionally requires site AND block authorization (403 MICROSITE_LOCKED or BLOCK_LOCKED). Resolve published usage for exact workspace, target and file -> require same workspace AND scan availability -> return bytes with private no-store and nosniff. `internal/platform/http/file_asset_share_handler.go -> serveScopedLibraryAsset` `internal/fileasset/scoped.go -> ScopedAsset` `internal/fileasset/scoped.go -> OpenScoped`
- [INTENTIONAL_RULE] Scoped delivery uses publication authorization independently of public-link visibility, expiry, password and download limits. `download=1` OR SVG forces attachment. Internal workspace open requires matching workspace and available scan but does not require a published target. `internal/fileasset/scoped.go -> OpenScoped` `internal/fileasset/scoped.go -> OpenWorkspaceScoped` `internal/platform/http/file_asset_share_handler.go -> serveScopedLibraryAsset`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/file-assets/{id}/shares` | session AND assets feature check AND CanShare | — | `200 {shares:FileAssetShare[]}` | `internal/platform/http/server.go -> GET /api/v1/file-assets/{id}/shares` `internal/platform/http/file_asset_share_handler.go -> HandleListFileAssetShares` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/file-assets/{id}/shares` | session AND assets feature check AND CanShare | {shares:ShareInput[]} | `200 {shares:FileAssetShare[]}` | `internal/platform/http/server.go -> PUT /api/v1/file-assets/{id}/shares` `internal/platform/http/file_asset_share_handler.go -> HandleReplaceFileAssetShares` |
| [REDESIGN_CANDIDATE] `POST /api/v1/file-assets/{id}/transfer` | session AND assets feature check AND transfer access | `{newOwnerId:UUID}` | `200 {asset:FileAsset}` | `internal/platform/http/server.go -> POST /api/v1/file-assets/{id}/transfer` `internal/platform/http/file_asset_share_handler.go -> HandleTransferFileAsset` |
| [LOCK] `GET /api/v1/public/library/{slug}` | public link | — | `200 PublicAsset` | `internal/platform/http/server.go -> GET /api/v1/public/library/{slug}` `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicLibrary` |
| [LOCK] `POST /api/v1/public/library/{slug}/unlock` | public link | `{password:string}` | `200 {unlocked:true}` | `internal/platform/http/server.go -> POST /api/v1/public/library/{slug}/unlock` `internal/platform/http/file_asset_share_handler.go -> HandleUnlockPublicLibrary` |
| [LOCK] `GET /api/v1/public/library/{slug}/content` | public link AND content access | `?download:1` | `200 or 206 bytes` | `internal/platform/http/server.go -> GET /api/v1/public/library/{slug}/content` `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicLibraryContent` |
| [LOCK] `GET /api/v1/public/library/{slug}/thumb` | public link AND content access AND image | `?download:1` | `200 or 206 bytes` | `internal/platform/http/server.go -> GET /api/v1/public/library/{slug}/thumb` `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicLibraryThumb` |
| [LOCK] `GET /api/v1/public/pages/{slug}/library-assets/{id}` | published page usage | `?download:1` | `200 or 206 bytes` | `internal/platform/http/server.go -> GET /api/v1/public/pages/{slug}/library-assets/{id}` `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicPageLibraryAsset` |
| [LOCK] `GET /api/v1/public/microsites/{slug}/library-assets/{id}` | published microsite usage AND site and block access | `?download:1` | `200 or 206 bytes` | `internal/platform/http/server.go -> GET /api/v1/public/microsites/{slug}/library-assets/{id}` `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicMicrositeLibraryAsset` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListFileAssetShares | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID | `internal/platform/http/file_asset_share_handler.go -> HandleListFileAssetShares` |
| HandleReplaceFileAssetShares | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID<br>400 `INVALID_INPUT` — Malformed JSON body<br>400 `INVALID_INPUT` — Invalid share entry | `internal/platform/http/file_asset_share_handler.go -> HandleReplaceFileAssetShares` |
| HandleTransferFileAsset | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID<br>400 `INVALID_INPUT` — Malformed JSON body<br>400 `INVALID_INPUT` — newOwnerId must be a valid user ID<br>400 `INVALID_INPUT` — The target user is not a member of this workspace | `internal/platform/http/file_asset_share_handler.go -> HandleTransferFileAsset` |
| HandleGetPublicLibrary | 400 `INVALID_SLUG` — A share slug is required | `internal/platform/http/file_asset_share_handler.go -> HandleGetPublicLibrary` |
| HandleUnlockPublicLibrary | 400 `INVALID_SLUG` — A share slug is required<br>400 `INVALID_BODY` — Invalid JSON payload<br>401 `INVALID_PASSWORD` — Incorrect password<br>401 `PASSWORD_REQUIRED` — A password is required | `internal/platform/http/file_asset_share_handler.go -> HandleUnlockPublicLibrary` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `FileAsset` `{id:UUID, workspaceId:UUID, projectId?:UUID or null, ownerId:UUID, ownerName?:string, title:string, description:string, altText:string, slug:string, folder:string, tags:string[], category:string, originalName:string, mimeType:string, fileExt:string, sizeBytes:int64, sha256:string, meta?:RawMessage, visibility:string, allowDownload:boolean, expiresAt?:timestamp or null, maxDownloads?:int or null, downloadCount:int64, viewCount:int64, scanStatus:string, revision:int, version:int, createdAt:timestamp, updatedAt:timestamp, deletedAt?:timestamp or null}` `internal/fileasset/model.go -> FileAsset`
- `FileAssetShare` `{id:UUID, workspaceId:UUID, fileAssetId:UUID, principalType:string, principalId:string, accessLevel:string, grantedBy:UUID, expiresAt?:timestamp or null, createdAt:timestamp}` `internal/fileasset/model.go -> FileAssetShare`
- `ShareInput` `{id?:UUID or null, principalType:string, principalId:string, accessLevel:string, expiresAt?:timestamp or null}` `internal/fileasset/model.go -> ShareInput`
- `ShareAccess` `{canView:boolean, canUse:boolean, canEdit:boolean, isOwner:boolean, canShare:boolean, level:string}` `internal/fileasset/model.go -> ShareAccess`
- `FileAssetUsage` `{id:UUID, workspaceId:UUID, fileAssetId:UUID, targetAssetId:UUID, targetKind:string, snapshotState:string, slot:string, createdAt:timestamp}` `internal/fileasset/model.go -> FileAssetUsage`
- `PublicAsset` `{slug:string, title:string, description:string, category:string, mimeType:string, fileExt:string, sizeBytes:int64, originalName:string, workspaceName:string, ownerName:string, allowDownload:boolean, passwordRequired:boolean, unlocked:boolean, expired:boolean, downloadsLeft?:int or null, expiresAt?:timestamp or null, downloadCount:int64, viewCount:int64, version:int}` `internal/fileasset/model.go -> PublicAsset`

## Owner decisions

- [LEGACY_QUIRK] GetAccess returns early for workspace, project and public_link even with an explicit edit grant. The transactional edit check considers that grant. `internal/fileasset/store.go -> GetAccess` `internal/fileasset/store.go -> canEditTx`
- [LEGACY_QUIRK] After adding a grant on a private file the UI patches shared_users with the prior asset revision even though replacing shares increments it. `web/src/views/asset-library.tsx -> SharingPanel` `internal/fileasset/store.go -> ReplaceShares`
- [LEGACY_QUIRK] Download count is consumed before opening storage and before checking thumbnail category. Failed delivery may use allowance. `internal/fileasset/share.go -> OpenPublic` `internal/platform/http/file_asset_share_handler.go -> servePublicContent`

## Acceptance scenarios

- [LOCK] [FILE-SHARES-001](../fixtures/file-shares.json) · Strongest matching unexpired grant · `internal/fileasset/store.go -> GetAccess`
  - Given `{"visibility":"shared_users","owner":false,"admin":false,"grants":["view","edit"]}`
  - When `{"operation":"resolve"}`
  - Then `edit` · result `{"canShare":true,"canUse":true,"canView":true}` · effects `[]`
- [LOCK] [FILE-SHARES-002](../fixtures/file-shares.json) · Grant count limit · `internal/fileasset/share.go -> ReplaceShares`
  - Given `{"canShare":true}`
  - When `{"shareCount":201}`
  - Then `ErrInvalidInput` · result `{"changed":false}` · effects `[]`
- [LOCK] [FILE-SHARES-003](../fixtures/file-shares.json) · Duplicate role principal · `internal/fileasset/store.go -> ReplaceShares`
  - Given `{"manager":true}`
  - When `{"shares":[{"principalType":"role","principalId":"reviewer","accessLevel":"view"},{"principalType":"role","principalId":"reviewer","accessLevel":"use"}]}`
  - Then `ErrInvalidInput` · result `{"changed":false}` · effects `[]`
- [LOCK] [FILE-SHARES-004](../fixtures/file-shares.json) · Admin cannot self-transfer private file · `internal/fileasset/store.go -> TransferOwnership`
  - Given `{"role":"admin","owner":"other","visibility":"private","superAdmin":false}`
  - When `{"targetIsActor":true}`
  - Then `ErrForbidden` · result `{"owner":"other"}` · effects `[]`
- [LOCK] [FILE-SHARES-005](../fixtures/file-shares.json) · Clamp remaining downloads · `internal/fileasset/share.go -> PublicMeta`
  - Given `{"public":true,"scan":"clean","maxDownloads":2,"downloadCount":4}`
  - When `{"operation":"metadata"}`
  - Then `ok` · result `{"downloadsLeft":0}` · effects `[]`
- [LOCK] [FILE-SHARES-006](../fixtures/file-shares.json) · Expired at equality · `internal/platform/http/file_asset_share_handler.go -> servePublicContent`
  - Given `{"public":true,"scan":"clean","nowEqualsExpiry":true}`
  - When `{"download":1}`
  - Then `410` · result `{"code":"LINK_EXPIRED"}` · effects `[]`
- [LOCK] [FILE-SHARES-007](../fixtures/file-shares.json) · Second concurrent request loses last slot · `internal/fileasset/store.go -> ConsumeDownload`
  - Given `{"active":true,"maxDownloads":3,"downloadCount":3}`
  - When `{"operation":"consume"}`
  - Then `ErrDownloadLimitReached` · result `{"downloadCount":3}` · effects `[]`
- [LOCK] [FILE-SHARES-008](../fixtures/file-shares.json) · Site open but block locked · `internal/platform/http/file_asset_share_handler.go -> serveScopedLibraryAsset`
  - Given `{"siteGrant":true,"blockGrant":false,"published":true}`
  - When `{"kind":"microsite"}`
  - Then `403` · result `{"code":"BLOCK_LOCKED"}` · effects `[]`
- [LOCK] [FILE-SHARES-009](../fixtures/file-shares.json) · Invalid supplied password · `internal/platform/http/file_asset_share_handler.go -> HandleUnlockPublicLibrary`
  - Given `{"public":true,"passwordRequired":true,"allowed":true}`
  - When `{"passwordMatches":false,"nonblank":true}`
  - Then `401` · result `{"code":"INVALID_PASSWORD"}` · effects `[]`
- [LOCK] [FILE-SHARES-010](../fixtures/file-shares.json) · Missing authenticated principal at GET /api/v1/file-assets/{id}/shares · `internal/platform/http/file_asset_share_handler.go -> HandleListFileAssetShares`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/file-assets/{id}/shares"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 3163-3226, 3248-3319, 5313-5331, 5347-5368 | API schema · `/api/v1/file-assets/{id}/shares`, `/api/v1/file-assets/{id}/transfer`, `/api/v1/public/library/{slug}` |
| `internal/fileasset/fileasset_test.go` | Primary 181-234, 262-399, 443-474, 493-523 | Go checks · `TestExplicitShareGrantGrantsViewAndHidesFromStrangers`, `TestRoleShareGrantGivesUseWithoutEdit`, `TestTransferOwnershipMovesControl` |
| `internal/fileasset/memory_store.go` | Primary 265-448, 497-565 | Persistence · `MemoryStore.hasShareGrantLocked`, `MemoryStore.canEditLocked`, `MemoryStore.ListShares` |
| `internal/fileasset/model.go` | Primary 135-167, 215-235 · Context (file-library) 1-134, 168-201 | Domain rules · `FileAssetShare`, `ShareInput`, `ShareAccess` |
| `internal/fileasset/password.go` | Primary 1-39 | Domain rules · `HashPassword`, `verifyBcrypt`, `protectedHashPrefix` |
| `internal/fileasset/scoped.go` | Primary 1-84 | Domain rules · `publishedUsageStore`, `Service.ScopedAsset`, `Service.OpenScoped` |
| `internal/fileasset/share.go` | Primary 1-218 | Domain rules · `Service.ListShares`, `Service.ReplaceShares`, `Service.GetAccess` |
| `internal/fileasset/sqlstore_integration_test.go` | Primary 218-290 | Go checks · `TestSQLStoreProjectIsolationSharedLeakAndGlobalPublicSlug` |
| `internal/fileasset/store.go` | Primary 557-832, 904-1030 | Persistence · `canManage`, `canTransfer`, `SQLStore.canEditTx` |
| `internal/platform/http/file_asset_share_handler.go` | Primary 1-427 | HTTP handling · `validSlug`, `FileAssetHandler.HandleListFileAssetShares`, `FileAssetHandler.HandleReplaceFileAssetShares` |
| `internal/platform/http/server.go` | Primary 435-437, 441-450 · Context (file-library) 425-426, 429-430, 433-434 | HTTP handling · `GET /api/v1/file-assets/{id}/shares`, `PUT /api/v1/file-assets/{id}/shares`, `POST /api/v1/file-assets/{id}/transfer` |
| `migrations/000007_file_assets_module.up.sql` | Primary 60-80, 121-125 | Schema change · `file_asset_shares`, `idx_file_asset_shares_file`, `idx_file_asset_shares_principal` |
| `migrations/000008_file_assets_global_public_slug.up.sql` | Primary 1-5 | Schema change · `uq_file_assets_public_slug` |
| `web/src/lib/file-asset-api.ts` | Primary 233-356, 365-421 | Client API · `SharePrincipalType`, `ShareAccessLevel`, `FileAssetShare` |
| `web/src/views/asset-library.tsx` | Primary 519-740 | User actions · `SharingPanel`, `principalLabel`, `project` |
| `web/src/views/public-file-share.tsx` | Primary 1-178 | Screen · `FileAssetCategory`, `PublicFileAsset`, `PublicFileShare` |
| `internal/platform/http/file_asset_handler.go` | Context (file-library) 1-152, 717-728 | HTTP handling · `FileAssetHandler`, `NewFileAssetHandler`, `FileAssetHandler.SetAssetService` |

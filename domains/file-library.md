# Workspace asset library and content access

Files & sharing · stage 2 · 12 files · 2903 LOC (2903 primary) · 5 primary HTTP routes · 2 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [file-uploads](file-uploads.md)

## Behavior and critical flows [LOCK]

- Member -> session actor {workspaceId:UUID,userId:UUID,roleId:string,superAdmin:boolean,projectIds:UUID[]}. Require assets module unless no resolver or resolver failed. Explicit disabled -> 403 FORBIDDEN, no service -> 503 ASSETS_UNAVAILABLE. Each ID is UUID. Scope error mapping -> 404 NOT_FOUND, 403 FORBIDDEN, 503 ASSETS_UNAVAILABLE or 500 INTERNAL_ERROR. `internal/platform/http/file_asset_handler.go -> fileAssetActor` `internal/platform/http/file_asset_handler.go -> checkAssetsFeature` `internal/platform/http/file_asset_handler.go -> requireService` `internal/platform/http/file_asset_handler.go -> respondScopeError`
- [REDESIGN_CANDIDATE] Grid default mine, newest first. Switch grid/list, scope, category, search and sort. Request up to 500 items. Upload button requires create AND enabled assets, settings requires settings permission. Empty results offer upload when allowed. Asset multipart requests reserve 2 MiB for form framing. `internal/platform/http/file_asset_handler.go -> fileAssetMultipartOverhead` `web/src/views/asset-library.tsx -> AssetLibrary`

### Listing and detail

- GET query `{scope?:string,category?:string,folder?:string,q?:string,unused?:string,sort?:string,project_id?:UUID,limit?:int,offset?:int}` -> 200 `{assets:FileAsset[]}`. Trim strings. IF valid project UUID THEN require access. Apply limit ONLY IF 1..500, offset ONLY IF positive. SQL includes ONLY active workspace files. `internal/platform/http/file_asset_handler.go -> HandleListFileAssets` `internal/fileasset/store.go -> List`
- `P=visibility project AND (super_admin OR project assigned)`, `G=unexpired explicit user OR role OR assigned-project grant`. Expiration must be absent OR > now. mine -> owner. shared -> nonowner AND (workspace visibility OR P OR G). workspace -> workspace visibility OR P. public -> public_link. Other or absent -> admin OR super_admin OR owner OR workspace OR public_link OR P OR G. `internal/fileasset/store.go -> List`
- Combine exact category, folder and project with literal case-insensitive substring q on title, original name, description or any tag. Escape percent, underscore and backslash. `unused=true` excludes any usage. Sort name -> title ASC, largest -> size DESC, downloads -> download count DESC then created DESC, default created DESC. `internal/fileasset/store.go -> List` `internal/fileasset/store.go -> escapeLike`
- GET detail -> `{asset:FileAsset,usages:FileAssetUsage[]}`. Workspace and not deleted mandatory. Permit owner, admin, super_admin, workspace/public_link, matching project visibility OR share CanView. Other viewers -> 404 NOT_FOUND. Usage lookup errors are ignored. `internal/platform/http/file_asset_handler.go -> HandleGetFileAsset` `internal/fileasset/service.go -> Get` `internal/fileasset/service.go -> canView` `internal/fileasset/store.go -> Get` `internal/fileasset/service.go -> ListUsages`

### Conditional metadata mutation

- PATCH requires integer expectedRevision. Optional title, description, altText, folder, visibility, password and slug strings, allowDownload boolean, tags string array. Null on these fields leaves unchanged. Trim title and reject empty. Trim description, altText, folder. Replace tags as supplied. `projectId?:UUID|null, expiresAt?:RFC3339|null, maxDownloads?:int|null` support explicit clear. Require accessible project and nonnegative maximum. Normalize expiry to UTC. `internal/platform/http/file_asset_handler.go -> HandleUpdateFileAsset` `internal/fileasset/store.go -> Update`
- Allowed visibility private, shared_users, project, workspace, public_link. Final project visibility requires nonnull project. Supplied slug -> trim, empty clears, ELSE require URL-safe <=120 bytes. Trim password, blank clears, ELSE hash. IF changing to public_link AND slug omitted AND stored slug empty THEN generate from current title, fallback first eight UUID characters. `internal/fileasset/service.go -> Update` `internal/fileasset/service.go -> isValidVisibility` `internal/platform/http/file_asset_handler.go -> HandleUpdateFileAsset` `internal/fileasset/store.go -> Update` `internal/fileasset/service.go -> shortSlug`
- Slug generation -> lowercase ASCII letters/digits retained, space, hyphen, underscore and dot runs collapse to one hyphen, ignore other characters, trim edge hyphens, truncate to 60 bytes and trim hyphens again. SQL lock active workspace row -> require edit rights AND matching revision -> metadata update, revision+1, version unchanged. Invalid input -> 400 INVALID_INPUT. Conflict -> 409 REVISION_CONFLICT or SLUG_TAKEN. Success -> 200 `{asset:FileAsset}`. `internal/fileasset/service.go -> slugify` `internal/fileasset/store.go -> lockAndLoad` `internal/fileasset/store.go -> Update` `internal/platform/http/file_asset_handler.go -> HandleUpdateFileAsset`

### Content and thumbnail

- Session GET content or thumb with optional `download=1` -> byte stream with range support. Same read gates, pending/quarantined scan -> 404 NOT_FOUND. For another owner's private bytes a nonsuper admin additionally needs CanView. Thumbnail requires image category, use stored JPEG when available ELSE original and its MIME. `internal/fileasset/service.go -> Open` `internal/fileasset/service.go -> OpenThumb` `internal/fileasset/model.go -> availableAfterScan` `internal/platform/http/file_asset_handler.go -> serveContent`
- Inline ONLY IF download !=1 AND extension/MIME does NOT indicate SVG AND MIME image, video, audio, application/pdf OR text. Otherwise attachment with double quotes and line breaks removed from name. SVG gets sandbox CSP, default-src none, inline styles. Set nosniff, private max-age=300, quoted ETag `id + 'v' + version`. Full GET without Range increments view counter including thumbnail, counter error ignored. `internal/platform/http/file_asset_handler.go -> serveContent` `internal/platform/http/file_asset_handler.go -> isSVGAsset` `internal/platform/http/file_asset_handler.go -> isInlineMIME` `internal/platform/http/file_asset_handler.go -> sanitizeDisposition` `internal/fileasset/service.go -> CountView`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/file-assets` | session AND assets feature check | `?scope:string, ?category:string, ?folder:string, ?q:string, ?unused:string, ?sort:string, ?project_id:UUID, ?limit:int, ?offset:int` | `200 {assets:FileAsset[]}` | `internal/platform/http/server.go -> GET /api/v1/file-assets` `internal/platform/http/file_asset_handler.go -> HandleListFileAssets` |
| [REDESIGN_CANDIDATE] `GET /api/v1/file-assets/{id}` | session AND assets feature check AND read access | — | `200 {asset:FileAsset,usages:FileAssetUsage[]}` | `internal/platform/http/server.go -> GET /api/v1/file-assets/{id}` `internal/platform/http/file_asset_handler.go -> HandleGetFileAsset` |
| [REDESIGN_CANDIDATE] `PATCH /api/v1/file-assets/{id}` | session AND assets feature check AND edit access | `{expectedRevision:int,title?:string,description?:string,altText?:string,folder?:string,tags?:string[],projectId?:UUID or null,visibility?:string,allowDownload?:boolean,slug?:string,password?:string,expiresAt?:timestamp or null,maxDownloads?:int or null}` | `200 {asset:FileAsset}` | `internal/platform/http/server.go -> PATCH /api/v1/file-assets/{id}` `internal/platform/http/file_asset_handler.go -> HandleUpdateFileAsset` |
| [REDESIGN_CANDIDATE] `GET /api/v1/file-assets/{id}/content` | session AND assets feature check AND content access | `?download:1, Range header optional` | `200 or 206 bytes` | `internal/platform/http/server.go -> GET /api/v1/file-assets/{id}/content` `internal/platform/http/file_asset_handler.go -> HandleGetFileAssetContent` |
| [REDESIGN_CANDIDATE] `GET /api/v1/file-assets/{id}/thumb` | session AND assets feature check AND content access AND image | `?download:1, Range header optional` | `200 or 206 bytes` | `internal/platform/http/server.go -> GET /api/v1/file-assets/{id}/thumb` `internal/platform/http/file_asset_handler.go -> HandleGetFileAssetThumb` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListFileAssets | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Not assigned to this project<br>500 `INTERNAL_ERROR` — Failed to list assets | `internal/platform/http/file_asset_handler.go -> HandleListFileAssets` |
| HandleGetFileAsset | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID | `internal/platform/http/file_asset_handler.go -> HandleGetFileAsset` |
| HandleUpdateFileAsset | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID<br>400 `INVALID_INPUT` — Malformed JSON body<br>400 `INVALID_INPUT` — expectedRevision is required<br>400 `INVALID_INPUT` — Slug must be 1-120 URL-safe characters<br>500 `INTERNAL_ERROR` — Failed to secure the password<br>400 `INVALID_INPUT` — expiresAt must be an RFC3339 string or null<br>400 `INVALID_INPUT` — expiresAt must be an RFC3339 timestamp<br>400 `INVALID_INPUT` — maxDownloads must be a non-negative integer<br>400 `INVALID_INPUT` — Invalid projectId<br>403 `FORBIDDEN` — Not assigned to this project<br>409 `REVISION_CONFLICT` — The asset changed. Reload before editing.<br>409 `SLUG_TAKEN` — This public link slug is already in use<br>400 `INVALID_INPUT` — invalid input | `internal/platform/http/file_asset_handler.go -> HandleUpdateFileAsset` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `FileAsset` `{id:UUID, workspaceId:UUID, projectId?:UUID or null, ownerId:UUID, ownerName?:string, title:string, description:string, altText:string, slug:string, folder:string, tags:string[], category:string, originalName:string, mimeType:string, fileExt:string, sizeBytes:int64, sha256:string, meta?:RawMessage, visibility:string, allowDownload:boolean, expiresAt?:timestamp or null, maxDownloads?:int or null, downloadCount:int64, viewCount:int64, scanStatus:string, revision:int, version:int, createdAt:timestamp, updatedAt:timestamp, deletedAt?:timestamp or null}` `internal/fileasset/model.go -> FileAsset`
- `FileAssetUsage` `{id:UUID, workspaceId:UUID, fileAssetId:UUID, targetAssetId:UUID, targetKind:string, snapshotState:string, slot:string, createdAt:timestamp}` `internal/fileasset/model.go -> FileAssetUsage`
- `Usage` `{workspaceBytes:int64, workspaceFiles:int, userBytes:int64, userFiles:int}` `internal/fileasset/store.go -> Usage`

## Owner decisions

- [LEGACY_QUIRK] Invalid project_id and out-of-range list limits are ignored. With no positive limit PostgreSQL adds no LIMIT. `internal/platform/http/file_asset_handler.go -> HandleListFileAssets` `internal/fileasset/store.go -> List`
- [LEGACY_QUIRK] Feature read errors permit processing. `internal/platform/http/file_asset_handler.go -> checkAssetsFeature`

## Acceptance scenarios

- [LOCK] [FILE-LIBRARY-001](../fixtures/file-library.json) · Shared excludes own asset · `internal/fileasset/store.go -> List`
  - Given `{"workspace":"W","actor":"U","owner":"U","visibility":"workspace"}`
  - When `{"scope":"shared"}`
  - Then `ok` · result `{"included":false}` · effects `[]`
- [LOCK] [FILE-LIBRARY-002](../fixtures/file-library.json) · Active project share allows search · `internal/fileasset/store.go -> List`
  - Given `{"actorProjects":["P"],"grantProject":"P","grantUnexpired":true,"owner":"other","title":"Report"}`
  - When `{"scope":"shared","q":"por"}`
  - Then `ok` · result `{"included":true}` · effects `[]`
- [LOCK] [FILE-LIBRARY-003](../fixtures/file-library.json) · Normalize title separators · `internal/fileasset/service.go -> slugify`
  - Given `{}`
  - When `{"title":" A_B..C - "}`
  - Then `slug` · result `{"value":"a-b-c"}` · effects `[]`
- [LOCK] [FILE-LIBRARY-004](../fixtures/file-library.json) · Negative download cap · `internal/platform/http/file_asset_handler.go -> HandleUpdateFileAsset`
  - Given `{"authorized":true,"revision":2}`
  - When `{"expectedRevision":2,"maxDownloads":-1}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [FILE-LIBRARY-005](../fixtures/file-library.json) · Revision race · `internal/platform/http/file_asset_handler.go -> HandleUpdateFileAsset`
  - Given `{"authorized":true,"revision":3}`
  - When `{"expectedRevision":2,"title":"Next"}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [FILE-LIBRARY-006](../fixtures/file-library.json) · Admin metadata rights do not suffice · `internal/fileasset/service.go -> Open`
  - Given `{"role":"admin","superAdmin":false,"owner":"other","visibility":"private","canView":false,"scanStatus":"clean"}`
  - When `{"operation":"open"}`
  - Then `ErrForbidden` · result `{"bytesServed":false}` · effects `[]`
- [LOCK] [FILE-LIBRARY-007](../fixtures/file-library.json) · Quarantine blocks content · `internal/fileasset/model.go -> availableAfterScan`
  - Given `{"scanStatus":"quarantined"}`
  - When `{"operation":"read"}`
  - Then `deny` · result `{"available":false}` · effects `[]`
- [LOCK] [FILE-LIBRARY-008](../fixtures/file-library.json) · SVG forced attachment · `internal/platform/http/file_asset_handler.go -> serveContent`
  - Given `{"authorized":true,"scanStatus":"clean","fileExt":".svg","mime":"image/svg+xml"}`
  - When `{"download":0}`
  - Then `attachment` · result `{"inline":false,"sandbox":true}` · effects `[]`
- [LOCK] [FILE-LIBRARY-009](../fixtures/file-library.json) · Missing authenticated principal at GET /api/v1/file-assets · `internal/platform/http/file_asset_handler.go -> HandleListFileAssets`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/file-assets"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 3012-3134, 5281-5312 | API schema · `/api/v1/file-assets`, `/api/v1/file-assets/{id}`, `FileAsset` |
| `internal/fileasset/fileasset_test.go` | Primary 99-156 | Go checks · `TestDefaultPrivateIsolation`, `TestUpdateOptimisticLock`, `TestSoftDeleteHidesAsset` |
| `internal/fileasset/memory_store.go` | Primary 1-34, 117-264 | Persistence · `MemoryStore`, `NewMemoryStore`, `MemoryStore.List` |
| `internal/fileasset/model.go` | Primary 1-134, 168-201 | Domain rules · `FileAsset.availableAfterScan`, `FileAsset`, `FileAssetUsage` |
| `internal/fileasset/service.go` | Primary 172-231, 323-403, 463-550 | Domain rules · `Service.List`, `Service.Get`, `Service.Update` |
| `internal/fileasset/sqlstore_integration_test.go` | Primary 1-116, 151-217 | Go checks · `TestMigrationAndSQLStore`, `TestSQLStoreUsagesAndScopedEmbed`, `png` |
| `internal/fileasset/store.go` | Primary 1-117, 251-556, 1031-1048 | Persistence · `Usage`, `Store`, `UpdatePatch` |
| `internal/platform/http/file_asset_handler.go` | Primary 1-152, 325-626, 717-728 | HTTP handling · `FileAssetHandler`, `NewFileAssetHandler`, `FileAssetHandler.SetAssetService` |
| `internal/platform/http/server.go` | Primary 425-426, 429-430, 433-434 | HTTP handling · `GET /api/v1/file-assets`, `GET /api/v1/file-assets/{id}`, `PATCH /api/v1/file-assets/{id}` |
| `migrations/000007_file_assets_module.up.sql` | Primary 1-59, 81-120, 126-131 | Schema change · `workspaces`, `file_assets`, `file_asset_usages` |
| `web/src/lib/file-asset-api.ts` | Primary 1-232, 357-364 | Client API · `FileAssetCategory`, `FileAssetVisibility`, `FileAsset` |
| `web/src/views/asset-library.tsx` | Primary 1-518, 741-892 | Screen / User actions · `AssetSettings`, `AssetUsage`, `FileAsset` |

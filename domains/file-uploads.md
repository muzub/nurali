# File intake, replacement and storage limits

Files & sharing · stage 2 · 15 files · 2880 LOC (2472 primary) · 5 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-settings](workspace-settings.md)

## Behavior and critical flows [LOCK]

- Workspace uploader -> session AND PermCreate AND assets feature check AND storage service for upload and upload-policy. Replacement -> session, feature and service, editable existing asset. Settings GET and PUT -> session AND PermSettings AND service. `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset` `internal/platform/http/file_asset_handler.go -> HandleGetAssetUploadPolicy` `internal/platform/http/file_asset_handler.go -> HandleReplaceFileAsset` `internal/fileasset/store.go -> ReplaceContent` `internal/platform/http/file_asset_handler.go -> HandleGetAssetSettings` `internal/platform/http/file_asset_handler.go -> HandleUpdateAssetSettings`
- [REDESIGN_CANDIDATE] Asset settings screen loads settings and usage -> toggle extensions, adjust category caps `max(1,round(MiB))*1048576`, quotas and SVG switch -> submit settings and displayed revision. SQL locks workspace -> require matching expectedRevision -> normalize -> increment revision -> persist. Missing revision -> 400 INVALID_INPUT, stale -> 409 REVISION_CONFLICT. `web/src/views/settings/tab-assets.tsx -> AssetsSettings` `internal/fileasset/store.go -> UpdateSettings` `internal/platform/http/file_asset_handler.go -> HandleUpdateAssetSettings`
- Settings response `{settings:AssetSettings,usage:AssetUsage}`, `AssetUsage={workspaceBytes:int64,workspaceFiles:int,userBytes:int64,userFiles:int}`. Settings use the zero UUID for owner counts. Usage lookup errors do not block the settings response. `internal/fileasset/service.go -> GetSettings` `internal/fileasset/service.go -> UpdateSettings` Policy GET -> `{rules:UploadRule[]}` from allowed extensions excluding denylist AND disabled SVG. `internal/platform/http/file_asset_handler.go -> HandleGetAssetSettings` `internal/platform/http/file_asset_handler.go -> HandleUpdateAssetSettings` `web/src/lib/file-asset-api.ts -> AssetUsage` `internal/fileasset/store.go -> StorageUsage` `internal/fileasset/service.go -> UploadPolicy` `internal/platform/http/file_asset_handler.go -> HandleGetAssetUploadPolicy`

### Settings and inspection

- Defaults revision 1, SVG disabled, workspace 10240 MiB, owner 500 MiB and 1000 files. Category limits in MiB image 5, document 15, audio 20, video 50, archive 25, other 10. Default extensions png jpg jpeg webp gif, pdf docx doc xlsx xls pptx ppt txt csv md, mp4 webm and zip. `internal/fileasset/settings.go -> DefaultSettings` `internal/fileasset/settings.go -> DefaultMaxSizeByCategory` `internal/fileasset/settings.go -> DefaultAllowedExtensions`
- Missing OR empty extension array -> defaults. Otherwise trim, lowercase, drop blanks, prepend dot as needed, strip denylist. NEVER allow exe msi dll bat cmd sh ps1 php js mjs html htm xhtml jar apk. Missing/nonpositive category limits or quotas -> corresponding defaults. Malformed stored settings -> defaults. `internal/fileasset/settings.go -> NormalizeSettings` `internal/fileasset/settings.go -> denylist` `internal/fileasset/settings.go -> ParseSettings`
- Other recognized extensions by category include image bmp svg tiff tif, video mov avi, audio mp3 wav ogg m4a aac, archive rar 7z tar gz. Remaining extensions -> other. Require allowed lowercase filename extension. For SVG additionally require enabled flag AND head containing literal `<svg`. `internal/fileasset/settings.go -> categoryByExt` `internal/fileasset/settings.go -> CategoryForExt` `internal/fileasset/settings.go -> ValidateHead` `internal/fileasset/settings.go -> looksLikeSVG` `internal/fileasset/service.go -> Upload`
- Check first <=512 bytes. Raster, video and audio require recognized category signatures, use detected MIME. PDF -> %PDF, modern Office -> ZIP, legacy Office -> compound file, text, CSV or Markdown -> UTF-8 without NUL, archives -> matching ZIP, RAR, 7z, gzip or tar signature. Other -> application/octet-stream. `internal/fileasset/local_storage.go -> Save` `internal/fileasset/object_storage.go -> Save` `internal/fileasset/settings.go -> ValidateHead` `internal/fileasset/settings.go -> detectImageMIME` `internal/fileasset/settings.go -> detectVideoMIME` `internal/fileasset/settings.go -> detectAudioMIME` `internal/fileasset/settings.go -> validateDocument` `internal/fileasset/settings.go -> validateArchive` `internal/fileasset/settings.go -> isPlainText`

### Atomic writes and cleanup

- Upload multipart file required, optional strings title, description, altText, folder, projectId and comma-separated tags. Trim metadata. Parseable project requires assignment. Invalid UUID string is ignored. File request cap = largest configured category limit (fallback 50 MiB) + 2 MiB multipart overhead. Multipart parse failure -> 413 FILE_TOO_LARGE. `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset` `internal/platform/http/file_asset_handler.go -> HandleReplaceFileAsset` `internal/fileasset/service.go -> Upload`
- Clean basename, remove control characters, fallback upload. Stage with scanner and category cap. For non-SVG images strip JPEG markers E1/EC/ED/FE, PNG eXIf/tEXt/iTXt/zTXt, WebP EXIF/XMP where applicable. Optional thumbnail fits 400 pixels, skip IF invalid dimensions OR width or height >8192 OR >40000000 pixels. `internal/fileasset/settings.go -> CleanOriginalName` `internal/fileasset/service.go -> prepareUpload` `internal/fileasset/service.go -> Upload` `internal/fileasset/image_process.go -> stripImageMetadata` `internal/fileasset/image_process.go -> stripJPEGMetadata` `internal/fileasset/image_process.go -> stripPNGMetadata` `internal/fileasset/image_process.go -> stripWebPMetadata` `internal/fileasset/image_process.go -> generateThumbnail`
- Save blob with SHA-256 under `file-assets/{workspaceId}/{assetId}/{UUID}{extension}`. Local path must stay under storage root. Object key must have file-assets/ prefix and no empty, . or .. segments. NEVER expose storage paths in FileAsset DTO. `internal/fileasset/local_storage.go -> objectKey` `internal/fileasset/local_storage.go -> Save` `internal/fileasset/local_storage.go -> safeStoragePath` `internal/fileasset/object_storage.go -> Save` `internal/fileasset/object_storage.go -> safeObjectKey` `internal/fileasset/model.go -> FileAsset`
- Default owner=actor, title=trimmed title ELSE basename minus extension ELSE full name. Private, downloads allowed, scan clean, revision 0, version 1. Lock workspace -> reject IF workspaceBytes+size > limit OR ownerBytes+size > limit OR activeOwnerFiles >= limit. Insert failure -> clean new objects. Success -> 201 `{asset:FileAsset}`. `internal/fileasset/service.go -> Upload` `internal/fileasset/store.go -> Insert` `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset`
- Replace multipart file + integer expectedRevision -> same category ONLY, repeat checks, stage new bytes, recheck edit access and revision under lock, apply byte quotas ONLY IF delta=newSize-oldSize >0, refresh name, extension, MIME, size, hash, thumbnail and scan status, increment version AND revision. Failure -> remove staged objects. Success -> remove old objects, 200 `{asset:FileAsset}`. `internal/fileasset/service.go -> Replace` `internal/fileasset/store.go -> ReplaceContent` `internal/platform/http/file_asset_handler.go -> HandleReplaceFileAsset`
- Replacement incompatible -> 400 INVALID_INPUT, forbidden -> 403 FORBIDDEN, stale -> 409 REVISION_CONFLICT. Scan rejection -> 422 UPLOAD_SCAN_REJECTED, scanner unavailable -> 503 UPLOAD_SCAN_UNAVAILABLE (shared [system contract](../SYSTEM_CONTRACT.md)). Shared remaining errors -> type 415 UNSUPPORTED_MEDIA_TYPE, size 413 FILE_TOO_LARGE, quota 413 QUOTA_EXCEEDED, missing 404 NOT_FOUND, other 500 INTERNAL_ERROR. `internal/platform/http/file_asset_handler.go -> HandleReplaceFileAsset` `internal/platform/http/file_asset_handler.go -> respondUploadError`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/file-assets` | session AND assets feature check AND PermCreate | `multipart {file:binary,projectId?:UUID,tags?:string,title?:string,description?:string,altText?:string,folder?:string}` | `201 {asset:FileAsset}` | `internal/platform/http/server.go -> POST /api/v1/file-assets` `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset` |
| [REDESIGN_CANDIDATE] `GET /api/v1/file-assets/upload-policy` | session AND assets feature check AND PermCreate | — | `200 {rules:UploadRule[]}` | `internal/platform/http/server.go -> GET /api/v1/file-assets/upload-policy` `internal/platform/http/file_asset_handler.go -> HandleGetAssetUploadPolicy` |
| [REDESIGN_CANDIDATE] `POST /api/v1/file-assets/{id}/replace` | session AND assets feature check AND edit access | `multipart {file:binary,expectedRevision:int}` | `200 {asset:FileAsset}` | `internal/platform/http/server.go -> POST /api/v1/file-assets/{id}/replace` `internal/platform/http/file_asset_handler.go -> HandleReplaceFileAsset` |
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/asset-settings` | session AND PermSettings | — | `200 {settings:AssetSettings,usage:AssetUsage}` | `internal/platform/http/server.go -> GET /api/v1/workspace/asset-settings` `internal/platform/http/file_asset_handler.go -> HandleGetAssetSettings` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/workspace/asset-settings` | session AND PermSettings | `{expectedRevision:int,allowedExtensions?:string[],maxSizeByCategory?:map<string,int64>,quota?:AssetQuota,svgEnabled?:boolean}` | `200 {settings:AssetSettings,usage:AssetUsage}` | `internal/platform/http/server.go -> PUT /api/v1/workspace/asset-settings` `internal/platform/http/file_asset_handler.go -> HandleUpdateAssetSettings` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleUploadFileAsset | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — You are not allowed to upload assets<br>500 `INTERNAL_ERROR` — Failed to load asset settings<br>413 `FILE_TOO_LARGE` — File exceeds the maximum allowed size<br>400 `MISSING_FILE` — A file field is required<br>403 `FORBIDDEN` — Not assigned to this project | `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset` |
| HandleGetAssetUploadPolicy | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — You are not allowed to upload assets<br>500 `INTERNAL_ERROR` — Failed to load upload limits | `internal/platform/http/file_asset_handler.go -> HandleGetAssetUploadPolicy` |
| HandleReplaceFileAsset | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID<br>500 `INTERNAL_ERROR` — Failed to load asset settings<br>413 `FILE_TOO_LARGE` — File exceeds the maximum allowed size<br>400 `MISSING_FILE` — A file field is required<br>400 `INVALID_INPUT` — expectedRevision is required<br>409 `REVISION_CONFLICT` — The asset changed. Reload before replacing the file.<br>403 `FORBIDDEN` — You are not allowed to replace this file<br>400 `INVALID_INPUT` — The replacement must use the same file category | `internal/platform/http/file_asset_handler.go -> HandleReplaceFileAsset` |
| HandleGetAssetSettings | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions to view asset settings<br>500 `INTERNAL_ERROR` — Failed to load asset settings | `internal/platform/http/file_asset_handler.go -> HandleGetAssetSettings` |
| HandleUpdateAssetSettings | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions to update asset settings<br>400 `INVALID_INPUT` — Malformed JSON body<br>400 `INVALID_INPUT` — expectedRevision is required<br>409 `REVISION_CONFLICT` — Asset settings changed. Reload before saving.<br>500 `INTERNAL_ERROR` — Failed to update asset settings | `internal/platform/http/file_asset_handler.go -> HandleUpdateAssetSettings` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `FileAsset` `{id:UUID, workspaceId:UUID, projectId?:UUID or null, ownerId:UUID, ownerName?:string, title:string, description:string, altText:string, slug:string, folder:string, tags:string[], category:string, originalName:string, mimeType:string, fileExt:string, sizeBytes:int64, sha256:string, meta?:RawMessage, visibility:string, allowDownload:boolean, expiresAt?:timestamp or null, maxDownloads?:int or null, downloadCount:int64, viewCount:int64, scanStatus:string, revision:int, version:int, createdAt:timestamp, updatedAt:timestamp, deletedAt?:timestamp or null}` `internal/fileasset/model.go -> FileAsset`
- `FileAssetUsage` `{id:UUID, workspaceId:UUID, fileAssetId:UUID, targetAssetId:UUID, targetKind:string, snapshotState:string, slot:string, createdAt:timestamp}` `internal/fileasset/model.go -> FileAssetUsage`
- `UploadRule` `{extension:string, category:string, maxBytes:int64}` `internal/fileasset/service.go -> UploadRule`
- `AssetQuota` `{workspaceBytes:int64, userBytes:int64, maxFilesPerUser:int}` `internal/fileasset/settings.go -> AssetQuota`
- `AssetSettings` `{revision:int, allowedExtensions:string[], maxSizeByCategory:map[string]int64, quota:AssetQuota, svgEnabled:boolean}` `internal/fileasset/settings.go -> AssetSettings`

## Owner decisions

- [LEGACY_QUIRK] Soft-deleted bytes still count toward both quotas while owner file count excludes soft-deleted rows. `internal/fileasset/store.go -> Insert` `internal/fileasset/store.go -> StorageUsage`
- [LEGACY_QUIRK] Invalid projectId silently produces an unscoped upload. `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset`

## Acceptance scenarios

- [LOCK] [FILE-UPLOADS-001](../fixtures/file-uploads.json) · Default privacy and state · `internal/fileasset/service.go -> Upload`
  - Given `{"authorized":true,"withinQuota":true}`
  - When `{"filename":"card.png","validPNG":true}`
  - Then `created` · result `{"visibility":"private","revision":0,"version":1,"allowDownload":true}` · effects `[]`
- [LOCK] [FILE-UPLOADS-002](../fixtures/file-uploads.json) · Denylist wins over explicit configuration · `internal/fileasset/settings.go -> NormalizeSettings`
  - Given `{}`
  - When `{"allowedExtensions":[" PNG ",".EXE","js"]}`
  - Then `normalized` · result `{"allowedExtensions":[".png"]}` · effects `[]`
- [LOCK] [FILE-UPLOADS-003](../fixtures/file-uploads.json) · Empty input restores quota defaults · `internal/fileasset/settings.go -> NormalizeSettings`
  - Given `{}`
  - When `{"quota":{"workspaceBytes":0,"userBytes":0,"maxFilesPerUser":0}}`
  - Then `normalized` · result `{"quota":{"workspaceBytes":10737418240,"userBytes":524288000,"maxFilesPerUser":1000}}` · effects `[]`
- [LOCK] [FILE-UPLOADS-004](../fixtures/file-uploads.json) · One byte over owner limit · `internal/fileasset/store.go -> Insert`
  - Given `{"userBytes":90,"userLimit":100,"workspaceAvailable":true,"fileCountAvailable":true}`
  - When `{"sizeBytes":11}`
  - Then `ErrQuotaExceeded` · result `{"inserted":false}` · effects `[]`
- [LOCK] [FILE-UPLOADS-005](../fixtures/file-uploads.json) · Cross-category replacement · `internal/platform/http/file_asset_handler.go -> HandleReplaceFileAsset`
  - Given `{"authorized":true,"currentCategory":"image","revision":1}`
  - When `{"expectedRevision":1,"filename":"paper.pdf"}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [FILE-UPLOADS-006](../fixtures/file-uploads.json) · Concurrent settings update · `internal/platform/http/file_asset_handler.go -> HandleUpdateAssetSettings`
  - Given `{"PermSettings":true,"revision":3}`
  - When `{"expectedRevision":2}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [FILE-UPLOADS-007](../fixtures/file-uploads.json) · Create permission missing · `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset`
  - Given `{"session":true,"PermCreate":false}`
  - When `{"method":"POST"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [FILE-UPLOADS-008](../fixtures/file-uploads.json) · Invalid raster signature · `internal/fileasset/settings.go -> ValidateHead`
  - Given `{"svgEnabled":false}`
  - When `{"ext":".png","head":"plain"}`
  - Then `ErrDisallowedFileType` · result `{"accepted":false}` · effects `[]`
- [LOCK] [FILE-UPLOADS-009](../fixtures/file-uploads.json) · Missing authenticated principal at POST /api/v1/file-assets · `internal/platform/http/file_asset_handler.go -> HandleUploadFileAsset`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/file-assets"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 3135-3162, 3227-3247, 5332-5346 | API schema · `/api/v1/file-assets/{id}/replace`, `/api/v1/workspace/asset-settings`, `AssetSettings` |
| `internal/fileasset/fileasset_test.go` | Primary 1-98, 157-180, 235-261, 400-442, 475-492, 524-576 | Go checks · `TestUploadDefaultsPrivate`, `TestUploadRejectsDenylistedExtension`, `TestUploadRejectsSpoofedImage` |
| `internal/fileasset/image_process.go` | Primary 1-196 | Domain rules · `stripImageMetadata`, `stripJPEGMetadata`, `stripPNGMetadata` |
| `internal/fileasset/local_storage.go` | Primary 1-220 | Domain rules · `ReadSeekCloser`, `SaveInput`, `BlobStorage` |
| `internal/fileasset/memory_store.go` | Primary 35-116, 449-496 | Persistence · `MemoryStore.GetSettings`, `MemoryStore.UpdateSettings`, `MemoryStore.StorageUsage` |
| `internal/fileasset/model.go` | Primary 202-214 · Context (file-library) 1-134, 168-201 | Domain rules · `StoredBlob`, `FileAsset.availableAfterScan`, `FileAsset` |
| `internal/fileasset/object_storage.go` | Primary 1-177 | Domain rules · `ObjectStorage`, `NewObjectStorageFromClient`, `ObjectStorage.Save` |
| `internal/fileasset/service.go` | Primary 1-171, 232-322, 404-462 | Domain rules · `Service`, `Service.SetUploadScanner`, `Service.prepareUpload` |
| `internal/fileasset/settings.go` | Primary 1-371 | Domain rules · `AssetQuota`, `AssetSettings`, `DefaultMaxSizeByCategory` |
| `internal/fileasset/sqlstore_integration_test.go` | Primary 117-150 | Go checks · `TestSQLStoreSettingsRoundTrip` |
| `internal/fileasset/store.go` | Primary 118-250, 833-903 | Persistence · `SQLStore.GetSettings`, `SQLStore.UpdateSettings`, `SQLStore.StorageUsage` |
| `internal/platform/http/file_asset_handler.go` | Primary 153-324, 627-716 | HTTP handling · `FileAssetHandler.HandleUploadFileAsset`, `FileAssetHandler.respondUploadError`, `FileAssetHandler.HandleReplaceFileAsset` |
| `internal/platform/http/server.go` | Primary 427-428, 431, 438-440 | HTTP handling · `POST /api/v1/file-assets`, `GET /api/v1/file-assets/upload-policy`, `POST /api/v1/file-assets/{id}/replace` |
| `web/src/views/settings/tab-assets.tsx` | Primary 1-211 | Screen · `AssetSettings`, `AssetUsage`, `AssetsSettings` |
| `web/src/lib/file-asset-api.ts` | Context (file-library) 1-232, 357-364 | Client API · `FileAssetCategory`, `FileAssetVisibility`, `FileAsset` |

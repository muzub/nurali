# Microsite media intake, references and delivery

Microsite authoring · stage 4 · 24 files · 2216 LOC (2216 primary) · 4 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-working-copies](page-working-copies.md), [file-library](file-library.md)

## Behavior and critical flows [LOCK]

- Editor -> authenticated PermEdit for asset upload, read AND deletion. Missing auth 401 UNAUTHORIZED. Parse asset UUID ELSE 400 INVALID_ID. Load inside active workspace ELSE 404 NOT_FOUND. Deny inaccessible project 403 FORBIDDEN. Require microsite ELSE 400 INVALID_ASSET_TYPE. IF flag lookup succeeds AND microsites off -> 403 FORBIDDEN. Content editor may mutate ONLY own asset ELSE 403 FORBIDDEN. Read uses project gate without owner restriction. `internal/platform/http/server.go -> PermEdit` `internal/platform/http/microsite_media_handler.go -> authorizeMicrosite` `internal/platform/http/microsite_media_handler.go -> HandleGetAssetMedia`
- Upload multipart `{kind:string,file:binary}` -> trim lowercase kind image/video. Body cap configured video limit plus 1 MiB, 120s read/write deadlines. Any multipart parse error -> 413 FILE_TOO_LARGE. Shared scan error mapping -> reject 422 UPLOAD_SCAN_REJECTED, scanner unavailable 503 UPLOAD_SCAN_UNAVAILABLE. `internal/platform/http/microsite_media_handler.go -> respondUploadScanError` Success 201 `{media:Media}`. NEVER expose stored name or storage path. `internal/platform/http/microsite_media_handler.go -> HandleUploadMedia` `internal/platform/http/microsite_media_handler.go -> mediaMultipartOverhead` `internal/assetmedia/media.go -> NormalizeKind` `internal/assetmedia/media.go -> Media`

### File checks and persistence

- Require extension of trimmed basename case-insensitively AND matching detected bytes AND kind. PNG .png signature 89504E470D0A1A0A, JPEG .jpg/.jpeg FFD8FF, WebP .webp RIFF then WEBP at offset 8, MP4 .mp4 ftyp at offset 4 with >=12 bytes, WebM .webm 1A45DFA3. Else ErrDisallowedFileType -> 415 UNSUPPORTED_MEDIA_TYPE. Image <=5 MiB. Video <=configured bytes, default 20 MiB IF nonpositive. `internal/assetmedia/media.go -> DetectMediaMIME` `internal/assetmedia/media.go -> ValidateMediaFile` `internal/assetmedia/media.go -> mediaFormats` `internal/assetmedia/media.go -> MaxBytesForKind` `internal/platform/http/microsite_media_handler.go -> HandleUploadMedia`
- IF no store OR storage -> ErrNotConfigured. Count live asset media -> reject count >=60 -> scan with kind byte cap -> save blob -> reject total+size >250 MiB -> save metadata. Too large -> ErrFileTooLarge, exceeded quota -> ErrQuotaExceeded. On aggregate overflow OR metadata failure try deleting new blob with independent five-second timeout. SQL transaction locks undeleted asset row by workspace AND ID, rechecks live count/sum before insert, then commits. `internal/assetmedia/service.go -> Upload` `internal/assetmedia/sql_store.go -> SaveMedia` `internal/assetmedia/media.go -> MaxMediaPerAsset` `internal/assetmedia/media.go -> MaxAssetMediaBytes`
- SQL microsite_media `{id:uuid,workspace_id:uuid,asset_id:uuid,kind:image|video,original_name:text,stored_name:text,mime_type:text,size_bytes:bigint>0,storage_path:text,created_at:timestamptz,deleted_at:timestamptz|null}`. Required except deleted_at. Name and path fields default empty, created_at defaults now. `migrations/000001_initial_schema.up.sql -> microsite_media`
- Generate storage name UUID plus lowercase extension. Local write through exclusive temporary file -> flush and rename. Object storage key microsite-media/<uuid><extension>. `internal/assetmedia/local_storage.go -> Save` `internal/assetmedia/object_storage.go -> Save` Local paths must stay inside resolved media root after symlinks. Trim object keys, require microsite-media/ prefix AND reject absolute, empty, dot or parent segments. `internal/assetmedia/local_storage.go -> safeStoragePath` `internal/assetmedia/object_storage.go -> safeMediaObjectKey`
- Private GET requires matching assetId, mediaId AND no deletedAt -> stream bytes with stored Content-Type, quoted ID ETag, private max-age=300. Delete -> stamp deletedAt on matching live row, 204. Missing, malformed media UUID, repeated delete OR opening failure -> 404 NOT_FOUND. `internal/assetmedia/sql_store.go -> GetMedia` `internal/assetmedia/sql_store.go -> SoftDeleteMedia` `internal/platform/http/microsite_media_handler.go -> serveMedia` `internal/platform/http/microsite_media_handler.go -> HandleGetAssetMedia` `internal/platform/http/microsite_media_handler.go -> HandleDeleteAssetMedia`
- [INTENTIONAL_RULE] Visitor GET -> private, no-store. Require slug AND media UUID -> load public microsite -> require valid access grant ELSE 403 MICROSITE_LOCKED -> published active asset with same slug and media owner, active version referencing avatarMediaId, backgroundMediaId, block mediaId/posterMediaId OR slide mediaId. Missing match -> 404 NOT_FOUND. Published references survive draft soft deletion. In-memory lookup without a reference checker fails closed. `internal/platform/http/microsite_media_handler.go -> HandleGetPublicMedia` `internal/assetmedia/sql_store.go -> GetPublishedMedia` `internal/asset/model.go -> ReferencesMedia` `internal/assetmedia/assetmedia_test.go -> TestDeleteSoftDeletesAndPublicLookupRequiresReference`

### Editor and visitor behavior

- Client checks recognized MIME OR extension and size. Demo image -> local URL, demo video -> reject. Connected upload -> API ID. Missing media.id raises The uploaded media did not receive an ID. `web/src/lib/go-api.ts -> uploadGoAssetMedia` Result `{mediaId?:string,url?:string}`. Resolve absent ID to empty, editor by asset ID, public by slug. Image source uploaded -> library -> URL, broken preview -> placeholder. Video thumbnail suppresses playback, otherwise uploaded or library -> privacy-enhanced YouTube embed -> direct video. Poster ID precedes poster library ID. `web/src/components/micro/micro-media.ts -> uploadMicroMedia` `web/src/components/micro/micro-media.ts -> resolveMicroMedia` `web/src/components/micro/micro-renderer.tsx -> ImageBlock` `web/src/components/micro/micro-media-preview.tsx -> MicroMediaPreview` `web/src/components/micro/micro-renderer.tsx -> VideoBlock`
- Slide editor accepts upload, library, URL, caption and alt. Movement limited to adjacent slots within list when editable. Resolve slides in order by media ID ELSE library ID ELSE raw URL. Drop empty sources and reset index on length change. Timer ONLY IF >=2 slides AND autoplay not false AND not thumbnail. Tick -> (index+1) mod count. `web/src/components/micro/micro-blocks.tsx -> SlideEditor` `web/src/components/micro/micro-renderer.tsx -> SliderBlock`
- Protected file -> one unlock at a time. Preview requires nonblank input, demo visitor must match key, editor bypasses comparison, public visitor needs server success for slug/block/key. Success clears input and prioritizes returned library ID or URL. Failure stays locked and reports error. Library source preferred to normalized URL, download adds download=1, editor prevents navigation. Audio uses media, library or URL except thumbnails. `web/src/components/micro/micro-renderer.tsx -> FileBlock` `web/src/components/micro/micro-renderer.tsx -> AudioBlock`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/media` | session + PermEdit | FormFile file, FormValue kind, multipart | 201 {media} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/media` `internal/platform/http/microsite_media_handler.go -> HandleUploadMedia` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/media/{mediaId}` | session + PermEdit | — | — | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/media/{mediaId}` `internal/platform/http/microsite_media_handler.go -> HandleGetAssetMedia` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/assets/{id}/media/{mediaId}` | session + PermEdit | — | 204 | `internal/platform/http/server.go -> DELETE /api/v1/assets/{id}/media/{mediaId}` `internal/platform/http/microsite_media_handler.go -> HandleDeleteAssetMedia` |
| [LOCK] `GET /api/v1/public/microsites/{slug}/media/{mediaId}` | route policy | — | — | `internal/platform/http/server.go -> GET /api/v1/public/microsites/{slug}/media/{mediaId}` `internal/platform/http/microsite_media_handler.go -> HandleGetPublicMedia` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleUploadMedia | 503 `MEDIA_UNAVAILABLE` — Media storage is not configured<br>413 `FILE_TOO_LARGE` — File exceeds the maximum allowed size<br>400 `MISSING_FILE` — A file field is required<br>400 `INVALID_KIND` — kind must be image or video<br>415 `UNSUPPORTED_MEDIA_TYPE` — unsupported media type<br>413 `QUOTA_EXCEEDED` — This microsite reached its media quota<br>500 `INTERNAL_ERROR` — Failed to store the media file | `internal/platform/http/microsite_media_handler.go -> HandleUploadMedia` |
| HandleGetAssetMedia | 404 `NOT_FOUND` — Media not found | `internal/platform/http/microsite_media_handler.go -> HandleGetAssetMedia` |
| HandleDeleteAssetMedia | 404 `NOT_FOUND` — Media not found | `internal/platform/http/microsite_media_handler.go -> HandleDeleteAssetMedia` |
| HandleGetPublicMedia | 404 `NOT_FOUND` — Media not found<br>404 `NOT_FOUND` — Microsite not found<br>403 `MICROSITE_LOCKED` — Unlock this microsite before accessing media | `internal/platform/http/microsite_media_handler.go -> HandleGetPublicMedia` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Media` `{id:UUID, workspaceId:UUID, assetId:UUID, kind:string, originalName:string, mimeType:string, size:int64, createdAt:timestamp, deletedAt?:timestamp or null}` `internal/assetmedia/media.go -> Media`

## Owner decisions

- [LEGACY_QUIRK] Feature lookup failure does not trigger the disabled-feature branch. `internal/platform/http/microsite_media_handler.go -> authorizeMicrosite`
- [LEGACY_QUIRK] Browser caps video at 20 MiB even when the service allows more. `web/src/components/micro/micro-media.ts -> uploadMicroMedia` `internal/assetmedia/media.go -> MaxBytesForKind`

## Acceptance scenarios

- [LOCK] [MICROSITE-MEDIA-001](../fixtures/microsite-media.json) · Project denial · `internal/platform/http/microsite_media_handler.go -> authorizeMicrosite`
  - Given `{"authenticated":true,"permEdit":true}`
  - When `{"canAccessProject":false}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-002](../fixtures/microsite-media.json) · Restrict mutation to owner · `internal/platform/http/microsite_media_handler.go -> authorizeMicrosite`
  - Given `{"role":"content_editor","canAccessProject":true,"owner":false}`
  - When `{"mutation":true}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-003](../fixtures/microsite-media.json) · Image at exact limit · `internal/platform/http/microsite_media_handler.go -> HandleUploadMedia`
  - Given `{"liveCount":0,"liveBytes":0,"scan":"pass"}`
  - When `{"kind":"image","filename":"demo.png","signature":"89504E470D0A1A0A","bytes":5242880}`
  - Then `201` · result `{"kind":"image","mimeType":"image/png"}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-004](../fixtures/microsite-media.json) · Disagreeing signature and extension · `internal/platform/http/microsite_media_handler.go -> HandleUploadMedia`
  - Given `{"liveCount":0}`
  - When `{"kind":"image","filename":"demo.webp","signature":"89504E470D0A1A0A"}`
  - Then `415` · result `{"code":"UNSUPPORTED_MEDIA_TYPE"}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-005](../fixtures/microsite-media.json) · Scanner unavailable · `internal/platform/http/microsite_media_handler.go -> respondUploadScanError`
  - Given `{"liveCount":0,"scan":"unavailable"}`
  - When `{"kind":"image","filename":"demo.png"}`
  - Then `503` · result `{"code":"UPLOAD_SCAN_UNAVAILABLE"}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-006](../fixtures/microsite-media.json) · Count exhausted · `internal/platform/http/microsite_media_handler.go -> HandleUploadMedia`
  - Given `{"liveCount":60}`
  - When `{"kind":"image","filename":"demo.png"}`
  - Then `413` · result `{"code":"QUOTA_EXCEEDED"}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-007](../fixtures/microsite-media.json) · Aggregate overflow · `internal/assetmedia/service.go -> Upload`
  - Given `{"liveCount":59,"liveBytes":262144000}`
  - When `{"kind":"image","validPngBytes":128}`
  - Then `ErrQuotaExceeded` · result `{"deleteBlobAttempted":true}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-008](../fixtures/microsite-media.json) · Grant required · `internal/platform/http/microsite_media_handler.go -> HandleGetPublicMedia`
  - Given `{"published":true,"referenced":true}`
  - When `{"validGrant":false}`
  - Then `403` · result `{"code":"MICROSITE_LOCKED"}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-009](../fixtures/microsite-media.json) · Published version retained · `internal/assetmedia/assetmedia_test.go -> TestDeleteSoftDeletesAndPublicLookupRequiresReference`
  - Given `{"deleted":true}`
  - When `{"activeSnapshotReference":true}`
  - Then `lookup` · result `{"privateFound":false,"publicFound":true}` · effects `[]`
- [LOCK] [MICROSITE-MEDIA-010](../fixtures/microsite-media.json) · Repeated delete · `internal/platform/http/microsite_media_handler.go -> HandleDeleteAssetMedia`
  - Given `{"deleted":true}`
  - When `{"action":"delete"}`
  - Then `404` · result `{"code":"NOT_FOUND"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/asset/model.go` | Primary 462-480 | Domain rules · `MicroDesign.ReferencesMedia` |
| `internal/assetmedia/assetmedia_test.go` | Primary 1-229 | Go checks · `TestDetectMediaMIME`, `TestUploadAcceptsImagesAndVideos`, `TestUploadRejectsPolicyViolations` |
| `internal/assetmedia/local_storage.go` | Primary 1-181 | Domain rules · `BlobStorage`, `LocalStorage`, `NewLocalStorage` |
| `internal/assetmedia/media.go` | Primary 1-161 | Domain rules · `Media`, `StoredBlob`, `ReadSeekCloser` |
| `internal/assetmedia/memory_store.go` | Primary 1-111 | Persistence · `Store`, `MemoryStore`, `NewMemoryStore` |
| `internal/assetmedia/object_storage.go` | Primary 1-158 | Domain rules · `ObjectStorage`, `NewObjectStorageFromClient`, `ObjectStorage.Save` |
| `internal/assetmedia/remediation_integration_test.go` | Primary 1-51 | Go checks · `TestReview2110ConcurrentMediaQuota` |
| `internal/assetmedia/service.go` | Primary 1-127 | Domain rules · `Service`, `Service.SetUploadScanner`, `NewService` |
| `internal/assetmedia/sql_store.go` | Primary 1-124 | Persistence · `SQLStore`, `NewSQLStore`, `scanMedia` |
| `internal/platform/db/microsite_media_integration_test.go` | Primary 1-105 | Go checks · `TestPostgresMicrositeMediaStoreLifecycle` |
| `internal/platform/http/microsite_media_handler.go` | Primary 1-212 | HTTP handling · `MicrositeMediaHandler`, `MicrositeMediaHandler.SetSigningSecret`, `MicrositeMediaHandler.SetFeatures` |
| `internal/platform/http/microsite_media_handler_test.go` | Primary 1-187 | Go checks · `TestMicrositeMediaUploadAndServing`, `TestMicrositeMediaRejectsNonMicrositeAssets`, `testPNGBytes` |
| `internal/platform/http/server.go` | Primary 419-424 | HTTP handling · `POST /api/v1/assets/{id}/media`, `GET /api/v1/assets/{id}/media/{mediaId}`, `DELETE /api/v1/assets/{id}/media/{mediaId}` |
| `migrations/000001_initial_schema.up.sql` | Primary 619-639 | Schema change · `microsite_media` |
| `web/src/components/micro/micro-blocks.tsx` | Primary 45-82 | User actions · `SlideEditor`, `upload`, `slides` |
| `web/src/components/micro/micro-media-preview.tsx` | Primary 1-22 | User actions · `MicroMediaPreview` |
| `web/src/components/micro/micro-media.ts` | Primary 1-36 | Client rules · `MicroUploadKind`, `MicroMediaResult`, `isImageFile` |
| `web/src/components/micro/micro-renderer.tsx` | Primary 289-417, 472-503 | User actions · `ImageBlock`, `VideoBlock`, `AudioBlock` |
| `web/src/lib/go-api.ts` | Primary 814-838 | Client API · `GoAssetMedia`, `uploadGoAssetMedia`, `microAssetMediaURL` |
| `web/src/lib/helpers.ts` | Primary 153-158 | Client rules · `readImage` |
| `web/tests/backend/microsite-media-url.spec.ts` | Primary 1-87 | Browser scenarios · `image, direct video and YouTube URLs persist and render for public visitors`, `mediaServer`, `mediaOrigin` |
| `web/tests/backend/microsite-media.spec.ts` | Primary 1-48 | Browser scenarios · `microsite image upload renders in the editor and stays resolvable after publish`, `credentials`, `savedCookies` |
| `web/tests/backend/microsite-youtube-formats.spec.ts` | Primary 1-55 | Browser scenarios · `YouTube URL variants publish as usable embeds without accepting lookalike hosts`, `blocks` |
| `web/tests/backend/microsite-youtube-live.spec.ts` | Primary 1-46 | Browser scenarios · `published YouTube video plays through the real provider`, `visitor`, `player` |

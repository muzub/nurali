# Library picker, usage snapshots and removal

Files & sharing · stage 2 · 15 files · 2756 LOC (977 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [file-library](file-library.md), [page-catalog](page-catalog.md)

## Behavior and critical flows [LOCK]

- [REDESIGN_CANDIDATE] Author opens picker `{open:boolean,title?:string,description?:string,category?:FileAssetCategory or FileAssetCategory[]}`. Scope all (omitted), mine or workspace. Trim q and fetch limit=60. Send category ONLY IF exactly one, filter returned items by permitted categories. Ignore stale responses after change/close. Failure -> clear grid and display load error. `web/src/components/asset-picker.tsx -> AssetPickerDialog` `web/src/components/asset-picker.tsx -> PickerScope` `web/src/lib/file-asset-api.ts -> listFileAssets`
- Grid -> image thumbnail except SVG, otherwise category icon, title, extension, size and Private/Public/Shared badge. Existing selection -> onSelect(FileAsset) then close. Upload -> title without final extension -> on success select and close. Error -> remain open, end busy state. `web/src/components/asset-picker.tsx -> AssetPickerDialog` `web/src/lib/file-asset-api.ts -> uploadFileAsset` `internal/fileasset/model.go -> FileAsset`
- `FileAsset={id:UUID, workspaceId:UUID, projectId?:UUID or null, ownerId:UUID, ownerName?:string, title:string, description:string, altText:string, slug:string, folder:string, tags:string[], category:string, originalName:string, mimeType:string, fileExt:string, sizeBytes:int64, sha256:string, meta?:RawMessage, visibility:string, allowDownload:boolean, expiresAt?:timestamp or null, maxDownloads?:int or null, downloadCount:int64, viewCount:int64, scanStatus:string, revision:int, version:int, createdAt:timestamp, updatedAt:timestamp, deletedAt?:timestamp or null}`. Picker categories image, document, archive, audio, video or other. `internal/fileasset/model.go -> FileAsset` `web/src/components/asset-picker.tsx -> CategoryIcon`

### Reference extraction

- Author connects uploaded UUID to a target. Recorder input `{workspaceID:UUID,targetAssetID:UUID,kind:string,state:string,refs:{FileAssetID:UUID,Slot:string}[]}`. Draft -> core banner plus draft fields OR draft micro design. Published -> core banner plus fields snapshot OR micro snapshot. Missing core or draft or version -> no refs. Trim, parse UUID, ignore malformed, deduplicate by pair (file ID,slot). `internal/asset/library_usage.go -> LibraryUsageRef` `internal/asset/library_usage.go -> libraryID` `internal/asset/library_usage.go -> libraryRefsForDraft` `internal/asset/library_usage.go -> libraryRefsForPublished` `internal/asset/library_usage.go -> PageLibraryRefs` `internal/asset/library_usage.go -> MicroLibraryRefs`
- Page -> banner ONLY IF type library maps page_banner. For attachments AND reference attachments, markdown or heading -> page_attachment, other fields -> page_field_attachment. Same file in two distinct slots -> two refs. `internal/asset/library_usage.go -> PageLibraryRefs` `internal/asset/library_usage_test.go -> TestPageLibraryRefsCollectsBannerAttachmentsAndReferences`
- Microsite -> avatar micro_avatar, background micro_background, image micro_block_image, slider items micro_slide, video micro_block_video and poster micro_block_poster, file micro_block_file, audio micro_block_audio. Other block types fall back to micro_block_image. `internal/asset/library_usage.go -> MicroLibraryRefs` `internal/asset/library_usage_test.go -> TestMicroLibraryRefsCollectsMediaSlots`

### Snapshot replacement and serving

- Page and microsite service -> recorder when installed, including publication. Adapter converts refs to storage input, absent store -> no-op. Storage accepts page, microsite OR document_template. Unknown kind -> no-op. Valid kind requires draft OR published, ELSE ErrInvalidInput. Missing SQL pool -> ErrNotConfigured. `internal/asset/library_usage.go -> recordLibraryUsages` `cmd/api/library_usage.go -> SyncLibraryUsages` `internal/fileasset/usage.go -> SyncUsages` `internal/asset/library_usage_test.go -> TestPublishReadyRecordsPublishedLibraryUsages`
- Transaction -> delete previous rows for exact workspace, target, kind AND state -> for each ref skip zero UUID, empty trimmed slot, slot >48 bytes or repeated pair -> insert new UUID plus tuple -> commit. Insert failure rolls back replacement. Empty refs clear only that snapshot. `FileAssetUsage={id:UUID,workspaceId:UUID,fileAssetId:UUID,targetAssetId:UUID,targetKind:string,snapshotState:string,slot:string,createdAt:timestamp}`. `internal/fileasset/usage.go -> SyncUsages` `internal/fileasset/model.go -> FileAssetUsage`
- `PublishedUsageExists=exists(workspace AND target AND file AND state='published')`. Draft usage NEVER suffices. GetForServing fetches by file ID alone, so scoped checks are essential. Public GET `/api/v1/public/pages/{slug}/library-assets/{id}` or `/api/v1/public/microsites/{slug}/library-assets/{id}`, optional download=1. Published page A may serve referenced private PNG (200) while unlinked B receives 404. Locked microsite file block needs block grant. `internal/fileasset/usage.go -> PublishedUsageExists` `internal/fileasset/usage.go -> GetForServing` `web/src/lib/file-asset-api.ts -> scopedPageAssetContentURL` `web/src/lib/file-asset-api.ts -> scopedMicrositeAssetContentURL` `web/tests/backend/asset-library-docker.spec.ts -> scopedB` `internal/platform/http/file_asset_handler_test.go -> TestMicrositeLockedFileBlockRequiresBlockGrant`

### Removal

- Authenticated manager -> DELETE with file UUID and JSON `{expectedRevision:int}`. Check assets feature and storage service first, use scoped actor, delegate soft delete with revision. Success 200 `{deleted:true}`. Stale -> 409 REVISION_CONFLICT, malformed body or missing expectedRevision -> 400 INVALID_INPUT. Disabled -> 403 FORBIDDEN, missing service -> 503 ASSETS_UNAVAILABLE. Scope failures 404 NOT_FOUND, 403 FORBIDDEN, 503 ASSETS_UNAVAILABLE or 500 INTERNAL_ERROR. `internal/platform/http/file_asset_handler.go -> HandleDeleteFileAsset` `internal/platform/http/file_asset_handler.go -> checkAssetsFeature` `internal/platform/http/file_asset_handler.go -> requireService` `internal/platform/http/file_asset_handler.go -> respondScopeError` `internal/fileasset/service.go -> Delete` `web/src/lib/file-asset-api.ts -> deleteFileAsset`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `DELETE /api/v1/file-assets/{id}` | session AND assets feature check AND management access | `{expectedRevision:int}` | `200 {deleted:true}` | `internal/platform/http/server.go -> DELETE /api/v1/file-assets/{id}` `internal/platform/http/file_asset_handler.go -> HandleDeleteFileAsset` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleDeleteFileAsset | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID<br>400 `INVALID_INPUT` — expectedRevision is required<br>409 `REVISION_CONFLICT` — The asset changed. Reload before deleting. | `internal/platform/http/file_asset_handler.go -> HandleDeleteFileAsset` |

## Quirks, Redesign Candidates & Ambiguities

- [LEGACY_QUIRK] Recording silently ignores synchronization errors. Failed usage writes can leave stale reference data. `internal/asset/library_usage.go -> recordLibraryUsages`
- [LEGACY_QUIRK] The picker applies multi-category filtering after the 60-item limit. Upload success calls onSelect without this filter. `web/src/components/asset-picker.tsx -> AssetPickerDialog`

### Ambiguities

- SQL replacement has no explicit target lock. Ordering of simultaneous sync calls for one snapshot is unspecified. `internal/fileasset/usage.go -> SyncUsages`

## Acceptance scenarios

- [LOCK] [FILE-USAGE-001](../fixtures/file-usage.json) · Repeated attachment in one slot · `internal/asset/library_usage.go -> PageLibraryRefs`
  - Given `{}`
  - When `{"bannerType":"library","banner":"00000000-0000-4000-8000-000000000001","fields":[{"type":"heading","attachments":[{"libraryAssetId":"00000000-0000-4000-8000-000000000001"}],"referenceAttachments":[{"libraryAssetId":"00000000-0000-4000-8000-000000000001"}]}]}`
  - Then `refs` · result `{"slots":["page_banner","page_attachment"]}` · effects `[]`
- [LOCK] [FILE-USAGE-002](../fixtures/file-usage.json) · Skip malformed avatar ID · `internal/asset/library_usage.go -> MicroLibraryRefs`
  - Given `{}`
  - When `{"avatarLibraryAssetId":"bad"}`
  - Then `refs` · result `{"count":0}` · effects `[]`
- [LOCK] [FILE-USAGE-003](../fixtures/file-usage.json) · Slot exceeds 48 bytes · `internal/fileasset/usage.go -> SyncUsages`
  - Given `{"sql":true,"priorDraftCount":1}`
  - When `{"kind":"page","state":"draft","refCount":1,"slotBytes":49}`
  - Then `commit` · result `{"draftCount":0}` · effects `[]`
- [LOCK] [FILE-USAGE-004](../fixtures/file-usage.json) · Unsupported state preserves snapshot · `internal/fileasset/usage.go -> SyncUsages`
  - Given `{"sql":true,"priorPublishedCount":2}`
  - When `{"kind":"microsite","state":"retired"}`
  - Then `ErrInvalidInput` · result `{"publishedCount":2}` · effects `[]`
- [LOCK] [FILE-USAGE-005](../fixtures/file-usage.json) · Draft alone cannot authorize publication · `internal/fileasset/usage.go -> PublishedUsageExists`
  - Given `{"workspace":"W","target":"A","file":"F","states":["draft"]}`
  - When `{"workspace":"W","target":"A","file":"F"}`
  - Then `deny` · result `{"exists":false}` · effects `[]`
- [LOCK] [FILE-USAGE-006](../fixtures/file-usage.json) · Stale revision · `internal/platform/http/file_asset_handler.go -> HandleDeleteFileAsset`
  - Given `{"manager":true,"revision":4}`
  - When `{"expectedRevision":3}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [FILE-USAGE-007](../fixtures/file-usage.json) · Session absent · `internal/platform/http/file_asset_handler.go -> HandleDeleteFileAsset`
  - Given `{"session":false}`
  - When `{"expectedRevision":0}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [FILE-USAGE-008](../fixtures/file-usage.json) · Soft delete succeeds · `internal/platform/http/file_asset_handler.go -> HandleDeleteFileAsset`
  - Given `{"manager":true,"revision":2,"feature":true}`
  - When `{"expectedRevision":2}`
  - Then `200` · result `{"deleted":true}` · effects `[]`
- [LOCK] [FILE-USAGE-009](../fixtures/file-usage.json) · Malformed identifier at DELETE /api/v1/file-assets/{id} · `internal/platform/http/file_asset_handler.go -> HandleDeleteFileAsset`
  - Given `{"access":"authorized"}`
  - When `{"operation":"DELETE /api/v1/file-assets/{id}","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `cmd/api/library_usage.go` | Primary 1-26 | Entry point · `libraryUsageRecorder`, `libraryUsageRecorder.SyncLibraryUsages` |
| `internal/asset/library_usage.go` | Primary 1-146 | Domain rules · `LibraryUsageRef`, `LibraryUsageRecorder`, `Service.SetLibraryUsageRecorder` |
| `internal/asset/library_usage_test.go` | Primary 1-123 | Go checks · `TestPageLibraryRefsCollectsBannerAttachmentsAndReferences`, `TestMicroLibraryRefsCollectsMediaSlots`, `TestPublishReadyRecordsPublishedLibraryUsages` |
| `internal/fileasset/security_fixes_test.go` | Primary 1-94 | Go checks · `TestGenerateThumbnailRejectsDecompressionBomb`, `TestReplacePNGWithSVGUpdatesFileExtAndBlocksAdminPrivateSelfTransfer` |
| `internal/fileasset/usage.go` | Primary 1-86 | Domain rules · `UsageRef`, `SQLStore.SyncUsages`, `SQLStore.PublishedUsageExists` |
| `internal/platform/http/file_asset_handler_test.go` | Primary 1-86 | Go checks · `TestFileAssetPublicGrantInvalidatedByPasswordRotation`, `TestBodyLimitMiddlewareAllowsFileAssetReplaceAboveGenericLimit`, `TestMicrositeLockedFileBlockRequiresBlockGrant` |
| `internal/platform/http/server.go` | Primary 432 · Context (file-uploads) 427-428, 431, 438-440 | HTTP handling · `DELETE /api/v1/file-assets/{id}`, `POST /api/v1/file-assets`, `GET /api/v1/file-assets/upload-policy` |
| `web/src/components/asset-picker.tsx` | Primary 1-157 | User actions · `FileAsset`, `FileAssetCategory`, `PickerScope` |
| `web/tests/backend/asset-library-docker.spec.ts` | Primary 1-238 | Browser scenarios · `ASSETLIB-003: Asset Library UI, password public portal, QR, and Page/Microsite scoped embeds`, `TINY_PNG`, `loaded` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 210-229 | Browser scenarios · `#029 upload picker displays server limits and rejects unsuitable selections inline` |
| `internal/fileasset/model.go` | Context (file-library) 1-134, 168-201 | Domain rules · `FileAsset.availableAfterScan`, `FileAsset`, `FileAssetUsage` |
| `internal/fileasset/service.go` | Context (file-library) 172-231, 323-403, 463-550 | Domain rules · `Service.List`, `Service.Get`, `Service.Update` |
| `internal/platform/http/file_asset_handler.go` | Context (file-library) 1-152, 325-626, 717-728 | HTTP handling · `FileAssetHandler`, `NewFileAssetHandler`, `FileAssetHandler.SetAssetService` |
| `web/src/lib/file-asset-api.ts` | Context (file-library) 1-232, 357-364 | Client API · `FileAssetCategory`, `FileAssetVisibility`, `FileAsset` |
| `web/src/views/asset-library.tsx` | Context (file-library) 1-518, 741-892 | Screen / User actions · `AssetSettings`, `AssetUsage`, `FileAsset` |

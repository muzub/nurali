# Attachment storage, restored files and cleanup

Submissions & reviews · stage 5 · 15 files · 2657 LOC (2402 primary) · 0 primary HTTP routes · 2 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-projects](workspace-projects.md)

## Behavior and critical flows [LOCK]


### Storage contract

- Internal attachment service -> Save(context, asset UUID, filename, stream) -> UploadedFile or error. Open(context, file UUID) -> closable stream and metadata. Delete(context, UUID) -> error or success. Metadata-aware adapter OpenStored(context, UploadedFile) resolves physical identity. Worker is headless. `internal/submission/storage.go -> FileStorage` `internal/submission/storage.go -> StoredFileOpener` `internal/submission/service.go -> CleanupOrphanUploads`
- Check cancellation, basename, lowercase final extension, bounded bytes <=10485760. Inspect first 512 bytes, strip MIME parameters. IF prohibited extension OR MIME -> ErrDisallowedFileType. Overflow -> ErrFileTooLarge. Successful save records fresh UUID, asset, basename, physical name and path, actual bytes, detected MIME and UTC creation. `internal/submission/storage.go -> Save` `internal/submission/object_storage.go -> Save`
- Extension allowlist pdf, docx, doc, xlsx, xls, pptx, ppt, txt, zip, csv, jpg, jpeg, png, webp. MIME allowlist `application/pdf`, `application/msword`, `application/vnd.ms-excel`, `application/vnd.openxmlformats-officedocument.wordprocessingml.document`, `application/vnd.openxmlformats-officedocument.spreadsheetml.sheet`, `application/vnd.openxmlformats-officedocument.presentationml.presentation`, `application/zip`, `application/octet-stream`, `text/plain`, `text/csv`, `image/jpeg`, `image/png`, `image/webp`. Independent allowlists. `internal/submission/storage.go -> allowedExtensions` `internal/submission/storage.go -> allowedMIMEs` `internal/submission/storage.go -> Save`

### Physical identity

- Local storage startup creates root and removes safe non-directory, non-symlink .tmp entries aged >=24h. Save -> exclusive `{UUID}{ext}.tmp` mode 0600 -> copy bounded stream -> sync -> close -> atomic rename without .tmp. Never expose partial temporary entries through ID lookup. `internal/submission/storage.go -> NewLocalStorage` `internal/submission/storage.go -> cleanupOrphanedTempFiles` `internal/submission/storage.go -> Save` `internal/submission/storage.go -> findByID`
- Resolve base and candidate through symlinks. Missing or external paths -> ErrFileNotFound. Restore-aware open and delete require nonzero logical UUID and use persisted physical path. Refill missing size from disk on open. `internal/submission/storage.go -> safeStoragePath` `internal/submission/storage.go -> OpenStored` `internal/submission/storage.go -> DeleteStored` `internal/submission/restored_storage_test.go -> TestRestoredLocalAttachmentCleanupUsesPhysicalPath`
- Object adapter needs endpoint, access configuration and bucket. Check bucket then create if absent. Stage bounded reader -> write `attachments/{UUID}` with MIME and size. Cancellation after write -> best-effort deletion within 3 seconds using separate cleanup context -> return cancellation. `internal/submission/object_storage.go -> NewObjectStorage` `internal/submission/object_storage.go -> Save`
- [INTENTIONAL_RULE] Trim object path. Require `attachments/` prefix, NO empty, dot or double-dot segments and UUID basename for stored files. IF basename differs from logical ID THEN stored name MUST equal full key (restored physical identity), else ErrFileNotFound. OpenStored verifies existence and fills absent stored name, size or MIME. DeleteStored checks same identity. `internal/submission/object_storage.go -> safeObjectKey` `internal/submission/object_storage.go -> persistedObjectKey` `internal/submission/object_storage.go -> OpenStored` `internal/submission/object_storage.go -> DeleteStored`

### Concurrent maintenance

- Default sweep hourly, retention 24h for nonpositive options. Reconcile pending first -> reserve orphans with lease -> honor workspace maintenance gate -> delete physical file by stored metadata if supported, else UUID. Missing object counts as gone. Other storage errors -> release reservation, accumulate failure, continue. Delete metadata last. Return cleaned count plus accumulated errors. `internal/submission/service.go -> StartOrphanCleaner` `internal/submission/service.go -> CleanupOrphanUploads`
- Read pending batches of up to 100. Enter maintenance gate if configured, deadline 15s per removal. Dispatch microsite media and file assets to configured deleters, otherwise attachment deletion by persisted path or ID. `internal/submission/service.go -> ReconcilePendingStorageCleanups` `internal/submission/service.go -> reconcileCleanup`
- Transaction -> lock pending row FOR UPDATE SKIP LOCKED. Absent or contested -> false. Test path references in uploaded_files, microsite_media, file_assets and thumbnails. ONLY IF none -> remove. Failure except ErrFileNotFound -> rollback. Referenced, removed or already absent -> retire pending row and commit. `internal/submission/cleanup_guard.go -> ReconcileStorageCleanup`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `UploadedFile` `{id:UUID, asset_id:UUID, submission_id?:UUID or null, clarification_id?:UUID or null, field_id?:string, original_name:string, stored_name:string, file_size:int64, mime_type:string, storage_path:string, created_at:timestamp, deleted_at?:timestamp or null}` `internal/submission/model.go -> UploadedFile`
- `PendingStorageCleanup` `{id:UUID, file_id:UUID, storage_path:string, retry_count:int, last_error?:string, created_at:timestamp, updated_at:timestamp}` `internal/submission/model.go -> PendingStorageCleanup`

## Owner decisions

- [LEGACY_QUIRK] Extension and detected MIME are checked separately. Generic binary MIME is permitted. Review whether matching pairs are needed. `internal/submission/storage.go -> Save` `internal/submission/storage.go -> allowedMIMEs`

## Acceptance scenarios

- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-001](../fixtures/submission-attachment-storage.json) · Maximum PDF accepted · `internal/submission/storage.go -> Save`
  - Given `{"storage":"local","mime":"application/pdf"}`
  - When `{"name":"a.PDF","bytes":10485760}`
  - Then `saved` · result `{"file_size":10485760}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-002](../fixtures/submission-attachment-storage.json) · One byte over · `internal/submission/storage.go -> Save`
  - Given `{"storage":"local","mime":"application/pdf"}`
  - When `{"name":"a.pdf","bytes":10485761}`
  - Then `ErrFileTooLarge` · result `{"published":false}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-003](../fixtures/submission-attachment-storage.json) · Denied extension · `internal/submission/storage.go -> Save`
  - Given `{"storage":"local"}`
  - When `{"name":"a.svg"}`
  - Then `ErrDisallowedFileType` · result `{"published":false}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-004](../fixtures/submission-attachment-storage.json) · Empty segment · `internal/submission/object_storage.go -> safeObjectKey`
  - Given `{}`
  - When `{"path":"attachments//a"}`
  - Then `ErrFileNotFound` · result `{"allowed":false}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-005](../fixtures/submission-attachment-storage.json) · Restored name agrees with physical key · `internal/submission/object_storage.go -> persistedObjectKey`
  - Given `{"id":"11111111-1111-4111-8111-111111111111","stored_name":"attachments/22222222-2222-4222-8222-222222222222"}`
  - When `{"storage_path":"attachments/22222222-2222-4222-8222-222222222222"}`
  - Then `valid` · result `{"allowed":true}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-006](../fixtures/submission-attachment-storage.json) · Another worker holds row · `internal/submission/cleanup_guard.go -> ReconcileStorageCleanup`
  - Given `{"locked":true}`
  - When `{"reconcile":true}`
  - Then `skipped` · result `{"done":false}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-007](../fixtures/submission-attachment-storage.json) · Thumbnail still referenced · `internal/submission/cleanup_guard.go -> ReconcileStorageCleanup`
  - Given `{"thumbnailReferences":1}`
  - When `{"reconcile":true}`
  - Then `committed` · result `{"removedBlob":false,"retiredRow":true}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENT-STORAGE-008](../fixtures/submission-attachment-storage.json) · Transient deletion failure · `internal/submission/cleanup_guard.go -> ReconcileStorageCleanup`
  - Given `{"references":0}`
  - When `{"removeError":"timeout"}`
  - Then `rollback` · result `{"retiredRow":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/submission/cleanup_guard.go` | Primary 1-39 | Domain rules · `SQLStore.ReconcileStorageCleanup` |
| `internal/submission/model.go` | Primary 211-222 · Context (submission-attachments) 194-210 | Domain rules · `PendingStorageCleanup`, `UploadedFile` |
| `internal/submission/object_storage.go` | Primary 1-266 | Domain rules · `ObjectStorage`, `NewObjectStorage`, `ObjectStorage.Client` |
| `internal/submission/object_storage_integration_test.go` | Primary 1-138 | Go checks · `TestObjectStorageIntegration`, `TestObjectStorageDirect50MB`, `repeatByteReader` |
| `internal/submission/object_storage_restore_integration_test.go` | Primary 1-93 | Go checks · `TestObjectStorageBackupRestoreIntegration` |
| `internal/submission/object_storage_test.go` | Primary 1-17 | Go checks · `TestSafeObjectKey` |
| `internal/submission/restored_storage_test.go` | Primary 1-81 | Go checks · `TestRestoredLocalAttachmentCleanupUsesPhysicalPath`, `TestPersistedObjectKeyRestoredPhysicalIdentity` |
| `internal/submission/service.go` | Primary 657-907 | Domain rules · `Service.CleanupOrphanUploads`, `Service.ReconcilePendingStorageCleanups`, `Service.reconcileCleanup` |
| `internal/submission/storage.go` | Primary 1-416 | Domain rules · `contextReader`, `contextReader.Read`, `FileStorage` |
| `internal/submission/store_lifecycle_integration_test.go` | Primary 1-288 | Go checks · `TestSQLUploadLifecycle`, `TestSQLClarificationLifecycle`, `newSQLTestAsset` |
| `internal/submission/submission_test.go` | Primary 268-305, 374-409, 495-788, 1270-1352, 1501-1762, 1865-1894, 1963-1993 | Go checks · `TestLocalStorage_UploadSecurity`, `TestLocalStorage_ReopensPersistedFileAfterRestart`, `TestLocalStorage_DeletesPersistedFileAfterRestart` |
| `migrations/000001_initial_schema.up.sql` | Primary 326-336, 740-755 | Schema change · `cleanup_observations`, `pending_storage_cleanups` |
| `internal/filescan/upload.go` | Context (submission-attachments) 1-187 | Domain rules · `Scanner`, `Ping`, `Scanner.Prepare` |
| `internal/filescan/upload_test.go` | Context (submission-attachments) 1-46 | Go checks · `TestPrepareReleasesOnlyAcceptedUpload`, `TestStageRejectsOversizedUpload` |
| `internal/platform/http/server.go` | Context (submission-attachments) 341, 345-348 | HTTP handling · `POST /api/v1/public/pages/{slug}/upload`, `GET /api/v1/public/files/signed/{token}`, `GET /api/v1/files/{id}` |

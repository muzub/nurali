# Public uploads, attachment claims and controlled downloads

Submissions & reviews · stage 5 · 20 files · 2632 LOC (1764 primary) · 4 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-attachment-storage](submission-attachment-storage.md), [page-access](page-access.md)

## Behavior and critical flows [LOCK]


### Public upload

- Respondent chooses a file -> show uploading until completion even on failure -> send multipart file and field_id -> store returned ID as answer. Separate editor flow lets editable content blocks choose attachments and file fields choose referenceAttachments. Asset picker appends `{libraryAssetId:string,label:string,displayMode:"card"}`. `web/src/views/form-preview.tsx -> uploadFile` `web/src/lib/go-api.ts -> uploadGoPublicFile` `web/src/components/field-attachments.tsx -> FieldAttachmentEditor`
- Check nonempty slug (400 INVALID_SLUG). Configured upload:IP limiter 15/min (429 RATE_LIMITED, fault 503 RATE_LIMITER_UNAVAILABLE). Require published page and current asset (404 PAGE_NOT_FOUND), visitor check, page type (400 INVALID_ASSET_TYPE), file field available (400 NO_FILE_FIELDS). `internal/platform/http/submission_handler_files.go -> preparePublicUpload`
- Maximum multipart body 10485760 + 524288 bytes, parse failure -> 413 FILE_TOO_LARGE. Trim field_id, require exact published file field. File part name file. Format image requires JPEG or PNG sniff (400 PROHIBITED_FILE_TYPE), rewind failure 400 INVALID_FILE. `internal/platform/http/submission_handler_files.go -> HandlePublicUpload` `internal/platform/http/submission_handler_files.go -> uploadFileField` `internal/platform/http/submission_handler_files.go -> validUploadImage` `internal/submission/storage.go -> Save`
- Stage for configured scanner -> checked size <= limit -> scan -> rewind on success or release on failure. Without scanner Prepare passes source through. Clamd 20s deadline. Exact stream OK -> accept, FOUND result -> ErrRejected, unavailable or unexpected response -> ErrUnavailable. Stage overflow -> ErrTooLarge. `internal/filescan/upload.go -> Stage` `internal/filescan/upload.go -> Prepare` `internal/filescan/upload.go -> Clamd`
- Save scanned blob -> set field and visitor hash -> persist metadata. Metadata failure -> try physical deletion. If cleanup also fails except already missing, record pending cleanup with independent 5s timeout. Propagate failure. Type rejection 400 PROHIBITED_FILE_TYPE, size 413 FILE_TOO_LARGE, unclassified 500 UPLOAD_FAILED after scan and member error routing. `internal/submission/service.go -> UploadAttachmentForFieldWithVisitor` `internal/platform/http/submission_handler_files.go -> respondUploadError`
- 201 `{file:{id:UUID,original_name:string,file_size:int64,mime_type:string,created_at:timestamp}}` ONLY. SQL link updates requested IDs matching asset AND submission_id IS NULL AND deleted_at IS NULL. Require affected count = number requested. Competing claims or reserved files cannot silently succeed. `internal/platform/http/submission_handler_files.go -> HandlePublicUpload` `internal/submission/store_uploads.go -> LinkSubmissionFiles` `internal/submission/submission_test.go -> TestService_AttachmentValidationAndAtomicClaim`

- [LOCK] filescan.ErrRejected -> 422 UPLOAD_SCAN_REJECTED with scanner error text. filescan.ErrUnavailable -> 503 UPLOAD_SCAN_UNAVAILABLE with "File scanning is temporarily unavailable. Try again shortly." Other errors fall through. `internal/platform/http/response.go -> respondUploadScanError`

### Download policy

- Both ID routes require session, UUID and PermResponses. Missing or soft-deleted metadata -> ErrFileNotFound, HTTP 404 NOT_FOUND. Open via persisted identity when available. Require asset scope and current policy, denial 403 FORBIDDEN, unavailable policy 503 UNAVAILABLE. `internal/platform/http/submission_handler_files.go -> HandleDownloadFile` `internal/submission/service.go -> OpenAttachment` `internal/platform/http/submission_handler_files.go -> authorizeFileDownload`
- Evaluate in order. Ticket message attachment requires ticket access else 404 NOT_FOUND. Clarification requires accessible workspace clarification on same asset else 403 FORBIDDEN. Unlinked sensitive field requires PermSensitive (blank field ID matches every sensitive field). Other linked files require same-asset submission and a visible answer referencing ID OR a clarification reply file reference, else 403 FORBIDDEN. Missing response 404 NOT_FOUND, policy failure 503 UNAVAILABLE. `internal/platform/http/submission_handler_files.go -> fileAccessAllowed` `internal/platform/http/submission_handler_files.go -> fileVisibleInSubmission` `internal/platform/http/submission_handler_files.go -> attachmentReferenced`
- Signed route -> bearer link from path or fallback query token. Missing 400 MISSING_TOKEN, missing signing config 500 CONFIG_ERROR, expired 410 TOKEN_EXPIRED, invalid 400 INVALID_TOKEN. Fetch payload file or 404 NOT_FOUND. Reject ticket-message uploads, different asset or nonzero payload submission without matching file submission -> 403 TOKEN_MISMATCH. Check asset in payload workspace or upload workspace if resolved. Failed asset check -> 404 NOT_FOUND. `internal/platform/http/submission_handler_files.go -> fileDownloadToken` `internal/platform/http/submission_handler_files.go -> verifyFileDownloadToken` `internal/platform/http/submission_handler_files.go -> HandleSignedDownloadFile` `internal/platform/http/submission_handler_files.go -> signedFileAllowed`
- Success 200 bytes, private no-store, nosniff, sanitized filename, stored length and MIME. Signed always attachment. ID routes inline for image or inline=1, otherwise attachment. Public ID alias adds Deprecation and successor Link. `internal/platform/http/submission_handler_files.go -> HandleSignedDownloadFile` `internal/platform/http/submission_handler_files.go -> HandleDownloadFile` `internal/platform/http/submission_handler_files.go -> writeSignedFileDownload` `internal/platform/http/submission_handler_files.go -> writeFileDownload`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `POST /api/v1/public/pages/{slug}/upload` | route policy | FormValue field_id, FormFile file, multipart | 201 {file, id, original_name, file_size, mime_type, created_at} | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/upload` `internal/platform/http/submission_handler_files.go -> HandlePublicUpload` |
| [LOCK] `GET /api/v1/public/files/signed/{token}` | route policy | — | — | `internal/platform/http/server.go -> GET /api/v1/public/files/signed/{token}` `internal/platform/http/submission_handler_files.go -> HandleSignedDownloadFile` |
| [REDESIGN_CANDIDATE] `GET /api/v1/files/{id}` | session + PermResponses | — | — | `internal/platform/http/server.go -> GET /api/v1/files/{id}` `internal/platform/http/submission_handler_files.go -> HandleDownloadFile` |
| [LOCK] `GET /api/v1/public/files/{id}` | session + PermResponses | — | — | `internal/platform/http/server.go -> GET /api/v1/public/files/{id}` `internal/platform/http/submission_handler_files.go -> HandleDownloadFile` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePublicUpload | 413 `FILE_TOO_LARGE` — File exceeds maximum size of 10 MB<br>400 `MISSING_FIELD_ID` — field_id is required for public uploads<br>400 `INVALID_FIELD` — Specified field_id is not a valid file field for this form<br>400 `MISSING_FILE` — A file part named 'file' is required | `internal/platform/http/submission_handler_files.go -> HandlePublicUpload` |
| HandleSignedDownloadFile | 404 `NOT_FOUND` — Attachment not found | `internal/platform/http/submission_handler_files.go -> HandleSignedDownloadFile` |
| HandleDownloadFile | 401 `UNAUTHORIZED` — Authentication required to access attachments<br>400 `INVALID_ID` — Invalid file UUID<br>404 `NOT_FOUND` — Attachment not found | `internal/platform/http/submission_handler_files.go -> HandleDownloadFile` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `UploadedFile` `{id:UUID, asset_id:UUID, submission_id?:UUID or null, clarification_id?:UUID or null, field_id?:string, original_name:string, stored_name:string, file_size:int64, mime_type:string, storage_path:string, created_at:timestamp, deleted_at?:timestamp or null}` `internal/submission/model.go -> UploadedFile`
- `PendingStorageCleanup` `{id:UUID, file_id:UUID, storage_path:string, retry_count:int, last_error?:string, created_at:timestamp, updated_at:timestamp}` `internal/submission/model.go -> PendingStorageCleanup`

## Owner decisions

- [LEGACY_QUIRK] Signed download accepts an otherwise matching file when asset service is absent or workspace lookup yields no ID. `internal/platform/http/submission_handler_files.go -> signedFileAllowed`
- [REDESIGN_CANDIDATE] Public ID alias still requires a session and advertises its successor. `internal/platform/http/submission_handler_files.go -> HandleDownloadFile` `internal/platform/http/submission_handler_files.go -> writeFileDownload`

## Acceptance scenarios

- [LOCK] [SUBMISSION-ATTACHMENTS-001](../fixtures/submission-attachments.json) · PNG photo accepted · `internal/platform/http/submission_handler_files.go -> HandlePublicUpload`
  - Given `{"published":true,"format":"image","scan":"accepted","storage":"available"}`
  - When `{"field_id":"photo","mime":"image/png","bytes":800}`
  - Then `201` · result `{"file":{"file_size":800,"mime_type":"image/png"}}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENTS-002](../fixtures/submission-attachments.json) · Field omitted · `internal/platform/http/submission_handler_files.go -> HandlePublicUpload`
  - Given `{"published":true,"fileFields":1}`
  - When `{"field_id":""}`
  - Then `400` · result `{"code":"MISSING_FIELD_ID"}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENTS-003](../fixtures/submission-attachments.json) · Body exceeds cap · `internal/platform/http/submission_handler_files.go -> HandlePublicUpload`
  - Given `{"published":true,"fileFields":1}`
  - When `{"multipartBytes":11010049}`
  - Then `413` · result `{"code":"FILE_TOO_LARGE"}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENTS-004](../fixtures/submission-attachments.json) · Nonphoto rejected · `internal/platform/http/submission_handler_files.go -> validUploadImage`
  - Given `{"imageOnly":true}`
  - When `{"mime":"image/webp"}`
  - Then `400` · result `{"code":"PROHIBITED_FILE_TYPE"}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENTS-005](../fixtures/submission-attachments.json) · Wrong submission binding · `internal/platform/http/submission_handler_files.go -> signedFileAllowed`
  - Given `{"fileSubmission":"A","asset":"P"}`
  - When `{"tokenSubmission":"B","asset":"P"}`
  - Then `403` · result `{"code":"TOKEN_MISMATCH"}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENTS-006](../fixtures/submission-attachments.json) · Unlinked sensitive file · `internal/platform/http/submission_handler_files.go -> fileAccessAllowed`
  - Given `{"linked":false,"sensitive":true}`
  - When `{"permissions":["responses"]}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENTS-007](../fixtures/submission-attachments.json) · Concurrent claim loses · `internal/submission/store_uploads.go -> LinkSubmissionFiles`
  - Given `{"requested":2,"alreadyClaimed":1}`
  - When `{"affected":1}`
  - Then `error` · result `{"accepted":false}` · effects `[]`
- [LOCK] [SUBMISSION-ATTACHMENTS-008](../fixtures/submission-attachments.json) · Missing authenticated principal at GET /api/v1/files/{id} · `internal/platform/http/submission_handler_files.go -> HandleDownloadFile`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/files/{id}"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1907-1987, 4777-4798 | API schema · `/api/v1/public/pages/{slug}/upload`, `/api/v1/public/files/{id}`, `/api/v1/public/files/signed/{token}` |
| `internal/filescan/upload.go` | Primary 1-187 | Domain rules · `Scanner`, `Ping`, `Scanner.Prepare` |
| `internal/filescan/upload_test.go` | Primary 1-46 | Go checks · `TestPrepareReleasesOnlyAcceptedUpload`, `TestStageRejectsOversizedUpload` |
| `internal/platform/http/page_upload_limit_test.go` | Primary 1-30 | Go checks · `TestPageUploadBodyLimitOnlyAppliesToUploadRoute` |
| `internal/platform/http/server.go` | Primary 341, 345-348 | HTTP handling · `POST /api/v1/public/pages/{slug}/upload`, `GET /api/v1/public/files/signed/{token}`, `GET /api/v1/files/{id}` |
| `internal/platform/http/submission_handler_files.go` | Primary 1-394 | HTTP handling · `SubmissionHandler.HandlePublicUpload`, `SubmissionHandler.preparePublicUpload`, `uploadFileField` |
| `internal/platform/http/submission_handler_test.go` | Primary 250-408 | Go checks · `TestSubmissionHandler_PublicUploadAndDownload` |
| `internal/submission/model.go` | Primary 194-210 · Context (submission-attachment-storage) 211-222 | Domain rules · `UploadedFile`, `PendingStorageCleanup` |
| `internal/submission/service.go` | Primary 600-656, 908-937 | Domain rules · `Service.UploadAttachment`, `Service.UploadAttachmentForField`, `Service.UploadAttachmentForFieldWithVisitor` |
| `internal/submission/store_uploads.go` | Primary 1-412 | Persistence · `MemoryStore.SaveUploadedFile`, `MemoryStore.GetUploadedFile`, `MemoryStore.DeleteUploadedFile` |
| `internal/submission/submission_test.go` | Primary 1105-1269, 1833-1864 | Go checks · `TestService_AttachmentValidationAndAtomicClaim`, `TestOpenAttachment_RejectsMissingOrSoftDeletedMetadata` |
| `migrations/000001_initial_schema.up.sql` | Primary 1068-1087 | Schema change · `uploaded_files` |
| `web/src/components/field-attachments.tsx` | Primary 1-83 | User actions · `FieldAttachmentEditor` |
| `web/src/lib/go-api.ts` | Primary 804-813 | Client API · `uploadGoPublicFile` |
| `web/src/views/form-preview.tsx` | Primary 539-543 | User actions · `uploadFile` |
| `web/tests/backend/respondent-regressions.spec.ts` | Primary 51-59 | Browser scenarios · `RSP-02 two uploaded files are saved atomically`, `uploads` |
| `internal/platform/http/submission_handler.go` | Context (submission-intake) 1-135 | HTTP handling · `SubmissionHandler`, `SubmissionHandler.SetPublicGoogleGate`, `SubmissionHandler.SetLookupVerifier` |
| `internal/submission/cleanup_guard.go` | Context (submission-attachment-storage) 1-39 | Domain rules · `SQLStore.ReconcileStorageCleanup` |
| `internal/submission/object_storage.go` | Context (submission-attachment-storage) 1-266 | Domain rules · `ObjectStorage`, `NewObjectStorage`, `ObjectStorage.Client` |
| `internal/submission/storage.go` | Context (submission-attachment-storage) 1-416 | Domain rules · `contextReader`, `contextReader.Read`, `FileStorage` |

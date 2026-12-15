# Respondent clarification access, first read, uploads and single reply

Tickets & officers · stage 6 · 14 files · 2782 LOC (845 primary) · 5 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [tickets-clarification](tickets-clarification.md), [submission-attachments](submission-attachments.md)

## Behavior and critical flows [LOCK]

- All five public routes require a valid grant and disable caching. IF limiter installed THEN quotas per client IP per minute by operation -> detail 60, view 30, upload 30, reply 15, file 60. Excess -> 429 RATE_LIMITED, limiter failure -> 503 RATE_LIMITER_UNAVAILABLE. `internal/platform/http/clarification_handler.go -> enforcePublicRateLimit` `internal/platform/http/clarification_handler.go -> HandleGetPublicClarification` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationView` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationUpload` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationFile`
- Resolve ordinary token by SHA256 hash and matching non-anonymized asset submission OR use tracking reply grant. Accept ONLY pending OR submitted. Invalid -> 404 NOT_FOUND. Ordinary unbound token suffices. Tracking OR bound subject requires matching public page and workspace. Unbound tracking requires sign-in disabled. Bound -> Google authorization AND matching subject hash AND permitted member profile. Mismatch -> 404 NOT_FOUND. `internal/submission/service.go -> resolveClarification` `internal/submission/service.go -> GetClarification` `internal/platform/http/clarification_handler.go -> allowTrackedClarification`
- Detail, view and file expiry := expires_at + (submitted ? 24h : 0). IF now > expiry -> 410 EXPIRED. Upload and reply require pending (409 ALREADY_USED) AND now <= expires_at. `internal/platform/http/clarification_handler.go -> HandleGetPublicClarification` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationView` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationFile` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationUpload` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply`

### Read and respond

- File `{file_id:UUID,original_filename:string,file_size:int64,mime_type:string,preview_url:string}`. PublicReply `{id:UUID,status:string,form_title:string,page_slug:string,receipt_number:string,recipient_name:string,recipient_phone:string,officer_name:string,officer_message:string,created_at:timestamp,expires_at:timestamp,submitted_at:timestamp or null,reply_text:string,files:File[] or null,officer_phone:string}`. GET 200 adds `{is_new:boolean,guidance_files:File[] or null,confirmation_template:Template or null}`. Template `{id:string,group:string,name:string,subject:string,body:string}`. Guidance OR template load failure -> 503 ATTACHMENTS_UNAVAILABLE OR TEMPLATES_UNAVAILABLE. `internal/platform/http/clarification_handler.go -> HandleGetPublicClarification` `internal/platform/http/clarification_handler.go -> buildClarificationFileSummaries` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply`
- GET is_new := viewed_at is null. View POST without body atomically sets viewed_at ONLY IF null -> 200 `{new:boolean}`, true ONLY for first update. UI reads message, marks viewed, displays first-read badge, guidance and reply attachments. `internal/submission/store_clarifications.go -> markClarificationViewed` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationView` `web/src/views/respondent-clarification.tsx -> RespondentClarification`
- Upload multipart file <=10 MiB, request overhead 512 KiB. Detect from first 512 bytes. Allow image JPEG, PNG, WebP, GIF, PDF and exact `text/plain` MIME. Octet stream -> infer by jpg, jpeg, png, webp or pdf extension. Unsupported -> 422 UNSUPPORTED_MEDIA. Scan, bind clarification, save -> 201 File. Persistence failure -> attempt blob deletion. `internal/platform/http/clarification_handler.go -> HandlePublicClarificationUpload` `internal/submission/service.go -> UploadClarificationAttachment`
- File GET requires UUID fileId, matching clarification AND asset or 403 FORBIDDEN. Missing -> 404 NOT_FOUND. Return 200 inline with stored MIME, length, sanitized filename and nosniff. `internal/platform/http/clarification_handler.go -> HandlePublicClarificationFile`
- Reply POST JSON `{reply_text?:string,file_ids?:UUID[]}`. Trim text. Require text OR at least one file (422 VALIDATION_FAILED), malformed file UUID -> 400 INVALID_FILE_ID. UI supports upload, preview, removal before submit and confirmation. Success -> 200 `{success:true,clarification:PublicReply}`. `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply` `web/src/views/respondent-clarification.tsx -> RespondentClarification`
- Transaction -> lock and recheck nonfinal response, pending grant and time. Set submitted, text, IDs, submitted_at and viewed_at IF null. Invalidate requested checks OR all if none specified, increment evidence and review revisions, stage reply_received. Append clarification_replied event and staff note. Link undeleted non-staff uploads matching clarification AND asset. IF updated count != supplied count THEN rollback, 403 FORBIDDEN. Commit with notification outbox OR fail 500 SUBMIT_FAILED. `internal/submission/store_clarifications.go -> SubmitClarificationReply` `internal/submission/service.go -> SubmitClarificationReply` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /api/v1/public/clarifications/{token}` | clarification grant + subject policy | — | 200 {confirmation_template, id, status, form_title, page_slug, receipt_number, recipient_name, recipient_phone, officer_name, officer_message, created_at, expires_at, is_new, submitted_at, reply_text, files, guidance_files, officer_phone} | `internal/platform/http/server.go -> GET /api/v1/public/clarifications/{token}` `internal/platform/http/clarification_handler.go -> HandleGetPublicClarification` |
| [LOCK] `POST /api/v1/public/clarifications/{token}/view` | clarification grant + subject policy | — | 200 {new} | `internal/platform/http/server.go -> POST /api/v1/public/clarifications/{token}/view` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationView` |
| [LOCK] `POST /api/v1/public/clarifications/{token}/upload` | clarification grant + subject policy | FormFile file, multipart | 201 {file_id, original_filename, file_size, mime_type, preview_url} | `internal/platform/http/server.go -> POST /api/v1/public/clarifications/{token}/upload` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationUpload` |
| [LOCK] `POST /api/v1/public/clarifications/{token}/reply` | clarification grant + subject policy | replyClarificationPayload | 200 {success:true, clarification:PublicReply} | `internal/platform/http/server.go -> POST /api/v1/public/clarifications/{token}/reply` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply` |
| [LOCK] `GET /api/v1/public/clarifications/{token}/files/{fileId}` | clarification grant + subject policy | — | 200 inline file stream | `internal/platform/http/server.go -> GET /api/v1/public/clarifications/{token}/files/{fileId}` `internal/platform/http/clarification_handler.go -> HandlePublicClarificationFile` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetPublicClarification | 400 `MISSING_TOKEN` — Missing clarification token<br>404 `NOT_FOUND` — Unknown or invalid clarification<br>500 `SERVER_ERROR` — Clarification lookup failed<br>410 `EXPIRED` — Clarification grant expired<br>503 `ATTACHMENTS_UNAVAILABLE` — Clarification guidance could not be loaded<br>503 `TEMPLATES_UNAVAILABLE` — Message templates could not be loaded | `internal/platform/http/clarification_handler.go -> HandleGetPublicClarification` |
| HandlePublicClarificationView | 400 `MISSING_TOKEN` — Missing clarification token<br>404 `NOT_FOUND` — Unknown or invalid clarification<br>500 `SERVER_ERROR` — Clarification lookup failed<br>410 `EXPIRED` — Clarification grant expired<br>500 `SERVER_ERROR` — Failed to record first view | `internal/platform/http/clarification_handler.go -> HandlePublicClarificationView` |
| HandlePublicClarificationUpload | 400 `MISSING_TOKEN` — Missing grant<br>404 `NOT_FOUND` — Grant not found<br>409 `ALREADY_USED` — Grant already used or inactive<br>410 `EXPIRED` — Clarification grant expired<br>413 `FILE_TOO_LARGE` — File or request exceeds the size limit<br>400 `INVALID_FILE` — Missing multipart file<br>400 `FILE_TOO_LARGE` — File or request exceeds the size limit<br>422 `UNSUPPORTED_MEDIA` — unsupported media<br>500 `UPLOAD_FAILED` — Failed to upload file. Please try again. | `internal/platform/http/clarification_handler.go -> HandlePublicClarificationUpload` |
| HandlePublicClarificationReply | 400 `MISSING_TOKEN` — Missing grant<br>404 `NOT_FOUND` — Grant not found<br>500 `SERVER_ERROR` — Clarification session unavailable<br>409 `ALREADY_USED` — Grant already used<br>410 `EXPIRED` — Clarification grant expired<br>400 `INVALID_PAYLOAD` — Malformed JSON<br>422 `VALIDATION_FAILED` — Neither text nor files supplied<br>400 `INVALID_FILE_ID` — Malformed file ID<br>403 `FORBIDDEN` — File outside the clarification session<br>500 `SUBMIT_FAILED` — Reply persistence failed | `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply` |
| HandlePublicClarificationFile | 400 `INVALID_ID` — Malformed file ID<br>404 `NOT_FOUND` — Grant not found<br>410 `EXPIRED` — Clarification grant expired<br>404 `NOT_FOUND` — File not found<br>403 `FORBIDDEN` — File outside the clarification session | `internal/platform/http/clarification_handler.go -> HandlePublicClarificationFile` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `replyClarificationPayload` `{reply_text:string, file_ids:string[]}` `internal/platform/http/clarification_handler.go -> replyClarificationPayload`

## Acceptance scenarios

- [LOCK] [TICKETS-CLARIFICATION-REPLIES-001](../fixtures/tickets-clarification-replies.json) · First read · `internal/submission/store_clarifications.go -> markClarificationViewed`
  - Given `{"viewed_at":null}`
  - When `{"view":true}`
  - Then `200` · result `{"new":true}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-002](../fixtures/tickets-clarification-replies.json) · Repeat read · `internal/submission/store_clarifications.go -> markClarificationViewed`
  - Given `{"viewed":true}`
  - When `{"view":true}`
  - Then `200` · result `{"new":false}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-003](../fixtures/tickets-clarification-replies.json) · Past submitted grace · `internal/platform/http/clarification_handler.go -> HandlePublicClarificationFile`
  - Given `{"status":"submitted"}`
  - When `{"secondsAfterExpiry":86401}`
  - Then `410` · result `{"code":"EXPIRED"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-004](../fixtures/tickets-clarification-replies.json) · Foreign grant file · `internal/platform/http/clarification_handler.go -> HandlePublicClarificationFile`
  - Given `{"status":"pending","active":true}`
  - When `{"matchingAsset":true,"matchingClarification":false}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-005](../fixtures/tickets-clarification-replies.json) · Empty reply · `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply`
  - Given `{"status":"pending","active":true}`
  - When `{"reply_text":"   ","file_ids":[]}`
  - Then `422` · result `{"code":"VALIDATION_FAILED"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-006](../fixtures/tickets-clarification-replies.json) · Used link cannot resubmit · `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply`
  - Given `{"status":"submitted"}`
  - When `{"reply_text":"again"}`
  - Then `409` · result `{"code":"ALREADY_USED"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-007](../fixtures/tickets-clarification-replies.json) · File over limit within request cap · `internal/platform/http/clarification_handler.go -> HandlePublicClarificationUpload`
  - Given `{"status":"pending","active":true}`
  - When `{"bytes":10485761}`
  - Then `400` · result `{"code":"FILE_TOO_LARGE"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-008](../fixtures/tickets-clarification-replies.json) · Duplicate file rolls back · `internal/submission/store_clarifications.go -> SubmitClarificationReply`
  - Given `{"status":"pending","active":true}`
  - When `{"fileCount":2,"distinctUpdated":1}`
  - Then `403` · result `{"code":"FORBIDDEN","committed":false}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-REPLIES-009](../fixtures/tickets-clarification-replies.json) · Malformed JSON at POST /api/v1/public/clarifications/{token}/reply · `internal/platform/http/clarification_handler.go -> HandlePublicClarificationReply`
  - Given `{"access":"authorized","pathParameters":"valid"}`
  - When `{"operation":"POST /api/v1/public/clarifications/{token}/reply","rawBody":"{"}`
  - Then `400` · result `{"code":"INVALID_PAYLOAD"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/clarification_security_test.go` | Primary 1-106 | Go checks · `TestClarificationGrantExpirationAndRevocationOnEveryRoute`, `TestClarificationFile_SubmittedGracePeriod` |
| `internal/platform/http/server.go` | Primary 349-355 · Context (tickets-clarification) 367-368 | HTTP handling · `GET /api/v1/public/clarifications/{token}`, `POST /api/v1/public/clarifications/{token}/view`, `POST /api/v1/public/clarifications/{token}/upload` |
| `migrations/000004_clarification_viewed.up.sql` | Primary 1 | Schema change · `submission_clarifications` |
| `web/src/components/ticket-message-files.tsx` | Primary 1-36 | User actions · `TicketMessageFiles` |
| `web/src/lib/go-api.ts` | Primary 753-765 | Client API · `uploadGoTicketMessageAttachment`, `downloadGoTrackedAttachment` |
| `web/src/views/respondent-clarification.tsx` | Primary 1-625 | Screen · `SubmissionClarification`, `ClarificationUploadResult`, `RespondentClarificationProps` |
| `web/tests/backend/clarification-viewed-badge.spec.ts` | Primary 1-57 | Browser scenarios · `the clarification officer message shows the Baru badge only on the first read` |
| `internal/platform/http/clarification_handler.go` | Context (tickets-clarification) 1-699 | HTTP handling · `replyClarificationPayload`, `SubmissionHandler.allowTrackedClarification`, `SubmissionHandler.HandleCreateClarification` |
| `internal/responsequery/clarification.go` | Context (tickets-clarification) 1-140 | Domain rules · `InformationRequest`, `Service.RequestInformation` |
| `internal/submission/clarification.go` | Context (tickets-clarification) 1-66 | Domain rules · `ClarificationStatus`, `SubmissionClarification`, `GenerateClarificationToken` |
| `internal/submission/clarification_test.go` | Context (tickets-clarification) 1-256 | Go checks · `TestClarificationLifecycle_MemoryStore`, `TestClarificationSecurityAndAnonymization`, `TestClarificationFirstReadBadge_MemoryStore` |
| `internal/submission/service.go` | Context (tickets-clarification) 1265-1417 | Domain rules · `Service.CreateClarification`, `Service.GetClarification`, `Service.resolveClarification` |
| `internal/submission/store_clarifications.go` | Context (tickets-clarification) 1-499 | Persistence · `MemoryStore.CreateClarification`, `MemoryStore.GetClarificationByTokenHash`, `MemoryStore.GetClarificationByID` |
| `web/src/lib/discussion-api.ts` | Context (tickets-clarification) 156-277 | Client API · `SubmissionClarification`, `CreateClarificationPayload`, `CreateClarificationResult` |

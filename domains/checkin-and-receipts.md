# Receipt verification, ticket revocation and attendance

Submissions & reviews · stage 5 · 20 files · 2680 LOC (2069 primary) · 5 primary HTTP routes · 1 table declarations · 2 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-intake](submission-intake.md), [submission-review](submission-review.md)

## Behavior and critical flows [LOCK]

- Submitter receipt -> RC-{year}-{20 uppercase hex digits from 10 random bytes}. Ticket -> tt_ plus unpadded base64url(32 random bytes), lookup via hex SHA256. ReceiptCardDTO summary -> first five answered fields in display order keyed by answer label, stringify value, skip heading, markdown, break, PIN and sensitive fields. `internal/submission/service.go -> GenerateReceiptNumber` `internal/submission/service.go -> GenerateTicketToken` `internal/submission/model.go -> HashTicketToken` `internal/submission/service.go -> buildReceipt`
- Both GETs public. Require public page slug AND trimmed receipt number OR ticket token scoped to workspace + page. Missing page, unknown reference, revoked ticket OR lookup failure -> 404 RECEIPT_NOT_FOUND OR TICKET_NOT_FOUND respectively. Return 200 `{receipt:PublicReceiptVerificationDTO}` OR `{ticket:PublicReceiptVerificationDTO}`. NEVER include answers, token or submission ID. `internal/platform/http/submission_handler_public.go -> HandlePublicReceiptVerification` `internal/platform/http/submission_handler_public.go -> HandlePublicTicketVerification` `internal/submission/service.go -> VerifyPublicReceipt` `internal/submission/service.go -> VerifyPublicTicket` `internal/submission/store_tickets.go -> GetByTicketToken`

### Operator check-in

- Both check-in POSTs require session + checkin. IF limiter configured THEN per user + client IP allow 30 per minute. Denial -> 429 RATE_LIMITED retry after 60 seconds. Failure -> 503 RATE_LIMIT_UNAVAILABLE retry after 15. Require project access, published asset with draft tickets enabled. Database recheck -> active page, project, user and membership, live session, pages AND checkin features, non-sample workspace, project membership UNLESS admin OR super_admin. Failure -> 403 CHECKIN_DISABLED. `internal/platform/http/submission_handler_review.go -> authorizeCheckIn` `internal/platform/http/submission_handler_review.go -> allowCheckInRate` `internal/responsequery/checkin.go -> AllowCheckin`
- Require pin:string. Require ticket_token:string UNLESS sub_id supplied. Resolve given token before PIN. IF revoked -> 410 TICKET_REVOKED. IF another event in workspace -> 409 TICKET_EVENT_MISMATCH, include actual_asset_id AND event_title ONLY IF other project accessible. Unknown token OR conflicting path submission -> 404 TICKET_NOT_FOUND. `internal/platform/http/submission_handler_review.go -> HandleCheckInSubmission` `internal/platform/http/submission_handler_review.go -> resolveCheckInTicket`
- PIN -> 4..6 ASCII digits, matches configured PIN AND RFC3339 expiry strictly after UTC now. Otherwise 403 CHECKIN_PIN_INVALID. Require same asset submission, original published ticket policy available AND ticket enabled (409 TICKET_POLICY_UNAVAILABLE). Eligible := approved OR (NOT originalApproval AND pending), testing both built-in status and matching current workflow category. `internal/platform/http/submission_handler_review.go -> isCheckinPINValid` `internal/platform/http/submission_handler_review.go -> HandleCheckInSubmission` `internal/platform/http/submission_handler_review.go -> checkInEligible`
- Atomic scoped update IF eligible AND unchecked AND unrevoked -> timestamp + timeline -> 200 `{success:true,submission_id:UUID,checked_in_at:timestamp}`. Missing -> 404 NOT_FOUND, revoked -> 410 TICKET_REVOKED, duplicate -> 409 ALREADY_CHECKED_IN, ineligible -> 409 NOT_APPROVED, other -> 500 CHECKIN_FAILED. `internal/submission/store_tickets.go -> CheckInSubmission` `internal/platform/http/submission_handler_review.go -> respondCheckInError` `internal/platform/http/submission_handler_review.go -> HandleCheckInSubmission`
- Revoke POST requires session + responses AND approve + project access. Path UUIDs only. Require existing ticket hash and no revocation -> append timeline and mark revoked -> 200 `{success:true,revoked:true}`. Repeat -> 409 TICKET_REVOKED. `internal/platform/http/submission_handler_review.go -> HandleRevokeTicket` `internal/submission/store_tickets.go -> RevokeTicket`
- Operator selects event, enters staff PIN and ticket reference. UUID-like reference -> submission endpoint, otherwise ticket endpoint. Show attendance time OR error, disable while processing. `web/src/components/server-checkin.tsx -> ServerCheckIn`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /api/v1/public/pages/{slug}/receipts/{receipt}` | public page + reference | — | 200 {receipt} | `internal/platform/http/server.go -> GET /api/v1/public/pages/{slug}/receipts/{receipt}` `internal/platform/http/submission_handler_public.go -> HandlePublicReceiptVerification` |
| [LOCK] `GET /api/v1/public/pages/{slug}/tickets/{token}` | public page + reference | — | 200 {ticket} | `internal/platform/http/server.go -> GET /api/v1/public/pages/{slug}/tickets/{token}` `internal/platform/http/submission_handler_public.go -> HandlePublicTicketVerification` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/ticket/revoke` | session + PermResponses AND PermApprove | — | 200 {success, revoked} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/ticket/revoke` `internal/platform/http/submission_handler_review.go -> HandleRevokeTicket` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/checkin` | session + PermCheckin | {pin:string, ticket_token?:string} | 200 {success, submission_id, checked_in_at} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/checkin` `internal/platform/http/submission_handler_review.go -> HandleCheckInSubmission` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/tickets/checkin` | session + PermCheckin | {pin:string, ticket_token:string} | 200 {success, submission_id, checked_in_at} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/tickets/checkin` `internal/platform/http/submission_handler_review.go -> HandleCheckInSubmission` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePublicReceiptVerification | 404 `RECEIPT_NOT_FOUND` — Receipt not found | `internal/platform/http/submission_handler_public.go -> HandlePublicReceiptVerification` |
| HandlePublicTicketVerification | 404 `TICKET_NOT_FOUND` — Ticket not found | `internal/platform/http/submission_handler_public.go -> HandlePublicTicketVerification` |
| HandleRevokeTicket | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_ID` — Invalid submission UUID<br>404 `NOT_FOUND` — Asset not found<br>403 `FORBIDDEN` — You are not authorized for this asset<br>404 `TICKET_NOT_FOUND` — Ticket not found<br>409 `TICKET_REVOKED` — Ticket has already been revoked<br>500 `TICKET_REVOKE_FAILED` — Failed to revoke ticket | `internal/platform/http/submission_handler_review.go -> HandleRevokeTicket` |
| HandleCheckInSubmission | 400 `INVALID_BODY` — Invalid JSON body<br>400 `INVALID_TICKET` — A submission UUID or ticket token is required<br>403 `CHECKIN_PIN_INVALID` — The staff PIN is invalid or expired<br>404 `NOT_FOUND` — Submission not found for this event<br>409 `TICKET_POLICY_UNAVAILABLE` — The original form version does not contain a verifiable ticket policy. Ask an administrator to review the registration.<br>409 `NOT_APPROVED` — The registration is not eligible for check-in under its original form policy | `internal/platform/http/submission_handler_review.go -> HandleCheckInSubmission` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `SubmissionAnswer` `{field_id:string, type:string, label:string, value:any, pin_protected?:boolean, lookup_verified?:boolean}` `internal/submission/model.go -> SubmissionAnswer`
- `Submission` `{review_revision:int64, review_data_revision:int64, review_stage:string, review_checks:ReviewCheck[], review_reason?:string, id:UUID, asset_id:UUID, workspace_id:UUID, project_id:UUID, version:int, status:string, receipt_number:string, idempotency_key?:string, unique_key_value?:string or null, answers:map[string]SubmissionAnswer, client_ip?:string, user_agent?:string, created_at:timestamp, updated_at:timestamp, checked_in_at?:timestamp or null, ticket_revoked_at?:timestamp or null, assigned_officer_id?:string, assigned_officer_name?:string, assigned_officer_email?:string, assigned_at?:timestamp or null, sla_status?:string, is_sample:boolean, timeline?:TimelineEvent[], anonymized_at?:timestamp or null}` `internal/submission/model.go -> Submission`
- `SubmitRequest` `{expected_version?:int, answers:map[string]any, turnstile_token?:string}` `internal/submission/model.go -> SubmitRequest`
- `ReceiptCardDTO` `{tracking_token?:string, status_label:string, status_category:string, receipt_number:string, submission_id:UUID, asset_title:string, slug:string, version:int, status:string, submitted_at:timestamp, ticket_token?:string, summary:map[string]string}` `internal/submission/model.go -> ReceiptCardDTO`
- `PublicReceiptVerificationDTO` `{status_label:string, status_category:string, receipt_number:string, asset_title:string, slug:string, version:int, status:string, submitted_at:timestamp}` `internal/submission/model.go -> PublicReceiptVerificationDTO`
- `SubmitResponse` `{success:boolean, receipt:ReceiptCardDTO}` `internal/submission/model.go -> SubmitResponse`

## Owner decisions

- [LEGACY_QUIRK] Memory check-in requires literal approved. SQL accepts configured categories and optional-approval pending registrations. Preserve database semantics when testing parity. `internal/submission/store_tickets.go -> CheckInSubmission` `internal/submission/checkin_optional_approval_test.go -> TestPostgresCheckInUsesPublishedApprovalPolicy`

## Acceptance scenarios

- [LOCK] [CHECKIN-AND-RECEIPTS-001](../fixtures/checkin-and-receipts.json) · Optional approval accepts pending · `internal/platform/http/submission_handler_review.go -> checkInEligible`
  - Given `{"approval":false}`
  - When `{"status":"pending"}`
  - Then `eligible` · result `{"allowed":true}` · effects `[]`
- [LOCK] [CHECKIN-AND-RECEIPTS-002](../fixtures/checkin-and-receipts.json) · Required approval blocks pending · `internal/platform/http/submission_handler_review.go -> checkInEligible`
  - Given `{"approval":true}`
  - When `{"status":"pending"}`
  - Then `ineligible` · result `{"allowed":false}` · effects `[]`
- [LOCK] [CHECKIN-AND-RECEIPTS-003](../fixtures/checkin-and-receipts.json) · Expiry second is excluded · `internal/platform/http/submission_handler_review.go -> isCheckinPINValid`
  - Given `{"expiresAtNow":true}`
  - When `{"pinDigits":4}`
  - Then `invalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [CHECKIN-AND-RECEIPTS-004](../fixtures/checkin-and-receipts.json) · Minute quota reached · `internal/platform/http/submission_handler_review.go -> allowCheckInRate`
  - Given `{"attemptsThisMinute":30}`
  - When `{"attempt":31}`
  - Then `429` · result `{"code":"RATE_LIMITED","retryAfter":60}` · effects `[]`
- [LOCK] [CHECKIN-AND-RECEIPTS-005](../fixtures/checkin-and-receipts.json) · Different event hidden title · `internal/platform/http/submission_handler_review.go -> resolveCheckInTicket`
  - Given `{"otherProjectAccessible":false}`
  - When `{"tokenEvent":"other"}`
  - Then `409` · result `{"code":"TICKET_EVENT_MISMATCH","titleVisible":false}` · effects `[]`
- [LOCK] [CHECKIN-AND-RECEIPTS-006](../fixtures/checkin-and-receipts.json) · Duplicate attendance · `internal/platform/http/submission_handler_review.go -> respondCheckInError`
  - Given `{"checkedIn":true}`
  - When `{"retry":true}`
  - Then `409` · result `{"code":"ALREADY_CHECKED_IN"}` · effects `[]`
- [LOCK] [CHECKIN-AND-RECEIPTS-007](../fixtures/checkin-and-receipts.json) · Revoke active ticket · `internal/platform/http/submission_handler_review.go -> HandleRevokeTicket`
  - Given `{"canApprove":true,"canRead":true,"activeTicket":true}`
  - When `{"revoke":true}`
  - Then `200` · result `{"success":true,"revoked":true}` · effects `[]`
- [LOCK] [CHECKIN-AND-RECEIPTS-008](../fixtures/checkin-and-receipts.json) · Missing authenticated principal at POST /api/v1/assets/{id}/submissions/{sub_id}/ticket/revoke · `internal/platform/http/submission_handler_review.go -> HandleRevokeTicket`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/assets/{id}/submissions/{sub_id}/ticket/revoke"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1284-1312, 2078-2110, 2257-2295, 4545-4579, 4667-4700 | API schema · `/api/v1/public/pages/{slug}/tickets/{token}`, `/api/v1/assets/{id}/tickets/checkin`, `/api/v1/assets/{id}/submissions/{sub_id}/ticket/revoke` |
| `internal/platform/http/checkin_limiter_integration_test.go` | Primary 1-115 | Go checks · `TestPostgresCheckinRateLimiterIntegration`, `TestPostgresCheckinRateLimiterConcurrentIntegration` |
| `internal/platform/http/server.go` | Primary 336, 340, 385, 387-388 | HTTP handling · `GET /api/v1/public/pages/{slug}/receipts/{receipt}`, `GET /api/v1/public/pages/{slug}/tickets/{token}`, `POST /api/v1/assets/{id}/submissions/{sub_id}/ticket/revoke` |
| `internal/platform/http/submission_handler_public.go` | Primary 413-465 | HTTP handling · `SubmissionHandler.HandlePublicReceiptVerification`, `SubmissionHandler.HandlePublicTicketVerification` |
| `internal/platform/http/submission_handler_review.go` | Primary 345-590 | HTTP handling · `SubmissionHandler.HandleCheckInSubmission`, `SubmissionHandler.allowCheckInRate`, `SubmissionHandler.authorizeCheckIn` |
| `internal/platform/http/submission_handler_test.go` | Primary 409-618 | Go checks · `TestSubmissionHandler_CheckInFlow`, `TestSubmissionHandler_DistributedRateLimiterContract` |
| `internal/responsequery/checkin.go` | Primary 1-28 | Domain rules · `Service.AllowCheckin` |
| `internal/responsequery/receipt_search_test.go` | Primary 1-54 | Go checks · `TestReceiptSearchNarrowsCandidatesBeforeApplyingBudget` |
| `internal/submission/checkin_optional_approval_test.go` | Primary 1-45 | Go checks · `TestPostgresCheckInUsesPublishedApprovalPolicy` |
| `internal/submission/model.go` | Primary 38-53, 254-281 · Context (submission-intake) 1-37, 68-135, 246-253, 282-285 | Domain rules · `HashTicketToken`, `ReceiptCardDTO`, `PublicReceiptVerificationDTO` |
| `internal/submission/pin.go` | Primary 1-141 | Domain rules · `uniqueKeyCandidate`, `responsePINVerifier`, `ResponsePINKeyID` |
| `internal/submission/service.go` | Primary 147-162, 515-599, 948-952, 966-975, 1242-1264 · Context (submission-intake) 1-146, 173-487, 1207-1237, 1418-1419 | Domain rules · `GenerateTicketToken`, `GenerateReceiptNumber`, `Service.buildReceipt` |
| `internal/submission/store_tickets.go` | Primary 1-346 | Persistence · `MemoryStore.GetByReceiptNumber`, `MemoryStore.CheckInSubmission`, `MemoryStore.GetByTicketToken` |
| `internal/submission/submission_test.go` | Primary 433-494, 1931-1962 | Go checks · `TestMemoryStore_ConcurrentCheckIn`, `TestMemoryStore_TicketTokenIsScopedToEvent`, `TestBuildReceiptSkipsPinAndSensitiveFields` |
| `migrations/000001_initial_schema.up.sql` | Primary 313-325 | Schema change · `checkin_rate_limits` |
| `web/src/components/server-checkin.tsx` | Primary 1-26 | User actions · `ServerCheckIn`, `state`, `stop` |
| `web/src/lib/go-api.ts` | Primary 727-737, 782-803, 944-951, 959-974 | Client API · `PublicReceipt`, `PublicReceiptVerification`, `verifyGoPublicReceipt` |
| `web/src/lib/scanner-audio.ts` | Primary 1-21 | Client rules · `unlockScannerAudio`, `scannerFeedback`, `context` |
| `web/src/views/check-in.tsx` | Primary 1-205 | Screen · `ScanResult`, `BarcodeDetectorCtor`, `CheckIn` |
| `web/src/views/form-preview.tsx` | Primary 1136-1192 | Screen · `VerifyReceipt`, `record`, `asset` |

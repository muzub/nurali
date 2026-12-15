# Public form intake and idempotent receipts

Submissions & reviews · stage 5 · 25 files · 2960 LOC (2820 primary) · 1 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-fields-and-drafts](submission-fields-and-drafts.md), [submission-attachments](submission-attachments.md)

## Behavior and critical flows [LOCK]


### Submit controls and transport

- Public respondent -> challenge if enabled -> submit visible answers from visited sections with expected_version and optional turnstile_token. Fingerprint in tab = hex SHA256 of JSON `{version:revision,answers:sortedByKey}`. Reuse attempt UUID for identical fingerprint from memory or session, else generate UUID. Send in Idempotency-Key. After attempt clear challenge, refresh captcha, release submitting guard. Success clears attempt and draft. `web/src/views/form-preview.tsx -> lookupField` `web/src/lib/go-api.ts -> submitGoPublicPage` `api/openapi.yaml -> SubmitRequest`
- 201 SubmitResponse for new AND replay. Client requires success, consumes receipt `{submission_id:UUID,receipt_number:string,submitted_at:timestamp,status:string,status_label:string,status_category:string,ticket_token?:string,tracking_token?:string}`. Lowercase status, missing label -> Status unavailable. Success panel reflects result mode and receipt setting. `internal/platform/http/submission_handler_public.go -> HandlePublicSubmit` `internal/submission/model.go -> SubmitResponse` `web/src/views/form-preview.tsx -> SubmissionSuccess` `web/src/views/form-preview.tsx -> lookupField`

### Admission order

- If configured limit submit:IP to 20/minute. Exceeded -> 429 RATE_LIMITED, limiter fault -> 503 SERVICE_UNAVAILABLE. Empty slug 400 INVALID_SLUG. Missing page or asset 404 PAGE_NOT_FOUND. Non-page 400 INVALID_ASSET_TYPE. Malformed JSON 400 INVALID_BODY. When sign-in required, disabled workspace gate 503 UI_SIGN_IN_UNAVAILABLE, absent visitor 401 UI_SIGN_IN_REQUIRED, else derive visitor hash from session. `internal/platform/http/submission_handler_public.go -> allowPublicSubmitRate` `internal/platform/http/submission_handler_public.go -> preparePublicSubmission`
- Staff bypass preliminary lookup protection ONLY with authenticated same workspace AND PermSensitive AND project access. For each master lookup supplied non-null require string (422 VALIDATION_FAILED), skip blanks. Sensitive exposure AND NOT manual AND no valid grant -> 403 LOOKUP_AUTH_REQUIRED. `internal/platform/http/submission_handler_public.go -> validatePublicLookupAnswers` `internal/platform/http/submission_handler_public.go -> staffCanSeeLookup`
- Trim Idempotency-Key -> find by asset and key unless empty. Server fingerprint = hex SHA256(JSON `{Answers:rawAnswers,Version:expectedVersion}`). Compare stored nonempty tracking subject and fingerprint. Mismatch -> 409 IDEMPOTENCY_CONFLICT. Other read failure -> 503 SUBMISSION_UNAVAILABLE. Hit -> rebuild receipt, no new submission. `internal/platform/http/submission_handler_public.go -> HandlePublicSubmit` `internal/submission/service.go -> submissionFingerprint` `internal/submission/service.go -> ReplaySubmission` `internal/submission/store_submissions.go -> GetByIdempotencyKey`
- [INTENTIONAL_RULE] ONLY on miss verify enabled Turnstile using token and client IP (missing provider 503 TURNSTILE_UNAVAILABLE, verification error or false 403 CAPTCHA_FAILED). Service retries replay before checking nonzero expected_version against page version. `internal/platform/http/submission_handler_public.go -> verifyPublicTurnstile` `internal/platform/http/submission_handler_public.go -> HandlePublicSubmit` `internal/submission/service.go -> SubmitForm`

### Normalize and commit

- Validate collection, schedule, active questions and pinned lookups under published page. IF unique key enabled AND candidate answer nonblank THEN compare per asset by trimmed case-folded text or protected PIN verifier. Store normalized unique value. Replace every PIN with verifier and mark protected. `internal/submission/service.go -> SubmitForm` `internal/submission/store_submissions.go -> CheckUniqueKey`
- Initialize UUID, receipt, UTC timestamps, submitted event, client IP and agent, workspace, project and published version. Default status pending overridden by configured nonempty default. Collection-only UNLESS internal approval. Generate replayable ticket token when enabled. Approval with signing configuration binds tracking token hash and visitor. SLA starts normal, compute when enabled with positive hours. `internal/submission/service.go -> SubmitForm`
- Validate files before claiming. Reject reuse across fields, wrong asset, ticket message, wrong nonempty field binding, photo outside JPEG and PNG, signed visitor mismatch, or already linked or deleted. For linked or deleted allow successful replay first. `internal/submission/service.go -> SubmitForm`
- SQL transaction -> share-lock active asset, recheck Published state, current version, published collection and schedule, required department_admin grant using department answer, current approval default. Round robin with candidates -> serialize by asset advisory lock -> count workspace asset submissions -> assign. Insert response -> claim all IDs where same asset AND unlinked AND not deleted, require affected count = requested count -> enqueue outbox -> commit together. `internal/submission/store_submissions.go -> CreateSubmissionWithFiles`
- Receipt collision ONLY -> regenerate receipt and timeline detail, prepare notifications again, at most 3 total attempts. Duplicate request key during write -> reload, check fingerprint and visitor again, return receipt for matching request. `internal/submission/service.go -> SubmitForm` `internal/submission/audit_integrity_test.go -> TestSubmissionRetriesReceiptAndStoresProtectedPIN`
- Service errors after member error handling -> version or key conflict 409 SUBMISSION_CONFLICT, lookup outage 503 LOOKUP_UNAVAILABLE, collection disabled 403 FORM_CLOSED, outside schedule 403 SCHEDULE_CLOSED, duplicate field 409 UNIQUE_KEY_DUPLICATE, missing required or invalid field 422 VALIDATION_FAILED, other 500 SUBMISSION_FAILED. `internal/platform/http/submission_handler_public.go -> respondSubmitFormError`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `POST /api/v1/public/pages/{slug}/submit` | route policy | Header Idempotency-Key | 201 replay, 201 resp | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/submit` `internal/platform/http/submission_handler_public.go -> HandlePublicSubmit` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePublicSubmit | 409 `IDEMPOTENCY_CONFLICT` — idempotency conflict<br>503 `SUBMISSION_UNAVAILABLE` — Submission service temporarily unavailable | `internal/platform/http/submission_handler_public.go -> HandlePublicSubmit` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `SubmissionAnswer` `{field_id:string, type:string, label:string, value:any, pin_protected?:boolean, lookup_verified?:boolean}` `internal/submission/model.go -> SubmissionAnswer`
- `Submission` `{review_revision:int64, review_data_revision:int64, review_stage:string, review_checks:ReviewCheck[], review_reason?:string, id:UUID, asset_id:UUID, workspace_id:UUID, project_id:UUID, version:int, status:string, receipt_number:string, idempotency_key?:string, unique_key_value?:string or null, answers:map[string]SubmissionAnswer, client_ip?:string, user_agent?:string, created_at:timestamp, updated_at:timestamp, checked_in_at?:timestamp or null, ticket_revoked_at?:timestamp or null, assigned_officer_id?:string, assigned_officer_name?:string, assigned_officer_email?:string, assigned_at?:timestamp or null, sla_status?:string, is_sample:boolean, timeline?:TimelineEvent[], anonymized_at?:timestamp or null}` `internal/submission/model.go -> Submission`
- `SubmitRequest` `{expected_version?:int, answers:map[string]any, turnstile_token?:string}` `internal/submission/model.go -> SubmitRequest`
- `SubmitResponse` `{success:boolean, receipt:ReceiptCardDTO}` `internal/submission/model.go -> SubmitResponse`

## Owner decisions

- [LEGACY_QUIRK] Enabled uniqueness without an explicit field can infer a legacy identifier. Ambiguous fields allow repeated values. `internal/submission/service.go -> SubmitForm` `internal/submission/submission_test.go -> TestSubmitForm_LegacyPublishedUniqueKey_AmbiguousFields`

## Acceptance scenarios

- [LOCK] [SUBMISSION-INTAKE-001](../fixtures/submission-intake.json) · Retry before challenge · `internal/platform/http/submission_handler_public.go -> HandlePublicSubmit`
  - Given `{"matchingReplay":true,"turnstileEnabled":true,"published":true}`
  - When `{"idempotencyKey":"A"}`
  - Then `201` · result `{"success":true,"newRows":0}` · effects `[]`
- [LOCK] [SUBMISSION-INTAKE-002](../fixtures/submission-intake.json) · Reuse with changed version · `internal/platform/http/submission_handler_public.go -> HandlePublicSubmit`
  - Given `{"storedVersion":2,"storedKey":"A","fingerprintPresent":true}`
  - When `{"expected_version":3,"idempotencyKey":"A"}`
  - Then `409` · result `{"code":"IDEMPOTENCY_CONFLICT"}` · effects `[]`
- [LOCK] [SUBMISSION-INTAKE-003](../fixtures/submission-intake.json) · Rate exceeded · `internal/platform/http/submission_handler_public.go -> allowPublicSubmitRate`
  - Given `{"limiter":true,"inCurrentMinute":20}`
  - When `{"request":21}`
  - Then `429` · result `{"code":"RATE_LIMITED"}` · effects `[]`
- [LOCK] [SUBMISSION-INTAKE-004](../fixtures/submission-intake.json) · Required visitor absent · `internal/platform/http/submission_handler_public.go -> preparePublicSubmission`
  - Given `{"published":true,"requireUiSignIn":true,"gateEnabled":true}`
  - When `{"visitor":false}`
  - Then `401` · result `{"code":"UI_SIGN_IN_REQUIRED"}` · effects `[]`
- [LOCK] [SUBMISSION-INTAKE-005](../fixtures/submission-intake.json) · Failed challenge · `internal/platform/http/submission_handler_public.go -> verifyPublicTurnstile`
  - Given `{"turnstileEnabled":true,"verifier":true}`
  - When `{"verified":false}`
  - Then `403` · result `{"code":"CAPTCHA_FAILED"}` · effects `[]`
- [LOCK] [SUBMISSION-INTAKE-006](../fixtures/submission-intake.json) · Write rejected after republish · `internal/platform/http/submission_handler_public.go -> respondSubmitFormError`
  - Given `{"version":4}`
  - When `{"expected_version":3}`
  - Then `409` · result `{"code":"SUBMISSION_CONFLICT"}` · effects `[]`
- [LOCK] [SUBMISSION-INTAKE-007](../fixtures/submission-intake.json) · Missing required answer · `internal/platform/http/submission_handler_public.go -> respondSubmitFormError`
  - Given `{"activeRequired":["A"]}`
  - When `{"answers":{}}`
  - Then `422` · result `{"code":"VALIDATION_FAILED"}` · effects `[]`
- [LOCK] [SUBMISSION-INTAKE-008](../fixtures/submission-intake.json) · Retried receipt collision · `internal/submission/service.go -> SubmitForm`
  - Given `{"valid":true,"collisions":2}`
  - When `{"write":true}`
  - Then `created` · result `{"attempts":3,"newRows":1}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1723-1756, 4518-4544 | API schema · `/api/v1/public/pages/{slug}/submit`, `SubmitRequest`, `SubmitResponse` |
| `internal/platform/db/respondent_integration_test.go` | Primary 1-106 | Go checks · `TestPostgresRespondentCredentialsAndPinnedIntake` |
| `internal/platform/http/server.go` | Primary 330-333 | HTTP handling · `POST /api/v1/public/pages/{slug}/submit` |
| `internal/platform/http/submission_handler.go` | Primary 1-135 | HTTP handling · `SubmissionHandler`, `SubmissionHandler.SetPublicGoogleGate`, `SubmissionHandler.SetLookupVerifier` |
| `internal/platform/http/submission_handler_public.go` | Primary 1-212 | HTTP handling · `SubmissionHandler.HandlePublicSubmit`, `SubmissionHandler.allowPublicSubmitRate`, `SubmissionHandler.preparePublicSubmission` |
| `internal/platform/http/submission_handler_security_test.go` | Primary 1-25 | Go checks · `TestSubmissionHandler_PublicUploadRejectsOversizedMultipartBody` |
| `internal/platform/http/submission_handler_test.go` | Primary 1-249 | Go checks · `TestSubmissionHandler_PublicSubmitAndReviewFlow`, `stubCheckinRateLimiter`, `stubCheckinRateLimiter.Allow` |
| `internal/platform/http/submission_numbers_test.go` | Primary 1-21 | Go checks · `TestAuditPublicNumbersRetainExactDigits` |
| `internal/submission/audit_integrity_test.go` | Primary 1-95 | Go checks · `TestSubmissionRetriesReceiptAndStoresProtectedPIN`, `TestLegacyPINBackfillPreservesUniqueMatching`, `receiptCollisionStore` |
| `internal/submission/model.go` | Primary 1-37, 68-135, 246-253, 282-285 | Domain rules · `SubmissionAnswer`, `Submission`, `SubmitRequest` |
| `internal/submission/remediation_integration_test.go` | Primary 1-47 | Go checks · `TestReview2110TicketReplaySurvivesSQLServiceRestart` |
| `internal/submission/remediation_test.go` | Primary 1-25 | Go checks · `TestReview2110DisabledBranchingKeepsRequiredAnswers` |
| `internal/submission/service.go` | Primary 1-146, 173-487, 1207-1237, 1418-1419 | Domain rules · `Service`, `Service.SetUploadScanner`, `Service.saveScannedUpload` |
| `internal/submission/store.go` | Primary 1-162 | Persistence · `Store`, `MemoryStore`, `NewMemoryStore` |
| `internal/submission/store_submissions.go` | Primary 28-104, 323-356, 492-685, 967-1001 | Persistence · `MemoryStore.CreateSubmissionWithFiles`, `MemoryStore.CreateSubmission`, `MemoryStore.GetByIdempotencyKey` |
| `internal/submission/submission_test.go` | Primary 171-267, 1353-1500, 1763-1832 | Go checks · `TestService_SubmitIdempotencyAndUniqueKey`, `TestSubmitForm_LegacyPublishedUniqueKeyWithoutFieldIDAllowed`, `TestSubmitForm_LegacyPublishedUniqueKey_IdentifierInference` |
| `migrations/000001_initial_schema.up.sql` | Primary 993-1030 | Schema change · `submissions` |
| `web/src/components/turnstile-challenge.tsx` | Primary 1-43 | User actions · `Turnstile`, `TurnstileChallenge`, `scriptPromise` |
| `web/src/lib/go-api.ts` | Primary 842-851 | Client API · `submitGoPublicPage` |
| `web/src/lib/store.ts` | Primary 411-424 | Client rules · `state` |
| `web/src/views/form-preview.tsx` | Primary 610-687, 1009-1135 | User actions · `submit`, `live`, `allowedSections` |
| `web/tests/backend/respondent-regressions.spec.ts` | Primary 1-39, 73-90, 107-111, 118-125, 138-146 | Browser scenarios · `RSP-01 anonymous visitor submits without editor state`, `RSP-05 retry after a lost response returns the same receipt`, `RSP-06 stale open form is rejected with answers retained` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 104-112 | Browser scenarios · `published page submits to the backend and shows a receipt` |
| `web/tests/respondent-timestamps.test.ts` | Primary 1-14 | Client checks · respondent timestamps test |
| `internal/platform/http/draft_token.go` | Context (submission-fields-and-drafts) 1-140 | HTTP handling · `ResumeDraftPayload`, `GenerateResumeDraftToken`, `ParseAndVerifyResumeDraftToken` |

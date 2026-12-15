# Respondent answers, branching and resumable drafts

Submissions & reviews · stage 5 · 24 files · 2863 LOC (2531 primary) · 2 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-access](page-access.md), [master-data-lookups](master-data-lookups.md)

## Behavior and critical flows [LOCK]


### Respondent controls

- Respondent opens a published page -> initialize defaults (date label containing today -> today's date) -> query prefill by first matching field ID, lowercase alphanumeric label, id for lookup or employee/student ID, dept for department/division. Checkboxes use all occurrences. Lock configured prefills. Browser restore precedence defaults < normalized draft < prefill. `web/src/lib/form-values.ts -> initialFormValues` `web/src/lib/form-values.ts -> restoreFormValues`
- Next validates and blocks duplicate ID. Back pops visited steps. Disable edits while submitting or locked. Submit ONLY visible fields of history plus current step. Success clears draft and attempt. Restore resets errors, step and history. `web/src/views/form-preview.tsx -> RespondentForm`
- Tab autosave ONLY outside preview AND enabled AND (anonymous page OR visitor context present), after restoration, before submission. Session key `draft-v2:tautan-respondent-{assetID}:{visitorContext|tab}`, attempt suffix `-attempt`. Envelope `{version:1,savedAt:epochMs,answers:object}`. Drop if older than 604800000 ms. Ignore malformed storage. Exclude sensitive, lookup-derived, pin, lookup, file. `web/src/views/form-preview.tsx -> RespondentForm` `web/src/views/form-preview.tsx -> loadStoredRespondentDraft` `web/src/views/form-preview.tsx -> browserDraftFields` `web/src/views/form-preview.tsx -> saveStoredRespondentDraft`
- Normalize ONLY own configured question keys, excluding __proto__, constructor, prototype. Strings <=20000 characters. Checkbox/file arrays <=200 such strings, scalar -> singleton or [] if empty. `web/src/lib/form-values.ts -> normalizeDraft`

### Authoritative answer algorithm

- IF NOT collecting -> ErrFormClosed. Start inclusive, end exclusive. Invalid or future start -> ErrFormScheduleNotStarted. Invalid end, elapsed end or reversed interval -> ErrFormScheduleEnded. `internal/submission/validator.go -> ValidateSubmission`
- Split on breaks, section IDs first then break IDs. For each visited section in order evaluate conditions using prior visible answers ONLY. Compare case-folded trimmed scalar or comma-space joined array, nil -> empty. Support equals, not_equals, contains, is_empty, is_not_empty. No source -> visible, unknown operator -> hidden. Normalize choice or dropdown ID or label to label. First matched branching option with route overrides section default. submit -> stop, empty or next -> advance, explicit -> jump ONLY forward else stop. Finally delete fields between active branch and matching later target. `internal/submission/respondent_validation.go -> ActiveFields` `internal/submission/respondent_validation.go -> fieldVisible` `internal/submission/respondent_validation.go -> answerText`
- Copy values -> compute active set -> resolve active nonblank master keys in workspace with pinned version (<=0 -> 1), key column and answer. Missing validator fails UNLESS manual allowed. Lookup error -> ErrLookupUnavailable. Locked autofill overwrites mapped targets from found row -> recompute active set. Reject unresolved nonmanual master answer. Record field ID, type, label, normalized value and lookup verification. `internal/submission/validator.go -> ValidateSubmission`
- Ignore inactive, heading, markdown and break. Required missing, nil, blank, `[]`, `{}`, `map[]` or missing file_id in object -> ErrRequiredFieldMissing. Skip empty optional. Violation of shape, missing dependency or format -> ErrInvalidField. Single answers accept primitive values. `internal/submission/validator.go -> ValidateSubmission`
- Time HH:MM exactly 5 characters. Lowercase email matching `^[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}$`. Phone `^\+?\d{7,15}$`. Finite unsigned number `^(?:\d+(?:\.\d{0,2})?|\.\d{1,2})$` stored as text. Year 1900..2199. Rating integer 1..5. Date YYYY-MM-DD. Datetime local T HH:MM with optional seconds or RFC3339. PIN >=4 Unicode code points. Terms accept true/1/yes/on ignoring case, optional also false/0. `internal/submission/validator.go -> ValidateSubmission`
- Checkbox list and single choice or dropdown -> validate each ID or label case-insensitively against options and parent selection. Store label or custom Other text. AllowOther fallback accepts nonblank text except bare `Lainnya:`. File string, file_id object or list -> <=5 distinct parseable 36-character UUIDs, >=1 when required, image <=1. `internal/submission/respondent_validation.go -> choiceValue` `internal/submission/respondent_validation.go -> FileAnswerIDs` `internal/submission/validator.go -> ValidateSubmission`

### Save and resume

- Save dialog -> optional email and answers -> SaveDraftRequest -> 200 SaveDraftResponse -> copy link. Public save limiter if configured uses draft:IP 15/min, denial 429 RATE_LIMITED, backend fault 503 RATE_LIMITER_UNAVAILABLE. Require current published page. Both operations require visitor if RequireUISignIn, else 401 UI_SIGN_IN_REQUIRED. `web/src/views/form-preview.tsx -> RespondentForm` `internal/platform/http/submission_handler_public.go -> HandleSaveDraft` `internal/platform/http/submission_handler_public.go -> allowDraftRate` `internal/platform/http/submission_handler_public.go -> publicVisitorHash` `internal/platform/http/submission_handler_public.go -> HandleResumeDraft`
- [INTENTIONAL_RULE] Server filters both ways by current field IDs excluding PIN, sensitive, lookup-derived and content blocks. Seal trimmed slug, email, optional visitor hash, answers and Unix seconds with AES-GCM, fresh nonce prepended, raw URL base64. TTL 7 days. Resume URL p/{slug}?resume={token}, fallback /#/p/{slug}?resume={token}. `internal/platform/http/submission_handler_public.go -> draftAnswers` `internal/platform/http/draft_token.go -> GenerateResumeDraftToken` `internal/platform/http/submission_handler_public.go -> draftResumeURL`
- Read resume from hash query or search -> GET token -> verify and decrypt -> compare slug case-insensitively -> expire IF nowUnix > expires_at -> enforce current visitor hash present AND equal on sign-in page. 200 ResumeDraftResponse saved_at = original creation UTC. Nonempty answers overwrite existing entries. Show restored notice or error toast. `internal/platform/http/draft_token.go -> ParseAndVerifyResumeDraftToken` `internal/platform/http/submission_handler_public.go -> HandleResumeDraft` `web/src/views/form-preview.tsx -> RespondentForm`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `POST /api/v1/public/pages/{slug}/save-draft` | route policy | SaveDraftRequest | — | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/save-draft` `internal/platform/http/submission_handler_public.go -> HandleSaveDraft` |
| [LOCK] `GET /api/v1/public/pages/{slug}/resume-draft` | route policy | ?token | — | `internal/platform/http/server.go -> GET /api/v1/public/pages/{slug}/resume-draft` `internal/platform/http/submission_handler_public.go -> HandleResumeDraft` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleSaveDraft | 400 `INVALID_SLUG` — Page slug is required<br>404 `PAGE_NOT_FOUND` — Published page not found<br>400 `INVALID_BODY` — Invalid JSON body<br>500 `DRAFT_SAVE_FAILED` — Failed to generate draft resume token | `internal/platform/http/submission_handler_public.go -> HandleSaveDraft` |
| HandleResumeDraft | 400 `INVALID_SLUG` — Page slug is required<br>404 `PAGE_NOT_FOUND` — Published page not found<br>400 `MISSING_TOKEN` — Draft resume token is required<br>410 `DRAFT_EXPIRED` — Draft resume token has expired (7 days TTL)<br>400 `SLUG_MISMATCH` — Draft token belongs to a different form page<br>400 `INVALID_TOKEN` — Draft token is invalid or corrupted<br>401 `UI_SIGN_IN_REQUIRED` — Sign in with your Google account to continue.<br>403 `DRAFT_FORBIDDEN` — Draft belongs to a different Universitas Indonesia account | `internal/platform/http/submission_handler_public.go -> HandleResumeDraft` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `ResumeDraftPayload` `{slug:string, email?:string, visitor_subject_hash?:string, answers:map[string]any, created_at:int64, expires_at:int64}` `internal/platform/http/draft_token.go -> ResumeDraftPayload`
- `SaveDraftRequest` `{email?:string, answers:map[string]any}` `internal/platform/http/submission_handler_public.go -> SaveDraftRequest`
- `SaveDraftResponse` `{success:boolean, resume_token:string, resume_url:string, expires_at:timestamp}` `internal/platform/http/submission_handler_public.go -> SaveDraftResponse`
- `ResumeDraftResponse` `{success:boolean, slug:string, email?:string, answers:map[string]any, saved_at:timestamp}` `internal/platform/http/submission_handler_public.go -> ResumeDraftResponse`

## Owner decisions

- [LEGACY_QUIRK] Save toast implies email delivery when an address was entered. Mail is skipped without an @ or mailer and delivery errors are ignored. `web/src/views/form-preview.tsx -> RespondentForm` `internal/platform/http/submission_handler_public.go -> queueDraftResumeEmail`
- [LEGACY_QUIRK] Link restoration merges over existing answers, unlike browser restore with prefill precedence. `web/src/views/form-preview.tsx -> RespondentForm` `web/src/lib/form-values.ts -> restoreFormValues`

## Acceptance scenarios

- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-001](../fixtures/submission-fields-and-drafts.json) · Expiry second still valid · `internal/platform/http/draft_token.go -> ParseAndVerifyResumeDraftToken`
  - Given `{"payloadSlug":"P","expires_at":100,"authentic":true}`
  - When `{"expectedSlug":"p","nowUnix":100}`
  - Then `valid` · result `{"accepted":true}` · effects `[]`
- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-002](../fixtures/submission-fields-and-drafts.json) · Expired link · `internal/platform/http/submission_handler_public.go -> HandleResumeDraft`
  - Given `{"expires_at":100,"authentic":true,"slug":"p"}`
  - When `{"slug":"p","nowUnix":101}`
  - Then `410` · result `{"code":"DRAFT_EXPIRED"}` · effects `[]`
- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-003](../fixtures/submission-fields-and-drafts.json) · Visitor mismatch · `internal/platform/http/submission_handler_public.go -> HandleResumeDraft`
  - Given `{"requireUiSignIn":true,"visitor":"A","validToken":true}`
  - When `{"tokenVisitor":"B"}`
  - Then `403` · result `{"code":"DRAFT_FORBIDDEN"}` · effects `[]`
- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-004](../fixtures/submission-fields-and-drafts.json) · No token · `internal/platform/http/submission_handler_public.go -> HandleResumeDraft`
  - Given `{"published":true}`
  - When `{"token":""}`
  - Then `400` · result `{"code":"MISSING_TOKEN"}` · effects `[]`
- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-005](../fixtures/submission-fields-and-drafts.json) · Different form · `internal/platform/http/submission_handler_public.go -> HandleResumeDraft`
  - Given `{"published":true,"tokenSlug":"p","authentic":true}`
  - When `{"slug":"q"}`
  - Then `400` · result `{"code":"SLUG_MISMATCH"}` · effects `[]`
- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-006](../fixtures/submission-fields-and-drafts.json) · Rating overflow · `internal/submission/validator.go -> ValidateSubmission`
  - Given `{"type":"rating","active":true,"collect":true}`
  - When `{"value":6}`
  - Then `ErrInvalidField` · result `{"accepted":false}` · effects `[]`
- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-007](../fixtures/submission-fields-and-drafts.json) · Rating upper bound · `internal/submission/validator.go -> ValidateSubmission`
  - Given `{"type":"rating","active":true,"collect":true}`
  - When `{"value":"5"}`
  - Then `valid` · result `{"value":5}` · effects `[]`
- [LOCK] [SUBMISSION-FIELDS-AND-DRAFTS-008](../fixtures/submission-fields-and-drafts.json) · Backward branch stops · `internal/submission/respondent_validation.go -> ActiveFields`
  - Given `{"sections":["first","b","c"],"routeB":"first"}`
  - When `{"values":{}}`
  - Then `stop` · result `{"visited":["first","b"]}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/draft_handler_test.go` | Primary 1-139 | Go checks · `TestSubmissionHandler_SaveAndResumeDraftFlow` |
| `internal/platform/http/draft_token.go` | Primary 1-140 | HTTP handling · `ResumeDraftPayload`, `GenerateResumeDraftToken`, `ParseAndVerifyResumeDraftToken` |
| `internal/platform/http/draft_token_test.go` | Primary 1-67 | Go checks · `TestDraftToken_Lifecycle` |
| `internal/platform/http/server.go` | Primary 334-335 | HTTP handling · `POST /api/v1/public/pages/{slug}/save-draft`, `GET /api/v1/public/pages/{slug}/resume-draft` |
| `internal/platform/http/submission_handler_public.go` | Primary 213-412 | HTTP handling · `SaveDraftRequest`, `SaveDraftResponse`, `ResumeDraftResponse` |
| `internal/submission/respondent_regression_test.go` | Primary 1-123 | Go checks · `TestRespondentAuthoritativeTypes`, `TestRespondentHiddenAndSectionRoutes`, `TestRespondentLockedLookupAndFailure` |
| `internal/submission/respondent_validation.go` | Primary 1-200 | Domain rules · `FileAnswerIDs`, `answerText`, `fieldVisible` |
| `internal/submission/source_forms_test.go` | Primary 1-61 | Go checks · `TestSourceFormTimeAndPhotoAnswerPolicy`, `TestPhotoSubmissionRejectsLegacyDocumentUpload` |
| `internal/submission/submission_test.go` | Primary 44-170 | Go checks · `TestValidateSubmission_Basic`, `TestValidateSubmission_ClosedAndSchedule`, `TestValidateSubmission_BranchingSkipping` |
| `internal/submission/validator.go` | Primary 1-291 | Domain rules · `MasterLookupValidator`, `ValidateSubmission` |
| `web/src/lib/draft-api.ts` | Primary 1-42 | Client API · `SaveDraftPayload`, `SaveDraftResponse`, `ResumeDraftResponse` |
| `web/src/lib/draft-keys.ts` | Primary 1-9 | Client rules · `draftAssetId`, `prefix` |
| `web/src/lib/form-values.ts` | Primary 1-102 | Client rules · `InitialFormValues`, `normalizeDraft`, `initialFormValues` |
| `web/src/lib/forms.ts` | Primary 1-36 | Client rules · `FormSection`, `formSections`, `isQuestion` |
| `web/src/lib/i18n-form-id.ts` | Primary 1-104 | Client rules · `strings` |
| `web/src/lib/i18n-form.ts` | Primary 1-40 | Client rules · `FormLang`, `useFormT`, `formatT` |
| `web/src/views/form-preview.tsx` | Primary 366-524, 544-609, 688-1008 · Context (submission-intake) 610-687, 1009-1135 | User actions · `StoredDraftEnvelope`, `DRAFT_MAX_AGE_MS`, `browserDraftFields` |
| `web/tests/backend/acceptance-fields.spec.ts` | Primary 1-27 | Browser scenarios · `all 18 fields render, save and resume anonymously, then submit a wizard`, `fields` |
| `web/tests/backend/respondent-regressions.spec.ts` | Primary 60-72, 126-137 | Browser scenarios · `RSP-03 hidden required field is omitted by UI and server`, `RSP-04 Other custom text is accepted consistently`, `RSP-03 wizard only records visited forward sections` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 1-49 | Browser scenarios · `Penyempurnaan audit UI November`, `#019 language changes preserve preview validation and answers`, `conference` |
| `web/tests/conditional-logic.test.ts` | Primary 1-94 | Client checks · `Conditional Form Logic (U-07)`, `COND-01: should be visible when field has no condition`, `COND-02: should evaluate equals operator correctly` |
| `web/tests/draft-resume.test.ts` | Primary 1-107 | Client checks · `Save & Resume Later via Magic Link (U-08)`, `DRAFT-01: saveGoPublicDraft should send POST request and return resume token & URL`, `DRAFT-02: resumeGoPublicDraft should send GET request with token and return saved answers` |
| `internal/submission/model.go` | Context (submission-intake) 1-37, 68-135, 246-253, 282-285 | Domain rules · `SubmissionAnswer`, `Submission`, `SubmitRequest` |
| `web/src/lib/go-api.ts` | Context (submission-intake) 842-851 | Client API · `submitGoPublicPage` |

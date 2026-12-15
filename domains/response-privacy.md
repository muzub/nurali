# Response privacy, summary visibility and anonymization

Submissions & reviews · stage 5 · 18 files · 2017 LOC (681 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-details](response-details.md)

## Behavior and critical flows [LOCK]

- Operator requires authenticated responses AND approve with project access. Validate both UUIDs, load workspace asset, reject unavailable asset (404 NOT_FOUND) OR denied project (403 FORBIDDEN). Missing scoped response -> 404 SUBMISSION_NOT_FOUND. `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission`
- POST optional `{reason?:string}`. Trim reason. Empty -> `Permintaan penghapusan data subjek sesuai UU PDP No. 27/2022`. Actor email fallback Admin, include role and reason in anonymization event. Success 200 `{success:true,submission:Submission,anonymized_at:timestamp}`. `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission` `internal/submission/service.go -> AnonymizeSubmission`
- Submission `{id:UUID,asset_id:UUID,workspace_id:UUID,project_id:UUID,version:int,status:string,receipt_number:string,answers:map[string]Answer,review_revision:int64,review_data_revision:int64,review_stage:string,review_checks:ReviewCheck[],review_reason?:string,idempotency_key?:string,unique_key_value?:string or null,client_ip?:string,user_agent?:string,created_at:timestamp,updated_at:timestamp,checked_in_at?:timestamp or null,ticket_revoked_at?:timestamp or null,assigned_officer_id?:string,assigned_officer_name?:string,assigned_officer_email?:string,assigned_at?:timestamp or null,sla_status?:string,is_sample:boolean,timeline?:TimelineEvent[],anonymized_at?:timestamp or null}`. Answer `{field_id:string,type:string,label:string,value:any,pin_protected?:boolean,lookup_verified?:boolean}`. ReviewCheck `{criterion_id:string,result:string,evidence:string[],note:string,checked_by?:string,checked_at?:timestamp,evidence_revision?:int64,invalidated?:boolean}`. TimelineEvent `{id:string,action:string,actor:string,actor_role?:string,detail:string,timestamp:timestamp,metadata?:map[string]any}`. `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission` `internal/submission/store_submissions.go -> AnonymizeSubmission` `internal/submission/model.go -> TimelineEvent`

### Permanent operation

- Within transaction lock workspace response and check asset. For every answer preserve metadata, replace file value with `{file_id:"",file_name:"[DELETED_FILE]"}`, all others with `[ANONYMIZED]`. Clear network identity, ticket and tracking hashes, unique key. Set updated_at=anonymized_at=UTC now. Mask clarification_replied actors, append reasoned event. `internal/submission/store_submissions.go -> AnonymizeSubmission`
- Revoke clarification grants, randomize token hashes, mask recipient name, phone, officer message and reply text, empty reply file IDs. Queue storage cleanup for direct AND clarification uploads before deleting their rows. Delete applicant notes OR authorless notes OR notes prefixed `[Balasan Klarifikasi Responden]`. Keep other internal notes. Delete discussion messages, revoke links, clear sessions. `internal/submission/store_submissions.go -> AnonymizeSubmission`
- IF transactional failure THEN rollback, 500 ANONYMIZE_FAILED except missing response. After commit attempt physical deletion for returned file IDs AND discussion purge when configured. `internal/submission/store_submissions.go -> AnonymizeSubmission` `internal/submission/service.go -> AnonymizeSubmission` `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission`
- Summary editor -> automatic clears setting and shows first five fields and files. All -> show every permitted answer. Selected -> `{mode:"selected",fieldIds:string[]}` ordered checkboxes excluding heading, markdown, break and PIN. Disable new choices at 200, allow removing choices. Empty selection still allows opening all permitted answers. Sensitive permission remains mandatory. Changes apply to responses from newly published version. `web/src/components/response-summary-settings.tsx -> ResponseSummarySettings`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/anonymize` | session + PermResponses AND PermApprove | AnonymizeRequest | 200 {success, submission, anonymized_at} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/anonymize` `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleAnonymizeSubmission | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_ID` — Invalid submission UUID<br>404 `NOT_FOUND` — Asset not found<br>403 `FORBIDDEN` — You are not authorized for this asset<br>404 `SUBMISSION_NOT_FOUND` — Submission not found<br>500 `ANONYMIZE_FAILED` — Failed to anonymize submission | `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `AnonymizeRequest` `{reason:string}` `internal/platform/http/submission_handler_review.go -> AnonymizeRequest`

## Owner decisions

- [LEGACY_QUIRK] Body decode errors are ignored. A malformed request can trigger permanent anonymization with the default reason. `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission`
- [LEGACY_QUIRK] Post-commit deletion and purge errors do not change success. A successful response alone does NOT establish physical deletion. `internal/submission/service.go -> AnonymizeSubmission`

## Acceptance scenarios

- [LOCK] [RESPONSE-PRIVACY-001](../fixtures/response-privacy.json) · Outside project · `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission`
  - Given `{"canApprove":true,"projectAccess":false}`
  - When `{"anonymize":true}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [RESPONSE-PRIVACY-002](../fixtures/response-privacy.json) · Submission belongs to a different asset · `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission`
  - Given `{"asset":"A"}`
  - When `{"submissionAsset":"B"}`
  - Then `404` · result `{"code":"SUBMISSION_NOT_FOUND"}` · effects `[]`
- [LOCK] [RESPONSE-PRIVACY-003](../fixtures/response-privacy.json) · File answer replaced · `internal/submission/store_submissions.go -> AnonymizeSubmission`
  - Given `{"scoped":true}`
  - When `{"answerType":"file"}`
  - Then `commit` · result `{"file_id":"","file_name":"[DELETED_FILE]"}` · effects `[]`
- [LOCK] [RESPONSE-PRIVACY-004](../fixtures/response-privacy.json) · Retain staff notes · `internal/submission/store_submissions.go -> AnonymizeSubmission`
  - Given `{"scoped":true}`
  - When `{"audience":"internal","hasAuthor":true,"respondentPrefix":false}`
  - Then `commit` · result `{"retained":true}` · effects `[]`
- [LOCK] [RESPONSE-PRIVACY-005](../fixtures/response-privacy.json) · Delete applicant note · `internal/submission/store_submissions.go -> AnonymizeSubmission`
  - Given `{"scoped":true}`
  - When `{"audience":"applicant","hasAuthor":true}`
  - Then `commit` · result `{"retained":false}` · effects `[]`
- [LOCK] [RESPONSE-PRIVACY-006](../fixtures/response-privacy.json) · Selection cap · `web/src/components/response-summary-settings.tsx -> ResponseSummarySettings`
  - Given `{"selectedCount":200}`
  - When `{"newSelection":true}`
  - Then `disabled` · result `{"allowed":false}` · effects `[]`
- [LOCK] [RESPONSE-PRIVACY-007](../fixtures/response-privacy.json) · Storage unavailable after commit · `internal/submission/service.go -> AnonymizeSubmission`
  - Given `{"committed":true}`
  - When `{"storageDeleteFailed":true}`
  - Then `success` · result `{"rolledBack":false}` · effects `[]`
- [LOCK] [RESPONSE-PRIVACY-008](../fixtures/response-privacy.json) · Missing authenticated principal at POST /api/v1/assets/{id}/submissions/{sub_id}/anonymize · `internal/platform/http/submission_handler_review.go -> HandleAnonymizeSubmission`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/assets/{id}/submissions/{sub_id}/anonymize"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/server.go` | Primary 386 | HTTP handling · `POST /api/v1/assets/{id}/submissions/{sub_id}/anonymize` |
| `internal/platform/http/submission_handler_review.go` | Primary 591-654 | HTTP handling · `AnonymizeRequest`, `SubmissionHandler.HandleAnonymizeSubmission` |
| `internal/platform/http/submission_handler_test.go` | Primary 707-802 | Go checks · `TestSubmissionHandler_AnonymizeSubmission` |
| `internal/submission/service.go` | Primary 1166-1206 | Domain rules · `Service.AnonymizeSubmission` |
| `internal/submission/store_submissions.go` | Primary 378-461, 1002-1122 · Context (response-details) 105-228, 299-322, 686-833, 925-966 | Persistence · `MemoryStore.AnonymizeSubmission`, `SQLStore.AnonymizeSubmission`, `MemoryStore.GetSubmission` |
| `internal/submission/submission_test.go` | Primary 1003-1104 | Go checks · `TestService_AnonymizeSubmission` |
| `web/src/components/response-summary-settings.tsx` | Primary 1-14 | User actions · `ResponseSummarySettings`, `fields` |
| `web/tests/backend/response-leave-flow.spec.ts` | Primary 1-16 | Browser scenarios · `university leave request follows a clear review and decision flow`, `review` |
| `web/tests/backend/response-summary-all-fields.spec.ts` | Primary 1-27 | Browser scenarios · `summary covers all 18 field types in ${mode} mode`, `fields`, `created` |
| `web/tests/backend/response-summary-cross-workspace.spec.ts` | Primary 1-39 | Browser scenarios · `custom permissions and changing roles stay isolated across workspaces`, `create` |
| `web/tests/backend/response-summary-membership-security.spec.ts` | Primary 1-31 | Browser scenarios · `workspace membership, files, presentations and project revocation stay scoped`, `seed`, `create` |
| `web/tests/backend/response-summary-roles.spec.ts` | Primary 1-21 | Browser scenarios · `summary visibility and authoring respect built-in and custom roles`, `selected`, `detail` |
| `web/tests/backend/response-summary-settings.spec.ts` | Primary 1-24 | Browser scenarios · `selected and all summary settings follow each published custom form version`, `selected sensitive fields stay hidden for a role without sensitive access`, `setMode` |
| `internal/platform/http/response_projection.go` | Context (response-details) 1-61 | HTTP handling · `authorizedStaffNotes`, `SubmissionHandler.projectResponse` |
| `internal/responsequery/model.go` | Context (response-query) 1-297 | Domain rules · `Actor`, `Schema`, `Snapshot` |
| `internal/submission/model.go` | Context (response-details) 136-147, 164-174, 223-245 | Domain rules · `TimelineEvent`, `SubmissionNote`, `SubmissionFilter` |
| `web/src/components/page-response-insights.tsx` | Context (response-details) 183-265, 1651-1967, 2347-2491 | User actions · `ResponseCellText`, `reportingTimestamp`, `responseAnswerText` |
| `web/src/lib/go-api.ts` | Context (response-details) 96-98, 185-212, 952-958, 975-985 | Client API · `BackendSubmissionNote`, `SubmissionTimelineEvent`, `loadGoSubmissionDetails` |

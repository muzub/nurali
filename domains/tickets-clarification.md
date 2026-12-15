# Staff clarification requests and applicant guidance

Tickets & officers · stage 6 · 15 files · 2796 LOC (2634 primary) · 2 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [tickets-tracking](tickets-tracking.md)

## Behavior and critical flows [LOCK]

- [INTENTIONAL_RULE] Staff list and create require session AND responses on workspace asset. List authorizes asset access, validates submission belongs to that asset -> 200 `{clarifications:(SubmissionClarification + {files?:File[]})[]}` newest first. File `{file_id:UUID,original_filename:string,file_size:int64,mime_type:string,preview_url:string}`. Include found reply files with staff preview URLs. No token hash returned. `internal/platform/http/clarification_handler.go -> HandleListClarifications` `internal/platform/http/clarification_handler.go -> buildClarificationFileSummaries` `internal/submission/store_clarifications.go -> ListClarificationsBySubmission` `internal/submission/clarification.go -> SubmissionClarification`
- Create additionally requires transactional approval review access and current assigned reviewer in_review OR reply_received, matching expected_revision. Scope failure -> 403 FORBIDDEN. Wrong owner -> 403 REVIEW_NOT_OWNER. Stale revision OR final state -> 409 REVIEW_CONFLICT OR REVIEW_FINAL. Other review errors including REVIEW_NOT_STARTED -> 422. `internal/platform/http/clarification_handler.go -> HandleCreateClarification` `internal/responsequery/clarification.go -> RequestInformation` `web/src/lib/discussion-api.ts -> createClarification`
- Require JSON `{expected_revision:int64,officer_message:string,recipient_phone?:string,recipient_name?:string,criterion_ids?:string[],ttl_days?:int,stage_tag_id?:UUID,attachment_ids?:UUID[]}`. Trim phone, name and message. Message 1..2000 bytes, name <=200. Nonempty phone 7..32 bytes using ASCII digits, plus, space or hyphen. ttl_days=0 OR absent -> 7, otherwise 1..7. Invalid -> 422 INVALID_INFORMATION_REQUEST. `internal/responsequery/clarification.go -> InformationRequest` `internal/responsequery/clarification.go -> RequestInformation`
- Empty criterion_ids -> all review criteria. Unknown OR duplicate IDs -> 422 INVALID_REVIEW_CRITERION. Supply stage_tag_id to select a tag, absent preserves current. Apply request_information with reason=officer_message -> waiting_for_sender. Grant status pending, expiry=UTC now + ttl_days * 24h, token=hex(32 random bytes), persist hex SHA256(token). `internal/responsequery/clarification.go -> RequestInformation` `internal/submission/clarification.go -> GenerateClarificationToken` `internal/submission/clarification.go -> HashClarificationToken`
- One transaction -> grant, optional applicant-visible guidance attachments, SLA, review, audit and notification queue. Applicant email additionally requires can_notify_applicant, available email and link signing configuration. Unexpected failure -> rollback and 503 CREATE_FAILED. After commit construct public reply link -> 201 `{clarification:SubmissionClarification,token:string,link:string,review_state:ReviewState}`. IF link build fails -> 503 LINK_UNAVAILABLE despite saved request. `internal/responsequery/clarification.go -> RequestInformation` `internal/platform/http/clarification_handler.go -> HandleCreateClarification`

### Nested review fields

- ReviewState `{required_evidence:map[string]string, revision:int64, data_revision:int64, stage:string, status:string, owner_id:string, owner_name:string, owner_email?:string, checks:ReviewCheck[], criteria:ReviewCriterion[], evidence:ReviewEvidence[], blocking_requests:int, reason:string, can_take_over:boolean, can_delegate:boolean, checked_in:boolean, can_act:boolean, current_actor_id:string, notifications?:ReviewNotification[], stage_tag?:StageTag or null, can_notify_applicant:boolean, transition?:ReviewTransition or null, sla?:TicketSLA or null, identity_source:string}`. `internal/responsequery/clarification.go -> RequestInformation`
- ReviewEvidence `{criterion_ids?:string[], id:string, label:string, field_id?:string}`. `internal/responsequery/clarification.go -> RequestInformation`
- ReviewCriterion `{id:string, label:string, fieldIds?:string[], allowNotApplicable?:boolean}`. `internal/responsequery/clarification.go -> RequestInformation`
- ReviewNotification `{recipient:string, status:string, reason?:string}`. `internal/responsequery/clarification.go -> RequestInformation`
- ReviewTransition `{status:string, owner_name:string, stage_tag?:StageTag or null, notifications?:ReviewNotification[]}`. `internal/responsequery/clarification.go -> RequestInformation`
- ReviewCheck `{criterion_id:string, result:string, evidence:string[], note:string, checked_by?:string, checked_at?:timestamp, evidence_revision?:int64, invalidated?:boolean}`. `internal/responsequery/clarification.go -> RequestInformation`
- TicketSLA `{target_hours:int,elapsed_minutes:int,mode:running or paused or stopped,status:normal or warning or breached,due_at?:timestamp}`. StageTag `{id:UUID, name:string, color:string, position:int, active:boolean, require_note:boolean, pause_sla:boolean, in_use?:int or null}`. `internal/responsequery/clarification.go -> RequestInformation`

### Issue the link

- Composer -> normalize phone to digits and convert initial 0 to 62, default recipient name Respondent, select criteria, write message, optionally choose stage and attachments, generate seven-day link. UI requires explicit criteria when available. `web/src/components/response-discussion.tsx -> generateRespondentClarification` `web/src/lib/discussion-api.ts -> CreateClarificationPayload`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/clarifications` | session + PermResponses AND approval reviewer | InformationRequest | 201 {clarification, token, link, review_state} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/clarifications` `internal/platform/http/clarification_handler.go -> HandleCreateClarification` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/submissions/{sub_id}/clarifications` | session + PermResponses | — | 200 {clarifications} | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/submissions/{sub_id}/clarifications` `internal/platform/http/clarification_handler.go -> HandleListClarifications` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleCreateClarification | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset ID<br>400 `INVALID_ID` — Invalid response ID<br>503 `REVIEW_UNAVAILABLE` — Transactional reviews require the database service.<br>400 `INVALID_PAYLOAD` — Malformed information request<br>403 `FORBIDDEN` — An authorized assigned reviewer must request information.<br>503 `CREATE_FAILED` — The request was not saved. Reload before retrying.<br>503 `LINK_UNAVAILABLE` — The request was saved but the public link could not be built. | `internal/platform/http/clarification_handler.go -> HandleCreateClarification` |
| HandleListClarifications | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Responses permission required<br>400 `INVALID_ID` — Invalid asset ID<br>400 `INVALID_ID` — Invalid submission ID<br>403 `FORBIDDEN` — You are not authorized for this asset<br>404 `NOT_FOUND` — Submission not found<br>404 `NOT_FOUND` — Submission does not belong to this asset<br>500 `QUERY_FAILED` — Failed to load clarification history | `internal/platform/http/clarification_handler.go -> HandleListClarifications` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `replyClarificationPayload` `{reply_text:string, file_ids:string[]}` `internal/platform/http/clarification_handler.go -> replyClarificationPayload`
- `InformationRequest` `{expected_revision:int64, criterion_ids:string[], recipient_phone:string, recipient_name:string, officer_message:string, ttl_days:int, stage_tag_id?:UUID or null, attachment_ids?:UUID[]}` `internal/responsequery/clarification.go -> InformationRequest`
- `SubmissionClarification` `{criterion_ids?:string[], id:UUID, submission_id:UUID, workspace_id:UUID, asset_id:UUID, recipient_phone:string, recipient_name:string, officer_user_id?:UUID or null, officer_name:string, officer_message:string, reply_text:string, reply_file_ids:UUID[], status:ClarificationStatus, expires_at:timestamp, submitted_at?:timestamp or null, created_at:timestamp, viewed_at?:timestamp or null}` `internal/submission/clarification.go -> SubmissionClarification`

## Acceptance scenarios

- [LOCK] [TICKETS-CLARIFICATION-001](../fixtures/tickets-clarification.json) · Default grant duration · `internal/responsequery/clarification.go -> RequestInformation`
  - Given `{"owner":true,"reviewOpen":true,"revision":2}`
  - When `{"expected_revision":2,"officer_message":"Clarify","ttl_days":0}`
  - Then `201` · result `{"durationHours":168,"status":"pending"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-002](../fixtures/tickets-clarification.json) · TTL exceeds maximum · `internal/responsequery/clarification.go -> RequestInformation`
  - Given `{"revision":2}`
  - When `{"officer_message":"Clarify","ttl_days":8}`
  - Then `422` · result `{"code":"INVALID_INFORMATION_REQUEST"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-003](../fixtures/tickets-clarification.json) · Phone too short · `internal/responsequery/clarification.go -> RequestInformation`
  - Given `{"revision":2}`
  - When `{"officer_message":"Clarify","recipient_phone":"123456"}`
  - Then `422` · result `{"code":"INVALID_INFORMATION_REQUEST"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-004](../fixtures/tickets-clarification.json) · Duplicate criteria · `internal/responsequery/clarification.go -> RequestInformation`
  - Given `{"criteria":["a"],"revision":2}`
  - When `{"expected_revision":2,"officer_message":"Clarify","criterion_ids":["a","a"]}`
  - Then `422` · result `{"code":"INVALID_REVIEW_CRITERION"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-005](../fixtures/tickets-clarification.json) · Peer reviewer denied · `internal/platform/http/clarification_handler.go -> HandleCreateClarification`
  - Given `{"owner":false,"revision":2}`
  - When `{"expected_revision":2,"officer_message":"Clarify"}`
  - Then `403` · result `{"code":"REVIEW_NOT_OWNER"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-006](../fixtures/tickets-clarification.json) · Link build fails after commit · `internal/platform/http/clarification_handler.go -> HandleCreateClarification`
  - Given `{"saved":true}`
  - When `{"linkBuildFailed":true}`
  - Then `503` · result `{"code":"LINK_UNAVAILABLE","saved":true}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-007](../fixtures/tickets-clarification.json) · Missing authenticated principal at POST /api/v1/assets/{id}/submissions/{sub_id}/clarifications · `internal/platform/http/clarification_handler.go -> HandleCreateClarification`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/assets/{id}/submissions/{sub_id}/clarifications"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [TICKETS-CLARIFICATION-008](../fixtures/tickets-clarification.json) · Malformed identifier at POST /api/v1/assets/{id}/submissions/{sub_id}/clarifications · `internal/platform/http/clarification_handler.go -> HandleCreateClarification`
  - Given `{"access":"authorized"}`
  - When `{"operation":"POST /api/v1/assets/{id}/submissions/{sub_id}/clarifications","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 105-107 | API schema · `/api/v1/assets/{id}/submissions/{sub_id}/clarifications` |
| `internal/platform/http/clarification_handler.go` | Primary 1-699 | HTTP handling · `replyClarificationPayload`, `SubmissionHandler.allowTrackedClarification`, `SubmissionHandler.HandleCreateClarification` |
| `internal/platform/http/server.go` | Primary 367-368 · Context (tickets-clarification-replies) 349-355 | HTTP handling · `POST /api/v1/assets/{id}/submissions/{sub_id}/clarifications`, `GET /api/v1/assets/{id}/submissions/{sub_id}/clarifications`, `GET /api/v1/public/clarifications/{token}` |
| `internal/responsequery/clarification.go` | Primary 1-140 | Domain rules · `InformationRequest`, `Service.RequestInformation` |
| `internal/submission/clarification.go` | Primary 1-66 | Domain rules · `ClarificationStatus`, `SubmissionClarification`, `GenerateClarificationToken` |
| `internal/submission/clarification_test.go` | Primary 1-256 | Go checks · `TestClarificationLifecycle_MemoryStore`, `TestClarificationSecurityAndAnonymization`, `TestClarificationFirstReadBadge_MemoryStore` |
| `internal/submission/service.go` | Primary 1265-1417 | Domain rules · `Service.CreateClarification`, `Service.GetClarification`, `Service.resolveClarification` |
| `internal/submission/store_clarifications.go` | Primary 1-499 | Persistence · `MemoryStore.CreateClarification`, `MemoryStore.GetClarificationByTokenHash`, `MemoryStore.GetClarificationByID` |
| `internal/submission/submission_test.go` | Primary 1895-1930 | Go checks · `TestSubmitClarificationReply_PersistsStaffNote` |
| `migrations/000001_initial_schema.up.sql` | Primary 911-935 | Schema change · `submission_clarifications` |
| `web/src/components/response-discussion.tsx` | Primary 227-228, 252-322, 443-550, 631-1082 | User actions · `loadClarificationsList`, `load`, `timer` |
| `web/src/lib/discussion-api.ts` | Primary 156-277 | Client API · `SubmissionClarification`, `CreateClarificationPayload`, `CreateClarificationResult` |
| `internal/platform/http/clarification_security_test.go` | Context (tickets-clarification-replies) 1-106 | Go checks · `TestClarificationGrantExpirationAndRevocationOnEveryRoute`, `TestClarificationFile_SubmittedGracePeriod` |
| `web/src/components/ticket-message-files.tsx` | Context (tickets-clarification-replies) 1-36 | User actions · `TicketMessageFiles` |
| `web/src/lib/go-api.ts` | Context (tickets-clarification-replies) 753-765 | Client API · `uploadGoTicketMessageAttachment`, `downloadGoTrackedAttachment` |

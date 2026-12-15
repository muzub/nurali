# Response listing, redacted detail and private notes

Submissions & reviews · stage 5 · 17 files · 2308 LOC (2272 primary) · 3 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-intake](submission-intake.md)

## Behavior and critical flows [LOCK]

- Workspace staff -> session AND responses for both GETs, additionally approve for note POST. Authorize asset scope before retrieval, constrain to workspace. Require UUID path IDs. IF submission missing OR belongs to another asset -> 404 NOT_FOUND. `internal/platform/http/submission_handler_review.go -> HandleListSubmissions` `internal/platform/http/submission_handler_review.go -> HandleGetSubmission` `internal/platform/http/submission_handler_review.go -> HandleAddNote`
- List -> optional integer page and limit, status:string exact filter except empty OR all, search:string case-insensitive literal substring of receipt only. start_date and end_date accept RFC3339Nano instants OR UTC YYYY-MM-DD inclusive through last nanosecond on end date. Parse failure -> 500 QUERY_FAILED. `internal/platform/http/submission_handler_review.go -> HandleListSubmissions` `internal/submission/store_submissions.go -> ListSubmissions` `internal/submission/store_submissions.go -> parseSubmissionDateBound`
- Page <1 -> 1. Limit outside 1..100 -> 20. Order created_at then id descending. Offset=(page-1)*limit. total_pages=max(1,ceil(total_count/limit)). Return 200 SubmissionListResult. Unavailable policy -> 503 QUERY_FAILED. `internal/submission/store_submissions.go -> ListSubmissions` `internal/platform/http/submission_handler_review.go -> HandleListSubmissions`
- Submission `{id:UUID,asset_id:UUID,workspace_id:UUID,project_id:UUID,version:int,status:string,receipt_number:string,answers:map[string]Answer,review_revision:int64,review_data_revision:int64,review_stage:string,review_checks:ReviewCheck[],review_reason?:string,idempotency_key?:string,unique_key_value?:string or null,client_ip?:string,user_agent?:string,created_at:timestamp,updated_at:timestamp,checked_in_at?:timestamp or null,ticket_revoked_at?:timestamp or null,assigned_officer_id?:string,assigned_officer_name?:string,assigned_officer_email?:string,assigned_at?:timestamp or null,sla_status?:string,is_sample:boolean,timeline?:TimelineEvent[],anonymized_at?:timestamp or null}`. Answer `{field_id:string,type:string,label:string,value:any,pin_protected?:boolean,lookup_verified?:boolean}`. ReviewCheck `{criterion_id:string,result:string,evidence:string[],note:string,checked_by?:string,checked_at?:timestamp,evidence_revision?:int64,invalidated?:boolean}`. `internal/platform/http/response_projection.go -> projectResponse` `internal/submission/model.go -> SubmissionListResult` `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`
- For each answer IF answer type PIN OR field PIN in draft OR published version OR (sensitive in either AND no sensitive permission) THEN replace value with `[REDACTED]`. Clear client IP, agent, idempotency key and unique value for everyone. List caches pinned policy by version for readers without sensitive access. `internal/platform/http/response_projection.go -> projectResponse` `internal/platform/http/submission_handler_review.go -> HandleListSubmissions`
- IF no approve THEN clear checks and reason. For events containing reviewed_revision blank detail and keep ONLY previous_status and new_status metadata. Notes -> null. Detail -> 200 `{submission:Submission,notes:SubmissionNote[] or null,review_state:ReviewState or null}`. Note attachments `{id:UUID,name:string,size:int64}`. `internal/platform/http/response_projection.go -> projectResponse` `internal/platform/http/response_projection.go -> authorizedStaffNotes` `internal/platform/http/submission_handler_review.go -> HandleGetSubmission` `internal/submission/model.go -> SubmissionNote`
- Review state is null without approve OR an available review service, and for denied review scope. Unexpected state lookup failure -> 503 REVIEW_UNAVAILABLE. `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`

### Nested review fields

- ReviewState `{required_evidence:map[string]string, revision:int64, data_revision:int64, stage:string, status:string, owner_id:string, owner_name:string, owner_email?:string, checks:ReviewCheck[], criteria:ReviewCriterion[], evidence:ReviewEvidence[], blocking_requests:int, reason:string, can_take_over:boolean, can_delegate:boolean, checked_in:boolean, can_act:boolean, current_actor_id:string, notifications?:ReviewNotification[], stage_tag?:StageTag or null, can_notify_applicant:boolean, transition?:ReviewTransition or null, sla?:TicketSLA or null, identity_source:string}`. `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`
- ReviewEvidence `{criterion_ids?:string[], id:string, label:string, field_id?:string}`. `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`
- ReviewCriterion `{id:string, label:string, fieldIds?:string[], allowNotApplicable?:boolean}`. `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`
- ReviewNotification `{recipient:string, status:string, reason?:string}`. `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`
- ReviewTransition `{status:string, owner_name:string, stage_tag?:StageTag or null, notifications?:ReviewNotification[]}`. `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`
- TicketSLA `{target_hours:int,elapsed_minutes:int,mode:running or paused or stopped,status:normal or warning or breached,due_at?:timestamp}`. StageTag `{id:UUID, name:string, color:string, position:int, active:boolean, require_note:boolean, pause_sla:boolean, in_use?:int or null}`. `internal/platform/http/submission_handler_review.go -> HandleGetSubmission`

### Staff actions

- Note POST -> require `{note:string}`, trim, reject empty OR write failure -> 400 ADD_NOTE_FAILED. Recheck submission, stamp generated UUID, authenticated author and UTC time -> 201 `{note:SubmissionNote}`. Notes load oldest first. `internal/platform/http/submission_handler_review.go -> HandleAddNote` `internal/submission/service.go -> AddNote` `internal/submission/store_submissions.go -> GetSubmission`
- Staff open individual response -> inspect answers and activity timeline -> save private note -> success feedback OR error. Anonymization requires permanent-action confirmation. `web/src/components/page-response-insights.tsx -> IndividualRespondentView` `web/src/components/response-insights/response-notes-timeline.tsx -> ResponseActivityTimeline` `web/src/components/response-insights/response-notes-timeline.tsx -> ResponseStaffNotes` `web/src/views/analytics.tsx -> ResponseDetail`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/submissions` | session + PermResponses | ?page, ?limit, ?status, ?search, ?start_date, ?end_date | 200 SubmissionListResult | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/submissions` `internal/platform/http/submission_handler_review.go -> HandleListSubmissions` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/submissions/{sub_id}` | session + PermResponses | — | 200 {submission, notes, review_state} | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/submissions/{sub_id}` `internal/platform/http/submission_handler_review.go -> HandleGetSubmission` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/notes` | session + PermResponses AND PermApprove | {note:string} | 201 {note} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/notes` `internal/platform/http/submission_handler_review.go -> HandleAddNote` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListSubmissions | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>503 `QUERY_FAILED` — Response policy unavailable<br>500 `INTERNAL_ERROR` — An internal error occurred<br>500 `QUERY_FAILED` — Failed to query submissions | `internal/platform/http/submission_handler_review.go -> HandleListSubmissions` |
| HandleGetSubmission | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_ID` — Invalid submission UUID<br>404 `NOT_FOUND` — Submission not found<br>404 `NOT_FOUND` — Submission not found for this asset<br>503 `QUERY_FAILED` — Response policy unavailable<br>500 `INTERNAL_ERROR` — An internal error occurred<br>500 `FETCH_FAILED` — Failed to load submission | `internal/platform/http/submission_handler_review.go -> HandleGetSubmission` |
| HandleAddNote | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_ID` — Invalid submission UUID<br>404 `NOT_FOUND` — Submission not found<br>404 `NOT_FOUND` — Submission not found for this asset<br>400 `INVALID_BODY` — Invalid JSON body<br>400 `ADD_NOTE_FAILED` — add note failed<br>500 `INTERNAL_ERROR` — An internal error occurred<br>500 `FETCH_FAILED` — Failed to load submission | `internal/platform/http/submission_handler_review.go -> HandleAddNote` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `TimelineEvent` `{id:string, action:string, actor:string, actor_role?:string, detail:string, timestamp:timestamp, metadata?:map[string]any}` `internal/submission/model.go -> TimelineEvent`
- `SubmissionNote` `{id:UUID, submission_id:UUID, author_id:UUID, author_name:string, note:string, created_at:timestamp, audience?:string, attachments?:TicketAttachment[]}` `internal/submission/model.go -> SubmissionNote`
- `SubmissionFilter` `{asset_id:UUID, project_id:UUID, status:string, search:string, start_date:string, end_date:string, page:int, limit:int}` `internal/submission/model.go -> SubmissionFilter`
- `SubmissionListResult` `{submissions:Submission[], total_count:int, page:int, limit:int, total_pages:int}` `internal/submission/model.go -> SubmissionListResult`

## Acceptance scenarios

- [LOCK] [RESPONSE-DETAILS-001](../fixtures/response-details.json) · Empty result has a page · `internal/submission/store_submissions.go -> ListSubmissions`
  - Given `{"count":0}`
  - When `{"page":0,"limit":101}`
  - Then `200` · result `{"page":1,"limit":20,"total_pages":1}` · effects `[]`
- [LOCK] [RESPONSE-DETAILS-002](../fixtures/response-details.json) · Full page plus one · `internal/submission/store_submissions.go -> ListSubmissions`
  - Given `{"count":101}`
  - When `{"limit":100,"page":2}`
  - Then `200` · result `{"total_pages":2,"rows":1}` · effects `[]`
- [LOCK] [RESPONSE-DETAILS-003](../fixtures/response-details.json) · Prior sensitivity survives draft edits · `internal/platform/http/response_projection.go -> projectResponse`
  - Given `{"publishedSensitive":true,"draftSensitive":false,"canSensitive":false}`
  - When `{"answerType":"text"}`
  - Then `project` · result `{"value":"[REDACTED]"}` · effects `[]`
- [LOCK] [RESPONSE-DETAILS-004](../fixtures/response-details.json) · PIN remains private for privileged staff · `internal/platform/http/response_projection.go -> projectResponse`
  - Given `{"canSensitive":true}`
  - When `{"answerType":"pin"}`
  - Then `project` · result `{"value":"[REDACTED]"}` · effects `[]`
- [LOCK] [RESPONSE-DETAILS-005](../fixtures/response-details.json) · Reader lacks approval · `internal/platform/http/response_projection.go -> authorizedStaffNotes`
  - Given `{"canApprove":false,"hasNotes":true}`
  - When `{"read":true}`
  - Then `200` · result `{"notes":null}` · effects `[]`
- [LOCK] [RESPONSE-DETAILS-006](../fixtures/response-details.json) · Reject blank note · `internal/platform/http/submission_handler_review.go -> HandleAddNote`
  - Given `{"canApprove":true}`
  - When `{"note":""}`
  - Then `400` · result `{"code":"ADD_NOTE_FAILED"}` · effects `[]`
- [LOCK] [RESPONSE-DETAILS-007](../fixtures/response-details.json) · Successful note · `internal/platform/http/submission_handler_review.go -> HandleAddNote`
  - Given `{"canApprove":true,"scoped":true}`
  - When `{"note":"  Checked  "}`
  - Then `201` · result `{"note":"Checked"}` · effects `[]`
- [LOCK] [RESPONSE-DETAILS-008](../fixtures/response-details.json) · Missing authenticated principal at GET /api/v1/assets/{id}/submissions · `internal/platform/http/submission_handler_review.go -> HandleListSubmissions`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/assets/{id}/submissions"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2111-2185, 2223-2256, 4701-4776, 4799-4814, 4958-4965 | API schema · `/api/v1/assets/{id}/submissions`, `/api/v1/assets/{id}/submissions/{sub_id}`, `/api/v1/assets/{id}/submissions/{sub_id}/notes` |
| `internal/platform/http/response_projection.go` | Primary 1-61 | HTTP handling · `authorizedStaffNotes`, `SubmissionHandler.projectResponse` |
| `internal/platform/http/server.go` | Primary 356-357, 366, 384 · Context (response-privacy) 386 | HTTP handling · `GET /api/v1/assets/{id}/submissions`, `GET /api/v1/assets/{id}/submissions/{sub_id}`, `POST /api/v1/assets/{id}/submissions/{sub_id}/notes` |
| `internal/platform/http/submission_handler_review.go` | Primary 1-153, 655-720 | HTTP handling · `SubmissionHandler.HandleListSubmissions`, `SubmissionHandler.HandleGetSubmission`, `SubmissionHandler.HandleAddNote` |
| `internal/submission/model.go` | Primary 136-147, 164-174, 223-245 | Domain rules · `TimelineEvent`, `SubmissionNote`, `SubmissionFilter` |
| `internal/submission/service.go` | Primary 938-947, 991-1018 | Domain rules · `Service.GetSubmission`, `Service.ListSubmissions`, `Service.AddNote` |
| `internal/submission/store_submissions.go` | Primary 105-228, 299-322, 686-833, 925-966 | Persistence · `MemoryStore.GetSubmission`, `parseSubmissionDateBound`, `MemoryStore.ListSubmissions` |
| `internal/submission/submission_test.go` | Primary 2005-2027 | Go checks · `TestListSubmissions_DateFilter` |
| `migrations/000001_initial_schema.up.sql` | Primary 979-992 | Schema change · `submission_notes` |
| `web/src/components/page-response-insights.tsx` | Primary 183-265, 1651-1967, 2347-2491 | User actions · `ResponseCellText`, `reportingTimestamp`, `responseAnswerText` |
| `web/src/components/response-insights/response-notes-timeline.tsx` | Primary 1-456 | User actions · `ResponseStaffNotes`, `UnifiedLogEvent`, `ResponseActivityTimeline` |
| `web/src/lib/go-api.ts` | Primary 96-98, 185-212, 952-958, 975-985 | Client API · `BackendSubmissionNote`, `SubmissionTimelineEvent`, `loadGoSubmissionDetails` |
| `web/src/lib/types.ts` | Primary 256-281 | Data types · `TimelineAction`, `ResponseTimelineEvent`, `ResponseRecord` |
| `web/src/views/analytics.tsx` | Primary 202-415 | User actions · `ResponseDetail`, `state`, `revoke` |
| `web/tests/backend/audit-ui-2611.spec.ts` | Primary 160-189 | Browser scenarios · `#023 #024 table and drawer use the same reporting zone` |
| `web/src/components/response-summary-settings.tsx` | Context (response-privacy) 1-14 | User actions · `ResponseSummarySettings`, `fields` |
| `web/tests/backend/response-summary-roles.spec.ts` | Context (response-privacy) 1-21 | Browser scenarios · `summary visibility and authoring respect built-in and custom roles`, `selected`, `detail` |

# Private request tracking, recovery, messages and public stages

Tickets & officers · stage 6 · 25 files · 2439 LOC (2317 primary) · 9 primary HTTP routes · 2 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-workflow](submission-workflow.md), [officer-assignment-sla](officer-assignment-sla.md)

## Behavior and critical flows [LOCK]

- Applicant -> public page slug + POST JSON `{token:string}` for track AND attachment. Private no-store, 1024-byte body, request-tracking rate limit 30 per client IP per minute. Check signed credential before rendering. IF bound subject missing THEN require Google visitor and retry. Wrong subject OR page requires UI sign-in AND no stored subject -> 404 TRACKING_NOT_FOUND. Check visitor profile when present. Other lookup failure -> 503 TRACKING_UNAVAILABLE. Configured public limiter denial -> 429 RATE_LIMITED, limiter failure -> 503 RATE_LIMITER_UNAVAILABLE. `internal/platform/http/request_tracking_handler.go -> HandleRequestTracking` `internal/submission/tracking.go -> TrackRequest`
- Token := tr_ + receipt + dot + unpadded base64url(HMAC-SHA256 with ticket signing key over `tautan-request-tracking:v1:{workspace}:{asset}:{submission}` plus optional colon + rotation UTC RFC3339Nano). Require reference <=100 bytes, signature 43 characters, workspace + page receipt match, nonempty stored hash matching regenerated token, exact token equality, non-anonymized and now < (rotation OR creation)+30 days. `internal/submission/tracking.go -> requestTrackingToken` `internal/submission/tracking.go -> receiptTrackingToken` `internal/submission/tracking.go -> trackingAvailable` `internal/submission/tracking.go -> TrackRequest`
- 200 `{tracking:RequestTracking}` -> status label and category, omit stage for collection-only, decision reason ONLY approved OR rejected, reply_token ONLY waiting_for_sender with first same-asset pending unexpired clarification. Start Request received at creation. Include ONLY applicant messages and their attachments. updated_at=max(created_at,public event times,applicant message times). NEVER expose staff comments or internal submission UUID. `internal/submission/tracking.go -> TrackRequest`
- Public history -> review start OR change shows review in progress, request information -> further information requested, clarification reply -> reply received, close information -> review resumed, reopen -> request reopened. Approve, reject, status change OR reassignment with distinct nonblank before and after statuses -> status updated. Omit unrecognized events. `internal/submission/tracking.go -> publicTrackingEventLabel`
- Attachment POST reuses full check, requires file UUID in visible messages, stored asset AND submission match AND ticket message upload. Return download stream with stored MIME, sanitized filename and nosniff, else 404 ATTACHMENT_NOT_FOUND. `internal/platform/http/request_tracking_handler.go -> serveTrackingAttachment`
- Tracking reply grant := `cr_` + workspace UUID + dot + clarification UUID + dot + unpadded base64url(HMAC-SHA256 over `tautan-tracking-reply:v1:{clarificationID}:{submissionID}:{clarificationHash}:{trackingHash}` with ticket signing key). Require matching asset AND live tracking hash AND matching derived grant. Rotating tracking credentials invalidates the previous reply grant. `internal/submission/tracking_reply.go -> trackingReplyToken` `internal/submission/tracking_reply.go -> trackingClarification`

### Recovery

- Applicant chooses recovery -> POST `{reference:string,contact:string}` <=1024 bytes, recovery rate limit 5 per client IP per minute. Visitor profile checked if present. Valid page and decodable request -> 202 `{accepted:true}` unless member mutation handling intervenes. [INTENTIONAL_RULE] Silent mismatch avoids revealing registered contacts. `internal/platform/http/request_tracking_handler.go -> HandleTrackingRecovery` `web/src/views/request-tracking.tsx -> RequestTracking`
- SQL + signing key required to deliver. Trim strings, require reference 1..100 and contact 1..254 bytes. Reject absent tracking hash, anonymization, bound subject mismatch, mandatory sign-in without a stored subject OR last rotation <5 minutes ago. Match pinned answer via trimmed case-insensitive email with both autoresponders enabled OR normalized WhatsApp number with both versions enabled and current gateway. Rotate timestamp and hash AND enqueue replacement link in one transaction. `internal/submission/tracking_recovery.go -> RecoverTracking`

### Staff editor and review workflow

- Tag list, detail, create, patch AND delete require active workspace user, session, responses AND approve, active page and project, pages AND approval enabled, non-sample workspace, project membership UNLESS admin OR super_admin. Writes additionally require settings. Super_admin bypasses permission checks. Lists -> 200 StageTagCatalog. Single -> 200 `{tag:StageTag,revision:int64}`. `internal/responsequery/stage_tags.go -> stageTagPageScope` `internal/platform/http/stage_tags_handler.go -> HandleStageTags`
- Every mutation including delete -> StageTagUpdate JSON <=4096 bytes AND expected_revision>=1, else 400 INVALID_STAGE_TAG. Mismatch -> 409 STAGE_TAG_CONFLICT. Missing target -> 404 STAGE_TAG_NOT_FOUND. Denial -> 403 FORBIDDEN. Other failure -> 503 STAGE_TAGS_UNAVAILABLE. `internal/platform/http/stage_tags_handler.go -> HandleStageTags` `internal/platform/http/stage_tags_handler.go -> respondStageTagError` `internal/responsequery/stage_tags.go -> ChangeStageTag`
- Create defaults active, slate, append position. Require trimmed name 1..64 Unicode characters without controls, case-insensitive unique. Color amber, blue, emerald, rose, slate OR violet. Position 1..resulting count <=64. Invalid -> 422 INVALID_STAGE_TAG, duplicate -> 409 TAG_NAME_IN_USE. Update supplied fields only. Delete ONLY IF in_use=0 else 409 TAG_IN_USE. Reorder, increment revision and audit atomically -> refreshed catalog, 201 create ELSE 200. `internal/responsequery/stage_tags.go -> ChangeStageTag` `internal/responsequery/stage_tags.go -> applyStageTagUpdate` `internal/platform/http/stage_tags_handler.go -> HandleStageTags` `internal/platform/http/stage_tags_handler.go -> respondStageTagError`
- Changing pause_sla appends sla_policy_changed to matching nonfinal non-anonymized submissions with live pending requests. New mode paused until latest pending expiry OR running. `internal/responsequery/stage_tags.go -> ChangeStageTag`
- Approve OR reject clears tag. Omitted stage_tag_id preserves except tag action -> STAGE_TAG_REQUIRED. ONLY start, change, delegate, tag and request_information accept selection, else INVALID_STAGE_TAG_ACTION. Null clears. Changed UUID requires active tag (STAGE_TAG_UNAVAILABLE) and reason OR disposition note IF require_note (STAGE_TAG_NOTE_REQUIRED). `internal/submission/stage_tag.go -> nextReviewStageTag`
- Staff message upload requires session + responses AND approve AND (actor can act OR received, unowned and can delegate). Multipart file (10 MB, request allowance +512 KiB) -> 201 TicketAttachment. Message save -> <=5 undeleted, unattached files scoped to actor, asset AND submission draft, else INVALID_ATTACHMENTS. Default audience internal. `internal/platform/http/ticket_message_handler.go -> HandleTicketMessageUpload` `internal/submission/ticket_messages.go -> SaveTicketMessageTx`
- Editor manages ordering and tracking display toggle. IF enabled AND visible tags THEN prepend Request received done. Current := assigned tag OR last parseable new_stage_tag snapshot. Show active tags plus current. Before current -> done. Else IF rejected -> stopped. Else current -> current, remainder upcoming. Applicant screen supports sign-in, recovery and attachment downloads. `web/src/components/stage-tag-manager.tsx -> StageTagManager` `web/src/components/tracking-stage-settings.tsx -> TrackingStageSettings` `internal/submission/tracking_stages.go -> trackingStages` `web/src/views/request-tracking.tsx -> RequestTracking`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `POST /api/v1/public/pages/{slug}/track` | public page + tracking token | {token:string} | 200 {tracking} | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/track` `internal/platform/http/request_tracking_handler.go -> HandleRequestTracking` |
| [LOCK] `POST /api/v1/public/pages/{slug}/track/recover` | public page + optional visitor profile | {reference:string, contact:string} | 202 {accepted} | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/track/recover` `internal/platform/http/request_tracking_handler.go -> HandleTrackingRecovery` |
| [LOCK] `POST /api/v1/public/pages/{slug}/track/attachments/{file_id}` | public page + tracking token | {token:string} | 200 attachment stream | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/track/attachments/{file_id}` `internal/platform/http/request_tracking_handler.go -> HandleRequestTracking` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/message-attachments` | session + PermResponses AND PermApprove | FormFile file, multipart | 201 TicketAttachment | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/message-attachments` `internal/platform/http/ticket_message_handler.go -> HandleTicketMessageUpload` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/stage-tags` | session + PermResponses AND PermApprove | — | 200 StageTagCatalog | `internal/platform/http/stage_tags_handler.go -> HandleStageTags` `internal/platform/http/server.go -> GET /api/v1/assets/{id}/stage-tags` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/stage-tags/{tag_id}` | session + PermResponses AND PermApprove | — | 200 {tag:StageTag, revision:int64} | `internal/platform/http/stage_tags_handler.go -> HandleStageTags` `internal/platform/http/server.go -> GET /api/v1/assets/{id}/stage-tags/{tag_id}` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/stage-tags` | session + PermResponses AND PermApprove AND settings | StageTagUpdate | 201 StageTagCatalog | `internal/platform/http/stage_tags_handler.go -> HandleStageTags` `internal/platform/http/server.go -> POST /api/v1/assets/{id}/stage-tags` |
| [REDESIGN_CANDIDATE] `PATCH /api/v1/assets/{id}/stage-tags/{tag_id}` | session + PermResponses AND PermApprove AND settings | StageTagUpdate | 200 StageTagCatalog | `internal/platform/http/stage_tags_handler.go -> HandleStageTags` `internal/platform/http/server.go -> PATCH /api/v1/assets/{id}/stage-tags/{tag_id}` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/assets/{id}/stage-tags/{tag_id}` | session + PermResponses AND PermApprove AND settings | StageTagUpdate | 200 StageTagCatalog | `internal/platform/http/stage_tags_handler.go -> HandleStageTags` `internal/platform/http/server.go -> DELETE /api/v1/assets/{id}/stage-tags/{tag_id}` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleRequestTracking | 404 `TRACKING_NOT_FOUND` — Request not found or link expired<br>400 `INVALID_BODY` — Invalid tracking request<br>503 `TRACKING_UNAVAILABLE` — Request tracking is temporarily unavailable | `internal/platform/http/request_tracking_handler.go -> HandleRequestTracking` |
| HandleTrackingRecovery | 404 `PAGE_NOT_FOUND` — Page unavailable<br>400 `INVALID_BODY` — Enter a reference and original contact | `internal/platform/http/request_tracking_handler.go -> HandleTrackingRecovery` |
| HandleTicketMessageUpload | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid Page or ticket ID<br>503 `UPLOAD_UNAVAILABLE` — Ticket uploads are unavailable<br>403 `FORBIDDEN` — Only an eligible handler can attach files to this ticket<br>400 `INVALID_FILE` — Choose a supported file of up to 10 MB<br>400 `INVALID_FILE` — Choose a file<br>422 `UPLOAD_FAILED` — upload failed | `internal/platform/http/ticket_message_handler.go -> HandleTicketMessageUpload` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `StageTagCatalog` `{revision:int64, tags:StageTag[]}` `internal/responsequery/stage_tags.go -> StageTagCatalog`
- `StageTagUpdate` `{expected_revision:int64, name?:string or null, color?:string or null, position?:int or null, active?:boolean or null, require_note?:boolean or null, pause_sla?:boolean or null}` `internal/responsequery/stage_tags.go -> StageTagUpdate`
- `TicketAttachment` `{id:UUID, name:string, size:int64}` `internal/submission/model.go -> TicketAttachment`
- `StageTag` `{id:UUID, name:string, color:string, position:int, active:boolean, require_note:boolean, pause_sla:boolean, in_use?:int or null}` `internal/submission/stage_tag.go -> StageTag`
- `RequestTracking` `{title:string, reference:string, status:string, stage?:string, category:string, submitted_at:timestamp, updated_at:timestamp, decision?:string, reply_token?:string, events:RequestTrackingEvent[], messages?:ApplicantTicketMessage[], stages?:RequestTrackingStage[]}` `internal/submission/tracking.go -> RequestTracking`
- `ApplicantTicketMessage` `{id:UUID, text:string, at:timestamp, attachments?:TicketAttachment[]}` `internal/submission/tracking.go -> ApplicantTicketMessage`
- `RequestTrackingEvent` `{label:string, at:timestamp}` `internal/submission/tracking.go -> RequestTrackingEvent`
- `RequestTrackingStage` `{name:string, color?:string, state:string}` `internal/submission/tracking_stages.go -> RequestTrackingStage`

## Acceptance scenarios

- [LOCK] [TICKETS-TRACKING-001](../fixtures/tickets-tracking.json) · Lifetime upper bound excluded · `internal/submission/tracking.go -> trackingAvailable`
  - Given `{"hashPresent":true,"anonymized":false}`
  - When `{"ageDays":30}`
  - Then `expired` · result `{"available":false}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-002](../fixtures/tickets-tracking.json) · Subject mismatch · `internal/submission/tracking.go -> TrackRequest`
  - Given `{"bound":true}`
  - When `{"wrongSubject":true}`
  - Then `ErrSubmissionNotFound` · result `{"exposed":false}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-003](../fixtures/tickets-tracking.json) · Unknown contact hidden · `internal/platform/http/request_tracking_handler.go -> HandleTrackingRecovery`
  - Given `{"pageFound":true}`
  - When `{"reference":"RC-TEST","contact":"unknown"}`
  - Then `202` · result `{"accepted":true}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-004](../fixtures/tickets-tracking.json) · Stale catalog · `internal/responsequery/stage_tags.go -> ChangeStageTag`
  - Given `{"revision":4}`
  - When `{"expected_revision":3}`
  - Then `409` · result `{"code":"STAGE_TAG_CONFLICT"}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-005](../fixtures/tickets-tracking.json) · Case insensitive collision · `internal/responsequery/stage_tags.go -> applyStageTagUpdate`
  - Given `{"existing":"Review"}`
  - When `{"name":"review"}`
  - Then `409` · result `{"code":"TAG_NAME_IN_USE"}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-006](../fixtures/tickets-tracking.json) · Maximum catalog size exceeded · `internal/responsequery/stage_tags.go -> applyStageTagUpdate`
  - Given `{"count":64}`
  - When `{"create":true,"position":65}`
  - Then `422` · result `{"code":"INVALID_STAGE_TAG"}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-007](../fixtures/tickets-tracking.json) · Rejection stops remaining stages · `internal/submission/tracking_stages.go -> trackingStages`
  - Given `{"enabled":true,"visible":3,"currentIndex":1}`
  - When `{"rejected":true}`
  - Then `project` · result `{"states":["done","done","stopped","stopped"]}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-008](../fixtures/tickets-tracking.json) · Too many message files · `internal/submission/ticket_messages.go -> SaveTicketMessageTx`
  - Given `{"owned":true}`
  - When `{"count":6}`
  - Then `INVALID_ATTACHMENTS` · result `{"saved":false}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-009](../fixtures/tickets-tracking.json) · Wrong handler · `internal/platform/http/ticket_message_handler.go -> HandleTicketMessageUpload`
  - Given `{"canAct":false,"ownerPresent":true}`
  - When `{"upload":true}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [TICKETS-TRACKING-010](../fixtures/tickets-tracking.json) · Missing authenticated principal at POST /api/v1/assets/{id}/submissions/{sub_id}/message-attachments · `internal/platform/http/ticket_message_handler.go -> HandleTicketMessageUpload`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/assets/{id}/submissions/{sub_id}/message-attachments"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 16-104, 1757-1860, 4580-4634, 4815-4845 | API schema · `/api/v1/assets/{id}/stage-tags`, `/api/v1/assets/{id}/stage-tags/{tag_id}`, `/api/v1/public/pages/{slug}/track` |
| `internal/platform/http/request_tracking_handler.go` | Primary 1-113 | HTTP handling · `SubmissionHandler.HandleRequestTracking`, `SubmissionHandler.HandleTrackingRecovery`, `SubmissionHandler.serveTrackingAttachment` |
| `internal/platform/http/server.go` | Primary 337-339, 374-375, 379-383 | HTTP handling · `POST /api/v1/public/pages/{slug}/track`, `POST /api/v1/public/pages/{slug}/track/recover`, `POST /api/v1/public/pages/{slug}/track/attachments/{file_id}` |
| `internal/platform/http/stage_tags_handler.go` | Primary 1-91 | HTTP handling · `SubmissionHandler.HandleStageTags`, `respondStageTagError` |
| `internal/platform/http/ticket_message_handler.go` | Primary 1-76 | HTTP handling · `SubmissionHandler.HandleTicketMessageUpload`, `SubmissionHandler.ticketMessageFileAllowed` |
| `internal/responsequery/stage_tags.go` | Primary 1-268 | Domain rules · `StageTagCatalog`, `StageTagUpdate`, `stageTagPageRevision` |
| `internal/responsequery/stage_tags_test.go` | Primary 1-107 | Go checks · `TestSQLStageTagLifecycle` |
| `internal/submission/model.go` | Primary 175-181 | Domain rules · `TicketAttachment` |
| `internal/submission/stage_tag.go` | Primary 1-76 | Domain rules · `StageTag`, `StageTagSelection`, `StageTagSelection.UnmarshalJSON` |
| `internal/submission/stage_tag_test.go` | Primary 1-40 | Go checks · `TestStageTagSelectionDistinguishesClearAndOmission` |
| `internal/submission/ticket_messages.go` | Primary 1-74 | Domain rules · `IsTicketMessageUpload`, `Service.UploadTicketMessageAttachment`, `SaveTicketMessageTx` |
| `internal/submission/tracking.go` | Primary 1-177 | Domain rules · `RequestTracking`, `ApplicantTicketMessage`, `RequestTrackingEvent` |
| `internal/submission/tracking_recovery.go` | Primary 1-95 | Domain rules · `Service.RecoverTracking` |
| `internal/submission/tracking_reply.go` | Primary 1-45 | Domain rules · `Service.trackingReplyToken`, `Service.trackingClarification`, `trackingReplyPrefix` |
| `internal/submission/tracking_stages.go` | Primary 1-101 | Domain rules · `RequestTrackingStage`, `trackingStageReader`, `Service.trackingStages` |
| `internal/submission/tracking_test.go` | Primary 1-246 | Go checks · `TestTrackRequestScopesAccessAndTimeline`, `TestTrackRequestStageProgressIsOptInAndOrdered`, `TestSubmitModeAndTrackingTokenReplay` |
| `migrations/000012_request_tracking.up.sql` | Primary 1-4 | Schema change · `submissions` |
| `migrations/000013_stage_tags.up.sql` | Primary 1-32 | Schema change · `asset_drafts`, `page_stage_tags`, `uq_page_stage_tag_name` |
| `migrations/000014_ticket_messages.up.sql` | Primary 1-8 | Schema change · `submission_notes`, `workspaces`, `submissions` |
| `web/src/components/stage-tag-manager.tsx` | Primary 1-116 | User actions · `StageTagBadge`, `Draft`, `StageTagManager` |
| `web/src/components/tracking-stage-settings.tsx` | Primary 1-31 | User actions · `TrackingStageSettings` |
| `web/src/lib/go-api.ts` | Primary 738-752, 766-781, 857-860, 869-875 | Client API · `PublicRequestTracking`, `trackGoPublicRequest`, `recoverGoTrackingLink` |
| `web/src/views/request-tracking.tsx` | Primary 1-195 | Screen · `RequestTracking` |
| `web/tests/backend/tracking-stages-docker.spec.ts` | Primary 1-84 | Browser scenarios · `applicant tracking shows the configured process stages`, `submitted` |
| `web/src/lib/discussion-api.ts` | Context (tickets-clarification) 156-277 | Client API · `SubmissionClarification`, `CreateClarificationPayload`, `CreateClarificationResult` |

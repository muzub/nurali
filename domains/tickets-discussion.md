# Staff discussion messages, unread state and WhatsApp coordination

Tickets & officers · stage 6 · 10 files · 2936 LOC (2825 primary) · 4 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [tickets-discussion-access](tickets-discussion-access.md), [tickets-tracking](tickets-tracking.md)

## Behavior and critical flows [LOCK]

- Staff -> all four interfaces require authorized session, responses permission, workspace page and matching submission UUIDs, thread-read policy. Active user-linked page officers with responses can read and send. Other readers need project access AND approve. Sensitive answers require sensitive permission. Denied -> 403 FORBIDDEN. Missing -> 404 NOT_FOUND. Unavailable -> 503 DISCUSSION_UNAVAILABLE. Unexpected -> 500 DISCUSSION_FAILED. `internal/discussion/service.go -> ListThread` `internal/discussion/service.go -> PerformAction` `internal/discussion/service.go -> MarkRead` `internal/discussion/service.go -> RecordWhatsAppIntent` `internal/platform/http/discussion_handler.go -> respondDiscussionError`
- GET optional before:string = UTC RFC3339Nano + vertical bar + UUID. Empty -> newest. Malformed -> 400 INVALID_CURSOR. limit:int default 50 on missing, invalid OR nonpositive, clamp to 100. Select rows strictly older by (created_at,id), newest first, reverse for display. nextBefore from oldest returned message even if final nonempty page, null on empty. Return 200 Thread with templates from discussion_reply, officer_whatsapp and respondent_whatsapp groups. Template `{id:string,group:string,name:string,subject:string,body:string}`. `internal/platform/http/discussion_handler.go -> HandleGetDiscussion` `internal/discussion/service.go -> ParseCursor` `internal/discussion/service.go -> ParseLimit` `internal/discussion/store.go -> ListMessages` `internal/discussion/service.go -> ListThread`
- Unread count := messages with created_at > (last_read_at OR Unix epoch) AND author_user_id different from viewer including no user. Read POST without body -> upsert by submission + user, last_read_at=max(old,now) -> 200 `{ok:true}`. `internal/discussion/store.go -> GetUnreadCount` `internal/discussion/store.go -> MarkRead` `internal/platform/http/discussion_handler.go -> HandleMarkDiscussionRead`

### Compose and deliver

- Action POST requires send permission. Trim body AND client_action_id, require 1..5000 and 1..100 bytes respectively. [INTENTIONAL_RULE] Reject nonblank status even with change-status capability. expected_status does not authorize decisions. Invalid -> 422 VALIDATION_FAILED. `internal/discussion/service.go -> PerformAction` `internal/platform/http/discussion_handler.go -> respondDiscussionError`
- Mentions -> trim values, skip missing name OR both IDs blank, deduplicate by user and officer ID pair in order, retain first 20. Insert message keyed by submission + author + action ID. IF duplicate THEN load existing. Append timeline and audit in transaction. Commit -> best-effort mark user read, notify recipients and fetch latest 100. 200 ActionResult with message, statusChanged=false and successful notification count. `internal/discussion/service.go -> sanitizeMentions` `internal/discussion/service.go -> applyAction` `internal/discussion/service.go -> loadMessageByAction` `internal/platform/http/discussion_handler.go -> HandleDiscussionAction`
- notify_emails=false OR missing mailer -> 0. IF sanitized mentions exist THEN active addressed users and officers ELSE IF assigned ID OR email THEN assigned handler ELSE active page roster. Exclude sending identity by ID. Trim recipients, require at-sign, deduplicate case-insensitively. Prefer dashboard for internal staff, existing active link for external officer. Count successful sends only. `internal/discussion/service.go -> notifyOfficers`
- WhatsApp intent POST `{phone:string,target_name?:string,message?:string}` -> keep ASCII digits, replace initial 0 with 62, require 9..15 digits. Trim message <=5000 bytes, target defaults Officer. Invalid -> 422 VALIDATION_FAILED. Record system event and return 200 `{ok:true,link:string,phone:string}` with normalized number and optional URL-escaped draft. No direct send. `internal/discussion/service.go -> normalizeWhatsAppPhone` `internal/discussion/service.go -> RecordWhatsAppIntent` `internal/platform/http/discussion_handler.go -> HandleWhatsAppIntent`
- Panel -> read conversation, select mentions and email notification, send with per-action ID, merge by message ID OR show failure. WhatsApp draft starts separate coordination. `web/src/components/response-discussion.tsx -> ResponseDiscussion`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/submissions/{sub_id}/discussion` | session + PermResponses | ?before, ?limit | 200 Thread | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/submissions/{sub_id}/discussion` `internal/platform/http/discussion_handler.go -> HandleGetDiscussion` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/actions` | session + PermResponses | DiscussionRequest | 200 ActionResult | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/actions` `internal/platform/http/discussion_handler.go -> HandleDiscussionAction` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/read` | session + PermResponses | — | 200 {ok} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/read` `internal/platform/http/discussion_handler.go -> HandleMarkDiscussionRead` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/whatsapp-intent` | session + PermResponses | {phone:string, target_name:string, message:string} | 200 {ok, link, phone} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/whatsapp-intent` `internal/platform/http/discussion_handler.go -> HandleWhatsAppIntent` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetDiscussion | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset or submission identifier<br>400 `INVALID_CURSOR` — Invalid pagination cursor | `internal/platform/http/discussion_handler.go -> HandleGetDiscussion` |
| HandleDiscussionAction | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset or submission identifier<br>400 `INVALID_BODY` — Invalid JSON body | `internal/platform/http/discussion_handler.go -> HandleDiscussionAction` |
| HandleMarkDiscussionRead | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset or submission identifier | `internal/platform/http/discussion_handler.go -> HandleMarkDiscussionRead` |
| HandleWhatsAppIntent | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset or submission identifier<br>400 `INVALID_BODY` — Invalid JSON body | `internal/platform/http/discussion_handler.go -> HandleWhatsAppIntent` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Mention` `{user_id?:string, officer_id?:string, name:string}` `internal/discussion/model.go -> Mention`
- `Message` `{id:UUID, submissionId:UUID, authorName:string, roleLabel?:string, kind?:string, body:string, mentions?:Mention[], metadata?:map[string]any, createdAt:timestamp}` `internal/discussion/model.go -> Message`
- `Capabilities` `{can_view_answers:boolean, can_read_thread:boolean, can_send_message:boolean, can_change_status:boolean, can_view_sensitive:boolean}` `internal/discussion/model.go -> Capabilities`
- `DiscussionRequest` `{body:string, status:string, expected_status:string, client_action_id:string, mentions?:Mention[], notify_emails?:boolean or null}` `internal/discussion/model.go -> DiscussionRequest`
- `ActionResult` `{message?:Message or null, status?:string, statusChanged:boolean, notifiedCount?:int, messages:Message[]}` `internal/discussion/model.go -> ActionResult`
- `Thread` `{messageTemplates:Template[], messages:Message[], capabilities:Capabilities, status:string, receipt:string, pageTitle:string, assignedOfficerId?:string, assignedOfficerName?:string, unreadCount:int, nextBefore:string or null}` `internal/discussion/service.go -> Thread`

## Owner decisions

- [LEGACY_QUIRK] Message replay retrieves the existing row yet proceeds to timeline, audit and notifications. Repeated sends can duplicate side effects. `internal/discussion/service.go -> applyAction`

## Acceptance scenarios

- [LOCK] [TICKETS-DISCUSSION-001](../fixtures/tickets-discussion.json) · Page size capped · `internal/discussion/service.go -> ParseLimit`
  - Given `{"fallback":50,"maximum":100}`
  - When `{"limit":101}`
  - Then `parsed` · result `{"limit":100}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-002](../fixtures/tickets-discussion.json) · Invalid timestamp cursor · `internal/platform/http/discussion_handler.go -> HandleGetDiscussion`
  - Given `{"session":true,"responses":true}`
  - When `{"before":"invalid"}`
  - Then `400` · result `{"code":"INVALID_CURSOR"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-003](../fixtures/tickets-discussion.json) · Status change rejected · `internal/discussion/service.go -> PerformAction`
  - Given `{"canRead":true,"canSend":true}`
  - When `{"status":"approved","body":"done","client_action_id":"A"}`
  - Then `422` · result `{"code":"VALIDATION_FAILED"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-004](../fixtures/tickets-discussion.json) · No thread access · `internal/discussion/service.go -> PerformAction`
  - Given `{"canRead":false}`
  - When `{"body":"hello","client_action_id":"A"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-005](../fixtures/tickets-discussion.json) · Duplicate target suppressed · `internal/discussion/service.go -> sanitizeMentions`
  - Given `{}`
  - When `{"mentions":[{"name":"Alpha","user_id":"A"},{"name":"Beta","user_id":"A"}]}`
  - Then `sanitized` · result `{"count":1}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-006](../fixtures/tickets-discussion.json) · Read watermark never decreases · `internal/discussion/store.go -> MarkRead`
  - Given `{"lastRead":20}`
  - When `{"at":12}`
  - Then `stored` · result `{"lastRead":20}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-007](../fixtures/tickets-discussion.json) · Normalize local phone · `internal/discussion/service.go -> normalizeWhatsAppPhone`
  - Given `{}`
  - When `{"phone":"0812-000-0000"}`
  - Then `normalized` · result `{"phone":"628120000000"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-008](../fixtures/tickets-discussion.json) · Mention notifications disabled · `internal/discussion/service.go -> applyAction`
  - Given `{"canRead":true,"canSend":true}`
  - When `{"body":"Ready","client_action_id":"A","notify_emails":false}`
  - Then `200` · result `{"statusChanged":false,"notifications":0}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/discussion/discussion_integration_test.go` | Primary 1-402 | Go checks · `TestIssueLinkReusesLiveToken`, `TestIssueLinkRequiresResponsesPermission`, `TestIssueLinkRejectsUnknownOfficer` |
| `internal/discussion/model.go` | Primary 1-179 | Domain rules · `Mention`, `Message`, `Token` |
| `internal/discussion/service.go` | Primary 1-494, 1040-1068, 1100-1203, 1331-1437 | Domain rules · `Viewer`, `Viewer.HasPermission`, `Viewer.IsAdmin` |
| `internal/discussion/service_test.go` | Primary 1-235 | Go checks · `TestResolveViewerPolicyOfficerWithoutProject`, `TestResolveViewerPolicyOfficerWithProjectAndApproval`, `TestResolveViewerPolicyNonOfficerNeedsApprove` |
| `internal/discussion/store.go` | Primary 1-124, 246-389, 501-513 | Persistence · `DBTX`, `Store`, `InternalMember` |
| `internal/platform/http/discussion_handler.go` | Primary 1-135, 169-218, 428-455, 604-624 | HTTP handling · `DiscussionHandler`, `NewDiscussionHandler`, `DiscussionHandler.SetRateLimiter` |
| `internal/platform/http/server.go` | Primary 395-398 · Context (tickets-discussion-access) 400-403, 408-410 | HTTP handling · `GET /api/v1/assets/{id}/submissions/{sub_id}/discussion`, `POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/actions`, `POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/read` |
| `migrations/000001_initial_schema.up.sql` | Primary 936-956 | Schema change · `submission_discussion_messages` |
| `web/src/components/response-discussion.tsx` | Primary 1-226, 229-251, 323-442, 551-630, 1083-1368 | User actions · `SubmissionClarification`, `ResponseDiscussionProps`, `ResponseDiscussion` |
| `web/src/lib/discussion-types.ts` | Context (tickets-discussion-access) 1-104 | Data types · `DiscussionMention`, `DiscussionMessage`, `DiscussionCapabilities` |

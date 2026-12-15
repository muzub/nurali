# Who can access a workspace, page or individual response

Tickets & officers · stage 6 · 15 files · 2736 LOC (2319 primary) · 4 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-details](response-details.md), [workspace-permissions](workspace-permissions.md)

## Behavior and critical flows [LOCK]

- Workspace, page and response GET require session AND responses. Workspace project_id optional UUID -> admins may select project OR default all nonarchived workspace projects. Others -> assigned projects, reject unassigned project 403 FORBIDDEN. Load scoped page IDs. `internal/platform/http/discussion_handler.go -> HandleWorkspaceAccessList` `internal/discussion/access.go -> viewerProjects` `internal/discussion/access.go -> workspaceAccessList`
- Page and response require authorized view of answers. Active roster officer matching viewer user UUID needs responses. Other readers need responses AND project access. Require page in workspace and response in scope. Page-level policy substitutes current approval for pinned approval. `internal/discussion/access.go -> pageAccessList` `internal/discussion/access.go -> responseAccessList` `internal/discussion/service.go -> ResolveViewerPolicy` `internal/discussion/service.go -> findOfficerByUser`
- Public GET requires valid discussion session, uses ONLY its workspace, asset and submission, limit 100. No public filter inputs. No-store. Invalid OR expired link -> 401 LINK_INVALID OR 410 LINK_EXPIRED. `internal/platform/http/discussion_handler.go -> HandlePublicAccessList` `internal/discussion/access.go -> PublicAccessList`

### Actor calculation

- List active internal members with responses in selected projects, then active user-linked officers with responses. Both SQL sets exclude admin and super_admin. Source workspace OR page, state active. Each row can view answers. Workspace row chat := approve AND project membership. Page officer chat := true. Status := approve AND project membership AND current approval AND published approval AND approval feature. Gate false in workspace-wide listing without page scope. `internal/discussion/store.go -> ListInternalResponseMembers` `internal/discussion/store.go -> ListOfficerMembers` `internal/discussion/access.go -> scopeActors` `internal/discussion/access.go -> gateEnabled`
- Active unlinked officers -> external source link. Group by lowercased trimmed email ELSE officer ID. Count roster entries. View and chat true, status false. Live := at least one matching unrevoked token expiring strictly after now for selected pages OR response. Page and workspace show active IF live ELSE link_required. Response omits nonlive actors. `internal/discussion/access.go -> externalGroupKey` `internal/discussion/access.go -> scopeActors` `internal/discussion/store.go -> ListLiveOfficerTokens` `internal/discussion/store.go -> ListLiveOfficerTokensForAssets`
- Internal query -> optional q:string trimmed case-insensitive substring of name OR role, kind:string exact internal OR external, capability:string view OR chat OR status, unknown capability does not filter. limit:int defaults 100, maximum 200. after:string unpadded base64url of nonnegative decimal offset. Invalid cursor -> 422 VALIDATION_FAILED. `internal/platform/http/discussion_handler.go -> HandleWorkspaceAccessList` `internal/platform/http/discussion_handler.go -> HandlePageAccessList` `internal/platform/http/discussion_handler.go -> HandleResponseAccessList` `internal/discussion/access.go -> buildAccessList` `internal/platform/http/discussion_handler.go -> respondDiscussionError`
- Stable sort internal first -> lowercase name -> role label. total=filtered count. offset=min(decoded offset OR 0,total). Slice up to limit. next_cursor=encode(offset+limit) ONLY IF more ELSE null. Return 200 AccessList. Missing resource -> 404 NOT_FOUND, unavailable -> 503 DISCUSSION_UNAVAILABLE, unexpected -> 500 DISCUSSION_FAILED. `internal/discussion/access.go -> buildAccessList` `internal/platform/http/discussion_handler.go -> respondDiscussionError`
- Access sheet -> search, select actor kind and capability -> inspect display name, role, source and privileges for selected scope. `web/src/components/access-list-sheet.tsx -> AccessListSheet` `web/src/components/access-list-sheet.tsx -> AccessRow`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/access` | session + PermResponses | ?q, ?kind, ?capability, ?limit, ?after | 200 AccessList | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/access` `internal/platform/http/discussion_handler.go -> HandlePageAccessList` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/submissions/{sub_id}/access` | session + PermResponses | ?q, ?kind, ?capability, ?limit, ?after | 200 AccessList | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/submissions/{sub_id}/access` `internal/platform/http/discussion_handler.go -> HandleResponseAccessList` |
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/pages-responses/access` | session + PermResponses | ?q, ?kind, ?capability, ?limit, ?after, ?project_id | 200 AccessList | `internal/platform/http/server.go -> GET /api/v1/workspace/pages-responses/access` `internal/platform/http/discussion_handler.go -> HandleWorkspaceAccessList` |
| [LOCK] `GET /api/v1/public/discussion-access/access` | discussion session | — | 200 AccessList | `internal/platform/http/server.go -> GET /api/v1/public/discussion-access/access` `internal/platform/http/discussion_handler.go -> HandlePublicAccessList` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePageAccessList | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions for this operation<br>400 `INVALID_ID` — Invalid asset identifier | `internal/platform/http/discussion_handler.go -> HandlePageAccessList` |
| HandleResponseAccessList | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions for this operation<br>400 `INVALID_ID` — Invalid asset or submission identifier | `internal/platform/http/discussion_handler.go -> HandleResponseAccessList` |
| HandleWorkspaceAccessList | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions for this operation<br>400 `INVALID_ID` — Invalid project identifier | `internal/platform/http/discussion_handler.go -> HandleWorkspaceAccessList` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `AccessCapabilities` `{view_answers:boolean, send_message:boolean, change_status:boolean}` `internal/discussion/access.go -> AccessCapabilities`
- `AccessActor` `{display_name:string, role_label:string, kind:string, source:string, access_state:string, capabilities:AccessCapabilities, page_count?:int}` `internal/discussion/access.go -> AccessActor`
- `AccessList` `{scope:string, total:int, actors:AccessActor[], next_cursor:string or null}` `internal/discussion/access.go -> AccessList`

## Owner decisions

- [LEGACY_QUIRK] Workspace and page actor rows accumulate independently. A project member on the officer roster can appear twice. `internal/discussion/access.go -> scopeActors`
- [LEGACY_QUIRK] A live external response actor passes inclusion but retains link_required. Only the non-response branch flips access_state to active. `internal/discussion/access.go -> scopeActors`

## Acceptance scenarios

- [LOCK] [TICKETS-DISCUSSION-ACCESS-001](../fixtures/tickets-discussion-access.json) · Reject unassigned project · `internal/discussion/access.go -> viewerProjects`
  - Given `{"admin":false,"assigned":["P"]}`
  - When `{"project_id":"Q"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-ACCESS-002](../fixtures/tickets-discussion-access.json) · Roster officer outside project · `internal/discussion/service.go -> ResolveViewerPolicy`
  - Given `{"activeOfficer":true,"responses":true,"project":false}`
  - When `{"view":true}`
  - Then `policy` · result `{"canView":true,"canChat":true,"canChangeStatus":false}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-ACCESS-003](../fixtures/tickets-discussion-access.json) · Cursor for additional row · `internal/discussion/access.go -> buildAccessList`
  - Given `{"filteredCount":2}`
  - When `{"limit":1}`
  - Then `200` · result `{"total":2,"next_cursor":"MQ"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-ACCESS-004](../fixtures/tickets-discussion-access.json) · Reject negative cursor · `internal/discussion/access.go -> buildAccessList`
  - Given `{"filteredCount":2}`
  - When `{"after":"LTE"}`
  - Then `422` · result `{"code":"VALIDATION_FAILED"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-ACCESS-005](../fixtures/tickets-discussion-access.json) · Offset beyond available rows · `internal/discussion/access.go -> buildAccessList`
  - Given `{"filteredCount":1}`
  - When `{"after":"Mw"}`
  - Then `200` · result `{"actors":[],"next_cursor":null}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-ACCESS-006](../fixtures/tickets-discussion-access.json) · External without grant absent on response · `internal/discussion/access.go -> scopeActors`
  - Given `{"responseOnly":true,"activeOfficer":true}`
  - When `{"hasLiveToken":false}`
  - Then `project` · result `{"included":false}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-ACCESS-007](../fixtures/tickets-discussion-access.json) · Workspace list has no status gate · `internal/discussion/access.go -> gateEnabled`
  - Given `{"page":null,"scope":null}`
  - When `{"check":true}`
  - Then `policy` · result `{"enabled":false}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-ACCESS-008](../fixtures/tickets-discussion-access.json) · Malformed identifier at GET /api/v1/assets/{id}/access · `internal/platform/http/discussion_handler.go -> HandlePageAccessList`
  - Given `{"access":"authorized"}`
  - When `{"operation":"GET /api/v1/assets/{id}/access","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/discussion/access.go` | Primary 1-472 | Domain rules · `AccessCapabilities`, `AccessActor`, `AccessList` |
| `internal/discussion/service.go` | Primary 495-628 | Domain rules · `Service.loadScope`, `ResolveViewerPolicy`, `approvalGate` |
| `internal/discussion/store.go` | Primary 125-245, 521-736 | Persistence · `SQLStore.LoadPageContext`, `parseOfficers`, `SQLStore.LoadSubmissionScope` |
| `internal/platform/http/discussion_handler.go` | Primary 219-324, 481-498 · Context (tickets-discussion) 1-135, 169-218, 428-455, 604-624 | HTTP handling · `DiscussionHandler.HandleWorkspaceAccessList`, `DiscussionHandler.HandlePageAccessList`, `DiscussionHandler.HandleResponseAccessList` |
| `internal/platform/http/discussion_handler_integration_test.go` | Primary 1-294 | Go checks · `TestDiscussionHTTPThreadAndLink`, `TestDiscussionHTTPPublicExchangeAndActions`, `TestDiscussionHTTPAccessListScopes` |
| `internal/platform/http/server.go` | Primary 400-403, 408-410 · Context (tickets-discussion) 395-398 | HTTP handling · `GET /api/v1/assets/{id}/access`, `GET /api/v1/assets/{id}/submissions/{sub_id}/access`, `GET /api/v1/workspace/pages-responses/access` |
| `migrations/000006_response_delegation_and_staff_chat.up.sql` | Primary 1-35 | Schema change · `submission_discussion_messages`, `idx_submission_discussion_messages_ws_sub_created`, `submission_discussion_reads` |
| `web/src/components/access-list-sheet.tsx` | Primary 1-212 | User actions · `AccessScope`, `AccessListSheetProps`, `AccessListSheet` |
| `web/src/components/page-response-insights.tsx` | Primary 391-397 | User actions · `isDiscussionParticipant`, `isOfficer` |
| `web/src/lib/discussion-api.ts` | Primary 1-155 | Client API · `loadDiscussionThread`, `sendDiscussionAction`, `issueDiscussionLink` |
| `web/src/lib/discussion-types.ts` | Primary 1-104 | Data types · `DiscussionMention`, `DiscussionMessage`, `DiscussionCapabilities` |
| `web/tests/backend/delegation-and-chat.spec.ts` | Primary 1-183 | Browser scenarios · `response delegation, recap modal, @mention staff chat, deep-link, and bulk reassign` |
| `web/tests/backend/discussion-chat-log.spec.ts` | Primary 1-116 | Browser scenarios · `discussion and chat log`, `an officer opens the bearer link, replies, and the internal panel shows the message`, `the people with access list omits administrators and never exposes an email` |
| `web/tests/backend/discussion-layout.spec.ts` | Primary 1-139 | Browser scenarios · `external officers can use templates and chat without acquiring status permission`, `discussionFixture`, `controlledTemplates` |
| `internal/discussion/model.go` | Context (tickets-discussion) 1-179 | Domain rules · `Mention`, `Message`, `Token` |

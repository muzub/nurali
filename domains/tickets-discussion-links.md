# Officer discussion invitations, browser sessions and public conversation

Tickets & officers · stage 6 · 17 files · 2700 LOC (2024 primary) · 5 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [tickets-discussion](tickets-discussion.md)

## Behavior and critical flows [LOCK]

- Authorized issuer -> authenticated POST with responses AND approve, project access, scoped page + response UUIDs and `{page_officer_id:string}` trimmed, nonempty and present on active roster. Require key ring and public base URL. Respond 200 `{pageOfficerId:string,link:string,expiresAt:timestamp,reused:boolean}`. Blank ID -> 422 VALIDATION_FAILED, denied -> 403 FORBIDDEN, unavailable configuration -> 503 DISCUSSION_UNAVAILABLE. `internal/platform/http/discussion_handler.go -> HandleDiscussionLink` `internal/discussion/service.go -> IssueLink` `internal/discussion/service.go -> buildLink` `internal/platform/http/discussion_handler.go -> respondDiscussionError`
- Per submission + officer load unrevoked grant. IF unexpired AND decryptable THEN reuse original and expiry. ELSE revoke existing and issue unpadded base64url(32 random bytes), store hex SHA256 hash plus encrypted value, expiry=now+14 days. Construct public discussion route. Send email IF officer has address, record issuance. `internal/discussion/service.go -> issueToken` `internal/discussion/store.go -> LoadActiveTokenForOfficer` `internal/discussion/crypto.go -> GenerateToken` `internal/discussion/crypto.go -> HashToken` `internal/discussion/crypto.go -> Seal` `internal/discussion/service.go -> IssueLink` `internal/discussion/model.go -> DefaultTokenTTL`
- Automatic delivery -> optional on-duty filter then require active roster entry with same ID AND case-insensitive email. Deterministic email UUID from submission namespace and `discussion-email:{officerID}`. Skip inactive OR unmatched recipients. `internal/discussion/service.go -> IssueResponseDiscussionLinks`

### Temporary access

- Public exchange POST `{token:string}` -> trim, hash, load live grant, reload workspace, page and response and resolve current officer policy. Session value=unpadded base64url(32 random bytes). Replace prior session hash, expiry=now+12h. CSRF=unpadded base64url(HMAC-SHA256 with active key over `tautan-discussion:csrf:` + sessionHash). Return 200 `{success:true,csrf_token:string,expiresAt:timestamp}`. `internal/discussion/service.go -> Exchange` `internal/discussion/crypto.go -> GenerateSession` `internal/discussion/service.go -> csrfToken` `internal/discussion/crypto.go -> Derive` `internal/discussion/model.go -> DefaultSessionTTL` `internal/platform/http/discussion_handler.go -> HandlePublicExchange`
- Cookie `__Host-tautan_discussion` in secure mode, `tautan_discussion` otherwise. Path root, HttpOnly, SameSite=Lax, Secure in secure mode. Context GET, action POST and logout POST require current cookie. Actions AND logout also require trimmed X-CSRF-Token equal to session value, else 403 CSRF_ERROR. Successful responses no-store. `internal/platform/http/discussion_handler.go -> cookieName` `internal/platform/http/discussion_handler.go -> setSessionCookie` `internal/platform/http/discussion_handler.go -> publicSession` `internal/platform/http/discussion_handler.go -> validateCSRF` `internal/platform/http/discussion_handler.go -> HandlePublicAction` `internal/platform/http/discussion_handler.go -> HandlePublicLogout`
- Resolve each session -> hash lookup, reject missing OR revoked 401 LINK_INVALID. IF now >= token expiry OR session expiry THEN 410 LINK_EXPIRED. Reload scope and roster policy then touch usage. Exchange and action individually rate limited when configured to 30 per IP per minute, 429 RATE_LIMITED or 503 RATE_LIMITER_UNAVAILABLE. `internal/discussion/service.go -> ResolveSession` `internal/discussion/model.go -> IsTokenExpired` `internal/discussion/model.go -> IsSessionExpired` `internal/platform/http/discussion_handler.go -> allowRateLimit` `internal/platform/http/discussion_handler.go -> respondPublicDiscussionError`
- External recipient -> view answers, read and send only. Linked member -> require active membership. Active user-linked officer needs responses to view, read and send, otherwise require project membership plus responses for viewing and additionally approve for chat. Status capability requires project, responses, approve, enabled approval feature and current plus pinned approval. Sensitive visibility requires sensitive. Capabilities `{can_view_answers:boolean,can_read_thread:boolean,can_send_message:boolean,can_change_status:boolean,can_view_sensitive:boolean}`. Denied -> 403 FORBIDDEN, invalid action -> 422 VALIDATION_FAILED, unavailable -> 503 DISCUSSION_UNAVAILABLE, other errors -> 500 DISCUSSION_FAILED. `internal/discussion/service.go -> Exchange` `internal/discussion/service.go -> ResolveSession` `internal/discussion/model.go -> Capabilities` `internal/platform/http/discussion_handler.go -> respondPublicDiscussionError`
- Context GET -> 200 PublicContext with discussion_reply templates `{id:string,group:string,name:string,subject:string,body:string}`, latest 100 messages, oldest timestamp and UUID separated by vertical bar as next_before when nonempty. Iterate pinned fields, skip absent answers and files, redact PIN and sensitive without permission as `[REDACTED]`. `internal/discussion/service.go -> BuildPublicContext` `internal/platform/http/discussion_handler.go -> publicAnswers` `internal/platform/http/discussion_handler.go -> HandlePublicContext`
- Action POST requires can_send_message, `{body:string,client_action_id:string,status?:string,expected_status?:string,mentions?:Mention[],notify_emails?:boolean or null}`. Trim body and action ID -> 1..5000 and 1..100 bytes. Reject nonblank status. 200 `{message?:Message,status?:string,statusChanged:boolean,notifiedCount?:int,messages:Message[]}`. Mention `{name:string,user_id?:string,officer_id?:string}`. Message `{id:UUID,submissionId:UUID,authorName:string,roleLabel?:string,kind?:string,body:string,mentions?:Mention[],metadata?:map[string]any,createdAt:timestamp}`. `internal/platform/http/discussion_handler.go -> HandlePublicAction` `internal/discussion/model.go -> DiscussionRequest` `internal/discussion/model.go -> ActionResult` `internal/discussion/model.go -> Message` `internal/discussion/model.go -> Mention`
- Logout without body -> clear server session AND expire browser cookie -> 200 `{success:true}`. [INTENTIONAL_RULE] Original invitation remains exchangeable until revoked OR expired. Landing exchanges link, removes raw token from history, loads context, offers template and message controls when allowed, retry on temporary failure. `internal/discussion/service.go -> Logout` `internal/platform/http/discussion_handler.go -> HandlePublicLogout` `web/src/views/discussion-landing.tsx -> DiscussionLanding`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/links` | session + PermResponses AND PermApprove | {page_officer_id:string} | 200 {pageOfficerId, link, expiresAt, reused} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/links` `internal/platform/http/discussion_handler.go -> HandleDiscussionLink` |
| [LOCK] `POST /api/v1/public/discussion-access/exchange` | invitation token | {token:string} | 200 {success, csrf_token, expiresAt} | `internal/platform/http/server.go -> POST /api/v1/public/discussion-access/exchange` `internal/platform/http/discussion_handler.go -> HandlePublicExchange` |
| [LOCK] `GET /api/v1/public/discussion-access/context` | discussion session | — | 200 PublicContext | `internal/platform/http/server.go -> GET /api/v1/public/discussion-access/context` `internal/platform/http/discussion_handler.go -> HandlePublicContext` |
| [LOCK] `POST /api/v1/public/discussion-access/actions` | discussion session + X-CSRF-Token | DiscussionRequest | 200 ActionResult | `internal/platform/http/server.go -> POST /api/v1/public/discussion-access/actions` `internal/platform/http/discussion_handler.go -> HandlePublicAction` |
| [LOCK] `POST /api/v1/public/discussion-access/logout` | discussion session + X-CSRF-Token | — | 200 {success} | `internal/platform/http/server.go -> POST /api/v1/public/discussion-access/logout` `internal/platform/http/discussion_handler.go -> HandlePublicLogout` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleDiscussionLink | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset or submission identifier<br>400 `INVALID_BODY` — Invalid JSON body | `internal/platform/http/discussion_handler.go -> HandleDiscussionLink` |
| HandlePublicExchange | 400 `INVALID_BODY` — Invalid JSON body | `internal/platform/http/discussion_handler.go -> HandlePublicExchange` |
| HandlePublicAction | 403 `CSRF_ERROR` — Missing or invalid CSRF token<br>400 `INVALID_BODY` — Invalid JSON body | `internal/platform/http/discussion_handler.go -> HandlePublicAction` |
| HandlePublicLogout | 403 `CSRF_ERROR` — Missing or invalid CSRF token | `internal/platform/http/discussion_handler.go -> HandlePublicLogout` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `IssuedLink` `{officerId:string, link:string, expiresAt:timestamp, reused:boolean}` `internal/discussion/service.go -> IssuedLink`
- `PublicContext` `{reply_templates:Template[], page:PublicPageInfo, response:PublicResponse, viewer:PublicViewer, capabilities:Capabilities, csrf_token:string, messages:Message[], next_before:string or null}` `internal/discussion/service.go -> PublicContext`
- `PublicPageInfo` `{title:string, receipt:string}` `internal/discussion/service.go -> PublicPageInfo`
- `PublicResponse` `{status:string, answers:PublicAnswer[]}` `internal/discussion/service.go -> PublicResponse`
- `PublicAnswer` `{field_id:string, label:string, type:string, value:any}` `internal/discussion/service.go -> PublicAnswer`
- `PublicViewer` `{name:string, role_label:string, is_external:boolean}` `internal/discussion/service.go -> PublicViewer`
- `DiscussionRequest` `{body:string, status:string, expected_status:string, client_action_id:string, mentions?:Mention[], notify_emails?:boolean or null}` `internal/discussion/model.go -> DiscussionRequest`

## Owner decisions

- [LEGACY_QUIRK] Context loads messages and replies using a resolved session without separately checking can_read_thread or can_view_answers in the context builder. Failed answer lookup silently leaves answers unset. Verify behavior after a role loses responses. `internal/discussion/service.go -> BuildPublicContext` `internal/platform/http/discussion_handler.go -> HandlePublicContext`

## Acceptance scenarios

- [LOCK] [TICKETS-DISCUSSION-LINKS-001](../fixtures/tickets-discussion-links.json) · Healthy grant reused · `internal/discussion/service.go -> issueToken`
  - Given `{"existing":true,"expired":false,"decryptable":true}`
  - When `{"issue":true}`
  - Then `success` · result `{"reused":true}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-LINKS-002](../fixtures/tickets-discussion-links.json) · Issuer outside project · `internal/discussion/service.go -> IssueLink`
  - Given `{"responses":true,"approve":true,"project":false}`
  - When `{"page_officer_id":"officer1"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-LINKS-003](../fixtures/tickets-discussion-links.json) · Empty roster identifier · `internal/discussion/service.go -> IssueLink`
  - Given `{"authorized":true}`
  - When `{"page_officer_id":"   "}`
  - Then `422` · result `{"code":"VALIDATION_FAILED"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-LINKS-004](../fixtures/tickets-discussion-links.json) · Expired at exact boundary · `internal/discussion/service.go -> Exchange`
  - Given `{"expiresAt":100}`
  - When `{"now":100}`
  - Then `410` · result `{"code":"LINK_EXPIRED"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-LINKS-005](../fixtures/tickets-discussion-links.json) · Revoked session · `internal/discussion/service.go -> ResolveSession`
  - Given `{"revoked":true}`
  - When `{"cookiePresent":true}`
  - Then `401` · result `{"code":"LINK_INVALID"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-LINKS-006](../fixtures/tickets-discussion-links.json) · No CSRF token · `internal/platform/http/discussion_handler.go -> HandlePublicAction`
  - Given `{"sessionValid":true}`
  - When `{"csrfPresent":false}`
  - Then `403` · result `{"code":"CSRF_ERROR"}` · effects `[]`
- [LOCK] [TICKETS-DISCUSSION-LINKS-007](../fixtures/tickets-discussion-links.json) · Sign out of valid session · `internal/platform/http/discussion_handler.go -> HandlePublicLogout`
  - Given `{"sessionValid":true}`
  - When `{"csrfMatches":true}`
  - Then `200` · result `{"success":true,"cookieExpired":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/asset/service.go` | Primary 248-287 | Domain rules · `DiscussionRevoker`, `RosterPropagator`, `Service.SetDiscussionRevoker` |
| `internal/discussion/audit_auto_delivery_integration_test.go` | Primary 1-82 | Go checks · `TestAutomaticDiscussionIntentRetriesWithoutDuplicateEmail`, `noSend`, `noSend.SendRawEmail` |
| `internal/discussion/crypto.go` | Primary 1-213 | Domain rules · `HashToken`, `GenerateToken`, `GenerateSession` |
| `internal/discussion/crypto_test.go` | Primary 1-113 | Go checks · `TestKeyRingSealAndOpen`, `TestKeyRingDecryptsPreviousKey`, `TestKeyRingRejectsUnknownKey` |
| `internal/discussion/discussion_smtp_integration_test.go` | Primary 1-214 | Go checks · `TestDiscussionEmailDeliveryToLocalSMTP`, `capturedMessage`, `searchMailbox` |
| `internal/discussion/service.go` | Primary 629-1039, 1069-1099, 1204-1330 | Domain rules · `IssuedLink`, `Service.IssueLink`, `issuedToken` |
| `internal/discussion/store.go` | Primary 390-500, 514-520 | Persistence · `SQLStore.LoadTokenByHash`, `SQLStore.LoadTokenBySessionHash`, `SQLStore.LoadActiveTokenForOfficer` |
| `internal/platform/http/discussion_handler.go` | Primary 136-168, 380-427, 456-480, 499-603, 625-646 · Context (tickets-discussion) 1-135, 169-218, 428-455, 604-624 | HTTP handling · `DiscussionHandler.HandleDiscussionLink`, `DiscussionHandler.HandlePublicExchange`, `DiscussionHandler.HandlePublicContext` |
| `internal/platform/http/server.go` | Primary 399, 404-407 · Context (tickets-discussion) 395-398 | HTTP handling · `POST /api/v1/assets/{id}/submissions/{sub_id}/discussion/links`, `POST /api/v1/public/discussion-access/exchange`, `GET /api/v1/public/discussion-access/context` |
| `internal/submission/service.go` | Primary 488-514 | Domain rules · `Service.publishDiscussionLinks` |
| `migrations/000001_initial_schema.up.sql` | Primary 957-978 | Schema change · `submission_discussion_tokens` |
| `web/src/views/discussion-landing.css` | Primary 1-72 | Layout · `.discussion-page`, `.discussion-page-body`, `.discussion-layout` |
| `web/src/views/discussion-landing.tsx` | Primary 1-292 | Screen · `DiscussionLanding`, `load`, `run` |
| `web/tests/discussion-routes.test.ts` | Primary 1-24 | Client checks · `the discussion link route is a public application route`, `the discussion route keeps working after the token is removed from the address bar`, `the discussion route never requires a private workspace` |
| `internal/discussion/model.go` | Context (tickets-discussion) 1-179 | Domain rules · `Mention`, `Message`, `Token` |
| `web/src/lib/discussion-api.ts` | Context (tickets-discussion-access) 1-155 | Client API · `loadDiscussionThread`, `sendDiscussionAction`, `issueDiscussionLink` |
| `web/src/lib/discussion-types.ts` | Context (tickets-discussion-access) 1-104 | Data types · `DiscussionMention`, `DiscussionMessage`, `DiscussionCapabilities` |

# Delegate and reassign response reviews

Tickets & officers · stage 6 · 16 files · 2431 LOC (1350 primary) · 3 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [officer-assignment-sla](officer-assignment-sla.md)

## Behavior and critical flows [LOCK]

- Authenticated staff need responses AND approve. Require active membership and user in a non-sample workspace. Check a supplied session against the actor and workspace, unrevoked and unexpired. Bulk writes additionally require admin OR super_admin. Super administrators bypass the two grants. `internal/platform/http/server.go -> HandleBulkReassign` `internal/responsequery/delegation.go -> ListEligibleAssignees` `internal/responsequery/delegation.go -> ReassignSubmissions`
- GET -> asset path ID first, ELSE optional asset_id query, ELSE workspace. Page lookup requires enabled pages, active page with draft, unarchived project and actor project access. Return `{assignees:ReviewAssignee[]}`. Candidate -> active user and membership with both grants OR super_admin. Scoped projects require project assignment UNLESS admin OR super_admin. Sort by active queue then name ascending. Queue = count assigned by user UUID in scope excluding approved and rejected. `internal/platform/http/submission_handler_review.go -> HandleListEligibleAssignees` `internal/responsequery/delegation.go -> ListEligibleAssignees` `internal/responsequery/delegation.go -> resolveDelegateTargetTx`
- ReviewAssignee fields used by the service -> UserID UUID, Name/Email/Phone/RoleLabel strings, ActiveQueue integer, OfficerID string and OnDuty boolean. Match an active draft officer by user ID OR, ONLY IF officer has no user ID, case-insensitive nonempty email. Schedule annotates eligibility. ReviewNotification -> Recipient, Status, Reason strings. `internal/responsequery/delegation.go -> ListEligibleAssignees` `internal/responsequery/delegation.go -> matchOfficerSchedule` `internal/responsequery/delegation.go -> recordDelegationSideEffectsTx`

### Handoff

- Reviewer opens Delegate -> choose team member -> enter handoff note -> confirm -> completion recap with email state and WhatsApp draft action -> Done -> Team Chat handoff. Chat defaults on. Insert a handoff mentioning target, deduplicated by submission, actor key and handoff-revision. Notification defaults on, record skipped for disabled, current actor or missing usable email, ELSE enqueue in transaction. `web/tests/backend/delegation-and-chat.spec.ts -> test` `internal/responsequery/delegation.go -> recordDelegationSideEffectsTx`

### Bulk transaction and publication

- POST BulkReassignRequest -> BulkReassignResult. Trim reason and source. Reason >2000 bytes -> 422 INVALID_REVIEW. Missing both selectors, >200 explicit IDs, invalid submission/asset UUID, invalid or zero target UUID, inactive or ineligible target -> 422 INVALID_DELEGATE. `internal/platform/http/submission_handler_review.go -> HandleBulkReassign` `internal/responsequery/delegation.go -> ReassignSubmissions` `internal/responsequery/delegation.go -> resolveDelegateTargetTx`
- Explicit IDs take precedence over source officer. Apply optional asset filter, workspace, active asset, non-anonymized and review stage outside approved/rejected. Lock in ascending submission ID order. IF project archived OR target lacks project -> roll back whole batch with 422 INVALID_DELEGATE. Already assigned to target -> increment skipped only. Filtered-out rows count toward neither counter. `internal/responsequery/delegation.go -> ReassignSubmissions`
- Else replace assigned ID, name, email and timestamp, set updated_at, advance blank OR received to in_review, preserve other stages. Increment revision, append reassignment history with actor, source, target, bulk and reason. Default post_to_team_chat and notify_assignee true. Write chat when enabled, audit and enqueue one summary with first 10 receipts plus overflow count ONLY IF changed >0 AND notify AND target differs from actor AND email contains at sign. Commit before returning counts, pre-change target and notification results. `internal/responsequery/delegation.go -> ReassignSubmissions`
- Publish version >1 -> diff previous active officer IDs and user IDs against current active keys. For open non-anonymized responses assigned to removed keys, lock by ID and choose first eligible active linked replacement OR clear assignment including assigned_at. Preserve stage, increment revision, append timeline and system chat, audit, queue summary for replacement with usable email. `internal/responsequery/delegation.go -> PropagatePageRoster`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/eligible-assignees` | session + PermResponses / PermApprove | ?asset_id | 200 {assignees} | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/eligible-assignees` `internal/platform/http/submission_handler_review.go -> HandleListEligibleAssignees` |
| [REDESIGN_CANDIDATE] `GET /api/v1/submissions/eligible-assignees` | session + PermResponses / PermApprove | ?asset_id | 200 {assignees} | `internal/platform/http/server.go -> GET /api/v1/submissions/eligible-assignees` `internal/platform/http/submission_handler_review.go -> HandleListEligibleAssignees` |
| [REDESIGN_CANDIDATE] `POST /api/v1/submissions/reassign` | session + PermResponses / PermApprove | BulkReassignRequest | 200 res | `internal/platform/http/server.go -> POST /api/v1/submissions/reassign` `internal/platform/http/submission_handler_review.go -> HandleBulkReassign` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListEligibleAssignees | 401 `UNAUTHORIZED` — Authentication required<br>503 `REVIEW_UNAVAILABLE` — Reviewer lookup requires the database service.<br>400 `INVALID_ID` — Invalid asset UUID<br>403 `FORBIDDEN` — You do not have approval access for this scope.<br>503 `QUERY_FAILED` — Unable to load eligible reviewers. | `internal/platform/http/submission_handler_review.go -> HandleListEligibleAssignees` |
| HandleBulkReassign | 401 `UNAUTHORIZED` — Authentication required<br>503 `REVIEW_UNAVAILABLE` — Bulk reassignment requires the database service.<br>400 `INVALID_BODY` — Invalid JSON body<br>403 `FORBIDDEN` — Only administrators with approval access can bulk reassign responses.<br>503 `REASSIGN_FAILED` — Bulk reassignment could not be completed. | `internal/platform/http/submission_handler_review.go -> HandleBulkReassign` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `BulkReassignRequest` `{asset_id?:string, from_officer_id?:string, submission_ids?:string[], to_user_id:string, reason:string, notify_assignee?:boolean or null, post_to_team_chat?:boolean or null}` `internal/responsequery/delegation.go -> BulkReassignRequest`
- `BulkReassignResult` `{reassigned_count:int, skipped_count:int, target:ReviewAssignee, notifications?:ReviewNotification[]}` `internal/responsequery/delegation.go -> BulkReassignResult`

## Owner decisions

- [LEGACY_QUIRK] The separate claim write sets officer ID/name and appends claimed history without comparing existing ownership or updating review revision. A zero workspace ID bypasses workspace filtering there. `internal/submission/store_submissions.go -> ClaimSubmission`

## Acceptance scenarios

- [LOCK] [OFFICER-REASSIGNMENT-001](../fixtures/officer-reassignment.json) · Initial assignment advances stage · `internal/responsequery/delegation.go -> ReassignSubmissions`
  - Given `{"admin":true,"eligible":true,"stage":"received","revision":2}`
  - When `{"matchingRows":1,"notify_assignee":false}`
  - Then `200` · result `{"reassigned_count":1,"skipped_count":0,"stage":"in_review","revision":3}` · effects `[]`
- [LOCK] [OFFICER-REASSIGNMENT-002](../fixtures/officer-reassignment.json) · Reject missing selector · `internal/responsequery/delegation.go -> ReassignSubmissions`
  - Given `{"admin":true}`
  - When `{"submission_ids":[],"from_officer_id":""}`
  - Then `422` · result `{"code":"INVALID_DELEGATE"}` · effects `[]`
- [LOCK] [OFFICER-REASSIGNMENT-003](../fixtures/officer-reassignment.json) · Reason byte bound · `internal/responsequery/delegation.go -> ReassignSubmissions`
  - Given `{"admin":true}`
  - When `{"reasonBytes":2001}`
  - Then `422` · result `{"code":"INVALID_REVIEW"}` · effects `[]`
- [LOCK] [OFFICER-REASSIGNMENT-004](../fixtures/officer-reassignment.json) · Nonadmin reviewer · `internal/responsequery/delegation.go -> ReassignSubmissions`
  - Given `{"role":"reviewer","grants":["approve","responses"]}`
  - When `{"from_officer_id":"A"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [OFFICER-REASSIGNMENT-005](../fixtures/officer-reassignment.json) · One inaccessible project cancels batch · `internal/responsequery/delegation.go -> ReassignSubmissions`
  - Given `{"admin":true,"matchingRows":2}`
  - When `{"targetHasProject":[true,false]}`
  - Then `422` · result `{"code":"INVALID_DELEGATE","committedRows":0}` · effects `[]`
- [LOCK] [OFFICER-REASSIGNMENT-006](../fixtures/officer-reassignment.json) · Final response excluded · `internal/responsequery/delegation.go -> ReassignSubmissions`
  - Given `{"admin":true,"eligible":true,"stage":"approved"}`
  - When `{"matchingIDs":1}`
  - Then `200` · result `{"reassigned_count":0,"skipped_count":0}` · effects `[]`
- [LOCK] [OFFICER-REASSIGNMENT-007](../fixtures/officer-reassignment.json) · Same target · `internal/responsequery/delegation.go -> ReassignSubmissions`
  - Given `{"admin":true,"eligible":true,"stage":"in_review"}`
  - When `{"sameOfficer":true}`
  - Then `200` · result `{"reassigned_count":0,"skipped_count":1}` · effects `[]`
- [LOCK] [OFFICER-REASSIGNMENT-008](../fixtures/officer-reassignment.json) · Missing authenticated principal at GET /api/v1/assets/{id}/eligible-assignees · `internal/platform/http/submission_handler_review.go -> HandleListEligibleAssignees`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/assets/{id}/eligible-assignees"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/delegation_handler_test.go` | Primary 1-163 | Go checks · `TestDelegationAndStaffChatHTTPEndpoints` |
| `internal/platform/http/server.go` | Primary 370-372 | HTTP handling · `GET /api/v1/assets/{id}/eligible-assignees`, `GET /api/v1/submissions/eligible-assignees`, `POST /api/v1/submissions/reassign` |
| `internal/platform/http/submission_handler_review.go` | Primary 225-301 | HTTP handling · `SubmissionHandler.HandleListEligibleAssignees`, `SubmissionHandler.HandleBulkReassign` |
| `internal/responsequery/delegation.go` | Primary 1-782 | Domain rules · `BulkReassignRequest`, `BulkReassignResult`, `resolveDelegateTargetTx` |
| `internal/responsequery/delegation_test.go` | Primary 1-227 | Go checks · `TestDelegationLifecycleBulkReassignAndRosterPropagation` |
| `internal/responsequery/eligibility.go` | Primary 1-49 | Domain rules · `protectedEligibility` |
| `internal/submission/service.go` | Primary 953-956 | Domain rules · `Service.ClaimSubmission` |
| `internal/submission/store_submissions.go` | Primary 357-377, 834-857 | Persistence · `MemoryStore.ClaimSubmission`, `SQLStore.ClaimSubmission` |
| `internal/asset/model.go` | Context (officer-assignment-sla) 292-305 | Domain rules · `PageOfficer` |
| `internal/notification/assignment.go` | Context (officer-assignment-sla) 1-136 | Domain rules · `SelectRoundRobinOfficer`, `SLACheckResult`, `CheckSubmissionSLA` |
| `internal/submission/model.go` | Context (officer-assignment-sla) 148-163 | Domain rules · `ComputeSLAStatus` |
| `web/src/components/access-list-sheet.tsx` | Context (tickets-discussion-access) 1-212 | User actions · `AccessScope`, `AccessListSheetProps`, `AccessListSheet` |
| `web/src/components/page-officers-panel.tsx` | Context (officer-assignment-sla) 1-261 | User actions · `PageOfficersPanelProps`, `PageOfficersPanel`, `updateOfficers` |
| `web/src/lib/assignment-sla.ts` | Context (officer-assignment-sla) 1-219 | Client rules · `SlaCalculation`, `selectRoundRobinOfficer`, `computeSlaStatus` |
| `web/src/lib/go-api.ts` | Context (officer-assignment-sla) 861-868, 876-907 | Client API · `loadGoTicketSLACalendar`, `saveGoTicketSLACalendar`, `loadGoEligibleAssignees` |
| `web/tests/backend/delegation-and-chat.spec.ts` | Context (tickets-discussion-access) 1-183 | Browser scenarios · `response delegation, recap modal, @mention staff chat, deep-link, and bulk reassign` |

# Evidence-based review, delegation and final decisions

Submissions & reviews · stage 5 · 22 files · 2990 LOC (2853 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-workflow](submission-workflow.md)

## Behavior and critical flows [LOCK]

- Reviewer sends ReviewCommand to the status PATCH. Require active user + membership, responses AND approve (super_admin bypass), active page and project, project membership UNLESS admin OR super_admin, pages AND approval enabled, non-sample workspace, live matching session, non-anonymized submission with approval enabled at its version. IF outside scope -> 403 REVIEW_NOT_APPLICABLE. Current workflow invalid -> 422 INVALID_WORKFLOW. `internal/responsequery/review.go -> loadReviewTx` `internal/platform/http/submission_handler_review.go -> respondReviewCommandError`
- Return 200 `{success:true,status:string,review_state:ReviewState,notifications:ReviewNotification[]}`. Criterion `{id:string,label:string,fieldIds?:string[],allowNotApplicable?:boolean}`. Tag selector omitted -> retain, null -> clear, UUID -> select. Initialize both revisions >=1 and missing stage received OR corresponding approved OR rejected state. `internal/platform/http/submission_handler_review.go -> HandleUpdateStatus` `internal/asset/workflow.go -> ReviewCriterion` `internal/submission/review.go -> EnsureReviewState` `internal/responsequery/review.go -> changeReviewTx`
- TicketSLA `{target_hours:int,elapsed_minutes:int,mode:running or paused or stopped,status:normal or warning or breached,due_at?:timestamp}`. StageTag `{id:UUID, name:string, color:string, position:int, active:boolean, require_note:boolean, pause_sla:boolean, in_use?:int or null}`. `internal/submission/review.go -> ReviewState` `internal/responsequery/review.go -> loadReviewTx`
- Identity source priority -> tracked subject ui_account, any verified lookup master_match, tracking hash manual, else unknown. Use pinned criteria with current workflow. Evidence keys `answer:{fieldID}`, `master:{fieldID}` for verified lookups, `file:{UUID}` for visible attachments and `reply:{UUID}` for submitted clarification replies. Empty reply criteria expand to all. Ascending submission time then ID overwrites the required reply per criterion. `internal/submission/review.go -> reviewIdentitySource` `internal/responsequery/review.go -> loadReviewTx`

### Command order

- IF action=request_information -> 422 INFORMATION_GRANT_REQUIRED, use clarification instead. Load authorized state. IF client_action_id supplied THEN reject zero UUID (422 INVALID_REVIEW_ACTION_ID), compare SHA256(JSON(command)) per response + actor + action ID. Same fingerprint replays recap, changed fingerprint -> 409 REVIEW_ACTION_CONFLICT. `internal/responsequery/review.go -> changeReviewTx` `internal/responsequery/review_action.go -> findReviewAction`
- Require actor (403 REVIEW_IDENTITY_REQUIRED), expected_revision == revision (409 REVIEW_CONFLICT), trimmed reason AND disposition_note each <=2000 bytes (422 INVALID_REVIEW). Audience empty, internal OR applicant. ONLY start, change, delegate, tag, message accept notes OR attachments. Message needs one. Otherwise 422 INVALID_DISPOSITION. Unknown action -> 422 INVALID_REVIEW_ACTION. `internal/submission/review.go -> ApplyReview` `internal/platform/http/submission_handler_review.go -> respondReviewCommandError`
- Final := stage OR current status category approved OR rejected. IF final AND action outside reopen OR message -> 409 REVIEW_FINAL. IF open AND reopen -> 422 INVALID_REVIEW. Owner := assigned ID matches user UUID OR nonempty assignment key from active matched officer. `internal/submission/review.go -> ApplyReview` `internal/submission/review.go -> ownsReview` `internal/responsequery/review.go -> loadReviewTx`
- Progress := explicitly selected in-progress status OR retain current in-progress OR first configured in-progress. Wrong selection -> 422 INVALID_REVIEW_STATUS, none -> 422 WORKFLOW_NEEDS_IN_PROGRESS. Start requires unassigned OR owner. Take_over AND reopen require admin AND reason (403 REVIEW_TAKEOVER_FORBIDDEN). Reopen also requires acknowledge_impact (422 REOPEN_IMPACT_REQUIRED) -> invalidate checks, preserve attendance. All three -> self-assigned, in_review, progress. `internal/submission/review.go -> ApplyReview`
- Delegate -> require eligible assign_to_user_id (422 INVALID_DELEGATE), changed handler (422 DELEGATE_UNCHANGED). IF already assigned to another THEN admin AND reason required. Set target and timestamp. IF received OR explicit status THEN set progress. IF received THEN in_review. `internal/submission/review.go -> ApplyReview`
- Remaining actions require owner (403 REVIEW_NOT_OWNER) AND in_review OR reply_received (422 REVIEW_NOT_STARTED) EXCEPT message and close_information at any allowed stage, plus tag while waiting_for_sender. Tag must change (422 STAGE_TAG_UNCHANGED). Change -> progress. Close_information requires reason -> progress + in_review. Missing mandatory reason -> 422 REVIEW_REASON_REQUIRED. `internal/submission/review.go -> ApplyReview`

### Checks and outcomes

- Checks -> merge 1..criterion count unique defined IDs, <=32 evidence refs and <=2000 trimmed note bytes each, then in_review. Invalid input OR unknown result -> 422 INVALID_REVIEW_CHECKS. Evidence excludes hidden fields and PINs. Require available relevant references and applicable reply criteria (422 INVALID_REVIEW_EVIDENCE). `internal/submission/review.go -> validateReviewChecks` `internal/responsequery/review.go -> loadReviewTx` `internal/submission/review.go -> ApplyReview`
- For each check allow evidence from any field IF criterion has no field list, ELSE match field ID OR applicable reply. Set checked_by and checked_at from actor and server time, evidence_revision=data_revision, invalidated=false. Replace existing by criterion ID OR append. Unverified clears references. `internal/submission/review.go -> validateReviewChecks`
- Verified needs latest required reply IF specified (LATEST_REPLY_REQUIRED) AND evidence (REVIEW_EVIDENCE_REQUIRED). Not_applicable needs permission AND note (REVIEW_NOT_APPLICABLE_FORBIDDEN). Invalid OR needs_information require note (REVIEW_CHECK_NOTE_REQUIRED). Also accepts unverified. All four errors -> 422. `internal/submission/review.go -> validateReviewChecks` `internal/platform/http/submission_handler_review.go -> respondReviewCommandError`
- Approve OR reject require matching category status AND reason. Approve requires zero blocking requests (422 INFORMATION_OUTSTANDING) AND every criterion has a named, non-invalidated check with available references AND (verified with evidence including required reply OR allowed documented exception), else 422 REVIEW_INCOMPLETE. Reject requires any non-invalidated invalid OR needs_information with note (422 REJECTION_BASIS_REQUIRED). Persist target status, category stage and reason. `internal/submission/review.go -> ApplyReview` `internal/submission/review.go -> approvalChecksComplete`
- Success -> increment revision, append event, close pending requests for close_information, approve OR reject, record SLA, review, messages, audit, delegation, notifications and replay recap atomically. Default applicant email attempts on approve, reject OR reopen. Explicit opt-in requires can_notify_applicant. Unexpected failure -> rollback, 503 REVIEW_FAILED. `internal/submission/review.go -> ApplyReview` `internal/responsequery/review.go -> changeReviewTx` `internal/responsequery/review.go -> Review` `internal/platform/http/submission_handler_review.go -> respondReviewCommandError`
- [REDESIGN_CANDIDATE] Review panel -> inspect identity, checks, SLA and owner -> start OR document takeover -> select status and tag, delegate, choose audience and notification -> save checks before deciding. `web/src/components/response-review-panel.tsx -> ResponseReviewPanel`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `PATCH /api/v1/assets/{id}/submissions/{sub_id}/status` | session + PermResponses AND PermApprove | ReviewCommand | 200 {success, status, review_state, notifications} | `internal/platform/http/server.go -> PATCH /api/v1/assets/{id}/submissions/{sub_id}/status` `internal/platform/http/submission_handler_review.go -> HandleUpdateStatus` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleUpdateStatus | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_ID` — Invalid response UUID<br>503 `REVIEW_UNAVAILABLE` — Transactional reviews require the database service.<br>400 `INVALID_BODY` — Choose a supported review action and the revision you reviewed. | `internal/platform/http/submission_handler_review.go -> HandleUpdateStatus` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `ReviewCheck` `{criterion_id:string, result:string, evidence:string[], note:string, checked_by?:string, checked_at?:timestamp, evidence_revision?:int64, invalidated?:boolean}` `internal/submission/review.go -> ReviewCheck`
- `ReviewNotification` `{recipient:string, status:string, reason?:string}` `internal/submission/review.go -> ReviewNotification`
- `ReviewAssignee` `{user_id:UUID, officer_id?:string, name:string, email?:string, role_label?:string, phone?:string, on_duty:boolean, active_queue:int}` `internal/submission/review.go -> ReviewAssignee`
- `ReviewCommand` `{action:string, status:string, expected_revision:int64, reason:string, checks?:ReviewCheck[], acknowledge_impact?:boolean, assign_to_user_id?:string, notify_assignee?:boolean or null, post_to_team_chat?:boolean or null, stage_tag_id:StageTagSelection, notify_applicant?:boolean or null, disposition_note?:string, note_visibility?:string, attachment_ids?:UUID[], client_action_id?:UUID or null}` `internal/submission/review.go -> ReviewCommand`
- `ReviewEvidence` `{criterion_ids?:string[], id:string, label:string, field_id?:string}` `internal/submission/review.go -> ReviewEvidence`
- `ReviewState` `{required_evidence:map[string]string, revision:int64, data_revision:int64, stage:string, status:string, owner_id:string, owner_name:string, owner_email?:string, checks:ReviewCheck[], criteria:ReviewCriterion[], evidence:ReviewEvidence[], blocking_requests:int, reason:string, can_take_over:boolean, can_delegate:boolean, checked_in:boolean, can_act:boolean, current_actor_id:string, notifications?:ReviewNotification[], stage_tag?:StageTag or null, can_notify_applicant:boolean, transition?:ReviewTransition or null, sla?:TicketSLA or null, identity_source:string}` `internal/submission/review.go -> ReviewState`
- `ReviewTransition` `{status:string, owner_name:string, stage_tag?:StageTag or null, notifications?:ReviewNotification[]}` `internal/submission/review.go -> ReviewTransition`

## Acceptance scenarios

- [LOCK] [SUBMISSION-REVIEW-001](../fixtures/submission-review.json) · Start available review · `internal/submission/review.go -> ApplyReview`
  - Given `{"stage":"received","revision":1,"assigned":false,"progressAvailable":true}`
  - When `{"action":"start","expected_revision":1}`
  - Then `200` · result `{"stage":"in_review","revision":2}` · effects `[]`
- [LOCK] [SUBMISSION-REVIEW-002](../fixtures/submission-review.json) · Stale evidence · `internal/submission/review.go -> ApplyReview`
  - Given `{"revision":3}`
  - When `{"action":"start","expected_revision":2}`
  - Then `409` · result `{"code":"REVIEW_CONFLICT"}` · effects `[]`
- [LOCK] [SUBMISSION-REVIEW-003](../fixtures/submission-review.json) · Reason over byte limit · `internal/submission/review.go -> ApplyReview`
  - Given `{"revision":3}`
  - When `{"action":"start","expected_revision":3,"reasonBytes":2001}`
  - Then `422` · result `{"code":"INVALID_REVIEW"}` · effects `[]`
- [LOCK] [SUBMISSION-REVIEW-004](../fixtures/submission-review.json) · Peer cannot decide · `internal/submission/review.go -> ApplyReview`
  - Given `{"owner":false,"revision":3,"stage":"in_review"}`
  - When `{"action":"approve","expected_revision":3}`
  - Then `403` · result `{"code":"REVIEW_NOT_OWNER"}` · effects `[]`
- [LOCK] [SUBMISSION-REVIEW-005](../fixtures/submission-review.json) · Rejection lacks documented basis · `internal/submission/review.go -> ApplyReview`
  - Given `{"owner":true,"revision":3,"stage":"in_review","checks":[],"rejectedStatus":"R"}`
  - When `{"action":"reject","status":"R","expected_revision":3,"reason":"missing"}`
  - Then `422` · result `{"code":"REJECTION_BASIS_REQUIRED"}` · effects `[]`
- [LOCK] [SUBMISSION-REVIEW-006](../fixtures/submission-review.json) · Reopen requires confirmation · `internal/submission/review.go -> ApplyReview`
  - Given `{"admin":true,"stage":"approved","revision":4}`
  - When `{"action":"reopen","expected_revision":4,"reason":"correction","acknowledge_impact":false}`
  - Then `422` · result `{"code":"REOPEN_IMPACT_REQUIRED"}` · effects `[]`
- [LOCK] [SUBMISSION-REVIEW-007](../fixtures/submission-review.json) · Changed replay payload · `internal/responsequery/review_action.go -> findReviewAction`
  - Given `{"sameActor":true,"actionIdExists":true}`
  - When `{"fingerprintChanged":true}`
  - Then `409` · result `{"code":"REVIEW_ACTION_CONFLICT"}` · effects `[]`
- [LOCK] [SUBMISSION-REVIEW-008](../fixtures/submission-review.json) · Missing authenticated principal at PATCH /api/v1/assets/{id}/submissions/{sub_id}/status · `internal/platform/http/submission_handler_review.go -> HandleUpdateStatus`
  - Given `{"session":false}`
  - When `{"operation":"PATCH /api/v1/assets/{id}/submissions/{sub_id}/status"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/approval-workflow.openapi.json` | Primary 1-316 | API schema · `info`, `paths`, `components` |
| `api/openapi.yaml` | Primary 2186-2222, 4846-4942 | API schema · `/api/v1/assets/{id}/submissions/{sub_id}/status`, `ReviewCommand`, `ReviewCheck` |
| `internal/platform/http/server.go` | Primary 369 | HTTP handling · `PATCH /api/v1/assets/{id}/submissions/{sub_id}/status` |
| `internal/platform/http/submission_handler_review.go` | Primary 154-224 | HTTP handling · `SubmissionHandler.loadReviewState`, `SubmissionHandler.HandleUpdateStatus`, `respondReviewCommandError` |
| `internal/responsequery/approval_workflow_test.go` | Primary 1-203 | Go checks · `TestSQLApprovalWorkflowAtomicCatalogAndEvidence`, `requiredReviewEvidence` |
| `internal/responsequery/review.go` | Primary 1-391 | Domain rules · `ReviewOutcome`, `Service.ChangeReview`, `Service.Review` |
| `internal/responsequery/review_action.go` | Primary 1-56 | Domain rules · `findReviewAction`, `saveReviewAction` |
| `internal/submission/model.go` | Primary 54-67 | Domain rules · `IsValidStatus` |
| `internal/submission/review.go` | Primary 1-574 | Domain rules · `ReviewCheck`, `ReviewNotification`, `ReviewAssignee` |
| `internal/submission/review1310_test.go` | Primary 1-27 | Go checks · `TestCascadingSelectionAndExplicitOther` |
| `internal/submission/review_store.go` | Primary 1-28 | Persistence · `LoadReviewSubmissionTx`, `SaveReviewTx` |
| `internal/submission/review_test.go` | Primary 1-173 | Go checks · `TestReviewRequiresOwnerEvidenceRevisionAndDocumentedReopen`, `TestReviewReceiptNeverTreatsUnknownAsApproved`, `TestReviewReferencesLatestRequestedReply` |
| `internal/submission/service.go` | Primary 986-990 | Domain rules · `Service.UpdateStatus` |
| `internal/submission/store_submissions.go` | Primary 270-298, 893-924 | Persistence · `MemoryStore.UpdateStatus`, `SQLStore.UpdateStatus` |
| `web/src/components/response-review-panel.tsx` | Primary 1-479 | User actions · `ResponseReviewPanel`, `apply`, `existing` |
| `web/src/lib/go-api.ts` | Primary 852-856, 908-924 | Client API · `updateGoSubmissionReview`, `updateGoWorkflowStatuses` |
| `web/src/lib/types.ts` | Primary 4-15 | Data types · `WorkflowStatusCategory`, `WorkflowStatus`, `ApprovalStatus` |
| `web/tests/backend/approval-role-ui.spec.ts` | Primary 1-140 | Browser scenarios · `approval UI follows built-in and custom role permissions`, `requested` |
| `web/tests/backend/approval-roles.spec.ts` | Primary 1-146 | Browser scenarios · `approval permissions and reviewer ownership for all built-in roles`, `submit`, `endpoint` |
| `internal/asset/workflow.go` | Context (submission-workflow) 1-77 | Domain rules · `ReviewCriterion`, `PageSettings.EffectiveReviewCriteria`, `ValidateReviewCriteria` |
| `internal/submission/workflow.go` | Context (submission-workflow) 1-46 | Domain rules · `CanonicalReviewStageLabel`, `ResolveWorkflowLabel`, `receiptWorkflowStatus` |
| `web/src/lib/workflow.ts` | Context (submission-workflow) 1-14 | Client rules · `DEFAULT_WORKFLOW_STATUSES`, `getEffectiveWorkflowStatuses`, `workflowStatusLabel` |

# Approval workflow status catalog and migrations

Submissions & reviews · stage 5 · 24 files · 2247 LOC (1367 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-intake](submission-intake.md)

## Behavior and critical flows [LOCK]


### Editor and access

- Workflow manager edits ordered status rows. Existing key and category fixed. Edit label, color, move up or down, set default pending, add up to 16, delete except default or sole row, reset defaults. New key slugifier lowercases, trims, replaces groups outside `[a-z0-9_-]` with underscore, trims outer underscores and takes 32 characters. `web/src/components/workflow-status-dialog.tsx -> WorkflowStatusManagerDialog` `web/src/components/workflow-status-dialog.tsx -> slugifyKey`
- Review criteria editor -> select linked field, edit checks, keep >=1 in UI, add through 12. Workflow entry requires approve and settings. Server permits empty criteria -> completeness and eligibility defaults. Require unique key-pattern IDs, nonblank labels <=200 code points and known field IDs. `web/src/components/review-criteria-editor.tsx -> ReviewCriteriaEditor` `internal/asset/workflow.go -> ValidateReviewCriteria` `internal/asset/workflow.go -> EffectiveReviewCriteria`
- PUT WorkflowUpdate on page UUID requires authenticated responses AND settings AND approve. SQL rechecks active member and user, matching workspace, nonarchived project, super_admin bypass of grants, admin or super_admin or project membership, pages AND approval features (missing flags enabled), non-sample workspace and current session if supplied. Denial 403 FORBIDDEN. `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses` `internal/responsequery/workflow_catalog.go -> UpdateWorkflowStatuses`

### Catalog validation

- Empty list -> built-ins in order. pending = Pending, pending, amber, default. in_review = In review, in_progress, blue. reviewed = Reviewed, in_progress, blue. approved = Approved, approved, emerald. rejected = Rejected, rejected, rose. Built-in category immutable. `internal/asset/model.go -> DefaultWorkflowStatuses` `web/src/lib/workflow.ts -> DEFAULT_WORKFLOW_STATUSES` `internal/asset/workflow.go -> BuiltinWorkflowCategory`
- Trim and lowercase key, category and color. At most 16 unique status keys matching statusKeyRegex, 1..32 characters. Reserve all and not_applicable. Trim labels to nonblank <=64 code points. Categories limited to the four above. Colors slate, amber, blue, violet, emerald, rose. Unknown color -> category default as above. Require >=1 pending and <=1 default, default MUST be pending or auto-select first pending if absent. Invalid catalog 400 INVALID_STATUSES. `internal/asset/validator.go -> ValidateWorkflowStatuses` `internal/responsequery/workflow_catalog.go -> UpdateWorkflowStatuses` `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses`

### Transaction and correction

- Trim reason -> require 1..1000 bytes AND expected_revision >=1 else 400 INVALID_WORKFLOW_CHANGE. Lock asset and draft. Stale revision -> 409 WORKFLOW_CONFLICT. Seed historical categories from old catalog. Reused key MUST retain category even after removal, else 400 STATUS_CATEGORY_IMMUTABLE. `internal/responsequery/workflow_catalog.go -> UpdateWorkflowStatuses` `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses`
- Count responses by workspace, page and key. For each removed key with count >0 require destination in new list, else 409 STATUS_IN_USE with string fields key, label, category, in_use_count, require_migrate="true". Wrong category -> 400 CROSS_CATEGORY_MIGRATION. Every supplied migration MUST reference removed existing source and present same-category destination else 400 INVALID_MIGRATION. `internal/responsequery/workflow_catalog.go -> validateWorkflowMappings` `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses`
- For each populated migration change status, updated time and append workflow_status_migrated with actor, reason, previous and new status and next revision. Persist new catalog and category history, increment draft and asset revision once, audit and commit atomically. Return 200 `{success:true,statuses:WorkflowStatus[],revision:int}`. `internal/responsequery/workflow_catalog.go -> UpdateWorkflowStatuses` `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses`
- On STATUS_IN_USE prompt with affected count and same-category choices. Confirm replacement and resubmit accumulated mappings. Other errors retain edits. Success updates local revision and catalog, closes and confirms. `web/src/components/workflow-status-dialog.tsx -> WorkflowStatusManagerDialog`
- [INTENTIONAL_RULE] Public unknown key -> Status unavailable, slate. Waiting and reply stages override labels to Waiting for applicant and Reply received. Collection-only receipt always received, Received, category received. `internal/asset/workflow.go -> PublicWorkflowStatus` `internal/submission/workflow.go -> receiptWorkflowStatus` `internal/submission/workflow.go -> ResolveWorkflowLabel` `internal/submission/workflow.go -> CanonicalReviewStageLabel`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `PUT /api/v1/assets/{id}/workflow-statuses` | session + PermResponses / PermSettings / PermApprove | WorkflowUpdate | 200 {success, statuses, revision} | `internal/platform/http/server.go -> PUT /api/v1/assets/{id}/workflow-statuses` `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleUpdateWorkflowStatuses | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>503 `WORKFLOW_UNAVAILABLE` — Transactional workflow updates require the database service.<br>400 `INVALID_BODY` — Invalid JSON body<br>409 `WORKFLOW_CONFLICT` — Workflow settings changed. Reload before saving.<br>403 `FORBIDDEN` — Workflow settings are outside your current permissions.<br>500 `WORKFLOW_UPDATE_FAILED` — Workflow changes were not saved. No responses were migrated. | `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `WorkflowStatus` `{key:string, label:string, color:string, category:string, isDefault?:boolean}` `internal/asset/model.go -> WorkflowStatus`
- `ReviewCriterion` `{id:string, label:string, fieldIds?:string[], allowNotApplicable?:boolean}` `internal/asset/workflow.go -> ReviewCriterion`
- `WorkflowUpdate` `{statuses:WorkflowStatus[], migrations:map[string]string, expected_revision:int, reason:string}` `internal/responsequery/workflow_catalog.go -> WorkflowUpdate`

## Acceptance scenarios

- [LOCK] [SUBMISSION-WORKFLOW-001](../fixtures/submission-workflow.json) · Empty resets built-ins · `internal/asset/validator.go -> ValidateWorkflowStatuses`
  - Given `{}`
  - When `{"statuses":[]}`
  - Then `valid` · result `{"count":5,"default":"pending"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-002](../fixtures/submission-workflow.json) · First pending promoted · `internal/asset/validator.go -> ValidateWorkflowStatuses`
  - Given `{}`
  - When `{"statuses":[{"key":"new","label":"New","category":"pending","color":"unknown"}]}`
  - Then `valid` · result `{"default":"new","color":"amber"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-003](../fixtures/submission-workflow.json) · Too many statuses · `internal/responsequery/workflow_catalog.go -> UpdateWorkflowStatuses`
  - Given `{"authorized":true}`
  - When `{"count":17}`
  - Then `400` · result `{"code":"INVALID_STATUSES"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-004](../fixtures/submission-workflow.json) · Stale editor · `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses`
  - Given `{"revision":5,"authorized":true}`
  - When `{"expected_revision":4,"reason":"edit"}`
  - Then `409` · result `{"code":"WORKFLOW_CONFLICT"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-005](../fixtures/submission-workflow.json) · Missing project scope · `internal/responsequery/workflow_catalog.go -> UpdateWorkflowStatuses`
  - Given `{"role":"custom","memberOfProject":false,"grants":["approve","responses","settings"]}`
  - When `{"expected_revision":1,"reason":"edit"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-006](../fixtures/submission-workflow.json) · Missing replacement · `internal/responsequery/workflow_catalog.go -> validateWorkflowMappings`
  - Given `{"removed":"old","count":3}`
  - When `{"migrations":{}}`
  - Then `409` · result `{"code":"STATUS_IN_USE","in_use_count":"3"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-007](../fixtures/submission-workflow.json) · No outcome changes by migration · `internal/responsequery/workflow_catalog.go -> validateWorkflowMappings`
  - Given `{"removed":"old","oldCategory":"pending","count":1}`
  - When `{"migrations":{"old":"approved"}}`
  - Then `400` · result `{"code":"CROSS_CATEGORY_MIGRATION"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-008](../fixtures/submission-workflow.json) · Historical category binding · `internal/responsequery/workflow_catalog.go -> UpdateWorkflowStatuses`
  - Given `{"history":{"old":"approved"}}`
  - When `{"key":"old","category":"pending"}`
  - Then `400` · result `{"code":"STATUS_CATEGORY_IMMUTABLE"}` · effects `[]`
- [LOCK] [SUBMISSION-WORKFLOW-009](../fixtures/submission-workflow.json) · Missing authenticated principal at PUT /api/v1/assets/{id}/workflow-statuses · `internal/platform/http/submission_handler_review.go -> HandleUpdateWorkflowStatuses`
  - Given `{"session":false}`
  - When `{"operation":"PUT /api/v1/assets/{id}/workflow-statuses"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 13-15, 4943-4957 | API schema · `/api/v1/assets/{id}/workflow-statuses`, `WorkflowStatus` |
| `internal/asset/model.go` | Primary 219-269 | Domain rules · `WorkflowStatus`, `DefaultWorkflowStatuses`, `PageSettings.EffectiveWorkflowStatuses` |
| `internal/asset/validator.go` | Primary 321-415 | Domain rules · `ValidateWorkflowStatuses` |
| `internal/asset/workflow.go` | Primary 1-77 | Domain rules · `ReviewCriterion`, `PageSettings.EffectiveReviewCriteria`, `ValidateReviewCriteria` |
| `internal/asset/workflow_status_test.go` | Primary 1-116 | Go checks · `TestWorkflowStatus_DefaultsAndEffective`, `TestValidateWorkflowStatuses` |
| `internal/platform/http/server.go` | Primary 373 | HTTP handling · `PUT /api/v1/assets/{id}/workflow-statuses` |
| `internal/platform/http/submission_handler_review.go` | Primary 302-344 · Context (submission-review) 154-224 | HTTP handling · `SubmissionHandler.HandleUpdateWorkflowStatuses`, `SubmissionHandler.loadReviewState`, `SubmissionHandler.HandleUpdateStatus` |
| `internal/responsequery/approval_upgrade_test.go` | Primary 1-36 | Go checks · `TestSQLApprovalUpgradePreservesHistoricalAnswersAndDecisions` |
| `internal/responsequery/workflow_catalog.go` | Primary 1-193 | Domain rules · `WorkflowUpdate`, `WorkflowError`, `WorkflowError.Error` |
| `internal/submission/service.go` | Primary 957-965 | Domain rules · `Service.CountSubmissionsByStatus`, `Service.MigrateSubmissionsStatus` |
| `internal/submission/store_submissions.go` | Primary 229-269, 858-892 | Persistence · `MemoryStore.CountSubmissionsByStatus`, `MemoryStore.MigrateSubmissionsStatus`, `SQLStore.CountSubmissionsByStatus` |
| `internal/submission/workflow.go` | Primary 1-46 | Domain rules · `CanonicalReviewStageLabel`, `ResolveWorkflowLabel`, `receiptWorkflowStatus` |
| `web/src/components/review-criteria-editor.tsx` | Primary 1-32 | User actions · `ReviewCriteriaEditor`, `DEFAULT_CRITERIA`, `change` |
| `web/src/components/workflow-status-dialog.tsx` | Primary 1-108 | User actions · `slugifyKey`, `WorkflowStatusManagerDialogProps`, `MigrationPrompt` |
| `web/src/lib/review.ts` | Primary 1-180 | Client rules · `StageTag`, `StageTagCatalog`, `StageTagUpdate` |
| `web/src/lib/store.ts` | Primary 425-443 | Client rules · `state` |
| `web/src/lib/workflow.ts` | Primary 1-14 | Client rules · `DEFAULT_WORKFLOW_STATUSES`, `getEffectiveWorkflowStatuses`, `workflowStatusLabel` |
| `web/tests/approval-review.test.ts` | Primary 1-110 | Client checks · `approval requires saved evidence and no outstanding request`, `checking verified keeps the required latest reply reference in the payload`, `checkbox evidence selection is unchanged when no latest reply is required` |
| `web/tests/backend/approval-workflow.spec.ts` | Primary 1-100 | Browser scenarios · `evidence review, sender reply, custom receipt and documented reopening`, `submitted`, `guidanceUploaded` |
| `web/tests/backend/studio-contract.spec.ts` | Primary 37-47 | Browser scenarios · `server-signed officer action opens review workspace prompt and preserves pending status`, `production action screen shows unavailable alert when action check fails`, `signed action is unavailable after its asset moves to Trash` |
| `web/tests/e2e/features-and-studio.spec.ts` | Primary 159-190 | Browser scenarios · `Officer Action Token Landing & Idempotency`, `renders review prompt for valid notification link and navigates to workspace`, `displays friendly error screen when action token is tampered or invalid` |
| `api/approval-workflow.openapi.json` | Context (submission-review) 1-316 | API schema · `info`, `paths`, `components` |
| `internal/submission/model.go` | Context (submission-review) 54-67 | Domain rules · `IsValidStatus` |
| `web/src/components/response-review-panel.tsx` | Context (submission-review) 1-479 | User actions · `ResponseReviewPanel`, `apply`, `existing` |

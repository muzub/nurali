# Signed notification previews and authenticated decisions

Submissions & reviews · stage 5 · 19 files · 2197 LOC (968 primary) · 3 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-review](submission-review.md)

## Behavior and critical flows [LOCK]

- Officer opens public GET with required signed token (path, fallback query). No session required for preview. Issuer trims officer and lowercases trimmed action. IF TTL=0 THEN seven days. exp=Unix(now+TTL). Nonce=hex(16 random bytes). Token=`act_` + unpadded base64url(ActionPayload JSON) + dot + unpadded base64url(HMAC-SHA256 over raw JSON). Require nonblank signing key. `internal/notification/action_token.go -> GenerateActionTokenWithOfficerID` `internal/platform/http/submission_handler_public.go -> HandlePublicAction`
- Require prefix, two decodable segments, constant-time matching signature, valid JSON, nonzero submission AND asset UUIDs and nonempty action. IF Unix(now)>exp THEN expired. GET -> 410 TOKEN_EXPIRED. Other malformed tokens -> 400 INVALID_TOKEN. `internal/notification/action_token.go -> VerifyActionToken` `internal/platform/http/submission_handler_public.go -> HandlePublicAction`
- Read submission within payload workspace AND require matching asset. With asset service configured require published page AND approval AND quick actions enabled BOTH on draft AND published submission version. Missing scope -> 404 NOT_FOUND. `internal/platform/http/submission_handler_public.go -> actionSubmission` `internal/platform/http/submission_handler_public.go -> HandlePublicAction`
- Map approve -> approved, reject -> rejected, reviewed OR in_progress OR progress OR claim -> reviewed. Else 400 INVALID_ACTION. Lookup hex(SHA256(whole token)) usage. Used links still return preview. Return `{valid:true,already_used:boolean,action:string,target_status:string,current_status:string,receipt_number:string,submission_id:UUID,asset_id:UUID,officer:string,expires_at:int64}`. `internal/platform/http/submission_handler_public.go -> HandlePublicAction` `internal/notification/action_token.go -> HashActionToken`
- [INTENTIONAL_RULE] Both public POST variants take token only. Verify failure including expiry -> 400 INVALID_TOKEN. Any submission lookup error -> 404 NOT_FOUND. Otherwise ALWAYS 403 AUTHENTICATED_REVIEW_REQUIRED. NEVER mutate decision OR consume nonce. Both stores refuse execution. `internal/platform/http/submission_handler_public.go -> HandleExecutePublicAction` `internal/submission/signed_action.go -> ExecuteSignedAction`
- Landing -> checking -> reference + sign-in button to asset analytics OR analytics root. Unavailable -> retry ONLY IF temporary. Reviewer signs in for current evidence. `web/src/views/action-landing.tsx -> ActionLandingView`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /api/v1/public/actions/{token}` | signed action token | ?token | 200 {valid, already_used, action, target_status, current_status, receipt_number, submission_id, asset_id, officer, expires_at} | `internal/platform/http/server.go -> GET /api/v1/public/actions/{token}` `internal/platform/http/submission_handler_public.go -> HandlePublicAction` |
| [LOCK] `POST /api/v1/public/actions/{token}` | signed action token | ?token | No success response. Valid request -> 403 AUTHENTICATED_REVIEW_REQUIRED | `internal/platform/http/server.go -> POST /api/v1/public/actions/{token}` `internal/platform/http/submission_handler_public.go -> HandleExecutePublicAction` |
| [LOCK] `POST /api/v1/public/actions/{token}/execute` | signed action token | ?token | No success response. Valid request -> 403 AUTHENTICATED_REVIEW_REQUIRED | `internal/platform/http/server.go -> POST /api/v1/public/actions/{token}/execute` `internal/platform/http/submission_handler_public.go -> HandleExecutePublicAction` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePublicAction | 400 `MISSING_TOKEN` — Action token is required<br>500 `CONFIG_ERROR` — Action token signing is not configured<br>410 `TOKEN_EXPIRED` — This action link has expired. Please review in dashboard.<br>400 `INVALID_TOKEN` — Action token is invalid or tampered<br>400 `INVALID_ACTION` — Unrecognized action in token payload<br>404 `NOT_FOUND` — Submission record not found<br>500 `LOOKUP_FAILED` — Failed to verify action link | `internal/platform/http/submission_handler_public.go -> HandlePublicAction` |
| HandleExecutePublicAction | 400 `INVALID_TOKEN` — This link is invalid or expired. Open the workspace to review the response.<br>404 `NOT_FOUND` — This response is unavailable.<br>403 `AUTHENTICATED_REVIEW_REQUIRED` — Sign in and review the current evidence. A notification link cannot make or reopen a decision. | `internal/platform/http/submission_handler_public.go -> HandleExecutePublicAction` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `ActionPayload` `{sub_id:UUID, asset_id:UUID, ws_id:UUID, action:string, officer:string, officer_user_id?:UUID, exp:int64, nonce:string}` `internal/notification/action_token.go -> ActionPayload`
- `FileDownloadPayload` `{ws_id?:UUID, file_id:UUID, asset_id:UUID, sub_id?:UUID, name?:string, exp:int64, nonce:string}` `internal/notification/action_token.go -> FileDownloadPayload`
- `ActionTokenUse` `{id:UUID, token_hash:string, action:string, submission_id:UUID, officer_user_id?:UUID or null, officer_name:string, used_at:timestamp, client_ip:string}` `internal/submission/model.go -> ActionTokenUse`

## Acceptance scenarios

- [LOCK] [SUBMISSION-SIGNED-ACTIONS-001](../fixtures/submission-signed-actions.json) · Preview an already used link · `internal/platform/http/submission_handler_public.go -> HandlePublicAction`
  - Given `{"valid":true,"used":true,"published":true,"quick":true,"approval":true}`
  - When `{"action":"claim"}`
  - Then `200` · result `{"already_used":true,"target_status":"reviewed"}` · effects `[]`
- [LOCK] [SUBMISSION-SIGNED-ACTIONS-002](../fixtures/submission-signed-actions.json) · Last valid second · `internal/notification/action_token.go -> VerifyActionToken`
  - Given `{"signatureValid":true,"payloadValid":true,"exp":100}`
  - When `{"unixNow":100}`
  - Then `valid` · result `{"expired":false}` · effects `[]`
- [LOCK] [SUBMISSION-SIGNED-ACTIONS-003](../fixtures/submission-signed-actions.json) · Expired preview · `internal/platform/http/submission_handler_public.go -> HandlePublicAction`
  - Given `{"signatureValid":true,"exp":100}`
  - When `{"unixNow":101}`
  - Then `410` · result `{"code":"TOKEN_EXPIRED"}` · effects `[]`
- [LOCK] [SUBMISSION-SIGNED-ACTIONS-004](../fixtures/submission-signed-actions.json) · Unknown signed action · `internal/platform/http/submission_handler_public.go -> HandlePublicAction`
  - Given `{"valid":true}`
  - When `{"action":"erase"}`
  - Then `400` · result `{"code":"INVALID_ACTION"}` · effects `[]`
- [LOCK] [SUBMISSION-SIGNED-ACTIONS-005](../fixtures/submission-signed-actions.json) · Expired execute · `internal/platform/http/submission_handler_public.go -> HandleExecutePublicAction`
  - Given `{"expired":true}`
  - When `{"method":"POST"}`
  - Then `400` · result `{"code":"INVALID_TOKEN"}` · effects `[]`
- [LOCK] [SUBMISSION-SIGNED-ACTIONS-006](../fixtures/submission-signed-actions.json) · Execution prohibited · `internal/platform/http/submission_handler_public.go -> HandleExecutePublicAction`
  - Given `{"valid":true,"responseAccessible":true}`
  - When `{"method":"POST","action":"approve"}`
  - Then `403` · result `{"code":"AUTHENTICATED_REVIEW_REQUIRED","decisionChanged":false}` · effects `[]`
- [LOCK] [SUBMISSION-SIGNED-ACTIONS-007](../fixtures/submission-signed-actions.json) · Current setting revokes link · `internal/platform/http/submission_handler_public.go -> actionSubmission`
  - Given `{"publishedQuick":true,"draftQuick":false}`
  - When `{"validToken":true}`
  - Then `ErrSubmissionNotFound` · result `{"exposed":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1988-2077 | API schema · `/api/v1/public/actions/{token}`, `/api/v1/public/actions/{token}/execute` |
| `internal/notification/action_token.go` | Primary 1-239 | Domain rules · `ActionPayload`, `GenerateActionToken`, `GenerateActionTokenWithOfficerID` |
| `internal/notification/action_token_test.go` | Primary 1-153 | Go checks · `TestActionTokenLifecycle`, `TestFileDownloadTokenLifecycle` |
| `internal/platform/http/server.go` | Primary 342-344 | HTTP handling · `GET /api/v1/public/actions/{token}`, `POST /api/v1/public/actions/{token}`, `POST /api/v1/public/actions/{token}/execute` |
| `internal/platform/http/submission_handler_public.go` | Primary 466-581 | HTTP handling · `SubmissionHandler.HandlePublicAction`, `SubmissionHandler.HandleExecutePublicAction`, `SubmissionHandler.actionSubmission` |
| `internal/platform/http/submission_handler_test.go` | Primary 619-706 | Go checks · `TestSubmissionHandler_PublicActionAndNonceAntiReplay` |
| `internal/submission/model.go` | Primary 182-193 · Context (submission-review) 54-67 | Domain rules · `ActionTokenUse`, `IsValidStatus` |
| `internal/submission/service.go` | Primary 976-985, 1238-1241 | Domain rules · `Service.IsActionTokenUsed`, `Service.RecordActionTokenUse`, `Service.ExecuteSignedAction` |
| `internal/submission/signed_action.go` | Primary 1-14 | Domain rules · `MemoryStore.ExecuteSignedAction`, `SQLStore.ExecuteSignedAction` |
| `internal/submission/signed_action_test.go` | Primary 1-60 | Go checks · `TestPostgresSignedActionCannotBypassReview` |
| `migrations/000001_initial_schema.up.sql` | Primary 153-168 | Schema change · `action_token_uses` |
| `web/src/views/action-landing.tsx` | Primary 1-30 | Screen · `ActionInfo`, `ActionLandingView` |
| `web/tests/backend/approval-security.spec.ts` | Primary 1-133 | Browser scenarios · `custom roles, private notes and clarification grants enforce approval boundaries`, `submit`, `detail` |
| `internal/asset/workflow.go` | Context (submission-workflow) 1-77 | Domain rules · `ReviewCriterion`, `PageSettings.EffectiveReviewCriteria`, `ValidateReviewCriteria` |
| `internal/platform/http/submission_handler_review.go` | Context (submission-review) 154-224 | HTTP handling · `SubmissionHandler.loadReviewState`, `SubmissionHandler.HandleUpdateStatus`, `respondReviewCommandError` |
| `internal/responsequery/review.go` | Context (submission-review) 1-391 | Domain rules · `ReviewOutcome`, `Service.ChangeReview`, `Service.Review` |
| `internal/responsequery/review_action.go` | Context (submission-review) 1-56 | Domain rules · `findReviewAction`, `saveReviewAction` |
| `internal/submission/review.go` | Context (submission-review) 1-574 | Domain rules · `ReviewCheck`, `ReviewNotification`, `ReviewAssignee` |
| `internal/submission/workflow.go` | Context (submission-workflow) 1-46 | Domain rules · `CanonicalReviewStageLabel`, `ResolveWorkflowLabel`, `receiptWorkflowStatus` |

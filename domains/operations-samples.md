# Personal campus examples and sample response cleanup

Operations & governance · stage 9 · 20 files · 1964 LOC (1735 primary) · 4 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-intake](submission-intake.md)

## Behavior and critical flows [LOCK]


### Personal sample access

- Authenticated account -> GET without body returns 200 Info for its private sample. IF no storage return zero Info. IF storage exists set available true even when no sample exists (zero UUIDs). is_sample compares current workspace to owned sample. Count all pages and submissions there. example_set = campus-v1 ONLY IF exactly seven pages AND all seven slugs start with `sample-campus-`, else empty. `internal/platform/http/sample_workspace_handler.go -> Handle` `internal/sampleworkspace/service.go -> Info`
- POST open, no body -> lock active user and check active membership in current workspace. Return existing user-owned sample if found. ELSE require non-sample source, create isolated workspace with owner and source IDs, slug sample-UUID, html disabled, randomSvg enabled, super_admin membership in sample ONLY and a campus project. Seed all or roll back. Retry reuses sample. `internal/sampleworkspace/service.go -> Ensure` `internal/sampleworkspace/service_test.go -> TestPostgresSampleSeedingRollback`
- Seed student, program, partner and organization datasets. For each form bind lookups, reuse option lists for >=5 options, create, publish version and mark inactive. Generate 231 responses total (scholarship 48, internship 42, thesis 39, survey 36, seminar 30, documents 24, organizations 12), traffic and dashboards. `internal/sampleworkspace/campus_catalog.go -> campusMasters` `internal/sampleworkspace/campus_catalog.go -> campusForms` `internal/sampleworkspace/campus_seed.go -> seed` `internal/sampleworkspace/campus_seed.go -> seedTraffic` `internal/sampleworkspace/campus_seed.go -> seedCampusDashboard`
- POST refresh requires exactly one JSON object `{acknowledge:true}` <=1024 bytes, no unknown fields. Else 400 CONFIRMATION_REQUIRED "Confirm replacing only your fictional sample forms, responses, datasets and dashboards with the campus examples. Your real workspace remains unchanged." Require active user AND active current membership AND owner AND source present. Lock sample -> remove its projects -> recreate and reseed -> atomic commit. `internal/platform/http/sample_workspace_handler.go -> Handle` `internal/sampleworkspace/campus_seed.go -> Refresh`
- POST return, no body, requires current owned sample -> target original workspace. POST delete requires `{acknowledge:true,phrase:"DELETE SAMPLE"}` exact case and spacing. Malformed or unconfirmed -> 400 CONFIRMATION_REQUIRED. Lock active user AND owned current workspace -> delete only that workspace -> commit -> target source. [INTENTIONAL_RULE] Owner can delete after losing source access. `internal/platform/http/sample_workspace_handler.go -> Handle` `internal/sampleworkspace/service.go -> Delete` `internal/sampleworkspace/service_test.go -> TestPostgresSampleDoesNotEscalateSourceRoleAndCanDeleteAfterRevocation`
- All actions require session. Unknown action -> 404. Invalid owner or state -> 403 FORBIDDEN "Sample workspace is not available to this account". Read/action failures -> 503 SAMPLE_UNAVAILABLE. On successful action create same-user session in target, best-effort logout previous token, set session cookie and X-CSRF-Token -> 200 `{user:{id:UUID,email:string,name:string,phone?:string,color:string,workspace_id:UUID,workspace_name:string,workspace_timezone:string,role_id:string,role_name:string,permissions:string[]|null,assigned_project_ids:UUID[]|null},csrf_token:string}`. Target session failure -> 403 WORKSPACE_UNAVAILABLE EXCEPT after deletion clear cookie -> 200 `{deleted:true,requires_login:true}`. `internal/platform/http/sample_workspace_handler.go -> Handle` `api/sample-workspace.openapi.json -> Session`
- Sample middleware when service and pool exist -> bypass GET, HEAD, OPTIONS, anonymous requests and exact sample open, return, refresh, delete or auth login, logout paths. Authenticated lookup failure -> 503 SAMPLE_UNAVAILABLE "Workspace safety check is unavailable. Try again." Sample permits read-only response queries, other mutations -> 403 SAMPLE_READ_ONLY "This sample workspace is read-only. Return to your workspace to create or change real data." `internal/platform/http/sample_workspace_handler.go -> Middleware` `internal/sampleworkspace/service.go -> AllowedMutation` `internal/sampleworkspace/service.go -> IsSample`
- Banner outside demo when enabled (local `tautan-ui:sample-workspace-banner` = 1) OR sample read-only. Hide unavailable, allow retry on load failure. Open with editor warning. Inside sample choose forms, reports, refresh confirmation, return, or delete. Require checkbox AND typed phrase for deletion. Disable concurrent actions. Successful refresh reloads analytics, other changes reload dashboard. `web/src/components/sample-workspace.tsx -> SampleWorkspaceControls` `web/src/lib/sample-banner-preference.ts -> useSampleBannerVisible` `web/src/lib/sample-banner-preference.ts -> setSampleBannerVisible`

### Flagged responses within a workspace

- GET stats requires session AND PermResponses -> count current workspace is_sample=true submissions, 200 `{sample_count:int64,can_purge:boolean}` where can_purge = count > 0. POST purge separately requires session AND PermSettings. Neither takes body. Missing identity -> 401, storage failures -> 500. `internal/platform/http/server.go -> HandleGetSampleResponsesStats` `internal/platform/http/server.go -> HandlePurgeSampleResponses` `internal/platform/http/submission_handler_review.go -> HandleGetSampleResponsesStats` `internal/platform/http/submission_handler_review.go -> HandlePurgeSampleResponses` `internal/submission/store_submissions.go -> CountSampleResponses`
- Delete flagged submissions and traffic with ip_hash equal to sample-view within current workspace atomically. For each matching active asset `views = max(0,views-deletedTrafficCount)`. Memory store deletes only flagged submissions. Return 200 `{purged:int64,message:"%d sample responses successfully purged"}` using removed submission count, including zero. `internal/submission/store_submissions.go -> PurgeSampleResponses` `internal/platform/http/submission_handler_review.go -> HandlePurgeSampleResponses`
- [INTENTIONAL_RULE] Campus inserts omit is_sample. Its default is false. Keep workspace deletion separate from flagged-response cleanup. `internal/sampleworkspace/campus_seed.go -> seed` `migrations/000002_add_submissions_is_sample.up.sql -> is_sample`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/sample-workspace` | session | No body | 200 Info | `internal/platform/http/server.go -> GET /api/v1/sample-workspace` `internal/platform/http/sample_workspace_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `POST /api/v1/sample-workspace/{action}` | session | {action} open or return without body, refresh {acknowledge:boolean}, delete {acknowledge:boolean,phrase:string} | 200 LoginResponse or {deleted:true,requires_login:true} | `internal/platform/http/server.go -> POST /api/v1/sample-workspace/{action}` `internal/platform/http/sample_workspace_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/sample-responses/stats` | session + PermResponses | No body | 200 {sample_count:int64,can_purge:boolean} | `internal/platform/http/server.go -> GET /api/v1/workspace/sample-responses/stats` `internal/platform/http/submission_handler_review.go -> HandleGetSampleResponsesStats` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/sample-responses/purge` | session + PermSettings | No body | 200 {purged:int64,message:string} | `internal/platform/http/server.go -> POST /api/v1/workspace/sample-responses/purge` `internal/platform/http/submission_handler_review.go -> HandlePurgeSampleResponses` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| Handle | 401 `UNAUTHORIZED` — Sign in to explore samples<br>503 `SAMPLE_UNAVAILABLE` — Sample workspace could not be loaded. Try again.<br>400 `CONFIRMATION_REQUIRED` — confirmation required<br>400 `CONFIRMATION_REQUIRED` — Confirm deletion of this sample workspace. Your real workspace will remain unchanged.<br>404 `NOT_FOUND` — Sample action not found<br>403 `FORBIDDEN` — forbidden<br>503 `SAMPLE_UNAVAILABLE` — Sample action could not finish. Your real workspace has not been replaced; retry safely.<br>403 `WORKSPACE_UNAVAILABLE` — You no longer have access to that workspace. Sign out and contact your administrator. | `internal/platform/http/sample_workspace_handler.go -> Handle` |
| HandleGetSampleResponsesStats | 401 `UNAUTHORIZED` — Not authenticated<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/submission_handler_review.go -> HandleGetSampleResponsesStats` |
| HandlePurgeSampleResponses | 401 `UNAUTHORIZED` — Not authenticated<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/submission_handler_review.go -> HandlePurgeSampleResponses` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Info` `{available:boolean, is_sample:boolean, workspace_id:UUID, source_workspace_id:UUID, pages:int, responses:int, example_set:string}` `internal/sampleworkspace/service.go -> Info`

## Acceptance scenarios

- [LOCK] [OPERATIONS-SAMPLES-001](../fixtures/operations-samples.json) · Available before first use · `internal/sampleworkspace/service.go -> Info`
  - Given `{"pool":true,"owned":false}`
  - When `{"action":"get"}`
  - Then `200` · result `{"available":true,"is_sample":false,"pages":0}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-002](../fixtures/operations-samples.json) · All seven campus slugs identify example set · `internal/sampleworkspace/service.go -> Info`
  - Given `{"pool":true,"owned":true,"pages":7,"campusPages":7}`
  - When `{"action":"get"}`
  - Then `200` · result `{"example_set":"campus-v1"}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-003](../fixtures/operations-samples.json) · Refresh refuses unknown fields · `internal/platform/http/sample_workspace_handler.go -> Handle`
  - Given `{"owner":true}`
  - When `{"acknowledge":true,"unexpected":1}`
  - Then `400` · result `{"code":"CONFIRMATION_REQUIRED"}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-004](../fixtures/operations-samples.json) · Delete phrase is case-sensitive · `internal/platform/http/sample_workspace_handler.go -> Handle`
  - Given `{"owner":true}`
  - When `{"acknowledge":true,"phrase":"delete sample"}`
  - Then `400` · result `{"code":"CONFIRMATION_REQUIRED"}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-005](../fixtures/operations-samples.json) · Source session unavailable after confirmed deletion · `internal/platform/http/sample_workspace_handler.go -> Handle`
  - Given `{"owner":true,"active":true,"sourceAccess":false}`
  - When `{"action":"delete","acknowledge":true,"phrase":"DELETE SAMPLE"}`
  - Then `200` · result `{"deleted":true,"requires_login":true}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-006](../fixtures/operations-samples.json) · Prevent edits to personal sample · `internal/platform/http/sample_workspace_handler.go -> Middleware`
  - Given `{"sample":true,"session":true}`
  - When `{"action":"edit"}`
  - Then `403` · result `{"code":"SAMPLE_READ_ONLY"}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-007](../fixtures/operations-samples.json) · No flagged records · `internal/platform/http/submission_handler_review.go -> HandleGetSampleResponsesStats`
  - Given `{"permission":"PermResponses","flagged":0}`
  - When `{"action":"stats"}`
  - Then `200` · result `{"sample_count":0,"can_purge":false}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-008](../fixtures/operations-samples.json) · Traffic decrement cannot go negative · `internal/submission/store_submissions.go -> PurgeSampleResponses`
  - Given `{"views":1,"sampleViews":3,"flagged":2,"unflagged":5}`
  - When `{"action":"purge"}`
  - Then `commit` · result `{"views":0,"purged":2,"remaining":5}` · effects `[]`
- [LOCK] [OPERATIONS-SAMPLES-009](../fixtures/operations-samples.json) · Missing authenticated principal at GET /api/v1/sample-workspace · `internal/platform/http/sample_workspace_handler.go -> Handle`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/sample-workspace"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/sample-workspace.openapi.json` | Primary 1-296 | API schema · `info`, `security`, `paths` |
| `internal/platform/http/sample_workspace_handler.go` | Primary 1-126 | HTTP handling · `SampleWorkspaceHandler`, `SampleWorkspaceHandler.Handle`, `SampleWorkspaceHandler.Middleware` |
| `internal/platform/http/sample_workspace_test.go` | Primary 1-60 | Go checks · `TestSampleWorkspaceRejectsMutationsWithoutBlockingOriginal` |
| `internal/platform/http/server.go` | Primary 248-251, 361-362 | HTTP handling · `GET /api/v1/sample-workspace`, `POST /api/v1/sample-workspace/{action}`, `GET /api/v1/workspace/sample-responses/stats` |
| `internal/platform/http/submission_handler_review.go` | Primary 774-807 | HTTP handling · `SubmissionHandler.HandleGetSampleResponsesStats`, `SubmissionHandler.HandlePurgeSampleResponses` |
| `internal/sampleworkspace/campus_answers.go` | Primary 1-94 | Domain rules · `campusRawAnswers`, `campusReviewStatus` |
| `internal/sampleworkspace/campus_catalog.go` | Primary 1-151 | Domain rules · `campusForm`, `campusMaster`, `campusStudent` |
| `internal/sampleworkspace/campus_seed.go` | Primary 1-259 | Initial data · `Service.Refresh`, `seed`, `seedTraffic` |
| `internal/sampleworkspace/campus_test.go` | Primary 1-176 | Go checks · `TestCampusExampleDatesAndResearchTitlesAreMeaningful`, `TestPostgresCampusExamplesHaveCoherentAnswersAndWorkingDashboards`, `TestPostgresCampusRefreshIsOwnedAtomicAndKeepsOriginalRecords` |
| `internal/sampleworkspace/service.go` | Primary 1-146 | Domain rules · `Service`, `Info`, `Service.Info` |
| `internal/sampleworkspace/service_test.go` | Primary 1-164 | Go checks · `TestPostgresSampleWorkspaceIsolationRetryAndDelete`, `TestPostgresSampleDoesNotEscalateSourceRoleAndCanDeleteAfterRevocation`, `TestPostgresSampleSeedingRollback` |
| `internal/submission/service.go` | Primary 1420-1426 | Domain rules · `Service.PurgeSampleResponses`, `Service.CountSampleResponses` |
| `internal/submission/store_submissions.go` | Primary 462-491, 1123-1164 | Persistence · `MemoryStore.PurgeSampleResponses`, `MemoryStore.CountSampleResponses`, `SQLStore.PurgeSampleResponses` |
| `migrations/000002_add_submissions_is_sample.up.sql` | Primary 1-2 | Schema change · `submissions`, `idx_submissions_is_sample` |
| `web/src/components/sample-workspace.tsx` | Primary 1-46 | User actions · `SampleWorkspaceControls`, `sampleReadOnly` |
| `web/src/lib/sample-banner-preference.ts` | Primary 1-45 | Client rules · `useSampleBannerVisible`, `setSampleBannerVisible`, `STORAGE_KEY` |
| `web/tests/backend/sample-workspace.spec.ts` | Primary 1-51 | Browser scenarios · `sampleAssets`, `scholarship`, `realListing` |
| `web/src/lib/demo-responses.ts` | Context (demo-mode) 1-54 | Client rules · `generateResponses`, `names`, `tasks` |
| `web/src/lib/ops-api.ts` | Context (operations-job-center) 1-56, 98-114 | Client API · `GoOperation`, `startGoSuiteInstallation`, `getGoOperation` |
| `web/src/views/operations.tsx` | Context (operations-job-center) 1-102 | Screen · `Operations`, `label`, `kindLabel` |

# Workspace job inspection and recovery

Operations & governance · stage 9 · 16 files · 2196 LOC (1059 primary) · 4 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [notification-queues](notification-queues.md), [operations-suite-install](operations-suite-install.md), [operations-samples](operations-samples.md)

## Behavior and critical flows [LOCK]


### Visibility and screens

- Authenticated operator with create OR export OR settings -> monitor workspace suite, email and export work. Recheck current membership. Super administrator gets all relevant grants. No session -> 401 UNAUTHORIZED. Insufficient access -> 403 FORBIDDEN. All operations return 503 JOB_UNAVAILABLE on unexpected errors -> refresh before retry. `internal/platform/http/job_center_handler.go -> Handle` `internal/platform/http/job_center_handler.go -> jobCenterError` `internal/jobcenter/service.go -> authorize`
- GET list -> 200 Page. GET detail requires kind and UUID -> 200 Job. Missing or invisible job -> 404 NOT_FOUND. Both use the same projection. Return latest audited job request ID if present. NEVER expose recipients, contents, raw failures or private export data here. No sheets source. `internal/jobcenter/service.go -> List` `internal/jobcenter/service.go -> Get` `internal/jobcenter/service.go -> jobProjection` `internal/jobcenter/service.go -> Job` `internal/platform/http/job_center_handler.go -> Handle`
- Suite -> nonarchived project AND (admin OR (project member AND (actor OR executor))). Report succeeded steps / total, operation error code and first successful portal microsite ID if any. Export -> export grant AND active asset in nonarchived project AND (admin OR (requester AND project member)). Return page ID, code EXPORT_FAILED on failure. Email -> admin ONLY. Processing with next attempt <= now projects delivery_unknown. Codes DELIVERY_UNKNOWN or DELIVERY_FAILED. `internal/jobcenter/service.go -> jobProjection`
- Optional filters AND together. kind=suite|email|export. status=queued|running|retry_wait|needs_attention|cancel_requested|cancelled|succeeded|pending|processing|sent|failed|delivery_unknown|completed. project_id UUID (zero = all). RFC3339 from <= until inclusive on created_at. limit integer 1..50, default 25. cursor <=512 bytes unpadded URL-safe base64 JSON `{at:timestamp,kind:string,id:UUID}` with valid kind, nonzero time AND ID. Invalid path type, filter, JSON or required version -> 400 INVALID_INPUT. `internal/jobcenter/service.go -> List` `internal/jobcenter/service.go -> validKind` `internal/platform/http/job_center_handler.go -> Handle` `internal/platform/http/job_center_handler.go -> jobCenterError`
- Sort descending (created_at,kind,id) -> take tuples strictly below cursor -> read limit+1 -> IF extra THEN emit next_cursor from last retained row. Operations screen defaults to active project, shows ten per page, keeps cursor history per filter, polls first page every 10 seconds. Inspect details -> choose supported action -> confirm -> refresh. Show errors or empty results. `internal/jobcenter/service.go -> List` `web/src/views/operations.tsx -> Operations`

### Action admission and transitions

- POST action JSON `{expected_updated_at?:timestamp,confirm_duplicate_delivery?:boolean=false}`. Rate limit if configured 30/user/minute, SMTP tests 2/user/minute. Denied OR limiter error -> 429 RATE_LIMITED. Read job -> require action in actions ELSE 403 FORBIDDEN. Success -> 200 refreshed Job. `internal/platform/http/job_center_handler.go -> Handle` `internal/jobcenter/service.go -> Change`
- Suite requires create AND edit AND publish AND master. resume from needs_attention OR retry_wait. cancel from either OR queued OR running. [INTENTIONAL_RULE] Delegate to suite transition without requiring expected_updated_at. `internal/jobcenter/service.go -> actions` `internal/jobcenter/service.go -> Change`
- For export and email require nonzero expected_updated_at -> lock and reauthorize -> match row version AND state ELSE 409 JOB_CONFLICT -> mutate, clear lease, update timestamp, audit action and request ID -> commit together. cancel -> cancelled. `internal/jobcenter/service.go -> Change` `internal/platform/http/job_center_handler.go -> jobCenterError`
- Export owner ONLY with export AND (NOT sensitive OR sensitive permission). cancel queued OR processing. retry failed -> queued, clear error, expiry now+24h. Require active resource and renewed project check. `internal/jobcenter/service.go -> actions` `internal/jobcenter/service.go -> Change`
- Email admin ONLY. cancel pending OR delivery_unknown. retry failed OR delivery_unknown ONLY IF unexpired AND delivery still authorized. Unknown delivery retry requires confirm_duplicate_delivery=true ELSE 422 DUPLICATE_DELIVERY_RISK. Reset to pending with attempts=0, next attempt now, no last error. `internal/jobcenter/service.go -> actions` `internal/jobcenter/service.go -> Change` `internal/platform/http/job_center_handler.go -> jobCenterError`
- POST email-test requires admin AND settings AND JSON `{request_key:UUID}` nonzero AND configured SMTP ELSE 409 SMTP_NOT_CONFIGURED for missing SMTP. Queue system_test to active user's own address, pending, expires in one hour. ID = UUID SHA1(workspace, user+":smtp-test:"+key). Ignore duplicate insertion, audit new job only. Return 202 Job, delivery unconfirmed. `internal/jobcenter/service.go -> TestEmail` `internal/platform/http/job_center_handler.go -> Handle` `internal/platform/http/job_center_handler.go -> jobCenterError`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/operation-jobs` | session + create OR export OR settings | ?kind, ?status, ?project_id, ?from, ?until, ?cursor, ?limit | 200 Page | `internal/platform/http/server.go -> GET /api/v1/operation-jobs` `internal/platform/http/job_center_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `POST /api/v1/operation-jobs/email-test` | session + admin + settings | {request_key:UUID} | 202 Job | `internal/platform/http/server.go -> POST /api/v1/operation-jobs/email-test` `internal/platform/http/job_center_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `GET /api/v1/operation-jobs/{kind}/{id}` | session + scoped access | {kind}, {id:UUID} | 200 Job | `internal/platform/http/server.go -> GET /api/v1/operation-jobs/{kind}/{id}` `internal/platform/http/job_center_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `POST /api/v1/operation-jobs/{kind}/{id}/{action}` | session + scoped access + allowed action | {kind}, {id:UUID}, {action}, {expected_updated_at?:timestamp,confirm_duplicate_delivery?:boolean} | 200 Job | `internal/platform/http/server.go -> POST /api/v1/operation-jobs/{kind}/{id}/{action}` `internal/platform/http/job_center_handler.go -> Handle` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| Handle | 401 `UNAUTHORIZED` missing session<br>400 `INVALID_INPUT` invalid filters, identifiers, JSON or version<br>403 `FORBIDDEN` denied<br>404 `NOT_FOUND` job invisible or absent<br>409 `JOB_CONFLICT` stale state<br>409 `SMTP_NOT_CONFIGURED` no SMTP<br>422 `DUPLICATE_DELIVERY_RISK` retry without consent<br>429 `RATE_LIMITED` rate gate failed<br>503 `JOB_UNAVAILABLE` unconfirmed result | `internal/platform/http/job_center_handler.go -> Handle` `internal/platform/http/job_center_handler.go -> jobCenterError` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Job` `{kind:string, id:UUID, status:string, created_at:timestamp, updated_at:timestamp, project_id?:UUID or null, resource_id?:UUID or null, resource_type?:string, attempts:int, code?:string, steps_done:int, steps_total:int, actions:string[], request_id?:string}` `internal/jobcenter/service.go -> Job`
- `Page` `{items:Job[], next_cursor?:string, sheets_jobs_available:boolean}` `internal/jobcenter/service.go -> Page`

## Acceptance scenarios

- [LOCK] [OPERATIONS-JOB-CENTER-001](../fixtures/operations-job-center.json) · Maximum page size · `internal/platform/http/job_center_handler.go -> Handle`
  - Given `{"permissions":["create"],"jobs":0}`
  - When `{"limit":50}`
  - Then `200` · result `{"items":[]}` · effects `[]`
- [LOCK] [OPERATIONS-JOB-CENTER-002](../fixtures/operations-job-center.json) · Reject oversized page · `internal/platform/http/job_center_handler.go -> Handle`
  - Given `{"permissions":["export"]}`
  - When `{"limit":51}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [OPERATIONS-JOB-CENTER-003](../fixtures/operations-job-center.json) · Stale export version · `internal/jobcenter/service.go -> Change`
  - Given `{"owner":true,"export":true,"status":"failed","updated_at":"2026-01-02T00:00:00Z"}`
  - When `{"action":"retry","expected_updated_at":"2026-01-01T00:00:00Z"}`
  - Then `409` · result `{"code":"JOB_CONFLICT"}` · effects `[]`
- [LOCK] [OPERATIONS-JOB-CENTER-004](../fixtures/operations-job-center.json) · Duplicate delivery warning · `internal/jobcenter/service.go -> Change`
  - Given `{"admin":true,"settings":true,"status":"delivery_unknown","expired":false}`
  - When `{"action":"retry","expected_updated_at":"2026-01-02T00:00:00Z","confirm_duplicate_delivery":false}`
  - Then `422` · result `{"code":"DUPLICATE_DELIVERY_RISK"}` · effects `[]`
- [LOCK] [OPERATIONS-JOB-CENTER-005](../fixtures/operations-job-center.json) · Admin cannot cancel another requester's export · `internal/jobcenter/service.go -> actions`
  - Given `{"owner":false,"admin":true,"export":true}`
  - When `{"kind":"export","status":"queued"}`
  - Then `project` · result `{"actions":[]}` · effects `[]`
- [LOCK] [OPERATIONS-JOB-CENTER-006](../fixtures/operations-job-center.json) · Test must target active account · `internal/jobcenter/service.go -> TestEmail`
  - Given `{"admin":true,"settings":true,"smtpConfigured":true,"newKey":true}`
  - When `{"request_key":"01112233-4455-4677-8899-aabbccddeeff"}`
  - Then `202` · result `{"status":"pending","kind":"email"}` · effects `[]`
- [LOCK] [OPERATIONS-JOB-CENTER-007](../fixtures/operations-job-center.json) · No simulated delivery · `internal/jobcenter/service.go -> TestEmail`
  - Given `{"admin":true,"settings":true,"smtpConfigured":false}`
  - When `{"request_key":"01112233-4455-4677-8899-aabbccddeeff"}`
  - Then `409` · result `{"code":"SMTP_NOT_CONFIGURED"}` · effects `[]`
- [LOCK] [OPERATIONS-JOB-CENTER-008](../fixtures/operations-job-center.json) · Missing authenticated principal at GET /api/v1/operation-jobs · `internal/platform/http/job_center_handler.go -> Handle`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/operation-jobs"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 114-121 | API schema · `/api/v1/operation-jobs`, `/api/v1/operation-jobs/email-test`, `/api/v1/operation-jobs/{kind}/{id}` |
| `internal/jobcenter/service.go` | Primary 1-430 | Domain rules · `Actor`, `Job`, `Filter` |
| `internal/jobcenter/service_test.go` | Primary 1-199 | Go checks · `TestPostgresOperationsCenterScopesPaginationPrivacyAndRevocation`, `TestPostgresJobRetryAndCancelAreFencedAndUnknownEmailRequiresConsent`, `TestPostgresExplicitSMTPTestUsesAccountScopeAndIdempotency` |
| `internal/platform/http/job_center_handler.go` | Primary 1-146 | HTTP handling · `JobCenterHandler`, `NewJobCenterHandler`, `JobCenterHandler.Handle` |
| `internal/platform/http/server.go` | Primary 168-174 | HTTP handling · `GET /api/v1/operation-jobs`, `POST /api/v1/operation-jobs/email-test`, `GET /api/v1/operation-jobs/{kind}/{id}` |
| `web/src/lib/go-api.ts` | Primary 1036-1053 | Client API · `SampleWorkspaceInfo`, `getSampleWorkspace`, `changeSampleWorkspace` |
| `web/src/lib/ops-api.ts` | Primary 1-56, 98-114 | Client API · `GoOperation`, `startGoSuiteInstallation`, `getGoOperation` |
| `web/src/views/operations.tsx` | Primary 1-102 | Screen · `Operations`, `label`, `kindLabel` |
| `web/tests/backend/operations.spec.ts` | Primary 1-51 | Browser scenarios · `operations filters a real suite job, opens safe details and never simulates SMTP delivery`, `smtp`, `queued` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 264-288 | Browser scenarios · `#031 Operations renders at most ten entries from each server cursor`, `ids`, `items` |
| `internal/notification/worker.go` | Context (notification-queues) 1-330 | Domain rules · `EmailSender`, `WorkerConfig`, `DefaultWorkerConfig` |
| `internal/operations/worker.go` | Context (operations-suite-install) 1-447 | Domain rules · `Service.Run`, `Service.claim`, `Service.ProcessNext` |
| `internal/platform/http/operations_handler.go` | Context (operations-suite-install) 1-137 | HTTP handling · `OperationsHandler`, `NewOperationsHandler`, `OperationsHandler.allowMutation` |
| `internal/platform/http/sample_workspace_handler.go` | Context (operations-samples) 1-126 | HTTP handling · `SampleWorkspaceHandler`, `SampleWorkspaceHandler.Handle`, `SampleWorkspaceHandler.Middleware` |
| `web/src/components/sample-workspace.tsx` | Context (operations-samples) 1-46 | User actions · `SampleWorkspaceControls`, `sampleReadOnly` |
| `web/tests/backend/sample-workspace.spec.ts` | Context (operations-samples) 1-51 | Browser scenarios · `sampleAssets`, `scholarship`, `realListing` |

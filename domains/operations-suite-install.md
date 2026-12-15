# Durable suite installation and progress

Pages & templates · stage 3 · 13 files · 2598 LOC (1639 primary) · 4 primary HTTP routes · 3 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-template-kits](page-template-kits.md), [master-data-datasets](master-data-datasets.md)

## Behavior and critical flows [LOCK]

- Creator -> start suite (route PermCreate) -> follow returned operation via detail OR list -> cancel OR resume. Authenticated mutations share user limit 30/minute. Limiter error OR refusal -> 429 RATE_LIMITED. Invalid operation UUID OR foreign workspace -> 404 NOT_FOUND. Denied -> 403 FORBIDDEN. Conflict -> 409 OPERATION_CONFLICT. Unconfirmed -> 503 OPERATION_UNAVAILABLE, inspect progress before submitting again. `internal/platform/http/operations_handler.go -> HandleStartSuite` `internal/platform/http/operations_handler.go -> HandleChange` `internal/platform/http/operations_handler.go -> HandleGet` `internal/platform/http/operations_handler.go -> allowMutation` `internal/platform/http/operations_handler.go -> operationError` `internal/operations/service.go -> Get`
- Read detail OR cancel -> active user AND active workspace membership with global OR same-workspace role, unarchived project, project assignment UNLESS admin/super_admin. Only actor, executor, admin OR super_admin. List -> active membership and user, same actor/executor/admin and assignment filter, optional project_id, newest created_at then ID descending, max 50. NEVER expose manifest OR lease owner. `internal/operations/service.go -> authorize` `internal/operations/service.go -> Operation` `internal/operations/service.go -> List` `internal/operations/service.go -> Get` `internal/operations/service.go -> Change`
- Start, resume and every running step require create AND edit AND publish AND master grants UNLESS super_admin. Reject explicit disablement of pages, microsites OR master, even for super_admin. Resume additionally requires operation visibility. `internal/operations/service.go -> authorize` `internal/operations/service.go -> Start` `internal/operations/service.go -> Change` `internal/operations/worker.go -> processStep`

### Admission and plan

- Invalid JSON -> 400 INVALID_INPUT. Nil project OR request key OR template ID >100 bytes -> conflict. Unknown suite -> NOT_FOUND. Lock membership for authorization. Identity = workspace + project + actor + suite_install + request_key. Fingerprint = hex SHA256(`suite-install:v1:{projectUUID}:{templateID}`). Existing OR concurrent key with equal fingerprint -> same operation. Different -> conflict. ELSE atomically store queued operation, plan and QUEUED event. `internal/platform/http/operations_handler.go -> HandleStartSuite` `internal/operations/service.go -> Start` `internal/operations/service.go -> fingerprint` `internal/operations/catalog.go -> makeManifest`
- Snapshot catalog and required field datasets. Hash and remove nonempty check-in PINs from page settings. Ticket PIN expiry = now UTC +24h. Empty countdown target = now UTC +21 days. `internal/operations/catalog.go -> makeManifest`
- Steps start pending at sequence 1 with UUIDv5(operation UUID, step key). Ordered keys = dataset:{master} for each dataset -> for each page, option:{page}:{field} for choice/dropdown/checkboxes IF >=5 options OR master bound, then page:{page} -> portal:{portal} -> publish. `internal/operations/service.go -> manifestSteps` `internal/operations/service.go -> resourceID`

### Execution and races

- Claim oldest due queued, retry_wait, cancel_requested OR running with expired lease. Skip locked rows and active workspace/global maintenance. Increment attempts, set owner and 45s lease, enter running except cancellation. Each step locks operation, checks owner and executor, takes first pending, commits resource and step together then renews lease. Reject mismatched manifest ID, >20 pages, >100 steps OR missing pending step. `internal/operations/worker.go -> claim` `internal/operations/worker.go -> processStep`
- Serialize shared resource creation. Reuse active dataset with matching title, key column and columns. Bind same-project dataset version from succeeded step, reject missing parent value OR blank label. Reuse option list with same name and ordered options. [INTENTIONAL_RULE] Below five materialized options, skip creation with nil resource ID even if the manifest scheduled a step. `internal/operations/worker.go -> processStep` `internal/operations/worker.go -> createDataset` `internal/operations/worker.go -> preparedFields` `internal/operations/worker.go -> createOptions`
- Slug = kind + hyphen + first 20 bytes of template ID + hyphen + operation UUID. Portal verifies saved page revisions, prepends active `#/p/{slug}` links, retains template blocks without /p/ URLs. Publish all pages and portal in one transaction ONLY IF still Draft AND revisions match. Failure rolls back publication, preserving earlier commits. Success -> succeeded, clear lease, audit suite_installed. `internal/operations/worker.go -> suiteSlug` `internal/operations/worker.go -> createPage` `internal/operations/worker.go -> createPortal` `internal/operations/worker.go -> processStep`
- Failures update ONLY running operation owned by worker. Forbidden -> PERMISSION_CHANGED, modified input -> RESOURCE_CHANGED, conflict -> MANIFEST_INVALID, readiness failure -> PUBLISH_BLOCKED. Each -> needs_attention. Other -> INSTALLATION_FAILED, retry_wait UNLESS attempts >=5 then needs_attention. Delay = 5s * min(attempts,12). `internal/operations/worker.go -> markFailure`
- Resume ONLY from needs_attention OR retry_wait -> queued. Cancel any nonterminal -> cancel_requested -> worker marks cancelled before creating further resources. Both commands set caller as executor, clear error and lease, set next attempt to now. Unsupported action OR succeeded OR cancelled -> conflict. `internal/operations/service.go -> Change` `internal/operations/worker.go -> processStep`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/suite-installations` | session + PermCreate | {project_id:UUID, template_id:string, request_key:UUID} | 202 op | `internal/platform/http/server.go -> POST /api/v1/suite-installations` `internal/platform/http/operations_handler.go -> HandleStartSuite` |
| [REDESIGN_CANDIDATE] `GET /api/v1/operations` | session | ?project_id | 200 {operations} | `internal/platform/http/server.go -> GET /api/v1/operations` `internal/platform/http/operations_handler.go -> HandleList` |
| [REDESIGN_CANDIDATE] `GET /api/v1/operations/{id}` | session | — | 200 op | `internal/platform/http/server.go -> GET /api/v1/operations/{id}` `internal/platform/http/operations_handler.go -> HandleGet` |
| [REDESIGN_CANDIDATE] `POST /api/v1/operations/{id}/{action}` | session | — | 200 op | `internal/platform/http/server.go -> POST /api/v1/operations/{id}/{action}` `internal/platform/http/operations_handler.go -> HandleChange` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleStartSuite | 400 `INVALID_INPUT` — Choose a suite and project with a valid request identifier | `internal/platform/http/operations_handler.go -> HandleStartSuite` |
| HandleList | 400 `INVALID_INPUT` — Invalid project identifier | `internal/platform/http/operations_handler.go -> HandleList` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Suite` `{id:string, title:string, masterDatasetIds:string[], pageTemplateIds:string[], micrositeTemplateId:string}` `internal/operations/catalog.go -> Suite`
- `MasterBlueprint` `{id:string, title:string, description:string, keyColumn:string, columns:string[], rows:DataRow[]}` `internal/operations/catalog.go -> MasterBlueprint`
- `Manifest` `{pin_hashes?:map[string]string, version:string, suite:Suite, pages:Template[], portal:Template, masters:MasterBlueprint[]}` `internal/operations/catalog.go -> Manifest`
- `Step` `{key:string, sequence:int, status:string, resource_type:string, resource_id:UUID, resource_revision:int, resource_owned:boolean}` `internal/operations/service.go -> Step`
- `Operation` `{id:UUID, workspace_id:UUID, project_id:UUID, actor_id:UUID, executor_id:UUID, kind:string, template_id:string, status:string, error_code:string, attempts:int, created_at:timestamp, updated_at:timestamp, finished_at?:timestamp or null, steps:Step[]}` `internal/operations/service.go -> Operation`

## Owner decisions

- [LEGACY_QUIRK] Dataset reuse compares title and schema without requiring equal rows. Existing project data may differ from catalog defaults. `internal/operations/worker.go -> createDataset`

## Acceptance scenarios

- [LOCK] [OPERATIONS-SUITE-INSTALL-001](../fixtures/operations-suite-install.json) · Replay lost response · `internal/operations/service.go -> Start`
  - Given `{"sameKey":true,"sameFingerprint":true}`
  - When `{"action":"start"}`
  - Then `202` · result `{"sameOperation":true}` · effects `[]`
- [LOCK] [OPERATIONS-SUITE-INSTALL-002](../fixtures/operations-suite-install.json) · Reused key different template · `internal/operations/service.go -> Start`
  - Given `{"sameKey":true,"sameFingerprint":false}`
  - When `{"action":"start"}`
  - Then `409` · result `{"code":"OPERATION_CONFLICT"}` · effects `[]`
- [LOCK] [OPERATIONS-SUITE-INSTALL-003](../fixtures/operations-suite-install.json) · Insufficient grants · `internal/operations/service.go -> authorize`
  - Given `{"role":"admin","master":false}`
  - When `{"mutation":true}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [OPERATIONS-SUITE-INSTALL-004](../fixtures/operations-suite-install.json) · No retry after success · `internal/operations/service.go -> Change`
  - Given `{"status":"succeeded"}`
  - When `{"action":"resume"}`
  - Then `409` · result `{"code":"OPERATION_CONFLICT"}` · effects `[]`
- [LOCK] [OPERATIONS-SUITE-INSTALL-005](../fixtures/operations-suite-install.json) · Resume inspected failure · `internal/operations/service.go -> Change`
  - Given `{"status":"needs_attention","authorized":true}`
  - When `{"action":"resume"}`
  - Then `200` · result `{"status":"queued","error_code":""}` · effects `[]`
- [LOCK] [OPERATIONS-SUITE-INSTALL-006](../fixtures/operations-suite-install.json) · Fourth transient failure · `internal/operations/worker.go -> markFailure`
  - Given `{"attempts":4}`
  - When `{"cause":"transient"}`
  - Then `retry_wait` · result `{"delaySeconds":20,"error_code":"INSTALLATION_FAILED"}` · effects `[]`
- [LOCK] [OPERATIONS-SUITE-INSTALL-007](../fixtures/operations-suite-install.json) · Fifth transient failure · `internal/operations/worker.go -> markFailure`
  - Given `{"attempts":5}`
  - When `{"cause":"transient"}`
  - Then `needs_attention` · result `{"error_code":"INSTALLATION_FAILED"}` · effects `[]`
- [LOCK] [OPERATIONS-SUITE-INSTALL-008](../fixtures/operations-suite-install.json) · Changed page blocks publication · `internal/operations/worker.go -> markFailure`
  - Given `{"draftRevision":3}`
  - When `{"plannedRevision":2,"cause":"ErrResourceChanged"}`
  - Then `needs_attention` · result `{"error_code":"RESOURCE_CHANGED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2793-2898, 4045-4105 | API schema · `/api/v1/suite-installations`, `/api/v1/operations`, `/api/v1/operations/{id}` |
| `internal/operations/catalog.go` | Primary 1-122 | Domain rules · `Suite`, `MasterBlueprint`, `Manifest` |
| `internal/operations/clone.go` | Primary 1-16 | Domain rules · `jsonFields` |
| `internal/operations/service.go` | Primary 1-411 | Domain rules · `Actor`, `Step`, `Operation` |
| `internal/operations/service_test.go` | Primary 1-257 | Go checks · `TestPostgresAllSuitesAreAtomicPublishedAndIdempotent`, `TestPostgresSuiteRecoveryLeasePermissionAndCancellation`, `TestPostgresSuitePublicationAndStepRollback` |
| `internal/operations/worker.go` | Primary 1-447 | Domain rules · `Service.Run`, `Service.claim`, `Service.ProcessNext` |
| `internal/platform/http/operations_handler.go` | Primary 1-137 | HTTP handling · `OperationsHandler`, `NewOperationsHandler`, `OperationsHandler.allowMutation` |
| `internal/platform/http/server.go` | Primary 301-308 | HTTP handling · `POST /api/v1/suite-installations`, `GET /api/v1/operations`, `GET /api/v1/operations/{id}` |
| `migrations/000001_initial_schema.up.sql` | Primary 640-713 | Schema change · `operation_events`, `operation_steps`, `operations` |
| `internal/operations/suite-catalog.json` | Context (data-model) 1-30 | Initial data · `suites` · header through L30 only |
| `web/src/lib/solution-bundles.ts` | Context (page-template-kits) 1-824 | Client rules · `SolutionBundle`, `extendedPageTemplates`, `extendedMicroTemplates` |
| `web/tests/backend/acceptance-suite.spec.ts` | Context (page-template-kits) 1-29 | Browser scenarios · `suite recovers committed ${stage} with lost response and reload`, `install` |
| `web/tests/backend/durable-suite.spec.ts` | Context (page-template-kits) 1-76 | Browser scenarios · `lost start response is recovered after reload without duplicate resources`, `a separate browser session can discover and open the saved server installation`, `an unfinished legacy browser journal is recovered before retiring the previous installer` |

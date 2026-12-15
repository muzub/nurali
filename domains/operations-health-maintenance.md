# Runtime health, operational incidents and maintenance

Operations & governance · stage 9 · 21 files · 2149 LOC (2149 primary) · 10 primary HTTP routes · 6 table declarations · 2 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-settings](workspace-settings.md)

## Behavior and critical flows [LOCK]


### Probe contracts

- Public monitoring, no body. `GET /livez` -> 200 text `ok` plus LF. `GET /readyz` or `/healthz` -> IF server maintenance blocks OR lookup fails THEN 503 `{status:"maintenance_or_unavailable"}` and Retry-After 30. ELSE require available frontend AND ready flag unless unset AND database ping AND registered scanner within shared 2 s. Success -> 200 text `ready` plus LF. Failure -> 503 `{status:"unavailable",checks:{application?:"not_ready",database:"ok"|"unavailable"|"unconfigured",file_scanner?:"ok"|"unavailable"}}`. `internal/platform/http/server.go -> handleLivez` `internal/platform/http/server.go -> handleReadyz`
- Public `GET /api/v1/health` -> `{status:"healthy"|"degraded",timestamp:UTC_RFC3339,version?:string,uptime?:string,checks?:map<string,string>,system?:{go_version:string,num_goroutines:int,alloc_mb:string}}`. IF explicitly unready OR database missing/unreachable within 2 s THEN degraded 503 ELSE healthy 200. Production omits optional fields. Other environments expose rounded seconds, allocation in MiB formatted with two decimals and MB suffix, application not_ready if set, database connected, not_configured or unreachable with reason. `internal/platform/http/server.go -> handleHealth`
- `GET /metrics` -> Prometheus text. Production ONLY requires `Authorization: Bearer <configured token>`. Empty configuration OR mismatch -> 401 text `metrics authentication required` with Bearer challenge realm metrics. `internal/platform/http/server.go -> handleMetrics`

### System health and incidents

- Settings operator -> session AND PermSettings AND current active user and membership with admin OR super_admin role in a non-sample workspace. Missing auth -> 401 UNAUTHORIZED. Forbidden -> 403 FORBIDDEN "System Health requires workspace administration". Other failures -> 503 HEALTH_UNAVAILABLE "System Health is unavailable. The last observation must not be treated as current". `internal/platform/http/server.go -> handleHealth` `internal/health/service.go -> authorize` `internal/platform/http/system_health_handler.go -> Handle` `internal/platform/http/system_health_handler.go -> systemHealthError`
- GET -> 200 `HealthSnapshot = Observation & {build:{version:string,revision:string,built_at?:string,dirty:boolean,schema_version:number},incidents:Incident[],history:Sample[],server_allowed:boolean,instance?:InstanceStats,http?:{requests:number,server_errors:number,requests_per_second:number,error_rate:number,average_latency_ms:number}}`. Include instance ONLY IF super_admin AND server authority, http ONLY IF also metrics available. Rates = requests/max(uptime_seconds,1), 5xx/max(requests,1), duration_ns/max(requests,1)/1e6. `internal/health/service.go -> Snapshot` `internal/health/service.go -> Get` `internal/platform/http/system_health_handler.go -> Handle` `web/src/lib/ops-api.ts -> SystemHealthSnapshot`
- Newest 50 workspace incidents by opened_at. History newest 48 samples from past 24 h. No observation -> unknown with empty queues and components. Age > max(3 intervals,90 s) -> stale overall, change ONLY healthy components to stale. POST acknowledge UUID path, no body -> invalid UUID 400 INVALID_INPUT, missing OR foreign incident 403 FORBIDDEN, else atomically set first acknowledgement time and user if absent and audit `acknowledged_health_incident` -> 200 `{acknowledged:true}`. Acknowledgement leaves incident status intact. `internal/health/service.go -> Get` `internal/health/service.go -> Acknowledge` `internal/platform/http/system_health_handler.go -> Handle`
- Collector -> interval default 30 s, 20 s collection budget. Probe database (2 s) and storage (3 s). Isolated attachment save -> open -> read up to 128 bytes -> close -> delete with independent 2 s budget. Require all successful AND content equal. Record DATABASE_UNAVAILABLE, STORAGE_UNAVAILABLE or SCHEMA_MISMATCH when probe fails or maximum applied migration version differs from build. `internal/health/service.go -> NewService` `internal/health/service.go -> Run` `internal/health/service.go -> Collect` `internal/health/probe.go -> StorageProbe`
- IF nondecreasing counters AND delta requests >=20 THEN API_ERRORS when delta5xx/deltaRequests >0.05, API_LATENCY when deltaDuration/deltaRequests >2 s ELSE traffic not_observed. STORAGE_CAPACITY_LOW when free local bytes < threshold (default 100 MiB). CLEANUP_FAILED when failed OR age > max(2 cleanup intervals,2 h), default interval 1 h. No cleanup sample -> not_observed. `internal/health/service.go -> Collect` `internal/health/service.go -> NewService`
- Queues count workspace pending / failed states. Suite `queued,running,retry_wait,cancel_requested / needs_attention`, email `pending,processing / failed,delivery_unknown`, export `queued,processing / failed`. Oldest seconds = now minus earliest pending creation excluding suite cancel_requested, zero when empty. ANY age > configured warning (default 900 s) -> QUEUE_BACKLOG unless paused. `internal/health/service.go -> Collect` `internal/health/service.go -> NewService`
- Worker heartbeat absent -> unknown, age >90 s -> degraded with SUITE_WORKER_STALE, EMAIL_WORKER_STALE or EXPORT_WORKER_STALE. Email worker without SMTP AND zero pending -> not_configured. Due maintenance overrides worker status to paused. Optional smtp, turnstile, sheets -> not_configured OR configured_not_tested, NEVER deliver as part of polling. Aggregate degraded when any unavailable or degraded component or backlog, then unknown if any unknown, then maintenance if blocked, else healthy. `internal/health/service.go -> Collect`
- Serialize per workspace. Ignore equal/older observations. In one transaction store latest observation AND sample, then `for each code: failures = bad ? previous+1 : 0. IF failures >= 3 THEN upsert one open incident per workspace and code, increment occurrences on repeat. ELSE IF !bad THEN recover any open incident and stamp recovered_at`. `internal/health/service.go -> record`
- Health panel skips demo, hidden tabs and overlapping polls. Poll every 30 s, support refresh, JSON download, component, build, queue, history and incident review, acknowledge then reload. Failed polling presents Unknown. `web/src/views/settings/tab-health.tsx -> SystemHealthSettings`

### Maintenance controls and write admission

- Authenticated GET -> 200 Snapshot with both scopes. POST enter or exit -> 200 State. Require active non-sample workspace super_admin with active account. Server changes additionally require server super-admin. Check authority again in transaction. 401 UNAUTHORIZED "Authentication required" or 403 FORBIDDEN "maintenance requires Super Admin authority". `internal/platform/http/maintenance_handler.go -> Handle` `internal/maintenance/service.go -> authorize` `internal/maintenance/service.go -> Get` `internal/maintenance/service.go -> Enter` `internal/maintenance/service.go -> Exit` `internal/platform/http/maintenance_handler.go -> maintenanceError`
- `{scope:"workspace"|"server",expected_revision:int64=0,public_message?:string,starts_at?:timestamp,acknowledge_write_pause?:boolean=false}`. Enter requires true acknowledgement. Trim message, default "Scheduled maintenance. Please try again later.", reject >240 bytes OR angle brackets OR control characters. Start missing or past -> UTC now, reject >30 days ahead. Invalid JSON, scope, action, acknowledgement, message or date -> 400 INVALID_INPUT "Review the scope, public message, schedule, revision and acknowledgement". `internal/platform/http/maintenance_handler.go -> Handle` `internal/maintenance/service.go -> scopeID` `internal/maintenance/service.go -> Enter` `internal/platform/http/maintenance_handler.go -> maintenanceError`
- Enter IF absent AND expected revision 0 OR off AND matching revision -> scheduled for future start ELSE draining for immediate start. Insert revision 1 or increment existing. Audit maintenance_requested in same commit. Immediate drain attempted after commit. Every second move due schedules to draining, retry up to 100 draining scopes oldest updated first. Exclusive admission succeeds -> active and stamp active_at. Increment revision at each transition. `internal/maintenance/service.go -> Enter` `internal/maintenance/service.go -> Run` `internal/maintenance/service.go -> drain`
- Exit ONLY IF exclusive access AND current schema AND optional readiness probe succeeds AND matching revision AND state != off -> off, increment revision and audit maintenance_exited atomically. No automatic expiration. Revision/state conflict -> 409 MAINTENANCE_CONFLICT "Maintenance changed. Refresh before trying again". Exclusive lock busy -> 409 MAINTENANCE_DRAINING "waiting for admitted operations to finish". Failed readiness -> 503 DEPENDENCIES_NOT_READY "Database, schema or attachment storage is not ready; maintenance remains enabled". `internal/maintenance/service.go -> Exit` `internal/maintenance/service.go -> ready` `internal/maintenance/service.go -> exclusive` `internal/platform/http/maintenance_handler.go -> maintenanceError`
- Public GET optional `slug:string` -> 200 PublicStatus. Resolve active published slug, verified public action, clarification or invitation token, or authenticated workspace when available. Unknown scope -> server only. IF status != off AND starts_at <= now THEN blocked with message, server takes priority over workspace. ELSE `{status:"off",blocked:false}`. Maintenance replies no-store. `internal/platform/http/maintenance_handler.go -> scope` `internal/platform/http/maintenance_handler.go -> Public` `internal/maintenance/service.go -> Public` `internal/platform/http/maintenance_handler.go -> Handle`
- [INTENTIONAL_RULE] Gate writes except GET, HEAD, OPTIONS and read-only response queries. Treat `/s/` and `/r/` as writes. Exempt local-control stop, maintenance, public maintenance, database backup subpaths, auth login, logout, change-password, revoke-sessions, bootstrap, readiness suffix and system-health subpaths. `internal/platform/http/maintenance_handler.go -> Middleware` `internal/platform/http/maintenance_handler.go -> maintenanceExempt`
- Reuse nested same-workspace admission. Within 2 s acquire shared server then shared workspace if present, check public status and hold until work finishes. Reject blocked writes -> 503 MAINTENANCE_ACTIVE "maintenance is in progress; keep your input and try again later". Unclassified failures -> 503 MAINTENANCE_UNAVAILABLE "Maintenance status is unavailable. Keep your input and try again later". All maintenance error 503s -> Retry-After 30. `internal/maintenance/service.go -> EnterWrite` `internal/platform/http/maintenance_handler.go -> Middleware` `internal/platform/http/maintenance_handler.go -> maintenanceError`
- Draining waits for admitted writes. Server exclusive locks server. Workspace exclusive locks shared server then exclusive workspace. Import requires equivalent transactional locks AND due active server or applicable workspace maintenance. Set transaction-local restore scope ONLY on success. `internal/maintenance/service.go -> exclusive` `internal/maintenance/service.go -> Import`
- Maintenance panel polls every 5 s while visible outside demo, resets selection when actor changes. Select workspace or authorized server, edit public message, optional local date -> ISO, acknowledge pause, enter, wait for Active. Exit after readiness. Preserve input on blocked editor writes. `web/src/views/settings/tab-maintenance.tsx -> MaintenanceSettings` `web/tests/backend/maintenance.spec.ts -> maintenance`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /livez` | route policy | — | 200 | `internal/platform/http/server.go -> GET /livez` `internal/platform/http/server.go -> handleLivez` |
| [REDESIGN_CANDIDATE] `GET /readyz` | route policy | — | 503 {status}, 503 {status, checks}, 200 | `internal/platform/http/server.go -> GET /readyz` `internal/platform/http/server.go -> handleReadyz` |
| [REDESIGN_CANDIDATE] `GET /healthz` | route policy | — | 503 {status}, 503 {status, checks}, 200 | `internal/platform/http/server.go -> GET /healthz` `internal/platform/http/server.go -> handleReadyz` |
| [REDESIGN_CANDIDATE] `GET /api/v1/health` | route policy | — | — | `internal/platform/http/server.go -> GET /api/v1/health` `internal/platform/http/server.go -> handleHealth` |
| [REDESIGN_CANDIDATE] `GET /metrics` | route policy | Header Authorization | — | `internal/platform/http/server.go -> GET /metrics` `internal/platform/http/server.go -> handleMetrics` |
| [REDESIGN_CANDIDATE] `GET /api/v1/system-health` | session + PermSettings | — | 200 HealthSnapshot | `internal/platform/http/server.go -> GET /api/v1/system-health` `internal/platform/http/system_health_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `POST /api/v1/system-health/incidents/{id}/acknowledge` | session + PermSettings | — | 200 {acknowledged} | `internal/platform/http/server.go -> POST /api/v1/system-health/incidents/{id}/acknowledge` `internal/platform/http/system_health_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `GET /api/v1/maintenance` | session | — | 200 Snapshot | `internal/platform/http/server.go -> GET /api/v1/maintenance` `internal/platform/http/maintenance_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `POST /api/v1/maintenance/{action}` | session | action=enter OR exit, {scope:string, expected_revision:int64, public_message:string, starts_at:timestamp, acknowledge_write_pause:boolean} | 200 State | `internal/platform/http/server.go -> POST /api/v1/maintenance/{action}` `internal/platform/http/maintenance_handler.go -> Handle` |
| [LOCK] `GET /api/v1/public/maintenance` | route policy | — | 200 status | `internal/platform/http/server.go -> GET /api/v1/public/maintenance` `internal/platform/http/maintenance_handler.go -> Public` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| SystemHealthHandler.Handle (GET and POST) | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_INPUT` — Invalid incident identifier (POST only) | `internal/platform/http/system_health_handler.go -> Handle` |
| MaintenanceHandler.Handle (GET and POST) | 401 `UNAUTHORIZED` — Authentication required | `internal/platform/http/maintenance_handler.go -> Handle` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Component` `{id:string, status:string, message:string}` `internal/health/service.go -> Component`
- `Queue` `{pending:int, failed:int, oldest_seconds:float64}` `internal/health/service.go -> Queue`
- `Observation` `{status:string, observed_at:timestamp, components:Component[], queues:map[string]Queue, queue_warning_seconds:float64}` `internal/health/service.go -> Observation`
- `Incident` `{id:UUID, code:string, status:string, opened_at:timestamp, updated_at:timestamp, recovered_at?:timestamp or null, acknowledged_at?:timestamp or null, occurrences:int}` `internal/health/service.go -> Incident`
- `Sample` `{at:timestamp, status:string}` `internal/health/service.go -> Sample`
- `Snapshot` `{workspace:State, server:State, server_allowed:boolean}` `internal/maintenance/service.go -> Snapshot`
- `InstanceStats` `{uptime_seconds:float64, heap_bytes:uint64, goroutines:int, pool_in_use:int32, pool_max:int32, disk?:DiskStats or null}` `internal/health/service.go -> InstanceStats`
- `DiskStats` `{free_bytes:uint64, total_bytes:uint64}` `internal/health/service.go -> DiskStats`
- `State` `{scope:string, status:string, revision:int64, message:string, starts_at:timestamp, updated_at:timestamp, active_at?:timestamp or null}` `internal/maintenance/service.go -> State`
- `PublicStatus` `{blocked:boolean, message?:string, status:string}` `internal/maintenance/service.go -> PublicStatus`

## Acceptance scenarios

- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-001](../fixtures/operations-health-maintenance.json) · Blocked server fails readiness · `internal/platform/http/server.go -> handleReadyz`
  - Given `{"serverBlocked":true}`
  - When `{"method":"GET"}`
  - Then `503` · result `{"status":"maintenance_or_unavailable","retryAfter":30}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-002](../fixtures/operations-health-maintenance.json) · Threshold equality passes · `internal/health/service.go -> Collect`
  - Given `{"requestsDelta":20,"serverErrorsDelta":1}`
  - When `{"durationDeltaSeconds":40}`
  - Then `healthy` · result `{"apiTraffic":"healthy"}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-003](../fixtures/operations-health-maintenance.json) · Third failure opens incident · `internal/health/service.go -> record`
  - Given `{"consecutiveFailures":2}`
  - When `{"bad":true}`
  - Then `open` · result `{"consecutiveFailures":3,"open":1}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-004](../fixtures/operations-health-maintenance.json) · One clean observation recovers incident · `internal/health/service.go -> record`
  - Given `{"open":1,"consecutiveFailures":3}`
  - When `{"bad":false}`
  - Then `recovered` · result `{"open":0,"consecutiveFailures":0}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-005](../fixtures/operations-health-maintenance.json) · Malformed incident identifier · `internal/platform/http/system_health_handler.go -> Handle`
  - Given `{"permitted":true}`
  - When `{"id":"invalid"}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-006](../fixtures/operations-health-maintenance.json) · Different workspace incident · `internal/platform/http/system_health_handler.go -> systemHealthError`
  - Given `{"permitted":true,"foreign":true}`
  - When `{"action":"acknowledge"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-007](../fixtures/operations-health-maintenance.json) · Pause must be acknowledged · `internal/platform/http/maintenance_handler.go -> Handle`
  - Given `{"workspaceSuper":true}`
  - When `{"action":"enter","scope":"workspace","expected_revision":0,"acknowledge_write_pause":false}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-008](../fixtures/operations-health-maintenance.json) · Schedule with valid revision · `internal/maintenance/service.go -> Enter`
  - Given `{"workspaceSuper":true,"status":"off","revision":2}`
  - When `{"scope":"workspace","expected_revision":2,"startsInDays":1,"acknowledge_write_pause":true}`
  - Then `200` · result `{"status":"scheduled","revision":3}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-009](../fixtures/operations-health-maintenance.json) · Optimistic mismatch · `internal/platform/http/maintenance_handler.go -> maintenanceError`
  - Given `{"status":"active","revision":4,"ready":true,"authorized":true}`
  - When `{"action":"exit","expected_revision":3}`
  - Then `409` · result `{"code":"MAINTENANCE_CONFLICT"}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-010](../fixtures/operations-health-maintenance.json) · Readiness failure holds pause · `internal/platform/http/maintenance_handler.go -> maintenanceError`
  - Given `{"authorized":true,"status":"active","ready":false}`
  - When `{"action":"exit"}`
  - Then `503` · result `{"code":"DEPENDENCIES_NOT_READY","retryAfter":30}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-011](../fixtures/operations-health-maintenance.json) · Due server takes precedence · `internal/maintenance/service.go -> Public`
  - Given `{"workspace":"active","server":"draining","due":true}`
  - When `{"slug":"example"}`
  - Then `200` · result `{"status":"draining","blocked":true}` · effects `[]`
- [LOCK] [OPERATIONS-HEALTH-MAINTENANCE-012](../fixtures/operations-health-maintenance.json) · Missing authenticated principal at GET /api/v1/system-health · `internal/platform/http/system_health_handler.go -> Handle`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/system-health"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 110-113, 128-189, 3777-3831 | API schema · `/api/v1/system-health`, `/api/v1/system-health/incidents/{id}/acknowledge`, `/api/v1/maintenance` |
| `internal/health/disk_linux.go` | Primary 1-25 | Domain rules · `DiskCapacity` |
| `internal/health/disk_other.go` | Primary 1-9 | Domain rules · `DiskCapacity` |
| `internal/health/disk_windows.go` | Primary 1-15 | Domain rules · `DiskCapacity` |
| `internal/health/probe.go` | Primary 1-42 | Domain rules · `StorageProbe` |
| `internal/health/service.go` | Primary 1-536 | Domain rules · `Actor`, `Component`, `Queue` |
| `internal/health/service_test.go` | Primary 1-116 | Go checks · `TestPostgresHealthIncidentsDeduplicateSurviveRestartAndRecover`, `TestPostgresHealthScopeMachineDetailsAndStaleData` |
| `internal/health/transition_test.go` | Primary 1-61 | Go checks · `TestPostgresHealthIgnoresOutOfOrderObservations`, `TestPostgresHealthCapacityAndCleanupFailuresRecover` |
| `internal/maintenance/service.go` | Primary 1-419 | Domain rules · `Actor`, `State`, `Snapshot` |
| `internal/maintenance/service_test.go` | Primary 1-180 | Go checks · `TestPostgresMaintenanceDrainsAcrossReplicasAndRetainsAcknowledgedWrites`, `TestPostgresMaintenanceFencesOldSnapshotAndRequiresExclusiveRestoreAuthority`, `TestPostgresMaintenanceWorkspaceIsolationServerAuthorityAndReadiness` |
| `internal/platform/http/maintenance_handler.go` | Primary 1-201 | HTTP handling · `MaintenanceHandler`, `NewMaintenanceHandler`, `MaintenanceHandler.scope` |
| `internal/platform/http/server.go` | Primary 148-154, 164-167, 196-200, 578-693, 735-755 | HTTP handling · `GET /livez`, `GET /readyz`, `GET /healthz` |
| `internal/platform/http/system_health_handler.go` | Primary 1-69 | HTTP handling · `SystemHealthHandler`, `SystemHealthHandler.SetMetrics`, `NewSystemHealthHandler` |
| `migrations/000001_initial_schema.up.sql` | Primary 489-540, 577-593, 883-894 | Schema change · `health_incidents`, `health_observations`, `health_rules` |
| `web/src/lib/go-api.ts` | Primary 1895-1900 | Client API · `MaintenanceState`, `MaintenanceSnapshot`, `getMaintenance` |
| `web/src/lib/ops-api.ts` | Primary 83-97 | Client API · `SystemHealthSnapshot`, `getSystemHealth`, `acknowledgeHealthIncident` |
| `web/src/views/settings/tab-health.tsx` | Primary 1-28 | Screen · `SystemHealthSettings`, `statusLabel`, `componentLabels` |
| `web/src/views/settings/tab-maintenance.tsx` | Primary 1-21 | Screen · `MaintenanceSettings`, `perform` |
| `web/tests/backend/maintenance.spec.ts` | Primary 1-19 | Browser scenarios · maintenance spec |
| `web/tests/backend/studio-contract.spec.ts` | Primary 1-17 | Browser scenarios · `live Go health and readiness are available through the application proxy`, `patternedPage` |
| `web/tests/backend/system-health.spec.ts` | Primary 1-15 | Browser scenarios · `schemaVersion`, `result`, `smtp` |

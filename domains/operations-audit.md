# Workspace audit trail

Operations & governance · stage 9 · 15 files · 1425 LOC (1154 primary) · 1 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-settings](workspace-settings.md)

## Behavior and critical flows [LOCK]


### Event creation and privacy

- Administrative action -> recorder accepts Event. IF id absent or zero -> UUID. IF created_at zero -> UTC now. Keep supplied workspace, optional user, action, target_type and target_id. Metadata defaults to {}. Emit structured `audit_event` with workspace_id, action, target_type, target_id before storage. `internal/audit/audit.go -> Event` `internal/audit/audit.go -> record`
- `sanitize(map) -> for each key IF case-insensitive substring matches pass|pwd|token|secret|nik|ktp|credential|pin|auth|cvv|card|api_key|apikey|private_key THEN replace whole value with "[REDACTED]" ELSE recurse into JSON objects and arrays ELSE preserve scalar`. Build fresh containers. NEVER search scalar text for matches. `internal/audit/audit.go -> sensitiveKeyPattern` `internal/audit/audit.go -> RedactMetadata` `internal/audit/audit.go -> redactSlice`
- Serialize sanitized metadata -> insert one audit_events row. IF serialization fails -> persist {}. IF transaction supplied -> commit or roll back with caller. ELSE write directly. Propagate insert failure as `failed to record audit event: %w`. Without transaction AND pool prepend sanitized event to memory and keep newest 500 globally. `internal/audit/audit.go -> RecordTx` `internal/audit/audit.go -> record`

### Workspace history and export

- Settings operator -> session AND PermSettings required. Missing identity -> 401. Missing permission -> 403. Workspace comes ONLY from authentication. Optional base-10 integer queries `limit` in 1..200 else 50 and `offset` >= 0 else 0. No body. `internal/platform/http/server.go -> GET` `internal/platform/http/workspace_handler.go -> HandleListAudit`
- Filter by workspace -> newest created_at first -> offset -> limit. Resolve current actor name and email by optional user join. Invalid stored metadata OR read failure -> 500. Return 200 `{events:Event[]|null,audit:Event[]|null}` with identical aliases. Missing recorder -> both []. Memory uses insertion order, then filters before pagination. `internal/audit/audit.go -> ListEvents` `internal/platform/http/workspace_handler.go -> HandleListAudit`
- Settings -> Audit log describes latest 100 loaded entries. Map `{id,at:created_at,user:actor_name || actor_email || user_id || 'System',action,target:target_type + (target_id ? ':' + target_id : '')}` (all strings). Local additions prepend and cap at 250. `web/src/lib/go-api.ts -> mapBackendAuditEvent` `web/src/lib/types.ts -> AuditEvent` `web/src/lib/store.ts -> addAudit` `web/src/views/settings/tab-audit.tsx -> AuditLog`
- Trim and lowercase search -> substring of raw action OR target OR user AND optional exact action from sorted distinct actions. Filter change or Reset -> show first 20. Load more -> +20. Show match count and distinct empty/no-match states. Resolve project UUID to name for display where known. Unknown action -> convert separators to spaces and capitalize words. `web/src/views/settings/tab-audit.tsx -> AuditLog` `web/src/views/settings/tab-audit.tsx -> auditActionLabel`
- [INTENTIONAL_RULE] CSV export includes ALL loaded entries with raw ID, Action, Target, User, Timestamp in that order. Filename `tautan-audit-log-YYYY-MM-DD.csv` uses UTC date. Disable when loaded list empty. `web/src/views/settings/tab-audit.tsx -> AuditLog`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/audit` | session + PermSettings | ?limit, ?offset | 200 {events, audit} | `internal/platform/http/server.go -> GET /api/v1/workspace/audit` `internal/platform/http/workspace_handler.go -> HandleListAudit` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListAudit | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions to view audit log<br>500 `INTERNAL_ERROR` — Failed to retrieve audit trail | `internal/platform/http/workspace_handler.go -> HandleListAudit` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Event` `{actor_name?:string, actor_email?:string, id:UUID, workspace_id:UUID, user_id?:UUID or null, action:string, target_type:string, target_id:string, metadata:map[string]any, created_at:timestamp}` `internal/audit/audit.go -> Event`

## Owner decisions

- [LEGACY_QUIRK] Empty PostgreSQL results can serialize as null while memory and missing recorder use []. Decide whether to normalize both aliases. `internal/audit/audit.go -> ListEvents` `internal/platform/http/workspace_handler.go -> HandleListAudit`

## Acceptance scenarios

- [LOCK] [OPERATIONS-AUDIT-001](../fixtures/operations-audit.json) · Nested value is masked and ordinary text survives · `internal/audit/audit.go -> RedactMetadata`
  - Given `{}`
  - When `{"metadata":{"list":[{"ApiKey":"demo","tag":"Blue"}]}}`
  - Then `sanitize` · result `{"metadata":{"list":[{"ApiKey":"[REDACTED]","tag":"Blue"}]}}` · effects `[]`
- [LOCK] [OPERATIONS-AUDIT-002](../fixtures/operations-audit.json) · Substring takes precedence over value type · `internal/audit/audit.go -> RedactMetadata`
  - Given `{}`
  - When `{"metadata":{"shipping":["item"]}}`
  - Then `sanitize` · result `{"metadata":{"shipping":"[REDACTED]"}}` · effects `[]`
- [LOCK] [OPERATIONS-AUDIT-003](../fixtures/operations-audit.json) · Missing session · `internal/platform/http/workspace_handler.go -> HandleListAudit`
  - Given `{"session":false}`
  - When `{}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [OPERATIONS-AUDIT-004](../fixtures/operations-audit.json) · Settings access denied · `internal/platform/http/workspace_handler.go -> HandleListAudit`
  - Given `{"session":true,"settings":false}`
  - When `{}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [OPERATIONS-AUDIT-005](../fixtures/operations-audit.json) · Malformed paging reverts to defaults · `internal/platform/http/workspace_handler.go -> HandleListAudit`
  - Given `{"settings":true,"recorder":false}`
  - When `{"limit":201,"offset":-1}`
  - Then `200` · result `{"events":[],"audit":[]}` · effects `[]`
- [LOCK] [OPERATIONS-AUDIT-006](../fixtures/operations-audit.json) · Workspace is filtered before offset · `internal/audit/audit.go -> ListEvents`
  - Given `{"workspace":"W","order":["W:a","X:b","W:c"]}`
  - When `{"limit":1,"offset":1}`
  - Then `list` · result `{"ids":["c"]}` · effects `[]`
- [LOCK] [OPERATIONS-AUDIT-007](../fixtures/operations-audit.json) · Failed metadata decode · `internal/platform/http/workspace_handler.go -> HandleListAudit`
  - Given `{"settings":true,"malformedStoredMetadata":true}`
  - When `{}`
  - Then `500` · result `{"code":"INTERNAL_ERROR"}` · effects `[]`
- [LOCK] [OPERATIONS-AUDIT-008](../fixtures/operations-audit.json) · Export ignores visible page and filter · `web/src/views/settings/tab-audit.tsx -> AuditLog`
  - Given `{"loaded":35,"filtered":3}`
  - When `{"action":"export"}`
  - Then `download` · result `{"dataRows":35}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 854-887 | API schema · `/api/v1/workspace/audit` |
| `internal/audit/audit.go` | Primary 1-217 | Domain rules · `RedactMetadata`, `redactSlice`, `Event` |
| `internal/audit/audit_test.go` | Primary 1-127 | Go checks · `TestRedactMetadata`, `TestRecorderMemoryRedaction` |
| `internal/platform/db/audit_remediation_integration_test.go` | Primary 1-515 | Go checks · `TestAuditAtomicOutboxAndAttachmentRollback`, `TestAuditStrictRowsNumericSnapshotAndLimits`, `TestAuditAnonymizationPreservesConcurrentTimeline` |
| `internal/platform/http/server.go` | Primary 272-273 | HTTP handling · `GET /api/v1/workspace/audit` |
| `internal/platform/http/workspace_handler.go` | Primary 773-816 | HTTP handling · `WorkspaceHandler.HandleListAudit` |
| `migrations/000001_initial_schema.up.sql` | Primary 297-312 | Schema change · `audit_events` |
| `migrations/000021_audit_integrity.up.sql` | Primary 1-6 | Schema change · `google_oauth_states`, `idx_submissions_receipt`, `idx_submissions_receipt_folded` |
| `web/src/lib/go-api.ts` | Primary 448-477, 502-512 | Client API · `BackendAuditEvent`, `roleMap`, `reverseRoleMap` |
| `web/src/lib/store.ts` | Primary 232 | Client rules · store |
| `web/src/lib/types.ts` | Primary 287 | Data types · `AuditEvent` |
| `web/src/views/settings/tab-audit.tsx` | Primary 1-138 | Screen · `auditActionLabel`, `AuditLog`, `auditActionLabels` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 289-300 | Browser scenarios · `#035 experimental labels and the audit controls are visible` |
| `internal/workspace/audit_security_test.go` | Context (workspace-permissions) 1-146 | Go checks · `TestAuditInvitationExistingAccountRequiresFreshAuthentication`, `TestAuditConcurrentLastAdminDemotionsKeepOne`, `TestAuditConcurrentInitialBootstrapHasOneWinner` |
| `internal/workspace/policy.go` | Context (workspace-permissions) 1-125 | Domain rules · `PolicyEngine`, `NewPolicyEngine`, `PolicyEngine.PermissionsForRole` |

# Shared reports, individual access and public downloads

Analytics & reports · stage 7 · 21 files · 2881 LOC (2421 primary) · 6 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-query](response-query.md)

## Behavior and critical flows [LOCK]

- [LOCK] Editor -> enable report, choose protected or public, single-identity mode, schedule, visible questions and export permission -> update Page settings. Public reader opens slug -> load published metadata -> unlock if needed -> display projected report -> optional download. Use current published settings and fields, current draft workflow labels/categories. Cache-Control private, no-store including errors on all six interfaces. `web/src/components/shared-report-settings.tsx -> SharedReportEditor` `web/src/views/analytics.tsx -> SharedReportPortal` `internal/report/service.go -> GetPublicReportWithGrant` `internal/platform/http/report_handler.go -> HandlePublicReport` `internal/platform/http/report_handler.go -> HandlePublicReportMeta` `internal/platform/http/report_handler.go -> HandleUnlockReport` `internal/platform/http/report_handler.go -> HandlePublicReportExport` `internal/platform/http/report_handler.go -> HandleCreateReportGrant` `internal/platform/http/report_handler.go -> HandleRevokeReportGrant`

### Public access

- All public handlers require nonempty slug. Metadata GET returns SharedReportMetaDTO IF published and enabled, including schedule and field IDs, with no password, records or metrics. Data GET accepts password and grant strings in query (grant fallback X-Report-Grant). Unlock POST body `{password:string,grant?:string,identity?:string}`. GET and unlock return SharedReportDTO, EXCEPT newly issued identity grant -> `{grant:string,report:SharedReportDTO}`. `internal/platform/http/report_handler.go -> HandlePublicReport` `internal/platform/http/report_handler.go -> HandleUnlockReport` `internal/report/service.go -> GetPublicReportMeta`
- Rate-limit every unlock and password-bearing GET/export at 10 attempts per client IP per minute. Limiter absent or failed -> 503 SERVICE_UNAVAILABLE, denied -> 429 RATE_LIMITED. `internal/platform/http/report_handler.go -> allowPasswordAttempt` `internal/platform/http/report_handler.go -> HandlePublicReport` `internal/platform/http/report_handler.go -> HandleUnlockReport` `internal/platform/http/report_handler.go -> HandlePublicReportExport`
- [LOCK] Published and enabled ELSE 404 REPORT_DISABLED. Data, unlock and export reject now < start OR now > end for valid RFC3339 bounds (403 SCHEDULE_RESTRICTED). IF protected THEN blank input or absent stored verifier -> 401 PASSWORD_REQUIRED, mismatch -> 401 INVALID_PASSWORD. IF idScoped THEN also require grant (403 GRANT_REQUIRED). Hash token -> require stored, unrevoked, now strictly before expiry, same workspace/project/Page AND matching submission. Else 403 GRANT_INVALID. `internal/report/service.go -> GetPublicReportWithGrant` `internal/platform/http/report_handler.go -> HandlePublicReport`
- Unlock with nonblank identity AND blank grant -> verify password, require protected AND idScoped, normalize trim + lowercase. For each submission use first nonblank lookup or field whose normalized label contains employee id or student id. Exactly one matching submission -> issue 15-minute grant and evaluate report. Empty normalized value, none or duplicate -> 401 INVALID_REPORT_IDENTITY. `internal/platform/http/report_handler.go -> HandleUnlockReport` `internal/report/service.go -> IssuePublicReportGrant` `internal/report/service.go -> reportIdentityValue` `internal/report/service.go -> normalizeReportIdentity`

### Staff-issued grants

- Require session AND PermResponses AND workspace asset AND project access. Reject missing asset 404 NOT_FOUND or forbidden project 403 FORBIDDEN. POST body `{submissionId:UUID,expiresInMinutes?:int}` requires nonzero submission UUID. Require published enabled ID-scoped report, matching asset/project/submission. TTL <=0 -> 15 minutes, cap 24 hours. Generate 32 random bytes -> unpadded URL-safe base64 -> persist SHA256 hex hash only. 201 `{token:string,grant:ReportGrant}` with hash removed. DELETE by asset + grant UUID revokes within workspace -> 204, invalid ID -> 400 INVALID_ID, missing -> 404 NOT_FOUND. `internal/platform/http/server.go -> PermResponses` `internal/platform/http/report_handler.go -> authorizeAsset` `internal/platform/http/report_handler.go -> respondReportAssetError` `internal/platform/http/report_handler.go -> HandleCreateReportGrant` `internal/report/service.go -> IssueReportGrant` `internal/platform/http/report_handler.go -> HandleRevokeReportGrant` `internal/report/store.go -> RevokeReportGrant`

### Projection

- Resolve one granted submission OR all scoped submissions -> remove historical sensitive and PIN answers per submission version. Current visibleFields when nonempty else all except heading, markdown, break, sensitive and PIN. Always delete current sensitive/PIN IDs. Skip rejected status, every rejected category, and unknown statuses IF approval enabled. Output only first 8 UUID characters, receipt, timestamp, allowed non-null answers. Clear password. NEVER expose private notes. `internal/report/service.go -> GetPublicReportWithGrant` `internal/report/historical_projection.go -> redactHistoricalAnswers` `internal/report/projection.go -> ProjectSharedReport`
- Total = surviving record count. For each allowed ID increment totalAnswers per non-null value. Choice/dropdown count each value, checkbox count each selection. For rating/number use only finite parsed numbers -> ratingAverage = round(10*sum/n)/10 IF n>0. `internal/report/projection.go -> ProjectSharedReport`

### Download

- POST `{password?:string, grant?:string, format:string, dateFrom?:string,dateTo?:string}`. Grant header fallback. Date bounds RFC3339 ELSE 400 INVALID_DATE. UI month selects UTC start through final day 23:59:59.999 UTC. Repeat data access checks -> require allowExport ELSE 403 EXPORT_DISABLED -> accept only csv/xlsx/pdf ELSE 400 UNSUPPORTED_FORMAT. Use projected records, filter dates and order columns by visibleFields OR sorted metric keys. Filename lowercase slug + -shared-report.ext, attachment with length and nosniff. CSV Receipt Number, Submission Date RFC3339, Status then sanitized labels and values. `internal/platform/http/report_handler.go -> HandlePublicReportExport` `internal/report/service.go -> ExportPublicReport` `internal/report/service.go -> publicReportFields` `internal/report/service.go -> renderPublicCSV` `web/src/views/analytics.tsx -> SharedReportPortal`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /api/v1/public/reports/{slug}` | route policy | ?password, ?grant, Header X-Report-Grant | — | `internal/platform/http/server.go -> GET /api/v1/public/reports/{slug}` `internal/platform/http/report_handler.go -> HandlePublicReport` |
| [LOCK] `GET /api/v1/public/reports/{slug}/meta` | route policy | — | — | `internal/platform/http/server.go -> GET /api/v1/public/reports/{slug}/meta` `internal/platform/http/report_handler.go -> HandlePublicReportMeta` |
| [LOCK] `POST /api/v1/public/reports/{slug}/unlock` | route policy | {password:string, grant?:string, identity?:string} | — | `internal/platform/http/server.go -> POST /api/v1/public/reports/{slug}/unlock` `internal/platform/http/report_handler.go -> HandleUnlockReport` |
| [LOCK] `POST /api/v1/public/reports/{slug}/export` | route policy | {password?:string, grant?:string, format:string, dateFrom?:string, dateTo?:string}, Header X-Report-Grant | 200 | `internal/platform/http/server.go -> POST /api/v1/public/reports/{slug}/export` `internal/platform/http/report_handler.go -> HandlePublicReportExport` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/reports/grants` | session + PermResponses | — | — | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/reports/grants` `internal/platform/http/report_handler.go -> HandleCreateReportGrant` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/assets/{id}/reports/grants/{grant_id}` | session + PermResponses | — | 204 | `internal/platform/http/server.go -> DELETE /api/v1/assets/{id}/reports/grants/{grant_id}` `internal/platform/http/report_handler.go -> HandleRevokeReportGrant` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePublicReport | 400 `INVALID_SLUG` — Report slug is required<br>404 `NOT_FOUND` — Asset not found<br>404 `REPORT_DISABLED` — Shared report is not enabled for this asset<br>403 `SCHEDULE_RESTRICTED` — This report is currently not accessible according to its schedule<br>401 `PASSWORD_REQUIRED` — This report is password protected<br>401 `INVALID_PASSWORD` — Incorrect password<br>403 `GRANT_REQUIRED` — This report requires an authorized record grant<br>403 `GRANT_INVALID` — grant invalid<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandlePublicReport` |
| HandlePublicReportMeta | 400 `INVALID_SLUG` — Report slug is required<br>404 `REPORT_DISABLED` — Shared report is not available<br>500 `INTERNAL_ERROR` — Failed to retrieve report metadata | `internal/platform/http/report_handler.go -> HandlePublicReportMeta` |
| HandleUnlockReport | 400 `INVALID_SLUG` — Report slug is required<br>400 `INVALID_BODY` — Invalid JSON payload<br>404 `REPORT_DISABLED` — Shared report is not enabled for this asset<br>403 `SCHEDULE_RESTRICTED` — This report is currently not accessible according to its schedule<br>401 `PASSWORD_REQUIRED` — Password is required to unlock this report<br>401 `INVALID_PASSWORD` — Incorrect password<br>401 `INVALID_REPORT_IDENTITY` — The supplied report identity could not be verified<br>500 `INTERNAL_ERROR` — Failed to verify report identity<br>404 `NOT_FOUND` — Asset not found<br>403 `GRANT_REQUIRED` — This report requires an authorized record grant<br>403 `GRANT_INVALID` — grant invalid<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandleUnlockReport` |
| HandlePublicReportExport | 400 `INVALID_SLUG` — Report slug is required<br>400 `INVALID_BODY` — Invalid JSON payload<br>400 `INVALID_DATE` — invalid date<br>404 `REPORT_DISABLED` — Shared report is not available<br>403 `SCHEDULE_RESTRICTED` — This report is currently not accessible according to its schedule<br>401 `PASSWORD_REQUIRED` — Password is required to export this report<br>401 `INVALID_PASSWORD` — Incorrect password<br>403 `GRANT_REQUIRED` — This report requires an authorized record grant<br>403 `GRANT_INVALID` — grant invalid<br>403 `EXPORT_DISABLED` — Export is disabled for this published report<br>400 `UNSUPPORTED_FORMAT` — unsupported format<br>500 `INTERNAL_ERROR` — Failed to render public report export | `internal/platform/http/report_handler.go -> HandlePublicReportExport` |
| HandleCreateReportGrant | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_BODY` — submissionId is required<br>409 `REPORT_NOT_PUBLISHED` — The asset must have a published ID-scoped report<br>403 `GRANT_INVALID` — The submission is not eligible for this report<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandleCreateReportGrant` |
| HandleRevokeReportGrant | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_ID` — Invalid grant UUID<br>404 `NOT_FOUND` — Report grant not found<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandleRevokeReportGrant` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `SharedReportSettings` `{enabled:boolean, idScoped:boolean, protected:boolean, password?:string, passwordSet:boolean, startAt?:string, endAt?:string, visibleFields?:string[], allowExport:boolean}` `internal/asset/model.go -> SharedReportSettings`
- `FieldMetric` `{fieldId:string, label:string, type:string, totalAnswers:int, optionCounts?:map[string]int, ratingAverage?:float64}` `internal/report/model.go -> FieldMetric`
- `ProjectedRecord` `{id:string, receipt:string, submittedAt:timestamp, answers:map[string]any}` `internal/report/model.go -> ProjectedRecord`
- `SharedReportDTO` `{assetId:UUID, title:string, description:string, slug:string, totalSubmissions:int, metrics:map[string]FieldMetric, records?:ProjectedRecord[], settings:SharedReportSettings}` `internal/report/model.go -> SharedReportDTO`
- `SharedReportMetaSettings` `{enabled:boolean, idScoped:boolean, protected:boolean, startAt?:string, endAt?:string, visibleFields?:string[], allowExport:boolean}` `internal/report/model.go -> SharedReportMetaSettings`
- `SharedReportMetaDTO` `{assetId:UUID, title:string, description:string, slug:string, settings:SharedReportMetaSettings}` `internal/report/model.go -> SharedReportMetaDTO`
- `ReportGrant` `{id:UUID, workspaceId:UUID, projectId:UUID, assetId:UUID, submissionId:UUID, expiresAt:timestamp, revokedAt?:timestamp or null, createdAt:timestamp}` `internal/report/model.go -> ReportGrant`

## Owner decisions

- [LEGACY_QUIRK] Public exports reconstruct every projected submission with approved status. Decide whether a synthetic approval should appear in downloads. `internal/report/service.go -> publicReportSubmissions`
- [LEGACY_QUIRK] Unsupported-format text advertises ZIP although the public service rejects it. `internal/platform/http/report_handler.go -> HandlePublicReportExport` `internal/report/service.go -> ExportPublicReport`
- [LEGACY_QUIRK] An invalid schedule timestamp silently disables that boundary at read time. `internal/report/service.go -> GetPublicReportWithGrant`
- [REDESIGN_CANDIDATE] GET accepts password and grant as URL parameters. Review transport exposure before retaining that interface. `internal/platform/http/report_handler.go -> HandlePublicReport`

## Acceptance scenarios

- [LOCK] [REPORTS-SHARING-001](../fixtures/reports-sharing.json) · Missing URL component · `internal/platform/http/report_handler.go -> HandlePublicReport`
  - Given `{}`
  - When `{"slug":""}`
  - Then `400` · result `{"code":"INVALID_SLUG"}` · effects `[]`
- [LOCK] [REPORTS-SHARING-002](../fixtures/reports-sharing.json) · Expired grant · `internal/report/service.go -> GetPublicReportWithGrant`
  - Given `{"idScoped":true,"now":"2026-01-01T10:00:00Z"}`
  - When `{"expiresAt":"2026-01-01T10:00:00Z"}`
  - Then `403` · result `{"code":"GRANT_INVALID"}` · effects `[]`
- [LOCK] [REPORTS-SHARING-003](../fixtures/reports-sharing.json) · Multiple normalized matches · `internal/report/service.go -> IssuePublicReportGrant`
  - Given `{"protected":true,"idScoped":true,"matches":2}`
  - When `{"identity":"example"}`
  - Then `401` · result `{"code":"INVALID_REPORT_IDENTITY"}` · effects `[]`
- [LOCK] [REPORTS-SHARING-004](../fixtures/reports-sharing.json) · Inclusive closing time · `internal/report/projection.go -> ProjectSharedReport`
  - Given `{"enabled":true,"endAt":"2026-02-01T00:00:00Z"}`
  - When `{"now":"2026-02-01T00:00:00Z","submissions":[]}`
  - Then `200` · result `{"totalSubmissions":0}` · effects `[]`
- [LOCK] [REPORTS-SHARING-005](../fixtures/reports-sharing.json) · Finite scores only · `internal/report/projection.go -> ProjectSharedReport`
  - Given `{"field":"number"}`
  - When `{"values":[2,3,"invalid"]}`
  - Then `ok` · result `{"totalAnswers":3,"ratingAverage":2.5}` · effects `[]`
- [LOCK] [REPORTS-SHARING-006](../fixtures/reports-sharing.json) · TTL clamped · `internal/report/service.go -> IssueReportGrant`
  - Given `{"published":true,"idScoped":true,"eligible":true}`
  - When `{"expiresInMinutes":2000}`
  - Then `201` · result `{"ttlMinutes":1440}` · effects `[]`
- [LOCK] [REPORTS-SHARING-007](../fixtures/reports-sharing.json) · ZIP not supported publicly · `internal/report/service.go -> ExportPublicReport`
  - Given `{"allowExport":true}`
  - When `{"format":"zip"}`
  - Then `400` · result `{"code":"UNSUPPORTED_FORMAT"}` · effects `[]`
- [LOCK] [REPORTS-SHARING-008](../fixtures/reports-sharing.json) · Limiter unavailable · `internal/platform/http/report_handler.go -> allowPasswordAttempt`
  - Given `{"limiter":null}`
  - When `{"action":"unlock"}`
  - Then `503` · result `{"code":"SERVICE_UNAVAILABLE"}` · effects `[]`
- [LOCK] [REPORTS-SHARING-009](../fixtures/reports-sharing.json) · Malformed JSON at POST /api/v1/public/reports/{slug}/unlock · `internal/platform/http/report_handler.go -> HandleUnlockReport`
  - Given `{"access":"authorized","pathParameters":"valid"}`
  - When `{"operation":"POST /api/v1/public/reports/{slug}/unlock","rawBody":"{"}`
  - Then `400` · result `{"code":"INVALID_BODY"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2598-2701, 3533-3549, 3569-3598 | API schema · `/api/v1/public/reports/{slug}`, `/api/v1/assets/{id}/reports/grants`, `/api/v1/assets/{id}/reports/grants/{grant_id}` |
| `internal/asset/model.go` | Primary 118-131 | Domain rules · `SharedReportSettings` |
| `internal/platform/http/report_cache_security_test.go` | Primary 1-31 | Go checks · `TestReportSensitiveRoutesDoNotCacheErrors` |
| `internal/platform/http/report_handler.go` | Primary 1-297, 507-581 | HTTP handling · `ReportHandler`, `NewReportHandler`, `ReportHandler.SetRateLimiter` |
| `internal/platform/http/report_handler_test.go` | Primary 1-414 | Go checks · `TestPublicReportEndpoints`, `TestExportJobEndpoints`, `TestIndividualReportGrantHTTPFlow` |
| `internal/platform/http/server.go` | Primary 494-500 · Context (reports-export-formats) 363, 389-392 | HTTP handling · `GET /api/v1/public/reports/{slug}`, `GET /api/v1/public/reports/{slug}/meta`, `POST /api/v1/public/reports/{slug}/unlock` |
| `internal/report/historical_projection.go` | Primary 1-43 | Domain rules · `Service.redactHistoricalAnswers` |
| `internal/report/model.go` | Primary 35-84, 112-124 | Domain rules · `FieldMetric`, `ProjectedRecord`, `SharedReportDTO` |
| `internal/report/projection.go` | Primary 1-179 | Domain rules · `ProjectSharedReport` |
| `internal/report/remediation_test.go` | Primary 1-25 | Go checks · `TestReview2110NumericAverageIsOrderIndependent` |
| `internal/report/report_test.go` | Primary 1-161, 343-408, 425-480, 693-767 | Go checks · `TestProjectSharedReport_FieldVisibilityAndPrivateNotesExclusion`, `TestProjectSharedReport_ScheduleAndDisabled`, `TestGetPublicReport_UsesPublishedSnapshotAndRedactsPassword` |
| `internal/report/service.go` | Primary 131-489 | Domain rules · `Service.GetPublicReport`, `Service.GetPublicReportWithGrant`, `Service.GetPublicReportMeta` |
| `internal/report/store.go` | Primary 228-263, 542-580 | Persistence · `MemoryStore.CreateReportGrant`, `MemoryStore.GetReportGrantByHash`, `MemoryStore.RevokeReportGrant` |
| `migrations/000001_initial_schema.up.sql` | Primary 809-825 | Schema change · `report_grants` |
| `web/src/components/shared-report-settings.tsx` | Primary 1-25 | User actions · `SharedReportEditor`, `fields`, `update` |
| `web/src/lib/go-api.ts` | Primary 109-165, 274-376, 1901-1902 | Client API · `BackendProjectedRecord`, `BackendReportMetric`, `BackendSharedReport` |
| `web/src/lib/helpers.ts` | Primary 136-152 | Client rules · `publicRecord` |
| `web/src/lib/types.ts` | Primary 43-46 | Data types · `SharedReportSettings` |
| `web/src/views/analytics.tsx` | Primary 416-520 | Screen · `SharedReportPortal`, `reportScope`, `localAsset` |
| `internal/report/pdf.go` | Context (reports-export-formats) 1-241 | Domain rules · `GeneratePDF`, `pageData`, `escapePDF` |
| `internal/report/xlsx.go` | Context (reports-export-formats) 1-214 | Domain rules · `GenerateXLSX`, `writeZipFile`, `writeHeaderCell` |

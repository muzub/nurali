# Export job admission, status and downloads

Analytics & reports · stage 7 · 20 files · 2488 LOC (2488 primary) · 4 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [reports-export-formats](reports-export-formats.md)

## Behavior and critical flows [LOCK]

- [LOCK] Signed-in user with responses AND export on all four routes. Missing auth -> 401 UNAUTHORIZED. For create/list/get require asset UUID in authorized workspace/project. Detail also requires job UUID and exact workspace + asset match ELSE 404 NOT_FOUND. Return private, no-store. POST -> 202 `{job:ExportJob}`, list GET -> 200 `{jobs:ExportJob[]}` latest 20 ordered created descending for asset/workspace, detail GET -> 200 `{job:ExportJob}`. `internal/platform/http/server.go -> PermExport` `internal/platform/http/report_handler.go -> HandleCreateExportJob` `internal/platform/http/report_handler.go -> HandleListExportJobs` `internal/platform/http/report_handler.go -> HandleGetExportJob` `internal/platform/http/report_handler.go -> HandleDownloadExport` `internal/report/service.go -> ListExportJobs` `internal/report/store.go -> ListExportJobs`
- [LOCK] Decode ExportJobRequest. Empty format defaults csv. Trim and lowercase -> csv, xlsx, pdf or zip ELSE 400 UNSUPPORTED_FORMAT. IncludeSensitive is internal, always set from current sensitive permission. IF published THEN use published field snapshot and reject non-ZIP IF published reporting enabled AND export disabled (403 EXPORT_DISABLED). ELSE use draft fields. ZIP clears status and both dates. Persist field snapshot, sensitive flag, status, dates and project before launching worker. `internal/platform/http/report_handler.go -> HandleCreateExportJob` `internal/report/service.go -> CreateExportJob`
- Filename = lowercase slug + -export- + first 8 job UUID characters + extension. Token uses dl_ prefix, job prefix, underscore and fresh UUID prefix. Expiry = created UTC +24 hours. Initial state queued, then processing -> completed OR failed. `internal/report/service.go -> CreateExportJob` `internal/report/model.go -> JobStatus` `internal/report/store.go -> ClaimExportJob`
- [LOCK] In SQL transaction take advisory lock 1910202602 -> count queued AND processing as one pending set -> reject IF requester within workspace >=64 OR workspace >=128 OR all >=1024 (429 EXPORT_QUEUE_FULL). ELSE insert and commit. `internal/report/admission.go -> admitExport` `internal/platform/http/report_handler.go -> HandleCreateExportJob`
- [LOCK] Worker claim -> atomically set processing and fresh lease token IF queued OR processing updated >=5 minutes ago, UNLESS started workspace/global maintenance is active. Recovery listing requires strictly older than five minutes for stale processing, ordered by oldest rank within workspace then creation and ID. Renewals and terminal writes ONLY for processing AND matching lease token. `internal/report/store.go -> ClaimExportJob` `internal/report/store.go -> ListPendingExportJobs` `internal/report/store.go -> RenewExportJobLease` `internal/report/store.go -> UpdateExportJobWithLease`

### Tabular scope

- Report snapshot -> require workspace and asset IDs, 15-second read-only repeatable-read transaction. Empty status OR all disables status predicate. Other status exact. Nonempty dates RFC3339, inclusive created_at bounds. Order newest first then ID descending. Require valid answer object. Preserve numeric literals. Reject >10000 rows OR >200000 answer cells OR >1000 versions OR >8 MiB -> ErrReportTooLarge. Bytes sum raw answers, receipt, officer name, SLA, 128 per row and schema bytes. `internal/submission/report_snapshot.go -> ReportSnapshot` `internal/submission/report_snapshot.go -> decodeAnswers`
- [LOCK] Resolve each positive historical version or fail. Remove PIN answers and sensitive fields UNLESS entitled for sensitive. Current export fields drop content and PIN always. Fallback where snapshot unsupported -> pages of 100 under row, answer byte and cell limits. `internal/submission/report_snapshot.go -> ReportSnapshot` `internal/report/service.go -> exportFields` `internal/report/service.go -> listAllSubmissions`

### Retrieve

- Menu -> select format -> post -> require job ID -> poll detail every 350 ms while unfinished. Missing poll payload retains prior job. Failed -> show errorMessage or generic failure. Timeout 125 seconds ZIP or 60 seconds otherwise -> retry via menu. Completed requires downloadToken. ZIP starts direct browser download (fallback page-files.zip). Other formats request binary then save as fileName or tautan-export.ext. `web/src/lib/go-api.ts -> downloadGoExport`
- [LOCK] GET token required ELSE 400 INVALID_TOKEN. Attempt ZIP stream first. ONLY ErrUnsupportedFormat falls through to regular download. Verify expiration, workspace, current responses + export, project access IF bound, sensitive IF job contains sensitive fields, current asset availability. Require completed and nonblank storage path. Missing -> 404 NOT_FOUND, expired -> 410 TOKEN_EXPIRED, revoked rights -> 403 FORBIDDEN, unexpected storage failure -> 500 INTERNAL_ERROR. Success 200 attachment with nosniff, length and type per format. `internal/platform/http/report_handler.go -> HandleDownloadExport` `internal/report/service.go -> DownloadExport` `web/tests/backend/response-download-role-security.spec.ts -> project`

### Private dashboard PDF

- Require ready grid and >=1 widget. Show Page, dashboard, matching count, data timestamp, zone, revision, activity, dates, versions, field filters, search state without text, widget count, generated label and privacy exclusion. Show first four filters with normalized whitespace and joined values truncated to 80, plus remaining count. Fit image scale = min(availableWidth/max(1,width),availableHeight/max(1,height)), start new page when remaining height insufficient. Filename normalized NFKD, remove combining marks, lowercase, collapse nonalphanumeric runs to hyphens, trim hyphens, first 48 characters or custom-dashboard plus UTC date and .pdf. `web/src/lib/dashboard-pdf.ts -> exportCustomDashboardPdf` `web/src/lib/dashboard-export.ts -> dashboardExportContext` `web/src/lib/dashboard-export.ts -> filterSummary` `web/src/lib/dashboard-export.ts -> fitDashboardImage` `web/src/lib/dashboard-export.ts -> dashboardExportFileName`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/exports` | session + PermResponses / PermExport | ExportJobRequest | — | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/exports` `internal/platform/http/report_handler.go -> HandleCreateExportJob` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/exports` | session + PermResponses / PermExport | — | — | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/exports` `internal/platform/http/report_handler.go -> HandleListExportJobs` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/exports/{job_id}` | session + PermResponses / PermExport | — | — | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/exports/{job_id}` `internal/platform/http/report_handler.go -> HandleGetExportJob` |
| [REDESIGN_CANDIDATE] `GET /api/v1/exports/download/{token}` | session + PermResponses / PermExport | — | 200 | `internal/platform/http/server.go -> GET /api/v1/exports/download/{token}` `internal/platform/http/report_handler.go -> HandleDownloadExport` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleCreateExportJob | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>429 `EXPORT_QUEUE_FULL` — export queue full<br>400 `UNSUPPORTED_FORMAT` — unsupported format<br>403 `EXPORT_DISABLED` — Export is disabled for this published report<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandleCreateExportJob` |
| HandleListExportJobs | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandleListExportJobs` |
| HandleGetExportJob | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>400 `INVALID_ID` — Invalid job UUID<br>404 `NOT_FOUND` — Export job not found<br>404 `NOT_FOUND` — Export job not found in this asset<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandleGetExportJob` |
| HandleDownloadExport | 400 `INVALID_TOKEN` — Download token is required<br>401 `UNAUTHORIZED` — Authentication required<br>404 `NOT_FOUND` — Export file not found<br>410 `TOKEN_EXPIRED` — Export download token has expired<br>403 `FORBIDDEN` — Export access or its files have changed<br>500 `INTERNAL_ERROR` — Export could not be opened<br>403 `FORBIDDEN` — You are not authorized to download this export<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/report_handler.go -> HandleDownloadExport` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `ExportJob` `{id:UUID, workspaceId:UUID, projectId?:UUID or null, assetId:UUID, requesterId:UUID, format:string, status:JobStatus, downloadToken?:string, fileName:string, fileSize:int64, rowCount:int, errorMessage?:string, expiresAt:timestamp, createdAt:timestamp, updatedAt:timestamp}` `internal/report/model.go -> ExportJob`
- `ExportJobRequest` `{format:string, statusFilter?:string, dateFrom?:timestamp or null, dateTo?:timestamp or null}` `internal/report/model.go -> ExportJobRequest`

## Owner decisions

- [LEGACY_QUIRK] Any request decode error resets the entire job to a CSV request without filters. Decide whether malformed input should instead fail validation. `internal/platform/http/report_handler.go -> HandleCreateExportJob`
- [LEGACY_QUIRK] Ordinary file download checks workspace and permissions without requester equality. Asset-scoped job listing can return download tokens to other authorized users. Confirm sharing boundaries. `internal/report/service.go -> DownloadExport` `internal/report/store.go -> ListExportJobs` `internal/report/model.go -> ExportJob`
- [LEGACY_QUIRK] The invalid-format message omits supported ZIP. `internal/platform/http/report_handler.go -> HandleCreateExportJob` `internal/report/service.go -> CreateExportJob`

## Acceptance scenarios

- [LOCK] [REPORTS-EXPORTS-001](../fixtures/reports-exports.json) · Malformed JSON fallback · `internal/platform/http/report_handler.go -> HandleCreateExportJob`
  - Given `{"authorized":true}`
  - When `{"bodyMalformed":true}`
  - Then `202` · result `{"job":{"format":"csv","status":"queued"}}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-002](../fixtures/reports-exports.json) · Published download veto · `internal/report/service.go -> CreateExportJob`
  - Given `{"published":true,"reportEnabled":true,"allowExport":false}`
  - When `{"format":"pdf"}`
  - Then `403` · result `{"code":"EXPORT_DISABLED"}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-003](../fixtures/reports-exports.json) · File ZIP clears filters · `internal/report/service.go -> CreateExportJob`
  - Given `{"authorized":true}`
  - When `{"format":"ZIP","statusFilter":"approved"}`
  - Then `202` · result `{"format":"zip","statusFilter":"","dateFrom":null,"dateTo":null}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-004](../fixtures/reports-exports.json) · Requester pending limit · `internal/report/admission.go -> admitExport`
  - Given `{"user":64,"workspace":64,"global":64}`
  - When `{"format":"csv"}`
  - Then `429` · result `{"code":"EXPORT_QUEUE_FULL"}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-005](../fixtures/reports-exports.json) · Cell budget exceeded · `internal/submission/report_snapshot.go -> ReportSnapshot`
  - Given `{"rows":1000,"cells":200001}`
  - When `{}`
  - Then `ErrReportTooLarge` · result `{"returned":false}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-006](../fixtures/reports-exports.json) · Other asset protection · `internal/platform/http/report_handler.go -> HandleGetExportJob`
  - Given `{"jobAsset":"A"}`
  - When `{"asset":"B"}`
  - Then `404` · result `{"code":"NOT_FOUND"}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-007](../fixtures/reports-exports.json) · Expired token · `internal/report/service.go -> DownloadExport`
  - Given `{"expiresAt":"2025-02-01T00:00:00Z"}`
  - When `{"now":"2025-02-01T00:00:01Z"}`
  - Then `410` · result `{"code":"TOKEN_EXPIRED"}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-008](../fixtures/reports-exports.json) · Fit preserves aspect · `web/src/lib/dashboard-export.ts -> fitDashboardImage`
  - Given `{}`
  - When `{"canvas":{"width":400,"height":200},"available":{"widthMm":100,"heightMm":40}}`
  - Then `ok` · result `{"width":80,"height":40}` · effects `[]`
- [LOCK] [REPORTS-EXPORTS-009](../fixtures/reports-exports.json) · Missing authenticated principal at POST /api/v1/assets/{id}/exports · `internal/platform/http/report_handler.go -> HandleCreateExportJob`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/assets/{id}/exports"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2702-2792, 3518-3532, 3550-3568 | API schema · `/api/v1/assets/{id}/exports`, `/api/v1/assets/{id}/exports/{job_id}`, `/api/v1/exports/download/{token}` |
| `internal/platform/http/report_handler.go` | Primary 298-506 | HTTP handling · `ReportHandler.HandleCreateExportJob`, `ReportHandler.HandleListExportJobs`, `ReportHandler.HandleGetExportJob` |
| `internal/platform/http/server.go` | Primary 501-507 | HTTP handling · `POST /api/v1/assets/{id}/exports`, `GET /api/v1/assets/{id}/exports`, `GET /api/v1/assets/{id}/exports/{job_id}` |
| `internal/report/admission.go` | Primary 1-41 | Domain rules · `interfaceExecutor`, `SQLStore.admitExport`, `ErrExportQueueFull` |
| `internal/report/model.go` | Primary 1-34, 85-111, 125-131 | Domain rules · `JobStatus`, `ExportJob`, `ExportJobRequest` |
| `internal/report/report_test.go` | Primary 252-342, 409-424, 768-830 | Go checks · `TestExportJob_DownloadAuthorizationAndExpiry`, `TestDownloadExport_AnonymousDenied`, `TestListAllSubmissions_IncludeSensitivePreservesSensitiveAnswers` |
| `internal/report/service.go` | Primary 1-130, 490-557, 916-995, 1045-1106 | Domain rules · `Service`, `NewService`, `Service.Shutdown` |
| `internal/report/store.go` | Primary 1-227, 264-541 | Persistence · `Store`, `exportJobClaimer`, `exportJobLeaseStore` |
| `internal/report/store_integration_test.go` | Primary 1-198 | Go checks · `TestPostgresExportJobClaimIsSingleFlightAndReclaimsStale`, `export_jobs`, `maintenance_states` |
| `internal/submission/report_snapshot.go` | Primary 1-151 | Domain rules · `SQLStore.ReportSnapshot`, `decodeAnswers`, `ErrReportTooLarge` |
| `migrations/000001_initial_schema.up.sql` | Primary 437-466 | Schema change · `export_jobs` |
| `web/src/lib/dashboard-export.ts` | Primary 1-87 | Client rules · `DashboardExportContextInput`, `DashboardExportContext`, `dashboardExportContext` |
| `web/src/lib/dashboard-pdf.ts` | Primary 1-121 | Client rules · `ExportOptions`, `exportCustomDashboardPdf`, `nextPage` |
| `web/src/lib/exports.ts` | Primary 1-142 | Client rules · `exportResponseTable`, `exportSpreadsheet`, `exportReportPdf` |
| `web/src/lib/go-api.ts` | Primary 176-184, 986-1016 | Client API · `exportGoResponseQuery`, `GoExportFormat`, `BackendExportJob` |
| `web/tests/backend/approval-export-security.spec.ts` | Primary 1-104 | Browser scenarios · `approval exports and shared reports respect role and data privacy` |
| `web/tests/backend/response-download-all-files.spec.ts` | Primary 1-29 | Browser scenarios · `public uploads download in a secured ZIP through Responses & Analytics`, `ZIP with no submitted files fails clearly and remains private`, `inspectArchive` |
| `web/tests/backend/response-download-large.spec.ts` | Primary 1-8 | Browser scenarios · `large file ZIP streams beyond the old 32 MB export limit`, `createdJob` |
| `web/tests/backend/response-download-role-security.spec.ts` | Primary 1-51 | Browser scenarios · `all builtin and custom roles enforce ZIP permissions and project scope`, `same user and foreign users cannot export or download across workspaces`, `createPage` |
| `web/tests/dashboard-export.test.ts` | Primary 1-62 | Client checks · `dashboard export context carries filter, base and privacy notes without search text`, `dashboard export filename is safe and has a deterministic fallback`, `dashboard images scale to the printable area without distortion` |

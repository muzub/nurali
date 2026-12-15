# Response download formats and attachment archives

Analytics & reports · stage 7 · 19 files · 2584 LOC (1760 primary) · 2 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-query](response-query.md)

## Behavior and critical flows [LOCK]

- [LOCK] Both direct interfaces require session, responses AND export. Missing actor -> 401 UNAUTHORIZED, malformed Page UUID -> 400 INVALID_ID. Response-view export uses workspace/user/session and export authorization with all rows. Legacy download checks workspace asset (404 NOT_FOUND) AND project access (403 FORBIDDEN). `internal/platform/http/server.go -> PermExport` `internal/platform/http/response_query_export.go -> HandleResponseQueryExport` `internal/platform/http/submission_handler_review.go -> HandleExportSubmissions`

### Filtered response view

- Analyst selects columns, format and current result revision. POST strict Query JSON <=64 KiB with no extra fields or trailing value. Optional format empty/csv/xlsx/pdf case sensitive. Execute full query -> require nonempty X-Tautan-Expected-Revision equal to current revision ELSE 409 REPORT_CHANGED and refresh. On match expose X-Tautan-Report-Revision and X-Tautan-Data-As-Of RFC3339Nano. Cache-Control no-store. `web/src/lib/go-api.ts -> exportGoResponseQuery` `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`
- Columns in export_columns order OR all projected. Append Submitted, Receipt, Form version, and Review status ONLY IF approval scope >0. Resolve header collisions by appending space and [2], [3] etc. Nonanswers -> state in brackets, preceded by display for unknown_timezone or unverified_lookup. Review label or status, overridden by Policy unknown or Not applicable. Preserve timestamps as RFC3339Nano for submitted and original answered displays, except PDF uses reporting zone (UTC fallback), DD Mon YYYY and time HH:MM:SS zone where applicable. `internal/platform/http/response_query_export.go -> responseExportTable` `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`
- CSV -> UTF-8 page-responses.csv, add Report data as of, Reporting timezone, Report revision. Sanitize every header and cell. Prefix apostrophe IF first character is tab/CR/LF OR first character after removing leading spaces, tab, CR, LF and BOM is equals, plus, minus or at sign. `internal/platform/http/response_query_export.go -> HandleResponseQueryExport` `internal/platform/http/response_query_export.go -> csvSafe` `internal/submission/service.go -> SanitizeCSVCell`
- XLSX <=25000 rows AND <=8 MiB summed cell bytes. PDF <=500 rows AND <=200000 summed cell bytes. Exceed either -> 422 EXPORT_TOO_LARGE. On success return JSON `{title:string,headers:string[],rows:string[][],context:{data_as_of:timestamp,report_revision:string,timezone:string,matching_responses:int,date_from:string,date_to:string,search_active:boolean,field_filters:int,private_notes:"Excluded"}}`. Send search presence and filter count only. `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`
- Browser -> page-responses.xlsx with Responses sheet text-only cells, formulas removed, widths 26, plus Report context sheet. For page-responses.pdf use landscape IF >4 headers. Reject title, headers or values outside U+0020..U+00FF except CR/LF/tab with advice to use Excel or CSV. `web/src/lib/exports.ts -> exportResponseTable` `web/src/lib/go-api.ts -> exportGoResponseQuery`

### Direct submissions attachment

- GET format case-insensitive json ELSE CSV. Snapshot OR batches of 100 under report row, byte and cell ceilings. Apply historical sensitivity and PIN exclusions, drop current content blocks, PIN and sensitive fields. Failure -> 500 EXPORT_FAILED. Success -> private no-store, nosniff, submissions- plus first 8 asset UUID characters and extension. JSON array of `{id:UUID,receipt_number:string,status:string,created_at:timestamp,assigned_officer_name?:string,sla_status?:string,answers:map[string]any}` with non-null allowed answers. CSV Receipt Number, Submission Date RFC3339, Status, Assigned Officer, SLA Status then input labels. Sanitize receipt, officer, SLA and answer values. `internal/platform/http/submission_handler_review.go -> HandleExportSubmissions` `internal/submission/service.go -> ExportSubmissions`
- Separate server renderers exclude heading, markdown and break. PDF first four questions, title <=55 runes, 22 records/page. XLSX sheet title replaces colon, slashes, question mark and asterisk with spaces, brackets with parentheses, trims whitespace then apostrophes, limits to 31 runes, escapes XML. `internal/report/pdf.go -> GeneratePDF` `internal/report/xlsx.go -> GenerateXLSX` `internal/report/xlsx.go -> xlsxSheetTitle` `internal/report/xlsx.go -> escapeXML` `internal/report/xlsx.go -> truncateString`

### ZIP generation and access

- [LOCK] Stream-capable job storage and attachments required. Page through 100 submissions before job creation time, abort on report ceiling, changed total or duplicate ID. Skip anonymized rows or unauthorized fields. Require historical file field, never include sensitive historical/current fields without sensitive entitlement. For each ID verify non-anonymized same workspace and asset, file answer contains ID, file linked to exact submission and asset, matching field if set, neither deleted nor clarification. Reject missing data, negative sizes or copy-size mismatch. `internal/report/file_zip.go -> createFileArchive` `internal/report/file_zip.go -> fieldAllowed` `internal/report/file_zip.go -> verifyArchiveFile`
- Cap 1000 files and 200 MiB total source bytes. Empty -> No accessible submitted files found. Entry segments = submission UUID, unpadded base64url field ID plus tilde and label, file UUID plus tilde and original basename. Sanitize label/name to basename after slash normalization, first 100 characters preserving ASCII alphanumeric and dot underscore hyphen, replace others with underscore, trim dots and underscores, fallback file. Stream saved archive under lease-specific key IF leased. `internal/report/file_zip.go -> archiveName` `internal/report/file_zip.go -> createFileArchive`
- [LOCK] ZIP download token -> require ZIP, unexpired, completed and stored. Same authenticated requester AND workspace, responses AND export AND project if bound AND sensitive if included. Reopen using current draft, copy at most 210 MiB, require stored size and nonzero entry count equal job row count <=1000. Reject directories or malformed three-part names. Re-read submission and revalidate every attachment using current rights BEFORE returning stream. Denials -> ErrDownloadUnauthorized. `internal/report/file_zip.go -> OpenZipExport` `internal/report/file_zip.go -> verifyArchiveFile`

### Wire fields [LOCK]

- `ComparisonQuery { date:DateRange, versions?:int[] }` `internal/responsequery/model.go -> ComparisonQuery`
- `Search { text:string, field:string, mode:string }` `internal/responsequery/model.go -> Search`
- `DateRange { field:string, from:string, to:string, timezone:string }` `internal/responsequery/model.go -> DateRange`
- `Filter { field:string, operator:string, values:string[] }` `internal/responsequery/model.go -> Filter`
- `Sort { field:string, direction:string }` `internal/responsequery/model.go -> Sort`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/response-analytics/export` | session + PermResponses / PermExport | Query, ?format, Header X-Tautan-Expected-Revision | — | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/response-analytics/export` `internal/platform/http/response_query_export.go -> HandleResponseQueryExport` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/submissions/export` | session + PermResponses / PermExport | ?format | 200 | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/submissions/export` `internal/platform/http/submission_handler_review.go -> HandleExportSubmissions` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleResponseQueryExport | 401 `UNAUTHORIZED` — Sign in to export responses<br>400 `INVALID_ID` — Choose a valid Page<br>400 `INVALID_QUERY` — Use a valid response query<br>400 `INVALID_FORMAT` — invalid format<br>403 `FORBIDDEN` — You no longer have access to this Page<br>400 `INVALID_QUERY` — invalid query<br>422 `EXPORT_TOO_LARGE` — Narrow this view before exporting.<br>503 `EXPORT_UNAVAILABLE` — The filtered export could not be prepared. Refresh the view and retry.<br>409 `REPORT_CHANGED` — Responses changed since this view was loaded. Refresh before exporting.<br>422 `EXPORT_TOO_LARGE` — export too large | `internal/platform/http/response_query_export.go -> HandleResponseQueryExport` |
| HandleExportSubmissions | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid asset UUID<br>404 `NOT_FOUND` — Asset not found<br>403 `FORBIDDEN` — You are not authorized for this asset<br>500 `EXPORT_FAILED` — Failed to export submissions | `internal/platform/http/submission_handler_review.go -> HandleExportSubmissions` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Query` `{review_category?:string, review_queue?:string, assigned_to?:string, drill?:Filter or null, drill_date?:DateRange or null, export_columns?:string[], comparison?:ComparisonQuery or null, review_status?:string, versions?:int[], search:Search, date:DateRange, filters:Filter[], sort:Sort[], page:int, limit:int, time_field?:string, option_field?:string, option_search?:string, option_offset?:int}` `internal/responsequery/model.go -> Query`

## Owner decisions

- [LEGACY_QUIRK] The direct submissions CSV writes draft field labels as headers without the sanitizer applied by response-view CSV. Confirm consistent spreadsheet handling. `internal/submission/service.go -> ExportSubmissions` `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`

## Acceptance scenarios

- [LOCK] [REPORTS-EXPORT-FORMATS-001](../fixtures/reports-export-formats.json) · Stale revision · `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`
  - Given `{"revision":"current"}`
  - When `{"expectedRevision":"prior"}`
  - Then `409` · result `{"code":"REPORT_CHANGED"}` · effects `[]`
- [LOCK] [REPORTS-EXPORT-FORMATS-002](../fixtures/reports-export-formats.json) · PDF row ceiling crossed · `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`
  - Given `{"revisionMatches":true,"rows":501}`
  - When `{"format":"pdf"}`
  - Then `422` · result `{"code":"EXPORT_TOO_LARGE"}` · effects `[]`
- [LOCK] [REPORTS-EXPORT-FORMATS-003](../fixtures/reports-export-formats.json) · Unsupported format · `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`
  - Given `{}`
  - When `{"format":"zip"}`
  - Then `400` · result `{"code":"INVALID_FORMAT"}` · effects `[]`
- [LOCK] [REPORTS-EXPORT-FORMATS-004](../fixtures/reports-export-formats.json) · Duplicate labels and reserved heading · `internal/platform/http/response_query_export.go -> responseExportTable`
  - Given `{"reviewScope":0}`
  - When `{"labels":["A","A","Submitted"]}`
  - Then `ok` · result `{"headers":["A","A [2]","Submitted","Submitted [2]","Receipt","Form version"]}` · effects `[]`
- [LOCK] [REPORTS-EXPORT-FORMATS-005](../fixtures/reports-export-formats.json) · Leading space formula prefix · `internal/submission/service.go -> SanitizeCSVCell`
  - Given `{}`
  - When `{"value":" =2"}`
  - Then `ok` · result `{"value":"' =2"}` · effects `[]`
- [LOCK] [REPORTS-EXPORT-FORMATS-006](../fixtures/reports-export-formats.json) · Directory removal · `internal/report/file_zip.go -> archiveName`
  - Given `{}`
  - When `{"raw":"dir/a_b.pdf"}`
  - Then `ok` · result `{"name":"a_b.pdf"}` · effects `[]`
- [LOCK] [REPORTS-EXPORT-FORMATS-007](../fixtures/reports-export-formats.json) · Wrong user denied · `internal/report/file_zip.go -> OpenZipExport`
  - Given `{"requester":"A","status":"completed"}`
  - When `{"user":"B"}`
  - Then `ErrDownloadUnauthorized` · result `{"allowed":false}` · effects `[]`
- [LOCK] [REPORTS-EXPORT-FORMATS-008](../fixtures/reports-export-formats.json) · Missing authenticated principal at POST /api/v1/assets/{id}/response-analytics/export · `internal/platform/http/response_query_export.go -> HandleResponseQueryExport`
  - Given `{"session":false}`
  - When `{"operation":"POST /api/v1/assets/{id}/response-analytics/export"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2296-2330 | API schema · `/api/v1/assets/{id}/submissions/export` |
| `internal/platform/http/response_query_export.go` | Primary 1-194 | HTTP handling · `SubmissionHandler.HandleResponseQueryExport`, `responseExportTable`, `csvSafe` |
| `internal/platform/http/response_query_export_test.go` | Primary 1-65 | Go checks · `TestResponseExportUsesSelectedFieldsAndDistinctLabels`, `TestResponseExportFormatsDatesOnlyForHumanReadableOutput` |
| `internal/platform/http/server.go` | Primary 363, 389-392 · Context (reports-exports) 501-507 | HTTP handling · `POST /api/v1/assets/{id}/response-analytics/export`, `GET /api/v1/assets/{id}/submissions/export`, `POST /api/v1/assets/{id}/exports` |
| `internal/platform/http/submission_handler_review.go` | Primary 721-773 | HTTP handling · `SubmissionHandler.HandleExportSubmissions` |
| `internal/report/file_zip.go` | Primary 1-305 | Domain rules · `archiveName`, `fieldAllowed`, `Service.verifyArchiveFile` |
| `internal/report/file_zip_test.go` | Primary 1-124 | Go checks · `TestCleanupTemporaryArchivesOnlyRemovesStaleOwnedFiles`, `TestArchiveNamesAndFieldSensitivity`, `TestArchiveFailsWhenAttachmentIsMissing` |
| `internal/report/pdf.go` | Primary 1-241 | Domain rules · `GeneratePDF`, `pageData`, `escapePDF` |
| `internal/report/report_test.go` | Primary 162-251, 831-861 | Go checks · `TestGenerateXLSX_ZipAndXMLStructure`, `TestGeneratePDF_ValidHeaderAndContent`, `TestGenerateXLSX_SanitizesSheetTitleAndTruncatesRunes` |
| `internal/report/xlsx.go` | Primary 1-214 | Domain rules · `GenerateXLSX`, `writeZipFile`, `writeHeaderCell` |
| `internal/submission/service.go` | Primary 163-172, 1019-1165 | Domain rules · `SanitizeCSVCell`, `Service.ExportSubmissions`, `exportRow` |
| `internal/submission/submission_test.go` | Primary 306-373, 410-432, 859-1002, 1994-2004 | Go checks · `TestSubmissionReviewAndExport`, `TestExportSubmissions_RedactsSensitiveAndPaginates`, `TestSubmission_TimelineAuditTrailAndExport` |
| `internal/report/model.go` | Context (reports-exports) 1-34, 85-111, 125-131 | Domain rules · `JobStatus`, `ExportJob`, `ExportJobRequest` |
| `internal/responsequery/model.go` | Context (response-query) 1-297 | Domain rules · `Actor`, `Schema`, `Snapshot` |
| `web/src/lib/dashboard-export.ts` | Context (reports-exports) 1-87 | Client rules · `DashboardExportContextInput`, `DashboardExportContext`, `dashboardExportContext` |
| `web/src/lib/dashboard-pdf.ts` | Context (reports-exports) 1-121 | Client rules · `ExportOptions`, `exportCustomDashboardPdf`, `nextPage` |
| `web/src/lib/exports.ts` | Context (reports-exports) 1-142 | Client rules · `exportResponseTable`, `exportSpreadsheet`, `exportReportPdf` |
| `web/src/lib/go-api.ts` | Context (reports-exports) 176-184, 986-1016 | Client API · `exportGoResponseQuery`, `GoExportFormat`, `BackendExportJob` |
| `web/tests/dashboard-export.test.ts` | Context (reports-exports) 1-62 | Client checks · `dashboard export context carries filter, base and privacy notes without search text`, `dashboard export filename is safe and has a deterministic fallback`, `dashboard images scale to the printable area without distortion` |

# One-page response report composer

Analytics & reports · stage 7 · 12 files · 2675 LOC (1974 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-insights](response-insights.md), [response-dashboards](response-dashboards.md)

## Behavior and critical flows [LOCK]

- [LOCK] Page analyst opens a local preview from supplied authorized response results. Interface `ReportComposerDialogProps { open:boolean, onOpenChange:(open:boolean)=>void, asset:Asset, result:ResponseResult, query:ResponseQuery, pinnedKeys:string[], activeFiltersSummary?:string, canAnalystNote:boolean }`. Asset supplies id and title strings. Preserve the applied query for spreadsheets. Closing calls onOpenChange. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialogProps` `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
- [LOCK] ONLY canAnalystNote exposes the 1000-character analyst editor. Tested eligibility = role super, super_admin or admin OR settings permission OR Page owner ID OR assigned officer user ID or case-insensitive email. Otherwise show restricted text. Staff notes NEVER enter the table projection. Nonempty analyst text appears separately in the local sheet. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog` `web/tests/report-composer.test.ts -> REPORT-03` `web/tests/report-composer.test.ts -> REPORT-02`

### Preview controls

- On open or changing pins or result -> initialize subtitle with local date and total. Default title = Page title + ' - Response Summary'. Title <=80, subtitle <=100 characters. IF pins exist THEN use chartable pinned keys ELSE first four chartable. IF no match THEN first two chartable. Display chosen charts in result column order. Per chart choose bar, column, donut or lollipop. Label limit 12, 16 (default) or 20. Truncated axis ticks retain full title. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog` `web/src/components/report-composer-dialog.tsx -> TruncatedXTick` `web/src/components/report-composer-dialog.tsx -> TruncatedYTick`
- Initial paper a4 (also f4/letter), portrait or landscape, compact or comfortable, cards/text/both/none summaries, blue/emerald/slate/rose/violet accent, internal/confidential/public label, manual/scheduled/milestone delivery. First value default for each. All KPI switches initially on, snippet off, preview fit or actual size. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog` `web/src/components/report-composer-dialog.tsx -> PaperSize` `web/src/components/report-composer-dialog.tsx -> SummaryStyle` `web/src/components/report-composer-dialog.tsx -> AccentColor`
- Presets reset selected chart keys and use compact density. Executive -> portrait cards, first four, no snippet. Visual -> landscape cards, first six, no snippet. Detailed -> portrait both, first two and five rows. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
- [LOCK] Result projection `{ total:int, completeness:string, timezone:string, approval_scope_n:int, review_statuses:map[string]int, field_summaries:{answered_n:int,eligible_n:int}[], narratives:{text:string}[], columns:{key:string,label:string,sensitive:boolean}[], rows:{id:string,receipt:string,submitted_at:timestamp,review_status?:string,cells:map[string]Cell}[], report_revision:string }`. Completion = round(100*sum(answered)/max(1,sum(eligible))) IF total>0 AND summaries present ELSE 100. Status KPI = completeness and zone. Workflow KPI only when approval_scope_n positive -> pending count or zero. Text summary shows at most two narratives. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
- IF snippet on THEN first 5, 10 or 20 supplied rows, receipt, local submitted date, status ONLY IF approval scope positive (fallback Pending) and first three nonsensitive columns rendered through cellText. Caption = min(requested rows, supplied rows) of total. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`

### Output

- Measured height = sum child heights and vertical margins + 48 compact or 64 comfortable, fallback scroll height. Occupancy = round(100*height/target) where portrait target 1060 and landscape 730. <=104 fits. Overflow offers reduction to first four charts IF >4. Print invokes browser print. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
- PNG requires mounted sheet -> remove transform -> white background 2x capture -> lowercase title replacing each nonalphanumeric with underscore + _1page_report.png -> download. XLSX delegates asset ID, existing query with export_columns replaced by ALL nonsensitive keys, report_revision and xlsx. Disable both exports while busy. On failure show format-specific failure toast. Always restore busy state and PNG transform. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`

## Owner decisions

- [LEGACY_QUIRK] Scheduled and milestone modes change explanatory text. This dialog contains no registration action. Confirm intended delivery behavior. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
- [REDESIGN_CANDIDATE] All paper choices use the same orientation-only fit targets. Confirm whether F4 and letter need separate printable bounds. `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`

## Acceptance scenarios

- [LOCK] [REPORTS-COMPOSITION-001](../fixtures/reports-composition.json) · Initial chart fallback · `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
  - Given `{"chartable":["a","b","c"]}`
  - When `{"pinnedKeys":["obsolete"]}`
  - Then `preview` · result `{"selectedChartKeys":["a","b"]}` · effects `[]`
- [LOCK] [REPORTS-COMPOSITION-002](../fixtures/reports-composition.json) · Detailed preset · `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
  - Given `{"chartable":["a","b","c"]}`
  - When `{"preset":"detailed"}`
  - Then `preview` · result `{"tableRowCount":5,"summaryStyle":"both","selectedChartKeys":["a","b"]}` · effects `[]`
- [LOCK] [REPORTS-COMPOSITION-003](../fixtures/reports-composition.json) · Rounded fit margin · `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
  - Given `{"orientation":"portrait"}`
  - When `{"sheetHeight":1102}`
  - Then `preview` · result `{"fitPercentage":104,"fitsOnePage":true}` · effects `[]`
- [LOCK] [REPORTS-COMPOSITION-004](../fixtures/reports-composition.json) · Sheet too long · `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
  - Given `{"orientation":"landscape"}`
  - When `{"sheetHeight":767}`
  - Then `preview` · result `{"fitPercentage":105,"fitsOnePage":false}` · effects `[]`
- [LOCK] [REPORTS-COMPOSITION-005](../fixtures/reports-composition.json) · Empty report fallback · `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
  - Given `{"total":0}`
  - When `{"field_summaries":[]}`
  - Then `preview` · result `{"completionPct":100}` · effects `[]`
- [LOCK] [REPORTS-COMPOSITION-006](../fixtures/reports-composition.json) · Unassigned viewer cannot edit notes · `web/tests/report-composer.test.ts -> REPORT-03`
  - Given `{"role":"custom","permissions":[],"owner":false,"officer":false}`
  - When `{"request":"edit"}`
  - Then `deny` · result `{"canAnalystNote":false}` · effects `[]`
- [LOCK] [REPORTS-COMPOSITION-007](../fixtures/reports-composition.json) · Spreadsheet failure · `web/src/components/report-composer-dialog.tsx -> ReportComposerDialog`
  - Given `{"exporting":true}`
  - When `{"downloadFailed":true}`
  - Then `error` · result `{"exporting":false,"toast":"Failed to export Excel report."}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/components/report-composer-dialog.css` | Primary 1-603 | Layout · `.report-composer-dialog`, `.report-composer-header`, `.report-composer-title-group` |
| `web/src/components/report-composer-dialog.tsx` | Primary 1-1003 | User actions · `ResponseQuery`, `ResponseResult`, `PaperSize` |
| `web/tests/report-composer.test.ts` | Primary 1-368 | Client checks · `REPORT-01: Paper size printable bounds and fit-to-1-page calculation`, `REPORT-02: Private staff notes strictly excluded from report table snippets`, `REPORT-03: RBAC & Page Officer rules governing Analyst Notes permission` |
| `internal/asset/model.go` | Context (reports-sharing) 118-131 | Domain rules · `SharedReportSettings` |
| `internal/platform/http/response_presentation_handler.go` | Context (response-dashboards) 1-48 | HTTP handling · `SubmissionHandler.HandleResponsePresentation` |
| `internal/platform/http/server.go` | Context (reports-sharing) 494-500 | HTTP handling · `GET /api/v1/public/reports/{slug}`, `GET /api/v1/public/reports/{slug}/meta`, `POST /api/v1/public/reports/{slug}/unlock` |
| `internal/report/model.go` | Context (reports-sharing) 35-84, 112-124 | Domain rules · `FieldMetric`, `ProjectedRecord`, `SharedReportDTO` |
| `web/src/lib/dashboard-export.ts` | Context (reports-exports) 1-87 | Client rules · `DashboardExportContextInput`, `DashboardExportContext`, `dashboardExportContext` |
| `web/src/lib/dashboard-pdf.ts` | Context (reports-exports) 1-121 | Client rules · `ExportOptions`, `exportCustomDashboardPdf`, `nextPage` |
| `web/src/lib/dashboard-widgets.ts` | Context (response-dashboards) 1-57 | Client rules · `widgetTypes`, `measureLabels`, `suggestedWidgets` |
| `web/src/lib/exports.ts` | Context (reports-exports) 1-142 | Client rules · `exportResponseTable`, `exportSpreadsheet`, `exportReportPdf` |
| `web/src/lib/go-api.ts` | Context (reports-sharing) 109-165, 274-376, 1901-1902 | Client API · `BackendProjectedRecord`, `BackendReportMetric`, `BackendSharedReport` |

# Private dashboard preferences, aggregate widgets and drill-down

Analytics & reports · stage 7 · 22 files · 2959 LOC (2917 primary) · 3 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-query](response-query.md)

## Behavior and critical flows [LOCK]

- [LOCK] Page viewer -> session + responses on GET/PUT presentation and POST dashboard-query. Scope by workspace, Page UUID, user. Verify active member and user, unarchived project, enabled pages, live matching session when supplied, responses OR super_admin, assigned project OR admin/super_admin. Read sample previews. Forbid sample writes. Dashboard POST still requires X-CSRF-Token in sample or maintenance. `internal/platform/http/server.go -> PermResponses` `internal/responsequery/presentation.go -> Presentation` `api/custom-dashboard.openapi.json -> X-CSRF-Token` `web/tests/backend/custom-dashboard.spec.ts -> dashboard`
- [LOCK] GET absent settings -> revision 0, overview, empty dashboards and fields, submitted descending, UTC. PUT one strict JSON object <=256 KiB with current revision. Alias old keys, normalize absent timezone/time field to UTC/submitted. Validate -> set widget_config_version=1 -> increment revision -> conditional write keyed by workspace + Page + user -> commit. Reject stale revision or serialization/uniqueness race 409 PRESENTATION_CHANGED. Reload before retry. `internal/platform/http/response_presentation_handler.go -> HandleResponsePresentation` `internal/responsequery/presentation.go -> Presentation` `internal/responsequery/presentation.go -> applyPresentationAliases` `internal/responsequery/presentation.go -> normalizePresentation` `internal/responsequery/presentation.go -> presentationError`
- [INTENTIONAL_RULE] IF dashboards omitted THEN preserve saved dashboards and preferred ID. Legacy version 0 cannot erase or introduce widget layouts. Accept version 1 edits, retain unchanged full OR redacted bindings. Read removes unavailable keys, marks remapped, falls back to submitted descending UTC or overview on invalid settings, clears missing preferred choice. Repair removed widget bindings before use. `internal/responsequery/presentation.go -> Presentation` `internal/responsequery/widgets.go -> preserveLegacyWidgets` `internal/responsequery/widgets.go -> preserveUnchangedWidgets` `internal/responsequery/widgets.go -> sanitizeWidgetBindings`

### Editor

- Private picker -> create with UUID, optionally prefer, rename or delete. Deleting preferred clears preference. Save failure keeps editor open. Up to 12 dashboards with unique canonical IDs and case-insensitive unique names, preferred ID empty OR listed. Names trimmed, 1..80 runes, no control characters. Presets overview, quality, review, custom. Hidden/order <=500 each, fields <=100, distinct available keys per list. Each dashboard <=100 distinct visible fields. `web/src/components/private-dashboard-picker.tsx -> PrivateDashboardPicker` `internal/responsequery/presentation.go -> validateDashboardsPreserving` `internal/responsequery/presentation.go -> validateDashboard` `internal/responsequery/presentation.go -> Presentation`
- Empty kind OR preset requires config_version 0 with no widgets/versions. widgets requires version 1 and 1..8 widgets, <=1000 distinct known positive versions. Per widget require unique canonical UUID, trimmed control-free title 1..100 and optional description <=300 runes, span 1..3, <=12 distinct nonsensitive available fields intersecting selected versions. Bound keys <=100. No sensitive time field. Reject new remapped widgets. `internal/responsequery/widgets.go -> validateWidgetDashboard` `internal/responsequery/widgets.go -> plain`
- Metric -> no variant. total needs zero fields. Other measures need one field. Any nonsensitive field supports answered, missing, completion. Quantitative number/rating additionally support configured subset of sum, mean, median, min, max (default rating excludes sum). Category -> one nonidentifier choice/dropdown/checkboxes/rating/terms/lookup, master or option-backed short, OR ordinal number, variant bar/column/donut/pie/lollipop. Histogram -> one quantitative number with bar/column/area/line. Trend -> no fields with line/bar/area/column. Table -> >=1 field. Narrative -> optional fields. No measure except metric. Table/narrative have no variant. `internal/responsequery/widgets.go -> validateWidgetDashboard` `internal/responsequery/widgets.go -> widgetCapabilities`
- [LOCK] Widget edit -> validate before applying. Changing versions removes unavailable and sensitive keys, falls back to submitted for lost time field, marks affected widgets including trend for remapping. Query identity uses dashboard ID, versions, time field, timezone and widgets sorted by ID with type, fields and measure. Reordering, span or title alone do not change identity. PDF requires export access, nonempty widgets and neither editing nor exporting. `web/src/lib/dashboard-widgets.ts -> dashboardQueryKey` `web/src/lib/dashboard-widgets.ts -> selectDashboardVersions` `web/src/components/custom-dashboard.tsx -> CustomDashboard`

### Private aggregate request

- POST DashboardRequest -> exactly one inline definition OR dashboard_id, revision >=0, query without comparison or export_columns. Single evaluation, no rows or arbitrary scripts. 200 AggregateResult. Reject malformed definition/binding 400 INVALID_DASHBOARD, invalid UUID 400 INVALID_ID, no identity 401 UNAUTHORIZED, denied scope 403 FORBIDDEN, stale revision 409 PRESENTATION_CHANGED, candidate or encoded response >budget 422 QUERY_TOO_LARGE, unavailable 503 DASHBOARD_UNAVAILABLE. Cap request and encoded response separately at 256 KiB. `internal/platform/http/server.go -> HandleDashboardQuery` `api/custom-dashboard.openapi.json -> DashboardRequest` `internal/responsequery/widgets.go -> DashboardQuery`
- Query fields include search {text:string <=200, field:string, mode:empty/contains/exact}, date and drill_date {field:string,from:string,to:string,timezone:string <=100} inclusive dates with UTC default, reject Local. filters <=10 and independent drill each {field:string, operator:string, values:string[] <=50 of <=2000 chars}. Histogram drill uses exact rational bucket or bucket_closed. versions positive int[] <=1000, sort {field:string,direction:asc/desc}[] <=3, page int 0..1000000, limit int 0..100, review_status, time_field, option_field strings, option_search string <=200, option_offset int 0..100000. Client query also models optional review_category, review_queue and assigned_to strings. `api/custom-dashboard.openapi.json -> Query` `web/src/lib/response-query.ts -> ResponseQuery` `web/src/lib/response-query.ts -> ResponseFilter`
- Column {key:string,field_id:string,label:string,type:string,format?:string,measurement?:string,unit?:string,versions:number[],sensitive:boolean,searchable:boolean,sortable:boolean,operators:string[],filter_mode:none/checkbox/search,source:string,options?:Option[],widget_capabilities?:WidgetCapabilities}. Facet {field:string,mode:string,options:Option[],has_more:boolean,offset:int}. Option {value:string,label:string,count?:number}. Bucket {date:string,count:number}. Narrative {template:string,text:string,field?:string,base_n:number}. `web/src/lib/response-query.ts -> ResponseColumn` `web/src/lib/response-query.ts -> ResponseFacet` `web/src/lib/response-query.ts -> ResponseOption` `web/src/lib/response-query.ts -> ResponseResult`
- FieldSummary quality counts `{eligible_n:int,answered_n:int,missing_n:int,invalid_n:int,not_applicable_n:int,not_present_n:int,unknown_eligibility_n:int,unknown_timezone_n:int,unverified_lookup_n:int}`. Metrics total uses all matches. answered, missing and completion use eligible base. Single-field numeric values use answered base. Trend uses activity base. `web/src/components/custom-dashboard.tsx -> Quality` `internal/responsequery/widgets.go -> aggregateResult`
- [LOCK] Category click -> in if supported else eq. Histogram click -> use exact bounds and close only final bucket. Trend -> single day, first through last calendar day of month, or Jan 1 through Dec 31 of year. Unknown label or granularity -> no date drill. Preserve prior filter and date restrictions. `web/src/components/custom-dashboard.tsx -> WidgetView` `web/src/lib/dashboard-widgets.ts -> bucketDateRange` `internal/responsequery/widgets_test.go -> TestWidgetDrillKeepsFiltersAndExactHistogramBounds`
- Render ready, needs_remapping (base zero), empty, or query_too_large for >120 trend buckets. Completion = 100*answered/eligible with one decimal ONLY IF positive eligible. Compact table summaries omit distribution, histogram and date buckets. Unknown custom option labels -> counts only. Narrative excludes custom category text, unbound field statements and review template, max three. `internal/responsequery/widgets.go -> aggregateResult` `internal/responsequery/widgets.go -> compactSummary`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/response-analytics/dashboard-query` | session + PermResponses | — | — | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/response-analytics/dashboard-query` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/response-analytics/presentation` | session + PermResponses | — | 200 result | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/response-analytics/presentation` `internal/platform/http/response_presentation_handler.go -> HandleResponsePresentation` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/assets/{id}/response-analytics/presentation` | session + PermResponses | — | 200 result | `internal/platform/http/server.go -> PUT /api/v1/assets/{id}/response-analytics/presentation` `internal/platform/http/response_presentation_handler.go -> HandleResponsePresentation` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleResponsePresentation | 401 `UNAUTHORIZED` — Sign in to view presentation settings<br>400 `INVALID_ID` — Choose a valid Page<br>400 `INVALID_PRESENTATION` — Use valid presentation settings<br>403 `FORBIDDEN` — This private presentation is unavailable<br>409 `PRESENTATION_CHANGED` — Your presentation changed elsewhere. Reload it before saving.<br>400 `INVALID_PRESENTATION` — Some fields or settings are no longer available. Reload this Page.<br>503 `PRESENTATION_UNAVAILABLE` — Presentation settings could not be loaded or saved. Retry safely. | `internal/platform/http/response_presentation_handler.go -> HandleResponsePresentation` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Presentation` `{widget_config_version?:int, revision:int, preset:string, hidden_columns:string[], column_order:string[], fields:string[], sort:Sort[], time_field:string, timezone:string, remapped:boolean, dashboards:Dashboard[], preferred_dashboard_id:string}` `internal/responsequery/presentation.go -> Presentation`
- `Dashboard` `{kind?:string, config_version?:int, versions?:int[], widgets?:Widget[], id:string, name:string, preset:string, fields:string[], time_field:string, timezone:string, remapped:boolean}` `internal/responsequery/presentation.go -> Dashboard`
- `Widget` `{id:string, type:string, title:string, description?:string, fields:string[], measure?:string, variant?:string, span:int, remapped?:boolean}` `internal/responsequery/widgets.go -> Widget`
- `WidgetCapabilities` `{measures:string[], category:boolean, histogram:boolean}` `internal/responsequery/widgets.go -> WidgetCapabilities`
- `DashboardRequest` `{dashboard_id?:string, revision?:int, definition?:Dashboard or null, query:Query}` `internal/responsequery/widgets.go -> DashboardRequest`
- `AggregateResult` `{asset_id:string, title:string, data_as_of:timestamp, report_revision:string, completeness:string, timezone:string, total:int, search_active:boolean, available_versions:int[], columns:Column[], facets:Facet[], has_approval_versions:boolean, can_save_presentation:boolean, widgets:WidgetResult[], warnings:string[]}` `internal/responsequery/widgets.go -> AggregateResult`
- `WidgetResult` `{id:string, state:string, value?:string, unit?:string, base_n:int, summary?:FieldSummary or null, summaries?:FieldSummary[], time_series?:Bucket[], granularity?:string, narratives?:Narrative[]}` `internal/responsequery/widgets.go -> WidgetResult`

## Acceptance scenarios

- [LOCK] [RESPONSE-DASHBOARDS-001](../fixtures/response-dashboards.json) · Blank dashboard name · `internal/responsequery/presentation.go -> validateDashboard`
  - Given `{}`
  - When `{"name":""}`
  - Then `ErrInvalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-002](../fixtures/response-dashboards.json) · Picker capacity exceeded · `internal/responsequery/presentation.go -> validateDashboardsPreserving`
  - Given `{}`
  - When `{"dashboardCount":13}`
  - Then `ErrInvalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-003](../fixtures/response-dashboards.json) · Valid response metric · `internal/responsequery/widgets.go -> validateWidgetDashboard`
  - Given `{"kind":"widgets","config_version":1}`
  - When `{"type":"metric","measure":"total","fields":[],"span":3}`
  - Then `ok` · result `{"valid":true}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-004](../fixtures/response-dashboards.json) · Sensitive column blocked · `internal/responsequery/widgets.go -> widgetCapabilities`
  - Given `{"sensitive":true}`
  - When `{"type":"number","measurement":"quantitative"}`
  - Then `deny` · result `{"measures":[],"category":false,"histogram":false}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-005](../fixtures/response-dashboards.json) · Ambiguous dashboard selector · `internal/responsequery/widgets.go -> DashboardQuery`
  - Given `{}`
  - When `{"dashboard_id":"existing","definition":{}}`
  - Then `400` · result `{"code":"INVALID_DASHBOARD"}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-006](../fixtures/response-dashboards.json) · Overwrite prevented · `internal/responsequery/presentation.go -> Presentation`
  - Given `{"savedRevision":2}`
  - When `{"revision":1}`
  - Then `409` · result `{"code":"PRESENTATION_CHANGED"}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-007](../fixtures/response-dashboards.json) · Answer share · `internal/responsequery/widgets.go -> aggregateResult`
  - Given `{"answered":7,"eligible":8}`
  - When `{"measure":"completion"}`
  - Then `ready` · result `{"value":"87.5","base_n":8,"unit":"%"}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-008](../fixtures/response-dashboards.json) · Too much trend detail · `internal/responsequery/widgets.go -> aggregateResult`
  - Given `{"activityBuckets":121}`
  - When `{"type":"trend"}`
  - Then `query_too_large` · result `{"timeSeriesOmitted":true}` · effects `[]`
- [LOCK] [RESPONSE-DASHBOARDS-009](../fixtures/response-dashboards.json) · Missing authenticated principal at GET /api/v1/assets/{id}/response-analytics/presentation · `internal/platform/http/response_presentation_handler.go -> HandleResponsePresentation`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/assets/{id}/response-analytics/presentation"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/custom-dashboard.openapi.json` | Primary 1-407 | API schema · `info`, `security`, `paths` |
| `api/response-presentation.openapi.json` | Primary 1-394 | API schema · `info`, `security`, `paths` |
| `internal/platform/db/widget_upgrade_integration_test.go` | Primary 1-39 | Go checks · `TestUpgradeFrom38PreservesPrivatePreferencesAndGuardsLegacyWrites` |
| `internal/platform/http/response_presentation_handler.go` | Primary 1-48 | HTTP handling · `SubmissionHandler.HandleResponsePresentation` |
| `internal/platform/http/server.go` | Primary 359, 364-365 | HTTP handling · `POST /api/v1/assets/{id}/response-analytics/dashboard-query`, `GET /api/v1/assets/{id}/response-analytics/presentation`, `PUT /api/v1/assets/{id}/response-analytics/presentation` |
| `internal/responsequery/presentation.go` | Primary 1-396 | Domain rules · `presentationError`, `Presentation`, `Dashboard` |
| `internal/responsequery/presentation_test.go` | Primary 1-68 | Go checks · `TestPrivateDashboardValidation` |
| `internal/responsequery/widgets.go` | Primary 1-588 | Domain rules · `Widget`, `ValidateBackupWidgets`, `validateDashboardRead` |
| `internal/responsequery/widgets_performance_test.go` | Primary 1-103 | Go checks · `TestSQLWidgetDashboardBoundedPerformance`, `widgetLoadTrace`, `widgetLoadTrace.TraceQueryStart` |
| `internal/responsequery/widgets_sql_test.go` | Primary 1-91 | Go checks · `TestSQLWidgetDashboardLifecycleSnapshotAndPermissions` |
| `internal/responsequery/widgets_test.go` | Primary 1-273 | Go checks · `TestWidgetDashboardValidationAndPrivacy`, `TestWidgetDrillKeepsFiltersAndExactHistogramBounds`, `TestLegacyClientCannotEraseWidgetDefinitions` |
| `migrations/000001_initial_schema.up.sql` | Primary 826-840 | Schema change · `response_presentations` |
| `web/src/components/custom-dashboard.css` | Primary 1-13 | Layout · `.custom-dashboard`, `.custom-dashboard-editor`, `.custom-dashboard-grid` |
| `web/src/components/custom-dashboard.tsx` | Primary 1-92 | User actions · `Props`, `CustomDashboard`, `widgetPalette` |
| `web/src/components/page-response-insights.tsx` | Primary 1478-1582 | User actions · page response insights |
| `web/src/components/private-dashboard-picker.tsx` | Primary 1-41 | User actions · `Props`, `PrivateDashboardPicker`, `CURRENT` |
| `web/src/components/private-publish-dialog.tsx` | Primary 1-90 | User actions · `collectLibraryAssetIDs`, `findPrivateLibraryAssets`, `PrivateAssetPublishDialog` |
| `web/src/lib/dashboard-widgets.ts` | Primary 1-57 | Client rules · `widgetTypes`, `measureLabels`, `suggestedWidgets` |
| `web/src/lib/go-api.ts` | Primary 169-173 · Context (response-comparison) 166-168, 174-175 | Client API · `queryGoDashboard`, `queryGoResponses`, `GoResponseOverview` |
| `web/src/lib/response-query.ts` | Primary 34-40 · Context (response-comparison) 1-18, 20-33, 41-45 | Client rules · `DashboardWidget`, `WidgetCapabilities`, `ResponseDashboard` |
| `web/tests/backend/custom-dashboard.spec.ts` | Primary 1-68 | Browser scenarios · `dashboard query contracts, limits, stale revisions and sample preview fail closed`, `fields`, `errors` |
| `web/tests/dashboard-widgets.test.ts` | Primary 1-14 | Client checks · `suggested widgets use supported field capabilities and no example values`, `widgets reject incompatible measures, unavailable fields and missing table bindings`, `query identity changes with data binding but ignores layout/title changes` |

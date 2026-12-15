# Versioned response queries and private projections

Analytics & reports · stage 7 · 17 files · 2895 LOC (2383 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-filters](response-filters.md), [response-privacy](response-privacy.md)

## Behavior and critical flows [LOCK]

- [LOCK] Analytics picker -> require responses AND pages AND page type AND (super admin OR no project ID OR assigned project). Unless all projects requested, restrict to active project or all. POST query with Page UUID. Read-only exemption ONLY for exact POST paths with UUID and query or dashboard-query. Reject malformed ID, missing auth, unknown JSON fields, trailing objects or >64 KiB. `web/src/lib/analytics-access.ts -> canReachAnalyticsPage` `internal/platform/http/response_query_handler.go -> isReadOnlyResponseQuery` `internal/platform/http/response_query_handler.go -> HandleResponseQuery`
- [LOCK] Recheck nonzero user, workspace and Page IDs, valid matching unexpired unrevoked session IF supplied, active member AND user, active Page in same workspace, draft, unarchived project, pages enabled AND (super_admin OR responses) AND (admin OR super_admin OR matching project membership). Deny with 403 FORBIDDEN. Export adds export OR super_admin and excludes sample workspaces. AllRows is internal AND export-only. Reauthorize delivery after transaction commit. `internal/responsequery/source.go -> Query` `internal/responsequery/model.go -> Query`
- [LOCK] Acquire slot from max(4, CPU count) pool. Read-only repeatable-read snapshot -> actor rights, current settings, historical fields, settings, responses and discussion counts -> evaluate -> commit -> authorize delivery. Saturation, missing pool, malformed snapshots and unavailable results -> 503 RESPONSE_QUERY_UNAVAILABLE. Show retry. NEVER substitute zero. `internal/responsequery/source.go -> NewService` `internal/responsequery/source.go -> Query` `internal/platform/http/response_query_handler.go -> HandleResponseQuery`

### Budgets and catalog

- Invalid -> 400 INVALID_QUERY. Each versions list <=1000 published positive numbers (empty = all), each search <=800 bytes AND 200 runes, option_offset 0..100000, page 0..1000000, limit 0..100, <=10 distinct filters, <=3 distinct asc/desc sorts and <=500 distinct visible export keys. Default page 1, size 20, submitted desc, UTC. Date bounds inclusive calendar days in reporting zone. AND search, filters, workflow, date and extra drills. `internal/responsequery/source.go -> Query` `internal/responsequery/catalog.go -> catalog` `internal/responsequery/filter.go -> prepare` `internal/responsequery/filter.go -> matches`
- Candidate scope = workspace + asset + selected versions. Without comparison, push submitted range AND receipt search when applicable. With comparison load union versions OR all IF either list empty. Reject >250000 records OR >500 budget columns OR rows*columns >500000 OR raw answers >64 MiB with 422 QUERY_TOO_LARGE. Narrow submitted dates or versions. `internal/responsequery/source.go -> Query` `internal/platform/http/response_query_handler.go -> HandleResponseQuery`
- Column key = asset UUID + ':' + field ID + ':' + lowercase hex of first eight SHA256 bytes over JSON field identity. Clear label, description, placeholder, default, searchable, branching and condition, required except terms, option list values for choice/dropdown/checkboxes. Group equal identities across versions. Exclude content and any PIN ID. Mark sensitivity across draft AND all versions, expose ONLY with sensitive OR super_admin. For reference options require master feature AND (master OR super_admin) AND available nonhidden reference. `internal/responsequery/catalog.go -> columnIdentity` `internal/responsequery/catalog.go -> columnKey` `internal/responsequery/catalog.go -> catalog` `internal/responsequery/source.go -> Query`
- Each visible column offers empty, not_empty, not_applicable, not_present, invalid. Choice or dropdown -> in, none. Checkboxes add any, all. Lookup adds in, eq. Quantitative or date -> eq, gte, lte, between. Nonidentifier number adds bucket, bucket_closed. File -> has_file, no_file. Terms -> eq. Text or identifiers -> eq, contains, starts_with. Derived master categories also in. Disable search on file/terms and sort on file/checkboxes. `internal/responsequery/catalog.go -> catalog`
- [LOCK] Derived master category -> nonsensitive short text, nonidentifier, with lookup field and column, bound to nonsensitive lookup with master ID and pinned version >=1. Exclude empty or personal column names after trimming and lowercasing. Deny list = full name, student name, name, nama, nama lengkap, email, e-mail, phone, telepon, no hp, nomor hp, whatsapp, nik, nim, nip, student id, employee id, id, address, alamat. `internal/responsequery/catalog.go -> resolveDerivedMasterField` `internal/responsequery/catalog.go -> isPersonalLookupColumn` `internal/responsequery/catalog.go -> isMasterDatasetCategoryField`

### Output and navigation

- For each row resolve active branches against its published schema. Protected eligibility -> unknown. Keep unknown historical workflow distinct from disabled. IF published approval known AND enabled THEN derive effective status label/category from current workflow. Enable review ONLY IF approval feature AND current approval AND approval right AND nonsample workspace. Actor assignment keys include active officer linked by user ID OR, IF unlinked, case-insensitive email. `internal/responsequery/engine.go -> Evaluate` `internal/responsequery/source.go -> Query`
- [LOCK] policy_version = response-query-v1. List all available published versions descending. For matched rows, increment unknown_workflow_n for unknown approval policy. Only applicable reviews contribute to approval_scope_n and status counts. aging_pending_n counts pending-category submissions strictly earlier than data_as_of minus 24 hours. Activity base counts matches with usable time values, grouped by date in reporting zone. `internal/responsequery/engine.go -> Evaluate`
- Compute summaries over all matches except sensitive fields. Facet counts ignore only the facet's own ordinary filter, retaining independent drill. Deduplicate options -> checkbox for <20 complete options, ELSE searchable. Return up to 19 or 10 respectively. Apply option offset for search and expose more. Use paged reference options when needed. `internal/responsequery/catalog.go -> applyColumnOptions` `internal/responsequery/engine.go -> Evaluate` `internal/responsequery/filter.go -> matches`
- Sort by requested keys -> answered first regardless of direction -> other states ascending by name -> row ID ascending tie-breaker. Slice from min(total,(page-1)*limit) through min(total,start+limit) exclusive. query_fingerprint = HMAC-SHA256 hex over asset, actor, sensitive and master flags and query. report_revision signs response-query-v1, columns and normalized candidate rows before paging. `internal/responsequery/engine.go -> Evaluate` `internal/responsequery/engine.go -> digest` `internal/responsequery/engine.go -> revisionDigest`
- Comparison -> reuse main date field, zone, filters and search. Replace date bounds and versions. Clear export, option paging and nested comparison. Missing ordinary filter/search/date key -> incompatible with reason. ELSE evaluate once, expose only totals, summaries and revision, combine revisions, suppress effects on overlapping dates AND versions. `internal/responsequery/source.go -> Query`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/response-analytics/query` | session + PermResponses | Query | 200 result | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/response-analytics/query` `internal/platform/http/response_query_handler.go -> HandleResponseQuery` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleResponseQuery | 401 `UNAUTHORIZED` — Sign in to view responses<br>400 `INVALID_ID` — Choose a valid Page<br>400 `INVALID_QUERY` — Use a valid response query<br>403 `FORBIDDEN` — You no longer have access to this Page<br>400 `INVALID_QUERY` — invalid query<br>422 `QUERY_TOO_LARGE` — query too large<br>503 `RESPONSE_QUERY_UNAVAILABLE` — Responses could not be loaded. Retry; no empty result has been substituted. | `internal/platform/http/response_query_handler.go -> HandleResponseQuery` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Option` `{value:string, label:string, count?:int or null}` `internal/responsequery/model.go -> Option`
- `Query` `{review_category?:string, review_queue?:string, assigned_to?:string, drill?:Filter or null, drill_date?:DateRange or null, export_columns?:string[], comparison?:ComparisonQuery or null, review_status?:string, versions?:int[], search:Search, date:DateRange, filters:Filter[], sort:Sort[], page:int, limit:int, time_field?:string, option_field?:string, option_search?:string, option_offset?:int}` `internal/responsequery/model.go -> Query`
- `ComparisonQuery` `{date:DateRange, versions?:int[]}` `internal/responsequery/model.go -> ComparisonQuery`
- `ComparisonResult` `{state:string, reason?:string, total:int, date:DateRange, versions:int[], field_summaries:FieldSummary[], report_revision?:string, overlap?:boolean, overlap_reason?:string, effects?:ComparisonEffect[]}` `internal/responsequery/model.go -> ComparisonResult`
- `ComparisonEffect` `{key:string, label:string, kind:string, state:string, reason?:string, unit?:string, current_base_n:int, comparison_base_n:int, current_mean?:string, comparison_mean?:string, pooled_mean?:string, mean_difference?:string, options?:ComparisonOptionEffect[], options_truncated?:boolean}` `internal/responsequery/model.go -> ComparisonEffect`
- `ComparisonOptionEffect` `{value:string, label:string, current_count:int, comparison_count:int, current_rate?:string, comparison_rate?:string, difference_points?:string, relative_risk?:string, state:string, reason?:string}` `internal/responsequery/model.go -> ComparisonOptionEffect`
- `Search` `{text:string, field:string, mode:string}` `internal/responsequery/model.go -> Search`
- `DateRange` `{field:string, from:string, to:string, timezone:string}` `internal/responsequery/model.go -> DateRange`
- `Filter` `{field:string, operator:string, values:string[]}` `internal/responsequery/model.go -> Filter`
- `Sort` `{field:string, direction:string}` `internal/responsequery/model.go -> Sort`
- `Column` `{widget_capabilities?:WidgetCapabilities or null, key:string, field_id:string, label:string, type:string, format?:string, measurement?:string, unit?:string, versions:int[], sensitive:boolean, searchable:boolean, sortable:boolean, operators:string[], filter_mode:string, source:string, options?:Option[]}` `internal/responsequery/model.go -> Column`
- `Cell` `{state:string, value?:any, display?:string}` `internal/responsequery/model.go -> Cell`
- `Row` `{summary_mode?:string, summary_keys?:string[], review_revision:int64, review_stage:string, review_label:string, review_category:string, id:string, receipt:string, submitted_at:timestamp, version:int, review_applicable:boolean, review_status?:string, review_actions_allowed:boolean, review_policy_unknown:boolean, assigned_officer_id?:string, assigned_officer_name?:string, assigned_officer_email?:string, discussion_count?:int, discussion_unread?:int, is_sample:boolean, cells:map[string]Cell}` `internal/responsequery/model.go -> Row`
- `FieldSummary` `{unlisted_selections_n?:int, precision:int, histogram?:HistogramBucket[], date_buckets?:Bucket[], date_granularity?:string, key:string, eligible_n:int, answered_n:int, missing_n:int, invalid_n:int, not_applicable_n:int, not_present_n:int, unknown_eligibility_n:int, unknown_timezone_n:int, unverified_lookup_n:int, distribution?:Option[], mean?:string, median?:string, minimum?:string, maximum?:string, sum?:string, unit?:string, distribution_truncated:boolean, other_selections_n:int}` `internal/responsequery/model.go -> FieldSummary`
- `HistogramBucket` `{label:string, lower:string, upper:string, count:int, last:boolean}` `internal/responsequery/model.go -> HistogramBucket`
- `Bucket` `{date:string, count:int}` `internal/responsequery/model.go -> Bucket`
- `Narrative` `{template:string, text:string, field?:string, base_n:int}` `internal/responsequery/model.go -> Narrative`
- `Facet` `{field:string, mode:string, options:Option[], has_more:boolean, offset:int}` `internal/responsequery/model.go -> Facet`
- `Result` `{workflow_statuses:WorkflowStatus[], aging_pending_n:int, unknown_workflow_n:int, policy_version:string, generated_at:timestamp, project_id:string, search_active:boolean, available_versions:int[], comparison?:ComparisonResult or null, has_approval_versions:boolean, activity_granularity:string, activity_base_n:int, asset_id:string, title:string, data_as_of:timestamp, report_revision:string, query_fingerprint:string, completeness:string, timezone:string, columns:Column[], rows:Row[], total:int, page:int, limit:int, approval_scope_n:int, review_statuses:map[string]int, field_summaries:FieldSummary[], time_series:Bucket[], narratives:Narrative[], facets:Facet[], warnings:string[], can_save_presentation:boolean}` `internal/responsequery/model.go -> Result`

## Acceptance scenarios

- [LOCK] [RESPONSE-QUERY-001](../fixtures/response-query.json) · Sign-in gate · `internal/platform/http/response_query_handler.go -> HandleResponseQuery`
  - Given `{"authenticated":false}`
  - When `{"query":{}}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [RESPONSE-QUERY-002](../fixtures/response-query.json) · Unknown key · `internal/platform/http/response_query_handler.go -> HandleResponseQuery`
  - Given `{"authenticated":true}`
  - When `{"unknown":true}`
  - Then `400` · result `{"code":"INVALID_QUERY"}` · effects `[]`
- [LOCK] [RESPONSE-QUERY-003](../fixtures/response-query.json) · Project outside membership · `internal/responsequery/source.go -> Query`
  - Given `{"role":"custom","permissions":["responses"],"assigned":[]}`
  - When `{"project":"P"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [RESPONSE-QUERY-004](../fixtures/response-query.json) · Column budget crossed · `internal/responsequery/source.go -> Query`
  - Given `{"columns":50,"records":10001}`
  - When `{"versions":[1]}`
  - Then `422` · result `{"code":"QUERY_TOO_LARGE"}` · effects `[]`
- [LOCK] [RESPONSE-QUERY-005](../fixtures/response-query.json) · Search starts at twenty · `internal/responsequery/catalog.go -> applyColumnOptions`
  - Given `{"more":false}`
  - When `{"distinctOptions":20}`
  - Then `ok` · result `{"filter_mode":"search"}` · effects `[]`
- [LOCK] [RESPONSE-QUERY-006](../fixtures/response-query.json) · Beyond last page · `internal/responsequery/engine.go -> Evaluate`
  - Given `{"matched":7}`
  - When `{"page":2,"limit":10}`
  - Then `200` · result `{"total":7,"rows":[]}` · effects `[]`
- [LOCK] [RESPONSE-QUERY-007](../fixtures/response-query.json) · Filter absent from comparison version · `internal/responsequery/source.go -> Query`
  - Given `{"primaryKeys":["a"],"secondaryKeys":["b"]}`
  - When `{"filters":[{"field":"a","operator":"empty","values":[]}]}`
  - Then `200` · result `{"comparison":{"state":"incompatible"}}` · effects `[]`
- [LOCK] [RESPONSE-QUERY-008](../fixtures/response-query.json) · Malformed identifier at POST /api/v1/assets/{id}/response-analytics/query · `internal/platform/http/response_query_handler.go -> HandleResponseQuery`
  - Given `{"access":"authorized"}`
  - When `{"operation":"POST /api/v1/assets/{id}/response-analytics/query","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/response_query_handler.go` | Primary 1-99 | HTTP handling · `SubmissionHandler.SetResponseQueries`, `isReadOnlyResponseQuery`, `SubmissionHandler.HandleDashboardQuery` |
| `internal/platform/http/response_query_handler_test.go` | Primary 1-37 | Go checks · `TestReadOnlyResponseQueryExemptionIsExact`, `TestReadOnlyWidgetQueryExemptionIsExact` |
| `internal/platform/http/server.go` | Primary 358 | HTTP handling · `POST /api/v1/assets/{id}/response-analytics/query` |
| `internal/responsequery/catalog.go` | Primary 1-286 | Domain rules · `referenceKey`, `derivedReferenceKey`, `isPersonalLookupColumn` |
| `internal/responsequery/engine.go` | Primary 1-409 | Domain rules · `digest`, `revisionDigest`, `Evaluate` |
| `internal/responsequery/engine_test.go` | Primary 1-615 | Go checks · `TestTypedSortRangeAndPrivacy`, `TestDateBoundaryAndSearchFullSet`, `TestCheckboxFacetsAndHistoricalIdentity` |
| `internal/responsequery/model.go` | Primary 1-297 | Domain rules · `Actor`, `Schema`, `Snapshot` |
| `internal/responsequery/race_disabled_test.go` | Primary 1-5 | Go checks · `raceInstrumented` |
| `internal/responsequery/race_enabled_test.go` | Primary 1-5 | Go checks · `raceInstrumented` |
| `internal/responsequery/remediation_test.go` | Primary 1-27 | Go checks · `TestReview2110CustomOtherMatchesSubmissionValidation` |
| `internal/responsequery/source.go` | Primary 1-562 | Domain rules · `Service`, `Service.SetApplicantLinks`, `NewService` |
| `internal/responsequery/source_key_test.go` | Primary 1-27 | Go checks · `TestNewServiceSharedSecretDerivesDeterministicKey` |
| `internal/responsequery/source_test.go` | Primary 1-13 | Go checks · `TestNewService_SlotCapacity` |
| `internal/responsequery/filter.go` | Context (response-filters) 1-449 | Domain rules · `invalid`, `prepared`, `prepare` |
| `web/src/lib/analytics-access.ts` | Context (response-comparison) 1-21 | Client rules · `AnalyticsAccessContext`, `canReachAnalyticsPage` |
| `web/src/lib/go-api.ts` | Context (response-comparison) 166-168, 174-175 | Client API · `queryGoResponses`, `GoResponseOverview`, `getGoResponseOverview` |
| `web/src/lib/response-query.ts` | Context (response-comparison) 1-18, 20-33, 41-45 | Client rules · `ResponseQuery`, `ResponseFilter`, `ResponseOption` |

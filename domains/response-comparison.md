# Comparing response periods, versions and groups

Analytics & reports · stage 7 · 11 files · 2884 LOC (1806 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-query](response-query.md)

## Behavior and critical flows [LOCK]

- [LOCK] Signed-in viewer requires responses AND pages enabled AND Page in allowed and active project scope (all projects selection expands active scope). Picker allows super administrator or assigned or projectless Page subject to active scope. Missing responses -> restricted. Scoped Page inaccessible -> unavailable. Reconcile selections on account/project change -> retain reachable IDs OR default first, cap MAX_COMPARE_PAGES. Extra selection -> toast. Each panel has separate totals. `web/src/lib/analytics-access.ts -> canReachAnalyticsPage` `web/src/components/page-response-insights.tsx -> PageResponseInsights`
- Questions -> Compare periods or versions -> choose comparison start/end and versions -> Apply comparison -> POST JSON Query including optional comparison to `/api/v1/assets/{id}/response-analytics/query`. Require session AND PermResponses. Reject invalid UUID 400 INVALID_ID, absent identity 401 UNAUTHORIZED, malformed or unknown fields/trailing data/body >64 KiB 400 INVALID_QUERY, lost access 403 FORBIDDEN, over budget 422 QUERY_TOO_LARGE, other failures 503 RESPONSE_QUERY_UNAVAILABLE. Switching dashboard resets comparison. `web/tests/backend/comparison-v2.spec.ts -> comparison` `web/src/components/page-response-insights.tsx -> PageResponsePanel` `web/src/lib/go-api.ts -> queryGoResponses` `internal/platform/http/server.go -> PermResponses` `internal/platform/http/response_query_handler.go -> HandleResponseQuery`
- Facet opens on applied draft, default in. Search <=200 characters and reset offset. Disable apply while loading, failed OR outside 1..50 values. Cancel discards, clear removes. Field filter -> unary uses no values, between requires two, remaining require one. `web/src/components/page-response-insights.tsx -> FacetFilter` `web/src/components/page-response-insights.tsx -> FieldFilter`
- [LOCK] IF comparison state differs from available THEN display reason. ELSE report current and comparison response counts with open date endpoints, difference = current - comparison, percent = 100*difference/comparison to one decimal ONLY IF comparison nonzero. Match questions by key and expand answered/eligible bases for each. NEVER infer unique persons, significance or causation. `web/src/components/page-response-insights.tsx -> ComparisonSummary`
- [INTENTIONAL_RULE] Inclusive dates AND versions intersecting (empty versions = all) -> hide effect measures while keeping totals. Else ignore sensitive or unpaired fields. IF either answered base <20 suppress measures. Number or rating -> decimal mean difference = current - comparison, pooled mean = sum of sums / total answers with max precision or default 4. `internal/responsequery/compare.go -> comparisonWindowOverlap` `internal/responsequery/compare.go -> buildComparisonEffects` `internal/responsequery/compare.go -> numericComparisonEffect` `web/src/components/page-response-insights.tsx -> ComparisonSummary`
- Single-choice, dropdown, terms, lookup and master/option-list short fields -> union values sorted by descending max count then value, at most 12. Suppress option IF count OR complement <5 on either side. Display counts, rates = 100*count/answered to 1 decimal, signed rate difference in points and current/comparison ratio to 2 decimals. Announce truncation and list up to four suppressed labels plus remaining count. `internal/responsequery/compare.go -> categoryComparisonEffect` `web/src/components/page-response-insights.tsx -> ComparisonSummary`

### Pivot controls

- Select row category, optional split (including review), count/percent/sum/mean and horizontal bars, columns, donut or matrix. Offer numeric fields excluding identifiers and ordinal numbers plus ratings. Changing columns restores available defaults. Quick filter or download PNG. `web/src/components/page-response-insights.tsx -> CrossTabPivotExplorer`
- IF no split AND count/percent AND distribution available THEN sort distribution by descending count then label and use answered base or sum of counts. ELSE initialize known options at zero -> loop supplied rows -> skip unanswered grouping or invalid numeric measure -> expand multi-values and splits -> sum and count each -> mean = sum/count or zero -> retain first 6 split values and 12 largest groups, tie by label. Group share = 100*group total / displayed group totals, zero when denominator nonpositive. Empty groups -> empty message. Nonempty zero total -> preview. `web/src/components/page-response-insights.tsx -> CrossTabPivotExplorer`

- [LOCK] Comparison permits at most 5 pages. Reconciliation keeps at most five retained accessible IDs, falling back to the first accessible page when none remain. At five selections a sixth addition is rejected. `web/src/components/page-response-insights.tsx -> MAX_COMPARE_PAGES`

### Wire fields [LOCK]

- `Option { value:string, label:string, count?:int or null }` `internal/responsequery/model.go -> Option`
- `Query { review_category?:string, review_queue?:string, assigned_to?:string, drill?:Filter or null, drill_date?:DateRange or null, export_columns?:string[], comparison?:ComparisonQuery or null, review_status?:string, versions?:int[], search:Search, date:DateRange, filters:Filter[], sort:Sort[], page:int, limit:int, time_field?:string, option_field?:string, option_search?:string, option_offset?:int }` `internal/responsequery/model.go -> Query`
- `ComparisonQuery { date:DateRange, versions?:int[] }` `internal/responsequery/model.go -> ComparisonQuery`
- `ComparisonResult { state:string, reason?:string, total:int, date:DateRange, versions:int[], field_summaries:FieldSummary[], report_revision?:string, overlap?:boolean, overlap_reason?:string, effects?:ComparisonEffect[] }` `internal/responsequery/model.go -> ComparisonResult`
- `ComparisonEffect { key:string, label:string, kind:string, state:string, reason?:string, unit?:string, current_base_n:int, comparison_base_n:int, current_mean?:string, comparison_mean?:string, pooled_mean?:string, mean_difference?:string, options?:ComparisonOptionEffect[], options_truncated?:boolean }` `internal/responsequery/model.go -> ComparisonEffect`
- `ComparisonOptionEffect { value:string, label:string, current_count:int, comparison_count:int, current_rate?:string, comparison_rate?:string, difference_points?:string, relative_risk?:string, state:string, reason?:string }` `internal/responsequery/model.go -> ComparisonOptionEffect`
- `Search { text:string, field:string, mode:string }` `internal/responsequery/model.go -> Search`
- `DateRange { field:string, from:string, to:string, timezone:string }` `internal/responsequery/model.go -> DateRange`
- `Filter { field:string, operator:string, values:string[] }` `internal/responsequery/model.go -> Filter`
- `Sort { field:string, direction:string }` `internal/responsequery/model.go -> Sort`
- `Column { widget_capabilities?:WidgetCapabilities or null, key:string, field_id:string, label:string, type:string, format?:string, measurement?:string, unit?:string, versions:int[], sensitive:boolean, searchable:boolean, sortable:boolean, operators:string[], filter_mode:string, source:string, options?:Option[] }` `internal/responsequery/model.go -> Column`
- `Cell { state:string, value?:any, display?:string }` `internal/responsequery/model.go -> Cell`
- `Row { summary_mode?:string, summary_keys?:string[], review_revision:int64, review_stage:string, review_label:string, review_category:string, id:string, receipt:string, submitted_at:timestamp, version:int, review_applicable:boolean, review_status?:string, review_actions_allowed:boolean, review_policy_unknown:boolean, assigned_officer_id?:string, assigned_officer_name?:string, assigned_officer_email?:string, discussion_count?:int, discussion_unread?:int, is_sample:boolean, cells:map[string]Cell }` `internal/responsequery/model.go -> Row`
- `FieldSummary { unlisted_selections_n?:int, precision:int, histogram?:HistogramBucket[], date_buckets?:Bucket[], date_granularity?:string, key:string, eligible_n:int, answered_n:int, missing_n:int, invalid_n:int, not_applicable_n:int, not_present_n:int, unknown_eligibility_n:int, unknown_timezone_n:int, unverified_lookup_n:int, distribution?:Option[], mean?:string, median?:string, minimum?:string, maximum?:string, sum?:string, unit?:string, distribution_truncated:boolean, other_selections_n:int }` `internal/responsequery/model.go -> FieldSummary`
- `HistogramBucket { label:string, lower:string, upper:string, count:int, last:boolean }` `internal/responsequery/model.go -> HistogramBucket`
- `Bucket { date:string, count:int }` `internal/responsequery/model.go -> Bucket`
- `Narrative { template:string, text:string, field?:string, base_n:int }` `internal/responsequery/model.go -> Narrative`
- `Facet { field:string, mode:string, options:Option[], has_more:boolean, offset:int }` `internal/responsequery/model.go -> Facet`
- `Result { workflow_statuses:WorkflowStatus[], aging_pending_n:int, unknown_workflow_n:int, policy_version:string, generated_at:timestamp, project_id:string, search_active:boolean, available_versions:int[], comparison?:ComparisonResult or null, has_approval_versions:boolean, activity_granularity:string, activity_base_n:int, asset_id:string, title:string, data_as_of:timestamp, report_revision:string, query_fingerprint:string, completeness:string, timezone:string, columns:Column[], rows:Row[], total:int, page:int, limit:int, approval_scope_n:int, review_statuses:map[string]int, field_summaries:FieldSummary[], time_series:Bucket[], narratives:Narrative[], facets:Facet[], warnings:string[], can_save_presentation:boolean }` `internal/responsequery/model.go -> Result`

## Owner decisions

- [LEGACY_QUIRK] The pivot extracts the measure column from the second colon-separated component while the choices use field keys. Confirm handling of composite column keys before reproducing numeric aggregation. `web/src/components/page-response-insights.tsx -> CrossTabPivotExplorer`

## Acceptance scenarios

- [LOCK] [RESPONSE-COMPARISON-001](../fixtures/response-comparison.json) · Page picker denied · `web/src/lib/analytics-access.ts -> canReachAnalyticsPage`
  - Given `{"canResponses":false,"pagesEnabled":true}`
  - When `{"type":"page"}`
  - Then `deny` · result `{"visible":false}` · effects `[]`
- [LOCK] [RESPONSE-COMPARISON-002](../fixtures/response-comparison.json) · Active assignment · `web/src/lib/analytics-access.ts -> canReachAnalyticsPage`
  - Given `{"canResponses":true,"pagesEnabled":true,"projectIds":["P"],"activeProject":"P"}`
  - When `{"type":"page","projectId":"P"}`
  - Then `allow` · result `{"visible":true}` · effects `[]`
- [LOCK] [RESPONSE-COMPARISON-003](../fixtures/response-comparison.json) · Malformed page ID · `internal/platform/http/response_query_handler.go -> HandleResponseQuery`
  - Given `{"authenticated":true}`
  - When `{"id":"bad"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`
- [LOCK] [RESPONSE-COMPARISON-004](../fixtures/response-comparison.json) · Unknown comparison base · `web/src/components/page-response-insights.tsx -> ComparisonSummary`
  - Given `{"current":7}`
  - When `{"comparison":{"state":"available","total":0}}`
  - Then `available` · result `{"difference":7,"percentageAvailable":false}` · effects `[]`
- [LOCK] [RESPONSE-COMPARISON-005](../fixtures/response-comparison.json) · Touching endpoints share a day · `internal/responsequery/compare.go -> comparisonWindowOverlap`
  - Given `{"versions":[1]}`
  - When `{"primary":{"to":"2026-11-01"},"secondary":{"from":"2026-11-01"}}`
  - Then `overlap` · result `{"effectsVisible":false}` · effects `[]`
- [LOCK] [RESPONSE-COMPARISON-006](../fixtures/response-comparison.json) · Complement privacy · `internal/responsequery/compare.go -> categoryComparisonEffect`
  - Given `{"answered":[20,25]}`
  - When `{"counts":[16,10]}`
  - Then `suppressed` · result `{"ratesVisible":false}` · effects `[]`
- [LOCK] [RESPONSE-COMPARISON-007](../fixtures/response-comparison.json) · Share difference · `internal/responsequery/compare.go -> categoryComparisonEffect`
  - Given `{"answered":[30,25]}`
  - When `{"counts":[20,10]}`
  - Then `available` · result `{"current_rate":"66.7","comparison_rate":"40.0","difference_points":"+26.7","relative_risk":"1.67"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/components/page-response-insights.tsx` | Primary 1-91, 266-390, 398-881, 925-1477, 1968-2346, 2492-2516, 3192-3235 | User actions · `chartPalette`, `PageResponseInsights`, `CustomDashboard` |
| `web/src/lib/analytics-access.ts` | Primary 1-21 | Client rules · `AnalyticsAccessContext`, `canReachAnalyticsPage` |
| `web/src/lib/go-api.ts` | Primary 166-168, 174-175 | Client API · `queryGoResponses`, `GoResponseOverview`, `getGoResponseOverview` |
| `web/src/lib/response-query.ts` | Primary 1-18, 20-33, 41-45 | Client rules · `ResponseQuery`, `ResponseFilter`, `ResponseOption` |
| `web/tests/backend/comparison-v2.spec.ts` | Primary 1-32 | Browser scenarios · `comparison v2 hides overlapping effects and renders pooled/category measures`, `errors`, `fields` |
| `web/tests/response-display.test.ts` | Primary 1-10 | Client checks · `master option labels retain distinct leading-zero keys; ordinary options keep their labels` |
| `internal/platform/http/response_query_handler.go` | Context (response-query) 1-99 | HTTP handling · `SubmissionHandler.SetResponseQueries`, `isReadOnlyResponseQuery`, `SubmissionHandler.HandleDashboardQuery` |
| `internal/platform/http/server.go` | Context (response-query) 358 | HTTP handling · `POST /api/v1/assets/{id}/response-analytics/query` |
| `internal/responsequery/compare.go` | Context (response-filters) 1-272 | Domain rules · `comparisonWindowOverlap`, `dateRangesOverlap`, `versionSetsOverlap` |
| `internal/responsequery/engine.go` | Context (response-query) 1-409 | Domain rules · `digest`, `revisionDigest`, `Evaluate` |
| `internal/responsequery/model.go` | Context (response-query) 1-297 | Domain rules · `Actor`, `Schema`, `Snapshot` |

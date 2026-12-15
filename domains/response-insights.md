# Workspace activity and question statistics

Analytics & reports · stage 7 · 18 files · 2956 LOC (2658 primary) · 1 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-query](response-query.md)

## Behavior and critical flows [LOCK]

- [LOCK] Signed-in analyst with responses -> choose project and reporting period -> GET overview. Optional project_id UUID (nil = all permitted), days integer 7, 30 or 90 (missing or unparsable -> 30), timezone loadable name default UTC. Missing actor -> 401 UNAUTHORIZED. Invalid UUID -> 400 INVALID_PROJECT. Service failures -> 503 OVERVIEW_UNAVAILABLE. Retry instead of replacing data with examples. `internal/platform/http/server.go -> PermResponses` `internal/platform/http/response_overview_handler.go -> HandleResponseOverview` `internal/responsequery/overview.go -> Overview` `web/src/views/analytics.tsx -> AnalyticsSurface`
- [LOCK] Within 15 seconds verify active user AND workspace membership AND (responses OR super_admin), valid matching live session IF present. Limit to active assets in unarchived projects, requested scope, and assigned projects UNLESS admin or super_admin. Feature gates by asset type pages, microsites, links default enabled. `internal/responsequery/overview.go -> Overview`
- All-time page totals include zero-response Pages. Pending = status pending OR draft status category pending, AND approval true in both historical snapshot and draft AND enabled feature. Expose actionable counts ONLY IF (approve OR super_admin) AND workspace is nonsample. Activity dates use requested zone from today minus (2*days - 1) days -> group views, redirects as clicks and submissions by date. Ignore fixture traffic UNLESS sample workspace. `internal/responsequery/overview.go -> Overview`

### Question view

- [LOCK] Page settings accept absent response summary, all, selected with unique nonblank field IDs or empty selection. Reject unknown mode, duplicate or blank IDs. Analysis editor for number/rating, categorical and temporal types -> unspecified clears settings. Quantitative defaults sum, mean, median, min, max and currency unit IF USD/IDR. Others default count. Narrative opt-in defaults false. `internal/asset/response_summary_test.go -> TestResponseSummaryValidation` `web/src/components/field-analysis-settings.tsx -> FieldAnalysisSettings`
- For each projected cell -> eligible = answered + missing + invalid + unknown_timezone + unverified_lookup. not_present increments both not_present and not_applicable. Remaining uncertain states -> unknown. ONLY answered contributes values. Identifier measurement stops after quality counts. Normalize ordinal numeric keys to exact finite decimal spelling. Count each selected category, include rating levels 1..5 and terms Yes/No. More than 19 distribution entries -> retain top 19, accumulate unlisted selections, mark truncated. Sort ordinal numbers numerically. `internal/responsequery/engine.go -> summarize`
- Sort exact numeric answers. Emit ONLY configured aggregates. Default ratings -> mean, median, min and max. Quantitative adds sum. Mean = total/n, even median = mean of central pair. Precision explicit override else USD/IDR/rating 2 else 4. For quantitative values use k=min(10,ceil(log2(n))+1), width=(max-min)/k, bucket=min(k-1,floor((x-min)/width)). Constant -> one inclusive bucket. Empty or ambiguous 12-significant-digit boundaries -> omit histogram. Keep exact rational bounds. `internal/responsequery/engine.go -> summarize` `internal/responsequery/histogram.go -> numericHistogram`
- Calendar series -> day, month IF calendar-month difference >=4, year IF >=120 months, decade IF >=120 years, century IF >=1200 years. Align larger periods and fill intervening buckets. Submitted bounds can extend submitted activity. Empty -> day. `internal/responsequery/engine.go -> calendarBuckets`
- [INTENTIONAL_RULE] IF empty or no positive selections THEN no leader. ELSE include all tied maxima. All equal IF >1 positive AND every positive option leads. Tie IF >1 leader AND NOT all equal. Round 100*maximum/(answered OR selections) for response share, 100*maximum/selections for selection share. `web/src/lib/response-query.ts -> computeDistributionLeaderStats`
- Chart defaults -> ratings and ordinal columns, consent donut, choice donut for 2..5 else bars, dropdown donut for 2..4 or columns for 5..6 else bars, dataset columns for 2..5 else bars, checkbox bars, histogram columns, date area. Allow PNG export. `web/src/components/page-response-insights.tsx -> smartDefaultChartStyle` `web/src/components/page-response-insights.tsx -> exportChartCardAsPng`

### Wire fields [LOCK]

- `Option { value:string, label:string, count?:int or null }` `internal/responsequery/model.go -> Option`
- `FieldSummary { unlisted_selections_n?:int, precision:int, histogram?:HistogramBucket[], date_buckets?:Bucket[], date_granularity?:string, key:string, eligible_n:int, answered_n:int, missing_n:int, invalid_n:int, not_applicable_n:int, not_present_n:int, unknown_eligibility_n:int, unknown_timezone_n:int, unverified_lookup_n:int, distribution?:Option[], mean?:string, median?:string, minimum?:string, maximum?:string, sum?:string, unit?:string, distribution_truncated:boolean, other_selections_n:int }` `internal/responsequery/model.go -> FieldSummary`
- `HistogramBucket { label:string, lower:string, upper:string, count:int, last:boolean }` `internal/responsequery/model.go -> HistogramBucket`
- `Bucket { date:string, count:int }` `internal/responsequery/model.go -> Bucket`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/response-overview` | session + PermResponses | ?project_id, ?days, ?timezone | 200 result | `internal/platform/http/server.go -> GET /api/v1/response-overview` `internal/platform/http/response_overview_handler.go -> HandleResponseOverview` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleResponseOverview | 401 `UNAUTHORIZED` — Sign in to view insights<br>400 `INVALID_PROJECT` — Choose a valid project<br>503 `OVERVIEW_UNAVAILABLE` — Workspace insights are unavailable. Retry; no illustrative data is substituted. | `internal/platform/http/response_overview_handler.go -> HandleResponseOverview` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `ResponseSummary` `{mode:string, fieldIds?:string[]}` `internal/asset/model.go -> ResponseSummary`
- `Overview` `{total_responses:int, actionable_pending:int, page_counts:map[string]int, page_pending_counts:map[string]int, time_series:OverviewBucket[], data_as_of:timestamp, timezone:string}` `internal/responsequery/overview.go -> Overview`
- `OverviewBucket` `{date:string, views:int, responses:int, clicks:int}` `internal/responsequery/overview.go -> OverviewBucket`

## Owner decisions

- [LEGACY_QUIRK] Unsupported numeric days and invalid zone return the same 503 as unavailable storage. Decide whether invalid controls need a distinct response. `internal/platform/http/response_overview_handler.go -> HandleResponseOverview` `internal/responsequery/overview.go -> Overview`

## Acceptance scenarios

- [LOCK] [RESPONSE-INSIGHTS-001](../fixtures/response-insights.json) · Invalid project · `internal/platform/http/response_overview_handler.go -> HandleResponseOverview`
  - Given `{"authenticated":true}`
  - When `{"project_id":"xyz"}`
  - Then `400` · result `{"code":"INVALID_PROJECT"}` · effects `[]`
- [LOCK] [RESPONSE-INSIGHTS-002](../fixtures/response-insights.json) · No login · `internal/platform/http/response_overview_handler.go -> HandleResponseOverview`
  - Given `{"authenticated":false}`
  - When `{}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [RESPONSE-INSIGHTS-003](../fixtures/response-insights.json) · Unsupported day count · `internal/platform/http/response_overview_handler.go -> HandleResponseOverview`
  - Given `{"authenticated":true}`
  - When `{"days":8}`
  - Then `503` · result `{"code":"OVERVIEW_UNAVAILABLE"}` · effects `[]`
- [LOCK] [RESPONSE-INSIGHTS-004](../fixtures/response-insights.json) · Sample pending disabled · `internal/responsequery/overview.go -> Overview`
  - Given `{"canApprove":true,"sample":true,"pending":5}`
  - When `{"days":30,"timezone":"UTC"}`
  - Then `200` · result `{"actionable_pending":0}` · effects `[]`
- [LOCK] [RESPONSE-INSIGHTS-005](../fixtures/response-insights.json) · Absent field partition · `internal/responsequery/engine.go -> summarize`
  - Given `{}`
  - When `{"states":["answered","not_present","invalid"]}`
  - Then `ok` · result `{"eligible_n":2,"not_present_n":1,"not_applicable_n":1}` · effects `[]`
- [LOCK] [RESPONSE-INSIGHTS-006](../fixtures/response-insights.json) · Repeated measurement · `internal/responsequery/histogram.go -> numericHistogram`
  - Given `{}`
  - When `{"sorted":[3,3,3]}`
  - Then `ok` · result `{"buckets":[{"label":"3","lower":"3","upper":"3","count":3,"last":true}]}` · effects `[]`
- [LOCK] [RESPONSE-INSIGHTS-007](../fixtures/response-insights.json) · Equal positive leaders · `web/src/lib/response-query.ts -> computeDistributionLeaderStats`
  - Given `{"answeredN":8}`
  - When `{"distribution":[{"count":4},{"count":4},{"count":0}]}`
  - Then `ok` · result `{"isAllEqual":true,"isTie":false,"sharePct":50}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/asset/model.go` | Primary 205-218 | Domain rules · `ResponseSummary` |
| `internal/asset/response_summary_test.go` | Primary 1-16 | Go checks · `TestResponseSummaryValidation` |
| `internal/platform/http/response_overview_handler.go` | Primary 1-41 | HTTP handling · `SubmissionHandler.HandleResponseOverview` |
| `internal/platform/http/server.go` | Primary 360 · Context (response-query) 358 | HTTP handling · `GET /api/v1/response-overview`, `POST /api/v1/assets/{id}/response-analytics/query` |
| `internal/responsequery/engine.go` | Primary 410-670 | Domain rules · `calendarBuckets`, `summarize`, `pendingReviewCount` |
| `internal/responsequery/histogram.go` | Primary 1-44 | Domain rules · `numericHistogram` |
| `internal/responsequery/overview.go` | Primary 1-108 | Domain rules · `Overview`, `OverviewBucket`, `Service.Overview` |
| `internal/responsequery/summary_test.go` | Primary 1-55 | Go checks · `TestSummaryUsesPublishedVersionAndProjectedFields`, `TestSummarySelectsEachAnswerTypeWithoutExposingNonAnswers` |
| `web/src/components/field-analysis-settings.tsx` | Primary 1-14 | User actions · `FieldAnalysisSettings`, `setMeasurement` |
| `web/src/components/page-response-insights.css` | Primary 1-587 | Layout · `.response-insights`, `.response-filter-popover`, `.response-summary-numbers` |
| `web/src/components/page-response-insights.tsx` | Primary 92-182, 882-924, 1583-1650, 2517-3191 | User actions · `QuestionChartStyle`, `getOptionColor`, `exportChartCardAsPng` |
| `web/src/components/response-charts.tsx` | Primary 1-111 | User actions · `ResponseCharts`, `approvalStatuses`, `approvalColors` |
| `web/src/lib/response-query.ts` | Primary 19, 46-156 | Client rules · `ResponseSummary`, `DistributionLeaderStats`, `computeDistributionLeaderStats` |
| `web/src/views/analytics.tsx` | Primary 1-201 | Screen · `AnalyticsContent`, `AnalyticsVariant`, `Analytics` |
| `web/tests/analytics-navigation.test.ts` | Primary 1-53 | Client checks · `canReachAnalyticsPage`, `AN-01: keeps only Pages in projects assigned to the actor`, `AN-02: respects the active project for the general analytics picker` |
| `web/tests/backend/response-insights.spec.ts` | Primary 1-90 | Browser scenarios · `fields`, `category`, `numericSummary` |
| `web/tests/response-tie-handling.test.ts` | Primary 1-73 | Client checks · `TIE-01: sole leader is correctly identified when counts are strictly distinct`, `TIE-02: two-way tie for top is detected and not masked as a single winner`, `TIE-03: all options equal distribution marks isAllEqual=true across multiple choices` |
| `internal/responsequery/model.go` | Context (response-query) 1-297 | Domain rules · `Actor`, `Schema`, `Snapshot` |

# Response filters and comparison math

Analytics & reports · stage 7 · 9 files · 2740 LOC (1096 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [response-details](response-details.md)

## Behavior and critical flows [LOCK]

- [LOCK] Response viewer -> choose search, date, workflow, assignee, column filters and sort against the permitted catalog. Start with local browser zone OR UTC, submitted time descending, contains, page 1, size 20. No standalone write. Return a boolean per row after validation. Reject the entire query with ErrInvalid (`invalid response query`) on failure. `web/src/lib/response-query.ts -> defaultResponseQuery` `internal/responsequery/filter.go -> prepare` `internal/responsequery/filter.go -> matches` `internal/responsequery/model.go -> ErrInvalid`
- [LOCK] Before matching, exclude content, any ID ever used as PIN, AND any ID marked sensitive in draft OR published history UNLESS actor has sensitive access. Even then exclude sensitive columns from global search, facets and effects. Global search checks receipt OR searchable fields. Explicit receipt OR searchable column restricts search. Trim and lowercase needle. Compare display OR raw text, case-insensitive exact OR contains, ONLY for answered, unverified_lookup or unknown_timezone. `internal/responsequery/catalog.go -> catalog` `internal/responsequery/filter.go -> matches` `internal/responsequery/filter.go -> searchMatch` `internal/responsequery/compare.go -> buildComparisonEffects` `internal/responsequery/engine.go -> Evaluate`
- [INTENTIONAL_RULE] An explicit searchable column can match sensitive data already visible to the viewer. Global search skips that column. `internal/responsequery/filter.go -> matches`

### Validation and matching

- Page integer 0..1000000 (0 -> 1), limit 0..100 (0 -> 20), <=10 distinct filters, <=3 distinct sorts (asc or desc on receipt, submitted or sortable column), <=500 distinct visible export columns. Search and option_search <=200 runes each. option_offset 0..100000. option_field requires available filter mode. `internal/responsequery/filter.go -> prepare`
- Date and time_field each accept submitted, empty or available date/datetime column. Explicit zone <=100 bytes, valid, NEVER Local. Empty -> UTC. Parse YYYY-MM-DD bounds at local midnight. Match IF from <= timestamp AND timestamp < midnight after to, dropping absent tests. Reject reversed dates. Bounded field search excludes unanswered OR malformed dates. Always AND the drill_date in the main zone and an independently validated drill filter, even on an already filtered field. `internal/responsequery/filter.go -> prepare` `internal/responsequery/filter.go -> dateMatches` `internal/responsequery/filter.go -> matches`
- Assignee <=100 bytes. Empty disables. me -> nonempty actor UUID OR matching officer key. unassigned -> blank after trimming. Other -> exact ID. Category requires applicable workflow AND pending/in_progress/approved/rejected match. Status requires valid matching submission status AND applicable workflow, EXCEPT not_applicable requires known disabled policy. `internal/responsequery/filter.go -> prepare` `internal/responsequery/filter.go -> matches` `internal/responsequery/filter.go -> isAssignedToActor`
- Queue requires applicable workflow. needs_review -> received OR in_review OR reply_received. waiting_for_sender and reply_received match stage. completed -> approved OR rejected category. my_tasks and unassigned require actor-assigned/blank respectively AND unfinished. Reject unsupported queues, categories, statuses. `internal/responsequery/filter.go -> prepare` `internal/responsequery/filter.go -> matches`
- For each permitted operator -> validate arity and type, AND results excluding ONLY the facet's own ordinary filter when computing that facet. Zero values for empty/no_file (missing), not_empty/has_file (answered), not_applicable, not_present and invalid (same state). All remaining operators require answered. One value for eq/gte/lte/contains/starts_with. Two ordered values for between (both inclusive), bucket (upper exclusive), bucket_closed (both inclusive). For in/any, all, none test any, every, zero requested values present respectively. Require 1..50 values for set operators. `internal/responsequery/filter.go -> prepare` `internal/responsequery/filter.go -> filterMatches` `internal/responsequery/filter.go -> matches` `internal/responsequery/engine.go -> Evaluate`
- Normal values <=2000 bytes. Number/rating except identifiers use exact signed decimal, optional dot and exponent of 1..3 digits, <=100 bytes. Bucket also accepts valid integer fractions <=200 bytes total and <=100 per part. Calendar date requires YYYY-MM-DD, datetime RFC3339Nano with offset, terms true/false. Compare identifiers and ordinary text by lowercase display, terms by raw value, numbers exactly. `internal/responsequery/filter.go -> prepare` `internal/responsequery/filter.go -> bucketNumber` `internal/responsequery/values.go -> numeric` `internal/responsequery/values.go -> compareCells`
- Map row by version -> not_present IF absent, not_applicable IF inactive, missing IF absent/null/empty, restricted IF PIN. Ratings require integer 1..5. Required terms false -> invalid. File parse failure -> invalid, no IDs -> missing. Normalize option IDs to labels, enforce one option except checkboxes and allow custom choices ONLY per field settings. Offset-free local datetime with hours and minutes, optionally seconds, maps to unknown_timezone. Invalid calendar or timestamp syntax -> invalid. Unverified lookup -> unverified_lookup. Deduplicate string arrays in encounter order. `internal/responsequery/values.go -> cell` `internal/responsequery/values.go -> stringsValue`
- [LOCK] Sort facet options by lowercase label then raw option key. `internal/responsequery/values.go -> sortedOptions`

### Derived comparison measures

- Windows overlap IF inclusive dates intersect AND version lists intersect (empty = all). ONLY disjoint windows permit effects. Match summaries by key and skip sensitive fields. For number/rating with both means, difference = current mean - comparison mean, pooled mean = (sumA + sumB)/(answeredA + answeredB) using exact sums and positive bases. Precision = greater precision OR 4 IF nonpositive. Clear both effects IF either base <20. `internal/responsequery/compare.go -> comparisonWindowOverlap` `internal/responsequery/compare.go -> buildComparisonEffects` `internal/responsequery/compare.go -> numericComparisonEffect` `internal/responsequery/compare.go -> pooledMean`
- Choice/dropdown/terms/lookup OR master_dataset/option_list short -> require distribution. Suppress IF either answered base <20. Union options, sort by descending max count then ascending value, truncate to 12, skip double zeros. IF any count OR complement <5 suppress option measures. ELSE rates = 100*count/base (1 decimal), signed points = rateA-rateB (1 decimal), relative risk = rateA/rateB (2 decimals, zero divisor -> Not defined). `internal/responsequery/compare.go -> categoryComparisonEffect`

### Wire fields [LOCK]

- `Option { value:string, label:string, count?:int or null }` `internal/responsequery/model.go -> Option`
- `Query { review_category?:string, review_queue?:string, assigned_to?:string, drill?:Filter or null, drill_date?:DateRange or null, export_columns?:string[], comparison?:ComparisonQuery or null, review_status?:string, versions?:int[], search:Search, date:DateRange, filters:Filter[], sort:Sort[], page:int, limit:int, time_field?:string, option_field?:string, option_search?:string, option_offset?:int }` `internal/responsequery/model.go -> Query`
- `ComparisonQuery { date:DateRange, versions?:int[] }` `internal/responsequery/model.go -> ComparisonQuery`
- `Search { text:string, field:string, mode:string }` `internal/responsequery/model.go -> Search`
- `DateRange { field:string, from:string, to:string, timezone:string }` `internal/responsequery/model.go -> DateRange`
- `Filter { field:string, operator:string, values:string[] }` `internal/responsequery/model.go -> Filter`
- `Sort { field:string, direction:string }` `internal/responsequery/model.go -> Sort`
- `Column { widget_capabilities?:WidgetCapabilities or null, key:string, field_id:string, label:string, type:string, format?:string, measurement?:string, unit?:string, versions:int[], sensitive:boolean, searchable:boolean, sortable:boolean, operators:string[], filter_mode:string, source:string, options?:Option[] }` `internal/responsequery/model.go -> Column`
- `Cell { state:string, value?:any, display?:string }` `internal/responsequery/model.go -> Cell`

## Owner decisions

- [LEGACY_QUIRK] Suppressed categorical options retain counts. Confirm whether the intended policy protects only the rates. `internal/responsequery/compare.go -> categoryComparisonEffect`

## Acceptance scenarios

- [LOCK] [RESPONSE-FILTERS-001](../fixtures/response-filters.json) · Apply defaults · `internal/responsequery/filter.go -> prepare`
  - Given `{}`
  - When `{"page":0,"limit":0}`
  - Then `ok` · result `{"page":1,"limit":20,"timezone":"UTC"}` · effects `[]`
- [LOCK] [RESPONSE-FILTERS-002](../fixtures/response-filters.json) · Page budget exhausted · `internal/responsequery/filter.go -> prepare`
  - Given `{}`
  - When `{"page":1000001}`
  - Then `ErrInvalid` · result `{"reason":"Query budget exceeded"}` · effects `[]`
- [LOCK] [RESPONSE-FILTERS-003](../fixtures/response-filters.json) · Implicit host timezone refused · `internal/responsequery/filter.go -> prepare`
  - Given `{}`
  - When `{"date":{"timezone":"Local"}}`
  - Then `ErrInvalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [RESPONSE-FILTERS-004](../fixtures/response-filters.json) · Unknown policy excluded · `internal/responsequery/filter.go -> matches`
  - Given `{"reviewPolicyUnknown":true,"reviewApplicable":false}`
  - When `{"review_status":"not_applicable"}`
  - Then `exclude` · result `{"match":false}` · effects `[]`
- [LOCK] [RESPONSE-FILTERS-005](../fixtures/response-filters.json) · Half open boundary · `internal/responsequery/filter.go -> filterMatches`
  - Given `{"state":"answered","value":1}`
  - When `{"operator":"bucket","values":["0","1"]}`
  - Then `exclude` · result `{"match":false}` · effects `[]`
- [LOCK] [RESPONSE-FILTERS-006](../fixtures/response-filters.json) · Closed boundary · `internal/responsequery/filter.go -> filterMatches`
  - Given `{"state":"answered","value":1}`
  - When `{"operator":"bucket_closed","values":["1/2","1"]}`
  - Then `include` · result `{"match":true}` · effects `[]`
- [LOCK] [RESPONSE-FILTERS-007](../fixtures/response-filters.json) · Small cohort suppression · `internal/responsequery/compare.go -> numericComparisonEffect`
  - Given `{"type":"number","means":[3,4]}`
  - When `{"answered":[19,20]}`
  - Then `suppressed` · result `{"pooled_mean":"","mean_difference":""}` · effects `[]`
- [LOCK] [RESPONSE-FILTERS-008](../fixtures/response-filters.json) · Distinct form versions despite shared dates · `internal/responsequery/compare.go -> comparisonWindowOverlap`
  - Given `{}`
  - When `{"primaryVersions":[1],"secondaryVersions":[2]}`
  - Then `ok` · result `{"overlap":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/responsequery/compare.go` | Primary 1-272 | Domain rules · `comparisonWindowOverlap`, `dateRangesOverlap`, `versionSetsOverlap` |
| `internal/responsequery/compare_test.go` | Primary 1-129 | Go checks · `TestComparisonPooledMeanWeightsByAnsweredNotMean`, `TestComparisonNumericEffectsUseExactSums`, `TestComparisonNumericEffectSuppressedBelowBase` |
| `internal/responsequery/filter.go` | Primary 1-449 | Domain rules · `invalid`, `prepared`, `prepare` |
| `internal/responsequery/values.go` | Primary 1-246 | Domain rules · `numeric`, `text`, `stringsValue` |
| `internal/responsequery/catalog.go` | Context (response-query) 1-286 | Domain rules · `referenceKey`, `derivedReferenceKey`, `isPersonalLookupColumn` |
| `internal/responsequery/engine.go` | Context (response-query) 1-409 | Domain rules · `digest`, `revisionDigest`, `Evaluate` |
| `internal/responsequery/engine_test.go` | Context (response-query) 1-615 | Go checks · `TestTypedSortRangeAndPrivacy`, `TestDateBoundaryAndSearchFullSet`, `TestCheckboxFacetsAndHistoricalIdentity` |
| `internal/responsequery/model.go` | Context (response-query) 1-297 | Domain rules · `Actor`, `Schema`, `Snapshot` |
| `web/src/lib/response-query.ts` | Context (response-comparison) 1-18, 20-33, 41-45 | Client rules · `ResponseQuery`, `ResponseFilter`, `ResponseOption` |

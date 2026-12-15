# Page field design and template provisioning

Pages & templates · stage 3 · 24 files · 2946 LOC (2946 primary) · 1 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-catalog](page-catalog.md), [master-data-lookups](master-data-lookups.md)

## Behavior and critical flows [LOCK]

- Visitor -> list catalog without a route permission check. `type=page` OR `type=microsite` selects that family, missing OR unknown type -> both. Editor -> open either Add Field picker, search, select type, edit label, description, options, Other OR option list. Disabled trigger blocks changes. Lookup disabled unless master data enabled. `internal/platform/http/asset_handler.go -> HandleListTemplates` `web/src/views/page-builder.tsx -> AddFieldPalette` `web/src/views/page-builder.tsx -> PageBuilder`
- Field.type = short, paragraph, choice, checkboxes, dropdown, date, datetime, number, email, phone, lookup, rating, file, pin, heading, markdown, break OR terms. ONLY heading, markdown and break are content blocks. `internal/asset/model.go -> FieldType` `internal/asset/model.go -> IsContentBlock`

### Validation order

- Build raw field ID -> position index. Require nonblank IDs and labels, unique IDs (`ErrDuplicateFieldID`), supported type (`ErrInvalidFieldType`), nonblank label (`ErrEmptyFieldLabel`). Choice, checkboxes and dropdown require options (`ErrMissingOptions`), each with a nonblank ID unique within field and nonblank label. Condition -> earlier question ONLY and operator equals, not_equals, contains, is_empty OR is_not_empty. `internal/asset/validator.go -> ValidateFields`
- Cascading choice, checkboxes or dropdown -> earlier choice OR dropdown. Nonempty parentValue must match at least one parent option ID OR label. Option route blank, next OR submit -> allowed. ELSE resolve destination -> missing, self and earlier fail with `ErrBranchTargetNotFound`, `ErrBranchSelfLoop`, `ErrBranchBackwardJump` respectively. `internal/asset/validator.go -> ValidateFields`
- Optional analysis forbidden for content OR pin. Precision 0..12, unit <=32 bytes, <=6 aggregations. Measurement = nominal, ordinal, quantitative, temporal OR identifier. Temporal requires date/datetime. Quantitative requires number/rating AND NOT year, nonempty currency unit must equal USD/IDR format. Allow count, allow mean/median/sum/min/max ONLY IF quantitative. Narrative ONLY IF number/rating/choice/dropdown/checkboxes/terms AND NOT sensitive, identifier OR allowOther. `internal/asset/field_analysis.go -> validateFieldAnalysis`
- WhatsApp confirmation -> existing phone. Unique key -> existing input (`ErrInvalidUniqueFieldID`). Summary mode all OR selected, <=200 unique IDs of 1..128 bytes. Validate review criteria and nonempty workflow statuses. Accept RFC3339 with fractions, zone-free date with optional T plus HH:mm[:ss]. Both nonzero -> start < end. Section source = first OR break ID, destination blank/next/submit OR later break. `internal/asset/validator.go -> ValidatePageSettings` `internal/asset/validator.go -> ParseFlexibleTime`
- [INTENTIONAL_RULE] Unless literalOther, recognize labels starting other, containing lainnya OR exactly Lain ignoring case. Custom answer requires exact `Lainnya: ` prefix and nonblank suffix. `internal/asset/other_answer.go -> IsOtherOption` `internal/asset/other_answer.go -> IsCustomOtherAnswer`

### Project setup

- Clone each field and options -> unbound selection field takes first matching official usable list. ELSE provision known master once per blueprint in this run and pin returned ID/version/key column. Lookup keeps binding. For selection fields reorder rows by original labels, preserve matching option IDs, generate missing IDs as fieldId-option-(index+1). Reject empty dataset, blank label OR missing parent label column value. `web/src/lib/template-dependencies.ts -> applyOfficialTemplateOptions` `web/src/lib/template-dependencies.ts -> prepareTemplateFields`
- Unbound list AND >=5 selection options -> provision project list `template-{fieldId}` with title first 80 and label first 100 characters plus ordered labels. Failure -> retain picker and saved dependencies -> retry. `web/src/lib/template-dependencies.ts -> needsTemplateOptionList` `web/src/lib/template-dependencies.ts -> prepareTemplateFields`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/templates` | route policy | ?type | 200 {templates} | `internal/platform/http/server.go -> GET /api/v1/templates` `internal/platform/http/asset_handler.go -> HandleListTemplates` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Choice` `{parentValue?:string, id:string, label:string, route?:string}` `internal/asset/model.go -> Choice`
- `FieldCondition` `{fieldId:string, operator:string, value?:string}` `internal/asset/model.go -> FieldCondition`
- `AssetAttachment` `{libraryAssetId:string, label?:string, displayMode?:string}` `internal/asset/model.go -> AssetAttachment`
- `Field` `{dependsOnFieldId?:string, searchable?:boolean, allowOther?:boolean, literalOther?:boolean, id:string, type:FieldType, label:string, description?:string, placeholder?:string, required:boolean, options?:Choice[], optionListId?:string, format?:string, masterId?:string, masterVersion?:int, keyColumn?:string, lookupField?:string, lookupColumn?:string, sensitive?:boolean, branching?:boolean, defaultValue?:string, condition?:FieldCondition or null, analysis?:FieldAnalysis or null, attachments?:AssetAttachment[], referenceAttachments?:AssetAttachment[]}` `internal/asset/model.go -> Field`
- `FieldAnalysis` `{precision?:int or null, measurement:string, unit?:string, aggregations?:string[], narrativeAllowed?:boolean}` `internal/asset/model.go -> FieldAnalysis`
- `PageSettings` `{locale?:string, startAt?:string, endAt?:string, collectResponses:boolean, allowManual:boolean, lockAutofill:boolean, uniqueKey:boolean, uniqueFieldId?:string, autoSave:boolean, lockPrefill:boolean, approval:boolean, showTrackingStages?:boolean, receipt:boolean, whatsapp:boolean, waPhone?:string, waMessage?:string, shareResults:boolean, resultMode?:string, passingScore?:int, ticket:boolean, checkinPin?:string, checkinPinSet?:boolean, pinExpires?:string, report:SharedReportSettings, sectionRoutes?:map[string]string, protected?:boolean, requireUiSignIn?:boolean, requiredGrant?:string, googleAllowedDomains?:string, password?:string, passwordSet?:boolean, officers?:PageOfficer[], notifyOfficers?:boolean, notifyOnlyOnDuty?:boolean, enableQuickActions?:boolean or null, autoResponderEnabled?:boolean or null, respondentEmailFieldId?:string, respondentSubjectTemplate?:string, telegramEnabled?:boolean, telegramBotToken?:string, telegramChatId?:string, telegramThreadId?:string, whatsappGatewayEnabled?:boolean, whatsappGatewayUrl?:string, whatsappGatewayApiKey?:string, whatsappGatewayTarget?:string, respondentWhatsAppEnabled?:boolean, respondentWhatsAppFieldId?:string, assignmentMode?:string, enableSlaTracking?:boolean, slaHours?:int, escalateToEmail?:string, escalationTimeoutHours?:int, turnstileEnabled?:boolean, patternEnabled?:boolean, pattern?:SvgPatternConfig or null, workflowStatuses?:WorkflowStatus[], workflowStatusCategories?:map[string]string, reviewCriteria?:ReviewCriterion[], responseSummary?:ResponseSummary or null, plannerEnabled?:boolean, plannerConnectionId?:string, plannerPlanId?:string, plannerBucketId?:string, plannerSyncMode?:string, plannerIncludeSummary?:boolean, plannerTitleTemplate?:string}` `internal/asset/model.go -> PageSettings`
- `Template` `{id:string, type:AssetType, title:string, shortTitle:string, category:string, description:string, color:string, popular:boolean, sourceUrl?:string, fields:Field[], settings:PageSettings, micro?:MicroDesign}` `internal/asset/templates.go -> Template`

## Owner decisions

- [LEGACY_QUIRK] Parent matching trims and lowercases both strings, then accepts blank value OR substring in either direction for nonblank parent. Distinct parents can match one key. `internal/asset/validator.go -> MatchesParentValue`

## Acceptance scenarios

- [LOCK] [PAGE-FIELDS-TEMPLATES-001](../fixtures/page-fields-templates.json) · Valid forward branch · `internal/asset/validator.go -> ValidateFields`
  - Given `{"ids":["a","b"]}`
  - When `{"source":"a","route":"b"}`
  - Then `allow` · result `{"valid":true}` · effects `[]`
- [LOCK] [PAGE-FIELDS-TEMPLATES-002](../fixtures/page-fields-templates.json) · Self branch · `internal/asset/validator.go -> ValidateFields`
  - Given `{"ids":["a"]}`
  - When `{"source":"a","route":"a"}`
  - Then `ErrBranchSelfLoop` · result `{"valid":false}` · effects `[]`
- [LOCK] [PAGE-FIELDS-TEMPLATES-003](../fixtures/page-fields-templates.json) · Reverse branch · `internal/asset/validator.go -> ValidateFields`
  - Given `{"ids":["a","b"]}`
  - When `{"source":"b","route":"a"}`
  - Then `ErrBranchBackwardJump` · result `{"valid":false}` · effects `[]`
- [LOCK] [PAGE-FIELDS-TEMPLATES-004](../fixtures/page-fields-templates.json) · Upper precision · `internal/asset/field_analysis.go -> validateFieldAnalysis`
  - Given `{"type":"number"}`
  - When `{"measurement":"quantitative","precision":12}`
  - Then `allow` · result `{"valid":true}` · effects `[]`
- [LOCK] [PAGE-FIELDS-TEMPLATES-005](../fixtures/page-fields-templates.json) · Sensitive narrative · `internal/asset/field_analysis.go -> validateFieldAnalysis`
  - Given `{"type":"number","sensitive":true}`
  - When `{"measurement":"quantitative","narrativeAllowed":true}`
  - Then `deny` · result `{"valid":false}` · effects `[]`
- [LOCK] [PAGE-FIELDS-TEMPLATES-006](../fixtures/page-fields-templates.json) · Provision at threshold · `web/src/lib/template-dependencies.ts -> needsTemplateOptionList`
  - Given `{"type":"dropdown"}`
  - When `{"optionCount":5}`
  - Then `allow` · result `{"needsList":true}` · effects `[]`
- [LOCK] [PAGE-FIELDS-TEMPLATES-007](../fixtures/page-fields-templates.json) · Partial parent label · `internal/asset/validator.go -> MatchesParentValue`
  - Given `{}`
  - When `{"parent":"Northwest","value":"west"}`
  - Then `match` · result `{"matched":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 993-1011, 3832-3862, 3915-4044 | API schema · `/api/v1/templates`, `Template`, `Choice` |
| `internal/asset/asset_test.go` | Primary 1-87, 130-200, 394-430 | Go checks · `TestAll18FieldTypes`, `TestAll7Templates`, `TestBranchingValidation` |
| `internal/asset/field_analysis.go` | Primary 1-49 | Domain rules · `validateFieldAnalysis` |
| `internal/asset/field_analysis_test.go` | Primary 1-20 | Go checks · `TestAnalysisRequiresExplicitCompatibleSemantics` |
| `internal/asset/model.go` | Primary 28-117, 132-204, 282-291 | Domain rules · `FieldType`, `Choice`, `FieldCondition` |
| `internal/asset/other_answer.go` | Primary 1-11 | Domain rules · `IsOtherOption`, `IsCustomOtherAnswer` |
| `internal/asset/templates.go` | Primary 1-642 | Domain rules · `Template`, `pageTemplates` · header through L30 only |
| `internal/asset/validator.go` | Primary 63-294, 312-320 | Domain rules · `IsValidFieldType`, `ValidateFields`, `ParseFlexibleTime` |
| `internal/platform/http/asset_handler.go` | Primary 86-102 | HTTP handling · `AssetHandler.HandleListTemplates` |
| `internal/platform/http/server.go` | Primary 284-285 | HTTP handling · `GET /api/v1/templates` |
| `web/src/components/fields.tsx` | Primary 1-337 | User actions · `masterVersion`, `LookupStatus`, `FieldInputProps` |
| `web/src/components/page-setup.tsx` | Primary 1-188 | User actions · `PageSetup`, `options`, `selected` |
| `web/src/lib/helpers.ts` | Primary 132-135 | Client rules · `newField`, `mask` |
| `web/src/lib/source-form-templates.ts` | Primary 1-6 | Client rules · `sourceFormTemplates`, `sourceFormMasters` |
| `web/src/lib/template-dependencies.ts` | Primary 1-87 | Client rules · `TemplateDependencies`, `findTemplateMaster`, `hasTemplateLookup` |
| `web/src/lib/types.ts` | Primary 16-40, 288, 334-354 | Data types · `FieldType`, `Answer`, `Answers` |
| `web/src/views/page-builder.tsx` | Primary 1-366 | Screen · `BuilderTab`, `PageBuilder`, `AnalyticsSurface` |
| `web/tests/backend/acceptance-templates.spec.ts` | Primary 1-59 | Browser scenarios · `saveDraft`, `detail` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 502-529 | Browser scenarios · `legacy template ${id} draft repairs missing dependencies when publishing`, `assets` |
| `web/tests/backend/source-form-templates.spec.ts` | Primary 1-89 | Browser scenarios · `${template.id}: creates connected catalogs and accepts an anonymous source-form response`, `image`, `ids` |
| `web/tests/backend/studio-contract.spec.ts` | Primary 18-20 | Browser scenarios · `live Go template catalog contains the supported form definitions`, `reply` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 169-191 | Browser scenarios · `#016 both builder triggers select field type and save the chosen type` |
| `web/tests/source-form-templates.test.ts` | Primary 1-64 | Client checks · `source forms preserve field order, required flags and complete source lists`, `${template.id}: source choices pin real project datasets and option lists`, `source time, one-photo and Lain controls validate consistently` |
| `web/tests/template-dependencies.test.ts` | Primary 1-115 | Client checks · `Template dependencies`, `${template.id}: connects every lookup and selection to saved resources`, `retries reuse confirmed resources without overwriting data and isolate projects` |

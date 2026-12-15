# Asset catalog and creation

Access & workspaces · stage 0 · 22 files · 2999 LOC (2808 primary) · 4 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-projects](workspace-projects.md)

## Purpose and actors

- [LOCK] Signed-in workspace operators list and open projects' pages, microsites and short links. Creators initialize one draft, owners or authorized peers move assets to Trash. Workspace, user and assignments come from the session. `internal/platform/http/server.go -> RequireAuth` `internal/platform/http/asset_handler.go -> HandleCreateAsset` `internal/platform/http/asset_handler.go -> HandleDeleteAsset`

## Interfaces and access

- [LOCK] External JSON under `/api/v1/assets`. Required keys unless `?` after name, nullable IF type ends `?`. All four require an operator (401 UNAUTHORIZED), mutations require session CSRF (403 CSRF_ERROR). Shared errors `{code:string,message:string,request_id:string,field_errors?:map<string,string>}`, unexpected store failure 500 INTERNAL_ERROR. `internal/platform/http/server.go -> RequireAuth` `internal/platform/http/asset_handler.go -> RespondError` [Session and error envelope](../SYSTEM_CONTRACT.md)
- [LOCK] `GET /api/v1/assets` query `{project_id?:uuid,type?:Kind,status?:Status,limit?:int[1..1000]}` -> 200 `{assets:Asset[]|null}`. Invalid UUID or nonblank limit outside bounds or noninteger -> 400 INVALID_INPUT. Explicit project outside scope -> 403 FORBIDDEN. Type/status compared literally, unknown values find nothing. `internal/platform/http/asset_handler.go -> HandleListAssets` `internal/asset/store.go -> SQLStore.ListAssets` `api/openapi.yaml -> /api/v1/assets`
- [LOCK] `GET /api/v1/assets/{id}` required UUID -> 200 Detail. Both ID routes reject bad UUID 400 INVALID_INPUT, missing active workspace asset OR missing draft 404 NOT_FOUND, inaccessible project 403 FORBIDDEN. Reading does NOT require module enabled or edit permission. `internal/platform/http/asset_handler.go -> HandleGetAsset` `internal/platform/http/asset_handler.go -> authorizeAsset` `internal/platform/http/asset_handler.go -> respondAssetScopeError` `internal/asset/store.go -> SQLStore.GetAsset`
- [LOCK] `POST /api/v1/assets` required JSON `{projectId?:uuid?,type?:Kind,title:string,description?:string,slug?:string,color?:string,templateId?:string,initialDraft?:Initial?}` -> 201 Detail. Missing create permission, disabled module, flag read error OR inaccessible supplied project -> 403 FORBIDDEN. Unmatched workspace project -> 404 NOT_FOUND. Asset insert unique violation -> 409 SLUG_COLLISION. `internal/platform/http/server.go -> PermCreate` `internal/platform/http/asset_handler.go -> HandleCreateAsset` `internal/asset/store.go -> translateAssetError` `api/openapi.yaml -> CreateAssetRequest`
- [LOCK] POST 400 INVALID_INPUT on body decode failure, invalid draft, slug, title, asset type, metadata, missing protected password, unsupported field, blank field label, duplicate field ID, missing choices, missing/backward/self branch target OR invalid uniqueness field. Unclassified create errors -> 500 INTERNAL_ERROR. `internal/platform/http/asset_handler.go -> invalidAssetInput` `internal/platform/http/asset_handler.go -> HandleCreateAsset` `internal/asset/validator.go -> ErrInvalidUniqueFieldID`
- [LOCK] `DELETE /api/v1/assets/{id}` required JSON `{expectedRevision:int>=1}` -> 200 `{deleted:true}`. After scope, require enabled type AND (owner ? deleteOwn : deleteOthers), else 403 FORBIDDEN. Malformed/missing/low revision -> 400 INVALID_INPUT. Stale revision -> 409, direct service code REVISION_CONFLICT. `internal/platform/http/asset_handler.go -> HandleDeleteAsset` `api/openapi.yaml -> expectedRevision` `internal/platform/http/asset_delete_test.go -> TestDeleteAssetScopePermissionFeatureAndRevision`

## Data shapes

- [LOCK] `Kind=page|microsite|link`, `Status=Draft|Published|Inactive`. Asset `{id:uuid,workspaceId:uuid,projectId:uuid,ownerId:uuid,type:Kind,title:string,description:string,slug:string,status:Status,banner:string,bannerType:string,color:string,favorite:bool,revision:int,views:int64,clicks:int64,ticketEnabled?:bool,approvalEnabled?:bool,createdAt:timestamp,updatedAt:timestamp}`. List flags project current draft ticket/approval, false omitted. `internal/asset/model.go -> Asset` `internal/asset/model.go -> AssetType` `internal/asset/model.go -> AssetStatus` `internal/asset/store.go -> SQLStore.ListAssets`
- [LOCK] `Detail={asset:Asset,draft:Draft}`, `Draft={assetId:uuid,fields:Field[]|null,settings:PageSettings,micro:MicroDesign,link:ShortLinkSettings,html:string,revision:int,updatedBy:uuid,updatedAt:timestamp}`. Server sanitizes drafts, hashes stored separately. Client blanks page/report/link passwords and check-in PIN. Nested types below describe the data shape before projection. `internal/platform/http/asset_handler.go -> SanitizeDraftForAPI` `internal/asset/store.go -> SQLStore.GetAsset` `web/src/lib/go-api.ts -> mapAsset` [Draft schema](../DATA_MODEL.md)
- [LOCK] Initial carries `{fields:Field[]|null,settings:PageSettings,micro:MicroDesign,link:ShortLinkSettings,html:string,expectedRevision:int,metadata?:Metadata?}` in the full client payload. Metadata `{title?:string?,slug?:string?,description?:string?,banner?:string?,bannerType?:string?,color?:string?,favorite?:bool?}`. Only non-null keys replace values. Trim title/slug. Validate nonblank title, title <=255 bytes, color and bannerType <=32 bytes, slug 3..64 matching `^[a-z0-9]+(-[a-z0-9]+)*$`. `web/src/lib/go-api.ts -> draftPayload` `internal/asset/metadata.go -> applyMetadata` `internal/asset/validator.go -> ValidateAsset` `internal/asset/validator.go -> ValidateSlug`
- [LOCK] FieldType = short, paragraph, choice, checkboxes, dropdown, date, datetime, number, email, phone, lookup, rating, file, pin, heading, markdown, break, terms. `internal/asset/validator.go -> validFieldTypes` [Field types](../DATA_MODEL.md)

- [LOCK] Choice `{parentValue?:string, id:string, label:string, route?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) Choice
- [LOCK] FieldCondition `{fieldId:string, operator:string, value?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) FieldCondition
- [LOCK] AssetAttachment `{libraryAssetId:string, label?:string, displayMode?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) AssetAttachment
- [LOCK] Field `{dependsOnFieldId?:string, searchable?:bool, allowOther?:bool, literalOther?:bool, id:string, type:FieldType, label:string, description?:string, placeholder?:string, required:bool, options?:Choice[], optionListId?:string, format?:string, masterId?:string, masterVersion?:int, keyColumn?:string, lookupField?:string, lookupColumn?:string, sensitive?:bool, branching?:bool, defaultValue?:string, condition?:FieldCondition?, analysis?:FieldAnalysis?, attachments?:AssetAttachment[], referenceAttachments?:AssetAttachment[]}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) Field
- [LOCK] FieldAnalysis `{precision?:int?, measurement:string, unit?:string, aggregations?:string[], narrativeAllowed?:bool}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) FieldAnalysis
- [LOCK] SharedReportSettings `{enabled:bool, idScoped:bool, protected:bool, password?:string, passwordSet:bool, startAt?:string, endAt?:string, visibleFields?:string[], allowExport:bool}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) SharedReportSettings
- [LOCK] PageSettings `{locale?:string, startAt?:string, endAt?:string, collectResponses:bool, allowManual:bool, lockAutofill:bool, uniqueKey:bool, uniqueFieldId?:string, autoSave:bool, lockPrefill:bool, approval:bool, showTrackingStages?:bool, receipt:bool, whatsapp:bool, waPhone?:string, waMessage?:string, shareResults:bool, resultMode?:string, passingScore?:int, ticket:bool, checkinPin?:string, checkinPinSet?:bool, pinExpires?:string, report:SharedReportSettings, sectionRoutes?:map<string,string>, protected?:bool, requireUiSignIn?:bool, requiredGrant?:string, googleAllowedDomains?:string, password?:string, passwordSet?:bool, officers?:PageOfficer[], notifyOfficers?:bool, notifyOnlyOnDuty?:bool, enableQuickActions?:bool?, autoResponderEnabled?:bool?, respondentEmailFieldId?:string, respondentSubjectTemplate?:string, telegramEnabled?:bool, telegramBotToken?:string, telegramChatId?:string, telegramThreadId?:string, whatsappGatewayEnabled?:bool, whatsappGatewayUrl?:string, whatsappGatewayApiKey?:string, whatsappGatewayTarget?:string, respondentWhatsAppEnabled?:bool, respondentWhatsAppFieldId?:string, assignmentMode?:string, enableSlaTracking?:bool, slaHours?:int, escalateToEmail?:string, escalationTimeoutHours?:int, turnstileEnabled?:bool, patternEnabled?:bool, pattern?:SvgPatternConfig?, workflowStatuses?:WorkflowStatus[], workflowStatusCategories?:map<string,string>, reviewCriteria?:ReviewCriterion[], responseSummary?:ResponseSummary?, plannerEnabled?:bool, plannerConnectionId?:string, plannerPlanId?:string, plannerBucketId?:string, plannerSyncMode?:string, plannerIncludeSummary?:bool, plannerTitleTemplate?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) PageSettings
- [LOCK] ResponseSummary `{mode:string, fieldIds?:string[]}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) ResponseSummary
- [LOCK] WorkflowStatus `{key:string, label:string, color:string, category:string, isDefault?:bool}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) WorkflowStatus
- [LOCK] SvgPatternConfig `{type:string, seed?:any, backgroundColor?:string, primaryColor?:string, secondaryColor?:string, opacity?:float64?, scale?:float64?, density?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) SvgPatternConfig
- [LOCK] PageOfficer `{id:string, userId?:string, email:string, name?:string, role?:string, startTime:string, endTime:string, days?:string[], notes?:string, active:bool}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) PageOfficer
- [LOCK] MicroSlide `{id:string, mediaId?:string, libraryAssetId?:string, url?:string, alt?:string, caption?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) MicroSlide
- [LOCK] MicroBlock `{id:string, type:string, title:string, subtitle?:string, url:string, openInNewTab?:bool?, active:bool, clicks:int64, icon?:string, mediaId?:string, libraryAssetId?:string, posterMediaId?:string, posterLibraryAssetId?:string, slides?:MicroSlide[], autoplay?:bool?, intervalMs?:int, targetAt?:string, endedText?:string, mapQuery?:string, mapLabel?:string, address?:string, style?:string, bold?:bool, italic?:bool, align?:string, font?:string, fontSize?:string, color?:string, content?:string, spoiler?:bool, spoilerLabel?:string, buttonColor?:string, protectedKey?:string, protectedKeyHash?:string, protectedKeySet?:bool, catalogGroup?:string, catalogNumber?:string, catalogAliases?:string[], catalogBadge?:string, thumbnailUrl?:string, sectionId?:string, gridSpan?:string, slot?:string, headingLevel?:int}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) MicroBlock
- [LOCK] MicroLayoutSection `{id:string, kind:string, columns?:int, ratio?:string, align?:string, tone?:string, width?:string, showProfile?:bool, showSocials?:bool, search?:bool, presentation?:string, sticky?:bool, subnav?:bool, label?:string, readingProgress?:bool}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) MicroLayoutSection
- [LOCK] MicroLayout `{version?:int, preset?:string, sections?:MicroLayoutSection[], maxWidth?:string, density?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) MicroLayout
- [LOCK] SocialItem `{id:string, platform:string, label?:string, icon?:string, url:string, active:bool}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) SocialItem
- [LOCK] MicroDesign `{bio:string, avatar?:string, avatarMediaId?:string, avatarLibraryAssetId?:string, background:string, secondary:string, foreground:string, mode:string, backgroundImage?:string, backgroundMediaId?:string, backgroundLibraryAssetId?:string, buttonStyle:string, radius:string, blocks?:MicroBlock[], socials?:map<string,string>, socialItems:SocialItem[], showAvatar?:bool?, showTitle?:bool?, showBio?:bool?, showSocials?:bool?, showBranding?:bool?, showClickCounts?:bool?, enableSearch?:bool, catalogLocale?:string, category?:string, font?:string, placement?:string, buttonColor?:string, buttonSize?:string, darkBackground?:string, backgroundStyle?:string, pattern?:SvgPatternConfig?, titleBold?:bool?, titleItalic?:bool?, titleAlign?:string, titleFont?:string, titleFontSize?:string, titleColor?:string, bioBold?:bool?, bioItalic?:bool?, bioAlign?:string, bioFont?:string, bioFontSize?:string, bioColor?:string, protected?:bool?, requireUiSignIn?:bool, googleAllowedDomains?:string, password?:string, passwordSet:bool, layout?:MicroLayout?}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) MicroDesign
- [LOCK] ShortLinkSettings `{target:string, protected:bool, password?:string, passwordSet:bool, expires?:string, utm?:map<string,string>, redirectMode?:string, delaySeconds?:int, statusCode?:int, openInNewTab?:bool, customTitle?:string, customMessage?:string, buttonLabel?:string, noticeText?:string, themeColor?:string, showBranding?:bool?, fallbackUrl?:string, maxClicks?:int, passQuery?:bool?, ogTitle?:string, ogDesc?:string}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) ShortLinkSettings
- [LOCK] ReviewCriterion `{id:string, label:string, fieldIds?:string[], allowNotApplicable?:bool}` `web/src/lib/go-api.ts -> BackendDraft` · [Data model](../DATA_MODEL.md) ReviewCriterion

## Critical flows and concurrency

1. [LOCK] List, then open -> reject inaccessible detail even IF the ID is known. SQL orders by updatedAt DESC, no tie breaker. `internal/platform/http/asset_handler.go -> HandleListAssets` `internal/platform/http/asset_handler.go -> authorizeAsset` `internal/asset/store.go -> SQLStore.ListAssets`

```text
IF explicit nonblank project_id -> parse AND verify
ELSE IF NOT Admin AND NOT SuperAdmin
  IF 0 assignments -> return [] before parsing limit
  IF 1 -> query that project
  IF >1 -> query workspace then retain only accessible rows
query active_assets within workspace AND optional project/type/status
apply limit ONLY AFTER scope filtering
```

2. [LOCK] Create -> feature key pages/microsites/links IF checker installed -> use supplied nonzero project or first assignment or zero UUID -> prepare -> lock project by ID AND workspace FOR KEY SHARE -> insert asset AND draft in one transaction. Any failure rolls both back. `internal/platform/http/asset_handler.go -> checkFeature` `internal/platform/http/asset_handler.go -> HandleCreateAsset` `internal/asset/service.go -> Service.CreateAsset` `internal/asset/store.go -> SQLStore.CreateAsset` `internal/platform/db/asset_mutation_integration_test.go -> TestPostgresAtomicAssetMutations`

```text
IF templateId supplied -> use template kind when found, instantiate with title/slug,
  override nonempty color, validate asset AND template fields
ELSE -> kind defaults page, generate UUID, trim title and slug
  blank title -> "Untitled " + kind, blank slug -> "asset-" + first 8 UUID characters
  color defaults #10b981, empty banner, solid bannerType, favorite false, views=clicks=0
  Draft, revision 1, createdAt=updatedAt=UTC now, owner=session user
  collectResponses=allowManual=true
  page -> required f_name (short, Full Name), f_email (email, Email Address, sensitive)
IF initialDraft -> apply metadata, prepare draft against baseline, force draft revision 1
template with unhashed PIN -> hash before commit, set PIN indicator
```

- [INTENTIONAL_RULE] A draft slug change MUST NOT change public lookup. Prior active slug stays reserved until republish. Failed collisions leave both metadata and draft intact. `internal/asset/audit_slug_integration_test.go -> TestPublishedSlugSurvivesDraftAndCannotBeReused` `internal/asset/audit_slug_integration_test.go -> TestPublishedSlugIsolationForMicrositeAndLink` `internal/platform/db/asset_mutation_integration_test.go -> TestPostgresAtomicAssetMutations`
- [LEGACY_QUIRK] OpenAPI requires title. Plain creation supplies a default even when omitted. Plain ValidateAsset does NOT apply metadata length caps. SQL columns enforce title 255, slug 100, color/bannerType 32 characters. `api/openapi.yaml -> CreateAssetRequest` `internal/asset/service.go -> Service.CreateAsset` `internal/asset/validator.go -> ValidateAsset` `migrations/000001_initial_schema.up.sql -> assets`

3. [LOCK] Confirm deletion -> scope + permission + revision -> configured Trash service receives actor, ID, revision and request ID, errors through trashError. Direct SQL fallback locks active row FOR UPDATE. Mismatch aborts. Set deleted_at and updated_at now, status Inactive, purge_after = now + retention_days ONLY IF auto_purge, else null. Increment asset AND draft revisions, update draft time. Cancel queued/processing exports and pending mail, mark processing mail delivery_unknown, clear affected leases and update timestamps. Commit together. Active view excludes deleted rows. Restore requires republishing for public access. `internal/platform/http/asset_handler.go -> HandleDeleteAsset` `internal/asset/store.go -> SQLStore.DeleteAsset` `migrations/000001_initial_schema.up.sql -> active_assets` `web/src/components/asset-table.tsx -> AssetTable`
- [LEGACY_QUIRK] Memory delete removes asset, draft and publication records immediately. PostgreSQL retains history/attachments. `internal/asset/store.go -> MemoryStore.DeleteAsset` `internal/platform/db/asset_mutation_integration_test.go -> TestPostgresAtomicAssetMutations`

- [LOCK] Trash ErrInvalid -> 400 INVALID_INPUT, ErrForbidden -> 403 FORBIDDEN, trash OR asset ErrNotFound -> 404 NOT_FOUND, trash OR asset ErrConflict -> 409 REVISION_CONFLICT, fallback -> 503 TRASH_UNAVAILABLE. `internal/platform/http/trash_handler.go -> trashError`
- [LOCK] Validate fields, page settings and microsite design in order. Validation failure -> ErrInvalidDraft. Preserve prior workflow statuses/categories, clear raw page/report/link/microsite passwords after hash handling, discard supplied block hashes, and default layout version 0 to 1 IF sections exist. `internal/asset/service.go -> prepareDraft`

## Catalog interactions

- [REDESIGN_CANDIDATE] Keep All/Mine and grid/list preferences per kind, default All and microsite grid or other list. Count scoped assets before filters. Match lowercase title + space + slug substring AND status AND favorites AND ownership. Show counts, clear filters or offer creation on empty. Page responses permission exposes People with access. Creators get blank creation and non-link template browsing. `web/src/views/assets.tsx -> Assets`
- [REDESIGN_CANDIDATE] Grid 12 per page, table 8, compact 5. Sort by updated descending, localized name ascending or engagement descending (link clicks ELSE views). Table headers toggle direction and reset page. Show status, owner, project, read-only marker and engagement. Mobile offers sort and row actions. `web/src/views/assets.tsx -> Assets` `web/src/components/asset-table.tsx -> sortAssets` `web/src/components/asset-table.tsx -> AssetTable`
- [LOCK] Copy ONLY IF Published. Link preview requires Published. Other previews allow edit OR Published. Share/QR action visible. Responses permission gates analytics. Editability gates edit, favorites and selection. Create gates duplicate. Select only editable visible rows, bulk move to eligible unarchived projects or confirm Inactive, clear selection and count successful updates. Failed deletion keeps confirmation open. `web/src/components/asset-table.tsx -> AssetActions` `web/src/components/asset-table.tsx -> AssetTable`
- [REDESIGN_CANDIDATE] Suggested slug = slugified title or asset. While used, append -2, -3 etc., trimming base to 64 minus suffix length and dropping trailing hyphens. Client creation omits templateId IF initialDraft supplied. Recovery lists project then loads matching slug detail or returns null. `web/src/lib/helpers.ts -> availableSlug` `web/src/lib/go-api.ts -> createGoAsset` `web/src/lib/go-api.ts -> recoverGoAsset`

## Quirks, Redesign Candidates & Ambiguities

- [LEGACY_QUIRK] Grid warns of permanent removal while list promises retained Trash records. Align both messages. `web/src/views/assets.tsx -> Assets` `web/src/components/asset-table.tsx -> AssetTable`
- [LEGACY_QUIRK] Choose a stable empty-list representation. SQL no matches can return null, no assignments returns []. `internal/asset/store.go -> SQLStore.ListAssets` `internal/platform/http/asset_handler.go -> HandleListAssets`

### Ambiguities

- Exact permitted nested omissions and additional API response redactions remain unverified. `web/src/lib/go-api.ts -> draftPayload` `internal/asset/service.go -> Service.CreateAsset` `internal/platform/http/asset_handler.go -> SanitizeDraftForAPI`

## Acceptance scenarios

- [LOCK] [PAGE-CATALOG-001](../fixtures/page-catalog.json) · Unassigned operator short-circuits before limit validation · `internal/platform/http/asset_handler.go -> HandleListAssets`
  - Given `{"role":"ContentEditor","assigned":[]}`
  - When `{"limit":"0"}`
  - Then `200` · result `{"assets":[]}` · effects `[]`
- [LOCK] [PAGE-CATALOG-002](../fixtures/page-catalog.json) · Apply maximum after project scope · `internal/platform/http/asset_handler.go -> HandleListAssets`
  - Given `{"role":"Admin","matchingCount":1001}`
  - When `{"limit":"1000"}`
  - Then `200` · result `{"count":1000}` · effects `[]`
- [LOCK] [PAGE-CATALOG-003](../fixtures/page-catalog.json) · Reject oversized limit · `internal/platform/http/asset_handler.go -> HandleListAssets`
  - Given `{"role":"Admin"}`
  - When `{"limit":"1001"}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [PAGE-CATALOG-004](../fixtures/page-catalog.json) · Deny explicit foreign assignment · `internal/platform/http/asset_handler.go -> HandleListAssets`
  - Given `{"assigned":["00000000-0000-4000-8000-000000000001"],"role":"ContentEditor"}`
  - When `{"project_id":"00000000-0000-4000-8000-000000000002"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [PAGE-CATALOG-005](../fixtures/page-catalog.json) · Blank page initializes both required inputs · `internal/asset/service.go -> Service.CreateAsset`
  - Given `{"assigned":["00000000-0000-4000-8000-000000000001"],"pages":true,"create":true}`
  - When `{"type":"page","title":"  ","slug":"abc"}`
  - Then `201` · result `{"asset":{"title":"Untitled page","projectId":"00000000-0000-4000-8000-000000000001","slug":"abc","revision":1,"status":"Draft"},"draft":{"revision":1,"fieldIds":["f_name","f_email"]}}` · effects `["One asset and one draft committed"]`
- [LOCK] [PAGE-CATALOG-006](../fixtures/page-catalog.json) · Repeated hyphens fail before insert · `internal/asset/validator.go -> ValidateSlug`
  - Given `{"assigned":["00000000-0000-4000-8000-000000000001"],"pages":true,"create":true}`
  - When `{"title":"Synthetic","slug":"a--b"}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [PAGE-CATALOG-007](../fixtures/page-catalog.json) · Ownership selects deleteOwn even with deleteOthers · `internal/platform/http/asset_handler.go -> HandleDeleteAsset`
  - Given `{"owner":true,"deleteOwn":false,"deleteOthers":true,"accessible":true}`
  - When `{"id":"00000000-0000-4000-8000-000000000003","expectedRevision":1}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [PAGE-CATALOG-008](../fixtures/page-catalog.json) · Concurrent revision change prevents direct deletion · `internal/platform/http/asset_handler.go -> HandleDeleteAsset`
  - Given `{"mode":"direct","owner":true,"deleteOwn":true,"accessible":true,"module":true,"revision":3}`
  - When `{"id":"00000000-0000-4000-8000-000000000003","expectedRevision":2}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [PAGE-CATALOG-009](../fixtures/page-catalog.json) · Direct deletion preserves uncertain mail outcome · `internal/asset/store.go -> SQLStore.DeleteAsset`
  - Given `{"mode":"direct SQL","authorized":true,"revision":2,"draftRevision":2,"email":"processing","export":"queued","auto_purge":false}`
  - When `{"id":"00000000-0000-4000-8000-000000000003","expectedRevision":2}`
  - Then `200` · result `{"deleted":true}` · effects `["Asset Inactive and hidden, both revisions 3, purge_after null","Email delivery_unknown and export cancelled, leases cleared"]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1012-1135, 3863-3914, 4231-4278 | API schema · `/api/v1/assets`, `/api/v1/assets/{id}`, `Asset` |
| `internal/asset/audit_slug_integration_test.go` | Primary 1-98 | Go checks · `TestPublishedSlugSurvivesDraftAndCannotBeReused`, `TestPublishedSlugIsolationForMicrositeAndLink` |
| `internal/asset/metadata.go` | Primary 1-47 | Domain rules · `Metadata`, `applyMetadata` |
| `internal/asset/model.go` | Primary 1-27, 513-536 | Domain rules · `AssetType`, `AssetStatus`, `Asset` |
| `internal/asset/persistence_regression_test.go` | Primary 1-90 | Go checks · `TestAtomicCreationMetadataAndDeletion` |
| `internal/asset/project_scope_test.go` | Primary 1-36 | Go checks · `TestPostgresCreateAssetRejectsForeignProject` |
| `internal/asset/review1310_test.go` | Primary 1-141 | Go checks · `TestMemoryLookupValidationAllowsCallbacksAndRejectsChangedDraft`, `TestCascadingContractAndInvalidParents`, `TestPublishLookupDependencyScopeAndHistoricalVersion` |
| `internal/asset/service.go` | Primary 1-25, 41-213, 369-372, 488-492 | Domain rules · `CreateAssetRequest`, `Service`, `NewService` |
| `internal/asset/store.go` | Primary 1-164, 449-460, 694-890, 1354-1370, 1481-1536 | Persistence · `Store`, `DatasetPageLink`, `datasetIDForLink` |
| `internal/asset/validator.go` | Primary 1-62, 295-311 | Domain rules · `ValidateSlug`, `ValidateAsset`, `slugRegex` |
| `internal/platform/db/asset_mutation_integration_test.go` | Primary 1-129 | Go checks · `TestPostgresAtomicAssetMutations` |
| `internal/platform/http/asset_delete_test.go` | Primary 1-67 | Go checks · `TestDeleteAssetScopePermissionFeatureAndRevision` |
| `internal/platform/http/asset_handler.go` | Primary 1-85, 103-287, 526-591 | HTTP handling · `AssetHandler`, `NewAssetHandler`, `AssetHandler.SetTrashService` |
| `internal/platform/http/asset_handler_test.go` | Primary 1-382 | Go checks · `TestAssetHandler_Templates`, `TestAssetHandler_CreateAndDraftLifecycle`, `TestAssetHandler_PreviewEndpoint` |
| `internal/platform/http/server.go` | Primary 286-289 | HTTP handling · `GET /api/v1/assets`, `POST /api/v1/assets`, `DELETE /api/v1/assets/{id}` |
| `migrations/000001_initial_schema.up.sql` | Primary 169-230 | Schema change · `assets`, `character`, `active_assets` |
| `web/src/components/asset-table.tsx` | Primary 1-148 | User actions · `AssetSort`, `sortAssets`, `AssetActions` |
| `web/src/lib/helpers.ts` | Primary 12-25 | Client rules · `availableSlug`, `compact`, `fullNumber` |
| `web/src/lib/types.ts` | Primary 1-3, 242-253 | Data types · `AssetType`, `AssetStatus`, `Asset` |
| `web/src/styles/workspace.css` | Primary 513-577 | Layout · `.create-asset-dialog`, `.create-sheet-handle`, `.creation-type-grid` |
| `web/src/views/assets.tsx` | Primary 1-167 | Screen · `Assets`, `all`, `myCount` |
| `web/src/lib/go-api.ts` | Context (page-working-copies) 29-64, 377-420, 524-532, 652-726, 1491-1510, 1867-1873 | Client API · `BackendAsset`, `BackendDraft`, `loadGoAssetDetail` |

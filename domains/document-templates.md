# Page document templates and file usage

Documents & HR services · stage 8 · 11 files · 2911 LOC (2737 primary) · 7 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [document-variables](document-variables.md), [document-settings](document-settings.md)

## Behavior and critical flows [LOCK]


### Access and editor

- Every route -> session AND configured studio AND no explicit false documentStudio flag. Missing auth -> 401 UNAUTHORIZED, explicit false -> 403 FEATURE_DISABLED, service absent -> 503 SERVICE_UNAVAILABLE. Feature lookup failure continues. Resolve workspace from auth. Page must belong to an accessible project under role and assigned project IDs. `internal/platform/http/document_studio_handler.go -> requireAuthAndFeature` `internal/platform/http/document_studio_handler.go -> docStudioActor` `internal/documentstudio/service.go -> checkProjectAccess` `internal/documentstudio/service.go -> TemplatePageMeta`
- Read template, list or image -> edit OR approve OR responses. List with optional trimmed asset_id (fallback assetId) UUID checks project, unscoped list filters per visible page. active_only trimmed case-insensitive true OR literal 1 -> active only. Return nondeleted templates by priority, createdAt, id ascending. Page presets -> edit OR create -> resolve by page slug and UUID -> templates array. `internal/platform/http/document_studio_handler.go -> HandleListTemplates` `internal/platform/http/document_studio_handler.go -> HandleGetTemplate` `internal/platform/http/document_studio_handler.go -> HandleGetTemplateAsset` `internal/documentstudio/service.go -> ListTemplates` `internal/documentstudio/store.go -> ListTemplates` `internal/platform/http/document_studio_handler.go -> HandlePageTemplatePresets`
- [REDESIGN_CANDIDATE] Page studio -> pick saved draft OR blank OR preset. Editable sdm- pages fetch HR presets. Edit options and blocks -> sample preview fit/scale, print, DOCX. Hide sample footer for supporting purpose. Block DOCX IF export disabled AND no preview exception. Saving disables repeat and clean existing saves. Success refreshes list, 409 reloads latest, other failures show error. `web/src/components/document-studio/page-document-studio.tsx -> PageDocumentStudio` `web/src/components/document-studio/page-document-studio.tsx -> PaperPreview`

### Write algorithm

- Create or update -> create OR edit. Decode <=512 KiB DocumentTemplate directly, PUT requires additional integer expectedRevision. Required trimmed name 1..200 bytes. Create requires accessible assetId, stamps workspace/owner/updater, generates missing ID. IF source=workspace OR layout empty THEN use workspace head. Fill missing page size, font family, size, all-zero margins and number pattern from settings. Update fixes ID, workspace and page to original scope, sets updater and clears custom head IF source=workspace. `internal/platform/http/document_studio_handler.go -> HandleCreateTemplate` `internal/platform/http/document_studio_handler.go -> HandleUpdateTemplate` `internal/platform/http/document_studio_handler.go -> docStudioMaxJSONBytes` `internal/documentstudio/service.go -> CreateTemplate` `internal/documentstudio/service.go -> UpdateTemplate` `internal/documentstudio/store.go -> CreateTemplate`
- Validate against draft fields. Empty purpose is issuable. supporting/reference are inactive and nondefault. Priority zero -> 100 (1..10000). Blocks <=60. `FieldCondition {fieldId:string,operator:string,value:string}` supports equals, not_equals, contains, is_empty and is_not_empty. Grid cells represent a string matrix. Reject new image references unless workspace image AND usable AND scan neither pending nor quarantined AND JPEG/PNG. Retained references skip recheck. `internal/documentstudio/service.go -> NormalizeAndValidateTemplate` `internal/documentstudio/model.go -> DocumentTemplate` `internal/documentstudio/model.go -> DocumentBlock` `internal/documentstudio/service.go -> validateImageRefs` `internal/documentstudio/service.go -> validateAssetIDList`
- Transaction -> insert revision=1 OR lock live workspace row and require revision match then increment. IF setting default THEN clear other live defaults on same page AND increment their revisions. Rebuild published document_template usages for the page from every live letterhead/block, deduplicate by file ID + slot and restrict files to workspace -> commit. Any failure aborts transaction. Audit document_template_created/updated/deleted after respective success. `internal/documentstudio/store.go -> CreateTemplate` `internal/documentstudio/store.go -> UpdateTemplate` `internal/documentstudio/store.go -> syncPageDocumentUsagesTx` `internal/documentstudio/service.go -> CreateTemplate` `internal/documentstudio/service.go -> UpdateTemplate` `internal/documentstudio/service.go -> DeleteTemplate`
- DELETE -> delete-own OR delete-others grant. Additionally require owner OR delete-others OR super_admin OR admin. Parse expectedRevision integer from query first, else JSON body <=8 KiB. Lock live row, check revision IF nonnegative, soft-delete with deleting actor, clear default AND active -> rebuild usages -> commit -> 200 {deleted:true}. `internal/platform/http/document_studio_handler.go -> HandleDeleteTemplate` `internal/documentstudio/service.go -> DeleteTemplate` `internal/documentstudio/store.go -> DeleteTemplate`
- Settings persistence -> lock workspace row -> compare expectedRevision -> normalize and increment revision by 1 -> replace document_settings JSON and update timestamp -> commit. `internal/documentstudio/store.go -> UpdateDocumentSettings`

### Read results and errors

- Single success wraps template:DocumentTemplate, collection wraps templates:DocumentTemplate[]. Asset stream ONLY IF referenced including workspace logos for inherited head. Private max-age 300 s, version ETag, nosniff. Inline ONLY IF MIME eligible AND non-SVG, otherwise attachment. `internal/platform/http/document_studio_handler.go -> HandleGetTemplate` `internal/platform/http/document_studio_handler.go -> HandleListTemplates` `internal/documentstudio/service.go -> OpenTemplateAsset` `internal/platform/http/document_studio_handler.go -> HandleGetTemplateAsset`
- Gate failure -> 403 FORBIDDEN. Malformed page preset UUID -> 400 INVALID_INPUT. Other malformed path and list UUIDs -> 400 INVALID_ID. Missing expectedRevision, malformed JSON OR validation -> 400 INVALID_INPUT. Missing record/unreferenced file -> 404 NOT_FOUND. Stale revision -> 409 REVISION_CONFLICT. Invalid asset -> 422 INVALID_MEDIA_REFERENCE, unsupported extension -> 422 UNSUPPORTED_MEDIA_FORMAT. Client surfaces status/code/message and falls back to API_ERROR. `internal/platform/http/document_studio_handler.go -> respondDocStudioError` `internal/platform/http/document_studio_handler.go -> HandlePageTemplatePresets` `internal/platform/http/document_studio_handler.go -> HandleUpdateTemplate` `internal/documentstudio/service.go -> validateAssetIDList` `internal/documentstudio/store.go -> UpdateTemplate` `web/src/lib/document-api.ts -> docRequest`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/document-template-presets` | session | — | 200 {templates} | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/document-template-presets` `internal/platform/http/document_studio_handler.go -> HandlePageTemplatePresets` |
| [REDESIGN_CANDIDATE] `GET /api/v1/document-templates` | session | ?asset_id, ?assetId, ?active_only | 200 {templates} | `internal/platform/http/server.go -> GET /api/v1/document-templates` `internal/platform/http/document_studio_handler.go -> HandleListTemplates` |
| [REDESIGN_CANDIDATE] `POST /api/v1/document-templates` | session | DocumentTemplate | 201 {template} | `internal/platform/http/server.go -> POST /api/v1/document-templates` `internal/platform/http/document_studio_handler.go -> HandleCreateTemplate` |
| [REDESIGN_CANDIDATE] `GET /api/v1/document-templates/{id}` | session | — | 200 {template} | `internal/platform/http/server.go -> GET /api/v1/document-templates/{id}` `internal/platform/http/document_studio_handler.go -> HandleGetTemplate` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/document-templates/{id}` | session | DocumentTemplate + {expectedRevision:int} | 200 {template} | `internal/platform/http/server.go -> PUT /api/v1/document-templates/{id}` `internal/platform/http/document_studio_handler.go -> HandleUpdateTemplate` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/document-templates/{id}` | session | ?expectedRevision:int OR {expectedRevision:int} | 200 {deleted} | `internal/platform/http/server.go -> DELETE /api/v1/document-templates/{id}` `internal/platform/http/document_studio_handler.go -> HandleDeleteTemplate` |
| [REDESIGN_CANDIDATE] `GET /api/v1/document-templates/{id}/assets/{file_asset_id}` | session | — | 200 asset stream | `internal/platform/http/server.go -> GET /api/v1/document-templates/{id}/assets/{file_asset_id}` `internal/platform/http/document_studio_handler.go -> HandleGetTemplateAsset` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePageTemplatePresets | 403 `FORBIDDEN` — Insufficient permissions to use document templates<br>400 `INVALID_INPUT` — A valid Page ID is required | `internal/platform/http/document_studio_handler.go -> HandlePageTemplatePresets` |
| HandleListTemplates | 403 `FORBIDDEN` — Insufficient permissions to view document templates<br>400 `INVALID_ID` — Invalid asset_id query parameter | `internal/platform/http/document_studio_handler.go -> HandleListTemplates` |
| HandleCreateTemplate | 403 `FORBIDDEN` — Insufficient permissions to create document templates<br>400 `INVALID_INPUT` — Malformed JSON body<br>400 `INVALID_INPUT` — assetId is required | `internal/platform/http/document_studio_handler.go -> HandleCreateTemplate` |
| HandleGetTemplate | 403 `FORBIDDEN` — Insufficient permissions to view document template<br>400 `INVALID_ID` — Invalid template ID | `internal/platform/http/document_studio_handler.go -> HandleGetTemplate` |
| HandleUpdateTemplate | 403 `FORBIDDEN` — Insufficient permissions to edit document templates<br>400 `INVALID_ID` — Invalid template ID<br>400 `INVALID_INPUT` — Malformed JSON body<br>400 `INVALID_INPUT` — expectedRevision is required | `internal/platform/http/document_studio_handler.go -> HandleUpdateTemplate` |
| HandleDeleteTemplate | 403 `FORBIDDEN` — Insufficient permissions to delete document templates<br>400 `INVALID_ID` — Invalid template ID<br>400 `INVALID_INPUT` — expectedRevision is required | `internal/platform/http/document_studio_handler.go -> HandleDeleteTemplate` |
| HandleGetTemplateAsset | 403 `FORBIDDEN` — Insufficient permissions to read template media<br>400 `INVALID_ID` — Invalid template ID<br>400 `INVALID_ID` — Invalid file asset ID | `internal/platform/http/document_studio_handler.go -> HandleGetTemplateAsset` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `MarginsMM` `{top:float64, right:float64, bottom:float64, left:float64}` `internal/documentstudio/model.go -> MarginsMM`
- `Letterhead` `{preset?:string, bannerWidthMm?:float64, bannerHeightMm?:float64, bannerTopMm?:float64, firstPageOnly?:boolean, layout:string, logoSize:string, logoLeftAssetId?:string, logoRightAssetId?:string, line1:string, line2:string, line3:string, borderStyle:string}` `internal/documentstudio/model.go -> Letterhead`
- `FieldRow` `{id:string, label:string, valueTemplate:string, condition?:FieldCondition or null}` `internal/documentstudio/model.go -> FieldRow`
- `DocumentBlock` `{columns?:string[], cells?:string[][], useVerifiedRows?:boolean, startNewPage?:boolean, id:string, type:string, condition?:FieldCondition or null, title?:string, numberTemplate?:string, attachmentLabel?:string, subject?:string, recipientBlock?:string, showDateRight?:boolean, body?:string, align?:string, intro?:string, rows?:FieldRow[], layout?:string, omitSignatureDate?:boolean, cityTemplate?:string, roleTitle?:string, signerName?:string, signerNip?:string, signatureImageAssetId?:string, secondaryRoleTitle?:string, secondarySignerName?:string, secondarySignerNip?:string, libraryAssetId?:string, caption?:string, widthMm?:float64, items?:string[], sizeMm?:float64}` `internal/documentstudio/model.go -> DocumentBlock`
- `DocumentTemplate` `{letterheadSource?:string, dateLocale?:string, purpose?:string, requiredFields?:string[], id:UUID, workspaceId:UUID, assetId:UUID, ownerId?:UUID or null, name:string, isDefault:boolean, isActive:boolean, priority:int, matchRule?:FieldCondition or null, pageSize:string, fontFamily:string, fontSizePt:int, marginsMm:MarginsMM, defaultNumberPattern:string, letterhead:Letterhead, blocks:DocumentBlock[], revision:int, createdAt:timestamp, updatedAt:timestamp, updatedBy?:UUID or null}` `internal/documentstudio/model.go -> DocumentTemplate`
- `IssuedDocument` `{id:UUID, workspaceId:UUID, assetId:UUID, submissionId:UUID, documentTemplateId?:UUID or null, templateName:string, letterNumber:string, letterDate:string, issueCity:string, signerName:string, signerNip:string, signerTitle:string, format:string, issuedBy?:UUID or null, issuedByName:string, issuedAt:timestamp, metadata?:map[string]any}` `internal/documentstudio/model.go -> IssuedDocument`
- `SignatoryPreset` `{id:string, label:string, roleTitle:string, signerName:string, signerNip:string, signatureImageAssetId?:string, isDefault:boolean}` `internal/documentstudio/model.go -> SignatoryPreset`
- `DocumentSettings` `{revision:int, defaultCity:string, defaultNumberPattern:string, defaultDateLocale:string, footerTemplate:string, defaultPageSize:string, defaultFontFamily:string, defaultFontSizePt:int, defaultMarginsMm:MarginsMM, defaultLetterhead:Letterhead, defaultSignatories:SignatoryPreset[], requireApprovedBeforeIssue:boolean, requireLetterNumber:boolean, allowPrintExport:boolean, allowDocxExport:boolean, allowDocxPreviewWhenDisabled:boolean}` `internal/documentstudio/model.go -> DocumentSettings`
- `SubmissionDocumentsView` `{templates:DocumentTemplate[], issuedDocuments:IssuedDocument[], recommendedTemplateId?:UUID or null, matchedRuleSummary?:string, suggestedLetterNumber?:string, settings:DocumentSettings, blockedReason?:string, blockedMessage?:string, includeSensitive:boolean}` `internal/documentstudio/model.go -> SubmissionDocumentsView`
- `IssueRequest` `{verifiedRows?:string[][], expectedSettingsRevision?:int or null, templateId?:UUID or null, template?:DocumentTemplate or null, format:string, recordIssuance:boolean, issueKey?:UUID or null, autoLetterNumber?:boolean, letterNumber:string, letterDate:string, issueCity:string, signerName:string, signerNip:string, signerTitle:string, confirmSignatureImage:boolean}` `internal/documentstudio/model.go -> IssueRequest`
- `IssueResponse` `{settingsRevision?:int, record?:IssuedDocument or null, template:DocumentTemplate, renderedBlocks:DocumentBlock[], variables:map[string]string, footerText?:string, matchedAuto:boolean}` `internal/documentstudio/model.go -> IssueResponse`
- `PreviewDOCXRequest` `{templateId?:UUID or null, template?:DocumentTemplate or null, variables?:map[string]string}` `internal/documentstudio/model.go -> PreviewDOCXRequest`

## Owner decisions

- [LEGACY_QUIRK] Negative DELETE revision bypasses the conflict check. PUT still compares all revisions. `internal/platform/http/document_studio_handler.go -> HandleDeleteTemplate` `internal/documentstudio/store.go -> DeleteTemplate` `internal/documentstudio/store.go -> UpdateTemplate`

## Acceptance scenarios

- [LOCK] [DOCUMENT-TEMPLATES-001](../fixtures/document-templates.json) · First revision on insert · `internal/documentstudio/store.go -> CreateTemplate`
  - Given `{"access":true,"pageExists":true}`
  - When `{"name":"Sample","assetId":"00000000-0000-4000-8000-000000000001"}`
  - Then `201` · result `{"revision":1}` · effects `[]`
- [LOCK] [DOCUMENT-TEMPLATES-002](../fixtures/document-templates.json) · Replace page default · `internal/documentstudio/store.go -> UpdateTemplate`
  - Given `{"revision":2,"otherDefaultRevision":4}`
  - When `{"expectedRevision":2,"isDefault":true,"name":"Next"}`
  - Then `200` · result `{"revision":3,"otherDefaultRevision":5,"otherDefault":false}` · effects `[]`
- [LOCK] [DOCUMENT-TEMPLATES-003](../fixtures/document-templates.json) · Reject stale update · `internal/documentstudio/store.go -> UpdateTemplate`
  - Given `{"revision":4}`
  - When `{"expectedRevision":3,"name":"Next"}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [DOCUMENT-TEMPLATES-004](../fixtures/document-templates.json) · Revision required · `internal/platform/http/document_studio_handler.go -> HandleDeleteTemplate`
  - Given `{"session":true,"deleteOwn":true}`
  - When `{"body":{}}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [DOCUMENT-TEMPLATES-005](../fixtures/document-templates.json) · Cannot delete colleague template · `internal/documentstudio/service.go -> DeleteTemplate`
  - Given `{"deleteOwn":true,"deleteOthers":false,"owner":false,"role":"custom"}`
  - When `{"expectedRevision":2}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [DOCUMENT-TEMPLATES-006](../fixtures/document-templates.json) · Reject unlinked image · `internal/documentstudio/service.go -> OpenTemplateAsset`
  - Given `{"access":true,"referenced":false}`
  - When `{"file_asset_id":"00000000-0000-4000-8000-000000000001"}`
  - Then `404` · result `{"code":"NOT_FOUND"}` · effects `[]`
- [LOCK] [DOCUMENT-TEMPLATES-007](../fixtures/document-templates.json) · Malformed identifier at GET /api/v1/document-templates/{id} · `internal/platform/http/document_studio_handler.go -> HandleGetTemplate`
  - Given `{"access":"authorized"}`
  - When `{"operation":"GET /api/v1/document-templates/{id}","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 3320-3340, 3357-3415 | API schema · `/api/v1/assets/{id}/document-template-presets`, `/api/v1/workspace/document-settings/presets/feb-ui`, `/api/v1/document-templates` |
| `internal/documentstudio/model.go` | Primary 1-288 | Domain rules · `MarginsMM`, `Letterhead`, `FieldRow` |
| `internal/documentstudio/service.go` | Primary 1-411, 990-1043 | Domain rules · `Service`, `NewService`, `toFileAssetActor` |
| `internal/documentstudio/service_test.go` | Primary 1-254 | Go checks · `TestParityFixture`, `cond/`, `vars/` |
| `internal/documentstudio/store.go` | Primary 1-505 | Persistence · `SubmissionContext`, `PageMeta`, `Store` |
| `internal/platform/http/document_studio_handler.go` | Primary 1-55, 84-360 | HTTP handling · `DocumentStudioHandler`, `NewDocumentStudioHandler`, `DocumentStudioHandler.SetFeatures` |
| `internal/platform/http/server.go` | Primary 455-461 · Context (document-settings) 451-453, 465-470 | HTTP handling · `GET /api/v1/assets/{id}/document-template-presets`, `GET /api/v1/document-templates`, `POST /api/v1/document-templates` |
| `migrations/000011_document_studio_module.up.sql` | Primary 1-54 | Schema change · `workspaces`, `document_templates`, `uq_document_templates_default_per_asset` |
| `web/src/components/document-studio/page-document-studio.tsx` | Primary 1-635 | Screen · `DocumentPageSize`, `DocumentSettings`, `DocumentTemplate` |
| `web/src/lib/document-api.ts` | Primary 1-117 | Client API · `DocumentApiError`, `febUILetterheadURL`, `listPageDocumentPresets` |
| `web/src/lib/document-types.ts` | Context (document-variables) 1-26, 43-129, 254-305 | Data types · `DocumentPageSize`, `DocumentFontFamily`, `DocumentDateLocale` |

# Workspace Document Studio defaults and media

Documents & HR services · stage 8 · 14 files · 2860 LOC (1688 primary) · 4 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-settings](workspace-settings.md), [file-library](file-library.md)

## Behavior and critical flows [LOCK]


### Access and editor

- Session -> workspace ID and user from auth. All four requests require auth (401 UNAUTHORIZED), reject explicit documentStudio=false (403 FEATURE_DISABLED), require configured service (503 SERVICE_UNAVAILABLE). Missing flag OR failed lookup does not disable the module. Built-in FEB UI image GET needs no further permission and returns the built-in JPEG. `internal/platform/http/document_studio_handler.go -> requireAuthAndFeature` `internal/platform/http/document_studio_handler.go -> HandleFEBUILetterhead` `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettingsAsset`
- Read defaults OR current asset ONLY IF edit OR approve OR responses OR settings. PUT ONLY IF settings. Otherwise 403 FORBIDDEN. GET/PUT 200 {settings:DocumentSettings}. PUT accepts the fields inline AND a required integer expectedRevision. Decode capped at 64 KiB -> 400 INVALID_INPUT on decode failure OR absent/null revision. `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettings` `internal/platform/http/document_studio_handler.go -> HandleUpdateDocumentSettings` `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettingsAsset`
- [REDESIGN_CANDIDATE] Settings -> paper, font, margins, locale, city, number, footer, letterhead, reusable signers and issuance policy. FEB UI picks banner width 188.65, height 22.05, top 4 mm. Reset preserves revision. Require signer role AND full name. Save disabled IF read-only OR saving OR clean OR demo. On conflict preserve edits and offer reload. `web/src/views/settings/tab-document-studio.tsx -> DocumentStudioSettings` `web/src/components/document-studio/letterhead-editor.tsx -> LetterheadEditor`

### Settings record

- `DocumentSettings {revision:int, defaultCity:string, defaultNumberPattern:string, defaultDateLocale:string, footerTemplate:string, defaultPageSize:string, defaultFontFamily:string, defaultFontSizePt:int, defaultMarginsMm:MarginsMM, defaultLetterhead:Letterhead, defaultSignatories:SignatoryPreset[], requireApprovedBeforeIssue:boolean, requireLetterNumber:boolean, allowPrintExport:boolean, allowDocxExport:boolean, allowDocxPreviewWhenDisabled:boolean}` `internal/documentstudio/model.go -> DocumentSettings`
- `MarginsMM {top:float64, right:float64, bottom:float64, left:float64}` `internal/documentstudio/model.go -> MarginsMM`
- `Letterhead {preset?:string, bannerWidthMm?:float64, bannerHeightMm?:float64, bannerTopMm?:float64, firstPageOnly?:boolean, layout:string, logoSize:string, logoLeftAssetId?:string, logoRightAssetId?:string, line1:string, line2:string, line3:string, borderStyle:string}` `internal/documentstudio/model.go -> Letterhead`
- `SignatoryPreset {id:string, label:string, roleTitle:string, signerName:string, signerNip:string, signatureImageAssetId?:string, isDefault:boolean}` `internal/documentstudio/model.go -> SignatoryPreset`
- Default -> Jakarta, `{seq}/DOC/{year}`, en, footer workspace_name and receipt_number tokens separated by a middle dot and Receipt label, A4, Times New Roman 12, 20/20/20/25 mm top/right/bottom/left, left/md/double head, empty signers. Require number, allow both formats, approval and disabled-DOCX preview off. `internal/documentstudio/model.go -> DefaultDocumentSettings`
- PUT -> normalize and validate -> compare referenced IDs against current defaults -> validate additions -> update workspace at expected revision -> audit document_settings_updated with revision and policy summary. Invalid settings -> 400 INVALID_INPUT. Stale write -> 409 REVISION_CONFLICT. Other unexpected failures -> 500 INTERNAL_ERROR. `internal/documentstudio/service.go -> UpdateDocumentSettings` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- Validation contract shared with document variables. City <=100, number pattern <=120, footer <=200 bytes. Locale en/id, A4/F4, Times New Roman/Arial, 11/12 pt, margins 5..60 mm. At least one export enabled. <=20 signatories, unique IDs, at most one default, optional UUID signature. Banner requires FEB UI preset OR left image. `internal/documentstudio/service.go -> NormalizeAndValidateDocumentSettings` `web/src/views/settings/tab-document-studio.tsx -> DocumentStudioSettings`
- IF references exist THEN require file service. Skip retained IDs. For each addition require existing image AND scan neither pending nor quarantined AND CanUse ELSE 422 INVALID_MEDIA_REFERENCE. Require case-insensitive .png/.jpg/.jpeg ELSE 422 UNSUPPORTED_MEDIA_FORMAT. `internal/documentstudio/service.go -> validateAssetIDList` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- GET media -> parse file_asset_id UUID ELSE 400 INVALID_ID -> require reference in current settings ELSE 404 NOT_FOUND -> workspace-scoped stream with original MIME, nosniff, private 300 s cache and ID/version ETag. Inline ONLY IF inline-safe AND non-SVG, else attachment with sanitized name. `internal/documentstudio/service.go -> OpenSettingsAsset` `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettingsAsset` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- [INTENTIONAL_RULE] IF template source=workspace THEN replace head at use time. IF inherited layout=left AND no left logo AND line1 empty THEN insert `{{workspace_name}}`. `internal/documentstudio/service.go -> resolveTemplateLetterhead`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/document-settings/presets/feb-ui` | session | — | 200 JPEG | `internal/platform/http/server.go -> GET /api/v1/workspace/document-settings/presets/feb-ui` `internal/platform/http/document_studio_handler.go -> HandleFEBUILetterhead` |
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/document-settings` | session | — | 200 {settings} | `internal/platform/http/server.go -> GET /api/v1/workspace/document-settings` `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettings` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/workspace/document-settings` | session | DocumentSettings + {expectedRevision:int} | 200 {settings} | `internal/platform/http/server.go -> PUT /api/v1/workspace/document-settings` `internal/platform/http/document_studio_handler.go -> HandleUpdateDocumentSettings` |
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/document-settings/assets/{file_asset_id}` | session | — | 200 asset stream | `internal/platform/http/server.go -> GET /api/v1/workspace/document-settings/assets/{file_asset_id}` `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettingsAsset` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetDocumentSettings | 403 `FORBIDDEN` — Insufficient permissions to view document settings | `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettings` |
| HandleUpdateDocumentSettings | 403 `FORBIDDEN` — Insufficient permissions to update document settings<br>400 `INVALID_INPUT` — Malformed JSON body<br>400 `INVALID_INPUT` — expectedRevision is required | `internal/platform/http/document_studio_handler.go -> HandleUpdateDocumentSettings` |
| HandleGetDocumentSettingsAsset | 401 `UNAUTHORIZED` — Authentication required<br>403 `FEATURE_DISABLED` — Document Studio module is disabled for this workspace<br>403 `FORBIDDEN` — Insufficient permissions to read workspace document media<br>503 `SERVICE_UNAVAILABLE` — Document Studio service is not configured<br>400 `INVALID_ID` — Invalid file asset ID | `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettingsAsset` |

## Owner decisions

- [LEGACY_QUIRK] Missing role defaults to editable in the editor. The server still enforces settings permission. `web/src/views/settings/tab-document-studio.tsx -> DocumentStudioSettings` `internal/platform/http/document_studio_handler.go -> HandleUpdateDocumentSettings`

## Acceptance scenarios

- [LOCK] [DOCUMENT-SETTINGS-001](../fixtures/document-settings.json) · Reviewer reads defaults · `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettings`
  - Given `{"session":true,"permissions":["approve"]}`
  - When `{"operation":"GET"}`
  - Then `200` · result `{"field":"settings"}` · effects `[]`
- [LOCK] [DOCUMENT-SETTINGS-002](../fixtures/document-settings.json) · Revision zero is present · `internal/platform/http/document_studio_handler.go -> HandleUpdateDocumentSettings`
  - Given `{"session":true,"permissions":["settings"],"revision":0}`
  - When `{"expectedRevision":0,"allowPrintExport":true}`
  - Then `200` · result `{"field":"settings"}` · effects `[]`
- [LOCK] [DOCUMENT-SETTINGS-003](../fixtures/document-settings.json) · Omitted write fence · `internal/platform/http/document_studio_handler.go -> HandleUpdateDocumentSettings`
  - Given `{"session":true,"permissions":["settings"]}`
  - When `{"allowPrintExport":true}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [DOCUMENT-SETTINGS-004](../fixtures/document-settings.json) · Reject unreferenced asset · `internal/documentstudio/service.go -> OpenSettingsAsset`
  - Given `{"references":[]}`
  - When `{"file_asset_id":"00000000-0000-4000-8000-000000000001"}`
  - Then `404` · result `{"code":"NOT_FOUND"}` · effects `[]`
- [LOCK] [DOCUMENT-SETTINGS-005](../fixtures/document-settings.json) · Reviewer cannot save · `internal/platform/http/document_studio_handler.go -> HandleUpdateDocumentSettings`
  - Given `{"session":true,"permissions":["approve"]}`
  - When `{"expectedRevision":1}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [DOCUMENT-SETTINGS-006](../fixtures/document-settings.json) · Disallow pending image · `internal/documentstudio/service.go -> validateAssetIDList`
  - Given `{"scan":"pending","assetExists":true}`
  - When `{"addImage":true}`
  - Then `422` · result `{"code":"INVALID_MEDIA_REFERENCE"}` · effects `[]`
- [LOCK] [DOCUMENT-SETTINGS-007](../fixtures/document-settings.json) · Missing authenticated principal at GET /api/v1/workspace/document-settings/assets/{file_asset_id} · `internal/platform/http/document_studio_handler.go -> HandleGetDocumentSettingsAsset`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/workspace/document-settings/assets/{file_asset_id}"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 3446-3471 · Context (document-templates) 3320-3340, 3357-3415 | API schema · `/api/v1/workspace/document-settings`, `/api/v1/workspace/document-settings/assets/{file_asset_id}`, `/api/v1/assets/{id}/document-template-presets` |
| `internal/platform/http/document_studio_handler.go` | Primary 462-557, 567-608 · Context (document-templates) 1-55, 84-360 | HTTP handling · `DocumentStudioHandler.HandleGetDocumentSettings`, `DocumentStudioHandler.HandleUpdateDocumentSettings`, `DocumentStudioHandler.HandleGetDocumentSettingsAsset` |
| `internal/platform/http/server.go` | Primary 451-453, 465-470 · Context (document-templates) 455-461 | HTTP handling · `GET /api/v1/workspace/document-settings/presets/feb-ui`, `GET /api/v1/workspace/document-settings`, `PUT /api/v1/workspace/document-settings` |
| `migrations/000020_document_template_defaults.up.sql` | Primary 1-5 | Schema change · `document_templates` |
| `web/src/components/document-studio/document-presets-modal.tsx` | Primary 1-101 | User actions · `DocumentPresetsModal`, `letterChoices` |
| `web/src/components/document-studio/letterhead-editor.tsx` | Primary 1-267 | User actions · `LetterheadEditor`, `SUPPORTED_EXTS`, `resolveUrl` |
| `web/src/lib/document-api.ts` | Primary 118-130 | Client API · `getDocumentSettings`, `updateDocumentSettings` |
| `web/src/lib/document-presets.ts` | Primary 1-207 | Client rules · `DocumentPresetDefinition`, `DOCUMENT_PRESETS`, `questionRows` |
| `web/src/lib/document-types.ts` | Primary 27-42, 130-158, 224-253 | Data types · `DocumentLetterhead`, `DocumentSignatoryPreset`, `DocumentSettings` |
| `web/src/views/settings/tab-document-studio.tsx` | Primary 1-619 | Screen · `DocumentDateLocale`, `DocumentFontFamily`, `DocumentPageSize` |
| `web/tests/backend/document-studio-settings-docker.spec.ts` | Primary 1-173 | Browser scenarios · `resetWorkspaceDocumentSettings` |
| `web/tests/backend/feb-ui-letterhead-docker.spec.ts` | Primary 1-55 | Browser scenarios · `FEB UI workspace letterhead is inherited and embedded in Word` |
| `internal/documentstudio/model.go` | Context (document-templates) 1-288 | Domain rules · `MarginsMM`, `Letterhead`, `FieldRow` |
| `internal/documentstudio/service.go` | Context (document-templates) 1-411, 990-1043 | Domain rules · `Service`, `NewService`, `toFileAssetActor` |

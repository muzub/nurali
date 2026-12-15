# Browser paper preview and Print/PDF

Documents & HR services · stage 8 · 16 files · 2376 LOC (1354 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [document-rendering](document-rendering.md)

## Behavior and critical flows [LOCK]


### Inputs and scope

- Page editor or issuing operator -> browser document preview -> print using the supplied template and rendered blocks. No independent permission check in print view. A missing document environment OR null template returns no output. Scoped images use template or settings URLs. FEB UI JPEG responses cache privately for 3600 s. Separate Word action requires studio session and edit OR approve, rate 20/user/minute. `web/src/components/document-studio/document-print-portal.tsx -> DocumentPrintPortal` `web/src/components/document-studio/document-paper-view.tsx -> DocumentPaperView` `internal/docx/banner.go -> ServeFEBUILetterhead` `internal/platform/http/document_studio_handler.go -> HandlePreviewDOCX`
- `DocumentPrintPortal {template:DocumentTemplate|null, blocks:DocumentBlock[], vars:Record<string,string>, footerText?:string}`. Paper view also accepts optional printMode:boolean and assetUrlMode:template/settings. `web/src/components/document-studio/document-print-portal.tsx -> DocumentPrintPortal` `web/src/components/document-studio/document-paper-view.tsx -> DocumentPaperView`
- `DocumentTemplate {letterheadSource?:string, dateLocale?:string, purpose?:string, requiredFields?:string[], id:UUID, workspaceId:UUID, assetId:UUID, ownerId?:UUID or null, name:string, isDefault:boolean, isActive:boolean, priority:int, matchRule?:FieldCondition or null, pageSize:string, fontFamily:string, fontSizePt:int, marginsMm:MarginsMM, defaultNumberPattern:string, letterhead:Letterhead, blocks:DocumentBlock[], revision:int, createdAt:timestamp, updatedAt:timestamp, updatedBy?:UUID or null}` `internal/documentstudio/model.go -> DocumentTemplate`
- `MarginsMM {top:float64, right:float64, bottom:float64, left:float64}` `internal/documentstudio/model.go -> MarginsMM`
- `Letterhead {preset?:string, bannerWidthMm?:float64, bannerHeightMm?:float64, bannerTopMm?:float64, firstPageOnly?:boolean, layout:string, logoSize:string, logoLeftAssetId?:string, logoRightAssetId?:string, line1:string, line2:string, line3:string, borderStyle:string}` `internal/documentstudio/model.go -> Letterhead`
- `DocumentBlock {columns?:string[], cells?:string[][], useVerifiedRows?:boolean, startNewPage?:boolean, id:string, type:string, condition?:FieldCondition or null, title?:string, numberTemplate?:string, attachmentLabel?:string, subject?:string, recipientBlock?:string, showDateRight?:boolean, body?:string, align?:string, intro?:string, rows?:FieldRow[], layout?:string, omitSignatureDate?:boolean, cityTemplate?:string, roleTitle?:string, signerName?:string, signerNip?:string, signatureImageAssetId?:string, secondaryRoleTitle?:string, secondarySignerName?:string, secondarySignerNip?:string, libraryAssetId?:string, caption?:string, widthMm?:float64, items?:string[], sizeMm?:float64}` `internal/documentstudio/model.go -> DocumentBlock`
- `FieldRow {id:string, label:string, valueTemplate:string, condition?:FieldCondition or null}` `internal/documentstudio/model.go -> FieldRow`
- `FieldCondition {fieldId:string,operator:string,value:string}`. Grid cells are strings grouped in rows. `DocumentVariableContext {receiptNumber:string,submittedAt:string,reviewStatus:string,pageTitle:string,projectName:string,workspaceName:string,workspaceTz?:string,dateLocale?:en/id,assignedOfficer?:string,includeSensitive:boolean,publishedFields:Field[],answers:Record<string,SubmissionAnswerLike|unknown>,letterNumber?:string,letterDate?:string,issueCity?:string,signerName?:string,signerNip?:string,signerTitle?:string}`. `SubmissionAnswerLike {field_id?:string,type?:string,label?:string,value?:unknown}`. `web/src/lib/document-renderer.ts -> DocumentVariableContext` `web/src/lib/document-renderer.ts -> SubmissionAnswerLike` `web/src/lib/document-renderer.ts -> evaluateDocumentCondition` `web/src/lib/document-renderer.ts -> renderBlocksWithVariables`

### Browser computation

- Answers -> published metadata first, wrapper type next, short fallback. Skip heading, markdown and break. PIN by either source OR sensitive without includeSensitive -> four bullets in ID AND field:ID slots. Else format and fill both. Workspace zone defaults Asia/Jakarta. Dates use selected month names and numeric day/year. Sample mode masks sensitive examples. `web/src/lib/document-renderer.ts -> buildDocumentVariables` `web/src/lib/document-renderer.ts -> formatFieldAnswer` `web/src/lib/document-renderer.ts -> formatLetterDateDisplay` `web/src/lib/document-renderer.ts -> buildSampleVariables`
- Number pattern blank -> `{seq}/DOC/{year}`. Replace seq with max(1,trunc(seq)) padded to >=3 digits, receipt trimmed, local year four digits, month two digits and roman_month I..XII. Substitute `{{key}}` in a single pass using trimmed own keys. Missing keys -> empty. Single braces remain. `web/src/lib/document-renderer.ts -> formatLetterNumberPattern` `web/src/lib/document-renderer.ts -> substitutePlaceholders`
- Recommendation -> active templates with matching field rule, order by priority then creation ascending. Else lowest priority default then lowest priority active. No active -> {matchedRule:false}. Rule match includes template, matchedRule=true and summary. `web/src/lib/document-renderer.ts -> selectRecommendedTemplate`
- Condition -> trim values and case-fold, split comma strings for item tests. equals requires one equal item. not_equals requires none (IF empty, target must be nonblank). contains requires nonempty target in any item OR unsplit text. is_empty checks empty list OR blank joined text, is_not_empty inverse. Missing OR unknown condition passes. IF answers supplied THEN filter failing blocks and field rows. Substitute text, grid cells, metadata and signer fields. `web/src/lib/document-renderer.ts -> evaluateDocumentCondition` `web/src/lib/document-renderer.ts -> extractAnswerStrings` `web/src/lib/document-renderer.ts -> renderBlocksWithVariables`

### Paper and actions

- A4 210 x 297 mm fallback, F4 215 x 330 mm. Preview minimum height equals paper. Print uses actual paper dimensions, page margin zero except banner bottom from template. Render outside clipped editor. Logo sm/md/lg=14/18/24 mm. Banner defaults top=4, height=22.05, width=188.65 mm. Body top=max(top margin, banner top + height + 3). Repeat ONLY IF banner AND printing AND NOT firstPageOnly. Inherited banner image uses settings path. `web/src/lib/document-types.ts -> DOCUMENT_PAPER_MM` `web/src/components/document-studio/document-paper-view.tsx -> DocumentPaperView` `web/src/components/document-studio/document-print-portal.tsx -> DocumentPrintPortal`
- Title, metadata, paragraph, grid, field table, signature, image, copies and spacer remain in block order. Printed grid startNewPage forces break before. Display nonempty footer. Word preview instead consumes server binary -> filename from disposition OR document_preview.docx. HTTP error -> DocumentApiError(status, code OR API_ERROR, message OR Failed with status). `web/src/components/document-studio/document-paper-view.tsx -> DocumentPaperView` `web/src/lib/document-api.ts -> fetchBinaryAndTriggerDownload` `web/src/lib/document-api.ts -> previewDocumentDOCX`

## Owner decisions

- [LEGACY_QUIRK] Client substitution drops unknown tokens and preserves single braces. Blank equals on a missing answer evaluates false. Keep browser and Word parity tests separate. `web/src/lib/document-renderer.ts -> substitutePlaceholders` `web/src/lib/document-renderer.ts -> evaluateDocumentCondition`

## Acceptance scenarios

- [LOCK] [DOCUMENT-PRINTING-001](../fixtures/document-printing.json) · No selected template · `web/src/components/document-studio/document-print-portal.tsx -> DocumentPrintPortal`
  - Given `{"browser":true}`
  - When `{"template":null}`
  - Then `skip` · result `{"output":null}` · effects `[]`
- [LOCK] [DOCUMENT-PRINTING-002](../fixtures/document-printing.json) · Reserve banner space · `web/src/components/document-studio/document-paper-view.tsx -> DocumentPaperView`
  - Given `{"layout":"banner","topMargin":20}`
  - When `{"bannerHeightMm":22,"bannerTopMm":4}`
  - Then `render` · result `{"bodyTopMm":29}` · effects `[]`
- [LOCK] [DOCUMENT-PRINTING-003](../fixtures/document-printing.json) · First page only · `web/src/components/document-studio/document-paper-view.tsx -> DocumentPaperView`
  - Given `{"layout":"banner","printMode":true}`
  - When `{"firstPageOnly":true}`
  - Then `render` · result `{"repeatBanner":false}` · effects `[]`
- [LOCK] [DOCUMENT-PRINTING-004](../fixtures/document-printing.json) · Clamp fractional input · `web/src/lib/document-renderer.ts -> formatLetterNumberPattern`
  - Given `{"year":2026}`
  - When `{"pattern":"","seq":0.5}`
  - Then `format` · result `{"number":"001/DOC/2026"}` · effects `[]`
- [LOCK] [DOCUMENT-PRINTING-005](../fixtures/document-printing.json) · Missing token removed · `web/src/lib/document-renderer.ts -> substitutePlaceholders`
  - Given `{"variables":{}}`
  - When `{"text":"{{missing}}"}`
  - Then `render` · result `{"text":""}` · effects `[]`
- [LOCK] [DOCUMENT-PRINTING-006](../fixtures/document-printing.json) · No equality on missing value · `web/src/lib/document-renderer.ts -> evaluateDocumentCondition`
  - Given `{"answers":{}}`
  - When `{"fieldId":"x","operator":"equals","value":""}`
  - Then `evaluate` · result `{"matches":false}` · effects `[]`
- [LOCK] [DOCUMENT-PRINTING-007](../fixtures/document-printing.json) · PIN masked even with sensitive access · `web/src/lib/document-renderer.ts -> buildDocumentVariables`
  - Given `{"includeSensitive":true,"publishedFields":[{"id":"x","type":"pin"}]}`
  - When `{"answers":{"x":"synthetic"}}`
  - Then `mask` · result `{"bulletCount":4}` · effects `[]`
- [LOCK] [DOCUMENT-PRINTING-008](../fixtures/document-printing.json) · Response grant alone cannot preview Word · `internal/platform/http/document_studio_handler.go -> HandlePreviewDOCX`
  - Given `{"session":true,"permissions":["responses"]}`
  - When `{"operation":"preview"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/documentstudio/testdata/render_parity_cases.json` | Primary 1-90 | Go checks · `conditionCases`, `variableCases`, `singlePassSubstitution` |
| `internal/docx/banner.go` | Primary 1-46 | Domain rules · `ServeFEBUILetterhead`, `bannerRelationships`, `bannerHeaderXML` |
| `internal/docx/banner_test.go` | Primary 1-61 | Go checks · `TestFEBUIBannerPackage` |
| `web/src/components/document-studio/document-paper-view.tsx` | Primary 1-357 | User actions · `DocumentPaperView`, `LOGO_PX_MM`, `resolveUrl` |
| `web/src/components/document-studio/document-print-portal.tsx` | Primary 1-33 | User actions · `DocumentPrintPortal` |
| `web/src/lib/document-api.ts` | Primary 151-190 | Client API · `previewDocumentDOCX`, `fetchBinaryAndTriggerDownload` |
| `web/src/lib/document-renderer.ts` | Primary 1-474 | Client rules · `formatLetterDateDisplay`, `formatLetterNumberPattern`, `SubmissionAnswerLike` |
| `web/src/lib/document-types.ts` | Primary 219-223 · Context (document-issuance) 159-218 | Data types · `DOCUMENT_PAPER_MM`, `IssuedDocumentRecord`, `SubmissionDocumentsView` |
| `web/src/styles/document-print.css` | Primary 1-99 | Layout · `.document-print-portal`, `.document-paper-sheet`, `.document-no-break` |
| `web/tests/document-renderer.test.ts` | Primary 1-149 | Client checks · `document-renderer parity with Go backend`, `condition: ${tc.name}`, `variables: ${tc.name}` |
| `internal/documentstudio/model.go` | Context (document-templates) 1-288 | Domain rules · `MarginsMM`, `Letterhead`, `FieldRow` |
| `internal/documentstudio/service.go` | Context (document-rendering) 412-517 | Domain rules · `Service.PreviewDOCX`, `Service.BlankSupportingDOCX` |
| `internal/docx/render_test.go` | Context (document-rendering) 1-251 | Go checks · `TestRenderAllBlocksAndTableBorders`, `TestRenderF4HeaderAndXMLSanitization`, `TestRenderRejectsOversizedOrUnsupportedImage` |
| `internal/platform/http/document_studio_handler.go` | Context (document-rendering) 56-83, 361-388, 558-566 | HTTP handling · `DocumentStudioHandler.HandleBlankSupportingDOCX`, `DocumentStudioHandler.HandlePreviewDOCX`, `writeDOCXResponse` |
| `internal/platform/http/server.go` | Context (document-rendering) 454, 462 | HTTP handling · `GET /api/v1/public/pages/{slug}/supporting-document`, `POST /api/v1/document-templates/preview-docx` |
| `web/tests/backend/document-studio-docker.spec.ts` | Context (document-issuance) 1-250 | Browser scenarios · `paperFits`, `failHistoryRefresh` |

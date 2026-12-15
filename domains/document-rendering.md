# Word previews and public supporting forms

Documents & HR services · stage 8 · 11 files · 2962 LOC (2070 primary) · 2 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [document-templates](document-templates.md)

## Behavior and critical flows [LOCK]


### Downloads and gates

- Studio user -> preview Word -> require session AND feature AND (edit OR approve). Rate bucket user ID, 20 per minute -> 429 RATE_LIMITED. JSON decode capped at 512 KiB -> 400 INVALID_INPUT. Require allowDocxExport OR allowDocxPreviewWhenDisabled ELSE 403 FORMAT_DISABLED. `internal/platform/http/document_studio_handler.go -> HandlePreviewDOCX` `internal/documentstudio/service.go -> PreviewDOCX` `internal/platform/http/document_studio_handler.go -> respondDocStudioError` `web/src/lib/document-api.ts -> previewDocumentDOCX`
- Input -> inline template wins over templateId. With saved ID, load authorized template and require same assetId ELSE 404 NOT_FOUND. Nonzero page -> check workspace project and validate against draft fields. No page -> validate without fields. Check new image refs. ELSE load nonzero saved templateId in scope. Neither -> 400 INVALID_INPUT. reference purpose -> 404 NOT_FOUND. Denied access -> 403 FORBIDDEN. `internal/documentstudio/service.go -> PreviewDOCX` `internal/platform/http/document_studio_handler.go -> HandlePreviewDOCX`
- Resolve inherited head and substitute workspace footer with variables (string map). Use template blocks directly. [INTENTIONAL_RULE] supporting previews discard caller variables, fill block tokens with 20 underscores, set workspace_name from actor, clear footer. Return sanitized template name plus `_preview.docx`. Preview creates no issued record. `internal/documentstudio/service.go -> PreviewDOCX` `internal/documentstudio/service.go -> blankDocumentVariables`
- Published SDM page visitor -> supporting-document download with slug and visitor cookie. Contract requires page sign-in/grant (403). Handler requires resolved page with RequireUISignIn AND no explicit studio disable or feature lookup error AND a supporting preset for slug ELSE 404 NOT_FOUND. Rate bucket page ID + client IP 20 per minute -> 429 RATE_LIMITED. ONLY supporting purpose and allowDocxExport, no preview exception. Use page workspace, inherited head, blank token values, actual workspace_name, no footer -> sanitized name plus `.docx`. `api/openapi.yaml -> supporting-document` `internal/platform/http/document_studio_handler.go -> HandleBlankSupportingDOCX` `internal/documentstudio/service.go -> BlankSupportingDOCX`
- Both -> 200 binary application/vnd.openxmlformats-officedocument.wordprocessingml.document, attachment with sanitized filename, nosniff and no-store. Browser creates download using response name or fallback document_preview.docx. `internal/platform/http/document_studio_handler.go -> writeDOCXResponse` `web/src/lib/document-api.ts -> fetchBinaryAndTriggerDownload` `web/src/lib/document-api.ts -> previewDocumentDOCX`
- Handler errors -> 401 UNAUTHORIZED for missing session, 403 FEATURE_DISABLED for explicit workspace disable on authenticated preview, 503 SERVICE_UNAVAILABLE for missing service, 422 INVALID_MEDIA_REFERENCE or UNSUPPORTED_MEDIA_FORMAT for invalid references or file types. Generic errors containing `exceeds` or `unsupported image` -> 422 INVALID_MEDIA_IMAGE, otherwise 500 INTERNAL_ERROR. `internal/platform/http/document_studio_handler.go -> requireAuthAndFeature` `internal/platform/http/document_studio_handler.go -> respondDocStudioError` `internal/documentstudio/service.go -> PreviewDOCX`

### Template input and rendering

- `DocumentTemplate {letterheadSource?:string, dateLocale?:string, purpose?:string, requiredFields?:string[], id:UUID, workspaceId:UUID, assetId:UUID, ownerId?:UUID or null, name:string, isDefault:boolean, isActive:boolean, priority:int, matchRule?:FieldCondition or null, pageSize:string, fontFamily:string, fontSizePt:int, marginsMm:MarginsMM, defaultNumberPattern:string, letterhead:Letterhead, blocks:DocumentBlock[], revision:int, createdAt:timestamp, updatedAt:timestamp, updatedBy?:UUID or null}` `internal/documentstudio/model.go -> DocumentTemplate`
- `MarginsMM {top:float64, right:float64, bottom:float64, left:float64}` `internal/documentstudio/model.go -> MarginsMM`
- `Letterhead {preset?:string, bannerWidthMm?:float64, bannerHeightMm?:float64, bannerTopMm?:float64, firstPageOnly?:boolean, layout:string, logoSize:string, logoLeftAssetId?:string, logoRightAssetId?:string, line1:string, line2:string, line3:string, borderStyle:string}` `internal/documentstudio/model.go -> Letterhead`
- `DocumentBlock {columns?:string[], cells?:string[][], useVerifiedRows?:boolean, startNewPage?:boolean, id:string, type:string, condition?:FieldCondition or null, title?:string, numberTemplate?:string, attachmentLabel?:string, subject?:string, recipientBlock?:string, showDateRight?:boolean, body?:string, align?:string, intro?:string, rows?:FieldRow[], layout?:string, omitSignatureDate?:boolean, cityTemplate?:string, roleTitle?:string, signerName?:string, signerNip?:string, signatureImageAssetId?:string, secondaryRoleTitle?:string, secondarySignerName?:string, secondarySignerNip?:string, libraryAssetId?:string, caption?:string, widthMm?:float64, items?:string[], sizeMm?:float64}` `internal/documentstudio/model.go -> DocumentBlock`
- `FieldRow {id:string, label:string, valueTemplate:string, condition?:FieldCondition or null}` `internal/documentstudio/model.go -> FieldRow`
- FieldCondition = {fieldId:string,operator:string,value:string}. Cells form a two-dimensional string matrix. Optional metadata may be empty for unsaved previews. Ordered blocks cover title/number, letter metadata, text, grid, field rows, signature, image, copies and spacing. `internal/documentstudio/model.go -> DocumentBlock` `internal/documentstudio/model.go -> FieldRow` `internal/docx/render.go -> renderBlock` `internal/documentstudio/service.go -> PreviewDOCX`
- Use Times New Roman IF blank, 12 pt IF nonpositive. A4=11906 x 16838 twips, F4=12240 x 18720. Side formula -> round(56.7 * mm) after replacing nonpositive top/right/bottom/left with 20/25/20/25. Header layout moves head to header. Banner without left logo uses embedded feb-ui IF specified. Missing banner fails. Postprocess tables and header/footer parts. `internal/docx/render.go -> Render` `internal/docx/render.go -> setPageSetup` `internal/docx/render.go -> mmToTwips` `internal/docx/render.go -> postProcessPackage`
- Single pass over tokens with one or two opening/closing braces, optional surrounding whitespace, letters/digits/underscore/hyphen/period/colon. Exact key wins, then strip field: prefix. Preserve unknown match. Remove XML controls U+0000..0008, 000B, 000C, 000E..001F, FFFE, FFFF. `internal/docx/render.go -> SubstitutePlaceholders` `internal/docx/render.go -> sanitizeXMLString`
- Image -> absent ID/resolver or empty bytes yields no image. Resolver error propagates. Reject >2 MiB (ErrImageTooLarge), formats outside PNG/JPEG or undecodable header (ErrUnsupportedImage), width OR height outside 1..4096 (ErrImageDimensionsHigh). Scale by width limit divided by width, clamp to positive height limit divided by height if exceeded, round each dimension and clamp >=1 px. `internal/docx/render.go -> loadAndValidateImage` `internal/docx/render.go -> MaxImageBytes` `internal/docx/render.go -> MaxImageDimension` `internal/docx/render.go -> scaledDimensionsPx`
- Inspection returns Doc {Text:string[], Tables:string[][][], Images:int, ImageExtents:[int,int][] in EMU, Header:string, Footer:string, PageSize:{Width:int,Height:int}, Margins:{Top:int,Right:int,Bottom:int,Left:int}}. Invalid archive or absent word/document.xml fails extraction. `internal/docx/extract.go -> Extract` `internal/docx/extract.go -> Doc` `internal/docx/extract.go -> PageSize` `internal/docx/extract.go -> Margins`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /api/v1/public/pages/{slug}/supporting-document` | visitor cookie + page access | — | 200 DOCX | `internal/platform/http/server.go -> GET /api/v1/public/pages/{slug}/supporting-document` `internal/platform/http/document_studio_handler.go -> HandleBlankSupportingDOCX` |
| [REDESIGN_CANDIDATE] `POST /api/v1/document-templates/preview-docx` | session | PreviewDOCXRequest | 200 DOCX | `internal/platform/http/server.go -> POST /api/v1/document-templates/preview-docx` `internal/platform/http/document_studio_handler.go -> HandlePreviewDOCX` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleBlankSupportingDOCX | 404 `NOT_FOUND` — Supporting document not found | `internal/platform/http/document_studio_handler.go -> HandleBlankSupportingDOCX` |
| HandlePreviewDOCX | 403 `FORBIDDEN` — Insufficient permissions to preview DOCX templates<br>400 `INVALID_INPUT` — Malformed JSON body | `internal/platform/http/document_studio_handler.go -> HandlePreviewDOCX` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `PreviewDOCXRequest` `{templateId?:UUID or null, template?:DocumentTemplate or null, variables?:map[string]string}` `internal/documentstudio/model.go -> PreviewDOCXRequest`

## Acceptance scenarios

- [LOCK] [DOCUMENT-RENDERING-001](../fixtures/document-rendering.json) · Convert margin · `internal/docx/render.go -> mmToTwips`
  - Given `{"fallback":25}`
  - When `{"mm":20}`
  - Then `convert` · result `{"twips":1134}` · effects `[]`
- [LOCK] [DOCUMENT-RENDERING-002](../fixtures/document-rendering.json) · Recognize field alias · `internal/docx/render.go -> SubstitutePlaceholders`
  - Given `{"variables":{"x":"Alpha"}}`
  - When `{"text":"{{field:x}}"}`
  - Then `render` · result `{"text":"Alpha"}` · effects `[]`
- [LOCK] [DOCUMENT-RENDERING-003](../fixtures/document-rendering.json) · Leave missing key intact · `internal/docx/render.go -> SubstitutePlaceholders`
  - Given `{"variables":{}}`
  - When `{"text":"{{missing}}"}`
  - Then `render` · result `{"text":"{{missing}}"}` · effects `[]`
- [LOCK] [DOCUMENT-RENDERING-004](../fixtures/document-rendering.json) · Reject oversized input · `internal/docx/render.go -> loadAndValidateImage`
  - Given `{"resolved":true}`
  - When `{"bytes":2097153}`
  - Then `ErrImageTooLarge` · result `{"accepted":false}` · effects `[]`
- [LOCK] [DOCUMENT-RENDERING-005](../fixtures/document-rendering.json) · Require one template source · `internal/documentstudio/service.go -> PreviewDOCX`
  - Given `{"allowDocxExport":true}`
  - When `{"variables":{}}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [DOCUMENT-RENDERING-006](../fixtures/document-rendering.json) · Preview exception cannot grant public export · `internal/documentstudio/service.go -> BlankSupportingDOCX`
  - Given `{"allowDocxExport":false,"allowDocxPreviewWhenDisabled":true}`
  - When `{"purpose":"supporting"}`
  - Then `403` · result `{"code":"FORMAT_DISABLED"}` · effects `[]`
- [LOCK] [DOCUMENT-RENDERING-007](../fixtures/document-rendering.json) · Hide unsupported public flow · `internal/platform/http/document_studio_handler.go -> HandleBlankSupportingDOCX`
  - Given `{"requireUISignIn":false}`
  - When `{"slug":"sample"}`
  - Then `404` · result `{"code":"NOT_FOUND"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 3341-3356, 3416-3423 | API schema · `/api/v1/public/pages/{slug}/supporting-document`, `/api/v1/document-templates/preview-docx` |
| `internal/documentstudio/service.go` | Primary 412-517 | Domain rules · `Service.PreviewDOCX`, `Service.BlankSupportingDOCX` |
| `internal/docx/extract.go` | Primary 1-308 | Domain rules · `PageSize`, `Margins`, `Doc` |
| `internal/docx/render.go` | Primary 1-1314 | Domain rules · `MarginsMM`, `Letterhead`, `FieldRow` |
| `internal/docx/render_test.go` | Primary 1-251 | Go checks · `TestRenderAllBlocksAndTableBorders`, `TestRenderF4HeaderAndXMLSanitization`, `TestRenderRejectsOversizedOrUnsupportedImage` |
| `internal/platform/http/document_studio_handler.go` | Primary 56-83, 361-388, 558-566 | HTTP handling · `DocumentStudioHandler.HandleBlankSupportingDOCX`, `DocumentStudioHandler.HandlePreviewDOCX`, `writeDOCXResponse` |
| `internal/platform/http/server.go` | Primary 454, 462 | HTTP handling · `GET /api/v1/public/pages/{slug}/supporting-document`, `POST /api/v1/document-templates/preview-docx` |
| `internal/documentstudio/model.go` | Context (document-templates) 1-288 | Domain rules · `MarginsMM`, `Letterhead`, `FieldRow` |
| `internal/documentstudio/testdata/render_parity_cases.json` | Context (document-printing) 1-90 | Go checks · `conditionCases`, `variableCases`, `singlePassSubstitution` |
| `web/src/lib/document-api.ts` | Context (document-printing) 151-190 | Client API · `previewDocumentDOCX`, `fetchBinaryAndTriggerDownload` |
| `web/src/lib/document-renderer.ts` | Context (document-printing) 1-474 | Client rules · `formatLetterDateDisplay`, `formatLetterNumberPattern`, `SubmissionAnswerLike` |

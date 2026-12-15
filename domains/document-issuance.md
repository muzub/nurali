# Submission document checks, issuance and replay

Documents & HR services · stage 8 · 14 files · 2856 LOC (2523 primary) · 2 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [document-rendering](document-rendering.md), [submission-review](submission-review.md)

## Behavior and critical flows [LOCK]


### Operator journey

- Studio session and feature required. GET needs responses. POST including unrecorded preview needs responses AND approve, limited to 30 per user per minute (429 RATE_LIMITED). Validate page and submission UUIDs, load by workspace AND page AND submission, require page type and project access. Missing submission -> 404 SUBMISSION_NOT_FOUND. Join published version settings/fields AND current draft fields/revision. `internal/platform/http/document_studio_handler.go -> HandleGetSubmissionDocuments` `internal/platform/http/document_studio_handler.go -> HandleIssueSubmissionDocument` `internal/documentstudio/store.go -> LoadSubmissionContext` `internal/documentstudio/service.go -> issueDocument` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- GET 200 -> active templates, workspace settings, actor sensitive permission, history newest first. Stop at first block with reason and message. Anonymized -> anonymized, rejected -> rejected, requireApprovedBeforeIssue AND published approval AND NOT approved -> approval_required. Rejected/approved if review stage OR status matches case-insensitively OR workflow category matches. POST enforces same order -> 409 SUBMISSION_ANONYMIZED, SUBMISSION_REJECTED or APPROVAL_REQUIRED. `internal/documentstudio/service.go -> GetSubmissionDocuments` `internal/documentstudio/store.go -> ListIssuedDocuments` `internal/documentstudio/service.go -> isSubmissionApproved` `internal/documentstudio/service.go -> isSubmissionRejected` `internal/documentstudio/service.go -> issueDocument` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- Recommendation uses safe condition answers. Suggested number uses nonblank recommended pattern ELSE settings pattern and sequence workspace count + 1. Count in [local Jan 1, next Jan 1). IF suggestion count fails THEN use submission history length. `internal/documentstudio/service.go -> GetSubmissionDocuments` `internal/documentstudio/store.go -> CountIssuedDocumentsInYear`
- [REDESIGN_CANDIDATE] Modal -> choose template, number mode, date, city, verified rows and quick-fill or edit signer. Confirm signature image. Disable busy or disabled exports. UI records actual issue using preview settings revision OR loaded revision. Reuse random issueKey while page, submission, format AND inputs unchanged. Print opens system dialog, Word downloads. Refresh history after success. A refresh failure reports issued but history unavailable. `web/src/components/document-studio/document-issue-modal.tsx -> DocumentIssueModal`
- Live print preview requires canIssue, open modal, selected template, no blockedReason AND correct participant row widths. First verified table supplies columns. Split input into nonblank lines, split each by tab and trim cells. Preview uses recordIssuance=false, retains returned settingsRevision, clears failed preview and ignores obsolete results. `web/src/components/document-studio/document-issue-modal.tsx -> DocumentIssueModal`

### Issue algorithm

- Decode IssueRequest up to 512 KiB. Trim and lowercase format then require print OR docx. Disallowed format -> 403 FORMAT_DISABLED. IF recording AND workspace requires number AND NOT automatic AND blank number -> 422 LETTER_NUMBER_REQUIRED. IF expectedSettingsRevision supplied AND different -> 409 REVISION_CONFLICT. `internal/documentstudio/service.go -> issueDocument` `internal/platform/http/document_studio_handler.go -> HandleIssueSubmissionDocument` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- Priority -> nonzero templateId must resolve active, same page, empty purpose ELSE 404 NOT_FOUND. ELSE inline template ONLY IF NOT recording, validate against published fields and image references. ELSE recommend from active templates. No candidate OR any nonempty purpose -> 404 NOT_FOUND. matchedAuto requires a matching rule for the chosen template, including explicit selection. Resolve inherited head. Print with custom banner requires readable image ELSE 422 INVALID_MEDIA_REFERENCE. `internal/documentstudio/service.go -> issueDocument` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- Filter blocks and rows against condition answers. For each visible useVerifiedRows grid require verifiedRows string matrix with matching column count, <=100 rows, <=500 bytes/cell, <=1 row for hr-single-participant. IF recording require nonempty rows for such grids. Nonempty verifiedRows without such grid rejected. Bind trimmed cells with zero-based `verified_row:row:column` keys. Validation failures -> 400 INVALID_INPUT. `internal/documentstudio/service.go -> issueDocument` `internal/documentstudio/service.go -> validateTableCells` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- IF recording AND visible signature THEN require trimmed signerName AND signerTitle ELSE 422 SIGNER_REQUIRED. Visible signature image also requires confirmSignatureImage ELSE 422 SIGNATURE_CONFIRM_REQUIRED. Nonempty overrides replace primary signature fields. IF recording THEN reject each missing/blank/masked requiredFields variable -> 400 INVALID_INPUT. `internal/documentstudio/service.go -> issueDocument` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- Default city from settings. Empty manual number -> receipt if allowed. Empty date -> workspace local date with resolved locale. Explicit English template -> Month D, YYYY. IF recording AND automatic AND NOT replay THEN use template pattern OR settings and sequence = current workspace yearly count + 1 + attempt index. Reuse initial time across <=5 attempts (0..4). Retry duplicate registration ID OR automatic number collision only. Exhaustion/manual number collision -> 409 LETTER_NUMBER_IN_USE. `internal/documentstudio/service.go -> IssueDocument` `internal/documentstudio/service.go -> issueDocument` `internal/documentstudio/store.go -> CountIssuedDocumentsInYear` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`

### Registration transaction

- IF recording with nonzero issueKey THEN ID = UUIDv5(workspace UUID, page UUID string + submission UUID string + user UUID string + key string). Else random UUID. Keyed request digest = hex SHA-256 of marshaled request. IF matching history ID THEN require same request digest and reuse original number/date/city. Render digest = SHA-256 of encoded response before record plus SHA-256 bytes for resolved DOCX images in order. Changed request OR render -> 409 ISSUANCE_INPUTS_CHANGED. Successful replay returns existing record without reinsertion. `internal/documentstudio/service.go -> issueDocument` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- Render first. IF recording THEN lock submission for update and draft for share. Recheck existence, anonymization, version, status, review stage, review revision, review data revision AND draft revision. Changed snapshot -> 409 REVISION_CONFLICT. Serialize register per workspace. Check duplicate ID and case-folded trimmed letter number across workspace -> insert record and append document-issued timeline event, update timestamp -> commit together -> audit document_issued. Failure rolls back. `internal/documentstudio/store.go -> RecordIssuedDocument` `internal/documentstudio/service.go -> issueDocument` `internal/platform/http/document_studio_handler.go -> respondDocStudioError`
- Print -> 200 IssueResponse with filtered template, rendered blocks, limited print variables, substituted footer and settings revision. DOCX -> 200 Word attachment named from sanitized template and receipt with X-Document-Record-Id ONLY IF recorded. Metadata retains page_size, template_revision, document_settings_revision, letterhead_asset_id, letterhead_preset, matched_automatically, signature_image_confirmed. NEVER expose request_sha256 or render_sha256 in history, replay or returned record. `internal/platform/http/document_studio_handler.go -> HandleIssueSubmissionDocument` `internal/documentstudio/service.go -> issueDocument` `internal/documentstudio/service.go -> hideIssuanceDigests` `internal/documentstudio/service.go -> GetSubmissionDocuments`

### Response and nested types

- `SubmissionDocumentsView {templates:DocumentTemplate[], issuedDocuments:IssuedDocument[], recommendedTemplateId?:UUID or null, matchedRuleSummary?:string, suggestedLetterNumber?:string, settings:DocumentSettings, blockedReason?:string, blockedMessage?:string, includeSensitive:boolean}` `internal/documentstudio/model.go -> SubmissionDocumentsView`
- `IssueResponse {settingsRevision?:int, record?:IssuedDocument or null, template:DocumentTemplate, renderedBlocks:DocumentBlock[], variables:map[string]string, footerText?:string, matchedAuto:boolean}` `internal/documentstudio/model.go -> IssueResponse`
- `IssuedDocument {id:UUID, workspaceId:UUID, assetId:UUID, submissionId:UUID, documentTemplateId?:UUID or null, templateName:string, letterNumber:string, letterDate:string, issueCity:string, signerName:string, signerNip:string, signerTitle:string, format:string, issuedBy?:UUID or null, issuedByName:string, issuedAt:timestamp, metadata?:map[string]any}` `internal/documentstudio/model.go -> IssuedDocument`
- `DocumentTemplate {letterheadSource?:string, dateLocale?:string, purpose?:string, requiredFields?:string[], id:UUID, workspaceId:UUID, assetId:UUID, ownerId?:UUID or null, name:string, isDefault:boolean, isActive:boolean, priority:int, matchRule?:FieldCondition or null, pageSize:string, fontFamily:string, fontSizePt:int, marginsMm:MarginsMM, defaultNumberPattern:string, letterhead:Letterhead, blocks:DocumentBlock[], revision:int, createdAt:timestamp, updatedAt:timestamp, updatedBy?:UUID or null}` `internal/documentstudio/model.go -> DocumentTemplate`
- `MarginsMM {top:float64, right:float64, bottom:float64, left:float64}` `internal/documentstudio/model.go -> MarginsMM`
- `Letterhead {preset?:string, bannerWidthMm?:float64, bannerHeightMm?:float64, bannerTopMm?:float64, firstPageOnly?:boolean, layout:string, logoSize:string, logoLeftAssetId?:string, logoRightAssetId?:string, line1:string, line2:string, line3:string, borderStyle:string}` `internal/documentstudio/model.go -> Letterhead`
- `DocumentBlock {columns?:string[], cells?:string[][], useVerifiedRows?:boolean, startNewPage?:boolean, id:string, type:string, condition?:FieldCondition or null, title?:string, numberTemplate?:string, attachmentLabel?:string, subject?:string, recipientBlock?:string, showDateRight?:boolean, body?:string, align?:string, intro?:string, rows?:FieldRow[], layout?:string, omitSignatureDate?:boolean, cityTemplate?:string, roleTitle?:string, signerName?:string, signerNip?:string, signatureImageAssetId?:string, secondaryRoleTitle?:string, secondarySignerName?:string, secondarySignerNip?:string, libraryAssetId?:string, caption?:string, widthMm?:float64, items?:string[], sizeMm?:float64}` `internal/documentstudio/model.go -> DocumentBlock`
- `FieldRow {id:string, label:string, valueTemplate:string, condition?:FieldCondition or null}` `internal/documentstudio/model.go -> FieldRow`
- `DocumentSettings {revision:int, defaultCity:string, defaultNumberPattern:string, defaultDateLocale:string, footerTemplate:string, defaultPageSize:string, defaultFontFamily:string, defaultFontSizePt:int, defaultMarginsMm:MarginsMM, defaultLetterhead:Letterhead, defaultSignatories:SignatoryPreset[], requireApprovedBeforeIssue:boolean, requireLetterNumber:boolean, allowPrintExport:boolean, allowDocxExport:boolean, allowDocxPreviewWhenDisabled:boolean}` `internal/documentstudio/model.go -> DocumentSettings`
- `SignatoryPreset {id:string, label:string, roleTitle:string, signerName:string, signerNip:string, signatureImageAssetId?:string, isDefault:boolean}` `internal/documentstudio/model.go -> SignatoryPreset`
- FieldCondition = {fieldId:string,operator:string,value:string}. Both cells and verifiedRows are string matrices. `internal/documentstudio/model.go -> DocumentBlock` `internal/documentstudio/model.go -> IssueRequest`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/submissions/{sub_id}/documents` | session | — | 200 SubmissionDocumentsView | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/submissions/{sub_id}/documents` `internal/platform/http/document_studio_handler.go -> HandleGetSubmissionDocuments` |
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/submissions/{sub_id}/documents` | session | IssueRequest | 200 IssueResponse OR DOCX | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/submissions/{sub_id}/documents` `internal/platform/http/document_studio_handler.go -> HandleIssueSubmissionDocument` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetSubmissionDocuments | 403 `FORBIDDEN` — Insufficient permissions to view response documents<br>400 `INVALID_ID` — Invalid page asset ID<br>400 `INVALID_ID` — Invalid submission ID | `internal/platform/http/document_studio_handler.go -> HandleGetSubmissionDocuments` |
| HandleIssueSubmissionDocument | 403 `FORBIDDEN` — Insufficient permissions to issue official documents<br>400 `INVALID_ID` — Invalid page asset ID<br>400 `INVALID_ID` — Invalid submission ID<br>400 `INVALID_INPUT` — Malformed JSON body | `internal/platform/http/document_studio_handler.go -> HandleIssueSubmissionDocument` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `IssueRequest` `{verifiedRows?:string[][], expectedSettingsRevision?:int or null, templateId?:UUID or null, template?:DocumentTemplate or null, format:string, recordIssuance:boolean, issueKey?:UUID or null, autoLetterNumber?:boolean, letterNumber:string, letterDate:string, issueCity:string, signerName:string, signerNip:string, signerTitle:string, confirmSignatureImage:boolean}` `internal/documentstudio/model.go -> IssueRequest`

## Acceptance scenarios

- [LOCK] [DOCUMENT-ISSUANCE-001](../fixtures/document-issuance.json) · Read blocked view without issuance · `internal/documentstudio/service.go -> GetSubmissionDocuments`
  - Given `{"responses":true,"anonymized":true}`
  - When `{"operation":"GET"}`
  - Then `200` · result `{"blockedReason":"anonymized"}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-002](../fixtures/document-issuance.json) · Approval grant also required · `internal/platform/http/document_studio_handler.go -> HandleIssueSubmissionDocument`
  - Given `{"session":true,"permissions":["responses"]}`
  - When `{"format":"print"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-003](../fixtures/document-issuance.json) · Preview is still approval gated · `internal/documentstudio/service.go -> issueDocument`
  - Given `{"requireApprovedBeforeIssue":true,"approval":true,"status":"pending"}`
  - When `{"format":"print","recordIssuance":false}`
  - Then `409` · result `{"code":"APPROVAL_REQUIRED"}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-004](../fixtures/document-issuance.json) · Reject unconfirmed image · `internal/documentstudio/service.go -> issueDocument`
  - Given `{"activeSignatureImage":true,"allowPrintExport":true}`
  - When `{"format":"print","recordIssuance":true,"letterNumber":"A-1","signerTitle":"Lead","signerName":"Sample","confirmSignatureImage":false}`
  - Then `422` · result `{"code":"SIGNATURE_CONFIRM_REQUIRED"}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-005](../fixtures/document-issuance.json) · No inline recording · `internal/documentstudio/service.go -> issueDocument`
  - Given `{"allowDocxExport":true}`
  - When `{"format":"docx","template":{"name":"Sample"},"recordIssuance":true,"letterNumber":"A-2"}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-006](../fixtures/document-issuance.json) · Stable replay · `internal/documentstudio/service.go -> issueDocument`
  - Given `{"sameRequest":true,"sameRender":true,"priorIssue":true}`
  - When `{"format":"print","recordIssuance":true,"issueKey":"00000000-0000-4000-8000-000000000001"}`
  - Then `200` · result `{"newRecords":0}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-007](../fixtures/document-issuance.json) · Reject changed replay · `internal/documentstudio/service.go -> issueDocument`
  - Given `{"sameRequest":true,"sameRender":false,"priorIssue":true}`
  - When `{"format":"print","recordIssuance":true,"issueKey":"00000000-0000-4000-8000-000000000001"}`
  - Then `409` · result `{"code":"ISSUANCE_INPUTS_CHANGED"}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-008](../fixtures/document-issuance.json) · Automatic collision budget · `internal/documentstudio/service.go -> IssueDocument`
  - Given `{"consecutiveConflicts":5}`
  - When `{"format":"print","recordIssuance":true,"autoLetterNumber":true}`
  - Then `409` · result `{"code":"LETTER_NUMBER_IN_USE","attempts":5}` · effects `[]`
- [LOCK] [DOCUMENT-ISSUANCE-009](../fixtures/document-issuance.json) · Malformed identifier at GET /api/v1/assets/{id}/submissions/{sub_id}/documents · `internal/platform/http/document_studio_handler.go -> HandleGetSubmissionDocuments`
  - Given `{"access":"authorized"}`
  - When `{"operation":"GET /api/v1/assets/{id}/submissions/{sub_id}/documents","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 3424-3445 | API schema · `/api/v1/assets/{id}/submissions/{sub_id}/documents` |
| `internal/documentstudio/issuance_revision_test.go` | Primary 1-46 | Go checks · `TestRegistrationRejectsChangedSubmission` |
| `internal/documentstudio/service.go` | Primary 518-989, 1044-1081 | Domain rules · `Service.GetSubmissionDocuments`, `Service.IssueDocument`, `Service.issueDocument` |
| `internal/documentstudio/sqlstore_integration_test.go` | Primary 1-289 | Go checks · `TestDocumentStudioPostgreSQLIntegration`, `failed render leaves register unchanged`, `parallel automatic numbering` |
| `internal/documentstudio/store.go` | Primary 506-734 | Persistence · `SQLStore.LoadSubmissionContext`, `SQLStore.ListIssuedDocuments`, `SQLStore.CountIssuedDocumentsInYear` |
| `internal/platform/http/document_studio_handler.go` | Primary 389-461 | HTTP handling · `DocumentStudioHandler.HandleGetSubmissionDocuments`, `DocumentStudioHandler.HandleIssueSubmissionDocument` |
| `internal/platform/http/document_studio_handler_test.go` | Primary 1-442 | Go checks · `TestDocumentStudioHandlerRBACAndLifecycle`, `stubDocStudioStore`, `newStubDocStudioStore` |
| `internal/platform/http/server.go` | Primary 463-464 | HTTP handling · `GET /api/v1/assets/{id}/submissions/{sub_id}/documents`, `POST /api/v1/assets/{id}/submissions/{sub_id}/documents` |
| `migrations/000011_document_studio_module.up.sql` | Primary 55-97 | Schema change · `issued_documents`, `idx_issued_documents_ws_submission`, `idx_issued_documents_ws_asset` |
| `web/src/components/document-studio/document-issue-modal.tsx` | Primary 1-525 | User actions · `DocumentIssueModal`, `hasActiveSignatureImage`, `currentUser` |
| `web/src/lib/document-api.ts` | Primary 131-150, 191-202 · Context (document-printing) 151-190 | Client API · `getSubmissionDocuments`, `issueSubmissionDocumentPrint`, `issueSubmissionDocumentDOCX` |
| `web/src/lib/document-types.ts` | Primary 159-218 · Context (document-printing) 219-223 | Data types · `IssuedDocumentRecord`, `SubmissionDocumentsView`, `IssueDocumentRequest` |
| `web/tests/backend/document-studio-docker.spec.ts` | Primary 1-250 | Browser scenarios · `paperFits`, `failHistoryRefresh` |
| `internal/documentstudio/model.go` | Context (document-templates) 1-288 | Domain rules · `MarginsMM`, `Letterhead`, `FieldRow` |

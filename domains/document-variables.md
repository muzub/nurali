# Document variables, conditions and validation

Documents & HR services · stage 8 · 10 files · 2796 LOC (2130 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-fields-templates](page-fields-templates.md)

## Behavior and critical flows [LOCK]


### Authoring contract

- [REDESIGN_CANDIDATE] Template editor -> insert system or field variable, flag sensitive/PIN choices, add/reorder/duplicate/remove typed blocks and edit field/operator/value at block or row. Mutating controls require editable. Internal evaluators receive fields and answers from their caller and grant no independent workspace access. `web/src/components/document-studio/document-block-editor.tsx -> DocumentBlockEditor` `web/src/components/document-studio/document-block-editor.tsx -> ConditionRuleEditor` `web/src/components/document-studio/variable-palette.tsx -> VariablePaletteButton` `internal/documentstudio/condition.go -> EvaluateCondition`
- `DocumentTemplate {letterheadSource?:string, dateLocale?:string, purpose?:string, requiredFields?:string[], id:UUID, workspaceId:UUID, assetId:UUID, ownerId?:UUID or null, name:string, isDefault:boolean, isActive:boolean, priority:int, matchRule?:FieldCondition or null, pageSize:string, fontFamily:string, fontSizePt:int, marginsMm:MarginsMM, defaultNumberPattern:string, letterhead:Letterhead, blocks:DocumentBlock[], revision:int, createdAt:timestamp, updatedAt:timestamp, updatedBy?:UUID or null}` `internal/documentstudio/model.go -> DocumentTemplate`
- `MarginsMM {top:float64, right:float64, bottom:float64, left:float64}` `internal/documentstudio/model.go -> MarginsMM`
- `Letterhead {preset?:string, bannerWidthMm?:float64, bannerHeightMm?:float64, bannerTopMm?:float64, firstPageOnly?:boolean, layout:string, logoSize:string, logoLeftAssetId?:string, logoRightAssetId?:string, line1:string, line2:string, line3:string, borderStyle:string}` `internal/documentstudio/model.go -> Letterhead`
- `DocumentBlock {columns?:string[], cells?:string[][], useVerifiedRows?:boolean, startNewPage?:boolean, id:string, type:string, condition?:FieldCondition or null, title?:string, numberTemplate?:string, attachmentLabel?:string, subject?:string, recipientBlock?:string, showDateRight?:boolean, body?:string, align?:string, intro?:string, rows?:FieldRow[], layout?:string, omitSignatureDate?:boolean, cityTemplate?:string, roleTitle?:string, signerName?:string, signerNip?:string, signatureImageAssetId?:string, secondaryRoleTitle?:string, secondarySignerName?:string, secondarySignerNip?:string, libraryAssetId?:string, caption?:string, widthMm?:float64, items?:string[], sizeMm?:float64}` `internal/documentstudio/model.go -> DocumentBlock`
- `FieldRow {id:string, label:string, valueTemplate:string, condition?:FieldCondition or null}` `internal/documentstudio/model.go -> FieldRow`
- `FieldCondition {fieldId:string,operator:string,value:string}`. Cells are a two-dimensional string array. Blank field ID clears a saved rule. Other rules require a listed operator and value <=500 bytes. IF field metadata exists, reject known sensitive, PIN, file OR content fields. [INTENTIONAL_RULE] Allow stale IDs for editing even IF unresolved. Validation failures return ErrInvalidInput. `web/src/components/document-studio/document-block-editor.tsx -> ConditionRuleEditor` `internal/documentstudio/validator.go -> validateCondition` `internal/documentstudio/validator.go -> NormalizeAndValidateTemplate`
- Trim name, require 1..200 bytes. Purpose empty OR supporting/reference. The latter force inactive AND nondefault. <=60 requiredFields. LetterheadSource empty/workspace, dateLocale empty/id/en. Defaults and allowed values in order -> A4/F4, Times New Roman/Arial, 12/11 pt, priority 0 becomes 100 then 1..10000. Blank number pattern -> `{seq}/DOC/{year}`. `internal/documentstudio/validator.go -> NormalizeAndValidateTemplate`
- All-zero margins -> top/right/bottom/left 20/25/20/25 mm, else each 5..60. Head layout left(default)/center/dual/none/header/banner, logo md(default)/sm/lg, border double(default)/single/none, image IDs optional UUIDs. Banner -> feb-ui preset OR empty preset AND left image, 0 < width <=210, 0 < height <=48, top >=0 AND top+height <=55 mm, clear right logo. Other layouts clear preset. `internal/documentstudio/validator.go -> normalizeMargins` `internal/documentstudio/validator.go -> validateMargins` `internal/documentstudio/validator.go -> validateLetterhead`
- Allow <=60 blocks. Generate blank block/row IDs from blk-/row- plus 8 UUID characters. title_number, letter_meta, paragraph (justify default/left/right/center), grid_table (2..6 columns, <=100 equal-width rows, <=500 bytes/cell), field_table (<=50 rows), signature (right default/left/dual, optional image UUID), image (optional UUID, width 10..160 default 50 mm, align defaults center), tembusan (<=30 items), spacer (2..60 default 8 mm). `internal/documentstudio/validator.go -> NormalizeAndValidateTemplate` `internal/documentstudio/validator.go -> validateTableCells`
- Settings normalization -> trim city/pattern/footer to <=100/120/200 bytes. Empty pattern/locale/page/font/zero size take defaults. Lowercase locale en/id. Validate shared paper, head and margins. Require print OR DOCX. Nil signers -> empty, max 20. Trim preset fields. Unique ID <=64 bytes, generated sig_ plus 8 UUID characters IF blank. Require roleTitle AND signerName, default label to role, all three <=120 bytes, NIP <=64, optional image UUID, at most one default. `internal/documentstudio/validator.go -> NormalizeAndValidateDocumentSettings` `internal/documentstudio/validator.go -> MaxSignatoryPresets`

### Evaluation and projection

- Build answer map from published field IDs ONLY. Restrict IF PIN in answer OR PIN in published/current metadata OR sensitive in either schema AND NOT includeSensitive. Initialize non-content published fields to empty. Replace restricted answers with four bullets. ALWAYS omit restricted fields from condition inputs even when sensitive display is authorized. `internal/documentstudio/variables.go -> BuildDocumentVariables` `internal/documentstudio/variables.go -> restrictedDocumentFields` `internal/documentstudio/variables.go -> conditionAnswers`
- Condition -> true IF absent/blank ID. Otherwise extract nonblank trimmed strings, booleans as lowercase, file original_name, list strings/file names or scalar text. Missing/null -> []. Case-fold operands. is_empty tests zero values OR blank joined text, is_not_empty inverse. equals tests any exact match OR empty list with empty target. not_equals negates equals. contains requires nonempty target AND substring in any item. Unknown -> false. `internal/documentstudio/condition.go -> EvaluateCondition` `internal/documentstudio/condition.go -> extractAnswerStrings`
- Recommendation -> filter active AND purpose empty -> stable ascending priority, createdAt, UUID text -> first nonblank matching rule (matched=true, summary field/operator/quoted value) ELSE first default ELSE first candidate ELSE nil. Fallback matched=false, summary empty. Filter blocks then field_table rows in input order. A table can retain zero rows. `internal/documentstudio/condition.go -> SelectRecommendedTemplate` `internal/documentstudio/condition.go -> FilterBlocksByCondition`
- String tokens `{{field:ID}}` plus `receipt_number/nomor_tiket, submitted_at/tanggal_pengajuan, review_status, page_title, project_name, workspace_name, assigned_officer, letter_number/nomor_surat, letter_date/tanggal_surat, issue_city/kota_terbit, signer_name/nama_penandatangan, signer_nip/nip_penandatangan, signer_title/jabatan_penandatangan`. Print map keeps letter_date AND known keys in head lines 1..3. Blank forms replace every double-braced block token with 20 underscores. `internal/documentstudio/variables.go -> BuildDocumentVariables` `internal/documentstudio/variables.go -> printVariables` `internal/documentstudio/variables.go -> blankDocumentVariables`
- Files and checks -> comma-space list. Rating -> value / 5. Terms true, 1, yes or agreed -> Agreed, false, 0 or no -> Not agreed. IDR -> Rp plus integer truncated toward zero, dot grouping. USD -> dollar plus comma-grouped integer OR ungrouped two decimals. Unparseable number preserves trimmed text. Dates day month-name year, datetime adds comma HH:mm. English-letter style uses Month D, YYYY for valid date and case-insensitive translations for role, country and funding. `internal/documentstudio/variables.go -> formatFieldAnswer` `internal/documentstudio/variables.go -> formatFileAnswer` `internal/documentstudio/variables.go -> formatNumberValue` `internal/documentstudio/variables.go -> formatDateOnly` `internal/documentstudio/variables.go -> formatDateTimeValue` `internal/documentstudio/variables.go -> BuildDocumentVariables` `internal/documentstudio/variables.go -> englishLetterChoice`
- Number -> trim pattern OR use default -> substitute `{seq}=max(seq,1)` padded to >=3 digits, `{receipt}` trimmed, `{year}` four digits, `{month}` two, `{roman_month}` I..XII, using local date OR UTC when location absent. Workspace timezone lookup defaults empty names to Asia/Jakarta and invalid names to UTC. `internal/documentstudio/variables.go -> FormatLetterNumberPattern` `internal/documentstudio/variables.go -> resolveLocation`

## Acceptance scenarios

- [LOCK] [DOCUMENT-VARIABLES-001](../fixtures/document-variables.json) · Match outranks fallback · `internal/documentstudio/condition.go -> SelectRecommendedTemplate`
  - Given `{"templates":[{"id":"A","priority":1,"isActive":true,"isDefault":true},{"id":"B","priority":2,"isActive":true,"matchRule":{"fieldId":"x","operator":"equals","value":"go"}}]}`
  - When `{"x":"GO"}`
  - Then `select` · result `{"id":"B","matched":true}` · effects `[]`
- [LOCK] [DOCUMENT-VARIABLES-002](../fixtures/document-variables.json) · Absent value equals blank · `internal/documentstudio/condition.go -> EvaluateCondition`
  - Given `{"answers":{}}`
  - When `{"fieldId":"x","operator":"equals","value":""}`
  - Then `evaluate` · result `{"matches":true}` · effects `[]`
- [LOCK] [DOCUMENT-VARIABLES-003](../fixtures/document-variables.json) · Empty substring never matches · `internal/documentstudio/condition.go -> EvaluateCondition`
  - Given `{"answers":{"x":"abc"}}`
  - When `{"fieldId":"x","operator":"contains","value":""}`
  - Then `evaluate` · result `{"matches":false}` · effects `[]`
- [LOCK] [DOCUMENT-VARIABLES-004](../fixtures/document-variables.json) · Sensitive rule rejected · `internal/documentstudio/validator.go -> validateCondition`
  - Given `{"fields":{"x":{"sensitive":true}}}`
  - When `{"fieldId":"x","operator":"is_empty"}`
  - Then `ErrInvalidInput` · result `{"allowed":false}` · effects `[]`
- [LOCK] [DOCUMENT-VARIABLES-005](../fixtures/document-variables.json) · Reject ragged table · `internal/documentstudio/validator.go -> validateTableCells`
  - Given `{"width":2}`
  - When `{"rows":[["a"]]}`
  - Then `ErrInvalidInput` · result `{"allowed":false}` · effects `[]`
- [LOCK] [DOCUMENT-VARIABLES-006](../fixtures/document-variables.json) · Clamp sequence at one · `internal/documentstudio/variables.go -> FormatLetterNumberPattern`
  - Given `{"date":"2026-09-15","zone":"UTC"}`
  - When `{"pattern":"{seq}/DOC/{year}","seq":0}`
  - Then `format` · result `{"number":"001/DOC/2026"}` · effects `[]`
- [LOCK] [DOCUMENT-VARIABLES-007](../fixtures/document-variables.json) · Current sensitivity blocks historic filter · `internal/documentstudio/variables.go -> conditionAnswers`
  - Given `{"published":["x"],"currentSensitive":["x"]}`
  - When `{"answers":{"x":"synthetic"}}`
  - Then `omit` · result `{"answers":{}}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/documentstudio/condition.go` | Primary 1-173 | Domain rules · `EvaluateCondition`, `extractAnswerStrings`, `SelectRecommendedTemplate` |
| `internal/documentstudio/validator.go` | Primary 1-513 | Domain rules · `NormalizeAndValidateTemplate`, `validateTableCells`, `normalizeMargins` |
| `internal/documentstudio/variables.go` | Primary 1-529 | Domain rules · `VariableContext`, `BuildDocumentVariables`, `restrictedDocumentFields` |
| `web/src/components/document-studio/document-block-editor.tsx` | Primary 1-603 | User actions · `ConditionRuleEditor`, `DocumentBlockEditor`, `SUPPORTED_EXTS` |
| `web/src/components/document-studio/variable-palette.tsx` | Primary 1-147 | User actions · `SYSTEM_DOCUMENT_VARIABLES`, `VariablePaletteButton`, `pick` |
| `web/src/lib/document-types.ts` | Primary 1-26, 43-129, 254-305 | Data types · `DocumentPageSize`, `DocumentFontFamily`, `DocumentDateLocale` |
| `internal/documentstudio/model.go` | Context (document-templates) 1-288 | Domain rules · `MarginsMM`, `Letterhead`, `FieldRow` |
| `internal/documentstudio/service_test.go` | Context (document-templates) 1-254 | Go checks · `TestParityFixture`, `cond/`, `vars/` |
| `internal/platform/http/server.go` | Context (document-templates) 455-461 | HTTP handling · `GET /api/v1/assets/{id}/document-template-presets`, `GET /api/v1/document-templates`, `POST /api/v1/document-templates` |
| `web/src/lib/document-api.ts` | Context (document-templates) 1-117 | Client API · `DocumentApiError`, `febUILetterheadURL`, `listPageDocumentPresets` |

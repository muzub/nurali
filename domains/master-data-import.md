# Dataset import and validation

Reference data & sync · stage 2 · 15 files · 2851 LOC (1625 primary) · 1 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [master-data-datasets](master-data-datasets.md)

## Behavior and critical flows [LOCK]

- Authenticated user -> preview delimited text without persistence. Accept `{raw_text?:string,text?:string}`, IF raw_text empty THEN use text. Invalid JSON -> 400 INVALID_BODY. Parser error -> 400 PARSE_FAILED. Empty text succeeds with no data. `internal/platform/http/masterdata_handler.go -> HandlePreviewImport` `internal/masterdata/parser.go -> ParseDelimited`
- Return `ImportPreview={columns:string[],sample_rows:map<string,string>[],total_rows:int,detected_key:string,duplicates:{key:string,count:int}[] or null,blank_keys:int,has_header:boolean,delimiter?:string}`. Sample first min(20,total_rows) data rows. Diagnostics cover ALL rows. Delimiter reported from original text. `internal/masterdata/model.go -> ImportPreview` `internal/masterdata/model.go -> DuplicateEntry` `internal/masterdata/model.go -> DataRow` `internal/masterdata/service.go -> PreviewImport`

### Parser and key selection

- Reject >5242880 bytes (ErrImportTooLarge), strip initial BOM and leading CR/LF. Count separators outside quotes up to first unquoted newline. Choose largest count, tie order tab -> comma -> semicolon, no separators -> comma. `internal/masterdata/parser.go -> ParseDelimited` `internal/masterdata/parser.go -> DetectDelimiter`
- Start quotes ONLY IF cell empty. Inside quotes preserve line breaks, double quote pair -> literal quote. Reject misplaced quote (ErrMalformedQuote), unclosed cell (ErrUnclosedQuote), unexpected non-space/non-tab text after closing quote. Outside quotes split cells on delimiter and rows on CRLF, CR OR LF. Trim each cell, preserve leading zeros, discard wholly empty rows. Reject width >100 (ErrTooManyColumns) OR retained records >10001 (ErrTooManyRows). `internal/masterdata/parser.go -> ParseDelimited`
- `has_header = any(firstRow cell has whole word in {id,name,department,division,supervisor,batch,email,phone,code,option,title,faculty,size,key,nip,nim,role,status}, case insensitive) AND NOT any(cell starts EMP-, 0 plus >=3 digits, OR >=2 uppercase letters then '-' then digits)`. Consume first row ONLY IF has_header. `internal/masterdata/parser.go -> headerPattern` `internal/masterdata/parser.go -> leadingZeroOrIDPattern` `internal/masterdata/parser.go -> ParseDelimited`
- Width=max retained width. Missing header -> Column N (one-based). Truncate names to 200 bytes, reject case-folded __proto__, constructor and prototype (ErrReservedColumn). While lowercase name already taken append increasing space + integer to base starting at 2. Missing value -> empty string. `internal/masterdata/parser.go -> ParseDelimited`
- First column containing id OR exactly key/code/nip/nim (case insensitive) wins, fallback first column OR empty. Count trimmed nonempty values case-sensitively -> return counts >1 in first-seen order. Count missing/whitespace separately. `internal/masterdata/parser.go -> DetectKeyColumn` `internal/masterdata/parser.go -> FindDuplicates` `internal/masterdata/parser.go -> CountBlankKeys`
- Save validation -> reject rows >10000, columns >100, blank or exact duplicate headers, names >200 bytes, total bytes of title + key_column + column names + all row keys and values >5242880. Then require nonblank title, columns, rows, exact key membership, no blanks, no duplicate keys. Errors in order include ErrTooManyRows, ErrTooManyColumns, ErrImportTooLarge, ErrEmptyTitle, ErrNoColumns, ErrNoRows, ErrKeyColumnMissing, ErrBlankKey, ErrDuplicateKey (up to 3 examples). `internal/masterdata/validator.go -> ValidateDataset`

### Import screen

- [REDESIGN_CANDIDATE] Editor -> paste OR upload CSV/XLS/XLSX <=5000000 bytes. CSV -> text. Workbook -> first sheet formatted strings with empty defaults, quote and escape values, join as TSV. Parse -> reject zero rows, otherwise replace columns and rows, choose first whole-word id OR key/code match ELSE first column, reset page to 0. Busy or empty -> disable save. `web/src/views/master-data/master-editor.tsx -> MasterEditor` `web/src/lib/master-data.ts -> parseDelimited`
- [INTENTIONAL_RULE] Save requires title, columns, rows, key and clean key diagnostics. Optional page mapping follows successful dataset save. IF mapping fails THEN keep dataset, report partial success and allow builder reconnection. `web/src/views/master-data/master-editor.tsx -> MasterEditor`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/datasets/preview` | session | `{raw_text?:string,text?:string}` | `200 ImportPreview` | `internal/platform/http/server.go -> POST /api/v1/datasets/preview` `internal/platform/http/masterdata_handler.go -> HandlePreviewImport` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePreviewImport | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_BODY` — Failed to parse JSON body<br>400 `PARSE_FAILED` — parse failed | `internal/platform/http/masterdata_handler.go -> HandlePreviewImport` |

## Owner decisions

- [LEGACY_QUIRK] Server preview accepts 10001 headerless rows before validation. Browser rejects >10000 data rows and limits pasted text to 5000000 JS string units. `internal/masterdata/parser.go -> ParseDelimited` `internal/masterdata/validator.go -> ValidateDataset` `web/src/lib/master-data.ts -> parseDelimited`
- [LEGACY_QUIRK] Editor duplicate diagnostics lowercase keys. Server compares trimmed values case-sensitively. Header heuristics and suffix allocation also differ. `web/src/lib/master-data.ts -> duplicates` `web/src/lib/master-data.ts -> parseDelimited` `internal/masterdata/parser.go -> FindDuplicates` `internal/masterdata/parser.go -> ParseDelimited`

## Acceptance scenarios

- [LOCK] [MASTER-DATA-IMPORT-001](../fixtures/master-data-import.json) · Quoted comma and leading zeros · `internal/platform/http/masterdata_handler.go -> HandlePreviewImport`
  - Given `{"session":true}`
  - When `{"raw_text":"ID,Name\n001,\"A,B\""}`
  - Then `200` · result `{"has_header":true,"sample_rows":[{"ID":"001","Name":"A,B"}],"detected_key":"ID"}` · effects `[]`
- [LOCK] [MASTER-DATA-IMPORT-002](../fixtures/master-data-import.json) · Report blanks and duplicates · `internal/masterdata/service.go -> PreviewImport`
  - Given `{"session":true}`
  - When `{"raw_text":"ID,Name\nA,X\nA,Y\n,Z"}`
  - Then `preview` · result `{"total_rows":3,"blank_keys":1,"duplicates":[{"key":"A","count":2}]}` · effects `[]`
- [LOCK] [MASTER-DATA-IMPORT-003](../fixtures/master-data-import.json) · Byte limit exceeded · `internal/masterdata/parser.go -> ParseDelimited`
  - Given `{}`
  - When `{"inputBytes":5242881}`
  - Then `ErrImportTooLarge` · result `{"parsed":false}` · effects `[]`
- [LOCK] [MASTER-DATA-IMPORT-004](../fixtures/master-data-import.json) · Unclosed quoted value · `internal/masterdata/parser.go -> ParseDelimited`
  - Given `{}`
  - When `{"text":"ID,Name\n1,\"bad"}`
  - Then `ErrUnclosedQuote` · result `{"parsed":false}` · effects `[]`
- [LOCK] [MASTER-DATA-IMPORT-005](../fixtures/master-data-import.json) · Preview input cannot be saved empty · `internal/masterdata/validator.go -> ValidateDataset`
  - Given `{}`
  - When `{"title":"Catalog","columns":["ID"],"keyColumn":"ID","rows":[]}`
  - Then `ErrNoRows` · result `{"accepted":false}` · effects `[]`
- [LOCK] [MASTER-DATA-IMPORT-006](../fixtures/master-data-import.json) · Session missing · `internal/platform/http/masterdata_handler.go -> HandlePreviewImport`
  - Given `{"session":false}`
  - When `{"text":"ID"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [MASTER-DATA-IMPORT-007](../fixtures/master-data-import.json) · Reserved header · `internal/masterdata/parser.go -> ParseDelimited`
  - Given `{}`
  - When `{"text":"ID,Constructor\n1,x"}`
  - Then `ErrReservedColumn` · result `{"parsed":false}` · effects `[]`
- [LOCK] [MASTER-DATA-IMPORT-008](../fixtures/master-data-import.json) · Malformed JSON at POST /api/v1/datasets/preview · `internal/platform/http/masterdata_handler.go -> HandlePreviewImport`
  - Given `{"access":"authorized","pathParameters":"valid"}`
  - When `{"operation":"POST /api/v1/datasets/preview","rawBody":"{"}`
  - Then `400` · result `{"code":"INVALID_BODY"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/masterdata/parser.go` | Primary 1-318 | Domain rules · `DetectDelimiter`, `ParseDelimited`, `DetectKeyColumn` |
| `internal/masterdata/validator.go` | Primary 1-107 | Domain rules · `ValidateDataset`, `ValidateOptionList` |
| `internal/platform/http/masterdata_handler_test.go` | Primary 1-55, 69-188, 345-361 | Go checks · `TestMasterDataHandler_PreviewAndCreate`, `TestMasterDataHandler_UpdateAndLookup`, `TestMasterDatasetCreationDisabledFeature` |
| `internal/platform/http/server.go` | Primary 313 | HTTP handling · `POST /api/v1/datasets/preview` |
| `web/src/lib/master-data.ts` | Primary 1-60 | Client rules · `parseDelimited`, `duplicates`, `samplePaste` |
| `web/src/views/master-data/master-editor.tsx` | Primary 1-851 | Screen · `MasterEditorProps`, `MasterEditor`, `latency` |
| `web/tests/backend/master-regressions.spec.ts` | Primary 1-38, 108-122, 158-166 | Browser scenarios · `master dataset edit persists the server version and survives reload`, `master dataset archive persists and stays hidden after reload`, `dataset stale edit is rejected without overwriting server rows` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 230-263 | Browser scenarios · `#030 dataset detail preserves filtering and keyboard focus` |
| `api/openapi.yaml` | Context (master-data-datasets) 1457-1596, 4326-4385, 4411-4497 | API schema · `/api/v1/datasets`, `/api/v1/datasets/preview`, `/api/v1/datasets/{id}` |
| `internal/asset/service.go` | Context (master-data-datasets) 493-499 | Domain rules · `Service.CheckDatasetUsage`, `Service.ListDatasetPageLinks` |
| `internal/masterdata/masterdata_test.go` | Context (master-data-datasets) 1-208, 262-298 | Go checks · `TestParser_DelimitersAndQuotes`, `TestParser_LeadingZeroPreservation`, `TestParser_BOMAndLimits` |
| `internal/masterdata/model.go` | Context (master-data-datasets) 1-83 | Domain rules · `DataRow`, `Dataset`, `DatasetVersion` |
| `internal/masterdata/service.go` | Context (master-data-datasets) 1-98, 198-222 | Domain rules · `Service`, `NewService`, `Service.PreviewImport` |
| `internal/platform/http/masterdata_handler.go` | Context (master-data-datasets) 1-398 | HTTP handling · `MasterDataHandler`, `NewMasterDataHandler`, `MasterDataHandler.HandleListDatasets` |
| `web/src/lib/go-api.ts` | Context (master-data-datasets) 73-95, 217-252, 1453-1460, 1468-1476, 1874-1880 | Client API · `BackendDataset`, `BackendDatasetVersion`, `DatasetPageLink` |

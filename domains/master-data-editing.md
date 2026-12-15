# Dataset spreadsheet editing

Reference data & sync · stage 2 · 13 files · 2934 LOC (2036 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [master-data-datasets](master-data-datasets.md)

## Behavior and critical flows [LOCK]

- [REDESIGN_CANDIDATE] Editor -> select search key, filter and page rows, inspect duplicate-key counts, edit cells inline or open Add Row. Row edit/duplicate/delete callbacks carry original index. Manage Columns -> inspect fill statistics, set key, move, insert, rename, clear or delete. Edge moves and last-column deletion are disabled. `web/src/views/master-data/spreadsheet-table.tsx -> SpreadsheetTable` `web/src/views/master-data/spreadsheet-table.tsx -> SpreadsheetTableProps` `web/src/views/master-data/column-dialogs.tsx -> ManageColsModal`
- New blank row -> fill every column with empty string AND switch to `floor(previousRowCount/pageSize)`. In row dialog Ctrl/Meta+Enter -> save with keepOpen=true, Enter in last cell -> save with keepOpen=false. `web/src/views/master-data/spreadsheet-table.tsx -> SpreadsheetTable` `web/src/views/master-data/column-dialogs.tsx -> AddRowModal`

### Local data transformations

- `State={columns:string[],rows:map<string,string>[],keyColumn:string}`. Rename returns State, insert and delete return State plus `error?:string`. Operations produce new values, failures preserve draft. No HTTP status for local validation. `web/src/lib/column-ops.ts -> RenameResult` `web/src/lib/column-ops.ts -> DeleteResult` `web/src/lib/column-ops.ts -> InsertResult` `internal/masterdata/model.go -> DataRow`
- Rename(oldName,newName) -> trim new name. Blank OR unchanged -> no-op, case-insensitive collision with another column -> throw Error. ELSE map listed row properties to new names, missing values -> empty string. IF key renamed THEN switch key too. `web/src/lib/column-ops.ts -> renameColumn`
- Insert(newColName,index,defaultValue='') -> reject blank trimmed OR case-folded duplicate name via error. Splice at `max(0,min(index,columnCount))`, populate every row AND use inserted name IF no prior key. Delete(targetColumn) -> reject count <=1, ELSE drop property from every row AND IF deleting key THEN select first surviving column. `web/src/lib/column-ops.ts -> insertColumnAt` `web/src/lib/column-ops.ts -> deleteColumn`
- Move(from,to) -> copied name array, splice ONLY IF distinct indices both within [0,count). Duplicate(source) -> `{columns:string[],rows:DataRow[],newColumnName:string}`. Choose first free case-insensitive name source_copy, source_copy2, ... and insert immediately after source OR at end IF missing. Copy value ELSE empty. Clear(target) -> rows with target emptied and header retained. `web/src/lib/column-ops.ts -> moveColumn` `web/src/lib/column-ops.ts -> duplicateColumn` `web/src/lib/column-ops.ts -> clearColumnData`
- Sort(rows,column,direction) -> copied rows. Trim both values, missing -> empty. IF both nonempty AND convert to numbers without NaN THEN compare by subtraction ELSE locale compare with numeric ordering and base sensitivity. Ascending -> comparison, descending -> negative. Transform -> map target to trim, uppercase, lowercase OR titlecase (lowercase then capitalize first nonspace at start or after whitespace, hyphen or slash). `web/src/lib/column-ops.ts -> sortRowsByColumn` `web/src/lib/column-ops.ts -> transformColumnValues`
- For each column emit `{column:string,totalRows:int,filledRows:int,emptyRows:int,fillRatePercent:int,uniqueValues:int,isKeyColumn:boolean,hasDuplicates:boolean}`. `filled=count(nonempty trim(value)), empty=total-filled, rate=total ? round(100*filled/total) : 0, unique=size(set(lowercase(trimmedNonempty))), duplicates=unique<filled`. Key matches exactly. `web/src/lib/column-ops.ts -> ColumnStats` `web/src/lib/column-ops.ts -> calculateColumnStats`

### Navigation and save

- `{row:int,col:int,totalRows:int,totalCols:int,key:string,shiftKey?:boolean} -> {target:{row:int,col:int},shouldCreateRow:boolean} or null`. Zero-based. Nonpositive size, unsupported input OR blocked movement -> null. Tab -> right, wrap to next row column zero. Shift+Tab -> inverse. Enter -> down, Shift+Enter -> up. ArrowDown OR ArrowUp -> vertical only. `web/src/lib/spreadsheet-nav.ts -> NavigationOptions` `web/src/lib/spreadsheet-nav.ts -> NavigationResult` `web/src/lib/spreadsheet-nav.ts -> getNextSpreadsheetCell`
- [INTENTIONAL_RULE] ONLY forward Tab at final cell OR forward Enter on bottom row requests creation. Target row=totalRows, col=0 for Tab OR current col for Enter. Arrow keys NEVER append. `web/src/lib/spreadsheet-nav.ts -> getNextSpreadsheetCell`
- Persist via session + PermEdit route PUT `/api/v1/datasets/{id}`. `{title:string,key_column:string,columns:string[],rows:DataRow[],expected_version:int}` uses loaded version. Save requires nonblank title, 1..100 distinct nonblank names, 1..10000 rows, existing key without blank OR duplicate values. Result `{dataset:Dataset,version:DatasetVersion}` -> updated master detail. `internal/platform/http/server.go -> RequirePermission` `web/src/lib/go-api.ts -> updateGoMaster` `internal/masterdata/validator.go -> ValidateDataset` `internal/masterdata/model.go -> Dataset` `internal/masterdata/model.go -> DatasetVersion`
- `Dataset={id:string,workspace_id:string,project_id:string,title:string,description:string,key_column:string,columns:string[],version:int,archived:boolean,row_count:int,created_at:timestamp,updated_at:timestamp}`. `DatasetVersion={id:string,dataset_id:string,version:int,key_column:string,columns:string[],row_count:int,rows?:DataRow[],created_by?:string,created_at:timestamp}`. `internal/masterdata/model.go -> Dataset` `internal/masterdata/model.go -> DatasetVersion`

## Owner decisions

- [LEGACY_QUIRK] Duplicate-column commands with a missing source silently append a blank copy. `web/src/lib/column-ops.ts -> duplicateColumn`

## Acceptance scenarios

- [LOCK] [MASTER-DATA-EDITING-001](../fixtures/master-data-editing.json) · Rename key and row property · `web/src/lib/column-ops.ts -> renameColumn`
  - Given `{"columns":["ID","A"],"rows":[{"ID":"7","A":"X"}],"keyColumn":"ID"}`
  - When `{"oldName":"ID","newName":"Code"}`
  - Then `ok` · result `{"keyColumn":"Code","rows":[{"Code":"7","A":"X"}]}` · effects `[]`
- [LOCK] [MASTER-DATA-EDITING-002](../fixtures/master-data-editing.json) · Last column is protected · `web/src/lib/column-ops.ts -> deleteColumn`
  - Given `{"columns":["ID"],"keyColumn":"ID"}`
  - When `{"targetColumn":"ID"}`
  - Then `error` · result `{"columns":["ID"],"keyColumn":"ID"}` · effects `[]`
- [LOCK] [MASTER-DATA-EDITING-003](../fixtures/master-data-editing.json) · Clamp beyond end · `web/src/lib/column-ops.ts -> insertColumnAt`
  - Given `{"columns":["ID"],"rows":[{"ID":"7"}],"keyColumn":"ID"}`
  - When `{"newColName":"Tag","targetIndex":5}`
  - Then `ok` · result `{"columns":["ID","Tag"],"rows":[{"ID":"7","Tag":""}]}` · effects `[]`
- [LOCK] [MASTER-DATA-EDITING-004](../fixtures/master-data-editing.json) · Name collides ignoring case · `web/src/lib/column-ops.ts -> renameColumn`
  - Given `{"columns":["Code","Name"]}`
  - When `{"oldName":"Code","newName":"name"}`
  - Then `Error` · result `{"changed":false}` · effects `[]`
- [LOCK] [MASTER-DATA-EDITING-005](../fixtures/master-data-editing.json) · Tab after final cell · `web/src/lib/spreadsheet-nav.ts -> getNextSpreadsheetCell`
  - Given `{"totalRows":2,"totalCols":2}`
  - When `{"row":1,"col":1,"key":"Tab"}`
  - Then `navigate` · result `{"target":{"row":2,"col":0},"shouldCreateRow":true}` · effects `[]`
- [LOCK] [MASTER-DATA-EDITING-006](../fixtures/master-data-editing.json) · Do not append on ArrowDown · `web/src/lib/spreadsheet-nav.ts -> getNextSpreadsheetCell`
  - Given `{"totalRows":2,"totalCols":2}`
  - When `{"row":1,"col":1,"key":"ArrowDown"}`
  - Then `null` · result `{"append":false}` · effects `[]`
- [LOCK] [MASTER-DATA-EDITING-007](../fixtures/master-data-editing.json) · Ignore blanks and fold case · `web/src/lib/column-ops.ts -> calculateColumnStats`
  - Given `{"columns":["ID"],"keyColumn":"ID"}`
  - When `{"rows":[{"ID":" A"},{"ID":"a"},{"ID":""}]}`
  - Then `stats` · result `{"filledRows":2,"uniqueValues":1,"fillRatePercent":67,"hasDuplicates":true}` · effects `[]`
- [LOCK] [MASTER-DATA-EDITING-008](../fixtures/master-data-editing.json) · Read-only user cannot submit edits · `internal/platform/http/server.go -> RequirePermission`
  - Given `{"session":true,"PermEdit":false}`
  - When `{"method":"PUT","resource":"datasets/id"}`
  - Then `deny` · result `{"saved":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/lib/column-ops.ts` | Primary 1-312 | Client rules · `RenameResult`, `DeleteResult`, `InsertResult` |
| `web/src/lib/spreadsheet-nav.ts` | Primary 1-91 | Client rules · `CellCoord`, `NavigationResult`, `NavigationOptions` |
| `web/src/views/master-data/column-dialogs.tsx` | Primary 1-510 | User actions · `AddRowModalProps`, `AddRowModal`, `ManageColsModalProps` |
| `web/src/views/master-data/spreadsheet-table.tsx` | Primary 1-790 | User actions · `SpreadsheetTableProps`, `SpreadsheetTable`, `latency` |
| `web/tests/column-ops.test.ts` | Primary 1-181 | Client checks · `COL-01: renameColumn migrates row keys and preserves keyColumn`, `COL-02: renameColumn rejects duplicate column names`, `COL-03: deleteColumn prevents removing last column` |
| `web/tests/idle-and-dataset.test.ts` | Primary 48-199 | Client checks · `DATASET-01: duplicate search keys are accurately identified`, `DATASET-02: row duplication generates unique duplicate search key`, `DATASET-03: adding column dynamically propagates empty cell to existing rows` |
| `internal/asset/service.go` | Context (master-data-datasets) 493-499 | Domain rules · `Service.CheckDatasetUsage`, `Service.ListDatasetPageLinks` |
| `internal/masterdata/model.go` | Context (master-data-datasets) 1-83 | Domain rules · `DataRow`, `Dataset`, `DatasetVersion` |
| `internal/masterdata/service.go` | Context (master-data-datasets) 1-98, 198-222 | Domain rules · `Service`, `NewService`, `Service.PreviewImport` |
| `internal/masterdata/validator.go` | Context (master-data-import) 1-107 | Domain rules · `ValidateDataset`, `ValidateOptionList` |
| `internal/platform/http/server.go` | Context (master-data-datasets) 309-312, 314-316 | HTTP handling · `GET /api/v1/datasets`, `GET /api/v1/datasets/page-links`, `POST /api/v1/datasets` |
| `web/src/lib/go-api.ts` | Context (master-data-datasets) 73-95, 217-252, 1453-1460, 1468-1476, 1874-1880 | Client API · `BackendDataset`, `BackendDatasetVersion`, `DatasetPageLink` |
| `web/src/views/master-data.tsx` | Context (master-data-datasets) 1-488 | Screen · `DatasetSortField`, `MasterDataView` · header through L30 only |

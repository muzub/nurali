# Master datasets and immutable versions

Reference data & sync · stage 2 · 19 files · 2982 LOC (2874 primary) · 6 primary HTTP routes · 3 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-projects](workspace-projects.md)

## Behavior and critical flows [LOCK]

- Workspace member -> browse active reference data. `?project_id:string` empty OR all -> retain unscoped datasets AND datasets in accessible projects. Specific parseable project -> require access. Output `{datasets:Dataset[]}` ordered by updated_at DESC in PostgreSQL. Empty list -> []. `internal/platform/http/masterdata_handler.go -> HandleListDatasets` `internal/masterdata/store.go -> ListDatasets`
- [REDESIGN_CANDIDATE] Dataset screen -> search, linked-page filter, sort (default updatedAt descending), details/grid, select -> view/edit or create. Options tab opens a separate catalog. Editor sends observed version with the entire row set. `web/src/views/master-data.tsx -> MasterDataView` `web/src/lib/go-api.ts -> updateGoMaster`
- Master operator -> create ONLY IF workspace master enabled when feature resolver configured AND PermMaster. Optional project_id must parse as assigned UUID, default first assignment ELSE zero UUID. Detail, links, edit and archive also call the master access gate (403 FORBIDDEN, feature load error 503 UNAVAILABLE). Edit additionally needs PermEdit at entry AND (master OR edit) at handler. Archive additionally needs PermDeleteOwn at entry AND (master OR deleteOwn) at handler. `internal/platform/http/masterdata_handler.go -> HandleCreateDataset` `internal/platform/http/masterdata_handler.go -> HandleListDatasetPageLinks` `internal/platform/http/masterdata_handler.go -> HandleGetDataset` `internal/platform/http/masterdata_handler.go -> HandleUpdateDataset` `internal/platform/http/masterdata_handler.go -> HandleArchiveDataset` `internal/platform/http/server.go -> RequirePermission`
- Get and update reject inaccessible parseable stored project UUIDs. Archive rejects invalid OR inaccessible project IDs. Links return `{links:map<datasetId,{id:string,title:string}[]>}` across all workspace projects for admin/super_admin ELSE assigned projects only. Include page drafts and active snapshots of published pages. `internal/platform/http/masterdata_handler.go -> HandleGetDataset` `internal/platform/http/masterdata_handler.go -> HandleUpdateDataset` `internal/platform/http/masterdata_handler.go -> HandleArchiveDataset` `internal/platform/http/masterdata_handler.go -> HandleListDatasetPageLinks` `internal/asset/store.go -> ListDatasetPageLinks` `web/src/lib/go-api.ts -> DatasetPageLink`

### Write and recovery rules

- Create OR edit requires nonblank title, 1..100 unique exact nonblank columns (each <=200 bytes), key_column matching a column exactly, 1..10000 rows. `DataRow = map<string,string>`. `bytes(title)+bytes(key_column)+sum(bytes(column))+sum(bytes(rowKey)+bytes(value)) <= 5242880`. Reject blank trimmed keys before duplicates -> 422 VALIDATION_FAILED. Other validation -> 400 VALIDATION_FAILED. Description optional, omitted OR null on edit -> preserve existing. `internal/masterdata/model.go -> DataRow` `internal/masterdata/validator.go -> ValidateDataset` `internal/platform/http/masterdata_handler.go -> HandleCreateDataset` `internal/platform/http/masterdata_handler.go -> HandleUpdateDataset`
- Create -> insert dataset at version 1 AND snapshot with row_count=len(rows) AND rows atomically. Read, create and edit -> `{dataset:Dataset,version:DatasetVersion}`. SQL reads version rows by key_value ASC. Metadata-only reads skip row bodies. `internal/masterdata/store.go -> CreateDataset` `internal/masterdata/store.go -> GetDatasetVersion` `internal/masterdata/service.go -> GetDatasetMetadata` `internal/platform/http/masterdata_handler.go -> HandleGetDataset` `internal/platform/http/masterdata_handler.go -> HandleCreateDataset` `internal/platform/http/masterdata_handler.go -> HandleUpdateDataset`
- Edit -> validate -> lock unarchived workspace dataset -> IF expected_version > 0 AND differs THEN 409 VERSION_CONFLICT, refresh before reapplying -> ELSE increment version, replace metadata, append immutable snapshot and rows, commit. Concurrent matching editors -> one winner. `internal/masterdata/service.go -> UpdateDatasetIfVersion` `internal/masterdata/store.go -> UpdateDataset` `internal/masterdata/review1310_test.go -> TestConcurrentDatasetEditorsCannotOverwriteNewVersion` `internal/masterdata/masterdata_test.go -> TestDatasetVersion_Immutability`
- Archive -> lock workspace dataset -> IF registered usage check finds active published binding THEN 409 DATASET_IN_USE -> ELSE set archived AND update timestamp, commit 204. Draft links alone do NOT meet this usage test. Archive hides from list, preserves historical versions. `internal/masterdata/store.go -> ArchiveDataset` `internal/asset/store.go -> CheckDatasetUsage` `internal/masterdata/store.go -> ListDatasets` `internal/platform/http/masterdata_handler.go -> HandleArchiveDataset`
- [INTENTIONAL_RULE] Usage aliases employees or employee-roster match `00000000-0000-0000-0000-000000000020`, students or student-registry match `00000000-0000-0000-0000-000000000021` in either direction. `internal/asset/store.go -> datasetMatches`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/datasets` | session | `?project_id:string` | `200 {datasets:Dataset[]}` | `internal/platform/http/server.go -> GET /api/v1/datasets` `internal/platform/http/masterdata_handler.go -> HandleListDatasets` |
| [REDESIGN_CANDIDATE] `GET /api/v1/datasets/page-links` | session AND master AND master feature | — | `200 {links:map<datasetId,{id:string,title:string}[]>}` | `internal/platform/http/server.go -> GET /api/v1/datasets/page-links` `internal/platform/http/masterdata_handler.go -> HandleListDatasetPageLinks` |
| [REDESIGN_CANDIDATE] `POST /api/v1/datasets` | session AND master AND master feature | `{project_id?:UUID,title:string,description?:string,key_column:string,columns:string[],rows:DataRow[]}` | `201 {dataset:Dataset,version:DatasetVersion}` | `internal/platform/http/server.go -> POST /api/v1/datasets` `internal/platform/http/masterdata_handler.go -> HandleCreateDataset` |
| [REDESIGN_CANDIDATE] `GET /api/v1/datasets/{id}` | session AND master AND master feature | — | `200 {dataset:Dataset,version:DatasetVersion}` | `internal/platform/http/server.go -> GET /api/v1/datasets/{id}` `internal/platform/http/masterdata_handler.go -> HandleGetDataset` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/datasets/{id}` | session AND master AND master feature AND PermEdit | `{title:string,description?:string or null,key_column:string,columns:string[],rows:DataRow[],expected_version?:int}` | `200 {dataset:Dataset,version:DatasetVersion}` | `internal/platform/http/server.go -> PUT /api/v1/datasets/{id}` `internal/platform/http/masterdata_handler.go -> HandleUpdateDataset` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/datasets/{id}` | session AND master AND master feature AND PermDeleteOwn | — | 204 | `internal/platform/http/server.go -> DELETE /api/v1/datasets/{id}` `internal/platform/http/masterdata_handler.go -> HandleArchiveDataset` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListDatasets | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Not assigned to this project<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/masterdata_handler.go -> HandleListDatasets` |
| HandleListDatasetPageLinks | 401 `UNAUTHORIZED` — Authentication required<br>503 `UNAVAILABLE` — Dataset usage could not be loaded | `internal/platform/http/masterdata_handler.go -> HandleListDatasetPageLinks` |
| HandleCreateDataset | 401 `UNAUTHORIZED` — Authentication required<br>503 `UNAVAILABLE` — Workspace features could not be loaded<br>403 `FORBIDDEN` — Master datasets are disabled for this workspace<br>403 `FORBIDDEN` — Missing master dataset permission<br>400 `INVALID_BODY` — Failed to parse JSON body<br>403 `FORBIDDEN` — Invalid or unassigned project<br>422 `VALIDATION_FAILED` — validation failed<br>400 `VALIDATION_FAILED` — validation failed | `internal/platform/http/masterdata_handler.go -> HandleCreateDataset` |
| HandleGetDataset | 401 `UNAUTHORIZED` — Authentication required<br>404 `NOT_FOUND` — Dataset not found<br>403 `FORBIDDEN` — Not assigned to this project<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/masterdata_handler.go -> HandleGetDataset` |
| HandleUpdateDataset | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Missing master dataset edit permission<br>409 `VERSION_CONFLICT` — version conflict<br>404 `NOT_FOUND` — Dataset not found<br>403 `FORBIDDEN` — Not assigned to this project<br>400 `INVALID_BODY` — Failed to parse JSON body<br>422 `VALIDATION_FAILED` — validation failed<br>400 `VALIDATION_FAILED` — validation failed<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/masterdata_handler.go -> HandleUpdateDataset` |
| HandleArchiveDataset | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Missing archive permission<br>404 `NOT_FOUND` — Dataset not found<br>403 `FORBIDDEN` — Not assigned to this project<br>409 `VERSION_CONFLICT` — version conflict<br>409 `DATASET_IN_USE` — dataset in use<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/masterdata_handler.go -> HandleArchiveDataset` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Dataset` `{id:string, workspace_id:string, project_id:string, title:string, description:string, key_column:string, columns:string[], version:int, archived:boolean, row_count:int, created_at:timestamp, updated_at:timestamp}` `internal/masterdata/model.go -> Dataset`
- `DatasetVersion` `{id:string, dataset_id:string, version:int, key_column:string, columns:string[], row_count:int, rows?:DataRow[], created_by?:string, created_at:timestamp}` `internal/masterdata/model.go -> DatasetVersion`
- `OptionList` `{id:string, workspace_id:string, project_id:string, name:string, options:string[], created_at:timestamp, updated_at:timestamp, publication:OptionListPublication}` `internal/masterdata/model.go -> OptionList`
- `OptionListPublication` `{official?:boolean, aliases?:string[], projects?:string[], parents?:map[string]string}` `internal/masterdata/model.go -> OptionListPublication`
- `DuplicateEntry` `{key:string, count:int}` `internal/masterdata/model.go -> DuplicateEntry`
- `ImportPreview` `{columns:string[], sample_rows:DataRow[], total_rows:int, detected_key:string, duplicates:DuplicateEntry[], blank_keys:int, has_header:boolean, delimiter?:string}` `internal/masterdata/model.go -> ImportPreview`
- `LookupResult` `{found:boolean, key:string, dataset_id:string, version:int, data?:DataRow, field_values?:map[string]string}` `internal/masterdata/model.go -> LookupResult`

## Owner decisions

- [LEGACY_QUIRK] Missing or nonpositive expected_version bypasses conflict checking. `internal/masterdata/store.go -> UpdateDataset`
- [LEGACY_QUIRK] Direct SQL detail lookup omits the archived filter applied on listing and editing. `internal/masterdata/store.go -> GetDataset` `internal/masterdata/store.go -> ListDatasets` `internal/masterdata/store.go -> UpdateDataset`

## Acceptance scenarios

- [LOCK] [MASTER-DATA-DATASETS-001](../fixtures/master-data-datasets.json) · Create first immutable snapshot · `internal/masterdata/store.go -> CreateDataset`
  - Given `{"workspace":"W"}`
  - When `{"title":"Codes","columns":["ID"],"key_column":"ID","rows":[{"ID":"007"}]}`
  - Then `created` · result `{"version":1,"row_count":1}` · effects `[]`
- [LOCK] [MASTER-DATA-DATASETS-002](../fixtures/master-data-datasets.json) · Matching positive version · `internal/masterdata/store.go -> UpdateDataset`
  - Given `{"version":2,"archived":false,"payloadValid":true}`
  - When `{"expected_version":2}`
  - Then `updated` · result `{"version":3}` · effects `[]`
- [LOCK] [MASTER-DATA-DATASETS-003](../fixtures/master-data-datasets.json) · Second editor loses race · `internal/platform/http/masterdata_handler.go -> HandleUpdateDataset`
  - Given `{"version":3,"payloadValid":true,"authorized":true}`
  - When `{"expected_version":2}`
  - Then `409` · result `{"code":"VERSION_CONFLICT"}` · effects `[]`
- [LOCK] [MASTER-DATA-DATASETS-004](../fixtures/master-data-datasets.json) · Above row bound · `internal/masterdata/validator.go -> ValidateDataset`
  - Given `{"columns":["ID"]}`
  - When `{"rowCount":10001}`
  - Then `ErrTooManyRows` · result `{"accepted":false}` · effects `[]`
- [LOCK] [MASTER-DATA-DATASETS-005](../fixtures/master-data-datasets.json) · Blank key after trimming · `internal/platform/http/masterdata_handler.go -> HandleCreateDataset`
  - Given `{"authorized":true}`
  - When `{"title":"Codes","columns":["ID"],"key_column":"ID","rows":[{"ID":" "}]}`
  - Then `422` · result `{"code":"VALIDATION_FAILED"}` · effects `[]`
- [LOCK] [MASTER-DATA-DATASETS-006](../fixtures/master-data-datasets.json) · Published usage blocks archive · `internal/platform/http/masterdata_handler.go -> HandleArchiveDataset`
  - Given `{"authorized":true,"activePublishedRefs":1}`
  - When `{"operation":"DELETE"}`
  - Then `409` · result `{"code":"DATASET_IN_USE","archived":false}` · effects `[]`
- [LOCK] [MASTER-DATA-DATASETS-007](../fixtures/master-data-datasets.json) · Feature disabled · `internal/platform/http/masterdata_handler.go -> HandleCreateDataset`
  - Given `{"master":false,"permission":"master"}`
  - When `{"operation":"POST"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [MASTER-DATA-DATASETS-008](../fixtures/master-data-datasets.json) · Missing authenticated principal at GET /api/v1/datasets · `internal/platform/http/masterdata_handler.go -> HandleListDatasets`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/datasets"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1457-1596, 4326-4385, 4411-4497 | API schema · `/api/v1/datasets`, `/api/v1/datasets/preview`, `/api/v1/datasets/{id}` |
| `internal/asset/service.go` | Primary 493-499 | Domain rules · `Service.CheckDatasetUsage`, `Service.ListDatasetPageLinks` |
| `internal/asset/store.go` | Primary 612-693, 1416-1480 | Persistence · `datasetMatches`, `MemoryStore.CheckDatasetUsage`, `MemoryStore.ListDatasetPageLinks` |
| `internal/masterdata/masterdata_test.go` | Primary 1-208, 262-298 | Go checks · `TestParser_DelimitersAndQuotes`, `TestParser_LeadingZeroPreservation`, `TestParser_BOMAndLimits` |
| `internal/masterdata/model.go` | Primary 1-83 | Domain rules · `DataRow`, `Dataset`, `DatasetVersion` |
| `internal/masterdata/review1310_test.go` | Primary 1-46 | Go checks · `TestConcurrentDatasetEditorsCannotOverwriteNewVersion` |
| `internal/masterdata/service.go` | Primary 1-98, 198-222 | Domain rules · `Service`, `NewService`, `Service.PreviewImport` |
| `internal/masterdata/store.go` | Primary 1-261, 388-681 | Persistence · `UsageChecker`, `Store`, `MemoryStore` |
| `internal/platform/db/master_regression_integration_test.go` | Primary 1-107 | Go checks · `TestPostgresBlockMetricsPreservePublishedSnapshot` |
| `internal/platform/http/master_update_regression_test.go` | Primary 1-51 | Go checks · `TestOptionUpdateRejectsForeignProjectDisabledFeatureAndStaleEditor` |
| `internal/platform/http/masterdata_handler.go` | Primary 1-398 | HTTP handling · `MasterDataHandler`, `NewMasterDataHandler`, `MasterDataHandler.HandleListDatasets` |
| `internal/platform/http/server.go` | Primary 309-312, 314-316 · Context (master-data-import) 313 | HTTP handling · `GET /api/v1/datasets`, `GET /api/v1/datasets/page-links`, `POST /api/v1/datasets` |
| `migrations/000001_initial_schema.up.sql` | Primary 360-409 | Schema change · `dataset_rows`, `dataset_versions`, `datasets` |
| `web/src/lib/go-api.ts` | Primary 73-95, 217-252, 1453-1460, 1468-1476, 1874-1880 | Client API · `BackendDataset`, `BackendDatasetVersion`, `DatasetPageLink` |
| `web/src/lib/store.ts` | Primary 444-461, 477-507 | Client rules · `existing`, `previous`, `rows` |
| `web/src/lib/types.ts` | Primary 41-42 | Data types · `MasterVersion`, `MasterData` |
| `web/src/styles/workspace.css` | Primary 1484-1629 | Layout · `.dataset-explorer-wrapper`, `.dark`, `.dataset-explorer-scroll` |
| `web/src/views/master-data.tsx` | Primary 1-488 | Screen · `DatasetSortField`, `MasterDataView` · header through L30 only |
| `internal/masterdata/validator.go` | Context (master-data-import) 1-107 | Domain rules · `ValidateDataset`, `ValidateOptionList` |

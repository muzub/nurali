# Reusable option lists and official catalogs

Reference data & sync · stage 2 · 19 files · 2236 LOC (1467 primary) · 5 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [master-data-datasets](master-data-datasets.md)

## Behavior and critical flows [LOCK]

- Workspace authors -> retrieve reusable choices. Require session AND (master OR create OR edit) AND enabled master feature when configured. Flag read failure or disabled -> 403 FORBIDDEN. Optional `project_id:string` all OR empty -> workspace, ELSE require accessible UUID. SQL orders by name ascending and includes local lists OR official lists explicitly granted to that project. `internal/platform/http/masterdata_handler.go -> HandleListOptionLists` `internal/masterdata/store.go -> ListOptionLists`
- Output `{option_lists:OptionList[]}`. IF source project empty OR accessible THEN preserve list. ELSE expose ONLY official lists with at least one accessible grant, reducing projects to accessible UUIDs. A grant permits use without conferring source editing. `internal/platform/http/masterdata_handler.go -> HandleListOptionLists` `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList` `web/src/lib/option-catalog.ts -> canUseOptionList`
- `OptionList={id:string,workspace_id:string,project_id:string,name:string,options:string[],created_at:timestamp,updated_at:timestamp,publication:Publication}`. `Publication={official?:boolean,aliases?:string[],projects?:string[],parents?:map<string,string>}`. Create/update/publication return OptionList. `internal/masterdata/model.go -> OptionList` `internal/masterdata/model.go -> OptionListPublication` `internal/platform/http/masterdata_handler.go -> HandleCreateOptionList` `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList` `internal/platform/http/masterdata_handler.go -> HandlePublishOptionList`

### Changes and publication

- All writes require master AND enabled feature when configured (load failure -> 503 UNAVAILABLE). Additionally edit requires PermEdit, delete PermDeleteOwn, publication PermSettings. Publication route requires BOTH settings AND master. Require access to source project, except legacy empty project on deletion. On create default absent project to first assignment then require valid accessible UUID. `internal/platform/http/masterdata_handler.go -> allowMasterMutation` `internal/platform/http/server.go -> RequirePermission` `internal/platform/http/masterdata_handler.go -> HandleCreateOptionList` `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList` `internal/platform/http/masterdata_handler.go -> HandleDeleteOptionList` `internal/platform/http/masterdata_handler.go -> HandlePublishOptionList`
- Create OR edit -> require a nonblank name and at least one nonblank option, trim both, remove blank entries, retain order. Editor submits unique nonempty trimmed lines. Edit requires nonzero expected_updated_at (400 INVALID_VERSION). SQL compare actual timestamp to expected -> IF stale THEN 409 VERSION_CONFLICT. Successful edits and publications advance `updated_at=max(clock_timestamp(),prior+1 microsecond)`. `internal/masterdata/service.go -> CreateOptionList` `internal/masterdata/service.go -> UpdateOptionList` `web/src/views/master-data/option-lists.tsx -> OptionLists` `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList` `internal/masterdata/store.go -> UpdateOptionList` `internal/masterdata/option_publication.go -> PublishOptionList`
- Compare lower(trim(name)) with official names AND aliases in source project OR officially shared there. When editing an official list compare across workspace except itself. Conflict -> 409 OFFICIAL_LIST_EXISTS on create, 409 OFFICIAL_OPTION_LIST_EXISTS on edit. `internal/masterdata/store.go -> CreateOptionList` `internal/masterdata/store.go -> UpdateOptionList` `internal/platform/http/masterdata_handler.go -> HandleCreateOptionList` `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList`
- Publication PUT accepts flat `{expected_updated_at:timestamp,official?:boolean,aliases?:string[],projects?:string[],parents?:map<string,string>}` <=16384 bytes. Reject malformed -> 400 INVALID_BODY. Require SQL store, nonzero expected timestamp, <=20 aliases and <=100 projects BEFORE resetting nonofficial metadata to empty. Invalid publication -> 422 INVALID_PUBLICATION. `internal/platform/http/masterdata_handler.go -> HandlePublishOptionList` `internal/masterdata/option_publication.go -> PublishOptionList`
- IF official THEN aliases trimmed, nonblank, <=150 bytes, unique ignoring case. Grants unique UUIDs of active workspace projects. Parent map count <= option count, each key an exact option label, trimmed parent nonblank and <=255 bytes. `internal/masterdata/option_publication.go -> PublishOptionList`
- Lock workspace in transaction -> read list -> compare timestamp -> reject name/alias overlap with another official workspace list OR stale timestamp (409 PUBLICATION_CONFLICT) -> save publication and commit. IF linked by member profile THEN disallow unpublishing AND deletion (409 MEMBER_PROFILE_OPTION_LIST_IN_USE). `internal/masterdata/option_publication.go -> lockOptionListWorkspace` `internal/masterdata/option_publication.go -> PublishOptionList` `internal/masterdata/store.go -> DeleteOptionList` `internal/platform/http/masterdata_handler.go -> HandlePublishOptionList` `internal/platform/http/masterdata_handler.go -> HandleDeleteOptionList`

### Screen and downstream choices

- [REDESIGN_CANDIDATE] Read-only samples show options. Editable catalog -> filter project, search name/aliases by trimmed case-folded substring, sort updatedAt descending by default or name/count, details/grid. Saved lists with settings permission expose official toggle, newline aliases, project grants and one tab-separated option/parent pair per populated line. Invalid pair -> inline status before request. `web/src/views/master-data/option-lists.tsx -> OptionLists` `web/src/views/master-data/option-sharing.tsx -> OptionSharing` `web/src/lib/option-catalog.ts -> matchesOptionList`
- [INTENTIONAL_RULE] Applying a source replaces choices in source order and records optionListId. Reuse prior option attributes and ID by exact label. New ID `field.id + '-source-' + oneBasedIndex` -> append '-new' until free. Official -> use source detailed parent by label. Otherwise preserve prior parent. `web/src/lib/option-catalog.ts -> applyOptionList`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/option-lists` | session AND (master OR create OR edit) AND master feature | `?project_id:string` | `200 {option_lists:OptionList[]}` | `internal/platform/http/server.go -> GET /api/v1/option-lists` `internal/platform/http/masterdata_handler.go -> HandleListOptionLists` |
| [REDESIGN_CANDIDATE] `POST /api/v1/option-lists` | session AND master AND master feature | `{project_id?:UUID,name:string,options:string[]}` | `201 OptionList` | `internal/platform/http/server.go -> POST /api/v1/option-lists` `internal/platform/http/masterdata_handler.go -> HandleCreateOptionList` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/option-lists/{id}` | session AND master AND master feature AND PermEdit | {expected_updated_at:timestamp, name:string, options:string[]} | `200 OptionList` | `internal/platform/http/server.go -> PUT /api/v1/option-lists/{id}` `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/option-lists/{id}/publication` | session AND master AND master feature AND PermSettings | `{expected_updated_at:timestamp,official?:boolean,aliases?:string[],projects?:UUID[],parents?:map<string,string>}` | `200 OptionList` | `internal/platform/http/server.go -> PUT /api/v1/option-lists/{id}/publication` `internal/platform/http/masterdata_handler.go -> HandlePublishOptionList` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/option-lists/{id}` | session AND master AND master feature AND PermDeleteOwn | — | 204 | `internal/platform/http/server.go -> DELETE /api/v1/option-lists/{id}` `internal/platform/http/masterdata_handler.go -> HandleDeleteOptionList` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListOptionLists | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Page authoring permission is required<br>403 `FORBIDDEN` — Master data is unavailable<br>403 `FORBIDDEN` — Invalid or unassigned project<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/masterdata_handler.go -> HandleListOptionLists` |
| HandleCreateOptionList | 401 `UNAUTHORIZED` — Authentication required<br>503 `UNAVAILABLE` — Workspace features could not be loaded<br>403 `FORBIDDEN` — Master data is disabled for this workspace<br>400 `INVALID_BODY` — Failed to parse JSON body<br>403 `FORBIDDEN` — Invalid or unassigned project<br>409 `OFFICIAL_LIST_EXISTS` — official list exists<br>400 `VALIDATION_FAILED` — validation failed | `internal/platform/http/masterdata_handler.go -> HandleCreateOptionList` |
| HandleUpdateOptionList | 401 `UNAUTHORIZED` — Authentication required<br>404 `NOT_FOUND` — Option list not found<br>403 `FORBIDDEN` — Not assigned to this project<br>400 `INVALID_BODY` — Failed to parse JSON body<br>400 `INVALID_VERSION` — Reload the option list before editing.<br>409 `OFFICIAL_OPTION_LIST_EXISTS` — official option list exists<br>409 `VERSION_CONFLICT` — This option list changed elsewhere. Reload it before saving.<br>400 `VALIDATION_FAILED` — validation failed | `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList` |
| HandlePublishOptionList | 403 `FORBIDDEN` — Workspace settings permission is required<br>400 `INVALID_BODY` — Send valid publication settings<br>404 `NOT_FOUND` — Option list not found<br>403 `FORBIDDEN` — Source project is unavailable<br>409 `PUBLICATION_CONFLICT` — publication conflict<br>409 `MEMBER_PROFILE_OPTION_LIST_IN_USE` — member profile option list in use<br>422 `INVALID_PUBLICATION` — invalid publication<br>503 `PUBLICATION_FAILED` — The option list could not be published | `internal/platform/http/masterdata_handler.go -> HandlePublishOptionList` |
| HandleDeleteOptionList | 401 `UNAUTHORIZED` — Authentication required<br>404 `NOT_FOUND` — Option list not found<br>403 `FORBIDDEN` — Not assigned to this project<br>409 `MEMBER_PROFILE_OPTION_LIST_IN_USE` — member profile option list in use<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/masterdata_handler.go -> HandleDeleteOptionList` |

## Owner decisions

- [LEGACY_QUIRK] Catalog search screen filters by source project even though use supports official grants. `web/src/views/master-data/option-lists.tsx -> OptionLists` `web/src/lib/option-catalog.ts -> canUseOptionList`
- [LEGACY_QUIRK] Editing options changes labels without remapping publication.parents. Republishing validates every parent key against current labels. `internal/masterdata/store.go -> UpdateOptionList` `internal/masterdata/option_publication.go -> PublishOptionList`

## Acceptance scenarios

- [LOCK] [MASTER-DATA-OPTIONS-001](../fixtures/master-data-options.json) · Normalize server option rows · `internal/masterdata/service.go -> CreateOptionList`
  - Given `{"master":true}`
  - When `{"name":"Groups","options":[" A ","","B"]}`
  - Then `created` · result `{"name":"Groups","options":["A","B"]}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-002](../fixtures/master-data-options.json) · Missing optimistic edit timestamp · `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList`
  - Given `{"authorized":true,"found":true}`
  - When `{"name":"Groups","options":["A"]}`
  - Then `400` · result `{"code":"INVALID_VERSION"}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-003](../fixtures/master-data-options.json) · Alias count over limit · `internal/masterdata/option_publication.go -> PublishOptionList`
  - Given `{"sql":true,"expectedNonzero":true}`
  - When `{"official":true,"aliasCount":21}`
  - Then `ErrInvalidOptionPublication` · result `{"saved":false}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-004](../fixtures/master-data-options.json) · Official name conflict · `internal/platform/http/masterdata_handler.go -> HandlePublishOptionList`
  - Given `{"authorized":true,"otherOfficialName":"Region","sourceName":"Zone","updated_at":"2026-01-01T00:00:02Z"}`
  - When `{"expected_updated_at":"2026-01-01T00:00:02Z","official":true,"aliases":["region"]}`
  - Then `409` · result `{"code":"PUBLICATION_CONFLICT"}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-005](../fixtures/master-data-options.json) · Profile linkage protects source · `internal/platform/http/masterdata_handler.go -> HandleDeleteOptionList`
  - Given `{"authorized":true,"profileLinks":1}`
  - When `{"operation":"DELETE"}`
  - Then `409` · result `{"code":"MEMBER_PROFILE_OPTION_LIST_IN_USE"}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-006](../fixtures/master-data-options.json) · Feature unavailable · `internal/platform/http/masterdata_handler.go -> HandleListOptionLists`
  - Given `{"session":true,"PermEdit":true,"masterEnabled":false}`
  - When `{"project_id":"all"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-007](../fixtures/master-data-options.json) · Project grant permits use · `web/src/lib/option-catalog.ts -> canUseOptionList`
  - Given `{"projectId":"A","publication":{"official":true,"projects":["B"]}}`
  - When `{"projectId":"B"}`
  - Then `allow` · result `{"allowed":true}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-008](../fixtures/master-data-options.json) · Stale editor loses · `internal/platform/http/masterdata_handler.go -> HandleUpdateOptionList`
  - Given `{"authorized":true,"updated_at":"2026-01-01T00:00:02Z"}`
  - When `{"name":"Groups","options":["B"],"expected_updated_at":"2026-01-01T00:00:01Z"}`
  - Then `409` · result `{"code":"VERSION_CONFLICT"}` · effects `[]`
- [LOCK] [MASTER-DATA-OPTIONS-009](../fixtures/master-data-options.json) · Missing authenticated principal at GET /api/v1/option-lists · `internal/platform/http/masterdata_handler.go -> HandleListOptionLists`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/option-lists"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1630-1722, 1885-1906, 4386-4410, 4651-4666 | API schema · `/api/v1/option-lists`, `/api/v1/option-lists/{id}`, `/api/v1/option-lists/{id}/publication` |
| `internal/masterdata/masterdata_test.go` | Primary 299-347 | Go checks · `TestOptionList_Lifecycle` |
| `internal/masterdata/option_publication.go` | Primary 1-135 | Domain rules · `lockOptionListWorkspace`, `Service.PublishOptionList`, `ErrOfficialOptionListExists` |
| `internal/masterdata/service.go` | Primary 141-197 | Domain rules · `Service.CreateOptionList`, `Service.GetOptionList`, `Service.ListOptionLists` |
| `internal/masterdata/store.go` | Primary 300-387, 726-875 | Persistence · `MemoryStore.CreateOptionList`, `MemoryStore.GetOptionList`, `MemoryStore.ListOptionLists` |
| `internal/platform/http/masterdata_handler.go` | Primary 568-831 | HTTP handling · `MasterDataHandler.HandleListOptionLists`, `MasterDataHandler.HandleCreateOptionList`, `MasterDataHandler.HandlePublishOptionList` |
| `internal/platform/http/masterdata_handler_test.go` | Primary 362-427 | Go checks · `TestTemplateOptionListProjectScopeAndFeatureGate` |
| `internal/platform/http/server.go` | Primary 323-329 | HTTP handling · `GET /api/v1/option-lists`, `POST /api/v1/option-lists`, `PUT /api/v1/option-lists/{id}` |
| `migrations/000001_initial_schema.up.sql` | Primary 714-728 | Schema change · `option_lists` |
| `web/src/lib/option-catalog.ts` | Primary 1-23 | Client rules · `canUseOptionList`, `matchesOptionList`, `applyOptionList` |
| `web/src/views/master-data/option-lists.tsx` | Primary 1-307 | Screen · `OptionSortField`, `OptionLists`, `projects` |
| `web/src/views/master-data/option-sharing.tsx` | Primary 1-45 | User actions · `OptionSharing`, `mapping`, `saved` |
| `web/tests/cascading-dropdown.test.ts` | Primary 1-105 | Client checks · `CASCADING-01: academicOptionLists contains detailed prodi with parentValue mappings`, `CASCADING-02: filterCascadingOptions filters options according to parentAnswer`, `CASCADING-03: matchesParentValue handles case-insensitivity and substring tokens` |
| `internal/masterdata/model.go` | Context (master-data-datasets) 1-83 | Domain rules · `DataRow`, `Dataset`, `DatasetVersion` |
| `web/src/lib/go-api.ts` | Context (master-data-lookups) 99-108, 253-273, 1461-1467, 1477-1484, 1841-1851, 1881-1886 | Client API · `BackendOptionList`, `publishGoOptionList`, `loadGoProjectOptionLists` |
| `web/src/lib/store.ts` | Context (master-data-lookups) 462-476, 653-678 | Client rules · `existing`, `state`, `projectId` |
| `web/src/lib/types.ts` | Context (master-data-lookups) 289-297 | Data types · `OptionListItem` |
| `web/src/views/master-data.tsx` | Context (master-data-datasets) 1-488 | Screen · `DatasetSortField`, `MasterDataView` · header through L30 only |
| `web/tests/backend/master-regressions.spec.ts` | Context (master-data-lookups) 39-58, 78-107, 123-157 | Browser scenarios · `option list edit persists and survives reload`, `cascading dropdown metadata round-trips through draft and public snapshot`, `publish rejects an unavailable lookup version and accepts its valid pinned version` |

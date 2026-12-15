# HR service installation and repeat upgrades

Documents & HR services · stage 8 · 9 files · 2708 LOC (925 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [hr-service-catalog](hr-service-catalog.md), [document-templates](document-templates.md), [microsite-publication](microsite-publication.md)

## Behavior and critical flows [LOCK]


### Operator flow

- Projects -> install HR services. Ignore repeat click while installing. IF operator has settings AND active project is not all THEN submit that project ID ELSE send {}. Client timeout 60000 ms. On success hydrate state from backend -> show created and retained counts for 8 s -> navigate to /pages for draft review. Failure shows the exception OR installation error. Always clear busy state. `web/src/views/projects.tsx -> installHRServices` `web/src/lib/go-api.ts -> installGoHRServices`
- Server requires session AND PermSettings. Workspace and actor IDs come exclusively from auth. Decode JSON <=2048 bytes {project_id?:string}. Empty OR omitted -> no explicit project. Otherwise require nonzero UUID AND active project in current workspace. Malformed body -> 400 INVALID_BODY, parse/zero UUID OR ErrProject -> 400 INVALID_PROJECT. ErrForbidden for unavailable installer -> 403 FORBIDDEN. Other failures log hr_services_install_failed with workspace and request ID -> 422 HR_SERVICES_INSTALL_FAILED, prompt reference data review. `internal/platform/http/hr_services_handler.go -> register` `internal/platform/http/hr_services_handler.go -> install` `internal/hrservices/seed.go -> ErrProject` `internal/hrservices/seed.go -> ErrForbidden`
- Return 201 HRServicesInstallResult {project_id:string,project_created:boolean,pages_created:number,pages_skipped:number,microsite_id?:string,microsite_created:boolean,templates_created:number,templates_skipped:number,datasets_created:number,datasets_reused:number,option_lists_created:number,option_lists_reused:number,profile_policy_created:boolean,service_count:number,installation_completed:boolean}. Service checks additionally track StagesCreated and TrackingUpgraded as counts. `internal/platform/http/hr_services_handler.go -> install` `web/src/lib/go-api.ts -> HRServicesInstallResult` `internal/hrservices/seed_integration_test.go -> TestInstallCreatesCatalogAndIsIdempotent`

### Install and upgrade invariants

- Default startup for one eligible workspace -> EnsureDefaults count 1 -> 25 live sdm- pages. Repeating still counts 1 workspace and leaves 25 pages. sdm-keterangan-tendik title is Surat Keterangan Pegawai (Tendik). `internal/hrservices/seed_integration_test.go -> TestEnsureDefaultsInstallsOnceForWorkspace`
- Fresh install with no explicit project -> create project, microsite, 25 pages, 17 document templates, 3 datasets, 16 option lists, profile policy and 75 stages. No tracking upgrades. Directory draft has 25 blocks and 25 distinct catalogNumber values. All 25 page drafts have approval AND showTrackingStages. First two workflow labels for sdm-keterangan-tendik are Diajukan then Diproses. `internal/hrservices/seed_integration_test.go -> TestInstallCreatesCatalogAndIsIdempotent`
- Repeat unchanged install -> skip 25 pages and 17 templates, zero new pages/templates/stages, zero tracking upgrades. Do NOT replace profile policy, duplicate project, microsite or numbered directory blocks. `internal/hrservices/seed_integration_test.go -> TestInstallCreatesCatalogAndIsIdempotent`
- [INTENTIONAL_RULE] Upgrade case -> collection draft with approval/showTrackingStages/workflowStatuses missing, stage_tag_revision=1 and no tags gains approval and three stages. In same run, preserve explicit approval=false on administrator-edited draft. IF stages are subsequently removed on upgraded page THEN repeat installs must NOT recreate them. `internal/hrservices/seed_integration_test.go -> TestInstallUpgradesLegacyCollectionPageWithoutOverwritingAdminEdits`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/hr-services/install` | session + PermSettings | {project_id?:string} | 201 HRServicesInstallResult | `internal/platform/http/hr_services_handler.go -> POST /api/v1/workspace/hr-services/install` `internal/platform/http/hr_services_handler.go -> install` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| install | 400 `INVALID_BODY` — Send a valid project selection.<br>400 `INVALID_PROJECT` — Choose an active project in this workspace.<br>403 `FORBIDDEN` — The HR Services installer is not available for this workspace.<br>422 `HR_SERVICES_INSTALL_FAILED` — The HR Services project could not be installed. Review the configured reference data and try again. | `internal/platform/http/hr_services_handler.go -> install` |

## Acceptance scenarios

- [LOCK] [HR-SERVICE-INSTALL-001](../fixtures/hr-service-install.json) · Fresh workspace install · `internal/hrservices/seed_integration_test.go -> TestInstallCreatesCatalogAndIsIdempotent`
  - Given `{"eligible":true,"session":true,"settings":true}`
  - When `{}`
  - Then `201` · result `{"pages_created":25,"templates_created":17,"project_created":true,"microsite_created":true,"datasets_created":3,"option_lists_created":16}` · effects `[]`
- [LOCK] [HR-SERVICE-INSTALL-002](../fixtures/hr-service-install.json) · Repeat without duplication · `internal/hrservices/seed_integration_test.go -> TestInstallCreatesCatalogAndIsIdempotent`
  - Given `{"installed":true,"eligible":true,"settings":true}`
  - When `{}`
  - Then `201` · result `{"pages_created":0,"templates_created":0,"pages_skipped":25,"templates_skipped":17,"profile_policy_created":false}` · effects `[]`
- [LOCK] [HR-SERVICE-INSTALL-003](../fixtures/hr-service-install.json) · Keep administrator approval setting · `internal/hrservices/seed_integration_test.go -> TestInstallUpgradesLegacyCollectionPageWithoutOverwritingAdminEdits`
  - Given `{"installed":true,"edited":true,"approval":false}`
  - When `{"action":"install"}`
  - Then `preserve` · result `{"approval":false}` · effects `[]`
- [LOCK] [HR-SERVICE-INSTALL-004](../fixtures/hr-service-install.json) · Nil UUID is not the default selection · `internal/platform/http/hr_services_handler.go -> install`
  - Given `{"session":true,"settings":true}`
  - When `{"project_id":"00000000-0000-0000-0000-000000000000"}`
  - Then `400` · result `{"code":"INVALID_PROJECT"}` · effects `[]`
- [LOCK] [HR-SERVICE-INSTALL-005](../fixtures/hr-service-install.json) · Oversize undecodable selection · `internal/platform/http/hr_services_handler.go -> install`
  - Given `{"session":true,"settings":true}`
  - When `{"bodyBytes":2049,"truncatedJSON":true}`
  - Then `400` · result `{"code":"INVALID_BODY"}` · effects `[]`
- [LOCK] [HR-SERVICE-INSTALL-006](../fixtures/hr-service-install.json) · Workspace denies installer · `internal/platform/http/hr_services_handler.go -> install`
  - Given `{"session":true,"settings":true,"serviceError":"ErrForbidden"}`
  - When `{}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [HR-SERVICE-INSTALL-007](../fixtures/hr-service-install.json) · Bad reference data · `internal/platform/http/hr_services_handler.go -> install`
  - Given `{"session":true,"settings":true,"serviceError":"other"}`
  - When `{}`
  - Then `422` · result `{"code":"HR_SERVICES_INSTALL_FAILED"}` · effects `[]`

## Quirks, Redesign Candidates & Ambiguities

- Exact installer eligibility checks, transaction boundaries, per-object reuse criteria and additional serialized stage counters are not specified by the seed header or client contract. `internal/hrservices/seed.go -> Service` `internal/platform/http/hr_services_handler.go -> install` `web/src/lib/go-api.ts -> HRServicesInstallResult`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/hrservices/seed.go` | Primary 1-615 | Initial data · `Service` · header through L30 only |
| `internal/hrservices/seed_integration_test.go` | Primary 1-188 | Go checks · `TestEnsureDefaultsInstallsOnceForWorkspace`, `TestInstallCreatesCatalogAndIsIdempotent`, `TestInstallUpgradesLegacyCollectionPageWithoutOverwritingAdminEdits` |
| `internal/platform/http/hr_services_handler.go` | Primary 1-59 | HTTP handling · `POST /api/v1/workspace/hr-services/install` |
| `web/src/lib/go-api.ts` | Primary 1745-1768 | Client API · `HRServicesInstallResult`, `installGoHRServices` |
| `web/src/views/projects.tsx` | Primary 26-39 | User actions · `installHRServices` |
| `web/tests/backend/pages-university-hr-30.spec.ts` | Primary 1-25 | Browser scenarios · `topics`, `variants`, `typeLabels` |
| `internal/hrservices/catalog.go` | Context (hr-service-catalog) 1-1147 | Domain rules · catalog · header through L30 only |
| `internal/hrservices/letters.go` | Context (hr-service-catalog) 1-260 | Domain rules · `letterField`, `identityBlock`, `letterSignature` |
| `internal/hrservices/localization.go` | Context (hr-service-catalog) 1-376 | Domain rules · `translateUserText`, `localizeField`, `appendUnique` |

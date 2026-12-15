# Template kits and connected suite selection

Pages & templates · stage 3 · 15 files · 2951 LOC (2143 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-fields-templates](page-fields-templates.md)

## Behavior and critical flows [LOCK]

- Creator -> search suite cards, inspect highlights and counts, clear search on no results. Install & Publish Suite calls onInstall(id) ONLY IF canStart AND NOT creating. Card counts = 1 portal, pageTemplateIds.length forms, masterDatasetIds.length datasets. `web/src/components/create-asset.tsx -> SolutionBundlesGrid`
- Catalog contract `SolutionBundle{id:string,title:string,shortTitle:string,description:string,category:Academic|Events|Career|Quality,color:string,icon:string,badge?:string,masterDatasetIds:string[],pageTemplateIds:string[],micrositeTemplateId:string,highlights:string[]}`. Four IDs = bundle-academic-suite, bundle-conference-suite, bundle-career-alumni-suite, bundle-quality-assurance-suite. Each requires >=2 forms, >=2 datasets, 1 portal template and >=3 highlights in catalog tests. `web/src/lib/solution-bundles.ts -> SolutionBundle` `web/tests/solution-bundles.test.ts -> solutionBundles`
- [INTENTIONAL_RULE] UI regression counts = 7 core + 6 extended + 3 source = 16 pages. 5 core + 4 extended + 3 layout = 12 microsites. Total 28. Embedded source catalog requires valid JSON or initialization fails. Source data shape `{templates:Template[],masters:{id:string,title:string,keyColumn:string,columns:string[],rows:DataRow[]}[]}`. `web/tests/solution-bundles.test.ts -> allTemplates` `internal/asset/source_templates.go -> sourceFormTemplates` `internal/asset/source_templates_test.go -> TestSourceFormCatalogInstantiationAndScopedSelectionDatasets`

### Installation and retry

- Creator in selected project -> persist datasets before creating pages -> clone fields, replace blueprint keys with saved IDs and pinned versions -> validate scope and availability -> create and publish pages before portal. NEVER mutate templates. Cross-project selection dataset OR unavailable version fails validation. Published references count as dataset use. `web/tests/solution-bundles.test.ts -> installSolutionBundle` `internal/asset/source_templates_test.go -> TestSourceFormCatalogInstantiationAndScopedSelectionDatasets`
- Portal links use `#/p/{slug}`, one per form. Success requires all forms AND portal Published with reachable public pages, asset count = page count + 1. Client installer records `Installed Solution Bundle`. `web/tests/solution-bundles.test.ts -> installSolutionBundle` `web/tests/backend/durable-suite.spec.ts -> solutionBundles`
- Simultaneous local calls share installation. On failed creation OR publication retain confirmed resources and retry remaining work. Lost server response -> reload -> inspect suite progress before retry. Another browser session can read progress. Completed operation omits manifest. `web/tests/solution-bundles.test.ts -> installSolutionBundle` `web/tests/backend/durable-suite.spec.ts -> solutionBundles`
- [INTENTIONAL_RULE] Separate default FEB UI seeding invariant under integration fixture -> seed 140 sample submissions once, retain existing user sample workspace. Deleting samples then seeding again MUST NOT recreate them. `internal/workspace/febui_seeder_integration_test.go -> TestSeedDefaultFEBUIWorkspaceIsOneShotAndKeepsUserData`

## Acceptance scenarios

- [LOCK] [PAGE-TEMPLATE-KITS-001](../fixtures/page-template-kits.json) · Creator lacks start access · `web/src/components/create-asset.tsx -> SolutionBundlesGrid`
  - Given `{"creating":false}`
  - When `{"canStart":false}`
  - Then `disabled` · result `{"install":false}` · effects `[]`
- [LOCK] [PAGE-TEMPLATE-KITS-002](../fixtures/page-template-kits.json) · Block second start · `web/src/components/create-asset.tsx -> SolutionBundlesGrid`
  - Given `{"creating":true}`
  - When `{"canStart":true}`
  - Then `disabled` · result `{"install":false}` · effects `[]`
- [LOCK] [PAGE-TEMPLATE-KITS-003](../fixtures/page-template-kits.json) · Catalog minima · `web/tests/solution-bundles.test.ts -> solutionBundles`
  - Given `{}`
  - When `{"pages":2,"datasets":2,"highlights":3,"portal":true}`
  - Then `meets_minima` · result `{"valid":true}` · effects `[]`
- [LOCK] [PAGE-TEMPLATE-KITS-004](../fixtures/page-template-kits.json) · Academic suite · `web/tests/solution-bundles.test.ts -> installSolutionBundle`
  - Given `{"suite":"bundle-academic-suite"}`
  - When `{"action":"install"}`
  - Then `success` · result `{"pages":3,"microsites":1,"assets":4}` · effects `[]`
- [LOCK] [PAGE-TEMPLATE-KITS-005](../fixtures/page-template-kits.json) · Reject foreign selection · `internal/asset/source_templates_test.go -> TestSourceFormCatalogInstantiationAndScopedSelectionDatasets`
  - Given `{"project":"P"}`
  - When `{"targetProject":"Q"}`
  - Then `deny` · result `{"valid":false}` · effects `[]`
- [LOCK] [PAGE-TEMPLATE-KITS-006](../fixtures/page-template-kits.json) · Missing historical dataset · `internal/asset/source_templates_test.go -> TestSourceFormCatalogInstantiationAndScopedSelectionDatasets`
  - Given `{"availableVersions":[1]}`
  - When `{"masterVersion":999}`
  - Then `reject` · result `{"valid":false}` · effects `[]`
- [LOCK] [PAGE-TEMPLATE-KITS-007](../fixtures/page-template-kits.json) · Deletion survives rerun · `internal/workspace/febui_seeder_integration_test.go -> TestSeedDefaultFEBUIWorkspaceIsOneShotAndKeepsUserData`
  - Given `{"seeded":true,"sampleCount":0}`
  - When `{"action":"seed"}`
  - Then `success` · result `{"sampleCount":0}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/asset/source_templates.go` | Primary 1-19 | Domain rules · `sourceFormCatalogJSON`, `sourceFormTemplates` |
| `internal/asset/source_templates_test.go` | Primary 1-82 | Go checks · `TestSourceFormCatalogInstantiationAndScopedSelectionDatasets` |
| `internal/workspace/febui_seeder.go` | Primary 1-604 | Initial data · `SeedDefaultFEBUIWorkspace` · header through L30 only |
| `internal/workspace/febui_seeder_integration_test.go` | Primary 1-48 | Go checks · `TestSeedDefaultFEBUIWorkspaceIsOneShotAndKeepsUserData` |
| `web/src/components/create-asset.tsx` | Primary 576-684 | User actions · `SolutionBundlesGrid` |
| `web/src/lib/solution-bundles.ts` | Primary 1-824 | Client rules · `SolutionBundle`, `extendedPageTemplates`, `extendedMicroTemplates` |
| `web/tests/backend/acceptance-suite.spec.ts` | Primary 1-29 | Browser scenarios · `suite recovers committed ${stage} with lost response and reload`, `install` |
| `web/tests/backend/durable-suite.spec.ts` | Primary 1-76 | Browser scenarios · `lost start response is recovered after reload without duplicate resources`, `a separate browser session can discover and open the saved server installation`, `an unfinished legacy browser journal is recovered before retiring the previous installer` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 181-199 | Browser scenarios · `durable suite retry keeps committed resources and waits for final server confirmation` |
| `web/tests/solution-bundles.test.ts` | Primary 1-333 | Client checks · `Solution Bundles & Template Library (U-11)`, `BUNDLE-01: Baseline invariant preservation (7 core pages, 5 core microsites)`, `BUNDLE-02: Extended Page templates validity and field configuration` |
| `internal/asset/catalogs/feb-ui-forms.json` | Context (data-model) 1-30 | Initial data · `templates` · header through L30 only |
| `internal/asset/templates.go` | Context (page-fields-templates) 1-642 | Domain rules · `Template`, `pageTemplates` · header through L30 only |
| `internal/operations/catalog.go` | Context (operations-suite-install) 1-122 | Domain rules · `Suite`, `MasterBlueprint`, `Manifest` |
| `internal/platform/http/server.go` | Context (operations-suite-install) 301-308 | HTTP handling · `POST /api/v1/suite-installations`, `GET /api/v1/operations`, `GET /api/v1/operations/{id}` |
| `web/src/lib/source-form-templates.ts` | Context (page-fields-templates) 1-6 | Client rules · `sourceFormTemplates`, `sourceFormMasters` |

# HR service directory, grants and letter catalog

Documents & HR services · stage 8 · 7 files · 2668 LOC (1969 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-template-kits](page-template-kits.md)

## Behavior and critical flows [LOCK]


### Catalog and access

- Settings operator installs into their workspace. End users search the Layanan SDM directory (slug layanan-sdm) by localized service title and aliases, then use a signed-in service page. Catalog is internal data. Installer requires session AND settings. No separate catalog mutation API in this scope. `internal/hrservices/catalog.go -> ProjectName` `internal/hrservices/catalog.go -> MicrositeSlug` `internal/hrservices/catalog_test.go -> TestServiceSearchAliasesCoverWorkbookTerms` `internal/platform/http/hr_services_handler.go -> register`
- Require 25 services with unique slugs and unique two-character numbers. Section totals = Administration and Functional Careers 6 + Recruitment, Development and Placement 7 + Remuneration 11 + General 1. Match four microsite sections. Page settings require CollectResponses, Receipt AND RequireUISignIn. [INTENTIONAL_RULE] Ticket enabled except sdm-pengajuan-jabfung-dosen. ONLY 05 AND 06 carry department_admin grant and localized Department admins only badge. Others have empty RequiredGrant. `internal/hrservices/catalog_test.go -> TestServiceCatalogHasFourSectionsAndTwentyFiveUniqueNumbers` `internal/hrservices/catalog_test.go -> TestStarterReferenceDataAndTemplatesAreComplete` `internal/hrservices/catalog.go -> SectionRecruitment`
- Search checks compare aliases case-insensitively. Preserve 04 Visa / Surat Pengantar Permohonan Visa, 05 Turnitin / Surat Tugas, 06 Jabfung / Jabatan Akademik, 07 Surat Tugas / Permintaan Surat Tugas, 08 Izin Luar Negeri / LN, 14 KP4 / Tunjangan Anak, 15 KP4 / Tunjangan Suami/Istri. `internal/hrservices/catalog_test.go -> TestServiceSearchAliasesCoverWorkbookTerms` `internal/hrservices/catalog_test.go -> containsAlias`

### Catalog contracts and integrity

- Observed PageSpec projection {Number:string,Slug:string,Section:string,Title:string,Summary:string,Badge:string,Aliases:string[],Settings:{CollectResponses:boolean,Receipt:boolean,Ticket:boolean,RequireUISignIn:boolean,RequiredGrant:string},Fields:{OptionKey:string,Field:{ID:string,Type:string,Label:string,Description:string,Placeholder:string,Required:boolean,Options:{Label:string}[],Condition?:{Value:string}}}[],Templates:TemplateSpec[]}. TemplateSpec projection {Name:string,DateLocale:string,IsActive:boolean,IsDefault:boolean,Purpose:string,RequiredFields:string[],Letterhead:{Line1:string},Blocks:{ID:string,Type:string,Condition?:{FieldID:string},Columns?:string[],Cells?:string[][],UseVerifiedRows?:boolean,StartNewPage?:boolean}[],MatchRule?:{FieldID:string,Value:string}}. `internal/hrservices/catalog_test.go -> TestServiceCatalogHasFourSectionsAndTwentyFiveUniqueNumbers` `internal/hrservices/catalog_test.go -> TestPageFieldsAndTemplatesUseResolvableReferences` `internal/hrservices/localization.go -> localizePage` `internal/hrservices/localization.go -> localizeField` `internal/hrservices/letters.go -> configureLetters` `internal/hrservices/letters.go -> assignment`
- Validate per page -> unique field IDs, each nonempty OptionKey resolves, dropdown requires key, choice needs options, required file needs label. Each template needs blocks, inherited workspace head with no hardcoded line1, all `{{field:id}}` references, block condition field IDs and match IDs present. Failure is catalog test failure. `internal/hrservices/catalog_test.go -> TestPageFieldsAndTemplatesUseResolvableReferences`
- Starter data -> at least 3 datasets for organization, status, academic rank. Require nonempty KeyColumn, nonempty Rows AND each row width equals Columns count. Option list projection {Key:string,Name:string,Options:string[],Aliases:string[]}. At least 16 Studio templates from 19 reference files. `internal/hrservices/catalog_test.go -> TestStarterReferenceDataAndTemplatesAreComplete` `internal/hrservices/catalog_test.go -> TestPageFieldsAndTemplatesUseResolvableReferences` `internal/hrservices/localization.go -> localizeOptionList`
- Translate exact dictionary entries ELSE preserve input. Apply to page title, summary, badge, field label/description/placeholder, options, conditions, template names and match values. Add localized title/name aliases once. Localize dataset title/description and copied unit_name, services, status_label_id and rank_name cells. Seed letter name matches existing OR translated existing ignoring case. `internal/hrservices/localization.go -> translateUserText` `internal/hrservices/localization.go -> localizePage` `internal/hrservices/localization.go -> localizeField` `internal/hrservices/localization.go -> localizeDataset` `internal/hrservices/localization.go -> localizeOptionList` `internal/hrservices/localization.go -> appendUnique` `internal/hrservices/letters.go -> seededLetterName`

### Letter rules

- Initialize blank head and Indonesian date locale. Inactive -> supporting and nondefault. IF no templates THEN stop. Route by service number. 06 academic rank, 08 second template reference, 10/16 supporting statement, 12 internship placement approval with school, request letter, unit and period. `internal/hrservices/letters.go -> configureLetters` `internal/hrservices/letters.go -> jabfung` `internal/hrservices/letters.go -> supportingStatement`
- Certificate requirements -> 01 employee_name, work_unit, employee_id, birth_place, birth_date, tendik_status. 02 employee_name, employee_id, nidn, rank_grade, current_academic_rank, lecturer_status, lecturer_start_date. 03 employee_name, work_unit, internship_start_date, internship_end_date. `internal/hrservices/letters.go -> certificate`
- 04 English visa -> destination_office, country, city, employee_name, visa_applicant_role, passport_number, purpose, travel_start_date, travel_end_date, funding_source. 05 Turnitin -> reviewer_name, reviewer_id, reviewed_author_name, target_academic_rank, department, department_admin_name, department_admin_email. `internal/hrservices/letters.go -> visa` `internal/hrservices/letters.go -> turnitin`
- 07 assignment -> verified participants in order Nama, NIP/NUP, Tugas/Status, Unit kerja. First variant hr-single-participant inserted after block four, second appends new-page annex, third inserts before final two blocks. 14 KP4 child -> name, relationship, birth place/date, age band. 15 spouse -> name, relationship. Both include employee data and dual signature. `internal/hrservices/letters.go -> assignment` `internal/hrservices/letters.go -> kp4`

## Acceptance scenarios

- [LOCK] [HR-SERVICE-CATALOG-001](../fixtures/hr-service-catalog.json) · Check directory totals · `internal/hrservices/catalog_test.go -> TestServiceCatalogHasFourSectionsAndTwentyFiveUniqueNumbers`
  - Given `{"sections":[6,7,11,1]}`
  - When `{"uniqueNumbers":25,"uniqueSlugs":25}`
  - Then `valid` · result `{"services":25}` · effects `[]`
- [LOCK] [HR-SERVICE-CATALOG-002](../fixtures/hr-service-catalog.json) · Department service grant · `internal/hrservices/catalog_test.go -> TestServiceCatalogHasFourSectionsAndTwentyFiveUniqueNumbers`
  - Given `{"signedIn":true}`
  - When `{"number":"05"}`
  - Then `require` · result `{"requiredGrant":"department_admin"}` · effects `[]`
- [LOCK] [HR-SERVICE-CATALOG-003](../fixtures/hr-service-catalog.json) · Ticket exception · `internal/hrservices/catalog_test.go -> TestServiceCatalogHasFourSectionsAndTwentyFiveUniqueNumbers`
  - Given `{"signedIn":true}`
  - When `{"slug":"sdm-pengajuan-jabfung-dosen"}`
  - Then `configure` · result `{"ticket":false,"receipt":true}` · effects `[]`
- [LOCK] [HR-SERVICE-CATALOG-004](../fixtures/hr-service-catalog.json) · Reject unbound dropdown · `internal/hrservices/catalog_test.go -> TestPageFieldsAndTemplatesUseResolvableReferences`
  - Given `{"type":"dropdown"}`
  - When `{"optionKey":""}`
  - Then `invalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [HR-SERVICE-CATALOG-005](../fixtures/hr-service-catalog.json) · Reject incomplete dataset row · `internal/hrservices/catalog_test.go -> TestStarterReferenceDataAndTemplatesAreComplete`
  - Given `{"columns":3}`
  - When `{"rowWidth":2}`
  - Then `invalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [HR-SERVICE-CATALOG-006](../fixtures/hr-service-catalog.json) · Non-issuable second reference · `internal/hrservices/letters.go -> configureLetters`
  - Given `{"templates":2}`
  - When `{"number":"08"}`
  - Then `configure` · result `{"secondPurpose":"reference"}` · effects `[]`
- [LOCK] [HR-SERVICE-CATALOG-007](../fixtures/hr-service-catalog.json) · Annex placement · `internal/hrservices/letters.go -> assignment`
  - Given `{"templateIndex":1}`
  - When `{"number":"07"}`
  - Then `configure` · result `{"startNewPage":true,"columnCount":4}` · effects `[]`

## Quirks, Redesign Candidates & Ambiguities

- The catalog header and checks establish these projections and counts. A complete field-by-field inventory of all 25 service definitions, defaults and aliases is outside the available catalog slice. `internal/hrservices/catalog.go -> ProjectDescription` `internal/hrservices/catalog_test.go -> TestPageFieldsAndTemplatesUseResolvableReferences`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/hrservices/catalog.go` | Primary 1-1147 | Domain rules · catalog · header through L30 only |
| `internal/hrservices/catalog_test.go` | Primary 1-186 | Go checks · `TestServiceCatalogHasFourSectionsAndTwentyFiveUniqueNumbers`, `TestServiceSearchAliasesCoverWorkbookTerms`, `TestPageFieldsAndTemplatesUseResolvableReferences` |
| `internal/hrservices/letters.go` | Primary 1-260 | Domain rules · `letterField`, `identityBlock`, `letterSignature` |
| `internal/hrservices/localization.go` | Primary 1-376 | Domain rules · `translateUserText`, `localizeField`, `appendUnique` |
| `internal/hrservices/seed.go` | Context (hr-service-install) 1-615 | Initial data · `Service` · header through L30 only |
| `internal/platform/http/hr_services_handler.go` | Context (hr-service-install) 1-59 | HTTP handling · `POST /api/v1/workspace/hr-services/install` |
| `web/tests/backend/pages-university-hr-30.spec.ts` | Context (hr-service-install) 1-25 | Browser scenarios · `topics`, `variants`, `typeLabels` |

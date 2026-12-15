# Version-pinned lookups and email verification

Reference data & sync · stage 2 · 24 files · 2208 LOC (1615 primary) · 5 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [master-data-options](master-data-options.md)

## Behavior and critical flows [LOCK]

- Builder -> paste >=2 columns and 1..10000 rows, choose first ID word or key/code match ELSE first column. Reject duplicate or blank keys. Save dataset -> bind saved ID, key and version -> replace dependent fields after lookup with optional autofills. Email and phone names yield sensitive email/phone fields, others short text. IF page save fails THEN retain dataset and offer reconnection. `web/src/components/builder-lookup-tools.tsx -> BuilderLookupTools`
- Publication validation applies to lookup OR (master ID present AND choice, checkboxes or dropdown). Require active workspace dataset in same project, available version >0 and nonempty key_column (fallback lookup_column) equal to snapshot key AND present in snapshot columns. SQL locks dataset and version for shared read in validation transaction. `internal/asset/lookup.go -> usesMasterDataset` `internal/asset/lookup.go -> validateLookupBinding` `internal/asset/lookup.go -> MasterLookupValidator` `internal/asset/lookup.go -> validateSQLLookups`

### Read interfaces

- `LookupResult={found:boolean,key:string,dataset_id:string,version:int,data?:map<string,string>,field_values?:map<fieldId,string>}`. Private result may carry data. Public result NEVER includes raw row. `internal/masterdata/model.go -> LookupResult` `internal/masterdata/service.go -> LookupKey` `internal/platform/http/masterdata_handler.go -> HandlePublicLookup`
- Operator -> session AND master access gate AND project access. GET query `{key?:string,key_column?:string,version?:int}`. Missing, invalid OR nonpositive version -> 1. Blank trimmed key -> found=false, original key. Otherwise trim, default missing column from snapshot and search. SQL uses active scoped version and `lower(trim(key_value))=lower(trim(input)) LIMIT 1`. Miss -> 200 found=false. Lookup error -> 500 LOOKUP_FAILED. `internal/platform/http/masterdata_handler.go -> HandleLookupKey` `internal/platform/http/masterdata_handler_test.go -> TestLookupRequiresMasterPermission` `internal/masterdata/service.go -> LookupKey` `internal/masterdata/store.go -> LookupRow`
- Respondent -> public GET query OR POST JSON <=8192 bytes `{field_id:string,key:string}`. Empty slug, field ID OR trimmed key -> 200 found=false with other fields at zero values. Resolve public page (404 PAGE_NOT_FOUND) and lookup with master ID (400 INVALID_FIELD). Require active dataset in same workspace and project. Use published version, fallback 1. Reject unavailable version, incompatible nonempty key column or failed lookup -> 503 LOOKUP_UNAVAILABLE. `internal/platform/http/masterdata_handler.go -> HandlePublicLookup`
- Require proof IF any linked sensitive field OR linked email with nonempty mapping, UNLESS authenticated in this workspace AND PermSensitive AND project access. Missing/invalid grant -> 403 LOOKUP_AUTH_REQUIRED. Success -> field_values keyed ONLY by matching dependent field IDs with present mapped cells. Miss -> 200 with key, dataset_id, version and found=false. Preview maps these IDs back to target columns, absent values default empty. `internal/platform/http/lookup_otp.go -> lookupExposesSensitive` `internal/platform/http/masterdata_handler.go -> HandlePublicLookup` `web/src/views/form-preview.tsx -> publicLookup`

### Single-use challenge

- Both endpoints require JSON <=8192 bytes, nonempty field_id AND nonblank key <=256 bytes. Require one unambiguous mapped email column present in pinned version, matching key and project, active page and dataset. Verification service needs database, SMTP, limiter and signing material >=32 bytes. Invalid request -> 400 INVALID_REQUEST, unavailable -> 503 LOOKUP_UNAVAILABLE. `internal/platform/http/lookup_otp.go -> lookupEmailConfig` `internal/platform/http/lookup_otp.go -> SetLookupEmailVerification` `internal/platform/http/lookup_otp.go -> allow` `internal/platform/http/lookup_otp.go -> HandleLookupOTPStart` `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify`
- Start requires field_id and key only. Limit 10 per IP/minute AND 5 per bound key/10 minutes, verification 30 per IP/minute. Limit exceeded -> 429 RATE_LIMITED. Bind key digest to page ID, page version, field and lowercase trimmed key. Accept only parsed plain email address from matched row, ELSE use empty destination. `internal/platform/http/lookup_otp.go -> keyDigest` `internal/platform/http/lookup_otp.go -> HandleLookupOTPStart` `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify` `internal/platform/http/lookup_otp.go -> lookupOTPError`
- Generate UUID and random 000000..999999 code valid 10 minutes. Transaction -> prune up to 100 old challenges and 100 terminal lookup emails older than one day -> insert challenge with key and code digests AND enqueue expiring lookup_otp notification -> commit -> 200 `{challenge_id:UUID,message:string}` with generic delivery message. `internal/platform/http/lookup_otp.go -> HandleLookupOTPStart`
- Verify also requires nonzero challenge_id and 6-byte code. Lock challenge by ID, workspace, page, page version and field. `valid=unused AND attempts<5 AND now<expiry AND keyDigestMatches AND codeDigestMatches`. IF valid THEN mark used, ELSE increment attempts. Commit before response. Missing OR invalid -> 403 INVALID_CODE. Concurrent reuse fails. `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify` `internal/platform/http/lookup_otp_integration_test.go -> TestLookupEmailOTPBoundSingleUseAndSubmission`
- Valid -> 200 `{verified:true}` AND signed grant cookie scoped by page/field, bound to page version and normalized key, expires after 600 seconds, path /, HttpOnly, SameSite Strict, configured Secure. Retry public lookup with grant. `internal/platform/http/lookup_otp.go -> grant` `internal/platform/http/lookup_otp.go -> grantValid` `internal/platform/http/lookup_otp.go -> lookupCookieName` `web/src/views/form-preview.tsx -> lookupOTP`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/datasets/{id}/lookup` | session AND master gate AND project access | `?key:string, ?key_column:string, ?version:int` | `200 LookupResult` | `internal/platform/http/server.go -> GET /api/v1/datasets/{id}/lookup` `internal/platform/http/masterdata_handler.go -> HandleLookupKey` |
| [LOCK] `GET /api/v1/public/pages/{slug}/lookup` | public page AND sensitive-field gate | `?field_id:string, ?key:string` | `200 LookupResult` | `internal/platform/http/server.go -> GET /api/v1/public/pages/{slug}/lookup` `internal/platform/http/masterdata_handler.go -> HandlePublicLookup` |
| [LOCK] `POST /api/v1/public/pages/{slug}/lookup` | public page AND sensitive-field gate | {field_id:string, key:string} | `200 LookupResult` | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/lookup` `internal/platform/http/masterdata_handler.go -> HandlePublicLookup` |
| [LOCK] `POST /api/v1/public/pages/{slug}/lookup/otp` | public page AND email mapping | `{field_id:string,key:string}` | `200 {challenge_id:UUID,message:string}` | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/lookup/otp` `internal/platform/http/lookup_otp.go -> HandleLookupOTPStart` |
| [LOCK] `POST /api/v1/public/pages/{slug}/lookup/verify` | public page AND email mapping | `{field_id:string,key:string,challenge_id:UUID,code:string}` | `200 {verified:true}` | `internal/platform/http/server.go -> POST /api/v1/public/pages/{slug}/lookup/verify` `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleLookupKey | 401 `UNAUTHORIZED` — Authentication required<br>404 `NOT_FOUND` — Dataset not found in workspace<br>403 `FORBIDDEN` — Not assigned to this project<br>500 `INTERNAL_ERROR` — An internal error occurred<br>500 `LOOKUP_FAILED` — Failed to perform dataset lookup | `internal/platform/http/masterdata_handler.go -> HandleLookupKey` |
| HandlePublicLookup | 400 `INVALID_REQUEST` — Invalid lookup request<br>404 `PAGE_NOT_FOUND` — Public page not found<br>400 `INVALID_FIELD` — Field is not a configured master lookup field<br>503 `LOOKUP_UNAVAILABLE` — This lookup is temporarily unavailable. Please try again later.<br>403 `LOOKUP_AUTH_REQUIRED` — Verify your email before using this lookup | `internal/platform/http/masterdata_handler.go -> HandlePublicLookup` |
| HandleLookupOTPStart | 400 `INVALID_REQUEST` — Enter a lookup value<br>503 `LOOKUP_UNAVAILABLE` — Email verification is unavailable for this lookup<br>503 `LOOKUP_UNAVAILABLE` — Email verification is temporarily unavailable | `internal/platform/http/lookup_otp.go -> HandleLookupOTPStart` |
| HandleLookupOTPVerify | 400 `INVALID_REQUEST` — Enter the verification code<br>503 `LOOKUP_UNAVAILABLE` — Email verification is unavailable for this lookup<br>503 `LOOKUP_UNAVAILABLE` — Email verification is temporarily unavailable<br>403 `INVALID_CODE` — The code is invalid or expired | `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `lookupChallengeRequest` `{field_id:string, key:string, challenge_id:UUID, code:string}` `internal/platform/http/lookup_otp.go -> lookupChallengeRequest`

## Owner decisions

- [LEGACY_QUIRK] SQL searches stored key_value regardless of requested key_column. Memory lookup reads the named column. `internal/masterdata/store.go -> LookupRow`
- [LEGACY_QUIRK] Nonpositive versions are rejected on binding but default to 1 on public read. `internal/asset/lookup.go -> validateLookupBinding` `internal/platform/http/masterdata_handler.go -> HandlePublicLookup`

## Acceptance scenarios

- [LOCK] [MASTER-DATA-LOOKUPS-001](../fixtures/master-data-lookups.json) · Blank value yields no row · `internal/masterdata/service.go -> LookupKey`
  - Given `{"version":1,"datasetID":"D"}`
  - When `{"keyValue":" "}`
  - Then `miss` · result `{"found":false,"key":" "}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-002](../fixtures/master-data-lookups.json) · Case folded exact match · `internal/masterdata/store.go -> LookupRow`
  - Given `{"workspace":"W","active":true,"version":2,"key_value":"AB7"}`
  - When `{"keyValue":" ab7 "}`
  - Then `match` · result `{"found":true}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-003](../fixtures/master-data-lookups.json) · Public projection drops unmapped data · `internal/platform/http/masterdata_handler.go -> HandlePublicLookup`
  - Given `{"field_id":"L","version":2,"mappings":{"F":"Label"},"row":{"Label":"Blue","Other":"X"}}`
  - When `{"key":"007X","field_id":"L"}`
  - Then `200` · result `{"found":true,"field_values":{"F":"Blue"},"rawRowExposed":false}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-004](../fixtures/master-data-lookups.json) · Protected mapping without grant · `internal/platform/http/masterdata_handler.go -> HandlePublicLookup`
  - Given `{"staffAllowed":false,"sensitive":true,"grant":false,"datasetActive":true}`
  - When `{"key":"ABC","field_id":"L"}`
  - Then `403` · result `{"code":"LOOKUP_AUTH_REQUIRED"}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-005](../fixtures/master-data-lookups.json) · Overlong lookup key · `internal/platform/http/lookup_otp.go -> HandleLookupOTPStart`
  - Given `{}`
  - When `{"keyBytes":257,"field_id":"L"}`
  - Then `400` · result `{"code":"INVALID_REQUEST"}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-006](../fixtures/master-data-lookups.json) · Expired at equality · `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify`
  - Given `{"challengeExists":true,"nowEqualsExpiry":true,"attempts":0,"matches":true}`
  - When `{"operation":"verify"}`
  - Then `403` · result `{"code":"INVALID_CODE","attempts":1}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-007](../fixtures/master-data-lookups.json) · Concurrent retry after consumption · `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify`
  - Given `{"used":true,"attempts":0,"matches":true}`
  - When `{"operation":"verify"}`
  - Then `403` · result `{"code":"INVALID_CODE","attempts":1}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-008](../fixtures/master-data-lookups.json) · Final allowed verification · `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify`
  - Given `{"used":false,"attempts":4,"unexpired":true,"matches":true}`
  - When `{"operation":"verify"}`
  - Then `200` · result `{"verified":true,"maxAge":600}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-009](../fixtures/master-data-lookups.json) · Version pin is mandatory · `internal/asset/lookup.go -> validateLookupBinding`
  - Given `{"key":"ID","columns":["ID"]}`
  - When `{"masterVersion":0,"keyColumn":"ID"}`
  - Then `reject` · result `{"valid":false}` · effects `[]`
- [LOCK] [MASTER-DATA-LOOKUPS-010](../fixtures/master-data-lookups.json) · Missing authenticated principal at GET /api/v1/datasets/{id}/lookup · `internal/platform/http/masterdata_handler.go -> HandleLookupKey`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/datasets/{id}/lookup"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1362-1456, 1597-1629, 4498-4517 | API schema · `/api/v1/public/pages/{slug}/lookup`, `/api/v1/public/pages/{slug}/lookup/otp`, `/api/v1/public/pages/{slug}/lookup/verify` |
| `internal/asset/lookup.go` | Primary 1-78 | Domain rules · `LookupValidator`, `usesMasterDataset`, `validateLookupBinding` |
| `internal/masterdata/masterdata_test.go` | Primary 209-261 | Go checks · `TestLookup_ExactMatchAndAntiEnumeration` |
| `internal/masterdata/service.go` | Primary 99-140 | Domain rules · `Service.LookupKey` |
| `internal/masterdata/store.go` | Primary 262-299, 682-725 | Persistence · `MemoryStore.LookupRow`, `SQLStore.LookupRow` |
| `internal/platform/http/lookup_otp.go` | Primary 1-326 | HTTP handling · `lookupOTP`, `MasterDataHandler.SetLookupEmailVerification`, `MasterDataHandler.lookupExposesSensitive` |
| `internal/platform/http/lookup_otp_integration_test.go` | Primary 1-198 | Go checks · `TestLookupEmailOTPBoundSingleUseAndSubmission`, `lookupCapture`, `lookupCapture.SendRawEmail` |
| `internal/platform/http/masterdata_handler.go` | Primary 399-567 | HTTP handling · `MasterDataHandler.HandleLookupKey`, `MasterDataHandler.HandlePublicLookup` |
| `internal/platform/http/masterdata_handler_test.go` | Primary 56-68, 189-344 | Go checks · `TestLookupRequiresMasterPermission`, `TestMasterDataHandler_PublicLookup` |
| `internal/platform/http/server.go` | Primary 317-322 | HTTP handling · `GET /api/v1/datasets/{id}/lookup`, `GET /api/v1/public/pages/{slug}/lookup`, `POST /api/v1/public/pages/{slug}/lookup` |
| `migrations/000001_initial_schema.up.sql` | Primary 558-576 | Schema change · `lookup_email_challenges` |
| `web/src/components/builder-lookup-tools.tsx` | Primary 1-46 | User actions · `BuilderLookupTools`, `smartPaste`, `keyColumn` |
| `web/src/lib/go-api.ts` | Primary 99-108, 253-273, 1461-1467, 1477-1484, 1841-1851, 1881-1886 | Client API · `BackendOptionList`, `publishGoOptionList`, `loadGoProjectOptionLists` |
| `web/src/lib/store.ts` | Primary 462-476, 653-678 | Client rules · `existing`, `state`, `projectId` |
| `web/src/lib/types.ts` | Primary 289-297 | Data types · `OptionListItem` |
| `web/src/views/form-preview.tsx` | Primary 525-538 | User actions · `onLookupStatus`, `publicLookup`, `lookupOTP` |
| `web/tests/backend/audit-ui-1202.spec.ts` | Primary 1-50 | Browser scenarios · `December UI audit`, `Option Lists show cards on first load and retain the search across the breakpoint`, `createAuditPage` |
| `web/tests/backend/master-regressions.spec.ts` | Primary 39-58, 78-107, 123-157 | Browser scenarios · `option list edit persists and survives reload`, `cascading dropdown metadata round-trips through draft and public snapshot`, `publish rejects an unavailable lookup version and accepts its valid pinned version` |
| `web/tests/backend/respondent-regressions.spec.ts` | Primary 40-50, 112-117 | Browser scenarios · `RSP-01 public lookup uses the pinned server dataset`, `RSP-09 verified lookup derives locked autofill on server`, `calls` |
| `internal/masterdata/model.go` | Context (master-data-datasets) 1-83 | Domain rules · `DataRow`, `Dataset`, `DatasetVersion` |
| `internal/masterdata/option_publication.go` | Context (master-data-options) 1-135 | Domain rules · `lockOptionListWorkspace`, `Service.PublishOptionList`, `ErrOfficialOptionListExists` |
| `web/src/lib/option-catalog.ts` | Context (master-data-options) 1-23 | Client rules · `canUseOptionList`, `matchesOptionList`, `applyOptionList` |
| `web/src/views/master-data/option-lists.tsx` | Context (master-data-options) 1-307 | Screen · `OptionSortField`, `OptionLists`, `projects` |
| `web/src/views/master-data/option-sharing.tsx` | Context (master-data-options) 1-45 | User actions · `OptionSharing`, `mapping`, `saved` |

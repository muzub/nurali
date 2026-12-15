# Draft readiness and dependency verification

Publication & access · stage 4 · 14 files · 1966 LOC (1356 primary) · 1 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-working-copies](page-working-copies.md), [microsite-blocks](microsite-blocks.md)

## Behavior and critical flows [LOCK]

- Workspace editor with write scope -> Check readiness (hidden in demo) -> flush pending draft -> require saved expectedRevision >=1. No-store report with revision, check time, blockers and warnings. Review closes dialog and focuses fix_target with optional field_id OR block_id. Check again after edits. Failure to flush stops inspection. Publishing requires a separate permission and recheck. `web/src/components/asset-readiness.tsx -> AssetReadinessButton` `internal/platform/http/readiness_handler.go -> HandleReadiness` `internal/asset/readiness.go -> PublishReady`
- Initialize ready -> collect issues across fields and dependencies without fetching external links. Any blocker -> blocked. Both statuses return 200. Stale revision OR supplied nonempty fingerprint differing during recheck -> conflict. Fingerprint = lower hex SHA256 of JSON in order `ID, WorkspaceID, ProjectID, Title, Description, Slug, Type, Revision, Fields, Settings, Micro, Link, HTML, Dependencies, Issues`. Use sanitized draft content, exclude check time. `internal/asset/readiness.go -> buildReadiness` `internal/platform/http/readiness_handler.go -> HandleReadiness` `internal/asset/readiness_test.go -> TestReadinessCollectsAllFieldsAndNeverFetchesExternalURLs`

### Blockers unless marked warning

- Module disabled -> FEATURE_DISABLED. Asset type selects pages, microsites OR links. Add master for dataset usage, randomSvg for pattern and googleSignIn for required sign-in. Missing feature row defaults enabled except googleSignIn and planner. Invalid core -> ASSET_INVALID, duplicate ID -> DUPLICATE_FIELD_ID, isolated field -> FIELD_INVALID, complete field graph -> SCHEMA_INVALID, settings -> SETTINGS_INVALID, page with zero fields AND empty HTML -> EMPTY_PAGE. `internal/asset/readiness.go -> buildReadiness` `internal/asset/readiness.go -> sqlReadinessResolver`
- Protected content with no password -> PASSWORD_REQUIRED. Turnstile enabled but unavailable -> TURNSTILE_NOT_CONFIGURED, unknown -> TURNSTILE_UNVERIFIED warning. Required sign-in with explicitly unavailable provider -> GOOGLE_AUTH_NOT_CONFIGURED, required profile policy without active revision -> MEMBER_PROFILE_NOT_PUBLISHED. WhatsApp confirmation without gateway -> WHATSAPP_GATEWAY_MISSING warning. `internal/asset/readiness.go -> buildReadiness`
- Dataset must be active in project and workspace with pinned version -> MASTER_UNAVAILABLE. Wrong key binding -> LOOKUP_BINDING_INVALID. Missing mapped column -> AUTOFILL_COLUMN_INVALID. Sensitive lookup without exactly one mapped email -> LOOKUP_EMAIL_REQUIRED warning. Option list must be in active project and workspace, local OR officially shared with current project -> OPTION_LIST_UNAVAILABLE. Every field option label must still exist -> OPTION_LIST_CHANGED. `internal/asset/readiness.go -> buildReadiness` `internal/asset/readiness.go -> sqlReadinessResolver`
- Short link requires HTTP(S), host and no userinfo for destination and nonblank fallback -> LINK_TARGET_INVALID OR LINK_FALLBACK_INVALID. `internal/asset/readiness.go -> safeShortLinkURL` `internal/asset/readiness.go -> buildReadiness`
- Microsite invalid design -> MICRO_LAYOUT_INVALID. Layout warnings = LAYOUT_UNPLACED_BLOCKS for active blocks without section, LAYOUT_PROFILE_FALLBACK for visible unplaced profile, LAYOUT_SEARCH_FALLBACK for enabled unplaced search, LAYOUT_HEADING_CONFLICT for profile title plus active text H1. `internal/asset/readiness.go -> buildReadiness`
- Active image/audio without media OR library reference requires safe web URL, single-slash local path without backslash or whitespace OR image data URI (SVG, PNG, JPG, JPEG, WebP) -> BLOCK_MEDIA_INVALID. Active links with catalog metadata OR search enabled require optional 1..3 ASCII digit number, trimmed group <=120 and badge <=60 characters, <=20 trimmed aliases of 1..120 characters -> CATALOG_METADATA_INVALID. Duplicate number after leading zero removal (all zeros -> 0) -> CATALOG_NUMBER_DUPLICATE. Duplicate normalized nonempty target -> CATALOG_TARGET_DUPLICATE. `internal/asset/readiness.go -> buildReadiness` `internal/asset/readiness.go -> validateCatalogBlock` `internal/asset/readiness.go -> catalogNumberKey` `internal/asset/readiness.go -> safeMicroMediaURL`
- Internal p, m and s routes -> require corresponding same-project, same-workspace Published target with active snapshot inside parsed start-inclusive, end-exclusive schedule. Missing -> TARGET_UNAVAILABLE, no resolver -> TARGET_UNVERIFIED warning. Other links -> HTTP(S) hostname without userinfo, protocol-relative OR dotted bare host, simple mailto without query, tel with 3..30 digits, punctuation or spaces, OR # plus valid section ID (total 2..65 bytes). ELSE BLOCK_URL_INVALID. `internal/asset/readiness.go -> buildReadiness` `internal/asset/readiness.go -> sqlReadinessResolver` `internal/asset/readiness.go -> safeReadinessURL` `internal/asset/readiness.go -> safeMailDestination` `internal/asset/readiness.go -> safeTelDestination` `internal/asset/readiness.go -> safeAnchorDestination`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/readiness` | session + PermEdit | {expectedRevision:int} | 200 report | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/readiness` `internal/platform/http/readiness_handler.go -> HandleReadiness` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleReadiness | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_INPUT` — Invalid asset identifier<br>500 `READINESS_UNAVAILABLE` — Readiness inspection is unavailable<br>400 `INVALID_INPUT` — Save the draft and provide its current revision<br>409 `REVISION_CONFLICT` — The draft changed. Save or reload it and check readiness again<br>503 `READINESS_UNAVAILABLE` — Readiness could not be checked. No publication was created | `internal/platform/http/readiness_handler.go -> HandleReadiness` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `ReadinessIssue` `{code:string, severity:string, message:string, field_id?:string, block_id?:string, resource_type?:string, resource_id?:string, fix_target:string}` `internal/asset/readiness.go -> ReadinessIssue`
- `Readiness` `{revision:int, status:string, fingerprint:string, checked_at:timestamp, issues:ReadinessIssue[]}` `internal/asset/readiness.go -> Readiness`

## Owner decisions

- [LEGACY_QUIRK] Local catalog keys lowercase and strip query, fragment and trailing slash, defaulting empty path to /. This maps distinct hash-prefixed routes to one key. External URLs lowercase scheme and host, keep escaped path case, omit query and fragment. `internal/asset/readiness.go -> catalogTargetKey`

## Acceptance scenarios

- [LOCK] [PAGE-READINESS-001](../fixtures/page-readiness.json) · Require authenticated editor · `internal/platform/http/readiness_handler.go -> HandleReadiness`
  - Given `{"session":false}`
  - When `{"expectedRevision":1}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [PAGE-READINESS-002](../fixtures/page-readiness.json) · Reject zero revision · `internal/platform/http/readiness_handler.go -> HandleReadiness`
  - Given `{"session":true,"write":true}`
  - When `{"expectedRevision":0}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [PAGE-READINESS-003](../fixtures/page-readiness.json) · Saved draft changed · `internal/platform/http/readiness_handler.go -> HandleReadiness`
  - Given `{"revision":4}`
  - When `{"expectedRevision":3}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [PAGE-READINESS-004](../fixtures/page-readiness.json) · Valid draft · `internal/asset/readiness.go -> buildReadiness`
  - Given `{"revision":2,"otherIssues":[]}`
  - When `{"expectedRevision":2}`
  - Then `200` · result `{"status":"ready"}` · effects `[]`
- [LOCK] [PAGE-READINESS-005](../fixtures/page-readiness.json) · Empty form · `internal/asset/readiness.go -> buildReadiness`
  - Given `{"type":"page"}`
  - When `{"fields":[],"html":""}`
  - Then `200` · result `{"status":"blocked","issue":"EMPTY_PAGE"}` · effects `[]`
- [LOCK] [PAGE-READINESS-006](../fixtures/page-readiness.json) · Gateway warning alone · `internal/asset/readiness.go -> buildReadiness`
  - Given `{"phoneValid":true,"otherIssues":[]}`
  - When `{"respondentWhatsAppEnabled":true,"whatsappGatewayUrl":""}`
  - Then `200` · result `{"status":"ready","issue":"WHATSAPP_GATEWAY_MISSING"}` · effects `[]`
- [LOCK] [PAGE-READINESS-007](../fixtures/page-readiness.json) · Strip leading zeros · `internal/asset/readiness.go -> catalogNumberKey`
  - Given `{}`
  - When `{"number":"007"}`
  - Then `normalized` · result `{"key":"7"}` · effects `[]`
- [LOCK] [PAGE-READINESS-008](../fixtures/page-readiness.json) · Reject long service number · `internal/asset/readiness.go -> validateCatalogBlock`
  - Given `{}`
  - When `{"catalogNumber":"1000"}`
  - Then `invalid` · result `{"valid":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1168-1197, 3498-3517 | API schema · `/api/v1/assets/{id}/readiness`, `AssetReadiness` |
| `internal/asset/readiness.go` | Primary 1-696 | Domain rules · `ReadinessIssue`, `Readiness`, `ReadinessError` |
| `internal/asset/readiness_test.go` | Primary 1-348 | Go checks · `TestReadinessCollectsAllFieldsAndNeverFetchesExternalURLs`, `TestReadinessBlocksMissingOrInvalidMicrositeMedia`, `TestReadinessValidatesCatalogNumbersAndTargets` |
| `internal/platform/http/readiness_handler.go` | Primary 1-50 | HTTP handling · `AssetHandler.HandleReadiness` |
| `internal/platform/http/server.go` | Primary 296 · Context (page-publication) 295, 297-298 | HTTP handling · `POST /api/v1/assets/{id}/readiness`, `POST /api/v1/assets/{id}/publish`, `PATCH /api/v1/assets/{id}/status` |
| `web/src/components/asset-preview.tsx` | Primary 1-67 | User actions · `AssetPreview`, `AssetPreviewDialog`, `FormPreview` |
| `web/src/components/asset-readiness.tsx` | Primary 1-19 | User actions · `AssetReadinessButton`, `inspect` |
| `web/src/views/draft-preview.tsx` | Primary 1-37 | Screen · `DraftPreview`, `summary` |
| `web/tests/backend/preview-parity.spec.ts` | Primary 95-182 | Browser scenarios · `Page template and setup preview preserve form and wizard inputs`, `Page draft uses public breakpoints and submits only in memory`, `fieldsShareRow` |
| `internal/asset/model.go` | Context (page-fields-templates) 28-117, 132-204, 282-291 · Context (microsite-blocks) 306-366 · Context (page-publication) 550-566 | Domain rules · `FieldType`, `Choice`, `FieldCondition` |
| `internal/platform/http/asset_handler.go` | Context (page-publication) 343-443 | HTTP handling · `AssetHandler.HandlePublishAsset`, `AssetHandler.HandleUpdateStatus` |
| `web/src/lib/go-api.ts` | Context (page-publication) 1017-1035, 1113-1224, 1438-1452, 1837-1840 | Client API · `checkGoAssetReadiness`, `publishGoAsset`, `updateGoAssetStatus` |
| `web/src/lib/types.ts` | Context (page-publication) 60-103 | Data types · `PageSettings` |
| `web/src/views/page-builder.tsx` | Context (page-publication) 367-427 | User actions · `PageSettingsPanel`, `state`, `updateOffsets` |

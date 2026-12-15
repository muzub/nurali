# Publication, version history and page schedule

Publication & access · stage 4 · 24 files · 2088 LOC (1802 primary) · 3 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-readiness](page-readiness.md)

## Behavior and critical flows [LOCK]

- Publisher -> session + PermPublish + write scope. Editor -> session + PermEdit + write scope for status. Preview -> session and read scope, returns `{page:PublicPageDTO,preview:true}`. PublicPageDTO wire grouping below places collectResponses through pattern inside required `settings`. NEVER serialize WorkspaceTimezone or InternalSettings. `internal/platform/http/asset_handler.go -> HandlePublishAsset` `internal/platform/http/asset_handler.go -> HandleUpdateStatus` `internal/platform/http/asset_handler.go -> HandleGetPreview` `internal/asset/model.go -> PublicPageDTO`
- Available from and Close at date-time controls write ISO values, clear to empty. Disabled for read-only viewers. Window badge uses application clock independently of publication state. `web/src/components/page-schedule.tsx -> PageSchedule`

### Publish flow

- Serialize per asset -> save draft -> check readiness for current revision (load revision if missing) -> blocked opens issue review, otherwise submit report revision and fingerprint -> reload detail and require Published before confirming. Update displayed revision, slug and title. Demo mode can publish locally. `web/src/lib/store.ts -> publishGoAsset` `web/src/lib/go-api.ts -> publishGoAsset`
- [INTENTIONAL_RULE] Empty body permitted. Otherwise require decodable JSON, expectedRevision >=0 AND readinessFingerprint <=64 bytes. Recheck readiness even when omitted. Blockers -> 422 `{code:"PUBLISH_BLOCKED",message:string,readiness:Readiness,request_id:string}`. Changed revision OR dependencies -> 409 REVISION_CONFLICT. Missing asset -> 404 NOT_FOUND. Remaining publication failures -> 400 PUBLISH_FAILED. `internal/platform/http/asset_handler.go -> HandlePublishAsset` `internal/asset/store.go -> publishWithRequirements`
- Transaction -> lock active asset by workspace and ID -> load draft and protected hashes -> recompute readiness with dependencies -> validate fields and settings -> acquire transaction lock keyed by published-slug plus slug. Any other active version for that slug joined to an active asset -> ErrSlugCollision, across workspaces. `internal/asset/store.go -> publishWithRequirements`
- New version = prior maximum + 1. Supersede active version -> insert active snapshot with title, description, slug, fields, settings, micro, link, protected hashes, actor and time. Set asset Published and update asset AND draft revision = draft revision + 1. Commit together. Return sanitized version plus status. `internal/asset/store.go -> publishWithRequirements` `internal/platform/http/asset_handler.go -> HandlePublishAsset`
- Status PATCH accepts ONLY Draft OR Inactive, returns chosen status. It updates asset status and timestamp alone. Public page lookup requires snapshot slug, type page, asset Published AND active snapshot. Historical fields, ticket, approval and quick-action policies resolve by workspace, asset and published version. `internal/asset/service.go -> UpdateStatus` `internal/asset/store.go -> UpdateStatus` `internal/asset/store.go -> GetPublishedPageVersion` `internal/asset/published_fields.go -> GetPublishedFields` `internal/asset/published_fields.go -> GetPublishedCheckinPolicy` `internal/asset/published_fields.go -> GetPublishedWorkflowPolicy`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/{id}/publish` | session + PermPublish | {expectedRevision:int, readinessFingerprint:string} | 422 {code, message, readiness, request_id}, 200 {code, message, readiness, request_id} | `internal/platform/http/server.go -> POST /api/v1/assets/{id}/publish` `internal/platform/http/asset_handler.go -> HandlePublishAsset` |
| [REDESIGN_CANDIDATE] `PATCH /api/v1/assets/{id}/status` | session + PermEdit | {status:AssetStatus} | 200 {status} | `internal/platform/http/server.go -> PATCH /api/v1/assets/{id}/status` `internal/platform/http/asset_handler.go -> HandleUpdateStatus` |
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/preview` | session | — | 200 {page, preview} | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/preview` `internal/platform/http/asset_handler.go -> HandleGetPreview` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandlePublishAsset | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_INPUT` — Invalid asset UUID<br>400 `INVALID_INPUT` — Invalid publication request<br>409 `REVISION_CONFLICT` — The draft or its dependencies changed. Check readiness again<br>404 `NOT_FOUND` — Asset not found<br>400 `PUBLISH_FAILED` — publish failed<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/asset_handler.go -> HandlePublishAsset` |
| HandleUpdateStatus | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_INPUT` — Invalid asset UUID<br>400 `INVALID_INPUT` — Malformed JSON body<br>404 `NOT_FOUND` — Asset not found<br>400 `INVALID_STATUS` — invalid status<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/asset_handler.go -> HandleUpdateStatus` |
| HandleGetPreview | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_INPUT` — Invalid asset UUID<br>404 `NOT_FOUND` — Asset not found<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/asset_handler.go -> HandleGetPreview` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `PublishedVersion` `{id:UUID, assetId:UUID, version:int, title:string, description:string, slug:string, fieldsSnapshot:Field[], settingsSnapshot:PageSettings, microSnapshot:MicroDesign, linkSnapshot:ShortLinkSettings, publishedBy:UUID, publishedAt:timestamp, status:string}` `internal/asset/model.go -> PublishedVersion`
- `PublicPageDTO` `{locked?:boolean, turnstileSiteKey?:string, turnstileConfigured:boolean, assetId:UUID, type:AssetType, title:string, description:string, slug:string, version:int, color:string, banner:string, bannerType:string, fields:Field[], collectResponses:boolean, autoSave:boolean, startAt?:string, endAt?:string, lockAutofill:boolean, sectionRoutes?:map[string]string, allowManual:boolean, uniqueKey:boolean, uniqueFieldId?:string, receipt:boolean, requestTracking?:boolean, showTrackingStages?:boolean, whatsapp:boolean, waPhone?:string, waMessage?:string, shareResults:boolean, ticket:boolean, resultMode?:string, protected?:boolean, requireUiSignIn?:boolean, googleAllowedDomains?:string, enableQuickActions?:boolean or null, autoResponderEnabled?:boolean or null, respondentEmailFieldId?:string, respondentSubjectTemplate?:string, telegramEnabled?:boolean, whatsappGatewayEnabled?:boolean, assignmentMode?:string, enableSlaTracking?:boolean, slaHours?:int, turnstileEnabled?:boolean, patternEnabled?:boolean, pattern?:SvgPatternConfig or null}` `internal/asset/model.go -> PublicPageDTO`

## Owner decisions

- [LEGACY_QUIRK] SQL publication reads draft HTML but inserts no HTML snapshot. PublishedVersion has no HTML field. Verify standalone HTML delivery before assuming parity with draft preview. `internal/asset/store.go -> publishWithRequirements` `internal/asset/model.go -> PublishedVersion`

## Acceptance scenarios

- [LOCK] [PAGE-PUBLICATION-001](../fixtures/page-publication.json) · Republish after edit · `internal/asset/store.go -> publishWithRequirements`
  - Given `{"revision":8,"maxVersion":3,"ready":true}`
  - When `{"expectedRevision":8}`
  - Then `200` · result `{"revision":9,"version":4,"status":"Published"}` · effects `[]`
- [LOCK] [PAGE-PUBLICATION-002](../fixtures/page-publication.json) · Reject oversized fingerprint · `internal/platform/http/asset_handler.go -> HandlePublishAsset`
  - Given `{"write":true}`
  - When `{"fingerprintBytes":65}`
  - Then `400` · result `{"code":"INVALID_INPUT"}` · effects `[]`
- [LOCK] [PAGE-PUBLICATION-003](../fixtures/page-publication.json) · No publisher session · `internal/platform/http/asset_handler.go -> HandlePublishAsset`
  - Given `{"session":false}`
  - When `{"action":"publish"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [PAGE-PUBLICATION-004](../fixtures/page-publication.json) · Draft changed · `internal/platform/http/asset_handler.go -> HandlePublishAsset`
  - Given `{"revision":4}`
  - When `{"expectedRevision":3}`
  - Then `409` · result `{"code":"REVISION_CONFLICT"}` · effects `[]`
- [LOCK] [PAGE-PUBLICATION-005](../fixtures/page-publication.json) · Blocked dependency · `internal/platform/http/asset_handler.go -> HandlePublishAsset`
  - Given `{"ready":false,"revision":3}`
  - When `{"expectedRevision":3}`
  - Then `422` · result `{"code":"PUBLISH_BLOCKED"}` · effects `[]`
- [LOCK] [PAGE-PUBLICATION-006](../fixtures/page-publication.json) · No direct publication · `internal/platform/http/asset_handler.go -> HandleUpdateStatus`
  - Given `{"write":true}`
  - When `{"status":"Published"}`
  - Then `400` · result `{"code":"INVALID_STATUS"}` · effects `[]`
- [LOCK] [PAGE-PUBLICATION-007](../fixtures/page-publication.json) · Close published asset · `internal/asset/store.go -> UpdateStatus`
  - Given `{"status":"Published","revision":3}`
  - When `{"status":"Inactive"}`
  - Then `200` · result `{"status":"Inactive","revision":3}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1198-1283, 4148-4183, 4317-4325 | API schema · `/api/v1/assets/{id}/publish`, `/api/v1/assets/{id}/status`, `/api/v1/assets/{id}/preview` |
| `internal/asset/asset_test.go` | Primary 264-393 | Go checks · `TestPublishImmutableSnapshot`, `TestPublicDraftIsolation` |
| `internal/asset/model.go` | Primary 550-566 · Context (page-access) 567-623 | Domain rules · `PublishedVersion`, `PublicPageDTO` |
| `internal/asset/published_fields.go` | Primary 1-82 | Domain rules · `Service.GetPublishedCheckinPolicy`, `MemoryStore.GetPublishedCheckinPolicy`, `SQLStore.GetPublishedCheckinPolicy` |
| `internal/asset/service.go` | Primary 390-418, 437-441 | Domain rules · `Service.PublishAsset`, `Service.UpdateStatus`, `Service.GetPublishedPageVersion` |
| `internal/asset/store.go` | Primary 206-306, 351-375, 976-1124, 1173-1215 | Persistence · `MemoryStore.PublishAsset`, `MemoryStore.publishWithRequirements`, `MemoryStore.UpdateStatus` |
| `internal/asset/timezone_integration_test.go` | Primary 1-42 | Go checks · `TestPublicPageCarriesWorkspaceTimezone` |
| `internal/platform/http/asset_handler.go` | Primary 343-443 · Context (page-access) 444-525 | HTTP handling · `AssetHandler.HandlePublishAsset`, `AssetHandler.HandleUpdateStatus`, `AssetHandler.HandleGetPreview` |
| `internal/platform/http/server.go` | Primary 295, 297-298 · Context (page-readiness) 296 · Context (page-access) 299-300 | HTTP handling · `POST /api/v1/assets/{id}/publish`, `PATCH /api/v1/assets/{id}/status`, `GET /api/v1/assets/{id}/preview` |
| `migrations/000001_initial_schema.up.sql` | Primary 252-277 | Schema change · `asset_published_versions` |
| `web/src/components/distribution.tsx` | Primary 1-76 | User actions · `DistributionDialog`, `blobDataUrl`, `asset` |
| `web/src/components/page-schedule.tsx` | Primary 1-15 | User actions · `PageSchedule`, `update` |
| `web/src/lib/go-api.ts` | Primary 1017-1035, 1113-1224, 1438-1452, 1837-1840 | Client API · `checkGoAssetReadiness`, `publishGoAsset`, `updateGoAssetStatus` |
| `web/src/lib/store.ts` | Primary 357-410 | Client rules · `initial`, `publication`, `legacyTemplate` |
| `web/src/lib/types.ts` | Primary 60-103 | Data types · `PageSettings` |
| `web/src/views/form-preview.tsx` | Primary 1-365 | Screen · `FormPreview`, `isColorDark`, `localAsset` |
| `web/src/views/page-builder.tsx` | Primary 367-427 | User actions · `PageSettingsPanel`, `state`, `updateOffsets` |
| `web/tests/backend/audit-ui-1202.spec.ts` | Primary 95-147 | Browser scenarios · `the public form and preview share secondary actions, while preview stays in memory`, `Page Settings can jump to approval and schedule with keyboard and touch layout`, `responseCount` |
| `web/tests/backend/audit-ui-2611.spec.ts` | Primary 225-241 | Browser scenarios · `#017 Page Settings labels and #032 password mismatch are in English` |
| `web/tests/backend/respondent-regressions.spec.ts` | Primary 91-106 | Browser scenarios · `RSP-07 protected page requires a server-issued unlock cookie` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 281-347 | Browser scenarios · `UI waits for atomic creation, draft save, and publication before success or server QR`, `qrRequests` |
| `web/src/components/asset-readiness.tsx` | Context (page-readiness) 1-19 | User actions · `AssetReadinessButton`, `inspect` |
| `web/src/views/draft-preview.tsx` | Context (page-readiness) 1-37 | Screen · `DraftPreview`, `summary` |
| `web/tests/backend/preview-parity.spec.ts` | Context (page-readiness) 95-182 | Browser scenarios · `Page template and setup preview preserve form and wizard inputs`, `Page draft uses public breakpoints and submits only in memory`, `fieldsShareRow` |

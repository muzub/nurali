# Public page access, consent and password grants

Publication & access · stage 4 · 18 files · 2579 LOC (1351 primary) · 2 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-publication](page-publication.md), [identity-google](identity-google.md), [people-profile](people-profile.md)

## Behavior and critical flows [LOCK]

- Visitor -> GET published page by slug. Middleware covers nested operations under `/api/v1/public/pages/{slug}/`. Failed page resolution -> 404 PAGE_NOT_FOUND. Success sets private, no-store. Direct handler fallback rejects non-page assets or unpublished pages with 404 NOT_FOUND. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle` `internal/platform/http/asset_handler.go -> HandleGetPublicPage`

### Ordered gates

- [INTENTIONAL_RULE] Use server UTC. UNLESS operation is receipts, tickets OR track, require valid supplied schedule and start <= now < end. Malformed bound OR inverted range -> 403 SCHEDULE_CLOSED. Missing bound is open. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
- Require Google visitor session for requireUiSignIn OR nonempty internal RequiredGrant, including track. Check workspace and allowed domains. Require member profile and any configured page grant EXCEPT on track. Return effective requireUiSignIn. Turnstile configured ONLY IF configured flag AND nonempty site key. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
- Unprotected OR track -> skip password gate. Protected root GET without valid cookie -> 200 locked page with assetId, type, title, slug, version, color, locked=true and settings.protected=true plus effective sign-in flag. Other content remains unset. Protected operations otherwise -> 403 PAGE_LOCKED except POST unlock. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
- POST `/api/v1/public/pages/{slug}/unlock` with `{password:string}`. Missing limiter OR signing key -> 503 UNLOCK_UNAVAILABLE. Limit 5/minute per IP. Denial OR limiter error -> 429 RATE_LIMITED. Decode failure -> 400 INVALID_BODY. Protected AND missing internal settings OR failed verification on protected page -> 403 INVALID_PASSWORD. Success -> 200 `{page:PublicPageDTO}` plus cookie, record real view when enabled. Root GET passing gates also records view. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle` `internal/platform/http/asset_handler.go -> HandleGetPublicPage`
- Lookup requires limiter (503 LOOKUP_UNAVAILABLE), <=20/minute per asset + IP, denial OR error -> 429 RATE_LIMITED. Collection off rejects submit, upload AND save-draft with 403 FORM_CLOSED. Reading page remains available. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`

### Grant lifetime and projection

- Cookie name = tautan_page_ plus hyphenless asset UUID, Path = page API prefix plus slug, HttpOnly, Strict, Secure per deployment, MaxAge 3600. Value = decimal Unix expiry one hour ahead + dot + hex HMAC-SHA256 over `page-unlock:v1:{assetId}:{version}:{passwordHash}:{expiry}`. Require key, two components, expiry > server time and constant-time signature match. Republish OR password change invalidates grant. `internal/platform/http/page_access.go -> pageGrantSignature` `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
- Protection off -> clear hash. ELSE hash new nonempty input OR retain previous hash OR hash prior plaintext, ELSE ErrProtectedPasswordRequired. Format bcrypt-sha256-v1: plus bcrypt cost 12 of raw SHA256 of `tautan-protected-asset-password:v1:` plus password. Verify rejects blank input and unknown formats. Legacy bcrypt prefixes $2a$, $2b$, $2y$ accept direct bcrypt verification. `internal/asset/service.go -> updateProtectedPassword` `internal/asset/password.go -> HashProtectedPassword` `internal/asset/password.go -> VerifyProtectedPassword`
- PublicPageDTO groups collectResponses through pattern under required `settings`. Snapshot supplies title, description, slug, version, fields and settings, including approval -> requestTracking. Current asset supplies color, banner and bannerType. Internal workflow statuses follow current draft. Exclude internal settings, workspace, project, timezone and public base URL from JSON. `internal/asset/model.go -> PublicPageDTO` `internal/asset/store.go -> sanitizePublicPageDTO` `internal/asset/service.go -> GetPublicPage`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `POST /api/v1/public/pages/{slug}/unlock` | route policy | — | — | `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle` |
| [LOCK] `GET /api/v1/public/pages/{slug}` | route policy | — | 200 {page} | `internal/platform/http/server.go -> GET /api/v1/public/pages/{slug}` `internal/platform/http/asset_handler.go -> HandleGetPublicPage` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetPublicPage | 400 `INVALID_INPUT` — Slug required<br>404 `NOT_FOUND` — Page not found or not published<br>500 `INTERNAL_ERROR` — An internal error occurred | `internal/platform/http/asset_handler.go -> HandleGetPublicPage` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `PublicPageDTO` `{locked?:boolean, turnstileSiteKey?:string, turnstileConfigured:boolean, assetId:UUID, type:AssetType, title:string, description:string, slug:string, version:int, color:string, banner:string, bannerType:string, fields:Field[], collectResponses:boolean, autoSave:boolean, startAt?:string, endAt?:string, lockAutofill:boolean, sectionRoutes?:map[string]string, allowManual:boolean, uniqueKey:boolean, uniqueFieldId?:string, receipt:boolean, requestTracking?:boolean, showTrackingStages?:boolean, whatsapp:boolean, waPhone?:string, waMessage?:string, shareResults:boolean, ticket:boolean, resultMode?:string, protected?:boolean, requireUiSignIn?:boolean, googleAllowedDomains?:string, enableQuickActions?:boolean or null, autoResponderEnabled?:boolean or null, respondentEmailFieldId?:string, respondentSubjectTemplate?:string, telegramEnabled?:boolean, whatsappGatewayEnabled?:boolean, assignmentMode?:string, enableSlaTracking?:boolean, slaHours?:int, turnstileEnabled?:boolean, patternEnabled?:boolean, pattern?:SvgPatternConfig or null}` `internal/asset/model.go -> PublicPageDTO`

## Acceptance scenarios

- [LOCK] [PAGE-ACCESS-001](../fixtures/page-access.json) · Start inclusive · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
  - Given `{"now":"2026-01-01T00:00:00Z","protected":false}`
  - When `{"startAt":"2026-01-01T00:00:00Z"}`
  - Then `allow` · result `{"scheduleOpen":true}` · effects `[]`
- [LOCK] [PAGE-ACCESS-002](../fixtures/page-access.json) · End exclusive · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
  - Given `{"now":"2026-01-01T00:00:00Z"}`
  - When `{"endAt":"2026-01-01T00:00:00Z"}`
  - Then `403` · result `{"code":"SCHEDULE_CLOSED"}` · effects `[]`
- [LOCK] [PAGE-ACCESS-003](../fixtures/page-access.json) · Malformed schedule · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
  - Given `{}`
  - When `{"startAt":"invalid"}`
  - Then `403` · result `{"code":"SCHEDULE_CLOSED"}` · effects `[]`
- [LOCK] [PAGE-ACCESS-004](../fixtures/page-access.json) · Protected landing · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
  - Given `{"protected":true,"granted":false}`
  - When `{"method":"GET","operation":""}`
  - Then `200` · result `{"locked":true}` · effects `[]`
- [LOCK] [PAGE-ACCESS-005](../fixtures/page-access.json) · Stale version grant · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
  - Given `{"version":4,"protected":true}`
  - When `{"cookieVersion":3,"operation":"submit"}`
  - Then `403` · result `{"code":"PAGE_LOCKED"}` · effects `[]`
- [LOCK] [PAGE-ACCESS-006](../fixtures/page-access.json) · Reject disabled intake · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
  - Given `{"protected":false,"collectResponses":false}`
  - When `{"operation":"save-draft"}`
  - Then `403` · result `{"code":"FORM_CLOSED"}` · effects `[]`
- [LOCK] [PAGE-ACCESS-007](../fixtures/page-access.json) · Throttle unlock · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
  - Given `{"allowed":false,"limiter":true,"signingConfigured":true}`
  - When `{"operation":"unlock","method":"POST"}`
  - Then `429` · result `{"code":"RATE_LIMITED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1313-1361, 4184-4230 | API schema · `/api/v1/public/pages/{slug}`, `/api/v1/public/pages/{slug}/unlock`, `PublicPageDTO` |
| `internal/asset/model.go` | Primary 567-623 | Domain rules · `PublicPageDTO` |
| `internal/asset/password.go` | Primary 1-37 | Domain rules · `HashProtectedPassword`, `VerifyProtectedPassword`, `protectedCredentialHashPrefix` |
| `internal/asset/password_test.go` | Primary 1-142 | Go checks · `TestProtectedPasswordHashAndLegacyJSONMigration`, `TestSaveDraftHashesPreservesAndClearsProtectedPasswords`, `TestProtectedPasswordStorageJSONContainsNoCredential` |
| `internal/asset/service.go` | Primary 373-389, 419-436, 483-487 | Domain rules · `updateProtectedPassword`, `Service.GetPublicPage`, `Service.GetPreviewPage` |
| `internal/asset/store.go` | Primary 307-350, 461-565, 1125-1172, 1371-1415 | Persistence · `MemoryStore.GetPublicPage`, `MemoryStore.GetPreviewPage`, `sanitizePublicPageDTO` |
| `internal/platform/http/asset_handler.go` | Primary 444-525 | HTTP handling · `AssetHandler.HandleGetPreview`, `AssetHandler.HandleGetPublicPage` |
| `internal/platform/http/page_access.go` | Primary 1-212 | HTTP handling · `PageAccessMiddlewareWithGoogle` |
| `internal/platform/http/page_access_test.go` | Primary 1-175 | Go checks · `TestPublicPageAccessAllOperationsAndGrantRotation`, `TestPublicPageServerClockWindow`, `TestPublicPageServerClockWindow_FlexibleISOLocalFormat` |
| `internal/platform/http/public_page_type_test.go` | Primary 1-159 | Go checks · `TestPublicPageTypeEnforcement_RejectsMicrositeAndLink`, `GET /public/pages/`, `POST /public/pages/` |
| `internal/platform/http/server.go` | Primary 299-300 | HTTP handling · `GET /api/v1/public/pages/{slug}` |
| `internal/platform/http/traffic_handler_test.go` | Primary 286-392 | Go checks · `TestPublicPageViewTracking_PageAccessMiddleware`, `TestProtectedPageUnlockViewTracking_PageAccessMiddleware` |
| `internal/memberprofile/grants.go` | Context (people-profile) 1-237 | Domain rules · `ServiceGrant`, `GrantInput`, `normalizeServiceKeys` |
| `internal/memberprofile/policy.go` | Context (people-profile) 1-261 | Domain rules · `Service`, `NewService`, `reader` |
| `internal/platform/http/google_auth_handler.go` | Context (identity-google-settings) 1-114, 365-421 | HTTP handling · `PublicGoogleGate`, `NewPublicGoogleGate`, `PublicGoogleGate.Authorize` |
| `web/src/lib/go-api.ts` | Context (page-publication) 1017-1035, 1113-1224, 1438-1452, 1837-1840 | Client API · `checkGoAssetReadiness`, `publishGoAsset`, `updateGoAssetStatus` |
| `web/src/lib/types.ts` | Context (page-publication) 60-103 | Data types · `PageSettings` |
| `web/src/views/form-preview.tsx` | Context (page-publication) 1-365 | Screen · `FormPreview`, `isColorDark`, `localAsset` |

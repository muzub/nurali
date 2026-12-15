# Published short link access and forwarding

Short links (pilot) · stage 1 · 25 files · 2556 LOC (1498 primary) · 5 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [shortlinks-access](shortlinks-access.md)

## Behavior and critical flows [LOCK]

- Visitor -> native GET /s/{code} OR /r/{slug}, public metadata GET, unlock POST OR resolve POST. Anonymous, no-store. Required nonblank slug must resolve to published link snapshot. Missing lookup OR wrong type -> 404 NOT_FOUND. NEVER use working copy to forward. `internal/platform/http/redirect_handler.go -> HandleRedirect` `internal/platform/http/redirect_handler.go -> HandleGetPublicLink` `internal/platform/http/redirect_handler.go -> readPassword` `internal/shortlink/service.go -> GetPublicLink` `internal/shortlink/service.go -> ResolveRedirect`
- Metadata 200 PublicLinkDTO `{available:boolean, unavailableReason?:string, assetId:UUID, type:link, title:string, description:string, slug:string, version:int, target?:string, protected:boolean, passwordSet:boolean, expires?:string, redirectMode:string, delaySeconds:int, statusCode:int, openInNewTab:boolean, customTitle?:string, customMessage?:string, buttonLabel?:string, noticeText?:string, themeColor?:string, showBranding:boolean, fallbackUrl?:string, maxClicks?:int, passQuery:boolean, ogTitle?:string, ogDesc?:string}`. IF lifecycle OR destination fails THEN available=false AND reason. Return target ONLY IF available AND NOT protected. Return trimmed fallback ONLY IF safe. Metadata read queues real view when traffic enabled. `internal/asset/model.go -> PublicLinkDTO` `internal/shortlink/service.go -> GetPublicLink` `internal/platform/http/redirect_handler.go -> HandleGetPublicLink`
- Defaults -> timer, IF timer AND delay<=0 THEN 5 seconds, allow status 301/302/307 else 302, theme feb-slate, branding AND passQuery default true. Native GET -> IF available AND (mode!=instant OR protected OR openInNewTab) THEN HTML interstitial ELSE follow without password -> HTTP Location using result status. Rendering error -> 500 INTERNAL_ERROR. `internal/shortlink/service.go -> GetPublicLink` `internal/platform/http/redirect_handler.go -> HandleRedirect` `internal/platform/http/redirect_page.go -> renderLinkInterstitial`
- Both POSTs require JSON `{password?:string}` with decoder limited to 4096 bytes -> 400 INVALID_JSON on decode failure. IF limiter configured THEN shared unlock bucket per client IP, 10/minute UNLESS resolve lookup succeeds AND unprotected -> follow bucket 300/minute per IP. Limiter error -> 503 SERVICE_UNAVAILABLE, rejected -> 429 RATE_LIMITED. `internal/platform/http/redirect_handler.go -> readPassword` `internal/platform/http/redirect_handler.go -> unlockRequest`

### Resolve, consume and return

- Resolve -> ensure status published ELSE 410 LINK_UNAVAILABLE. IF expires nonempty AND (invalid RFC3339 OR now>=expires) -> 410 LINK_EXPIRED. IF maxClicks>0 AND clicks>=maxClicks -> 410 LINK_LIMIT_REACHED. Trim target, require nonempty HTTP(S) with host AND no userinfo ELSE 422 UNSAFE_URL. IF protected AND (missing hash OR blank password OR verification fails) -> 401 INVALID_PASSWORD. Other resolution failures -> 500 REDIRECT_ERROR. `internal/asset/shortlink_policy.go -> CheckLinkLifecycle` `internal/shortlink/service.go -> ResolveRedirect` `internal/shortlink/service.go -> ValidateDestination` `internal/platform/http/redirect_handler.go -> linkError`
- Merge nonblank trimmed UTM values. Prefix key with utm_ UNLESS already prefixed ignoring case. Keep existing destination keys. On merge failure keep target. Unlock -> resolve only -> 200 `{unlocked:true}`, no click. Protected follow must submit password again. `internal/shortlink/service.go -> MergeUTM` `internal/shortlink/service.go -> ResolveRedirect` `internal/platform/http/redirect_handler.go -> HandleUnlockLink` `internal/platform/http/redirect_handler.go -> HandleResolveLink`
- Follow -> resolve -> require quota store -> lock active link by workspace AND ID -> require same active version AND rerun lifecycle -> increment clicks once AND commit. Failures roll back. IF passQuery THEN append each incoming key with ALL values UNLESS exact key exists OR key equals pwd OR password ignoring case. POST resolve -> 200 `{targetUrl:string,fallback:boolean}`. Queue real redirect ONLY for nonfallback successes with traffic enabled. `internal/shortlink/service.go -> FollowLink` `internal/asset/shortlink_policy.go -> ConsumeLinkClick` `internal/platform/http/redirect_handler.go -> HandleResolveLink` `internal/platform/http/redirect_handler.go -> record`
- [INTENTIONAL_RULE] ONLY expired, quota OR unavailable errors during follow -> relookup published fallback -> IF valid THEN 302 fallback result without incoming query OR redirect event ELSE original error. This also covers races after metadata read. `internal/shortlink/service.go -> FollowLink` `internal/shortlink/policy_test.go -> TestFollowLinkConcurrentQuota` `internal/shortlink/policy_test.go -> TestFollowQueryAndVersionIsolation` `internal/platform/http/redirect_handler.go -> record`
- Gate -> unlock if protected -> instant follow, manual button OR timer decrement every second unless paused OR busy. Pause/resume and skip available. Open separate tab with opener cleared when requested, else replace current page. On failure close temporary tab, pause, show error AND enable retry. React uses server resolution for managed links and validates returned URL. `internal/platform/http/redirect_page.go -> start` `internal/platform/http/redirect_page.go -> follow` `web/src/views/short-links.tsx -> ShortLinkRedirect`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /s/{code}` | visitor | `optional query parameters` | `200 interstitial or 301/302/307` | `internal/platform/http/server.go -> GET /s/{code}` `internal/platform/http/redirect_handler.go -> HandleRedirect` |
| [LOCK] `GET /r/{slug}` | visitor | `optional query parameters` | `200 interstitial or 301/302/307` | `internal/platform/http/server.go -> GET /r/{slug}` `internal/platform/http/redirect_handler.go -> HandleRedirect` |
| [LOCK] `GET /api/v1/public/links/{slug}` | visitor | `path slug` | `200 PublicLinkDTO` | `internal/platform/http/server.go -> GET /api/v1/public/links/{slug}` `internal/platform/http/redirect_handler.go -> HandleGetPublicLink` |
| [LOCK] `POST /api/v1/public/links/{slug}/unlock` | visitor | `unlockRequest` | `200 {unlocked:true}` | `internal/platform/http/server.go -> POST /api/v1/public/links/{slug}/unlock` `internal/platform/http/redirect_handler.go -> HandleUnlockLink` |
| [LOCK] `POST /api/v1/public/links/{slug}/resolve` | visitor | `unlockRequest, optional query parameters` | `200 {targetUrl:string,fallback:boolean}` | `internal/platform/http/server.go -> POST /api/v1/public/links/{slug}/resolve` `internal/platform/http/redirect_handler.go -> HandleResolveLink` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `unlockRequest` `{password:string}` `internal/platform/http/redirect_handler.go -> unlockRequest`

## Acceptance scenarios

- [LOCK] [SHORTLINKS-FORWARDING-001](../fixtures/shortlinks-forwarding.json) · Expiry is exclusive · `internal/asset/shortlink_policy.go -> CheckLinkLifecycle`
  - Given `{"status":"published","expires":"2030-01-01T00:00:00Z"}`
  - When `{"now":"2030-01-01T00:00:00Z"}`
  - Then `ErrLinkExpired` · result `{"available":false}` · effects `[]`
- [LOCK] [SHORTLINKS-FORWARDING-002](../fixtures/shortlinks-forwarding.json) · Protected metadata · `internal/shortlink/service.go -> GetPublicLink`
  - Given `{"status":"published","protected":true,"targetValid":true}`
  - When `{"slug":"demo"}`
  - Then `200` · result `{"available":true,"targetPresent":false}` · effects `[]`
- [LOCK] [SHORTLINKS-FORWARDING-003](../fixtures/shortlinks-forwarding.json) · Correct password only checks access · `internal/platform/http/redirect_handler.go -> HandleUnlockLink`
  - Given `{"protected":true,"clicks":4}`
  - When `{"passwordMatches":true}`
  - Then `200` · result `{"unlocked":true,"clicks":4}` · effects `[]`
- [LOCK] [SHORTLINKS-FORWARDING-004](../fixtures/shortlinks-forwarding.json) · Password denied · `internal/platform/http/redirect_handler.go -> linkError`
  - Given `{"protected":true}`
  - When `{"error":"ErrInvalidPassword"}`
  - Then `401` · result `{"code":"INVALID_PASSWORD"}` · effects `[]`
- [LOCK] [SHORTLINKS-FORWARDING-005](../fixtures/shortlinks-forwarding.json) · Exhausted quota falls back · `internal/shortlink/service.go -> FollowLink`
  - Given `{"clicks":2,"maxClicks":2,"fallbackUrl":"https://example.invalid/full"}`
  - When `{"slug":"demo"}`
  - Then `success` · result `{"statusCode":302,"isFallback":true,"clicks":2}` · effects `[]`
- [LOCK] [SHORTLINKS-FORWARDING-006](../fixtures/shortlinks-forwarding.json) · Strip password parameters and keep target precedence · `internal/shortlink/service.go -> FollowLink`
  - Given `{"target":"https://example.invalid/?a=1","passQuery":true}`
  - When `{"query":"a=2&b=3&PWD=x&Password=y"}`
  - Then `success` · result `{"targetUrl":"https://example.invalid/?a=1&b=3"}` · effects `[]`
- [LOCK] [SHORTLINKS-FORWARDING-007](../fixtures/shortlinks-forwarding.json) · Protected resolve limit · `internal/platform/http/redirect_handler.go -> readPassword`
  - Given `{"limiter":true,"protected":true,"usedThisMinute":10}`
  - When `{"operation":"resolve"}`
  - Then `429` · result `{"code":"RATE_LIMITED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/asset/shortlink_policy.go` | Primary 1-89 | Domain rules · `CheckLinkLifecycle`, `MemoryStore.ConsumeLinkClick`, `SQLStore.ConsumeLinkClick` |
| `internal/platform/http/redirect_contract_test.go` | Primary 1-92 | Go checks · `TestNativeShortlinkPolicyContract`, `TestNativeShortlinkMarkdownIsSafe` |
| `internal/platform/http/redirect_handler.go` | Primary 1-141 | HTTP handling · `RedirectHandler`, `NewRedirectHandler`, `RedirectHandler.SetRateLimiter` |
| `internal/platform/http/redirect_page.go` | Primary 1-50 | HTTP handling · `renderLinkInterstitial`, `linkPage`, `request` |
| `internal/platform/http/server.go` | Primary 471-478 | HTTP handling · `GET /s/{code}`, `GET /r/{slug}`, `GET /api/v1/public/links/{slug}` |
| `internal/platform/http/traffic_handler_test.go` | Primary 190-285 | Go checks · `TestShortLinkRedirectAndUnlock` |
| `internal/shortlink/policy_test.go` | Primary 1-131 | Go checks · `TestFollowLinkConcurrentQuota`, `TestPublicLinkLifecycleAndFallback`, `TestFollowQueryAndVersionIsolation` |
| `web/src/index.css` | Primary 786-945 | Layout · `.shortlink-card`, `.shortlink-theme-feb-slate`, `.shortlink-theme-feb-gold` |
| `web/src/views/short-links.tsx` | Primary 772-1146 | Screen · `ShortLinkRedirect`, `localAsset`, `computeDestination` |
| `web/tests/backend/public-routes-delta-audit.spec.ts` | Primary 63-145 | Browser scenarios · `#042 active short link shows splash, timer pause, then redirects` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 68-103, 120-180 | Browser scenarios · `native manual and timer pages, pause/skip, query forwarding, and quota`, `SPA uses the published server policy, password verification, and atomic quota`, `expired metadata hides the destination and native fallback works` |
| `web/tests/backend/short-link-advanced-security.spec.ts` | Primary 1-16 | Browser scenarios · `advanced settings persist and protect the published link`, `instant redirect status and query filtering are enforced` |
| `web/tests/backend/short-link-comprehensive.spec.ts` | Primary 91-155, 241-284 | Browser scenarios · `SL-E2E-02: Public visitor experiences countdown interstitial, pause/resume, and redirect` |
| `web/tests/backend/short-link-cross-workspace.spec.ts` | Primary 1-15 | Browser scenarios · `separate workspace sessions cannot read or mutate each other short links`, `create` |
| `web/tests/backend/short-link-native-settings.spec.ts` | Primary 1-14 | Browser scenarios · `native protected link gates access and deactivation removes the public QR`, `native interstitial opens a separate safe tab and respects branding`, `slug collision, CSRF and forged host do not bypass publication or QR policy` |
| `web/tests/backend/short-link-policy-security.spec.ts` | Primary 1-16 | Browser scenarios · `click limit is enforced for concurrent anonymous visitors and falls back`, `expired link falls back without exposing a protected target`, `anonymous mutation is denied and unsafe URL schemes cannot be published` |
| `web/tests/backend/short-link-themes.spec.ts` | Primary 1-6 | Browser scenarios · `all interstitial themes and branding variants render on public links` |
| `api/openapi.yaml` | Context (shortlinks-access) 2331-2420 | API schema · `/s/{code}`, `/r/{slug}`, `/api/v1/public/links/{slug}/unlock` |
| `internal/asset/model.go` | Context (shortlinks-access) 481-512, 652-682 | Domain rules · `ShortLinkSettings`, `PublicLinkDTO` |
| `internal/asset/service.go` | Context (shortlinks-access) 442-446 | Domain rules · `Service.GetPublishedLinkVersion` |
| `internal/asset/store.go` | Context (shortlinks-access) 376-400, 1216-1258 | Persistence · `MemoryStore.GetPublishedLinkVersion`, `SQLStore.GetPublishedLinkVersion` |
| `internal/shortlink/service.go` | Context (shortlinks-access) 1-341 | Domain rules · `AssetFinder`, `RedirectResult`, `Service` |
| `internal/shortlink/shortlink_test.go` | Context (shortlinks-access) 1-349 | Go checks · `TestValidateDestination`, `TestMergeUTM`, `TestResolveRedirect` |
| `web/src/lib/go-api.ts` | Context (shortlinks-access) 1225-1334 | Client API · `BackendPublicLink`, `mapPublicLinkToAsset`, `loadGoPublicLink` |
| `web/src/lib/types.ts` | Context (shortlinks-access) 210-241 | Data types · `ShortLinkRedirectMode`, `ShortLinkTheme`, `ShortLinkSettings` |

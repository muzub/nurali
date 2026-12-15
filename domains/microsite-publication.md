# Published microsite delivery, protection and traffic

Publication & access · stage 4 · 22 files · 2916 LOC (2788 primary) · 5 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-access](page-access.md), [microsite-layout-presentation](microsite-layout-presentation.md), [microsite-profile](microsite-profile.md)

## Behavior and critical flows [LOCK]

- Anonymous visitor OR authorized visitor -> resolve active microsite snapshot by slug, require Published. Apply sharing window to every public operation using server time and supplied bounds `start <= now < end`. Invalid dates OR reversed window fail closed. Missing -> 404 NOT_FOUND, inactive OR outside window -> 404 NOT_PUBLISHED. Private, no-store. When sign-in required, verify Google visitor workspace, domains AND member profile before serving. `internal/asset/store.go -> GetPublicMicrosite` `internal/asset/service.go -> micrositeAvailableAt` `internal/platform/http/microsite_access.go -> MicrositeAccessMiddleware`

### Site and block visibility

- GET without required grant -> 200 locked shell, only availability, assetId, type, title, description, slug, version, color, banner, bannerType, locked/protected flags and micro background, secondary, foreground, mode and protection populated. Full GET returns PublicMicrositeDTO directly and records view. No site grant on protected block unlock, counter OR clicks -> 403 MICROSITE_LOCKED. `internal/platform/http/microsite_handler.go -> HandleGetPublicMicrosite` `internal/platform/http/microsite_handler.go -> HandleUnlockBlock` `internal/platform/http/microsite_handler.go -> HandleVisitorCount` `internal/platform/http/microsite_handler.go -> HandlePublicMicrositeClick`
- Copy published micro and layout, remove passwords, keys and hashes. Set protectedKeySet from key OR hash. Protected blocks lose content, text also loses title and file loses URL and library asset ID. Availability from published settings. Overlay current block click counts without mutating snapshot. `internal/asset/store.go -> sanitizePublicMicrositeDTO` `internal/asset/store.go -> projectBlockClicks`
- Site password form -> show or hide input, skip blank OR cooldown, submit raw password. Every five non-rate-limit exceptions -> 60s cooldown and reset five attempts. Server limit when configured = 30/minute per slug + IP. Protected invalid password -> 403 INVALID_PASSWORD. Success -> set grant, return unlocked DTO and record protected view. `web/src/components/micro/micro-renderer.tsx -> MicrositePasswordGate` `internal/platform/http/microsite_handler.go -> HandleUnlockPublicMicrosite`
- Block unlock requires limiter (503 UNAVAILABLE), 10/minute per IP and valid site access. Match active text OR file by ID. Verify hash, legacy plaintext constant-time fallback ONLY when no hash. Mismatch -> 401 INVALID_PASSCODE, missing -> 404 NOT_FOUND. Text -> `{content:string}` falling back to title. File -> `{unlocked:true,libraryAssetId:string,url:string,title:string}` and block cookie when signing configured. `internal/platform/http/microsite_handler.go -> HandleUnlockBlock`
- Grant = Unix expiry + dot + hex HMAC-SHA256, two components, future expiry and constant-time match required. One hour, HttpOnly, SameSite Strict, deployment Secure, path `/api/v1/public/microsites/{slug}`. Site cookie tautan_micro_ + hyphenless asset UUID signs `micro-unlock:v1:{assetId}:{version}:{hash}:{expiry}`. Block cookie tautan_mblk_ + hex first eight bytes SHA256(`{assetId}:{blockId}`) signs `micro-block-unlock:v1:{assetId}:{version}:{blockId}:{hash}:{expiry}`. `internal/platform/http/microsite_handler.go -> microGrantSignature` `internal/platform/http/microsite_handler.go -> validMicrositeGrant` `internal/platform/http/microsite_handler.go -> microBlockGrantCookieName` `internal/platform/http/microsite_handler.go -> microBlockGrantSignature` `internal/platform/http/microsite_handler.go -> validMicrositeBlockGrant` `internal/platform/http/microsite_handler.go -> HandleUnlockPublicMicrosite` `internal/platform/http/microsite_handler.go -> HandleUnlockBlock`
- [INTENTIONAL_RULE] File grant check permits avatar and background and any unlocked active block, poster or slide match. For exclusively locked references require one valid block grant. This check also returns true when there is no locked match. `internal/platform/http/microsite_handler.go -> micrositeFileAuthorized`

### Visits and click races

- Active visitor-counter required, ELSE 404 NOT_FOUND. Configured limiter <=120/minute per asset + IP. Return `{views:int64}` real page views including repeats. Missing traffic service OR failed count -> 503 UNAVAILABLE. Live client refreshes immediately, every 5s and on visibility change, skips hidden or pending, aborts stale request. Loading -> formatted number OR Unavailable. Preview shows placeholder. `internal/platform/http/microsite_handler.go -> HandleVisitorCount` `web/src/components/micro/micro-visitor-counter.tsx -> useVisitorCount` `web/src/components/micro/micro-visitor-counter.tsx -> VisitorCounter`
- Click requires nonempty blockId identifying active block OR `social:{id}` with nonempty legacy destination OR active social item with nonblank URL. Invalid -> 400 INVALID_BLOCK_ID. If limited, 60/minute per slug + block + IP, denied -> 429 RATE_LIMIT_EXCEEDED. SQL rechecks active published snapshot, increments by one per asset + block using atomic upsert, zero affected -> 404 NOT_FOUND. Record real click if available, return `{success:true}`. Editor and preview skip live block tracking. `internal/platform/http/microsite_handler.go -> HandlePublicMicrositeClick` `internal/asset/store.go -> IncrementBlockClick` `web/src/components/micro/micro-renderer.tsx -> MicrositeContent`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /api/v1/public/microsites/{slug}` | route policy | — | — | `internal/platform/http/server.go -> GET /api/v1/public/microsites/{slug}` `internal/platform/http/microsite_handler.go -> HandleGetPublicMicrosite` |
| [LOCK] `GET /api/v1/public/microsites/{slug}/visitor-count` | route policy | — | — | `internal/platform/http/server.go -> GET /api/v1/public/microsites/{slug}/visitor-count` `internal/platform/http/microsite_handler.go -> HandleVisitorCount` |
| [LOCK] `POST /api/v1/public/microsites/{slug}/blocks/{blockId}/unlock` | route policy | {passcode:string} | 200 {unlocked, libraryAssetId, url, title}, 200 {content} | `internal/platform/http/server.go -> POST /api/v1/public/microsites/{slug}/blocks/{blockId}/unlock` `internal/platform/http/microsite_handler.go -> HandleUnlockBlock` |
| [LOCK] `POST /api/v1/public/microsites/{slug}/unlock` | route policy | unlockMicrositeRequest | — | `internal/platform/http/server.go -> POST /api/v1/public/microsites/{slug}/unlock` `internal/platform/http/microsite_handler.go -> HandleUnlockPublicMicrosite` |
| [LOCK] `POST /api/v1/public/microsites/{slug}/clicks` | route policy | blockClickRequest | — | `internal/platform/http/server.go -> POST /api/v1/public/microsites/{slug}/clicks` `internal/platform/http/microsite_handler.go -> HandlePublicMicrositeClick` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetPublicMicrosite | 400 `INVALID_SLUG` — Slug is required<br>404 `NOT_FOUND` — Microsite not found<br>404 `NOT_PUBLISHED` — Microsite is not published or inactive<br>500 `INTERNAL_ERROR` — Failed to load microsite | `internal/platform/http/microsite_handler.go -> HandleGetPublicMicrosite` |
| HandleVisitorCount | 404 `NOT_FOUND` — Microsite not available<br>403 `MICROSITE_LOCKED` — Unlock this microsite first<br>404 `NOT_FOUND` — Visitor counter not published<br>429 `RATE_LIMITED` — Please try again later<br>503 `UNAVAILABLE` — Visit count is temporarily unavailable | `internal/platform/http/microsite_handler.go -> HandleVisitorCount` |
| HandleUnlockBlock | 503 `UNAVAILABLE` — Unlock is unavailable<br>429 `RATE_LIMITED` — Too many unlock attempts<br>404 `NOT_FOUND` — Microsite not found<br>403 `MICROSITE_LOCKED` — Unlock this microsite first<br>400 `INVALID_BODY` — Invalid unlock request<br>401 `INVALID_PASSCODE` — Incorrect passcode<br>404 `NOT_FOUND` — Protected block not found | `internal/platform/http/microsite_handler.go -> HandleUnlockBlock` |
| HandleUnlockPublicMicrosite | 400 `INVALID_SLUG` — Slug is required<br>429 `RATE_LIMITED` — Please wait before trying again<br>400 `INVALID_BODY` — Invalid request body<br>404 `NOT_FOUND` — Microsite not found<br>404 `NOT_PUBLISHED` — Microsite is not published or inactive<br>500 `INTERNAL_ERROR` — Failed to load microsite<br>403 `INVALID_PASSWORD` — The password is incorrect | `internal/platform/http/microsite_handler.go -> HandleUnlockPublicMicrosite` |
| HandlePublicMicrositeClick | 400 `INVALID_SLUG` — Slug is required<br>400 `INVALID_JSON` — Invalid request payload<br>400 `MISSING_BLOCK_ID` — Block ID is required<br>404 `NOT_FOUND` — Microsite not found<br>403 `MICROSITE_LOCKED` — Unlock this microsite before interacting<br>400 `INVALID_BLOCK_ID` — Block ID not found or inactive in microsite<br>500 `INTERNAL_ERROR` — Rate limit check failed<br>429 `RATE_LIMIT_EXCEEDED` — rate limit exceeded<br>500 `INTERNAL_ERROR` — Failed to record block click | `internal/platform/http/microsite_handler.go -> HandlePublicMicrositeClick` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `MicroSlide` `{id:string, mediaId?:string, libraryAssetId?:string, url?:string, alt?:string, caption?:string}` `internal/asset/model.go -> MicroSlide`
- `MicroBlock` `{id:string, type:string, title:string, subtitle?:string, url:string, openInNewTab?:boolean or null, active:boolean, clicks:int64, icon?:string, mediaId?:string, libraryAssetId?:string, posterMediaId?:string, posterLibraryAssetId?:string, slides?:MicroSlide[], autoplay?:boolean or null, intervalMs?:int, targetAt?:string, endedText?:string, mapQuery?:string, mapLabel?:string, address?:string, style?:string, bold?:boolean, italic?:boolean, align?:string, font?:string, fontSize?:string, color?:string, content?:string, spoiler?:boolean, spoilerLabel?:string, buttonColor?:string, protectedKey?:string, protectedKeyHash?:string, protectedKeySet?:boolean, catalogGroup?:string, catalogNumber?:string, catalogAliases?:string[], catalogBadge?:string, thumbnailUrl?:string, sectionId?:string, gridSpan?:string, slot?:string, headingLevel?:int}` `internal/asset/model.go -> MicroBlock`
- `MicrositeAvailability` `{startAt?:string, endAt?:string}` `internal/asset/model.go -> MicrositeAvailability`
- `PublicMicrositeDTO` `{availability:MicrositeAvailability, assetId:UUID, type:AssetType, title:string, description:string, slug:string, version:int, color:string, banner:string, bannerType:string, locked?:boolean, protected:boolean, requireUiSignIn?:boolean, googleAllowedDomains?:string, micro:MicroDesign}` `internal/asset/model.go -> PublicMicrositeDTO`
- `unlockMicrositeRequest` `{password:string}` `internal/platform/http/microsite_handler.go -> unlockMicrositeRequest`
- `blockClickRequest` `{blockId:string}` `internal/platform/http/microsite_handler.go -> blockClickRequest`

## Acceptance scenarios

- [LOCK] [MICROSITE-PUBLICATION-001](../fixtures/microsite-publication.json) · Opening instant · `internal/asset/service.go -> micrositeAvailableAt`
  - Given `{"now":"2026-01-01T00:00:00Z"}`
  - When `{"startAt":"2026-01-01T00:00:00Z"}`
  - Then `available` · result `{"visible":true}` · effects `[]`
- [LOCK] [MICROSITE-PUBLICATION-002](../fixtures/microsite-publication.json) · Closing instant · `internal/asset/service.go -> micrositeAvailableAt`
  - Given `{"now":"2026-01-01T00:00:00Z"}`
  - When `{"endAt":"2026-01-01T00:00:00Z"}`
  - Then `closed` · result `{"visible":false}` · effects `[]`
- [LOCK] [MICROSITE-PUBLICATION-003](../fixtures/microsite-publication.json) · Locked landing · `internal/platform/http/microsite_handler.go -> HandleGetPublicMicrosite`
  - Given `{"protected":true,"grant":false}`
  - When `{"method":"GET"}`
  - Then `200` · result `{"locked":true,"protected":true}` · effects `[]`
- [LOCK] [MICROSITE-PUBLICATION-004](../fixtures/microsite-publication.json) · Locked counter · `internal/platform/http/microsite_handler.go -> HandleVisitorCount`
  - Given `{"protected":true,"grant":false}`
  - When `{"operation":"visitor-count"}`
  - Then `403` · result `{"code":"MICROSITE_LOCKED"}` · effects `[]`
- [LOCK] [MICROSITE-PUBLICATION-005](../fixtures/microsite-publication.json) · Wrong block passcode · `internal/platform/http/microsite_handler.go -> HandleUnlockBlock`
  - Given `{"siteAccess":true,"type":"text","active":true}`
  - When `{"matches":false}`
  - Then `401` · result `{"code":"INVALID_PASSCODE"}` · effects `[]`
- [LOCK] [MICROSITE-PUBLICATION-006](../fixtures/microsite-publication.json) · Inactive block · `internal/platform/http/microsite_handler.go -> HandlePublicMicrositeClick`
  - Given `{"grant":true,"active":false}`
  - When `{"blockId":"sample"}`
  - Then `400` · result `{"code":"INVALID_BLOCK_ID"}` · effects `[]`
- [LOCK] [MICROSITE-PUBLICATION-007](../fixtures/microsite-publication.json) · Old grant after republish · `internal/platform/http/microsite_handler.go -> validMicrositeGrant`
  - Given `{"version":6,"protected":true}`
  - When `{"signedVersion":5}`
  - Then `deny` · result `{"granted":false}` · effects `[]`
- [LOCK] [MICROSITE-PUBLICATION-008](../fixtures/microsite-publication.json) · Active counter · `internal/platform/http/microsite_handler.go -> HandleVisitorCount`
  - Given `{"enabled":true,"protected":false,"realViews":8}`
  - When `{"operation":"visitor-count"}`
  - Then `200` · result `{"views":8}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2421-2503, 5159-5200 · Context (microsite-blocks) 4966-5032 | API schema · `/api/v1/public/microsites/{slug}`, `/api/v1/public/microsites/{slug}/visitor-count`, `/api/v1/public/microsites/{slug}/clicks` |
| `internal/asset/microsite_availability_test.go` | Primary 1-87 | Go checks · `TestMicrositeAvailabilityMemory`, `TestMicrositeAvailabilityPostgres`, `TestMicrositeAvailabilityBoundaries` |
| `internal/asset/model.go` | Primary 624-651 · Context (microsite-blocks) 306-366 | Domain rules · `MicrositeAvailability`, `PublicMicrositeDTO`, `MicroSlide` |
| `internal/asset/service.go` | Primary 447-482 | Domain rules · `Service.GetPublicMicrosite`, `micrositeAvailableAt`, `Service.IncrementBlockClick` |
| `internal/asset/store.go` | Primary 401-448, 566-611, 1259-1353 | Persistence · `MemoryStore.GetPublicMicrosite`, `MemoryStore.IncrementBlockClick`, `sanitizePublicMicrositeDTO` |
| `internal/platform/http/microsite_access.go` | Primary 1-68 | HTTP handling · `publicMicrositeContextKeyType`, `GetPublicMicrositeFromContext`, `MicrositeAccessMiddleware` |
| `internal/platform/http/microsite_availability_test.go` | Primary 1-143 | Go checks · `TestMicrositePasswordRotationAndGrantScope`, `TestMicrositeScheduleGatesAllPublicOperations`, `scheduleAllowLimiter` |
| `internal/platform/http/microsite_handler.go` | Primary 1-540 | HTTP handling · `MicrositeHandler`, `MicrositeHandler.HandleUnlockBlock`, `NewMicrositeHandler` |
| `internal/platform/http/microsite_handler_test.go` | Primary 1-305 | Go checks · `TestMicrositeHandler_ClickValidation`, `TestMicrositeHandler_PasswordProtection` |
| `internal/platform/http/server.go` | Primary 411-418 | HTTP handling · `GET /api/v1/public/microsites/{slug}`, `GET /api/v1/public/microsites/{slug}/visitor-count`, `POST /api/v1/public/microsites/{slug}/blocks/{blockId}/unlock` |
| `migrations/000001_initial_schema.up.sql` | Primary 607-618 | Schema change · `microsite_block_clicks` |
| `web/src/components/micro/micro-renderer.tsx` | Primary 504-1066 | Screen · `MicrositeContent`, `MicrositeDraft`, `MicrositePublic` |
| `web/src/components/micro/micro-visitor-counter.tsx` | Primary 1-44 | User actions · `useVisitorCount`, `VisitorCounter`, `refresh` |
| `web/src/lib/go-api.ts` | Primary 1335-1340, 1369-1437, 1485-1490 | Client API · `loadGoMicrositeVisitorCount`, `loadGoPublicMicrositeResult`, `loadGoPublicMicrosite` |
| `web/src/lib/microsite-url.ts` | Primary 1-21 | Client rules · `editorialDigestSampleURL`, `micrositeMediaURL`, `safeMicrositeUrl` |
| `web/tests/backend/microsite-access-2310.spec.ts` | Primary 1-135 | Browser scenarios · `schedule UI stores a timezone-aware instant and keeps future content unavailable`, `password survives save/reload, gates media and visits, and old grants fail after republish`, `a published window closes an already open visitor page and rejects direct access` |
| `web/tests/backend/microsite-hardening-2310.spec.ts` | Primary 1-142 | Browser scenarios · `Passcode protected text block configures inline without prompt and unlocks for visitor`, `Ultra-compact 320px viewport renders with zero horizontal overflow`, `blocks` |
| `web/tests/backend/microsite-protection-combination.spec.ts` | Primary 1-13 | Browser scenarios · `page password combines with protected text and visitor counter`, `blocks`, `add` |
| `web/tests/backend/microsite-share-2310.spec.ts` | Primary 1-91 | Browser scenarios · `downloaded microsite PNG and rendered SVG scan to the shared public page`, `a scanned QR keeps password and unpublish restrictions`, `scan` |
| `web/tests/backend/public-routes-delta-audit.spec.ts` | Primary 1-62 | Browser scenarios · `public route fixtures (#041/#042)`, `#041 published microsite renders for anonymous visitors`, `captureDir` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 200-211, 429-501 | Browser scenarios · `public portal uses only the published snapshot and respects deactivation`, `microsite publish waits for an autosave already in flight`, `page template ${template.id} provisions datasets and option lists before publish` |
| `web/tests/microsite-url.test.ts` | Primary 1-10 | Client checks · `microsite email and internal destinations remain usable without enabling unsafe schemes` |

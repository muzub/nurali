# Short link authoring and access

Short links (pilot) · stage 1 · 23 files · 2859 LOC (2487 primary) · 0 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-catalog](page-catalog.md)

## Purpose and actors

- [LOCK] Workspace operators create short links, edit destinations and choose access conditions. Anonymous visitors read the published projection and can verify a password without consuming a click. `internal/platform/http/server.go -> PermCreate` `web/src/views/short-links.tsx -> ShortLinkEditor` `internal/platform/http/redirect_handler.go -> HandleUnlockLink`

## Interfaces and access

- [LOCK] This feature contributes Link to the shared authenticated asset API. Create `POST /api/v1/assets` with operator CSRF, `{projectId?:uuid,type:"link",title:string,slug?:string,initialDraft?:{link:Partial<Link>}}` -> 201 `{asset:Asset,draft:Draft}`. `GET /api/v1/assets/{id}` UUID -> 200 same detail. Shared catalog envelope, optional metadata, deletion and errors defined in [Asset catalog](page-catalog.md). Unauthenticated -> 401 UNAUTHORIZED, no create or inaccessible project -> 403 FORBIDDEN. `internal/platform/http/server.go -> PermCreate` `web/tests/backend/short-link-permission-matrix.spec.ts -> initialDraft` `web/tests/backend/short-link-roles.spec.ts -> otherProject`
- [LOCK] Assigned custom roles have independent create, edit (`PUT /api/v1/assets/{id}/draft` with revision and link), publish (`POST /api/v1/assets/{id}/publish`) permissions. Publish-only can publish existing settings. Save-only leaves Draft. Analyst, field staff and responses-only cannot publish or deactivate (403), content editor cannot publish or deactivate another owner's link. Admin has wider project scope. `web/tests/backend/short-link-permission-matrix.spec.ts -> expectedRevision` `web/tests/backend/short-link-permission-matrix.spec.ts -> publish` `web/tests/backend/short-link-edit-only.spec.ts -> publish` `web/tests/backend/short-link-roles.spec.ts -> content_editor`
- [REDESIGN_CANDIDATE] Internal access calls `GetPublicLink(slug:string) -> PublicLink`, `ResolveRedirect(slug:string,clientPassword:string) -> RedirectResult` and `FollowLink(slug:string,password:string,incoming:map<string,string[]>) -> RedirectResult` return errors instead of results on rejection. RedirectResult `{TargetURL:string,AssetID:uuid,WorkspaceID:uuid,ProjectID:uuid?,StatusCode:int,RedirectMode:string,DelaySeconds:int,OpenInNewTab:bool,CustomTitle:string,CustomMessage:string,ButtonLabel:string,NoticeText:string,ThemeColor:string,ShowBranding:bool,FallbackURL:string,Version:int,PassQuery:bool,IsFallback:bool,IsProtected:bool}`. Project nil for zero UUID. `internal/shortlink/service.go -> RedirectResult` `internal/shortlink/service.go -> Service.ResolveRedirect` `internal/shortlink/service.go -> Service.FollowLink`

## Data shapes and public contract

- [LOCK] Link settings `{target:string,protected:bool,password?:string,passwordSet:bool,expires?:string,utm?:map<string,string>,redirectMode?:string,delaySeconds?:int,statusCode?:int,openInNewTab?:bool,customTitle?:string,customMessage?:string,buttonLabel?:string,noticeText?:string,themeColor?:string,showBranding?:bool?,fallbackUrl?:string,maxClicks?:int,passQuery?:bool?,ogTitle?:string,ogDesc?:string}`. Keys required unless name ends `?`, nullable IF type ends `?`. Hash NEVER serialized. `internal/asset/model.go -> ShortLinkSettings`
- [LOCK] Mode timer (default), instant or manual. Timer delay <=0 -> 5 seconds. Invalid status -> 302. Empty theme -> feb-slate. Nil showBranding or passQuery -> true. New tab defaults false, click limit <=0 unlimited. Supported UI colors feb-slate, feb-gold, ocean-blue, emerald, violet. `internal/shortlink/service.go -> Service.ResolveRedirect` `internal/asset/shortlink_policy.go -> CheckLinkLifecycle` `web/src/lib/types.ts -> ShortLinkTheme`
- [LOCK] PublicLink `{assetId:uuid,type:"link",title:string,description:string,slug:string,version:int,available:bool,unavailableReason?:string,target?:string,protected:bool,passwordSet:bool,expires?:string,redirectMode:string,delaySeconds:int,statusCode:301|302|307,openInNewTab:bool,customTitle?:string,customMessage?:string,buttonLabel?:string,noticeText?:string,themeColor?:string,showBranding:bool,fallbackUrl?:string,maxClicks?:int,passQuery?:bool,ogTitle?:string,ogDesc?:string}`. No workspace/project IDs, password, hash or raw UTM map on wire. `internal/asset/model.go -> PublicLinkDTO` `internal/shortlink/service.go -> Service.GetPublicLink`
- [LOCK] Anonymous, no-store, required string path segments. `GET /api/v1/public/links/{slug}` -> 200 PublicLink even IF unavailable. `GET /s/{code}` or `GET /r/{slug}` -> 200 HTML interstitial IF available AND (non-instant OR protected OR new tab), ELSE follow -> 301/302/307 Location or error. Query `map<string,string[]>` is attribution, NEVER password authorization. `internal/platform/http/server.go -> HandleRedirect` `internal/platform/http/redirect_handler.go -> HandleRedirect` `internal/platform/http/redirect_handler.go -> HandleGetPublicLink`
- [LOCK] `POST /api/v1/public/links/{slug}/unlock` JSON `{password:string}` -> 200 `{unlocked:true}`, checks only. `POST /api/v1/public/links/{slug}/resolve` same body + optional query -> 200 `{targetUrl:string,fallback:bool}` after follow. Omitted password decodes as empty. Decode up to 4096 bytes, error 400 INVALID_JSON. Optional limiter failure -> 503 SERVICE_UNAVAILABLE, denial -> 429 RATE_LIMITED. `internal/platform/http/server.go -> HandleResolveLink` `internal/platform/http/redirect_handler.go -> HandleUnlockLink` `internal/platform/http/redirect_handler.go -> HandleResolveLink` `internal/platform/http/redirect_handler.go -> readPassword`
- [LOCK] Errors `{code:string,message:string,request_id:string,field_errors?:map<string,string>}`. Lookup failure, missing public link or blank slug -> 404 NOT_FOUND. For resolution without successful fallback, inactive/version changed -> 410 LINK_UNAVAILABLE, invalid/reached expiry -> 410 LINK_EXPIRED, exhausted -> 410 LINK_LIMIT_REACHED, empty/malformed/unsafe target -> 422 UNSAFE_URL, missing or incorrect password -> 401 INVALID_PASSWORD, other failures -> 500 REDIRECT_ERROR. `internal/platform/http/redirect_handler.go -> linkError` `internal/shortlink/service.go -> Service.ResolveRedirect` [Error envelope](../SYSTEM_CONTRACT.md)

## Editor and critical flows

1. [LOCK] Creation requires canStart, nonblank destination and no create in progress. Normalize URL on blur/submit, adding HTTPS to bare hosts. Reject invalid URL inline, clear error on edit. Optional title and slug. Enable password and UTM configuration after creation. Server slug check is trimmed 3..64 lowercase ASCII letters/digits separated by single hyphens. `web/src/components/create-asset.tsx -> ShortLinkCreation` `web/tests/short-links-creation.test.ts -> safeUrl` `internal/asset/validator.go -> ValidateSlug`
2. [REDESIGN_CANDIDATE] Open project-scoped link by current or previous ID, replace provisional ID, load missing details and ignore cancelled result. Edit target/title/slug, timer (1..30 control), instant/manual, status, new tab, splash headline/Markdown/button/notice, theme and branding with live preview, password, expiry, fallback, click cap (min 0), query toggle and source/medium/campaign/term/content. Turning protection off clears password and passwordSet. Empty password can retain an existing one. `web/src/views/short-links.tsx -> ShortLinkDialog` `web/src/views/short-links.tsx -> ShortLinkEditor` `web/src/views/short-links.tsx -> THEME_OPTIONS`
- [LOCK] Save only IF canEdit AND neither saving nor restoring. Publish button additionally requires publish permission. No duplicate submission. Closing while busy ignored, changed or failed/conflicted save -> confirm discard of local input. Existing server recovery remains. Restoring refreshes title, slug and settings, clears errors. `web/src/views/short-links.tsx -> ShortLinkEditor` `web/src/views/short-links.tsx -> ShortLinkDialog` `web/tests/backend/audit-ui-2611.spec.ts -> canSave`

```text
target = safeUrl(input)
IF invalid target OR empty slugify(slug) -> reject
IF protected AND NOT passwordSet AND password length < 4 -> reject
IF expires AND parsed time <= simulated now -> reject
IF nonempty fallback AND NOT safeUrl(fallback) -> reject
title = trim(title) OR target.hostname
normalize slug, fallback and delay (number OR 5)
update local asset, set Draft for Save Draft, abort IF refused
publish OR flush explicit draft
IF failure -> retain editor input and show retry guidance
ELSE close, show success, open distribution ONLY IF published AND saved ID found
always release save guard
```

3. [LOCK] Read a version -> check lifecycle -> validate destination -> verify protection -> merge UTM. PostgreSQL selects active revision by exact published slug on non-deleted link, status Published OR Inactive. Memory clones the active version. A draft-only URL cannot resolve. `internal/asset/store.go -> SQLStore.GetPublishedLinkVersion` `internal/asset/store.go -> MemoryStore.GetPublishedLinkVersion` `internal/shortlink/service.go -> Service.ResolveRedirect` `internal/shortlink/service.go -> Service.GetPublicLink` `internal/asset/shortlink_policy.go -> CheckLinkLifecycle`

```text
IF status != Published -> unavailable
ELSE IF expires != "" AND (invalid RFC3339 OR UTC now >= expires) -> expired
ELSE IF maxClicks > 0 AND asset.clicks >= maxClicks -> exhausted
ELSE trim and parse target, require HTTP OR HTTPS, host AND no user info
public read -> available iff no error, reason = first error text
  target emitted ONLY IF available AND NOT protected
  include fallback ONLY IF separately valid, even for protected links
resolve protected -> require stored hash AND nonblank password, then verify original password
  absent hash or input -> ErrPasswordRequired, mismatch -> ErrInvalidPassword
merge -> skip blank trimmed values, prefix utm_ UNLESS already prefixed case-insensitively
  retain key spelling, only add IF exact key absent, encode, revert to original on merge failure
```

- [INTENTIONAL_RULE] Reads and unlocks NEVER reserve quota. Follow must consume against the resolved version before forwarding. Lifecycle failures may use a valid fallback without a click. `internal/shortlink/service.go -> Service.FollowLink` `internal/asset/shortlink_policy.go -> SQLStore.ConsumeLinkClick` `internal/platform/http/redirect_handler.go -> HandleUnlockLink`
- [REDESIGN_CANDIDATE] Public client maps version to revision and keeps serverManaged true, status Published, availability separately, empty password, owner and project, missing target -> empty, passwordSet defaults protected. Fetch failure or missing slug -> null. `web/src/lib/go-api.ts -> mapPublicLinkToAsset` `web/src/lib/go-api.ts -> loadGoPublicLink`

- [LOCK] Draft copies link settings without clamping delaySeconds or maxClicks. Only password, passwordHash and passwordSet are replaced. `internal/asset/service.go -> prepareDraft`
- [LOCK] For timer redirects, delaySeconds <= 0 resolves to 5 seconds. `internal/shortlink/service.go -> Service.ResolveRedirect`
- [LOCK] IF protection disabled, clear hash. ELSE hash any nonempty submitted string without trimming or minimum length beyond nonempty. Empty submission -> reuse previous hash, ELSE hash previous nonempty plaintext, ELSE ErrProtectedPasswordRequired. `internal/asset/service.go -> updateProtectedPassword`
- [LOCK] Hash SHA-256 of the versioned prefix plus the supplied string with bcrypt cost 12. No additional length check. `internal/asset/password.go -> HashProtectedPassword`

## Owner decisions

- [LEGACY_QUIRK] Editor preview overwrites matching utm_ parameters. Server preserves destination keys. `web/src/lib/helpers.ts -> targetWithUtm` `internal/shortlink/service.go -> MergeUTM`
- [LEGACY_QUIRK] Public title and description use current asset fields alongside published slug and link settings. Decide whether metadata should also be frozen. `internal/asset/store.go -> SQLStore.GetPublishedLinkVersion` `internal/shortlink/service.go -> Service.GetPublicLink`

## Acceptance scenarios

- [LOCK] [SHORTLINKS-ACCESS-001](../fixtures/shortlinks-access.json) · Normalize missing scheme before creation · `web/src/components/create-asset.tsx -> ShortLinkCreation`
  - Given `{"canStart":true,"creating":false}`
  - When `{"targetUrl":"docs.example.test/alpha","title":"","slug":""}`
  - Then `create` · result `{"targetUrl":"https://docs.example.test/alpha"}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-002](../fixtures/shortlinks-access.json) · New protected link rejects three characters · `web/src/views/short-links.tsx -> ShortLinkEditor`
  - Given `{"editable":true,"passwordSet":false}`
  - When `{"target":"https://example.test","slug":"abc","protected":true,"password":"xyz"}`
  - Then `blocked` · result `{"error":"Use a password with at least 4 characters."}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-003](../fixtures/shortlinks-access.json) · Expiry equal to application clock is rejected · `web/src/views/short-links.tsx -> ShortLinkEditor`
  - Given `{"editable":true,"clock":"2031-01-01T00:00:00Z"}`
  - When `{"slug":"abc","target":"https://example.test","expires":"2031-01-01T00:00:00Z"}`
  - Then `blocked` · result `{"error":"Choose an expiration date after the simulated application time."}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-004](../fixtures/shortlinks-access.json) · Edit-only role cannot publish · `web/src/views/short-links.tsx -> ShortLinkEditor`
  - Given `{"canEdit":true,"canPublish":false,"busy":false,"recoveryBusy":false}`
  - When `{"open":"link"}`
  - Then `render` · result `{"saveDraftEnabled":true,"publishEnabled":false}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-005](../fixtures/shortlinks-access.json) · Keep existing attribution and skip blank values · `internal/shortlink/service.go -> MergeUTM`
  - Given `{}`
  - When `{"target":"https://example.test/?utm_source=wire","utm":{"source":"other","utm_term":" two words ","content":" "}}`
  - Then `merged` · result `{"target":"https://example.test/?utm_source=wire&utm_term=two+words"}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-006](../fixtures/shortlinks-access.json) · Reject embedded user info · `internal/shortlink/service.go -> ValidateDestination`
  - Given `{}`
  - When `{"target":"https://user@example.test/path"}`
  - Then `ErrInvalidDestination` · result `{"message":"invalid destination URL: missing host"}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-007](../fixtures/shortlinks-access.json) · Protected publication omits its destination · `internal/shortlink/service.go -> Service.GetPublicLink`
  - Given `{"status":"Published","active":true,"protected":true,"passwordSet":true,"target":"https://example.test/","traffic":false}`
  - When `{"slug":"abc"}`
  - Then `200` · result `{"available":true,"protected":true,"passwordSet":true,"omitted":["target","password","workspaceId","projectId"]}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-008](../fixtures/shortlinks-access.json) · Inactive link remains inspectable without target · `internal/shortlink/service.go -> Service.GetPublicLink`
  - Given `{"status":"Inactive","active":true,"traffic":false,"fallbackUrl":"https://example.test/closed"}`
  - When `{"slug":"abc"}`
  - Then `200` · result `{"available":false,"unavailableReason":"short link is inactive or its published version changed","fallbackUrl":"https://example.test/closed","omitted":["target"]}` · effects `[]`
- [LOCK] [SHORTLINKS-ACCESS-009](../fixtures/shortlinks-access.json) · Unlock verifies without spending quota · `internal/platform/http/redirect_handler.go -> HandleUnlockLink`
  - Given `{"available":true,"protected":true,"matches":true,"clicks":4}`
  - When `{"slug":"abc","password":"sample-match"}`
  - Then `200` · result `{"unlocked":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2331-2420 | API schema · `/s/{code}`, `/r/{slug}`, `/api/v1/public/links/{slug}/unlock` |
| `internal/asset/model.go` | Primary 481-512, 652-682 · Context (page-catalog) 1-27, 513-536 | Domain rules · `ShortLinkSettings`, `PublicLinkDTO`, `AssetType` |
| `internal/asset/service.go` | Primary 442-446 | Domain rules · `Service.GetPublishedLinkVersion` |
| `internal/asset/store.go` | Primary 376-400, 1216-1258 | Persistence · `MemoryStore.GetPublishedLinkVersion`, `SQLStore.GetPublishedLinkVersion` |
| `internal/platform/db/shortlink_integration_test.go` | Primary 1-101 | Go checks · `TestPostgresShortlinkQuotaAndScopedTraffic` |
| `internal/shortlink/service.go` | Primary 1-341 | Domain rules · `AssetFinder`, `RedirectResult`, `Service` |
| `internal/shortlink/shortlink_test.go` | Primary 1-349 | Go checks · `TestValidateDestination`, `TestMergeUTM`, `TestResolveRedirect` |
| `web/src/components/create-asset.tsx` | Primary 685-789 | User actions · `ShortLinkCreation`, `handleSubmit` |
| `web/src/lib/go-api.ts` | Primary 1225-1334 | Client API · `BackendPublicLink`, `mapPublicLinkToAsset`, `loadGoPublicLink` |
| `web/src/lib/helpers.ts` | Primary 128-131 | Client rules · `targetWithUtm`, `url` |
| `web/src/lib/types.ts` | Primary 210-241 | Data types · `ShortLinkRedirectMode`, `ShortLinkTheme`, `ShortLinkSettings` |
| `web/src/views/short-links.tsx` | Primary 1-771 | Screen · `ShortLinkDialog`, `ShortLinkEditor`, `THEME_OPTIONS` |
| `web/tests/backend/audit-ui-2611.spec.ts` | Primary 190-224 | Browser scenarios · `#027 Short Link shows saving only after an explicit save`, `releaseSave`, `canSave` |
| `web/tests/backend/short-link-comprehensive.spec.ts` | Primary 1-90, 156-240 | Browser scenarios · `Short Links Comprehensive Browser Suite` |
| `web/tests/backend/short-link-edit-only.spec.ts` | Primary 1-6 | Browser scenarios · `custom create-and-edit role without publish can save only drafts` |
| `web/tests/backend/short-link-permission-matrix.spec.ts` | Primary 1-12 | Browser scenarios · `all create edit publish permission combinations enforce short link settings` |
| `web/tests/backend/short-link-recovery.spec.ts` | Primary 1-11 | Browser scenarios · `short link failed save recovers after reload and refreshes the actual editor inputs` |
| `web/tests/backend/short-link-roles.spec.ts` | Primary 1-18 | Browser scenarios · `Short Links enforce built-in and custom role permissions and project ownership`, `make` |
| `web/tests/short-links-creation.test.ts` | Primary 1-191 | Client checks · `Short Link Creation & Dialog Lifecycle`, `SL-01: safeUrl normalizes target URLs and prepends https if missing`, `SL-02: slugify produces clean URL slugs for short links` |
| `internal/asset/shortlink_policy.go` | Context (shortlinks-forwarding) 1-89 | Domain rules · `CheckLinkLifecycle`, `MemoryStore.ConsumeLinkClick`, `SQLStore.ConsumeLinkClick` |
| `internal/asset/validator.go` | Context (page-catalog) 1-62, 295-311 | Domain rules · `ValidateSlug`, `ValidateAsset`, `slugRegex` |
| `internal/platform/http/redirect_handler.go` | Context (shortlinks-forwarding) 1-141 | HTTP handling · `RedirectHandler`, `NewRedirectHandler`, `RedirectHandler.SetRateLimiter` |
| `internal/platform/http/server.go` | Context (page-catalog) 286-289 · Context (shortlinks-forwarding) 471-478 | HTTP handling · `GET /api/v1/assets`, `POST /api/v1/assets`, `DELETE /api/v1/assets/{id}` |

# Microsite builder, responsive rendering and public interaction

Microsite authoring · stage 4 · 11 files · 2575 LOC (2392 primary) · 0 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [microsite-layout-gallery](microsite-layout-gallery.md), [microsite-design](microsite-design.md), [microsite-block-order](microsite-block-order.md)

## Behavior and critical flows [LOCK]

- Author opens microsite by ID or previous ID. Rewrite stale route to current ID. Refresh backend details outside demo. Missing asset OR outside project scope -> Microsite not available, return to list. canEdit controls changes. Content/layout/design/settings tabs, mobile edit/preview switch, mobile/tablet/desktop preview. Defaults content, edit, mobile. Preview click -> select content card and scroll. Readiness fix -> edit, focus content card if given ELSE open requested settings/layout or content. `web/src/views/microsite-builder.tsx -> MicrositeBuilder`
- Random design respects workspace randomSvg, offers Undo for six seconds using latest design. Share -> copy local public URL, warn for drafts, offer manual copy on clipboard error. Publish enabled ONLY IF editable AND publish permission AND idle. Check private library references -> IF any require confirmation, cancel stops. Submit -> busy, on success find saved asset by current or previous ID and open distribution. Always close confirmation and clear busy. `web/src/views/microsite-builder.tsx -> MicrositeBuilder`
- Concurrent blank creations must yield distinct IDs AND public slugs. Published gallery preserves reorder and removal. For slides 1,2,3 move third left twice, remove last -> 3,1 survives reload and publication. `web/tests/backend/microsite-create-concurrency.spec.ts -> ids` `web/tests/backend/microsite-gallery-order.spec.ts -> card`

### Public contracts

- Base `/api/v1/public/microsites/{slug}`. GET base and POST /unlock `{password:string}` return `{assetId:string,title:string,description:string,slug:string,version:number,micro:MicroDesign,availability?:{startAt?:string,endAt?:string},locked?:boolean,protected?:boolean,requireUiSignIn?:boolean}`. Missing assetId OR micro -> not_found on load, null on unlock. Status Published, revision=version, blank missing times. Merge micro over defaults, blocks=[], socials={} if absent. Top-level protected/requireUiSignIn take precedence. Unlock sets locked=false. `internal/platform/http/server.go -> HandleGetPublicMicrosite` `web/src/lib/go-api.ts -> loadGoPublicMicrositeResult` `web/src/lib/go-api.ts -> unlockGoPublicMicrosite`
- 401 UI_SIGN_IN_REQUIRED -> explain Universitas Indonesia account restriction, Google button and sender assistance. 503 UI_SIGN_IN_UNAVAILABLE -> explain outage, hide Google button. GET /visitor-count returns `{views:number}` requiring nonnegative safe integer ELSE Invalid visit count. POST /blocks/{blockId}/unlock registered separately. `web/tests/backend/ui-ux-2611.spec.ts -> url` `internal/platform/http/server.go -> HandleVisitorCount` `web/src/lib/go-api.ts -> loadGoMicrositeVisitorCount` `internal/platform/http/server.go -> HandleUnlockBlock`
- POST /clicks `{blockId:string}` keepalive for public block and social:<id> clicks. Anonymous valid clicks update metrics including concurrent events. Unknown block OR missing social -> 400. `internal/platform/http/server.go -> HandlePublicMicrositeClick` `web/src/lib/go-api.ts -> recordGoMicrositeClick` `web/tests/backend/master-regressions.spec.ts -> concurrent` `web/tests/backend/master-regressions.spec.ts -> popup`

- [LOCK] POST /api/v1/public/microsites/{slug}/blocks/{blockId}/unlock. `internal/platform/http/server.go -> NewServer`
- [LOCK] Cache-Control private, no-store. In order, missing limiter -> 503 UNAVAILABLE, IP limit of 10/minute exceeded OR limiter error -> 429 RATE_LIMITED, page lookup failure -> 404 NOT_FOUND, failed page grant -> 403 MICROSITE_LOCKED, failure decoding {passcode:string} -> 400 INVALID_BODY, no active matching text OR file block -> 404 NOT_FOUND, failed passcode check -> 401 INVALID_PASSCODE. `internal/platform/http/microsite_handler.go -> MicrositeHandler.HandleUnlockBlock` [INTENTIONAL_RULE] Verify against the protected hash. ONLY IF hash empty AND historical key nonempty compare supplied and historical key bytes in constant time. `internal/platform/http/microsite_handler.go -> MicrositeHandler.HandleUnlockBlock`
- [LOCK] Text -> 200 {content:string} using title IF content empty. File -> 200 {unlocked:true, libraryAssetId:string, url:string, title:string}. ONLY IF signing configured, set a 3600-second HttpOnly SameSite=Strict grant cookie scoped to /api/v1/public/microsites/{slug}, Secure per deployment, bound to asset, version, block, hash and expiry. `internal/platform/http/microsite_handler.go -> MicrositeHandler.HandleUnlockBlock`

### Layout resolution and navigation

- No resolved layout -> no layout content. Render profile and search fallbacks before ordered sections, unplaced rows afterward, then social fallback and branding unless showBranding=false. Profile title claims H1 by default. Otherwise first eligible level-one text claims H1. IF title hidden AND no active level-one text -> hidden H1. Editor exposes empty-section placeholders. `web/src/components/micro/micro-layout-section.tsx -> LayoutContent`
- Render options `{variant?:row|card|cta|inline,sectionAlign?:left|center,allowH1?:boolean,eagerMedia?:boolean,fullWidth?:boolean,showThumb?:boolean,wrapperClassName?:string}`. Default links hero or band -> cta, grid -> card, footer -> inline, other -> row. Nonlinks row. Grid full width IF explicit full OR text/divider/countdown/map/visitor-counter. Hero separates first image/video/slider, vcard hero permits visitor-only contact download. Split defaults 50-50. Tone base and left alignment defaults. `web/src/components/micro/micro-layout-section.tsx -> RenderBlockOptions` `web/src/components/micro/micro-layout-section.tsx -> variantForSection` `web/src/components/micro/micro-layout-section.tsx -> isFullWidthBlock` `web/src/components/micro/micro-layout-section.tsx -> isMediaBlock` `web/src/components/micro/micro-layout-section.tsx -> LayoutContent`
- Search enabled -> collect section links OR all links including unplaced when fallback. Suppress those links from regular blocks. Filter and sort, paginate 12 THEN group. Query, group, badge or sort change resets page 1. Disable previous/next at boundaries. Empty-result reset clears query/group/badge/page, retaining sort. Locale id default. `web/src/components/micro/micro-layout-section.tsx -> LayoutContent`
- Subnav lists labeled sections and marks current anchor. Find ID then data-micro-section, missing -> no movement. Align start, smooth UNLESS reduced motion. Reading progress ONLY for visitors with readingProgress section. Vertical percent = clamp(100*scrollY/(scrollHeight-innerHeight),0,100), zero when no overflow. Horizontal track steps +/-300px, same motion policy. Percent = clamp(100*scrollLeft/(scrollWidth-clientWidth),0,100), 100 when no overflow. `web/src/components/micro/micro-layout-section.tsx -> LayoutContent` `web/src/components/micro/micro-layout-section.tsx -> scrollToMicroAnchor` `web/src/components/micro/micro-layout-section.tsx -> ReadingProgressBar` `web/src/components/micro/micro-layout-section.tsx -> TrackPresentation`

### Presentation rules

- Bento uses inferred spans, dedicated profile/social cells. Masonry defaults three columns. Stagger offsets even items 48px. Timeline displays subtitle OR Update then row. Logos default four centered card columns. Split-panel aside gets profile ELSE first media, optional sticky. Magazine -> explicit aside slots if any ELSE main first max(1,ceil(0.65*n)) items, remainder aside. `web/src/components/micro/micro-layout-section.tsx -> LayoutContent` `web/src/index.css -> micro-stagger`
- Docs -> partition nav, toc and body. Auto table of contents includes body text headings 2 and 3 ONLY IF no explicit toc. Navigation uses nav blocks ELSE automatic headings. Back to top targets first navigation entry ONLY IF count >1. `web/src/components/micro/micro-layout-section.tsx -> LayoutContent`
- Bento desktop four columns. <=1023px -> standard grid capped at two, bento and masonry two, docs table of contents below body. <=639px -> grid, split, magazine, docs, stagger and masonry single column. Bento stays two with automatic row height for 2x2 and 2x1. Hide timeline axis and remove sticky aside, stagger offset. `web/src/index.css -> micro-bento-grid` `web/src/index.css -> micro-masonry` `web/src/index.css -> micro-docs` `web/src/index.css -> micro-section__body--grid` `web/src/index.css -> micro-timeline__axis`

## Owner decisions

- [LEGACY_QUIRK] A logos section with search enabled filters out link blocks but omits the catalog renderer in that presentation. `web/src/components/micro/micro-layout-section.tsx -> LayoutContent`

## Acceptance scenarios

- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-001](../fixtures/microsite-layout-presentation.json) · Project gate · `web/src/views/microsite-builder.tsx -> MicrositeBuilder`
  - Given `{"assetFound":true}`
  - When `{"inProject":false}`
  - Then `deny` · result `{"available":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-002](../fixtures/microsite-layout-presentation.json) · Publish permission missing · `web/src/views/microsite-builder.tsx -> MicrositeBuilder`
  - Given `{"editable":true,"publishing":false}`
  - When `{"canPublish":false}`
  - Then `deny` · result `{"publishDisabled":true}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-003](../fixtures/microsite-layout-presentation.json) · Cancel private file confirmation · `web/src/views/microsite-builder.tsx -> MicrositeBuilder`
  - Given `{"editable":true,"canPublish":true,"privateFiles":1}`
  - When `{"confirm":false}`
  - Then `cancel` · result `{"submitted":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-004](../fixtures/microsite-layout-presentation.json) · Footer link · `web/src/components/micro/micro-layout-section.tsx -> variantForSection`
  - Given `{}`
  - When `{"kind":"footer","blockType":"link"}`
  - Then `render` · result `{"variant":"inline"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-005](../fixtures/microsite-layout-presentation.json) · Halfway through document · `web/src/components/micro/micro-layout-section.tsx -> ReadingProgressBar`
  - Given `{}`
  - When `{"scrollHeight":1800,"innerHeight":800,"scrollY":500}`
  - Then `calculate` · result `{"progress":50}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-006](../fixtures/microsite-layout-presentation.json) · No horizontal overflow · `web/src/components/micro/micro-layout-section.tsx -> TrackPresentation`
  - Given `{}`
  - When `{"scrollWidth":600,"clientWidth":600,"scrollLeft":0}`
  - Then `calculate` · result `{"progress":100}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-007](../fixtures/microsite-layout-presentation.json) · Invalid aggregate · `web/src/lib/go-api.ts -> loadGoMicrositeVisitorCount`
  - Given `{}`
  - When `{"views":-1}`
  - Then `reject` · result `{"error":"Invalid visit count"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-008](../fixtures/microsite-layout-presentation.json) · Unavailable account provider · `web/tests/backend/ui-ux-2611.spec.ts -> url`
  - Given `{}`
  - When `{"code":"UI_SIGN_IN_UNAVAILABLE"}`
  - Then `503` · result `{"showGoogleSignIn":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-009](../fixtures/microsite-layout-presentation.json) · Invalid click · `web/tests/backend/master-regressions.spec.ts -> concurrent`
  - Given `{}`
  - When `{"blockId":"invalid"}`
  - Then `400` · result `{"accepted":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-PRESENTATION-010](../fixtures/microsite-layout-presentation.json) · Catalog pagination · `web/src/components/micro/micro-layout-section.tsx -> LayoutContent`
  - Given `{"eligibleLinks":13}`
  - When `{"page":2}`
  - Then `render` · result `{"visibleLinks":1}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/components/micro/micro-layout-section.tsx` | Primary 1-969 | User actions · `MicroCatalogSort`, `MicroBlockVariant`, `RenderBlockOptions` |
| `web/src/index.css` | Primary 3114-3944 | Layout · `.micro-public-content--layout`, `.micro-layout`, `.micro-layout--narrow` |
| `web/src/views/microsite-builder.tsx` | Primary 1-493 | Screen · `MicrositeBuilder`, `asset`, `handleSelectFromPreview` |
| `web/tests/backend/master-regressions.spec.ts` | Primary 59-77, 167-179 | Browser scenarios · `anonymous microsite clicks reach server and update block metrics`, `anonymous microsite social icon click is recorded on server`, `publicPage` |
| `web/tests/backend/microsite-create-concurrency.spec.ts` | Primary 1-36 | Browser scenarios · `two editors can create blank Microsites concurrently with distinct public addresses`, `a manually chosen duplicate slug remains a conflict`, `ids` |
| `web/tests/backend/microsite-gallery-order.spec.ts` | Primary 1-13 | Browser scenarios · `gallery slides preserve order and removals in the public page` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 192-209 | Browser scenarios · `#025 Microsite gate explains UI account requirements and provider outages` |
| `internal/asset/model.go` | Context (microsite-layouts) 367-396 | Domain rules · `MicroLayoutSection`, `MicroLayout`, `microBool` |
| `internal/platform/http/server.go` | Context (microsite-publication) 411-418 | HTTP handling · `GET /api/v1/public/microsites/{slug}`, `GET /api/v1/public/microsites/{slug}/visitor-count`, `POST /api/v1/public/microsites/{slug}/blocks/{blockId}/unlock` |
| `web/src/lib/go-api.ts` | Context (microsite-publication) 1335-1340, 1369-1437, 1485-1490 | Client API · `loadGoMicrositeVisitorCount`, `loadGoPublicMicrositeResult`, `loadGoPublicMicrosite` |
| `web/src/lib/types.ts` | Context (microsite-layouts) 104-167 | Data types · `MicroLayoutPreset`, `MicroSectionKind`, `MicroSectionTone` |

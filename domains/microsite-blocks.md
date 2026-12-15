# Microsite block defaults, interactions and searchable catalog

Microsite authoring · stage 4 · 12 files · 2832 LOC (2832 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [microsite-media](microsite-media.md), [microsite-layouts](microsite-layouts.md)

## Behavior and critical flows [LOCK]

- Creator adds ordered blocks with generated block- ID (first 8 UUID characters OR random base-36 suffix), active true, clicks 0, empty title and URL, default Link2 icon. Standard rendering excludes explicit active=false. `web/src/components/micro/micro-utils.ts -> microUid` `web/src/components/micro/micro-utils.ts -> createMicroBlock` `web/src/components/micro/micro-utils.ts -> visibleMicroBlocks`
- Default link Your next great link, image Image banner, video Video with Video icon, audio Audio announcement with Music, file Download document with FileText, visitor-counter Total visits with BarChart2. Map Find us with empty query and Open in Google Maps. Slider Gallery starts empty, autoplay true, intervalMs 5000, options 3000/5000/8000/12000. Divider line with alternatives dashed/dotted/dots/space. `web/src/components/micro/micro-utils.ts -> createMicroBlock` `web/src/components/micro/micro-utils.ts -> sliderIntervals` `web/src/components/micro/micro-utils.ts -> dividerStyleValues`
- Text starts with matching title and content Write down your text here!, PenLine, center, Base (Default), normal size, spoiler off, Spoiler Label. Countdown starts seven 24-hour days ahead in ISO, title Countdown, style boxes (or inline/minimal), endedText This event has ended. `web/src/components/micro/micro-utils.ts -> createMicroBlock` `web/src/components/micro/micro-utils.ts -> countdownStyleValues`

### Actions and time

- Link -> resolve safe destination. Editor suppresses navigation, empty destination prompts configuration. Anchor # excluding #/ forces same-document scroll even when new-tab requested, supports Enter/Space, returns before click tracking. Otherwise register click. New tab = explicit openInNewTab ELSE external. Internal / or #/ same-tab -> strip leading # and navigate. Thumbnail priority uploaded, library, thumbnailUrl. `web/src/components/micro/micro-renderer.tsx -> LinkBlock`
- Text -> initially revealed UNLESS spoiler. Toggle disclosure. Protected IF protectedKey OR protectedKeySet, initially unlocked ONLY for editor or unprotected. Preview requires nonblank input. Demo visitor compares local key. Public visitor submits slug, ID and input. One request at a time, failure reports error and stays locked. Success -> unlocked content, clear input. Body preference returned content -> content -> title -> empty. Non-disclosure H1 downgraded to H2 UNLESS allowH1. H2/H3 retain levels. Clearing input preserves saved-key flag until explicit removal clears both. `web/src/components/micro/micro-renderer.tsx -> TextBlock` `web/src/components/micro/micro-blocks.tsx -> MicroBlockCard`
- CountdownState `{invalid:boolean,ended:boolean,days:string,hours:string,minutes:string,seconds:string}`. Parse ISO -> delta=target-now in ms. Missing OR invalid value -> invalid true, ended false. Delta <=0 -> ended true. Both show zero fields. ELSE s=floor(delta/1000) -> floor(s/86400), floor(s/3600)%24, floor(s/60)%60, s%60, each padded to >=2 digits. Local control uses date and minute precision -> ISO, invalid -> empty. Invalid target -> editor prompt OR Coming soon. End -> endedText OR The countdown has ended. `web/src/components/micro/micro-utils.ts -> countdownState` `web/src/components/micro/micro-utils.ts -> toDateTimeLocalValue` `web/src/components/micro/micro-utils.ts -> fromDateTimeLocalValue` `web/src/components/micro/micro-renderer.tsx -> CountdownBlock`
- Published active visitor counter -> each page visit/reload increments, `GET /api/v1/public/microsites/{slug}/visitor-count` returns `{views:number}` without increment or draft mutation. Before publish or after hiding and republishing -> 404. Simulated 503 UNAVAILABLE shows Unavailable, polling recovers. `web/tests/backend/microsite-components-2310.spec.ts -> statsRequests` `web/tests/backend/microsite-components-2310.spec.ts -> snapshot`

- [LOCK] Invalid page grant -> 403 MICROSITE_LOCKED. After grant validation, IF no published block has active=true AND type="visitor-counter" -> 404 NOT_FOUND ("Visitor counter not published"). `internal/platform/http/microsite_handler.go -> MicrositeHandler.HandleVisitorCount`

### Catalog

- Editor limits group 120, number 3 digits (strip nondigits), badge 60, aliases input 600 characters -> split commas on blur, trim, drop empty, first 20. Suggest highest numeric catalogNumber across blocks +1 starting 01, pad to >=2 digits. `web/src/components/micro/micro-blocks.tsx -> MicroBlockCard` `web/src/components/micro/micro-blocks.tsx -> CatalogAliasesInput` `web/src/lib/micro-catalog.ts -> nextCatalogNumber`
- Entries `{block:MicroBlock,group:string,number:string,aliases:string[],searchText:string}` ONLY active truthy link blocks. Trim group OR fallback Services, trim number and aliases, remove empty aliases. Search index title/subtitle/group/raw and padded numbers/aliases. Normalize both sides NFKD, strip U+0300..036F, lowercase, replace runs outside Unicode letters/digits with spaces, trim and collapse. `web/src/lib/micro-catalog.ts -> catalogEntries` `web/src/lib/micro-catalog.ts -> normalizeCatalogQuery` `web/src/lib/micro-catalog.ts -> catalogNumberLabel`
- Query `{query?:string,group?:string,badge?:string,sort?:default|title-asc|number-asc|group,fallbackGroup?:string}`. Empty -> all eligible. Digits ONLY -> compare numeric number keys ignoring zero padding. ELSE every token must occur in same entry. Exact group AND trimmed badge unless omitted or all. Facets unique groups and nonempty badges. Sort default input order, title locale ascending, group then title, OR numeric then title (missing last, nonnumeric nonempty converts to zero). Group preserves first-seen order `{group:string,entries:MicroCatalogEntry[]}[]`. Locale en explicitly ELSE id. `web/src/lib/micro-catalog.ts -> filterMicroCatalog` `web/src/lib/micro-catalog.ts -> queryMicroCatalog` `web/src/lib/micro-catalog.ts -> catalogNumberKey` `web/src/lib/micro-catalog.ts -> catalogFacets` `web/src/lib/micro-catalog.ts -> groupMicroCatalog` `web/src/lib/micro-catalog.ts -> catalogCopy`
- Pagination `{items:T[],page:number,totalPages:number,totalItems:number}`. size=max(1,pageSize), totalPages=max(1,ceil(totalItems/size)), page=clamp(page,1,totalPages), start=(page-1)*size, return slice from start excluding start+size. `web/src/lib/micro-catalog.ts -> paginateMicroCatalog`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `MicroSlide` `{id:string, mediaId?:string, libraryAssetId?:string, url?:string, alt?:string, caption?:string}` `internal/asset/model.go -> MicroSlide`
- `MicroBlock` `{id:string, type:string, title:string, subtitle?:string, url:string, openInNewTab?:boolean or null, active:boolean, clicks:int64, icon?:string, mediaId?:string, libraryAssetId?:string, posterMediaId?:string, posterLibraryAssetId?:string, slides?:MicroSlide[], autoplay?:boolean or null, intervalMs?:int, targetAt?:string, endedText?:string, mapQuery?:string, mapLabel?:string, address?:string, style?:string, bold?:boolean, italic?:boolean, align?:string, font?:string, fontSize?:string, color?:string, content?:string, spoiler?:boolean, spoilerLabel?:string, buttonColor?:string, protectedKey?:string, protectedKeyHash?:string, protectedKeySet?:boolean, catalogGroup?:string, catalogNumber?:string, catalogAliases?:string[], catalogBadge?:string, thumbnailUrl?:string, sectionId?:string, gridSpan?:string, slot?:string, headingLevel?:int}` `internal/asset/model.go -> MicroBlock`

## Owner decisions

- [LEGACY_QUIRK] A missing active flag is accepted by general visibility and excluded from catalog search. `web/src/components/micro/micro-utils.ts -> visibleMicroBlocks` `web/src/lib/micro-catalog.ts -> catalogEntries`

## Acceptance scenarios

- [LOCK] [MICROSITE-BLOCKS-001](../fixtures/microsite-blocks.json) · Seven-day target · `web/src/components/micro/micro-utils.ts -> createMicroBlock`
  - Given `{}`
  - When `{"type":"countdown","now":0}`
  - Then `create` · result `{"targetAt":"1970-01-08T00:00:00.000Z","style":"boxes"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-002](../fixtures/microsite-blocks.json) · Exact expiry · `web/src/components/micro/micro-utils.ts -> countdownState`
  - Given `{}`
  - When `{"targetAt":"1970-01-01T00:00:01Z","nowMs":1000}`
  - Then `end` · result `{"ended":true,"invalid":false,"seconds":"00"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-003](../fixtures/microsite-blocks.json) · Missing deadline · `web/src/components/micro/micro-utils.ts -> countdownState`
  - Given `{}`
  - When `{"targetAt":"","nowMs":0}`
  - Then `invalid` · result `{"invalid":true,"ended":false}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-004](../fixtures/microsite-blocks.json) · Anchor cannot open a new window · `web/src/components/micro/micro-renderer.tsx -> LinkBlock`
  - Given `{"editor":false}`
  - When `{"url":"#demo","openInNewTab":true}`
  - Then `scroll` · result `{"openInNewTab":false,"registeredClick":false}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-005](../fixtures/microsite-blocks.json) · Padded service number · `web/src/lib/micro-catalog.ts -> filterMicroCatalog`
  - Given `{"blocks":[{"type":"link","active":true,"catalogNumber":"03","title":"Office"}]}`
  - When `{"query":"3"}`
  - Then `match` · result `{"count":1}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-006](../fixtures/microsite-blocks.json) · Exclude inactive links · `web/src/lib/micro-catalog.ts -> filterMicroCatalog`
  - Given `{"blocks":[{"type":"link","active":false,"catalogNumber":"03","title":"Office"}]}`
  - When `{"query":"Office"}`
  - Then `deny-match` · result `{"count":0}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-007](../fixtures/microsite-blocks.json) · Clamp page and size · `web/src/lib/micro-catalog.ts -> paginateMicroCatalog`
  - Given `{}`
  - When `{"items":[1,2,3],"page":5,"pageSize":0}`
  - Then `paginate` · result `{"items":[3],"page":3,"totalPages":3,"totalItems":3}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-008](../fixtures/microsite-blocks.json) · Read-only polling · `web/tests/backend/microsite-components-2310.spec.ts -> statsRequests`
  - Given `{"views":1,"published":true,"active":true}`
  - When `{"polls":4}`
  - Then `200` · result `{"views":1}` · effects `[]`
- [LOCK] [MICROSITE-BLOCKS-009](../fixtures/microsite-blocks.json) · Unpublished counter · `web/tests/backend/microsite-components-2310.spec.ts -> statsRequests`
  - Given `{"published":false}`
  - When `{"action":"read"}`
  - Then `404` · result `{"available":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 4966-5032 | API schema · `MicroBlock` |
| `internal/asset/micro_link_target_test.go` | Primary 1-53 | Go checks · `TestMicroBlockOpenInNewTabRoundTrip`, `TestMicroBlockAutoplayRoundTrip` |
| `internal/asset/model.go` | Primary 306-366 | Domain rules · `MicroSlide`, `MicroBlock` |
| `web/src/components/micro/micro-blocks.tsx` | Primary 1-44, 83-105, 141-1318 | User actions · `BlockOps`, `renderBlockIcon`, `CatalogAliasesInput` |
| `web/src/components/micro/micro-renderer.tsx` | Primary 1-288, 418-441 | User actions · `BlockContext`, `LinkBlock`, `TextBlock` |
| `web/src/components/micro/micro-utils.ts` | Primary 1-126, 372-375 | Client rules · `microUid`, `blockTypeLabels`, `blockTypeDescriptions` |
| `web/src/lib/micro-catalog.ts` | Primary 1-217 | Client rules · `MicroCatalogEntry`, `MicroCatalogGroup`, `normalizeCatalogQuery` |
| `web/src/lib/types.ts` | Primary 168-183 | Data types · `MicroSlide`, `MicroBlockType`, `MicroBlock` |
| `web/tests/backend/microsite-components-2310.spec.ts` | Primary 1-290 | Browser scenarios · `blank is empty, templates retain content, and preview addresses match the deployment`, `all remaining block types survive UI save, publish and anonymous visitor interactions`, `link presets publish as configured links and visitor counter is available` |
| `web/tests/backend/microsite-link-target.spec.ts` | Primary 1-45 | Browser scenarios · `link target setting survives reload and reaches published visitors` |
| `web/tests/micro-catalog.test.ts` | Primary 1-84 | Client checks · `catalog search normalizes spacing, punctuation, and case`, `numeric queries match the fixed service number including zero padding`, `KP4 aliases match both allowance services while inactive entries stay hidden` |
| `web/tests/microsite-blocks.test.ts` | Primary 1-312 | Client checks · `createMicroBlock provisions sensible defaults for every supported type`, `text block provisions defaults with spoiler and rich formatting support`, `countdownState reports remaining time, ended, and invalid targets` |

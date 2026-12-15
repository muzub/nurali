# Component insertion, ordering, visibility and formatting

Microsite authoring · stage 4 · 13 files · 2713 LOC (1687 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [microsite-blocks](microsite-blocks.md)

## Behavior and critical flows [LOCK]

- Editor selects an item from `{id:string,title:string,badge?:string,unavailable?:boolean,description:string,icon:icon,category:core|content|social|special,create:()->({action:block,block:MicroBlock}|{action:special,target:profile|socials})}`. Modal accepts open, selectedTitle string or null, open change and item+position callbacks. Search blank -> all, ELSE case-insensitive substring of title, description OR badge. Unavailable -> disabled AND reject selection. Valid choice -> submit and close. `web/src/components/micro/micro-add-modal.tsx -> ComponentCatalogItem` `web/src/components/micro/micro-add-modal.tsx -> MicroAddModalProps` `web/src/components/micro/micro-add-modal.tsx -> MicroAddModal`
- Catalog -> profile expands and enables avatar/title/bio, horizontal-link enables socials, neither adds a block. Embed -> video, maps -> map, image-slider -> slider. Direct link/text/divider/file/audio/countdown/image/visitor-counter. Pages, shop-listing, shop-item, payment-link, calendar, form, curriculum-vitae, whatsapp, telegram, email, phone, instagram, facebook, twitter, tiktok and tokopedia create configured link blocks. `web/src/components/micro/micro-add-modal.tsx -> COMPONENT_CATALOG` `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`

### Edit sequence

- Read-only -> disable creation and profile editing. Selection supplied by parent takes precedence even when null. Header title and bio initially expanded, ordinary blocks collapsed unless explicitly expanded. Toggle selects row. Expand/collapse all affects avatar/title/bio and all ordinary blocks. Total displayed component count = 3 + blocks.length + (showSocials !== false ? 1 : 0). `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
- On open OR selection-title change -> default after IF title available ELSE end and disable after. Section add applies target sectionId, cleared on modal close. Start -> prepend, after -> insert immediately after matched selected block, end OR unmatched selection -> append. Select AND expand inserted block. Structured lists group by sectionId, absent and unknown IDs go to unplaced. `web/src/components/micro/micro-add-modal.tsx -> MicroAddModal` `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
- Move -> find ID, reject absent OR target index outside [0,length), remove then splice at target. Section reorder takes ID and direction. Assignment takes ID and destination section. Patch merges supplied fields into matching IDs. Duplicate -> insert independent deep copy after original, fresh block ID, clicks 0, title original OR Block plus ' (Copy)', expanded. Unknown ID -> no change. `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
- Delete -> capture first matching index and block -> filter ID out -> Undo inserts saved block into captured post-delete list at previous index and expands it. Missing ID -> no change. `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
- Avatar library pick -> set library ID and clear URL/media ID. Upload image -> set returned media ID and URL with empty fallbacks. Error -> retain existing values, show message. Raw URL disabled IF media OR library ID exists. URL edit clears both IDs. Remove clears all three. Visibility persists through save, reload and republication. `web/src/components/micro/micro-blocks.tsx -> MicroBlockList` `web/tests/backend/microsite-visibility.spec.ts -> avatar`

### Formatting

- Formatting input `{bold?:boolean,italic?:boolean,align?:left|center|right,font?:string,fontSize?:string,color?:string,editable?:boolean,showFont?:boolean,showFontSize?:boolean,showColor?:boolean}` with individual change callbacks. Defaults center, Base (Default), normal, editable and controls visible. Fonts Base (Default), Roboto, Inter, Poppins, Open Sans, Montserrat, Playfair Display, Merriweather, Fira Code. Sizes normal, large, h1, h2, small. Read-only denies picker. Eyedropper -> sRGB hex, cancelled -> no change, unsupported -> native color control. Reset -> empty string. `web/src/components/micro/micro-format-toolbar.tsx -> MicroFormatToolbar` `web/src/components/micro/micro-format-toolbar.tsx -> FONT_FAMILY_OPTIONS` `web/src/components/micro/micro-format-toolbar.tsx -> FONT_SIZE_OPTIONS`
- Markdown input `{source:string,start:number,end:number,prefix:string,suffix?:string,defaultPlaceholder?:string}` -> `{text:string,selectionStart:number,selectionEnd:number}`. Replace [start,end) with prefix + (selection OR placeholder) + suffix, preserving outside text. Existing selection -> select whole replacement. Empty -> select only placeholder. [INTENTIONAL_RULE] For quote, bullet or numbered prefixes `> `, `- `, `1. `, prefix each selected line identically, omit suffix, select entire replacement even when using placeholder. `web/src/lib/helpers.ts -> formatMarkdownText` `web/src/lib/helpers.ts -> MarkdownInsertResult`

## Owner decisions

- [REDESIGN_CANDIDATE] Selecting a header enables After even though header IDs fall through to append. `web/src/components/micro/micro-add-modal.tsx -> MicroAddModal` `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
- [LEGACY_QUIRK] Removal Undo can overwrite intervening edits because it rebuilds the captured list. `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
- [LEGACY_QUIRK] Uploading an avatar updates media ID and URL without explicitly clearing an older library ID. `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`

## Acceptance scenarios

- [LOCK] [MICROSITE-BLOCK-ORDER-001](../fixtures/microsite-block-order.json) · Selection controls default · `web/src/components/micro/micro-add-modal.tsx -> MicroAddModal`
  - Given `{}`
  - When `{"selectedTitle":"Example"}`
  - Then `open` · result `{"position":"after"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-002](../fixtures/microsite-block-order.json) · Unavailable component · `web/src/components/micro/micro-add-modal.tsx -> MicroAddModal`
  - Given `{}`
  - When `{"unavailable":true}`
  - Then `deny` · result `{"submitted":false}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-003](../fixtures/microsite-block-order.json) · After header falls back to end · `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
  - Given `{"ids":["a","b"],"selectedBlockId":"headerBio"}`
  - When `{"position":"after","newId":"x"}`
  - Then `insert` · result `{"ids":["a","b","x"],"selectedBlockId":"x"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-004](../fixtures/microsite-block-order.json) · Move to first position · `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
  - Given `{"ids":["a","b","c"]}`
  - When `{"blockId":"c","to":0}`
  - Then `move` · result `{"ids":["c","a","b"]}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-005](../fixtures/microsite-block-order.json) · Reject target equal to count · `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
  - Given `{"ids":["a","b"]}`
  - When `{"blockId":"a","to":2}`
  - Then `ignore` · result `{"ids":["a","b"]}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-006](../fixtures/microsite-block-order.json) · Undo removal · `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
  - Given `{"ids":["a","b","c"]}`
  - When `{"remove":"b","undo":true}`
  - Then `restore` · result `{"ids":["a","b","c"],"expanded":"b"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-007](../fixtures/microsite-block-order.json) · Special profile changes no blocks · `web/src/components/micro/micro-blocks.tsx -> MicroBlockList`
  - Given `{"ids":[],"showBio":false}`
  - When `{"action":"special","target":"profile"}`
  - Then `expand` · result `{"showAvatar":true,"showTitle":true,"showBio":true,"ids":[]}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-008](../fixtures/microsite-block-order.json) · Insert placeholder inside emphasis · `web/src/lib/helpers.ts -> formatMarkdownText`
  - Given `{}`
  - When `{"source":"ab","start":1,"end":1,"prefix":"**","suffix":"**","defaultPlaceholder":"X"}`
  - Then `replace` · result `{"text":"a**X**b","selectionStart":3,"selectionEnd":4}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-ORDER-009](../fixtures/microsite-block-order.json) · Repeated numbered prefix · `web/src/lib/helpers.ts -> formatMarkdownText`
  - Given `{}`
  - When `{"source":"a\nb","start":0,"end":3,"prefix":"1. "}`
  - Then `replace` · result `{"text":"1. a\n1. b","selectionStart":0,"selectionEnd":9}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/components/micro/micro-add-modal.tsx` | Primary 1-625 | User actions · `ComponentInsertPosition`, `ComponentCatalogItem`, `COMPONENT_CATALOG` |
| `web/src/components/micro/micro-blocks.tsx` | Primary 1319-1960 | User actions · `MicroBlockList`, `setSelectedBlockId`, `isBlockCollapsed` |
| `web/src/components/micro/micro-format-toolbar.tsx` | Primary 1-297 | User actions · `MicroFormatToolbarProps`, `FONT_FAMILY_OPTIONS`, `FONT_SIZE_OPTIONS` |
| `web/src/index.css` | Primary 3008-3052 | Layout · `.micro-toolbar-select-btn`, `.micro-spoiler-trigger`, `.micro-spoiler-content` |
| `web/src/lib/helpers.ts` | Primary 159-207 | Client rules · `MarkdownInsertResult`, `formatMarkdownText`, `lines` |
| `web/tests/backend/microsite-format-combinations.spec.ts` | Primary 1-13 | Browser scenarios · `combined link and text formatting survives publish and anonymous rendering`, `blocks`, `add` |
| `web/tests/backend/microsite-visibility.spec.ts` | Primary 1-16 | Browser scenarios · `profile and social visibility settings survive reload and republish`, `avatar` |
| `internal/asset/model.go` | Context (microsite-blocks) 306-366 | Domain rules · `MicroSlide`, `MicroBlock` |
| `web/src/components/micro/micro-renderer.tsx` | Context (microsite-blocks) 1-288, 418-441 | User actions · `BlockContext`, `LinkBlock`, `TextBlock` |
| `web/src/components/micro/micro-utils.ts` | Context (microsite-blocks) 1-126, 372-375 | Client rules · `microUid`, `blockTypeLabels`, `blockTypeDescriptions` |
| `web/src/lib/micro-catalog.ts` | Context (microsite-blocks) 1-217 | Client rules · `MicroCatalogEntry`, `MicroCatalogGroup`, `normalizeCatalogQuery` |
| `web/src/lib/types.ts` | Context (microsite-blocks) 168-183 | Data types · `MicroSlide`, `MicroBlockType`, `MicroBlock` |
| `web/tests/backend/microsite-components-2310.spec.ts` | Context (microsite-blocks) 1-290 | Browser scenarios · `blank is empty, templates retain content, and preview addresses match the deployment`, `all remaining block types survive UI save, publish and anonymous visitor interactions`, `link presets publish as configured links and visitor counter is available` |

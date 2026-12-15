# Microsite sections, placement and layout validation

Microsite authoring · stage 4 · 10 files · 2670 LOC (2670 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-working-copies](page-working-copies.md)

## Behavior and critical flows [LOCK]

- Editors organize a working copy. Visitors resolve published active blocks. IF layout absent OR list OR sections empty -> classic list. Structured -> group active blocks by existing section in source order, first active ID wins. Unknown or missing placement -> unplaced. Hide empty sections from visitors UNLESS they expose active profile, socials OR search. Editor retains empty sections. `web/src/components/micro/micro-layout.ts -> resolveMicroLayout` `web/src/components/micro/micro-layout.ts -> isStructuredLayout`
- Profile active IF avatar OR title enabled by default OR enabled bio with trimmed text. Socials require visibility AND visible items. Search requires enableSearch. For each special element, fallback = active AND no assigned section. Result `{mode:classic|layout,layout?:MicroLayout,sections:{section:MicroLayoutSection,blocks:MicroBlock[]}[],unplaced:MicroBlock[],profileFallback:boolean,socialsFallback:boolean,searchFallback:boolean}`. `web/src/components/micro/micro-layout.ts -> hasActiveProfile` `web/src/components/micro/micro-layout.ts -> resolveMicroLayout` `web/src/components/micro/micro-layout.ts -> ResolvedMicroLayout`

### Save validation

- Reject first violation. Catalog locale absent/empty, id OR en. Maximum 500 blocks. Optional layout v0/1 with <=20 sections. Preset empty OR list requires zero sections. Others startup, portal, event, profile, editorial, showcase, classic-z, centered, minimal, vcard, split-panel, bento, magazine, changelog, masonry, track, agency, docs. Optional maxWidth and section width narrow/wide/full, density comfortable/compact. `internal/asset/micro_layout.go -> ValidateMicroDesign`
- Each section requires unique ID matching `^[a-zA-Z0-9_-]{1,64}$` AND kind hero/stack/grid/split/band/footer. Columns 1..6 when supplied by client. Optional ratio 50-50/40-60/60-40/70-30/30-70, align left/center, tone base/surface/contrast. Label <=64 Unicode code points. `internal/asset/micro_layout.go -> microSectionIDRegex` `internal/asset/micro_layout.go -> ValidateMicroDesign` `web/src/lib/types.ts -> MicroLayoutSection`
- Presentation empty/default any kind. Logos, bento, masonry, track, stagger require grid. Timeline requires stack OR grid. Split-panel and docs require split. Magazine requires grid OR split. Values lowercase. Variable columns on grid ONLY for default/logos/masonry/magazine/timeline. `internal/asset/micro_layout.go -> isPresentationCompatible` `web/src/components/micro/micro-layout.ts -> supportsVariableColumns`
- At most one each of showProfile, showSocials, search, footer, sticky, subnav, readingProgress. Sticky ONLY on split. Subnav requires >=1 nonblank label anywhere. Reading progress ONLY on narrow stack OR narrow grid. `internal/asset/micro_layout.go -> ValidateMicroDesign`
- Block sectionId empty OR known. Optional slot body/aside/nav/toc. Span auto/full OR 2x1/2x2/1x2 ONLY in bento for manual dimensions. Heading 1..3 ONLY on text with <=1 level 1. Trim thumbnailUrl -> allow empty OR <=16,384 bytes starting with / OR case-insensitive http://, https://, data:image/svg+xml. `internal/asset/micro_layout.go -> ValidateMicroDesign` `internal/asset/micro_layout.go -> isSafeMicroThumbnailURL`

### Placement and recovery

- Client normalization -> classic clears layout and section IDs. Structured -> take first 20 valid unique sections, default unknown preset to startup and unknown kind to stack, keep first eligible singleton, discard incompatible options and unknown placement, downgrade repeated H1 to H2. Zero surviving sections -> classic. Editing reassigns singleton flags, drops subnav when last label cleared. Add denied IF read-only, full OR duplicate footer. Removing a section unplaces its blocks, removing last clears layout. `web/src/components/micro/micro-layout.ts -> normalizeMicroLayout` `web/src/components/micro/micro-layout-panel.tsx -> MicroLayoutPanel` `web/src/components/micro/micro-layout.ts -> removeSectionFromMicro`
- Apply -> capture layout and previous sectionId per block ID -> clone preset -> preserve order AND content. IF no layout clear sectionId. ELSE for each block take first existing placement rule accepting type AND below max, increment rule count. On miss use first valid nonfooter fallback rule ELSE last nonfooter ELSE first section. Undo -> restore snapshot assignments by ID, clear unmatched. `web/src/components/micro/micro-layout.ts -> applyPreset` `web/src/components/micro/micro-layout.ts -> restorePresetUndo` `web/src/components/micro/micro-layout-panel.tsx -> MicroLayoutPanel`
- Media for placement means image/video/slider. `web/src/components/micro/micro-layout.ts -> isMediaBlock` Without explicit rules -> event countdown to hero and map to split. Profile links to stack, media/file/audio to grid, remainder to split when available. Hero takes first two links and one media item (portal one link and no media). Remaining files/audio prefer grid then stack. Media prefer one split slot except showcase, then grid/split. Text prefers editorial stack ELSE one split slot. Others prefer grid/stack/band then last content. IF nonportal AND empty band AND grid has >=4 links -> transfer last link to band. `web/src/components/micro/micro-layout.ts -> applyPreset`
- Bento span = manual override ELSE image/slider 2x2, map/countdown/video/text/file/audio/first link 2x1, divider full, others 1x1. Reorder within section swaps only siblings. `web/src/components/micro/micro-layout.ts -> inferBentoSpan` `web/src/components/micro/micro-layout.ts -> reorderBlockInSection`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `MicroLayoutSection` `{id:string, kind:string, columns?:int, ratio?:string, align?:string, tone?:string, width?:string, showProfile?:boolean, showSocials?:boolean, search?:boolean, presentation?:string, sticky?:boolean, subnav?:boolean, label?:string, readingProgress?:boolean}` `internal/asset/model.go -> MicroLayoutSection`
- `MicroLayout` `{version?:int, preset?:string, sections?:MicroLayoutSection[], maxWidth?:string, density?:string}` `internal/asset/model.go -> MicroLayout`

## Owner decisions

- [LEGACY_QUIRK] API accepts zero columns and heading level as unset despite lower-bound errors naming one. `internal/asset/micro_layout.go -> ValidateMicroDesign`
- [LEGACY_QUIRK] Thumbnail validation is prefix-only, including protocol-relative strings. `internal/asset/micro_layout.go -> isSafeMicroThumbnailURL`

## Acceptance scenarios

- [LOCK] [MICROSITE-LAYOUTS-001](../fixtures/microsite-layouts.json) · Empty page layout · `web/src/components/micro/micro-layout.ts -> resolveMicroLayout`
  - Given `{"blocks":[]}`
  - When `{"layout":null}`
  - Then `resolve` · result `{"mode":"classic"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUTS-002](../fixtures/microsite-layouts.json) · Block boundary · `internal/asset/micro_layout.go -> ValidateMicroDesign`
  - Given `{"catalogLocale":"id"}`
  - When `{"blockCount":500}`
  - Then `accept` · result `{"valid":true}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUTS-003](../fixtures/microsite-layouts.json) · Block overflow · `internal/asset/micro_layout.go -> ValidateMicroDesign`
  - Given `{}`
  - When `{"blockCount":501}`
  - Then `reject` · result `{"error":"microsite cannot have more than 500 blocks"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUTS-004](../fixtures/microsite-layouts.json) · Version check · `internal/asset/micro_layout.go -> ValidateMicroDesign`
  - Given `{}`
  - When `{"layout":{"version":2,"preset":"list","sections":[]}}`
  - Then `reject` · result `{"error":"unsupported microsite layout version: 2"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUTS-005](../fixtures/microsite-layouts.json) · Missing anchor label · `internal/asset/micro_layout.go -> ValidateMicroDesign`
  - Given `{}`
  - When `{"layout":{"version":1,"preset":"startup","sections":[{"id":"a","kind":"grid","subnav":true}]}}`
  - Then `reject` · result `{"error":"sticky sub-navigation requires at least one labeled section"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUTS-006](../fixtures/microsite-layouts.json) · Prevent sticky panel presentation on hero · `internal/asset/micro_layout.go -> isPresentationCompatible`
  - Given `{}`
  - When `{"kind":"hero","presentation":"split-panel"}`
  - Then `deny` · result `{"compatible":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUTS-007](../fixtures/microsite-layouts.json) · First link expands · `web/src/components/micro/micro-layout.ts -> inferBentoSpan`
  - Given `{"firstLinkId":"L"}`
  - When `{"id":"L","type":"link"}`
  - Then `render` · result `{"span":"2x1"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUTS-008](../fixtures/microsite-layouts.json) · Keep orphan block · `web/src/components/micro/micro-layout.ts -> removeSectionFromMicro`
  - Given `{"layout":{"version":1,"preset":"startup","sections":[{"id":"a","kind":"grid"}]},"blocks":[{"id":"x","type":"link","sectionId":"a"}]}`
  - When `{"remove":"a"}`
  - Then `update` · result `{"layoutPresent":false,"blocks":[{"id":"x","type":"link"}]}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 5033-5099 | API schema · `MicroLayoutSection`, `MicroLayout` |
| `internal/asset/asset_test.go` | Primary 88-129 | Go checks · `TestAll5MicrositeTemplates` |
| `internal/asset/micro_layout.go` | Primary 1-261 | Domain rules · `isSafeMicroThumbnailURL`, `isPresentationCompatible`, `cloneMicroLayout` |
| `internal/asset/micro_layout_test.go` | Primary 1-377 | Go checks · `TestMicroLayoutValidationAndRoundTrip`, `TestValidateMicroDesignRejections`, `TestMicroLayoutReadinessWarnings` |
| `internal/asset/micro_upgrade_test.go` | Primary 1-162 | Go checks · `TestMicrositeUpgradeFieldsRoundTrip`, `TestMicrositeLegacyDraftWithoutUpgradeFieldsRemainsValid`, `TestMicrositeSocialItemClickMetrics` |
| `internal/asset/model.go` | Primary 367-396 | Domain rules · `MicroLayoutSection`, `MicroLayout`, `microBool` |
| `web/src/components/micro/micro-layout-panel.tsx` | Primary 1-837 | User actions · `MicroLayoutCategory`, `MicroLayoutPresetDefinition`, `MicroLayoutPanel` |
| `web/src/components/micro/micro-layout.ts` | Primary 1-650 | Client rules · `isPresentationCompatible`, `compatiblePresentationsForKind`, `supportsVariableColumns` |
| `web/src/lib/types.ts` | Primary 104-167 | Data types · `MicroLayoutPreset`, `MicroSectionKind`, `MicroSectionTone` |
| `web/tests/micro-layout.test.ts` | Primary 1-180 | Client checks · `resolveMicroLayout falls back to classic when layout is absent or preset is list`, `event preset places countdown in hero and map in split`, `removeSectionFromMicro moves blocks to unplaced without deleting them` |

# Microsite template gallery and layout previews

Microsite authoring · stage 4 · 10 files · 2430 LOC (1686 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [microsite-layouts](microsite-layouts.md)

## Behavior and critical flows [LOCK]

- [REDESIGN_CANDIDATE] Creator explores a starter microsite or applies a layout to a current draft. Thumbnail uses a desktop editor preview with ID `preview-<template.id>`, slug preview, title shortTitle and decorative visibility. Full preview permits search and link inspection before creation. Close -> focus returns to opener, zero writes. `web/src/components/create-asset.tsx -> MicrositeTemplateThumbnail` `web/tests/backend/preview-parity.spec.ts -> viewportSizes`
- Preset `{id:MicroLayoutPreset,name:string,referenceName?:string,referenceId?:number,category:Landing|Microsite|Editorial|Showcase,description:string,priority:P0|P1|P2,classic?:boolean,maxWidth:narrow|wide|full,density:comfortable|compact,sections:MicroLayoutSection[],placementRules?:{sectionId:string,accept:MicroBlockType[],max?:number,fallback?:boolean}[]}`. Kinds hero/grid/split/stack/band/footer. `web/src/components/micro/micro-layout-presets.ts -> MicroLayoutPresetDefinition` `web/src/components/micro/micro-layout-presets.ts -> MicroPlacementRule` `web/src/components/micro/micro-layout-presets.ts -> SECTION_KIND_LABELS`
- Catalog definition fields include `{id:string,name:string,referenceId:number,referenceName:string,category:Landing|Microsite|Editorial|Showcase|App,description:string,preset:MicroLayoutPreset,availability:ready|presentation|shell|adapted|not-recommended,color:string,bio:string,background:string,foreground:string,secondary:string,buttonColor?:string,buttonStyle?:MicroDesign.buttonStyle,radius?:MicroDesign.radius,enableSearch?:boolean}` plus blocks, sections and gap descriptions. `web/src/lib/micro-layout-templates.ts -> MicroLayoutTemplateDefinition` `web/tests/micro-layout-catalog.test.ts -> MICRO_LAYOUT_CATALOG`
- [INTENTIONAL_RULE] Catalog acceptance -> 20 distinct IDs AND 20 distinct reference IDs, 19 valid presets, 18 creatable starters. Two not-recommended entries excluded. Both adapted entries AND both not-recommended entries document gaps. Each references a known preset with <=20 starter blocks AND <=20 sections. `web/tests/micro-layout-catalog.test.ts -> MICRO_LAYOUT_CATALOG` `web/tests/micro-layout-catalog.test.ts -> CREATABLE_MICRO_LAYOUT_DEFINITIONS`
- Lookup by exact preset ID ELSE first (Classic list). IF list OR empty sections -> omit layout. ELSE create `{version:1,preset:id,maxWidth,density,sections}` copying each section independently. Classic starters retain blocks. Structured starters -> zero unplaced, no profile/social/search fallback, every nonfooter has blocks OR profile, safe link URLs. Unmodified at creation UNLESS adapted. Directory -> search enabled, unique catalog numbers AND distinct numbered destinations. `web/src/components/micro/micro-layout-presets.ts -> getPresetDefinition` `web/src/components/micro/micro-layout-presets.ts -> clonePresetLayout` `web/src/components/micro/micro-layout-presets.ts -> MICRO_LAYOUT_PRESETS` `web/tests/micro-layout-catalog.test.ts -> CREATABLE_MICRO_LAYOUT_TEMPLATES`
- Existing draft -> preview Startup -> unchanged draft until apply -> Undo restores previous layout OR save and reload -> publish -> public Startup with one H1. Subsequent saved Event draft leaves public Startup intact. Compare preview and published section order, heading, overflow, colors and font at 1440x900, 768x1024, 390x844. `web/tests/backend/microsite-layout.spec.ts -> applyFromLibrary` `web/tests/backend/preview-parity.spec.ts -> layout` `web/tests/backend/preview-parity.spec.ts -> viewportSizes`
- Placement -> first matching in-cap rule per block, fallback to valid nonfooter fallback or last content. Restore uses previous layout AND keyed section membership. Modified compares section count, width, density and ordered section attributes, ignoring absent/list layouts. `web/src/components/micro/micro-layout.ts -> applyPreset` `web/src/components/micro/micro-layout.ts -> restorePresetUndo` `web/src/components/micro/micro-layout.ts -> isPresetModified`

## Acceptance scenarios

- [LOCK] [MICROSITE-LAYOUT-GALLERY-001](../fixtures/microsite-layout-gallery.json) · Known preset · `web/src/components/micro/micro-layout-presets.ts -> getPresetDefinition`
  - Given `{}`
  - When `{"preset":"list"}`
  - Then `select` · result `{"name":"Classic list"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-GALLERY-002](../fixtures/microsite-layout-gallery.json) · Unknown identifier falls back · `web/src/components/micro/micro-layout-presets.ts -> getPresetDefinition`
  - Given `{}`
  - When `{"preset":"synthetic"}`
  - Then `fallback` · result `{"id":"list"}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-GALLERY-003](../fixtures/microsite-layout-gallery.json) · List omits structured data · `web/src/components/micro/micro-layout-presets.ts -> clonePresetLayout`
  - Given `{}`
  - When `{"preset":"list"}`
  - Then `resolve` · result `{"layoutPresent":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-GALLERY-004](../fixtures/microsite-layout-gallery.json) · Copy structured preset · `web/src/components/micro/micro-layout-presets.ts -> clonePresetLayout`
  - Given `{}`
  - When `{"preset":"startup"}`
  - Then `resolve` · result `{"version":1,"preset":"startup","sharedSectionObjects":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-GALLERY-005](../fixtures/microsite-layout-gallery.json) · Starter cap · `web/tests/micro-layout-catalog.test.ts -> MICRO_LAYOUT_CATALOG`
  - Given `{"knownPreset":true}`
  - When `{"blocks":20,"sections":20}`
  - Then `pass-bound` · result `{"withinCaps":true}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-GALLERY-006](../fixtures/microsite-layout-gallery.json) · Starter over cap · `web/tests/micro-layout-catalog.test.ts -> MICRO_LAYOUT_CATALOG`
  - Given `{"knownPreset":true}`
  - When `{"blocks":21,"sections":20}`
  - Then `reject-catalog` · result `{"withinCaps":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-GALLERY-007](../fixtures/microsite-layout-gallery.json) · Non-creatable entry · `web/tests/micro-layout-catalog.test.ts -> CREATABLE_MICRO_LAYOUT_DEFINITIONS`
  - Given `{}`
  - When `{"availability":"not-recommended"}`
  - Then `deny-create` · result `{"offered":false}` · effects `[]`
- [LOCK] [MICROSITE-LAYOUT-GALLERY-008](../fixtures/microsite-layout-gallery.json) · Saved draft isolation · `web/tests/backend/microsite-layout.spec.ts -> applyFromLibrary`
  - Given `{"published":"startup"}`
  - When `{"draft":"event","republish":false}`
  - Then `public-read` · result `{"preset":"startup"}` · effects `[]`

## Quirks, Redesign Candidates & Ambiguities

- The available template header ends at enableSearch. The remaining definition field types and optionality are unspecified beyond the catalog assertions. `web/src/lib/micro-layout-templates.ts -> MicroLayoutTemplateDefinition` `web/tests/micro-layout-catalog.test.ts -> MICRO_LAYOUT_CATALOG`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/components/create-asset.tsx` | Primary 66-83 | User actions · `MicrositeTemplateThumbnail` |
| `web/src/components/micro/micro-layout-presets.ts` | Primary 1-445 | Client rules · `MicroLayoutCategory`, `MicroPlacementRule`, `MicroLayoutPresetDefinition` |
| `web/src/lib/micro-layout-templates.ts` | Primary 1-758 | Client rules · `MicroLayoutAvailability`, `MicroCatalogReferenceCategory`, `MicroLayoutTemplateDefinition` · header through L30 only |
| `web/tests/backend/microsite-layout.spec.ts` | Primary 1-225 | Browser scenarios · `microsite layout library previews, applies, undoes, persists, and isolates draft edits`, `applyFromLibrary`, `tabsNoOverflow` |
| `web/tests/backend/microsite-templates-public.spec.ts` | Primary 1-41 | Browser scenarios · `all five Microsite templates publish their content for anonymous visitors` |
| `web/tests/backend/preview-parity.spec.ts` | Primary 1-94 | Browser scenarios · `Preview parity`, `Student Service Center is interactive before creation and matches its published layout`, `viewportSizes` |
| `web/tests/micro-layout-catalog.test.ts` | Primary 1-105 | Client checks · `catalog defines 20 unique entries (18 creatable + 2 not-recommended) and 19 valid presets`, `all 18 creatable catalog templates resolve cleanly with zero unplaced blocks and valid URLs`, `buildVCardContent includes public profile & links and omits hidden bio or inactive links` |
| `internal/asset/model.go` | Context (microsite-layouts) 367-396 | Domain rules · `MicroLayoutSection`, `MicroLayout`, `microBool` |
| `web/src/components/micro/micro-layout.ts` | Context (microsite-layouts) 1-650 | Client rules · `isPresentationCompatible`, `compatiblePresentationsForKind`, `supportsVariableColumns` |
| `web/src/lib/types.ts` | Context (microsite-layouts) 104-167 | Data types · `MicroLayoutPreset`, `MicroSectionKind`, `MicroSectionTone` |

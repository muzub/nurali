# Procedural SVG backgrounds and Studio

Microsite authoring · stage 4 · 8 files · 2967 LOC (2942 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-working-copies](page-working-copies.md)

## Behavior and critical flows [LOCK]

- Workspace operator toggles Random SVG via authenticated `PATCH /api/v1/workspace/features/randomSvg` with X-CSRF-Token and `{enabled:boolean}`. Pending activation -> disabled, unchecked toggle until confirmation. Success -> checked, enabled, survives reload. Simulated 503 `{code:"UNAVAILABLE",message:string}` -> error message, remain unchecked, permit retry, NEVER show success. `web/tests/backend/review-fixes.spec.ts -> feature` `web/tests/backend/review-fixes.spec.ts -> toggle`
- Page and microsite editors open Studio -> copy typed initial configuration OR use defaults, preview changes, Apply sends current config to caller and closes. Reopening reloads initial value. Published page exposes procedural config and renders the background. `web/src/components/svg-pattern-studio-dialog.tsx -> SvgPatternStudioDialog` `web/tests/backend/studio-contract.spec.ts -> pattern` `web/tests/e2e/features-and-studio.spec.ts -> enablePattern`
- Config `{type:SvgPatternType,seed?:string|number,primaryColor?:string,secondaryColor?:string,backgroundColor?:string,opacity?:number,density?:low|medium|high,scale?:number}`. Studio defaults topo-contours, new tau seed, #254f3e, #588a72, #ffffff, opacity 0.18, medium, scale 1, then overrides. Controls bound opacity 0.05..0.80 step 0.01 and scale 0.5..2 step 0.1. Palette `{id:string,name:string,background:string,primary:string,secondary:string,inks:string[],dark:boolean}`. `web/src/lib/svg-patterns.ts -> SvgPatternConfig` `web/src/lib/svg-patterns.ts -> defaultPatternConfig` `web/src/lib/svg-patterns.ts -> PatternPalette` `web/src/components/svg-pattern-studio-dialog.tsx -> SvgPatternStudioDialog`
- Category all/organic/geometric/tech/graphic/nature/transit/edu AND case-insensitive substring of label OR description. Visible types soft-blobs, topo-contours, liquid-waves, aurora-ribbons, spirograph, mesh-gradient, chladni-plate, neural-synapse, dots-grid, isometric-bloom, low-poly, bauhaus-shapes, ripple-spheres, hex-tile, bento-grid, moire-rings, truchet-maze, cyber-grid, constellation, circuit-traces, matrix-rain, halftone-dots, linear-dots, wire-terrain, memphis-doodles, terrazzo-chips, star-field, diagonal-hatch, prismatic-beams, brutalist-blocks, forest-layers, rolling-hills, sun-dawn, moon-night, desert-dunes, cloudscape, metro-map, runway-lights, nautical-compass, open-book, library-shelf, chalkboard-math. `web/src/lib/svg-patterns.ts -> SvgPatternType` `web/src/lib/svg-patterns.ts -> PatternCategory` `web/src/components/svg-pattern-studio-dialog.tsx -> SvgPatternStudioDialog`
- [INTENTIONAL_RULE] Accept but hide legacy types topography, waves, isometric-cubes, memphis and mesh-blobs from manual selection. Render these as topo-contours, liquid-waves, isometric-bloom, memphis-doodles and soft-blobs respectively. `web/src/lib/svg-patterns.ts -> generatePatternSvg` Shuffle draws from all metadata except excluded ID, chooses fallback palette, seed floor(900000*r+100000), low OR medium density, scale 1, opacity override OR 0.18. Override secondary falls back to override primary before palette secondary. `web/src/components/svg-pattern-studio-dialog.tsx -> SvgPatternStudioDialog` `web/src/lib/svg-patterns.ts -> createRandomSvgPatternConfig` `web/src/lib/svg-patterns.ts -> PATTERN_TYPES`

### Deterministic rendering

- Seed default tautan-default-seed. Numeric seed -> unsigned 32 bits. String seed -> fold UTF-16 units from 0 via `s=u32(31*s+unit)`. Zero -> 1337. Each draw uses wrapping 32-bit products and logical shifts. `s+=0x6d2b79f5; t=(s XOR (s>>15))*(1 OR s); t=(t+(t XOR (t>>7))*(61 OR t)) XOR t; return u32(t XOR (t>>14))/4294967296`. `web/src/lib/svg-patterns.ts -> createPrng` `web/src/lib/svg-patterns.ts -> generatePatternSvg`
- Trim colors -> ONLY # plus 3 OR 6 hex digits. Else primary #5a8a38, secondary #c39d67, background transparent. Default dots-grid, opacity clamp(0.2 if absent,0.04,0.85), scale clamp(value OR 1,0.4,2.5), density low 0.65/high 1.5/other 1. Generate selected shapes on 960x540 centered slice with optional background rectangle. `web/src/lib/svg-patterns.ts -> sanitizeHexColor` `web/src/lib/svg-patterns.ts -> generatePatternSvg`
- [REDESIGN_CANDIDATE] Copy SVG OR `data:image/svg+xml;utf8,` plus encoded markup. Clipboard failure -> Failed to copy SVG code OR Failed to copy Data URI. Download default tautan-pattern.svg. `web/src/lib/svg-patterns.ts -> generatePatternDataUri` `web/src/lib/svg-patterns.ts -> downloadSvgPattern` `web/src/components/svg-pattern-studio-dialog.tsx -> SvgPatternStudioDialog`

## Owner decisions

- [LEGACY_QUIRK] Shuffle can choose legacy IDs hidden in Studio. `web/src/lib/svg-patterns.ts -> createRandomSvgPatternConfig` `web/src/components/svg-pattern-studio-dialog.tsx -> SvgPatternStudioDialog`

## Acceptance scenarios

- [LOCK] [MICROSITE-DESIGN-PATTERNS-001](../fixtures/microsite-design-patterns.json) · Trim three digits · `web/src/lib/svg-patterns.ts -> sanitizeHexColor`
  - Given `{}`
  - When `{"color":" #abc "}`
  - Then `accept` · result `{"value":"#abc"}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-PATTERNS-002](../fixtures/microsite-design-patterns.json) · Reject named color · `web/src/lib/svg-patterns.ts -> sanitizeHexColor`
  - Given `{}`
  - When `{"color":"red"}`
  - Then `fallback` · result `{"value":"#274015"}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-PATTERNS-003](../fixtures/microsite-design-patterns.json) · Low opacity bound · `web/src/lib/svg-patterns.ts -> generatePatternSvg`
  - Given `{}`
  - When `{"type":"dots-grid","opacity":0.01}`
  - Then `render` · result `{"effectiveOpacity":0.04}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-PATTERNS-004](../fixtures/microsite-design-patterns.json) · High density and size cap · `web/src/lib/svg-patterns.ts -> generatePatternSvg`
  - Given `{}`
  - When `{"type":"topo-contours","density":"high","scale":8}`
  - Then `render` · result `{"densityFactor":1.5,"scale":2.5}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-PATTERNS-005](../fixtures/microsite-design-patterns.json) · Zero uses default · `web/src/lib/svg-patterns.ts -> generatePatternSvg`
  - Given `{}`
  - When `{"type":"topo-contours","scale":0}`
  - Then `render` · result `{"scale":1}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-PATTERNS-006](../fixtures/microsite-design-patterns.json) · Zero seed normalization · `web/src/lib/svg-patterns.ts -> createPrng`
  - Given `{}`
  - When `{"seed":0}`
  - Then `initialize` · result `{"state":1337}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-PATTERNS-007](../fixtures/microsite-design-patterns.json) · Activation denied by service · `web/tests/backend/review-fixes.spec.ts -> toggle`
  - Given `{"enabled":false}`
  - When `{"enabled":true,"simulatedStatus":503}`
  - Then `503` · result `{"code":"UNAVAILABLE","checked":false,"retry":true}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-PATTERNS-008](../fixtures/microsite-design-patterns.json) · Exclude previous type · `web/src/lib/svg-patterns.ts -> createRandomSvgPatternConfig`
  - Given `{}`
  - When `{"excludeType":"soft-blobs"}`
  - Then `shuffle` · result `{"canChooseSoftBlobs":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/components/svg-pattern-studio-dialog.tsx` | Primary 1-544 | User actions · `PatternCategory`, `SvgPatternConfig`, `SvgPatternStudioDialogProps` |
| `web/src/index.css` | Primary 550-785 | Layout · `.pattern-config-card`, `.pattern-thumb-wrap`, `.pattern-thumb-img` |
| `web/src/lib/svg-patterns.ts` | Primary 1-1784 | Client rules · `SvgPatternType`, `PatternCategory`, `SvgPatternConfig` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 362-428 | Browser scenarios · `SVG activation retains disabled state on failure and waits for server confirmation`, `SVG module activates and persists a published ${kind} pattern`, `savedFeature` |
| `web/tests/backend/studio-contract.spec.ts` | Primary 21-36 | Browser scenarios · `published public page returns its real procedural pattern configuration`, `published public page renders its procedural SVG background`, `item` |
| `web/tests/e2e/features-and-studio.spec.ts` | Primary 1-158 | Browser scenarios · `SVG Pattern Studio & Visual Backgrounds`, `opens SVG Pattern Studio, tweaks procedural settings, and applies pattern in Page Builder`, `configures Microsite procedural pattern background and renders on phone screen preview` |
| `web/tests/svg-patterns.test.ts` | Primary 1-137 | Client checks · `SVG Pattern Generator`, `SVG-01: sanitizeHexColor preserves valid 3/6-digit hex and rejects invalid scripts`, `SVG-03: seed determinism: identical seed produces identical SVG output` |
| `web/src/lib/types.ts` | Context (microsite-design) 185-209 | Data types · `MicroDesign` |

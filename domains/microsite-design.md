# Microsite colors, backgrounds, typography and design undo

Microsite authoring · stage 4 · 13 files · 2899 LOC (2696 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [microsite-design-patterns](microsite-design-patterns.md)

## Behavior and critical flows [LOCK]

- Working-copy editors customize styling. Editing controls disabled IF read-only. Pattern actions require workspace randomSvg. Background modes solid/gradient/image/pattern. Shuffle pattern uses current background, buttonColor then secondary as primary, reverse for secondary, fallback #35674f and opacity 0.16. `web/src/components/micro/micro-settings-panel.tsx -> MicroSettingsPanel` `web/src/lib/types.ts -> MicroDesign`
- Upload background image -> update backgroundMediaId and backgroundImage (missing values become empty) AND switch to image. Failure -> show error, retain state. Image source priority resolved editor media, library content URL, raw image. Slug blur -> slugify, ignore empty/unchanged, reject another microsite with same slug, ELSE update public /m/{slug}. `web/src/components/micro/micro-settings-panel.tsx -> MicroSettingsPanel`
- Button styles Solid, Outline, Soft Shadow, Elevate, Square, Full Round. Radius Square, Rounded, Pill, Full Round. Size base/small, placement start/center, darkBackground base/dark/darken. Independent title/bio bold, italic, align left/center/right, font, fontSize and color. Base (Default) inherits. Serif maps to Merriweather/Georgia, Mono to JetBrains Mono/Menlo/Monaco, Plus Jakarta Sans falls back to system-ui/sans-serif. Other font values pass through. `web/src/lib/types.ts -> MicroDesign` `web/src/components/micro/micro-font.ts -> microFontFamily`

### Contrast and surfaces

- Trim optional leading # then parse 3 hex digits by duplication OR 6 digits. For each channel `s=byte/255`. Linearize as `s/12.92` IF s<=0.03928 ELSE `((s+0.055)/1.055)^2.4`. Luminance `Y=0.2126R+0.7152G+0.0722B`. Dark IF Y<0.179. Ratio `R=(max(Y1,Y2)+0.05)/(min(Y1,Y2)+0.05)`. Select white IF its ratio >= #111827 ratio ELSE #111827. `web/src/lib/micro-contrast.ts -> parseHexRGB` `web/src/lib/micro-contrast.ts -> relativeLuminance` `web/src/lib/micro-contrast.ts -> isDarkColor` `web/src/lib/micro-contrast.ts -> contrastRatio` `web/src/lib/micro-contrast.ts -> contrastTextForColor`
- Ensure contrast -> keep passing foreground ELSE interpolate each channel toward white for dark background or #111827 otherwise, round and clamp bytes. First passing i/24 blend for i=1..24 wins ELSE target. Default threshold 4.5, outline 3. Effective background pattern background when active ELSE background OR #12151c. Button fill buttonColor -> secondary -> #323b4d. Control radii Square 0, Pill/Full Round 9999px, other 12px. Card radius 0 IF either style square ELSE 18px IF pill/full round ELSE 12px. `web/src/lib/micro-contrast.ts -> ensureContrast` `web/src/lib/micro-contrast.ts -> rgbToHex` `web/src/lib/micro-contrast.ts -> deriveMicroSurfaceTokens`

### Palette actions

- Palette `{id:string,name:string,tone:light|dark,background:string,secondary:string,foreground:string,buttonColor:string,patternAccent?:string,buttonStyle:MicroDesign.buttonStyle,radius:MicroDesign.radius,font:string}`. Match trimmed lowercase background AND foreground AND buttonColor. Apply -> solid, copy colors/font/style/radius, reset darkBackground to base, clear title and bio colors. Remove block text override ONLY IF contrast <4.5 against button fill for Solid/Elevate/Square/Full Round links, palette background otherwise. `web/src/lib/micro-design-palettes.ts -> MicroColorPalette` `web/src/lib/micro-design-palettes.ts -> findMatchingPaletteId` `web/src/lib/micro-design-palettes.ts -> applyColorPalettePatch`
- Random -> exclude current effective background AND button pair, choose opposite tone with probability 0.6, fallback to available pool. IF patterns disabled roll <0.55 -> solid ELSE gradient. IF enabled roll <0.35 solid, <0.65 gradient, ELSE pattern with palette colors and opacity round(0.14+0.06*r,2). Random button style forces matching radius for Square/Full Round, otherwise 65% Rounded ELSE Full Round. 70% palette font ELSE random. Clear block color AND buttonColor. `web/src/lib/micro-design-palettes.ts -> buildRandomMicroDesign`
- Result `{patch:Partial<MicroDesign>,palette:MicroColorPalette,undoSnapshot:DesignUndoSnapshot,modeLabel?:Solid|Gradient|Pattern}`. Snapshot captures mode/background/secondary/foreground/buttonColor?/buttonStyle/radius/font?/darkBackground?/pattern?/titleColor?/bioColor? and `blockOverrides:{id:string,color?:string,buttonColor?:string}[]`. Undo restores design and overrides keyed by ID, stripping overrides absent from snapshot. `web/src/lib/micro-design-palettes.ts -> ApplyPaletteResult` `web/src/lib/micro-design-palettes.ts -> RandomDesignResult` `web/src/lib/micro-design-palettes.ts -> DesignUndoSnapshot` `web/src/lib/micro-design-palettes.ts -> restoreDesignUndo`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `SvgPatternConfig` `{type:string, seed?:any, backgroundColor?:string, primaryColor?:string, secondaryColor?:string, opacity?:float64 or null, scale?:float64 or null, density?:string}` `internal/asset/model.go -> SvgPatternConfig`
- `SocialItem` `{id:string, platform:string, label?:string, icon?:string, url:string, active:boolean}` `internal/asset/model.go -> SocialItem`
- `MicroDesign` `{bio:string, avatar?:string, avatarMediaId?:string, avatarLibraryAssetId?:string, background:string, secondary:string, foreground:string, mode:string, backgroundImage?:string, backgroundMediaId?:string, backgroundLibraryAssetId?:string, buttonStyle:string, radius:string, blocks?:MicroBlock[], socials?:map[string]string, socialItems:SocialItem[], showAvatar?:boolean or null, showTitle?:boolean or null, showBio?:boolean or null, showSocials?:boolean or null, showBranding?:boolean or null, showClickCounts?:boolean or null, enableSearch?:boolean, catalogLocale?:string, category?:string, font?:string, placement?:string, buttonColor?:string, buttonSize?:string, darkBackground?:string, backgroundStyle?:string, pattern?:SvgPatternConfig or null, titleBold?:boolean or null, titleItalic?:boolean or null, titleAlign?:string, titleFont?:string, titleFontSize?:string, titleColor?:string, bioBold?:boolean or null, bioItalic?:boolean or null, bioAlign?:string, bioFont?:string, bioFontSize?:string, bioColor?:string, protected?:boolean or null, requireUiSignIn?:boolean, googleAllowedDomains?:string, password?:string, passwordSet:boolean, layout?:MicroLayout or null}` `internal/asset/model.go -> MicroDesign`

## Owner decisions

- [LEGACY_QUIRK] Invalid colors are classified dark with ratio 7, so an invalid override can survive the contrast test. `web/src/lib/micro-contrast.ts -> contrastRatio` `web/src/lib/micro-contrast.ts -> isDarkColor` `web/src/lib/micro-design-palettes.ts -> applyColorPalettePatch`

## Acceptance scenarios

- [LOCK] [MICROSITE-DESIGN-001](../fixtures/microsite-design.json) · Maximum contrast · `web/src/lib/micro-contrast.ts -> contrastRatio`
  - Given `{}`
  - When `{"hexA":"#000","hexB":"#fff"}`
  - Then `calculate` · result `{"ratio":21}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-002](../fixtures/microsite-design.json) · Invalid color fallback · `web/src/lib/micro-contrast.ts -> contrastRatio`
  - Given `{}`
  - When `{"hexA":"badcolor","hexB":"#fff"}`
  - Then `fallback` · result `{"ratio":7}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-003](../fixtures/microsite-design.json) · Threshold already met · `web/src/lib/micro-contrast.ts -> ensureContrast`
  - Given `{}`
  - When `{"fgHex":"#fff","bgHex":"#000","minRatio":21}`
  - Then `retain` · result `{"color":"#fff"}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-004](../fixtures/microsite-design.json) · Malformed length · `web/src/lib/micro-contrast.ts -> parseHexRGB`
  - Given `{}`
  - When `{"hex":"#1122"}`
  - Then `reject` · result `{"rgb":null}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-005](../fixtures/microsite-design.json) · Square takes card precedence · `web/src/lib/micro-contrast.ts -> deriveMicroSurfaceTokens`
  - Given `{}`
  - When `{"radius":"Pill","buttonStyle":"Square"}`
  - Then `derive` · result `{"controlRadius":"9999px","cardRadius":"0px"}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-006](../fixtures/microsite-design.json) · Pattern disabled · `web/src/lib/micro-design-palettes.ts -> buildRandomMicroDesign`
  - Given `{"allowPattern":false}`
  - When `{"modeRoll":0.99}`
  - Then `deny-pattern` · result `{"mode":"gradient"}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-007](../fixtures/microsite-design.json) · Pattern interval inclusive · `web/src/lib/micro-design-palettes.ts -> buildRandomMicroDesign`
  - Given `{"allowPattern":true}`
  - When `{"modeRoll":0.65}`
  - Then `choose` · result `{"mode":"pattern"}` · effects `[]`
- [LOCK] [MICROSITE-DESIGN-008](../fixtures/microsite-design.json) · Low-contrast text cleared · `web/src/lib/micro-design-palettes.ts -> applyColorPalettePatch`
  - Given `{"block":{"type":"link","color":"#fff"}}`
  - When `{"buttonStyle":"Solid","buttonColor":"#ffffff"}`
  - Then `update` · result `{"hasColor":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 5100-5158 | API schema · `MicroDesign` |
| `internal/asset/model.go` | Primary 270-281, 397-461 | Domain rules · `SvgPatternConfig`, `SocialItem`, `MicroDesign` |
| `web/src/components/micro/micro-font.ts` | Primary 1-8 | Client rules · `microFontFamily` |
| `web/src/components/micro/micro-settings-panel.tsx` | Primary 1-1058 | User actions · `MicroColorPalette`, `CATEGORY_OPTIONS`, `FONT_OPTIONS` |
| `web/src/index.css` | Primary 2709-3007, 3053-3113 | Layout · `.micro-compact-block`, `.micro-row-bar`, `.micro-drag-handle` |
| `web/src/lib/micro-contrast.ts` | Primary 1-150 | Client rules · `RgbTuple`, `parseHexRGB`, `rgbToHex` |
| `web/src/lib/micro-design-palettes.ts` | Primary 1-556 | Client rules · `MicroColorPalette`, `BlockColorOverride`, `DesignUndoSnapshot` |
| `web/src/lib/types.ts` | Primary 185-209 | Data types · `MicroDesign` |
| `web/tests/backend/microsite-design-2310.spec.ts` | Primary 1-190 | Browser scenarios · `Design background and selected font survive save, publish and anonymous visit`, `all themes, fonts, custom colors, gradient and button designs publish correctly`, `edit` |
| `web/tests/backend/microsite-style-variants.spec.ts` | Primary 1-31 | Browser scenarios · `divider and countdown styles survive save and appear publicly`, `blocks`, `add` |
| `web/tests/micro-design-palettes.test.ts` | Primary 1-182 | Client checks · `MICRO_COLOR_PALETTES has 20 unique entries (12 light + 8 dark) meeting WCAG AA/AAA`, `buildRandomMicroDesign with allowPattern=true generates low-opacity palette-matched patterns`, `applyColorPalettePatch and restoreDesignUndo round-trip design and block overrides` |
| `internal/platform/http/microsite_social_test.go` | Context (microsite-profile) 1-66 | Go checks · `TestMicrositeHandler_SocialItemClickValidation` |
| `web/tests/svg-patterns.test.ts` | Context (microsite-design-patterns) 1-137 | Client checks · `SVG Pattern Generator`, `SVG-01: sanitizeHexColor preserves valid 3/6-digit hex and rejects invalid scripts`, `SVG-03: seed determinism: identical seed produces identical SVG output` |

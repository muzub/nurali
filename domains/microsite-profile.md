# Profile visibility, social links and contact download

Microsite authoring · stage 4 · 16 files · 2145 LOC (710 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [microsite-media](microsite-media.md)

## Behavior and critical flows [LOCK]

- Author configures identity. Avatar and title visible by default, bio requires visibility AND a truthy value. Hide entire header IF all three absent. Title and bio alignment each prefer field override, then layout section alignment, then left for start placement ELSE center. Classic fallback always center. Branding requires show. `web/src/components/micro/micro-profile-header.tsx -> ProfileHeader` `web/src/components/micro/micro-social-tray.tsx -> PoweredBy`
- Design input `{socialItems?:SocialItem[],socials:Record<string,string>,showAvatar?:boolean,showTitle?:boolean,showBio?:boolean,showSocials?:boolean,showBranding?:boolean,bio:string,avatar:string,avatarMediaId?:string,avatarLibraryAssetId?:string}`. Item `{id:string,platform:string,label?:string,icon?:string,url:string,active:boolean}`. IF ordered items non-null use them even when empty. ELSE convert truthy legacy entries in order, key -> ID/platform/label, icon lookup, active true. `web/src/lib/types.ts -> MicroDesign` `web/src/lib/types.ts -> SocialItem` `web/src/components/micro/micro-utils.ts -> legacySocialItems` `web/src/components/micro/micro-utils.ts -> socialItemsForDesign`
- Editable -> append active Instagram with empty URL. ID = lowercase platform, nonalphanumeric runs to hyphens, strip edge hyphens OR social. Collision -> first free suffix -2, -3, etc. Changes write ordered items. Custom changes platform only. Preset changes icon and replaces label ONLY IF missing OR equal to old platform. Remove by ID. Reject moves outside array and disable edits when read-only. `web/src/components/micro/micro-social.tsx -> SocialItemsEditor` `web/src/components/micro/micro-utils.ts -> socialPlatformId`
- Icon groups General, Communication, Media, Places & Travel, Community & Life. `web/src/components/micro/micro-icon-registry.ts -> microIconGroups` Icon picker filters names by case-insensitive substring, removes empty groups. Platform icon lookup ignores case with Globe default. Unknown registry name -> Link2. URL hints include Instagram -> Camera, WhatsApp -> MessageCircle, YouTube -> SquarePlay, mailto -> Mail, tel -> Phone. `web/src/components/micro/micro-icons.tsx -> IconPicker` `web/src/components/micro/micro-icons.tsx -> MicroIcon` `web/src/components/micro/micro-utils.ts -> socialPlatformIcon` `web/src/components/micro/micro-utils.ts -> detectIconFromUrl`

### Visitor links and measurement

- Blur -> trim URL. Empty permitted. Email strips mailto prefix then checks single @ and dotted domain without whitespace or accepts blank. Other URLs require HTTP(S) prefix OR dotted address prefix. Invalid -> toast. Render ONLY IF showSocials not false AND item active not false AND trimmed URL nonempty AND href passes resolution. Plain valid email -> mailto, prefixed email and web targets use safe URL policy. Label = trimmed label OR platform. `web/src/components/micro/micro-social.tsx -> validateSocialUrl` `web/src/components/micro/micro-social.tsx -> looksLikeEmail` `web/src/components/micro/micro-utils.ts -> visibleSocialItems` `web/src/components/micro/micro-utils.ts -> socialItemHref` `web/src/components/micro/micro-utils.ts -> socialItemLabel` `web/src/components/micro/micro-social-tray.tsx -> SocialTray`
- Editor click -> prevent navigation and select socialsTray. Visitor -> track item and navigate. Non-email opens new tab with noopener noreferrer. The public click handler receives body `{blockId:"social:<id>"}`. Active URL or legacy key -> 200. Inactive, empty URL or unknown -> 400. `web/src/components/micro/micro-social-tray.tsx -> SocialTray` `internal/platform/http/microsite_social_test.go -> TestMicrositeHandler_SocialItemClickValidation`
- Download vCard locally, no network. UTF-8 text/vcard, slug OR contact with characters outside [A-Za-z0-9_-] replaced by hyphens, extension .vcf. Emit CRLF including final terminator. BEGIN:VCARD -> VERSION:3.0 -> FN trimmed title OR Contact -> NOTE trimmed visible nonempty bio -> first nonempty tel and mailto plus first HTTP(S) URL encountered in active link blocks -> END:VCARD. Escape backslash, newline, semicolon and comma in text fields, URL emitted raw. `web/src/lib/micro-vcard.ts -> downloadVCard` `web/src/lib/micro-vcard.ts -> buildVCardContent` `web/src/lib/micro-vcard.ts -> escapeVCard`
- Video parser -> require safe URL on youtu.be or www.youtu.be with single ID path OR youtube.com/youtube-nocookie.com and subdomains with /watch?v=ID OR /embed/, /shorts/, /live/, /v/ ID path. ID exactly 11 word/hyphen characters. Parse failure -> empty. Direct video requires .mp4 OR .webm optionally followed by query. Slider duration = finite input >=1500 ms ? min(input,60000) : 5000. `web/src/components/micro/micro-utils.ts -> youtubeVideoId` `web/src/components/micro/micro-utils.ts -> directVideoUrl` `web/src/components/micro/micro-utils.ts -> sliderDurationMs`

- [LOCK] Click body {blockId:string}. HTTP 400 keys are INVALID_SLUG for missing slug, INVALID_JSON for malformed body, MISSING_BLOCK_ID for missing ID, INVALID_BLOCK_ID for unfound OR inactive target. A social:{id} target qualifies via active matching block OR nonempty legacy destination OR matching active social item with nonblank trimmed URL. `internal/platform/http/microsite_handler.go -> MicrositeHandler.HandlePublicMicrositeClick`

## Owner decisions

- [LEGACY_QUIRK] Export uses the asset title even if showTitle is false. `web/src/lib/micro-vcard.ts -> buildVCardContent`

## Acceptance scenarios

- [LOCK] [MICROSITE-PROFILE-001](../fixtures/microsite-profile.json) · Empty list suppresses legacy · `web/src/components/micro/micro-utils.ts -> socialItemsForDesign`
  - Given `{"socials":{"custom":"https://example.test"}}`
  - When `{"socialItems":[]}`
  - Then `resolve` · result `{"items":[]}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-002](../fixtures/microsite-profile.json) · Duplicate platform · `web/src/components/micro/micro-utils.ts -> socialPlatformId`
  - Given `{"existing":["instagram","instagram-2"]}`
  - When `{"platform":"Instagram"}`
  - Then `assign` · result `{"id":"instagram-3"}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-003](../fixtures/microsite-profile.json) · Malformed address · `web/src/components/micro/micro-utils.ts -> socialItemHref`
  - Given `{}`
  - When `{"platform":"Email","url":"bad"}`
  - Then `reject` · result `{"href":""}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-004](../fixtures/microsite-profile.json) · Active link · `internal/platform/http/microsite_social_test.go -> TestMicrositeHandler_SocialItemClickValidation`
  - Given `{"active":true,"url":"https://example.test","id":"a"}`
  - When `{"blockId":"social:a"}`
  - Then `200` · result `{"accepted":true}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-005](../fixtures/microsite-profile.json) · Inactive link · `internal/platform/http/microsite_social_test.go -> TestMicrositeHandler_SocialItemClickValidation`
  - Given `{"active":false,"url":"https://example.test","id":"a"}`
  - When `{"blockId":"social:a"}`
  - Then `400` · result `{"accepted":false}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-006](../fixtures/microsite-profile.json) · Provider lookalike · `web/src/components/micro/micro-utils.ts -> youtubeVideoId`
  - Given `{}`
  - When `{"url":"https://notyoutube.com/watch?v=ABCDEFGHIJK"}`
  - Then `reject` · result `{"id":""}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-007](../fixtures/microsite-profile.json) · Minimum · `web/src/components/micro/micro-utils.ts -> sliderDurationMs`
  - Given `{}`
  - When `{"intervalMs":1500}`
  - Then `resolve` · result `{"durationMs":1500}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-008](../fixtures/microsite-profile.json) · Upper cap · `web/src/components/micro/micro-utils.ts -> sliderDurationMs`
  - Given `{}`
  - When `{"intervalMs":60001}`
  - Then `resolve` · result `{"durationMs":60000}` · effects `[]`
- [LOCK] [MICROSITE-PROFILE-009](../fixtures/microsite-profile.json) · Do not export hidden biography · `web/src/lib/micro-vcard.ts -> buildVCardContent`
  - Given `{"title":"Example"}`
  - When `{"showBio":false,"bio":"Demo","blocks":[]}`
  - Then `download` · result `{"notePresent":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/microsite_social_test.go` | Primary 1-66 | Go checks · `TestMicrositeHandler_SocialItemClickValidation` |
| `web/src/components/micro/micro-icon-registry.ts` | Primary 1-22 | Client rules · `microIconRegistry`, `microIconGroups`, `microIconNames` |
| `web/src/components/micro/micro-icons.tsx` | Primary 1-86 | User actions · `MicroIcon`, `IconPicker`, `groups` |
| `web/src/components/micro/micro-profile-header.tsx` | Primary 1-135 | User actions · `ProfileHeaderProps`, `ProfileHeader`, `alignClass` |
| `web/src/components/micro/micro-social-tray.tsx` | Primary 1-77 | User actions · `SocialTrayProps`, `SocialTray`, `PoweredBy` |
| `web/src/components/micro/micro-social.tsx` | Primary 1-105 | User actions · `SocialItemsEditor`, `looksLikeEmail`, `validateSocialUrl` |
| `web/src/components/micro/micro-utils.ts` | Primary 330-371, 376-420 | Client rules · `socialPlatformIcon`, `socialPlatformId`, `legacySocialItems` |
| `web/src/lib/micro-vcard.ts` | Primary 1-63 | Client rules · `buildVCardContent`, `downloadVCard`, `escapeVCard` |
| `web/src/lib/types.ts` | Primary 184 · Context (microsite-design) 185-209 | Data types · `SocialItem`, `MicroDesign` |
| `web/tests/backend/microsite-profile-input.spec.ts` | Primary 1-44 | Browser scenarios · `profile title, bio and uploaded avatar survive reload and appear publicly`, `upload` |
| `web/tests/backend/microsite-social-variants.spec.ts` | Primary 1-24 | Browser scenarios · `social links preserve platform, order and visibility through publication` |
| `api/openapi.yaml` | Context (microsite-design) 5100-5158 | API schema · `MicroDesign` |
| `internal/asset/model.go` | Context (microsite-design) 270-281, 397-461 · Context (microsite-media) 462-480 | Domain rules · `SvgPatternConfig`, `SocialItem`, `MicroDesign` |
| `web/src/components/micro/micro-media.ts` | Context (microsite-media) 1-36 | Client rules · `MicroUploadKind`, `MicroMediaResult`, `isImageFile` |
| `web/src/components/micro/micro-renderer.tsx` | Context (microsite-media) 289-417, 472-503 | User actions · `ImageBlock`, `VideoBlock`, `AudioBlock` |
| `web/src/components/micro/micro-settings-panel.tsx` | Context (microsite-design) 1-1058 | User actions · `MicroColorPalette`, `CATEGORY_OPTIONS`, `FONT_OPTIONS` |

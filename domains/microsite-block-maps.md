# Map block parsing, short-link resolution and display

Microsite authoring · stage 4 · 11 files · 2498 LOC (580 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [microsite-blocks](microsite-blocks.md)

## Behavior and critical flows [LOCK]

- Author enters `{url?:string,title?:string,address?:string,mapQuery?:string,mapLabel?:string}`. Trim pasted URL, patch immediately. IF parsed place and empty or generic title (Find us, Location, Map ignoring case) -> fill title. Fill mapQuery only when empty. IF string contains maps.app.goo.gl OR goo.gl/maps then issue encoded resolver GET. Successful name replaces query, replaces generic title only. Coordinates alone trigger success indication without writing coordinates. Non-OK result or network error leaves local edits. Preview waits 700 ms after last change. `web/src/components/micro/micro-blocks.tsx -> MicroBlockCard` `web/src/components/micro/micro-blocks.tsx -> DebouncedMapFrame` `web/src/components/micro/micro-utils.ts -> MapSource`

### Client conversion

- Parsed result `{url:string,placeName?:string,embedUrl?:string}`. Empty -> empty URL. Quoted src OR raw /maps/embed or output=embed -> require HTTPS google.com or subdomain, NO user information, default/443 port, path prefix /maps. Reject -> empty URL. Accepted -> normalized URL used for both url and embedUrl. `web/src/components/micro/micro-utils.ts -> parseGoogleMapsUrl` `web/src/components/micro/micro-utils.ts -> safeGoogleMapsEmbedUrl`
- Else first match -> /place/ segment stopping at slash/@/?/#, /search/ segment stopping at slash/?/#, signed decimal coordinate pair after @ or q= or ll=, q/query parameter, daddr parameter, then non-HTTP text. Replace plus with spaces before percent decoding, retain normalized undecoded value on malformed escapes. Build `https://www.google.com/maps?q=<encoded place or lat,lng>&output=embed`. Unrecognized HTTP URL -> retain URL without embed. `web/src/components/micro/micro-utils.ts -> parseGoogleMapsUrl` `web/src/components/micro/micro-utils.ts -> decodeMapPart`
- Sanitize free text -> delete angle brackets, ampersand, quotes, backtick, backslash -> collapse whitespace -> trim -> first 160 UTF-16 units. Object embed -> parsed URL first ELSE sanitized title plus address OR mapQuery joined by comma-space, dropping generic parts. Open -> HTTP(S) through safe URL policy ELSE sanitized title with address OR query including generic title -> `https://www.google.com/maps/search/?api=1&query=<encoded>`. Empty fallback -> no destination. `web/src/components/micro/micro-utils.ts -> sanitizeMapQuery` `web/src/components/micro/micro-utils.ts -> mapEmbedUrl` `web/src/components/micro/micro-utils.ts -> mapOpenUrl`
- Visitor sees title, address OR query, Load map cover before iframe. Non-thumbnail editor loads directly and suppresses navigation. Lazy frame allows scripts, same-origin and popups with strict-origin-when-cross-origin referrer. Link label mapLabel OR Open in Google Maps, new tab with noopener noreferrer. Both targets missing -> editor prompt OR Location coming soon. `web/src/components/micro/micro-renderer.tsx -> MapBlock`

### Public resolver

- IF limiter configured -> key resolve-map:<client IP>, 15/min before URL validation. Denial OR limiter error -> 429 RATE_LIMIT_EXCEEDED. Trim url, require nonempty valid HTTPS, no user info, port absent OR 443 ELSE 400 INVALID_URL. Host lowercase equals google.com or goo.gl OR ends with corresponding dot-prefixed domain ELSE 400 UNSUPPORTED_DOMAIN. `internal/platform/http/server.go -> handleResolveMap` `internal/platform/http/server.go -> isGoogleMapsHost`
- GET timeout 5 seconds. Request build error -> 500 REQUEST_FAILED. Redirect -> stop and keep last response when prior requests >=6, otherwise revalidate all host/HTTPS/user/port conditions. Fetch failure including rejected redirect -> 502 UPSTREAM_ERROR. Response -> 200 `{success:true,originalUrl:string,resolvedUrl:string,placeName:string,lat:string,lng:string,embedUrl:string}`. `internal/platform/http/server.go -> handleResolveMap`
- Parse final URL -> first nonempty decoded /place/ then /search/ then q or query. Extract coordinate strings independently. Build `https://maps.google.com/maps?q=<query-escaped name>&output=embed` ELSE use lat,lng if present ELSE empty string. `internal/platform/http/server.go -> parseGoogleMapsDestination` `internal/platform/http/map_resolver_test.go -> TestParseGoogleMapsDestination`

- [LOCK] Pattern `@(-?\d+\.\d+),(-?\d+\.\d+)` is unanchored. Both captures require decimal digits on each side of the point, permit a leading minus, and exclude plus signs and intervening whitespace. `internal/platform/http/server.go -> coordRegex`
- [LOCK] Use the first raw URL match as latitude then longitude. IF placeName is nonempty it wins for embedding, ELSE use both coordinates when present. `internal/platform/http/server.go -> parseGoogleMapsDestination`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [LOCK] `GET /api/v1/public/resolve-map` | route policy | ?url | 200 {success, originalUrl, resolvedUrl, placeName, lat, lng, embedUrl} | `internal/platform/http/server.go -> GET /api/v1/public/resolve-map` `internal/platform/http/server.go -> handleResolveMap` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| handleResolveMap | 429 `RATE_LIMIT_EXCEEDED` — Too many map resolution requests. Please wait a moment.<br>400 `INVALID_URL` — URL query parameter is required<br>400 `INVALID_URL` — A valid HTTPS URL on the standard port is required<br>400 `UNSUPPORTED_DOMAIN` — Only Google Maps URLs are supported<br>502 `UPSTREAM_ERROR` — Failed to resolve Google Maps link<br>500 `REQUEST_FAILED` — Failed to build Google Maps request | `internal/platform/http/server.go -> handleResolveMap` |

## Owner decisions

- [LEGACY_QUIRK] Resolver treats a completed upstream HTTP exchange as success without checking status or requiring a parsed place. `internal/platform/http/server.go -> handleResolveMap`
- [LEGACY_QUIRK] Async short-link results may overwrite newer edits because the callback uses the earlier title check and block ID. `web/src/components/micro/micro-blocks.tsx -> MicroBlockCard`

## Acceptance scenarios

- [LOCK] [MICROSITE-BLOCK-MAPS-001](../fixtures/microsite-block-maps.json) · Rate limit before validation · `internal/platform/http/server.go -> handleResolveMap`
  - Given `{"limiterAllowed":false}`
  - When `{"url":""}`
  - Then `429` · result `{"code":"RATE_LIMIT_EXCEEDED"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-MAPS-002](../fixtures/microsite-block-maps.json) · Reject nonstandard port · `internal/platform/http/server.go -> handleResolveMap`
  - Given `{}`
  - When `{"url":"https://maps.google.com:8443/maps"}`
  - Then `400` · result `{"code":"INVALID_URL"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-MAPS-003](../fixtures/microsite-block-maps.json) · Reject unrelated host · `internal/platform/http/server.go -> handleResolveMap`
  - Given `{}`
  - When `{"url":"https://example.test/maps"}`
  - Then `400` · result `{"code":"UNSUPPORTED_DOMAIN"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-MAPS-004](../fixtures/microsite-block-maps.json) · Place beats coordinates · `internal/platform/http/server.go -> parseGoogleMapsDestination`
  - Given `{}`
  - When `{"url":"https://www.google.com/maps/place/Test+Park/@1.123456,2.123456,17z"}`
  - Then `parse` · result `{"placeName":"Test Park","lat":"1.123456","lng":"2.123456","embedUrl":"https://maps.google.com/maps?q=Test+Park&output=embed"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-MAPS-005](../fixtures/microsite-block-maps.json) · Incomplete encoding · `web/src/components/micro/micro-utils.ts -> parseGoogleMapsUrl`
  - Given `{}`
  - When `{"raw":"https://www.google.com/maps/place/Test%2"}`
  - Then `parse` · result `{"placeName":"Test%2","embedUrl":"https://www.google.com/maps?q=Test%252&output=embed"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-MAPS-006](../fixtures/microsite-block-maps.json) · Reject non-map path · `web/src/components/micro/micro-utils.ts -> safeGoogleMapsEmbedUrl`
  - Given `{}`
  - When `{"raw":"https://www.google.com/search"}`
  - Then `reject` · result `{"url":""}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-MAPS-007](../fixtures/microsite-block-maps.json) · Remove markup characters · `web/src/components/micro/micro-utils.ts -> sanitizeMapQuery`
  - Given `{}`
  - When `{"value":" A   & B "}`
  - Then `sanitize` · result `{"query":"A B"}` · effects `[]`
- [LOCK] [MICROSITE-BLOCK-MAPS-008](../fixtures/microsite-block-maps.json) · Wait for quiet period · `web/src/components/micro/micro-blocks.tsx -> DebouncedMapFrame`
  - Given `{"current":"A"}`
  - When `{"replacement":"B","elapsedMs":699}`
  - Then `wait` · result `{"display":"A"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/map_resolver_test.go` | Primary 1-131 | Go checks · `TestParseGoogleMapsDestination`, `TestHandleResolveMapValidation`, `TestHandleResolveMapRateLimiting` |
| `internal/platform/http/server.go` | Primary 479-482, 756-885 | HTTP handling · `GET /api/v1/public/resolve-map` |
| `web/src/components/micro/micro-blocks.tsx` | Primary 106-140 · Context (microsite-blocks) 1-44, 83-105, 141-1318 | User actions · `DebouncedMapFrame`, `timer`, `BlockOps` |
| `web/src/components/micro/micro-renderer.tsx` | Primary 442-471 | User actions · `MapBlock` |
| `web/src/components/micro/micro-utils.ts` | Primary 127-329 | Client rules · `sanitizeMapQuery`, `ParsedGoogleMapsUrl`, `parseGoogleMapsUrl` |
| `web/tests/backend/microsite-map-input.spec.ts` | Primary 1-47 | Browser scenarios · `Maps accepts incomplete encoded links and publishes all configured fields` |
| `api/openapi.yaml` | Context (microsite-blocks) 4966-5032 | API schema · `MicroBlock` |
| `internal/asset/model.go` | Context (microsite-blocks) 306-366 | Domain rules · `MicroSlide`, `MicroBlock` |
| `web/src/lib/micro-catalog.ts` | Context (microsite-blocks) 1-217 | Client rules · `MicroCatalogEntry`, `MicroCatalogGroup`, `normalizeCatalogQuery` |
| `web/src/lib/types.ts` | Context (microsite-blocks) 168-183 | Data types · `MicroSlide`, `MicroBlockType`, `MicroBlock` |
| `web/tests/microsite-blocks.test.ts` | Context (microsite-blocks) 1-312 | Client checks · `createMicroBlock provisions sensible defaults for every supported type`, `text block provisions defaults with spoiler and rich formatting support`, `countdownState reports remaining time, ended, and invalid targets` |

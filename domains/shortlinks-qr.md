# QR images for public destinations

Short links (pilot) · stage 1 · 14 files · 1847 LOC (754 primary) · 2 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [shortlinks-access](shortlinks-access.md)

## Behavior and critical flows [LOCK]

- Workspace operator -> GET by asset UUID -> require authenticated workspace lookup AND project access. Missing OR foreign asset -> 404 NOT_FOUND. No publication check in this handler. Visitor -> public GET by nonempty slug -> ONLY IF asset exists AND status=published, else 404 NOT_FOUND. A scan opens the public route with its own access checks. `internal/platform/http/qr_handler.go -> HandleGetAssetQR` `internal/platform/http/qr_handler.go -> HandleGetPublicQR` `internal/platform/http/qr_handler_test.go -> TestAssetQR_TenantAndProjectAuthorization` `internal/platform/http/redirect_handler.go -> HandleRedirect`
- Encode one URL. `path = type==microsite ? "/m/"+slug : type==link ? "/s/"+slug : "/p/"+slug`. Use configured HTTP(S) base with host, trim trailing path slashes, append path, clear raw path, query AND fragment. Without valid base use TLS ? https : http AND request Host. `internal/platform/http/qr_handler.go -> renderQR` `internal/platform/http/qr_handler.go -> parsePublicBaseURL` `internal/platform/http/qr_handler.go -> resolvePublicURL`
- [INTENTIONAL_RULE] IF configured AND requested hosts are both localhost OR loopback IPs AND their ports match, substitute request Host on the configured base. Preserve configured scheme. `internal/platform/http/qr_handler.go -> loopbackHost` `internal/platform/http/qr_handler.go -> resolvePublicURL` `internal/platform/http/qr_public_url_test.go -> TestQRPublicURLUsesApplicationBase`
- Both GETs accept optional query `{format:string="svg",size:int=512,fg:string="#10b981",bg:string="#ffffff"}`. ONLY lower(format)=="png" selects PNG. Positive parsed size sets PNG request capped at 2048, else 512. SVG uses viewBox side bitmapWidth+2*4 independent of requested size. Both use medium correction. Blank content -> generation error. `internal/platform/http/qr_handler.go -> renderQR` `internal/qr/service.go -> GeneratePNG` `internal/qr/service.go -> GenerateSVG`
- Trim color, strip leading #, expand RGB to RRGGBB, parse hex or fall back to default per channel. Accept transparent ignoring case. SVG escapes title AND omits transparent background. Success -> 200 binary image/png OR image/svg+xml, nosniff, inline filename `tautan-{slug}.{png|svg}`. Generation failure -> 500 QR_ERROR. `internal/qr/service.go -> parseHexColor` `internal/qr/service.go -> normalizeHex` `internal/qr/service.go -> GenerateSVG` `internal/platform/http/qr_handler.go -> renderQR` `internal/qr/remediation_test.go -> TestReview2110SVGColorCannotInjectMarkup`
- Short Links -> QR dialog -> download PNG (300 DPI) OR SVG (Vector) -> decode -> visit published link. PNG helper replaces existing pHYs with 11811 pixels/meter on both axes after IHDR. Errors include `Invalid PNG image.`, `Truncated PNG image.`, `PNG header is missing.` `web/tests/backend/short-link-qr-scan.spec.ts -> scan` `web/src/lib/qr-download.ts -> pngAt300Dpi`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/qr` | session AND project access | `?format, ?size, ?fg, ?bg` | `200 PNG or SVG` | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/qr` `internal/platform/http/qr_handler.go -> HandleGetAssetQR` |
| [LOCK] `GET /api/v1/public/qr/{slug}` | public AND published | `?format, ?size, ?fg, ?bg` | `200 PNG or SVG` | `internal/platform/http/server.go -> GET /api/v1/public/qr/{slug}` `internal/platform/http/qr_handler.go -> HandleGetPublicQR` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetAssetQR | 400 `INVALID_ID` — Invalid asset ID<br>401 `UNAUTHORIZED` — Authentication required<br>404 `NOT_FOUND` — Asset not found<br>403 `FORBIDDEN` — You do not have access to this asset's project | `internal/platform/http/qr_handler.go -> HandleGetAssetQR` |
| HandleGetPublicQR | 400 `INVALID_SLUG` — Slug is required<br>404 `NOT_FOUND` — Published asset not found | `internal/platform/http/qr_handler.go -> HandleGetPublicQR` |

## Acceptance scenarios

- [LOCK] [SHORTLINKS-QR-001](../fixtures/shortlinks-qr.json) · Unpublished slug · `internal/platform/http/qr_handler.go -> HandleGetPublicQR`
  - Given `{"status":"draft"}`
  - When `{"slug":"test"}`
  - Then `404` · result `{"code":"NOT_FOUND"}` · effects `[]`
- [LOCK] [SHORTLINKS-QR-002](../fixtures/shortlinks-qr.json) · Project unavailable · `internal/platform/http/qr_handler.go -> HandleGetAssetQR`
  - Given `{"authenticated":true,"workspaceMatch":true,"canAccessProject":false}`
  - When `{"id":"00000000-0000-4000-8000-000000000011"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [SHORTLINKS-QR-003](../fixtures/shortlinks-qr.json) · Published link defaults · `internal/platform/http/qr_handler.go -> renderQR`
  - Given `{"status":"published","type":"link","base":"https://example.invalid/app/"}`
  - When `{"slug":"sample"}`
  - Then `200` · result `{"encoded":"https://example.invalid/app/s/sample","mime":"image/svg+xml"}` · effects `[]`
- [LOCK] [SHORTLINKS-QR-004](../fixtures/shortlinks-qr.json) · Bound PNG request · `internal/qr/service.go -> GeneratePNG`
  - Given `{"content":"https://example.invalid/s/test"}`
  - When `{"size":2049}`
  - Then `success` · result `{"size":2048}` · effects `[]`
- [LOCK] [SHORTLINKS-QR-005](../fixtures/shortlinks-qr.json) · Match local port · `internal/platform/http/qr_handler.go -> resolvePublicURL`
  - Given `{"base":"http://localhost:9000/base/?x=1"}`
  - When `{"host":"127.0.0.1:9000","path":"/m/test"}`
  - Then `success` · result `{"url":"http://127.0.0.1:9000/base/m/test"}` · effects `[]`
- [LOCK] [SHORTLINKS-QR-006](../fixtures/shortlinks-qr.json) · Invalid color · `internal/qr/service.go -> normalizeHex`
  - Given `{"fallback":"#ffffff"}`
  - When `{"value":"bogus"}`
  - Then `fallback` · result `{"color":"#ffffff"}` · effects `[]`
- [LOCK] [SHORTLINKS-QR-007](../fixtures/shortlinks-qr.json) · Malformed identifier at GET /api/v1/assets/{id}/qr · `internal/platform/http/qr_handler.go -> HandleGetAssetQR`
  - Given `{"access":"authorized"}`
  - When `{"operation":"GET /api/v1/assets/{id}/qr","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`
- [LOCK] [SHORTLINKS-QR-008](../fixtures/shortlinks-qr.json) · Missing authenticated principal at GET /api/v1/assets/{id}/qr · `internal/platform/http/qr_handler.go -> HandleGetAssetQR`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/assets/{id}/qr"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2504-2576 | API schema · `/api/v1/assets/{id}/qr`, `/api/v1/public/qr/{slug}` |
| `internal/platform/http/qr_handler.go` | Primary 1-190 | HTTP handling · `QRHandler`, `parsePublicBaseURL`, `QRHandler.SetPublicBaseURL` |
| `internal/platform/http/qr_handler_test.go` | Primary 1-139 | Go checks · `TestPublicQRSVGIsNonsniffableAndEscapesAssetText`, `TestAssetQR_TenantAndProjectAuthorization` |
| `internal/platform/http/qr_public_url_test.go` | Primary 1-27 | Go checks · `TestQRPublicURLUsesApplicationBase` |
| `internal/platform/http/server.go` | Primary 483-488 · Context (shortlinks-forwarding) 471-478 | HTTP handling · `GET /api/v1/assets/{id}/qr`, `GET /api/v1/public/qr/{slug}`, `GET /s/{code}` |
| `internal/qr/qr_test.go` | Primary 1-76 | Go checks · `TestGeneratePNG`, `TestGenerateSVG`, `TestEmptyContentError` |
| `internal/qr/remediation_test.go` | Primary 1-40 | Go checks · `TestReview2110SVGColorCannotInjectMarkup` |
| `internal/qr/service.go` | Primary 1-163 | Domain rules · `Options`, `DefaultOptions`, `Service` |
| `web/src/lib/qr-download.ts` | Primary 1-21 | Client rules · `pngAt300Dpi`, `binary`, `result` |
| `web/tests/backend/short-link-qr-scan.spec.ts` | Primary 1-19 | Browser scenarios · `downloaded QR PNG and SVG decode to the published link and work for a visitor`, `scan`, `visitor` |
| `internal/asset/model.go` | Context (shortlinks-access) 481-512, 652-682 | Domain rules · `ShortLinkSettings`, `PublicLinkDTO` |
| `internal/platform/http/redirect_handler.go` | Context (shortlinks-forwarding) 1-141 | HTTP handling · `RedirectHandler`, `NewRedirectHandler`, `RedirectHandler.SetRateLimiter` |
| `web/src/lib/go-api.ts` | Context (shortlinks-access) 1225-1334 | Client API · `BackendPublicLink`, `mapPublicLinkToAsset`, `loadGoPublicLink` |
| `web/src/views/short-links.tsx` | Context (shortlinks-access) 1-771 | Screen · `ShortLinkDialog`, `ShortLinkEditor`, `THEME_OPTIONS` |

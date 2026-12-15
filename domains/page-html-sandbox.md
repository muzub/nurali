# Standalone HTML validation and response collection

Pages & templates · stage 3 · 18 files · 1954 LOC (690 primary) · 1 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [page-working-copies](page-working-copies.md)

## Behavior and critical flows [LOCK]

- Authenticated actor -> validate HTML, 200 ValidationResult. Editable page -> drop/select nonempty .htm OR .html (case-insensitive), <=500000 bytes -> inspect -> save file name, source, fields and htmlCollect=false -> preview. Activate -> htmlCollect=true AND collectResponses=true, union existing report visibleFields with nonsensitive field IDs. `internal/platform/http/integration_handler.go -> HandleValidateHTML` `web/src/components/html-uploader.tsx -> HtmlUploader`

### Validator and frame

- Server -> reject raw input >512000 bytes OR whitespace only -> neutralize base, http-equiv meta, object, embed and iframe, rewrite form actions to about:blank -> insert CSP and viewport into head, synthesizing missing structure. size_bytes measures resulting HTML. has_inputs = field count >0 OR form count >0. `internal/htmlsandbox/policy.go -> MaxHTMLSizeBytes` `internal/htmlsandbox/validator.go -> ValidateAndSanitizeHTML`
- Scan input/select/textarea, skip submit/button/reset/image. Use trimmed name ELSE trimmed ID ELSE field_(index+1). Reject __proto__, constructor OR prototype case-insensitively. Deduplicate exact names, <=100 distinct fields. ID = html-{zero-based position}, type defaults text. Sensitive = password OR hidden type OR name containing token/pin/secret/password ignoring case. `internal/htmlsandbox/policy.go -> MaxFormFieldCount` `internal/htmlsandbox/validator.go -> ValidateAndSanitizeHTML`
- Browser `HtmlField{id:string,name:string,label:string,type:string,required:boolean,sensitive:boolean}`. Group by form index and name capped at 150 characters, use field-N fallback. Label = first label OR aria-label OR normalized name, <=250. Sensitive types password/hidden/email/tel OR name matching email/phone/whatsapp/secret/token/pin ignoring case. `web/src/lib/html-sandbox.ts -> inspectHtml`
- Frame permits scripts and forms, opaque origin, no referrer, camera, microphone, location OR payments. Policy defaults deny, permits inline scripts/styles, data and blob images/media, data fonts. Deny network connections, form action, base URI, frames and objects. `web/src/components/html-sandbox.tsx -> HtmlSandbox` `web/src/lib/html-sandbox.ts -> sandboxDocument` `internal/htmlsandbox/policy.go -> RequiredCSP`

### Bridge and submission

- Accept ONLY from current frame, origin `null`, matching token AND valid message. All messages require token:string and type:string. `tautan:ready` unlocks controls. `tautan:height` requires finite height 0..100000 -> clamp 280..12000. `tautan:draft` and `tautan:submit` require values map keyed by `^html-\d+$`, values string <=20000 OR <=100 strings each <=1000. Submit adds requestId:string <=100. Ignore unknown IDs. `web/src/components/html-sandbox.tsx -> HtmlSandbox` `web/src/lib/html-sandbox.ts -> sandboxMessageSchema`
- Omit disabled controls, files -> names, checkboxes and multiple selects -> arrays, radio -> checked value. Draft replaces current values, submit merges for recovery. Outside preview, after draft decision persist if autosave, always attempt preservation on submit. Skip pending OR completed submissions. Require HTML feature, htmlCollect AND collectResponses before and after wait, reject changed HTML. `web/src/lib/html-sandbox.ts -> sandboxDocument` `web/src/components/html-sandbox.tsx -> HtmlSandbox`
- Preview -> no response. Live success -> add response, clear draft and mark complete. Failure -> keep input. Reply `{type:tautan:result,token:string,success:boolean,message:string}`. `web/src/components/html-sandbox.tsx -> HtmlSandbox`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `POST /api/v1/assets/validate-html` | session | validateHTMLPayload | — | `internal/platform/http/server.go -> POST /api/v1/assets/validate-html` `internal/platform/http/integration_handler.go -> HandleValidateHTML` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleValidateHTML | 400 `INVALID_PAYLOAD` — invalid payload<br>400 `HTML_TOO_LARGE` — html too large<br>400 `TOO_MANY_FIELDS` — too many fields<br>400 `PROTOTYPE_POLLUTION` — prototype pollution<br>400 `VALIDATION_FAILED` — validation failed | `internal/platform/http/integration_handler.go -> HandleValidateHTML` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `FieldInfo` `{id:string, name:string, type:string, required:boolean, sensitive:boolean}` `internal/htmlsandbox/validator.go -> FieldInfo`
- `ValidationResult` `{clean_html:string, fields:FieldInfo[], form_count:int, has_inputs:boolean, size_bytes:int, warnings?:string[]}` `internal/htmlsandbox/validator.go -> ValidationResult`
- `validateHTMLPayload` `{html:string, session_token?:string}` `internal/platform/http/integration_handler.go -> validateHTMLPayload`

## Owner decisions

- [LEGACY_QUIRK] Browser accepts <=500 fields and falls back to original text on Failed to fetch OR NetworkError, while server permits only 100 distinct names. The two inspectors also group fields and flag sensitivity differently. `web/src/components/html-uploader.tsx -> HtmlUploader` `web/src/lib/html-sandbox.ts -> inspectHtml` `internal/htmlsandbox/validator.go -> ValidateAndSanitizeHTML`

## Acceptance scenarios

- [LOCK] [PAGE-HTML-SANDBOX-001](../fixtures/page-html-sandbox.json) · Over server cap · `internal/platform/http/integration_handler.go -> HandleValidateHTML`
  - Given `{}`
  - When `{"rawBytes":512001}`
  - Then `400` · result `{"code":"HTML_TOO_LARGE"}` · effects `[]`
- [LOCK] [PAGE-HTML-SANDBOX-002](../fixtures/page-html-sandbox.json) · Blank document · `internal/platform/http/integration_handler.go -> HandleValidateHTML`
  - Given `{}`
  - When `{"html":""}`
  - Then `400` · result `{"code":"VALIDATION_FAILED"}` · effects `[]`
- [LOCK] [PAGE-HTML-SANDBOX-003](../fixtures/page-html-sandbox.json) · Reserved field name · `internal/platform/http/integration_handler.go -> HandleValidateHTML`
  - Given `{}`
  - When `{"html":"<input name=\"Constructor\">"}`
  - Then `400` · result `{"code":"PROTOTYPE_POLLUTION"}` · effects `[]`
- [LOCK] [PAGE-HTML-SANDBOX-004](../fixtures/page-html-sandbox.json) · Too many controls · `internal/platform/http/integration_handler.go -> HandleValidateHTML`
  - Given `{}`
  - When `{"distinctNames":101}`
  - Then `400` · result `{"code":"TOO_MANY_FIELDS"}` · effects `[]`
- [LOCK] [PAGE-HTML-SANDBOX-005](../fixtures/page-html-sandbox.json) · Form alone · `internal/htmlsandbox/validator.go -> ValidateAndSanitizeHTML`
  - Given `{}`
  - When `{"html":"<form></form>"}`
  - Then `200` · result `{"form_count":1,"has_inputs":true}` · effects `[]`
- [LOCK] [PAGE-HTML-SANDBOX-006](../fixtures/page-html-sandbox.json) · Clamp accepted height · `web/src/components/html-sandbox.tsx -> HtmlSandbox`
  - Given `{"sourceMatches":true,"tokenMatches":true,"opaque":true}`
  - When `{"type":"tautan:height","height":100000}`
  - Then `accept` · result `{"height":12000}` · effects `[]`
- [LOCK] [PAGE-HTML-SANDBOX-007](../fixtures/page-html-sandbox.json) · Foreign sender · `web/src/components/html-sandbox.tsx -> HtmlSandbox`
  - Given `{"sourceMatches":false,"tokenMatches":true}`
  - When `{"type":"tautan:ready"}`
  - Then `ignore` · result `{"ready":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/htmlsandbox/policy.go` | Primary 1-32 | Domain rules · policy |
| `internal/htmlsandbox/validator.go` | Primary 1-171 | Domain rules · `FieldInfo`, `ValidationResult`, `ValidateAndSanitizeHTML` |
| `internal/htmlsandbox/validator_test.go` | Primary 1-104 | Go checks · `TestValidateAndSanitizeHTML_SizeCap`, `TestValidateAndSanitizeHTML_NeutralizeDangerousTags`, `TestValidateAndSanitizeHTML_PrototypePollution` |
| `internal/platform/http/integration_handler.go` | Primary 274-307 | HTTP handling · `validateHTMLPayload`, `IntegrationHandler.HandleValidateHTML` |
| `internal/platform/http/server.go` | Primary 515-516 | HTTP handling · `POST /api/v1/assets/validate-html` |
| `web/src/components/html-sandbox.tsx` | Primary 1-67 | User actions · `HtmlSandbox`, `iframe`, `prepared` |
| `web/src/components/html-uploader.tsx` | Primary 1-46 | User actions · `HtmlUploader`, `apply`, `upload` |
| `web/src/lib/go-api.ts` | Primary 1852-1866 | Client API · `BackendHtmlValidationResult`, `validateGoHtml` |
| `web/src/lib/html-sandbox.ts` | Primary 1-128 | Client rules · `sandboxMessageSchema`, `inspectHtml`, `sandboxDocument` |
| `web/src/lib/types.ts` | Primary 254 | Data types · `HtmlField` |
| `web/tests/backend/remediation-2110.spec.ts` | Primary 20-33 | Browser scenarios · `INT-01: isolated HTML bridge emits ready, draft and submit messages` |
| `web/tests/sheets-sync-and-sandbox.test.ts` | Primary 1-76 | Client checks · `HTML-SANDBOX-01: sandbox message schema validates compliant messages`, `HTML-SANDBOX-02: sandbox message schema rejects spoofed or malformed keys` |
| `api/openapi.yaml` | Context (microsite-blocks) 4966-5032 | API schema · `MicroBlock` |
| `internal/asset/model.go` | Context (microsite-blocks) 306-366 | Domain rules · `MicroSlide`, `MicroBlock` |
| `internal/asset/validator.go` | Context (page-fields-templates) 63-294, 312-320 | Domain rules · `IsValidFieldType`, `ValidateFields`, `ParseFlexibleTime` |
| `web/src/components/micro/micro-renderer.tsx` | Context (microsite-blocks) 1-288, 418-441 | User actions · `BlockContext`, `LinkBlock`, `TextBlock` |
| `web/src/lib/micro-catalog.ts` | Context (microsite-blocks) 1-217 | Client rules · `MicroCatalogEntry`, `MicroCatalogGroup`, `normalizeCatalogQuery` |
| `web/src/views/page-builder.tsx` | Context (page-fields-templates) 1-366 | Screen · `BuilderTab`, `PageBuilder`, `AnalyticsSurface` |

# Workspace message templates and delivery text

Notifications · stage 9 · 19 files · 2898 LOC (2682 primary) · 2 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-settings](workspace-settings.md)

## Behavior and critical flows [LOCK]


### Settings and requests

- Workspace session required (401 UNAUTHORIZED). GET has no body or extra permission. Load workspace message_templates JSON. Revision zero -> stock templates. Always expose catalog groups. Load error -> 503 TEMPLATES_UNAVAILABLE. PUT additionally requires settings (403 FORBIDDEN). Both successful responses -> 200 Document with no-store. `internal/platform/http/message_template_handler.go -> Handle` `internal/messagetemplate/service.go -> Load` `internal/messagetemplate/service.go -> Save`
- [REDESIGN_CANDIDATE] Choose purpose and template, edit name/subject/body, insert allowed variables, review mandatory keys, preview example output and copy. Restore a stock entry, add or delete only in selectable groups. Dirty list enables save unless busy. Failure preserves error and supports reload. Page sample preview uses workspace templates for officer and respondent email and channel examples. `web/src/views/settings/tab-message-templates.tsx -> MessageTemplateSettings` `web/src/components/page-officers/sample-preview-modal.tsx -> SamplePreviewModal`
- PUT replaces entire list, accepts ONLY {revision:int,templates:Template[]} up to 1 MiB. Reject unknown fields and decode errors -> 400 INVALID_REQUEST. Compare expected revision >=0 with workspace JSON revision (missing ->0). Validate -> atomic conditional update with revision+1 and timestamp -> return groups with new document -> audit message_templates_updated when configured. Error key TEMPLATES_NOT_SAVED with 409 for conflict, 503 for unavailable store, 400 otherwise. `internal/platform/http/message_template_handler.go -> Handle` `internal/messagetemplate/service.go -> Save`

### Validation and variable matrix

- <=100 entries. Known group, unique ID matching `^[a-zA-Z0-9._-]{1,80}$`. Built-in ID cannot change group. Each automatic group MUST have its same-ID entry and no alternative. Nonblank name and body, max 100 and 5000 bytes respectively. Subject <=200 bytes without CR/LF, nonblank ONLY for email, empty for other channels. Telegram body also <=4096 Unicode code points. `internal/messagetemplate/service.go -> Validate` `internal/messagetemplate/service.go -> validID` `internal/messagetemplate/service.go -> TelegramMaxCharacters`
- Check subject AND body placeholders `{{key}}` against group variables exactly. Reject unknown key, leftover double braces OR required token missing from body. Matrix below marks required body tokens with !. All others optional. `internal/messagetemplate/service.go -> Validate` `internal/messagetemplate/service.go -> placeholder`
- Selectable -> discussion_reply (discussion) receipt_number form_title officer_name status. officer_whatsapp (WhatsApp) officer_name form_title receipt_number status response_url! message_body. respondent_whatsapp (WhatsApp) respondent_name form_title receipt_number status officer_message! reply_url!. `internal/messagetemplate/catalog.json -> discussion_reply` `internal/messagetemplate/catalog.json -> officer_whatsapp` `internal/messagetemplate/catalog.json -> respondent_whatsapp`
- Automatic -> respondent_confirmation (WhatsApp) respondent_name form_title receipt_number!. officer_notification (email), channel_whatsapp (WhatsApp) and channel_telegram (Telegram) each form_title receipt_number! submitted_at status response_details! response_url!. respondent_receipt (email) form_title receipt_number! submitted_at status response_details! verify_url!. `internal/messagetemplate/catalog.json -> respondent_confirmation` `internal/messagetemplate/catalog.json -> officer_notification` `internal/messagetemplate/catalog.json -> channel_whatsapp` `internal/messagetemplate/catalog.json -> channel_telegram` `internal/messagetemplate/catalog.json -> respondent_receipt`
- Automatic email -> draft_resume form_title resume_url! expires_at!. discussion_link form_title receipt_number status response_url! expires_at!. discussion_message form_title receipt_number author_name response_url!. `internal/messagetemplate/catalog.json -> draft_resume` `internal/messagetemplate/catalog.json -> discussion_link` `internal/messagetemplate/catalog.json -> discussion_message`
- Automatic email -> clarification_dispatched form_title receipt_number! officer_name respondent_name respondent_phone officer_message! response_url!. clarification_replied form_title receipt_number! respondent_name reply_text! file_count response_url!. `internal/messagetemplate/catalog.json -> clarification_dispatched` `internal/messagetemplate/catalog.json -> clarification_replied`

### Rendering and privacy

- Render once from string map. Unknown -> empty. NEVER expand tokens introduced by answers. Append official-link-only warning to respondent_whatsapp, personal-link warning to discussion_link, discussion_message and draft_resume. Escape rendered email as HTML with preserved whitespace. Replace subject CR/LF with spaces unless locked (page receipt subject wins). Unknown template leaves existing email unchanged. `internal/messagetemplate/service.go -> Render` `internal/messagetemplate/service.go -> RenderBody` `internal/messagetemplate/service.go -> EmailHTML` `internal/notification/message_templates.go -> CustomizeEmail` `web/src/views/settings/tab-message-templates.tsx -> MessageTemplateSettings`
- Build response details from label/value lines, workspace-local time and verification URL. Channel summary -> first 15 rows, truncate each value over 150 runes to 147 plus three dots, add Additional fields count = total - 15 IF positive. `internal/notification/message_templates.go -> ResponseTemplateValues` `internal/notification/message_templates.go -> ChannelTemplateRows`
- Telegram expansion -> IF <=4096 runes return. IF response URL alone >4096 return error. Let n = count of response_details tokens. IF n>0, k=max(0,details length - ceil((expanded length - 4096)/n)). Use first k-1 details runes + ellipsis IF k>0 ELSE empty. Rerender. IF still too long reserve newline + URL + ellipsis, truncate prefix to fit. IF reservation exceeds limit return URL alone. `internal/messagetemplate/service.go -> RenderTelegram`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/message-templates` | session | — | 200 Document | `internal/platform/http/server.go -> GET /api/v1/workspace/message-templates` `internal/platform/http/message_template_handler.go -> Handle` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/workspace/message-templates` | session + PermSettings | {revision:int, templates:Template[]} | 200 Document | `internal/platform/http/server.go -> PUT /api/v1/workspace/message-templates` `internal/platform/http/message_template_handler.go -> Handle` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| Handle (GET/PUT auth, GET load, PUT save) | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Settings permission is required<br>503 `TEMPLATES_UNAVAILABLE` — Message templates could not be loaded<br>400 `INVALID_REQUEST` — Invalid template document | `internal/platform/http/message_template_handler.go -> Handle` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `Template` `{id:string, group:string, name:string, subject:string, body:string}` `internal/messagetemplate/service.go -> Template`
- `Group` `{id:string, label:string, channel:string, selectable:boolean, variables:string[], required:string[]}` `internal/messagetemplate/service.go -> Group`
- `Document` `{revision:int, groups?:Group[], templates:Template[]}` `internal/messagetemplate/service.go -> Document`
- `AnswerData` `{field_id:string, type:string, label:string, value:any}` `internal/notification/mailer.go -> AnswerData`

## Acceptance scenarios

- [LOCK] [NOTIFICATION-TEMPLATES-001](../fixtures/notification-templates.json) · Single pass avoids expanding answer data · `internal/messagetemplate/service.go -> Render`
  - Given `{"values":{"a":"{{b}}","b":"sample"}}`
  - When `{"text":"{{a}}"}`
  - Then `render` · result `{"text":"{{b}}"}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-002](../fixtures/notification-templates.json) · Reject oversized template list · `internal/messagetemplate/service.go -> Validate`
  - Given `{"allRequiredPresent":true}`
  - When `{"templateCount":101}`
  - Then `invalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-003](../fixtures/notification-templates.json) · Required token in subject does not count · `internal/messagetemplate/service.go -> Validate`
  - Given `{"group":"discussion_link","otherwiseValid":true}`
  - When `{"subject":"{{response_url}}","body":"{{expires_at}}"}`
  - Then `invalid` · result `{"valid":false}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-004](../fixtures/notification-templates.json) · Preserve response URL on overflow · `internal/messagetemplate/service.go -> RenderTelegram`
  - Given `{"expandedRunes":5000,"responseURLRunes":40}`
  - When `{"detailsTokens":1,"detailsRunes":3000}`
  - Then `shorten` · result `{"bodyRunes":4096,"urlIntact":true}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-005](../fixtures/notification-templates.json) · Atomic template replacement · `internal/messagetemplate/service.go -> Save`
  - Given `{"currentRevision":2,"validatedList":true}`
  - When `{"revision":2}`
  - Then `200` · result `{"revision":3}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-006](../fixtures/notification-templates.json) · Stale replace rejected · `internal/platform/http/message_template_handler.go -> Handle`
  - Given `{"currentRevision":3,"settings":true,"validatedList":true}`
  - When `{"revision":2}`
  - Then `409` · result `{"code":"TEMPLATES_NOT_SAVED"}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-007](../fixtures/notification-templates.json) · Readers cannot write · `internal/platform/http/message_template_handler.go -> Handle`
  - Given `{"session":true,"settings":false}`
  - When `{"method":"PUT"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-008](../fixtures/notification-templates.json) · Unknown write field · `internal/platform/http/message_template_handler.go -> Handle`
  - Given `{"session":true,"settings":true}`
  - When `{"revision":1,"groups":[],"templates":[]}`
  - Then `400` · result `{"code":"INVALID_REQUEST"}` · effects `[]`
- [LOCK] [NOTIFICATION-TEMPLATES-009](../fixtures/notification-templates.json) · Missing authenticated principal at GET /api/v1/workspace/message-templates · `internal/platform/http/message_template_handler.go -> Handle`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/workspace/message-templates"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/messagetemplate/catalog.json` | Primary 1-384 | Initial data · `groups`, `templates` |
| `internal/messagetemplate/service.go` | Primary 1-245 | Domain rules · `Template`, `Group`, `Document` |
| `internal/messagetemplate/service_test.go` | Primary 1-236 | Go checks · `TestCatalogAndValidation`, `TestRenderingAndEmailPrivacy`, `TestTelegramTemplateLimitAndExpansion` |
| `internal/notification/mailer.go` | Primary 1-228, 294-507, 668-731 | Domain rules · `MailerConfig`, `AnswerData`, `Mailer` |
| `internal/notification/message_templates.go` | Primary 1-59 | Domain rules · `applyEmailTemplate`, `CustomizeEmail`, `ResponseTemplateValues` |
| `internal/notification/timezone_test.go` | Primary 1-52 | Go checks · `TestFormatWorkspaceTimeUsesWorkspaceTimezone`, `TestEmailRenderersUseWorkspaceTimezone` |
| `internal/platform/http/message_template_handler.go` | Primary 1-68 | HTTP handling · `MessageTemplateHandler`, `NewMessageTemplateHandler`, `MessageTemplateHandler.Handle` |
| `internal/platform/http/message_template_handler_test.go` | Primary 1-29 | Go checks · `TestMessageTemplateMutationRequiresSettings` |
| `internal/platform/http/server.go` | Primary 144-147 | HTTP handling · `GET /api/v1/workspace/message-templates`, `PUT /api/v1/workspace/message-templates` |
| `web/src/components/page-officers/sample-preview-modal.tsx` | Primary 1-380 | User actions · `buildSampleAnswers`, `SamplePreviewModalProps`, `SamplePreviewModal` |
| `web/src/lib/message-template-api.ts` | Primary 1-18 | Client API · `loadMessageTemplates`, `saveMessageTemplates`, `request` |
| `web/src/lib/message-templates.ts` | Primary 1-73 | Client rules · `MessageTemplate`, `MessageTemplateGroup`, `MessageTemplateDocument` |
| `web/src/lib/use-message-templates.ts` | Primary 1-18 | Client rules · `useMessageTemplates` |
| `web/src/views/settings/tab-message-templates.tsx` | Primary 1-110 | Screen · `MessageTemplateSettings`, `load`, `group` |
| `web/tests/backend/message-template-delivery.spec.ts` | Primary 1-268 | Browser scenarios · `endpoint`, `personalFooter`, `replyFooter` |
| `web/tests/backend/message-templates.spec.ts` | Primary 1-159 | Browser scenarios · `workspace templates can be edited in Settings and used by public and internal discussions`, `template settings reject stale edits, unsupported variables and unauthorized changes`, `endpoint` |
| `web/tests/message-templates.test.ts` | Primary 1-73 | Client checks · `the shared catalog covers discussion, WhatsApp, email and Telegram`, `rendering is one pass and keeps the WhatsApp reply instruction`, `custom email previews escape HTML, sanitize subjects and preserve per-Page subject overrides` |
| `internal/notification/approval_receipt_test.go` | Context (notification-recipients) 1-22 | Go checks · `TestApprovalReceiptLinkContainsPublishedSlugAndReceipt` |
| `internal/notification/clarification_mail.go` | Context (notification-recipients) 1-194 | Domain rules · `ClarificationEmail`, `BuildClarificationDispatchedEmail`, `BuildClarificationRepliedEmail` |

# Channel configuration, protected outbox and outbound delivery

Notifications · stage 9 · 18 files · 2933 LOC (2071 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [notification-queues](notification-queues.md), [notification-recipients](notification-recipients.md), [submission-intake](submission-intake.md)

## Behavior and critical flows [LOCK]


### Actors, controls and tests

- Page editor -> configure email after submission, duty filter, review link, respondent field and subject. Edits require editable. Telegram -> enable, bot token, chat/group ID, optional topic. WhatsApp -> gateway toggle, URL, destination, optional API key and independent applicant confirmation linked to phone field. Cannot newly enable applicant confirmation with no phone fields. `web/src/components/page-officers/channel-config-sections.tsx -> EmailDispatchSection` `web/src/components/page-officers/channel-config-sections.tsx -> AutoResponderSection` `web/src/components/page-officers/channel-config-sections.tsx -> TelegramConfigSection` `web/src/components/page-officers/channel-config-sections.tsx -> WhatsAppConfigSection`
- [REDESIGN_CANDIDATE] Test buttons depend on busy state and presence of token+chat or URL+target. Use first three non-heading/markdown/break labels with synthetic values, fallback connection row. Browser sends real JSON POST directly. Test result {success:boolean,message:string}. Empty required values, non-2xx and browser/network restrictions return failure. Telegram browser test omits thread. `web/src/components/page-officers/channel-config-sections.tsx -> TelegramConfigSection` `web/src/components/page-officers/channel-config-sections.tsx -> WhatsAppConfigSection` `web/src/lib/channel-notifications.ts -> simulateTelegramSend` `web/src/lib/channel-notifications.ts -> simulateWhatsAppSend`

### Submission routing

- Internal caller uses service public base, submission ID, slug, receipt, answers, timestamps and internal settings. Email status becomes Received for collection-only. Tracking email ONLY IF token, explicitly enabled auto-responder, configured email field AND resolved address. Missing internal settings stops additional channel preparation. Transactional outbox bypasses direct memory dispatch. Memory queued mailer enqueues prepared items. Direct memory mailer uses 15 s context. `internal/submission/notification_intents.go -> prepareNotifications` `internal/submission/notification_intents.go -> trackingEmailEnabled` `internal/submission/notification_intents.go -> dispatchMemoryNotifications`
- `AnswerData {field_id:string, type:string, label:string, value:any}` `internal/notification/mailer.go -> AnswerData`
- PublicURL(base, route) -> require HTTP(S), host, no userinfo, query or fragment ELSE `a trusted public application URL is required for notification links`. Concatenate trailing-slash-trimmed base, `/#/` and route without leading slashes. Default action `verify/{escaped slug}/{escaped receipt}`. IF approval AND (quick actions unset OR enabled) THEN `analytics/{page UUID}?response={submission UUID}`. Invalid link aborts enabled officer channels. `internal/notification/public_url.go -> PublicURL` `internal/submission/notification_intents.go -> prepareNotifications`
- Applicant WhatsApp -> require enabled, gateway URL and configured phone-typed string answer. Trim, allow digits, initial plus, spaces, hyphens and parentheses only. Remove formatting. IF starts 08 replace leading 0 with 62. Require 8..15 digits AND no leading zero ELSE skip. Target normalized number, thread submission UUID. Text includes page title and reference, append `track/{escaped slug}/{escaped token}` link IF available. `internal/submission/notification_intents.go -> respondentWhatsAppNumber` `internal/submission/notification_intents.go -> prepareNotifications`
- Transactional outbox AND discussion issuer AND NotifyOfficers AND nonempty roster -> discussion_issue with submission ID target and serialized automatic DiscussionLinkRequest. Officer Telegram requires enabled, bot token AND chat ID. Officer WhatsApp requires enabled, gateway URL AND target. Load workspace templates for enabled officer channels when available. Errors propagate. Telegram template expansion is HTML escaped. WhatsApp uses rendered body. Missing template -> channel default. `internal/submission/notification_intents.go -> prepareNotifications`
- Fallback alerts use WIB (UTC+7), day/month/year and time to seconds, first 15 rows, values over 150 runes trimmed to 147 plus three dots, optional action URL. Workspace time function uses DD Mon YYYY, HH:mm and zone label. Jakarta or empty -> WIB, Makassar -> WITA, Jayapura -> WIT, Singapore -> SGT, UTC unchanged. Invalid zone uses WIB. Other valid zones use current abbreviation. `internal/notification/telegram.go -> FormatTelegramAlert` `internal/notification/whatsapp.go -> FormatWhatsAppAlert` `internal/notification/public_url.go -> FormatWorkspaceTime` `internal/notification/public_url.go -> WorkspaceTimezoneLabel` `internal/notification/public_url.go -> WorkspaceTimezoneLocation`

### Protected payloads

- ChannelPayload {Token:string,Target:string,Thread:string,URL:string,Text:string}. Item ID = UUIDv5(submission UUID,purpose + ":" + Target), scope workspace and page, recipient Target, subject Submission channel notification, status pending, max attempts 5, due UTC now. JSON payload -> AES-GCM with random nonce. Require >=32 bytes key material. Derived key = SHA-256 of `tautan-channel-outbox-v1:` plus material. Additional authenticated data = item UUID, workspace UUID, asset UUID, purpose joined by colons. Store unpadded standard base64 of nonce + sealed payload as BodyHTML. `internal/notification/submission_effects.go -> ChannelPayload` `internal/notification/submission_effects.go -> ChannelItem` `internal/notification/submission_effects.go -> channelCipher` `internal/notification/submission_effects.go -> channelAD`
- Decode -> check base64 and nonce length, authenticate with same scope then parse JSON. Errors include `invalid channel outbox`, `channel outbox authentication failed`, `channel outbox encryption is not configured`. Private receipt encrypts [subject,html,text] with extra recipient in authenticated data, prefixes `tautan-private-receipt:v1:`, replaces subject with Response receipt and clears text, template values, template ID and transient key. `internal/notification/submission_effects.go -> decodeChannel` `internal/notification/submission_effects.go -> channelCipher` `internal/notification/submission_effects.go -> protectReceiptBody` `internal/notification/submission_effects.go -> openReceiptBody`

### Provider contract

- Telegram -> POST JSON `https://api.telegram.org/bot{token}/sendMessage` by default. Require trimmed bot token AND chat ID. Set parse_mode HTML and disable_web_page_preview true. Include message_thread_id ONLY IF positive parsed integer. WhatsApp -> POST JSON to trimmed HTTPS gateway. Require nonblank destination and URL. Set phone=target and message=text. IF trimmed API key provided THEN set both Authorization and X-API-Key. channel_whatsapp and respondent_whatsapp share this sender. Unsupported dispatch purpose -> permanent CHANNEL_TYPE_INVALID. `internal/notification/telegram.go -> SendTelegramMessage` `internal/notification/whatsapp.go -> SendWhatsAppWebhook` `internal/notification/submission_effects.go -> deliverChannelPayload`
- Any 2xx -> success. Otherwise Telegram returns `telegram api error (status %d): %s`, WhatsApp `whatsapp gateway error (status %d): %s` with <=512 response bytes. Missing token, target or URL and request failures return adapter errors. Browser and server results are independent. `internal/notification/telegram.go -> SendTelegramMessage` `internal/notification/whatsapp.go -> SendWhatsAppWebhook` `web/src/lib/channel-notifications.ts -> simulateTelegramSend` `web/src/lib/channel-notifications.ts -> simulateWhatsAppSend`
- Server defaults -> 10 s timeout, scheme HTTP(S) only (ErrInvalidScheme), require TLS for WhatsApp (ErrSchemeNotTLS). Reject empty host, localhost, .localhost, .local, .internal and restricted literal or resolved destinations (ErrBlockedIP). Block private, loopback, link-local, multicast, unspecified, carrier-grade NAT and reserved IPv4 ranges. Redirect check rejects history length >=5 and revalidates URL. Explicit test client permits loopback. `internal/notification/safe_client.go -> ValidateTargetURL` `internal/notification/safe_client.go -> IsRestrictedIP` `internal/notification/safe_client.go -> NewSafeHTTPClient` `internal/notification/safe_client.go -> DefaultSafeHTTPClient` `internal/notification/whatsapp.go -> SendWhatsAppWebhook` `internal/notification/telegram.go -> SendTelegramMessage`

### Separate response delivery authorization

- Response query delivery gate -> require active user and workspace membership, active page, unarchived project, pages enabled, responses grant, admin/super_admin OR project assignment, live matching session IF ID supplied. Super_admin bypasses permission grants. Recheck selected field IDs in draft AND published snapshots. Any PIN -> ErrForbidden. Sensitive requested or newly protected -> require sensitive. Filtered master_dataset -> master grant AND feature. Export -> export grant AND no sample workspace. Any failed check -> ErrForbidden. `internal/responsequery/delivery.go -> authorizeDelivery`


### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `TelegramMessagePayload` `{chat_id:string, message_thread_id?:int or null, text:string, parse_mode:string, disable_web_page_preview:boolean}` `internal/notification/telegram.go -> TelegramMessagePayload`
- `WhatsAppWebhookPayload` `{target:string, phone:string, message:string, text:string}` `internal/notification/whatsapp.go -> WhatsAppWebhookPayload`

## Owner decisions

- [REDESIGN_CANDIDATE] Browser tests contact providers directly and can fail under network restrictions despite server eligibility. Telegram test omits optional thread targeting. `web/src/lib/channel-notifications.ts -> simulateTelegramSend` `web/src/lib/channel-notifications.ts -> simulateWhatsAppSend` `internal/notification/telegram.go -> SendTelegramMessage`
- [LEGACY_QUIRK] Direct memory receipt fallback uses a relative verify route when the public base cannot be constructed. Prepared channel links have stricter handling. `internal/submission/notification_intents.go -> dispatchMemoryNotifications` `internal/submission/notification_intents.go -> prepareNotifications`

## Acceptance scenarios

- [LOCK] [NOTIFICATION-CHANNELS-001](../fixtures/notification-channels.json) · Normalize local prefix · `internal/submission/notification_intents.go -> respondentWhatsAppNumber`
  - Given `{}`
  - When `{"value":"08 000-0000"}`
  - Then `normalize` · result `{"number":"6280000000"}` · effects `[]`
- [LOCK] [NOTIFICATION-CHANNELS-002](../fixtures/notification-channels.json) · Minimum eight digits · `internal/submission/notification_intents.go -> respondentWhatsAppNumber`
  - Given `{}`
  - When `{"value":"12345678"}`
  - Then `normalize` · result `{"number":"12345678"}` · effects `[]`
- [LOCK] [NOTIFICATION-CHANNELS-003](../fixtures/notification-channels.json) · Reject extensions · `internal/submission/notification_intents.go -> respondentWhatsAppNumber`
  - Given `{}`
  - When `{"value":"12345678x"}`
  - Then `skip` · result `{"number":""}` · effects `[]`
- [LOCK] [NOTIFICATION-CHANNELS-004](../fixtures/notification-channels.json) · Join trusted base and route · `internal/notification/public_url.go -> PublicURL`
  - Given `{}`
  - When `{"base":"https://example.invalid/app/","route":"/verify/form/sample"}`
  - Then `resolve` · result `{"url":"https://example.invalid/app/#/verify/form/sample"}` · effects `[]`
- [LOCK] [NOTIFICATION-CHANNELS-005](../fixtures/notification-channels.json) · Require TLS for normal gateway · `internal/notification/safe_client.go -> ValidateTargetURL`
  - Given `{"requireHTTPS":true,"allowLoopback":false}`
  - When `{"url":"http://example.invalid/notify"}`
  - Then `ErrSchemeNotTLS` · result `{"allowed":false}` · effects `[]`
- [LOCK] [NOTIFICATION-CHANNELS-006](../fixtures/notification-channels.json) · Reject undersized protection material · `internal/notification/submission_effects.go -> channelCipher`
  - Given `{}`
  - When `{"keyLengthBytes":31}`
  - Then `error` · result `{"configured":false}` · effects `[]`
- [LOCK] [NOTIFICATION-CHANNELS-007](../fixtures/notification-channels.json) · Reject changed resource · `internal/notification/submission_effects_test.go -> TestAuditChannelOutboxIsEncryptedAndResourceBound`
  - Given `{"sealed":true}`
  - When `{"resourceChanged":true}`
  - Then `error` · result `{"authenticated":false}` · effects `[]`
- [LOCK] [NOTIFICATION-CHANNELS-008](../fixtures/notification-channels.json) · Published PIN prevents delivery · `internal/responsequery/delivery.go -> authorizeDelivery`
  - Given `{"superAdmin":true,"active":true}`
  - When `{"publishedFieldType":"pin"}`
  - Then `ErrForbidden` · result `{"allowed":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `cmd/api/message_delivery_acceptance_test.go` | Primary 1-93 | Go checks · `TestMessageTemplateDeliveryAcceptanceServer`, `TestMessageCaptureTransportBlocksExternalDestinations`, `messageCaptureTransport` |
| `internal/notification/public_url.go` | Primary 1-58 | Domain rules · `WorkspaceTimezoneLocation`, `WorkspaceTimezoneLabel`, `FormatWorkspaceTime` |
| `internal/notification/remediation_test.go` | Primary 1-34 | Go checks · `TestReview2110ScheduleAndTimestampUseWIB`, `TestReview2110PublicURLsRequireTrustedAbsoluteBase` |
| `internal/notification/safe_client.go` | Primary 1-173 | Domain rules · `SafeClientConfig`, `init`, `IsRestrictedIP` |
| `internal/notification/safe_client_test.go` | Primary 1-119 | Go checks · `TestIsRestrictedIP`, `TestValidateTargetURL`, `TestSafeClientRejectsHTTPSDowngrade` |
| `internal/notification/submission_effects.go` | Primary 1-196 | Domain rules · `preparedQueue`, `preparedQueue.Enqueue`, `PrepareEmails` |
| `internal/notification/submission_effects_test.go` | Primary 1-31 | Go checks · `TestAuditChannelOutboxIsEncryptedAndResourceBound` |
| `internal/notification/telegram.go` | Primary 1-130 | Domain rules · `TelegramMessagePayload`, `FormatTelegramAlert`, `SendTelegramMessage` |
| `internal/notification/telegram_test.go` | Primary 1-118 | Go checks · `TestFormatTelegramAlert`, `TestSendTelegramMessage`, `TestSendTelegramMessage_ValidationAndError` |
| `internal/notification/whatsapp.go` | Primary 1-115 | Domain rules · `WhatsAppWebhookPayload`, `FormatWhatsAppAlert`, `SendWhatsAppWebhook` |
| `internal/notification/whatsapp_test.go` | Primary 1-117 | Go checks · `TestFormatWhatsAppAlert`, `TestSendWhatsAppWebhook`, `TestSendWhatsAppWebhook_ValidationAndError` |
| `internal/responsequery/delivery.go` | Primary 1-43 | Domain rules · `Service.authorizeDelivery` |
| `web/src/components/page-officers/channel-config-sections.tsx` | Primary 1-195, 365-680 | User actions · `ChannelConfigProps`, `EmailDispatchSection`, `AutoResponderSection` |
| `web/src/lib/channel-notifications.ts` | Primary 1-205 | Client rules · `FormattedNotificationRow`, `escapeTelegramHtml`, `formatTelegramAlert` |
| `web/tests/channel-notifications.test.ts` | Primary 1-128 | Client checks · `Multi-Channel Notifications (Telegram Bot & WhatsApp Webhook)`, `WhatsApp uses the catalog for default, custom and restored templates`, `default Telegram templates use the same bounded renderer as custom templates` |
| `internal/notification/mailer.go` | Context (notification-templates) 1-228, 294-507, 668-731 | Domain rules · `MailerConfig`, `AnswerData`, `Mailer` |
| `internal/notification/queued_mailer.go` | Context (notification-queues) 1-158 | Domain rules · `QueuedMailer`, `NewQueuedMailer`, `QueuedMailer.SendOfficerNotification` |
| `internal/submission/notification_intents.go` | Context (notification-queues) 1-198 | Domain rules · `Service.prepareNotifications`, `respondentWhatsAppNumber`, `Service.dispatchMemoryNotifications` |

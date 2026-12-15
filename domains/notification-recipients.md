# Officer, respondent, clarification and discussion recipients

Notifications · stage 9 · 11 files · 2622 LOC (1583 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [notification-templates](notification-templates.md), [officer-assignment-sla](officer-assignment-sla.md), [tickets-clarification](tickets-clarification.md), [tickets-discussion](tickets-discussion.md)

## Behavior and critical flows [LOCK]


### Submission routing

- Internal submission caller supplies published page, submission UUID, receipt, status, time, answers, optional private tracking link. No direct endpoint. IF internal NotifyOfficers THEN prepare officer notifications. IF AutoResponderEnabled unset OR true THEN find respondent. Verify URL = tracking link ELSE public base + `verify/{escaped slug}/{escaped receipt}` if email found. URL construction or preparation error aborts. `internal/notification/submission_effects.go -> PrepareEmails` `internal/notification/approval_receipt_test.go -> TestApprovalReceiptLinkContainsPublishedSlugAndReceipt`
- Set queue ID = UUIDv5(submission ID, purpose + ":" + lowercase recipient). Tracking receipt requires private body protection. For officer_notification IF analytics URL builds successfully THEN set response_url to public base plus `analytics/{asset UUID}?response={submission UUID}`. `internal/notification/submission_effects.go -> PrepareEmails`
- Officer selection -> active officers, optionally only those on duty at submission time. Example 08:00..16:00 and overnight 22:00..06:00 business time -> both when unfiltered, daytime only at 10:00, overnight only at 23:30. Empty roster OR no eligible recipients -> skip. `internal/notification/mailer.go -> SendOfficerNotification` `internal/notification/mailer_test.go -> TestSelectRecipients`
- Respondent selection -> nil page yields empty. IF RespondentEmailFieldID set THEN consider ONLY its answer, trim stringified value, require @, ELSE empty. Without explicit ID -> first valid email-typed answer in field order, then first valid answer whose label contains email ignoring case. Missing recipient OR missing @ -> skip. `internal/notification/mailer.go -> FindRespondentEmail` `internal/notification/mailer.go -> SendRespondentReceipt`

### Content and screens

- `AnswerData {field_id:string, type:string, label:string, value:any}` `internal/notification/mailer.go -> AnswerData`
- Build one row per non-content page field in order. Missing or null -> hyphen. Sensitive OR PIN -> six bullets for non-null. Empty string or list -> hyphen. Join list with comma and space. Object -> prefer name then file_name then generic value. HTML escapes values. Officer subject includes title and receipt. `internal/notification/mailer.go -> BuildSubmissionRows` `internal/notification/mailer.go -> FormatAnswerValue` `internal/notification/mailer.go -> BuildEmailContent`
- Client preview inputs -> page officers, notifyOnlyOnDuty, submission date and answers. Exclude explicitly inactive, blank OR missing-@ email and off-duty when filtered. Trim, lowercase, deduplicate recipients. Preview row {fieldId:string,label:string,value:string,type:string}. Both generated messages include {subject:string,html:string,text:string,rows:SubmissionFieldRow[]}. Officer adds {recipients:string[],officers:PageOfficer[]}, receipt adds {recipient:string,receiptNumber:string}. `web/src/lib/officer-notifications.ts -> selectEligibleOfficers` `web/src/lib/officer-notifications.ts -> generateOfficerEmail` `web/src/lib/officer-notifications.ts -> SubmissionFieldRow` `web/src/lib/officer-notifications.ts -> GeneratedOfficerEmail` `web/src/lib/officer-notifications.ts -> GeneratedRespondentReceiptEmail`
- [REDESIGN_CANDIDATE] Local dispatch generates a sent log and invokes optional onSent. Officer result {success:boolean,recipientCount:number,recipients:string[],sentLog?:SentNotificationEmail,reason?:string} -> notifications_disabled OR no_eligible_officers on failure. Respondent result {success:boolean,recipient?:string,sentLog?:SentNotificationEmail,reason?:string} -> auto_responder_disabled OR no_respondent_email_found. SentNotificationEmail contains id, assetId, assetTitle, submissionId, receiptNumber, sentAt, subject, status=sent and recipientType (strings), recipients:string[], columnsCount:number and summary:{label:string,value:string}[]. `web/src/lib/officer-notifications.ts -> dispatchOfficerNotification` `web/src/lib/officer-notifications.ts -> dispatchRespondentReceipt`

### Clarification and personal discussion

- ClarificationEmail {WorkspaceID:UUID,AssetID:UUID,RecipientEmail:string,Subject:string,BodyHTML:string,BodyText:string,PageTitle:string,ReceiptNumber:string,OfficerName:string,RespondentName:string,RespondentPhone:string,Message:string,ReplyText:string,FileCount:int,DashboardURL:string}. Values include file count as decimal, officer message, reply and dashboard URL. Purpose clarification_dispatched OR clarification_replied selects template. `internal/notification/clarification_mail.go -> ClarificationEmail` `internal/notification/clarification_mail.go -> clarificationTemplateValues` `internal/notification/clarification_mail.go -> ClarificationEmailPurposeDispatched` `internal/notification/clarification_mail.go -> ClarificationEmailPurposeReplied`
- Single clarification -> skip missing store, blank OR missing-@ address. Multi-officer -> one new UUID per active officer with nonblank trimmed address, no duty filter, dispatch builder for dispatched else reply builder. Enqueue pending due now UTC with 5 attempts. Empty recipients or missing store -> no-op. Stop on first enqueue error. `internal/notification/clarification_mail.go -> QueueClarificationEmail` `internal/notification/clarification_mail.go -> BuildClarificationEmailQueueItems` `internal/notification/clarification_mail.go -> NotifyOfficersClarification`
- DiscussionLinkRequest {Automatic:boolean,WorkspaceID:UUID,ProjectID:UUID,AssetID:UUID,SubmissionID:UUID,ReceiptNumber:string,PageTitle:string,Status:string,SubmittedAt:timestamp,Officers:PageOfficer[],NotifyOnlyOnDuty:boolean}. DiscussionEmail {ID:UUID,WorkspaceID:UUID,AssetID:UUID,Recipient:string,PageTitle:string,Receipt:string,Status:string,AuthorName:string,DiscussionURL:string,ExpiresAt:timestamp,Subject:string,BodyHTML:string,BodyText:string}. NEVER include answer values or discussion bodies in personal-link alerts. `internal/notification/discussion_mail.go -> DiscussionLinkRequest` `internal/notification/discussion_mail.go -> DiscussionEmail` `internal/notification/discussion_mail.go -> BuildDiscussionLinkEmail` `internal/notification/discussion_mail.go -> BuildDiscussionMessageEmail`
- Skip missing mailer/store or invalid recipient. Nonempty author -> discussion_message ELSE discussion_link. Use link, page, receipt, status, author and UTC expiry. Set item expiry only for nonzero time. Nonzero ID -> idempotent. Enqueue pending due now with 5 attempts in supplied transaction when present. Propagate enqueue error. `internal/notification/discussion_mail.go -> SendDiscussionEmail`

## Owner decisions

- [LEGACY_QUIRK] Browser detection requires @ AND dot, continues after an invalid explicit answer and searches both field ID and label. Server stops at configured field and accepts @ alone. `web/src/lib/officer-notifications.ts -> findRespondentEmail` `internal/notification/mailer.go -> FindRespondentEmail`
- [LEGACY_QUIRK] Fan-out clarification checks only active and nonblank email. The single-recipient path additionally requires @. `internal/notification/clarification_mail.go -> BuildClarificationEmailQueueItems` `internal/notification/clarification_mail.go -> QueueClarificationEmail`

## Acceptance scenarios

- [LOCK] [NOTIFICATION-RECIPIENTS-001](../fixtures/notification-recipients.json) · Overnight recipient · `internal/notification/mailer_test.go -> TestSelectRecipients`
  - Given `{"activeShifts":["08:00-16:00","22:00-06:00"]}`
  - When `{"onlyOnDuty":true,"businessTime":"23:30"}`
  - Then `select` · result `{"recipientCount":1,"shift":"overnight"}` · effects `[]`
- [LOCK] [NOTIFICATION-RECIPIENTS-002](../fixtures/notification-recipients.json) · Explicit missing field blocks guessing · `internal/notification/mailer.go -> FindRespondentEmail`
  - Given `{"respondentEmailFieldID":"unanswered","otherEmailAvailable":true}`
  - When `{"answers":{}}`
  - Then `skip` · result `{"email":""}` · effects `[]`
- [LOCK] [NOTIFICATION-RECIPIENTS-003](../fixtures/notification-recipients.json) · PIN projection · `internal/notification/mailer.go -> FormatAnswerValue`
  - Given `{"type":"pin"}`
  - When `{"value":"synthetic"}`
  - Then `mask` · result `{"bulletCount":6}` · effects `[]`
- [LOCK] [NOTIFICATION-RECIPIENTS-004](../fixtures/notification-recipients.json) · Disabled officer notification · `web/src/lib/officer-notifications.ts -> dispatchOfficerNotification`
  - Given `{"notifyOfficers":false}`
  - When `{"operation":"dispatch"}`
  - Then `skip` · result `{"success":false,"reason":"notifications_disabled","recipientCount":0}` · effects `[]`
- [LOCK] [NOTIFICATION-RECIPIENTS-005](../fixtures/notification-recipients.json) · Disabled receipt · `web/src/lib/officer-notifications.ts -> dispatchRespondentReceipt`
  - Given `{"autoResponderEnabled":false}`
  - When `{"operation":"dispatch"}`
  - Then `skip` · result `{"success":false,"reason":"auto_responder_disabled"}` · effects `[]`
- [LOCK] [NOTIFICATION-RECIPIENTS-006](../fixtures/notification-recipients.json) · Reject malformed address · `internal/notification/discussion_mail.go -> SendDiscussionEmail`
  - Given `{"storePresent":true}`
  - When `{"recipient":"invalid"}`
  - Then `skip` · result `{"queued":0}` · effects `[]`
- [LOCK] [NOTIFICATION-RECIPIENTS-007](../fixtures/notification-recipients.json) · Message has author · `internal/notification/discussion_mail.go -> SendDiscussionEmail`
  - Given `{"recipientValid":true,"storePresent":true}`
  - When `{"authorName":"Officer"}`
  - Then `queue` · result `{"purpose":"discussion_message","maxAttempts":5}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/notification/approval_receipt_test.go` | Primary 1-22 | Go checks · `TestApprovalReceiptLinkContainsPublishedSlugAndReceipt` |
| `internal/notification/clarification_mail.go` | Primary 1-194 | Domain rules · `ClarificationEmail`, `BuildClarificationDispatchedEmail`, `BuildClarificationRepliedEmail` |
| `internal/notification/discussion_mail.go` | Primary 1-217 | Domain rules · `DiscussionEmail`, `DiscussionLinkRequest`, `BuildDiscussionLinkEmail` |
| `internal/notification/mailer_test.go` | Primary 1-131 | Go checks · `TestBuildSubmissionRows`, `TestBuildEmailContent`, `TestSelectRecipients` |
| `web/src/lib/officer-notifications.ts` | Primary 1-646 | Client rules · `SubmissionFieldRow`, `formatAnswerValue`, `buildSubmissionRows` |
| `web/tests/officer-notifications.test.ts` | Primary 1-373 | Client checks · `Officer Submission Email Notifications`, `NOTIF-01: formatAnswerValue masks sensitive/PIN values and formats complex types`, `NOTIF-02: buildSubmissionRows skips content blocks and preserves all page columns` |
| `internal/notification/mailer.go` | Context (notification-templates) 1-228, 294-507, 668-731 | Domain rules · `MailerConfig`, `AnswerData`, `Mailer` |
| `internal/notification/message_templates.go` | Context (notification-templates) 1-59 | Domain rules · `applyEmailTemplate`, `CustomizeEmail`, `ResponseTemplateValues` |
| `internal/notification/submission_effects.go` | Context (notification-channels) 1-196 | Domain rules · `preparedQueue`, `preparedQueue.Enqueue`, `PrepareEmails` |
| `web/src/lib/channel-notifications.ts` | Context (notification-channels) 1-205 | Client rules · `FormattedNotificationRow`, `escapeTelegramHtml`, `formatTelegramAlert` |
| `web/src/lib/message-templates.ts` | Context (notification-templates) 1-73 | Client rules · `MessageTemplate`, `MessageTemplateGroup`, `MessageTemplateDocument` |

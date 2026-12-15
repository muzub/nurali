# Notification queue admission, worker and SMTP outcomes

Notifications · stage 9 · 19 files · 2747 LOC (2449 primary) · 0 primary HTTP routes · 1 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [notification-templates](notification-templates.md)

## Behavior and critical flows [LOCK]


### Admission and persistence

- Submission service -> prepare officer_notification, respondent_receipt and draft_resume (expires) with max attempts 5. Transactional enqueue uses caller transaction. SQL enqueue requires workspace. Apply template and private receipt protection before insert. Default ID=random UUID, status=pending, purpose=system, max attempts=5 IF nonpositive, creation and next attempt UTC now IF zero. `internal/notification/queued_mailer.go -> SendOfficerNotification` `internal/notification/queued_mailer.go -> SendRespondentReceipt` `internal/notification/queued_mailer.go -> SendDraftResumeEmail` `internal/notification/sql_queue_store.go -> NewTransactionalQueueStore` `internal/notification/sql_queue_store.go -> Enqueue`
- Optional asset must be active in workspace. Optional actor must have active membership there. INSERT ignores duplicate ID. Zero inserted rows -> accept ONLY IF idempotent AND stored ID, workspace, nullable asset, purpose and recipient match. Else error `email resource is outside its workspace`. Nil item OR zero workspace -> `email workspace is required`. `internal/notification/sql_queue_store.go -> Enqueue`
- email_queue requires workspace UUID, recipient and subject <=255 characters each, HTML, status <=32 characters, attempts, max_attempts, next_attempt_at, created_at, updated_at, purpose. Nullable asset/actor/lease UUID, expiry, sent timestamp, last error and body_text (default empty). Internal-only LeaseToken and ActorID UUID, Idempotent and TemplateSubjectLocked boolean, TemplateID string, TemplateValues string map. Status = pending/processing/sent/failed/delivery_unknown/cancelled. SQL workspace list newest created_at then ID descending, default limit 50, max 100. `migrations/000001_initial_schema.up.sql -> email_queue` `internal/notification/queue.go -> EmailQueueItem` `internal/notification/queue.go -> EmailStatusCancelled` `internal/notification/sql_queue_store.go -> ListByWorkspace`

### Claim and authorization

- Worker default poll 5 s, batch 10, lease 120 s. Heartbeat then stop for missing sender/store, cancellation, stop signal, empty result or claim error. Claim one at a time (10 s timeout). SQL requested limit clamped 1..100. Nonpositive lease defaults 120 s. `internal/notification/worker.go -> DefaultWorkerConfig` `internal/notification/worker.go -> ProcessBatch` `internal/notification/sql_queue_store.go -> ClaimBatch`
- Transaction -> recover processing rows with lease deadline <=now to delivery_unknown / DELIVERY_UNKNOWN. [INTENTIONAL_RULE] Recover discussion_issue to pending / RETRY_AFTER_RESTART. Expired pending -> failed / DELIVERY_EXPIRED. Select due pending excluding started non-off maintenance at global or workspace scope, oldest creation then ID, skip locked -> processing with random lease token and next_attempt_at=now+lease -> commit. Maintenance gate failure after claim -> pause matching processing lease for 5 s pending and stop batch. `internal/notification/sql_queue_store.go -> ClaimBatch` `internal/notification/sql_queue_store.go -> PauseDelivery` `internal/notification/worker.go -> ProcessBatch`
- Immediately before send recheck workspace exists. Nonzero asset -> active and Published, unarchived project, draft present and pages enabled (default true). Recheck Telegram enabled/current chat ID, officer WhatsApp gateway enabled/current target, officer notification active roster email case-insensitively. Nonzero actor -> active user AND membership AND (super_admin OR users for staff_invitation, approve for review_decision, settings otherwise). Staff invitation ID, workspace, recipient, unaccepted state and future expiry must match. discussion_issue must identify non-anonymized submission on same page. Denial -> permanent DELIVERY_PERMISSION_REVOKED. `internal/notification/sql_queue_store.go -> AuthorizeDelivery`
- After channel decoding, applicant_information requires pending unexpired clarification matching workspace/page/thread, non-anonymized submission AND autoResponderEnabled default true. WhatsApp requires matching current gateway URL and token. Respondent WhatsApp additionally requires enabled setting and same-page non-anonymized submission matching thread. Failure -> permanent DELIVERY_PERMISSION_REVOKED. `internal/notification/sql_queue_store.go -> AuthorizeChannel`

### Dispatch and settlement

- 30 s send timeout including authorization. lookup_otp requires recipient match and six decimal digits for nonempty target. discussion_issue -> decode automatic request, require workspace AND asset AND submission match then invoke configured issuer. Channel intents -> decode, authorize and dispatch. Invalid protected channel payload -> permanent CHANNEL_PAYLOAD_INVALID for channel routes. Private respondent_receipt or review_decision -> decrypt before sending, permanent PRIVATE_RECEIPT_INVALID on failure. Ordinary email uses stored recipient, subject, HTML and text. `internal/notification/worker.go -> ProcessBatch`
- SMTP -> missing host SMTP_NOT_CONFIGURED, CR/LF in subject SMTP_INVALID_HEADERS, malformed, mismatched or multiline address SMTP_INVALID_ADDRESS. All permanent. Optional STARTTLS then authentication. Explicit SMTP reply >=500 -> permanent SMTP_REJECTED. Other ordinary transport errors -> SMTP_UNAVAILABLE. Losing confirmation at final DATA close -> DELIVERY_UNKNOWN. Successful close confirms delivery even IF quit fails. `internal/notification/mailer.go -> SendRawEmail` `internal/notification/mailer.go -> sendEmail` `internal/notification/delivery.go -> deliveryClassification`
- Success -> sent, set sent_at, no attempt increment. Error -> classify typed code/unknown/permanent. Untyped deadline or cancellation -> DELIVERY_UNKNOWN, others SMTP_UNAVAILABLE. IF unknown discussion_issue THEN DISCUSSION_RETRY retryable. Other unknown -> delivery_unknown, NEVER automatically resend. Else permanent OR attempts+1 >= max_attempts -> failed, otherwise pending. Increment attempts on error. Retry delay = min(30 s * 2^min(prior attempts,10),900 s) using defaults. `internal/notification/delivery.go -> deliveryClassification` `internal/notification/worker.go -> ProcessBatch` `internal/notification/worker.go -> DefaultWorkerConfig` `internal/notification/sql_queue_store.go -> FinishDelivery`
- Settle independently of cancelled send context, timeout 5 s. SQL and memory require ID, processing state, matching token AND deadline >now ELSE ErrItemNotFound. Release lease on success of state write. Unconfirmed settlement logs warning. SQL retry delay defaults 60 s if nonpositive. `internal/notification/sql_queue_store.go -> FinishDelivery` `internal/notification/queue.go -> FinishDelivery` `internal/notification/worker.go -> ProcessBatch`

### Settings and test controls

- Server email settings -> UI roles super/admin only. Require health component smtp with configured_not_tested, no busy request AND no pending/processing job. Test sends fixed content to current account without respondent data. POST `/api/v1/operation-jobs/email-test` {request_key:string} -> OperationJob with at least {id:string,status:string,attempts:number}. Visible tab polls email job every 5 s while pending/processing. Scope changes reset key and job. Display job ID, attempts, status, errors and Operations link. Reuse key for uncertain request. Only sent confirms success. Prepare fresh key after sent/failed/cancelled. Unknown warns about duplicate risk. `web/src/views/settings/tab-email.tsx -> ServerEmailSettings` `web/src/lib/go-api.ts -> queueSMTPTest`
- [REDESIGN_CANDIDATE] Demo settings expose SmtpConfig {enabled:boolean,host:string,port:number,secure:boolean,senderEmail:string,senderName:string,username?:string,password?:string} and save/test controls. SentNotificationEmail {id:string,assetId:string,assetTitle:string,submissionId:string,receiptNumber:string,sentAt:string,recipients:string[],subject:string,columnsCount:number,summary:{label:string,value:string}[],status:sent/simulated/failed,recipientType?:officer/respondent,error?:string}. Server configuration remains server-managed. `web/src/views/settings/tab-email.tsx -> EmailSettings` `web/src/views/settings/tab-email.tsx -> DemoEmailSettings` `web/src/lib/types.ts -> SmtpConfig` `web/src/lib/types.ts -> SentNotificationEmail`

- [LOCK] POST /api/v1/operation-jobs/email-test requires authentication. `internal/platform/http/server.go -> NewServer`
- [LOCK] Cache-Control no-store. Missing auth -> 401 UNAUTHORIZED. IF limiter installed, enforce 2/user/minute before decoding {request_key:UUID}. Denial OR limiter error -> 429 RATE_LIMITED. Decode failure -> ErrInvalid. Success -> 202 Job. `internal/platform/http/job_center_handler.go -> JobCenterHandler.Handle`
- [LOCK] Use current workspace admin status and permissions. super_admin receives settings permission. `internal/jobcenter/service.go -> Service.authorize`
- [LOCK] No database pool -> ErrForbidden. Missing OR nil UUID -> ErrInvalid. In one transaction require admin AND settings, ELSE ErrForbidden. Require configured SMTP, ELSE ErrSMTPNotConfigured. Read active actor email under shared lock. Insert pending system_test to that address, expiry now+1h, id=UUIDv5(workspaceID,userID+":smtp-test:"+request_key). ON CONFLICT(id) skip insertion. Audit operation_action ONLY IF inserted. Commit then fetch email job by id. `internal/jobcenter/service.go -> Service.TestEmail`
- [LOCK] Job {kind:string, id:UUID, status:string, created_at:RFC3339, updated_at:RFC3339, project_id?:UUID, resource_id?:UUID, resource_type?:string, attempts:int, code?:string, steps_done:int, steps_total:int, actions:string[]|null, request_id?:string}. `internal/jobcenter/service.go -> Job`
- [LOCK] ErrInvalid -> 400 INVALID_INPUT, ErrForbidden -> 403 FORBIDDEN, ErrNotFound -> 404 NOT_FOUND, ErrSMTPNotConfigured -> 409 SMTP_NOT_CONFIGURED, ErrConflict -> 409 JOB_CONFLICT, ErrDuplicateRisk -> 422 DUPLICATE_DELIVERY_RISK, fallback -> 503 JOB_UNAVAILABLE. `internal/platform/http/job_center_handler.go -> jobCenterError`
- [LOCK] Flat error {code:string, message:string, request_id:string, field_errors?:map<string,string>}. `internal/platform/http/response.go -> StandardError`

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `EmailQueueItem` `{asset_id?:UUID, purpose:string, updated_at:timestamp, expires_at?:timestamp or null, id:UUID, workspace_id:UUID, recipient:string, subject:string, body_html:string, body_text:string, status:EmailQueueStatus, attempts:int, max_attempts:int, last_error?:string, next_attempt_at:timestamp, created_at:timestamp, sent_at?:timestamp or null}` `internal/notification/queue.go -> EmailQueueItem`

## Acceptance scenarios

- [LOCK] [NOTIFICATION-QUEUES-001](../fixtures/notification-queues.json) · Default new job · `internal/notification/sql_queue_store.go -> Enqueue`
  - Given `{"workspaceExists":true,"assetActive":true}`
  - When `{"purpose":"system","max_attempts":0}`
  - Then `queue` · result `{"status":"pending","max_attempts":5}` · effects `[]`
- [LOCK] [NOTIFICATION-QUEUES-002](../fixtures/notification-queues.json) · Expired unconfirmed send · `internal/notification/sql_queue_store.go -> ClaimBatch`
  - Given `{"status":"processing","purpose":"officer_notification"}`
  - When `{"leaseExpired":true}`
  - Then `recover` · result `{"status":"delivery_unknown","last_error":"DELIVERY_UNKNOWN"}` · effects `[]`
- [LOCK] [NOTIFICATION-QUEUES-003](../fixtures/notification-queues.json) · Expired before first delivery · `internal/notification/sql_queue_store.go -> ClaimBatch`
  - Given `{"status":"pending"}`
  - When `{"expiresAtNow":true}`
  - Then `reject` · result `{"status":"failed","last_error":"DELIVERY_EXPIRED"}` · effects `[]`
- [LOCK] [NOTIFICATION-QUEUES-004](../fixtures/notification-queues.json) · Officer removed before dispatch · `internal/notification/sql_queue_store.go -> AuthorizeDelivery`
  - Given `{"purpose":"officer_notification","assetActive":true}`
  - When `{"currentOfficerActive":false}`
  - Then `deny` · result `{"code":"DELIVERY_PERMISSION_REVOKED","permanent":true}` · effects `[]`
- [LOCK] [NOTIFICATION-QUEUES-005](../fixtures/notification-queues.json) · Reject stale worker · `internal/notification/sql_queue_store.go -> FinishDelivery`
  - Given `{"status":"processing","leaseLive":true}`
  - When `{"matchingToken":false}`
  - Then `ErrItemNotFound` · result `{"changed":false}` · effects `[]`
- [LOCK] [NOTIFICATION-QUEUES-006](../fixtures/notification-queues.json) · Cap exponential retry · `internal/notification/worker.go -> ProcessBatch`
  - Given `{"attempts":6,"max_attempts":9,"defaultConfig":true}`
  - When `{"error":"SMTP_UNAVAILABLE"}`
  - Then `retry` · result `{"delaySeconds":900,"attempts":7}` · effects `[]`
- [LOCK] [NOTIFICATION-QUEUES-007](../fixtures/notification-queues.json) · Last permitted attempt · `internal/notification/sql_queue_store.go -> FinishDelivery`
  - Given `{"attempts":4,"max_attempts":5,"leaseLive":true,"matchingToken":true}`
  - When `{"status":"failed","terminal":false}`
  - Then `finish` · result `{"status":"failed","attempts":5}` · effects `[]`
- [LOCK] [NOTIFICATION-QUEUES-008](../fixtures/notification-queues.json) · Reject multiline subject · `internal/notification/mailer.go -> sendEmail`
  - Given `{"configured":true}`
  - When `{"subject":"test\r\nInjected"}`
  - Then `deny` · result `{"code":"SMTP_INVALID_HEADERS","permanent":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/notification/delivery.go` | Primary 1-33 | Domain rules · `DeliveryError`, `DeliveryError.Error`, `DeliveryError.Unwrap` |
| `internal/notification/delivery_test.go` | Primary 1-182 | Go checks · `TestSMTPAcceptedButResponseLostIsUnknown`, `TestSMTPNoConfigurationAndHeaderInjectionNeverLookSuccessful`, `TestPostgresEmailFencingAndUnknownDeliveryDoNotAutoResend` |
| `internal/notification/local_smtp_integration_test.go` | Primary 1-80 | Go checks · `TestLocalSMTPDeliveryCaptured` |
| `internal/notification/mailer.go` | Primary 508-667 | Domain rules · `SMTPMailer.SendRawEmail`, `SMTPMailer.sendEmail` |
| `internal/notification/queue.go` | Primary 1-278 | Domain rules · `EmailQueueStatus`, `EmailQueueItem`, `QueueStore` |
| `internal/notification/queue_test.go` | Primary 1-291 | Go checks · `TestMemoryQueueStore_Lifecycle`, `TestWorker_ProcessingAndRetry`, `TestQueuedMailer_EnqueueDelivery` |
| `internal/notification/queued_mailer.go` | Primary 1-158 | Domain rules · `QueuedMailer`, `NewQueuedMailer`, `QueuedMailer.SendOfficerNotification` |
| `internal/notification/sql_queue_store.go` | Primary 1-242 | Persistence · `SQLQueueStore`, `NewTransactionalQueueStore`, `NewSQLQueueStore` |
| `internal/notification/worker.go` | Primary 1-330 | Domain rules · `EmailSender`, `WorkerConfig`, `DefaultWorkerConfig` |
| `internal/submission/notification_intents.go` | Primary 1-198 | Domain rules · `Service.prepareNotifications`, `respondentWhatsAppNumber`, `Service.dispatchMemoryNotifications` |
| `migrations/000001_initial_schema.up.sql` | Primary 410-436 | Schema change · `email_queue` |
| `web/src/lib/go-api.ts` | Primary 1887-1888 | Client API · `queueSMTPTest` |
| `web/src/lib/store.ts` | Primary 679-694 | Client rules · store |
| `web/src/lib/types.ts` | Primary 309-333 | Data types · `SmtpConfig`, `SentNotificationEmail` |
| `web/src/views/settings/tab-email.tsx` | Primary 1-410 | Screen · `EmailSettings`, `DemoEmailSettings`, `handleSave` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 301-317 | Browser scenarios · `#035 a test email completes through the Docker Mailpit inbox`, `inbox`, `previous` |
| `internal/notification/message_templates.go` | Context (notification-templates) 1-59 | Domain rules · `applyEmailTemplate`, `CustomizeEmail`, `ResponseTemplateValues` |
| `internal/notification/submission_effects.go` | Context (notification-channels) 1-196 | Domain rules · `preparedQueue`, `preparedQueue.Enqueue`, `PrepareEmails` |
| `internal/responsequery/delivery.go` | Context (notification-channels) 1-43 | Domain rules · `Service.authorizeDelivery` |

# Officer rotation and review deadlines

Tickets & officers · stage 6 · 24 files · 2919 LOC (2919 primary) · 2 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [submission-intake](submission-intake.md), [submission-workflow](submission-workflow.md)

## Behavior and critical flows [LOCK]

- Page editors maintain the officer roster. Add or edit a linked user or standalone contact -> select preset or days and times -> save. Require email matching `^[^\s@]+@[^\s@]+\.[^\s@]+$` after trim and lowercase, unique on this page except the edited ID. Reject equal populated endpoints. The dialog guards the last selected weekday. `web/src/components/page-officers-panel.tsx -> PageOfficersPanel` `web/src/components/page-officers/duty-schedule-dialog.tsx -> DutyScheduleDialog` `web/src/lib/page-officers.ts -> validateOfficerInput`
- Editable assignment choices -> `broadcast` by default (notify on-duty pool), `claim` (self-assign) OR `round_robin`. Toggle SLA monitoring -> clamp decimal integer hours to 1..720, default 24 on parse failure, plus optional escalation email. `web/src/components/page-officers/channel-config-sections.tsx -> AssignmentAndSlaSection`

### Dispatch and escalation

- In business local time, missing start OR end -> on duty. Otherwise, match HH:mm inclusively. Overnight -> time >= start OR <= end, using the preceding date for the latter. Empty days allow all, else match trimmed lowercase Indonesian weekday OR English weekday prefix of three letters. `internal/notification/mailer.go -> IsOfficerOnDuty` `internal/notification/assignment_test.go -> TestOvernightOfficerShiftUsesStartDay`
- Mail -> active addresses containing an at sign, lowercase and trim, deduplicate in roster order, require duty ONLY IF configured. Rotation -> active on duty in roster order OR all active IF none on duty. Empty pool -> no assignment. Else choose abs(sequence % pool size), copy ID/name/email, set assigned_at to creation and append assigned system event. Twenty concurrent creations with two available officers must split 10/10. `internal/notification/mailer.go -> SelectRecipients` `internal/notification/assignment.go -> SelectRoundRobinOfficer` `internal/submission/store_submissions.go -> assignRoundRobin` `internal/submission/audit_round_robin_integration_test.go -> TestRoundRobinConcurrentPostgres` `internal/submission/submission_test.go -> TestConcurrentRoundRobinMemoryStore`
- Simple monitor -> IF hours <= 0 THEN normal with zero values. Else E = truncate((now - creation) / minute), B = 60 * hours. Remaining = B - E. E >= B -> breached, ELSE E >= 0.7B -> warning, ELSE normal. IF escalationHours > 0 THEN escalate at E >= 60 * escalationHours ELSE on breach. Alert has subject, HTML and text with submission context and review link. Client clamps elapsed to zero and rounded percentage to 100. `internal/notification/assignment.go -> CheckSubmissionSLA` `internal/notification/assignment.go -> FormatEscalationAlert` `web/src/lib/assignment-sla.ts -> computeSlaStatus`

### Service calendar and ticket clock

- Workspace settings permission required for GET and PUT. GET -> current workspace ServiceCalendar. PUT -> decode up to 16384 bytes, validate, replace and return calendar. ServiceCalendar = `{enabled:boolean, timezone:string, weekdays:int[], opens:string, closes:string, holidays:string[]}`. Both return 200 on success. Missing permission -> 403 FORBIDDEN. Missing database or storage failure -> 503 CALENDAR_UNAVAILABLE. Bad body -> 400 INVALID_CALENDAR. Invalid enabled schedule -> 422 INVALID_CALENDAR. `internal/submission/ticket_sla.go -> ServiceCalendar` Editor exposes timezone, opening and closing, weekdays and holiday dates one per line. `internal/platform/http/server.go -> HandleTicketSLACalendar` `internal/platform/http/ticket_calendar_handler.go -> HandleTicketSLACalendar` `web/src/components/ticket-sla-calendar.tsx -> TicketSLACalendar`
- Disabled -> skip calendar validation. Enabled -> loadable timezone, HH:mm opens strictly before closes, 1..7 distinct weekdays (Sunday 0 through Saturday 6), <=366 YYYY-MM-DD holidays. Disabled OR invalid clock -> continuous time. Otherwise sum positive intersections with local daily service intervals excluding holidays. `internal/submission/ticket_sla.go -> Validate` `internal/submission/ticket_sla.go -> validServiceTime` `internal/submission/ticket_sla.go -> newServiceClock` `internal/submission/ticket_sla.go -> elapsed`
- Ticket evaluation -> null IF target outside 1..720 hours OR no creation time. Start running at creation. Each event records stopped IF approved OR rejected, ELSE paused ONLY IF a pause-enabled stage tag AND unexpired pending clarification exist (until latest expiry), ELSE running. `internal/submission/ticket_sla.go -> EvaluateTicketSLA` `internal/submission/ticket_sla.go -> RecordTicketSLATx`
- Replay timeline in stored order. Ignore missing sla_mode OR times outside [cursor, now]. Before each mode change, accumulate service time [cursor, event] unless stopped. IF paused, start at max(cursor, sla_until). Move cursor to event, adopt mode and RFC3339Nano expiry. IF still running on final approval/rejection AND cursor <= updated_at < now THEN count to updated_at and stop. Count through now, resume expired pauses. `internal/submission/ticket_sla.go -> EvaluateTicketSLA`
- [INTENTIONAL_RULE] Ticket warning starts at 80%, breach at 100%. Report whole minutes. ONLY IF running AND under budget, advance remaining service duration from now across <=4000 local days, omit due_at IF no fit. `internal/submission/ticket_sla.go -> EvaluateTicketSLA` `internal/submission/ticket_sla.go -> advance`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/settings/ticket-sla-calendar` | route policy | — | — | `internal/platform/http/server.go -> GET /api/v1/settings/ticket-sla-calendar` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/settings/ticket-sla-calendar` | route policy | — | — | `internal/platform/http/server.go -> PUT /api/v1/settings/ticket-sla-calendar` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `PageOfficer` `{id:string, userId?:string, email:string, name?:string, role?:string, startTime:string, endTime:string, days?:string[], notes?:string, active:boolean}` `internal/asset/model.go -> PageOfficer`
- `TicketSLA` `{target_hours:int, elapsed_minutes:int64, mode:string, status:string, due_at?:timestamp or null}` `internal/submission/ticket_sla.go -> TicketSLA`

## Owner decisions

- [LEGACY_QUIRK] The simple monitor and ticket clock classify 70% to below 80% differently. Preserve the selected clock per surface. `internal/notification/assignment.go -> CheckSubmissionSLA` `internal/submission/ticket_sla.go -> EvaluateTicketSLA`

## Acceptance scenarios

- [LOCK] [OFFICER-ASSIGNMENT-SLA-001](../fixtures/officer-assignment-sla.json) · Rotation wraps · `internal/notification/assignment.go -> SelectRoundRobinOfficer`
  - Given `{"activeOnDuty":["A","B"]}`
  - When `{"sequenceIndex":2}`
  - Then `assigned` · result `{"officer":"A"}` · effects `[]`
- [LOCK] [OFFICER-ASSIGNMENT-SLA-002](../fixtures/officer-assignment-sla.json) · Off duty fallback · `internal/notification/assignment.go -> SelectRoundRobinOfficer`
  - Given `{"active":["B"],"onDuty":[]}`
  - When `{"sequenceIndex":3}`
  - Then `assigned` · result `{"officer":"B"}` · effects `[]`
- [LOCK] [OFFICER-ASSIGNMENT-SLA-003](../fixtures/officer-assignment-sla.json) · No active officer · `internal/notification/assignment.go -> SelectRoundRobinOfficer`
  - Given `{"active":[]}`
  - When `{"sequenceIndex":1}`
  - Then `unassigned` · result `{"officer":null}` · effects `[]`
- [LOCK] [OFFICER-ASSIGNMENT-SLA-004](../fixtures/officer-assignment-sla.json) · Simple warning boundary · `internal/notification/assignment.go -> CheckSubmissionSLA`
  - Given `{"slaHours":10,"escalationHours":0}`
  - When `{"elapsedMinutes":420}`
  - Then `warning` · result `{"ShouldEscalate":false}` · effects `[]`
- [LOCK] [OFFICER-ASSIGNMENT-SLA-005](../fixtures/officer-assignment-sla.json) · Ticket warning boundary · `internal/submission/ticket_sla.go -> EvaluateTicketSLA`
  - Given `{"target":10,"calendarEnabled":false,"timeline":[]}`
  - When `{"elapsedMinutes":480}`
  - Then `warning` · result `{"mode":"running"}` · effects `[]`
- [LOCK] [OFFICER-ASSIGNMENT-SLA-006](../fixtures/officer-assignment-sla.json) · Reject excessive target · `internal/submission/ticket_sla.go -> EvaluateTicketSLA`
  - Given `{"hasCreatedAt":true}`
  - When `{"target":721}`
  - Then `absent` · result `{"ticketSLA":null}` · effects `[]`
- [LOCK] [OFFICER-ASSIGNMENT-SLA-007](../fixtures/officer-assignment-sla.json) · Duplicate day · `internal/platform/http/ticket_calendar_handler.go -> HandleTicketSLACalendar`
  - Given `{"settings":true}`
  - When `{"enabled":true,"timezone":"UTC","opens":"08:00","closes":"17:00","weekdays":[1,1],"holidays":[]}`
  - Then `422` · result `{"code":"INVALID_CALENDAR"}` · effects `[]`
- [LOCK] [OFFICER-ASSIGNMENT-SLA-008](../fixtures/officer-assignment-sla.json) · Insufficient permission · `internal/platform/http/ticket_calendar_handler.go -> HandleTicketSLACalendar`
  - Given `{"settings":false}`
  - When `{"method":"GET"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 1861-1884, 4635-4650 | API schema · `/api/v1/settings/ticket-sla-calendar`, `ServiceCalendar` |
| `internal/asset/model.go` | Primary 292-305 | Domain rules · `PageOfficer` |
| `internal/notification/assignment.go` | Primary 1-136 | Domain rules · `SelectRoundRobinOfficer`, `SLACheckResult`, `CheckSubmissionSLA` |
| `internal/notification/assignment_test.go` | Primary 1-188 | Go checks · `TestSelectRoundRobinOfficer`, `rotates evenly among active on-duty officers`, `falls back to active officers if none are on-duty` |
| `internal/notification/mailer.go` | Primary 229-293 | Domain rules · `SelectRecipients`, `IsOfficerOnDuty` |
| `internal/platform/http/server.go` | Primary 376-378 | HTTP handling · `GET /api/v1/settings/ticket-sla-calendar`, `PUT /api/v1/settings/ticket-sla-calendar` |
| `internal/platform/http/ticket_calendar_handler.go` | Primary 1-47 | HTTP handling · `SubmissionHandler.HandleTicketSLACalendar` |
| `internal/submission/audit_round_robin_integration_test.go` | Primary 1-101 | Go checks · `TestRoundRobinConcurrentPostgres`, `TestAnonymizeQueuesPhysicalPathAndRevokesDiscussion` |
| `internal/submission/model.go` | Primary 148-163 | Domain rules · `ComputeSLAStatus` |
| `internal/submission/store_submissions.go` | Primary 1-27 | Persistence · `assignRoundRobin` |
| `internal/submission/submission_test.go` | Primary 1-43, 789-858 | Go checks · `TestConcurrentRoundRobinMemoryStore`, `TestService_SubmitRoundRobinAndSLA` |
| `internal/submission/ticket_sla.go` | Primary 1-229 | Domain rules · `ServiceCalendar`, `TicketSLA`, `ServiceCalendar.Validate` |
| `internal/submission/ticket_sla_test.go` | Primary 1-36 | Go checks · `TestTicketSLAThroughClosureAndClarification` |
| `web/src/components/page-officers-panel.tsx` | Primary 1-261 | User actions · `PageOfficersPanelProps`, `PageOfficersPanel`, `updateOfficers` |
| `web/src/components/page-officers/channel-config-sections.tsx` | Primary 196-364 | User actions · `AssignmentAndSlaSection` |
| `web/src/components/page-officers/duty-schedule-dialog.tsx` | Primary 1-365 | User actions · `DutyPreset`, `DutyScheduleDialogProps`, `DutyScheduleDialog` |
| `web/src/components/page-officers/officer-row.tsx` | Primary 1-153 | User actions · `OfficerRowProps`, `OfficerRow` |
| `web/src/components/ticket-sla-calendar.tsx` | Primary 1-48 | User actions · `TicketSLACalendar`, `weekdays`, `workspaceTimezone` |
| `web/src/lib/assignment-sla.ts` | Primary 1-219 | Client rules · `SlaCalculation`, `selectRoundRobinOfficer`, `computeSlaStatus` |
| `web/src/lib/go-api.ts` | Primary 861-868, 876-907 | Client API · `loadGoTicketSLACalendar`, `saveGoTicketSLACalendar`, `loadGoEligibleAssignees` |
| `web/src/lib/page-officers.ts` | Primary 1-232 | Client rules · `DAY_OPTIONS`, `DEFAULT_DUTY_DAYS`, `DutyPreset` |
| `web/src/lib/types.ts` | Primary 47-59 | Data types · `PageOfficer` |
| `web/tests/assignment-sla.test.ts` | Primary 1-230 | Client checks · `Round-Robin Assignment and SLA Monitor`, `SLA-01: selectRoundRobinOfficer rotates evenly among active on-duty officers`, `SLA-02: selectRoundRobinOfficer falls back to active officers when all are off-duty` |
| `web/tests/page-officers.test.ts` | Primary 1-174 | Client checks · `Page Officers & Duty Schedule Logic`, `OFFICER-01: validateOfficerInput validates emails, required fields, and duplicate officers`, `OFFICER-02: findMatchingUser matches case-insensitively with workspace users` |

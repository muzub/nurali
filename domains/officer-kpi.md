# Officer performance, workload and service compliance

Tickets & officers · stage 6 · 12 files · 2602 LOC (2102 primary) · 1 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [officer-reassignment](officer-reassignment.md), [tickets-discussion](tickets-discussion.md)

## Behavior and critical flows [LOCK]

- Staff request KPI report -> session + responses. IF nonzero asset_id:UUID THEN require workspace page and project access, scope=page, ignore project_id. ELSE scope=workspace over accessible projects, optionally narrowed by project_id:UUID. Missing session -> 401 UNAUTHORIZED, missing permission OR denied project -> 403 FORBIDDEN, service unavailable -> 503 DISCUSSION_UNAVAILABLE. Success 200 OfficersKPIReport, no-store. `internal/platform/http/discussion_handler.go -> HandleGetOfficersKPI` `internal/discussion/officer_kpi.go -> GetOfficersKPI`
- Optional from and to accept RFC3339 timestamps OR UTC dates (to includes final nanosecond). Inclusive range. Missing from -> now minus 90 calendar days without populating date_from. Missing to -> unbounded. No pages -> early empty report with zero overall compliance. `internal/platform/http/discussion_handler.go -> HandleGetOfficersKPI` `internal/discussion/officer_kpi.go -> GetOfficersKPI`
- Optional kind exact internal OR external, search trimmed case-insensitive substring of display name, email, phone OR role. only_on_duty OR on_duty equals literal true -> currently on duty only. active_only OR only_active equals literal true -> activity required. `internal/platform/http/discussion_handler.go -> HandleGetOfficersKPI` `internal/discussion/officer_kpi.go -> GetOfficersKPI`

### Identity and activity

- Start from in-scope internal response members. Merge active roster by user UUID, otherwise normalized external email OR officer ID. Register officer-ID and lowercase email aliases. Append one page title + ID per distinct nonblank title. on_duty := any matched active shift now. Overnight shifts follow starting weekday in WIB. `internal/discussion/officer_kpi.go -> GetOfficersKPI` `internal/discussion/officer_kpi_test.go -> TestIsShiftOnDutyOvernightUsesStartDayInWIB`
- For submissions created in range -> attribute current assignment to user IF assigned ID parses as UUID ELSE officer alias. Increment total_assigned. Active queue counts known pending OR in-progress categories. Every assigned record contributes to SLA. Count breached ONLY for breached sla_status. `internal/discussion/officer_kpi.go -> GetOfficersKPI`
- For every status_changed event on these submissions with recognized actor_key -> increment total_reviews, increment status_breakdown[new_status] IF nonblank. Increment resolved_count for approved OR rejected category, using retired category mapping IF key absent from current workflow. Each decision counts separately. `internal/discussion/officer_kpi.go -> GetOfficersKPI` `internal/discussion/officer_kpi.go -> isRecordedDecision` `internal/discussion/officer_kpi_test.go -> TestRecordedDecisionKeepsRetiredFinalCategory`
- Other sources filter independently by their own creation timestamp. Discussion messages count by user, else officer, else author key. Each grant counts once issued, once opened IF last_exchanged_at exists. Clarifications count by officer user, replied ONLY IF submitted. Last activity=max(status event time, message creation, token last use, clarification creation). `internal/discussion/officer_kpi.go -> GetOfficersKPI`

### Metrics

- Elapsed=(event time - submission creation) in minutes. Keep positive elapsed ONLY. For each actor + submission take minimum across messages and status changes. Median of sorted minima (mean of middle pair IF even) and arithmetic mean -> median_first_action_minutes, avg_first_response_minutes. avg_resolution_minutes=mean across all positive final decision times. Round each to one decimal. Absent samples -> median 0 and missing averages. `internal/discussion/officer_kpi.go -> GetOfficersKPI`
- SLA compliance := IF assignments=0 THEN 100 ELSE round(1000*(assignments-breaches)/assignments)/10. Overall uses summed counts across matching actors. sla_breaches=sla_breached_count, total_chat_messages=messages_sent, last_activity_at=last_active_at. `internal/discussion/officer_kpi.go -> GetOfficersKPI`
- active_within_range := any assignment, message, decision, status review, clarification sent OR link issued. Filter, count retained officers, active, by kind and on duty. Sum active queues and resolutions. Sort on duty first, descending total assigned, lowercase name ascending. `internal/discussion/officer_kpi.go -> GetOfficersKPI`
- Dashboard -> scope, dates, search, actor type, duty and activity filters. Sum reviews as actions, chat counts and breaches. Open officer, choose replacement excluding same user, provide reason, submit reassign and refresh OR display error. Ignore stale fetches. `web/src/components/officers-kpi.tsx -> OfficersKpiDashboard`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/officers/kpi` | session + PermResponses | ?kind, ?search, ?only_on_duty, ?on_duty, ?active_only, ?only_active, ?project_id, ?asset_id, ?from, ?to | 200 OfficersKPIReport | `internal/platform/http/server.go -> GET /api/v1/officers/kpi` `internal/platform/http/discussion_handler.go -> HandleGetOfficersKPI` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetOfficersKPI | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions for this operation | `internal/platform/http/discussion_handler.go -> HandleGetOfficersKPI` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `OfficerKPI` `{id:string, display_name:string, role_label:string, kind:string, email?:string, phone?:string, on_duty:boolean, duty_schedule?:string, assigned_pages:string[], assigned_page_ids:string[], total_assigned:int, active_queue:int, resolved_count:int, total_reviews:int, messages_sent:int, total_chat_messages:int, status_breakdown:map[string]int, clarifications_sent:int, clarifications_replied:int, links_issued:int, links_opened:int, median_first_action_minutes:float64, avg_first_response_minutes?:float64 or null, avg_resolution_minutes?:float64 or null, sla_breached_count:int, sla_breaches:int, sla_compliance_rate:float64, active_within_range:boolean, last_active_at?:timestamp or null, last_activity_at?:timestamp or null}` `internal/discussion/officer_kpi.go -> OfficerKPI`
- `OfficersKPIReport` `{scope:string, date_from:string, date_to:string, total_officers:int, active_officers:int, internal_officers:int, external_officers:int, on_duty_now:int, total_queue_active:int, total_resolved:int, overall_sla_compliance:float64, officers:OfficerKPI[]}` `internal/discussion/officer_kpi.go -> OfficersKPIReport`

## Owner decisions

- [LEGACY_QUIRK] Malformed date and UUID filters are silently omitted. An invalid page ID can broaden the report to workspace scope within viewer access. `internal/platform/http/discussion_handler.go -> HandleGetOfficersKPI`
- [LEGACY_QUIRK] Dashboard resolution hours = sum(reviews * (average resolution OR median first action if absent)) / sum(reviews) / 60 to one decimal, no result if zero weight. This weights by reviews and can substitute time to first action. `web/src/components/officers-kpi.tsx -> OfficersKpiDashboard`

## Acceptance scenarios

- [LOCK] [OFFICER-KPI-001](../fixtures/officer-kpi.json) · Responses permission required · `internal/platform/http/discussion_handler.go -> HandleGetOfficersKPI`
  - Given `{"session":true,"responses":false}`
  - When `{"kind":"internal"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [OFFICER-KPI-002](../fixtures/officer-kpi.json) · Restricted page project · `internal/discussion/officer_kpi.go -> GetOfficersKPI`
  - Given `{"canAccessProject":false}`
  - When `{"pageRequested":true}`
  - Then `ErrForbidden` · result `{"report":false}` · effects `[]`
- [LOCK] [OFFICER-KPI-003](../fixtures/officer-kpi.json) · One breach in three assignments · `internal/discussion/officer_kpi.go -> GetOfficersKPI`
  - Given `{"hasPages":true}`
  - When `{"assigned":3,"breached":1}`
  - Then `200` · result `{"sla_compliance_rate":66.7}` · effects `[]`
- [LOCK] [OFFICER-KPI-004](../fixtures/officer-kpi.json) · Positive minima by submission · `internal/discussion/officer_kpi.go -> GetOfficersKPI`
  - Given `{"hasPages":true}`
  - When `{"firstMinutesBySubmission":[[10,5,20],[15,0]]}`
  - Then `200` · result `{"median_first_action_minutes":10,"avg_first_response_minutes":10}` · effects `[]`
- [LOCK] [OFFICER-KPI-005](../fixtures/officer-kpi.json) · No matching pages · `internal/discussion/officer_kpi.go -> GetOfficersKPI`
  - Given `{"pages":[]}`
  - When `{"active_only":true}`
  - Then `200` · result `{"officers":[],"overall_sla_compliance":0}` · effects `[]`
- [LOCK] [OFFICER-KPI-006](../fixtures/officer-kpi.json) · Unknown status excluded · `internal/discussion/officer_kpi.go -> isRecordedDecision`
  - Given `{"known":false,"retired":false}`
  - When `{"key":"outside"}`
  - Then `decision` · result `{"resolved":false}` · effects `[]`
- [LOCK] [OFFICER-KPI-007](../fixtures/officer-kpi.json) · Retired rejection still counts · `internal/discussion/officer_kpi.go -> isRecordedDecision`
  - Given `{"known":false,"retiredCategory":"rejected"}`
  - When `{"key":"old_denial"}`
  - Then `decision` · result `{"resolved":true}` · effects `[]`
- [LOCK] [OFFICER-KPI-008](../fixtures/officer-kpi.json) · After midnight on previous shift · `internal/discussion/officer_kpi_test.go -> TestIsShiftOnDutyOvernightUsesStartDayInWIB`
  - Given `{"start":"22:00","end":"06:00","day":"Mon"}`
  - When `{"weekday":"Tue","localTime":"01:00"}`
  - Then `duty` · result `{"on_duty":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/discussion/officer_kpi.go` | Primary 1-672 | Domain rules · `OfficerKPI`, `OfficersKPIReport`, `OfficersKPIQuery` |
| `internal/discussion/officer_kpi_test.go` | Primary 1-33 | Go checks · `TestRecordedDecisionKeepsRetiredFinalCategory`, `TestIsShiftOnDutyOvernightUsesStartDayInWIB` |
| `internal/platform/http/discussion_handler.go` | Primary 325-379 | HTTP handling · `DiscussionHandler.HandleGetOfficersKPI` |
| `internal/platform/http/server.go` | Primary 393-394 | HTTP handling · `GET /api/v1/officers/kpi` |
| `web/src/components/officers-kpi.tsx` | Primary 1-763 | User actions · `OfficersKpiDashboardProps`, `OfficersKpiDashboard`, `openReassignPanel` |
| `web/src/lib/assignment-sla.ts` | Primary 220-431 · Context (officer-assignment-sla) 1-219 | Client rules · `OfficerPerformanceStats`, `computeOfficerPerformance`, `synthesizeTimeline` |
| `web/src/lib/go-api.ts` | Primary 925-943 | Client API · `loadGoOfficersKPI` |
| `web/src/lib/types.ts` | Primary 357-384 | Data types · `OfficerKPI`, `OfficersKPIResponse` |
| `web/src/views/officers-directory.tsx` | Primary 1-34 | Screen · `OfficersDirectoryView` |
| `web/tests/officer-performance-timeline.test.ts` | Primary 1-284 | Client checks · `Officer Performance Analytics & Audit Log Timeline`, `PERF-01: calculates workload and performance metrics correctly`, `PERF-02: handles empty officers and zero responses gracefully` |
| `internal/responsequery/eligibility.go` | Context (officer-reassignment) 1-49 | Domain rules · `protectedEligibility` |
| `web/src/lib/page-officers.ts` | Context (officer-assignment-sla) 1-232 | Client rules · `DAY_OPTIONS`, `DEFAULT_DUTY_DAYS`, `DutyPreset` |

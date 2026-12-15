# Traffic recording and asset analytics

Short links (pilot) · stage 1 · 21 files · 2831 LOC (2413 primary) · 1 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [shortlinks-forwarding](shortlinks-forwarding.md)

## Behavior and critical flows [LOCK]

- Visitor interaction -> record event. Operator -> GET analytics by UUID with session AND PermResponses AND workspace asset AND project access -> 200 AssetAnalyticsResult. Invalid ID -> 400 INVALID_ID, foreign OR missing -> 404 NOT_FOUND, project denial -> 403 FORBIDDEN, retrieval failure -> 500 INTERNAL_ERROR. `internal/platform/http/server.go -> PermResponses` `internal/platform/http/traffic_handler.go -> HandleGetAssetAnalytics` `internal/traffic/model.go -> AssetAnalyticsResult`
- Internal RecordEventRequest `{WorkspaceID:UUID,ProjectID:UUID|null,AssetID:UUID,EventType:view|click|redirect,TargetURL:string,BlockID:string,Referrer:string,UserAgent:string,ClientIP:string,Source:real|fixture|empty}` -> TrafficEvent with new UUID, current UTC, empty source -> real, zero project -> null. `ipHash = ClientIP=="" ? "" : hex(SHA256(WorkspaceID+":"+salt+":"+ClientIP))[0:16]`. `internal/traffic/model.go -> RecordEventRequest` `internal/traffic/model.go -> TrafficEvent` `internal/traffic/service.go -> buildEvent`
- Lowercase user agent. Empty -> Desktop/Unknown/Unknown. First match wins. iPad OR (Android AND NOT mobile) OR tablet -> Tablet. Else mobile OR iPhone OR iPod OR Android -> Mobile, else Desktop. Browser order Edge, Chrome, Safari, Firefox, API Client (curl/PowerShell/Postman), Other. OS order iOS, Windows, macOS, Android, Linux, Other. `internal/traffic/service.go -> parseUserAgent`
- Blank, unparsable OR hostless referrer -> direct. Lowercase hostname minus trailing dot. Match exact domain OR dot-delimited subdomain. google.{com,co.id,co.uk,fr,de} -> google, twitter.com OR t.co OR x.com -> twitter, facebook.com OR fb.com -> facebook, youtube.com OR youtu.be -> youtube, instagram/linkedin/tiktok/whatsapp dot com -> respective name. localhost/127.0.0.1/::1 -> internal. Else normalized host. `internal/traffic/service.go -> categorizeReferrer` `internal/traffic/remediation_test.go -> TestReview2110ReferrerDomainBoundaries`
- Async admission -> enqueue up to 5000, IF full THEN count drop AND return false. Flush at 50 events OR 10 ms tick OR explicit flush. Gate batches by workspace when configured, count blocked drops AND write errors separately. Evict affected analytics after batch attempt OR successful synchronous write. Cache by asset for <30s. `internal/traffic/service.go -> NewService` `internal/traffic/service.go -> RecordEventAsync` `internal/traffic/service.go -> worker` `internal/traffic/service.go -> recordBatch` `internal/traffic/service.go -> RecordEvent` `internal/traffic/service.go -> GetAssetAnalytics`

### Aggregation and screen

- [INTENTIONAL_RULE] PostgreSQL read-only repeatable snapshot, 10s timeout. Across ALL recorded events for asset including fixtures, `V,C,R = counts(view,click,redirect)`, `CTR = V>0 ? 100*(C+R)/V : 0`, unique = distinct nonempty ipHash. Public real view count separately requires workspace AND asset AND view AND real. `internal/traffic/sql_analytics.go -> boundedAnalytics` `internal/traffic/store.go -> GetRealViewCount`
- Group devices/channels, blank -> Desktop/direct respectively. Rank by count DESC then label ASC, merge ranks >20 into Other, sort again, `percentage=100*groupCount/allEvents`. Timeline = populated UTC dates YYYY-MM-DD ascending from today-365 through today inclusive, window 366. Return newest 50 events by createdAt DESC then id DESC. Empty groups -> []. `internal/traffic/sql_analytics.go -> boundedAnalytics`
- [REDESIGN_CANDIDATE] LinkAnalytics reads workspace traffic. Default 30 daily bins OR 24 hourly bins. `end=(floor(clock/binWidth)+1)*binWidth`, include start=end-bins*binWidth through clock inclusive, sum count by half-open bin, channel, device AND local source. Filtered spreadsheet includes timestamp/channel/device/clicks/source. Mark exporting until success OR error toast. `web/src/components/link-analytics.tsx -> LinkAnalytics`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/assets/{id}/analytics` | session AND PermResponses AND project access | `path UUID` | `200 AssetAnalyticsResult` | `internal/platform/http/server.go -> GET /api/v1/assets/{id}/analytics` `internal/platform/http/traffic_handler.go -> HandleGetAssetAnalytics` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleGetAssetAnalytics | 400 `INVALID_ID` — Invalid asset ID<br>401 `UNAUTHORIZED` — Authentication required<br>404 `NOT_FOUND` — Asset not found<br>403 `FORBIDDEN` — You are not authorized for this asset<br>500 `INTERNAL_ERROR` — Failed to retrieve analytics | `internal/platform/http/traffic_handler.go -> HandleGetAssetAnalytics` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `TrafficEvent` `{id:UUID, workspaceId:UUID, projectId?:UUID or null, assetId:UUID, eventType:EventType, targetUrl?:string, blockId?:string, channel:string, device:DeviceType, browser?:string, os?:string, referrer?:string, ipHash?:string, source:TrafficSource, createdAt:timestamp}` `internal/traffic/model.go -> TrafficEvent`
- `TrafficSummary` `{totalViews:int64, totalClicks:int64, totalRedirects:int64, ctr:float64, uniqueVisitors:int64}` `internal/traffic/model.go -> TrafficSummary`
- `DeviceBreakdown` `{device:DeviceType, count:int64, percentage:float64}` `internal/traffic/model.go -> DeviceBreakdown`
- `ChannelBreakdown` `{channel:string, count:int64, percentage:float64}` `internal/traffic/model.go -> ChannelBreakdown`
- `TimelinePoint` `{date:string, views:int64, clicks:int64, redirects:int64}` `internal/traffic/model.go -> TimelinePoint`
- `AssetAnalyticsResult` `{timelineWindowDays?:int, assetId:UUID, summary:TrafficSummary, devices:DeviceBreakdown[], channels:ChannelBreakdown[], timeline:TimelinePoint[], recentEvents:TrafficEvent[]}` `internal/traffic/model.go -> AssetAnalyticsResult`

## Owner decisions

- [LEGACY_QUIRK] Link export labels all nonlocal events as simulated, while server events support real AND fixture. Confirm mapping before unifying datasets. `web/src/components/link-analytics.tsx -> LinkAnalytics` `internal/traffic/model.go -> TrafficSource`

## Acceptance scenarios

- [LOCK] [SHORTLINKS-TRAFFIC-001](../fixtures/shortlinks-traffic.json) · Redirects contribute to CTR · `internal/traffic/sql_analytics.go -> boundedAnalytics`
  - Given `{"asset":"A"}`
  - When `{"views":2,"clicks":1,"redirects":2}`
  - Then `success` · result `{"ctr":150}` · effects `[]`
- [LOCK] [SHORTLINKS-TRAFFIC-002](../fixtures/shortlinks-traffic.json) · Zero denominator · `internal/traffic/sql_analytics.go -> boundedAnalytics`
  - Given `{"asset":"A"}`
  - When `{"views":0,"clicks":1,"redirects":2}`
  - Then `success` · result `{"ctr":0}` · effects `[]`
- [LOCK] [SHORTLINKS-TRAFFIC-003](../fixtures/shortlinks-traffic.json) · Recent result bound · `internal/traffic/sql_analytics.go -> boundedAnalytics`
  - Given `{"asset":"A"}`
  - When `{"events":51}`
  - Then `success` · result `{"recentCount":50}` · effects `[]`
- [LOCK] [SHORTLINKS-TRAFFIC-004](../fixtures/shortlinks-traffic.json) · Require domain boundary · `internal/traffic/service.go -> categorizeReferrer`
  - Given `{}`
  - When `{"referrer":"https://notgoogle.com/path"}`
  - Then `classified` · result `{"channel":"notgoogle.com"}` · effects `[]`
- [LOCK] [SHORTLINKS-TRAFFIC-005](../fixtures/shortlinks-traffic.json) · Full queue · `internal/traffic/service.go -> RecordEventAsync`
  - Given `{"queueLength":5000}`
  - When `{"eventType":"view"}`
  - Then `rejected` · result `{"accepted":false,"dropDelta":1}` · effects `[]`
- [LOCK] [SHORTLINKS-TRAFFIC-006](../fixtures/shortlinks-traffic.json) · Project denied · `internal/platform/http/traffic_handler.go -> HandleGetAssetAnalytics`
  - Given `{"permResponses":true,"workspaceMatch":true,"canAccessProject":false}`
  - When `{"id":"00000000-0000-4000-8000-000000000012"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [SHORTLINKS-TRAFFIC-007](../fixtures/shortlinks-traffic.json) · Malformed identifier at GET /api/v1/assets/{id}/analytics · `internal/platform/http/traffic_handler.go -> HandleGetAssetAnalytics`
  - Given `{"access":"authorized"}`
  - When `{"operation":"GET /api/v1/assets/{id}/analytics","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`
- [LOCK] [SHORTLINKS-TRAFFIC-008](../fixtures/shortlinks-traffic.json) · Missing authenticated principal at GET /api/v1/assets/{id}/analytics · `internal/platform/http/traffic_handler.go -> HandleGetAssetAnalytics`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/assets/{id}/analytics"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 2577-2597, 5201-5280 | API schema · `/api/v1/assets/{id}/analytics`, `TrafficSummary`, `DeviceBreakdown` |
| `internal/platform/http/server.go` | Primary 489-493 · Context (shortlinks-forwarding) 471-478 | HTTP handling · `GET /api/v1/assets/{id}/analytics`, `GET /s/{code}`, `GET /r/{slug}` |
| `internal/platform/http/traffic_handler.go` | Primary 1-67 | HTTP handling · `TrafficHandler`, `NewTrafficHandler`, `TrafficHandler.TrafficService` |
| `internal/platform/http/traffic_handler_test.go` | Primary 1-189 · Context (shortlinks-forwarding) 190-285 | Go checks · `TestMicrositeAndTrafficWorkflow`, `setupTestServer`, `TestShortLinkRedirectAndUnlock` |
| `internal/platform/http/visitor_counter_test.go` | Primary 1-157 | Go checks · `TestVisitorCounterPublicationAndReadOnly`, `TestVisitorCounterProtectionAndInactive` |
| `internal/traffic/model.go` | Primary 1-108 | Domain rules · `EventType`, `DeviceType`, `TrafficSource` |
| `internal/traffic/remediation_test.go` | Primary 1-11 | Go checks · `TestReview2110ReferrerDomainBoundaries` |
| `internal/traffic/service.go` | Primary 1-507 | Domain rules · `cacheEntry`, `Service`, `Service.DroppedEvents` |
| `internal/traffic/sql_analytics.go` | Primary 1-102 | Domain rules · `SQLStore.boundedAnalytics` |
| `internal/traffic/store.go` | Primary 1-413 | Persistence · `Store`, `MemoryStore`, `NewMemoryStore` |
| `internal/traffic/traffic_test.go` | Primary 1-611 | Go checks · `TestTrafficRecordingAndAggregation`, `TestUserAgentParsing`, `TestReferrerCategorization` |
| `internal/traffic/visitor_counter_test.go` | Primary 1-51 | Go checks · `TestVisitorCounterMemory`, `TestVisitorCounterPostgres`, `checkRealViews` |
| `migrations/000001_initial_schema.up.sql` | Primary 1031-1053 | Schema change · `traffic_events` |
| `migrations/000003_add_traffic_events_created_at_idx.up.sql` | Primary 1 | Schema change · `idx_traffic_events_created_at` |
| `web/src/components/link-analytics.tsx` | Primary 1-29 | User actions · `LinkAnalytics`, `all`, `events` |
| `web/src/lib/go-api.ts` | Primary 839-841 · Context (shortlinks-access) 1225-1334 | Client API · `loadGoPublicQR`, `BackendPublicLink`, `mapPublicLinkToAsset` |
| `web/src/lib/store.ts` | Primary 647-652 | Client rules · `state` |
| `web/src/lib/traffic.ts` | Primary 1-28 | Client rules · `referralChannels`, `devices`, `seedTraffic` |
| `web/src/lib/types.ts` | Primary 255 | Data types · `TrafficEvent` |
| `internal/asset/model.go` | Context (shortlinks-access) 481-512, 652-682 | Domain rules · `ShortLinkSettings`, `PublicLinkDTO` |
| `internal/platform/http/redirect_handler.go` | Context (shortlinks-forwarding) 1-141 | HTTP handling · `RedirectHandler`, `NewRedirectHandler`, `RedirectHandler.SetRateLimiter` |

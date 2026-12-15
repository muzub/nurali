# Google Sheets connection and dataset synchronization

Reference data & sync · stage 2 · 14 files · 2385 LOC (2385 primary) · 6 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [master-data-datasets](master-data-datasets.md), [workspace-settings](workspace-settings.md)

## Behavior and critical flows [LOCK]

- Public status GET -> 200 StatusResponse. `enabled=configured=client ID and client secret both nonblank AND encryption key length>=16`. Missing service -> both false. Workspace connection GET -> session AND master, 200 ConnectedAccount, connected=false when OAuth manager absent. Availability and account connection are separate. `internal/platform/http/integration_handler.go -> HandleSheetsStatus` `internal/sheets/service.go -> Status` `internal/sheets/config.go -> Enabled` `internal/platform/http/integration_handler.go -> HandleSheetsConnection`
- [REDESIGN_CANDIDATE] Dataset input tabs default to preview IF columns present ELSE paste. Sheets tab -> show server availability and account, require URL beginning `https://docs.google.com/spreadsheets/d/`, set busy, submit project, URL and optional dataset ID, replace preview with returned columns, rows and key, display success/error, clear busy. `web/src/views/master-data/input-sources-tabs.tsx -> InputSourcesTabs` `web/src/lib/go-api.ts -> syncGoSheets`

### Workspace authorization

- All routes except status need session AND master. Start and sync also check master feature (403 FORBIDDEN when explicitly disabled). OAuth start POST without payload -> 200 `{authorize_url:string}`. Use configured public callback URL, one-time state bound to workspace and session for 10 minutes, S256 PKCE, read-only spreadsheets and email scopes, offline consent. `internal/platform/http/server.go -> RequireAuth` `internal/platform/http/integration_handler.go -> ensureMasterFeature` `internal/platform/http/integration_handler.go -> HandleSheetsOAuthStart` `internal/platform/http/integration_handler.go -> sheetsCallbackURL` `internal/sheets/oauth.go -> StartOAuth` `internal/sheets/oauth.go -> googleSheetsScope` `internal/sheets/oauth.go -> oauthStateTTL`
- Callback GET `{state:string,code:string,error?:string}`. Delete unexpired state returning binding and verifier -> check workspace AND nonempty stored session against caller -> exchange code -> encrypt tokens bound to workspace and connection. In one transaction revoke previous active provider connections and insert new workspace connection. Redirect 302 `/#/master-data?sheets_oauth=connected` OR `/#/master-data?sheets_oauth=error` on provider/error path. `internal/platform/http/integration_handler.go -> HandleSheetsOAuthCallback` `internal/sheets/oauth.go -> CompleteOAuth` `internal/sheets/oauth.go -> sealGoogleTokens`
- Use stored access token IF nonempty AND expiry > now + 60s. ELSE refresh, preserve old refresh token and scope IF omitted, recheck active connection under row lock and prefer already refreshed token. New expiry `now+max(expires_in,60)s`. Disconnect DELETE -> mark active provider rows revoked, 200 `{disconnected:true}` even when manager absent. `internal/sheets/oauth.go -> GetAccessToken` `internal/sheets/oauth.go -> Disconnect` `internal/platform/http/integration_handler.go -> HandleSheetsDisconnect`

### One-shot synchronization

- POST syncSheetPayload -> server overrides workspace and actor from session. Require nonblank spreadsheet_url AND project_id, valid project UUID and access. access_token may be omitted, empty -> workspace connection. Missing/revoked token -> 401 GOOGLE_AUTH_REQUIRED. Disabled -> 400 SHEETS_DISABLED. `SyncRequest` is the service input. `internal/platform/http/integration_handler.go -> HandleSheetsSync` `internal/sheets/service.go -> SyncToDataset` `internal/sheets/client.go -> FetchSheetValues`
- Trim URL. Extract first 15..100 letters/digits/underscore/hyphen after `/d/` or at start. Fallback bare ID length 15..100 without spaces, slash, ? or #. No match -> 400 INVALID_URL. Read formatted values for sheet_range default `A1:ZZ25000`. Response `{range:string,majorDimension:string,values:any[][],error?:{code:int,message:string,status:string}}`. `internal/sheets/parser.go -> ExtractSpreadsheetID` `internal/sheets/parser.go -> spreadsheetIDRegex` `internal/sheets/client.go -> FetchSheetValues` `internal/sheets/client.go -> sheetsValuesResponse` `internal/sheets/client.go -> apiErr`
- Default timeout 15s, 3 retries on network/read failures or HTTP 429/503. Delay starts 50ms, doubles to 5s cap, positive Retry-After seconds override up to 5s. Honor cancellation. Exhausted quota errors -> 429 QUOTA_EXCEEDED. Provider 401 -> 401 GOOGLE_AUTH_REQUIRED. `internal/sheets/client.go -> NewHTTPClient` `internal/sheets/client.go -> FetchSheetValues` `internal/sheets/client.go -> sleepWithContext` `internal/platform/http/integration_handler.go -> HandleSheetsSync`
- Reject raw row count >1+maxRows (default 10000 data rows) BEFORE dropping empty rows. First row required as nonempty-width header. Trim strings, missing name -> Column_N one-based. Reserve originals, append _2, _3 etc until no assigned OR reserved collision. Skip empty data rows, project to header width, missing OR null -> empty string. Require data. Exact supplied key must exist ELSE reject. Omitted key -> dataset key detector. `internal/sheets/service.go -> SyncToDataset` `internal/sheets/parser.go -> ConvertSheetValuesToDataRows` `internal/sheets/remediation_test.go -> TestReview2110HeaderSuffixCollisionPreservesEveryCell`
- IF dataset_id supplied THEN load scoped dataset, reject conflicting nonempty project, preserve prior title/description when blank, key precedence explicit -> existing IF still present -> detected. Write new version. ELSE create with supplied title OR `Synced Sheet (first eight ID characters)`. Processing, target mismatch or persistence errors -> 500 SYNC_FAILED. 200 `{message:string,version:DatasetVersion}` on success. `internal/sheets/service.go -> SyncToDataset` `internal/platform/http/integration_handler.go -> HandleSheetsSync`
- `DatasetVersion={id:string,dataset_id:string,version:int,key_column:string,columns:string[],row_count:int,rows?:map<string,string>[],created_by?:string,created_at:timestamp}`. Preview consumes rows, columns and key_column from the [dataset version schema](../DATA_MODEL.md). `internal/sheets/service.go -> SyncToDataset` `web/src/views/master-data/input-sources-tabs.tsx -> InputSourcesTabs` `web/src/lib/go-api.ts -> syncGoSheets`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/integrations/sheets/status` | public | — | `200 StatusResponse` | `internal/platform/http/server.go -> GET /api/v1/integrations/sheets/status` `internal/platform/http/integration_handler.go -> HandleSheetsStatus` |
| [REDESIGN_CANDIDATE] `GET /api/v1/integrations/sheets/connection` | session AND master | — | `200 ConnectedAccount` | `internal/platform/http/server.go -> GET /api/v1/integrations/sheets/connection` `internal/platform/http/integration_handler.go -> HandleSheetsConnection` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/integrations/sheets/connection` | session AND master | — | `200 {disconnected:true}` | `internal/platform/http/server.go -> DELETE /api/v1/integrations/sheets/connection` `internal/platform/http/integration_handler.go -> HandleSheetsDisconnect` |
| [REDESIGN_CANDIDATE] `POST /api/v1/integrations/sheets/oauth/start` | session AND master AND master feature | — | `200 {authorize_url:string}` | `internal/platform/http/server.go -> POST /api/v1/integrations/sheets/oauth/start` `internal/platform/http/integration_handler.go -> HandleSheetsOAuthStart` |
| [LOCK] `GET /api/v1/integrations/sheets/oauth/callback` | session AND master | `?error:string OR ?state:string AND ?code:string` | `302 redirect` | `internal/platform/http/server.go -> GET /api/v1/integrations/sheets/oauth/callback` `internal/platform/http/integration_handler.go -> HandleSheetsOAuthCallback` |
| [REDESIGN_CANDIDATE] `POST /api/v1/integrations/sheets/sync` | session AND master AND master feature AND project access | syncSheetPayload | `200 {message:string,version:DatasetVersion}` | `internal/platform/http/server.go -> POST /api/v1/integrations/sheets/sync` `internal/platform/http/integration_handler.go -> HandleSheetsSync` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleSheetsConnection | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions<br>500 `OAUTH_STATUS_FAILED` — Failed to read Google Sheets connection | `internal/platform/http/integration_handler.go -> HandleSheetsConnection` |
| HandleSheetsDisconnect | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions<br>500 `DISCONNECT_FAILED` — Failed to disconnect Google Sheets | `internal/platform/http/integration_handler.go -> HandleSheetsDisconnect` |
| HandleSheetsOAuthStart | 400 `SHEETS_DISABLED` — Google Sheets integration is not configured on this server.<br>401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions to connect Google Sheets<br>500 `OAUTH_START_FAILED` — Failed to start Google Sheets OAuth flow | `internal/platform/http/integration_handler.go -> HandleSheetsOAuthStart` |
| HandleSheetsSync | 400 `SHEETS_DISABLED` — Google Sheets integration is disabled on this server. Direct sync is not available.<br>401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions to manage master datasets<br>400 `INVALID_PAYLOAD` — invalid payload<br>400 `VALIDATION_FAILED` — Spreadsheet URL is required<br>400 `VALIDATION_FAILED` — project_id is required<br>400 `INVALID_PROJECT_ID` — Invalid project UUID<br>403 `FORBIDDEN` — You do not have access to this project<br>400 `SHEETS_DISABLED` — sheets disabled<br>400 `INVALID_URL` — invalid url<br>429 `QUOTA_EXCEEDED` — quota exceeded<br>401 `GOOGLE_AUTH_REQUIRED` — google auth required<br>500 `SYNC_FAILED` — Failed to synchronize spreadsheet to dataset | `internal/platform/http/integration_handler.go -> HandleSheetsSync` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `syncSheetPayload` `{workspace_id?:string, project_id:string, dataset_id?:string, title?:string, description?:string, spreadsheet_url:string, sheet_range?:string, key_column?:string, access_token:string}` `internal/platform/http/integration_handler.go -> syncSheetPayload`
- `ConnectedAccount` `{connected:boolean, account_label?:string}` `internal/sheets/oauth.go -> ConnectedAccount`
- `StatusResponse` `{enabled:boolean, configured:boolean, message:string}` `internal/sheets/service.go -> StatusResponse`
- `SyncRequest` `{workspace_id:string, project_id:string, dataset_id?:string, title?:string, description?:string, spreadsheet_url:string, sheet_range?:string, key_column?:string, access_token:string, updated_by:string}` `internal/sheets/service.go -> SyncRequest`

## Owner decisions

- [LEGACY_QUIRK] Feature read error allows start and sync to proceed. `internal/platform/http/integration_handler.go -> ensureMasterFeature`
- [LEGACY_QUIRK] Sync updates without expected_version. Concurrent manual edits can be superseded. `internal/sheets/service.go -> SyncToDataset`
- [LEGACY_QUIRK] Browser URL check is narrower than server extraction, which accepts bare IDs and prefix matches. `internal/sheets/parser.go -> ExtractSpreadsheetID` `web/src/views/master-data/input-sources-tabs.tsx -> InputSourcesTabs`

## Acceptance scenarios

- [LOCK] [INTEGRATION-SHEETS-001](../fixtures/integration-sheets.json) · Duplicate header protects reserved suffix · `internal/sheets/parser.go -> ConvertSheetValuesToDataRows`
  - Given `{}`
  - When `{"values":[["ID","A","A","A_2"],["007","x","y","z"]]}`
  - Then `converted` · result `{"columns":["ID","A","A_3","A_2"],"detectedKey":"ID"}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-002](../fixtures/integration-sheets.json) · Custom key missing · `internal/sheets/parser.go -> ConvertSheetValuesToDataRows`
  - Given `{}`
  - When `{"values":[["ID"],["01"]],"customKeyColumn":"Code"}`
  - Then `reject` · result `{"saved":false}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-003](../fixtures/integration-sheets.json) · Raw row count beyond default · `internal/sheets/service.go -> SyncToDataset`
  - Given `{"configured":true,"maxRows":10000}`
  - When `{"rawRowsIncludingHeader":10002}`
  - Then `reject` · result `{"saved":false}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-004](../fixtures/integration-sheets.json) · Disabled integration · `internal/platform/http/integration_handler.go -> HandleSheetsSync`
  - Given `{"enabled":false,"session":true}`
  - When `{"operation":"sync"}`
  - Then `400` · result `{"code":"SHEETS_DISABLED"}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-005](../fixtures/integration-sheets.json) · Project access denied · `internal/platform/http/integration_handler.go -> HandleSheetsSync`
  - Given `{"enabled":true,"master":true,"projectAssigned":false}`
  - When `{"project_id":"00000000-0000-4000-8000-000000000002","spreadsheet_url":"abcdefghijklmnop"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-006](../fixtures/integration-sheets.json) · Previously consumed state · `internal/sheets/oauth.go -> CompleteOAuth`
  - Given `{"stateExists":false,"configured":true}`
  - When `{"operation":"callback"}`
  - Then `ErrOAuthStateInvalid` · result `{"connected":false}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-007](../fixtures/integration-sheets.json) · Provider quota exhausted · `internal/platform/http/integration_handler.go -> HandleSheetsSync`
  - Given `{"authorized":true,"providerResult":"ErrQuotaExceeded"}`
  - When `{"operation":"sync"}`
  - Then `429` · result `{"code":"QUOTA_EXCEEDED"}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-008](../fixtures/integration-sheets.json) · Minimum bare ID length · `internal/sheets/parser.go -> ExtractSpreadsheetID`
  - Given `{}`
  - When `{"raw":"abcdefghijklmno"}`
  - Then `accepted` · result `{"spreadsheetID":"abcdefghijklmno"}` · effects `[]`
- [LOCK] [INTEGRATION-SHEETS-009](../fixtures/integration-sheets.json) · Missing authenticated principal at GET /api/v1/integrations/sheets/connection · `internal/platform/http/integration_handler.go -> HandleSheetsConnection`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/integrations/sheets/connection"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/http/integration_handler.go` | Primary 1-273 | HTTP handling · `IntegrationHandler`, `NewIntegrationHandler`, `IntegrationHandler.SetPublicBaseURL` |
| `internal/platform/http/integration_handler_test.go` | Primary 1-248 | Go checks · `TestIntegrationHandler_SheetsStatus`, `TestIntegrationHandler_SheetsSyncDisabled`, `TestIntegrationHandler_ValidateHTML` |
| `internal/platform/http/server.go` | Primary 508-514 | HTTP handling · `GET /api/v1/integrations/sheets/status`, `GET /api/v1/integrations/sheets/connection`, `DELETE /api/v1/integrations/sheets/connection` |
| `internal/sheets/client.go` | Primary 1-171 | Domain rules · `Client`, `HTTPClient`, `NewHTTPClient` |
| `internal/sheets/config.go` | Primary 1-58 | Domain rules · `Config`, `Config.Enabled`, `DefaultConfig` |
| `internal/sheets/oauth.go` | Primary 1-440 | Domain rules · `ConnectedAccount`, `storedOAuthTokens`, `googleTokenResponse` |
| `internal/sheets/oauth_test.go` | Primary 1-138 | Go checks · `TestGoogleOAuthStartCompleteRefreshAndDisconnectPostgres`, `mustParseState` |
| `internal/sheets/parser.go` | Primary 1-132 | Domain rules · `ExtractSpreadsheetID`, `ConvertSheetValuesToDataRows` |
| `internal/sheets/remediation_test.go` | Primary 1-21 | Go checks · `TestReview2110HeaderSuffixCollisionPreservesEveryCell` |
| `internal/sheets/service.go` | Primary 1-188 | Domain rules · `MasterDataUpdater`, `StatusResponse`, `SyncRequest` |
| `internal/sheets/sheets_test.go` | Primary 1-314 | Go checks · `TestConfig_Enabled`, `TestParser_ExtractSpreadsheetID`, `TestParser_ConvertSheetValuesToDataRows` |
| `web/src/lib/go-api.ts` | Primary 1511-1565 | Client API · `SheetsStatus`, `fetchGoSheetsStatus`, `startGoSheetsOAuth` |
| `web/src/views/master-data/input-sources-tabs.tsx` | Primary 1-330 | Screen · `SheetsStatus`, `InputSourcesTabsProps`, `InputSourcesTabs` |
| `web/tests/sheets-sync-and-sandbox.test.ts` | Primary 77-86 | Client checks · `isValidSheetsUrl` |

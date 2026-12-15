# TAUTAN Go system contract

## 1. System overview and capabilities

- [LOCK] Separate workspace operators, assigned projects and public visitors. Password and Google sessions carry different scopes. `internal/workspace/policy.go -> CanAccessProject` · `internal/googleauth/service.go -> HandleCallback`
- [LOCK] Manage forms, microsites, short links and a file library. Publish separately from draft editing. `internal/platform/http/server.go -> NewServer` · `cmd/api/main.go -> main`
- [LOCK] Accept submissions with uploads. Route reviews, ticket discussions, check-in and responses through scoped interfaces. `internal/platform/http/server.go -> NewServer` · `internal/submission/service.go -> SubmitForm`
- [LOCK] Maintain reference datasets, synchronize Sheets, issue documents and install HR service packages. `cmd/api/main.go -> main` · `internal/platform/http/hr_services_handler.go -> register`
- [LOCK] Serve report projections and exports, dispatch messages and supervise maintenance, audit and recovery. `internal/report/projection.go -> ProjectSharedReport` · `internal/notification/worker.go -> ProcessBatch` · `cmd/api/main.go -> main`

## 2. System architecture and boundaries

[LOCK] Arrows indicate interactions. Internal partitioning, storage adapters, queue implementation and deployment topology are [UPGRADE]. Evidence covers the full diagram. `cmd/api/main.go -> main` · `internal/platform/http/server.go -> NewServer` · `internal/sheets/client.go -> FetchSheetValues` · `internal/notification/worker.go -> ProcessBatch` · `internal/platform/turnstile/verifier.go -> Verify`

```mermaid
flowchart TD
    A["Workspace operators"] --> B["Identity, workspace and project access"]
    C["Public visitors"] --> D["Page, microsite and link access"]
    B --> E["Authoring, files and master data"]
    E --> D
    D --> F["Intake, review and tickets"]
    B --> F
    B --> G["Documents, reports and operations"]
    F --> G
    E --> H[("Workspace records and snapshots")]
    F --> H
    G --> H
    H --> I["Delivery, recovery and retention jobs"]
    G --> J[("Files and artifacts")]
    E --> J
    F --> J
    B --> K["Google identity"]
    D --> L["Google identity and Turnstile"]
    E --> M["Google Sheets"]
    I --> N["Mail and messaging providers"]
```

- [LOCK] Separate workspace identity, public access, recipient-specific capabilities and operator controls. A browser session alone NEVER authorizes a different workspace. `internal/platform/http/auth_middleware.go -> AuthMiddleware` · `internal/platform/http/google_auth_handler.go -> Authorize` · `internal/report/service.go -> IssueReportGrant` · `internal/platform/http/local_control.go -> localControl`
- [UPGRADE] Preserve externally observable acceptance, failure, visibility, atomicity, ordering and de-duplication. Replace in-process scheduling, database layout, crypto providers and framework routing freely within those outcomes. `cmd/api/main.go -> main` · `internal/identity/service.go -> Authenticate` · `internal/notification/worker.go -> ProcessBatch`

## 3. Platform and precision semantics [LOCK]

| Subject | Required behavior | Evidence |
|---|---|---|
| New numeric answer | Parse finite binary64 AND match `^(?:\d+(?:\.\d{0,2})?\|\.\d{1,2})$`. Year additionally matches `^(19\|20\|21)\d{2}$`. No implicit rounding on admission. | `internal/submission/validator.go -> ValidateSubmission` · `internal/submission/validator.go -> numberRegex` |
| Historical numeric analysis | Text ≤100 bytes, `^[+-]?(?:\d+(?:\.\d*)?\|\.\d+)(?:[eE][+-]?\d{1,3})?$`, exact rational interpretation. Preserve precision through sorting and arithmetic. | `internal/responsequery/values.go -> numeric` · `internal/responsequery/values.go -> numberPattern` |
| Quantitative display | Default 4 fractional digits. USD, IDR and rating default 2. Explicit analysis precision wins. Fixed decimal strings including trailing zeroes. No currency conversion in aggregates. | `internal/responsequery/engine.go -> summarize` |
| Shared report rating | Binary64 sum of admitted numbers divided by their count. IF count > 0 -> round half away from zero at one fractional digit. Distinct from response-query aggregate precision. | `internal/report/projection.go -> ProjectSharedReport` |
| Instants | Session times UTC. Report export submission timestamps RFC3339. Response export data-as-of and submitted instants RFC3339 with optional fractional seconds up to nanoseconds. Dates without time use YYYY-MM-DD. | `internal/identity/service.go -> Authenticate` · `internal/report/service.go -> CreateExportJob` · `internal/platform/http/response_query_export.go -> responseExportTable` · `internal/platform/http/response_query_export.go -> HandleResponseQueryExport` · `internal/submission/ticket_sla.go -> Timezone` |
| Display | Application business zone = trimmed selection OR Asia/Jakarta. en-GB, two-digit day, short month, numeric year, optional two-digit hour/minute + zone. Asia/Jakarta→WIB, Asia/Makassar→WITA, Asia/Jayapura→WIT, Asia/Singapore→SGT, UTC→UTC, else literal zone. Invalid/empty ISO conversion -> empty string. | `web/src/lib/helpers.ts -> formatDateTime` · `web/src/lib/helpers.ts -> timeZoneLabels` · `web/src/lib/helpers.ts -> toIsoDateTimeString` |
| Search and collation | Search trims and lowercases the query, tests lowercase display OR raw text, exact or substring per mode. Default display string comparison is lowercase lexical. Receipts and final ID tie-breaks use raw lexical order. Permission names case-insensitive, built-in role IDs exact. | `internal/responsequery/filter.go -> searchMatch` · `internal/responsequery/filter.go -> matches` · `internal/responsequery/values.go -> compareCells` · `internal/responsequery/engine.go -> Evaluate` · `internal/workspace/policy.go -> HasPermission` |
| Dataset import | Max 5 MiB, 10,000 rows and 100 columns. Strip initial UTF-8 BOM and leading blank lines. Count unquoted separators on the first logical record. Greatest count wins, positive ties prefer tab -> comma -> semicolon. All zero -> comma. Double embedded quotes. Preserve leading zeroes. | `internal/masterdata/parser.go -> DetectDelimiter` · `internal/masterdata/parser.go -> ParseDelimited` |
| CSV response export | UTF-8, comma, LF records, doubled embedded quotes, quote fields containing separators, quotes, record breaks or leading whitespace. Append headers `Report data as of`, `Reporting timezone`, `Report revision`. Protect headers and data cells before encoding. | `internal/platform/http/response_query_export.go -> HandleResponseQueryExport` · `internal/platform/http/response_query_export.go -> csvSafe` |
| IDs | Project and export-job IDs use random UUIDs. Receipt = `RC-` + creation year + `-` + 20 uppercase hex digits from 10 random bytes. Ticket token = `tt_` + unpadded base64url of 32 random bytes. Session and CSRF values are independent lowercase hex strings of 64 characters. | `internal/workspace/service.go -> CreateProject` · `internal/report/service.go -> CreateExportJob` · `internal/submission/service.go -> GenerateReceiptNumber` · `internal/submission/service.go -> GenerateTicketToken` · `internal/identity/service.go -> Authenticate` · `internal/identity/session.go -> GenerateRandomToken` |

- Browser identifiers default to prefix id + hyphen + first eight UUID characters, or base-36 epoch milliseconds plus up to five base-36 random digits if unavailable. Suggested slug = lowercase trim, non-ASCII-alphanumeric runs to hyphen, trim hyphens, first 64, remove trailing hyphens. Empty -> asset. Collision -> append -2, -3, ... after shortening base and trimming trailing hyphens to keep <=64. `web/src/lib/helpers.ts -> uid` · `web/src/lib/helpers.ts -> slugify` · `web/src/lib/helpers.ts -> availableSlug`

[LOCK] Aggregate pseudocode. `internal/responsequery/engine.go -> summarize` · `internal/report/projection.go -> ProjectSharedReport`

```text
IF N > 0:
  sorted = ascending(valid exact numbers)
  sum = add(sorted)
  mean = sum / N
  median = (sorted[floor((N-1)/2)] + sorted[floor(N/2)]) / 2
  allowed = explicit aggregations IF analysis exists
            ELSE [mean, median, min, max] IF rating
            ELSE [sum, mean, median, min, max] IF quantitative ELSE []
  FOR requested statistic IN allowed:
    p = explicit precision OR type default, retaining explicit 0
    rounded = sign(value) * floor(abs(value)*10^p + 1/2) / 10^p
    emit decimal string with exactly p fractional digits
```

[LOCK] Spreadsheet-safe text. `internal/submission/service.go -> SanitizeCSVCell`

```text
candidate = stripLeading(original, SPACE + TAB + CR + LF + BOM)
IF candidate starts with any of "=+-@" OR original starts with TAB, CR or LF:
  return apostrophe + original
return original
```

## 4. Auth, session and access control model

### Operator session [LOCK]

Notation across this document uses `key?:type` for optional keys, `T?` for nullable values, `T[]` for arrays and `uuid` for UUID strings. Other keys required. Unit MiB = 1,048,576 bytes. Unless specified, dashboard HTTP paths below use the `/api/v1` prefix. Route register `internal/platform/http/server.go -> NewServer`.

| DTO | Shape | Evidence |
|---|---|---|
| Profile | `{id:uuid,email:string,name:string,phone?:string,color:string,workspace_id:uuid,workspace_name:string,workspace_timezone:string,role_id:string,role_name:string,permissions:string[]?,assigned_project_ids:uuid[]?}` | `internal/identity/user.go -> UserProfile` |
| SessionView | `{user:Profile,csrf_token:string}`. Session identifier and password material are excluded. | `internal/platform/http/auth_handler.go -> LoginResponse` · `internal/identity/user.go -> UserProfile` |
| Login | `{email:string,password:string,workspace_id?:uuid?}`. Trim email, require both nonempty. Missing, null or zero UUID selects default membership. | `internal/platform/http/auth_handler.go -> LoginRequest` · `internal/identity/service.go -> Authenticate` |
| InitialSetup | `{workspace_name:string,workspace_slug:string,admin_email:string,admin_name?:string,admin_password:string}`. Nonempty required fields, password ≥8 UTF-8 bytes. | `internal/platform/http/auth_handler.go -> HandleBootstrap` |
| PasswordChange | `{old_password:string,new_password:string}`. Both nonempty, new ≥8 UTF-8 bytes. | `internal/platform/http/auth_handler.go -> HandleChangePassword` · `internal/identity/service.go -> ChangePassword` |

| Entry and admission | Success | Error status/code and condition | Evidence |
|---|---|---|---|
| GET /auth/bootstrap, public | 200 `{bootstrap_needed:bool}` | 500 INTERNAL_ERROR status unavailable | `internal/platform/http/auth_handler.go -> HandleBootstrapStatus` |
| POST /auth/bootstrap, public InitialSetup | 201 `{message:"Bootstrap completed successfully",user:Profile?,csrf_token:string}`. Private, no-store. Set session and X-CSRF-Token when nonempty. | 400 INVALID_REQUEST malformed JSON, 400 VALIDATION_ERROR missing/short, 409 ALREADY_INITIALIZED already set up, 500 BOOTSTRAP_FAILED otherwise | `internal/platform/http/auth_handler.go -> HandleBootstrap` |
| POST /auth/login, public Login | 200 SessionView + session cookie | 400 INVALID_REQUEST malformed JSON/UUID, 401 INVALID_CREDENTIALS for any authentication failure | `internal/platform/http/auth_handler.go -> HandleLogin` |
| GET /me, cookie | 200 SessionView | 401 UNAUTHORIZED absent cookie, 401 SESSION_EXPIRED failed validation + clear cookie | `internal/platform/http/auth_handler.go -> HandleMe` |
| POST /auth/logout, no body | Revoke supplied session if present, clear cookie, 200 `{status:"ok"}` | Global CSRF rule when authenticated | `internal/platform/http/auth_handler.go -> HandleLogout` |
| POST /auth/change-password, authenticated PasswordChange | 200 `{status:"ok",message:"Password updated successfully"}` | 400 INVALID_REQUEST malformed, 400 VALIDATION_ERROR empty, 400 INVALID_CREDENTIALS wrong old password, 422 PASSWORD_UPDATE_FAILED other update failure including short new value | `internal/platform/http/auth_handler.go -> HandleChangePassword` |
| POST /auth/revoke-sessions, authenticated, no body | 200 `{status:"ok",revoked_sessions:int}`. Keep current session. | 500 REVOKE_FAILED persistence failure | `internal/platform/http/auth_handler.go -> HandleRevokeSessions` · `internal/identity/service.go -> RevokeOtherSessions` |

- Active user AND correct password AND active membership -> save session -> verify original credential still current. IF changed OR unreadable after save -> attempt revocation, deny login. [INTENTIONAL_RULE] Prevent stale credentials surviving a concurrent import. `internal/identity/service.go -> Authenticate`
- Cookie `tautan_session`, path `/`, HttpOnly, SameSite=Lax, Secure in production. Absolute expiry = creation UTC + 7 days. Clear via empty value and expired cookie. `internal/identity/session.go -> SetSessionCookie` · `internal/identity/session.go -> SessionDuration` · `internal/identity/session.go -> ClearSessionCookie` · `cmd/api/main.go -> main`
- Valid ONLY IF NOT revoked AND now < expires_at AND (last_seen unset OR elapsed ≤12h) AND current user and membership active. Refresh last_seen ONLY IF elapsed >1 minute. Absolute expiry stays fixed. Resolve current permissions and parse only valid assigned project UUIDs. `internal/identity/user.go -> IsValid` · `internal/identity/service.go -> ValidateSession` · `internal/platform/http/auth_middleware.go -> AuthMiddleware`
- POST, PUT, PATCH, DELETE with an authenticated session and nonempty CSRF value require exact `X-CSRF-Token`. Exempt path prefixes `/api/v1/auth/login`, `/api/v1/auth/bootstrap`, `/api/v1/auth/google/start`, `/api/v1/auth/google/visitor/logout`, `/api/v1/public/`. Failure -> 403 CSRF_ERROR. Public and visitor-specific gates remain independent. `internal/platform/http/auth_middleware.go -> CSRFMiddleware` · `internal/platform/http/google_auth_handler.go -> Authorize`

### Role and tenancy matrix [LOCK]

Built-in IDs and permission strings `internal/workspace/workspace.go -> RoleSuperAdmin` · `internal/workspace/workspace.go -> PermCreate`. Default sets `internal/workspace/admin.go -> BuiltinRoles`. Effective gates `internal/workspace/policy.go -> HasPermission` · `internal/workspace/policy.go -> CanAccessProject`.

| Role ID | Permission set | Projects within active workspace |
|---|---|---|
| super_admin | All, including unlisted gates evaluated by the authenticated permission check | All |
| admin | create, edit, publish, deleteOwn, deleteOthers, responses, export, approve, master, users, settings, features, sensitive, checkin | All |
| content_editor | create, edit, publish, deleteOwn, responses, approve | Assigned only |
| data_analyst | responses, export, sensitive | Assigned only |
| field_staff | checkin | Assigned only |
| Custom | Current membership's effective permission set | Assigned only |

- [INTENTIONAL_RULE] NEVER demote/remove the last super_admin. Assigning roles requires users. Only super_admin may grant super_admin. Only super_admin OR admin may grant admin. For every other actor, reject unknown roles, features and any permission absent on the actor. Existing target role checks reuse this admission. `internal/workspace/policy.go -> ValidateAdminDemotion` · `internal/workspace/service.go -> CanAssignRole` · `internal/workspace/service.go -> CanManageUserRole`
- Changing features requires features. randomSvg, planner and googleSignIn additionally require super_admin. Enable googleSignIn ONLY IF global OR workspace OAuth settings are configured. Creating/updating roles with features requires super_admin. `internal/workspace/service.go -> SetFeature` · `internal/workspace/service.go -> CreateRole` · `internal/workspace/service.go -> UpdateRole`
- Workspace DTO `{id:uuid,name:string,slug:string,created_at:instant,updated_at:instant}`. Role `{id:string,workspace_id?:uuid,name:string,description:string,is_builtin:bool,permissions:string[]?}`. Project `{id:uuid,workspace_id:uuid,name:string,description:string,color:string,is_archived:bool,created_at:instant,updated_at:instant}`. `internal/workspace/workspace.go -> Workspace` · `internal/workspace/workspace.go -> Role` · `internal/workspace/workspace.go -> Project`
- WorkspaceUser `{id:uuid,email:string,name:string,phone?:string,color:string,role_id:string,role_name:string,is_active:bool,joined_at:instant,project_ids?:uuid[]}`. PublicInvitation `{existing_account:bool,valid:bool,email:string,workspace_name:string,role_name:string,expires_at:instant}`. `internal/workspace/workspace.go -> WorkspaceUser` · `internal/workspace/workspace.go -> PublicInvitationDTO`

### Google sign-in and visitor isolation [LOCK]

Paths relative to `/api/v1/auth/google`. All corresponding routes `internal/platform/http/server.go -> NewServer`.

| Entry | Request and result | Errors | Evidence |
|---|---|---|---|
| GET /status | Public -> 200 `{configured:bool,enabled:bool,allowed_domain:string}` | Unavailable feature -> enabled false | `internal/platform/http/google_auth_handler.go -> HandleStatus` |
| GET /identity | Operator -> 200 `{configured:bool,workspace_enabled:bool,allowed_domain:string,linked:bool,email?:string,hosted_domain?:string,linked_at?:instant}`. Last 3 IF linked. | 401 UNAUTHORIZED | `internal/platform/http/google_auth_handler.go -> HandleIdentity` |
| DELETE /identity | Operator + CSRF -> 200 `{linked:false}` | 401 UNAUTHORIZED, 403 CSRF_ERROR, 503 UI_SIGN_IN_UNAVAILABLE missing service, 500 UNLINK_FAILED | `internal/platform/http/google_auth_handler.go -> HandleUnlink` |
| POST /start | JSON ≤16,384 bytes `{purpose:string,asset_slug?:string,return_to?:string,password?:string}` -> 200 `{auth_url:string}` + flow cookie. Origin absent OR public origin OR same host. | 403 INVALID_ORIGIN or CSRF_ERROR, 400 INVALID_REQUEST decode, INVALID_RETURN_TO invalid path or public target, GOOGLE_START_FAILED other start error, 401 UNAUTHORIZED or INVALID_CREDENTIALS linking, 503 UI_SIGN_IN_UNAVAILABLE missing settings or disabled | `internal/platform/http/google_auth_handler.go -> HandleStart` · `internal/platform/http/google_auth_handler.go -> validateStartOrigin` · `internal/googleauth/service.go -> StartFlow` |
| GET /callback | Query `{state:string,code?:string,error?:string}`. Consume state once, clear flow cookie, 302 to validated destination with result or error. Default success `/#/dashboard`. | Invalid/expired state -> `/#/?google_auth_error=invalid_state`. No provider -> google_unavailable. Binding/config mismatch -> invalid_state. Provider refusal -> access_denied. Other exchange failure -> provider_error. | `internal/platform/http/google_auth_handler.go -> HandleCallback` · `internal/googleauth/service.go -> HandleCallback` |
| GET /visitor/session | Optional `workspace_id:uuid`, unparsable -> no workspace filter. 200 `{authenticated:false}` OR `{authenticated:true,email:string,workspace_id:uuid,csrf_token:string,profile_context:string,member_profile_active:bool}` + X-CSRF-Token. | Invalid session or disabled/changed sign-in -> clear cookie + false | `internal/platform/http/google_auth_handler.go -> HandleVisitorSession` · `internal/memberprofile/profile.go -> SessionContext` |
| POST /visitor/logout | Valid visitor requires own CSRF value. Revoke if present, clear visitor cookie -> 200 `{status:"ok"}` | 403 CSRF_ERROR on missing/wrong value for valid visitor | `internal/platform/http/google_auth_handler.go -> HandleVisitorLogout` |

- `tautan_google_flow` path `/api/v1/auth/google/callback`, 10 minutes. `tautan_ui_visitor` path `/`, 12h absolute, idle >4h fails, last_seen refresh after >1 minute. Both HttpOnly, Lax, Secure in production. `internal/googleauth/service.go -> SetFlowCookie` · `internal/googleauth/service.go -> SetVisitorCookie` · `internal/googleauth/service.go -> ValidateVisitorCookie` · `internal/googleauth/store.go -> OAuthStateTTL` · `internal/googleauth/store.go -> VisitorSessionDuration` · `internal/googleauth/store.go -> IsValid` · `cmd/api/main.go -> main`
- `dashboard_login` -> existing issuer + subject link AND Google-enabled active membership AND valid domain -> issue operator session with method google. Unlinked -> account_not_linked. Domain failure -> domain_rejected. Re-read feature after issuance. Disabled, failed lookup OR timestamp newer than start -> revoke and redirect with google_unavailable. `internal/googleauth/service.go -> completeDashboardLogin` · `internal/googleauth/store.go -> PurposeDashboardLogin`
- `link_account` -> require active operator, correct current password and operator CSRF. Callback requires same user, unchanged enabled feature and case-insensitive trimmed email match -> link and append google_auth_linked=1. Failures -> invalid_state, google_unavailable, identity_mismatch or already_linked. `internal/googleauth/service.go -> completeLinkAccount` · `internal/platform/http/google_auth_handler.go -> HandleStart` · `internal/googleauth/store.go -> PurposeLinkAccount`
- `public_page` or `public_microsite` -> nonblank asset slug, resolvable target requiring sign-in, enabled workspace. [INTENTIONAL_RULE] Page hash return to `/track/{sameSlug}` or `/reply/{sameSlug}` also accepted when ordinary target does not require login. Recheck target workspace, requirement and toggle on callback. Revoke newly created visitor if toggle changed OR visitor email refresh failed. `internal/googleauth/store.go -> PurposePublicPage` · `internal/googleauth/store.go -> PurposePublicMicrosite` · `internal/googleauth/service.go -> StartFlow` · `internal/googleauth/service.go -> isPublicRequestReturn` · `internal/googleauth/service.go -> completePublicVisitor`
- Protected public action requires current workspace, session creation ≥ feature timestamp AND effective domain (asset override first). Unconfigured/disabled -> 503 UI_SIGN_IN_UNAVAILABLE. Absent, stale, wrong workspace or disallowed visitor -> 401 UI_SIGN_IN_REQUIRED. Mutation requires visitor CSRF, failure -> 403 CSRF_ERROR. `internal/platform/http/google_auth_handler.go -> Authorize`
- Trim return_to. Empty -> `/#/dashboard`. Reject CR, LF, NUL, backslash, absolute, host-bearing, non-rooted and double-slash URLs. Hash routes require an outer `/`, `/98/s` or `/98/s/` plus a single-rooted fragment. For clean paths, remove initial `/98/s`. Accept `/`, `/dashboard`, `/settings`, `/settings/security` or, without `..`, slash-trimmed `p/{id}`, `m/{id}`, `track/{id}`, `reply/{id}`, `verify/{id}`, `verify/{id}/{detail}` with nonempty ID. `internal/googleauth/service.go -> ValidateReturnTo` · `internal/googleauth/service.go -> isAllowedAppRoutePath`

Domain evaluation after provider verification. `internal/googleauth/oidc.go -> ValidateUIIdentityClaims` · `internal/googleauth/oidc.go -> ValidateEmailAndHostedDomain`

```text
REJECT IF issuer or subject empty OR email_verified != true
lowercase and trim email, split at @, require exactly two nonblank parts
hd = lowercase(trim(hosted_domain))
FOR candidate IN comma_list(configured domain OR "ui.ac.id") in order:
  normalize by trimming, removing one leading @, trimming again and lowercasing
  IF candidate == "*": ACCEPT
  IF candidate != email domain: CONTINUE
  IF candidate == "gmail.com": ACCEPT
  IF hd empty: REJECT
  RETURN hd == candidate OR hd in normalized allowed hosted domains
REJECT
```

### Published page access [LOCK]

1. `/api/v1/public/pages/{slug}` -> load published page, else 404 PAGE_NOT_FOUND. Return private, no-store. For nonempty start/end require valid instants AND start <= now < end, else 403 SCHEDULE_CLOSED. [INTENTIONAL_RULE] receipts, tickets and track bypass the schedule. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
2. IF requireUiSignIn OR grant required -> visitor authorization. Except track, check member profile, then grant if required. Missing profile -> 409 MEMBER_PROFILE_REQUIRED (standard error plus `workspace_id:uuid,profile_context:string`), suspended -> 403 MEMBER_SUSPENDED, stale -> 409 MEMBER_PROFILE_CHANGED, unavailable -> 503 MEMBER_PROFILE_UNAVAILABLE. Department options = first field ID department filtered to case-insensitive granted labels. One option -> default its label. More -> clear default. None -> 403 MEMBER_GRANT_REQUIRED. Missing profile service, visitor, project OR failed grant lookup -> 503 GRANT_CHECK_UNAVAILABLE. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle` · `internal/platform/http/member_profile_handler.go -> allowMemberProfile` · `internal/platform/http/member_profile_handler.go -> respondMemberProfileError` · `internal/platform/http/member_profile_handler.go -> allowPageGrant`
3. Protected page -> valid password grant required UNLESS track (independent tracking proof). Locked base GET returns 200 with locked=true, public identity, type, title, slug, version, color, protected and sign-in flags, fields=null and zero values elsewhere. Other locked operations except unlock -> 403 PAGE_LOCKED. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle`
4. POST `/unlock` suffix with `{password:string}` -> 200 `{page:PublicPage}`, record view when enabled. Missing limiter or signing key -> 503 UNLOCK_UNAVAILABLE. Decode failure -> 400 INVALID_BODY. Invalid protected-page password -> 403 INVALID_PASSWORD. Set `tautan_page_{assetUUIDWithoutHyphens}` on page API path, 3,600s, HttpOnly, Strict, Secure in production. Require future Unix expiry AND valid signature binding asset, version, current password hash and expiry. Unlock 5/IP/minute, lookup 20/page/IP/minute. Either over limit OR limiter error -> 429 RATE_LIMITED. No lookup limiter -> 503 LOOKUP_UNAVAILABLE. `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle` · `internal/platform/http/page_access.go -> pageGrantSignature`

| Public response | Wire shape | Evidence |
|---|---|---|
| PublicPage | `{locked?:bool,turnstileSiteKey?:string,turnstileConfigured:bool,assetId:uuid,type:string,title:string,description:string,slug:string,version:int,color:string,banner:string,bannerType:string,fields:Field[]?,settings:PublicSettings}`. NEVER expose internal settings, project or workspace identifiers here. | `internal/asset/model.go -> PublicPageDTO` |
| PublicSettings | `{collectResponses:bool,autoSave:bool,startAt?:string,endAt?:string,lockAutofill:bool,sectionRoutes?:map<string,string>,allowManual:bool,uniqueKey:bool,uniqueFieldId?:string,receipt:bool,requestTracking?:bool,showTrackingStages?:bool,whatsapp:bool,waPhone?:string,waMessage?:string,shareResults:bool,ticket:bool,resultMode?:string,protected?:bool,requireUiSignIn?:bool,googleAllowedDomains?:string,enableQuickActions?:bool,autoResponderEnabled?:bool,respondentEmailFieldId?:string,respondentSubjectTemplate?:string,telegramEnabled?:bool,whatsappGatewayEnabled?:bool,assignmentMode?:string,enableSlaTracking?:bool,slaHours?:int,turnstileEnabled?:bool,patternEnabled?:bool,pattern?:{type:string,seed?:any,backgroundColor?:string,primaryColor?:string,secondaryColor?:string,opacity?:number,scale?:number,density?:string}}` | `internal/asset/model.go -> PublicPageDTO` · `internal/asset/model.go -> SvgPatternConfig` |
| Field | `{dependsOnFieldId?:string,searchable?:bool,allowOther?:bool,literalOther?:bool,id:string,type:string,label:string,description?:string,placeholder?:string,required:bool,options?:{parentValue?:string,id:string,label:string,route?:string}[],optionListId?:string,format?:string,masterId?:string,masterVersion?:int,keyColumn?:string,lookupField?:string,lookupColumn?:string,sensitive?:bool,branching?:bool,defaultValue?:string,condition?:{fieldId:string,operator:string,value?:string},analysis?:{precision?:int,measurement:string,unit?:string,aggregations?:string[],narrativeAllowed?:bool},attachments?:Attachment[],referenceAttachments?:Attachment[]}`. Attachment = `{libraryAssetId:string,label?:string,displayMode?:string}`. | `internal/asset/model.go -> Field` · `internal/asset/model.go -> Choice` · `internal/asset/model.go -> FieldCondition` · `internal/asset/model.go -> FieldAnalysis` · `internal/asset/model.go -> AssetAttachment` |

## 5. Global interface contracts

### HTTP and CLI

- [LOCK] JSON success emits endpoint payload directly, nil -> empty body. Standard error `{code:string,message:string,request_id:string,field_errors?:map<string,string>}`. Server-side failures default to 500 INTERNAL_ERROR. Unexpected panic -> 500 INTERNAL_SERVER_ERROR with generic message. Unregistered API fallback -> 404 NOT_FOUND. `internal/platform/http/response.go -> JSON` · `internal/platform/http/response.go -> StandardError` · `internal/platform/http/response.go -> RespondInternalError` · `internal/platform/http/middleware.go -> RecoveryMiddleware` · `internal/platform/http/server.go -> NewServer`
- [LOCK] X-Request-ID echoes a parseable UUID, else generate a random UUID. Mask the path segment following actions, act, signed, download, tickets, receipts, clarifications, reply or invitations in request logs. `internal/platform/http/middleware.go -> RequestIDMiddleware` · `internal/platform/http/middleware.go -> safeLogPath`
- [LOCK] Protected endpoint without operator -> 401 UNAUTHORIZED. Missing required permission -> 403 FORBIDDEN. No valid session -> anonymous for endpoints allowing it. `internal/platform/http/auth_middleware.go -> RequireAuth` · `internal/platform/http/auth_middleware.go -> RequirePermission` · `internal/platform/http/auth_middleware.go -> AuthMiddleware`
- [LOCK] IF client revision supplied in X-Tautan-Client-Revision AND server version != development AND mismatch AND method outside GET/HEAD/OPTIONS -> 409 BUILD_MISMATCH. Incompatible embedded frontend -> 503 BUILD_MISMATCH. `internal/platform/http/middleware.go -> BuildCompatibilityMiddleware` · `internal/platform/http/server.go -> NewServer`
- [LOCK] CORS absent Origin -> ordinary handling. Single wildcard -> wildcard without credential permission. Exact case-insensitive origin match -> echo Origin + credentials + Vary Origin. Unknown preflight -> 403, accepted OPTIONS -> 204. Methods GET, POST, PUT, PATCH, DELETE, OPTIONS. Headers Content-Type, Authorization, X-Request-ID, Accept, X-CSRF-Token, X-Tautan-Client-Revision, X-Tautan-Expected-Revision, Idempotency-Key, X-Report-Grant, X-Tautan-Profile-Context. Cache 86,400s. `internal/platform/http/middleware.go -> CORSMiddleware`
- [UPGRADE] Baseline protections prevent sniffing, embedding, geolocation and microphone access. Camera limited to self. Production strict transport 31,536,000s including subdomains. `internal/platform/http/middleware.go -> SecurityHeadersMiddleware`

| Entry | Input -> output | Errors and bounds | Evidence |
|---|---|---|---|
| [LOCK] GET /api/v1/build or CLI --version | No input -> 200 no-store or exit 0. Build = `{version:string,revision:string,built_at?:string,dirty:bool,schema_version:int}` | Local version defaults development | `internal/platform/http/server.go -> NewServer` · `internal/platform/buildinfo/info.go -> Current` · `cmd/api/main.go -> main` |
| [LOCK] CLI --check-config | Environment -> exit 0 stdout `{valid:true}` | Invalid -> exit 2 stdout `{code:"CONFIG_INVALID"}`. Unknown top-level switch -> exit 2 | `cmd/api/main.go -> main` |
| [LOCK] CLI --migrate | Optional --adopt-checksums and --allow-blocking-legacy. Apply, backfill protected passwords and check-in PINs, seed demo only for explicit development/test. Exit 0 stdout `{applied:int,verified:true}` | Unknown flag 2, missing config 2 MIGRATION_CONFIG_REQUIRED, connection 1 MIGRATION_CONNECTION_FAILED, migration or backfill 1 MIGRATION_FAILED. Named errors on stderr `{code:string}` with `applied:int,message:string` also present for MIGRATION_FAILED. Budget 10m. | `cmd/api/migrate.go -> migrateCommand` · `cmd/api/migrate.go -> shouldSeedDemoOnMigrate` |
| [REDESIGN_CANDIDATE] GET /local-control/status | No body -> 200 `{instance_id:string,pid:int,ready:bool,build:Build}` no-store | Registered only with local control configured. [LOCK] Require loopback client, no Origin and matching token in Authorization after optional Bearer prefix removal. Fail -> plain 404. | `internal/platform/http/server.go -> NewServer` · `internal/platform/http/local_control.go -> localControl` |
| [REDESIGN_CANDIDATE] POST /local-control/stop | Same control guard -> 202 `{accepted:true}` before shutdown request | 404 if unauthorized, 503 CONTROL_UNAVAILABLE if no shutdown capability | `internal/platform/http/local_control.go -> localControl` |
| [LOCK] GET /metrics | No body. Production requires Bearer authorization, success -> monitoring text | 401 plain text with WWW-Authenticate Bearer challenge when production auth fails | `internal/platform/http/server.go -> handleMetrics` · `internal/platform/http/metrics.go -> HandlerWithCollectors` |
| [LOCK] GET /livez | No input -> 200 text `ok` + LF | Independent of database readiness | `internal/platform/http/server.go -> handleLivez` |
| [LOCK] GET /readyz or /healthz | No input -> 200 text `ready` + LF. Require available frontend, application ready unless unset, database ping AND scanner ping if registered, 2s shared probe budget | Maintenance blocked or unreadable -> 503 `{status:"maintenance_or_unavailable"}`, Retry-After 30. Other failure -> 503 `{status:"unavailable",checks:{application?:"not_ready",database:string,file_scanner?:string}}`. database = ok, unavailable or unconfigured. file_scanner = ok or unavailable. | `internal/platform/http/server.go -> handleReadyz` · `cmd/api/main.go -> main` |
| [LOCK] GET /api/v1/health | No input -> 200 `{status:"healthy",timestamp:UTC_RFC3339,version?:string,uptime?:string,checks?:map<string,string>,system?:{go_version:string,num_goroutines:int,alloc_mb:string}}`. Production omits optional properties. Uptime nearest second, allocation in MiB with two decimals and suffix MB. | Application explicitly unready OR missing/failing database within 2s -> 503 same shape with status degraded. | `internal/platform/http/server.go -> handleHealth` · `internal/platform/http/server.go -> HealthResponse` · `internal/platform/http/server.go -> SystemStats` |

### Browser transport [LOCK]

- Sample path beginning `/98/s` -> prepend `/98/s` to API requests. Include cookies by default. JSON accepts application/json, sends JSON type with a body UNLESS multipart or already typed. Binary accepts application/octet-stream and application/json. Timeout 15s, JSON `/api/v1/me` 2s, caller override allowed. Empty/unparseable successful JSON -> undefined. HTTP failure -> status + decoded error if available. `web/src/lib/go-api-client.ts -> resolveApiPath` · `web/src/lib/go-api-client.ts -> requestJSON` · `web/src/lib/go-api-client.ts -> requestBinary`
- Keep operator and visitor CSRF tokens separately in memory. Capture response X-CSRF-Token as visitor for public or Google visitor paths, operator otherwise. Public mutation with cookies -> prefer visitor then operator. IF neither available -> attempt one concurrent operator token read via /me, 2s. Profile-required conflict must still match current location before exposing recovery. `web/src/lib/csrf-session.ts -> browserSession` · `web/src/lib/csrf-session.ts -> publicSessionFetch` · `web/src/lib/csrf-session.ts -> ensureSessionToken` · `web/src/lib/go-api-client.ts -> requestJSON`

### Capacity, pagination and limits [LOCK]

- The response-analysis request supports `{review_category?:string,review_queue?:string,assigned_to?:string,drill?:Filter?,drill_date?:Range?,export_columns?:string[],comparison?:{date:Range,versions?:int[]}?,review_status?:string,versions?:int[],search?:{text:string,field:string,mode:string},date?:Range,filters?:Filter[],sort?:{field:string,direction:string}[],page?:int,limit?:int,time_field?:string,option_field?:string,option_search?:string,option_offset?:int}`. Range = `{field:string,from:string,to:string,timezone:string}`. Filter = `{field:string,operator:string,values:string[]}`. Server-only all-rows selection is not a client control. `internal/responsequery/model.go -> Query` · `internal/responsequery/model.go -> DateRange` · `internal/responsequery/model.go -> Filter` · `internal/responsequery/model.go -> Search` · `internal/responsequery/model.go -> Sort` · `internal/responsequery/model.go -> ComparisonQuery`
- Page 0..1,000,000 (0 -> 1), limit 0..100 (0 -> 20), filters ≤10, distinct sorts ≤3, option offset 0..100,000, search and option-search each ≤200 Unicode code points. Sort submitted/receipt/sortable field with asc or desc. Default submitted desc. Answered cells first regardless of direction, then other states in lexical order. Final ID ascending. Slice sorted matches at min(N,(page−1)×limit) through min(N,start+limit) exclusive. `internal/responsequery/filter.go -> prepare` · `internal/responsequery/engine.go -> Evaluate`
- IP key = direct peer UNLESS trusted proxy. For trusted peer scan X-Forwarded-For right to left, first valid untrusted IP wins. Else first valid forwarded IP, valid X-Real-IP or peer. `internal/platform/http/rate_limiter.go -> Extract`
- Distributed fixed windows. New bucket OR elapsed ≥ window -> count=1, start=now. Else count=min(count+1,cap+1). Allow ONLY IF count ≤ cap. Each row below uses 60 seconds. `internal/platform/http/rate_limiter.go -> Allow`

| Action | Key -> cap | Over cap / store failure | Evidence |
|---|---|---|---|
| Login | IP -> 30, IP + lower(trim(email)) -> 5, nonempty normalized email -> 20. Success resets last two buckets when supported, NEVER network bucket. | 429 RATE_LIMITED / 503 SERVICE_UNAVAILABLE | `internal/platform/http/auth_handler.go -> HandleLogin` · `internal/platform/http/auth_handler.go -> loginLimitWindow` |
| Bootstrap | IP -> 5 | 429 RATE_LIMITED / 503 SERVICE_UNAVAILABLE | `internal/platform/http/auth_handler.go -> HandleBootstrap` |
| Password change | User ID -> 5 | 429 RATE_LIMITED / 503 RATE_LIMITER_UNAVAILABLE | `internal/platform/http/auth_handler.go -> HandleChangePassword` |
| Google start | IP -> 20 | 429 RATE_LIMITED / 503 SERVICE_UNAVAILABLE | `internal/platform/http/google_auth_handler.go -> HandleStart` |
| Public form upload | IP -> 15 | 429 RATE_LIMITED / 503 RATE_LIMITER_UNAVAILABLE | `internal/platform/http/submission_handler_files.go -> preparePublicUpload` |
| Map resolution | IP -> 15 | 429 RATE_LIMIT_EXCEEDED for either | `internal/platform/http/server.go -> handleResolveMap` |

### Body and file policy [LOCK]

Transport budgets include multipart overhead. All default to 1 MiB and 20 seconds unless overridden. `internal/platform/http/middleware.go -> BodyLimitMiddleware` · `internal/platform/http/deadline.go -> WorkDeadline` · `internal/platform/http/server.go -> NewServer` · `internal/platform/config/config.go -> Load`

| POST path under /api/v1 | Body budget | Work deadline |
|---|---:|---:|
| /governance/staging/preview or /governance/staging/commit | 16 MiB | Default |
| /database-backups/imports | 129 MiB | 5 minutes for all database-backups methods |
| /assets/{id}/media | Configured media cap + 2 MiB | 2 minutes |
| /file-assets or /file-assets/{id}/replace | 52 MiB | 2 minutes |
| /public/clarifications/{target}/upload, /public/forms/{target}/upload, /public/pages/{singleSlug}/upload | 11 MiB | Default |

- Form multipart requires field_id matching a file field and part file. Missing/invalid -> 400 MISSING_FIELD_ID, INVALID_FIELD or MISSING_FILE. File ≤10 MiB, else 413 FILE_TOO_LARGE. Image-only -> JPG or PNG. Disallowed type -> 400 PROHIBITED_FILE_TYPE. `internal/platform/http/submission_handler_files.go -> HandlePublicUpload` · `internal/platform/http/submission_handler_files.go -> validUploadImage` · `internal/platform/http/submission_handler_files.go -> respondUploadError` · `internal/submission/storage.go -> MaxUploadBytes`
- Form extensions pdf, docx, doc, xlsx, xls, pptx, ppt, txt, zip, csv, jpg, jpeg, png, webp. Also require allowed detected MIME from first 512 bytes. Allowed application subtypes pdf, msword, vnd.ms-excel, zip, octet-stream and vnd.openxmlformats-officedocument.{wordprocessingml.document,spreadsheetml.sheet,presentationml.presentation}. Also text/plain, text/csv and image/{jpeg,png,webp}. `internal/submission/storage.go -> Save` · `internal/submission/storage.go -> allowedExtensions` · `internal/submission/storage.go -> allowedMIMEs`
- Library default extensions png, jpg, jpeg, webp, gif, pdf, docx, doc, xlsx, xls, pptx, ppt, txt, csv, md, mp4, webm, zip. Default category caps in MiB image 5, document 15, audio 20, video 50, archive 25 and other 10. Default workspace 10 GiB, user 500 MiB and 1,000 files. Nonpositive quotas/category caps -> defaults. `internal/fileasset/settings.go -> DefaultSettings` · `internal/fileasset/settings.go -> DefaultAllowedExtensions` · `internal/fileasset/settings.go -> DefaultMaxSizeByCategory` · `internal/fileasset/settings.go -> NormalizeSettings`
- Library NEVER allows exe, msi, dll, bat, cmd, sh, ps1, php, js, mjs, html, htm, xhtml, jar or apk regardless of configured allow-list. Validate content signatures by category. Scan rejected -> 422 UPLOAD_SCAN_REJECTED. Scanner unavailable -> 503 UPLOAD_SCAN_UNAVAILABLE. `internal/fileasset/settings.go -> denylist` · `internal/fileasset/settings.go -> ValidateHead` · `internal/platform/http/response.go -> respondUploadScanError`

## 6. External integrations and wire compatibility [LOCK]

### Google identity

- OpenID Connect discovery against configured issuer, default `https://accounts.google.com`. Authorization fallback `https://accounts.google.com/o/oauth2/v2/auth`. Send client_id, redirect_uri, response_type=code, scope `openid email`, state, nonce, code_challenge = unpadded base64url(SHA-256(verifier)), code_challenge_method=S256, prompt=select_account, optional hd. Default client timeout 10s, initialization during start 5s. `internal/googleauth/oidc.go -> ensureInitialized` · `internal/googleauth/oidc.go -> AuthCodeURL` · `internal/googleauth/oidc.go -> PKCEChallenge` · `internal/googleauth/oidc.go -> NewOIDCClient`
- Token exchange uses authorization code, client authentication, redirect and code_verifier, default token endpoint `https://oauth2.googleapis.com/token`. Require id_token, verified issuer/signature/audience and nonempty expected nonce matching the token. Claims `{iss:string,sub:string,nonce:string,email:string,email_verified:bool,hd?:string}` subject to the domain rules in section 4. A consumed state cannot be replayed on provider failure. `internal/googleauth/oidc.go -> ExchangeAndVerify` · `internal/googleauth/oidc.go -> AuthCodeURL` · `internal/googleauth/service.go -> HandleCallback`

### Google Sheets

- GET `https://accounts.google.com/o/oauth2/v2/auth` with client_id, redirect_uri, response_type=code, scope `https://www.googleapis.com/auth/spreadsheets.readonly email`, state, code_challenge, code_challenge_method=S256, access_type=offline, prompt=consent. Consume unexpired state once within 10 minutes. Require same workspace and, when recorded, same session. Missing code or mismatch -> invalid state. `internal/sheets/oauth.go -> StartOAuth` · `internal/sheets/oauth.go -> CompleteOAuth` · `internal/sheets/oauth.go -> googleSheetsScope` · `internal/sheets/oauth.go -> oauthStateTTL`
- POST `https://oauth2.googleapis.com/token` form-urlencoded. Common client_id and client_secret. Authorization grant adds grant_type=authorization_code, code, code_verifier, redirect_uri. Refresh adds grant_type=refresh_token, refresh_token. Decode up to 1 MiB `{access_token:string,refresh_token?:string,expires_in:int,scope?:string,error?:string,error_description?:string}`. Reject HTTP ≥400, error or blank access token. invalid_grant -> revoked. Account label via GET `https://openidconnect.googleapis.com/v1/userinfo` with Bearer authorization, read email. `internal/sheets/oauth.go -> exchangeToken` · `internal/sheets/oauth.go -> CompleteOAuth` · `internal/sheets/oauth.go -> GetAccessToken` · `internal/sheets/oauth.go -> fetchUserEmail` · `internal/sheets/oauth.go -> googleTokenURL` · `internal/sheets/oauth.go -> googleUserInfoURL`
- Connection expiry = now + max(expires_in,60)s. Reuse nonempty access token ONLY IF now + 1m < expiry. Otherwise refresh, retaining old refresh token/scope when omitted. Reject stale replacement if connection changed during refresh. `internal/sheets/oauth.go -> CompleteOAuth` · `internal/sheets/oauth.go -> GetAccessToken`
- GET `https://sheets.googleapis.com/v4/spreadsheets/{escapedId}/values/{escapedRange}?valueRenderOption=FORMATTED_VALUE`, Bearer authorization and Accept application/json. Empty range -> `A1:ZZ25000`. Default timeout 15s, 32 MiB response cap. 200 `{range:string,majorDimension:string,values:any[][]}` -> values. 401 -> revoked. HTTP 429/503 -> quota failure after retries, other errors return provider status/message. `internal/sheets/client.go -> FetchSheetValues` · `internal/sheets/client.go -> sheetsValuesResponse` · `internal/sheets/config.go -> DefaultConfig`
- GET retry pseudocode. `internal/sheets/client.go -> NewHTTPClient` · `internal/sheets/client.go -> FetchSheetValues`

```text
delay = 50 ms
FOR attempt = 1..4:
  STOP on cancellation
  request values
  IF transport/read failure OR HTTP 429 OR HTTP 503:
    IF last attempt: fail
    IF 429/503 AND Retry-After positive integer seconds: delay = min(value,5s)
    wait delay with cancellation
    delay = min(2 * delay, 5s)
  ELSE: return success or permanent failure
```

### Other providers

| Provider | Request and validation | Outcome | Evidence |
|---|---|---|---|
| Turnstile | POST `https://challenges.cloudflare.com/turnstile/v0/siteverify`, application/x-www-form-urlencoded `{secret:string,response:string,remoteip?:string}`. Trim challenge, reject empty or unconfigured. Every nonblank challenge including test values must reach configured provider. | Default 5s. HTTP 200, read up to 64 KiB JSON `{success:bool,error-codes?:string[],challenge_ts?:string,hostname?:string,action?:string,cdata?:string}`. Require success=true. | `internal/platform/turnstile/verifier.go -> Verify` · `internal/platform/turnstile/verifier.go -> NewCloudflareVerifier` · `internal/platform/turnstile/verifier.go -> defaultCloudflareVerifyURL` |
| Maps | GET /api/v1/public/resolve-map?url={encoded}. Fetch trimmed URL using GET. Require HTTPS, no userinfo, no explicit port except 443, hostname google.com or goo.gl or subdomain. Same checks on redirects, at most 5 followed, 5s budget. | 200 `{success:true,originalUrl:string,resolvedUrl:string,placeName:string,lat:string,lng:string,embedUrl:string}` parsed from final URL. 400 INVALID_URL or UNSUPPORTED_DOMAIN, 500 REQUEST_FAILED, 502 UPSTREAM_ERROR. | `internal/platform/http/server.go -> NewServer` · `internal/platform/http/server.go -> handleResolveMap` · `internal/platform/http/server.go -> isGoogleMapsHost` |
| Telegram | POST `https://api.telegram.org/bot{botToken}/sendMessage` JSON `{chat_id:string,message_thread_id?:int,text:string,parse_mode:"HTML",disable_web_page_preview:true}`. Require trimmed token and chat ID. Include thread ONLY IF parsed positive integer. | HTTP 2xx accepted, otherwise delivery error. 10s default. | `internal/notification/telegram.go -> SendTelegramMessage` · `internal/notification/telegram.go -> TelegramMessagePayload` · `internal/notification/safe_client.go -> NewSafeHTTPClient` |
| WhatsApp | POST configured HTTPS gateway, JSON `{target:string,phone:string,message:string,text:string}`. Nonempty trimmed gateway and target. phone=target, text=message. IF API key configured send identical raw value in Authorization and X-API-Key. | HTTP 2xx accepted, otherwise delivery error. 10s default. | `internal/notification/whatsapp.go -> SendWhatsAppWebhook` · `internal/notification/whatsapp.go -> WhatsAppWebhookPayload` · `internal/notification/safe_client.go -> NewSafeHTTPClient` |
| SMTP | Dial 10s, deadline ≤30s. STARTTLS if configured. AUTH PLAIN with configured username AND password. From with sender name, To joined by comma-space, UTF-8 Q-encoded subject and sender name, MIME-Version 1.0. Multipart alternative, text/plain then text/html, UTF-8 quoted-printable each. | Missing host in raw delivery -> SMTP_NOT_CONFIGURED. Header newline -> SMTP_INVALID_HEADERS. Bad address -> SMTP_INVALID_ADDRESS. Reply ≥500 -> permanent SMTP_REJECTED. No confirmation after DATA -> DELIVERY_UNKNOWN. Accepted DATA remains successful even if QUIT fails. | `internal/notification/mailer.go -> SendRawEmail` · `internal/notification/mailer.go -> sendEmail` |
| ClamAV | TCP zPING + NUL -> PONG + NUL. zINSTREAM + NUL, frames of four-byte unsigned big-endian length + ≤32 KiB payload, zero-length terminator. | 20s scan. `stream: OK` accepts. `stream: … FOUND` rejects. Missing address, malformed reply or connection error -> unavailable. | `internal/filescan/upload.go -> Ping` · `internal/filescan/upload.go -> Clamd` |
| Object storage | S3-compatible endpoint, configured access pair, bucket and TLS toggle. Check bucket existence, create when absent. | Missing settings or failed initialization prevent startup. Shared bucket serves uploads, media, library and export artifacts under separate names. | `internal/submission/object_storage.go -> NewObjectStorage` · `cmd/api/main.go -> main` |

- [LOCK] Outbound messaging validates scheme and host, rechecks redirect targets and resolved IP at connection. Reject fifth redirect. WhatsApp requires HTTPS, Telegram default base uses HTTPS. Reject localhost and .localhost/.local/.internal hostnames, private and loopback IP, IPv4-mapped equivalents, link-local, multicast, 100.64.0.0/10, 0.0.0.0/8, 240.0.0.0/4 and unspecified IPv6. `internal/notification/safe_client.go -> ValidateTargetURL` · `internal/notification/safe_client.go -> NewSafeHTTPClient` · `internal/notification/safe_client.go -> IsRestrictedIP` · `internal/notification/safe_client.go -> init` · `internal/notification/whatsapp.go -> SendWhatsAppWebhook` · `internal/notification/telegram.go -> SendTelegramMessage`

## 7. Background jobs, schedulers and async events

### Delivery outcomes [LOCK]

- Durable item ID de-duplicates enqueue. Default max attempts 5. Process immediately and every 5s, up to 10 per cycle, oldest creation then ID. Claim one with 10s budget, 2-minute lease. Revalidate authorization and maintenance before sending. Per-send 30s and completion 5s. `internal/notification/sql_queue_store.go -> Enqueue` · `internal/notification/sql_queue_store.go -> ClaimBatch` · `internal/notification/worker.go -> DefaultWorkerConfig` · `internal/notification/worker.go -> run` · `internal/notification/worker.go -> ProcessBatch`
- lookup_otp checks recipient equality and six ASCII digits for a nonempty target. discussion_issue requires automatic mode and matching workspace, asset and recipient submission ID. channel_telegram, channel_whatsapp, respondent_whatsapp and applicant_information require valid protected payload and channel authorization. Protected respondent_receipt/review_decision bodies must open successfully. Invalid protected channel/receipt -> permanent CHANNEL_PAYLOAD_INVALID or PRIVATE_RECEIPT_INVALID. `internal/notification/worker.go -> ProcessBatch` · `internal/notification/submission_effects.go -> deliverChannelPayload`
- [INTENTIONAL_RULE] Unknown external acceptance is isolated from automatic re-send. Automatic discussion issuance can be retried. `internal/notification/sql_queue_store.go -> ClaimBatch` · `internal/notification/sql_queue_store.go -> FinishDelivery` · `internal/notification/worker.go -> ProcessBatch` · `internal/notification/delivery.go -> deliveryClassification`

```text
IF processing lease elapsed:
  discussion_issue -> pending / RETRY_AFTER_RESTART
  otherwise -> delivery_unknown / DELIVERY_UNKNOWN
IF pending AND expires_at <= now: failed / DELIVERY_EXPIRED
IF pending AND next_attempt_at <= now AND NOT in effective maintenance:
  -> processing, unique ownership proof, deadline = now + 2m
  try authorized delivery
  complete ONLY IF still processing AND proof matches AND deadline > now
  IF confirmed: sent, sent_at=now, attempts unchanged
  ELSE:
    delay = min(30s * 2^min(previous_attempts,10), 900s)
    attempts += 1
    IF unknown AND purpose != discussion_issue: delivery_unknown
    ELSE IF permanent OR attempts >= max_attempts: failed
    ELSE: pending, next_attempt_at=now+delay
```

### Periodic work

[LOCK] Preserve expiry, privacy, retry and ownership outcomes. [UPGRADE] Polling and execution mechanisms can change. The table records observed scheduling baselines.

| Work | Trigger -> effect and failure | Evidence |
|---|---|---|
| Suite installation | Immediate then every 1s, up to 10 claims. Due queued/retry_wait/cancel_requested or expired running, outside effective maintenance, creation then ID. 45s lease, increment attempts. Permission/resource/manifest/readiness failures -> needs_attention with PERMISSION_CHANGED, RESOURCE_CHANGED, MANIFEST_INVALID or PUBLISH_BLOCKED. Other failures INSTALLATION_FAILED -> retry_wait for 5s × min(attempts,12), needs_attention after ≥5. NEVER overwrite newer ownership or completion. | `internal/operations/worker.go -> Run` · `internal/operations/worker.go -> claim` · `internal/operations/worker.go -> markFailure` |
| Maintenance | Every second, 5s budget. Due scheduled -> draining, increment revision. Process up to 100 draining scopes by update time. | `internal/maintenance/service.go -> Run` |
| Health | Immediately then configured interval, default 30s, 20s collection budget. Track safe aggregates, delivery, suite, export and cleanup health. | `internal/health/service.go -> Run` · `internal/health/service.go -> Collect` · `cmd/api/main.go -> main` |
| Export recovery | Immediately then every 10s, 10s budget. Recover pending work. Superseded attempt cannot replace the next attempt's artifact. Check current authorization again at download. | `cmd/api/main.go -> main` · `internal/report/service.go -> RecoverPendingExports` · `internal/report/service.go -> processExportJob` · `internal/report/service.go -> DownloadExport` |
| Export cleanup | Every minute. Skip during effective maintenance. Old temporary archives and unreferenced artifacts older than 24h may be removed. Retain if any job references active/unexpired or queued/processing artifact, including legacy local path. | `cmd/api/main.go -> main` · `internal/report/artifact_cleanup.go -> CleanupArtifacts` · `internal/report/artifact_cleanup.go -> cleanupTemporaryArchives` |
| Working copies | Immediate then hourly, 15s budget. Expiry ≤ now -> discard payload, retain revision to reject stale writes. | `internal/asset/working_copy.go -> RunCleanup` · `internal/asset/working_copy.go -> Cleanup` |
| Backup imports | Immediate then every minute, 10s budget. Delete imports with expiry strictly before now. | `internal/dbbackup/service.go -> RunCleanup` |
| Orphan files | Every configured interval (default 1h), 2m budget. Default retention 24h. Process unattached files, report cleanup outcome. | `internal/submission/service.go -> StartOrphanCleaner` · `internal/submission/service.go -> CleanupOrphanUploads` · `internal/submission/service.go -> run` · `cmd/api/main.go -> main` |
| General retention | Every minute with shared 20s budget. Sweep trash and artifacts. Remove rate buckets updated >1 day ago, expired sessions or sessions revoked >7 days ago, expired OAuth states. Warn on failure and continue. First tick then every 60 ticks -> purge traffic older than 180×24h within 45s. | `cmd/api/main.go -> main` |
| Microsite media | Same minute sweep, ≤100 records deleted >5 minutes ago. Exclude effective workspace/global maintenance. Retain avatar, background, block, poster and slide media referenced by draft OR active snapshot. Remove eligible metadata and queue storage cleanup together. | `cmd/api/main.go -> main` |
| Supervision | Backup, working-copy, maintenance, suite and health workers restart 1s after a panic unless canceled. Normal return ends supervision. | `internal/platform/workutil/worker.go -> Supervise` · `cmd/api/main.go -> main` |

## 8. Configuration and operating defaults

[LOCK] Runtime defaults precede deployment overrides. Blank scalar -> default. Decimal integer, duration with units and boolean parse errors -> default for typed helpers. Boolean true tokens 1, t, T, TRUE, true, True. False tokens 0, f, F, FALSE, false, False. Lists split at comma, trim entries and omit blanks. Protected values below show presence only. `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> getEnv` · `internal/platform/config/config.go -> getEnvBool` · `internal/platform/config/config.go -> getEnvDuration` · `internal/platform/config/config.go -> getEnvInt` · `internal/platform/config/config.go -> getEnvInt64` · `internal/platform/config/config.go -> splitList`

[LOCK] For each of `DATABASE_URL, OBJECT_STORAGE_ACCESS_KEY, OBJECT_STORAGE_SECRET_KEY, METRICS_AUTH_TOKEN, ACTION_TOKEN_SECRET, FILE_TOKEN_SECRET, TAUTAN_DISCUSSION_TOKEN_KEY, TAUTAN_DISCUSSION_TOKEN_PREVIOUS_KEYS, GOOGLE_AUTH_CLIENT_SECRET, SMTP_PASSWORD, TURNSTILE_SECRET_KEY`, appending `_FILE` selects a protected file. IF set, file wins even when direct value exists. Blank path, read error OR blank trimmed content -> invalid configuration. Else use trimmed direct input if present. In production reject example/default markers on database, object pair, metrics, action, file, discussion, traffic salt and configured Google sign-in key. `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> loadSecret` · `internal/platform/config/config.go -> Validate` · `internal/platform/config/config.go -> rejectPlaceholderSecret`

| Keys and defaults | Requirements | Evidence |
|---|---|---|
| `ENV=development`, `LOG_LEVEL=info` | Lowercase. ENV = development, test or production. Level = debug, info, warn or error. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` |
| `PORT=18080`, `BIND_HOST` unset, `DISABLE_PORT_FALLBACK=false` | Port 1..65535. Bind loopback 127.0.0.1 outside production, all interfaces in production, explicit host wins. Outside production UNLESS disabled, try preferred through preferred + 19 bounded by 65535, then ephemeral. | `internal/platform/config/config.go -> Load` · `internal/platform/http/server.go -> Start` · `internal/platform/http/listener.go -> listenWithPortFallback` |
| `WEB_DIST_DIR`, `TAUTAN_LOCAL_CONTROL_TOKEN`, `TAUTAN_INSTANCE_ID` unset | Optional frontend and local control. A control token requires loopback IP binding, token length >=64 bytes AND nonempty instance ID. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` |
| `DATABASE_URL` local development fallback, `REQUIRE_DATABASE=false`, `AUTO_MIGRATE=true` outside production, false in production. `DB_LOCK_MAX_CONNS=8` | Database always required. Explicit target for CLI migration AND production. Lock pool decimal 1..256, invalid -> error. Production rejects auto-migration. Disabled -> verify schema. Always backfill response PINs on startup. Auto-migration also backfills protected assets and check-in PINs. | `internal/platform/config/config.go -> MigrationDatabaseURL` · `internal/platform/config/config.go -> DatabaseLockPoolMax` · `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` · `cmd/api/main.go -> main` |
| `PUBLIC_BASE_URL` unset, `CORS_ALLOWED_ORIGINS=*`, `TRUSTED_PROXY_CIDRS` empty | Default base outside production = http://localhost:{PORT}. Production requires explicit base OR exactly one non-wildcard origin. Require HTTP(S) host, no userinfo, query or fragment. Production HTTPS, no wildcard. Proxies IPs or CIDRs, no /0 in production. | `internal/platform/config/config.go -> Validate` · `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> splitCSV` |
| `HTTP_READ_TIMEOUT=10s`, `HTTP_REQUEST_TIMEOUT=20s`, `HTTP_WRITE_TIMEOUT=30s`, `HTTP_IDLE_TIMEOUT=120s` | Socket limits positive. Request budget independent, negative invalid, zero -> 20s. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` · `internal/platform/http/deadline.go -> WorkDeadline` |
| `HTTP_MAX_BODY_BYTES=1048576`, `MICROSITE_MEDIA_MAX_BYTES=20971520` | Body >0. Media 1..100 MiB inclusive. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` |
| `STORAGE_BACKEND=local`, `UPLOAD_DIR=uploads`, `OBJECT_STORAGE_ENDPOINT=localhost:9000`, `OBJECT_STORAGE_BUCKET=tautan-uploads`, `OBJECT_STORAGE_USE_SSL=false`, `OBJECT_STORAGE_ACCESS_KEY` and `OBJECT_STORAGE_SECRET_KEY` unset | local OR object. Production requires object. Object mode requires endpoint, bucket AND both keys. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` |
| `FILE_SCAN_ADDRESS` unset | Readiness checks scanner IF set OR production. Uploads, media, library and backup imports use configured scanner. | `cmd/api/main.go -> main` · `internal/filescan/upload.go -> Clamd` |
| `METRICS_AUTH_TOKEN`, `TAUTAN_DISCUSSION_TOKEN_KEY`, `TAUTAN_DISCUSSION_TOKEN_PREVIOUS_KEYS` unset, `TAUTAN_DISCUSSION_TOKEN_KEY_ID=k1`, `TRAFFIC_HASH_SALT` development fallback, `ACTION_TOKEN_SECRET` and `FILE_TOKEN_SECRET` generated if absent outside production | Production requires metrics and salt >=16 trimmed bytes each, active discussion key, file and action keys >=32 trimmed bytes each. Previous keys optional. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` · `cmd/api/main.go -> main` |
| `GOOGLE_AUTH_CLIENT_ID` and `GOOGLE_AUTH_CLIENT_SECRET` absent, `GOOGLE_AUTH_REDIRECT_URI` derived from base + `/api/v1/auth/google/callback` when enabled. `GOOGLE_AUTH_ALLOWED_EMAIL_DOMAIN=ui.ac.id`, `GOOGLE_AUTH_ALLOWED_HOSTED_DOMAINS=ui.ac.id`, `GOOGLE_AUTH_ISSUER_URL=https://accounts.google.com` | Global client fields supplied together. Require absolute HTTP(S) callback. When configured in production require HTTPS and default issuer. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> GoogleAuthConfigured` · `internal/platform/config/config.go -> Validate` |
| `GOOGLE_SHEETS_CLIENT_ID`, `GOOGLE_SHEETS_CLIENT_SECRET`, `GOOGLE_SHEETS_REDIRECT_URI`, `GOOGLE_SHEETS_ENCRYPTION_KEY` absent | Disabled by default. Load other settings only with client ID. Require nonblank ID and client authentication, encryption key and configured or supplied callback. Explicit nonblank key >=32 trimmed bytes at application validation. Default 10,000 rows, timeout 15s. | `cmd/api/main.go -> main` · `internal/platform/config/config.go -> Validate` · `internal/sheets/config.go -> DefaultConfig` · `internal/sheets/config.go -> Enabled` · `internal/sheets/oauth.go -> StartOAuth` |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` absent | Expose configured flag only with verifier configuration AND site key. | `internal/platform/config/config.go -> Load` · `internal/platform/http/page_access.go -> PageAccessMiddlewareWithGoogle` |
| `SMTP_HOST`, `SMTP_USERNAME`, `SMTP_PASSWORD` empty, `SMTP_PORT=587`, `SMTP_USE_TLS=false`, `SMTP_SENDER_EMAIL=no-reply@tautan.local`, `SMTP_SENDER_NAME=TAUTAN System` | `USE_MAILPIT=false` OR `MAILPIT_ENABLED=false` by default. Enabling either is forbidden in production. IF enabled AND no SMTP host -> `MAILPIT_HOST=127.0.0.1`, `MAILPIT_PORT=1025`, no TLS. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` |
| `ORPHAN_CLEANUP_INTERVAL=1h`, `ORPHAN_RETENTION=24h`, `HEALTH_INTERVAL=30s`, `HEALTH_QUEUE_WARNING=15m` | Nonzero health interval limited to 10s..5m, nonzero warning to 1m..168h. | `internal/platform/config/config.go -> Load` · `internal/platform/config/config.go -> Validate` |
| `TAUTAN_API_TARGET=http://localhost:18080`, `VITE_TAUTAN_BUILD_REVISION=development` in frontend build metadata | Environment overrides build input. Send X-Tautan-Client-Revision ONLY IF revision provided to browser. | `web/vite.config.ts -> defineConfig` · `web/src/lib/go-api-client.ts -> requestJSON` |
| Production deployment | `TAUTAN_API_IMAGE`, `FILE_SCAN_ADDRESS` and `TAUTAN_PRODUCTION_` + each of `EDGE_NETWORK, OBJECT_STORAGE_ENDPOINT, OBJECT_STORAGE_BUCKET, CORS_ALLOWED_ORIGINS, TRUSTED_PROXY_CIDRS, TRAFFIC_HASH_SALT, DATABASE_URL_FILE, OBJECT_STORAGE_ACCESS_KEY_FILE, OBJECT_STORAGE_SECRET_KEY_FILE, METRICS_AUTH_TOKEN_FILE, ACTION_TOKEN_SECRET_FILE, FILE_TOKEN_SECRET_FILE, DISCUSSION_TOKEN_KEY_FILE` required. `TAUTAN_PRODUCTION_DISCUSSION_TOKEN_KEY_ID=k1`. Internal port 8080, object TLS enabled, 30s stop grace. | `deploy/docker-compose.production.yml -> api` · `deploy/docker-compose.production.yml -> edge` · `deploy/docker-compose.production.yml -> secrets` |

## 9. Compatibility decisions

- [LEGACY_QUIRK] `REQUIRE_DATABASE=false` does NOT permit startup without PostgreSQL. Decide whether to retain this unused option. `internal/platform/config/config.go -> Load` · `cmd/api/main.go -> main`
- [LEGACY_QUIRK] Sheets enabled predicate admits a 16-byte encryption key. Server configuration rejects explicit nonblank keys shorter than 32 bytes. Preserve the stricter startup boundary pending a single rule. `internal/sheets/config.go -> Enabled` · `internal/platform/config/config.go -> Validate`
- [REDESIGN_CANDIDATE] Sheets stores OAuth state under the Planner name. Keep provider attribution independent of that storage name. `internal/sheets/oauth.go -> StartOAuth` · `internal/sheets/oauth.go -> CompleteOAuth` · `cmd/api/main.go -> main`

## Quirks, Redesign Candidates & Ambiguities

- Planner settings exist as `{plannerEnabled?:bool,plannerConnectionId?:string,plannerPlanId?:string,plannerBucketId?:string,plannerSyncMode?:string,plannerIncludeSummary?:bool,plannerTitleTemplate?:string}`. Documented modes on_submit and on_submit_and_status. No distinct Planner route or delivery operation identified in the mapped registry. Confirm whether an external service consumes these settings. `internal/asset/model.go -> PageSettings` · `internal/platform/http/server.go -> NewServer` · `cmd/api/main.go -> main`

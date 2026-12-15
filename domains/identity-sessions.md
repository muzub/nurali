# Operator sign-in, first workspace and server sessions

Access & workspaces · stage 0 · 13 files · 2973 LOC (2863 primary) · 5 primary HTTP routes · 3 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md)

## Purpose and actors

- [LOCK] First operator initializes an empty installation. Existing active users sign into one workspace, reload their live role and project scope, then sign out. Registration requires the auth handler. No role permission gates these five routes. `internal/platform/http/server.go -> HandleBootstrap` `internal/identity/service.go -> Service.Authenticate` `internal/identity/service.go -> Service.ValidateSession`

## HTTP contract [LOCK]

Paths relative to `/api/v1`. JSON fields required and non-null unless marked `?` optional or `|null` nullable. Errors use `{code:string,message:string,request_id:string,field_errors?:map<string,string>}`. Mutating requests with authenticated operator and nonempty CSRF require `X-CSRF-Token` matching the session -> 403 CSRF_ERROR on mismatch. Login and setup exempt. [System contract §§4–5](../SYSTEM_CONTRACT.md) · `internal/platform/http/server.go -> HandleLogout` `api/openapi.yaml -> StandardError`

| Method and access | Request -> success | Failure status and code | Evidence |
|---|---|---|---|
| GET /auth/bootstrap · public | Empty -> 200 `{bootstrap_needed:bool}` true ONLY IF users count = 0 | 500 INTERNAL_ERROR status lookup | `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrapStatus` `internal/identity/store.go -> SQLStore.IsBootstrapNeeded` |
| POST /auth/bootstrap · public | Setup -> 201 `{message:"Bootstrap completed successfully",user:Profile,csrf_token:string}`. Private, no-store. Cookie and CSRF header ONLY IF corresponding values nonempty | 503 SERVICE_UNAVAILABLE limiter unavailable, 429 RATE_LIMITED IP quota, 400 INVALID_REQUEST decoding, 400 VALIDATION_ERROR missing fields OR short password, 409 ALREADY_INITIALIZED existing user, 500 BOOTSTRAP_FAILED other setup errors | `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrap` |
| POST /auth/login · public | Login -> 200 SessionView, set cookie | 400 INVALID_REQUEST malformed JSON, wrong types OR malformed UUID, 503 SERVICE_UNAVAILABLE limiter failure, 429 RATE_LIMITED quota, 401 INVALID_CREDENTIALS any authentication failure including storage | `internal/platform/http/auth_handler.go -> AuthHandler.HandleLogin` |
| GET /me · cookie | Empty -> 200 SessionView | 401 UNAUTHORIZED missing, empty OR unreadable cookie. 401 SESSION_EXPIRED failed validation -> clear cookie | `internal/platform/http/auth_handler.go -> AuthHandler.HandleMe` |
| POST /auth/logout · optional cookie | Empty -> 200 `{status:"ok"}`. Attempt revocation by token hash IF supplied. Always expire cookie after handler runs, even on store failure | 403 CSRF_ERROR per shared guard | `internal/platform/http/auth_handler.go -> AuthHandler.HandleLogout` `internal/identity/service.go -> Service.Logout` |

- [LOCK] Login `{email:string,password:string,workspace_id?:uuid|null}`. Blank after email trim OR empty password -> authentication failure. No explicit maximum here. SessionView `{user:Profile,csrf_token:string}`, private, no-store + `X-CSRF-Token`. NEVER expose session ID OR password hash. `internal/platform/http/auth_handler.go -> LoginRequest` `internal/platform/http/auth_handler.go -> LoginResponse` `internal/platform/http/auth_handler.go -> AuthHandler.HandleLogin` `internal/platform/http/auth_handler.go -> AuthHandler.HandleMe`
- [LOCK] Profile `{id:uuid,email:string,name:string,phone?:string,color:string,workspace_id:uuid,workspace_name:string,workspace_timezone:string,role_id:string,role_name:string,permissions:string[]|null,assigned_project_ids:uuid[]|null}`. Empty phone omitted. Initial permissions may be null for no grants. Standard project list always array, setup fallback can return null. Default timezone Asia/Jakarta. `internal/identity/user.go -> UserProfile` `internal/identity/store.go -> SQLStore.GetMembershipDetails` `internal/identity/service.go -> uuidSliceToStrings` `internal/identity/service.go -> Service.Bootstrap`
- [LOCK] Setup `{workspace_name:string,workspace_slug:string,admin_email:string,admin_name:string,admin_password:string}`. HTTP checks raw nonempty except admin_name. Password ≥8 bytes, bcrypt cost 12, hashing errors abort. No slug format OR maximum enforced here. `api/openapi.yaml -> BootstrapRequest` `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrap` `internal/identity/password.go -> HashPassword`
- [LOCK] Optional limiter. Setup charges 5/IP/min before decode. Login after decode checks IP 30 -> IP + lower(trim(email)) 5 -> nonempty normalized email 20, window 1 minute unless positive override. Stop on first denial/error. Successful login best-effort resets pair and nonempty email ONLY IF reset supported. IP quota persists. `internal/platform/http/auth_handler.go -> AuthHandler.HandleLogin` `internal/platform/http/auth_handler.go -> AuthHandler.loginLimitWindow` `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrap`

## State, persistence and races

- [LOCK] Initial tables, all required unless nullable. `password_credentials{user_id:uuid,password_hash:text,updated_at:instant=now}`, `recovery_tokens{id:uuid,user_id:uuid,token_hash:varchar(64),expires_at:instant,used_at:instant|null,created_at:instant=now}`. `sessions{id:varchar(64),user_id:uuid,workspace_id:uuid,csrf_token:varchar(64),expires_at:instant,created_at:instant=now,last_seen_at:instant=now,revoked_at:instant|null}` plus runtime `auth_method:string` trimmed, blank -> password. `migrations/000001_initial_schema.up.sql -> password_credentials` `migrations/000001_initial_schema.up.sql -> recovery_tokens` `migrations/000001_initial_schema.up.sql -> sessions` `internal/identity/store.go -> SQLStore.CreateSession`
- [LOCK] Session and CSRF values each 32 independent random bytes -> 64 lowercase hex digits. Persist SHA-256 hex of token text as session ID. `tautan_session` has Path=/, HttpOnly, SameSite=Lax, Secure per deployment, expires at absolute UTC expiry (issue + 7 days). Clear via empty value, Unix epoch expiry and negative MaxAge. `internal/identity/service.go -> Service.Authenticate` `internal/identity/session.go -> GenerateRandomToken` `internal/identity/session.go -> HashToken` `internal/identity/session.go -> SetSessionCookie` `internal/identity/session.go -> SessionDuration` `internal/identity/session.go -> ClearSessionCookie`
- [LOCK] Setup sequence · `internal/identity/service.go -> Service.Bootstrap` `internal/identity/store.go -> SQLStore.BootstrapInitial` `internal/identity/store.go -> SQLStore.bootstrap` `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrap`

```text
IF any user exists -> conflict
hash password
BEGIN -> acquire transaction advisory lock 1910202601 -> recheck any user -> conflict IF true
insert workspace UUID + name/slug, features html=false AND randomSvg=true
insert active user UUID + lower(trim(email)) + admin name + #10b981, hash, super_admin membership
insert project UUID "General Workspace" / "Default project workspace" / #10b981
COMMIT all OR rollback
attempt password login into new workspace
IF login failed -> keep setup, return user id/email/name, workspace id/name, Asia/Jakarta,
  role super_admin / Super Admin, empty color, null lists, empty CSRF, no new cookie
invoke configured setup hook on successful setup
```

- [LOCK] Password login and membership selection · `internal/identity/service.go -> Service.Authenticate` `internal/identity/store.go -> SQLStore.GetUserByEmail` `internal/identity/store.go -> SQLStore.GetMembershipDetails`. [INTENTIONAL_RULE] Recheck original verified hash after insert to reject a concurrent password replacement. `internal/identity/service.go -> Service.Authenticate`

```text
lookup user with password by case-insensitive trimmed email
IF lookup failed OR inactive -> dummy password comparison -> deny
IF bcrypt comparison fails -> deny
IF workspace_id missing, null OR zero UUID -> choose first active membership
  ORDER BY sample_owner_id IS NOT NULL ASC, joined_at ASC, workspace UUID ASC
ELSE require that exact membership
require active membership -> load role permissions AND projects matching user AND workspace
insert password session -> reread current hash
IF read fails OR hash changed -> best-effort revoke under independent 2s deadline -> deny
return session and profile
```

- [LOCK] Trusted issuance by user ID still requires active user AND active membership. Auth method defaults to password, may be google. `internal/identity/service.go -> Service.CreateSessionForUserWithMethod` `internal/identity/user.go -> Session`
- [LOCK] Validation -> require token, hash lookup, NOT revoked AND now < expires_at AND live user and membership active. Reload current grants, workspace and assigned projects. PostgreSQL additionally requires last_seen_at > now − 12h. IF time since last_seen_at > 1 min -> best-effort touch only nonrevoked rows, keep absolute expiry. `internal/identity/store.go -> SQLStore.GetSessionContext` `internal/identity/service.go -> Service.ValidateSession` `internal/identity/store.go -> SQLStore.TouchSession`

### Password change and revocation storage

- [LOCK] Password change transaction -> update hash and updated_at ONLY IF user AND old hash still match exactly one row, else ErrInvalidPassword. Revoke all unrevoked sessions for user except current hash, then commit. Roll back on any failure. `internal/identity/store.go -> SQLStore.ChangePassword`
- [LOCK] Explicit revoke others -> same user, different hash, revoked_at IS NULL -> set revoked_at = now and return affected count, including expired sessions. Revoke all for user omits hash exclusion. Workspace Google revocation selects unrevoked rows by workspace AND auth_method = google. `internal/identity/store.go -> SQLStore.RevokeOtherSessions` `internal/identity/store.go -> SQLStore.RevokeAllUserSessions` `internal/identity/store.go -> SQLStore.RevokeWorkspaceGoogleSessions`

## Browser and critical flows

- [REDESIGN_CANDIDATE] Status pending -> checking screen. True -> setup with workspace name deriving slug on edit, slug independently editable via slugify, required admin name/email, password reveal and masked confirmation. Require trimmed nonblank text, ≥8 JS code units and matching passwords. Disable submit while busy. Failure -> inline error, success -> toast and authenticated callback. `web/src/views/auth-screen.tsx -> AuthScreen` `web/src/views/auth-screen.tsx -> handleBootstrap`
- [LOCK] Status false OR lookup failure -> login, destination hint from recognized hash or saved return target. Trim email, require `^[^\s@]+@[^\s@]+\.[^\s@]+$` and nonempty password. Invalid -> focus first error, no request. Reveal password on demand. Submit without workspace ID -> success toast and callback OR 401 generic error + select password, 429 retry hint, other connection error. Google ONLY IF configured AND enabled -> dashboard_login with sample-prefixed /#/dashboard, show account retry for eligible callback errors. `web/src/lib/go-api.ts -> checkBootstrapNeeded` `web/src/views/auth-screen.tsx -> AuthScreen` `web/src/views/auth-screen.tsx -> handleLogin` `web/src/views/auth-screen.tsx -> handleGoogleSignIn`
- [LOCK] Login/setup success -> save nonempty CSRF, attempt clear local lock and set recovery actor to workspace ID + colon + user ID. Logout -> clear CSRF and actor even on failure. `web/src/lib/go-api.ts -> loginGoUser` `web/src/lib/go-api.ts -> bootstrapGoAdmin` `web/src/lib/go-api.ts -> logoutGoUser`
- [LOCK] Concurrent setup -> first committed workspace wins, second recheck rejects. Established session -> changed role visible at next validation OR removed membership expires session. `internal/identity/store.go -> SQLStore.bootstrap` `internal/identity/store.go -> SQLStore.GetSessionContext` `internal/platform/http/auth_handler.go -> AuthHandler.HandleMe`

## Owner decisions

- [LEGACY_QUIRK] Reconcile exact idle expiry. PostgreSQL rejects 12h equality, in-memory validity accepts equality and skips zero last-seen. `internal/identity/store.go -> SQLStore.GetSessionContext` `internal/identity/user.go -> Session.IsValid`
- [LEGACY_QUIRK] Setup requires admin_name in schema and UI but handler accepts omission. `api/openapi.yaml -> BootstrapRequest` `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrap`
- [LEGACY_QUIRK] Setup can commit without login while UI calls authenticated callback. `internal/identity/service.go -> Service.Bootstrap` `web/src/views/auth-screen.tsx -> handleBootstrap`
- [LEGACY_QUIRK] Published profile enumerates five role IDs and omits timezone/phone. Runtime passes through membership role ID and extra fields. `api/openapi.yaml -> UserProfile` `internal/identity/user.go -> UserProfile` `internal/identity/service.go -> Service.Authenticate`

## Acceptance scenarios

- [LOCK] [IDENTITY-SESSIONS-001](../fixtures/identity-sessions.json) · An empty installation offers setup · `internal/identity/store.go -> SQLStore.IsBootstrapNeeded`
  - Given `{"user_count":0}`
  - When `{"method":"GET","path":"/api/v1/auth/bootstrap"}`
  - Then `200` · result `{"bootstrap_needed":true}` · effects `[]`
- [LOCK] [IDENTITY-SESSIONS-002](../fixtures/identity-sessions.json) · Seven bytes fail before setup · `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrap`
  - Given `{"users":0,"limiter":"allow"}`
  - When `{"workspace_name":"Demo","workspace_slug":"demo","admin_name":"Operator","admin_email":"test@example.invalid","admin_password":"1234567"}`
  - Then `400` · result `{"code":"VALIDATION_ERROR"}` · effects `[]`
- [LOCK] [IDENTITY-SESSIONS-003](../fixtures/identity-sessions.json) · Losing concurrent setup detects the winner inside the lock · `internal/identity/store.go -> SQLStore.bootstrap`
  - Given `{"initial_count":0,"count_after_lock":1}`
  - When `{"operation":"BootstrapInitial"}`
  - Then `ErrAlreadySeeded` · result `{"new_workspaces":0}` · effects `["rollback"]`
- [LOCK] [IDENTITY-SESSIONS-004](../fixtures/identity-sessions.json) · Sixth pair attempt is refused before authentication · `internal/platform/http/auth_handler.go -> AuthHandler.HandleLogin`
  - Given `{"limiter":true,"ip_count":5,"pair_count":5,"window_elapsed_seconds":25}`
  - When `{"email":" DEMO@example.invalid ","password":"synthetic"}`
  - Then `429` · result `{"code":"RATE_LIMITED"}` · effects `[]`
- [LOCK] [IDENTITY-SESSIONS-005](../fixtures/identity-sessions.json) · An older sample loses to an active regular workspace · `internal/identity/store.go -> SQLStore.GetMembershipDetails`
  - Given `{"active_memberships":[{"sample":true,"joined_order":1},{"sample":false,"joined_order":2}]}`
  - When `{"workspace_id":null}`
  - Then `selected` · result `{"sample":false,"joined_order":2}` · effects `[]`
- [LOCK] [IDENTITY-SESSIONS-006](../fixtures/identity-sessions.json) · Concurrent password replacement invalidates a just-issued session · `internal/identity/service.go -> Service.Authenticate`
  - Given `{"valid_login":true,"membership_active":true,"hash_changed_after_insert":true}`
  - When `{"operation":"Authenticate"}`
  - Then `ErrInvalidPassword` · result `{"session_returned":false}` · effects `["attempt revocation"]`
- [LOCK] [IDENTITY-SESSIONS-007](../fixtures/identity-sessions.json) · Setup rejects a sixth request from the same IP before decoding malformed JSON · `internal/platform/http/auth_handler.go -> AuthHandler.HandleBootstrap`
  - Given `{"limiter":true,"bootstrap_ip_count":5,"window_elapsed_seconds":25}`
  - When `{"method":"POST","path":"/api/v1/auth/bootstrap","raw_body":"{"}`
  - Then `429` · result `{"code":"RATE_LIMITED"}` · effects `[]`
- [LOCK] [IDENTITY-SESSIONS-008](../fixtures/identity-sessions.json) · Empty cookie has no identity · `internal/platform/http/auth_handler.go -> AuthHandler.HandleMe`
  - Given `{}`
  - When `{"cookie":""}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [IDENTITY-SESSIONS-009](../fixtures/identity-sessions.json) · Anonymous sign-out is idempotent · `internal/platform/http/auth_handler.go -> AuthHandler.HandleLogout`
  - Given `{"session":null}`
  - When `{"method":"POST","path":"/api/v1/auth/logout"}`
  - Then `200` · result `{"status":"ok"}` · effects `["expire tautan_session"]`
- [LOCK] [IDENTITY-SESSIONS-010](../fixtures/identity-sessions.json) · Malformed workspace selector fails before rate checks · `internal/platform/http/auth_handler.go -> AuthHandler.HandleLogin`
  - Given `{}`
  - When `{"email":"demo@example.invalid","password":"synthetic","workspace_id":"bad"}`
  - Then `400` · result `{"code":"INVALID_REQUEST"}` · effects `[]`
- [LOCK] [IDENTITY-SESSIONS-011](../fixtures/identity-sessions.json) · Absolute expiry is exclusive · `internal/identity/user.go -> Session.IsValid`
  - Given `{"revoked":false,"idle_seconds":3}`
  - When `{"now_equals_expiry":true}`
  - Then `invalid` · result `{"valid":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 190-340, 3599-3698 | API schema · `/api/v1/auth/login`, `/api/v1/auth/logout`, `/api/v1/me` |
| `internal/identity/identity_postgres_test.go` | Primary 1-35 | Go checks · `TestSQLStore_ValidateSessionSingleQueryPostgres` |
| `internal/identity/identity_test.go` | Primary 1-404 | Go checks · `TestPasswordHashing`, `TestPasswordMinLength`, `TestTokenGenerationAndHashing` |
| `internal/identity/service.go` | Primary 1-415 | Domain rules · `Service`, `NewService`, `Service.Authenticate` |
| `internal/identity/session.go` | Primary 1-70 | Domain rules · `GenerateRandomToken`, `HashToken`, `SetSessionCookie` |
| `internal/identity/store.go` | Primary 1-725 | Persistence · `SQLStore.UpdateWorkspacePassword`, `MemoryStore.UpdateWorkspacePassword`, `MembershipDetails` |
| `internal/identity/user.go` | Primary 1-70 | Domain rules · `User`, `PasswordCredential`, `Session` |
| `internal/platform/http/auth_handler.go` | Primary 1-326 | HTTP handling · `AuthHandler`, `NewAuthHandler`, `AuthHandler.SetRateLimiter` |
| `internal/platform/http/server.go` | Primary 224-227, 230-232 | HTTP handling · `POST /api/v1/auth/login`, `POST /api/v1/auth/logout`, `GET /api/v1/me` |
| `migrations/000001_initial_schema.up.sql` | Primary 729-739, 795-808, 895-910 | Schema change · `password_credentials`, `recovery_tokens`, `sessions` |
| `web/src/views/auth-screen.tsx` | Primary 1-519 | Screen · `AuthScreenProps`, `AuthScreen`, `authDestinationLabels` |
| `internal/identity/password.go` | Context (identity-session-controls) 1-28 | Domain rules · `HashPassword`, `CheckPassword`, `BcryptCost` |
| `web/src/lib/go-api.ts` | Context (identity-session-controls) 15-28, 1054-1112, 1903-1911 | Client API · `BackendProfile`, `checkBootstrapNeeded`, `loginGoUser` |

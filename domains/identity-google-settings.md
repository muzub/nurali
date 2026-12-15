# Workspace Google settings and visitor access

Access & workspaces · stage 0 · 15 files · 2644 LOC (1270 primary) · 2 primary HTTP routes · 1 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-settings](workspace-settings.md), [identity-sessions](identity-sessions.md)

## Behavior and critical flows [LOCK]

- Super admin -> PUT /api/v1/workspace/settings `{google_auth_allowed_domain:string}` -> normalized setting, 200 success, 400 invalid, 403 unauthorized role. Service rejects missing principal OR role!=super_admin with ErrForbidden. Change -> call configured Google disable hook for workspace. `internal/platform/http/workspace_handler_test.go -> TestWorkspaceHandler_GoogleAuthAllowedDomain` `internal/workspace/service.go -> SetGoogleAuthAllowedDomain`
- `for d in split(raw,",")` -> trim, lowercase, strip one leading @, skip empty, return "*" immediately on wildcard. Reject >253 bytes OR missing dot OR space OR remaining @. Each dot label must have 1..63 ASCII letters/digits/hyphens AND no edge hyphen. Deduplicate preserving order, join with comma, empty -> inherit. Public target override wins over workspace, then server defaults. No hosted-domain hint for empty, wildcard, gmail.com OR list. `internal/workspace/service.go -> NormalizeGoogleAuthDomain` `internal/googleauth/service.go -> ResolveEffectivePublicDomain` `internal/googleauth/service.go -> ResolveAllowedDomain` `internal/googleauth/service.go -> hostedDomainHint`
- Internal GoogleOAuthConfig `{WorkspaceID:UUID,ClientID:string,ClientSecret:string,RedirectURI:string}`. Super admin only -> trim all strings. IF client ID AND redirect provided THEN HTTP(S) URL with host, no userinfo, query OR fragment, exact /api/v1/auth/google/callback path under configured application prefix AND same scheme/host ignoring case when valid base set. Invalid -> reject before write. `internal/workspace/workspace.go -> GoogleOAuthConfig` `internal/workspace/service.go -> SetGoogleOAuthConfig`
- Empty ID clears stored secret AND redirect. Otherwise blank secret retains existing encrypted value, replacement uses AES-GCM with random nonce AND workspace-bound authenticated data. Select workspace provider first then configured server. ONLY IF no workspace specified may use the most recently updated workspace with both client ID and encrypted secret as fallback. `internal/workspace/admin.go -> GetAnyGoogleOAuthRaw` Missing redirect uses default. `internal/workspace/service.go -> SetGoogleOAuthConfig` `internal/workspace/oauth_crypto.go -> encryptWorkspaceSecret` `internal/workspace/oauth_crypto.go -> decryptWorkspaceSecret` `internal/googleauth/service.go -> selectProvider` `internal/googleauth/service.go -> providerForCredentials`

### Visitor status and protected requests

- Security tab -> linked email and unlink, unavailable when unconfigured/disabled, otherwise re-enter current password for linking. Public visitor uses separate `tautan_ui_visitor` cookie, HttpOnly, path /, SameSite Lax, Secure per configuration. Internal VisitorSession `{ID:string,WorkspaceID:UUID,Issuer:string,Subject:string,Email:string,HostedDomain:string,CSRFToken:string,CreatedAt:timestamp,LastSeenAt:timestamp,ExpiresAt:timestamp,RevokedAt:timestamp|null}`. `internal/googleauth/store.go -> VisitorSession` Lookup by token hash. PostgreSQL requires unrevoked AND expiresAt>now AND lastSeenAt>now-4h. Touch if idle >1 minute. `web/src/views/settings/tab-security.tsx -> googleStatus` `internal/googleauth/service.go -> SetVisitorCookie` `internal/googleauth/service.go -> ValidateVisitorCookie` `internal/googleauth/store.go -> GetVisitorSession`
- GET visitor/session requires no dashboard identity. Optional workspace_id parsed as UUID. Missing cookie/service, invalid session OR failed/disabled/stale feature check -> 200 `{authenticated:false}`. Feature rejection revokes and clears cookie. Success -> 200 `{authenticated:true,email:string,workspace_id:UUID,csrf_token:string,profile_context:string,member_profile_active:boolean}` AND X-CSRF-Token header. `internal/platform/http/google_auth_handler.go -> HandleVisitorSession`
- Protected access -> require workspace provider AND googleSignIn enabled ELSE 503 UI_SIGN_IN_UNAVAILABLE. Missing, invalid, wrong workspace, created before flag update OR disallowed email/hosted domain -> 401 UI_SIGN_IN_REQUIRED. POST/PUT/PATCH/DELETE require matching nonempty X-CSRF-Token ELSE 403 CSRF_ERROR. Success returns token header. Private, no-store. `internal/platform/http/google_auth_handler.go -> Authorize` `internal/platform/http/google_auth_handler.go -> isMutatingMethod`
- POST `visitor/logout` -> valid visitor requires same CSRF check ELSE 403 CSRF_ERROR. Revoke when token and service present, clear cookie, return 200 `{status:"ok"}` even when absent. `internal/platform/http/google_auth_handler.go -> HandleVisitorLogout`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/auth/google/visitor/session` | visitor cookie optional | `?workspace_id` | `200 visitor status` | `internal/platform/http/server.go -> GET /api/v1/auth/google/visitor/session` `internal/platform/http/google_auth_handler.go -> HandleVisitorSession` |
| [REDESIGN_CANDIDATE] `POST /api/v1/auth/google/visitor/logout` | visitor cookie optional | `X-CSRF-Token for valid visitor` | `200 {status:"ok"}` | `internal/platform/http/server.go -> POST /api/v1/auth/google/visitor/logout` `internal/platform/http/google_auth_handler.go -> HandleVisitorLogout` |

- [LOCK] PUT /api/v1/workspace/settings requires authentication AND settings permission. `internal/platform/http/server.go -> NewServer`
- [LOCK] Flat JSON body {workspace_name?:string|null, timezone?:string|null, default_role_id?:string, smtp_settings?:object|null, google_auth_allowed_domain?:string|null, google_oauth_client_id?:string|null, google_oauth_client_secret?:string|null, google_oauth_redirect_uri?:string|null}. `internal/platform/http/workspace_handler.go -> updateSettingsPayload`
- [LOCK] IF domain is non-null, set it first. IF any OAuth field is non-null, apply OAuth next, filling omitted/null ID and URI from current settings (empty strings IF unavailable) and passing "" for omitted/null secret. Then update general settings. Missing auth -> 401 UNAUTHORIZED, invalid JSON -> 400 INVALID_REQUEST, forbidden domain/OAuth (Super Admin only) OR general update -> 403 FORBIDDEN, other update failure -> 400 UPDATE_FAILED, success -> 200 WorkspaceSettings. `internal/platform/http/workspace_handler.go -> WorkspaceHandler.HandleUpdateSettings`
- [LOCK] Response {id:UUID, name:string, slug:string, timezone:string, default_role_id:string, smtp_settings:object|null, google_auth_allowed_domain:string, google_oauth_client_id:string, google_oauth_client_secret_set:boolean, google_oauth_redirect_uri:string, updated_at:RFC3339}. `internal/workspace/workspace.go -> WorkspaceSettings`

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleVisitorLogout | 403 `CSRF_ERROR` — Missing or invalid CSRF token | `internal/platform/http/google_auth_handler.go -> HandleVisitorLogout` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `googleStartRequest` `{purpose:string, asset_slug?:string, return_to:string, password?:string}` `internal/platform/http/google_auth_handler.go -> googleStartRequest`

## Owner decisions

- [LEGACY_QUIRK] Malformed workspace_id leaves visitor status unscoped. Protected access independently checks workspace equality. `internal/platform/http/google_auth_handler.go -> HandleVisitorSession` `internal/platform/http/google_auth_handler.go -> Authorize`

## Acceptance scenarios

- [LOCK] [IDENTITY-GOOGLE-SETTINGS-001](../fixtures/identity-google-settings.json) · Normalize and deduplicate · `internal/workspace/service.go -> NormalizeGoogleAuthDomain`
  - Given `{}`
  - When `{"raw":"EXAMPLE.ORG,example.org,other.invalid"}`
  - Then `success` · result `{"domain":"example.org,other.invalid"}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-SETTINGS-002](../fixtures/identity-google-settings.json) · Reject long label · `internal/workspace/service.go -> NormalizeGoogleAuthDomain`
  - Given `{}`
  - When `{"raw":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.example"}`
  - Then `error` · result `{"saved":false}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-SETTINGS-003](../fixtures/identity-google-settings.json) · Wildcard wins immediately · `internal/workspace/service.go -> NormalizeGoogleAuthDomain`
  - Given `{}`
  - When `{"raw":"example.org,*,invalid"}`
  - Then `success` · result `{"domain":"*"}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-SETTINGS-004](../fixtures/identity-google-settings.json) · Ordinary admin denied · `internal/workspace/service.go -> SetGoogleOAuthConfig`
  - Given `{"role":"admin"}`
  - When `{"clientID":"demo"}`
  - Then `ErrForbidden` · result `{"saved":false}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-SETTINGS-005](../fixtures/identity-google-settings.json) · Anonymous status · `internal/platform/http/google_auth_handler.go -> HandleVisitorSession`
  - Given `{"cookie":false}`
  - When `{}`
  - Then `200` · result `{"authenticated":false}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-SETTINGS-006](../fixtures/identity-google-settings.json) · Old visitor session · `internal/platform/http/google_auth_handler.go -> Authorize`
  - Given `{"enabled":true,"createdBeforeFeatureUpdate":true}`
  - When `{"method":"GET"}`
  - Then `401` · result `{"code":"UI_SIGN_IN_REQUIRED"}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-SETTINGS-007](../fixtures/identity-google-settings.json) · Visitor logout requires CSRF · `internal/platform/http/google_auth_handler.go -> HandleVisitorLogout`
  - Given `{"sessionValid":true}`
  - When `{"csrfHeader":false}`
  - Then `403` · result `{"code":"CSRF_ERROR"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 385-404 | API schema · `/api/v1/auth/google/visitor/session`, `/api/v1/auth/google/visitor/logout` |
| `internal/googleauth/service.go` | Primary 74-233 · Context (identity-google) 1-73, 234-880 | Domain rules · `OAuthCredentials`, `Service`, `Service.SetVisitorEmailRefresh` |
| `internal/googleauth/store.go` | Primary 57-82, 206-266, 398-449 | Persistence · `VisitorSession`, `VisitorSession.IsValid`, `SQLStore.CreateVisitorSession` |
| `internal/platform/http/google_auth_handler.go` | Primary 1-114, 365-421 · Context (identity-google) 115-364, 422-436 | HTTP handling · `PublicGoogleGate`, `NewPublicGoogleGate`, `PublicGoogleGate.Authorize` |
| `internal/platform/http/server.go` | Primary 239-241 · Context (identity-google) 233-238 | HTTP handling · `GET /api/v1/auth/google/visitor/session`, `POST /api/v1/auth/google/visitor/logout`, `GET /api/v1/auth/google/status` |
| `internal/platform/http/workspace_handler_test.go` | Primary 271-319 | Go checks · `TestWorkspaceHandler_GoogleAuthAllowedDomain` |
| `internal/workspace/admin.go` | Primary 493-574, 1101-1159 | Domain rules · `MemoryStore.GetGoogleAuthAllowedDomain`, `MemoryStore.SetGoogleAuthAllowedDomain`, `MemoryStore.GetGoogleOAuthRaw` |
| `internal/workspace/oauth_crypto.go` | Primary 1-71 | Domain rules · `encryptWorkspaceSecret`, `decryptWorkspaceSecret` |
| `internal/workspace/service.go` | Primary 753-937 | Domain rules · `NormalizeGoogleAuthDomain`, `Service.GetGoogleOAuthConfig`, `Service.GetAnyGoogleOAuthConfig` |
| `internal/workspace/workspace.go` | Primary 100-107 | Domain rules · `GoogleOAuthConfig` |
| `migrations/000010_google_ui_sign_in.up.sql` | Primary 36-55 | Schema change · `google_visitor_sessions`, `idx_google_visitor_sessions_ws_active`, `uploaded_files` |
| `migrations/000017_google_oauth_config.up.sql` | Primary 1-4 | Schema change · `workspaces` |
| `web/src/components/google-sign-in-button.tsx` | Primary 1-190 | User actions · `googleAuthErrorDetails`, `GoogleMark`, `GoogleSignInButtonProps` |
| `web/src/views/settings/tab-security.tsx` | Primary 25-54, 162-240 | User actions · tab security |
| `internal/platform/http/google_auth_test.go` | Context (identity-google) 1-383 | Go checks · `TestGoogleUIEndToEndHTTPFlows`, `testMockOIDC`, `startTestMockOIDC` |

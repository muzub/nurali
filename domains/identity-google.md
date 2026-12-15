# Google sign-in, linking and public visitor sessions

Access & workspaces · stage 0 · 14 files · 2952 LOC (2762 primary) · 5 primary HTTP routes · 2 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [identity-google-settings](identity-google-settings.md)

## Behavior and critical flows [LOCK]

- Anonymous GET status -> 200 `{configured:boolean,enabled:boolean,allowed_domain:string}` across providers and workspaces. Session GET identity -> 200 `{configured:boolean,workspace_enabled:boolean,allowed_domain:string,linked:boolean,email?:string,hosted_domain?:string,linked_at?:timestamp}`. DELETE identity -> require current user AND matching X-CSRF-Token IF session has token -> unlink only that user -> 200 `{linked:false}`. `internal/platform/http/google_auth_handler.go -> HandleStatus` `internal/platform/http/google_auth_handler.go -> HandleIdentity` `internal/platform/http/google_auth_handler.go -> HandleUnlink` `web/src/lib/google-auth-api.ts -> GoogleIdentityStatus`
- Sign-in button -> POST start -> limit 20/min per client IP when configured. Origin may be absent, configured public origin OR parsed origin with same host ignoring case. Decode JSON up to 16384 bytes. `{purpose:dashboard_login|link_account|public_page|public_microsite,asset_slug?:string,return_to?:string,password?:string}` -> 200 `{auth_url:string}` -> Google account selection. Unavailable provider OR disabled flag -> 503 UI_SIGN_IN_UNAVAILABLE. Invalid purpose OR return path -> 400 INVALID_RETURN_TO. `internal/platform/http/google_auth_handler.go -> HandleStart` `internal/platform/http/google_auth_handler.go -> validateStartOrigin` `internal/googleauth/service.go -> StartFlow` `internal/googleauth/oidc.go -> AuthCodeURL`
- Dashboard -> require dashboard enabled. Link -> require session user AND workspace AND CSRF when set AND verified nonblank current password. Public -> require nonblank slug resolving to workspace AND sign-in required, UNLESS public_page with matching /track/{slug} OR /reply/{slug} hash return. Require enabled workspace feature on workspace flows when feature lookup present. `internal/platform/http/google_auth_handler.go -> HandleStart` `internal/googleauth/service.go -> StartFlow` `internal/googleauth/service.go -> isPublicRequestReturn`
- Trim return_to, blank -> /#/dashboard. Reject CR, LF, NUL, backslash, nonlocal URI, missing leading slash OR double leading slash. Fragment routes require outer path /, /98/s OR /98/s/ AND local single-slash fragment. Plain routes strip /98/s prefix. Allowed paths `/, /dashboard, /settings, /settings/security, /p/{id}, /m/{id}, /track/{id}, /reply/{id}, /verify/{id}[/{segment}]`. Reject paths containing .. `internal/googleauth/service.go -> ValidateReturnTo` `internal/googleauth/service.go -> isAllowedAppRoutePath`

### Single-use callback

- Internal OAuthState `{ProviderWorkspaceID:UUID,ProviderConfigurationKey:string,StateHash:string,Purpose:string,WorkspaceID:UUID|null,UserID:UUID|null,AssetSlug:string,ReturnTo:string,PKCEVerifier:string,Nonce:string,BrowserBindingHash:string,CreatedAt:timestamp,ExpiresAt:timestamp,ConsumedAt:timestamp|null}`. VerifiedClaims `{Issuer:string,Subject:string,Email:string,EmailVerified:boolean,HostedDomain:string,Nonce:string}`. `internal/googleauth/store.go -> OAuthState` `internal/googleauth/oidc.go -> VerifiedClaims`
- Start -> generate random state and PKCE verifier (32 bytes each), nonce AND browser binding (24 bytes each). Persist hashes of state and binding, verifier, nonce, purpose, actor/target, return, provider key AND expiry. Request S256 challenge. Set `tautan_google_flow` HttpOnly SameSite Lax cookie scoped to callback, Secure per configuration, lifetime 10 minutes. `internal/googleauth/store.go -> OAuthStateTTL` `internal/googleauth/service.go -> StartFlow` `internal/googleauth/service.go -> SetFlowCookie` `internal/googleauth/oidc.go -> AuthCodeURL`
- Public callback GET `?state=string&code=string` OR provider error query `error:string` -> clear flow cookie -> consume matching state atomically ONLY IF unconsumed AND expiresAt>now -> check browser binding AND provider configuration -> verify code with PKCE, ID token AND nonce. Return 302 to stored route with session cookie on login OR result flags. Invalid/unavailable state without safe return -> /#/?google_auth_error=invalid_state OR google_unavailable. `internal/platform/http/google_auth_handler.go -> HandleCallback` `internal/googleauth/store.go -> ConsumeOAuthState` `internal/googleauth/service.go -> HandleCallback` `internal/googleauth/oidc.go -> ExchangeAndVerify`
- `google_auth_error` maps binding/provider drift -> invalid_state, consent denial -> access_denied, missing code/other provider error/exchange failure -> provider_error, failed claims -> domain_rejected. Require issuer, subject, verified email with exactly one @ AND nonempty halves. List default ui.ac.id. Wildcard accepts any such email. gmail.com match bypasses hosted-domain check. Other matches require nonempty hosted domain matching email domain OR hosted allowlist. `internal/googleauth/service.go -> HandleCallback` `internal/googleauth/oidc.go -> ValidateUIIdentityClaims` `internal/googleauth/oidc.go -> ValidateEmailAndHostedDomain`
- Dashboard -> match issuer AND subject. IF missing THEN validate server domain before account_not_linked. Pick first active membership with googleSignIn enabled, nonsample first then joined_at ASC, workspace ID ASC. Missing OR flag updated after state -> google_unavailable. Validate workspace domain, issue session method google, failure -> account_not_linked. Recheck flag, logout new session on failed/disabled/stale check. `internal/googleauth/service.go -> completeDashboardLogin` `internal/googleauth/store.go -> FindGoogleEnabledMembership`
- Link -> validate workspace domain, require same current user ELSE invalid_state, enabled unchanged flag ELSE google_unavailable, case-insensitive trimmed email equality ELSE identity_mismatch. Store link failure -> already_linked. Success -> google_auth_linked=1. `internal/googleauth/service.go -> completeLinkAccount` `internal/googleauth/service.go -> HandleCallback`
- Public -> validate effective target domain, re-resolve target AND require same workspace and qualifying access. Unavailable target OR feature -> google_unavailable. Create separate visitor session (12h absolute, 4h idle) with hashed random token AND CSRF, `internal/googleauth/store.go -> VisitorSessionDuration` `internal/googleauth/store.go -> VisitorIdleTimeout` recheck feature, refresh email when configured. Revoke new visitor on recheck failure OR email refresh error. Refresh error -> provider_error. `internal/googleauth/service.go -> completePublicVisitor` `internal/googleauth/service.go -> HandleCallback` `internal/platform/http/google_auth_handler.go -> HandleCallback`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/auth/google/status` | public | `none` | `200 GoogleAuthStatus` | `internal/platform/http/server.go -> GET /api/v1/auth/google/status` `internal/platform/http/google_auth_handler.go -> HandleStatus` |
| [REDESIGN_CANDIDATE] `GET /api/v1/auth/google/identity` | session | `none` | `200 GoogleIdentityStatus` | `internal/platform/http/server.go -> GET /api/v1/auth/google/identity` `internal/platform/http/google_auth_handler.go -> HandleIdentity` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/auth/google/identity` | session | `X-CSRF-Token if set` | `200 {linked:false}` | `internal/platform/http/server.go -> DELETE /api/v1/auth/google/identity` `internal/platform/http/google_auth_handler.go -> HandleUnlink` |
| [REDESIGN_CANDIDATE] `POST /api/v1/auth/google/start` | purpose-specific | `googleStartRequest, X-CSRF-Token when linking` | `200 {auth_url}` | `internal/platform/http/server.go -> POST /api/v1/auth/google/start` `internal/platform/http/google_auth_handler.go -> HandleStart` |
| [LOCK] `GET /api/v1/auth/google/callback` | one-use state AND browser binding | `?state, ?code, ?error, flow cookie` | `302 Location` | `internal/platform/http/server.go -> GET /api/v1/auth/google/callback` `internal/platform/http/google_auth_handler.go -> HandleCallback` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleIdentity | 401 `UNAUTHORIZED` — Authentication required | `internal/platform/http/google_auth_handler.go -> HandleIdentity` |
| HandleUnlink | 401 `UNAUTHORIZED` — Authentication required<br>403 `CSRF_ERROR` — Missing or invalid CSRF token<br>503 `UI_SIGN_IN_UNAVAILABLE` — Google sign-in is unavailable<br>500 `UNLINK_FAILED` — Unable to disconnect Google account | `internal/platform/http/google_auth_handler.go -> HandleUnlink` |
| HandleStart | 503 `SERVICE_UNAVAILABLE` — Authentication service temporarily unavailable<br>429 `RATE_LIMITED` — Too many sign-in attempts. Please wait before retrying.<br>403 `INVALID_ORIGIN` — Cross-origin authentication start is not permitted<br>400 `INVALID_REQUEST` — Invalid JSON payload<br>503 `UI_SIGN_IN_UNAVAILABLE` — Google sign-in is currently unavailable for this link. Please contact the link owner.<br>401 `UNAUTHORIZED` — Authentication required<br>403 `CSRF_ERROR` — Missing or invalid CSRF token<br>401 `INVALID_CREDENTIALS` — Enter your current TAUTAN password to link your Google account<br>401 `INVALID_CREDENTIALS` — Current password is incorrect<br>400 `INVALID_RETURN_TO` — Invalid return route<br>400 `GOOGLE_START_FAILED` — Unable to start Google sign-in | `internal/platform/http/google_auth_handler.go -> HandleStart` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `UserGoogleIdentity` `{id:UUID, user_id:UUID, issuer:string, email:string, hosted_domain:string, linked_at:timestamp}` `internal/googleauth/store.go -> UserGoogleIdentity`
- `googleStartRequest` `{purpose:string, asset_slug?:string, return_to:string, password?:string}` `internal/platform/http/google_auth_handler.go -> googleStartRequest`

## Owner decisions

- [LEGACY_QUIRK] Same-host Origin fallback ignores scheme. Confirm compatibility requirements before tightening. `internal/platform/http/google_auth_handler.go -> validateStartOrigin`

## Acceptance scenarios

- [LOCK] [IDENTITY-GOOGLE-001](../fixtures/identity-google.json) · Default destination · `internal/googleauth/service.go -> ValidateReturnTo`
  - Given `{}`
  - When `{"raw":""}`
  - Then `success` · result `{"returnTo":"/#/dashboard"}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-002](../fixtures/identity-google.json) · External return denied · `internal/googleauth/service.go -> ValidateReturnTo`
  - Given `{}`
  - When `{"raw":"//example.invalid"}`
  - Then `ErrInvalidReturnTo` · result `{"accepted":false}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-003](../fixtures/identity-google.json) · Attempt limit reached · `internal/platform/http/google_auth_handler.go -> HandleStart`
  - Given `{"limiter":true,"startsThisMinute":20}`
  - When `{"purpose":"dashboard_login"}`
  - Then `429` · result `{"code":"RATE_LIMITED"}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-004](../fixtures/identity-google.json) · No linking principal · `internal/platform/http/google_auth_handler.go -> HandleStart`
  - Given `{"configured":true,"session":false}`
  - When `{"purpose":"link_account"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-005](../fixtures/identity-google.json) · Consumer domain exemption · `internal/googleauth/oidc.go -> ValidateEmailAndHostedDomain`
  - Given `{"allowed":"gmail.com"}`
  - When `{"email":"demo@gmail.com","hd":""}`
  - Then `success` · result `{"accepted":true}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-006](../fixtures/identity-google.json) · Hosted claim required · `internal/googleauth/oidc.go -> ValidateEmailAndHostedDomain`
  - Given `{"allowed":"example.invalid"}`
  - When `{"email":"demo@example.invalid","hd":""}`
  - Then `ErrDomainRejected` · result `{"accepted":false}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-007](../fixtures/identity-google.json) · Account mismatch · `internal/googleauth/service.go -> completeLinkAccount`
  - Given `{"sameActor":true,"flagValid":true}`
  - When `{"emailMatches":false}`
  - Then `302` · result `{"google_auth_error":"identity_mismatch"}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-008](../fixtures/identity-google.json) · Expiry boundary · `internal/googleauth/store.go -> ConsumeOAuthState`
  - Given `{"expiresAt":"2030-01-01T00:00:00Z","consumed":false}`
  - When `{"now":"2030-01-01T00:00:00Z"}`
  - Then `error` · result `{"consumed":false}` · effects `[]`
- [LOCK] [IDENTITY-GOOGLE-009](../fixtures/identity-google.json) · Malformed JSON at POST /api/v1/auth/google/start · `internal/platform/http/google_auth_handler.go -> HandleStart`
  - Given `{"access":"authorized","pathParameters":"valid"}`
  - When `{"operation":"POST /api/v1/auth/google/start","rawBody":"{"}`
  - Then `400` · result `{"code":"INVALID_REQUEST"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 341-384 | API schema · `/api/v1/auth/google/status`, `/api/v1/auth/google/identity`, `/api/v1/auth/google/start` |
| `internal/googleauth/oidc.go` | Primary 1-260 | Domain rules · `OIDCConfig`, `VerifiedClaims`, `Provider` |
| `internal/googleauth/service.go` | Primary 1-73, 234-880 | Domain rules · `visitorContextKeyType`, `WithVisitorSession`, `GetVisitorSessionFromContext` |
| `internal/googleauth/service_test.go` | Primary 1-440 | Go checks · `TestOIDCClientAndClaimsValidation`, `TestDashboardCallbackKeepsSelectedWorkspaceProvider`, `TestServiceStartCallbackAndReturnToValidation` |
| `internal/googleauth/sqlstore_integration_test.go` | Primary 1-91 | Go checks · `TestSQLStoreIntegration` |
| `internal/googleauth/store.go` | Primary 1-56, 83-205, 267-397, 450-463 | Persistence · `OAuthState`, `UserGoogleIdentity`, `GoogleMembershipMatch` |
| `internal/platform/http/google_auth_handler.go` | Primary 115-364, 422-436 | HTTP handling · `GoogleAuthHandler`, `GoogleAuthHandler.SetMemberProfiles`, `NewGoogleAuthHandler` |
| `internal/platform/http/google_auth_test.go` | Primary 1-383 | Go checks · `TestGoogleUIEndToEndHTTPFlows`, `testMockOIDC`, `startTestMockOIDC` |
| `internal/platform/http/server.go` | Primary 233-238 | HTTP handling · `GET /api/v1/auth/google/status`, `GET /api/v1/auth/google/identity`, `DELETE /api/v1/auth/google/identity` |
| `migrations/000010_google_ui_sign_in.up.sql` | Primary 1-35 | Schema change · `workspace_features`, `sessions`, `user_google_identities` |
| `migrations/000016_google_auth_domain_and_random_svg.up.sql` | Primary 1-6 | Schema change · `workspaces` |
| `web/src/lib/google-auth-api.ts` | Primary 1-28 | Client API · `GoogleAuthStatus`, `GoogleIdentityStatus`, `GoogleVisitorSession` |
| `web/tests/backend/google-ui-signin-docker.spec.ts` | Primary 1-160 | Browser scenarios · google ui signin docker spec |
| `web/src/components/google-sign-in-button.tsx` | Context (identity-google-settings) 1-190 | User actions · `googleAuthErrorDetails`, `GoogleMark`, `GoogleSignInButtonProps` |

# Password change, revocation and idle lock

Access & workspaces · stage 0 · 20 files · 2788 LOC (1496 primary) · 2 primary HTTP routes · 0 table declarations · 2 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [identity-sessions](identity-sessions.md)

## Purpose and actors

- [LOCK] Any signed-in operator may change their own password, end their other sessions or lock an unattended screen. No workspace administrator permission required. Local auto-lock is opt-in. `internal/platform/http/server.go -> RequireAuth` `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword` `internal/platform/http/auth_handler.go -> AuthHandler.HandleRevokeSessions` `web/src/components/idle-lock.tsx -> DEFAULT_IDLE_LOCK_ENABLED`

## HTTP contract [LOCK]

Both routes require an authenticated operator (401 UNAUTHORIZED otherwise) and matching `X-CSRF-Token` when the session has a CSRF value (403 CSRF_ERROR otherwise). No target user parameter. Errors `{code:string,message:string,request_id:string,field_errors?:map<string,string>}`. [System contract §§4–5](../SYSTEM_CONTRACT.md) · `internal/platform/http/server.go -> RequireAuth`

| Method | Request -> success | Other failures | Evidence |
|---|---|---|---|
| POST /api/v1/auth/change-password | Required JSON `{old_password:string,new_password:string}`, both nonempty, raw new password ≥8 bytes, no explicit maximum in handler. 200 `{status:"ok",message:"Password updated successfully"}` | 400 INVALID_REQUEST malformed or wrong type, 400 VALIDATION_ERROR empty/missing/null field, 503 RATE_LIMITER_UNAVAILABLE limiter error, 429 RATE_LIMITED quota, 400 INVALID_CREDENTIALS wrong OR stale old password, 422 PASSWORD_UPDATE_FAILED other failure including short new password, credential read, hashing or storage | `internal/platform/http/auth_handler.go -> ChangePasswordRequest` `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword` `internal/identity/service.go -> Service.ChangePassword` |
| POST /api/v1/auth/revoke-sessions | No body -> 200 `{status:"ok",revoked_sessions:int}`, count can be zero | 500 REVOKE_FAILED store error | `internal/platform/http/auth_handler.go -> AuthHandler.HandleRevokeSessions` `internal/identity/service.go -> Service.RevokeOtherSessions` |

## Credential transitions and races

- [LOCK] Current session excluded by SHA-256 hex of cookie text. Revocation affects all other unrevoked sessions for that user, across workspaces, including expired rows. Return count of changed rows. `internal/identity/session.go -> HashToken` `internal/identity/service.go -> Service.RevokeOtherSessions` `internal/platform/http/auth_handler_test.go -> TestAuthHandler_RevokeSessions` · [Storage contract](identity-sessions.md#password-change-and-revocation-storage)
- [LOCK] Password update sequence · `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword` `internal/identity/service.go -> Service.ChangePassword` `internal/identity/password.go -> HashPassword` `internal/identity/identity_test.go -> TestChangePasswordAndRevokeSessions` · [Atomic update](identity-sessions.md#password-change-and-revocation-storage)

```text
authenticate -> decode -> reject empty strings
IF limiter installed -> allow up to 5 requests/user/minute under change_pwd:<user UUID>
IF byteLength(new_password) < 8 -> reject before verifying old password
read current hash -> require bcrypt match with old_password
compute new bcrypt hash, cost 12
atomically compare previous hash, replace, revoke all other sessions
IF concurrent write changed hash -> invalid credentials, rollback
ELSE commit OR rollback on storage failure
```

- [LOCK] Separate password reauthentication requires current active user AND readable matching credential. Collapse missing, inactive, lookup failure and mismatch to ErrInvalidPassword. `internal/identity/service.go -> Service.VerifyCurrentPassword` `internal/identity/backup_reauthentication_test.go -> TestBackupReauthenticationAndLoginCredentialReplacement`
- [REDESIGN_CANDIDATE] Internal password set accepts user UUID and ≥8-byte raw string, hashes then updates. Workspace-scoped variant requires workspace UUID AND support for workspace-aware persistence or returns `workspace password reset unavailable`. Separate commands revoke all for user or Google sessions for workspace and return integer counts. `internal/identity/service.go -> Service.SetPassword` `internal/identity/service.go -> Service.SetWorkspacePassword` `internal/identity/service.go -> Service.RevokeAllUserSessions` `internal/identity/service.go -> Service.RevokeWorkspaceGoogleSessions`

## Security screen and idle policy

- [LOCK] `#/settings/security` -> current, new and confirm inputs. Separate current visibility toggle, shared new/confirm toggle. Show mismatch IF confirm nonempty AND raw values differ. Enable Save ONLY IF old present AND trimmed new ≥8 JS code units AND raw new equals confirm AND idle. Send old unchanged and new trimmed. Success -> toast + clear all. INVALID_CREDENTIALS -> inline current error, focus field, clear error on edit. Other errors -> toast. `web/src/views/settings/tab-security.tsx -> SecuritySettings` `web/src/views/settings/tab-security.tsx -> submitPassword` `web/src/lib/go-api.ts -> changeGoUserPassword` `web/tests/backend/ui-ux-2611.spec.ts -> Lock Now`
- [LOCK] Auto-lock toggle default false. Show timeout selectors ONLY IF enabled. Admin seconds 300/600/900(default)/1800/3600. Public pages 15/30(default)/60/120/300. Manual Lock Now available even when disabled. `web/src/views/settings/tab-security.tsx -> SecuritySettings` `web/src/components/idle-lock.tsx -> DEFAULT_IDLE_LOCK_ENABLED`
- [LOCK] Local storage keys under `tautan-ui:` are `idle-lock-enabled` JSON boolean, `admin-idle-timeout` and `pages-idle-timeout` JSON seconds. IF no admin key, accept numeric legacy `idle-lock-timeout` ONLY IF >60. Admin writes both keys. Storage errors fall back to defaults on read, writes best effort. `tautan-session:is-locked` exact string "true" restores lock. `web/src/components/idle-lock.tsx -> IdleLockProvider`
- [LOCK] On load, hash change or history pop, select pages IF hash matches `^#?/?(p|m|rep|verify|r)(/|$)` OR path matches `^/?(p|m|rep|verify|r)(/|$)`. Else admin including detection errors. `web/src/lib/idle-timer.ts -> detectIdleScope` `web/src/components/idle-lock.tsx -> IdleLockProvider`
- [LOCK] Timer and storage transitions · `web/src/components/idle-lock.tsx -> IdleLockProvider` `web/src/components/idle-lock.tsx -> lockNow` `web/src/components/idle-lock.tsx -> unlock`

```text
run timer ONLY IF enabled AND NOT locked AND currentUserId exists
mousemove/mousedown/keydown/touchstart/scroll after >500ms throttle -> reset activity, hide warning
each second -> remaining = scopeTimeout − floor((nowMs − lastActivityMs) / 1000)
IF remaining <= 0 -> lock
ELSE IF remaining <= (admin ? 30 : 10) -> show countdown and activity hint
ELSE hide warning
lock -> clear warning, persist lock, unless demo attempt logout asynchronously
unlock -> remove lock, clear warning, reset activity
other tab changes lock key -> mirror exact true, clear warning and reset activity IF unlocked
```

## Critical flows

- [LOCK] Locked AND current user -> full-screen overlay with identity, required revealable account password, Unlock disabled while busy OR empty. Login with displayed account email and password -> success toast, clear lock, stay on page. INVALID_CREDENTIALS -> wrong password, 429 -> retry later, other failures -> generic error. Keep overlay on failure. `web/src/components/idle-lock.tsx -> LockScreenOverlay` `web/src/components/idle-lock.tsx -> handleUnlock` `web/tests/backend/ui-ux-2611.spec.ts -> Unlock session`
- [LOCK] Sign out instead -> attempt logout, clear lock and current user even on failure, route to `#/dashboard` and reload. Logout clears local CSRF and recovery actor even if remote call fails. `web/src/components/idle-lock.tsx -> handleSignOut` `web/src/lib/go-api.ts -> logoutGoUser`

## Owner decisions

- [LEGACY_QUIRK] Unlock starts ordinary login without workspace_id. A multi-workspace user can receive the default membership instead of the displayed workspace. `web/src/components/idle-lock.tsx -> handleUnlock` `web/src/lib/go-api.ts -> loginGoUser` `internal/identity/service.go -> Service.Authenticate`
- [LEGACY_QUIRK] Password UI trims the new value and checks JS length, while server hashes raw bytes. `web/src/views/settings/tab-security.tsx -> submitPassword` `internal/identity/service.go -> Service.ChangePassword`
- [LEGACY_QUIRK] A failed logout leaves the visual lock in place without confirming server revocation. `web/src/components/idle-lock.tsx -> lockNow`
- [LEGACY_QUIRK] Timer helpers coerce and default zero values while the provider trusts parsed new keys. `web/src/lib/idle-timer.ts -> getStoredAdminTimeout` `web/src/lib/idle-timer.ts -> getStoredPagesTimeout` `web/src/components/idle-lock.tsx -> IdleLockProvider`

## Acceptance scenarios

- [LOCK] [IDENTITY-SESSION-CONTROLS-001](../fixtures/identity-session-controls.json) · Authentication required before decoding · `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword`
  - Given `{"authenticated":false}`
  - When `{}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-002](../fixtures/identity-session-controls.json) · Null current password is treated as empty · `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword`
  - Given `{"authenticated":true,"csrf":"match","limiter":"allow"}`
  - When `{"old_password":null,"new_password":"abcdefgh"}`
  - Then `400` · result `{"code":"VALIDATION_ERROR"}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-003](../fixtures/identity-session-controls.json) · Short new password fails before checking a wrong current password · `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword`
  - Given `{"authenticated":true,"csrf":"match","limiter":"allow","old_matches":false}`
  - When `{"old_password":"x","new_password":"1234567"}`
  - Then `422` · result `{"code":"PASSWORD_UPDATE_FAILED"}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-004](../fixtures/identity-session-controls.json) · Eight bytes accepted and current session retained · `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword`
  - Given `{"authenticated":true,"csrf":"match","limiter":"allow","old_matches":true,"other_sessions":2}`
  - When `{"old_password":"synthetic","new_password":"abcdefgh"}`
  - Then `200` · result `{"status":"ok","message":"Password updated successfully"}` · effects `["replace password hash","revoke 2 other sessions"]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-005](../fixtures/identity-session-controls.json) · Wrong current password prevents mutation · `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword`
  - Given `{"authenticated":true,"csrf":"match","limiter":"allow","old_matches":false}`
  - When `{"old_password":"mismatch","new_password":"abcdefgh"}`
  - Then `400` · result `{"code":"INVALID_CREDENTIALS"}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-006](../fixtures/identity-session-controls.json) · Sixth attempt within one minute exceeds per-user quota · `internal/platform/http/auth_handler.go -> AuthHandler.HandleChangePassword`
  - Given `{"authenticated":true,"csrf":"match","attempts_previous_minute":5,"limiter":true}`
  - When `{"old_password":"x","new_password":"abcdefgh"}`
  - Then `429` · result `{"code":"RATE_LIMITED"}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-007](../fixtures/identity-session-controls.json) · Repeated revocation is safe · `internal/platform/http/auth_handler.go -> AuthHandler.HandleRevokeSessions`
  - Given `{"authenticated":true,"csrf":"match","limiter":"allow","other_unrevoked_sessions":0}`
  - When `{"method":"POST","path":"/api/v1/auth/revoke-sessions"}`
  - Then `200` · result `{"status":"ok","revoked_sessions":0}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-008](../fixtures/identity-session-controls.json) · Public route segment selects pages · `web/src/lib/idle-timer.ts -> detectIdleScope`
  - Given `{}`
  - When `{"hash":"#/verify/sample","path":"/"}`
  - Then `pages` · result `{"scope":"pages"}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-009](../fixtures/identity-session-controls.json) · Legacy value equal to 60 is ignored · `web/src/components/idle-lock.tsx -> IdleLockProvider`
  - Given `{"admin_key":null}`
  - When `{"legacy":60}`
  - Then `default` · result `{"admin_timeout_seconds":900}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-010](../fixtures/identity-session-controls.json) · Exact pages warning threshold shows countdown · `web/src/components/idle-lock.tsx -> IdleLockProvider`
  - Given `{"enabled":true,"currentUserId":"test","scope":"pages","timeout":30,"locked":false}`
  - When `{"idle_ms":20000}`
  - Then `warning` · result `{"remaining_seconds":10}` · effects `[]`
- [LOCK] [IDENTITY-SESSION-CONTROLS-011](../fixtures/identity-session-controls.json) · Timeout locks the screen even if logout fails · `web/src/components/idle-lock.tsx -> IdleLockProvider`
  - Given `{"enabled":true,"currentUserId":"test","scope":"admin","timeout":300,"locked":false,"demo":false,"logout":"fails"}`
  - When `{"idle_ms":300000}`
  - Then `locked` · result `{"locked":true}` · effects `["write local lock","attempt logout"]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/identity/backup_reauthentication_test.go` | Primary 1-50 | Go checks · `TestBackupReauthenticationAndLoginCredentialReplacement`, `credentialSwapStore`, `credentialSwapStore.CreateSession` |
| `internal/identity/dummy_hash_test.go` | Primary 1-15 | Go checks · `TestDummyPasswordHashMatchesRealCost` |
| `internal/identity/password.go` | Primary 1-28 | Domain rules · `HashPassword`, `CheckPassword`, `BcryptCost` |
| `internal/platform/http/auth_handler_test.go` | Primary 1-360 | Go checks · `TestAuthHandler_ChangePassword`, `TestAuthHandler_ChangePassword_RateLimited`, `TestAuthHandler_RevokeSessions` |
| `internal/platform/http/server.go` | Primary 228-229 · Context (identity-sessions) 224-227, 230-232 | HTTP handling · `POST /api/v1/auth/change-password`, `POST /api/v1/auth/revoke-sessions`, `POST /api/v1/auth/login` |
| `web/src/components/idle-lock.tsx` | Primary 1-418 | Screen · `IdleLockScope`, `IdleLockContextType`, `DEFAULT_IDLE_LOCK_ENABLED` |
| `web/src/lib/go-api.ts` | Primary 15-28, 1054-1112, 1903-1911 | Client API · `BackendProfile`, `checkBootstrapNeeded`, `loginGoUser` |
| `web/src/lib/idle-timer.ts` | Primary 1-43 | Client rules · `IdleLockScope`, `DEFAULT_ADMIN_IDLE_SECONDS`, `DEFAULT_PAGES_IDLE_SECONDS` |
| `web/src/views/settings/tab-security.tsx` | Primary 1-24, 55-161, 241-313 | Screen / User actions · `SecuritySettings`, `submitPassword` |
| `web/tests/backend/audit-ui-1202.spec.ts` | Primary 74-94, 162-201 | Browser scenarios · `empty sign-in identifies both fields without posting`, `resending a pending invitation sends one replacement and retires the old link`, `messagesForInvitee` |
| `web/tests/backend/audit-ui-2611.spec.ts` | Primary 115-148, 242-292 | Browser scenarios · `#003 #009 sign-in preserves a deep link and canonicalizes Field Staff routes`, `#036 staff invitation uses English email and announces confirmation errors`, `match` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 1-67 | Browser scenarios · `server setup, sign out, and login use the real backend without demo data`, `admin`, `appOrigin` |
| `web/tests/backend/ui-ux-2611.spec.ts` | Primary 72-85 | Browser scenarios · `#006 lock screen gives password-specific feedback and unlocks to the same page` |
| `web/tests/idle-and-dataset.test.ts` | Primary 1-47 | Client checks · `IDLE-01: detectIdleScope distinguishes admin workspace from public pages`, `IDLE-02: default idle timeout values are separated correctly`, `IDLE-03: stored timeout fallback preserves 15m admin and 30s pages` |
| `web/tests/idle-lock-guard.test.ts` | Primary 1-20 | Client checks · `IDLE-01: auto-lock on idle is opt-in (off by default)`, `IDLE-02: settings copy states the default is disabled`, `source` |
| `internal/identity/identity_test.go` | Context (identity-sessions) 1-404 | Go checks · `TestPasswordHashing`, `TestPasswordMinLength`, `TestTokenGenerationAndHashing` |
| `internal/identity/service.go` | Context (identity-sessions) 1-415 | Domain rules · `Service`, `NewService`, `Service.Authenticate` |
| `internal/identity/session.go` | Context (identity-sessions) 1-70 | Domain rules · `GenerateRandomToken`, `HashToken`, `SetSessionCookie` |
| `internal/identity/user.go` | Context (identity-sessions) 1-70 | Domain rules · `User`, `PasswordCredential`, `Session` |
| `internal/platform/http/auth_handler.go` | Context (identity-sessions) 1-326 | HTTP handling · `AuthHandler`, `NewAuthHandler`, `AuthHandler.SetRateLimiter` |

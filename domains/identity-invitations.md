# Staff invitations and activation

Access & workspaces · stage 0 · 15 files · 2609 LOC (1600 primary) · 6 primary HTTP routes · 2 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-users](workspace-users.md)

## Behavior and critical flows [LOCK]

- PermUsers -> enter email containing @, optional role defaulting to content editor and optional project UUIDs. Verify delegation and projects. Create -> expiry = now + 24 h -> return invitation and delivery. `internal/workspace/service.go -> createStaffInvitation` `internal/workspace/invitation_security.go -> authorizeInvitation` `internal/platform/http/workspace_handler.go -> HandleCreateInvitation`
- List unaccepted invitations with expiry strictly after now. Resend requires pending original, replacement support and a delivery queue. Persist the replacement with its delivery and retire the prior invitation atomically. Revoke -> status=ok. `internal/workspace/admin.go -> ListPendingInvitations` `internal/workspace/service.go -> ResendInvitation` `internal/workspace/admin.go -> ReplacePendingInvitation` `internal/workspace/admin.go -> createInvitation` `internal/platform/http/workspace_handler.go -> HandleRevokeInvitation`
- Public token -> PublicInvitationDTO -> activation form -> submit nonblank name and password >=8 bytes. Existing account requires fresh active-account proof. Reject reused or expired invitation. Accept -> return user profile with session. `internal/workspace/service.go -> GetInvitation` `web/src/views/activate-invite.tsx -> ActivateInviteView` `internal/workspace/service.go -> AcceptInvitation` `internal/identity/invitation.go -> VerifyInvitationAccount` `internal/platform/http/workspace_handler.go -> HandleAcceptPublicInvitation`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/invitations` | session + PermUsers | — | 200 {invitations} | `internal/platform/http/server.go -> GET /api/v1/workspace/invitations` `internal/platform/http/workspace_handler.go -> HandleListInvitations` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/invitations` | session + PermUsers | CreateInvitationRequest | 201 {email, role_id} | `internal/platform/http/server.go -> POST /api/v1/workspace/invitations` `internal/platform/http/workspace_handler.go -> HandleCreateInvitation` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/invitations/{id}/resend` | session + PermUsers | — | 201 {invitation, delivery} | `internal/platform/http/server.go -> POST /api/v1/workspace/invitations/{id}/resend` `internal/platform/http/workspace_handler.go -> HandleResendInvitation` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/workspace/invitations/{id}` | session + PermUsers | — | 200 {status} | `internal/platform/http/server.go -> DELETE /api/v1/workspace/invitations/{id}` `internal/platform/http/workspace_handler.go -> HandleRevokeInvitation` |
| [LOCK] `GET /api/v1/public/invitations/{token}` | route policy | — | 200 dto | `internal/platform/http/server.go -> GET /api/v1/public/invitations/{token}` `internal/platform/http/workspace_handler.go -> HandleGetPublicInvitation` |
| [LOCK] `POST /api/v1/public/invitations/{token}/accept` | route policy | AcceptInvitationRequest | 200 {csrf_token, user} | `internal/platform/http/server.go -> POST /api/v1/public/invitations/{token}/accept` `internal/platform/http/workspace_handler.go -> HandleAcceptPublicInvitation` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| HandleListInvitations | 401 `UNAUTHORIZED` — Authentication required<br>403 `FORBIDDEN` — Insufficient permissions<br>500 `INTERNAL_ERROR` — Failed to list invitations | `internal/platform/http/workspace_handler.go -> HandleListInvitations` |
| HandleCreateInvitation | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_REQUEST` — Invalid JSON body<br>403 `FORBIDDEN` — Insufficient permissions to invite staff<br>400 `INVALID_INVITATION` — invalid invitation | `internal/platform/http/workspace_handler.go -> HandleCreateInvitation` |
| HandleResendInvitation | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid invitation ID<br>403 `FORBIDDEN` — Insufficient permissions to resend the invitation<br>409 `INVITATION_NOT_PENDING` — This invitation is no longer pending. Refresh to see the current invitations.<br>503 `INVITATION_RESEND_UNAVAILABLE` — Could not queue the invitation. Try again later. | `internal/platform/http/workspace_handler.go -> HandleResendInvitation` |
| HandleRevokeInvitation | 401 `UNAUTHORIZED` — Authentication required<br>400 `INVALID_ID` — Invalid invitation ID<br>403 `FORBIDDEN` — Insufficient permissions<br>400 `REVOKE_FAILED` — revoke failed | `internal/platform/http/workspace_handler.go -> HandleRevokeInvitation` |
| HandleGetPublicInvitation | 400 `INVALID_TOKEN` — Invitation token is required<br>404 `INVITATION_NOT_FOUND` — invitation not found<br>503 `SERVICE_UNAVAILABLE` — Invitation service unavailable | `internal/platform/http/workspace_handler.go -> HandleGetPublicInvitation` |
| HandleAcceptPublicInvitation | 503 `SERVICE_UNAVAILABLE` — Invitation service unavailable<br>429 `RATE_LIMITED` — Wait before trying again<br>400 `INVALID_TOKEN` — Invitation token is required<br>400 `INVALID_REQUEST` — Invalid JSON payload<br>500 `INTERNAL_ERROR` — Identity service is uninitialized<br>401 `INVITATION_AUTH_REQUIRED` — invitation auth required<br>400 `ACCEPT_FAILED` — accept failed | `internal/platform/http/workspace_handler.go -> HandleAcceptPublicInvitation` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `CreateInvitationRequest` `{email:string, role_id:string, project_ids?:UUID[]}` `internal/platform/http/workspace_handler.go -> CreateInvitationRequest`
- `AcceptInvitationRequest` `{name:string, password:string}` `internal/platform/http/workspace_handler.go -> AcceptInvitationRequest`
- `Invitation` `{delivery?:string, id:UUID, workspace_id:UUID, workspace_name?:string, email:string, role_id:string, role_name?:string, project_ids?:UUID[], invited_by:UUID, invited_by_name?:string, expires_at:timestamp, accepted_at?:timestamp or null, created_at:timestamp}` `internal/workspace/workspace.go -> Invitation`
- `PublicInvitationDTO` `{existing_account:boolean, valid:boolean, email:string, workspace_name:string, role_name:string, expires_at:timestamp}` `internal/workspace/workspace.go -> PublicInvitationDTO`

## Owner decisions

- [LEGACY_QUIRK] At exact expiry pending lists exclude the invitation but direct retrieval tests strictly before now. `internal/workspace/admin.go -> ListPendingInvitations` `internal/workspace/service.go -> GetInvitation`

## Acceptance scenarios

- [LOCK] [IDENTITY-INVITATIONS-001](../fixtures/identity-invitations.json) · Issue one day invitation · `internal/workspace/service.go -> createStaffInvitation`
  - Given `{"permission":"PermUsers","permittedRole":true}`
  - When `{"email":"staff@example.test"}`
  - Then `created` · result `{"lifetimeHours":24}` · effects `["Persist invitation"]`
- [LOCK] [IDENTITY-INVITATIONS-002](../fixtures/identity-invitations.json) · Invalid email · `internal/workspace/service.go -> createStaffInvitation`
  - Given `{"permission":"PermUsers"}`
  - When `{"email":"invalid"}`
  - Then `reject` · result `{"message":"a valid email address is required"}` · effects `[]`
- [LOCK] [IDENTITY-INVITATIONS-003](../fixtures/identity-invitations.json) · Missing delegation · `internal/workspace/service.go -> ResendInvitation`
  - Given `{"permission":"none"}`
  - When `{"action":"resend"}`
  - Then `ErrForbidden` · result `{"changed":false}` · effects `[]`
- [LOCK] [IDENTITY-INVITATIONS-004](../fixtures/identity-invitations.json) · Minimum password length · `internal/workspace/service.go -> AcceptInvitation`
  - Given `{"tokenState":"pending"}`
  - When `{"name":"Example","passwordBytes":7}`
  - Then `reject` · result `{"message":"password must be at least 8 characters long"}` · effects `[]`
- [LOCK] [IDENTITY-INVITATIONS-005](../fixtures/identity-invitations.json) · Consumed invitation · `internal/workspace/admin.go -> AcceptInvitation`
  - Given `{"accepted":true}`
  - When `{"action":"accept"}`
  - Then `reject` · result `{"message":"invitation has already been accepted"}` · effects `[]`
- [LOCK] [IDENTITY-INVITATIONS-006](../fixtures/identity-invitations.json) · Missing authenticated principal at GET /api/v1/workspace/invitations · `internal/platform/http/workspace_handler.go -> HandleListInvitations`
  - Given `{"session":false}`
  - When `{"operation":"GET /api/v1/workspace/invitations"}`
  - Then `401` · result `{"code":"UNAUTHORIZED"}` · effects `[]`
- [LOCK] [IDENTITY-INVITATIONS-007](../fixtures/identity-invitations.json) · Malformed JSON at POST /api/v1/workspace/invitations · `internal/platform/http/workspace_handler.go -> HandleCreateInvitation`
  - Given `{"access":"authorized","pathParameters":"valid"}`
  - When `{"operation":"POST /api/v1/workspace/invitations","rawBody":"{"}`
  - Then `400` · result `{"code":"INVALID_REQUEST"}` · effects `[]`
- [LOCK] [IDENTITY-INVITATIONS-008](../fixtures/identity-invitations.json) · Malformed identifier at POST /api/v1/workspace/invitations/{id}/resend · `internal/platform/http/workspace_handler.go -> HandleResendInvitation`
  - Given `{"access":"authorized"}`
  - When `{"operation":"POST /api/v1/workspace/invitations/{id}/resend","id":"not-a-uuid"}`
  - Then `400` · result `{"code":"INVALID_ID"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/identity/invitation.go` | Primary 1-47 | Domain rules · `Service.VerifyInvitationAccount`, `Service.InvitationAccountExists`, `Service.JoinInvitedMemoryUser` |
| `internal/platform/http/server.go` | Primary 274-283 | HTTP handling · `GET /api/v1/workspace/invitations`, `POST /api/v1/workspace/invitations`, `POST /api/v1/workspace/invitations/{id}/resend` |
| `internal/platform/http/workspace_handler.go` | Primary 817-1048 | HTTP handling · `CreateInvitationRequest`, `AcceptInvitationRequest`, `WorkspaceHandler.HandleCreateInvitation` |
| `internal/platform/http/workspace_handler_test.go` | Primary 609-742 | Go checks · `TestWorkspaceHandler_InvitationsFlow` |
| `internal/workspace/admin.go` | Primary 1160-1576 | Domain rules · `MemoryStore.CreateInvitation`, `MemoryStore.GetInvitationByTokenHash`, `MemoryStore.ListPendingInvitations` |
| `internal/workspace/invitation_resend_integration_test.go` | Primary 1-76 | Go checks · `TestAuditUIInvitationResendReplacesOnlyOnce`, `result` |
| `internal/workspace/invitation_security.go` | Primary 1-67 | Domain rules · `InvitationProof`, `authorizeInvitation` |
| `internal/workspace/service.go` | Primary 938-1213 | Domain rules · `hashInvitationToken`, `Service.InviteStaff`, `Service.ResendInvitation` |
| `internal/workspace/workspace.go` | Primary 123-149 | Domain rules · `Invitation`, `PublicInvitationDTO` |
| `migrations/000001_initial_schema.up.sql` | Primary 541-557, 1115-1132 | Schema change · `invitations`, `workspace_invitations` |
| `web/src/views/activate-invite.tsx` | Primary 1-248 | Screen · `PublicInvitationDTO`, `ActivateInviteView`, `handleSubmit` |
| `web/tests/backend/audit-invitations.spec.ts` | Primary 1-31 | Browser scenarios · `invitation queues delivery without exposing a bearer link to its creator`, `existing invitation accounts are asked for their current password`, `response` |
| `internal/identity/user.go` | Context (identity-sessions) 1-70 | Domain rules · `User`, `PasswordCredential`, `Session` |
| `web/src/lib/go-api.ts` | Context (workspace-users) 430-447, 489-501, 1644-1706 | Client API · `BackendUser`, `mapBackendUser`, `createGoWorkspaceUser` |
| `web/src/views/settings/tab-users.tsx` | Context (workspace-users) 1-845 | Screen · `UsersSettings`, `randomIndex`, `generateSecurePassword` |

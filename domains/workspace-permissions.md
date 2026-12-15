# Workspace permission and project boundaries

Access & workspaces · stage 0 · 20 files · 2649 LOC (2107 primary) · 0 primary HTTP routes · 0 table declarations · 0 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [identity-sessions](identity-sessions.md)

## Behavior and critical flows [LOCK]

- Operator -> resolve active membership and its permission set in this workspace. IF super_admin THEN permit any action ELSE compare each assigned permission case-insensitively. The separate stored permission map tests the exact key. `internal/workspace/policy.go -> HasPermission` `internal/platform/authz/sql_authz.go -> Has` `internal/platform/authz/sql_authz.go -> LoadSQLMemberAccess`
- IF role is admin OR super_admin THEN all workspace projects ELSE require the target project in assigned IDs. NEVER infer administrator scope from the ability to manage users. `internal/workspace/policy.go -> CanAccessProject` `internal/platform/http/submission_handler_test.go -> TestCustomRoleAdminProjectBypassForbidden`
- Demote -> count super administrators first -> reject count <= 1. A concurrent pair of demotions must leave one administrator. `internal/workspace/policy.go -> ValidateAdminDemotion` `internal/workspace/audit_security_test.go -> TestAuditConcurrentLastAdminDemotionsKeepOne`
- Operator selects a preset -> resolve permissions -> surface dependency issues. Missing principal or role has explicit unavailable states. `web/src/lib/role-presets.ts -> applyRolePresets` `web/src/lib/role-presets.ts -> checkRoleDependencyIssues` `web/src/lib/access-identity.ts -> unavailableRole`

## Owner decisions

- [LEGACY_QUIRK] Unknown role lookup in the built-in policy returns the responses grant. Review fallback separately from membership resolution. `internal/workspace/policy.go -> PermissionsForRole`

## Acceptance scenarios

- [LOCK] [WORKSPACE-PERMISSIONS-001](../fixtures/workspace-permissions.json) · Administrator project access · `internal/workspace/policy.go -> CanAccessProject`
  - Given `{"role":"admin","assigned":[]}`
  - When `{"project":"P"}`
  - Then `allow` · result `{"allowed":true}` · effects `[]`
- [LOCK] [WORKSPACE-PERMISSIONS-002](../fixtures/workspace-permissions.json) · Scoped project membership · `internal/workspace/policy.go -> CanAccessProject`
  - Given `{"role":"custom","assigned":["P"]}`
  - When `{"project":"P"}`
  - Then `allow` · result `{"allowed":true}` · effects `[]`
- [LOCK] [WORKSPACE-PERMISSIONS-003](../fixtures/workspace-permissions.json) · Scope does not follow role privileges · `internal/workspace/policy.go -> CanAccessProject`
  - Given `{"role":"custom","assigned":["Q"]}`
  - When `{"project":"P"}`
  - Then `deny` · result `{"allowed":false}` · effects `[]`
- [LOCK] [WORKSPACE-PERMISSIONS-004](../fixtures/workspace-permissions.json) · Case-folded permission · `internal/workspace/policy.go -> HasPermission`
  - Given `{"permissions":["edit"]}`
  - When `{"permission":"EDIT"}`
  - Then `allow` · result `{"allowed":true}` · effects `[]`
- [LOCK] [WORKSPACE-PERMISSIONS-005](../fixtures/workspace-permissions.json) · Protect last administrator · `internal/workspace/policy.go -> ValidateAdminDemotion`
  - Given `{"totalSuperAdmins":1}`
  - When `{"action":"demote"}`
  - Then `ErrLastAdminRemove` · result `{"permitted":false}` · effects `[]`
- [LOCK] [WORKSPACE-PERMISSIONS-006](../fixtures/workspace-permissions.json) · Second administrator remains · `internal/workspace/policy.go -> ValidateAdminDemotion`
  - Given `{"totalSuperAdmins":2}`
  - When `{"action":"demote"}`
  - Then `allow` · result `{"permitted":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `internal/platform/authz/sql_authz.go` | Primary 1-94 | Domain rules · `SQLRowQueryer`, `SQLQueryer`, `SQLMemberAccess` |
| `internal/platform/authz/sql_authz_test.go` | Primary 1-99 | Go checks · `TestIsServerSuperAdminExcludesSampleWorkspaces`, `TestLoadSQLMemberAccessLoadsPermissionsAndLocks`, `stubRow` |
| `internal/platform/http/acceptance_roles_test.go` | Primary 1-136 | Go checks · `TestAcceptanceFiveRolesResponseExportAndFileScope` |
| `internal/platform/http/action_scope_test.go` | Primary 1-80 | Go checks · `TestSignedActionRejectsInactiveAndForeignAssetsWithoutConsumingToken` |
| `internal/platform/http/review_2110_security_test.go` | Primary 1-322 | Go checks · `TestReview2110AccountAndRoleBoundaries`, `TestReview2110MasterReadPermissionAndFeature`, `TestReview2110MasterCreateRequiresMasterPermission` |
| `internal/platform/http/submission_handler_test.go` | Primary 803-928 | Go checks · `TestCustomRoleAdminProjectBypassForbidden` |
| `internal/workspace/audit_security_test.go` | Primary 1-146 | Go checks · `TestAuditInvitationExistingAccountRequiresFreshAuthentication`, `TestAuditConcurrentLastAdminDemotionsKeepOne`, `TestAuditConcurrentInitialBootstrapHasOneWinner` |
| `internal/workspace/policy.go` | Primary 1-125 | Domain rules · `PolicyEngine`, `NewPolicyEngine`, `PolicyEngine.PermissionsForRole` |
| `internal/workspace/policy_test.go` | Primary 1-206 | Go checks · `TestPolicyEnginePermissions`, `TestProjectAccessScoping`, `TestLastAdminProtection` |
| `internal/workspace/remediation_integration_test.go` | Primary 1-76 | Go checks · `TestReview2110WorkspaceSettingsAndProjectBoundaries`, `TestReview2110InvitationOutboxIsAtomic` |
| `internal/workspace/security_fixes_test.go` | Primary 1-63 | Go checks · `TestCustomPermUsersRoleCannotEscalateToAdmin`, `TestSetGoogleOAuthConfigRejectsForeignRedirectURI` |
| `web/src/lib/access-identity.ts` | Primary 1-34 | Client rules · `resolveCurrentUser`, `resolveCurrentRole`, `unavailableUser` |
| `web/src/lib/access-scope.ts` | Primary 1-6 | Client rules · `accessScope`, `grantMatches` |
| `web/src/lib/role-presets.ts` | Primary 1-418 | Client rules · `PermissionScope`, `RiskLevel`, `PermissionDefinition` |
| `web/tests/role-presets.test.ts` | Primary 1-176 | Client checks · `Role Presets Catalog`, `ROLE-01: contains 9 comprehensive presets across 3 defined industry categories`, `ROLE-02: presets possess specific, meaningful permission subsets` |
| `internal/platform/http/server.go` | Context (workspace-roles) 261-264 | HTTP handling · `GET /api/v1/workspace/roles`, `POST /api/v1/workspace/roles`, `PUT /api/v1/workspace/roles/{id}` |
| `internal/platform/http/workspace_handler.go` | Context (workspace-roles) 242-404 | HTTP handling · `WorkspaceHandler.HandleListRoles`, `createRolePayload`, `WorkspaceHandler.HandleCreateRole` |
| `internal/platform/http/workspace_handler_test.go` | Context (workspace-roles) 320-384 | Go checks · `TestWorkspaceHandler_RolesManagement` |
| `internal/workspace/admin.go` | Context (workspace-roles) 167-277, 639-772 | Domain rules · `MemoryStore.ListRoles`, `MemoryStore.CreateRole`, `MemoryStore.UpdateRole` |
| `internal/workspace/workspace.go` | Context (workspace-roles) 1-65 | Domain rules · `Workspace`, `Membership`, `Role` |

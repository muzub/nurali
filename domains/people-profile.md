# Profile policy, visitor completion and department grants

Access & workspaces · stage 0 · 12 files · 2201 LOC (1847 primary) · 8 primary HTTP routes · 5 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [people-members](people-members.md), [workspace-settings](workspace-settings.md)

## Behavior and critical flows [LOCK]

- Workspace session AND super_admin required for all policy routes. Grants require workspace session AND PermUsers. Missing role OR permission -> 403 FORBIDDEN. Public profile requires Google visitor identity in the requested workspace. GET routes take no body. Decode failures on writes -> 400 INVALID_BODY. `internal/platform/http/member_profile_handler.go -> memberSuperAdmin` `internal/platform/http/member_profile_handler.go -> memberManager` `internal/platform/http/member_profile_handler.go -> policy` `internal/platform/http/member_profile_handler.go -> publish` `internal/platform/http/member_profile_handler.go -> grants` `internal/platform/http/member_profile_handler.go -> self`

### Policy control

- GET policy -> 200 Policy with draft, active snapshot AND official lists from nonarchived workspace projects. Optional summary=1 -> 200 `{active:boolean}` where active requires successful lookup AND active revision>0. Initial revision 0, defaults required full_name:text, nip_nup:text, whatsapp:phone, email:email, work_unit:select. `internal/platform/http/member_profile_handler.go -> policy` `internal/platform/http/member_profile_handler.go -> writePolicy` `internal/memberprofile/policy.go -> Policy` `internal/memberprofile/policy.go -> loadPolicy` `internal/memberprofile/model.go -> defaultFields` `internal/memberprofile/profile.go -> Active`
- PUT policy <=64 KiB `{revision:int64,fields:Field[]}`. Require all five core fields AND <=20 custom text/date/select fields. Core types fixed, email always required. IDs unique matching `^[a-z][a-z0-9_-]{0,63}$`. Trim label (1..100 code points) and hint (0..300). Keep type for existing draft AND published IDs. Discard client options and source timestamps. Optional list only for select, nonzero UUID official in workspace. `internal/platform/http/member_profile_handler.go -> policy` `internal/memberprofile/model.go -> validateFields` `internal/memberprofile/model.go -> fieldID` `internal/memberprofile/policy.go -> SaveDraft`
- Serialize workspace writes. IF revision differs THEN 409 MEMBER_PROFILE_CHANGED. Draft save -> revision+1, active unchanged. POST publish <=1024 bytes `{revision:int64,option_list_revisions:map<listUUID,timestamp>}` requires saved draft. Lock each select's official source AND nonarchived project in workspace, require nonempty options with no blank choice AND matching updated_at. Snapshot options/time, replace active list references, set revision=active_revision=old+1, audit member_profile_fields_published AND commit. Both writes -> 200 Policy. `internal/memberprofile/policy.go -> lockPolicyWrite` `internal/memberprofile/policy.go -> SaveDraft` `internal/memberprofile/policy.go -> Publish` `internal/platform/http/member_profile_handler.go -> policy` `internal/platform/http/member_profile_handler.go -> publish` `internal/platform/http/member_profile_handler.go -> writePolicy`
- [INTENTIONAL_RULE] Starter setup leaves existing policy untouched. Otherwise seed core plus optional member_category select using official work unit and category lists, create draft AND active version 1 and record source links. `internal/memberprofile/policy.go -> ConfigureStarterPolicy`

### Visitor completion

- Active policy access -> bound member by workspace, issuer AND subject. Suspended -> 403 MEMBER_SUSPENDED. Missing OR incomplete -> 409 MEMBER_PROFILE_REQUIRED with workspace_id:UUID AND profile_context:string. Missing active policy bypasses this completion check. Mutations carrying visitor context recheck workspace, session, enabled feature and profile inside transaction. `internal/memberprofile/profile.go -> checkAccess` `internal/memberprofile/profile.go -> byVisitor` `internal/memberprofile/profile.go -> CheckMutation` `internal/memberprofile/profile.go -> lockVisitor` `internal/platform/http/member_profile_handler.go -> respondMemberProfileError`
- GET/PUT self -> private no-store. Require nonzero workspace_id query UUID, matching visitor cookie, successful Google authorization (including X-CSRF-Token for PUT) and X-Tautan-Profile-Context. `internal/platform/http/member_profile_handler.go -> Authorize` `context=hex(SHA256("member-profile-session:"+sessionID))`, `revision=hex(SHA256(context+":"+activeRevision+":"+memberRevision))`. Context mismatch OR stale revision -> 409 MEMBER_PROFILE_CHANGED. GET -> 200 Self with verified email and only valid nonempty active values, select source IDs must match. `internal/platform/http/member_profile_handler.go -> self` `internal/memberprofile/profile.go -> SessionContext` `internal/memberprofile/profile.go -> revisionToken` `internal/memberprofile/profile.go -> selfView`
- PUT self <=64 KiB `{revision:string,values:map<string,string>}` nonnull values -> 204. Lock visitor and workspace, require matching issuer/subject, unrevoked unexpired session created at/after enabled flag update. Insert on first save OR update matching revision AND NOT suspended, increment revision. Lost race -> conflict. Preserve retired data, reject email AND unknown fields, delete empty optional active values, track selected list IDs. `internal/platform/http/member_profile_handler.go -> self` `internal/memberprofile/profile.go -> lockVisitor` `internal/memberprofile/profile.go -> SaveSelf` `internal/memberprofile/model.go -> validatedValues`
- Trim input. Required empty invalid. Select must match raw option. Phone removes whitespace and ()- before `^\+[1-9][0-9]{6,14}$`. Date YYYY-MM-DD. Text <=200 code points and no controls. Complete ONLY IF all non-email active values validate AND nonempty selections use current sources. Self read removes option_list_id AND source_updated_at from returned fields. `internal/memberprofile/profile.go -> selfView` `internal/memberprofile/model.go -> normalizeValue` `internal/memberprofile/model.go -> phone` `internal/memberprofile/model.go -> complete`
- Required profile prompt OR edit button for authenticated active profile with workspace and context -> overlay, read-only email, show field errors. During save disable inputs. Changed -> discard stale form, 401 OR CSRF_ERROR -> return to service. Success closes overlay and reloads service IF requested. `web/src/components/member-profile.tsx -> MemberProfileFields` `web/src/components/member-profile.tsx -> ProfileScreen` `web/src/components/member-profile.tsx -> PublicMemberProfileBoundary` `web/src/components/member-profile.tsx -> EditMemberProfileButton`

### Grant lifecycle

- `ServiceGrant={id:UUID,member_id:UUID,member_name:string,member_email:string,department_code:string,service_keys:string[],created_at:timestamp,revoked_at?:timestamp|null}`. `internal/memberprofile/grants.go -> ServiceGrant`
- GET grants -> 200 `{grants:ServiceGrant[]}` including revoked rows ordered created_at DESC then ID ASC. Optional member_id UUID, invalid -> 400 INVALID_MEMBER, zero means unfiltered. POST GrantInput <=32 KiB -> 200 ServiceGrant. Require nonzero workspace member, trimmed department 1..160 bytes AND <=50 unique case-sensitive trimmed service keys each 1..120 bytes. No embedded CR/LF/tab. `internal/platform/http/member_profile_handler.go -> grants` `internal/memberprofile/grants.go -> ListGrants` `internal/memberprofile/grants.go -> normalizeServiceKeys` `internal/memberprofile/grants.go -> UpsertGrant`
- Upsert by workspace + member + department replaces service keys and actor, clears revocation. DELETE by UUID -> mark active grant revoked -> 204. Audit save/revoke transactionally. Missing OR already revoked -> 404 NOT_FOUND. `internal/memberprofile/grants.go -> UpsertGrant` `internal/memberprofile/grants.go -> RevokeGrant` `internal/platform/http/member_profile_handler.go -> grantByID` `internal/platform/http/member_profile_handler.go -> respondMemberProfileError`
- [INTENTIONAL_RULE] Empty key array permits all services. Otherwise require exact service key. Match visitor workspace, issuer AND subject, unsuspended member AND unrevoked grant. Department lookup joins current project dataset, key_column=unit_code, title Unit Organisasi SDM OR HR Organizational Units ignoring case, NOT archived, NOT deleted. Require active='true' AND unit_type distinct from support. Match trimmed grant to code OR name ignoring case, deduplicate lower(name,code) pairs. `internal/memberprofile/grants.go -> AllowsService` `internal/memberprofile/grants.go -> serviceDepartments` `internal/memberprofile/grants.go -> OrganizationalUnitsTitle`
- Page -> restrict department choices by authorized label ignoring case, auto-default ONLY IF one remains. Grant lookup unavailable -> 503 GRANT_CHECK_UNAVAILABLE. Missing options -> 403 MEMBER_GRANT_REQUIRED. Mutation -> require visitor AND nonblank department AND exactly one matching name under shared grant/dataset locks, else deny. `internal/platform/http/member_profile_handler.go -> allowPageGrant` `internal/memberprofile/grants.go -> CheckDepartmentGrant` `internal/memberprofile/grants.go -> serviceDepartments` `internal/platform/http/member_profile_handler.go -> respondMemberMutationError`
- Shared failures -> 401 UI_SIGN_IN_REQUIRED invalid session, 409 MEMBER_PROFILE_INACTIVE no active policy, 422 MEMBER_PROFILE_INVALID field map OR MEMBER_GRANT_INVALID bad grant, 503 MEMBER_PROFILE_UNAVAILABLE unexpected. `internal/platform/http/member_profile_handler.go -> respondMemberProfileError`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/member-grants` | session AND PermUsers | `?member_id` | `200 {grants:ServiceGrant[]}` | `internal/platform/http/member_profile_handler.go -> GET /api/v1/workspace/member-grants` `internal/platform/http/member_profile_handler.go -> grants` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/member-grants` | session AND PermUsers | `GrantInput` | `200 ServiceGrant` | `internal/platform/http/member_profile_handler.go -> POST /api/v1/workspace/member-grants` `internal/platform/http/member_profile_handler.go -> grants` |
| [REDESIGN_CANDIDATE] `DELETE /api/v1/workspace/member-grants/{id}` | session AND PermUsers | `path UUID` | `204` | `internal/platform/http/member_profile_handler.go -> DELETE /api/v1/workspace/member-grants/{id}` `internal/platform/http/member_profile_handler.go -> grantByID` |
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/member-profile-policy` | session AND super_admin | `?summary` | `200 Policy or {active:boolean}` | `internal/platform/http/member_profile_handler.go -> GET /api/v1/workspace/member-profile-policy` `internal/platform/http/member_profile_handler.go -> policy` |
| [REDESIGN_CANDIDATE] `PUT /api/v1/workspace/member-profile-policy` | session AND super_admin | `{revision:int64,fields:Field[]}` | `200 Policy` | `internal/platform/http/member_profile_handler.go -> PUT /api/v1/workspace/member-profile-policy` `internal/platform/http/member_profile_handler.go -> policy` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/member-profile-policy/publish` | session AND super_admin | `{revision:int64,option_list_revisions:map<string,timestamp>}` | `200 Policy` | `internal/platform/http/member_profile_handler.go -> POST /api/v1/workspace/member-profile-policy/publish` `internal/platform/http/member_profile_handler.go -> publish` |
| [LOCK] `GET /api/v1/public/member-profile` | matching Google visitor AND profile context | `?workspace_id, X-Tautan-Profile-Context` | `200 Self` | `internal/platform/http/member_profile_handler.go -> GET /api/v1/public/member-profile` `internal/platform/http/member_profile_handler.go -> self` |
| [LOCK] `PUT /api/v1/public/member-profile` | matching Google visitor AND profile context | `?workspace_id, X-Tautan-Profile-Context, X-CSRF-Token, {revision:string,values:map<string,string>}` | `204` | `internal/platform/http/member_profile_handler.go -> PUT /api/v1/public/member-profile` `internal/platform/http/member_profile_handler.go -> self` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| grants | 400 `INVALID_MEMBER` — Choose a member in this workspace.<br>400 `INVALID_BODY` — invalid body | `internal/platform/http/member_profile_handler.go -> grants` |
| policy | 400 `INVALID_BODY` — Send valid profile fields. | `internal/platform/http/member_profile_handler.go -> policy` |
| publish | 400 `INVALID_BODY` — Send the profile draft revision. | `internal/platform/http/member_profile_handler.go -> publish` |
| self | 400 `INVALID_QUERY` — Open the profile from your service link.<br>400 `INVALID_BODY` — Send editable profile values. | `internal/platform/http/member_profile_handler.go -> self` |

### Wire fields [LOCK]

A trailing ? marks omission on empty output. Input requirements are specified by operation. Timestamps use the system time contract.

- `GrantInput` `{member_id:UUID, department_code:string, service_keys:string[]}` `internal/memberprofile/grants.go -> GrantInput`
- `Field` `{id:string, label:string, hint?:string, type:string, required:boolean, option_list_id?:string, options?:string[], source_updated_at?:timestamp or null}` `internal/memberprofile/model.go -> Field`
- `OptionSource` `{id:UUID, name:string, options:string[], updated_at:timestamp}` `internal/memberprofile/model.go -> OptionSource`
- `Policy` `{revision:int64, draft:Field[], active_revision:int64, active:Field[], option_lists:OptionSource[]}` `internal/memberprofile/model.go -> Policy`
- `Self` `{email:string, fields:Field[], values:map[string]string, revision:string}` `internal/memberprofile/model.go -> Self`
- `Entry` `{id:UUID, name:string, email:string, work_unit:string, category?:string, suspended:boolean, pending_sign_in:boolean, complete:boolean, updated_at:timestamp}` `internal/memberprofile/model.go -> Entry`
- `Detail` `{...Entry, revision:int64, fields:Field[], values:map[string]string}` `internal/memberprofile/model.go -> Detail`
- `Directory` `{members:Entry[], units:string[], categories:string[], fields:Field[], profile_revision:int64, has_more:boolean}` `internal/memberprofile/model.go -> Directory`
- `ImportRowInput` `{row:int, email:string, values:map[string]string}` `internal/memberprofile/model.go -> ImportRowInput`
- `ImportInput` `{mode:string, revision:int64, rows:ImportRowInput[]}` `internal/memberprofile/model.go -> ImportInput`
- `ImportRowResult` `{row:int, email:string, name?:string, status:string, member_id?:string, errors?:map[string]string}` `internal/memberprofile/model.go -> ImportRowResult`
- `ImportSummary` `{total:int, create:int, update:int, skip:int, invalid:int, conflict:int, incomplete:int}` `internal/memberprofile/model.go -> ImportSummary`
- `ImportPreview` `{mode:string, revision:int64, fields:Field[], rows:ImportRowResult[], summary:ImportSummary, committed:boolean}` `internal/memberprofile/model.go -> ImportPreview`

## Owner decisions

- [LEGACY_QUIRK] A draft can refer to an official source in an archived project, but publishing rejects that source. `internal/memberprofile/policy.go -> SaveDraft` `internal/memberprofile/policy.go -> Publish`

## Acceptance scenarios

- [LOCK] [PEOPLE-PROFILE-001](../fixtures/people-profile.json) · Regular admin cannot publish · `internal/platform/http/member_profile_handler.go -> memberSuperAdmin`
  - Given `{"role":"admin"}`
  - When `{"operation":"publish"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-002](../fixtures/people-profile.json) · Too many custom fields · `internal/memberprofile/model.go -> validateFields`
  - Given `{"coreFields":5}`
  - When `{"customFields":21}`
  - Then `Invalid` · result `{"saved":false}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-003](../fixtures/people-profile.json) · Draft does not publish · `internal/memberprofile/policy.go -> SaveDraft`
  - Given `{"revision":3,"activeRevision":2}`
  - When `{"revision":3,"fieldsValid":true}`
  - Then `success` · result `{"revision":4,"activeRevision":2}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-004](../fixtures/people-profile.json) · Source changed after review · `internal/memberprofile/policy.go -> Publish`
  - Given `{"revision":4,"sourceChanged":true}`
  - When `{"revision":4}`
  - Then `ErrChanged` · result `{"published":false}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-005](../fixtures/people-profile.json) · Normalize international phone · `internal/memberprofile/model.go -> normalizeValue`
  - Given `{"type":"phone"}`
  - When `{"raw":"+1 (234) 567-8901"}`
  - Then `success` · result `{"value":"+12345678901"}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-006](../fixtures/people-profile.json) · Suspended member · `internal/memberprofile/profile.go -> checkAccess`
  - Given `{"activeRevision":2,"suspended":true}`
  - When `{"complete":true}`
  - Then `ErrSuspended` · result `{"allowed":false}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-007](../fixtures/people-profile.json) · Duplicates after trimming · `internal/memberprofile/grants.go -> normalizeServiceKeys`
  - Given `{}`
  - When `{"keys":["sample"," sample "]}`
  - Then `ErrGrantInvalid` · result `{"accepted":false}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-008](../fixtures/people-profile.json) · Unrestricted active grant · `internal/memberprofile/grants.go -> AllowsService`
  - Given `{"suspended":false,"matchesVisitor":true,"revoked":false,"keys":[]}`
  - When `{"serviceKey":"sample"}`
  - Then `success` · result `{"allowed":true}` · effects `[]`
- [LOCK] [PEOPLE-PROFILE-009](../fixtures/people-profile.json) · Mismatched profile context · `internal/platform/http/member_profile_handler.go -> self`
  - Given `{"workspaceMatches":true,"authorized":true}`
  - When `{"headerMatches":false}`
  - Then `409` · result `{"code":"MEMBER_PROFILE_CHANGED"}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 640-727, 3483-3497 | API schema · `/api/v1/workspace/member-profile-policy`, `/api/v1/workspace/member-profile-policy/publish`, `/api/v1/public/member-profile` |
| `internal/memberprofile/grants.go` | Primary 1-237 | Domain rules · `ServiceGrant`, `GrantInput`, `normalizeServiceKeys` |
| `internal/memberprofile/model.go` | Primary 1-285 | Domain rules · `Invalid`, `Invalid.Error`, `Field` |
| `internal/memberprofile/policy.go` | Primary 1-261 | Domain rules · `Service`, `NewService`, `reader` |
| `internal/memberprofile/profile.go` | Primary 1-336 | Domain rules · `record`, `record.entry`, `readRecord` |
| `internal/memberprofile/profile_integration_test.go` | Primary 1-139 | Go checks · `TestMemberProfilesUpgradeAndAccess` |
| `internal/platform/http/member_profile_handler.go` | Primary 41-52, 60-69, 157-201, 242-421 · Context (people-members) 1-40, 53-59, 70-156, 202-241, 422-434 | HTTP handling · `GET /api/v1/workspace/member-grants`, `POST /api/v1/workspace/member-grants`, `DELETE /api/v1/workspace/member-grants/{id}` |
| `migrations/000015_member_profiles.up.sql` | Primary 1-40 | Schema change · `member_profile_policies`, `member_profile_versions`, `member_profile_option_lists` |
| `migrations/000019_member_service_grants.up.sql` | Primary 1-15 | Schema change · `member_service_grants`, `member_service_grants_active_idx` |
| `web/src/components/member-profile.tsx` | Primary 1-184 | Screen · `GoogleVisitorSession`, `MemberProfileFields`, `ProfileOverlay` |
| `web/src/lib/member-api.ts` | Context (people-members) 1-98 | Client API · `MemberField`, `MemberPolicy`, `MemberEntry` |
| `web/tests/backend/people-access-docker.spec.ts` | Context (people-members) 1-69 | Browser scenarios · `People & Access opens former Settings bookmarks and protects profile settings`, `profile completion keeps the original tracking credential after sign-in` |

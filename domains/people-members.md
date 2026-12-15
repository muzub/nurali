# Member directory, pending accounts and bulk import

Access & workspaces · stage 0 · 15 files · 2785 LOC (1719 primary) · 6 primary HTTP routes · 0 table declarations · 1 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-users](workspace-users.md)

## Behavior and critical flows [LOCK]

- People & Access operator -> all six interfaces require session AND PermUsers in current workspace ELSE 403 FORBIDDEN for missing permission. Add member requires email, edit dialog separates profile save and suspend/reactivate, disable actions while saving. `internal/platform/http/member_profile_handler.go -> memberManager` `internal/platform/http/member_profile_handler.go -> register` `web/src/components/member-admin.tsx -> AddMemberDialog` `web/src/components/member-admin.tsx -> EditMemberDialog`
- GET list optional `{q:string,unit:string,status:active|suspended,offset:int=0}`. Trim q. Each text filter <=400 bytes, offset 0..100000, status blank means all. Invalid -> 400 INVALID_QUERY. Match email OR full_name by case-insensitive substring AND unit by exact work_unit AND suspension. Sort updated_at DESC then ID DESC, fetch 26, return 25 and has_more. Unit/category choices from active fields. `internal/platform/http/member_profile_handler.go -> list` `internal/memberprofile/profile.go -> List`
- GET detail uses only path UUID. Create -> 201 Detail, GET detail OR PATCH -> 200 Detail, list -> 200 Directory. `Field={id:string,label:string,hint?:string,type:string,required:boolean,option_list_id?:string,options?:string[],source_updated_at?:timestamp|null}`. `Entry={id:UUID,name:string,email:string,work_unit:string,category?:string,suspended:boolean,pending_sign_in:boolean,complete:boolean,updated_at:timestamp}`. `internal/platform/http/member_profile_handler.go -> create` `internal/platform/http/member_profile_handler.go -> detail` `internal/platform/http/member_profile_handler.go -> list` `internal/memberprofile/model.go -> Field` `internal/memberprofile/model.go -> Entry`
- `Directory={members:Entry[],units:string[],categories:string[],fields:Field[],profile_revision:int64,has_more:boolean}`. `Detail={...Entry,revision:int64,fields:Field[],values:map<string,string>}`. Include nonempty current field values. Pending IF issuer empty. `internal/memberprofile/model.go -> Directory` `internal/memberprofile/model.go -> Detail` `internal/memberprofile/profile.go -> entry` `internal/memberprofile/profile.go -> Detail`

### Individual changes

- POST JSON `{email:string,values?:map<string,string>}` needs active policy. PATCH `{suspended?:boolean,revision?:int64,email?:string,values?:map<string,string>}` requires at least one of explicit status, nonblank email OR nonnull values. Email OR values require positive revision. Both bodies <=256 KiB, decode OR structure failure -> 400 INVALID_BODY. `internal/platform/http/member_profile_handler.go -> create` `internal/platform/http/member_profile_handler.go -> detail` `internal/memberprofile/admin.go -> Create`
- Trim email, require 1..320 bytes, no CR/LF, parsed address equals original ignoring case and contains @, reject display names, store lowercase. Only current non-email fields, waive required constraint. Trim values, text <=200 code points without controls, date YYYY-MM-DD, select exact raw option, phone remove whitespace and ()- then `^\+[1-9][0-9]{6,14}$`. `internal/memberprofile/admin.go -> normalizeEmail` `internal/memberprofile/admin.go -> validateAdminValues` `internal/memberprofile/admin.go -> fieldWithoutRequired` `internal/memberprofile/model.go -> normalizeValue` `internal/memberprofile/model.go -> phone`
- Create -> check email uniqueness ignoring case within workspace -> pending record with empty issuer/subject, no verified timestamp -> audit member_created in transaction. Google sign-in -> lock existing workspace issuer/subject and update email ONLY IF newer verification, ELSE claim matching pending email when no binding exists, increment revision AND audit member_claimed. `internal/memberprofile/admin.go -> insertPending` `internal/memberprofile/admin.go -> Create` `internal/memberprofile/admin.go -> RefreshEmail`
- PATCH -> lock workspace member -> reject stale revision. Allow changed email ONLY IF unlinked AND unique. Replace active values, preserve retired values AND sources, increment revision, audit member_updated. THEN apply suspension separately, no revision input required, changed status increments revision, same status no-op. `internal/platform/http/member_profile_handler.go -> detail` `internal/memberprofile/admin.go -> Update` `internal/memberprofile/profile.go -> SetSuspended`

### Import decisions

- Import dialog -> map sheet columns by ID, label OR alias -> require email mapping -> trim, omit blank values AND empty rows, source row defaults to index+2 -> preview using directory profile_revision. Mapping changes clear preview. `web/src/components/member-admin.tsx -> ImportMembersDialog` `web/src/lib/member-import.ts -> autoMapping` `web/src/lib/member-import.ts -> buildMemberImportRows`
- Both import POSTs cap JSON at 4 MiB, decode error -> 400 INVALID_BODY. `ImportInput={mode?:create|update,revision:int64,rows:{row?:int,email:string,values?:map<string,string>}[]}`. Default create. Require 1..2000 rows AND matching active policy revision. Both run a repeatable-read plan. `internal/platform/http/member_profile_handler.go -> importMembersInternal` `internal/memberprofile/admin.go -> runImport` `internal/memberprofile/model.go -> ImportInput` `internal/memberprofile/model.go -> ImportRowInput`
- For each row -> invalid email, duplicate normalized email OR invalid values -> invalid. Repeated nonblank nip_nup OR multiple workspace email matches -> conflict. No match -> create in either mode. One match -> skip in create mode ELSE merge nonempty input and sources over existing. For creates/updates reject nip_nup owned by another member. Count incomplete separately, allow incomplete rows. `internal/memberprofile/admin.go -> runImport` `internal/memberprofile/admin.go -> mergeValues`
- Preview -> 200 ImportPreview, no persistence. Commit -> recompute, IF invalid+conflict>0 THEN 422 MEMBER_IMPORT_INVALID with standard error AND preview, no changes. ELSE insert pending creates, apply update rows with revision increment, skip others, audit members_imported and commit atomically -> 200 preview with committed=true. `internal/memberprofile/admin.go -> runImport` `internal/platform/http/member_profile_handler.go -> importMembersInternal`
- `ImportPreview={mode:string,revision:int64,fields:Field[],rows:{row:int,email:string,name?:string,status:create|update|skip|invalid|conflict,member_id?:string,errors?:map<string,string>}[],summary:{total:int,create:int,update:int,skip:int,invalid:int,conflict:int,incomplete:int},committed:boolean}`. `internal/memberprofile/model.go -> ImportPreview` `internal/memberprofile/model.go -> ImportRowResult` `internal/memberprofile/model.go -> ImportSummary`
- Shared errors -> 404 NOT_FOUND missing OR invalid UUID, 409 MEMBER_PROFILE_CHANGED stale, MEMBER_PROFILE_INACTIVE unpublished, MEMBER_EMAIL_EXISTS duplicate, MEMBER_IDENTITY_LOCKED linked email edit. 400 MEMBER_IMPORT_LIMIT row count, 422 MEMBER_PROFILE_INVALID field OR mode validation, 503 MEMBER_PROFILE_UNAVAILABLE unexpected. `internal/platform/http/member_profile_handler.go -> respondMemberProfileError` `internal/platform/http/member_profile_handler.go -> detail` `internal/memberprofile/admin.go -> runImport`

## Interfaces
[LOCK] Access and outcomes apply across transports. The route tag classifies the wire format. Braces mark required path segments. A leading ? marks query input. A dash leaves operation details to the behavior section.
| Transport | Entry gate | Input | Success | Evidence |
|---|---|---|---|---|
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/members` | session AND PermUsers | `?q, ?unit, ?status, ?offset` | `200 Directory` | `internal/platform/http/member_profile_handler.go -> GET /api/v1/workspace/members` `internal/platform/http/member_profile_handler.go -> list` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/members` | session AND PermUsers | `{email:string,values?:map<string,string>}` | `201 Detail` | `internal/platform/http/member_profile_handler.go -> POST /api/v1/workspace/members` `internal/platform/http/member_profile_handler.go -> create` |
| [REDESIGN_CANDIDATE] `GET /api/v1/workspace/members/{id}` | session AND PermUsers | `path UUID` | `200 Detail` | `internal/platform/http/member_profile_handler.go -> GET /api/v1/workspace/members/{id}` `internal/platform/http/member_profile_handler.go -> detail` |
| [REDESIGN_CANDIDATE] `PATCH /api/v1/workspace/members/{id}` | session AND PermUsers | `{suspended?:boolean,revision?:int64,email?:string,values?:map<string,string>}` | `200 Detail` | `internal/platform/http/member_profile_handler.go -> PATCH /api/v1/workspace/members/{id}` `internal/platform/http/member_profile_handler.go -> detail` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/members/import/preview` | session AND PermUsers | `ImportInput` | `200 ImportPreview` | `internal/platform/http/member_profile_handler.go -> POST /api/v1/workspace/members/import/preview` `internal/platform/http/member_profile_handler.go -> importPreview` |
| [REDESIGN_CANDIDATE] `POST /api/v1/workspace/members/import` | session AND PermUsers | `ImportInput` | `200 ImportPreview` | `internal/platform/http/member_profile_handler.go -> POST /api/v1/workspace/members/import` `internal/platform/http/member_profile_handler.go -> importMembers` |

### Error matrix [LOCK]

| Operation | Status, key and condition | Evidence |
|---|---|---|
| list | 400 `INVALID_QUERY` — Check the directory filters. | `internal/platform/http/member_profile_handler.go -> list` |
| create | 400 `INVALID_BODY` — Send the member email and profile values. | `internal/platform/http/member_profile_handler.go -> create` |
| detail | 400 `INVALID_BODY` — Send the member status or editable profile values.<br>400 `INVALID_BODY` — Reload the member before saving profile changes.<br>400 `INVALID_BODY` — Specify the member status or editable profile values. | `internal/platform/http/member_profile_handler.go -> detail` |

## Owner decisions

- [LEGACY_QUIRK] Email-only PATCH supplies an empty values map to replacement logic, clearing current profile values. `internal/platform/http/member_profile_handler.go -> detail` `internal/memberprofile/admin.go -> Update`
- [LEGACY_QUIRK] Combined edit and suspension use separate commits. A later failure can leave the first change persisted. `internal/platform/http/member_profile_handler.go -> detail` `internal/memberprofile/profile.go -> SetSuspended` `internal/memberprofile/admin.go -> Update`

## Acceptance scenarios

- [LOCK] [PEOPLE-MEMBERS-001](../fixtures/people-members.json) · No member permission · `internal/platform/http/member_profile_handler.go -> memberManager`
  - Given `{"authenticated":true,"permUsers":false}`
  - When `{"operation":"list"}`
  - Then `403` · result `{"code":"FORBIDDEN"}` · effects `[]`
- [LOCK] [PEOPLE-MEMBERS-002](../fixtures/people-members.json) · Offset upper bound exceeded · `internal/platform/http/member_profile_handler.go -> list`
  - Given `{"permUsers":true}`
  - When `{"offset":100001}`
  - Then `400` · result `{"code":"INVALID_QUERY"}` · effects `[]`
- [LOCK] [PEOPLE-MEMBERS-003](../fixtures/people-members.json) · Case folding · `internal/memberprofile/admin.go -> normalizeEmail`
  - Given `{}`
  - When `{"email":"DEMO@EXAMPLE.INVALID"}`
  - Then `success` · result `{"email":"demo@example.invalid"}` · effects `[]`
- [LOCK] [PEOPLE-MEMBERS-004](../fixtures/people-members.json) · Bound email locked · `internal/memberprofile/admin.go -> Update`
  - Given `{"bound":true,"revision":3,"email":"demo@example.invalid"}`
  - When `{"revision":3,"email":"new@example.invalid"}`
  - Then `ErrIdentity` · result `{"updated":false}` · effects `[]`
- [LOCK] [PEOPLE-MEMBERS-005](../fixtures/people-members.json) · Existing email in create mode · `internal/memberprofile/admin.go -> runImport`
  - Given `{"revision":2,"matches":1}`
  - When `{"mode":"create","revision":2,"rows":[{"email":"demo@example.invalid"}]}`
  - Then `success` · result `{"skip":1,"create":0}` · effects `[]`
- [LOCK] [PEOPLE-MEMBERS-006](../fixtures/people-members.json) · Upper bound exceeded · `internal/memberprofile/admin.go -> runImport`
  - Given `{"revision":2}`
  - When `{"rowCount":2001,"revision":2}`
  - Then `ErrImportLimit` · result `{"committed":false}` · effects `[]`
- [LOCK] [PEOPLE-MEMBERS-007](../fixtures/people-members.json) · Duplicate email aborts entire import · `internal/platform/http/member_profile_handler.go -> importMembersInternal`
  - Given `{"revision":1}`
  - When `{"mode":"create","revision":1,"rows":[{"email":"a@example.invalid"},{"email":"A@example.invalid"}]}`
  - Then `422` · result `{"code":"MEMBER_IMPORT_INVALID","committed":false}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `api/openapi.yaml` | Primary 600-639 | API schema · `/api/v1/workspace/members`, `/api/v1/workspace/members/{id}` |
| `internal/memberprofile/admin.go` | Primary 1-482 | Domain rules · `normalizeEmail`, `validateAdminValues`, `fieldWithoutRequired` |
| `internal/memberprofile/admin_integration_test.go` | Primary 1-173 | Go checks · `TestMemberAdminImportAndPendingClaim` |
| `internal/memberprofile/admin_test.go` | Primary 1-66 | Go checks · `TestNormalizeEmailLowercasesAndRejectsDisplayNames`, `TestValidateAdminValuesAcceptsPartialOptionalFields`, `TestNormalizeServiceKeysRejectsEmptyAndDuplicateValues` |
| `internal/platform/http/member_profile_handler.go` | Primary 1-40, 53-59, 70-156, 202-241, 422-434 | HTTP handling · `GET /api/v1/workspace/members`, `POST /api/v1/workspace/members`, `GET /api/v1/workspace/members/{id}` |
| `migrations/000018_member_admin_import.up.sql` | Primary 1-17 | Schema change · `member_profiles`, `member_profiles_identity_idx`, `member_profiles_pending_email_idx` |
| `web/src/components/member-admin.tsx` | Primary 1-462 | Screen · `MemberDetail`, `Errors`, `AddMemberDialog` |
| `web/src/lib/member-api.ts` | Primary 1-98 | Client API · `MemberField`, `MemberPolicy`, `MemberEntry` |
| `web/src/lib/member-import.ts` | Primary 1-71 | Client rules · `MemberImportSheet`, `MemberImportRow`, `normalizeMemberHeader` |
| `web/tests/backend/people-access-docker.spec.ts` | Primary 1-69 | Browser scenarios · `People & Access opens former Settings bookmarks and protects profile settings`, `profile completion keeps the original tracking credential after sign-in` |
| `web/tests/member-import.test.ts` | Primary 1-54 | Client checks · `autoMapping matches field IDs, labels, and common headers`, `matrixToSheet preserves leading zeros and deduplicates headers`, `buildMemberImportRows separates email and omits empty cells` |
| `internal/memberprofile/model.go` | Context (people-profile) 1-285 | Domain rules · `Invalid`, `Invalid.Error`, `Field` |
| `internal/memberprofile/policy.go` | Context (people-profile) 1-261 | Domain rules · `Service`, `NewService`, `reader` |
| `internal/memberprofile/profile.go` | Context (people-profile) 1-336 | Domain rules · `record`, `record.entry`, `readRecord` |
| `web/src/components/member-profile.tsx` | Context (people-profile) 1-184 | Screen · `GoogleVisitorSession`, `MemberProfileFields`, `ProfileOverlay` |

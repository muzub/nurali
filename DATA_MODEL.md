# TAUTAN Go data model

## 1. Persistence and upgrade contract

- [LOCK] PostgreSQL owns workspace state, revisions, sessions, queue leases, audit records and pointers to binary content. Recovery copies, published versions and submissions have distinct lifetimes. The durable schema is the 21-file series plus the migration ledger. The 58-file historical series is an upgrade input only. `migrations/VERSION -> 21` · `migrations/history/VERSION -> 58` · `internal/platform/db/migrator.go -> bridgeLegacyHistory` · `internal/platform/db/persistence_integration_test.go -> TestPostgresCorePersistenceAcrossPoolRestart`
- [LOCK] Main pool uses direct or session affinity. Blank mode allowed. Connection bounds `0 <= min <= max <= 10000` AND `max >= 1`, defaults 1/16. Explicit environment settings override DSN options. Default statement, lock and idle-in-transaction timeouts 25s, 3s, 30s. Default lifetime jitter = lifetime / 10 when unspecified. `internal/platform/db/pool_config.go -> PoolConfig`
- [LOCK] Admission requires `replicas * (main_max + lock_max) + other_connections <= max_connections - reserved`. Replicas default 1 and must be positive. Other connections default 10 and must be nonnegative. Lock max defaults 8, range 1–256. `internal/platform/db/pool_config.go -> connectionBudget` · `internal/platform/config/config.go -> DatabaseLockPoolMax`
- [LOCK] Child stores within an existing transaction use savepoints and inherit isolation. ONLY the parent can commit the whole operation. When restoring row sets, use internally selected table names, skip dropped columns and preserve JSON null in required JSONB columns via `COALESCE(value,'null'::jsonb)`. `internal/platform/sqlscope/scope.go -> Within` · `internal/platform/sqlscope/json_insert.go -> JSONInsertStatement`

### 1.1 Startup and migration command

- [LOCK] Production forbids `AUTO_MIGRATE`. Else default enabled. Boot requires a migrations directory. IF auto -> run with default options, ELSE verify every pinned record without adopting. Failure exits 1. After either success, run the response PIN backfill. Run protected asset password and check-in PIN backfills ONLY IF auto. `cmd/api/main.go -> main` · `internal/platform/config/config.go -> AUTO_MIGRATE` · `internal/platform/db/migrator.go -> VerifySchema`
- [LOCK] Explicit CLI `--migrate` accepts `--adopt-checksums` and `--allow-blocking-legacy`. After successful SQL, backfill protected asset passwords then check-in PINs. An unknown flag exits 2. Output contracts below. `cmd/api/migrate.go -> migrateCommand`

| Result | Exit | Stream and DTO |
|---|---|---|
| Missing migration config | 2 | stderr `{code:"MIGRATION_CONFIG_REQUIRED"}` |
| Connection failure | 1 | stderr `{code:"MIGRATION_CONNECTION_FAILED"}` |
| SQL or backfill failure | 1 | stderr `{code:"MIGRATION_FAILED",applied:int,message:string}` |
| Success | 0 | stdout `{applied:int,verified:true}` |

- [INTENTIONAL_RULE] IF trimmed lowercase ENV is development OR test, CLI attempts the default FEB UI seed after successful backfills. The seed error is ignored, so verified does not certify fixture presence. `cmd/api/migrate.go -> shouldSeedDemoOnMigrate` · `cmd/api/migrate.go -> SeedDefaultFEBUIWorkspace`

### 1.2 Ordered migration algorithm

- [LOCK] Migration record input `{Version:int64,Name:string,Path:string,SQL:string,Checksum:string,NonTransactional:bool}`. Read direct `<integer>_<name>.up.sql` files, sort numerically, require a canonical positive decimal VERSION, count equal to VERSION and sequence 1..VERSION. SHA-256 lowercase hex over bytes after CRLF -> LF. Execute original bytes. Nontransactional ONLY IF file starts with `-- tautan:nontransactional`. `internal/platform/db/migrator.go -> Migration` · `internal/platform/db/migrator.go -> LoadMigrationsFromDir` · `internal/platform/db/migrator.go -> LoadPinnedMigrationsFromDir`
- [LOCK] Options `{AdoptLegacyChecksums:bool=false,AllowBlockingLegacy:bool=false}`. Algorithm below includes ledger and upgrade guards. `internal/platform/db/migrator.go -> RunMigrationsWithOptions` · `internal/platform/db/migrator.go -> acquireMigrationLock` · `internal/platform/db/migrator.go -> bridgeLegacyHistory` · `internal/platform/db/migrator.go -> verifyMigrationRecords` · `internal/platform/db/migrator.go -> applyTransactionalMigration`

```text
deadline = 10 min
acquire dedicated session, poll advisory lock 9809802026 every 50 ms
set search_path = quoted current schema, pg_catalog
set lock_timeout = 2s, statement_timeout = 10 min
ensure schema_migrations and nullable checksum
IF first file is 000001_initial_schema.up.sql AND ledger count = 58
   AND current v1 name + checksum do NOT already match
    require AllowBlockingLegacy AND pinned history count = 58
    transaction -> verify all historical rows WITHOUT adoption
                -> replace ledger rows with current baseline record -> commit
for each applied row in version order
    reject unknown version OR changed filename
    IF checksum IS NULL -> require AdoptLegacyChecksums, populate from trusted file
    ELSE IF checksum differs -> reject UNLESS adopting v1 AND file count = 1
                               in that sole exception replace name and hash
reject gaps in applied sequence
IF ledger nonempty AND any unapplied file has version <= 39
    require AllowBlockingLegacy
for each missing migration in order
    IF nontransactional -> concurrent index algorithm
    ELSE transaction -> SQL + ledger(version,name,UTC time,checksum) -> commit
    count only successful migrations
always discard dedicated session on exit
```

- [LOCK] Concurrent path allows exactly one `CREATE [UNIQUE] INDEX CONCURRENTLY IF NOT EXISTS name ON table (...) [WHERE ...]`. Remove whole-line comments and a final delimiter. Reject other statements. Drop invalid same-schema index concurrently, execute, require ready AND valid before ledger insert. Retry ONLY SQLSTATE `55P03` OR `40P01`, 250 ms delay, maximum 5 attempts. `internal/platform/db/migrator.go -> concurrentIndexPattern` · `internal/platform/db/migrator.go -> applyConcurrentIndexAttempt` · `internal/platform/db/migrator.go -> applyConcurrentIndex`
- [LEGACY_QUIRK] The <=39 guard also covers every pending version in the current 21-file series when the ledger is nonempty. An ordinary partial current upgrade can fail with `pending legacy upgrade requires --allow-blocking-legacy in a maintenance window`. `internal/platform/db/migrator.go -> RunMigrationsWithOptions`
- [LOCK] Compatibility cases specify history 27 -> 58 -> current, unchanged historical answers and publication fields, active asset retained, maintenance and auto-purge off, existing account usable, no reapplication on rerun. Reject a newer release ledger or altered legacy history. These are source contracts, without a live migration run. `internal/platform/db/compatibility_integration_test.go -> TestUpgradeFrom27PreservesAnswersAndPublishedFields` · `internal/platform/db/compatibility_integration_test.go -> TestLegacy58BridgePreservesDataAndRejectsTampering` · `internal/platform/db/compatibility_integration_test.go -> TestMigratorRejectsDatabaseFromNewerRelease`

## 2. Relationships, invariants and compatibility

### 2.1 Key relationships

[LOCK] Selected foreign keys. Dotted publication -> submission is a version match enforced at intake, outside the FK set. Section 5 lists every FK action. `migrations/000001_initial_schema.up.sql -> asset_published_versions` · `migrations/000001_initial_schema.up.sql -> memberships` · `migrations/000001_initial_schema.up.sql -> submissions` · `migrations/000001_initial_schema.up.sql -> dataset_versions` · `migrations/000011_document_studio_module.up.sql -> issued_documents` · `internal/submission/store_submissions.go -> CreateSubmissionWithFiles`

```mermaid
erDiagram
    users ||--o{ memberships : "joins"
    roles ||--o{ memberships : "assigns"
    workspaces ||--o{ memberships : "includes"
    workspaces ||--o{ projects : "contains"
    projects ||--o{ assets : "groups"
    assets ||--o| asset_drafts : "edits"
    assets ||--o{ asset_published_versions : "publishes"
    assets ||--o{ submissions : "receives"
    asset_published_versions ||..o{ submissions : "asset_id and version"
    submissions |o--o{ uploaded_files : "claims"
    submissions ||--o{ issued_documents : "records"
    projects ||--o{ datasets : "scopes"
    datasets ||--o{ dataset_versions : "versions"
    dataset_versions ||--o{ dataset_rows : "contains"
```

- [LOCK] A user’s workspace role is on the membership. Project assignment separately binds project AND workspace by composite FK declared NOT VALID for pre-existing rows. An asset’s independent project and workspace FKs do not establish that pairing. Preserve workspace filters on reads and writes. `migrations/000001_initial_schema.up.sql -> memberships` · `migrations/000001_initial_schema.up.sql -> project_memberships` · `migrations/000001_initial_schema.up.sql -> assets` · `internal/asset/store.go -> GetAsset` · `migrations/000001_initial_schema.up.sql -> project_memberships_tenant_fk`
- [LOCK] Sample owner and source both present OR both absent. Source differs from workspace id. At most one sample workspace per non-null owner. `migrations/000001_initial_schema.up.sql -> sample_workspace_boundary` · `migrations/000001_initial_schema.up.sql -> one_sample_workspace_per_owner`
- [LOCK] Member policy owns versions keyed by workspace + revision. Insert policy without active revision -> insert immutable version -> set active revision matching that same workspace. Draft and version fields require JSON arrays. Member values and option sources require JSON objects. `migrations/000015_member_profiles.up.sql -> member_profile_active_version_fk` · `migrations/000015_member_profiles.up.sql -> member_profiles`
- [INTENTIONAL_RULE] Identity-bound member uniqueness is workspace + issuer + subject IF issuer nonempty. Pending uniqueness is workspace + lowercase email IF issuer empty. Verification time is nullable after v18. Service grant uniqueness includes workspace + member + department even after revocation. `migrations/000018_member_admin_import.up.sql -> member_profiles_pending_email_idx` · `migrations/000018_member_admin_import.up.sql -> member_profiles_identity_idx` · `migrations/000019_member_service_grants.up.sql -> member_service_grants`

### 2.2 Database write guards

- [LOCK] The maintenance trigger runs BEFORE each INSERT, UPDATE or DELETE ONLY on tables marked `maintenance_write_fence` in section 5. The all-zero UUID is the server scope. Key = `hashtextextended("tautan:maintenance:server",0)` for server, otherwise hash `"tautan:maintenance:workspace:" + UUID` with seed 0. Bypass requires the current backend’s granted exclusive advisory lock for the exact restore scope. `migrations/000001_initial_schema.up.sql -> tautan_maintenance_key` · `migrations/000001_initial_schema.up.sql -> tautan_owns_maintenance_lock` · `migrations/000001_initial_schema.up.sql -> tautan_guard_business_write` · `migrations/000011_document_studio_module.up.sql -> maintenance_write_fence`

```text
row = OLD IF DELETE ELSE NEW
ws = row.workspace_id, or row.id for workspaces
IF ws absent -> use first present foreign-key field in this order
    project_id, asset_id, dataset_id, version_id via dataset_versions -> datasets,
    submission_id, role_id
IF ws known -> create missing maintenance state off with zero actor
scope = nonempty tautan.restore_scope
IF scope set AND exclusive lock owned AND
   (scope = server OR scope = ws OR
     (ws unknown AND table NOT IN users, roles, role_permissions, password_credentials, workspaces))
    allow
require shared transaction advisory locks for server then known workspace
read matching maintenance rows FOR SHARE in scope order
IF users write -> repeat workspace lock and row check for each membership, ordered
IF lock unavailable OR any checked row has status active AND starts_at <= now()
    fail SQLSTATE 55000 MAINTENANCE_ACTIVE
```

- [LOCK] On submission UPDATE, `review_revision = OLD.review_revision + 1` IF the proposed revision differs OR any of status, assigned officer ID/name, review stage, checks, reason or review data revision differs under NULL-safe comparison. ELSE retain OLD revision. Timeline, officer email and stage tag alone do not increment. `migrations/000001_initial_schema.up.sql -> bump_submission_review_revision`
- [LOCK] IF old configuration has a dashboards array with a widgets dashboard AND the updated configuration lacks text version `1` at `widget_config_version` -> SQLSTATE `23514`, `Widget dashboards require a compatible application version`. Older clients may rename saved widgets but cannot create new widget definitions or erase omitted widgets. `migrations/000001_initial_schema.up.sql -> guard_widget_dashboard_configuration` · `internal/responsequery/widgets.go -> preserveLegacyWidgets`
- [LOCK] Restore audit records reject UPDATE and DELETE with `restore audit records are append-only`. Allowed outcomes verified/failed. Checksum and signature each require exactly 64 hexadecimal characters. `migrations/000001_initial_schema.up.sql -> prevent_restore_audit_mutation` · `migrations/000001_initial_schema.up.sql -> restore_audit_records`

### 2.3 Recovery, draft, publication and deletion

- [LOCK] Working copy DTO `{copy_revision:int64,base_revision:int,updated_at:timestamp,expires_at:timestamp,draft?:AssetDraft,metadata?:Metadata}` wraps recovery data. Stored request `{fields:Field[],settings:PageSettings,micro:MicroDesign,link:ShortLinkSettings,html:string,expectedRevision:int,metadata?:Metadata}` excludes internal check-in hash. `internal/asset/working_copy.go -> WorkingCopy` · `internal/asset/service.go -> SaveDraftRequest`
- [LOCK] Save partial drafts for recovery without publication. Require expected copy revision >=0 AND base revision >=1 ELSE `ErrInvalidDraft`. Input JSON <=262144 bytes ELSE `ErrWorkingCopyTooLarge`. Encrypt under workspace:asset:user associated data, ciphertext <=262200 bytes. Expected 0 inserts for a live asset. Updates require matching copy revision, increment it and renew expiry by 24 h. Mismatch -> `ErrWorkingCopyConflict`. `internal/asset/working_copy.go -> Put` · `internal/asset/working_copy.go -> copyAAD` · `migrations/000001_initial_schema.up.sql -> asset_working_copies_ciphertext_check`
- [LOCK] Read hides expired ciphertext and strips the PIN. Apply locks a matching unexpired nonempty copy, ELSE `ErrWorkingCopyExpired`. Decrypt -> replace expected draft revision with caller’s revision -> validate/save draft -> clear ciphertext AND increment copy revision atomically. Discard requires matching revision and does the same clearing. Hourly cleanup clears expired ciphertext but retains revision tombstones. `internal/asset/working_copy.go -> Get` · `internal/asset/working_copy.go -> Apply` · `internal/asset/working_copy.go -> Discard` · `internal/asset/working_copy.go -> RunCleanup` · `internal/asset/working_copy.go -> Cleanup`
- [LOCK] Draft save validates fields, page settings and micro design. Lock live asset scoped by workspace, then draft. Missing -> `ErrNotFound`. Stale revision -> `ErrConflict`. Commit fields/settings/micro/link, HTML, separate nullable password hashes, updater and optional metadata together. Both revisions = old draft revision + 1. `internal/asset/service.go -> prepareDraft` · `internal/asset/store.go -> SaveDraft`
- [LOCK] Publish validates the locked draft fields, settings and lookup pins. Lock by `published-slug:` + slug. IF any other live asset has an active version with this slug -> `ErrSlugCollision` across workspaces. Within that transaction set prior active versions to superseded, insert an active version at `COALESCE(MAX(version),0)+1` with its own title, description, slug, four JSON snapshots and password hashes. Set asset Published and increment synchronized asset/draft revisions. Draft HTML has no separate snapshot column. `internal/asset/store.go -> publishWithRequirements` · `migrations/000001_initial_schema.up.sql -> asset_published_versions`
- [INTENTIONAL_RULE] Delete with matching asset revision -> mark Inactive, set deletion time, increment asset AND draft revisions. Purge deadline = now + retention days ONLY IF auto-purge is on. Preserve versions, responses, attachment metadata and workspace slug reservation. Cancel queued/processing exports and pending mail, change processing mail to delivery_unknown, clear affected leases in the same transaction. `internal/asset/store.go -> DeleteAsset` · `migrations/000001_initial_schema.up.sql -> chk_asset_trash`
- [LOCK] File library slugs are unique among undeleted files per workspace. Only public_link slugs also have a global partial unique index. Usage uniqueness includes file + target asset + target kind + snapshot state + slot. v11 widens target kind to 32 characters and adds document_template. `migrations/000007_file_assets_module.up.sql -> uq_file_assets_ws_slug` · `migrations/000008_file_assets_global_public_slug.up.sql -> uq_file_assets_public_slug` · `migrations/000007_file_assets_module.up.sql -> uq_file_asset_usages_slot` · `migrations/000011_document_studio_module.up.sql -> file_asset_usages_target_kind_check`
- [LEGACY_QUIRK] `file_asset_shares.granted_by` is NOT NULL with ON DELETE SET NULL. Deleting a referenced user can violate the column constraint where shares survive. `migrations/000007_file_assets_module.up.sql -> granted_by`

### 2.4 Master data and historical compatibility

- [LOCK] Store every dataset cell as a string. New dataset or new version -> save header, immutable key/columns/row count and rows in a transaction. Update locks unarchived matching workspace + dataset. IF a positive expected version is supplied AND differs -> `ErrVersionConflict`. ELSE advance by one. Initial version = 1. The (version_id,key_value) index is nonunique. Load rows ordered by key. Archive blocks known usage with `ErrDatasetInUse`. `internal/masterdata/model.go -> DataRow` · `internal/masterdata/store.go -> CreateDataset` · `internal/masterdata/store.go -> UpdateDataset` · `internal/masterdata/store.go -> getDatasetVersion` · `internal/masterdata/store.go -> ArchiveDataset` · `migrations/000001_initial_schema.up.sql -> idx_dataset_rows_version_key` · `migrations/000001_initial_schema.up.sql -> dataset_rows`
- [LOCK] Dataset bounds 1–10000 rows, 1–100 distinct nonblank columns <=200 bytes each. Byte budget = title + key column + all column names + every row key and value, maximum 5 MiB. Key column must exist, title and every key must be nonblank. Errors `ErrTooManyRows`, `ErrTooManyColumns`, `ErrImportTooLarge`, `ErrEmptyTitle`, `ErrNoColumns`, `ErrNoRows`, `ErrKeyColumnMissing`, `ErrBlankKey`, `ErrDuplicateKey`. An option list needs a nonblank name AND at least one nonblank option ELSE `ErrInvalidOptionList`. `internal/masterdata/parser.go -> MaxImportBytes` · `internal/masterdata/validator.go -> ValidateDataset` · `internal/masterdata/validator.go -> ValidateOptionList`
- [LEGACY_QUIRK] Duplicate validation trims but retains case. SQL stores the original key, folds case for lookup and selects one match without ordering. Thus `North` and `north` can pass server validation yet compete for one result. Browser snapshot validation rejects that pair. `internal/masterdata/parser.go -> FindDuplicates` · `internal/masterdata/store.go -> copyDatasetRows` · `internal/masterdata/store.go -> LookupRow` · `web/src/lib/workspace-schema.ts -> workspaceSchema`
- [INTENTIONAL_RULE] Lookup resolves trimmed case-insensitive employees/employee-roster -> `00000000-0000-0000-0000-000000000020`, students/student-registry -> `00000000-0000-0000-0000-000000000021`. Lookup compares `lower(trim(key_value))` to the folded input and requires a nonarchived dataset. Publish requires UUID, positive pinned version, same workspace AND project, nonarchived dataset, and keyColumn (fallback lookupColumn) equal to the pinned key present in the columns. Lock both header and version for share. Applies to lookup or a master-backed choice, checkboxes or dropdown. `internal/masterdata/store.go -> resolveDatasetAlias` · `internal/masterdata/store.go -> LookupRow` · `internal/asset/lookup.go -> usesMasterDataset` · `internal/asset/lookup.go -> validateSQLLookups` · `internal/asset/lookup.go -> validateLookupBinding`
- [LOCK] Official option names are unique per workspace after trim + lowercase. Create/update checks names AND aliases of official lists visible to the project -> `ErrOfficialOptionListExists`. Update compares optional prior timestamp, mismatch -> `ErrVersionConflict`. New timestamp = max(clock time, old + 1 microsecond). Member-profile references can block deletion -> `ErrOptionListInMemberProfile`. `migrations/000014_ticket_messages.up.sql -> uq_official_option_list_name` · `internal/masterdata/store.go -> CreateOptionList` · `internal/masterdata/store.go -> UpdateOptionList` · `internal/masterdata/store.go -> DeleteOptionList`
- [LOCK] New settings with uniqueKey enabled require a nonblank uniqueFieldId naming a non-content field ELSE `ErrInvalidUniqueFieldID`. For previously published snapshots use the compatibility procedure below. `internal/asset/validator.go -> ValidatePageSettings` · `internal/submission/pin.go -> uniqueKeyCandidate` · `internal/submission/service.go -> isLegacyIdentifierField` · `internal/submission/service.go -> SubmitForm` · `internal/submission/pin.go -> responsePINVerifier`

```text
inputs = fields excluding content blocks
IF configured nonempty ID matches input -> choose that field
ELSE IF exactly one identifier -> choose it (identifier_rule)
ELSE IF exactly one input -> choose it (single_field_rule)
ELSE warn, audit legacy_unique_key.ambiguous_bypassed when recorder exists, skip key
identifier = lookup OR email OR normalized label/id matches any condition
    entire text in {no ktp, no. ktp, nomor ktp, nomor induk, no induk, no. induk,
                    no identitas, no. identitas, nomor identitas, identifier, kartu identitas}
    OR token in {id,nik,nip,nim,ktp} after splitting on non-letter/non-number
    OR label contains nomor induk, no identitas, or kartu identitas
IF chosen value present AND trimmed text nonempty
    check prior use -> ErrUniqueKeyDuplicate IF occupied
    unique_key_value = lowercase(trim(value)), except PIN uses verifier
PIN answers -> hex HMAC-SHA256 on "tautan-response-pin-v1", asset UUID, field ID,
               lowercase(trim(value)), separated by NUL, using the ticket signing key
```

- [INTENTIONAL_RULE] Historical file answers accept UUID string, `{file_id:string}` or array of UUID strings. Empty string means none. Reject >5, duplicates, malformed UUIDs or length other than 36 via `ErrInvalidField`. Re-emit canonical UUID strings. `internal/submission/respondent_validation.go -> FileAnswerIDs`
- [INTENTIONAL_RULE] Missing review revisions normalize to at least 1. Empty stage derives approved/rejected from matching status, otherwise received. Nil checks become []. Empty saved presentation time field/timezone normalize to submitted/UTC for the table AND dashboards. `internal/submission/review.go -> EnsureReviewState` · `internal/responsequery/presentation.go -> normalizePresentation`
- [LOCK] Resolve historical answers using (asset ID, submitted version), fail on lookup errors. Redact PIN fields and PIN-typed answers regardless of permission, sensitive fields unless explicitly allowed. Version <=0 skips this historical pass for fixture adapters. Public projection separately excludes sensitive fields, PINs and private notes. Document variables restrict fields using historical AND current field sets. `internal/report/historical_projection.go -> redactHistoricalAnswers` · `internal/report/projection.go -> ProjectSharedReport` · `internal/documentstudio/variables.go -> restrictedDocumentFields`

### 2.5 Transaction boundaries

- [LOCK] Intake checks replay before expected version. A nonzero mismatched version -> `ErrPageVersionChanged`. After validation, insertion and file claims run under the same transaction as outbox enqueue. Store rechecks member mutation eligibility. IF request fingerprint is present -> share-lock workspace asset, require Published and matching active snapshot, check any department_admin grant, compare approval default with current workflow, enforce collection and schedule `start <= now < end` when present. Failures include `ErrPageVersionChanged`, `ErrFormClosed`, `ErrFormScheduleNotStarted`, `ErrFormScheduleEnded`. Round-robin selection serializes by asset and counts submissions within workspace + asset. `internal/submission/service.go -> SubmitForm` · `internal/submission/store_submissions.go -> CreateSubmissionWithFiles`
- [LOCK] Empty ticket hash -> SQL NULL. Claim ONLY unlinked, undeleted uploads on this asset. Any count mismatch aborts. SQLSTATE `23505` on receipt_number -> `errReceiptNumberDuplicate`, asset idempotency -> `ErrIdempotencyDuplicate`, asset unique key -> `ErrUniqueKeyDuplicate`. Idempotency and unique values enforce uniqueness ONLY for nonempty non-null keys. Receipt uniqueness remains on raw text after v21 swaps the lookup index to nonunique lower(receipt_number). `internal/submission/store_submissions.go -> CreateSubmissionWithFiles` · `migrations/000001_initial_schema.up.sql -> uq_submissions_asset_idempotency` · `migrations/000001_initial_schema.up.sql -> uq_submissions_asset_unique_key` · `migrations/000001_initial_schema.up.sql -> submissions_receipt_number_key` · `migrations/000021_audit_integrity.up.sql -> idx_submissions_receipt_folded`
- [LOCK] A stage tag must belong to the submission’s asset, checked at commit by deferred composite FK. Review action replay identity = submission + actor + action UUID, with stored request hash and recap. `migrations/000013_stage_tags.up.sql -> submissions_page_stage_tag_fk` · `migrations/000013_stage_tags.up.sql -> submission_review_actions`
- [LOCK] Document issuance locks submission and shares draft lock. Missing -> `ErrSubmissionNotFound`, anonymized -> `ErrSubmissionAnonymized`. Version, status, stage, review revision, review data revision and draft revision must match expected values ELSE `ErrConflict`. Serialize by workspace. Duplicate issuance ID -> `errIssueAlreadyRecorded`. New lower(trim(letter_number)) collision in workspace -> `ErrLetterNumberInUse`, even though legacy duplicates can exist. Commit issuance metadata and timeline event together without changing review revision. `internal/documentstudio/store.go -> RecordIssuedDocument`
- [LOCK] For due mail, recover expired processing leases to delivery_unknown/DELIVERY_UNKNOWN, EXCEPT discussion_issue -> pending/RETRY_AFTER_RESTART. Expired pending -> failed/DELIVERY_EXPIRED. Claim eligible rows by created_at then ID using skip-locked, assign fresh lease token, set next_attempt_at to lease end. Completion requires processing AND matching token AND unexpired lease. Sent/unknown outcomes persist, ELSE terminal OR attempts+1 >= max_attempts -> failed, otherwise pending with retry time. `internal/notification/sql_queue_store.go -> ClaimBatch` · `internal/notification/sql_queue_store.go -> FinishDelivery`
- [LOCK] Export claim accepts queued OR processing stale >=5 min. Mail and export admission skip server/workspace maintenance where status differs from off AND starts_at <= now. Export claim sets processing and fresh token. Heartbeat and lease completion compare processing + token. `internal/report/store.go -> ClaimExportJob` · `internal/report/store.go -> RenewExportJobLease` · `internal/report/store.go -> UpdateExportJobWithLease` · `internal/notification/sql_queue_store.go -> ClaimBatch`

## 3. Seeds, enumerations and JSON contracts

### 3.1 Baseline, permissions and role presets

- [LOCK] Baseline upserts platform metadata `schema_version="1"` and `initial_phase="GA"`, initializes server maintenance off with zero UUID for actor and scope, and inserts built-in roles and permission pairs on conflict do nothing. The ledger carries the current version. Workspace defaults include content_editor and Asia/Jakarta. `migrations/000001_initial_schema.up.sql -> platform_metadata` · `migrations/000001_initial_schema.up.sql -> maintenance_states` · `migrations/000001_initial_schema.up.sql -> default_role_id` · `migrations/000009_workspace_timezone.up.sql -> timezone`
- [LOCK] Five built-ins and 38 permission pairs. Permission matching ignores case. super_admin has unconditional permission checks. Both administrators have all project access. Others require explicit project assignment. Do not demote or remove the last super_admin -> `ErrLastAdminRemove`. `migrations/000001_initial_schema.up.sql -> role_permissions` · `internal/workspace/admin.go -> BuiltinRoles` · `internal/workspace/policy.go -> HasPermission` · `internal/workspace/policy.go -> CanAccessProject` · `internal/workspace/policy.go -> ValidateAdminDemotion`

| Built-in ID | Display name | Seeded permissions |
|---|---|---|
| super_admin | Super Admin | create, edit, publish, deleteOwn, deleteOthers, responses, export, approve, master, users, settings, features, sensitive, checkin |
| admin | Admin | Same 14 permissions |
| content_editor | Content Editor | create, edit, publish, deleteOwn, responses, approve |
| data_analyst | Data Analyst | responses, export, sensitive |
| field_staff | Field Staff | checkin |

- [INTENTIONAL_RULE] The built-in lookup helper returns responses for an unknown role. Persisted role grants are separate rows. Workspace invitation writes target workspace_invitations with project_ids, distinct from invitations. `internal/workspace/policy.go -> PermissionsForRole` · `migrations/000001_initial_schema.up.sql -> role_permissions` · `internal/workspace/admin.go -> createInvitation` · `migrations/000001_initial_schema.up.sql -> invitations`
- [LOCK] Feature defaults ON for pages, microsites, links, master, reports, approval, checkin, html, assets, randomSvg, documentStudio. OFF for planner and googleSignIn. Explicit workspace rows override defaults. v16 sets existing randomSvg rows true. `internal/workspace/admin.go -> DefaultFeatures` · `migrations/000016_google_auth_domain_and_random_svg.up.sql -> randomSvg`
- [LOCK] The client offers the following nine starter permission sets. It reports missing dependencies publish -> edit, deleteOthers -> deleteOwn, export/approve/sensitive -> responses. Presets do not create additional built-ins. `web/src/lib/role-presets.ts -> ROLE_PRESETS` · `web/src/lib/role-presets.ts -> PERMISSION_CATALOG` · `web/src/lib/role-presets.ts -> checkRoleDependencyIssues`

| Preset | Permissions |
|---|---|
| instructor | create, edit, publish, deleteOwn, responses, export |
| academic_ops, hr_ops | create, edit, publish, deleteOwn, responses, export, approve, master, sensitive |
| reviewer | responses, approve |
| event_coord | create, edit, publish, deleteOwn, responses, export, approve, checkin |
| gatekeeper | checkin |
| ticket_auditor | responses, export, sensitive |
| brand_lead | create, edit, publish, deleteOwn, responses |
| compliance | responses, export |

### 3.2 Domain values and examples

- [LOCK] SQL CHECK domains, including case and default values, are enumerated per entity in section 5. Additional application domains follow.
- [LOCK] AssetType = page, microsite, link. AssetStatus = Draft, Published, Inactive. Publication = active, superseded, revoked. FieldType = short, paragraph, choice, checkboxes, dropdown, date, datetime, number, email, phone, lookup, rating, file, pin, heading, markdown, break, terms. `internal/asset/model.go -> AssetType` · `internal/asset/model.go -> AssetStatus` · `internal/asset/model.go -> PublishedVersion` · `internal/asset/model.go -> FieldType`
- [LOCK] Settings include locale id/en (empty -> id), result mode personal/aggregate/score, assignment broadcast/claim/round_robin, Planner mode on_submit/on_submit_and_status. Planner settings carry identifiers and templates only. Integration tokens belong to workspace_integrations. `internal/asset/model.go -> PageSettings` · `migrations/000005_microsoft_planner_integration.up.sql -> workspace_integrations`
- [LOCK] Workflow defaults key/category/color = pending/pending/amber (default), in_review/in_progress/blue, reviewed/in_progress/blue, approved/approved/emerald, rejected/rejected/rose. Up to 16 custom statuses, unique trimmed lowercase keys matching `^[a-z0-9][a-z0-9_-]{0,31}$` excluding all and not_applicable. Reserved keys retain categories. Trimmed label 1–64 characters. Colors slate, amber, blue, violet, emerald, rose, otherwise category fallback. At least one pending required. At most one default, category pending. No default -> first pending. Unknown public key -> Status unavailable, slate. `internal/asset/model.go -> DefaultWorkflowStatuses` · `internal/asset/validator.go -> ValidateWorkflowStatuses` · `internal/asset/workflow.go -> BuiltinWorkflowCategory` · `internal/asset/workflow.go -> PublicWorkflowStatus`
- [LOCK] Review stages include received, in_review, waiting_for_sender, reply_received, approved, rejected. Check results unverified, verified, not_applicable, invalid, needs_information. Default criteria completeness and eligibility. At most 12 with unique status-pattern IDs, nonblank labels <=200 characters and existing field references. `internal/submission/review.go -> ApplyReview` · `internal/submission/review.go -> validateReviewChecks` · `internal/asset/workflow.go -> EffectiveReviewCriteria` · `internal/asset/workflow.go -> ValidateReviewCriteria`
- [LOCK] Profile defaults full_name:text, nip_nup:text, whatsapp:phone, email:email, work_unit:select. All five included and initially required. Core types fixed, email always required. Up to 20 extra text/date/select fields. IDs unique `^[a-z][a-z0-9_-]{0,63}$` with stable known types. Label 1–100, hint <=300 characters. ONLY select may reference an option list by nonzero UUID. `internal/memberprofile/model.go -> defaultFields` · `internal/memberprofile/model.go -> validateFields` · `internal/memberprofile/model.go -> fieldID`
- [LOCK] File category image/video/audio/document/archive/other. Traffic event view/click/redirect, device Mobile/Tablet/Desktop, source real/fixture. Auth methods password/google. Google state purposes dashboard_login/link_account/public_page/public_microsite. `internal/fileasset/model.go -> CategoryImage` · `internal/traffic/model.go -> EventType` · `internal/traffic/model.go -> DeviceType` · `internal/traffic/model.go -> TrafficSource` · `internal/identity/user.go -> AuthMethod` · `internal/googleauth/store.go -> PurposeDashboardLogin`
- [LOCK] EmailQueueStatus = pending, processing, sent, failed, delivery_unknown, cancelled. Export formats csv/xlsx/pdf/zip. JobStatus constants queued, processing, completed, failed. Deletion also persists cancelled. `internal/notification/queue.go -> EmailQueueStatus` · `internal/report/model.go -> ExportJobRequest` · `internal/report/model.go -> JobStatus` · `internal/asset/store.go -> DeleteAsset`
- [LOCK] Synthetic examples. A dataset cell row `{"code":"0007","label":"North"}` retains leading zeros. A field `{"id":"route","type":"dropdown","label":"Route","required":true,"options":[{"id":"n","label":"North"}]}` can use immutable option labels. `internal/masterdata/model.go -> DataRow` · `internal/asset/model.go -> Field` · `internal/asset/model.go -> Choice`

### 3.3 Seed families and installation state

- [INTENTIONAL_RULE] Default FEB UI seed describes seven operational pages, Program Studi master data and 20 sample responses per page. Existing pages, including soft-deleted ones, are never refilled. Production excluded. Example template IDs overtime and forse-overtime. `internal/workspace/febui_seeder.go -> SeedDefaultFEBUIWorkspace` · `internal/asset/templates.go -> overtime` · `internal/asset/catalogs/feb-ui-forms.json -> forse-overtime`
- [LOCK] Sample refresh requires an active user, active membership, owner match and a source on the current sample workspace. Replace only that workspace’s projects and seed a fictional campus project in the same transaction. Sample data includes masters, option lists, pages published then made inactive, synthetic submissions, traffic and personal dashboards. `internal/sampleworkspace/campus_seed.go -> Refresh` · `internal/sampleworkspace/campus_seed.go -> seed` · `internal/sampleworkspace/campus_seed.go -> seedTraffic` · `internal/sampleworkspace/campus_seed.go -> seedCampusDashboard`
- [LOCK] HR starter Layanan SDM, slug layanan-sdm. Catalog declares 25 service pages, a searchable microsite, shared reference data and letter templates. Sections Administration, Recruitment, Remuneration and General. File assets and audit are optional for catalog access. `internal/hrservices/catalog.go -> ProjectName` · `internal/hrservices/catalog.go -> MicrositeSlug` · `internal/hrservices/catalog.go -> SectionAdministration` · `internal/hrservices/seed.go -> Service`
- [LOCK] Suite source example `bundle-academic-suite` -> masters students/departments, pages academic-certificate/document-legalization/leave-application and faculty-portal microsite. A persisted manifest version is SHA-256 hex of the complete catalog bytes. Include explicitly listed masters AND field dependencies. Remove raw check-in PINs, retain hashes, set ticket PIN expiry +24 h and missing countdown targets +21 d. Reject unresolved suite/page/portal/master. `internal/operations/suite-catalog.json -> bundle-academic-suite` · `internal/operations/catalog.go -> makeManifest`
- [LOCK] Idempotency scope = workspace, project, actor, suite_install, request_key. Fingerprint = SHA-256 hex of `suite-install:v1:<project-uuid>:<template-id>`. Reuse original manifest on exact replay. Mismatch -> `ErrConflict`. Queue operation + ordered steps + QUEUED event atomically. Resource IDs = UUIDv5 using operation UUID and step key. Steps dataset -> option lists for choice/dropdown/checkboxes with >=5 options OR a master binding -> page -> portal -> publish. `internal/operations/service.go -> Start` · `internal/operations/service.go -> fingerprint` · `internal/operations/service.go -> resourceID` · `internal/operations/service.go -> manifestSteps`
- [LOCK] Claim one due queued/retry_wait/cancel_requested or expired running job outside effective maintenance, oldest created_at then ID, skipping locked rows. 45s lease, attempts +1, running unless cancellation requested. Complete steps in order, renewing lease until succeeded. Generic INSTALLATION_FAILED retries after `5s * min(attempts,12)`, attempts >=5 -> needs_attention. PERMISSION_CHANGED, RESOURCE_CHANGED, MANIFEST_INVALID, PUBLISH_BLOCKED -> needs_attention immediately. `internal/operations/worker.go -> claim` · `internal/operations/worker.go -> processStep` · `internal/operations/worker.go -> markFailure`

### 3.4 Message template catalog

- [LOCK] Revision zero loads stock templates. Groups always come from the catalog. Save with nonnegative expected revision matching stored revision -> +1, else stale writes fail `ErrConflict`. Max 100 templates. Unique IDs `^[a-zA-Z0-9._-]{1,80}$`, fixed built-in group, automatic IDs equal group ID and cannot be removed. Name/body required, limits 100/5000 bytes. Subject required ONLY for email, no CR/LF, <=200 bytes. Telegram <=4096 characters. Validate `{{variable_name}}` against the group and require listed tokens in body. Substitute once. `internal/messagetemplate/service.go -> Load` · `internal/messagetemplate/service.go -> Save` · `internal/messagetemplate/service.go -> Validate` · `internal/messagetemplate/service.go -> Render`

| Group and source | Channel | Selectable | Stock IDs | Variables | Required in body |
|---|---|---|---|---|---|
| `internal/messagetemplate/catalog.json -> discussion_reply` | discussion | yes | `discussion.received`, `discussion.information`, `discussion.reviewed`, `discussion.follow-up` | `receipt_number`, `form_title`, `officer_name`, `status` | — |
| `internal/messagetemplate/catalog.json -> officer_whatsapp` | whatsapp | yes | `officer.standard`, `officer.urgent`, `officer.approval`, `officer.custom` | `officer_name`, `form_title`, `receipt_number`, `status`, `response_url`, `message_body` | `response_url` |
| `internal/messagetemplate/catalog.json -> respondent_whatsapp` | whatsapp | yes | `respondent.info_request`, `respondent.document_revision`, `respondent.status_update`, `respondent.custom_respondent` | `respondent_name`, `form_title`, `receipt_number`, `status`, `officer_message`, `reply_url` | `officer_message`, `reply_url` |
| `internal/messagetemplate/catalog.json -> respondent_confirmation` | whatsapp | no | `respondent_confirmation` | `respondent_name`, `form_title`, `receipt_number` | `receipt_number` |
| `internal/messagetemplate/catalog.json -> officer_notification` | email | no | `officer_notification` | `form_title`, `receipt_number`, `submitted_at`, `status`, `response_details`, `response_url` | `receipt_number`, `response_details`, `response_url` |
| `internal/messagetemplate/catalog.json -> respondent_receipt` | email | no | `respondent_receipt` | `form_title`, `receipt_number`, `submitted_at`, `status`, `response_details`, `verify_url` | `receipt_number`, `response_details`, `verify_url` |
| `internal/messagetemplate/catalog.json -> draft_resume` | email | no | `draft_resume` | `form_title`, `resume_url`, `expires_at` | `resume_url`, `expires_at` |
| `internal/messagetemplate/catalog.json -> discussion_link` | email | no | `discussion_link` | `form_title`, `receipt_number`, `status`, `response_url`, `expires_at` | `response_url`, `expires_at` |
| `internal/messagetemplate/catalog.json -> discussion_message` | email | no | `discussion_message` | `form_title`, `receipt_number`, `author_name`, `response_url` | `response_url` |
| `internal/messagetemplate/catalog.json -> clarification_dispatched` | email | no | `clarification_dispatched` | `form_title`, `receipt_number`, `officer_name`, `respondent_name`, `respondent_phone`, `officer_message`, `response_url` | `receipt_number`, `officer_message`, `response_url` |
| `internal/messagetemplate/catalog.json -> clarification_replied` | email | no | `clarification_replied` | `form_title`, `receipt_number`, `respondent_name`, `reply_text`, `file_count`, `response_url` | `receipt_number`, `reply_text`, `response_url` |
| `internal/messagetemplate/catalog.json -> channel_whatsapp` | whatsapp | no | `channel_whatsapp` | `form_title`, `receipt_number`, `submitted_at`, `status`, `response_details`, `response_url` | `receipt_number`, `response_details`, `response_url` |
| `internal/messagetemplate/catalog.json -> channel_telegram` | telegram | no | `channel_telegram` | `form_title`, `receipt_number`, `submitted_at`, `status`, `response_details`, `response_url` | `receipt_number`, `response_details`, `response_url` |

### 3.5 JSON shapes

[LOCK] The cited type names identify each model. Field names preserve exact JSON spelling. `key?` may be omitted, `type?` allows a nil pointer, `...Entry` expands Entry’s fields. Types are local to the cited package unless qualified. Model fields describe serialization before endpoint-specific privacy projection. Internal-only fields are excluded. JSONB columns retain the database nullability and defaults in section 5.

**Workspace and roles**

- `internal/workspace/workspace.go -> Workspace` `{id:uuid, name:string, slug:string, created_at:timestamp, updated_at:timestamp}`
- `internal/workspace/workspace.go -> Membership` `{workspace_id:uuid, user_id:uuid, role_id:string, is_active:bool, joined_at:timestamp}`
- `internal/workspace/workspace.go -> Role` `{id:string, workspace_id?:uuid?, name:string, description:string, is_builtin:bool, permissions:string[]}`
- `internal/workspace/workspace.go -> Project` `{id:uuid, workspace_id:uuid, name:string, description:string, color:string, is_archived:bool, created_at:timestamp, updated_at:timestamp}`
- `internal/workspace/workspace.go -> ProjectMembership` `{project_id:uuid, user_id:uuid, workspace_id:uuid, assigned_at:timestamp}`
- `internal/workspace/workspace.go -> WorkspaceUser` `{id:uuid, email:string, name:string, phone?:string, color:string, role_id:string, role_name:string, is_active:bool, joined_at:timestamp, project_ids?:uuid[]}`
- `internal/workspace/workspace.go -> WorkspaceSettings` `{id:uuid, name:string, slug:string, timezone:string, default_role_id:string, smtp_settings:map<string,any>, google_auth_allowed_domain:string, google_oauth_client_id:string, google_oauth_client_secret_set:bool, google_oauth_redirect_uri:string, updated_at:timestamp}`
- `internal/workspace/workspace.go -> Invitation` `{delivery?:string, id:uuid, workspace_id:uuid, workspace_name?:string, email:string, role_id:string, role_name?:string, project_ids?:uuid[], invited_by:uuid, invited_by_name?:string, expires_at:timestamp, accepted_at?:timestamp?, created_at:timestamp}`
- `internal/workspace/workspace.go -> PublicInvitationDTO` `{existing_account:bool, valid:bool, email:string, workspace_name:string, role_name:string, expires_at:timestamp}`
- `internal/identity/user.go -> User` `{id:uuid, email:string, name:string, phone?:string, color:string, is_active:bool, created_at:timestamp, updated_at:timestamp}`
- `internal/identity/user.go -> Session` `{id:string, user_id:uuid, workspace_id:uuid, csrf_token:string, auth_method:string, expires_at:timestamp, created_at:timestamp, last_seen_at:timestamp, revoked_at?:timestamp?}`
- `internal/identity/user.go -> UserProfile` `{id:uuid, email:string, name:string, phone?:string, color:string, workspace_id:uuid, workspace_name:string, workspace_timezone:string, role_id:string, role_name:string, permissions:string[], assigned_project_ids:string[]}`

**Assets, recovery and publication**

- `internal/asset/model.go -> Choice` `{parentValue?:string, id:string, label:string, route?:string}`
- `internal/asset/model.go -> FieldCondition` `{fieldId:string, operator:string, value?:string}`
- `internal/asset/model.go -> AssetAttachment` `{libraryAssetId:string, label?:string, displayMode?:string}`
- `internal/asset/model.go -> Field` `{dependsOnFieldId?:string, searchable?:bool, allowOther?:bool, literalOther?:bool, id:string, type:FieldType, label:string, description?:string, placeholder?:string, required:bool, options?:Choice[], optionListId?:string, format?:string, masterId?:string, masterVersion?:int, keyColumn?:string, lookupField?:string, lookupColumn?:string, sensitive?:bool, branching?:bool, defaultValue?:string, condition?:FieldCondition?, analysis?:FieldAnalysis?, attachments?:AssetAttachment[], referenceAttachments?:AssetAttachment[]}`
- `internal/asset/model.go -> FieldAnalysis` `{precision?:int?, measurement:string, unit?:string, aggregations?:string[], narrativeAllowed?:bool}`
- `internal/asset/model.go -> SharedReportSettings` `{enabled:bool, idScoped:bool, protected:bool, password?:string, passwordSet:bool, startAt?:string, endAt?:string, visibleFields?:string[], allowExport:bool}`
- `internal/asset/model.go -> PageSettings` `{locale?:string, startAt?:string, endAt?:string, collectResponses:bool, allowManual:bool, lockAutofill:bool, uniqueKey:bool, uniqueFieldId?:string, autoSave:bool, lockPrefill:bool, approval:bool, showTrackingStages?:bool, receipt:bool, whatsapp:bool, waPhone?:string, waMessage?:string, shareResults:bool, resultMode?:string, passingScore?:int, ticket:bool, checkinPin?:string, checkinPinSet?:bool, pinExpires?:string, report:SharedReportSettings, sectionRoutes?:map<string,string>, protected?:bool, requireUiSignIn?:bool, requiredGrant?:string, googleAllowedDomains?:string, password?:string, passwordSet?:bool, officers?:PageOfficer[], notifyOfficers?:bool, notifyOnlyOnDuty?:bool, enableQuickActions?:bool?, autoResponderEnabled?:bool?, respondentEmailFieldId?:string, respondentSubjectTemplate?:string, telegramEnabled?:bool, telegramBotToken?:string, telegramChatId?:string, telegramThreadId?:string, whatsappGatewayEnabled?:bool, whatsappGatewayUrl?:string, whatsappGatewayApiKey?:string, whatsappGatewayTarget?:string, respondentWhatsAppEnabled?:bool, respondentWhatsAppFieldId?:string, assignmentMode?:string, enableSlaTracking?:bool, slaHours?:int, escalateToEmail?:string, escalationTimeoutHours?:int, turnstileEnabled?:bool, patternEnabled?:bool, pattern?:SvgPatternConfig?, workflowStatuses?:WorkflowStatus[], workflowStatusCategories?:map<string,string>, reviewCriteria?:ReviewCriterion[], responseSummary?:ResponseSummary?, plannerEnabled?:bool, plannerConnectionId?:string, plannerPlanId?:string, plannerBucketId?:string, plannerSyncMode?:string, plannerIncludeSummary?:bool, plannerTitleTemplate?:string}`
- `internal/asset/model.go -> ResponseSummary` `{mode:string, fieldIds?:string[]}`
- `internal/asset/model.go -> WorkflowStatus` `{key:string, label:string, color:string, category:string, isDefault?:bool}`
- `internal/asset/model.go -> SvgPatternConfig` `{type:string, seed?:any, backgroundColor?:string, primaryColor?:string, secondaryColor?:string, opacity?:float64?, scale?:float64?, density?:string}`
- `internal/asset/model.go -> PageOfficer` `{id:string, userId?:string, email:string, name?:string, role?:string, startTime:string, endTime:string, days?:string[], notes?:string, active:bool}`
- `internal/asset/model.go -> MicroSlide` `{id:string, mediaId?:string, libraryAssetId?:string, url?:string, alt?:string, caption?:string}`
- `internal/asset/model.go -> MicroBlock` `{id:string, type:string, title:string, subtitle?:string, url:string, openInNewTab?:bool?, active:bool, clicks:int64, icon?:string, mediaId?:string, libraryAssetId?:string, posterMediaId?:string, posterLibraryAssetId?:string, slides?:MicroSlide[], autoplay?:bool?, intervalMs?:int, targetAt?:string, endedText?:string, mapQuery?:string, mapLabel?:string, address?:string, style?:string, bold?:bool, italic?:bool, align?:string, font?:string, fontSize?:string, color?:string, content?:string, spoiler?:bool, spoilerLabel?:string, buttonColor?:string, protectedKey?:string, protectedKeyHash?:string, protectedKeySet?:bool, catalogGroup?:string, catalogNumber?:string, catalogAliases?:string[], catalogBadge?:string, thumbnailUrl?:string, sectionId?:string, gridSpan?:string, slot?:string, headingLevel?:int}`
- `internal/asset/model.go -> MicroLayoutSection` `{id:string, kind:string, columns?:int, ratio?:string, align?:string, tone?:string, width?:string, showProfile?:bool, showSocials?:bool, search?:bool, presentation?:string, sticky?:bool, subnav?:bool, label?:string, readingProgress?:bool}`
- `internal/asset/model.go -> MicroLayout` `{version?:int, preset?:string, sections?:MicroLayoutSection[], maxWidth?:string, density?:string}`
- `internal/asset/model.go -> SocialItem` `{id:string, platform:string, label?:string, icon?:string, url:string, active:bool}`
- `internal/asset/model.go -> MicroDesign` `{bio:string, avatar?:string, avatarMediaId?:string, avatarLibraryAssetId?:string, background:string, secondary:string, foreground:string, mode:string, backgroundImage?:string, backgroundMediaId?:string, backgroundLibraryAssetId?:string, buttonStyle:string, radius:string, blocks?:MicroBlock[], socials?:map<string,string>, socialItems:SocialItem[], showAvatar?:bool?, showTitle?:bool?, showBio?:bool?, showSocials?:bool?, showBranding?:bool?, showClickCounts?:bool?, enableSearch?:bool, catalogLocale?:string, category?:string, font?:string, placement?:string, buttonColor?:string, buttonSize?:string, darkBackground?:string, backgroundStyle?:string, pattern?:SvgPatternConfig?, titleBold?:bool?, titleItalic?:bool?, titleAlign?:string, titleFont?:string, titleFontSize?:string, titleColor?:string, bioBold?:bool?, bioItalic?:bool?, bioAlign?:string, bioFont?:string, bioFontSize?:string, bioColor?:string, protected?:bool?, requireUiSignIn?:bool, googleAllowedDomains?:string, password?:string, passwordSet:bool, layout?:MicroLayout?}`
- `internal/asset/model.go -> ShortLinkSettings` `{target:string, protected:bool, password?:string, passwordSet:bool, expires?:string, utm?:map<string,string>, redirectMode?:string, delaySeconds?:int, statusCode?:int, openInNewTab?:bool, customTitle?:string, customMessage?:string, buttonLabel?:string, noticeText?:string, themeColor?:string, showBranding?:bool?, fallbackUrl?:string, maxClicks?:int, passQuery?:bool?, ogTitle?:string, ogDesc?:string}`
- `internal/asset/model.go -> Asset` `{id:uuid, workspaceId:uuid, projectId:uuid, ownerId:uuid, type:AssetType, title:string, description:string, slug:string, status:AssetStatus, banner:string, bannerType:string, color:string, favorite:bool, revision:int, views:int64, clicks:int64, ticketEnabled?:bool, approvalEnabled?:bool, createdAt:timestamp, updatedAt:timestamp}`
- `internal/asset/model.go -> AssetDraft` `{assetId:uuid, fields:Field[], settings:PageSettings, micro:MicroDesign, link:ShortLinkSettings, html:string, revision:int, updatedBy:uuid, updatedAt:timestamp}`
- `internal/asset/model.go -> PublishedVersion` `{id:uuid, assetId:uuid, version:int, title:string, description:string, slug:string, fieldsSnapshot:Field[], settingsSnapshot:PageSettings, microSnapshot:MicroDesign, linkSnapshot:ShortLinkSettings, publishedBy:uuid, publishedAt:timestamp, status:string}`
- `internal/asset/metadata.go -> Metadata` `{title?:string?, slug?:string?, description?:string?, banner?:string?, bannerType?:string?, color?:string?, favorite?:bool?}`
- `internal/asset/workflow.go -> ReviewCriterion` `{id:string, label:string, fieldIds?:string[], allowNotApplicable?:bool}`
- `internal/asset/working_copy.go -> WorkingCopy` `{copy_revision:int64, base_revision:int, updated_at:timestamp, expires_at:timestamp, draft?:AssetDraft?, metadata?:Metadata?}`
- `internal/asset/service.go -> SaveDraftRequest` `{fields:Field[], settings:PageSettings, micro:MicroDesign, link:ShortLinkSettings, html:string, expectedRevision:int, metadata?:Metadata?}`
- `internal/asset/templates.go -> Template` `{id:string, type:AssetType, title:string, shortTitle:string, category:string, description:string, color:string, popular:bool, sourceUrl?:string, fields:Field[], settings:PageSettings, micro?:MicroDesign}`

**Versioned master data**

- `internal/masterdata/model.go -> DataRow` `DataRow = map<string,string>`
- `internal/masterdata/model.go -> Dataset` `{id:string, workspace_id:string, project_id:string, title:string, description:string, key_column:string, columns:string[], version:int, archived:bool, row_count:int, created_at:timestamp, updated_at:timestamp}`
- `internal/masterdata/model.go -> DatasetVersion` `{id:string, dataset_id:string, version:int, key_column:string, columns:string[], row_count:int, rows?:DataRow[], created_by?:string, created_at:timestamp}`
- `internal/masterdata/model.go -> OptionList` `{id:string, workspace_id:string, project_id:string, name:string, options:string[], created_at:timestamp, updated_at:timestamp, publication:OptionListPublication}`
- `internal/masterdata/model.go -> OptionListPublication` `{official?:bool, aliases?:string[], projects?:string[], parents?:map<string,string>}`
- `internal/masterdata/model.go -> DuplicateEntry` `{key:string, count:int}`
- `internal/masterdata/model.go -> ImportPreview` `{columns:string[], sample_rows:DataRow[], total_rows:int, detected_key:string, duplicates:DuplicateEntry[], blank_keys:int, has_header:bool, delimiter?:string}`
- `internal/masterdata/model.go -> LookupResult` `{found:bool, key:string, dataset_id:string, version:int, data?:DataRow, field_values?:map<string,string>}`

**Member policies and profiles**

- `internal/memberprofile/model.go -> Field` `{id:string, label:string, hint?:string, type:string, required:bool, option_list_id?:string, options?:string[], source_updated_at?:timestamp?}`
- `internal/memberprofile/model.go -> OptionSource` `{id:uuid, name:string, options:string[], updated_at:timestamp}`
- `internal/memberprofile/model.go -> Policy` `{revision:int64, draft:Field[], active_revision:int64, active:Field[], option_lists:OptionSource[]}`
- `internal/memberprofile/model.go -> Self` `{email:string, fields:Field[], values:map<string,string>, revision:string}`
- `internal/memberprofile/model.go -> Entry` `{id:uuid, name:string, email:string, work_unit:string, category?:string, suspended:bool, pending_sign_in:bool, complete:bool, updated_at:timestamp}`
- `internal/memberprofile/model.go -> Detail` `{...Entry, revision:int64, fields:Field[], values:map<string,string>}`
- `internal/memberprofile/model.go -> Directory` `{members:Entry[], units:string[], categories:string[], fields:Field[], profile_revision:int64, has_more:bool}`
- `internal/memberprofile/model.go -> ImportRowInput` `{row:int, email:string, values:map<string,string>}`
- `internal/memberprofile/model.go -> ImportInput` `{mode:string, revision:int64, rows:ImportRowInput[]}`
- `internal/memberprofile/model.go -> ImportRowResult` `{row:int, email:string, name?:string, status:string, member_id?:string, errors?:map<string,string>}`
- `internal/memberprofile/model.go -> ImportSummary` `{total:int, create:int, update:int, skip:int, invalid:int, conflict:int, incomplete:int}`
- `internal/memberprofile/model.go -> ImportPreview` `{mode:string, revision:int64, fields:Field[], rows:ImportRowResult[], summary:ImportSummary, committed:bool}`

**Intake, review and discussion**

- `internal/submission/model.go -> SubmissionAnswer` `{field_id:string, type:string, label:string, value:any, pin_protected?:bool, lookup_verified?:bool}`
- `internal/submission/model.go -> Submission` `{review_revision:int64, review_data_revision:int64, review_stage:string, review_checks:ReviewCheck[], review_reason?:string, id:uuid, asset_id:uuid, workspace_id:uuid, project_id:uuid, version:int, status:string, receipt_number:string, idempotency_key?:string, unique_key_value?:string?, answers:map<string,SubmissionAnswer>, client_ip?:string, user_agent?:string, created_at:timestamp, updated_at:timestamp, checked_in_at?:timestamp?, ticket_revoked_at?:timestamp?, assigned_officer_id?:string, assigned_officer_name?:string, assigned_officer_email?:string, assigned_at?:timestamp?, sla_status?:string, is_sample:bool, timeline?:TimelineEvent[], anonymized_at?:timestamp?}`
- `internal/submission/model.go -> TimelineEvent` `{id:string, action:string, actor:string, actor_role?:string, detail:string, timestamp:timestamp, metadata?:map<string,any>}`
- `internal/submission/model.go -> SubmissionNote` `{id:uuid, submission_id:uuid, author_id:uuid, author_name:string, note:string, created_at:timestamp, audience?:string, attachments?:TicketAttachment[]}`
- `internal/submission/model.go -> TicketAttachment` `{id:uuid, name:string, size:int64}`
- `internal/submission/model.go -> UploadedFile` `{id:uuid, asset_id:uuid, submission_id?:uuid?, clarification_id?:uuid?, field_id?:string, original_name:string, stored_name:string, file_size:int64, mime_type:string, storage_path:string, created_at:timestamp, deleted_at?:timestamp?}`
- `internal/submission/model.go -> SubmitRequest` `{expected_version?:int, answers:map<string,any>, turnstile_token?:string}`
- `internal/submission/model.go -> SubmitResponse` `{success:bool, receipt:ReceiptCardDTO}`
- `internal/submission/model.go -> ReceiptCardDTO` `{tracking_token?:string, status_label:string, status_category:string, receipt_number:string, submission_id:uuid, asset_title:string, slug:string, version:int, status:string, submitted_at:timestamp, ticket_token?:string, summary:map<string,string>}`
- `internal/submission/review.go -> ReviewCheck` `{criterion_id:string, result:string, evidence:string[], note:string, checked_by?:string, checked_at?:timestamp, evidence_revision?:int64, invalidated?:bool}`
- `internal/discussion/model.go -> Mention` `{user_id?:string, officer_id?:string, name:string}`
- `internal/discussion/model.go -> Message` `{id:uuid, submissionId:uuid, authorName:string, roleLabel?:string, kind?:string, body:string, mentions?:Mention[], metadata?:map<string,any>, createdAt:timestamp}`

**File library and documents**

- `internal/fileasset/model.go -> FileAsset` `{id:uuid, workspaceId:uuid, projectId?:uuid?, ownerId:uuid, ownerName?:string, title:string, description:string, altText:string, slug:string, folder:string, tags:string[], category:string, originalName:string, mimeType:string, fileExt:string, sizeBytes:int64, sha256:string, meta?:json, visibility:string, allowDownload:bool, expiresAt?:timestamp?, maxDownloads?:int?, downloadCount:int64, viewCount:int64, scanStatus:string, revision:int, version:int, createdAt:timestamp, updatedAt:timestamp, deletedAt?:timestamp?}`
- `internal/fileasset/model.go -> FileAssetShare` `{id:uuid, workspaceId:uuid, fileAssetId:uuid, principalType:string, principalId:string, accessLevel:string, grantedBy:uuid, expiresAt?:timestamp?, createdAt:timestamp}`
- `internal/fileasset/model.go -> FileAssetUsage` `{id:uuid, workspaceId:uuid, fileAssetId:uuid, targetAssetId:uuid, targetKind:string, snapshotState:string, slot:string, createdAt:timestamp}`
- `internal/documentstudio/model.go -> MarginsMM` `{top:float64, right:float64, bottom:float64, left:float64}`
- `internal/documentstudio/model.go -> Letterhead` `{preset?:string, bannerWidthMm?:float64, bannerHeightMm?:float64, bannerTopMm?:float64, firstPageOnly?:bool, layout:string, logoSize:string, logoLeftAssetId?:string, logoRightAssetId?:string, line1:string, line2:string, line3:string, borderStyle:string}`
- `internal/documentstudio/model.go -> FieldRow` `{id:string, label:string, valueTemplate:string, condition?:asset.FieldCondition?}`
- `internal/documentstudio/model.go -> DocumentBlock` `{columns?:string[], cells?:string[][], useVerifiedRows?:bool, startNewPage?:bool, id:string, type:string, condition?:asset.FieldCondition?, title?:string, numberTemplate?:string, attachmentLabel?:string, subject?:string, recipientBlock?:string, showDateRight?:bool, body?:string, align?:string, intro?:string, rows?:FieldRow[], layout?:string, omitSignatureDate?:bool, cityTemplate?:string, roleTitle?:string, signerName?:string, signerNip?:string, signatureImageAssetId?:string, secondaryRoleTitle?:string, secondarySignerName?:string, secondarySignerNip?:string, libraryAssetId?:string, caption?:string, widthMm?:float64, items?:string[], sizeMm?:float64}`
- `internal/documentstudio/model.go -> DocumentTemplate` `{letterheadSource?:string, dateLocale?:string, purpose?:string, requiredFields?:string[], id:uuid, workspaceId:uuid, assetId:uuid, ownerId?:uuid?, name:string, isDefault:bool, isActive:bool, priority:int, matchRule?:asset.FieldCondition?, pageSize:string, fontFamily:string, fontSizePt:int, marginsMm:MarginsMM, defaultNumberPattern:string, letterhead:Letterhead, blocks:DocumentBlock[], revision:int, createdAt:timestamp, updatedAt:timestamp, updatedBy?:uuid?}`
- `internal/documentstudio/model.go -> IssuedDocument` `{id:uuid, workspaceId:uuid, assetId:uuid, submissionId:uuid, documentTemplateId?:uuid?, templateName:string, letterNumber:string, letterDate:string, issueCity:string, signerName:string, signerNip:string, signerTitle:string, format:string, issuedBy?:uuid?, issuedByName:string, issuedAt:timestamp, metadata?:map<string,any>}`
- `internal/documentstudio/model.go -> SignatoryPreset` `{id:string, label:string, roleTitle:string, signerName:string, signerNip:string, signatureImageAssetId?:string, isDefault:bool}`
- `internal/documentstudio/model.go -> DocumentSettings` `{revision:int, defaultCity:string, defaultNumberPattern:string, defaultDateLocale:string, footerTemplate:string, defaultPageSize:string, defaultFontFamily:string, defaultFontSizePt:int, defaultMarginsMm:MarginsMM, defaultLetterhead:Letterhead, defaultSignatories:SignatoryPreset[], requireApprovedBeforeIssue:bool, requireLetterNumber:bool, allowPrintExport:bool, allowDocxExport:bool, allowDocxPreviewWhenDisabled:bool}`

**Presentation and reporting**

- `internal/responsequery/presentation.go -> Presentation` `{widget_config_version?:int, revision:int, preset:string, hidden_columns:string[], column_order:string[], fields:string[], sort:Sort[], time_field:string, timezone:string, remapped:bool, dashboards:Dashboard[], preferred_dashboard_id:string}`
- `internal/responsequery/presentation.go -> Dashboard` `{kind?:string, config_version?:int, versions?:int[], widgets?:Widget[], id:string, name:string, preset:string, fields:string[], time_field:string, timezone:string, remapped:bool}`
- `internal/responsequery/widgets.go -> Widget` `{id:string, type:string, title:string, description?:string, fields:string[], measure?:string, variant?:string, span:int, remapped?:bool}`
- `internal/responsequery/model.go -> Sort` `{field:string, direction:string}`
- `internal/report/model.go -> ExportJob` `{id:uuid, workspaceId:uuid, projectId?:uuid?, assetId:uuid, requesterId:uuid, format:string, status:JobStatus, downloadToken?:string, fileName:string, fileSize:int64, rowCount:int, errorMessage?:string, expiresAt:timestamp, createdAt:timestamp, updatedAt:timestamp}`
- `internal/report/model.go -> ReportGrant` `{id:uuid, workspaceId:uuid, projectId:uuid, assetId:uuid, submissionId:uuid, expiresAt:timestamp, revokedAt?:timestamp?, createdAt:timestamp}`
- `internal/traffic/model.go -> TrafficEvent` `{id:uuid, workspaceId:uuid, projectId?:uuid?, assetId:uuid, eventType:EventType, targetUrl?:string, blockId?:string, channel:string, device:DeviceType, browser?:string, os?:string, referrer?:string, ipHash?:string, source:TrafficSource, createdAt:timestamp}`

**Message templates and jobs**

- `internal/messagetemplate/service.go -> Group` `{id:string, label:string, channel:string, selectable:bool, variables:string[], required:string[]}`
- `internal/messagetemplate/service.go -> Template` `{id:string, group:string, name:string, subject:string, body:string}`
- `internal/messagetemplate/service.go -> Document` `{revision:int, groups?:Group[], templates:Template[]}`
- `internal/notification/queue.go -> EmailQueueItem` `{asset_id?:uuid, purpose:string, updated_at:timestamp, expires_at?:timestamp?, id:uuid, workspace_id:uuid, recipient:string, subject:string, body_html:string, body_text:string, status:EmailQueueStatus, attempts:int, max_attempts:int, last_error?:string, next_attempt_at:timestamp, created_at:timestamp, sent_at?:timestamp?}`
- `internal/operations/catalog.go -> Suite` `{id:string, title:string, masterDatasetIds:string[], pageTemplateIds:string[], micrositeTemplateId:string}`
- `internal/operations/catalog.go -> MasterBlueprint` `{id:string, title:string, description:string, keyColumn:string, columns:string[], rows:masterdata.DataRow[]}`
- `internal/operations/catalog.go -> Manifest` `{pin_hashes?:map<string,string>, version:string, suite:Suite, pages:asset.Template[], portal:asset.Template, masters:MasterBlueprint[]}`
- `internal/operations/service.go -> Step` `{key:string, sequence:int, status:string, resource_type:string, resource_id:uuid, resource_revision:int, resource_owned:bool}`
- `internal/operations/service.go -> Operation` `{id:uuid, workspace_id:uuid, project_id:uuid, actor_id:uuid, executor_id:uuid, kind:string, template_id:string, status:string, error_code:string, attempts:int, created_at:timestamp, updated_at:timestamp, finished_at?:timestamp?, steps:Step[]}`

**Governance, archive and provider restore**

- `internal/governance/model.go -> SnapshotMeta` `{id:uuid, workspace_id:uuid, created_by?:uuid?, creator_name?:string, kind:string, format:string, filename:string, size_bytes:int64, table_count:int, record_count:int64, sha256:string, status:string, notes:string, created_at:timestamp}`
- `internal/dbbackup/archive.go -> Blob` `{table?:string, file_id:uuid, sha256:string, data:base64}`
- `internal/dbbackup/archive.go -> Archive` `{version:int, schema:int, scope:Scope, workspace_id:uuid, workspace_name:string, pin_key_id?:string, created_at:timestamp, tables:map<string,json[]>, files:Blob[]}`
- `internal/dbbackup/archive.go -> Capabilities` `{available:bool, server_allowed:bool, max_bytes:int64}`
- `internal/dbbackup/archive.go -> Preview` `{id:uuid, scope:Scope, workspace_name:string, created_at:timestamp, expires_at:timestamp, sha256:string, counts:map<string,int>, current_counts:map<string,int>, admin_accounts:string[], member_data_missing?:bool}`
- `internal/backup/manifest.go -> Manifest` `{schema_version:int, manifest_id:string, created_at:timestamp, source:Source, database:DatabaseSnapshot, objects:ObjectSnapshot, consistency:Consistency, retention:RetentionPolicy, recovery:RecoveryObjectives}`
- `internal/backup/manifest.go -> Source` `{deployment:string, region?:string, environment:string}`
- `internal/backup/manifest.go -> DatabaseSnapshot` `{provider:string, snapshot_id:string, wal_start_lsn?:string, wal_stop_lsn?:string, sha256:string, size_bytes:int64}`
- `internal/backup/manifest.go -> ObjectSnapshot` `{provider:string, bucket:string, inventory_key:string, versioned:bool, encryption:string, objects:ObjectDigest[]}`
- `internal/backup/manifest.go -> ObjectDigest` `{key:string, version_id?:string, sha256:string, size_bytes:int64}`
- `internal/backup/manifest.go -> Consistency` `{captured_at:timestamp, database_commit_lsn:string, object_inventory_etag:string}`
- `internal/backup/manifest.go -> RetentionPolicy` `{retain_days:int, immutable:bool, encryption_at_rest:bool}`
- `internal/backup/manifest.go -> RecoveryObjectives` `{rpo_seconds:int, rto_seconds:int}`
- `internal/backup/restore.go -> DatabaseRestoreResult` `{SnapshotID:string, CommitLSN:string, SHA256:string, SizeBytes:int64}`
- `internal/backup/restore.go -> ObjectVersionMapping` `{key:string, source_version_id:string, target_version_id:string}`
- `internal/backup/restore.go -> ObjectRestoreResult` `{bucket:string, encryption:string, objects:ObjectDigest[], version_mappings?:ObjectVersionMapping[]}`
- `internal/backup/restore_audit.go -> RestoreAudit` `{schema_version:int, audit_id:string, manifest_id:string, manifest_checksum:string, source_deployment:string, target_deployment:string, started_at:timestamp, completed_at:timestamp, outcome:string, failure_stage?:string, error?:string, expected_object_count:int, database:DatabaseRestoreResult, objects:ObjectRestoreResult}`
- `internal/backup/audit_sink.go -> AuditReceipt` `{AuditID:string, ManifestID:string, Checksum:string, AuditPath:string, ChecksumPath:string, Signature:string, SignaturePath:string}`
- `internal/backup/signed_manifest.go -> SignedManifest` `{Manifest:Manifest, Canonical:base64, Checksum:string, Signature:string}`

## 4. Storage, expiry and browser state

### 4.1 Binary content

- [LOCK] `STORAGE_BACKEND` = local by default or object, production requires object. U = absolute `UPLOAD_DIR` (default uploads). B = object bucket `OBJECT_STORAGE_BUCKET` (default tautan-uploads). Database storage_path holds the resolved path or key below. `internal/platform/config/config.go -> STORAGE_BACKEND` · `internal/platform/config/config.go -> UPLOAD_DIR` · `internal/platform/config/config.go -> OBJECT_STORAGE_BUCKET` · `cmd/api/main.go -> main`

| Family | Local path | Object key in B | Source |
|---|---|---|---|
| Submission or clarification | `U/<fileUUID><ext>` | `attachments/<fileUUID>` | `internal/submission/storage.go -> Save` · `internal/submission/object_storage.go -> objectStoragePrefix` · `internal/submission/object_storage.go -> Save` |
| Microsite | `U/microsite-media/<mediaUUID><ext>` | `microsite-media/<mediaUUID><ext>` | `internal/assetmedia/local_storage.go -> Save` · `internal/assetmedia/media.go -> objectStoragePrefix` · `internal/assetmedia/object_storage.go -> Save` |
| File library | `U/file-assets/<key>` | `file-assets/<workspaceUUID>/<assetUUID>/<freshUUID><ext>` | `internal/fileasset/local_storage.go -> objectKey` · `internal/fileasset/local_storage.go -> Save` · `internal/fileasset/object_storage.go -> Save` |
| Export | `U/exports/<artifact>` | `exports/<artifact>` | `internal/report/export_storage.go -> Save` · `internal/report/export_storage.go -> SaveStream` · `cmd/api/main.go -> NewObjectExportStorageFromClient` |

- [LEGACY_QUIRK] The file library persists the relative key including `file-assets/`. Its configured local base already ends in file-assets. Existing local files therefore resolve under `U/file-assets/file-assets/<workspaceUUID>/<assetUUID>/...`. `cmd/api/main.go -> fileasset.NewLocalStorage` · `internal/fileasset/local_storage.go -> objectKey` · `internal/fileasset/local_storage.go -> safeStoragePath`
- [LOCK] Local attachment, media and file library saves create private 0600 staging files, then rename to commit. Attachment startup removes top-level nonsymlink .tmp files aged >=24 h. Legacy `uploads/<UUID...>` paths resolve against the configured root. Reject escaped paths. Imported object keys may change UUID ONLY IF server-owned stored_name matches the new key, ELSE `ErrFileNotFound`. `internal/submission/storage.go -> Save` · `internal/assetmedia/local_storage.go -> Save` · `internal/fileasset/local_storage.go -> Save` · `internal/submission/storage.go -> cleanupOrphanedTempFiles` · `internal/submission/storage.go -> safeStoragePath` · `internal/submission/object_storage.go -> persistedObjectKey`
- [INTENTIONAL_RULE] Uploaded deletion time doubles as orphan reservation. Defaults hourly sweep, 24 h retention, 15 min reservation. Reconcile pending cleanup rows first. Reserve ONLY IF submission AND clarification absent, older than cutoff, unreserved OR stale lease, live asset, and outside effective maintenance. Remove blob before metadata. Missing blob accepted. Unexpected deletion failure releases reservation. Metadata delete rechecks both links. `internal/platform/config/config.go -> ORPHAN_RETENTION` · `internal/platform/config/config.go -> ORPHAN_CLEANUP_INTERVAL` · `internal/submission/service.go -> DefaultOrphanReservationLease` · `internal/submission/service.go -> CleanupOrphanUploads` · `internal/submission/store_uploads.go -> ReserveOrphanUploads` · `internal/submission/store_uploads.go -> DeleteUploadedFile`
- [INTENTIONAL_RULE] Draft media reads exclude deleted rows. Public resolution allows a soft-deleted object ONLY IF referenced by active Published microsite snapshot through avatar, background, block media, poster or slide. `internal/assetmedia/sql_store.go -> GetMedia` · `internal/assetmedia/sql_store.go -> GetPublishedMedia`
- [LOCK] File metadata edits increment revision. Soft delete requires manage access and exact revision, sets deleted_at and increments revision. Replacement increments version AND revision and sets scan status clean. For positive size delta, both workspace and owner totals plus delta must fit quotas, including soft-deleted bytes, ELSE `ErrQuotaExceeded`. `internal/fileasset/store.go -> Update` · `internal/fileasset/store.go -> SoftDelete` · `internal/fileasset/store.go -> ReplaceContent`
- [LOCK] Export display name `<lowercase-slug>-export-<first8-job-uuid>.<format>`. Leased artifact `<jobUUID>-<leaseUUID>.<format>`. ZIP streams use same identity. Legacy relative uploads/exports accepted for matching names. Cleanup skips effective maintenance, considers artifacts older than 24 h, locks path, retains unexpired or queued/processing references. Nonsymlink temporary `tautan-file-export-<digits>.zip` and `tautan-file-download-<digits>.zip` age out after 24 h. `internal/report/service.go -> CreateExportJob` · `internal/report/service.go -> processExportJob` · `internal/report/file_zip.go -> createFileArchive` · `internal/report/artifact_cleanup.go -> artifactBase` · `internal/report/artifact_cleanup.go -> CleanupArtifacts` · `internal/report/artifact_cleanup.go -> cleanupTemporaryArchives`

### 4.2 Lifetimes, caches and leases

| State | Expiration or invalidation | Source |
|---|---|---|
| [LOCK] Traffic analytics | Process-local, asset UUID key, hit IF age <30s. Sweep every minute. Successful synchronous write evicts asset, batch flush evicts affected assets, fixture load invalidates all. Async capacity 5000, 10ms flush timer. Saturation increments dropped count and returns false. | `internal/traffic/service.go -> NewService` · `internal/traffic/service.go -> GetAssetAnalytics` · `internal/traffic/service.go -> worker` · `internal/traffic/service.go -> RecordEventAsync` · `internal/traffic/service.go -> RecordEvent` · `internal/traffic/service.go -> SeedFixtures` |
| [LOCK] Rate buckets | PostgreSQL key = hex SHA-256. Window in whole seconds, fallback 60s IF <1. New window resets attempts to 1. Else min(old+1,max+1). Permit IF attempts <=max. Memory fallback prunes buckets older than 10 min when count >500. | `internal/platform/http/rate_limiter.go -> Allow` · `internal/platform/http/rate_limiter.go -> PostgresRateLimiter` · `internal/platform/http/rate_limiter.go -> MemoryRateLimiter` |
| [LOCK] Staff sessions | Session ID is SHA-256 of token. 7 d lifetime, 12 h idle cutoff, revoked excluded. Last-seen write throttled to 1 min. Password change preserves current session and revokes others. Staff invites expire after 24 h. | `internal/identity/user.go -> Session` · `internal/identity/session.go -> SessionDuration` · `internal/identity/user.go -> SessionIdleTimeout` · `internal/identity/store.go -> GetSessionByID` · `internal/identity/service.go -> sessionTouchInterval` · `internal/platform/db/compatibility_integration_test.go -> TestPasswordChangeRevokesOtherSessionsAtomically` · `internal/workspace/service.go -> createStaffInvitation` |
| [LOCK] Google | OAuth state 10 min, consume once if unexpired by recording consumed_at, else ErrInvalidState. Visitor session 12 h absolute, 4 h idle. Provider clients cached by connection configuration in process, no TTL in this cache. | `internal/googleauth/store.go -> OAuthStateTTL` · `internal/googleauth/store.go -> ConsumeOAuthState` · `internal/googleauth/store.go -> VisitorSessionDuration` · `internal/googleauth/store.go -> VisitorIdleTimeout` · `internal/googleauth/service.go -> providerCache` |
| [INTENTIONAL_RULE] Sheets OAuth | Uses planner_oauth_states. TTL 10 min. DELETE an unexpired matching state before comparing workspace and nonempty bound session. Missing/mismatch -> ErrOAuthStateInvalid. | `internal/sheets/oauth.go -> StartOAuth` · `internal/sheets/oauth.go -> oauthStateTTL` · `internal/sheets/oauth.go -> CompleteOAuth` |
| [LOCK] Email lookup | Challenge 10 min, scope = workspace + asset + version + field + key digest. Lock row. Require unused AND attempts <5 AND unexpired AND matching key/code digests. Success sets used_at, issues 600s grant. Invalid comparison increments attempts, 403 INVALID_CODE. Storage failure 503 LOOKUP_UNAVAILABLE. | `internal/platform/http/lookup_otp.go -> HandleLookupOTPStart` · `internal/platform/http/lookup_otp.go -> HandleLookupOTPVerify` · `internal/platform/http/lookup_otp.go -> grant` |
| [LOCK] Discussion | Link token 14 d, exchanged session 12 h. Rotate session hash on exchange. | `internal/discussion/model.go -> DefaultTokenTTL` · `internal/discussion/model.go -> DefaultSessionTTL` · `internal/discussion/service.go -> Exchange` |
| [LOCK] Clarification, resume, notification | Clarification default 7 d, saved draft resume default 7 d. Notification action default 7 d and file download default 2 h on zero duration. | `internal/submission/service.go -> CreateClarification` · `internal/platform/http/draft_token.go -> GenerateResumeDraftToken` · `internal/notification/action_token.go -> GenerateActionTokenWithOfficerID` · `internal/notification/action_token.go -> GenerateFileDownloadTokenWithWorkspace` |
| [LOCK] Shared access | Report grant <=0 defaults to 15 min, cap 24 h. Export token 24 h. Library password grant 12 h bound to slug and password hash. | `internal/report/service.go -> IssueReportGrant` · `internal/report/service.go -> CreateExportJob` · `internal/platform/http/file_asset_share_handler.go -> HandleUnlockPublicLibrary` |

### 4.3 Browser storage

- [LOCK] Browser role IDs super/admin/editor/analyst/staff map to super_admin/admin/content_editor/data_analyst/field_staff. Changing the backend actor clears process-memory recovery revisions, conflicts, staged copies, acknowledgements and asset persistence state. `web/src/lib/go-api.ts -> roleMap` · `web/src/lib/go-api.ts -> reverseRoleMap` · `web/src/lib/go-api.ts -> setRecoveryActor`
- [LOCK] Local `tautan-workspace-v1` stores a redacted demo workspace at version 2 ONLY in demo mode. Newer version rejected. Failed migration parse falls back to seed, failed merge keeps current state. Selected invalid-account errors remove the entry, other rehydration errors block writes pending recovery. Local `tautan-simulation-v1` holds latency, lookupNotFound, submissionFailure, clockMode, customDate and sound. `web/src/lib/store.ts -> safeStorage` · `web/src/lib/store.ts -> onRehydrateStorage` · `web/src/lib/simulation.ts -> useSimulation`
- [LOCK] Browser `Answers = map<string,string or string[]>`. Portable workspace fields (array caps in parentheses) are assets (2000), responses (30000), masters (200, history <=200 each), projects (500), users (500), roles (100), audit (10000), traffic (50000), optionLists (300, <=1000 options each), features:map<string,boolean>, currentUserId:string, activeProject:string, workspaceName:string, workspaceTimezone:string and defaultRoleId?:string. Missing traffic is generated. Validate distinct IDs, asset slugs, response serials, references and active user. Nonempty user lists require active super. Supplied link traffic must total recorded clicks. Redaction clears asset and SMTP passwords, check-in PIN, messaging keys and protected block keys. `web/src/lib/types.ts -> Answers` · `web/src/lib/workspace-schema.ts -> workspaceSchema` · `web/src/lib/workspace-schema.ts -> parseWorkspace` · `web/src/lib/workspace-schema.ts -> redactWorkspaceSecrets` · `web/src/lib/portability.ts -> workspaceData`
- [LOCK] Portable demo DTO `{schema:"tautan-prototype-v2",exportedAt:string,workspace:WorkspaceData,drafts:map<string,Answers>,preferences:map<string,string or boolean>,simulation:{latency:0 or 300 or 1500,lookupNotFound:bool,submissionFailure:bool,clockMode:live/day/week/custom,customDate:string,sound:bool}}`. Reject text length >8,000,000, reserved __proto__/prototype/constructor keys, unknown draft assets and invalid envelope. v1 -> synthesize missing current user from active super or fallback alex, project all, empty drafts/preferences, default simulation. Restore requires demo super and attempts to roll back browser writes on failure. `web/src/lib/portability.ts -> PortableSnapshot` · `web/src/lib/portability.ts -> parseSnapshot` · `web/src/lib/portability.ts -> restoreSnapshot`
- [LOCK] Session key `draft-v2:tautan-respondent-<assetID>:<visitorContext or tab>`. Browser autosave ONLY outside preview, with autoSave AND visitor context IF sign-in required. Store `{version:1,savedAt:epochMilliseconds,answers:Answers}`. Filter sensitive fields, lookupField, pin, lookup and file before write and on read. Drop entries older than 7 d. Obsolete local `tautan-respondent-` keys are cleared. `web/src/views/form-preview.tsx -> RespondentForm` · `web/src/views/form-preview.tsx -> browserDraftFields` · `web/src/views/form-preview.tsx -> loadStoredRespondentDraft` · `web/src/views/form-preview.tsx -> saveStoredRespondentDraft`
- [LOCK] Draft reader requires version and savedAt keys but accepts any version value. Expiry applies ONLY IF savedAt is numeric. `web/src/views/form-preview.tsx -> loadStoredRespondentDraft`
- [LOCK] Session draft key + `-attempt` stores `{fingerprint:string,key:UUID}`. Fingerprint = hex SHA-256 of UTF-8 JSON `{version:asset.revision,answers:finalAnswers sorted by field ID using localeCompare}`. Reuse key for identical fingerprint. Change -> fresh UUID. Successful submit removes draft and attempt. `web/src/views/form-preview.tsx -> RespondentForm`
- [LOCK] Session navigation keys `tautan:returnTo`, `tautan:tracking-return:<slug>` and `tautan:clarification-return:<page>` retain route or pending access across sign-in. Suite journals `tautan-server-suite:<user>:<project>:<bundle>` and legacy `tautan-suite-attempt:<user>:<project>:<bundle>` retain opaque retry IDs, removed after confirmation. `web/src/App.tsx -> canonicalWorkspaceRoute` · `web/src/views/request-tracking.tsx -> RequestTracking` · `web/src/views/respondent-clarification.tsx -> RespondentClarification` · `web/src/components/create-asset.tsx -> installationKeys` · `web/src/lib/solution-bundles.ts -> journalKey`
- [LOCK] Auto-lock defaults off. Local `tautan-ui:idle-lock-enabled`, `tautan-ui:admin-idle-timeout` (900s), `tautan-ui:pages-idle-timeout` (30s), `tautan-session:is-locked`. Legacy `tautan-ui:idle-lock-timeout` accepted for admin IF >60s. `web/src/components/idle-lock.tsx -> IdleLockProvider` · `web/src/lib/idle-timer.ts -> getStoredAdminTimeout` · `web/src/lib/idle-timer.ts -> getStoredPagesTimeout`
- [LOCK] Local preferences under `tautan-ui:` include asset-scope-<type>, asset-view-<type>, project-favorites:<scope>, project-recent:<scope> and sample-workspace-banner. Local `tautan-form-lang:<assetID>` stores language. Local `tautan_read_<submissionID>_clarif` and `tautan_read_<submissionID>_notes` hold millisecond read markers. Discussion reads have separate submission + user SQL rows. `web/src/hooks/use-local-preference.ts -> useLocalPreference` · `web/src/views/assets.tsx -> Assets` · `web/src/components/project-filter.tsx -> ProjectFilter` · `web/src/lib/sample-banner-preference.ts -> STORAGE_KEY` · `web/src/views/form-preview.tsx -> FormPreview` · `web/src/components/page-response-insights.tsx -> PageResponsePanel` · `migrations/000006_response_delegation_and_staff_chat.up.sql -> submission_discussion_reads`

### 4.4 Snapshots and backup transfer

- [LOCK] Governance snapshots persist metadata and payload together. The metadata DTO excludes payload. Model kinds manual/scheduled/pre_reset, formats sql/json and statuses verified/archived/restored. `internal/governance/model.go -> SnapshotMeta` · `internal/governance/store.go -> CreateSnapshotRecord`
- [LOCK] Transfer scope workspace or server. Require current user + workspace + session, active user, active super_admin membership and nonsample workspace. Server scope additionally requires active super_admin membership in every nonsample workspace. Failure -> `ErrForbidden`. `internal/dbbackup/service.go -> authorize` · `internal/platform/authz/sql_authz.go -> IsServerSuperAdmin`
- [LOCK] Workspace archive includes exactly these 30 tables in order. projects, project_memberships, assets, asset_drafts, asset_published_versions, response_presentations, datasets, dataset_versions, dataset_rows, option_lists, member_profile_policies, member_profile_versions, member_profile_option_lists, member_profiles, member_service_grants, page_stage_tags, submissions, submission_notes, submission_clarifications, submission_discussion_messages, uploaded_files, microsite_media, file_assets, file_asset_shares, file_asset_usages, document_templates, issued_documents, traffic_events, microsite_block_clicks, action_token_uses. Scope by workspace directly or through parent IDs. `internal/dbbackup/catalog.go -> contentTables`
- [LOCK] Server archive prepends workspaces, users, password_credentials, workspace_features, roles, role_permissions, memberships and appends audit_events. Both scopes include ONLY undeleted uploads linked to a submission OR clarification, and live microsite media OR media used by active snapshots. For each table in order, hash UTF-8 table name + NUL then each raw row JSON + NUL ordered by its JSONB text. Fingerprint = hex SHA-256. `internal/dbbackup/catalog.go -> fullPrefix` · `internal/dbbackup/catalog.go -> tables` · `internal/dbbackup/catalog.go -> activeOrPublishedMediaFilter` · `internal/dbbackup/service.go -> predicate` · `internal/dbbackup/service.go -> snapshot`
- [LOCK] Current archive version 2. Password 12–1024 bytes. Maximum encrypted input 128 MiB, pre-encryption JSON <=128 MiB minus 64 bytes, rows <=200000. Format `TAUTAN-DB-1\n` + 16-byte random salt + nonce + AES-GCM ciphertext/tag with magic as associated data. Argon2id iterations 3, memory 65536 KiB, parallelism 1, 32-byte key. Reject trailing values or unknown envelope fields. `internal/dbbackup/archive.go -> archiveVersion` · `internal/dbbackup/archive.go -> Encode` · `internal/dbbackup/archive.go -> Decode` · `internal/dbbackup/archive.go -> encrypt` · `internal/dbbackup/archive.go -> maxRows`
- [INTENTIONAL_RULE] Archive versions 1 and 2 accepted. Running schema 21 admits archive schemas 14–21, 38, 39, 53–58 ONLY. Apply the following missing-field defaults before strict validation. `internal/dbbackup/catalog.go -> archivePredecessorAllowlist` · `internal/dbbackup/catalog.go -> validateArchive` · `internal/dbbackup/service.go -> Inspect`

```text
v1 archive -> fill absent member tables with []
              reject IF current member data exists (ErrMemberBackupIncomplete)
always -> fill missing discussion messages with []
1 < schema < 47 -> missing microsite media []
1 < schema < 54 -> missing clarifications []
schema < 7 OR schema >=38 -> absent file asset/share/usage tables []
schema < 11 OR schema >=38 -> absent template and issuance tables []
schema differs from current ->
    document letterhead_source/date_locale/purpose "", required_fields []
    option publication {}, note audience internal, attachments []
    workspace ticket_sla_calendar, asset_settings, document_settings {}, timezone Asia/Jakarta
    feature updated_at 1970-01-01T00:00:00Z, stage tags [], draft stage_tag_revision 1
    submission is_sample and collection_only false, tracking hashes ""
1 < schema <56 -> workspace message_templates {}
1 < schema <57 ->
    review_revision and review_data_revision 1, checks [], reason "", criterion_ids []
    stage = matching approved/rejected status, reviewed -> in_review, otherwise received
    recognized final workflow category overrides status
    pending clarification AND nonfinal -> waiting_for_sender
```

- [LOCK] Validate exact table names and row column sets after normalization. Check ownership and parent references within archive. Require one blob per file row, matching table + nonzero UUID, digest and size cap (10 MiB uploads, 128 MiB media/library). Missing blob table defaults to uploaded_files. Server archive requires workspaces and an active super admin. Errors include `ErrInvalid`, `ErrLimit`, `ErrSchema` and `ErrScope`. `internal/dbbackup/catalog.go -> validateArchive` · `internal/dbbackup/service.go -> validateColumns`
- [LOCK] Import state machine below. `internal/dbbackup/service.go -> Inspect` · `internal/dbbackup/service.go -> readStage` · `internal/dbbackup/service.go -> Confirm` · `internal/dbbackup/service.go -> Restore` · `internal/dbbackup/service.go -> Cancel` · `internal/dbbackup/service.go -> RunCleanup` · `internal/dbbackup/archive.go -> ConfirmationPhrase`

```text
inspect -> discard expired and this user’s preceding review/confirmed rows
        -> sealed review bound to workspace + user + session, expires in 15 min
missing, expired or cancelled review -> ErrExpired
confirm -> require acknowledgement, review state, matching file digest and authorization
        -> confirmed with digest of 32 random bytes encoded as hex
restore -> require acknowledgement, valid token, confirmed state and exact phrase
           RESTORE WORKSPACE or RESTORE SERVER, ELSE ErrConfirmation
        -> authorize, decrypt, require original protected PIN key IF bound (ErrPINKey)
        -> scan when configured, stage new blobs, rewrite physical paths
        -> transaction, try lock 920261014, lock review, recheck identity, hashes,
           authorization, maintenance (ErrMaintenance), accounts and live fingerprint
           lock unavailable or drift -> ErrConflict
        -> queue old physical files for cleanup
        -> server replaces workspaces, users and roles with dependent rows
           workspace replaces scoped content, clears mail, invites, health and trash policies
        -> insert rows in catalog order, defer active policy pointers until versions exist
        -> protect legacy response PINs, restore pointers, revoke workspace sessions on workspace import
        -> record database_imported, clear staged payload and confirmation hash, mark completed
        -> remove staging cleanup entries, commit
uncertain commit -> ErrUnconfirmed, retain copied blobs
cancel review/confirmed -> cancelled, empty payload, NULL confirmation hash
every minute -> delete expired reviews
```

### 4.5 Provider restore evidence

- [LOCK] Provider manifest schema 1 binds snapshot and versioned object inventory. Require UUID manifest ID, source deployment/environment, database provider/snapshot/checksum/size, object provider/bucket/inventory, unique trimmed key + version pairs, nonnegative sizes and SHA-256 checksums. Require UTC capture <= UTC creation, commit LSN and inventory ETag. Immutable encrypted retention >0 days and `0 < RPO <= RTO` seconds. Valid clock interval `created_at <= now < created_at + retain_days`. Production excludes development/test, requires WAL start/stop and object encryption metadata. `internal/backup/manifest.go -> Validate` · `internal/backup/manifest.go -> ValidateAt` · `internal/backup/manifest.go -> ValidateProduction`
- [LOCK] Authenticate canonical JSON with HMAC-SHA256 and manifest checksum SHA-256. Manifest and audit keys must be distinct and each >=32 bytes. Target deployment must differ from source ignoring case. IF a target bucket is supplied, require it to differ too. Match snapshot, commit LSN, database size and hash, target bucket and encryption, unique object count, identities, sizes and hashes. A new version ID requires an unambiguous source-to-target mapping. Mismatch -> `ErrRestoreVerification`. `internal/backup/manifest.go -> Sign` · `internal/backup/manifest.go -> Checksum` · `internal/backup/restore_executor.go -> ExecuteSignedRestore` · `internal/backup/restore.go -> PlanRestore` · `internal/backup/restore.go -> PlanRestoreForTarget` · `internal/backup/restore.go -> VerifyRestoreResult`
- [LOCK] Verify and append the signed verified/failed audit before cutover. File sink creates `<root>/<auditID>.json`, `.sha256` and `.sig` sidecars without overwriting. Remove files created by the failed append on sidecar failure. PostgreSQL also defines a separate append-only restore_audit_records relation. `internal/backup/restore_executor.go -> ExecuteSignedRestore` · `internal/backup/restore_persistence.go -> PersistSignedRestoreAudit` · `internal/backup/restore_audit_signing.go -> Verify` · `internal/backup/signed_audit_sink.go -> AppendSigned` · `migrations/000001_initial_schema.up.sql -> restore_audit_records`

## 5. PostgreSQL entity catalog

- [LOCK] Net schema after applying v1 through v21 in order, including ALTER and DROP effects. 73 application tables + 1 ledger, 724 columns, 74 primary keys, 143 foreign keys, 21 unique constraints, 56 checks, 116 explicit indexes (18 unique), 28 triggers. Counts include the ledger and exclude the view. Each entity’s source line governs its entire block. `migrations/VERSION -> 21` · `internal/platform/db/migrator.go -> EnsureSchemaMigrationsTable`
- The first source defines the base. A later version beside a column or clause indicates its addition or last change. NO forbids NULL. A dash denotes no explicit default or no inline constraint. PK and FK flags identify participants. Ordered key sets appear below each table. Ordinary indexes use B-tree. ON UPDATE defaults to NO ACTION. Only explicitly deferred FKs are deferred. SQL expressions omit redundant casts. The trigger procedures are defined in section 2.
- [LOCK] `active_assets` is a security-invoker view of every listed assets column WHERE `deleted_at IS NULL`. `migrations/000001_initial_schema.up.sql -> active_assets`

### 5.1 Migration and coordination

#### schema_migrations

[LOCK] ledger `internal/platform/db/migrator.go -> EnsureSchemaMigrationsTable`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `version` | `bigint` | NO | — | PK |
| `name` | `text` | NO | — | — |
| `applied_at` | `timestamptz` | NO | `now()` | — |
| `checksum` | `text` | YES | — | — |

- `PRIMARY KEY (version)`

#### platform_metadata

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> platform_metadata`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `key` | `varchar(64)` | NO | — | PK |
| `value` | `text` | NO | — | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |

- `platform_metadata_pkey` `PRIMARY KEY (key)`

#### maintenance_states

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> maintenance_states`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `scope_id` | `uuid` | NO | — | PK |
| `status` | `text` | NO | — | — |
| `revision` | `bigint` | NO | `1` | — |
| `message` | `varchar(240)` | NO | `'Scheduled maintenance. Please try again later.'` | — |
| `starts_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `actor_id` | `uuid` | NO | — | — |
| `active_at` | `timestamptz` | YES | — | — |

- `maintenance_states_status_check` `CHECK status IN ('off', 'scheduled', 'draining', 'active')`
- `maintenance_states_pkey` `PRIMARY KEY (scope_id)`

#### runtime_heartbeats

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> runtime_heartbeats`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `instance_id` | `uuid` | NO | — | PK |
| `kind` | `text` | NO | — | PK |
| `observed_at` | `timestamptz` | NO | `now()` | — |

- `runtime_heartbeats_kind_check` `CHECK kind IN ('suite', 'email', 'export')`
- `runtime_heartbeats_pkey` `PRIMARY KEY (instance_id, kind)`
- `INDEX runtime_heartbeats_age (observed_at)`

#### cleanup_observations

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> cleanup_observations`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `instance_id` | `uuid` | NO | — | PK |
| `observed_at` | `timestamptz` | NO | `now()` | — |
| `failed` | `boolean` | NO | — | — |

- `cleanup_observations_pkey` `PRIMARY KEY (instance_id)`

### 5.2 Identity and access

#### users

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> users`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `email` | `varchar(255)` | NO | — | — |
| `name` | `varchar(255)` | NO | — | — |
| `color` | `varchar(32)` | NO | `'#10b981'` | — |
| `is_active` | `boolean` | NO | `true` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `phone` | `varchar(64)` | NO | `''` | — |

- `users_email_key` `UNIQUE (email)`
- `users_pkey` `PRIMARY KEY (id)`
- `UNIQUE INDEX idx_review1910_users_email_casefold (lower(email))`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### password_credentials

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> password_credentials`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `user_id` | `uuid` | NO | — | PK FK |
| `password_hash` | `text` | NO | — | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |

- `password_credentials_pkey` `PRIMARY KEY (user_id)`
- `password_credentials_user_id_fkey` `FK (user_id) -> users(id) ON DELETE CASCADE`

#### sessions

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> sessions` · v10 `migrations/000010_google_ui_sign_in.up.sql -> sessions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `varchar(64)` | NO | — | PK |
| `user_id` | `uuid` | NO | — | FK |
| `workspace_id` | `uuid` | NO | — | FK |
| `csrf_token` | `varchar(64)` | NO | — | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `last_seen_at` | `timestamptz` | NO | `now()` | — |
| `revoked_at` | `timestamptz` | YES | — | — |
| `auth_method` (v10) | `varchar(32)` | NO | `'password'` | — |

- `sessions_pkey` `PRIMARY KEY (id)`
- `sessions_user_id_fkey` `FK (user_id) -> users(id) ON DELETE CASCADE`
- `sessions_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_sessions_expires_at (expires_at)`
- `INDEX idx_sessions_user_workspace (user_id, workspace_id) WHERE (revoked_at IS NULL)`

#### recovery_tokens

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> recovery_tokens`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `user_id` | `uuid` | NO | — | FK |
| `token_hash` | `varchar(64)` | NO | — | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `used_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `recovery_tokens_pkey` `PRIMARY KEY (id)`
- `recovery_tokens_user_id_fkey` `FK (user_id) -> users(id) ON DELETE CASCADE`
- `INDEX idx_review1910_recovery_tokens_user (user_id)`

#### workspaces

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> workspaces` · v7 `migrations/000007_file_assets_module.up.sql -> workspaces` · v9 `migrations/000009_workspace_timezone.up.sql -> workspaces` · v11 `migrations/000011_document_studio_module.up.sql -> workspaces` · v14 `migrations/000014_ticket_messages.up.sql -> workspaces` · v16 `migrations/000016_google_auth_domain_and_random_svg.up.sql -> workspaces` · v17 `migrations/000017_google_oauth_config.up.sql -> workspaces`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `name` | `varchar(255)` | NO | — | — |
| `slug` | `varchar(100)` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `default_role_id` | `varchar(64)` | YES | `'content_editor'` | — |
| `smtp_settings` | `jsonb` | YES | `'{}'` | — |
| `sample_owner_id` | `uuid` | YES | — | FK |
| `sample_source_id` | `uuid` | YES | — | FK |
| `message_templates` | `jsonb` | NO | `'{}'` | — |
| `asset_settings` (v7) | `jsonb` | NO | `'{}'` | — |
| `timezone` (v9) | `varchar(64)` | NO | `'Asia/Jakarta'` | — |
| `document_settings` (v11) | `jsonb` | NO | `'{}'` | — |
| `ticket_sla_calendar` (v14) | `jsonb` | NO | `'{}'` | — |
| `google_auth_allowed_domain` (v16) | `text` | NO | `''` | — |
| `google_oauth_client_id` (v17) | `text` | NO | `''` | — |
| `google_oauth_client_secret_enc` (v17) | `text` | NO | `''` | — |
| `google_oauth_redirect_uri` (v17) | `text` | NO | `''` | — |

- `sample_workspace_boundary` `CHECK ((((sample_owner_id IS NULL) = (sample_source_id IS NULL)) AND (sample_source_id IS DISTINCT FROM id)))`
- `workspaces_pkey` `PRIMARY KEY (id)`
- `workspaces_slug_key` `UNIQUE (slug)`
- `workspaces_sample_owner_id_fkey` `FK (sample_owner_id) -> users(id) ON DELETE RESTRICT DEFERRABLE INITIALLY DEFERRED`
- `workspaces_sample_source_id_fkey` `FK (sample_source_id) -> workspaces(id) ON DELETE RESTRICT DEFERRABLE INITIALLY DEFERRED`
- `UNIQUE INDEX one_sample_workspace_per_owner (sample_owner_id) WHERE (sample_owner_id IS NOT NULL)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### roles

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> roles`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `varchar(64)` | NO | — | PK |
| `name` | `varchar(100)` | NO | — | — |
| `description` | `text` | NO | — | — |
| `is_builtin` | `boolean` | NO | `true` | — |
| `workspace_id` | `uuid` | YES | — | FK |

- `roles_pkey` `PRIMARY KEY (id)`
- `roles_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_roles_workspace (workspace_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### role_permissions

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> role_permissions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `role_id` | `varchar(64)` | NO | — | PK FK |
| `permission` | `varchar(64)` | NO | — | PK |

- `role_permissions_pkey` `PRIMARY KEY (role_id, permission)`
- `role_permissions_role_id_fkey` `FK (role_id) -> roles(id) ON DELETE CASCADE`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### memberships

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> memberships`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `user_id` | `uuid` | NO | — | PK FK |
| `role_id` | `varchar(64)` | NO | — | FK |
| `is_active` | `boolean` | NO | `true` | — |
| `joined_at` | `timestamptz` | NO | `now()` | — |

- `memberships_pkey` `PRIMARY KEY (workspace_id, user_id)`
- `memberships_role_id_fkey` `FK (role_id) -> roles(id) ON DELETE NO ACTION`
- `memberships_user_id_fkey` `FK (user_id) -> users(id) ON DELETE CASCADE`
- `memberships_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_review1910_memberships_user (user_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### projects

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> projects`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `name` | `varchar(255)` | NO | — | — |
| `description` | `text` | NO | `''` | — |
| `color` | `varchar(32)` | NO | `'#10b981'` | — |
| `is_archived` | `boolean` | NO | `false` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |

- `projects_id_workspace_unique` `UNIQUE (id, workspace_id)`
- `projects_pkey` `PRIMARY KEY (id)`
- `projects_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_review1910_projects_workspace (workspace_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### project_memberships

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> project_memberships`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `project_id` | `uuid` | NO | — | PK FK |
| `user_id` | `uuid` | NO | — | PK FK |
| `workspace_id` | `uuid` | NO | — | FK |
| `assigned_at` | `timestamptz` | NO | `now()` | — |

- `project_memberships_pkey` `PRIMARY KEY (project_id, user_id)`
- `project_memberships_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE CASCADE`
- `project_memberships_tenant_fk` `FK (project_id, workspace_id) -> projects(id, workspace_id) ON DELETE CASCADE NOT VALID`
- `project_memberships_user_id_fkey` `FK (user_id) -> users(id) ON DELETE CASCADE`
- `project_memberships_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### workspace_features

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> workspace_features` · v10 `migrations/000010_google_ui_sign_in.up.sql -> workspace_features`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `feature_key` | `varchar(64)` | NO | — | PK |
| `is_enabled` | `boolean` | NO | `true` | — |
| `updated_at` (v10) | `timestamptz` | NO | `now()` | — |

- `workspace_features_pkey` `PRIMARY KEY (workspace_id, feature_key)`
- `workspace_features_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### invitations

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> invitations`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `email` | `varchar(255)` | NO | — | — |
| `role_id` | `varchar(64)` | NO | — | FK |
| `token_hash` | `varchar(64)` | NO | — | — |
| `invited_by` | `uuid` | NO | — | FK |
| `expires_at` | `timestamptz` | NO | — | — |
| `accepted_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `invitations_pkey` `PRIMARY KEY (id)`
- `invitations_invited_by_fkey` `FK (invited_by) -> users(id) ON DELETE NO ACTION`
- `invitations_role_id_fkey` `FK (role_id) -> roles(id) ON DELETE NO ACTION`
- `invitations_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`

#### workspace_invitations

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> workspace_invitations`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `email` | `varchar(255)` | NO | — | — |
| `role_id` | `varchar(64)` | NO | — | FK |
| `project_ids` | `uuid[]` | YES | `'{}'` | — |
| `token_hash` | `varchar(64)` | NO | — | — |
| `invited_by` | `uuid` | NO | — | FK |
| `expires_at` | `timestamptz` | NO | — | — |
| `accepted_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `workspace_invitations_pkey` `PRIMARY KEY (id)`
- `workspace_invitations_token_hash_key` `UNIQUE (token_hash)`
- `workspace_invitations_invited_by_fkey` `FK (invited_by) -> users(id) ON DELETE CASCADE`
- `workspace_invitations_role_id_fkey` `FK (role_id) -> roles(id) ON DELETE CASCADE`
- `workspace_invitations_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_workspace_invitations_token (token_hash)`
- `INDEX idx_workspace_invitations_ws_email (workspace_id, email)`

#### user_google_identities

[LOCK] v10 `migrations/000010_google_ui_sign_in.up.sql -> user_google_identities`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `user_id` | `uuid` | NO | — | FK |
| `issuer` | `text` | NO | — | — |
| `subject` | `text` | NO | — | — |
| `email` | `text` | NO | — | — |
| `hosted_domain` | `text` | NO | — | — |
| `linked_at` | `timestamptz` | NO | `now()` | — |

- `PRIMARY KEY (id)`
- `UNIQUE (user_id)`
- `FK (user_id) -> users(id) ON DELETE CASCADE`
- `UNIQUE (issuer, subject)`

#### google_oauth_states

[LOCK] v10 `migrations/000010_google_ui_sign_in.up.sql -> google_oauth_states` · v21 `migrations/000021_audit_integrity.up.sql -> google_oauth_states`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `state_hash` | `varchar(64)` | NO | — | PK |
| `purpose` | `varchar(32)` | NO | — | — |
| `workspace_id` | `uuid` | YES | — | — |
| `user_id` | `uuid` | YES | — | — |
| `asset_slug` | `text` | NO | `''` | — |
| `return_to` | `text` | NO | — | — |
| `pkce_verifier` | `text` | NO | — | — |
| `nonce` | `text` | NO | — | — |
| `browser_binding_hash` | `varchar(64)` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `consumed_at` | `timestamptz` | YES | — | — |
| `provider_workspace_id` (v21) | `uuid` | NO | `'00000000-0000-0000-0000-000000000000'` | — |
| `provider_configuration_key` (v21) | `text` | NO | `''` | — |

- `PRIMARY KEY (state_hash)`
- `INDEX idx_google_oauth_states_expires_at (expires_at)`

#### google_visitor_sessions

[LOCK] v10 `migrations/000010_google_ui_sign_in.up.sql -> google_visitor_sessions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `varchar(64)` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `issuer` | `text` | NO | — | — |
| `subject` | `text` | NO | — | — |
| `email` | `text` | NO | — | — |
| `hosted_domain` | `text` | NO | — | — |
| `csrf_token` | `varchar(64)` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `last_seen_at` | `timestamptz` | NO | `now()` | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `revoked_at` | `timestamptz` | YES | — | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_google_visitor_sessions_ws_active (workspace_id) WHERE revoked_at IS NULL`

### 5.3 People and service access

#### member_profile_policies

[LOCK] v15 `migrations/000015_member_profiles.up.sql -> member_profile_policies`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `revision` | `bigint` | NO | — | `CHECK (revision > 0)` |
| `draft` | `jsonb` | NO | — | `CHECK (jsonb_typeof(draft) = 'array')` |
| `active_revision` | `bigint` | YES | — | FK |

- `PRIMARY KEY (workspace_id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `member_profile_active_version_fk` `FK (workspace_id, active_revision) -> member_profile_versions(workspace_id, revision) ON DELETE NO ACTION`

#### member_profile_versions

[LOCK] v15 `migrations/000015_member_profiles.up.sql -> member_profile_versions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | FK PK |
| `revision` | `bigint` | NO | — | `CHECK (revision > 0)` PK |
| `fields` | `jsonb` | NO | — | `CHECK (jsonb_typeof(fields) = 'array')` |
| `published_at` | `timestamptz` | NO | `now()` | — |

- `FK (workspace_id) -> member_profile_policies(workspace_id) ON DELETE CASCADE`
- `PRIMARY KEY (workspace_id, revision)`

#### member_profile_option_lists

[LOCK] v15 `migrations/000015_member_profiles.up.sql -> member_profile_option_lists`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | FK PK |
| `option_list_id` | `uuid` | NO | — | FK PK |

- `FK (workspace_id) -> member_profile_policies(workspace_id) ON DELETE CASCADE`
- `FK (option_list_id) -> option_lists(id) ON DELETE NO ACTION`
- `PRIMARY KEY (workspace_id, option_list_id)`

#### member_profiles

[LOCK] v15 `migrations/000015_member_profiles.up.sql -> member_profiles` · v18 `migrations/000018_member_admin_import.up.sql -> member_profiles`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `issuer` | `text` | NO | — | — |
| `subject` | `text` | NO | — | — |
| `email` | `text` | NO | — | — |
| `email_verified_at` (v18) | `timestamptz` | YES | — | — |
| `field_values` | `jsonb` | NO | — | `CHECK (jsonb_typeof(field_values) = 'object')` |
| `option_sources` | `jsonb` | NO | `'{}'` | `CHECK (jsonb_typeof(option_sources) = 'object')` |
| `suspended` | `boolean` | NO | `false` | — |
| `revision` | `bigint` | NO | `1` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- v18 `UNIQUE INDEX member_profiles_identity_idx (workspace_id, issuer, subject) WHERE issuer <> ''`
- v18 `UNIQUE INDEX member_profiles_pending_email_idx (workspace_id, lower(email)) WHERE issuer = ''`
- `INDEX member_profiles_directory_idx (workspace_id, updated_at DESC, id DESC)`
- v18 `INDEX member_profiles_email_idx (workspace_id, lower(email))`

#### member_service_grants

[LOCK] v19 `migrations/000019_member_service_grants.up.sql -> member_service_grants`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `member_id` | `uuid` | NO | — | FK |
| `department_code` | `text` | NO | — | `CHECK (btrim(department_code) <> '' AND length(department_code) <= 160)` |
| `service_keys` | `text[]` | NO | `'{}'` | — |
| `created_by` | `uuid` | YES | — | FK |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `revoked_at` | `timestamptz` | YES | — | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (member_id) -> member_profiles(id) ON DELETE CASCADE`
- `FK (created_by) -> users(id) ON DELETE NO ACTION`
- `UNIQUE (workspace_id, member_id, department_code)`
- `INDEX member_service_grants_active_idx (workspace_id, member_id) WHERE revoked_at IS NULL`

### 5.4 Assets and publication

#### assets

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> assets`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | NO | — | FK |
| `owner_id` | `uuid` | NO | — | FK |
| `type` | `varchar(32)` | NO | `'page'` | — |
| `title` | `varchar(255)` | NO | — | — |
| `description` | `text` | NO | `''` | — |
| `slug` | `varchar(100)` | NO | — | — |
| `status` | `varchar(32)` | NO | `'Draft'` | — |
| `banner` | `text` | NO | `''` | — |
| `banner_type` | `varchar(32)` | NO | `'solid'` | — |
| `color` | `varchar(32)` | NO | `'#10b981'` | — |
| `favorite` | `boolean` | NO | `false` | — |
| `revision` | `integer` | NO | `1` | — |
| `views` | `bigint` | NO | `0` | — |
| `clicks` | `bigint` | NO | `0` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `deleted_at` | `timestamptz` | YES | — | — |
| `deleted_by` | `uuid` | YES | — | FK |
| `purge_after` | `timestamptz` | YES | — | — |

- `chk_asset_trash` `CHECK (((deleted_at IS NOT NULL) OR ((deleted_by IS NULL) AND (purge_after IS NULL))))`
- `chk_assets_status` `CHECK status IN ('Draft', 'Published', 'Inactive')`
- `chk_assets_type` `CHECK type IN ('page', 'microsite', 'link')`
- `assets_pkey` `PRIMARY KEY (id)`
- `uq_assets_workspace_slug` `UNIQUE (workspace_id, slug)`
- `assets_deleted_by_fkey` `FK (deleted_by) -> users(id) ON DELETE SET NULL`
- `assets_owner_id_fkey` `FK (owner_id) -> users(id) ON DELETE RESTRICT`
- `assets_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE CASCADE`
- `assets_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX asset_trash_scope (workspace_id, deleted_at DESC, id) WHERE (deleted_at IS NOT NULL)`
- `INDEX idx_assets_slug (slug)`
- `INDEX idx_assets_workspace_project (workspace_id, project_id)`
- `INDEX idx_assets_workspace_type (workspace_id, type)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`
- Soft delete marker `deleted_at` with actor `deleted_by` and optional deadline `purge_after`.

#### asset_drafts

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> asset_drafts` · v13 `migrations/000013_stage_tags.up.sql -> asset_drafts`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `asset_id` | `uuid` | NO | — | PK FK |
| `fields` | `jsonb` | NO | `'[]'` | — |
| `settings` | `jsonb` | NO | `'{}'` | — |
| `micro` | `jsonb` | NO | `'{}'` | — |
| `link` | `jsonb` | NO | `'{}'` | — |
| `html` | `text` | NO | `''` | — |
| `revision` | `integer` | NO | `1` | — |
| `updated_by` | `uuid` | NO | — | FK |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `report_password_hash` | `text` | YES | — | — |
| `link_password_hash` | `text` | YES | — | — |
| `page_password_hash` | `text` | YES | — | — |
| `micro_password_hash` | `text` | YES | — | — |
| `stage_tag_revision` (v13) | `bigint` | NO | `1` | — |

- `asset_drafts_pkey` `PRIMARY KEY (asset_id)`
- `asset_drafts_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `asset_drafts_updated_by_fkey` `FK (updated_by) -> users(id) ON DELETE NO ACTION`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### asset_working_copies

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> asset_working_copies`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `asset_id` | `uuid` | NO | — | PK FK |
| `user_id` | `uuid` | NO | — | PK FK |
| `copy_revision` | `bigint` | NO | `1` | — |
| `base_revision` | `integer` | NO | — | — |
| `ciphertext` | `bytea` | YES | — | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `expires_at` | `timestamptz` | NO | `now() + 24h` | — |

- `asset_working_copies_base_revision_check` `CHECK ((base_revision > 0))`
- `asset_working_copies_ciphertext_check` `CHECK ((octet_length(ciphertext) <= 262200))`
- `asset_working_copies_copy_revision_check` `CHECK ((copy_revision > 0))`
- `asset_working_copies_pkey` `PRIMARY KEY (workspace_id, asset_id, user_id)`
- `asset_working_copies_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `asset_working_copies_user_id_fkey` `FK (user_id) -> users(id) ON DELETE CASCADE`
- `asset_working_copies_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX asset_working_copies_expiry (expires_at) WHERE (ciphertext IS NOT NULL)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### asset_published_versions

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> asset_published_versions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `asset_id` | `uuid` | NO | — | FK |
| `version` | `integer` | NO | — | — |
| `title` | `varchar(255)` | NO | — | — |
| `description` | `text` | NO | `''` | — |
| `slug` | `varchar(100)` | NO | — | — |
| `fields_snapshot` | `jsonb` | NO | `'[]'` | — |
| `settings_snapshot` | `jsonb` | NO | `'{}'` | — |
| `micro_snapshot` | `jsonb` | NO | `'{}'` | — |
| `link_snapshot` | `jsonb` | NO | `'{}'` | — |
| `published_by` | `uuid` | NO | — | FK |
| `published_at` | `timestamptz` | NO | `now()` | — |
| `status` | `varchar(32)` | NO | `'active'` | — |
| `report_password_hash` | `text` | YES | — | — |
| `link_password_hash` | `text` | YES | — | — |
| `page_password_hash` | `text` | YES | — | — |
| `micro_password_hash` | `text` | YES | — | — |

- `chk_published_status` `CHECK status IN ('active', 'superseded', 'revoked')`
- `asset_published_versions_pkey` `PRIMARY KEY (id)`
- `uq_asset_version` `UNIQUE (asset_id, version)`
- `asset_published_versions_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `asset_published_versions_published_by_fkey` `FK (published_by) -> users(id) ON DELETE NO ACTION`
- `INDEX idx_published_asset_version (asset_id, version DESC)`
- `INDEX idx_published_slug_status (slug, status)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### page_stage_tags

[LOCK] v13 `migrations/000013_stage_tags.up.sql -> page_stage_tags`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `asset_id` | `uuid` | NO | — | FK |
| `name` | `text` | NO | — | `CHECK (char_length(name) BETWEEN 1 AND 64 AND name = btrim(name))` |
| `color` | `text` | NO | — | `CHECK (color IN ('amber','blue','emerald','rose','slate','violet'))` |
| `sort_order` | `integer` | NO | — | `CHECK (sort_order > 0)` |
| `active` | `boolean` | NO | `true` | — |
| `require_note` | `boolean` | NO | `false` | — |
| `pause_sla` | `boolean` | NO | `false` | — |

- `PRIMARY KEY (id)`
- `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `UNIQUE (asset_id, id)`
- `UNIQUE INDEX uq_page_stage_tag_name (asset_id, lower(name))`

#### microsite_media

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> microsite_media`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | — |
| `asset_id` | `uuid` | NO | — | FK |
| `kind` | `text` | NO | — | — |
| `original_name` | `text` | NO | `''` | — |
| `stored_name` | `text` | NO | `''` | — |
| `mime_type` | `text` | NO | — | — |
| `size_bytes` | `bigint` | NO | — | — |
| `storage_path` | `text` | NO | `''` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `deleted_at` | `timestamptz` | YES | — | — |

- `microsite_media_kind_check` `CHECK kind IN ('image', 'video')`
- `microsite_media_size_bytes_check` `CHECK ((size_bytes > 0))`
- `microsite_media_pkey` `PRIMARY KEY (id)`
- `microsite_media_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `INDEX microsite_media_asset_live_idx (asset_id) WHERE (deleted_at IS NULL)`
- Soft delete marker `deleted_at`.

#### microsite_block_clicks

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> microsite_block_clicks`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `asset_id` | `uuid` | NO | — | PK FK |
| `block_id` | `text` | NO | — | PK |
| `clicks` | `bigint` | NO | `0` | — |

- `microsite_block_clicks_clicks_check` `CHECK ((clicks >= 0))`
- `microsite_block_clicks_pkey` `PRIMARY KEY (asset_id, block_id)`
- `microsite_block_clicks_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### traffic_events

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> traffic_events` · v3 `migrations/000003_add_traffic_events_created_at_idx.up.sql -> traffic_events`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | YES | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `event_type` | `varchar(32)` | NO | — | — |
| `target_url` | `text` | NO | `''` | — |
| `block_id` | `varchar(64)` | NO | `''` | — |
| `channel` | `varchar(64)` | NO | `'direct'` | — |
| `device` | `varchar(32)` | NO | `'Desktop'` | — |
| `browser` | `varchar(64)` | NO | `''` | — |
| `os` | `varchar(64)` | NO | `''` | — |
| `referrer` | `text` | NO | `''` | — |
| `ip_hash` | `varchar(64)` | NO | `''` | — |
| `source` | `varchar(32)` | NO | `'real'` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `traffic_events_pkey` `PRIMARY KEY (id)`
- `traffic_events_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `traffic_events_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE SET NULL`
- `traffic_events_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_traffic_events_asset_source (asset_id, source)`
- `INDEX idx_traffic_events_asset_time (asset_id, created_at DESC)`
- `INDEX idx_traffic_events_asset_type (asset_id, event_type)`
- `INDEX idx_traffic_events_workspace_time (workspace_id, created_at DESC)`
- v3 `INDEX idx_traffic_events_created_at (created_at)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

### 5.5 Master data

#### option_lists

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> option_lists` · v14 `migrations/000014_ticket_messages.up.sql -> option_lists`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | NO | — | FK |
| `name` | `varchar(255)` | NO | — | — |
| `options` | `jsonb` | NO | `'[]'` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `publication` (v14) | `jsonb` | NO | `'{}'` | — |

- `option_lists_pkey` `PRIMARY KEY (id)`
- `option_lists_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE CASCADE`
- `option_lists_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- v14 `UNIQUE INDEX uq_official_option_list_name (workspace_id, lower(btrim(name))) WHERE publication->>'official'='true'`
- `INDEX idx_option_lists_workspace_project (workspace_id, project_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### datasets

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> datasets`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | NO | — | FK |
| `title` | `varchar(255)` | NO | — | — |
| `description` | `text` | NO | `''` | — |
| `key_column` | `varchar(200)` | NO | — | — |
| `columns` | `jsonb` | NO | `'[]'` | — |
| `version` | `integer` | NO | `1` | — |
| `archived` | `boolean` | NO | `false` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `deleted_at` | `timestamptz` | YES | — | — |
| `deleted_by` | `uuid` | YES | — | FK |
| `purge_after` | `timestamptz` | YES | — | — |

- `datasets_pkey` `PRIMARY KEY (id)`
- `datasets_deleted_by_fkey` `FK (deleted_by) -> users(id) ON DELETE SET NULL`
- `datasets_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE CASCADE`
- `datasets_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_datasets_archived (archived)`
- `INDEX idx_datasets_deleted (workspace_id, deleted_at) WHERE (deleted_at IS NOT NULL)`
- `INDEX idx_datasets_workspace_project (workspace_id, project_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`
- Soft delete marker `deleted_at` with actor `deleted_by` and optional deadline `purge_after`.

#### dataset_versions

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> dataset_versions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `dataset_id` | `uuid` | NO | — | FK |
| `version` | `integer` | NO | — | — |
| `key_column` | `varchar(200)` | NO | — | — |
| `columns` | `jsonb` | NO | `'[]'` | — |
| `row_count` | `integer` | NO | `0` | — |
| `created_by` | `uuid` | YES | — | FK |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `dataset_versions_pkey` `PRIMARY KEY (id)`
- `uq_dataset_version` `UNIQUE (dataset_id, version)`
- `dataset_versions_created_by_fkey` `FK (created_by) -> users(id) ON DELETE SET NULL`
- `dataset_versions_dataset_id_fkey` `FK (dataset_id) -> datasets(id) ON DELETE CASCADE`
- `INDEX idx_dataset_versions_dataset (dataset_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### dataset_rows

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> dataset_rows`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `version_id` | `uuid` | NO | — | FK |
| `key_value` | `varchar(255)` | NO | — | — |
| `data` | `jsonb` | NO | `'{}'` | — |

- `dataset_rows_pkey` `PRIMARY KEY (id)`
- `dataset_rows_version_id_fkey` `FK (version_id) -> dataset_versions(id) ON DELETE CASCADE`
- `INDEX idx_dataset_rows_version_key (version_id, key_value)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### lookup_email_challenges

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> lookup_email_challenges`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `page_version` | `integer` | NO | — | — |
| `field_id` | `text` | NO | — | — |
| `key_digest` | `text` | NO | — | — |
| `code_digest` | `text` | NO | — | — |
| `attempts` | `integer` | NO | `0` | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `used_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `lookup_email_challenges_pkey` `PRIMARY KEY (id)`
- `lookup_email_challenges_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `lookup_email_challenges_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX lookup_email_challenges_expiry (expires_at)`

### 5.6 Responses, tickets and communication

#### submissions

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> submissions` · v2 `migrations/000002_add_submissions_is_sample.up.sql -> submissions` · v6 `migrations/000006_response_delegation_and_staff_chat.up.sql -> submissions` · v12 `migrations/000012_request_tracking.up.sql -> submissions` · v13 `migrations/000013_stage_tags.up.sql -> submissions` · v14 `migrations/000014_ticket_messages.up.sql -> submissions` · v21 `migrations/000021_audit_integrity.up.sql -> submissions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `asset_id` | `uuid` | NO | — | FK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | NO | — | FK |
| `version` | `integer` | NO | — | — |
| `status` | `varchar(32)` | NO | `'pending'` | — |
| `receipt_number` | `varchar(64)` | NO | — | — |
| `idempotency_key` | `varchar(128)` | YES | — | — |
| `answers` | `jsonb` | NO | `'{}'` | — |
| `client_ip` | `varchar(64)` | YES | — | — |
| `user_agent` | `text` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `checked_in_at` | `timestamptz` | YES | — | — |
| `ticket_token_hash` | `char(64)` | YES | — | — |
| `ticket_revoked_at` | `timestamptz` | YES | — | — |
| `assigned_officer_id` | `varchar(100)` | YES | — | — |
| `assigned_officer_name` | `varchar(255)` | YES | — | — |
| `assigned_officer_email` | `varchar(255)` | YES | — | — |
| `assigned_at` | `timestamptz` | YES | — | — |
| `sla_status` | `varchar(20)` | YES | `'normal'` | — |
| `timeline` | `jsonb` | YES | `'[]'` | — |
| `anonymized_at` | `timestamptz` | YES | — | — |
| `unique_key_value` | `varchar(256)` | YES | — | — |
| `request_fingerprint` | `text` | NO | `''` | — |
| `review_revision` | `bigint` | NO | `1` | — |
| `review_data_revision` | `bigint` | NO | `1` | — |
| `review_stage` | `text` | NO | `'received'` | — |
| `review_checks` | `jsonb` | NO | `'[]'` | — |
| `review_reason` | `text` | NO | `''` | — |
| `is_sample` (v2) | `boolean` | NO | `false` | — |
| `tracking_token_hash` (v12) | `text` | NO | `''` | — |
| `tracking_subject_hash` (v12) | `text` | NO | `''` | — |
| `collection_only` (v12) | `boolean` | NO | `false` | — |
| `stage_tag_id` (v13) | `uuid` | YES | — | FK |
| `tracking_rotated_at` (v14) | `timestamptz` | YES | — | — |

- `submissions_pkey` `PRIMARY KEY (id)`
- `submissions_receipt_number_key` `UNIQUE (receipt_number)`
- `submissions_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `submissions_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE CASCADE`
- `submissions_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- v13 `submissions_page_stage_tag_fk` `FK (asset_id, stage_tag_id) -> page_stage_tags(asset_id, id) ON DELETE NO ACTION DEFERRABLE INITIALLY DEFERRED`
- `UNIQUE INDEX idx_submissions_ticket_token (asset_id, ticket_token_hash) WHERE (ticket_token_hash IS NOT NULL)`
- `UNIQUE INDEX uq_submissions_asset_idempotency (asset_id, idempotency_key) WHERE ((idempotency_key IS NOT NULL) AND ((idempotency_key) <> ''))`
- `UNIQUE INDEX uq_submissions_asset_unique_key (asset_id, unique_key_value) WHERE ((unique_key_value IS NOT NULL) AND ((unique_key_value) <> ''))`
- `INDEX idx_review1910_submissions_project (project_id)`
- `INDEX idx_submissions_anonymized_at (asset_id, anonymized_at)`
- `INDEX idx_submissions_asset_checkin (asset_id, checked_in_at)`
- `INDEX idx_submissions_asset_created (asset_id, created_at DESC)`
- `INDEX idx_submissions_asset_idempotency (asset_id, idempotency_key)`
- `INDEX idx_submissions_officer (asset_id, assigned_officer_id)`
- `INDEX idx_submissions_sla_status (asset_id, sla_status)`
- `INDEX idx_submissions_ticket_revoked (asset_id, ticket_revoked_at) WHERE (ticket_token_hash IS NOT NULL)`
- `INDEX idx_submissions_workspace_status (workspace_id, status)`
- v2 `INDEX idx_submissions_is_sample (workspace_id, is_sample) WHERE is_sample = true`
- v6 `INDEX idx_submissions_ws_assigned_open (workspace_id, assigned_officer_id) WHERE review_stage NOT IN ('approved', 'rejected')`
- v13 `INDEX idx_submissions_page_stage_tag (asset_id, stage_tag_id) WHERE stage_tag_id IS NOT NULL`
- v21 `INDEX idx_submissions_receipt_folded (lower(receipt_number))`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`
- Trigger `submission_review_revision` -> `bump_submission_review_revision`

#### submission_review_actions

[LOCK] v13 `migrations/000013_stage_tags.up.sql -> submission_review_actions`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `submission_id` | `uuid` | NO | — | FK PK |
| `actor_id` | `uuid` | NO | — | FK PK |
| `action_id` | `uuid` | NO | — | PK |
| `request_hash` | `text` | NO | — | — |
| `recap` | `jsonb` | NO | — | — |

- `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `FK (actor_id) -> users(id) ON DELETE CASCADE`
- `PRIMARY KEY (submission_id, actor_id, action_id)`

#### action_token_uses

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> action_token_uses`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `token_hash` | `varchar(64)` | NO | — | — |
| `action` | `varchar(32)` | NO | — | — |
| `submission_id` | `uuid` | NO | — | FK |
| `officer_user_id` | `uuid` | YES | — | FK |
| `officer_name` | `varchar(255)` | NO | — | — |
| `used_at` | `timestamptz` | NO | `now()` | — |
| `client_ip` | `varchar(45)` | NO | — | — |

- `action_token_uses_pkey` `PRIMARY KEY (id)`
- `action_token_uses_token_hash_key` `UNIQUE (token_hash)`
- `action_token_uses_officer_user_id_fkey` `FK (officer_user_id) -> users(id) ON DELETE SET NULL`
- `action_token_uses_submission_id_fkey` `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `INDEX idx_action_token_submission (submission_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### submission_notes

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> submission_notes` · v14 `migrations/000014_ticket_messages.up.sql -> submission_notes`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `submission_id` | `uuid` | NO | — | FK |
| `author_id` | `uuid` | NO | — | FK |
| `author_name` | `varchar(128)` | NO | `''` | — |
| `note` | `text` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `audience` (v14) | `text` | NO | `'internal'` | `CHECK (audience IN ('internal','applicant'))` |
| `attachments` (v14) | `jsonb` | NO | `'[]'` | — |

- `submission_notes_pkey` `PRIMARY KEY (id)`
- `submission_notes_author_id_fkey` `FK (author_id) -> users(id) ON DELETE CASCADE`
- `submission_notes_submission_id_fkey` `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `INDEX idx_review1910_submission_notes_author (author_id)`
- `INDEX idx_submission_notes_sub (submission_id, created_at)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### submission_clarifications

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> submission_clarifications` · v4 `migrations/000004_clarification_viewed.up.sql -> submission_clarifications`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `token_hash` | `varchar(64)` | NO | — | — |
| `submission_id` | `uuid` | NO | — | FK |
| `workspace_id` | `uuid` | NO | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `recipient_phone` | `varchar(64)` | NO | — | — |
| `recipient_name` | `varchar(255)` | NO | `''` | — |
| `officer_user_id` | `uuid` | YES | — | FK |
| `officer_name` | `varchar(255)` | NO | — | — |
| `officer_message` | `text` | NO | — | — |
| `reply_text` | `text` | NO | `''` | — |
| `reply_file_ids` | `jsonb` | NO | `'[]'` | — |
| `status` | `varchar(32)` | NO | `'pending'` | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `submitted_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `criterion_ids` | `jsonb` | NO | `'[]'` | — |
| `viewed_at` (v4) | `timestamptz` | YES | — | — |

- `submission_clarifications_pkey` `PRIMARY KEY (id)`
- `submission_clarifications_token_hash_key` `UNIQUE (token_hash)`
- `submission_clarifications_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `submission_clarifications_officer_user_id_fkey` `FK (officer_user_id) -> users(id) ON DELETE SET NULL`
- `submission_clarifications_submission_id_fkey` `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `submission_clarifications_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_clarifications_sub (submission_id)`
- `INDEX idx_clarifications_token (token_hash)`

#### submission_discussion_messages

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> submission_discussion_messages` · v6 `migrations/000006_response_delegation_and_staff_chat.up.sql -> submission_discussion_messages`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `submission_id` | `uuid` | NO | — | FK |
| `author_user_id` | `uuid` | YES | — | FK |
| `author_officer_id` | `text` | YES | — | — |
| `author_key` | `text` | NO | — | — |
| `author_name` | `text` | NO | — | — |
| `body` | `text` | NO | — | — |
| `client_action_id` | `text` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `kind` (v6) | `varchar(24)` | NO | `'message'` | — |
| `mentions` (v6) | `jsonb` | NO | `'[]'` | — |
| `metadata` (v6) | `jsonb` | NO | `'{}'` | — |

- `submission_discussion_messages_body_check` `CHECK (((char_length(body) >= 1) AND (char_length(body) <= 5000)))`
- `submission_discussion_messages_body_check1` `CHECK ((body ~ '[^[:space:]]'))`
- `submission_discussion_messages_client_action_id_check` `CHECK (((char_length(client_action_id) >= 1) AND (char_length(client_action_id) <= 100)))`
- `submission_discussion_messages_pkey` `PRIMARY KEY (id)`
- `submission_discussion_messages_author_user_id_fkey` `FK (author_user_id) -> users(id) ON DELETE SET NULL`
- `submission_discussion_messages_submission_id_fkey` `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `submission_discussion_messages_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- v6 `submission_discussion_messages_kind_check` `CHECK kind IN ('message', 'handoff', 'system')`
- `UNIQUE INDEX uq_submission_discussion_message_action (submission_id, author_key, client_action_id)`
- `INDEX idx_submission_discussion_messages_log (submission_id, created_at, id)`
- v6 `INDEX idx_submission_discussion_messages_ws_sub_created (workspace_id, submission_id, created_at DESC, id DESC)`

#### submission_discussion_reads

[LOCK] v6 `migrations/000006_response_delegation_and_staff_chat.up.sql -> submission_discussion_reads`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | FK |
| `submission_id` | `uuid` | NO | — | FK PK |
| `user_id` | `uuid` | NO | — | FK PK |
| `last_read_at` | `timestamptz` | NO | `now()` | — |

- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `FK (user_id) -> users(id) ON DELETE CASCADE`
- `PRIMARY KEY (submission_id, user_id)`
- `INDEX idx_submission_discussion_reads_ws_user (workspace_id, user_id, submission_id)`

#### submission_discussion_tokens

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> submission_discussion_tokens`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `submission_id` | `uuid` | NO | — | FK |
| `page_officer_id` | `text` | NO | — | — |
| `user_id` | `uuid` | YES | — | FK |
| `token_hash` | `char(64)` | NO | — | — |
| `token_ciphertext` | `bytea` | NO | — | — |
| `session_hash` | `char(64)` | YES | — | — |
| `token_expires_at` | `timestamptz` | NO | — | — |
| `session_expires_at` | `timestamptz` | YES | — | — |
| `revoked_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `last_exchanged_at` | `timestamptz` | YES | — | — |
| `last_used_at` | `timestamptz` | YES | — | — |

- `submission_discussion_tokens_pkey` `PRIMARY KEY (id)`
- `submission_discussion_tokens_token_hash_key` `UNIQUE (token_hash)`
- `submission_discussion_tokens_submission_id_fkey` `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `submission_discussion_tokens_user_id_fkey` `FK (user_id) -> users(id) ON DELETE SET NULL`
- `submission_discussion_tokens_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `UNIQUE INDEX uq_submission_discussion_active_token (submission_id, page_officer_id) WHERE (revoked_at IS NULL)`
- `UNIQUE INDEX uq_submission_discussion_tokens_session (session_hash) WHERE (session_hash IS NOT NULL)`
- `INDEX idx_submission_discussion_tokens_officer (page_officer_id, revoked_at)`
- `INDEX idx_submission_discussion_tokens_submission (submission_id, revoked_at)`

#### checkin_rate_limits

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> checkin_rate_limits`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `bucket_key` | `text` | NO | — | PK |
| `window_started_at` | `timestamptz` | NO | — | — |
| `attempts` | `integer` | NO | — | — |
| `updated_at` | `timestamptz` | NO | — | — |

- `checkin_rate_limits_attempts_check` `CHECK ((attempts >= 0))`
- `checkin_rate_limits_pkey` `PRIMARY KEY (bucket_key)`
- `INDEX idx_checkin_rate_limits_updated (updated_at)`

### 5.7 Files and documents

#### uploaded_files

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> uploaded_files` · v10 `migrations/000010_google_ui_sign_in.up.sql -> uploaded_files`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `asset_id` | `uuid` | NO | — | FK |
| `submission_id` | `uuid` | YES | — | FK |
| `original_name` | `text` | NO | — | — |
| `stored_name` | `text` | NO | — | — |
| `file_size` | `bigint` | NO | — | — |
| `mime_type` | `varchar(128)` | NO | — | — |
| `storage_path` | `text` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `field_id` | `varchar(64)` | YES | — | — |
| `deleted_at` | `timestamptz` | YES | — | — |
| `clarification_id` | `uuid` | YES | — | FK |
| `visitor_subject_hash` (v10) | `varchar(64)` | NO | `''` | — |

- `uploaded_files_pkey` `PRIMARY KEY (id)`
- `uploaded_files_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `uploaded_files_clarification_id_fkey` `FK (clarification_id) -> submission_clarifications(id) ON DELETE CASCADE`
- `uploaded_files_submission_id_fkey` `FK (submission_id) -> submissions(id) ON DELETE SET NULL`
- `INDEX idx_uploaded_files_asset (asset_id)`
- `INDEX idx_uploaded_files_asset_field (asset_id, field_id)`
- `INDEX idx_uploaded_files_clarification (clarification_id)`
- `INDEX idx_uploaded_files_orphan_reservation (submission_id, created_at) WHERE ((submission_id IS NULL) AND (deleted_at IS NULL))`
- `INDEX idx_uploaded_files_submission (submission_id)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`
- Soft delete marker `deleted_at`.

#### pending_storage_cleanups

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> pending_storage_cleanups`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `file_id` | `uuid` | NO | — | — |
| `storage_path` | `text` | NO | — | — |
| `retry_count` | `integer` | NO | `0` | — |
| `last_error` | `text` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `workspace_id` | `uuid` | YES | — | — |

- `pending_storage_cleanups_pkey` `PRIMARY KEY (id)`
- `INDEX idx_pending_storage_cleanups_created (created_at)`

#### file_assets

[LOCK] v7 `migrations/000007_file_assets_module.up.sql -> file_assets` · v8 `migrations/000008_file_assets_global_public_slug.up.sql -> file_assets`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | YES | — | FK |
| `owner_id` | `uuid` | NO | — | FK |
| `title` | `text` | NO | — | — |
| `description` | `text` | NO | `''` | — |
| `alt_text` | `text` | NO | `''` | — |
| `slug` | `varchar(120)` | YES | — | — |
| `folder` | `varchar(160)` | NO | `''` | — |
| `tags` | `text[]` | NO | `'{}'` | — |
| `category` | `varchar(24)` | NO | — | — |
| `original_name` | `text` | NO | — | — |
| `stored_name` | `text` | NO | — | — |
| `storage_path` | `text` | NO | — | — |
| `thumb_storage_path` | `text` | NO | `''` | — |
| `mime_type` | `varchar(128)` | NO | — | — |
| `file_ext` | `varchar(16)` | NO | — | — |
| `size_bytes` | `bigint` | NO | — | `CHECK (size_bytes > 0)` |
| `sha256` | `char(64)` | NO | — | — |
| `meta` | `jsonb` | NO | `'{}'` | — |
| `visibility` | `varchar(24)` | NO | `'private'` | — |
| `allow_download` | `boolean` | NO | `true` | — |
| `password_hash` | `text` | NO | `''` | — |
| `expires_at` | `timestamptz` | YES | — | — |
| `max_downloads` | `integer` | YES | — | — |
| `download_count` | `bigint` | NO | `0` | — |
| `view_count` | `bigint` | NO | `0` | — |
| `scan_status` | `varchar(24)` | NO | `'clean'` | — |
| `revision` | `integer` | NO | `0` | — |
| `version` | `integer` | NO | `1` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `deleted_at` | `timestamptz` | YES | — | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (project_id) -> projects(id) ON DELETE SET NULL`
- `FK (owner_id) -> users(id) ON DELETE RESTRICT`
- `file_assets_visibility_check` `CHECK visibility IN ('private', 'shared_users', 'project', 'workspace', 'public_link')`
- `file_assets_scan_status_check` `CHECK scan_status IN ('pending', 'clean', 'quarantined', 'skipped')`
- `UNIQUE INDEX uq_file_assets_ws_slug (workspace_id, slug) WHERE slug IS NOT NULL AND deleted_at IS NULL`
- v8 `UNIQUE INDEX uq_file_assets_public_slug (slug) WHERE slug IS NOT NULL AND visibility = 'public_link' AND deleted_at IS NULL`
- `INDEX idx_file_assets_ws_owner (workspace_id, owner_id) WHERE deleted_at IS NULL`
- `INDEX idx_file_assets_ws_category (workspace_id, category) WHERE deleted_at IS NULL`
- `INDEX idx_file_assets_ws_visibility (workspace_id, visibility) WHERE deleted_at IS NULL`
- `INDEX idx_file_assets_ws_project (workspace_id, project_id) WHERE deleted_at IS NULL`
- `INDEX idx_file_assets_ws_folder (workspace_id, folder) WHERE deleted_at IS NULL`
- `INDEX idx_file_assets_ws_created (workspace_id, created_at DESC) WHERE deleted_at IS NULL`
- Soft delete marker `deleted_at`.

#### file_asset_shares

[LOCK] v7 `migrations/000007_file_assets_module.up.sql -> file_asset_shares`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `file_asset_id` | `uuid` | NO | — | FK |
| `principal_type` | `varchar(16)` | NO | — | — |
| `principal_id` | `text` | NO | — | — |
| `access_level` | `varchar(16)` | NO | — | — |
| `granted_by` | `uuid` | NO | — | FK |
| `expires_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (file_asset_id) -> file_assets(id) ON DELETE CASCADE`
- `FK (granted_by) -> users(id) ON DELETE SET NULL`
- `file_asset_shares_principal_type_check` `CHECK principal_type IN ('user', 'role', 'project')`
- `file_asset_shares_access_level_check` `CHECK access_level IN ('view', 'use', 'edit')`
- `file_asset_shares_unique` `UNIQUE (file_asset_id, principal_type, principal_id)`
- `INDEX idx_file_asset_shares_file (file_asset_id)`
- `INDEX idx_file_asset_shares_principal (workspace_id, principal_type, principal_id)`

#### file_asset_usages

[LOCK] v7 `migrations/000007_file_assets_module.up.sql -> file_asset_usages` · v11 `migrations/000011_document_studio_module.up.sql -> file_asset_usages`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `file_asset_id` | `uuid` | NO | — | FK |
| `target_asset_id` | `uuid` | NO | — | FK |
| `target_kind` (v11) | `varchar(32)` | NO | — | — |
| `snapshot_state` | `varchar(16)` | NO | — | — |
| `slot` | `varchar(48)` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (file_asset_id) -> file_assets(id) ON DELETE CASCADE`
- `FK (target_asset_id) -> assets(id) ON DELETE CASCADE`
- `file_asset_usages_snapshot_state_check` `CHECK snapshot_state IN ('draft', 'published')`
- v11 `file_asset_usages_target_kind_check` `CHECK target_kind IN ('page', 'microsite', 'document_template')`
- `UNIQUE INDEX uq_file_asset_usages_slot (file_asset_id, target_asset_id, target_kind, snapshot_state, slot)`
- `INDEX idx_file_asset_usages_file (file_asset_id)`
- `INDEX idx_file_asset_usages_target (workspace_id, target_asset_id)`

#### document_templates

[LOCK] v11 `migrations/000011_document_studio_module.up.sql -> document_templates` · v20 `migrations/000020_document_template_defaults.up.sql -> document_templates`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `owner_id` | `uuid` | YES | — | FK |
| `name` | `text` | NO | — | `CHECK (length(trim(name)) > 0)` |
| `is_default` | `boolean` | NO | `false` | — |
| `is_active` | `boolean` | NO | `true` | — |
| `priority` | `integer` | NO | `100` | — |
| `match_rule` | `jsonb` | YES | — | — |
| `page_size` | `varchar(8)` | NO | `'A4'` | `CHECK (page_size IN ('A4', 'F4'))` |
| `font_family` | `varchar(48)` | NO | `'Times New Roman'` | `CHECK (font_family IN ('Times New Roman', 'Arial'))` |
| `font_size_pt` | `smallint` | NO | `12` | `CHECK (font_size_pt IN (11, 12))` |
| `margins_mm` | `jsonb` | NO | `'{"top":20,"right":25,"bottom":20,"left":25}'` | — |
| `default_number_pattern` | `text` | NO | `'{seq}/DOC/{year}'` | — |
| `letterhead` | `jsonb` | NO | `'{}'` | — |
| `blocks` | `jsonb` | NO | `'[]'` | — |
| `revision` | `integer` | NO | `1` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `updated_by` | `uuid` | YES | — | FK |
| `deleted_at` | `timestamptz` | YES | — | — |
| `letterhead_source` (v20) | `text` | NO | `''` | `CHECK (letterhead_source IN ('', 'workspace'))` |
| `date_locale` (v20) | `text` | NO | `''` | `CHECK (date_locale IN ('', 'id', 'en'))` |
| `purpose` (v20) | `text` | NO | `''` | `CHECK (purpose IN ('', 'supporting', 'reference'))` |
| `required_fields` (v20) | `jsonb` | NO | `'[]'` | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `FK (owner_id) -> users(id) ON DELETE SET NULL`
- `FK (updated_by) -> users(id) ON DELETE SET NULL`
- `UNIQUE INDEX uq_document_templates_default_per_asset (workspace_id, asset_id) WHERE is_default = true AND deleted_at IS NULL`
- `INDEX idx_document_templates_ws_asset (workspace_id, asset_id, priority ASC, updated_at DESC) WHERE deleted_at IS NULL`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`
- Soft delete marker `deleted_at`.

#### issued_documents

[LOCK] v11 `migrations/000011_document_studio_module.up.sql -> issued_documents`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `submission_id` | `uuid` | NO | — | FK |
| `document_template_id` | `uuid` | YES | — | FK |
| `template_name` | `text` | NO | — | — |
| `letter_number` | `text` | NO | — | — |
| `letter_date` | `text` | NO | — | — |
| `issue_city` | `text` | NO | `''` | — |
| `signer_name` | `text` | NO | `''` | — |
| `signer_nip` | `text` | NO | `''` | — |
| `signer_title` | `text` | NO | `''` | — |
| `format` | `varchar(16)` | NO | — | `CHECK (format IN ('docx', 'print'))` |
| `issued_by` | `uuid` | YES | — | FK |
| `issued_by_name` | `text` | NO | — | — |
| `issued_at` | `timestamptz` | NO | `now()` | — |
| `metadata` | `jsonb` | NO | `'{}'` | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `FK (document_template_id) -> document_templates(id) ON DELETE SET NULL`
- `FK (issued_by) -> users(id) ON DELETE SET NULL`
- `INDEX idx_issued_documents_ws_submission (workspace_id, submission_id, issued_at DESC)`
- `INDEX idx_issued_documents_ws_asset (workspace_id, asset_id, issued_at DESC)`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

### 5.8 Reporting, notifications and integrations

#### response_presentations

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> response_presentations`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `asset_id` | `uuid` | NO | — | PK FK |
| `user_id` | `uuid` | NO | — | PK FK |
| `revision` | `integer` | NO | `1` | — |
| `configuration` | `jsonb` | NO | `'{}'` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |

- `response_presentations_revision_check` `CHECK ((revision > 0))`
- `response_presentations_pkey` `PRIMARY KEY (workspace_id, asset_id, user_id)`
- `response_presentations_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `response_presentations_user_id_fkey` `FK (user_id) -> users(id) ON DELETE CASCADE`
- `response_presentations_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- Trigger `response_widget_configuration_guard` -> `guard_widget_dashboard_configuration`

#### report_grants

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> report_grants`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `token_hash` | `char(64)` | NO | — | — |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | NO | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `submission_id` | `uuid` | NO | — | FK |
| `expires_at` | `timestamptz` | NO | — | — |
| `revoked_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `report_grants_pkey` `PRIMARY KEY (id)`
- `report_grants_token_hash_key` `UNIQUE (token_hash)`
- `report_grants_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `report_grants_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE CASCADE`
- `report_grants_submission_id_fkey` `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `report_grants_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_report_grants_asset_active (asset_id, expires_at) WHERE (revoked_at IS NULL)`

#### export_jobs

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> export_jobs`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | YES | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `requester_id` | `uuid` | NO | — | FK |
| `format` | `varchar(16)` | NO | — | — |
| `status` | `varchar(32)` | NO | `'queued'` | — |
| `download_token` | `varchar(64)` | YES | — | — |
| `storage_path` | `text` | YES | `''` | — |
| `file_name` | `text` | NO | — | — |
| `file_size` | `bigint` | YES | `0` | — |
| `row_count` | `integer` | YES | `0` | — |
| `error_message` | `text` | YES | `''` | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `status_filter` | `text` | NO | `''` | — |
| `date_from` | `timestamptz` | YES | — | — |
| `date_to` | `timestamptz` | YES | — | — |
| `include_sensitive` | `boolean` | NO | `false` | — |
| `fields_snapshot` | `jsonb` | NO | `'[]'` | — |
| `lease_token` | `uuid` | YES | — | — |

- `export_jobs_download_token_key` `UNIQUE (download_token)`
- `export_jobs_pkey` `PRIMARY KEY (id)`
- `export_jobs_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `export_jobs_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE SET NULL`
- `export_jobs_requester_id_fkey` `FK (requester_id) -> users(id) ON DELETE CASCADE`
- `export_jobs_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX export_jobs_workspace_created (workspace_id, created_at DESC, id DESC)`
- `INDEX idx_export_jobs_asset_created (asset_id, created_at DESC)`
- `INDEX idx_export_jobs_download_token (download_token)`
- `INDEX idx_export_jobs_processing_lease (status, updated_at) WHERE ((status) = 'processing')`
- `INDEX idx_export_jobs_workspace_status (workspace_id, status)`

#### email_queue

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> email_queue`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | `gen_random_uuid()` | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `recipient` | `varchar(255)` | NO | — | — |
| `subject` | `varchar(255)` | NO | — | — |
| `body_html` | `text` | NO | — | — |
| `body_text` | `text` | YES | `''` | — |
| `status` | `varchar(32)` | NO | `'pending'` | — |
| `attempts` | `integer` | NO | `0` | — |
| `max_attempts` | `integer` | NO | `5` | — |
| `last_error` | `text` | YES | — | — |
| `next_attempt_at` | `timestamptz` | NO | `now()` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `sent_at` | `timestamptz` | YES | — | — |
| `lease_token` | `uuid` | YES | — | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `asset_id` | `uuid` | YES | — | FK |
| `actor_id` | `uuid` | YES | — | FK |
| `purpose` | `text` | NO | `'system'` | — |
| `expires_at` | `timestamptz` | YES | — | — |

- `email_queue_pkey` `PRIMARY KEY (id)`
- `email_queue_actor_id_fkey` `FK (actor_id) -> users(id) ON DELETE SET NULL`
- `email_queue_asset_id_fkey` `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `email_queue_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX email_queue_workspace_created (workspace_id, created_at DESC, id DESC)`
- `INDEX idx_email_queue_claim (status, next_attempt_at) WHERE status IN ('pending', 'processing')`
- `INDEX idx_email_queue_workspace (workspace_id)`
- `INDEX idx_review1910_email_queue_asset (asset_id)`

#### workspace_integrations

[LOCK] v5 `migrations/000005_microsoft_planner_integration.up.sql -> workspace_integrations`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `provider` | `text` | NO | — | — |
| `connected_by_user_id` | `uuid` | YES | — | FK |
| `external_tenant_id` | `text` | NO | `''` | — |
| `external_account_label` | `text` | NO | `''` | — |
| `scopes` | `text` | NO | `''` | — |
| `token_ciphertext` | `bytea` | NO | — | — |
| `token_expires_at` | `timestamptz` | NO | — | — |
| `revoked_at` | `timestamptz` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (connected_by_user_id) -> users(id) ON DELETE SET NULL`
- `UNIQUE INDEX idx_workspace_integrations_active (workspace_id, provider) WHERE revoked_at IS NULL`

#### planner_oauth_states

[LOCK] v5 `migrations/000005_microsoft_planner_integration.up.sql -> planner_oauth_states`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `state` | `text` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `session_id` | `text` | NO | `''` | — |
| `code_verifier` | `text` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `expires_at` | `timestamptz` | NO | — | — |

- `PRIMARY KEY (state)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_planner_oauth_states_expires (expires_at)`

#### planner_task_links

[LOCK] v5 `migrations/000005_microsoft_planner_integration.up.sql -> planner_task_links`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `asset_id` | `uuid` | NO | — | FK |
| `submission_id` | `uuid` | NO | — | FK |
| `connection_id` | `uuid` | YES | — | FK |
| `plan_id` | `text` | NO | — | — |
| `bucket_id` | `text` | NO | `''` | — |
| `planner_task_id` | `text` | NO | `''` | — |
| `details_synced` | `boolean` | NO | `false` | — |
| `last_tautan_status` | `text` | NO | `''` | — |
| `last_error` | `text` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |

- `PRIMARY KEY (id)`
- `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `FK (asset_id) -> assets(id) ON DELETE CASCADE`
- `FK (submission_id) -> submissions(id) ON DELETE CASCADE`
- `FK (connection_id) -> workspace_integrations(id) ON DELETE SET NULL`
- `UNIQUE (submission_id)`
- `INDEX idx_planner_task_links_workspace (workspace_id, created_at DESC)`

### 5.9 Operations, governance and recovery

#### operations

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> operations`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `project_id` | `uuid` | NO | — | FK |
| `actor_id` | `uuid` | NO | — | FK |
| `executor_id` | `uuid` | NO | — | FK |
| `kind` | `text` | NO | — | — |
| `template_id` | `text` | NO | — | — |
| `manifest` | `jsonb` | NO | — | — |
| `request_key` | `uuid` | NO | — | — |
| `request_fingerprint` | `text` | NO | — | — |
| `status` | `text` | NO | — | — |
| `lease_owner` | `uuid` | YES | — | — |
| `lease_expires_at` | `timestamptz` | YES | — | — |
| `next_attempt_at` | `timestamptz` | NO | `now()` | — |
| `attempts` | `integer` | NO | `0` | — |
| `error_code` | `text` | NO | `''` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `finished_at` | `timestamptz` | YES | — | — |

- `operations_attempts_check` `CHECK ((attempts >= 0))`
- `operations_kind_check` `CHECK ((kind = 'suite_install'))`
- `operations_status_check` `CHECK status IN ('queued', 'running', 'retry_wait', 'needs_attention', 'cancel_requested', 'cancelled', 'succeeded')`
- `operations_pkey` `PRIMARY KEY (id)`
- `operations_workspace_id_project_id_actor_id_kind_request_ke_key` `UNIQUE (workspace_id, project_id, actor_id, kind, request_key)`
- `operations_actor_id_fkey` `FK (actor_id) -> users(id) ON DELETE CASCADE`
- `operations_executor_id_fkey` `FK (executor_id) -> users(id) ON DELETE CASCADE`
- `operations_project_id_fkey` `FK (project_id) -> projects(id) ON DELETE CASCADE`
- `operations_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX operations_claim_idx (next_attempt_at, created_at) WHERE status IN ('queued', 'running', 'retry_wait', 'cancel_requested')`
- `INDEX operations_scope_idx (workspace_id, project_id, created_at DESC)`
- `INDEX operations_workspace_created (workspace_id, created_at DESC, id DESC)`

#### operation_steps

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> operation_steps`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `operation_id` | `uuid` | NO | — | PK FK |
| `step_key` | `text` | NO | — | PK |
| `sequence` | `integer` | NO | — | — |
| `status` | `text` | NO | `'pending'` | — |
| `resource_type` | `text` | NO | — | — |
| `resource_id` | `uuid` | NO | — | — |
| `resource_revision` | `integer` | NO | `0` | — |
| `resource_owned` | `boolean` | NO | `true` | — |
| `finished_at` | `timestamptz` | YES | — | — |

- `operation_steps_status_check` `CHECK status IN ('pending', 'succeeded')`
- `operation_steps_operation_id_sequence_key` `UNIQUE (operation_id, sequence)`
- `operation_steps_pkey` `PRIMARY KEY (operation_id, step_key)`
- `operation_steps_operation_id_fkey` `FK (operation_id) -> operations(id) ON DELETE CASCADE`

#### operation_events

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> operation_events`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `operation_id` | `uuid` | NO | — | PK FK |
| `sequence` | `bigint` | NO | `generated always (1, +1)` | PK |
| `code` | `text` | NO | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `operation_events_pkey` `PRIMARY KEY (operation_id, sequence)`
- `operation_events_operation_id_fkey` `FK (operation_id) -> operations(id) ON DELETE CASCADE`
- Generated sequence `operation_events_sequence_seq` starts at 1, increment 1, cache 1, no explicit min/max.

#### audit_events

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> audit_events`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `user_id` | `uuid` | YES | — | FK |
| `action` | `varchar(100)` | NO | — | — |
| `target_type` | `varchar(100)` | NO | — | — |
| `target_id` | `varchar(100)` | NO | — | — |
| `metadata` | `jsonb` | NO | `'{}'` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |

- `audit_events_pkey` `PRIMARY KEY (id)`
- `audit_events_user_id_fkey` `FK (user_id) -> users(id) ON DELETE SET NULL`
- `audit_events_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX audit_jobs_target (workspace_id, target_type, target_id, created_at DESC)`
- `INDEX idx_audit_workspace_time (workspace_id, created_at DESC)`

#### health_rules

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> health_rules`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `code` | `text` | NO | — | PK |
| `consecutive_failures` | `integer` | NO | `0` | — |

- `health_rules_pkey` `PRIMARY KEY (workspace_id, code)`
- `health_rules_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`

#### health_samples

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> health_samples`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `observed_at` | `timestamptz` | NO | — | PK |
| `status` | `text` | NO | — | — |

- `health_samples_pkey` `PRIMARY KEY (workspace_id, observed_at)`
- `health_samples_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`

#### health_incidents

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> health_incidents`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `code` | `text` | NO | — | — |
| `status` | `text` | NO | — | — |
| `opened_at` | `timestamptz` | NO | — | — |
| `updated_at` | `timestamptz` | NO | — | — |
| `recovered_at` | `timestamptz` | YES | — | — |
| `acknowledged_at` | `timestamptz` | YES | — | — |
| `acknowledged_by` | `uuid` | YES | — | FK |
| `occurrences` | `integer` | NO | `1` | — |

- `health_incidents_status_check` `CHECK status IN ('open', 'recovered')`
- `health_incidents_pkey` `PRIMARY KEY (id)`
- `health_incidents_acknowledged_by_fkey` `FK (acknowledged_by) -> users(id) ON DELETE SET NULL`
- `health_incidents_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `UNIQUE INDEX health_incidents_open (workspace_id, code) WHERE (status = 'open')`
- `INDEX health_incidents_history (workspace_id, opened_at DESC)`

#### health_observations

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> health_observations`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `observed_at` | `timestamptz` | NO | — | — |
| `payload` | `jsonb` | NO | — | — |

- `health_observations_pkey` `PRIMARY KEY (workspace_id)`
- `health_observations_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`

#### trash_policies

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> trash_policies`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `workspace_id` | `uuid` | NO | — | PK FK |
| `auto_purge` | `boolean` | NO | `false` | — |
| `retention_days` | `integer` | NO | `30` | — |
| `updated_at` | `timestamptz` | NO | `now()` | — |
| `updated_by` | `uuid` | YES | — | FK |

- `trash_policies_retention_days_check` `CHECK (((retention_days >= 7) AND (retention_days <= 365)))`
- `trash_policies_pkey` `PRIMARY KEY (workspace_id)`
- `trash_policies_updated_by_fkey` `FK (updated_by) -> users(id) ON DELETE SET NULL`
- `trash_policies_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- Trigger `maintenance_write_fence` -> `tautan_guard_business_write`

#### governance_snapshots

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> governance_snapshots`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | FK |
| `created_by` | `uuid` | YES | — | FK |
| `kind` | `varchar(30)` | NO | `'manual'` | — |
| `format` | `varchar(20)` | NO | `'sql'` | — |
| `filename` | `varchar(255)` | NO | — | — |
| `size_bytes` | `bigint` | NO | `0` | — |
| `table_count` | `integer` | NO | `0` | — |
| `record_count` | `bigint` | NO | `0` | — |
| `sha256_checksum` | `varchar(64)` | NO | — | — |
| `status` | `varchar(50)` | NO | `'verified'` | — |
| `notes` | `text` | NO | `''` | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `payload` | `bytea` | NO | `empty bytes` | — |

- `governance_snapshots_pkey` `PRIMARY KEY (id)`
- `governance_snapshots_created_by_fkey` `FK (created_by) -> users(id) ON DELETE SET NULL`
- `governance_snapshots_workspace_id_fkey` `FK (workspace_id) -> workspaces(id) ON DELETE CASCADE`
- `INDEX idx_governance_snapshots_ws_created (workspace_id, created_at DESC)`

#### database_backup_imports

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> database_backup_imports`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `id` | `uuid` | NO | — | PK |
| `workspace_id` | `uuid` | NO | — | — |
| `user_id` | `uuid` | NO | — | — |
| `session_id` | `text` | NO | — | — |
| `scope` | `text` | NO | — | — |
| `state` | `text` | NO | — | — |
| `payload` | `bytea` | NO | — | — |
| `file_sha256` | `text` | NO | — | — |
| `current_fingerprint` | `text` | NO | — | — |
| `confirmation_hash` | `text` | YES | — | — |
| `created_at` | `timestamptz` | NO | `now()` | — |
| `expires_at` | `timestamptz` | NO | — | — |
| `completed_at` | `timestamptz` | YES | — | — |

- `database_backup_imports_scope_check` `CHECK scope IN ('workspace', 'server')`
- `database_backup_imports_state_check` `CHECK state IN ('review', 'confirmed', 'completed', 'cancelled')`
- `database_backup_imports_pkey` `PRIMARY KEY (id)`
- `INDEX database_backup_imports_expiry (expires_at)`

#### restore_audit_records

[LOCK] v1 `migrations/000001_initial_schema.up.sql -> restore_audit_records`

| Column | SQL type | Null | Default | Constraints |
|---|---|---|---|---|
| `audit_id` | `uuid` | NO | — | PK |
| `manifest_id` | `uuid` | NO | — | — |
| `outcome` | `text` | NO | — | — |
| `payload` | `jsonb` | NO | — | — |
| `checksum` | `text` | NO | — | — |
| `signature` | `text` | NO | — | — |
| `completed_at` | `timestamptz` | NO | — | — |
| `persisted_at` | `timestamptz` | NO | `now()` | — |

- `restore_audit_records_checksum_check` `CHECK ((checksum ~ '^[0-9a-fA-F]{64}$'))`
- `restore_audit_records_outcome_check` `CHECK outcome IN ('verified', 'failed')`
- `restore_audit_records_signature_check` `CHECK ((signature ~ '^[0-9a-fA-F]{64}$'))`
- `restore_audit_records_pkey` `PRIMARY KEY (audit_id)`
- `INDEX restore_audit_records_manifest_idx (manifest_id, completed_at DESC)`
- Trigger `restore_audit_records_immutable` -> `prevent_restore_audit_mutation`

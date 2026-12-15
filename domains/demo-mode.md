# Opt-in demo workspace, simulator and local recovery

Operations & governance · stage 9 · 18 files · 2168 LOC (1959 primary) · 0 primary HTTP routes · 0 table declarations · 2 screens

Depends on [system-contract](../SYSTEM_CONTRACT.md), [data-model](../DATA_MODEL.md), [ui-spec](../UI_SPEC.md), [workspace-settings](workspace-settings.md), [operations-samples](operations-samples.md)

## Behavior and critical flows [LOCK]


### Build gates and entry

- Tester -> exercise the application with local examples. demoMode = VITE_TAUTAN_DEMO exactly "1". prototypeToolsEnabled = demoMode AND (DEV OR VITE_TAUTAN_ENABLE_PROTOTYPE_LAB exactly "1"). Development alone opens sign-in without a backend. Backend hydration returns false in demo. Otherwise seed an empty TAUTAN Workspace with no current user, project filter all and HTML disabled. `web/src/lib/runtime.ts -> demoMode` `web/src/lib/runtime.ts -> prototypeToolsEnabled` `web/src/lib/store.ts -> seed` `web/src/lib/store.ts -> emptySeed` `web/src/lib/store.ts -> hydrateFromBackend`
- Developer Lab requires local role super. Role picker -> first active user with requested role. IF none THEN show missing profile notice and keep user. ELSE close creation, link, distribution, command and mobile surfaces -> switch only to active user -> reset project to all -> staff opens /checkin, analyst /analytics, other /dashboard. `web/src/views/developer-lab.tsx -> DeveloperLab` `web/src/components/prototype-controls.tsx -> RoleImpersonator` `web/src/lib/store.ts -> switchUser`

### Workspace lifecycle

- Generate or wipe -> confirm replacement. Both require demoMode AND local role super ELSE return false or deny with no replacement. Both unblock writes, clear edit audit timers and recovery error, emit tautan-workspace-restored and return true. Local draft removal is best effort. `web/src/components/prototype-controls.tsx -> DemoLifecycle` `web/src/lib/store.ts -> generateDemo` `web/src/lib/store.ts -> wipeDemo`
- Generate -> seed Nusantara Workspace, Asia/Jakarta, actor alex, project all, default role editor. Include fixtures for assets, responses, masters, users, projects, roles, audit and option lists. Enable pages, microsites, links, master, reports, approval, checkin, html, assets, randomSvg and documentStudio. Disable planner and googleSignIn. Shift asset creation/update and response submission by simulatedNow minus wall time. Set pinExpires = simulatedNow + 86,400,000 ms. Remove tautan-respondent-* drafts, seed traffic. `web/src/lib/store.ts -> seed` `web/src/lib/store.ts -> generateDemo`
- Wipe -> remove tautan-respondent-* AND tautan-ui:* keys -> empty assets, responses and summaries, datasets, projects, audit, traffic and options. Preserve current user as active super with zero project assignments. Restore initial roles and simulator defaults. Name My Workspace, Asia/Jakarta, project all. `web/src/lib/store.ts -> wipeDemo` `web/src/lib/simulation.ts -> defaultSimulation`

### Local simulation

- Network controls set delay, missing lookups and submission failures. Time controls set clock or return live. SimulationConfig `{latency:0|300|1500,lookupNotFound:boolean,submissionFailure:boolean,clockMode:"live"|"day"|"week"|"custom",customDate:string,sound:boolean}` persisted under tautan-simulation-v1. Update accepts a partial object. Reset to 300 ms, false, false, live, empty date, sound true. Rehydrate only supported values, failure flags ONLY IF strictly true, customDate ONLY IF valid date string. Storage failure permits memory-only simulation. `web/src/components/prototype-controls.tsx -> NetworkControls` `web/src/components/prototype-controls.tsx -> TimeControls` `web/src/lib/simulation.ts -> SimulationConfig` `web/src/lib/simulation.ts -> useSimulation` `web/src/lib/simulation.ts -> defaultSimulation`
- simulatedRequest(optional AbortSignal) -> wait current latency -> resolve void. Already aborted OR cancelled during wait -> reject AbortError "Cancelled". `web/src/lib/simulation.ts -> simulatedRequest`
- Clock updates every second. IF custom with valid date THEN fixed parsed milliseconds ELSE wall time + day 86,400,000 OR week 604,800,000 OR 0. Window valid ONLY IF both supplied endpoints parse AND start < end AND start <= now < end. Missing endpoints unbounded. Availability = Published AND active window AND (nonlink OR now before optional link expiry). `web/src/hooks/use-simulated-now.ts -> useSimulatedNow` `web/src/lib/simulation.ts -> simulatedNow` `web/src/lib/simulation.ts -> withinWindow` `web/src/lib/simulation.ts -> assetAvailable`

### Response and traffic bursts

- Choose published page or link within project. Priority selected ID -> route asset -> first page -> first candidate. Ignore if missing or busy. Input `{assetId:string,count:10|50}`. UI checks super, store permits super OR super_admin. Unauthorized, missing, wrong type or unavailable asset -> 0. `web/src/components/prototype-controls.tsx -> BurstControls` `web/src/lib/store.ts -> burstResponses` `web/src/lib/store.ts -> burstTraffic`
- Page requires pages feature AND collectResponses AND (no HTML OR htmlCollect AND HTML feature). Simulated submissionFailure -> 0. Use masters ONLY IF master enabled. Effective approval = setting AND feature. Attempt count times -> prepend successful records -> audit -> return actual number. Fewer records allowed. `web/src/lib/store.ts -> burstResponses`
- Initialize used keys from existing same-asset responses after trim and lowercase. For each attempt resolve lookup versions and key columns. IF lookupNotFound THEN no candidates. IF uniqueKey THEN exclude used keys. Choose eligible row by (random person index + attempt index) modulo available count, record row snapshot and version. Missing row -> manual DEMO-{suffix} IF allowed ELSE skip attempt. Derive dependent answers from lookup row. Fallback key = employee/student ID field, email field or generated ID. Skip duplicate normalized keys IF uniqueKey. `web/src/lib/demo-responses.ts -> generateResponses`
- Generated record `{id:string,assetId:string,serial:string,key:string,submittedAt:ISO timestamp,answers:map<string,string|string[]>,snapshot:object,fieldLabels:map<string,string>,sensitiveFields:string[],masterVersions:map<string,number>,status:string,notes:[]}`. Serial TT-DEMO-{uppercase suffix}. Timestamp randomly within previous six simulated days. IF approval THEN cycle Pending, Approved, Approved, Needs Revision, Rejected by attempt index ELSE Approved. `web/src/lib/demo-responses.ts -> generateResponses`
- Link requires links feature. For each index i append `{id:string,assetId:string,at:ISO timestamp,channel:string,device:string,count:1,source:"fixture"}` at simulatedNow - i*730000 ms. Cycle channels Direct, Instagram, Newsletter, Website, LinkedIn, QR Code and devices Mobile, Desktop, Mobile, Tablet. Add count to clicks, audit, return count. `web/src/lib/store.ts -> burstTraffic`

### Persistence, import and failure recovery

- Save redacted workspace as tautan-workspace-v1, version 2. Migration rejects versions >2. Earlier parse failure -> seed. Merge of missing or invalid persisted workspace -> keep current. Rehydration error containing Super Admin, Current user or Workspace -> attempt to remove stored workspace and clear error. Other errors -> block writes and show recovery page with details. `web/src/lib/store.ts -> onRehydrateStorage` `web/src/lib/store.ts -> migrate` `web/src/lib/store.ts -> merge` `web/src/lib/storage-recovery.ts -> useStorageRecovery`
- Recovery -> download raw original privately as tautan-original-storage-private.json, report missing payload or storage unavailable. Reset session removes saved workspace and clears session storage best effort -> clear error -> dashboard hash -> reload. Also offer validated restore and demo lifecycle. `web/src/views/storage-recovery.tsx -> StorageRecovery`
- Snapshot controls -> export state JSON or import local backup as super. Accept .json case-insensitive AND file.size <=8,000,000 bytes. Else "Choose a TAUTAN JSON file smaller than 8 MB." Validate schema and references before showing confirmation. Confirm -> replace validated workspace, drafts and simulation locally. Workspace replacement requires super, validates then clones state, unblocks writes, clears recovery and audit timers. Invalid input shows error. `web/src/components/prototype-controls.tsx -> SnapshotControls` `web/src/lib/store.ts -> replaceWorkspace`

## Owner decisions

- [LEGACY_QUIRK] Several invalid states silently fall back or remove saved data. Only other rehydration errors reach the recovery screen. `web/src/lib/store.ts -> onRehydrateStorage` `web/src/lib/store.ts -> merge` `web/src/views/storage-recovery.tsx -> StorageRecovery`
- [LEGACY_QUIRK] Burst controls check super while workspace mutations accept either super or super_admin. `web/src/components/prototype-controls.tsx -> BurstControls` `web/src/lib/store.ts -> burstTraffic` `web/src/lib/store.ts -> burstResponses`

## Acceptance scenarios

- [LOCK] [DEMO-MODE-001](../fixtures/demo-mode.json) · Development alone stays signed out · `web/src/lib/runtime.ts -> prototypeToolsEnabled`
  - Given `{"DEV":true}`
  - When `{"VITE_TAUTAN_DEMO":"0","VITE_TAUTAN_ENABLE_PROTOTYPE_LAB":"1"}`
  - Then `evaluate` · result `{"prototypeToolsEnabled":false,"demoMode":false}` · effects `[]`
- [LOCK] [DEMO-MODE-002](../fixtures/demo-mode.json) · Explicit production demo lab · `web/src/lib/runtime.ts -> prototypeToolsEnabled`
  - Given `{"DEV":false}`
  - When `{"VITE_TAUTAN_DEMO":"1","VITE_TAUTAN_ENABLE_PROTOTYPE_LAB":"1"}`
  - Then `evaluate` · result `{"prototypeToolsEnabled":true,"demoMode":true}` · effects `[]`
- [LOCK] [DEMO-MODE-003](../fixtures/demo-mode.json) · Start is included · `web/src/lib/simulation.ts -> withinWindow`
  - Given `{}`
  - When `{"startAt":"2026-01-01T00:00:00Z","endAt":"2026-01-02T00:00:00Z","time":1767225600000}`
  - Then `evaluate` · result `{"withinWindow":true}` · effects `[]`
- [LOCK] [DEMO-MODE-004](../fixtures/demo-mode.json) · End is excluded · `web/src/lib/simulation.ts -> withinWindow`
  - Given `{}`
  - When `{"startAt":"2026-01-01T00:00:00Z","endAt":"2026-01-02T00:00:00Z","time":1767312000000}`
  - Then `evaluate` · result `{"withinWindow":false}` · effects `[]`
- [LOCK] [DEMO-MODE-005](../fixtures/demo-mode.json) · Invalid start closes window · `web/src/lib/simulation.ts -> withinWindow`
  - Given `{}`
  - When `{"startAt":"bad","time":0}`
  - Then `evaluate` · result `{"withinWindow":false}` · effects `[]`
- [LOCK] [DEMO-MODE-006](../fixtures/demo-mode.json) · Cancellation before wait · `web/src/lib/simulation.ts -> simulatedRequest`
  - Given `{"latency":1500}`
  - When `{"aborted":true}`
  - Then `AbortError` · result `{"message":"Cancelled"}` · effects `[]`
- [LOCK] [DEMO-MODE-007](../fixtures/demo-mode.json) · Published short link increments clicks · `web/src/lib/store.ts -> burstTraffic`
  - Given `{"role":"super","links":true,"status":"Published","clicks":3,"available":true}`
  - When `{"assetId":"demo-link","count":10}`
  - Then `10` · result `{"clicks":13,"eventsAdded":10}` · effects `[]`
- [LOCK] [DEMO-MODE-008](../fixtures/demo-mode.json) · Simulated failure blocks generated submissions · `web/src/lib/store.ts -> burstResponses`
  - Given `{"role":"super","submissionFailure":true,"activeCollector":true}`
  - When `{"assetId":"demo-page","count":50}`
  - Then `0` · result `{"added":0}` · effects `[]`
- [LOCK] [DEMO-MODE-009](../fixtures/demo-mode.json) · Non-super cannot wipe · `web/src/lib/store.ts -> wipeDemo`
  - Given `{"demoMode":true,"role":"editor"}`
  - When `{"action":"wipe"}`
  - Then `deny` · result `{"unchanged":true}` · effects `[]`

## Source map

| Source | Ownership and lines | Role and evidence |
|---|---|---|
| `web/src/components/prototype-controls.tsx` | Primary 1-63 | User actions · `RoleImpersonator`, `NetworkControls`, `TimeControls` |
| `web/src/hooks/use-simulated-now.ts` | Primary 1-9 | Client rules · `useSimulatedNow` |
| `web/src/lib/academic-fixtures.ts` | Primary 1-336 | Client rules · `academicProdiDetailedOptions`, `createDataset` · header through L30 only |
| `web/src/lib/demo-responses.ts` | Primary 1-54 | Client rules · `generateResponses`, `names`, `tasks` |
| `web/src/lib/fixtures.ts` | Primary 1-202 | Client rules · `defaultSettings`, `defaultMicro`, `initialProjects` · header through L30 only |
| `web/src/lib/regression-checks.ts` | Primary 1-122 | Client rules · `RegressionResult`, `runApplicationRegressions`, `field` |
| `web/src/lib/runtime.ts` | Primary 1-3 | Client rules · `demoMode`, `prototypeToolsEnabled` |
| `web/src/lib/simulation.ts` | Primary 1-57 | Client rules · `SimulationConfig`, `defaultSimulation`, `SimulationState` |
| `web/src/lib/storage-recovery.ts` | Primary 1-4 | Client rules · `useStorageRecovery` |
| `web/src/lib/store.ts` | Primary 213, 695-772 · Context (ui-spec) 1-88, 188-211 | Client rules · `asset`, `events`, `WorkspaceState` |
| `web/src/styles/prototype.css` | Primary 1-821 | Layout · `.sr-only`, `.button-upload`, `.tautan-switch` |
| `web/src/views/developer-lab.tsx` | Primary 1-35 | Screen · `DeveloperLab`, `run` |
| `web/src/views/storage-recovery.tsx` | Primary 1-78 | Screen · `StorageRecovery`, `DemoLifecycle`, `SnapshotControls` |
| `web/tests/application-regressions.test.ts` | Primary 1-8 | Client checks · `${result.id}: ${result.label}` |
| `web/tests/backend/acceptance-fixtures.ts` | Primary 1-81 | Test setup · `fixtureAccount`, `fixtureLogin`, `setup` |
| `web/tests/backend/review-fixes.spec.ts` | Primary 113-119 | Browser scenarios · `development without a server shows sign-in instead of sample workspace data` |
| `web/src/components/sample-workspace.tsx` | Context (operations-samples) 1-46 | User actions · `SampleWorkspaceControls`, `sampleReadOnly` |
| `web/tests/backend/sample-workspace.spec.ts` | Context (operations-samples) 1-51 | Browser scenarios · `sampleAssets`, `scholarship`, `realListing` |

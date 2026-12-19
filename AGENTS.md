# AGENTS.md — Nuralink (Laravel for Rust + Inertia React/TS)

Panduan handoff untuk percakapan baru: arsitektur, status terakhir, aturan verifikasi, CI, deploy, testing browser server 155, dan backlog. **Sumber status terbaru selalu: `CHECKLIST.md` (header = commit/CI/deploy terakhir terverifikasi), `git log --oneline -5`, dan `DESIGN_SYSTEM.md`.**

## Ringkasan Proyek & Status Terakhir (19 Des 2026)

- Aplikasi: **Nuralink** (`C:\Users\MSI\nurali`), Rust `laravel-rust 0.4.0` + PostgreSQL + Inertia React/TypeScript/Tailwind (Vite Plus), UI berbahasa Indonesia.
- Repo: `https://github.com/muzub/nurali`, branch utama `main`.
- **UI aktif**: resep 6 dimensi **Tactile Minimal × Soft Rounded (8/12px) × Royal Navy & Sun Gold × Crisp Smooth × Subtle × Plus Jakarta Sans + Tabular Mono** — detail di `DESIGN_SYSTEM.md`. Jangan kembali ke Soft Clay/Apple HIG/emerald lama; jangan hard-code box-shadow atau ukuran font px baru—pakai token CSS (`--bg`, `--surface`, `--surface-2`, `--text`, `--text-muted`, `--primary`, `--primary-hover`, `--primary-contrast`, `--accent`, `--accent-text`, `--accent-contrast`, `--border`, `--success`, `--warning`, `--danger`, `--shadow-1/2/3`, `--r-sm/md/lg/xl`, `--fs-*`, `--dur-fast/--dur/--dur-slow`, `--ease`). Font Plus Jakarta Sans + JetBrains Mono di-host sendiri di `public/fonts/`; inline theme bootstrap di `app.html` wajib memakai `nonce="{{ csp_nonce() }}"`.
- **Main terakhir**: `5fbe360` — *Add public request tracking tokens and stage tags core* (Slice 40; sudah di-push & di-deploy). Verifikasi: `cargo test` **587 passed, 0 failed** (68 target; + `tests/tickets_tracking.rs`, `tests/pages_web.rs`, `tests/master_data_public_lookup.rs`, `tests/master_data_links.rs` & `tests/feature_gates.rs`), `cargo clippy --all-targets -- -D warnings` & `cargo fmt --check` bersih, `migrate:fresh --seed` **47 migrasi** sukses, frontend `npm run types:check`, `npm run check` (197 file, 189 diperiksa), `npm run build` lulus.
- **CI hijau**: `50446764248` (Slice 40 tracking + stage tags, sukses 1m30s), `50445241137` (docs Slice 39, 35s), `50444903249` (Slice 39 smart paste, 1m29s), `50443879245` (docs Slice 38, 1m57s), `50443490505` (Slice 38 binding UI, 1m33s).
- **Server 155**: `/home/feb/nurali` HEAD `5fbe360` (deploy terakhir 19 Des 2026, backup `/home/feb/nurali-backups/nurali-pre-deploy-20261219-120636.sql.gz`), `nurali-app-1` healthy, `nurali-db-1` healthy, `nurali-worker-1` running, migrasi 109 diterapkan (total 47 migrasi, tabel `stage_tags` ada, tidak ada pending), **`https://nurali.152.118.116.155.nip.io/up` 200**, `/livez`, `/readyz`, `/api/v1/health`, `/api/v1/version` 200; `POST /api/v1/public/pages/does-not-exist/track` 404 `TRACKING_NOT_FOUND`, `/track/recover` 404 `PAGE_NOT_FOUND`, `/metrics` tanpa token 401; data sample/produksi utuh (19 registry item, 60 submission sample, 6 halaman sample, 2 dataset aktif). `MAIL_MAILER=log` (butuh `RESEND_API_KEY`), `METRICS_TOKEN` aktif, `APP_URL=https://nurali.152.118.116.155.nip.io`, Google OAuth belum dikonfigurasi. Browser QA live pasca-deploy (`/pages` + editor smart paste preview, `/master-data`, `/p/sample-beasiswa-2026`, `/track/sample-beasiswa-2026` form tracking + uji token invalid 404 yang diharapkan) tanpa overflow; QA keamanan/load live: 13 endpoint API tanpa auth 401, rate limit lookup publik 20→429, security headers CSP/HSTS/frame/nosniff/referrer, `/up` 20/20 sekuensial ±23 ms & 25 paralel semua 200 ±53 ms.
- Slice terbaru selesai & terverifikasi: Governance Recycle Bin (`8703e33`), Sample Responses Purge API (`ac17dbb`), UI redesign Tactile Minimal (`ad41598`), Feature Gate & Permission Consistency (`cb34383`, Slice 35), Master Data Page Links & Archive Usage Guard (`7bf2e99`, Slice 36), Public Page Master Lookup & Email OTP (`94a5b6a`, Slice 37), Page Builder Lookup Binding & Autofill UI (`7a1149e`, Slice 38), Page Builder Smart Paste Dataset Lookup (`ca98cad`, Slice 39), Public Request Tracking & Stage Tags Core (`5fbe360`, Slice 40).
- Subagent bisa terkena limit bulanan OpenCode Go; jika error, lanjutkan langsung: cek `git status`, format/check/clippy, lengkapi test, verifikasi, commit/deploy.

### Dokumen Acuan

- `CHECKLIST.md` — status per slice, ceklis domain blueprint, deviasi parity, kesiapan produksi.
- `README.md` — dokumentasi fitur per slice + catatan deviasi.
- `DESIGN_SYSTEM.md` — token & aturan UI Tactile Minimal/Royal Navy & Sun Gold (wajib dibaca sebelum mengubah frontend).
- `DEPLOYMENT.md`, `.env.production.example`, `docker-compose.yml`, `Dockerfile` — deployment.
- `domains/*.md` + `fixtures/*.json` — spesifikasi domain (kontrak LOCK, wire fields, error matrix, acceptance scenario). Rujuk sebelum slicing fitur, catat deviasi.
- `DATA_MODEL.md`, `SYSTEM_CONTRACT.md`, `UI_SPEC.md`, `BLUEPRINT.md`.
- Framework docs `laravel-rust 0.4.0`: `.agents/skills/` dan `C:\Users\MSI\AppData\Local\Temp\opencode\lr040\laravel-rust-0.4.0\docs\` (`social-login.md`, `cookies.md`, `session.md`, `queues.md`, `queries.md`, `testing.md`, `http-client.md`, dll.). Jangan menebak API dari Laravel PHP.

## Arsitektur & Guardrails

- **Handler tipis**: `src/http/handlers/` (web Inertia) & `src/http/handlers/api/` (JSON `/api/v1`) hanya decode/validasi/transport; logika bisnis di `src/services/`.
- **Service transport-agnostic**: `pub async fn(..., auth: &AuthUser/..., input) -> Result<Dto, AppError>`, tanpa tipe HTTP/Inertia/cookie browser.
- **DTO-only boundary**: struct di `src/dto/` (serde) dicerminkan ke `resources/js/types/` (snake_case). Jangan serialisasi row DB langsung.
- **Auth/otorisasi**: `src/auth/` (`AuthUser`, `PERM_*`, `ROLE_*`, `Principal` session web, bearer token stateless `/api/v1`). Cek `has_permission`, `can_access_project`, role super_admin/admin, feature flag `workspace_settings::is_feature_enabled`.
- **Error**: `AppError` di `src/support/errors.rs` (status/code/pesan/extra fields/Retry-After); web via `web_validation`/`InvalidInput` Inertia errors; internal error generik tanpa bocor detail.
- **API parity**: tiap fitur web memakai service + DTO yang sama untuk `/api/v1`; route API memakai `Authenticated<Principal>` (bearer) dan fitur publik di `/api/v1/public/...`.
- **Database**: PostgreSQL, migrasi forward-only di `database/migrations/` (nomor terakhir 107). Query via `db::query!`; di `db::transaction(async |_| {...})` query builder ikut transaksi. Raw SQL `tx.query` hanya menerima `SqlSafeStr` (`AssertSqlSafe(format!(...))`); placeholder `?`/bind tidak diterjemahkan di raw transaction SQL — gunakan literal tervalidasi atau query macro. **Uji migrasi backfill dengan data existing** sebelum deploy.
- **Queue/jobs**: `src/jobs/` (`SendOutboxEmailJob`, `ProcessExportJob`, `SendChannelAlertJob`), worker `./nuralink queue:work --sleep=3` dengan `QUEUE_CONNECTION=database`. Test default `QUEUE_CONNECTION=sync`; untuk status queued gunakan app factory `.with_env("QUEUE_CONNECTION", "database")`.
- **Audit**: `services::audit::record_for/record_event` best-effort, metadata diredaksi.
- **Frontend**: Inertia v3 React/TS di `resources/js/`: `pages/`, `components/<domain>/`, `components/ui/`, `components/auth/`, `types/`, `schemas/`, `lib/` (`theme.ts` untuk `data-theme` system/light/dark + `useThemeRevision()` + event `nuralink:themechange`). Shell `layouts/WorkspaceLayout.tsx`: sidebar desktop 17rem `.app-sidebar` berlatar `--surface-2` + top bar/drawer mobile (`ui-overlay` backdrop + blur 8px, `.drawer-panel`), grup Workspace/Data & Layanan/Administrasi, item `.nav-item`/`.nav-item-active` (aktif solid `--primary` + `--primary-contrast`), brand mark `BrandMark` (`--accent` + `--accent-contrast`), tile user, tombol Tema & Keluar. Primitives `Button` (`.btn`, `.btn-primary|secondary|ghost|danger|accent`, `.btn-sm|md`), `Badge` (`.badge*`), `Field` (`.field-label` 12.5px 500 + `.input-field`/`.select-field` fokus ring 3px), `EmptyState`, `ConfirmDialog` (`.ui-overlay`/`.ui-dialog` radius `--r-xl` + shadow-3 + tombol close), `AuthShell`, `ToggleField`. `resources/css/app.css` adalah satu-satunya sumber token; blok compatibility di bagian bawah memetakan kelas lama (`bg-white`, `border-black/5`, hue `emerald/rose/amber/sky/violet`, ukuran px arbitrary, `duration-*`) ke token resep. Tidak ada library chart eksternal; SVG inline (`ActivityChart`) membaca CSS var + re-render lewat `useThemeRevision()`.
- **Keamanan**: CSP produksi hanya mengizinkan script ber-nonce + `'strict-dynamic'`, style `'self' 'unsafe-inline'`, font `'self' data:` (tanpa CDN); inline theme script di `resources/views/app.html` memakai `nonce="{{ csp_nonce() }}"` (diuji di `tests/hardening.rs`). Cookie sesi web; cookie visitor `nuralink_visitor` dikecualikan dari enkripsi karena token opaque acak yang divalidasi server-side; secret (OAuth secret, token Telegram, API key WhatsApp, password share report) dienkripsi/hash dan write-only; rate limit `laravel::rate_limit::attempt`; `Cache-Control: private, no-store` untuk respons publik sensitif.
- **Testing conventions**: `#[laravel::test]` di `tests/`; helper di `tests/support/mod.rs` (`seed_demo`, `principal`, `create_member`, `create_role`, `create_api_token`, `demo_id`, `create_published_page`, `submit_public_page`, dll.). Jangan jalankan dua `cargo test` bersamaan (DB Postgres shared). Di PowerShell jangan pipe `cargo test` ke `Select-Object -First N` (menghentikan proses); redirect ke file log lalu parsing.

## Perintah Verifikasi (wajib sebelum commit/push kode)

```powershell
cd C:\Users\MSI\nurali
cargo fmt                       # lalu cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                      # full suite (~5-8 menit); redirect ke file log
cargo run -- migrate:fresh --seed
npm run types:check
npm run check                   # jika gagal format: npm run check:fix lalu npm run check
npm run build
```

Sebelum `git add -A`: pastikan tidak ada `.env`, `.env.production`, `target/`, `node_modules/`, `public/build`, `uploads/`, `.bootstrap-admin.txt` ter-stage. `Cargo.toml`/`Cargo.lock` boleh berubah bila menambah dependency.

## Lingkungan Lokal

- Postgres lokal: Docker container `nuralink-postgres` di `127.0.0.1:5435` (user/pass/db `postgres`/`postgres`/`nuralink`; `.env` `DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5435/nuralink`).
  - Jika Docker Desktop mati setelah restart: `Start-Process 'C:\Program Files\Docker\Docker\Docker Desktop.exe'`, tunggu daemon siap.
  - Jika container belum ada: `docker run -d --name nuralink-postgres -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=nuralink -p 127.0.0.1:5435:5432 postgres:16-alpine`.
- Data demo lokal (`migrate:fresh --seed`): login `admin@nuralink.test` / `password` (admin), `editor@nuralink.test` / `password` (content_editor Prodi); token API demo `nuralink-demo-token`; workspace demo `01900000-0000-7000-8000-000000000001`; admin `...0011`; project Prodi `01900000-0000-7000-8000-000000000101`.
- Test memakai Postgres yang sama/di-reset per test; pastikan Postgres hidup.

## CI & Push

- Workflow `.github/workflows/ci.yml` di **4 self-hosted runner** server `152.118.116.155` (label `nuralink`), job Rust diserialisasi via concurrency `nuralink-ci-rust-db`, cache Cargo per-runner. PR fork di-skip.
- Push:
  ```powershell
  gh auth switch --hostname github.com --user muzub
  git -c credential.helper= -c credential.helper="!gh auth git-credential" push origin main
  gh run list --repo muzub/nurali --workflow CI --limit 3
  gh run watch <run-id> --repo muzub/nurali --exit-status --interval 10
  ```
- Pola slice: branch `feat/<slice>` → implementasi → verifikasi penuh → update `README.md`/`AGENTS.md`/`CHECKLIST.md` → commit → `git switch main && git merge --ff-only feat/<slice>` → push → watch CI hijau → deploy bila ada perubahan kode → smoke/probe/browser test → update header `CHECKLIST.md` (commit/CI/deploy) → commit docs & push.

## Server 155: Aturan Deploy, Data, Testing Browser

- Akses: `ssh server-feb` (`feb@152.118.116.155`); deploy dir `/home/feb/nurali`; container `nurali-app-1`, `nurali-db-1`, `nurali-worker-1`.
- **Aturan penting (permintaan user)**: **deploy hanya jika ada kode/perubahan baru (Rust/frontend/migrasi/Docker). Perubahan dokumentasi (`README.md`, `AGENTS.md`, `CHECKLIST.md`, `DESIGN_SYSTEM.md`) TIDAK perlu deploy ulang.** Jangan menghapus/mengosongkan data, volume DB, uploads, atau container lain di server — deploy hanya mengganti kode & recreate `nurali-app-1`/`nurali-worker-1` setelah backup. Jangan jalankan `docker system prune`/`down -v`/hapus volume. Jangan pernah menghapus `/home/feb/nurali/.env.production`, `.bootstrap-admin.txt`, `docker-compose.override.yml`.
- URL testing publik: **`https://nurali.152.118.116.155.nip.io`** (NPM proxy host 10 → `nurali-app-1:8000`; HTTP `:80` redirect 301 ke HTTPS; valid sampai 19 Des 2027). Domain legacy `nurali.152.118.148.150.nip.io` lewat gateway luar salah route `/api/*` (di luar server 155).
- **Kenapa browser sempat "can't reach this page"**: `nip.io` ada di HSTS preload/Chromium auto-upgrade `http://` → `https://`, sedangkan NPM host 10 sebelumnya belum punya sertifikat TLS. Sudah diperbaiki 19 Des 2026: sertifikat custom lokal (CA `CN=Nuralink Local Dev CA`, leaf SAN `nurali.152.118.116.155.nip.io`, berlaku 365 hari) dibuat di server `/home/feb/npm/custom_ssl/nurali-116-155/` (CA/key/cert), disimpan ke NPM `/home/feb/npm/data/custom_ssl/npm-7/{fullchain.pem,privkey.pem}` dan didaftarkan sebagai certificate NPM id `7`; proxy host 10 di-set `certificate_id=7`, `ssl_forced=true`, `http2_support=true`, `trust_forwarded_proto=true`. Root CA (`ca.crt` publik) sudah diimpor ke Windows `Cert:\CurrentUser\Root` mesin ini (thumbprint `5EF0230BD9F740A072983394D21657A8B7B1F3C5`, berlaku s.d. 2031) sehingga Edge/Chrome di mesin ini membuka HTTPS tanpa peringatan. Let's Encrypt HTTP-01 gagal karena port 80 server 155 tidak bisa dijangkau validator publik (firewall), jadi jangan andalkan LE untuk host 116.155. **Jangan hapus file sertifikat/CA di server**; bila perlu regenerasi, buat cert baru + timpa `data/custom_ssl/npm-7/*` + PUT ulang proxy host 10 (NPM tidak auto-renew provider `other`). Untuk browser di perangkat lain, impor `ca.crt` dari server atau terima warning sertifikat; jangan kembali memakai HTTP karena browser akan upgrade ke HTTPS.
- `.env.production` server: `APP_URL=https://nurali.152.118.116.155.nip.io`, `SESSION_DRIVER=database`, `MAIL_MAILER=log` (butuh `MAIL_MAILER=resend` + `RESEND_API_KEY` untuk email nyata), `TRUSTED_PROXIES=172.16.0.0/12,127.0.0.1,::1`, `TRUSTED_HOSTS=nurali.152.118.116.155.nip.io,localhost,127.0.0.1`, `CORS_ALLOWED_ORIGINS=https://nurali.152.118.116.155.nip.io,http://nurali.152.118.116.155.nip.io,http://nurali.152.118.148.150.nip.io`, `RUN_MIGRATIONS=true`, `METRICS_TOKEN` terisi acak (file server `/home/feb/nurali/.metrics-token`, mode 600 — jangan cetak ke chat), Google OAuth belum dikonfigurasi. Backup env sebelum edit: `.env.production.bak-<timestamp>`. Healthcheck container memakai `Host: localhost` (override server) / host dari `APP_URL` (Dockerfile repo) agar tidak pernah gagal TrustHosts saat domain berganti; override lama yang hardcode domain legacy sudah diganti.
- **Deploy (hanya bila ada kode baru, backup dulu)**:
  ```bash
  cd /home/feb/nurali
  f="/home/feb/nurali-backups/nurali-pre-deploy-$(date +%Y%m%d-%H%M%S).sql.gz"
  docker exec nurali-db-1 pg_dump -U nuralink -d nuralink --clean --if-exists | gzip > "$f"
  git fetch origin main && git reset --hard origin/main
  docker compose --env-file .env.production up -d --build
  # tunggu `docker inspect nurali-app-1 --format '{{.State.Health.Status}}'` = healthy
  ```
  Migrasi otomatis di entrypoint app. Cek logs app bila gagal (migrasi gagal → app restart loop 502). Setelah deploy probe `/up`, `/livez`, `/readyz`, `/api/v1/health`, `/api/v1/version`, dan endpoint slice baru. Catat nama backup terbaru. **Data produksi harus dipertahankan** (jangan reset DB; `migrate:fresh` hanya untuk lokal/test).
- **Login & testing browser (user mengizinkan kita login sendiri tanpa bertanya)**: ambil kredensial admin dari server `/home/feb/nurali/.bootstrap-admin.txt` (baris `email:`/`password:`; saat ini `admin@nuralink.test`, role `super_admin`; **jangan cetak password ke chat**). Jangan reset password kecuali perlu; jika reset, beritahu user di chat.
- **Cara browser test server 155 (terbukti)**: cara utama sekarang **langsung buka `https://nurali.152.118.116.155.nip.io/login`** di browser mesin ini (CA sudah dipercaya di CurrentUser Root; login `admin@nuralink.test` dengan password bootstrap). Sudah diverifikasi 19 Des untuk Slice 40 (`5fbe360`): HTTPS login → `/pages`, editor `/pages/01a281e5-2bf9-7011-beb0-4976db73c7d5` (panel Smart paste + preview), `/master-data`, `/p/sample-beasiswa-2026`, `/track/sample-beasiswa-2026` (`Tracking/Index`, form token tracking + pemulihan, token invalid menampilkan pesan 404 yang diharapkan) 200, tanpa overflow; shared props `features` 13 flag efektif. Catatan: Inertia v3 menaruh props di `<script type="application/json" data-page="app">` (bukan `#app[data-page]`). Fallback bila ada browser/perangkat yang belum trust CA: SSH tunnel lokal ke app server:
  ```powershell
  $p = Start-Process -FilePath ssh -ArgumentList '-N','-o','BatchMode=yes','-o','ExitOnForwardFailure=yes','-o','ServerAliveInterval=30','-L','127.0.0.1:18999:127.0.0.1:8000','server-feb' -WindowStyle Hidden -PassThru
  ```
  Buka `http://localhost:18999/login` (localhost tidak di-upgrade), login `admin@nuralink.test`, lalu `Stop-Process -Id <pid> -Force` setelah selesai. Probe curl publik pakai `https://nurali.152.118.116.155.nip.io/...` (`-k` bila CA belum dipakai curl; curl.exe tidak membaca Windows root store, browser membaca). Jangan pakai port lokal yang sudah terpakai (`Get-NetTCPConnection -LocalPort`).
- **Data server saat ini**: Sample Data 19 registry item / 60 sample submission / 6 halaman sample; uji browser 19 Des (hapus halaman sample → restore → republish; policy retensi diubah lalu dikembalikan ke default off/30) tidak menghapus data. Backup deploy Slice 40: `/home/feb/nurali-backups/nurali-pre-deploy-20261219-120636.sql.gz`; backup sebelumnya `nurali-pre-deploy-20261219-114614.sql.gz`, `...-113112.sql.gz`, `...-111550.sql.gz`, `...-104817.sql.gz` dan backup lain tersimpan di `/home/feb/nurali-backups/`.

## Peta Modul & Backlog

- Service di `src/services/`: `projects`, `roles`, `workspace_users`, `workspace_settings`, `shortlinks`, `qr`, `traffic`, `master_data`, `pages`, `checkin`, `response_insights`, `job_center`, `shared_reports`, `visitor_sessions`, `recycle_bin`, `microsites`, `reports`, `message_templates`, `invitations`, `documents`, `document_docx`, `document_issuance`, `audit`, `api_tokens`, `library`, `google_auth`, `auth_security`, `sample_data`, `notifications`, `notification_channels`, `operations`, `backup`.
- Handler web per domain di `src/http/handlers/` dan API di `src/http/handlers/api/`; halaman JS di `resources/js/pages/` termasuk `Projects/Index`, `Pages/Index|Public`, `Microsites/Index|Public`, `CheckIn/Index`, `Analytics/Index`, `Operations/Index`, `SharedReport/Public`, `Trash/Index`, `Responses/Index`, `Reports/Index`, `MasterData/Index`, `Library/Index`, `Links/Index`, `Documents/Index`, `People/Users|Roles|Invitations`, `Invitations/Activate`, `Settings/Index`, `Auth/Login|ForgotPassword|ResetPassword`.
- Slice terverifikasi & ter-deploy mencakup: Projects/Auth, Roles/Users, Settings/Features, Short Links, Master Data, Pages/Submissions, Reports (async+ZIP), Message Templates, Invitations, Document Studio/Issuance/DOCX, Audit, API Tokens, File Library, Google OAuth operator, Session Controls, Sample Data + flagged response purge API, Email Outbox + automatic submission/review emails, Telegram/WhatsApp channels, Operations health/maintenance, Backup/Restore workspace, Microsites, Check-in & Receipts, Response Insights/Analytics, Job Center, Reports Sharing, Google Visitor Sessions, Governance Recycle Bin, UI redesign Tactile Minimal, Feature Gate & Permission Consistency (Slice 35 `cb34383`), Master Data Page Links & Archive Usage Guard (Slice 36 `7bf2e99`), Public Page Master Lookup & Email OTP (Slice 37 `94a5b6a`), Page Builder Lookup Binding & Autofill UI (Slice 38 `7a1149e`), Page Builder Smart Paste Dataset Lookup (Slice 39 `ca98cad`), Public Request Tracking & Stage Tags Core (Slice 40 `5fbe360`).
- **Sisa backlog utama**: Tickets tracking/clarification/discussion; Officer assignment/SLA/KPI/reassignment; Governance lifecycle & snapshots (factory reset); HR service catalog/install; People profile/member grants + sample workspace terpisah (open/return/refresh/delete + read-only middleware + banner); Response query/dashboards/comparison lanjutan; Reports composition; File shares/usage/scoped serving; microsite layout gallery/media/blocks lanjutan; template kits/html sandbox/readiness; master data parity (Sheets, `MEMBER_PROFILE_OPTION_LIST_IN_USE`; public lookup/OTP, `DATASET_IN_USE`, `page-links`, binding/autofill UI, smart-paste dataset selesai Slice 36–39); production email nyata, Google OAuth, routing `/api/*` gateway 148.150, E2E/load/security QA final.
- `CHECKLIST.md` §3–§5 memuat ceklis domain dan kesiapan produksi terbaru.

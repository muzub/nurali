# AGENTS.md — Nuralink (Laravel for Rust + Inertia React/TS)

Panduan ini untuk percakapan baru: arsitektur, perintah verifikasi, aturan pengembangan, CI, deploy, testing server, dan status modul. **Sumber status terbaru: baca `CHECKLIST.md` (header = commit/CI/deploy terakhir terverifikasi) dan `git log --oneline -5`.**

## Ringkasan Proyek

- Aplikasi: **Nuralink** (`C:\Users\MSI\nurali`), Rust `laravel-rust 0.4.0` + PostgreSQL + Inertia React/TypeScript/Tailwind (Vite Plus), UI berbahasa Indonesia mengikuti resep **Soft Neumorphism / Clay × Soft Rounded 8px × Sun Gold & Royal Navy × Mechanical Stepped × Subtle × Auto theme** (`DESIGN_SYSTEM.md`).
- Repo: `https://github.com/muzub/nurali`, branch utama `main`, worktree utama `C:\Users\MSI\nurali`.
- Tujuan aktif: menjadikan aplikasi production-ready dan bug-free; modul inti diimplementasikan bertahap per slice (commit terverifikasi → CI → deploy server 155 → smoke test).
- Dokumen penting:
  - `CHECKLIST.md` — status per slice, ceklis domain blueprint, deviasi parity, kesiapan produksi.
  - `README.md` — dokumentasi fitur per slice + catatan deviasi.
  - `DESIGN_SYSTEM.md` — resep desain 6 dimensi (Soft Neumorphism/Clay, Soft Rounded 8px, Sun Gold & Royal Navy, Mechanical Stepped, Subtle, Auto theme), token `--bg/--surface/--primary/--accent/--border/--shadow-*/--fs-*/--dur/--ease`, komponen `btn-clay*`, `clay-badge*`, `clay-sidebar`, `clay-nav-item*`, `clay-overlay`, `clay-dialog`, dan aturan aksesibilitas (wajib dibaca sebelum mengubah frontend).
  - `DEPLOYMENT.md`, `.env.production.example`, `docker-compose.yml`, `Dockerfile` — deployment.
  - `domains/*.md` + `fixtures/*.json` — sumber spesifikasi domain (kontrak LOCK, wire fields, error matrix, acceptance scenario). Selalu rujuk domain terkait sebelum slicing fitur; catat deviasi dengan jelas.
  - `DATA_MODEL.md`, `SYSTEM_CONTRACT.md`, `UI_SPEC.md`, `BLUEPRINT.md` — referensi arsitektur/blueprint.
- Skills framework ada di `.agents/skills/`; docs `laravel-rust 0.4.0` terpasang juga tersedia di `C:\Users\MSI\AppData\Local\Temp\opencode\lr040\laravel-rust-0.4.0\docs\` (cek API exact: `social-login.md`, `cookies.md`, `session.md`, `queues.md`, `queries.md`, `testing.md`, `http-client.md`, dll.). Jangan menebak API dari Laravel PHP.

## Arsitektur & Guardrails

- **Handler tipis**: `src/http/handlers/` (web Inertia) dan `src/http/handlers/api/` (JSON `/api/v1`) hanya decode/validasi/transport; logika bisnis di `src/services/`.
- **Service transport-agnostic**: fungsi `pub async fn(..., auth: &AuthUser/..., input) -> Result<Dto, AppError>` tanpa tipe HTTP/Inertia/cookie browser.
- **DTO-only boundary**: struct di `src/dto/` (Serialize/Deserialize) dicerminkan ke `resources/js/types/` (snake_case). Jangan serialisasi row DB langsung.
- **Auth/otorisasi**: `src/auth/` (`AuthUser`, `PERM_*`, `ROLE_*`, `Principal` session web, bearer token stateless `/api/v1`). Cek `has_permission`, `can_access_project`, role super_admin/admin, dan feature flag `workspace_settings::is_feature_enabled`.
- **Error**: `AppError` di `src/support/errors.rs` (status/code/pesan/extra fields/header Retry-After); web memakai `web_validation`/`InvalidInput` Inertia errors (`field_errors.general` dll.); internal error generik tanpa bocor detail.
- **API parity**: setiap fitur web harus punya pasangan service + DTO yang bisa dipakai `/api/v1`; banyak route API memakai `Authenticated<Principal>` bearer guard. Fitur publik di group `/api/v1/public/...`.
- **Database**: PostgreSQL, migrasi forward-only di `database/migrations/` (nomor terakhir 107 saat ini). Query via `db::query!` macro. Di dalam `db::transaction(async |_| {...})` panggilan query builder memakai transaksi. Raw SQL `tx.query` hanya menerima `SqlSafeStr` (gunakan `AssertSqlSafe(format!(...))`); placeholder `?`/bind tidak diterjemahkan di raw transaction SQL — gunakan literal tervalidasi atau query macro. **Uji migrasi yang mem-backfill data existing secara manual** (data produksi/server bisa berisi baris lama).
- **Queue/jobs**: `src/jobs/` (`SendOutboxEmailJob`, `ProcessExportJob`, `SendChannelAlertJob`), worker menjalankan `./nuralink queue:work --sleep=3` dengan `QUEUE_CONNECTION=database`. Test memakai `QUEUE_CONNECTION=sync`; untuk menguji status queued gunakan app factory `.with_env("QUEUE_CONNECTION", "database")` (lihat `tests/notifications.rs`).
- **Audit**: `services::audit::record_for/record_event` best-effort; metadata diredaksi.
- **Frontend**: React/TS Inertia v3 di `resources/js/`; halaman di `pages/`, komponen domain di `components/<domain>/`, primitive UI di `components/ui/`, tipe di `types/` (re-export `types/index.ts`), validasi/parser di `schemas/`, helper di `lib/`. Desain mengikuti `DESIGN_SYSTEM.md` (Soft Neumorphism/Clay, Sun Gold & Royal Navy); jangan hard-code box-shadow atau ukuran font px baru—gunakan token CSS `--shadow-*`, `--fs-*`, `--r-*`, `--dur/--ease`, dan kelas clay. Shell `WorkspaceLayout.tsx` = sidebar clay desktop + header/drawer mobile + tombol Tema; `lib/theme.ts` mengatur `data-theme` (`system` default). Tidak ada library chart eksternal (SVG inline membaca CSS var).
- **Keamanan**: cookie sesi web framework; cookie visitor `nuralink_visitor` dikecualikan dari enkripsi karena token opaque acak yang divalidasi server-side; secret (OAuth client secret, token Telegram, API key WhatsApp, password share report) dienkripsi/hash dan write-only (DTO hanya `*_set`/`password_set`); rate limit framework `laravel::rate_limit::attempt`; `Cache-Control: private, no-store` untuk respons publik sensitif.
- **Testing conventions**: test fitur HTTP `#[laravel::test] async fn ... (app: Application)` di `tests/`; helper bersama di `tests/support/mod.rs` (`seed_demo`, `principal`, `create_member`, `create_role`, `create_api_token`, `demo_id`, dll.). Jangan jalankan dua proses `cargo test` bersamaan (DB test Postgres shared). Hindari `cargo test ... | Select-Object -First N` di PowerShell (menghentikan proses; redirect ke file log lalu parsing).

## Perintah Verifikasi (wajib sebelum commit/push)

```powershell
cd C:\Users\MSI\nurali
cargo fmt                       # lalu cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                      # full suite; redirect ke file log jika perlu parsing
cargo run -- migrate:fresh --seed
npm run types:check
npm run check                   # jika gagal format: npm run check:fix lalu npm run check
npm run build
```

Sebelum `git add -A`: pastikan tidak ada `.env`, `.env.production`, `target/`, `node_modules/`, `public/build`, `uploads/`, `.bootstrap-admin.txt` yang ikut ter-stage. `Cargo.lock`/`Cargo.toml` boleh berubah bila memang menambah dependency.

## Lingkungan Lokal

- Postgres lokal: container Docker `nuralink-postgres` di `127.0.0.1:5435` (user/pass/db `postgres`/`postgres`/`nuralink`; lihat `.env` `DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5435/nuralink`).
  - Jika Docker Desktop mati setelah restart mesin: `Start-Process 'C:\Program Files\Docker\Docker\Docker Desktop.exe'`, tunggu daemon siap.
  - Jika container belum ada: `docker run -d --name nuralink-postgres -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=nuralink -p 127.0.0.1:5435:5432 postgres:16-alpine`.
- Data demo lokal (`migrate:fresh --seed`): login `admin@nuralink.test` / `password` (admin), `editor@nuralink.test` / `password` (content editor proyek Prodi); token API demo `nuralink-demo-token`; workspace demo `01900000-0000-7000-8000-000000000001`; admin `...0011`; project Prodi `01900000-0000-7000-8000-000000000101`.
- Test memakai database Postgres yang sama/di-reset per test; `cargo test` membutuhkan Postgres hidup.

## CI & Push

- Workflow: `.github/workflows/ci.yml` di **4 self-hosted runner** server `152.118.116.155` (label `nuralink`, nama `nuralink-feb*`), job Rust diserialisasi via concurrency `nuralink-ci-rust-db`, cache Cargo per-runner (`CARGO_TARGET_DIR` di luar workspace) untuk mencegah kebocoran path compile. PR dari fork di-skip.
- Sebelum push: pastikan akun gh aktif `muzub` (sering berubah ke `adeism` → 403):
  ```powershell
  gh auth switch --hostname github.com --user muzub
  git -c credential.helper= -c credential.helper="!gh auth git-credential" push origin main
  gh run list --repo muzub/nurali --workflow CI --limit 3
  gh run watch <run-id> --repo muzub/nurali --exit-status --interval 10
  ```
- Pola kerja slice: buat branch `feat/<slice>` → implementasi (boleh subagent backend+frontend paralel dengan kontrak eksplisit) → verifikasi penuh → update `README.md`, `AGENTS.md` (jika perlu), `CHECKLIST.md` → commit → `git switch main && git merge --ff-only feat/<slice>` → push → watch CI hijau → deploy server 155 → smoke/probe → update header `CHECKLIST.md` (commit terakhir, run CI, status deploy) → commit dokumentasi & push.
- Karena limit penggunaan subagent bisa habis, siap lanjutkan sendiri jika subagent error: cek `git status`, `cargo fmt`/`cargo check`/`cargo clippy`, lengkapi test yang belum ditulis, verifikasi, commit.

## Server 155: Deploy, Probes, Testing Browser

- Akses: `ssh server-feb` (user `feb@152.118.116.155`, BatchMode ambil config SSH). Direktori deploy `/home/feb/nurali`; container `nurali-app-1`, `nurali-db-1`, `nurali-worker-1`.
- **File yang harus dipertahankan di server**: `.env.production`, `.bootstrap-admin.txt` (kredensial admin bootstrap; jangan dicetak ke chat), `docker-compose.override.yml` (healthcheck app pakai Host header tepercaya). Jangan pernah menghapus volume DB.
- URL testing yang bekerja: **`http://nurali.152.118.116.155.nip.io`** (NPM proxy host 10 → `nurali-app-1:8000`). Domain lama `http://nurali.152.118.148.150.nip.io` lewat gateway luar yang salah route `/api/*` (di luar server 155) — jangan gunakan untuk testing API; catat sebagai isu eksternal.
- `.env.production` server saat ini: `APP_URL=http://nurali.152.118.148.150.nip.io` (legacy), `SESSION_DRIVER=database`, `MAIL_MAILER=log` (email hanya di log; butuh `MAIL_MAILER=resend`+`RESEND_API_KEY` untuk kirim nyata), `TRUSTED_PROXIES=172.16.0.0/12,127.0.0.1,::1`, `TRUSTED_HOSTS=nurali.152.118.116.155.nip.io,localhost,127.0.0.1`, `CORS_ALLOWED_ORIGINS=http://nurali.152.118.148.150.nip.io,http://nurali.152.118.116.155.nip.io`, `RUN_MIGRATIONS=true`, `METRICS_TOKEN` kosong (`/metrics` 401), Google OAuth belum dikonfigurasi (visitor redirect → `visitor_error=google_unavailable`).
- **Deploy (lakukan backup DB dulu)**: jalankan script remote via base64 PowerShell untuk menghindari quoting:
  ```bash
  cd /home/feb/nurali
  f="/home/feb/nurali-backups/nurali-pre-deploy-$(date +%Y%m%d-%H%M%S).sql.gz"
  docker exec nurali-db-1 pg_dump -U nuralink -d nuralink --clean --if-exists | gzip > "$f"
  git fetch origin main && git reset --hard origin/main
  docker compose --env-file .env.production up -d --build
  # tunggu healthy: docker inspect nurali-app-1 --format '{{.State.Health.Status}}'
  ```
  Migrasi berjalan otomatis di entrypoint app. Setelah deploy cek `docker compose --env-file .env.production ps`, log app (migrasi sukses), lalu probes `/up`, `/livez`, `/readyz`, `/api/v1/health`, `/api/v1/version`, dan endpoint slice baru.
- **Testing via browser / login**: user mengizinkan kita login sendiri tanpa bertanya. Ambil kredensial admin dari server `/home/feb/nurali/.bootstrap-admin.txt` (`sed -n 's/^email:[[:space:]]*//p' .bootstrap-admin.txt` dan baris `password:`; saat ini email `admin@nuralink.test`, role `super_admin`; jangan print password ke chat), atau reset password jika perlu dan **beritahu user di chat** bila mereset. Untuk curl: POST `/login` form-urlencoded `email`+`password` dengan header `Origin`, `Referer`, `Sec-Fetch-Site: same-origin` ke jar cookie, lalu akses halaman dengan cookie jar.
- **In-app browser & HTTP**: Chromium OpenCode men-*upgrade* navigasi `http://` publik ke `https://` (HttpsUpgrades), sedangkan NPM server 155 belum punya sertifikat TLS untuk `nip.io`/`sslip.io` (gagal `ERR_SSL_UNRECOGNIZED_NAME_ALERT` atau `ERR_BLOCKED_BY_CLIENT`). Solusi yang sudah terbukti: app bind `127.0.0.1:8000` di server, `TRUSTED_HOSTS` server sudah mencakup `localhost,127.0.0.1`; buat SSH tunnel lokal ke port bebas (mis. `ssh -N -o BatchMode=yes -o ExitOnForwardFailure=yes -L 127.0.0.1:18999:127.0.0.1:8000 server-feb`), lalu buka `http://localhost:18999/login` di browser (localhost tidak di-upgrade) dan login memakai kredensial bootstrap. Matikan proses ssh tunnel setelah selesai. Jangan pakai port lokal yang sudah terpakai (cek `Get-NetTCPConnection -LocalPort`). Ini menguji app yang benar-benar berjalan di server 155; URL publik tetap dipakai untuk probe HTTP/curl.
- **Pitfall deploy**: migrasi yang gagal membuat `nurali-app-1` restart loop (502). Cek `docker compose --env-file .env.production logs --tail=80 app`; perbaiki migrasi (uji dengan data existing lokal), commit/push/deploy ulang. Jangan biarkan server dalam kondisi restart.
- Backup lama tersimpan di `/home/feb/nurali-backups/`; sebutkan nama file backup terbaru di laporan/CHECKLIST.

## Status Slice & Peta Modul

Lihat `CHECKLIST.md` untuk daftar lengkap. Slice yang sudah terverifikasi & ter-deploy di main (per 19 Des 2026): Projects/Auth, Roles & Workspace Users, Settings & Features, Short Links, Master Data, Pages & Submissions, Reports & Exports (async worker + ZIP), Message Templates, Invitations, Document Studio/Templates/Variables/Issuance Print+DOCX, Audit Trail, API Tokens, File Library, Google OAuth operator, Identity Session Controls, Sample Data generator, Email Outbox + Test Email, Automatic Email Notifications (submission/review), Notification Channels Telegram/WhatsApp (secret terenkripsi, alert submission), Operations Health/Maintenance (`/livez`,`/readyz`,`/healthz`,`/api/v1/health`,`/metrics`,`system-health`, maintenance write gate), Workspace Backup/Restore (JSON), Microsites, Check-in & Receipts (verifikasi publik receipt/tiket, PIN petugas ter-hash+expiry, rate limit 30/menit, revoke tiket, halaman `/check-in`), Response Insights (`/api/v1/response-overview`, `/analytics`), Operations Job Center (`/api/v1/operation-jobs`, `/operations`, retry/cancel export & email job), Reports Sharing (`/shared-report/{slug}`, `/api/v1/public/reports/...`, grant per-record, ekspor CSV/XLSX/PDF), Google Visitor Sessions (`require_ui_sign_in`, `google_allowed_domains`, cookie `nuralink_visitor`, `/auth/google/visitor/redirect|callback`).
- **Slice 32 (terverifikasi)**: Sample Responses Purge — API `GET/POST /api/v1/workspace/sample-responses/stats|purge`, hanya menghapus submission `is_sample=true` + traffic sample, clamp views, audit; test `sample_responses` 2 lulus (total 569).
- **Slice 33 (UI redesign, terverifikasi & ter-deploy)**: Soft Neumorphism/Clay × Sun Gold & Royal Navy; rewrite `resources/css/app.css`, `DESIGN_SYSTEM.md`, sidebar/drawer `WorkspaceLayout`, `Button`/`Badge`/`EmptyState`/`ConfirmDialog`, `Login` panel navy+gold, theme auto/toggle `lib/theme.ts`, chart var CSS, radius/font/color mapping global. Frontend checks lulus (191 file, 183 diperiksa); browser QA live server 155 via tunnel (login Super Admin, sidebar 3 grup, light/dark tanpa console error).

### Peta file service & handler utama

- `src/services/`: `projects`, `roles`, `workspace_users`, `workspace_settings`, `shortlinks`, `qr`, `traffic`, `master_data`, `pages`, `checkin`, `response_insights`, `job_center`, `shared_reports`, `visitor_sessions`, `recycle_bin`, `microsites`, `reports`, `message_templates`, `invitations`, `documents`, `document_docx`, `document_issuance`, `audit`, `api_tokens`, `library`, `google_auth`, `auth_security`, `sample_data`, `notifications`, `notification_channels`, `operations`, `backup`.
- `src/http/handlers/`: web handlers per domain (`projects.rs`, `pages.rs`, `responses.rs`, `reports.rs`, `settings.rs`, `documents.rs`, `document_issuance.rs`, `checkin.rs`, `operations.rs`, `analytics.rs`, `recycle_bin.rs`, `visitor_auth.rs`, `shared_reports_public.rs`, `public_pages.rs`, `public_microsites.rs`, dll.) dan API handler di `src/http/handlers/api/`.
- `resources/js/pages/`: `Projects/Index`, `Pages/Index`, `Pages/Public`, `Microsites/Index`, `Microsites/Public`, `CheckIn/Index`, `Analytics/Index`, `Operations/Index`, `SharedReport/Public`, `Trash/Index`, `Responses/Index`, `Reports/Index`, `MasterData/Index`, `Library/Index`, `Links/Index`, `Documents/Index`, `People/Users`, `People/Roles`, `People/Invitations`, `Invitations/Activate`, `Settings/Index`, `Auth/Login`, `Auth/ForgotPassword`, `Auth/ResetPassword`.
- `resources/js/components/`: `ui/` (termasuk `ConfirmDialog`), `projects`, `people`, `invitations`, `links`, `master`, `pages`, `responses`, `reports`, `settings`, `documents`, `library`, `analytics`, `operations`, `trash`.
- `ci/runner/` — runner CI self-hosted. `database/seeders/production.rs` — seeder produksi tanpa data demo.

## Sisa Pekerjaan / Backlog Utama

- Modul inti belum lengkap: Tickets tracking/clarification/discussion, Officer assignment/SLA/KPI/reassignment, Governance lifecycle & snapshots (factory reset, dll.), HR service catalog/install, Response query/dashboards/comparison lanjutan, Reports composition, File shares/usage/scoped serving, People profile/member grants, demo mode/operations samples (sample workspace + purge flagged sample responses), Operations suite install, microsite layouts/blocks lanjutan/media, template kits/html sandbox/readiness, master data parity (public lookup/OTP, Sheets, DATASET_IN_USE, page-links), feature gate & permission consistency, PARITY yang terdokumentasi di `CHECKLIST.md` §4.
- Produksi: email nyata (set `MAIL_MAILER=resend` + `RESEND_API_KEY` di server), `METRICS_TOKEN`, konfigurasi Google OAuth, routing `/api/*` di gateway depan 148.150 (di luar server 155), E2E browser QA, uji load/performa, uji restore berkala, review keamanan akhir.

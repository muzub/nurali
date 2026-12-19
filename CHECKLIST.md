# Checklist Implementasi Nuralink

Status per **19 Desember 2026**.

- Commit terakhir terverifikasi: `0ce1fde` - *Add encrypted governance snapshots and workspace export API* (Slice 51; di atas `6db1100` docs Slice 50, `14bd9ce` self-claim, `23fbfc6` docs Slice 49)
- CI terakhir (self-hosted 4 runner): **run `50469637740` sukses** - Changes + Frontend + Rust 2m06s
- Verifikasi lokal: **618 passed, 0 failed** (78 target test; + `tests/governance_snapshots.rs` 2 test; test rate-limit docx di-pin clock), fmt/clippy bersih, `migrate:fresh --seed` **55 migrasi**, frontend `types:check`/`check` (205 file, 197 diperiksa)/`build` lulus
- Deploy server `152.118.116.155` (`/home/feb/nurali`): HEAD `0ce1fde`; `nurali-app-1` healthy, `nurali-db-1` healthy, `nurali-worker-1` running, `nurali-scheduler-1` running; migrasi 117 (total **55 migrasi**, tabel `governance_snapshots` ada); `/up`, `/livez`, `/readyz`, `/api/v1/health`, `/api/v1/version` 200 via HTTPS; `/metrics` tanpa token 401; `GET /api/v1/governance/snapshots/status`, `POST .../trigger`, `GET .../export-sql`, `GET .../export-json` tanpa token 401; `/pages` tanpa auth 302; backup `/home/feb/nurali-backups/nurali-pre-deploy-20261219-161750.sql.gz`; data sample utuh (60 submission, 10 aset aktif; `governance_snapshots=0`, `submission_events=0`)
- QA live terakhir: `/officers` (`Officers/Index`, 1 petugas) tetap normal tanpa overflow/network error; endpoint governance snapshots tanpa token 401; detail QA live, konfigurasi produksi, dan deviasi: lihat `README.md` (Status Saat Ini & Vertical Slice 51).

## Legenda

| Tanda | Arti |
| --- | --- |
| `[x]` | Selesai dan terverifikasi (test/CI) |
| `[~]` | Sebagian diimplementasikan / ada deviasi parity yang terdokumentasi |
| `[>]` | Sedang dikerjakan di working tree (belum commit/verifikasi final) |
| `[ ]` | Belum diimplementasikan |

---

## 1. Fondasi, Autentikasi & Infrastruktur

- [x] Framework resmi `laravel-rust 0.4.0` (Axum/Tokio, Rust 1.100.1), upgrade dari 0.3.0
- [x] Arsitektur guardrail: handler tipis, service transport-agnostic di `src/services/`, DTO di `src/dto/` dicerminkan ke `resources/js/types/`, API parity `/api/v1` + web session
- [x] Session guard web `NuralinkUsers` + `Principal`; bearer guard stateless `ApiTokens`
- [x] Login web, logout, rate limit login 5/menit per `email + IP`
- [x] Perbaikan kritis sesi database: migrasi 097 mengubah `sessions.user_id` menjadi `uuid` (live smoke login + `session_persistence` test)
- [x] Role & permission catalog (`PERM_*`), isolasi workspace/proyek, `super_admin` bypass
- [x] Seeder demo (`db:seed`) dan bootstrap produksi (`db:seed production --force`) tanpa data demo
- [x] Global security headers: `X-Frame-Options`, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`
- [x] CSP berbasis nonce saat `APP_DEBUG=false` + HSTS untuk request HTTPS
- [x] Design system Apple HIG (token, primitives, shell, seluruh halaman) + `DESIGN_SYSTEM.md` — lolos `types:check`/`check`/`build`
- [x] `TRUSTED_PROXIES` (env) + `ClientIp` extractor untuk IP klien di belakang reverse proxy
- [x] Rate limit publik: login, unlock/submit halaman, unlock/resolve link, metadata link/halaman, QR publik, redirect `/s`/`/r`, undangan, redirect Google
- [x] Error internal tidak bocor (`500 INTERNAL_ERROR` generik + log); redaksi metadata sensitif
- [x] Docker multi-stage non-root, healthcheck `/up`, volume `nuralink_uploads`, `POSTGRES_PASSWORD` wajib, port `127.0.0.1:8000`, `no-new-privileges`, `cap_drop: ALL`, `tmpfs /tmp`
- [x] Service `worker` (`./nuralink queue:work --sleep=3`, healthcheck HTTP dinonaktifkan) di `docker-compose.yml` + dokumentasi
- [x] CI self-hosted 4 runner di `152.118.116.155` (label `nuralink`), concurrency DB, skip PR fork
- [x] 100 fixture acceptance tersedia di `fixtures/`; sebagian besar belum dijadikan test parity penuh
- [ ] Endpoint bootstrap publik `/api/v1/auth/bootstrap` (saat ini bootstrap lewat seeder produksi)
- [ ] Pemilih workspace di sesi web (saat ini memakai membership aktif pertama)
- [ ] E2E/browser test otomatis (Playwright/Cypress) di CI

---

## 2. Slice Fungsional yang Sudah Diimplementasikan

- [x] **Slice 1 — Projects & Auth**: CRUD proyek, arsip/unarsip, scope proyek, API web + bearer
- [x] **Slice 2 — Roles & Workspace Users**: CRUD role, permission, member workspace, proteksi eskalasi reset password `admin`/`super_admin`, UI People/Users & People/Roles + 9 role preset
- [x] **Slice 3 — Settings & Features**: nama/slug/timezone/role default, 13 feature flag, Google OAuth settings (super admin)
- [~] **Slice 4 — Short Links**: katalog/editor, draft optimistic lock, publish/deactivate, redirect `/s`/`/r`, interstitial, password, expiry, max clicks, fallback, UTM, QR SVG/PNG, traffic analytics
  - Belum: antrean async traffic 5000 event/drop counter; body JSON malformed `unlock`/`resolve` memakai error 400 framework
- [~] **Slice 5 — Master Data**: dataset berversi, import preview delimited, option list + publikasi, operator lookup, UI `/master-data`
  - Belum: `MEMBER_PROFILE_OPTION_LIST_IN_USE`, sinkronisasi Sheets; lookup publik/OTP, `DATASET_IN_USE`, `page-links`, binding + autofill UI editor, smart-paste dataset lookup selesai (Slice 36–39)
- [~] **Slice 6 — Pages & Submissions**: form builder 15 tipe field, draft/revisi/publish/deactivate, halaman publik `/p/{slug}`, unlock password, submit idempoten, receipt/ticket/unique key, review `start`/`approve`/`reject`/`reopen`, UI Pages/Public/Responses
  - Belum: branching/conditional logic, lampiran file, notes/timeline, OTP/Turnstile, officer assignment/SLA, anonymize/sample, status kustom, feature gate `pages`, template kit
- [~] **Slice 7 — Reports & Exports**: export job CSV/XLSX/PDF (inline sinkron), direct export JSON/CSV, download token, UI `/reports`
  - Belum: worker async/lease/recovery/cleanup, ZIP attachments (selalu failed), analytics query/dashboard, filtered response export, shared report, feature gate `reports`
- [~] **Slice 8 — Message Templates**: 13 grup (3 selectable + 10 otomatis), validasi ketat, revisi atomik, render helper (termasuk Telegram 4096 rune), tab Templates
  - Belum: pengiriman email/outbox/SMTP/Telegram/WhatsApp, integrasi ke alur submission/review, audit
- [~] **Slice 9 — Invitations**: undangan staf, resend/revoke, aktivasi publik `/activate/{token}` (akun baru/existing)
  - Belum: pengiriman email undangan, auto-login setelah accept, audit delivery
- [~] **Slice 10 — Document Studio Settings & Templates**: settings dokumen workspace, CRUD template 9 blok, kondisi, rekomendasi, nomor pattern, tab Documents
  - Belum: media/file library untuk template, HR presets/FEB-UI JPEG, usage tracking
- [~] **Slice 11 — Document Issuance Print + DOCX**: preview terbit, nomor surat, penandatangan/signature, masking sensitif/PIN, replay `issue_key`, rate limit, print browser, render DOCX minimal, preview Word
  - Belum: embed gambar/logo di DOCX, footer/letterhead Word, public supporting DOCX, PDF server, timeline/audit issuance lengkap, aturan HR single participant
- [~] **Slice 12 — Workspace Audit Trail**: tabel `audit_events`, redaksi metadata, hook best-effort, API `/api/v1/workspace/audit`, tab Audit + CSV client
  - Belum: retensi/cleanup, audit atomik transaksi, metadata lengkap untuk semua aksi
- [x] **Slice 14 — API Token Management**: token `nrl_` + 40 hex tampil sekali, hash SHA-256, prefix, expiry, revoke idempoten, `last_used_at`, tab API Tokens
  - Deviasi: token mewarisi seluruh hak user (tanpa scope per token)
- [~] **Slice 15 — File Library**: upload raw binary lokal, allowlist PNG/JPEG/PDF/DOCX/XLSX/CSV/TXT, maks 10 MiB, list/get/download/delete, project scope, soft delete, UI `/library`
  - Belum: multipart, file shares/publik, usage tracking, antivirus, kuota/kadaluarsa
- [~] **Slice 16 — Identity Google**: konfigurasi OAuth workspace (secret terenkripsi `laravel::crypt`, write-only), normalisasi allowed domain, login Google operator via `laravel::auth::social` (PKCE/state, dynamic credentials workspace + fallback env), aturan domain/`hd`, tombol login Google + error banner, form OAuth di Settings, API publik status
  - Belum: auto-create/auto-link akun, visitor Google session untuk halaman publik/microsite, refresh token/profil Google, `POST /api/v1/auth/google/start` API
- [x] **Hardening audit lanjutan**: proteksi eskalasi password, generic internal error, permission Library, redaksi submission, gate izin halaman/asset, CI fork guard, Compose hardening, trusted proxy, rate limit publik, CSP/HSTS, atomic revision/idempotency, unique index, hapus `Box::leak`
- [x] **Slice 17 — Identity Session Controls** (terverifikasi lokal, siap commit): change password web + API, revoke sesi lain web + API, forgot/reset password via `Passwords<Principal>` + email queue, tab Security, halaman Forgot/Reset Password
  - Backend: 14 test `auth_security` lulus; Frontend: `types:check`, `check`, `build` lulus
- [x] **Slice 18 — Sample Data Generator aman** (terverifikasi lokal, siap commit): registry `sample_data_items` (migrasi 098), generate idempoten 19 root item (project, 2 dataset, 2 option list, 6 halaman `sample-*`, 3 link + 30 traffic, 1 template, 4 file library, 60 submission `is_sample`), delete hanya ID registry workspace aktif dengan konfirmasi `acknowledge`, API Bearer + web route + tab Data Sample di Settings (ringkasan, tombol buat, modal konfirmasi hapus)
  - Smoke lokal: generate 19 item → public page OK → settings HTML berisi `sample_data` → delete 19 item/9 asset/60 submission/project sample terhapus → regenerate OK; test membuktikan data real workspace & workspace lain tetap utuh
- [x] **UI redesign Apple HIG**: token/font/palet modern, header frosted, kartu rounded-3xl shadow lembut, tombol pill, input filled, segmented tabs, modal sheet blur, restyle 80+ file halaman/komponen (termasuk halaman publik/auth) + `DESIGN_SYSTEM.md`
- [x] **Slice 19 — Email Outbox & Test Email (Notifications)**: tabel `email_outbox` (migrasi 099), service + `SendOutboxEmailJob` via framework queue/mail, `GET /settings/email` + tombol kirim email tes (rate limit 2/menit/user), API `GET /api/v1/workspace/email-outbox` & `POST .../test`, panel Email di Settings (konfigurasi mailer, tombol tes, daftar outbox status/error). Belum: trigger otomatis submission/review/undangan, kanal Telegram/WhatsApp, retry manual, SMTP client bawaan.
  - Verifikasi: 12 test `notifications` lulus (total 462), frontend checks lulus, migrasi 37 sukses

---

- [x] **Slice 20 — Operations Health & Maintenance**: probe `/livez` `/readyz` `/healthz` `/api/v1/health` `/metrics` (token Bearer di produksi), `GET /api/v1/system-health` + tab Health, tabel `maintenance_states` (migrasi 100), API/web enter-exit + public maintenance status + middleware write gate global (`503 MAINTENANCE_ACTIVE` + Retry-After 30), scope workspace/server + optimistic revision + audit, tab Maintenance. Belum: incident history/ack, scheduled/draining, worker heartbeat, disk metrics, banner publik.
  - Verifikasi: 6 test `operations` lulus (total 468), frontend checks lulus, migrasi 38 sukses

- [x] **Slice 21 — Workspace Backup & Restore (JSON)**: export archive workspace (super_admin, attachment JSON), preview validasi + ringkasan, restore transaksi aman dengan konfirmasi `acknowledge` + frasa `RESTORE WORKSPACE`, validasi konflik lintas workspace + rollback, audit `backup_exported`/`backup_restored`, tab Backup di Settings (unduh, pilih file + preview, checkbox + frasa). Excludes users/roles/tokens/audit/library/files/other workspaces. Belum: enkripsi password, signature provider, backup seluruh server, file binary library, jadwal otomatis.
  - Verifikasi: 9 test `backup_restore` lulus (total 477), frontend checks lulus, migrasi 38 sukses

- [x] **Slice 22 — Microsites**: migrasi 101 (`microsites`, `microsite_drafts`, `microsite_published_versions`), konten tervalidasi (profil/tema/6 tipe blok), draft optimistic lock, publish/deactivate + unique active slug, feature gate & permission mirror Pages, audit, API Bearer + web + publik `/m/{slug}` (rate limit), UI katalog/editor/block builder + halaman publik bertema Apple HIG. Belum: block embed HTML/media upload/analytics/domain kustom.
  - Verifikasi: 12 test `microsites` lulus (total 489), frontend checks lulus, migrasi 39 sukses

- [x] **Slice 23 — Automatic Notifications (Email Triggers)**: tabel `workspace_notification_settings` (migrasi 102), API `GET/PUT /api/v1/workspace/notification-settings`, web `POST /settings/email/notifications` + UI toggle di tab Email; trigger best-effort saat submission baru (email petugas via template `officer_notification` + tanda terima responden via `respondent_receipt`) dan review approve/reject (email update ke responden), semua lewat outbox + queue job; test `notifications_auto`; alias query `/responses?asset=`; fix flaky test `document_issuance_view` (travel_to sebelum submit pertama). Belum: Telegram/WhatsApp, notif petugas saat review, retry manual, pengiriman nyata tanpa Resend.
  - Verifikasi: 8 test `notifications_auto` lulus (total 497), frontend checks lulus, migrasi 40 sukses

- [x] **Slice 24 — Reports Async Worker & ZIP Export**: `ProcessExportJob` via framework queue (inline saat sync test, async via worker di produksi; idempoten, status queued/processing/completed/failed, dispatch gagal → failed), ZIP nyata berisi `manifest.json`, `submissions.csv`, `submissions.json`, `README.txt` (filter & redaksi sama, kosong tetap valid), test antrean database + isi ZIP; test lama diperbarui.
  - Verifikasi: total 499 test lulus, clippy/fmt bersih

- [x] **Slice 25 — Notification Channels (Telegram & WhatsApp)**: migrasi 103 menambah kolom kanal + secret terenkripsi (`telegram_bot_token_enc`, `whatsapp_api_key_enc`), DTO hanya `*_set` (write-only, blank = pertahankan secret). Validasi Telegram (token + chat id ≤128, thread id >0) & WhatsApp (URL gateway HTTPS publik anti-SSRF ≤1000, target ≤128, API key opsional). Pengiriman via HTTP client framework timeout 10s (Telegram `sendMessage` JSON HTML; WhatsApp gateway JSON + header Bearer/X-API-Key), error `502 CHANNEL_DELIVERY_FAILED` dengan redaksi secret. Endpoint tes API `POST /api/v1/workspace/notification-channels/test` + web `POST /settings/email/channels/test`; UI kanal + kartu Tes kanal di Settings → Email. Alert submission via `SendChannelAlertJob` (best-effort, redaksi sensitif/PIN, 15 baris, potong 150 char), tidak menggagalkan submit. Test `notification_channels` 15 lulus (total 514), migrasi 41 sukses. Belum: notif petugas saat review, retry manual outbox, rate limit endpoint tes.
  - Verifikasi: 15 test `notification_channels` lulus (total 514), frontend checks lulus, migrasi 41 sukses

- [x] **Slice 26 — Check-in & Receipts**: migrasi 104 (`ticket_hash` backfill SHA-256 pada `submissions`, `checked_in_at`, `ticket_revoked_at`), page settings `checkin_pin_hash` + `pin_expires` (write-only, DTO hanya `checkin_pin_set`), verifikasi publik receipt/tiket tanpa jawaban/token/submission ID, check-in operator API+web via token/submission dengan PIN 4–6 digit + expiry strictly after now + eligibility approval + event mismatch + gate fitur `pages`/`checkin` + rate limit 30/menit (`Retry-After: 60`), revoke tiket API+web, halaman `/check-in`, panel verifikasi publik, badge & aksi revoke di Responses. Test `checkin_receipts` 11 lulus (total 525), migrasi 42 sukses. Belum: timeline event khusus (audit best-effort), scanner kamera QR/barcode.
  - Verifikasi: 11 test `checkin_receipts` lulus (total 525), frontend checks lulus, migrasi 42 sukses

- [x] **Slice 27 — Response Insights / Analytics Overview**: API `GET /api/v1/response-overview` (project_id, days 7/30/90, timezone; `400 INVALID_PROJECT`, `503 OVERVIEW_UNAVAILABLE` untuk days/timezone invalid, `403` tanpa izin `responses`), agregasi total respons/pending actionable per halaman (approval=true di draft+snapshot published, hanya untuk `approve`/super_admin), eksklusi submission sample, scope proyek non-archived & assigned projects, time series 2×days dengan konversi timezone (respons + views/clicks `traffic_events`). Web `/analytics` (Inertia `Analytics/Index` props overview/projects/filters/page_summaries/error), UI filter proyek/periode/timezone, kartu ringkasan, grafik aktivitas SVG aksesibel, tabel halaman, nav Analytics untuk izin `responses`. Test `response_insights` 6 lulus (total 531). Belum: page view events harian, dashboard widget privat, query engine lanjutan.
  - Verifikasi: 6 test `response_insights` lulus (total 531), frontend checks lulus

- [x] **Slice 28 — Operations Job Center**: API `GET /api/v1/operation-jobs` (filter kind/status/project/from/until, cursor base64 `{at,kind,id}` maks 512 byte, limit 1..50 default 25), detail, aksi `cancel`/`retry` dengan optimistic lock `expected_updated_at` (`409 JOB_CONFLICT`), `422 DUPLICATE_DELIVERY_RISK` untuk retry email `delivery_unknown` tanpa konfirmasi, rate limit 30/user/menit (`429` + `Retry-After: 60`). Export job owner-only + izin export + admin visibility; email job admin-only; DTO tanpa recipient/subject/body. Retry export dispatch `ProcessExportJob` (expiry +24 jam, error dibersihkan), retry email dispatch `SendOutboxEmailJob` (attempts/error/sent_at reset); cancel set `cancelled` (email sender no-op bila bukan pending). Web `/operations` (Inertia `Operations/Index` props jobs/filters/error) + aksi dengan flash `"Job dibatalkan."`/`"Job dijadwalkan ulang."`; UI filter, tabel/kartu responsif, dialog konfirmasi aksesibel, checkbox pengiriman ganda, pagination append+dedupe, nav Operations untuk izin create/export/settings. Test `job_center` 8 lulus (total 539). Belum: suite jobs, endpoint email-test khusus, expiry/authorization email, request_id audit, polling otomatis UI.
  - Verifikasi: 8 test `job_center` lulus (total 539), frontend checks lulus

- [x] **Slice 29 — Reports Sharing (Laporan Bersama)**: migrasi 105 `report_grants`, page settings `shared_report` (enabled/id_scoped/protected + hash password write-only/schedule/visible_fields/allow_export, validasi field `shared_report`), API publik `meta`/`data`/`unlock`/`export` dengan password/grant/identity + rate limit 10/menit + `Cache-Control: private, no-store` + redaksi sensitif/PIN historis + metrik/record, grant staff create/revoke (hash SHA-256 saja, TTL 15m default cap 24j), ekspor CSV/XLSX/PDF reuse builder laporan, halaman publik `/shared-report/{slug}` + UI Laporan bersama di Page settings. Test `reports_sharing` 10 lulus (total 549), migrasi 43 sukses. Belum: UI staff grant per record, daftar grant, komposisi laporan lanjutan.
  - Verifikasi: 10 test `reports_sharing` lulus (total 549), frontend checks lulus, migrasi 43 sukses

- [x] **Slice 30 — Google Visitor Sessions**: migrasi 106 `visitor_sessions`, page settings `require_ui_sign_in` + `google_allowed_domains` (override halaman/fallback workspace/`*`, clear via `null`/string kosong), helper provider Google per workspace, sesi visitor cookie opaque `nuralink_visitor` 12 jam (token acak 32 byte, hash SHA-256), gate `GET/unlock/submit` halaman publik (`403 VISITOR_SIGN_IN_REQUIRED`, fields null saat belum masuk), OAuth `/auth/google/visitor/redirect` + `/callback` dengan pending session + sanitasi `next` + validasi domain + `social::fake()` test, UI halaman publik kartu gate + error `visitor_error` + chip email, UI Page settings Akses pengunjung. Test `visitor_sessions` 12 lulus (total 561), migrasi 44 sukses. Belum: gate microsite, logout/idle timeout, auto-link akun.
  - Verifikasi: 12 test `visitor_sessions` lulus (total 561), frontend checks lulus, migrasi 44 sukses

- [x] **Slice 31 — Governance Recycle Bin (Trash, Restore, Purge, Retensi)**: migrasi 107 (`assets.deleted_by`/`purge_after`, kolom deleted `datasets`, tabel `trash_policies`), soft delete aset `DELETE /api/v1/assets/{asset}` & `/api/v1/pages/{page}` (revisi + izin `deleteOwn`/`deleteOthers`, audit `asset_trashed`, publik revoked), archive dataset ikut mengisi deleted fields, API `/api/v1/trash` (list cursor 25, policy default false/30, can_restore/can_purge, responses count), `PUT /api/v1/trash/policy` (super_admin, retensi 7..365, auto purge wajib ack, rewrite `purge_after`), `POST /api/v1/trash/{id}/{action}` restore (Inactive, revision+1, draft revision+1+updated_by, gate fitur/edit/owner/content_editor/proyek archived) & purge (super_admin + ack + frasa `DELETE PERMANENTLY`, hapus cascade, idempoten via audit), API `/api/v1/governance/recycle-bin` (module pages/links/masters, cursor 50, total_count, aset+dataset), restore/purge governance (dataset butuh master → clear archived+deleted; aset cocok tipe; purge super_admin + frasa `PERMANENT DELETE` → `PHRASE_MISMATCH` bila salah), web `/recycle-bin` (`Trash/Index`: filter modul/proyek, kartu kebijakan editable super_admin, daftar item tabel/kartu, dialog pulihkan, dialog purge dengan frasa, pagination muat lebih banyak) + `POST /recycle-bin/{module}/{id}/restore|purge` + `POST /trash/policy` + `DELETE /pages/{page}` + tombol Hapus halaman di PageEditor, nav Recycle Bin, komponen `ConfirmDialog`. Test `governance_recycle_bin` 6 lulus (total 567), migrasi 45 sukses. Belum: item microsite, sweep auto-purge terjadwal, cleanup file/media saat purge.
  - Verifikasi: 6 test `governance_recycle_bin` lulus (total 567), frontend checks lulus, migrasi 45 sukses

- [x] **Slice 32 — Sample Responses Purge (flagged)**: API `GET /api/v1/workspace/sample-responses/stats` (`responses`) + `POST /api/v1/workspace/sample-responses/purge` (`settings`), hanya menghapus submission `is_sample=true` + traffic sample (`source='sample'`/prefix `sample-data-traffic:`), clamp `assets.views >= 0`, audit `sample_responses_purged`, pesan `"{n} sample responses successfully purged"`, idempoten; data nyata/workspace lain aman. Test `sample_responses` 2 lulus (total 569). Belum: UI purge khusus + sample workspace lifecycle penuh (open/return/refresh/delete + read-only middleware + banner).
  - Verifikasi: 2 test `sample_responses` lulus (total 569)

- [x] **Slice 33 — UI Redesign Soft Neumorphism / Clay × Sun Gold & Royal Navy**: rewrite `resources/css/app.css` dengan token resep 6 dimensi (`--bg/--surface/--text/--primary/--accent/--border/--success/--warning/--danger`, dark mode, `--neu-*`, `--r-sm/md/lg`, `--dur/--ease`, `--fs-*` skala 1.2, `--shadow-1/2/3` + raised/recessed), mapping warna lama & ukuran font arbitrary ke token, tabel micro-caps, stepper motion; redesign navigasi menjadi sidebar clay desktop (grup Workspace/Data & Layanan/Administrasi, ikon SVG, aktif Royal Navy + ikon Sun Gold, tile user, tombol Tema Sistem/Terang/Gelap, Keluar) + top bar mobile/drawer aksesibel; update `Button` (`btn-clay*`), `Badge` (`clay-badge*`), `EmptyState`, `ConfirmDialog` (`clay-overlay`/`clay-dialog`), `Login` (panel Royal Navy + aksen gold), `ActivityChart` membaca CSS var, `lib/theme.ts` auto theme; `DESIGN_SYSTEM.md` diperbarui. Verifikasi frontend lulus; uji visual browser lokal light/dark tanpa console error; redesign ini menjadi slice UI final.

- [x] **Slice 34 — UI Redesign Tactile Minimal × Royal Navy & Sun Gold**: mengganti seluruh resep Soft Clay dengan resep 6 dimensi **Tactile Minimal × Soft Rounded (6/8/12/16px) × Royal Navy & Sun Gold × Crisp Smooth × Subtle × Plus Jakarta Sans + Tabular Mono**. `resources/css/app.css` ditulis ulang: token warna light/dark sesuai resep (`--bg/--surface/--surface-2/--text/--text-muted/--primary/--primary-hover/--primary-contrast/--accent/--accent-text/--accent-contrast/--border/--success/--warning/--danger`), `--r-sm/md/lg/xl` via `html[data-style="soft-rounded"]`, `--dur-fast:150ms/--dur:220ms/--dur-slow:320ms/--ease:cubic-bezier(0.16,1,0.3,1)`, `--shadow-1/2/3` token tunggal (tanpa hard-coded box-shadow), skala tipe 1.2 (`--fs-xs`…`--fs-display`), `.font-display` 700 tracking -0.02em line-height 1.2, `.field-label` sentence-case 12.5px weight 500 margin-bottom 6px, `font-mono` + `tabular-nums`; utility/komponen baru `.card-surface`/`.card-interactive`/`.surface-inset` (surface-2), `.btn` + `btn-primary|secondary|ghost|danger|accent` (hover lift + shadow-2, active scale .98, disabled 50%), `.badge*`/`.alert*` tint semantic 10%, `.app-sidebar`/`.nav-item*` (sidebar surface-2, item aktif solid primary + primary-contrast), `.ui-overlay` (backdrop `rgb(15 23 42 / .35)` + blur 8px)/`.ui-dialog` (radius r-xl + shadow-3), `.drawer-panel`, tabel sticky header surface-2 12px 600 muted + hairline + hover row tint + tabular-nums; font Plus Jakarta Sans & JetBrains Mono di-host sendiri di `public/fonts/` + preload; `resources/views/app.html` bootstrap tema inline ber-nonce CSP; `resources/js/lib/theme.ts` memancarkan `nuralink:themechange` + `useThemeRevision()`, `ActivityChart` membaca CSS var saat paint, gridline dashed, label 11px tabular-nums, re-render saat tema berubah; `AuthShell`/`BrandMark` baru, `Login`/`ForgotPassword`/`ResetPassword`/`Error`/`Invitations/Activate` dirapikan (panel brand Login surface-2, accent CTA submit Login, kredensial demo hanya tampil di `import.meta.env.DEV`), `WorkspaceLayout` ditulis ulang, `ConfirmDialog` + modal kustom memakai overlay/dialog baru dengan tombol close, halaman publik `Pages/Public`, `SharedReport/Public`, `Microsites/Public`, `MicrositePublicView` memakai kartu/token yang sama (preset tenant warm/bold tetap sesuai domain spec); compatibility layer memetakan kelas lama (`bg-white`, `border-black/5`, hue semantic, ukuran px, `duration-*`) ke token. CSP produksi (`src/http/middleware/security_headers.rs`) kini hanya mengizinkan font self-hosted (`style-src 'self' 'unsafe-inline'; font-src 'self' data:`) dan `tests/hardening.rs` memverifikasi inline theme script membawa nonce per-request; `DESIGN_SYSTEM.md`, `README.md`, `AGENTS.md` diperbarui. Verifikasi: frontend checks + build lulus, cargo fmt/clippy/test penuh lulus, browser QA lokal light/dark tanpa console error; deploy server 155 + browser QA live dicatat di header checklist ini.

- [x] **Slice 35 — Feature Gate & Permission Consistency**: helper terpusat `workspace_settings::feature_flags` + `require_feature` (default katalog untuk baris `workspace_features` yang belum ada) dipakai lintas service; gate `pages` (manajemen/draft/publish/deactivate/submissions/review + akses publik unlock/submit → `404 PAGE_NOT_FOUND`), `links` (manajemen + redirect/unlock/resolve/QR publik → `404 NOT_FOUND`), `reports` (halaman/export/direct export → `403 FORBIDDEN`), `assets` (library → `403 FORBIDDEN`), `approval` (approve/reject → `403 FORBIDDEN`); microsite publik nonaktif → `404 MICROSITE_NOT_FOUND`; dokumen tetap `FEATURE_DISABLED` dan check-in tetap `CHECKIN_DISABLED`; shared prop Inertia `features` efektif + navigasi menyembunyikan modul nonaktif; mutasi master data mewajibkan `master` + izin aksi (`edit`, `deleteOwn`, `settings`) dan `abilities` diselaraskan; test baru `tests/feature_gates.rs` (5 test) + update test master data/backup; total 577 test / 66 target lulus; deploy + QA browser live dicatat di header.

- [x] **Slice 36 — Master Data Page Links & Archive Usage Guard**: field halaman menerima binding lookup (`master_id`, `master_version`, `key_column`, `lookup_field`, `lookup_column`; alias camelCase; trim + validasi nil/versi <= 0) di `FieldDto` dan `PageField` TS (schemas mempertahankan metadata saat edit/simpan); `GET /api/v1/datasets/page-links` mengembalikan peta aktual dataset → halaman dari draft + snapshot published aktif dengan scoping proyek (admin/super_admin semua, operator lain proyek ditugaskan) dan tetap butuh izin `master` + feature; `DELETE /api/v1/datasets/{id}` mengembalikan `409 DATASET_IN_USE` bila ada halaman `Published` dengan snapshot aktif yang memakai dataset (draft-only/Inactive tidak memblokir); test `tests/master_data_links.rs` 3 test; total **577 test / 66 target**; deploy dicatat di header.

- [x] **Slice 37 — Public Page Master Lookup & Email OTP**: tipe field `lookup` (submit sebagai teks) + validasi publish transaksional untuk semua field ber-`master_id` (dataset aktif satu workspace/proyek, versi pinned > 0 tersedia, `key_column` fallback `lookup_column` cocok dengan versi dan ada di kolom; lock `FOR SHARE`; gagal → `422 VALIDATION_FAILED`); endpoint publik `GET/POST /api/v1/public/pages/{slug}/lookup` (proyeksi hanya `field_values` dependen, tanpa `data`; kunci kosong → zero miss; field invalid → `400 INVALID_FIELD`; dataset/versi/kolom tidak tersedia → `503 LOOKUP_UNAVAILABLE`; rate limit 20/halaman/IP); gerbang sensitif/email mapping → `403 LOOKUP_AUTH_REQUIRED` dengan bypass staf `sensitive` + proyek via bearer; OTP email single-use (`/lookup/otp`, `/lookup/verify`) dengan tabel baru `lookup_email_challenges` (migrasi 108), HMAC-SHA256 APP_KEY ≥ 32 byte, TTL 10 menit, outbox `lookup_otp` 6 digit, respons generik untuk email kosong/tidak valid, verify `FOR UPDATE` (unused, attempts < 5, `now < expires_at`, digest kunci+kode) → `used_at` + cookie grant `HttpOnly; SameSite=Strict; Max-Age=600; Path=/` terikat halaman/versi/field/kunci, gagal → `attempts+1` + `403 INVALID_CODE`, rate limit 10/IP/menit & 5/bound key/10 menit (start) serta 30/IP/menit (verify); UI halaman publik menampilkan **Cek data** + panel OTP dan mengisi field dependen; test `tests/master_data_public_lookup.rs` 5 test; total **582 test / 67 target**; deploy dicatat di header.

- [x] **Slice 38 — Page Builder Lookup Binding & Autofill UI**: props `datasets` (dataset master aktif sesuai akses; kosong tanpa gagal untuk non-master) di `Pages/Index`; `PageFieldCard` menampilkan binding dataset master (filter proyek halaman), versi pinned, kolom kunci, dan pemetaan autofill (field lookup sumber + kolom dataset) dengan peringatan dataset hilang; perubahan tipe membersihkan binding; `pageEditorValuesFromDetail`/`buildDraftPayload` mempertahankan `lookup_field`/`lookup_column` field dependen tanpa `master_id`; validasi client `field-N-binding`; test `tests/pages_web.rs` +1; total **583 test / 67 target**; deploy dicatat di header.

- [x] **Slice 39 — Page Builder Smart Paste Dataset Lookup**: endpoint `POST /pages/lookup-dataset` (session + master + feature, `master_data::create_dataset`, respons `DatasetDto` no-store) + `BuilderLookupTools` di Page Builder (paste CSV/TSV, parser delimiter/quote/BOM, 2–10000 baris, pilih kolom kunci otomatis ID/kode/key lalu kolom pertama, tolak kunci kosong/duplikat, preview 5 baris, simpan dataset lalu generate field `lookup` + field autofill dependen dengan email/phone sensitive, dataset lokal dipertahankan untuk reconnection); test `tests/pages_web.rs` 9 test (+1); total **584 test / 67 target**; deploy dicatat di header.

- [~] **Slice 40 — Tickets Tracking Token & Stage Tags Core**: migrasi 109 (`stage_tags`, `asset_drafts.stage_tags_revision`, `submissions.tracking_hash/tracking_rotated_at/stage_tag_id`); API stage tags CRUD dengan revision lock/konflik/duplikat/warna/limit 64/in_use/permission + feature gate; token tracking deterministik di receipt + hash tersimpan + replay idempoten; `POST /public/pages/{slug}/track` dengan verifikasi penuh, expiry 30 hari, event + proyeksi tahap (done/current/upcoming/stopped) + decision; `POST /track/recover` respons generik 202 (rotasi nyata belum); UI publik `Tracking/Index` di `/track/{slug}[/{token}]` + tautan **Lacak permintaan** di receipt; test `tests/tickets_tracking.rs` 3 test; total **587 test / 68 target**; deploy dicatat di header. Belum: klarifikasi/diskusi/lampiran/rotasi token nyata/UI manajer stage tag.

- [x] **Slice 41 — Request Tracking Recovery Rotation & Email Link**: `POST /track/recover` mencocokkan kontak dengan jawaban email snapshot halaman, rotasi `tracking_rotated_at` + `tracking_hash` + token signature ber-timestamp rotasi, enqueue email `tracking_recovery` berisi tautan `/track/{slug}/{token}` baru dalam transaksi, throttle 5 menit, respons generik 202 untuk kontak tidak cocok/ter-throttle, token lama langsung 404, expiry 30 hari; test `tests/tickets_tracking.rs` diperluas; total **587 test / 68 target**; deploy dicatat di header.

- [x] **Slice 42 — Officer Roster & Round-Robin Assignment Core**: settings halaman `officers`, `assignment_mode` (broadcast/claim/round_robin), `enable_sla_tracking`, `sla_hours` clamp 1..720 default 24, `escalate_to_email`, `escalation_timeout_hours`; validasi email unik/format, `HH:mm`, start≠end, days normalisasi, escalation email; migrasi 110 kolom assigned officer di `submissions` + `assets.officer_sequence`; submit mode `round_robin` memilih officer aktif on-duty (fallback semua aktif, dukung overnight/hari Inggris-Indonesia) dengan sequence atomik dan menyimpan assigned officer ke submission/DTO; TS settings preserve round-trip; test `tests/officer_assignment.rs` 2 test; total **589 test / 69 target**; deploy dicatat di header. Belum: notifikasi broadcast/claim, SLA status/due/escalation, service calendar API, UI panel officer.

- [x] **Slice 43 - SLA Monitor, Escalation Alerts & Service Calendar**: simple SLA monitor (`check_simple_sla`: warning 70%, breached 100%, escalation threshold `escalation_timeout_hours` atau breach, due_at) diekspos di `SubmissionDto` (`sla_status`, `sla_elapsed_minutes`, `sla_remaining_minutes`, `sla_due_at`, `sla_should_escalate`); klaim atomik `sla_escalated_at` + enqueue email `sla_escalation` berisi konteks & tautan tinjauan, dipicu lazy saat list/detail dan command `tickets:sla-alerts` (terjadwal tiap 5 menit, container `scheduler` `schedule:work` di compose), skip submission final/anonymized/sample; API `GET/PUT /api/v1/settings/ticket-sla-calendar` (izin settings, validasi timezone/`HH:mm`/weekdays/holidays, body ≤16384, `400/422 INVALID_CALENDAR`, `503 CALENDAR_UNAVAILABLE`, disabled skip validasi) + `PUT /settings/ticket-sla-calendar` + panel `TicketSlaCalendar` di Settings (toggle, timezone, jam, hari, libur per baris); migrasi 111 kolom `workspaces.ticket_sla_calendar` & `submissions.sla_escalated_at`; badge SLA & petugas di Responses list/detail; test `tests/ticket_sla.rs` 4 test; total **593 test / 70 target**; deploy dicatat di header. Belum: notifikasi broadcast/claim, ticket clock berbasis kalender + pause klarifikasi, UI panel officer lanjutan.

- [x] **Slice 44 - Respondent Clarifications, Public Reply Flow & Stage Tag Manager**: migrasi 112 (`submission_clarifications` token_hash unik, `clarification_files` reply/guidance, `submissions.review_owner_id`); staff list/create clarifikasi (`GET/POST /api/v1/assets/{asset}/submissions/{submission}/clarifications`, web `POST /responses/{asset}/{submission}/clarifications` + file download) dengan izin responses+approve, feature pages+approval, akses proyek, validasi pesan/nama/telepon/TTL 1–7/hari default 168 jam, stage tag opsional, attachment library disalin ke storage klarifikasi, owner review (`start` set owner, `reopen` clear), `REVIEW_NOT_OWNER`/`REVIEW_FINAL`/`REVIEW_CONFLICT`/`REVIEW_NOT_STARTED`/`INVALID_INFORMATION_REQUEST`/`INVALID_REVIEW_CRITERION`, token acak 32 byte + hash SHA-256, `review_stage=waiting_for_sender` + revisi +1, review_state & link `/clarify/{token}`; endpoint publik `GET /api/v1/public/clarifications/{token}`, `POST .../view` (first-read `{new:true}`), `POST .../upload` multipart (≤10 MiB+512 KiB request, deteksi magic JPEG/PNG/WebP/GIF/PDF/text-plain/octet-stream ekstensi, `400 FILE_TOO_LARGE`/`INVALID_FILE`/`422 UNSUPPORTED_MEDIA`/`409 ALREADY_USED`/`410 EXPIRED`), `POST .../reply` (transaksi lock, single-use, validasi file milik klarifikasi/asset/submission, duplikat/foreign `403 FORBIDDEN` rollback, `review_stage=in_review` + revisi +1), `GET .../files/{file_id}` inline nosniff sanitized filename, grace expiry submitted 24 jam, rate limit per IP (60/30/30/15/60 per menit) + `Cache-Control: private, no-store`; halaman publik `/clarify/{token}` (`Clarification/Respondent`); panel **Klarifikasi** di Responses detail + badge `Menunggu jawaban`; **manajer stage tag** `StageTagManager` di editor halaman + route web create/update/delete (optimistic revision, konfirmasi hapus); test `tests/clarifications.rs` 4 test; total **597 test / 71 target**; deploy dicatat di header. Belum: katalog kriteria/evidence review penuh, email undangan klarifikasi otomatis, tracking reply grant/Google subject, pembersihan orphan upload, diskusi/balasan diskusi.

- [x] **Slice 45 - Staff Discussion Thread, Mentions, Unread & WhatsApp Coordination**: migrasi 113 (`submission_discussion_messages` dengan unique `(submission_id, author_user_id, client_action_id)` + index, `submission_discussion_reads` PK `(submission_id, user_id)`); service `discussion` dengan akses feature `pages` + `responses` (officer roster aktif tertaut `user_id` boleh baca/kirim tanpa proyek; pembaca lain wajib proyek + `approve`), thread cursor `timestamp|uuid` + limit clamp 100, `messageTemplates` grup diskusi, `unreadCount`, `capabilities`, `assignedOfficer`; `POST /discussion/actions` validasi body 1..5000 byte & `client_action_id` 1..100 byte, tolak `status` non-kosong `422 VALIDATION_FAILED`, sanitasi mention (dedupe pair, maks 20), idempoten per action id, update `submissions.updated_at` transaksional, notifikasi email mentioned/assigned/roster via outbox `discussion_message` (exclude sender, dedupe, `notify_emails=false` → 0), `ActionResult`; `POST /discussion/read` upsert watermark `GREATEST`; `POST /whatsapp-intent` normalisasi nomor `0`→`62` 9..15 digit, pesan ≤5000 byte, catat pesan sistem `kind=whatsapp_intent` + metadata link `https://wa.me/...`; route web + flash `discussion_whatsapp_link`; props `Responses/Index` `discussion` + `discussion_mentions`; panel `DiscussionPanel` (pesan, template balasan, mention, checkbox email, auto-read, form WhatsApp); test `tests/discussion.rs` 3 test; total **600 test / 72 target**; deploy dicatat di header. Belum: access-list sheet workspace/page/response, link undangan officer eksternal + sesi publik/CSRF, lampiran pesan.

- [x] **Slice 46 - External Officer Discussion Links, Public Session & Landing Page**: migrasi 114 (`submission_discussion_tokens`: token hash unik + `token_enc` terenkripsi, expiry 14 hari, revoked_at, session hash + expiry 12 jam, audit timestamp); service `discussion_links` + route `POST /api/v1/assets/{asset}/submissions/{submission}/discussion/links` (responses+approve+proyek, validasi `page_officer_id` trim nonkosong & roster aktif, reuse grant sehat tanpa rotasi/email, rotasi bila kedaluwarsa/tak terdekripsi, email outbox `purpose=discussion_link` bila email valid, audit); endpoint publik `POST /api/v1/public/discussion-access/exchange|actions|logout` + `GET .../context` dengan cookie `__Host-tautan_discussion` (HTTPS) / `tautan_discussion` (HTTP) HttpOnly SameSite=Lax, CSRF HMAC-SHA256 per sesi via `X-CSRF-Token` (403 `CSRF_ERROR`), rate limit 30/menit per IP, `Cache-Control: private, no-store`, error `LINK_INVALID`/`LINK_EXPIRED`/`FORBIDDEN`; kebijakan linked member vs officer eksternal (redaksi `[REDACTED]` untuk field sensitif/PIN tanpa izin, capabilities snake_case), konteks balasan + 100 pesan terbaru + `next_before`, aksi pesan idempoten `client_action_id`; web route `POST /responses/{asset}/{submission}/discussion/links` + flash `discussion_link`; halaman publik `resources/js/pages/Discussion/Landing.tsx` (exchange token, bersihkan URL via history.replaceState, konteks, template balasan, composer, logout); form **Undang petugas eksternal** di `DiscussionPanel` (tampil bila roster aktif ada); test `tests/discussion_links.rs` 4 test (fixture 001-007, rotasi/expiry boundary, sesi/CSRF/logout/revoke, kebijakan officer tertaut + sensitive, rate limit); total **604 test / 73 target**; deploy dicatat di header. Belum: automatic delivery `IssueResponseDiscussionLinks`, access-list sheet, lampiran pesan.

- [x] **Slice 47 - Ticket SLA Clock: Service Calendar, Clarification Pause & Review Stop**: migrasi 115 (`submission_sla_events` timeline `sla_mode` running/paused/stopped + `sla_until` + index); `services::ticket_sla`: evaluator murni `evaluate_ticket_sla` (target 1..720 jam/null bila di luar atau tanpa created_at; warning 80%/breached 100% whole minutes; kalender layanan `ServiceClock` menghitung irisan interval lokal per hari service/holiday, `due_at` hanya saat running & di bawah budget maju maks 4000 hari lokal, fallback waktu kontinu bila kalender disabled/invalid; replay timeline `[cursor, now]`, abaikan mode kosong/waktu di luar rentang, pause memakai `max(cursor, sla_until)`, resume pause kedaluwarsa, fallback stop pada `updated_at` untuk approval/rejection tanpa event); `record_ticket_sla_state`/`sync_ticket_sla_state` idempoten mencatat event saat transisi review (start/approve/reject/reopen), klarifikasi dibuat/dijawab (pause hanya bila stage tag `pause_sla=true` + klarifikasi pending belum kedaluwarsa sampai expiry terbaru), dan update stage tag; `TicketSlaDto {target_hours, elapsed_minutes, mode, status, due_at?}` diekspos di `SubmissionDto.ticket_sla` (list/detail API) dan `ReviewStateDto.sla`; UI badge **SLA tiket** + baris detail di `ResponseDetail`; test `tests/ticket_clock.rs` 4 test (fixture 005/006 & batas 79/80/100%, kalender closure/holiday + `due_at`, pause/resume/stop/fallback/event invalid, integrasi kalender + klarifikasi pause + reply + approve + event idempotensi + tracking off); total **608 test / 74 target**; deploy dicatat di header. Belum: notifikasi broadcast/claim officer, UI panel officer lanjutan, KPI/reassignment.

- [x] **Slice 48 - Eligible Assignees, Bulk Reassignment, Team Chat Handoff & Broadcast Notifications**: service `officers` + DTO `ReviewAssignee {user_id,name,email,phone,role_label,active_queue,officer_id?,on_duty}`; `GET /api/v1/assets/{asset}/eligible-assignees` & `GET /api/v1/submissions/eligible-assignees?asset_id=` (izin responses+approve, halaman feature `pages` + proyek aktif/akses proyek, kandidat user+membership aktif dengan responses+approve atau super_admin, filter project membership kecuali admin/super_admin, queue aktif non-final, anotasi roster officer cocok via user_id atau email jika officer tanpa user_id + on-duty jadwal WIB termasuk overnight hari mulai, sort queue lalu nama); `POST /api/v1/submissions/reassign` (admin/super_admin + izin, validasi selector/reason<=2000 byte/>200 id/UUID/target aktif+eligible, lock baris ascending `FOR UPDATE`, explicit IDs prioritas atas `from_officer_id`, filter `asset_id`, lewati final/anonymized/asset terhapus, rollback seluruh batch `422 INVALID_DELEGATE` bila proyek arsip atau target tanpa proyek, skip yang sudah ke target, update assigned officer+`assigned_at`+`updated_at`, stage kosong/received -> `in_review`, revision +1, pesan tim `kind=reassignment` default aktif, audit `submission_reassigned`, email ringkasan `purpose=reassignment_summary` maks 10 receipt + overflow hanya bila ada perubahan+notify+target!=aktor, hasil `{reassigned_count,skipped_count,target,stage?,revision?,notifications?}`); notifikasi roster broadcast/claim di `notify_submission_created` (mode broadcast -> aktif on-duty WIB; claim -> on-duty fallback semua aktif; trim lowercase dedupe maks 50) menggantikan recipient workspace bila roster terisi; error baru `INVALID_DELEGATE`/`QUERY_FAILED`/`REASSIGN_FAILED`; test `tests/officer_delegation.rs` 4 test (fixture OFFICER-REASSIGNMENT-001..008, duty overnight, broadcast recipient overnight/dedupe/claim fallback, eligible scope/grants/proyek/queue/on-duty, rollback batch, chat/audit/email ringkasan/self-skip); total **612 test / 75 target**; deploy dicatat di header. Belum: KPI report/dashboard UI, claim self-assign route, propagasi roster saat publish, dedicated timeline table.

- [x] **Slice 49 - Officer KPI Report, Dashboard UI & Status Event Timeline**: migrasi 116 (`submission_events` timeline `status_changed` dengan actor_key/actor_name/old_status/new_status/metadata/index); `review_submission` mencatat event `status_changed` (waktu clock aplikasi) setiap aksi review; service `officers_kpi` + `GET /api/v1/officers/kpi` (query kind, search, only_on_duty/on_duty, active_only/only_active, project_id, asset_id, from, to; wajib izin responses; scope page/workspace dengan validasi halaman/proyek/akses; default from now-90 hari, to unbounded, tanggal UTC inklusif akhir hari; kandidat internal member aktif berizin responses dalam proyek scope + merge roster aktif via user UUID/email/officer ID + alias; `OfficerKPI` lengkap: assigned_pages/ids, total_assigned, active_queue, resolved_count, total_reviews, messages_sent/total_chat_messages, status_breakdown, clarifications_sent/replied, links_issued/opened, median_first_action_minutes, avg_first_response_minutes, avg_resolution_minutes, sla_breached_count/sla_breaches, sla_compliance_rate, active_within_range, last_active_at/last_activity_at, on_duty/duty_schedule; agregasi status event, pesan diskusi, token diskusi (issued/opened), klarifikasi, SLA simple monitor; filter kind/search/on_duty/active; sort on_duty-first lalu total_assigned desc lalu nama; `OfficersKPIReport` totals + overall compliance; helper murni `is_recorded_decision`/`median_and_average`/`sla_compliance_rate`; cache-control private no-store); web `/officers` (`Officers/Index` dashboard dengan filter GET, kartu ringkasan, kartu KPI petugas, form alihkan penugasan massal via `POST /officers/reassign` untuk admin) + nav **Petugas**; test `tests/officers_kpi.rs` 2 test (fixture KPI-003/004/005/006/007, agregasi lengkap + filter + scope + tanggal + akses 401/403, web dashboard/filter); total **614 test / 76 target**; deploy dicatat di header. Belum: event status historis sebelum Slice 49, widget resolution-hours khusus, KPI export/trend.

- [x] **Slice 50 - Self-Claim, Roster Propagation on Publish & Response Claim Action**: `POST /api/v1/assets/{asset}/submissions/{submission}/claim` + web `POST /responses/{asset}/{submission}/claim` (`ClaimResultDto {success, submission_id, assigned_officer_id, assigned_officer_name, assigned_officer_email}`): wajib feature `pages` + izin `responses`, akses proyek ATAU officer aktif roster yang cocok (linked `user_id` atau email saat officer tanpa `user_id`), fallback user UUID/nama/email untuk staf berakses; mengikuti legacy claim write (menimpa kepemilikan tanpa membandingkan owner, `review_revision` dan stage/status tidak diubah, set `assigned_*` + `assigned_at` + `updated_at`, catat event `submission_events` action `claimed` + audit `submission_claimed`); propagasi roster saat publish halaman versi >1: diff key aktif sebelumnya (officer ID + user ID) vs key aktif saat ini, lock submission open non-anonymized (bukan approved/rejected/reviewed) yang ditugaskan ke key terhapus, pilih replacement linked aktif pertama (user+membership aktif, email valid) atau kosongkan assignment termasuk `assigned_at`, pertahankan stage, `review_revision + 1`, event `reassigned` metadata `roster_removed` system, pesan sistem `submission_discussion_messages` (`author_name=Sistem`, mention replacement), audit `submission_reassigned`, dan email ringkasan `reassignment_summary` ke replacement; tombol **Klaim tugas** di header `ResponseDetail` (non-final, `canReview`); test `tests/officer_claim_roster.rs` 2 test (claim API 401/403/400, override owner + revision tetap + event/audit, claim web redirect; propagasi publish replacement + clear, submission final/anonymized/other tidak tersentuh, event/chat/audit/email); total **616 test / 77 target**; deploy dicatat di header. Belum: dedicated timeline table, propagasi lintas halaman, UI panel officer lanjutan.

- [x] **Slice 51 - Governance Snapshots & Workspace Export API**: migrasi 117 (`governance_snapshots`: metadata snapshot + `payload_enc` terenkripsi + index workspace/created_at); service `governance` + 5 endpoint API: `GET /api/v1/governance/snapshots/status` (admin/super_admin; `SnapshotStatus` PostgreSQL 16, `manual_only`, `scheduled_enabled=false`, `schedule_cron="Not configured"`, `next_scheduled_at` epoch, `backup_retention_days=0`, 10 snapshot terbaru metadata saja), `POST /api/v1/governance/snapshots/trigger` (super_admin; body `{kind?}` diabaikan bila invalid; `kind` trim lowercase blank->`manual`, `json` -> JSON selain itu SQL; filename `tautan_snapshot_{prefix8}_{YYYYMMDD_HHMMSS}.json` / `tautan_backup_{prefix8}_{...}.sql`; ekspor 24 tabel workspace via `to_jsonb(t)::text` terurut, batas 50.000 baris / 33.554.432 byte, SHA-256 + ukuran plaintext, payload disegel `laravel::crypt` + metadata disimpan atomik `status=completed`), `GET .../snapshots/{id}/download` (super_admin; UUID invalid `400 INVALID_ID`, non-super `403 SNAPSHOT_UNAVAILABLE`, hilang/workspace lain/corrupt/checksum mismatch `404 SNAPSHOT_UNAVAILABLE`; dekripsi + verifikasi SHA-256 + ukuran; attachment JSON `application/json` / SQL `application/octet-stream`, `private, no-store`, `nosniff`), `GET .../export-sql` (`tautan_pg16_dump_{prefix8}_{time}.sql`, `application/sql`, header `BEGIN; SET LOCAL standard_conforming_strings = on;` + `INSERT ... jsonb_populate_recordset ... ON CONFLICT DO NOTHING` + `COMMIT`) dan `GET .../export-json` (snapshot JSON `{metadata:{schema_version:1,workspace_id,exported_at,scope:"workspace_database_data",excluded},workspace,tables,...alias top-level}` tanpa mencatat history); test `tests/governance_snapshots.rs` 2 test (limit helper fixture 007, status fixture 001, 401/403, trigger SQL manual/JSON case-insensitive/malformed fallback, download checksum + enkripsi at-rest + aturan akses 004/005/006, export langsung tanpa tambah history); total **618 test / 78 target**; deploy dicatat di header. Deviasi: payload memakai `laravel::crypt` (APP_KEY) bukan key AES 32-byte terpisah, daftar 24 tabel disesuaikan skema Nuralink, factory reset & staging import & UI governance belum ada.

## 3. Ceklis per Domain Blueprint

### Phase 0 — Identity, Workspace, People
- [~] `identity-sessions` — login/logout web + sesi database UUID; bootstrap publik belum
- [>] `identity-session-controls` — change password, revoke sessions, forgot/reset password (working tree)
- [~] `workspace-permissions` — permission catalog & policy; beberapa gate fitur/master data belum konsisten
- [x] `workspace-roles` — CRUD role + preset UI
- [x] `workspace-projects` — proyek + arsip
- [x] `workspace-settings` — settings + features + Google OAuth
- [x] `workspace-users` — member management
- [~] `identity-invitations` — alur token selesai, pengiriman email belum
- [x] `identity-google-settings` — normalisasi domain + OAuth client workspace (visitor settings belum)
- [x] `identity-google` — sign-in operator + visitor session Google untuk halaman publik (gate `require_ui_sign_in`, domain halaman/workspace, cookie 12 jam); microsite belum
- [~] `people-members` — daftar/tambah/edit member dasar; profil lengkap belum
- [ ] `people-profile` — profil diri (phone, avatar, preferensi) belum
- [~] `page-catalog` — katalog Links/Pages ada; katalog aset terpadu belum penuh

### Phase 1 — Short Links
- [x] `shortlinks-access`
- [x] `shortlinks-forwarding`
- [~] `shortlinks-traffic` — sinkron di DB, belum antrean async
- [x] `shortlinks-qr`

### Phase 2 — Master Data, Integrasi & File
- [x] `master-data-datasets` — versi + CRUD; `DATASET_IN_USE` + `page-links` selesai (Slice 36)
- [x] `master-data-usage-links` — field binding lookup (`master_id`/`master_version`/`key_*`/`lookup_*`), `GET /datasets/page-links` aktual dengan scoping proyek, arsip tertahan `409 DATASET_IN_USE` untuk halaman Published aktif (Slice 36)
- [~] `master-data-import` — preview + parsing; kelanjutan parity penuh belum
- [~] `master-data-editing`
- [~] `master-data-options` — option list + publikasi
- [x] `master-data-lookups` — lookup operator + binding metadata field + page-links/arsip guard + lookup publik + OTP email single-use/grant cookie + validasi publish + UI lookup halaman publik + binding/autofill UI editor + smart-paste dataset lookup selesai (Slice 36–39)
- [ ] `integration-sheets`
- [~] `file-uploads` — upload raw binary lokal; multipart/scan belum
- [~] `file-library` — library lokal CRUD; share/publik/usage/AV/kuota belum
- [ ] `file-usage`
- [ ] `file-shares`

### Phase 3 — Pages Builder & Instalasi Suite
- [~] `page-fields-templates` — 15 field type; conditional/branching & template penuh belum
- [~] `page-working-copies` — draft/revisi/publish; working copies lanjutan belum
- [ ] `page-template-kits`
- [ ] `page-html-sandbox`
- [ ] `page-readiness`
- [~] `page-access` — password publik + unlock + Google visitor session (halaman); OTP/Turnstile belum
- [~] `page-publication` — publish/deactivate + jadwal; parity penuh belum
- [ ] `operations-suite-install`

### Phase 4 — Microsites (belum ada)
- [ ] `microsite-layouts`
- [ ] `microsite-layout-gallery`
- [ ] `microsite-layout-presentation`
- [ ] `microsite-design-patterns`
- [ ] `microsite-design`
- [ ] `microsite-blocks`
- [ ] `microsite-block-maps`
- [ ] `microsite-block-order`
- [ ] `microsite-media`
- [ ] `microsite-profile`
- [ ] `microsite-publication`

### Phase 5 — Submissions, Check-in, Demo, Tiket & Officer
- [~] `submission-fields-and-drafts`
- [~] `submission-intake` — submit publik, idempotensi, unique key, rate limit; OTP/Turnstile belum
- [ ] `submission-attachments`
- [ ] `submission-attachment-storage`
- [~] `submission-review` — start/approve/reject/reopen; notes/timeline/signature belum
- [~] `submission-workflow`
- [ ] `submission-signed-actions`
- [x] `checkin-and-receipts` — receipt/ticket publik, check-in operator PIN + rate limit + approval policy, revoke tiket, UI check-in + verifikasi publik (tanpa timeline khusus/scanner kamera)
- [ ] `demo-mode`
- [~] `tickets-tracking` - token tracking publik (receipt + hash + replay), endpoint track/recover dengan rotasi token + email tautan baru, proyeksi stage tags, CRUD API stage tags, halaman `/track/{slug}[/{token}]`, UI manajer stage tag di editor halaman selesai (Slice 40-41, 44); belum: diskusi, lampiran pesan, panel officer/assignment
- [~] `tickets-clarification` - staff list/create klarifikasi, validasi payload & revisi/owner, token hash, expiry 7 hari default, lampiran panduan, review_state & link `/clarify/{token}`, riwayat + panel UI selesai (Slice 44); belum: katalog kriteria/evidence penuh, notifikasi email responden otomatis, `LINK_UNAVAILABLE` hanya diuji lewat helper
- [~] `tickets-clarification-replies` - endpoint publik detail/view/upload/reply/file, first-read badge, upload multipart 10 MiB dengan deteksi MIME, balasan single-use transaksional + rollback file duplikat/foreign, grace 24 jam, rate limit per IP, halaman responden `/clarify/{token}` selesai (Slice 44); belum: tracking reply grant/Google subject binding, lampiran panduan dari modul submission-attachments
- [~] `tickets-discussion` - thread staf per submission, template diskusi, mention + sanitasi/dedupe, unread watermark, notifikasi email via outbox, idempotensi `client_action_id`, WhatsApp intent + link wa.me, route web + panel `DiscussionPanel` selesai (Slice 45); belum: access-list sheet, automatic delivery link undangan, lampiran pesan; link undangan officer eksternal + sesi publik/CSRF + landing page selesai (Slice 46)
- [ ] `tickets-discussion-access`
- [~] `tickets-discussion-links` - issue/reuse/rotasi grant, email tautan, exchange sesi cookie + CSRF, konteks publik + redaksi, aksi pesan idempoten, logout/expiry/revoke, landing page `/discussion-access[/{token}]`, form undangan di panel diskusi selesai (Slice 46); belum: automatic delivery `IssueResponseDiscussionLinks`, access-list sheet
- [~] `officer-assignment-sla` - roster officer + validasi jadwal + round-robin assignment atomik + simple SLA monitor (warning 70%/breached 100%/due date) + escalation email dedupe + command terjadwal `tickets:sla-alerts` + API/UI kalender layanan SLA selesai (Slice 42-43); ticket clock berbasis kalender layanan + pause klarifikasi + stop review selesai (Slice 47); notifikasi broadcast/claim pool on-duty selesai (Slice 48); klaim mandiri (claim route + tombol UI) selesai (Slice 50); belum: UI panel officer lanjutan
- [~] `officer-kpi` - KPI report API + dashboard `/officers` + event status_changed selesai (Slice 49); belum: event historis sebelum Slice 49, widget resolution-hours khusus, KPI export/trend
- [~] `officer-reassignment` - eligible assignees (page/workspace), bulk reassign transaksional + rollback proyek, team chat handoff, audit + email ringkasan, broadcast/claim notification roster selesai (Slice 48); claim self-assign + propagasi roster saat publish + tombol klaim UI selesai (Slice 50); belum: dedicated timeline table

### Phase 7 — Responses & Reports
- [~] `response-details` — daftar/detail submission + modal
- [~] `response-privacy` — redaksi sensitive/PIN/unique key/IP; anonymize/sample belum
- [~] `response-filters`
- [x] `response-insights` — overview workspace (total/pending/halaman/time series respons+klik, filter proyek/periode/timezone, UI `/analytics`, API parity)
- [~] `response-query` — belum ada query engine generik/versi lanjutan
- [ ] `response-dashboards`
- [ ] `response-comparison`
- [~] `reports-exports` — CSV/XLSX/PDF sinkron + direct export; async belum
- [x] `reports-export-formats` — CSV/XLSX/PDF/ZIP + ekspor laporan bersama; lampiran file submission dalam ZIP belum
- [ ] `reports-export-lifecycle`
- [ ] `reports-composition`
- [x] `reports-sharing` — shared report publik (meta/data/unlock/export), password/identity/grant, staff grant create/revoke, UI editor + portal `/shared-report/{slug}` (belum UI grant staff/daftar grant)

### Phase 8 — Documents & HR Service
- [~] `document-settings`
- [~] `document-templates`
- [~] `document-variables`
- [~] `document-issuance` — print + DOCX minimal; PDF server/public supporting belum
- [~] `document-printing`
- [~] `document-rendering` — DOCX tanpa gambar/footer/letterhead
- [ ] `hr-service-catalog`
- [ ] `hr-service-install`

### Phase 9 — Notifications, Operations & Governance
- [~] `notification-templates` — simpan/validasi/render + UI; template `officer_notification`/`respondent_receipt` dipakai email otomatis; belum semua grup terkirim/audit
- [x] `notification-channels` — email outbox + Telegram/WhatsApp terenkripsi + safe HTTP client + alert submission
- [x] `notification-queues` — `email_outbox` + `SendOutboxEmailJob`/`SendChannelAlertJob` via framework queue worker, status, test email
- [~] `notification-recipients` — penerima officer (CSV/fallback admin) & responden (jawaban email) + review decision; klarifikasi/diskusi/WhatsApp template belum
- [~] `operations-audit` — audit workspace ada; job center & sampel operasional belum
- [x] `operations-health-maintenance` — `/livez`, `/readyz`, `/healthz`, `/metrics`, system health, maintenance mode workspace/server
- [x] `operations-job-center` — list/detail/aksi cancel-retry export & email job, cursor, filter, optimistic lock, rate limit, UI `/operations` (tanpa suite/email-test khusus/polling) + test `job_center` 8
- [~] `operations-samples` — API stats & purge respons sample ter-flag (`is_sample=true`) + pembersihan traffic sample selesai; sample workspace terpisah (open/return/refresh/delete, read-only middleware, banner) belum
- [ ] `operations-suite-install`
- [ ] `governance-lifecycle`
- [~] `governance-recycle-bin` — trash/recycle bin aset+dataset, soft delete, restore/purge, policy retensi, UI `/recycle-bin`; item microsite, sweep auto-purge & cleanup media belum
- [~] `governance-snapshots` - status, trigger snapshot SQL/JSON terenkripsi, download terverifikasi SHA-256, export SQL/JSON langsung, batas baris/byte selesai (Slice 51); belum: UI governance, generator/key AES 32-byte terpisah, retensi/penjadwalan snapshot

### Phase 10 — Backup & Restore
- [ ] `backup-restore` (aplikatif; baru panduan manual `pg_dump`/restore di `DEPLOYMENT.md`)
- [ ] `backup-transfer`
- [ ] `backup-restore-providers`
- [ ] `backup-restore-audit`
- [ ] `backup-artifact-integrity`

---

## 4. Deviasi Parity pada Fitur yang Sudah Ada

- [~] Validasi API memakai `422 VALIDATION_ERROR` / `422 VALIDATION_FAILED` (konvensi Laravel Rust); body JSON malformed pada route yang memakai extractor `Request` ditangani framework (`400 {"message": ...}` tanpa `code`).
- [x] Feature gate & permission consistency (Slice 35): gate terpusat `workspace_settings::require_feature` untuk pages/links/reports/assets/approval + shared prop `features` + nav tersembunyi; mutasi master data mewajibkan `master` + izin aksi; test `tests/feature_gates.rs` (5 test) + test master data disesuaikan.
- [~] Invitations: token mentah dikembalikan sekali di respons (belum kirim email); accept tidak auto-login; proyek archived masih diizinkan.
- [~] Message templates: validasi panjang frontend memakai code point, backend byte; template email otomatis submission/review sudah terkirim, tetapi pengiriman per grup WhatsApp/Telegram/klarifikasi belum ada.
- [~] Master data: `page-links`, `DATASET_IN_USE`, lookup publik + OTP email + validasi publish + binding/autofill UI editor + smart-paste dataset lookup sudah ada (Slice 36–39); tersisa `MEMBER_PROFILE_OPTION_LIST_IN_USE`, sinkronisasi Sheets, dan urutan option list `lower(name)` lalu `id`.
- [~] Pages/Submissions: PIN di-hash SHA-256 deterministik (bukan salted); unlock stateless lewat body `unlock_token`; `tracking_token` belum ada; check-in PIN ter-hash dengan expiry RFC3339, timeline check-in memakai audit best-effort.
- [~] Reports/Exports: export async via `ProcessExportJob` + ZIP nyata (manifest/CSV/JSON/README, tanpa lampiran file), belum ada lease/recovery/cleanup artefak; kolom officer/SLA kosong; feature gate `reports` belum konsisten.
- [~] Document Studio/DOCX: blok gambar/signature menjadi placeholder teks; preview DOCX tanpa evaluasi kondisi; `allow_docx_preview_when_disabled` mengizinkan preview saat Word mati.
- [~] Audit Trail: hook best-effort di luar transaksi utama; belum ada retensi/cleanup; CSV di-export di client.
- [~] API Tokens: tanpa scope per token; `last_used_at` best-effort; tanpa rate limit per token.
- [~] File Library: upload raw binary + `?name=` (bukan multipart); file dihapus best-effort saat soft delete; `project_id` sentinel nol.
- [~] Google Sign-In: hanya anggota workspace aktif yang sudah ada; tidak auto-create/link; `configured == enabled`; allowed domain default `ui.ac.id`; visitor session Google untuk halaman publik sudah ada (gate `require_ui_sign_in`, cookie 12 jam), microsite belum.
- [~] CORS `/api/*` default mengizinkan semua origin; produksi wajib set `CORS_ALLOWED_ORIGINS`.
- [~] Framework `laravel-rust` tidak membundel transport SMTP; pengiriman email memakai `MAIL_MAILER=log` atau `resend` + `RESEND_API_KEY` (worker queue diperlukan).
- [~] `SESSION_ENCRYPT=false` default di contoh env produksi; pertimbangkan `true`.

---

## 5. Checklist Kesiapan Produksi

### Sudah
- [x] `cargo test` 450 lulus (0 failed) di commit terverifikasi
- [x] `cargo clippy --all-targets -- -D warnings` bersih
- [x] `cargo fmt --check` bersih
- [x] `npm run types:check`, `npm run check`, `npm run build` bersih
- [x] CI self-hosted 4 runner hijau (run `49962370169` untuk `aa06bc0`; cache Cargo per-runner mencegah binary test membawa path workspace runner lain)
- [x] `migrate:fresh --seed` 36 migrasi sukses
- [x] Live smoke lokal: version, login database session, cookie project, library upload/download/delete, guest redirect, sample data generate/delete/regenerate + halaman Settings/Data Sample
- [x] Deploy baru di server `152.118.116.155`: image dibangun ulang, migrasi 098, app healthy, worker queue jalan, `/up`/`/login`/`/api/v1/version` OK, Sample Data (19 item, 60 submission) sudah di-generate untuk testing
- [x] Backup database server 155 sebelum deploy: `/home/feb/nurali-backups/nurali-pre-deploy-20261217-091948.sql.gz` dan `...-094439.sql.gz`
- [x] Docker production image multi-stage, non-root, healthcheck, volume uploads, security options
- [x] Compose mewajibkan `POSTGRES_PASSWORD`, bind app ke `127.0.0.1:8000`, service `worker` queue (healthcheck HTTP dinonaktifkan)
- [x] Hardening keamanan audit utama (eskalasi password, error leak, redaksi, permission gate, trusted proxy, rate limit, CSP/HSTS, atomic concurrency)
- [x] Dokumentasi `README.md`, `DEPLOYMENT.md`, `AGENTS.md`, `DESIGN_SYSTEM.md`, `.env.production.example`

### Belum / Perlu Diselesaikan Sebelum Go-Live Penuh
- [x] Commit/merge ke `main` (`41672c7`, `98c71d0`, `aa06bc0`), push, verifikasi CI 4 runner hijau
- [x] Deploy versi baru ke server `152.118.116.155` (`/home/feb/nurali`: fetch/reset `main`, `docker compose --env-file .env.production up -d --build`)
- [x] Hostname langsung ke server 155 untuk testing: `nurali.152.118.116.155.nip.io` (NPM proxy host 10, `TRUSTED_HOSTS` didukung via env; commit `ca71175`) — `/login`, `/forgot-password`, `/api/v1/version`, halaman publik sample, login + `/projects` + `/settings/sample-data` semuanya 200.
- [ ] Catatan domain lama `nurali.152.118.148.150.nip.io` via jalur eksternal 148.150: UI `/login` & `/up` menyajikan app baru, tetapi `/api/*` masih dijawab gateway legacy (`API endpoint not found` / `PAGE_NOT_FOUND`, header `Server: nginx`) — gunakan hostname 116.155 di atas atau perbaiki routing `/api/` di gateway depan 148.150 (di luar server 116.155).
- [ ] Konfigurasi produksi final: `APP_KEY`, `POSTGRES_PASSWORD`, `APP_URL`, `CORS_ALLOWED_ORIGINS`, `TRUSTED_PROXIES`, `MAIL_MAILER=resend` + `RESEND_API_KEY`, Google OAuth (jika dipakai)
- [ ] Uji kirim email nyata (reset password/undangan) melalui provider email + worker (server 155 saat ini `MAIL_MAILER=log`)
- [x] Backup & restore workspace aplikatif (export/import JSON transaksi aman, tab Settings Backup) + backup `pg_dump` sebelum deploy
- [x] Monitoring/observability dasar produksi: `/livez`, `/readyz`, `/healthz`, `/api/v1/health`, `/metrics` (token), system health, maintenance mode workspace/server
- [x] Antrean & worker untuk export/notifikasi (framework queue `SendOutboxEmailJob`, `ProcessExportJob`, `SendChannelAlertJob` + service worker `queue:work`)
- [ ] Tutup deviasi parity prioritas (fitur gate, permission master data, ZIP export, dsb.)
- [ ] Audit keamanan & QA final menyeluruh setelah semua modul inti selesai
- [ ] Uji beban/performa dasar dan uji browser end-to-end

---

## 6. Urutan Pekerjaan Berikutnya yang Disarankan

1. **Selesaikan Identity Session Controls** — jalankan full test/clippy/fmt, gabungkan dengan perubahan worker/docs, commit, push, verifikasi CI 4 runner, live smoke forgot/change password.
2. **Notifications** — outbox `email_queue` + worker + SMTP/Resend + Template integration + Settings Email/test email + hook submission/review.
3. **Operations Health & Maintenance** — `/livez`, `/readyz`, `/healthz`, `/metrics`, maintenance mode, job center, health snapshot.
4. **Microsites** — layout/design/blocks/media/profile/publication (modul terbesar yang belum ada).
5. **Backup & Restore aplikatif** — export/import workspace/server terenkripsi + audit restore.
6. **Tutup deviasi parity** pada modul yang sudah ada: export ZIP/lampiran, feature gate, permission master data, PDF/DOCX media, public supporting DOCX, response dashboards/sharing.
7. **Final QA & go-live** — E2E browser, uji email nyata, uji restore, review keamanan akhir, rebuild image produksi.

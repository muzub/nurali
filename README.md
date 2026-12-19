# Nuralink

Nuralink adalah platform workspace untuk mengelola layanan digital institusi: proyek, formulir (pages), microsite, tautan pendek, pustaka berkas, data referensi, pengajuan, tiket layanan, laporan, dan dokumen. Aplikasi dibangun **Web-First, Mobile-Ready**: seluruh logika bisnis hidup di service layer Rust yang transport-agnostic, sehingga handler Inertia web dan endpoint JSON `/api/v1` untuk Android/iOS memanggil service dan DTO yang sama.

Implementasi berada di repo ini (folder `nurali`), yang sebelumnya hanya berisi spesifikasi (`BLUEPRINT.md`, `DATA_MODEL.md`, `SYSTEM_CONTRACT.md`, `UI_SPEC.md`, `domains/`, `fixtures/`). Basis kode memakai official Laravel for Rust application skeleton dari `github.com/laravel/rust` dengan crate `laravel-rust 0.4.0`.

## Stack Terdeteksi

| Lapisan | Versi / Konvensi |
| --- | --- |
| Backend | `laravel-rust 0.4.0` (Axum/Tokio, edition 2024, MSRV 1.99), Rust toolchain 1.100.1 |
| Database | PostgreSQL 16 (`database-postgres`, SQLx) |
| Frontend | Inertia v3 (`@inertiajs/react`), React 19, TypeScript 5.9, Tailwind CSS v4, Vite Plus |
| Auth web | Session guard Laravel Rust dengan `UserProvider` kustom (`NuralinkUsers` → `Principal`) |
| Auth API | Stateless bearer token (`RequestGuard` `ApiTokens`, SHA-256 hash di tabel `api_tokens`) |
| Testing | `#[laravel::test]`, HTTP feature tests, `refresh_database()` dengan PostgreSQL |

## Struktur Folder

```text
nurali/
├─ src/
│  ├─ auth/                  # AuthUser netral + policy izin/scope proyek
│  │  ├─ mod.rs              # AuthUser, has_permission, can_access_project
│  │  ├─ permissions.rs      # katalog 14 izin + kanonikalisasi case-insensitive
│  │  ├─ principal.rs        # Principal (Authenticatable) → AuthUser
│  │  ├─ provider.rs         # NuralinkUsers (UserProvider: users+memberships+roles+projects)
│  │  └─ api_tokens.rs       # ApiTokens (RequestGuard bearer token untuk /api/v1)
│  ├─ dto/                   # Kontrak request/response eksplisit (serde)
│  │  ├─ auth.rs             # AuthUserDto (termasuk permissions)
│  │  ├─ projects.rs         # ProjectDto, ProjectListDto, input/request/query structs
│  │  ├─ roles.rs            # RoleDto, PermissionDto, RoleListDto, request role
│  │  ├─ workspace_users.rs  # WorkspaceUserDto, request/input user workspace
│  │  ├─ workspace_settings.rs # WorkspaceSettingsDto, FeatureDto, request settings/feature
│  │  ├─ shortlinks.rs       # AssetDto, LinkSettingsDto, PublicLinkDto, analytics DTOs
│  │  ├─ master_data.rs      # DatasetDto/Version, ImportPreview, OptionList, LookupResult
│  │  ├─ pages.rs            # FieldDto/Settings, PageDraft/Detail, Submission, Receipt, Review
│  │  ├─ reports.rs          # ExportJobDto/Request, ReportAbilities, ReportDownloadDto
│  │  ├─ message_templates.rs # TemplateDto/Group, MessageTemplatesDocument, Save request
│  │  ├─ invitations.rs      # InvitationDto, Create/Resend response, PublicInvitation, Accept
│  │  ├─ documents.rs        # DocumentSettingsDto, DocumentTemplateDto, blocks/conditions, requests
│  │  ├─ document_issuance.rs # SubmissionDocumentsView, IssuedDocument, IssueRequest/Response
│  │  ├─ audit.rs            # AuditEventDto, AuditListDto (events + audit alias), AuditQuery
│  │  └─ api_tokens.rs       # ApiTokenDto/List, CreateApiToken request/response (raw sekali)
│  ├─ services/              # Business logic transport-agnostic
│  │  ├─ projects.rs         # list/get/create/update/set_archived/abilities
│  │  ├─ roles.rs            # list/create/update/delete role + aturan eskalasi
│  │  ├─ workspace_users.rs  # list/create/update/set_password + can_assign_role + proteksi super admin
│  │  ├─ workspace_settings.rs # get/update settings + katalog & toggle fitur
│  │  ├─ shortlinks.rs       # asset/draft/publish/deactivate, resolve/follow, UTM, helper murni
│  │  ├─ qr.rs               # generator QR SVG/PNG + normalisasi warna/URL publik
│  │  ├─ traffic.rs          # parsing UA/referrer, hash IP, pencatatan event
│  │  ├─ master_data.rs      # dataset berversi, option list + publikasi, lookup, abilities
│  │  ├─ master_data/        # parser delimited + validasi dataset (helper publik)
│  │  ├─ pages.rs            # form builder, publikasi halaman, unlock/submit publik, review submission
│  │  ├─ reports.rs          # export jobs (CSV/XLSX/PDF/ZIP), snapshot field, direct submissions export, download
│  │  ├─ message_templates.rs # katalog grup, template bawaan, validasi, render single-pass/HTML/Telegram, load/save revision
│  │  ├─ invitations.rs      # undangan staf (list/create/resend/revoke), token hash, aktivasi publik (accept)
│  │  ├─ documents.rs        # settings dokumen, template CRUD, validasi blok/kondisi, rekomendasi, number pattern
│  │  ├─ document_docx.rs    # helper DOCX: mm_to_twips, placeholder, sanitasi XML, render DOCX (ZIP STORE + CRC32)
│  │  ├─ document_issuance.rs # view dokumen submission, preview/issue print/docx, replay issue_key, riwayat issued_documents
│  │  ├─ audit.rs            # redaksi metadata sensitif, rekam event, daftar event workspace (paging/isolasi)
│  │  ├─ api_tokens.rs       # generate/hash token nrl_, list/create/revoke token workspace + audit hook
│  │  └─ library.rs          # upload/download/list/delete file lokal uploads/library (allowlist MIME, max 10 MiB)
│  ├─ support/               # AppError + render error JSON/validasi
│  ├─ models/                # Model ORM + factory (User, Project)
│  ├─ http/handlers/         # Thin handlers
│  │  ├─ auth.rs             # login (rate-limited 5/menit per email+IP)/logout (Inertia)
│  │  ├─ projects.rs         # index/store/update (Inertia)
│  │  ├─ project_archives.rs # archive/restore (Inertia)
│  │  ├─ roles.rs            # index/store/update/destroy role (Inertia)
│  │  ├─ people_users.rs     # index/store/update user workspace (Inertia)
│  │  ├─ settings.rs         # index/tab/update settings + update feature + message templates (Inertia)
│  │  ├─ links.rs            # katalog/editor Short Links + QR (Inertia)
│  │  ├─ master_data.rs      # halaman Master Data + mutasi dataset/option list (Inertia)
│  │  ├─ pages.rs            # halaman Pages: katalog, form builder, publish/deactivate
│  │  ├─ responses.rs        # halaman Responses: daftar submission + aksi review
│  │  ├─ public_pages.rs     # render Inertia /p/{slug}
│  │  ├─ reports.rs          # halaman Reports + buat export + download (Inertia/session)
│  │  ├─ invitations.rs      # halaman People/Invitations + aktivasi publik /activate/{token}
│  │  ├─ documents.rs        # halaman /documents (studio template) + tab Settings documents
│  │  ├─ document_issuance.rs # JSON sesi GET/POST /responses/{asset}/{submission}/documents
│  │  ├─ library.rs          # halaman /library + upload/download/delete file sesi
│  │  ├─ redirect_links.rs   # /s/{slug} & /r/{slug} native redirect + interstitial
│  │  └─ api/                # handler JSON /api/v1 (projects, ..., invitations, documents, document_issuance, audit, api_tokens, library)
│  ├─ http/middleware/       # HandleInertiaRequests, security headers (Referrer/Permissions/XCTO/XFO)
│  ├─ http/middleware/       # HandleInertiaRequests (shared props)
│  ├─ routes/                # web.rs, api.rs (prefix /api/v1), channels.rs
│  ├─ app.rs                 # registrasi auth, routing, middleware, error renderer
│  └─ testing.rs
├─ database/
│  ├─ migrations/            # users, workspaces, roles, memberships, projects, api_tokens, ...
│  └─ seeders/mod.rs         # role bawaan + workspace demo + token demo
├─ resources/js/
│  ├─ types/                 # mirror DTO Rust (project, auth, role, workspaceUser, settings, shortlink, masterData, pages, reports, messageTemplates, invitations, documents, documentIssuance, audit, apiTokens, library)
│  ├─ schemas/               # validasi form (project, role, workspaceUser, settings, shortlink, masterData, pages, publicPage, responses, invitations)
│  ├─ lib/                   # helper murni (format, access, masterCsv, optionCatalog, reportExport, messageTemplates, documents, documentIssuance, documentPrint, audit, rolePresets)
│  ├─ components/ui/         # komponen murni (Button, Field, Badge, EmptyState)
│  ├─ components/projects/   # ProjectCard, ProjectForm
│  ├─ components/people/     # RoleCard, RoleForm, UserCard, UserForm
│  ├─ components/links/      # katalog, create form, editor, distribusi/QR, badge, copy
│  ├─ components/master/     # katalog dataset, editor tabel, impor CSV, option list + publikasi
│  ├─ components/pages/      # katalog page, form builder field, panel settings, field form publik
│  ├─ components/responses/  # daftar submission, badge status/stage, detail jawaban + aksi review
│  ├─ components/reports/    # form buat export, daftar job export, badge, catatan akses
│  ├─ components/settings/   # editor message templates, panel document settings, audit log panel, API tokens panel
│  ├─ components/invitations/ # form undangan, kartu undangan, kartu tautan terbaru
│  ├─ components/documents/  # katalog template, editor template/block/letterhead/condition, modal issue + paper preview
│  ├─ components/library/    # upload panel (dropzone/progres), kartu aset, helper tipe/error file
│  ├─ layouts/               # WorkspaceLayout (navigasi Projects/Pages/Documents/Library/Links/Master Data/Responses/Reports/Users/Invitations/Roles/Settings)
│  └─ pages/                 # Projects/Index, Pages/Index, Pages/Public, Documents/Index, Library/Index, Links/Index, MasterData/Index, Responses/Index, Reports/Index, People/Users, People/Invitations, Invitations/Activate, People/Roles, Settings/Index, Auth/Login, Error
├─ database/migrations/ + seeders/
├─ ci/runner/                # self-hosted GitHub Actions runner (Dockerfile, compose.yaml, entrypoint)
├─ tests/                    # feature test: auth, projects, roles, workspace_users, workspace_settings, hardening
├─ Dockerfile, docker-compose.yml, DEPLOYMENT.md, .env.production.example  # artefak deploy produksi
├─ BLUEPRINT.md, DATA_MODEL.md, SYSTEM_CONTRACT.md, UI_SPEC.md, domains/, fixtures/  # spesifikasi
└─ AGENTS.md, .agents/skills/  # konvensi + skill Laravel Rust
```

## Vertical Slice Referensi: Projects

Modul pertama adalah **Projects** (domain `workspace-projects`) karena menjadi fondasi tenant/workspace sebelum modul lain.

- **Skema**: `users`, `password_credentials`, `workspaces`, `roles`, `role_permissions`, `memberships`, `projects`, `project_memberships`, `api_tokens`.
- **Aturan yang diterapkan**:
  - `create` butuh izin `create`; nama di-trim, nama kosong ditolak (`project name is required`), warna default `#10b981`, pembuat otomatis menjadi anggota proyek (`project_memberships`), dalam satu transaksi.
  - `update` dan arsip butuh izin `settings`; pengguna non-admin hanya boleh mengubah proyek yang ditugaskan (`ErrProjectAccess` → `403 FORBIDDEN`); proyek workspace lain → `404 PROJECT_NOT_FOUND`.
  - Daftar proyek selalu workspace-scoped; `include_archived` default `true`; `include_archived=false` menyembunyikan arsip; `admin`/`super_admin` melihat semua proyek workspace, peran lain hanya proyek yang ditugaskan.
  - Perbandingan izin case-insensitive; `super_admin` selalu diizinkan.
- **Web (Inertia)**: `GET /projects`, `POST /projects`, `PUT /projects/{project}`, `POST|DELETE /projects/{project}/archive`, `GET|POST /login`, `POST /logout`.
- **API (stateless, Bearer token)**: `GET/POST /api/v1/projects`, `GET/PUT /api/v1/projects/{project}`, `POST/DELETE /api/v1/projects/{project}/archive`.
- Error API mengikuti bentuk standar `{ code, message, request_id, field_errors? }`; autentikasi gagal → `401 { code: "UNAUTHORIZED", ... }`; ID tidak valid → `400 INVALID_ID`.

## Vertical Slice 2: Workspace Administration (Roles & Users)

Modul **People** melengkapi fondasi Phase 0: pengelolaan peran dan anggota workspace, dengan UI di `/people/users` dan `/people/roles`.

- **Roles**
  - Web: `GET|POST /people/roles`, `PUT|DELETE /people/roles/{role}`. API: `GET|POST /api/v1/workspace/roles`, `PUT|DELETE /api/v1/workspace/roles/{role}`.
  - Semua operasi butuh izin `users` (super_admin selalu boleh).
  - Daftar = 5 role bawaan (urut `super_admin`, `admin`, `content_editor`, `data_analyst`, `field_staff`) + role kustom workspace; disertai `permission_catalog` 14 izin.
  - ID role kustom: lowercase slug 1–64 (`[a-z0-9][a-z0-9_-]{0,63}`), unik global. Izin di-kanonikalisasi case-insensitive dan di-dedupe; izin tak dikenal ditolak.
  - Hanya `super_admin` yang boleh memberi izin `features`; aktor non-super_admin juga tidak boleh memberi izin yang tidak dimilikinya.
  - Role bawaan tidak bisa diubah/dihapus; role default workspace (`workspaces.default_role_id`) dan role yang masih dipakai anggota tidak bisa dihapus.
- **Workspace Users**
  - Web: `GET|POST /people/users`, `PATCH /people/users/{user}`. API: `GET|POST /api/v1/workspace/users`, `PATCH /api/v1/workspace/users/{user}`, `POST /api/v1/workspace/users/{user}/password`.
  - Semua operasi butuh izin `users`. Daftar hanya anggota workspace aktif/nonaktif milik aktor, lengkap dengan `role_name` dan `project_ids`.
  - Pembuatan user: email dinormalisasi lowercase + unik case-insensitive, nama di-trim, warna default `#10b981`, password opsional (8–72 byte; tanpa password akun belum bisa login sampai password diatur), penugasan proyek harus milik workspace, dan aturan `can_assign_role`: hanya `super_admin` boleh memberi `super_admin`; hanya `super_admin`/`admin` boleh memberi `admin`; aktor lain hanya boleh memberi role yang seluruh izinnya dimilikinya.
  - Update PATCH mendukung `name`, `phone`, `color`, `role_id`, `is_active`, `project_ids` (replace), dan `password` opsional. Target ber-role `super_admin` hanya bisa diubah `super_admin`; target `admin` hanya oleh `super_admin`/`admin`.
  - Proteksi super admin terakhir: menurunkan role atau menonaktifkan super_admin aktif terakhir ditolak (`at least one super admin must remain`).
- **Frontend**: navigasi header menampilkan Projects, Users, Roles (menu People hanya untuk pemilik izin `users`), halaman People/Users dengan form tambah + edit inline, halaman People/Roles dengan daftar role bawaan/kustom + editor permission checklist.

## Vertical Slice 3: Workspace Settings & Features

- **Settings**: web `GET /settings`, `GET /settings/{tab}` (`general` | `features`), `PATCH /settings`; API `GET/PATCH /api/v1/workspace/settings`.
  - `GET` boleh untuk izin `settings` atau `users`; `PATCH` butuh `settings` (super_admin selalu boleh).
  - Field: `name` (trim, wajib, ≤255), `timezone` (IANA valid via `TimeZone::get`, mis. `Asia/Jakarta`, `Asia/Makassar`, `UTC`), `default_role_id` (role builtin/custom workspace). Perubahan atomik dan mengembalikan DTO terbaru.
  - Integrasi Google (`google_oauth_client_id`, `google_oauth_redirect_uri`, `google_auth_allowed_domain`, `google_oauth_client_secret_set`) hanya-baca; secret mentah tidak pernah diekspos.
- **Features**: API `GET /api/v1/workspace/features`, `PATCH /api/v1/workspace/features/{key}`; web `PATCH /settings/features/{key}`.
  - 13 fitur dengan default: `pages, microsites, links, master, reports, approval, checkin, html (experimental), assets, randomSvg, documentStudio` aktif; `planner` dan `googleSignIn` nonaktif.
  - Toggle butuh izin `features`; `randomSvg`, `planner`, `googleSignIn` hanya boleh diubah `super_admin`. Mengaktifkan `googleSignIn` mensyaratkan OAuth workspace terkonfigurasi.
  - Override disimpan di `workspace_features`; halaman Settings menampilkan tab General (form + kartu integrasi Google) dan Features (toggle, `planner` disembunyikan, badge Experimental/Super admin).

## Vertical Slice 4: Short Links (Pilot Phase 1)

- **Katalog & editor**: web `/links` dan `/links/{id}` (Inertia) dengan katalog, form buat tautan, editor draft (target, slug, judul, mode timer/instant/manual, status 301/302/307, password, expiry, fallback, batas klik, UTM, tampilan interstitial, pass-query, open-in-new-tab, branding), tombol Simpan Draft / Publish / Nonaktifkan, serta panel QR (SVG/PNG).
- **API aset (Bearer token)**: `GET/POST /api/v1/assets`, `GET /api/v1/assets/{asset}`, `PUT /api/v1/assets/{asset}/draft`, `POST /api/v1/assets/{asset}/publish`, `POST /api/v1/assets/{asset}/deactivate`, `GET /api/v1/assets/{asset}/analytics`, `GET /api/v1/assets/{asset}/qr`.
  - Izin terpisah: `create`, `edit` (content_editor hanya miliknya), `publish` (publish/deactivate; content_editor hanya miliknya), `responses` (analytics). Project scope divalidasi; aset workspace lain → `404 NOT_FOUND`.
  - Draft revision optimistik (`expected_revision`; konflik → `409 CONFLICT`). Publish membuat versi aktif baru (`asset_published_versions`), men-supersede versi lama, menolak slug tidak valid/kolisi. Draft-only tidak pernah bisa diakses publik.
  - Link setting: URL tujuan dinormalisasi (`https://` untuk host tanpa skema) dan ditolak jika userinfo/host kosong (`422 UNSAFE_URL`); password (bcrypt atas digest SHA-256 ber-prefix) tidak pernah diekspos; expiry eksklusif; fallback tervalidasi; UTM merge mempertahankan key tujuan.
- **Publik (anonim, no-store)**:
  - `GET /api/v1/public/links/{slug}` → metadata `PublicLinkDto` (`available`, `unavailable_reason`, target hanya untuk link tersedia & tidak protected, fallback tervalidasi).
  - `POST /api/v1/public/links/{slug}/unlock` (cek password, rate limit 10/menit/IP, tanpa menambah klik) dan `POST /api/v1/public/links/{slug}/resolve` (follow: verifikasi password, konsumsi kuota klik atomik, merge UTM, teruskan query kecuali `pwd`/`password`, fallback untuk error lifecycle/kuota, catat event redirect).
  - Native `GET /s/{slug}` & `GET /r/{slug}`: redirect instant untuk link publik tak terproteksi, atau HTML interstitial aman (password gate, countdown timer pause/resume/skip, manual button, open-in-new-tab, tema, branding).
- **QR**: `GET /api/v1/assets/{asset}/qr` (auth + project access) dan `GET /api/v1/public/qr/{slug}` (hanya Published), plus `GET /links/{id}/qr` (session web). Mendukung `format=svg|png`, `size` (PNG cap 2048), `fg`, `bg` (termasuk `transparent`), warna invalid fallback, `nosniff`.
- **Traffic & analytics**: event `view`/`redirect` disimpan di `traffic_events` (channel dari referrer, device/browser/OS dari User-Agent, IP hash 16 hex). `GET /api/v1/assets/{asset}/analytics` (izin `responses` + project access) mengembalikan summary (views, clicks, redirects, CTR, unique visitors), breakdown devices/channels, timeline 366 hari, dan 50 event terbaru.

## Vertical Slice 5: Master Data

- **Dataset berversi**: API `GET/POST /api/v1/datasets`, `GET/PUT/DELETE /api/v1/datasets/{dataset}`, `GET /api/v1/datasets/page-links`, `GET /api/v1/datasets/{dataset}/lookup`; web `/master-data` (tab Datasets) dengan katalog, editor tabel (pagination 25 baris), tambah/hapus kolom & baris, impor CSV/TSV + preview/diagnostik, simpan dengan `expected_version` (409 `VERSION_CONFLICT` bila usang), dan arsip.
  - Izin: `master` untuk list/get/create/lookup, `edit` untuk update, `deleteOwn` untuk arsip; feature `master` workspace harus aktif (default ON; bisa dimatikan lewat `workspace_features` → 403).
  - Validasi: judul nonblank, 1–100 kolom unik (≤200 byte), `key_column` harus ada di kolom, 1–10.000 baris, key tidak blank/duplikat, total ≤5 MiB → `422 VALIDATION_FAILED`. Snapshot versi immutable (`dataset_versions` + `dataset_rows`); update menaikkan versi dan baris response diurutkan `key_value` ASC.
  - `project_id` opsional (default proyek pertama yang ditugaskan atau zero UUID sentinel); akses proyek divalidasi (403) dan isolasi workspace (404 `NOT_FOUND`).
- **Import preview**: `POST /api/v1/datasets/preview` + helper publik `parse_delimited`/`validate_dataset_parts` (deteksi delimiter tab/koma/titik-koma, kutip ganda + newline + `""`, BOM, leading zero, header heuristik, deteksi kolom kunci, duplikat & blank key, batas 5 MiB / 100 kolom / 10.001 record, header terlarang). Frontend memakai parser TS (`lib/masterCsv.ts`) untuk preview sebelum simpan.
- **Option list & publikasi**: API `GET/POST /api/v1/option-lists`, `PUT/DELETE /api/v1/option-lists/{id}`, `PUT /api/v1/option-lists/{id}/publication`; web `/master-data?tab=options` dengan katalog, create/edit (`expected_updated_at`; 400 `INVALID_VERSION`, 409 `VERSION_CONFLICT`), publish (official, ≤20 alias, grant proyek, parent mapping; 422 `INVALID_PUBLICATION`, 409 `PUBLICATION_CONFLICT`, 409 `OFFICIAL_LIST_EXISTS`/`OFFICIAL_OPTION_LIST_EXISTS`), dan delete.
- **Operator lookup**: `GET /api/v1/datasets/{id}/lookup?key=&key_column=&version=` → `{found, key, dataset_id, version, data?}`; versi nonpositif default 1, key kosong → `found:false`, pencocokan case-fold trim exact, `key_column` diabaikan (legacy quirk).
- **Belum termasuk slice ini**: public page lookup/OTP (bergantung modul Pages/Submissions), usage check `DATASET_IN_USE` saat arsip, `MEMBER_PROFILE_OPTION_LIST_IN_USE`, dan `page-links` masih mengembalikan `{}`.

## Vertical Slice 6: Pages (Form Builder) & Submissions

- **Pages berversi**: web `/pages` & `/pages/{id}` (Inertia) dengan katalog, pembuatan halaman, form builder (15 tipe field: `short`, `paragraph`, `dropdown`, `choice`, `checkboxes`, `date`, `email`, `number`, `phone`, `rating`, `pin`, `heading`, `markdown`, `break`, `terms`), pengaturan halaman (locale, collect responses, receipt, approval, allow manual, jadwal `start_at`/`end_at`, proteksi password, unique key, tiket, tracking stage, result mode), simpan draft dengan `expected_revision` (409 `REVISION_CONFLICT`), publish, dan deactivate.
- **API Pages (Bearer)**: `GET/POST /api/v1/pages`, `GET /api/v1/pages/{page}`, `PUT /api/v1/pages/{page}/draft`, `POST /api/v1/pages/{page}/publish`, `POST /api/v1/pages/{page}/deactivate`. Izin: `create` (buat), `edit` (draft; content_editor hanya miliknya), `publish` (publish/deactivate). Validasi field & settings → `422 VALIDATION_FAILED` dengan `field_errors`; isolasi workspace → `404 PAGE_NOT_FOUND`; project scope → `403`.
- **Publik**: `GET /p/{slug}` (Inertia fetch API), `GET /api/v1/public/pages/{slug}`, `POST /api/v1/public/pages/{slug}/unlock` (rate limit 5/menit/IP; password diverifikasi terhadap hash; token HMAC-like `v1.{asset}.{version}.{expiry}.{sha256}`), `POST /api/v1/public/pages/{slug}/submit` (rate limit 20/menit/IP, `Idempotency-Key` replay 201 / konflik 409 `IDEMPOTENCY_CONFLICT`, optimistic `expected_version` → 409 `SUBMISSION_CONFLICT`, unique key → 409 `UNIQUE_KEY_DUPLICATE`).
  - Submit memvalidasi jawaban per field (required, email, phone, number, date, opsi dropdown/choice/checkboxes, rating 1–5, terms, PIN di-hash), menyimpan `answers` + fingerprint + receipt `RC-{tahun}-{20 hex}`; dukungan tiket (`ticket_token`), redaksi otomatis PIN/sensitive untuk operator tanpa izin `sensitive`.
- **Submissions/Responses**: web `/responses` (filter halaman, pagination, detail jawaban, aksi review `start`/`approve`/`reject`/`reopen` dengan `expected_revision`, alasan wajib saat reject, konfirmasi dampak reopen); API `GET /api/v1/assets/{asset}/submissions`, `GET .../submissions/{submission}`, `PATCH .../submissions/{submission}/status` (izin `responses`; approve/reject butuh `approve`; error `REVIEW_CONFLICT`/`INVALID_REVIEW`/`REJECTION_BASIS_REQUIRED`/`REOPEN_IMPACT_REQUIRED`).
- **Belum termasuk slice ini**: branching/conditional logic, lampiran file, notes endpoint, OTP/Google sign-in, Turnstile, officer assignment/SLA, aksi anonymize/sample, dan status kustom.

## Vertical Slice 7: Reports & Exports

- **Export jobs**: web `/reports` (pilih halaman, form format `csv`/`xlsx`/`pdf`/`zip` + filter status/tanggal, daftar 20 job terbaru, badge status, ukuran/baris, tombol unduh, polling ringan saat `queued`/`processing`) serta `GET /reports/download/{token}` (session). API `POST/GET /api/v1/assets/{asset}/exports`, `GET /api/v1/assets/{asset}/exports/{job}`, `GET /api/v1/exports/download/{token}`.
  - Izin `responses` + `export`; project scope divalidasi; isolasi workspace; `include_sensitive` mengikuti izin `sensitive`; snapshot field dari versi published active (fallback draft) tanpa field content (`heading`/`markdown`/`break`), PIN selalu dikosongkan.
  - `POST` menerima `{format?, status_filter?, date_from?, date_to?}` (alias camelCase), format default `csv`, nilai lain → `400 UNSUPPORTED_FORMAT`; JSON malformed fallback CSV tanpa filter; ZIP mereset filter. Job disimpan di `export_jobs` (`fields_snapshot`, `include_sensitive`, `download_token`, `expires_at` 24 jam).
  - Generate dijalankan sinkron saat request (job dikembalikan `202` dengan status final `completed`/`failed`): CSV dengan sanitasi formula & kuoting RFC, XLSX valid (ZIP STORE + inlineStr, 2 sheet), PDF 1.4 A4 (22 record/halaman, 4 field pertama), batas baris/cell/byte/32 MiB. ZIP selalu `failed` ("No accessible submitted files found.") karena modul lampiran belum ada.
  - Admission memeriksa antrean pending per requester (64) / workspace (128) / global (1024) → `429 EXPORT_QUEUE_FULL`; halaman published dengan `report.allow_export=false` → `403 EXPORT_DISABLED`; download memeriksa token (`400 INVALID_TOKEN`), kedaluwarsa (`410 TOKEN_EXPIRED`), izin sensitive, dan file tersimpan.
- **Direct submissions export**: `GET /api/v1/assets/{asset}/submissions/export?format=json|csv` → attachment `submissions-{first8asset}.{json|csv}`; JSON pretty 2 spasi dengan peta jawaban non-null/non-redacted; CSV kolom `Receipt Number, Submission Date, Status, Assigned Officer, SLA Status` + label field input; field content, PIN, dan sensitive selalu dikecualikan; sanitasi formula.
- **Helper murni**: `sanitize_csv_cell`, `archive_name`, `unique_export_headers` tersedia publik di `app::services::reports`; frontend `lib/reportExport.ts` (`formatBytes`, `exportFormatLabel`, `fitDashboardImage`).
- **Belum termasuk slice ini**: worker async/lease/recovery/cleanup artefak (generate inline), arsip lampiran ZIP, query/dashboard response analytics, filtered response export (`/response-analytics/export`), laporan bersama publik (`/api/v1/public/reports/...`), dan feature gate `reports`.

## Vertical Slice 8: Message Templates

- **Dokumen template workspace**: `GET/PUT /api/v1/workspace/message-templates` (Bearer; GET tanpa izin tambahan, PUT butuh `settings`) dan web tab ketiga **Templates** di Settings (`GET /settings/templates`, `PUT /settings/message-templates` session). Respons membawa `{revision, groups, templates}`; revisi 0 memuat template bawaan.
- **Katalog 13 grup** (3 selectable: `discussion_reply`, `officer_whatsapp`, `respondent_whatsapp`; 10 otomatis: `respondent_confirmation`, `officer_notification`, `channel_whatsapp`, `channel_telegram`, `respondent_receipt`, `draft_resume`, `discussion_link`, `discussion_message`, `clarification_dispatched`, `clarification_replied`) dengan channel, variabel, dan token wajib.
- **Validasi ketat**: body request hanya `{revision, templates}` (field tak dikenal/JSON rusak/body >1 MiB → `400 INVALID_REQUEST`), ≤100 template, ID `[a-zA-Z0-9._-]{1,80}` unik, ID bawaan tidak boleh pindah grup, grup otomatis wajib tepat satu entri dengan id == group.id, nama ≤100 byte, body ≤5000 byte, subject ≤200 byte tanpa CR/LF (wajib nonblank hanya untuk email; wajib kosong untuk channel lain), body Telegram ≤4096 code point, placeholder `{{key}}` hanya variabel grup dan token wajib harus muncul di body.
- **Revision optimistic**: update atomik `message_templates->>'revision'` = revisi yang dikirim lalu naik +1; revisi usang → `409 TEMPLATES_NOT_SAVED` (web dipetakan ke error form `general` dengan pesan muat ulang).
- **Rendering murni** (`app::services::message_templates`): `render_template` single-pass (token hasil jawaban tidak di-expand ulang), `render_subject` (CR/LF → spasi), `render_body` (footer peringatan untuk `respondent_whatsapp` dan tautan pribadi `discussion_link`/`discussion_message`/`draft_resume`), `html_escape`/`render_email_html` (`white-space:pre-wrap`), `render_telegram` (pemotongan `response_details` bertahap hingga ≤4096 code point dengan `response_url` utuh).
- **Frontend**: tab Templates dengan katalog grup, editor nama/subject/body, chip variabel, token wajib, preview sample, tambah/hapus template untuk grup pilihan, pulihkan bawaan, validasi client, simpan dengan revisi, dan mode read-only tanpa izin settings.
- **Belum termasuk slice ini**: pengiriman email/outbox/SMTP/Telegram/WhatsApp nyata, antrean notifikasi (`email_queue` worker), integrasi template ke alur submission/review (modul notifikasi penuh), dan audit `message_templates_updated`.

## Vertical Slice 9: Invitations

- **Undangan staf**: API `GET/POST /api/v1/workspace/invitations` (butuh izin `users`), `POST /api/v1/workspace/invitations/{id}/resend`, `DELETE /api/v1/workspace/invitations/{id}`; web `/people/invitations` (katalog pending, form email/role/proyek, kirim ulang, cabut, kartu tautan undangan terbaru dari flash `invite_url`).
  - Tabel `workspace_invitations` menyimpan `token_hash` SHA-256 (token mentah 64 hex hanya dikembalikan sekali saat create/resend karena belum ada delivery email), `role_id`, `project_ids`, `status` (`pending`/`accepted`/`revoked`), `expires_at` (24 jam), `invited_by`, `accepted_user_id`.
  - Validasi: email valid (lowercase/trim), default role `content_editor`, role harus ada dan boleh diberikan sesuai delegasi `workspace_users` (eskalasi → 403), proyek harus milik workspace, tolak email yang sudah menjadi anggota atau undangan pending duplikat (`400 INVALID_INVITATION`); JSON rusak → `400 INVALID_REQUEST`; ID invalid → `400 INVALID_ID`; undangan bukan pending → `409 INVITATION_NOT_PENDING`; isolasi workspace → `404 INVITATION_NOT_FOUND`.
  - Resend merotasi `token_hash` dan memperpanjang expiry 24 jam pada baris yang sama; revoke mengubah status menjadi `revoked`.
- **Aktivasi publik**: `GET /api/v1/public/invitations/{token}` → `PublicInvitationDto {existing_account, valid, email, workspace_name, role_name, expires_at}`; `POST /api/v1/public/invitations/{token}/accept` (rate limit 10/menit/IP) body `{name?, password}` → akun baru dibuat (user + credential bcrypt + membership + project assignments) atau akun existing wajib verifikasi password (`401 INVITATION_AUTH_REQUIRED`) lalu ditambahkan ke workspace; atomic lock `SELECT … FOR UPDATE`; password 8–72 byte; token tidak ada/expired/revoked/accepted → `404 INVITATION_NOT_FOUND`/`400 ACCEPT_FAILED` (pesan `"invitation has already been accepted"`).
  - Web publik `/activate/{token}` (Inertia `Invitations/Activate`) fetch API publik, form akun baru/akun existing, halaman sukses dengan tautan masuk; tidak auto-login (pengguna diarahkan ke `/login`).
- **Belum termasuk slice ini**: pengiriman email/outbox undangan, auto-login setelah accept, session/CSRF refresh, undangan multi-workspace lanjutan, dan audit.

## Vertical Slice 10: Document Studio (Settings & Templates)

- **Settings dokumen workspace**: API `GET/PUT /api/v1/workspace/document-settings` (Bearer) dan web tab **Documents** di Settings (`GET /settings/documents`, `PUT /settings/documents`). Prop `document_settings` juga disertakan di semua tab Settings.
  - Field: `revision`, `default_city`, `default_number_pattern`, `default_date_locale` (`en`/`id`), `footer_template`, `default_page_size` (`A4`/`F4`), `default_font_family` (`Times New Roman`/`Arial`), `default_font_size_pt` (11/12), `default_margins_mm` (default 20/20/20/25; tiap 5–60), `default_letterhead` (layout `left`/`center`/`dual`/`none`/`header`/`banner`, logo size, border, baris teks, banner FEB UI/logo kiri dengan batas ukuran), `default_signatories` (≤20, ID unik, role+name wajib, maksimal satu default), dan flag kebijakan (`require_approved_before_issue`, `require_letter_number`, `allow_print_export`, `allow_docx_export`, `allow_docx_preview_when_disabled`; minimal satu ekspor aktif).
  - Validasi/normalisasi → `400 INVALID_INPUT`; `expected_revision` wajib (absen/null → `400 INVALID_INPUT`); revisi usang → `409 REVISION_CONFLICT`; izin baca `edit`/`approve`/`responses`/`settings`, tulis `settings`; feature `documentStudio` eksplisit false → `403 FEATURE_DISABLED`. Web Settings fallback ke default untuk pengguna tanpa izin baca dokumen.
- **Template dokumen per halaman**: API `GET/POST /api/v1/document-templates`, `GET/PUT/DELETE /api/v1/document-templates/{id}`; web `/documents?asset_id=` dengan pemilih halaman, katalog template, editor metadata + block builder 9 tipe (`title_number`, `letter_meta`, `paragraph`, `grid_table`, `field_table`, `signature`, `image`, `tembusan`, `spacer`), editor kondisi per block/row, pilihan letterhead `workspace`/`custom`, `required_fields`, `match_rule`, tombol naik/turun/duplikat/hapus block, dan simpan dengan `expected_revision`.
  - Validasi: nama ≤200, purpose `""`/`supporting`/`reference` (dua terakhir nonaktif & bukan default), priority 0→100 (1–10000), ≤60 block, grid 2–6 kolom dengan baris rapi ≤100 baris & sel ≤500 byte, field_table ≤50 baris, image width 10–160 mm, spacer 2–60 mm, tembusan ≤30 item, kondisi `equals`/`not_equals`/`contains`/`is_empty`/`is_not_empty` (nilai ≤500 byte; field sensitive/PIN/content ditolak; field stale diizinkan), normalisasi default dari settings. Pelanggaran → `400 INVALID_INPUT`; JSON rusak/id invalid → `400 INVALID_ID`/`INVALID_INPUT`.
  - Revisi optimistik: create revision 1; update revision +1 (stale → `409 REVISION_CONFLICT`); `is_default=true` menurunkan default lain di halaman yang sama (revision mereka naik); delete soft-delete (`deleted_at`/`deleted_by`, default/active false) butuh `deleteOwn`/`deleteOthers` + aturan owner/admin.
  - Izin baca `edit`/`approve`/`responses`; create/update `edit` atau `create`; project scope divalidasi (403), isolasi workspace (404), feature gate `documentStudio`.
- **Helper murni** (`app::services::documents`): `default_settings`, `normalize_letterhead`, `normalize_and_validate_settings`, `normalize_condition`, `normalize_and_validate_template`, `evaluate_condition`, `template_rule_matches`, `select_recommended_template`, `format_number_pattern`, `substitute_placeholders`.
- **Belum termasuk slice ini**: file library/media (validasi scan/file dan streaming aset hanya format UUID), presets HR, FEB-UI JPEG, issuance/print/DOCX/download, usage tracking file, dan audit.

## Vertical Slice 11: Document Issuance (Print)

- **View dokumen submission**: `GET /api/v1/assets/{asset}/submissions/{submission}/documents` (Bearer) dan `GET /responses/{asset}/{submission}/documents` (session JSON). Butuh izin `responses` + feature `documentStudio`; mengembalikan `{templates, issued_documents, recommended_template_id?, matched_rule_summary?, suggested_letter_number?, settings, blocked_reason?, blocked_message?, include_sensitive}`.
  - Template aktif purpose kosong; `blocked_reason` berurutan `anonymized` → `rejected` → `approval_required` (jika `require_approved_before_issue` dan halaman published memakai approval); rekomendasi memakai condition answers yang selalu mengecualikan field sensitif/PIN; `suggested_letter_number` dari pola template rekomendasi/settings dengan urutan tahun berjalan; riwayat `issued_documents` terbaru dulu tanpa digest.
- **Preview & penerbitan (print & DOCX)**: `POST /api/v1/assets/{asset}/submissions/{submission}/documents` dan `POST /responses/{asset}/{submission}/documents` body `IssueDocumentRequest` (snake_case + alias camelCase).
  - Butuh izin `responses` **dan** `approve`; rate limit 30/user/menit (`429 RATE_LIMITED`); format `print` mengembalikan JSON `IssueResponseDto`, format `docx` mengembalikan file Word biner (`application/vnd.openxmlformats-officedocument.wordprocessingml.document`, `Content-Disposition` `.docx`, header `X-Document-Record-Id` saat recording; aturan `allow_docx_export`/`allow_docx_preview_when_disabled`); format lain → `403 FORMAT_DISABLED`, kecuali inline template + recording → `400 INVALID_INPUT`; blocked → `409 SUBMISSION_ANONYMIZED`/`SUBMISSION_REJECTED`/`APPROVAL_REQUIRED`; `expected_settings_revision` usang → `409 REVISION_CONFLICT`.
  - Pemilihan template: `template_id` tervalidasi (aktif, halaman sama, purpose kosong) → inline `template` hanya untuk preview (`record_issuance=false`) → rekomendasi otomatis; `matched_auto` dihitung dari rule template.
  - Aturan: nomor surat otomatis (pola template/settings, urutan tahun + retry 5x, duplikat → `409 LETTER_NUMBER_IN_USE`) atau manual (`422 LETTER_NUMBER_REQUIRED` jika wajib kosong; fallback receipt jika tidak wajib); `verified_rows` wajib untuk grid `use_verified_rows` saat recording (lebar kolom cocok, ≤100 baris, sel ≤500 byte) dan disubstitusi ke `verified_row:r:c`; signer wajib untuk blok signature (`422 SIGNER_REQUIRED`), konfirmasi gambar tanda tangan (`422 SIGNATURE_CONFIRM_REQUIRED`).
  - Rendering: filter blok/baris `field_table` dengan kondisi pada safe answers (selalu mengecualikan sensitif/PIN), substitusi placeholder single-pass pada seluruh field blok + footer; `variables` memuat key sistem (`receipt_number`, `submitted_at`, `review_status`, `page_title`, `workspace_name`, `project_name`, `letter_number`, `letter_date`, `issue_city`, `signer_*`, dll) + field `id` dan `field:{id}`; nilai sensitif tanpa izin `sensitive` dan PIN selalu dimask `••••` (4 bullet).
  - Recording menyimpan `issued_documents` (metadata memuat digest `request_sha256`/`render_sha256` yang tidak pernah diserialisasi), replay dengan `issue_key` deterministik + digest request/render sama mengembalikan record lama tanpa insert baru, input/render berubah → `409 ISSUANCE_INPUTS_CHANGED`; preview tidak mencatat apa pun.
- **Frontend**: tombol **Terbitkan Dokumen** di detail Responses (jika `abilities.decide`), modal penerbitan dengan pilihan format **Cetak / Print** atau **Word (.docx)** (template rekomendasi, nomor otomatis/manual, tanggal/kota, preset/edit signer, konfirmasi gambar tanda tangan, baris terverifikasi grid, pratinjau live, terbitkan & catat dengan `issue_key` stabil, riwayat dokumen, tombol Cetak via browser print dengan renderer HTML `lib/documentPrint.ts`, serta Pratinjau Word / Terbitkan & Unduh Word via `downloadBinaryResponse`); editor template `/documents` juga punya tombol Pratinjau Word. **Preview DOCX template**: `POST /api/v1/document-templates/preview-docx` + web `POST /documents/preview-docx` (body `{template_id?, template?, asset_id?}`, izin `edit`/`approve`, rate limit 20/user/menit, placeholder 20 underscore kecuali `workspace_name`, tanpa record/audit).
- **Helper murni** (`app::services::document_issuance` / `document_docx`): `deterministic_issue_id`, `format_document_date`, `format_field_answer`, `build_condition_answers`, `build_safe_condition_answers`, `redacted_document_metadata`, `mm_to_twips` (20 mm → 1134), `docx_substitute_placeholders` (single-pass, exact lalu strip `field:`, unknown dipertahankan), `sanitize_xml_string`, `render_docx` (ZIP STORE + CRC32; semua 9 tipe blok, page size/margin/font/page break; tanpa embed gambar nyata; footer/letterhead tidak dirender Word).
- **Belum termasuk slice ini**: embed gambar/logo nyata di DOCX, footer/letterhead Word, public supporting DOCX (`GET /api/v1/public/pages/{slug}/supporting-document`), PDF server, timeline/audit `document_issued` (sekarang via audit hook), dan preview DOCX yang mengevaluasi kondisi blok.

## Vertical Slice 12: Workspace Audit Trail

- **Penyimpanan & redaksi**: tabel `audit_events` (`workspace_id`, `user_id`, `action`, `target_type`, `target_id`, `metadata` jsonb, `created_at`); `redact_metadata` mengganti seluruh value untuk key yang case-insensitive mengandung `pass`, `pwd`, `token`, `secret`, `nik`, `ktp`, `credential`, `pin`, `auth`, `cvv`, `card`, `api_key`, `apikey`, atau `private_key` dengan `"[REDACTED]"` (rekursif pada object/array; teks scalar tidak dipindai).
- **API**: `GET /api/v1/workspace/audit?limit=&offset=` (Bearer, butuh izin `settings`) → `{events, audit}` (dua alias identik, array). `limit` valid 1–200 selain itu 50; `offset` ≥0 selain itu 0; filter workspace sebelum offset, urutan `created_at DESC, id DESC`; join nama/email aktor.
- **Hook audit best-effort** (tidak menggagalkan aksi utama): `settings_updated`, `feature_toggled`, `invitation_created`/`resend`/`revoked`/`accepted`, `document_settings_updated`, `document_template_created`/`updated`/`deleted`, dan `document_issued` (dicatat setelah commit untuk transaksi issuance/accept).
- **Web**: tab **Audit** di Settings (`GET /settings/audit`, prop `audit_events` 100 event terbaru di semua tab Settings; pengguna `users`-only mendapat array kosong) dengan ringkasan total/cocok/aksi unik, pencarian + filter aksi + reset, daftar event (waktu, label aksi, pengguna, target, detail metadata), pagination 20 per halaman, dan ekspor CSV client-side seluruh event termuat (`nuralink-audit-log-YYYY-MM-DD.csv`).
- **Belum termasuk slice ini**: endpoint/CLI pembersihan retensi audit, audit atomik dalam transaksi yang sama untuk semua aksi, pengujian metadata tersimpan rusak (kolom jsonb selalu valid; jalur parse error → `500 INTERNAL_ERROR` tetap ada), dan hook pada modul lain selain yang tercantum.

## Vertical Slice 14: API Token Management

- **Token API workspace**: API `GET/POST /api/v1/workspace/api-tokens`, `DELETE /api/v1/workspace/api-tokens/{id}` (Bearer; butuh izin `settings`); web tab **API Tokens** di Settings (`GET /settings/api-tokens` + alias `/settings/api_tokens`, `POST /settings/api-tokens`, `DELETE /settings/api-tokens/{id}`).
  - Token mentah berformat `nrl_` + 40 hex lowercase, hanya dikembalikan sekali (API `raw_token`, web flash `api_token_raw`); database hanya menyimpan SHA-256 hex (cocok dengan guard `ApiTokens`) + `token_prefix` (12 char pertama untuk tampilan) + `last_used_at`. Token demo lama dengan prefix kosong tetap valid.
  - `POST` body `{name, expires_in_days?}` (nama wajib ≤100 byte; expiry 1–365 hari) → `201 {token, raw_token}`; list workspace-scoped dengan `is_revoked`/`is_expired`, pemilik (`user_name`/`user_email`), tanpa pernah mengekspos hash/raw; `DELETE` idempotent mengisi `revoked_at` sehingga token langsung ditolak guard (401); isolasi workspace → 404 `NOT_FOUND` (`API token not found`).
  - Guard bearer memperbarui `last_used_at` best-effort; audit hook `api_token_created` (metadata `name`, `token_prefix` yang key-nya teredaksi oleh aturan redaksi `token`) dan `api_token_revoked`.
- **Frontend**: panel API Tokens dengan form buat (nama + kedaluwarsa opsional), kartu token baru sekali tampil + CopyButton + peringatan, daftar token (prefix mono, badge Aktif/Dicabut/Kedaluwarsa, pemilik, dibuat/kedaluwarsa/terakhir dipakai), tombol Cabut dengan konfirmasi, ringkasan & empty state, mode read-only tanpa izin settings.
- **Belum termasuk slice ini**: scope/permission per token (token mewarisi hak user saat ini), rotasi otomatis, rate limit per token, UI pemilih workspace untuk token, dan `last_used_at` akurat tinggi (best-effort).

## Vertical Slice 15: File Library (Local Uploads)

- **Penyimpanan lokal**: tabel `library_assets` (`workspace_id`, `project_id` sentinel nol, `uploaded_by`, `name`, `original_name`, `mime_type`, `size_bytes`, `sha256`, `storage_path`, `deleted_at`); file disimpan di `uploads/library/{id}.{ext}` (relatif terhadap working dir, berada di volume `nuralink_uploads` pada Compose produksi). Batas 10 MiB (body route 12 MB), allowlist MIME berbasis magic bytes/ekstensi: PNG, JPEG, PDF, DOCX, XLSX, CSV, TXT (SVG/HTML/JS/zip biasa ditolak `400 UNSUPPORTED_FILE_TYPE`); file kosong/terlalu besar → `400 INVALID_INPUT`/`413 FILE_TOO_LARGE`.
- **API Bearer**: `GET/POST /api/v1/library-assets?name=`, `GET /api/v1/library-assets/{id}`, `GET /api/v1/library-assets/{id}/download`, `DELETE /api/v1/library-assets/{id}` — upload raw binary body (tanpa multipart), 201 `LibraryAssetDto`; list/get/download workspace-scoped + project scope (project nil/semua/assigned); download attachment dengan `Content-Type`, `Content-Disposition`, `nosniff`, `private, no-store`. Hapus butuh `deleteOwn` (pemilik) atau `deleteOthers`; soft delete + hapus file best-effort; audit `library_asset_uploaded`/`library_asset_deleted`.
- **Web session**: `GET /library` (Inertia `Library/Index` props `assets`, `abilities`, `max_size_bytes`), `POST /library-assets?name=` (raw binary, JSON 201), `GET /library-assets/{id}/download`, `DELETE /library-assets/{id}` (redirect `/library` + flash toast).
- **Frontend**: halaman `/library` dengan dropzone/pilih file multi, validasi ukuran/empty, upload berurutan via fetch binary + progres, pencarian nama/MIME, statistik jumlah & total ukuran, grid kartu (preview gambar/ikon tipe file, ukuran, MIME, uploader, tanggal), tombol Unduh & Hapus dengan konfirmasi inline, empty state; navigasi **Library** untuk semua user authenticated.
- **Hardening audit terbaru**: `workspace_users::set_password` menolak eskalasi reset password target `super_admin`/`admin`; error internal tidak lagi dibocorkan ke klien (`500 INTERNAL_ERROR` pesan generik + log `tracing::error!`); Library mewajibkan izin (`create`/`edit` untuk upload, izin modul untuk lihat/unduh); `unique_key_value`/`client_ip`/`user_agent` submission diredaksi tanpa izin `sensitive`; halaman/asset detail butuh izin modul; job CI self-hosted di-skip untuk PR dari fork; Compose mewajibkan `POSTGRES_PASSWORD`, mem-bind port app ke `127.0.0.1:8000`, dan menjalankan app dengan `no-new-privileges`, `cap_drop: ALL`, serta `tmpfs /tmp`.
- **Hardening lanjutan**: `TRUSTED_PROXIES` (env, dipisah koma; IP/CIDR/`*`) mengaktifkan `trust_proxies` framework sehingga `request.ip()`/`X-Forwarded-Proto` dihormati hanya dari proxy tepercaya; handler publik yang membaca body mentah memakai ekstraktor `ClientIp` (hasil `request.ip()` dari middleware global) agar rate limit berjalan sebelum decoding; rate limit per IP ditambahkan pada metadata GET link/halaman, QR publik, redirect `/s`/`/r`, dan undangan publik; CSP berbasis nonce (aktif saat `APP_DEBUG=false`) + HSTS untuk request HTTPS; update draft/review memakai optimistic lock atomik (`WHERE revision = ...`), publish memakai unique index `uq_asset_published_active_slug`, submit idempoten menangani race unique key (`uq_submissions_asset_unique_key`, migrasi 096); `ValidationFailed.field` kini `String` (menghapus `Box::leak` untuk field dinamis).
- **Belum termasuk slice ini**: upload multipart, file shares/publik, usage tracking, pemindaian antivirus, dan kadaluarsa/kuota penyimpanan.

## Vertical Slice 16: Identity Google (Sign-In + OAuth Settings)

- **Settings OAuth workspace**: `PATCH /api/v1/workspace/settings` dan `PATCH /settings` menerima `google_auth_allowed_domain`, `google_oauth_client_id`, `google_oauth_client_secret` (write-only), dan `google_oauth_redirect_uri`. Semua field Google hanya boleh diubah `super_admin` (403 untuk role lain); secret dienkripsi dengan `laravel::crypt` (APP_KEY) ke kolom `google_oauth_client_secret_enc`, tidak pernah dikembalikan di DTO/audit, dan nilai kosong/omitted mempertahankan secret lama. Client ID kosong menghapus client ID + secret + redirect. Redirect default `{APP_URL}/auth/google/callback` dan divalidasi harus http(s), host sama dengan `APP_URL`, tanpa userinfo/query/fragment, path tepat `/auth/google/callback`.
- **Domain allowlist**: normalisasi lowercase, trim, strip satu `@` di depan, dedupe berurutan, `*` langsung menang, validasi label DNS (1..63 alnum/hyphen tanpa edge hyphen, total <=253 byte, wajib ada titik); kosong berarti mewarisi default `ui.ac.id`.
- **Login Google web**: `GET /auth/google/redirect` (rate limit 20/menit per IP, `prompt=select_account`) dan `GET /auth/google/callback` memakai `laravel::auth::social` (state + PKCE session) dengan kredensial dinamis workspace terbaru yang fitur `googleSignIn`-nya aktif, fallback ke env `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET`/`GOOGLE_REDIRECT_URI`; callback memverifikasi email Google, aturan domain + klaim `hd` (exemption `gmail.com`, wildcard `*`, default `ui.ac.id`), hanya melacak user aktif dengan membership aktif di workspace terkait (tidak auto-create/link akun), lalu `Auth::login` dan redirect `redirect.intended` ke `/projects`. Kegagalan diarahkan ke `/login?google_auth_error=...` (`invalid_state`, `access_denied`, `provider_error`, `domain_rejected`, `account_not_linked`, `google_unavailable`).
- **Shared props & API**: Inertia shared props menambah `google_auth {configured, enabled, allowed_domain}` dan `google_auth_error` (hanya kode dikenal); API publik `GET /api/v1/auth/google/status` mengembalikan `PublicGoogleAuthDto` yang sama.
- **Frontend**: tombol "Masuk dengan Google" + banner error di halaman Login; kartu Integrasi Google di Settings → General menjadi form editable untuk `super_admin` (allowed domain, client ID, client secret write-only, redirect URI) dengan error per-field, read-only untuk role lain.
- **Fix sesi database**: migrasi 097 mengubah `sessions.user_id` dari `bigint` menjadi `uuid` (`USING NULL::uuid`) karena `session::table!()` default-nya bigint sedangkan ID user Nuralink UUID; tanpa ini login web dengan `SESSION_DRIVER=database` gagal menulis sesi terautentikasi. Diverifikasi live smoke (login 302 `/projects`, cookie sesi 200 `/projects`, baris `sessions.user_id` terisi UUID) + test `session_persistence` dengan driver database.
- **Belum termasuk Google**: auto-provision/auto-link akun, visitor Google session untuk halaman publik/microsite, refresh token/API profil Google, change-password/revoke-sessions, forgot-password email, dan idle lock UI.

## Vertical Slice 17: Identity Session Controls

- **Change password (web)**: `POST /settings/security/password` (Inertia, sesi + CSRF) dengan `old_password`, `new_password`, `new_password_confirmation`; validasi minimal 8 byte diperiksa sebelum verifikasi password lama, verifikasi password lama via `Auth::check_password`, update via `Auth::update_password` (sesi perangkat saat ini tetap login + fingerprint sesi diperbarui, sesi/perangkat lain otomatis logout), rate limit 5/menit per user, audit `password_changed`, flash toast, redirect `/settings/security`.
- **Change password (API Bearer)**: `POST /api/v1/auth/change-password` body `{old_password, new_password}`; memeriksa hash lama, update atomik `WHERE password_hash = old`, menghapus semua baris `sessions` user, audit, rate limit 5/menit per user; sukses `200 {"status":"ok","message":"Password updated successfully"}`; salah password lama `401 INVALID_CREDENTIALS`; password baru pendek `422 VALIDATION_ERROR` field `new_password`.
- **Revoke sessions**: `POST /settings/security/revoke-sessions` (web, mengecualikan `session.id()` saat ini) dan `POST /api/v1/auth/revoke-sessions` (Bearer, menghapus semua sesi user); audit `sessions_revoked` metadata `{count}`; respons API `{status:"ok",revoked_sessions}`.
- **Forgot/reset password (email)**: `GET/POST /forgot-password` (rate limit 5/menit per IP; `Passwords<Principal>::send_reset_link`, email queued `ResetPasswordEmail` lewat worker/queue; respons identik untuk email terdaftar/tidak), `GET /reset-password/{token}?email=` (halaman Inertia `Auth/ResetPassword`, ditandai `#[laravel::auth::page(reset_password)]`), `POST /reset-password` (`Passwords::reset`, token sekali pakai 60 menit, sesi user dicabut setelah reset, redirect `/login`). `impl From<&Principal> for Address` untuk pengiriman email.
- **Frontend**: tab **Security** di Settings (form ubah password + tombol keluarkan semua sesi lain), link "Lupa kata sandi?" di Login, halaman `Auth/ForgotPassword` & `Auth/ResetPassword`; banner toast status di Login/Forget; shared flash toast ditampilkan di halaman Login.
- **Queue worker**: service `worker` di `docker-compose.yml` menjalankan `./nuralink queue:work --sleep=3` dengan image `nuralink:latest` (healthcheck HTTP image dinonaktifkan untuk worker); pengiriman email memakai `MAIL_MAILER=log` (default) atau `resend` + `RESEND_API_KEY` (framework tidak membundel SMTP).
- **Belum termasuk session controls**: idle lock UI/local storage, daftar sesi/perangkat aktif, revoke per sesi individual, `X-CSRF-Token` API khusus (web memakai CSRF framework), dan auto-lock.

## Vertical Slice 18: Safe Sample Data Generator

- **Generator data contoh**: tombol di Settings → Data Sample (web session) dan API Bearer `GET /api/v1/workspace/sample-data`, `POST /api/v1/workspace/sample-data/generate`, `POST /api/v1/workspace/sample-data/delete`. Generate/delete butuh role `admin`/`super_admin` + izin `settings`; status hanya butuh izin `settings`.
- **Isi data fiktif** (idempoten, satu transaksi + lock workspace): project `Contoh Kampus — Data Sample`, 2 dataset (`Program Studi (Sample)`, `Mahasiswa (Sample)`), 2 option list, 6 halaman publik ber-slug `sample-*` dengan 60 submission `is_sample=true` bervariasi status/review, 3 short link published + 30 traffic event, 1 template dokumen sample, 4 file library sample (PNG/CSV/TXT/PDF) di `uploads/library`, serta audit `sample_data_generated`.
- **Registry aman**: tabel `sample_data_items` mencatat setiap root entity sample per workspace (migrasi 098). Hapus data hanya memakai ID registry untuk workspace aktif; body wajib `{acknowledge:true}` (jika tidak → `400 CONFIRMATION_REQUIRED` / error field `acknowledge`), file library sample dihapus hanya jika path valid di `uploads/library`. Data real, user/membership/role/settings, workspace lain, dan project sample yang masih dipakai data real tidak tersentuh. Audit `sample_data_deleted`.
- **UI**: tab Data Sample di Settings dengan ringkasan jumlah data sample, tombol Buat data contoh, dan modal konfirmasi Hapus data contoh; tersedia juga web route `GET /settings/sample-data`, `POST /settings/sample-data/generate`, `POST /settings/sample-data/delete`.
- **Deviasi**: data sample dibuat di workspace aktif (bukan personal sample workspace terpisah karena sesi web memakai membership aktif pertama) dan ditandai registry; halaman ke-6 `sample-surat-aktif` ditambahkan sebagai host template dokumen; slug dapat bersuffix 6 hex workspace pada workspace kedua karena unique index slug aktif global.

## Vertical Slice 19: Email Outbox & Test Email (Notifications)

- **Outbox**: tabel `email_outbox` (migrasi 099) menyimpan email per workspace: `recipient`, `subject`, `body_html`, `body_text`, `purpose`, `status` (`pending`/`sent`/`failed`), `attempts`, `last_error`, `sender_user_id`, `sent_at`. Job antrean `SendOutboxEmailJob` (framework queue, diproses service `worker`) mengirim via `laravel::mail` (`MAIL_MAILER=log` default atau `resend` + `RESEND_API_KEY`; framework tidak membundel SMTP), memperbarui status dan `last_error` bila gagal (gagal terminal tanpa retry otomatis).
- **Web Settings → Email**: `GET /settings/email` menampilkan konfigurasi server (`mailer`, `from_address`, `from_name`, `queue_connection`), tombol **Kirim email tes** (admin/super_admin + izin `settings`; rate limit 2/menit per user) yang mengantrekan email tes ke akun saat ini, serta daftar 50 outbox terbaru dengan status, percobaan, waktu, dan error terakhir.
- **API Bearer**: `GET /api/v1/workspace/email-outbox?limit=` (butuh `settings`; limit 1–200 default 50) dan `POST /api/v1/workspace/email-outbox/test` (rate limit sama).
- **Belum termasuk slice ini**: pengiriman email otomatis untuk submission/review/undangan (integrasi channel & penerima), kanal Telegram/WhatsApp, outbox retry manual/terjadwal, SMTP client bawaan, serta test email dengan data responden.

## Vertical Slice 20: Operations Health & Maintenance

- **Probes publik**: `GET /up` (tetap), `GET /livez` → `200 text/plain "ok\n"`, `GET /readyz` & `GET /healthz` → `200 "ready\n"` atau `503 {"status":"maintenance_or_unavailable"}` + `Retry-After: 30` saat maintenance, atau `503 {"status":"unavailable","checks":{database,storage}}` bila DB/storage gagal. `GET /api/v1/health` → JSON `{status, timestamp, version, uptime_seconds, checks}` (503 bila degraded).
- **Metrics**: `GET /metrics` teks Prometheus (`nuralink_build_info`, `nuralink_uptime_seconds`, gauge maintenance, antrean email/job). Di produksi wajib `Authorization: Bearer <METRICS_TOKEN>`; token kosong/salah → `401 text/plain` + `WWW-Authenticate: Bearer realm="metrics"`; perbandingan constant-time.
- **System health**: `GET /api/v1/system-health` (Bearer, izin `settings`) → status `healthy`/`degraded`, komponen database/storage/mail/maintenance (`ok`/`degraded`/`unavailable`/`not_configured`), antrean `email_outbox` + `jobs`, versi, uptime, waktu observasi; ditampilkan di Settings → Health (read-only + tombol Segarkan).
- **Maintenance mode**: tabel `maintenance_states` (migrasi 100; scope `workspace`/`server`, status `off`/`active`, message, revision, updated_by). API `GET /api/v1/maintenance`, `POST /api/v1/maintenance/{enter|exit}`, publik `GET /api/v1/public/maintenance`; web `GET /settings/maintenance`, `POST /settings/maintenance/enter|exit`. Enter butuh `acknowledge_write_pause=true`, pesan default `"Scheduled maintenance. Please try again later."` (maks 240 byte, tanpa `<`/`>`/control char), optimistic revision (konflik → `409 MAINTENANCE_CONFLICT`), scope workspace boleh admin/super_admin, scope server hanya super_admin, audit `maintenance_entered`/`maintenance_exited`. Exit idempoten saat sudah off.
- **Write gate global**: middleware memblokir POST/PUT/PATCH/DELETE non-exempt saat maintenance aktif (server atau workspace mana pun) dengan `503 MAINTENANCE_ACTIVE` + `Retry-After: 30`; kegagalan cek status → `503 MAINTENANCE_UNAVAILABLE`. GET/HEAD/OPTIONS serta path login/logout/forgot/reset/auth, maintenance, probe, health, metrics, `/api/v1/public/maintenance` dikecualikan.
- **Belum termasuk slice ini**: riwayat/acknowledge incident kesehatan, status `scheduled`/`draining`, probe worker heartbeat/antrean stale, kapasitas disk & cleanup metrics, banner halaman publik saat maintenance, serta isolasi write-gate per workspace (saat ini maintenance workspace mana pun memblokir semua write).

## Vertical Slice 21: Workspace Backup & Restore (JSON)

- **Akses**: hanya `super_admin` untuk export, preview, dan restore (API Bearer & web session); role lain 403. File backup JSON (`schema_version: 1`) berisi fitur workspace, message templates, document settings, projects, datasets + versions + rows, option lists, assets (page/link) + drafts + published versions, submissions, document templates, issued documents, dan registry sample items.
- **Tidak diekspor/diubah**: pengguna, password, membership, role/permission, token API, sesi, audit events, library assets/file, undangan, email outbox, maintenance states, traffic events, export jobs, nama/slug/timezone/default role workspace, Google OAuth config; workspace lain tidak tersentuh. `project_memberships`/traffic/export untuk aset yang dipulihkan dipertahankan dalam transaksi.
- **API/Web**: `GET /api/v1/workspace/backups/export` & `GET /settings/backup/export` (attachment `nuralink-backup-{slug}-{timestamp}.json`, no-store), `POST /api/v1/workspace/backups/preview` (validasi + ringkasan + warnings), `POST /api/v1/workspace/backups/restore` & `POST /settings/backup/restore` (wajib `acknowledge: true` + frasa persis `RESTORE WORKSPACE`; salah → 422 field `acknowledge`/`phrase`), `GET /settings/backup` tab Backup di Settings.
- **Keamanan restore**: validasi penuh struktur/referensi/duplikat sebelum transaksi; transaksi `FOR UPDATE` workspace, hapus konten lama urut FK, reinsert dengan ID dipertahankan, referensi user divalidasi dan fallback ke super_admin yang memulihkan, konflik slug aktif/receipt lintas workspace ditolak dan rollback utuh, batas arsip 5 MiB (body route 8 MB), audit `backup_exported`/`backup_restored`.
- **Frontend**: tab Backup dengan unduh JSON, pilih file + preview ringkasan 8 hitungan, peringatan penggantian konten, checkbox + frasa konfirmasi, error per-field, read-only untuk non-super_admin.
- **Belum termasuk slice ini**: enkripsi archive dengan password, signature/manifest provider, backup seluruh server (multi-workspace/users), file binary library, serta penjadwalan backup otomatis.

## Vertical Slice 22: Microsites (Editor, Publish, Public Page)

- **Model**: migrasi 101 `microsites`, `microsite_drafts`, `microsite_published_versions` (versi berversi + unique partial index slug aktif `uq_microsite_published_active_slug`, soft delete); konten JSON tervalidasi ketat: profil (`display_name`, `headline`, `bio`, `avatar_url`, `email`, `phone`, `location`), tema (`accent` `#RRGGBB`, `style` `minimal|warm|bold`), maks 20 blok unik dari 6 tipe: `hero`, `text`, `links` (maks 20 item), `contact`, `stats` (maks 12), `faq` (maks 20); URL wajib http/https, tolak field/tipe tak dikenal, batas panjang per field, default/canonicalization.
- **Izin & alur**: mirror Pages — abilities `create`/`edit`/`publish`, project access, `content_editor` hanya boleh mengubah miliknya, feature gate `microsites`, draft optimistik (`expected_revision`, konflik `REVISION_CONFLICT`), publish slug valid 3–64 + supersede versi lama + konflik slug → error field `slug`, deactivate → `Inactive`, audit `microsite_created`/`microsite_updated`/`microsite_published`/`microsite_deactivated`.
- **API Bearer + Web**: `GET/POST /api/v1/microsites`, `GET /api/v1/microsites/{id}`, `PUT .../draft`, `POST .../publish`, `POST .../deactivate`; publik `GET /api/v1/public/microsites/{slug}` (rate limit 120/menit per IP+slug, `MICROSITE_NOT_FOUND` 404, no-store). Web `/microsites` (Inertia `Microsites/Index` props `{microsites, selected, projects, abilities}`), `/microsites/{id}`, `POST /microsites`, `PUT /microsites/{id}/draft`, `POST /microsites/{id}/publish|deactivate`, publik `/m/{slug}` (Inertia `Microsites/Public`, fetch API publik).
- **Frontend**: navigasi **Microsites**, katalog + filter status/proyek/search, form buat, editor profil/tema/block builder (urut naik/turun, tambah/hapus item, validasi klien + error server per-field), tombol simpan draf/terbitkan/nonaktifkan/lihat halaman, halaman publik bertema (hero, teks, tautan, kontak, statistik, FAQ `<details>`, kontras aksara aman, link `noopener noreferrer`), desain Apple HIG responsif.
- **Belum termasuk slice ini**: layout gallery/presets lanjutan, block maps/embed HTML/iframe sandbox, media library upload untuk microsite (hanya URL), analytics microsite, domain kustom, dan dukungan multi-bahasa.

## Vertical Slice 23: Automatic Notifications (Email Triggers)

- **Pengaturan workspace**: tabel `workspace_notification_settings` (migrasi 102) menyimpan `officer_notifications_enabled`, `respondent_receipt_enabled`, `review_notifications_enabled` (default nonaktif) dan `officer_recipients` (opsional, CSV email; dinormalisasi lowercase, dedupe, maks 50, validasi email). API `GET/PUT /api/v1/workspace/notification-settings` (Bearer, izin `settings`), web `POST /settings/email/notifications` + prop `notification_settings` di Settings, UI bagian **Notifikasi otomatis** di tab Email (3 toggle, input penerima, simpan, read-only non-manager), audit `notification_settings_updated`.
- **Trigger submission baru**: best-effort (tidak pernah menggagalkan submit) setelah insert sukses:
  - `officer_notifications_enabled` → email ke `officer_recipients` atau fallback semua member aktif role `super_admin`/`admin` (maks 20), purpose `officer_notification`, template workspace `officer_notification` (fallback stok), nilai `form_title`, `receipt_number`, `submitted_at`, `status=Pending`, `response_details` (label: nilai; item sensitif `[REDACTED]`, PIN `••••••`, kosong `-`), `response_url` `/responses?asset=...&submission=...`.
  - `respondent_receipt_enabled` + jawaban field email valid → email tanda terima ke responden, purpose `respondent_receipt`, template `respondent_receipt`, `verify_url` `/p/{slug}?receipt=...`.
- **Trigger review**: `review_notifications_enabled` + aksi `approve`/`reject` sukses → email ke responden (purpose `review_decision`, subjek `Update pengajuan: {form_title} (#{receipt_number})`, status Disetujui/Ditolak + alasan untuk reject + tautan pengajuan); aksi `start`/`reopen` tidak mengirim. Semua email lewat outbox + job queue yang sudah ada, tercatat di daftar Email Outbox.
- **Tambahan**: query `/responses` menerima alias `asset` selain `page` agar tautan email berfungsi; `message_templates::templates_for_workspace` dipakai untuk fallback stok; test flaky `document_issuance_view` diperbaiki dengan memindahkan `travel_to` sebelum submit pertama.
- **Belum termasuk**: kanal Telegram/WhatsApp, notifikasi ke petugas saat review, preferensi per halaman, retry manual outbox, dan pengiriman nyata tanpa konfigurasi `MAIL_MAILER=resend` + `RESEND_API_KEY`.

## Vertical Slice 24: Reports Async Worker & Working ZIP Export

- **Export async**: `POST /api/v1/assets/{asset}/exports` & web `POST /reports/exports` kini mengantrekan `ProcessExportJob` (framework queue) setelah insert; dengan `QUEUE_CONNECTION=sync` (test) job berjalan inline, di produksi worker `queue:work` memproses status `queued`→`processing`→`completed`/`failed`. `process_export_job` idempoten (klaim atomik hanya untuk status queued/processing, job terminal/missing di-skip); jika dispatch gagal baris ditandai failed. Batas antrean per requester/workspace/global tetap berlaku.
- **ZIP berfungsi**: format `zip` tidak lagi selalu gagal; menghasilkan arsip ZIP valid (stored) berisi `manifest.json` (schema v1, metadata asset, filter, row_count, daftar field), `submissions.csv` (format & sanitasi identik export CSV), `submissions.json` (bentuk sama direct JSON, redaksi PIN/sensitive sesuai izin `include_sensitive`), dan `README.txt`. Filter status/tanggal & batas baris/cell/ukuran berlaku sama seperti format lain; submission kosong tetap menghasilkan ZIP valid (`row_count: 0`).
- **Test**: test lama ZIP failed diperbarui; ditambah test antrean database (`queued` + payload `jobs` lalu diproses) dan test isi/redaksi ZIP; total 499 test (sebelum Slice 25).
- **Belum termasuk**: lampiran file submission di dalam ZIP (modul lampiran belum ada), lease/recovery worker export, cleanup artefak kedaluwarsa otomatis, dan dashboard/query analytics.

## Vertical Slice 25: Notification Channels (Telegram & WhatsApp)

- **Pengaturan kanal**: migrasi 103 menambah kolom kanal di `workspace_notification_settings` (`telegram_enabled`, `telegram_chat_id`, `telegram_message_thread_id`, `telegram_bot_token_enc`; `whatsapp_enabled`, `whatsapp_gateway_url`, `whatsapp_target`, `whatsapp_api_key_enc`). Bot token & API key dienkripsi `laravel::crypt`, write-only (DTO hanya `*_set`), kosong/omitted mempertahankan secret lama. Validasi: Telegram butuh token + chat id (≤128, angka/`-`/`@username`), thread id opsional > 0; WhatsApp butuh URL gateway `https://` publik (anti-SSRF: tolak localhost/`.local`/`.internal`/IP privat/link-local/userinfo/query/fragment, ≤1000) + target ≤128, API key opsional. Audit hanya menyimpan boolean kanal + `recipient_count`.
- **Pengiriman**: helper `send_telegram` (POST `https://api.telegram.org/bot{token}/sendMessage`, JSON `chat_id`, `text`, `parse_mode=HTML`, `disable_web_page_preview=true`, `message_thread_id` bila ada; timeout 10s) dan `send_whatsapp` (POST gateway JSON `target`/`phone`/`message`/`text`, header `Authorization: Bearer` + `X-API-Key` bila API key diisi; timeout 10s). Kegagalan → `502 CHANNEL_DELIVERY_FAILED` dengan body ≤512 karakter dan redaksi secret; konfigurasi hilang → `422`.
- **Endpoint tes**: API `POST /api/v1/workspace/notification-channels/test` dan web `POST /settings/email/channels/test` (`{channel: "telegram" | "whatsapp"}`), izin `settings`; UI Settings → Email: form kanal Telegram/WhatsApp di kartu Notifikasi otomatis, kartu **Tes kanal** (tombol Tes Telegram/WhatsApp), ringkasan read-only non-manager.
- **Alert submission**: saat pengajuan baru, bila kanal aktif & terkonfigurasi, `SendChannelAlertJob` (queue, best-effort tanpa retry) mengirim alert Telegram (HTML) dan WhatsApp (teks) berisi judul formulir, nomor receipt, waktu, detail jawaban dengan redaksi sensitif `[REDACTED]` / PIN `••••••`, maks 15 baris, nilai >150 karakter dipotong; kegagalan kanal tidak pernah menggagalkan submit. Email outbox tetap berjalan.
- **Test**: `notification_channels` 15 test (validasi, enkripsi, retensi secret, endpoint tes dengan HTTP fake, alert submission + redaksi + ketahanan satu kanal gagal, antrean database); total 514 test.
- **Belum termasuk**: notifikasi ke petugas saat review, retry manual outbox, template WhatsApp/Telegram khusus per grup pesan (format alert bawaan), rate limit endpoint tes, dan pengiriman email nyata tanpa `MAIL_MAILER=resend` + `RESEND_API_KEY`.

## Vertical Slice 26: Check-in & Receipts (Verifikasi Publik, PIN Petugas, Revoke Tiket)

- **Verifikasi publik**: `GET /api/v1/public/pages/{slug}/receipts/{receipt}` → `{receipt: ...}` dan `GET /api/v1/public/pages/{slug}/tickets/{token}` → `{ticket: ...}` (200 berisi `status_label`, `status_category`, `receipt_number`, `asset_title`, `slug`, `version`, `status`, `submitted_at`; tanpa jawaban/token/submission ID). Halaman publik/tiket tidak dikenal, halaman tidak aktif, submission dianonimkan, atau tiket dicabut → `404 RECEIPT_NOT_FOUND` / `404 TICKET_NOT_FOUND`. UI halaman publik punya kartu **Verifikasi receipt & tiket** (tab Receipt/Tiket).
- **Pengaturan tiket & PIN**: page settings menyimpan `checkin_pin_hash` (hash `laravel::hash`, write-only, 4–6 digit ASCII) dan `pin_expires` (RFC3339; `null`/kosong menghapus). DTO hanya `checkin_pin_set` + `pin_expires`; hash/PIN tidak pernah bocor ke respons publik. UI Page editor bagian **Tiket & check-in** dengan input PIN write-only + expiry `datetime-local`.
- **Check-in operator**: migrasi 104 menambah `submissions.ticket_hash` (SHA-256 hex, backfill data lama, index), `checked_in_at`, `ticket_revoked_at`. API `POST /api/v1/assets/{asset}/tickets/checkin` (`{pin, ticket_token}`) dan `POST /api/v1/assets/{asset}/submissions/{submission}/checkin` (`{pin, ticket_token?}`), izin `checkin`, gate fitur `pages` + `checkin`, status aset Published + tiket aktif pada snapshot published & draft, rate limit 30 percobaan/menit per user+IP (`429 RATE_LIMITED` + `Retry-After: 60`; limiter gagal `503 RATE_LIMIT_UNAVAILABLE` + `Retry-After: 15`), resolusi token sebelum PIN, event beda → `409 TICKET_EVENT_MISMATCH` (+ `actual_asset_id`, `event_title` hanya bila proyek lain dapat diakses), PIN invalid/expired (expiry harus strictly after now) → `403 CHECKIN_PIN_INVALID`, snapshot asli tanpa tiket → `409 TICKET_POLICY_UNAVAILABLE`, eligibility `approved` atau (`pending` bila snapshot asli `approval=false`) → `409 NOT_APPROVED`, update atomik `checked_in_at` (duplikat `409 ALREADY_CHECKED_IN`, tiket dicabut `410 TICKET_REVOKED`, tidak ditemukan `404 NOT_FOUND`). Audit best-effort `checkin_completed`.
- **Revoke tiket**: API `POST /api/v1/assets/{asset}/submissions/{submission}/ticket/revoke` + web `POST /responses/{asset}/{submission}/ticket/revoke`, butuh `responses` + `approve` + akses proyek; revoke pertama `{success:true, revoked:true}`, ulangi `409 TICKET_REVOKED`. UI Responses menampilkan badge "Sudah check-in"/"Tiket dicabut"/"Tiket aktif" + timestamp dan aksi **Cabut tiket** dengan konfirmasi inline.
- **Web check-in**: `GET /check-in` (Inertia `CheckIn/Index`, props `events`, `can_checkin`, `initial_asset_id`) + `POST /check-in` (`{asset_id, reference, pin}`, reference UUID = submission atau token `tt_...`), toast `"Check-in berhasil."`; nav "Check-in" muncul untuk izin `checkin`.
- **Test**: `checkin_receipts` 11 test (helper policy, settings PIN/hash, verifikasi publik tanpa bocor, check-in token/submission, approval required, mismatch event + penyembunyian judul, policy unavailable, revoke + permission, feature gate, rate limit, route web); total 525 test, 42 migrasi.
- **Belum termasuk**: timeline event submission khusus (memakai audit best-effort), scanner QR kamera/barcode di layar check-in, kode `tracking_token`, dan aturan kapasitas/kuota event.

## Vertical Slice 27: Response Insights / Analytics Overview

- **API**: `GET /api/v1/response-overview?project_id=&days=&timezone=` (Bearer/session, izin `responses`) mengembalikan `{ total_responses, actionable_pending, page_counts, page_pending_counts, time_series, data_as_of, timezone }`. `project_id` invalid/tidak dapat diakses → `400 INVALID_PROJECT`; `days` hanya `7`/`30`/`90` (hilang/tidak parsable → 30, angka lain mis. 8 → `503 OVERVIEW_UNAVAILABLE`); timezone IANA invalid → `503 OVERVIEW_UNAVAILABLE`; tanpa izin → `403 FORBIDDEN`; tanpa auth → `401 UNAUTHORIZED`.
- **Logika**: project non-archived dalam scope (admin/super_admin semua, lainnya hanya `assigned_project_ids`), halaman non-deleted dengan fitur `pages` aktif; `page_counts`/`page_pending_counts` memuat semua halaman termasuk nol respons; pending dihitung hanya bila status pending, `approval=true` di draft DAN snapshot published aktif, fitur `pages` aktif; `actionable_pending`/pending hanya terekspos untuk `approve`/`super_admin`; submission `is_sample=true` dieksklusi dari counts/pending/series. Time series sepanjang `2 × days` hari berakhir hari ini di timezone requested: respons per tanggal dari `submissions.created_at`, views/clicks dari `traffic_events` tautan dalam scope (event sample `source='sample'` diabaikan).
- **Web/UI**: `GET /analytics` (Inertia `Analytics/Index`, props `overview`, `projects`, `filters`, `page_summaries`, `error`) dengan filter proyek/periode/timezone via `router.get`; halaman Apple HIG: kartu ringkasan, grafik aktivitas SVG responsif (bar respons + klik, scrub pointer/keyboard, aria-label, tooltip), tabel ringkasan halaman bertautan ke `/responses?asset=...`; invalid filter menampilkan error banner `role="alert"` dengan overview kosong; nav **Analytics** tampil untuk izin `responses`.
- **Test**: `response_insights` 6 test (401/403, 400 invalid project, 503 days/timezone, default 30, permission approve, scoping proyek, zero-response page, approval draft+published, sample exclusion, time series panjang & konversi timezone, klik traffic events, halaman web). Total 531 test, 42 migrasi.
- **Belum termasuk**: page/microsite view events harian (views saat ini dari `traffic_events` tautan), dashboard widget kustom/privat, response query engine versi lanjutan, perbandingan/insight per pertanyaan lengkap, dan export laporan bersama.

## Vertical Slice 28: Operations Job Center

- **API**: `GET /api/v1/operation-jobs` (filter `kind=export|email|suite`, `status`, `project_id` UUID atau nol, `from`/`until` RFC3339, `cursor` base64 URL-safe JSON `{at,kind,id}` maks 512 byte, `limit` 1..50 default 25) mengembalikan `{items: JobDto[], next_cursor?, sheets_jobs_available: false}`, `GET /api/v1/operation-jobs/{kind}/{id}` detail, `POST /api/v1/operation-jobs/{kind}/{id}/{action}` (`cancel`/`retry`) body `{expected_updated_at, confirm_duplicate_delivery?}`. Filter/ID/JSON invalid → `400 INVALID_INPUT`; tanpa izin monitor (`create`/`export`/`settings`) → `403`; job tidak terlihat → `404 NOT_FOUND`; optimistic lock timestamp salah → `409 JOB_CONFLICT`; retry email `delivery_unknown` tanpa konfirmasi → `422 DUPLICATE_DELIVERY_RISK`; rate limit aksi 30/user/menit → `429 RATE_LIMITED` + `Retry-After: 60`.
- **Visibilitas & aksi**: export job hanya terlihat oleh pemilik (`requester_id`) dengan izin `export` + akses proyek, atau admin/super_admin; aset terhapus/proyek archived disembunyikan. Aksi export hanya untuk pemilik: `cancel` saat queued/processing, `retry` saat failed (reset error, expiry +24 jam, dispatch `ProcessExportJob`; hasil akhir mengikuti queue). Email job hanya admin/super_admin: `cancel` saat pending/delivery_unknown, `retry` saat failed/delivery_unknown (reset attempts/error/sent_at, dispatch `SendOutboxEmailJob`). DTO tidak pernah memuat recipient/subject/body/last_error; `status` filter mendukung alias (`running`→`processing`, `succeeded`→`completed`/`sent`, `queued`/`processing`→`pending` untuk email). Logika pengiriman email sekarang no-op bila status bukan `pending` (aman terhadap cancel).
- **Web/UI**: `GET /operations` (Inertia `Operations/Index`, props `{jobs, filters, error}`), `POST /operations/jobs/{kind}/{id}/{action}` dengan flash toast `"Job dibatalkan."` / `"Job dijadwalkan ulang."` dan error Inertia `general` berbahasa Indonesia; halaman Apple HIG dengan filter jenis/status, ringkasan, tabel desktop/kartu mobile, badge status berlabel, dialog konfirmasi (`alertdialog`, focus trap), checkbox konfirmasi pengiriman ganda, pagination "Muat lebih banyak" (append + dedupe), "Muat ulang", nav **Operations** untuk izin `create`/`export`/`settings`.
- **Test**: `job_center` 8 test (validasi filter & cursor lintas jenis, visibilitas export & aksi owner/optimistic lock/cancel/retry + audit, email admin-only & privat & retry/cancel, rate limit 429, web Inertia/pages/flash/error); total 539 test, 42 migrasi.
- **Belum termasuk**: job suite (tidak ada di aplikasi ini), endpoint `POST /api/v1/operation-jobs/email-test` khusus (tetap memakai endpoint test email Settings), kolom expiry/delivery-authorization pada `email_outbox`, `request_id` audit, dan polling otomatis di UI (tersedia tombol muat ulang).

## Vertical Slice 29: Reports Sharing (Laporan Bersama)

- **Pengaturan halaman**: `shared_report` di page settings (`enabled`, `id_scoped`, `protected` + password ter-hash write-only, `start_at`/`end_at` RFC3339, `visible_fields`, `allow_export`); DTO hanya `password_set`, hash tidak pernah diekspos; validasi field `shared_report` (password wajib saat protected, field terlihat harus valid & unik, jadwal valid, start ≤ end); menonaktifkan protected menghapus hash.
- **API publik**: `GET /api/v1/public/reports/{slug}/meta` (metadata tanpa password/record/metrik), `GET /api/v1/public/reports/{slug}` (query `password`/`grant`, header `X-Report-Grant` fallback), `POST .../unlock` (`{password, grant?, identity?}`; identity + grant kosong menerbitkan grant 15 menit untuk satu submission berdasarkan field label "employee id"/"student id"), `POST .../export` (`csv|xlsx|pdf`, `dateFrom`/`dateTo`). Gate: `404 REPORT_DISABLED`, `403 SCHEDULE_RESTRICTED` (end inklusif), `401 PASSWORD_REQUIRED`/`INVALID_PASSWORD`/`INVALID_REPORT_IDENTITY`, `403 GRANT_REQUIRED`/`GRANT_INVALID` (hash SHA-256, belum revoked, belum expiry, cocok workspace/project/asset/submission), rate limit 10 percobaan password/menit per IP via framework rate limiter (`429 RATE_LIMITED`, cache gagal `503 SERVICE_UNAVAILABLE`), `Cache-Control: private, no-store` pada semua respons sukses & error publik.
- **Proyeksi**: submit rejected & status unknown saat approval aktif dilewati; jawaban sensitif/PIN historis (snapshot versi submission) + field sensitif/PIN saat ini selalu dihapus; `visible_fields` order dipakai atau semua field non-konten/non-sensitif/non-PIN; record `{id: 8 char UUID, receipt, submitted_at, answers}`; metrik per field (`total_answers`, `option_counts` untuk choice/dropdown/checkboxes, `rating_average` 1 desimal untuk rating/number).
- **Grant staff**: `POST /api/v1/assets/{asset}/reports/grants` (`{submissionId, expiresInMinutes?}`, izin `responses`, butuh laporan published enabled ID-scoped → `409 REPORT_NOT_PUBLISHED`, submission tidak eligible → `403 GRANT_INVALID`, TTL default 15 menit, ≤0 → 15, cap 24 jam; token 32 byte acak URL-safe base64, hanya SHA-256 yang disimpan, respons 201 `{token, grant}`), `DELETE /api/v1/assets/{asset}/reports/grants/{grant_id}` → 204 (revoked_at diisi; grant revoked → publik `GRANT_INVALID`). Audit best-effort `report_grant_created`/`report_grant_revoked`.
- **Ekspor publik**: reuse builder laporan existing (CSV dengan kolom Receipt Number/Submission Date/Status + label field & sanitasi; XLSX multi-sheet standar; PDF builder existing) dibatasi record terfilter tanggal; filename `{slug}-shared-report.{ext}`, `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff`, `Content-Length`, `Cache-Control: private, no-store`; `allow_export=false` → `403 EXPORT_DISABLED`; format lain → `400 UNSUPPORTED_FORMAT`; tanggal invalid → `400 INVALID_DATE`.
- **Web/UI**: halaman publik `/shared-report/{slug}` (Inertia `SharedReport/Public`, guest) dengan fetch meta/data, form password/identitas/token akses, ringkasan metrik + tabel record responsif, tombol unduh CSV/XLSX/PDF; Page settings bagian **Laporan bersama** (toggle, password write-only + badge, jadwal `datetime-local`, pilihan field terlihat, preview URL). Migrasi 105 `report_grants`; dependency baru `getrandom` (sudah transitive) untuk token acak.
- **Test**: `reports_sharing` 10 test (settings/validasi/redaksi, meta & proyeksi + metrik, password/schedule/rate limit, grant & identity unlock/expiry, staff create/revoke, ekspor CSV/XLSX/PDF & filter tanggal/error, route web publik); total 549 test, 43 migrasi.
- **Belum termasuk**: UI staff untuk menerbitkan/mencabut grant per record (API sudah tersedia), endpoint daftar grant, shared report builder drag-and-drop/komposisi laporan lanjutan, dan signing/QR pada link publik.

## Vertical Slice 30: Google Visitor Sessions (Halaman Publik)

- **Pengaturan halaman**: `require_ui_sign_in: bool` (default false) + `google_allowed_domains: Option<String>` (CSV domain lowercase/`*`, maks 20 entri & 1000 karakter; `null`/string kosong menghapus, omitted mempertahankan). Validasi field `google_allowed_domains`; domain halaman meng-override domain Google workspace (fallback `google_auth_allowed_domain` lalu `ui.ac.id`), mendukung `*`, daftar domain, dan aturan konsumen `gmail.com`/`hd` existing. UI bagian **Akses pengunjung** di Page settings.
- **Sesi visitor**: migrasi 106 `visitor_sessions` (`token_hash` SHA-256 unik, `google_sub`, `email`, `name`, `hosted_domain`, `expires_at`, `created_at`, `last_seen_at`; index workspace/email/expiry). Token 32 byte acak base64url (≈43 char), cookie `nuralink_visitor` HttpOnly SameSite=Lax Path=/ Max-Age=43200 (12 jam absolut, `Secure` saat HTTPS/request aman; dikecualikan dari enkripsi cookie framework karena token opaque divalidasi server-side). Sesi divalidasi ulang terhadap workspace & kebijakan domain halaman saat ini; expired/workspace salah/domain berubah → tidak valid.
- **OAuth visitor**: `GET /auth/google/visitor/redirect?slug=&next=` (rate limit 20/menit/IP) menyimpan pending `{workspace_id, slug, next}` di session (sanitasi `next` hanya path lokal single-slash tanpa scheme/backslash/control/`..`/whitespace), memakai kredensial OAuth Google workspace (`feature googleSignIn` aktif + credentials terdekripsi; tanpa fallback env), redirect ke Google; `GET /auth/google/visitor/callback` (rate limit 20/menit/IP) memverifikasi state/profil Google (verified email, `hd`), mengecek kebijakan domain, membuat sesi + cookie, redirect ke `next`/`/p/{slug}`; error diarahkan ke `/p/{slug}?visitor_error=...` (`access_denied`, `invalid_state`, `provider_error`, `google_unavailable`, `domain_rejected`, `unavailable`; slug invalid → `/login?visitor_error=invalid_page`). `social::fake()` dipakai di test untuk alur penuh.
- **Gate halaman publik**: `GET /api/v1/public/pages/{slug}` mengembalikan `require_ui_sign_in`, `visitor_signed_in`, `visitor_email?`, `visitor_sign_in_configured`; bila wajib dan belum masuk → `fields: null` (metadata tetap tampil); `POST unlock` & `POST submit` tanpa sesi valid → `403 VISITOR_SIGN_IN_REQUIRED` ("Sign in with Google to continue."); dengan cookie sesi valid → field tersedia, submit/unlock berhasil (kombinasi password + visitor didukung). Halaman non-gated tidak berubah; `visitor_sign_in_configured=false` bila Google belum siap.
- **UI publik**: kartu gate **"Masuk dengan Google diperlukan"** dengan tombol redirect OAuth (disabled + peringatan bila Google belum dikonfigurasi), banner `visitor_error` berbahasa Indonesia (query dibersihkan), chip **"Masuk sebagai {email}"**, fetch halaman/unlock/submit same-origin agar cookie terkirim, penanganan `VISITOR_SIGN_IN_REQUIRED` dengan pesan sesi berakhir + refetch gate.
- **Test**: `visitor_sessions` 12 test (validasi/normalisasi/clear `null`/string kosong/retensi omitted, redaksi DTO publik, gate hide/403, cookie submit/unlock + kombinasi protected, domain override/fallback/`*`/gmail exemption/cross-workspace, expiry boundary & revoke, redirect error path + URL authorize Google, alur callback penuh dengan `social::fake()` + cookie/session/DB + replay rejection, callback ditolak/domain salah/email unverified/next tidak aman). Total 561 test, 44 migrasi.
- **Belum termasuk**: gate visitor untuk microsite, refresh `last_seen_at`/idle timeout, logout visitor eksplisit, auto-create/link akun Google operator, refresh token Google, dan pembatasan endpoint verifikasi receipt/tiket publik dengan sesi visitor.

## Vertical Slice 31: Governance Recycle Bin (Trash, Restore, Purge, Retensi)

- **Skema**: migrasi 107 menambah `assets.deleted_by` + `assets.purge_after`, kolom `deleted_at`/`deleted_by`/`purge_after` pada `datasets`, dan tabel `trash_policies` (`workspace_id` PK, `auto_purge`, `retention_days` default 30, `updated_at`, `updated_by`).
- **Soft delete aset**: `DELETE /api/v1/assets/{asset}` dan `DELETE /api/v1/pages/{page}` body `{expected_revision}` (wajib ≥1; malformed → `400 INVALID_INPUT`, revisi beda → `409 REVISION_CONFLICT`). Izin `deleteOthers` atau (`owner` + `deleteOwn`) + akses proyek; set `deleted_at`, `deleted_by`, `purge_after` (sesuai policy), slug tetap di baris (direservasi), publik tidak bisa mengakses (query publik memfilter `deleted_at IS NULL`), audit `asset_trashed`. Archive dataset (`DELETE /api/v1/datasets/{id}`) kini juga mengisi `deleted_at`/`deleted_by`/`purge_after` sambil tetap `archived=true`.
- **Trash API**: `GET /api/v1/trash?project_id=&cursor=` (izin `deleteOwn`/`deleteOthers`/super_admin; scope kepemilikan & proyek; urut `(deleted_at, id)` DESC; halaman 25 + `next_cursor` base64url JSON `{at,id}` maks 512 byte; item memuat `type`, `slug`, `revision`, `deleted_at`, `deleted_by`, `purge_after`, `responses` (jumlah submission), `attachments:0`, `can_restore`, `can_purge`); `PUT /api/v1/trash/policy` super_admin saja — `retention_days` 7..365, `auto_purge=true` wajib `acknowledge_permanent_deletion=true`, menulis ulang `purge_after` semua aset/dataset terhapus (atau null saat dimatikan), audit `trash_policy_updated`; `POST /api/v1/trash/{id}/{action}` (`restore`/`purge` body `{expected_revision, acknowledge_permanent_deletion?, confirmation_phrase?}`): restore butuh edit + fitur tipe aset aktif + proyek tidak archived + aturan `content_editor` harus owner + izin kelola → status `Inactive`, revision +1, draft revision +1 + `updated_by`, clear deleted fields, audit `asset_restored`; purge butuh super_admin + ack true + frasa persis `DELETE PERMANENTLY` + revisi cocok, hapus permanen (cascade submission) + audit `asset_purged`, idempoten bila audit purge sudah ada.
- **Governance API**: `GET /api/v1/governance/recycle-bin?module=&project_id=&cursor=` (izin `deleteOwn`/`deleteOthers`/`master`; module `pages`/`links`/`masters`/`all`; item aset + dataset `origin_module:masters`; cursor base64url `{timestamp}|{uuid}` maks 512 byte; halaman 50 + `next_cursor`; `total_count`; `policy`, `can_manage_policy`, `can_purge` super_admin; field `project_name`/`project_color`/`deleted_by_name`/`deleted_name`/`child_count`; `microsite` belum didukung karena tabel terpisah); `POST /api/v1/governance/recycle-bin/{module}/{id}/restore` (aset cocok tipe + fitur + edit + izin kelola + owner untuk `content_editor`; dataset butuh `master`; proyek tidak archived; status Inactive/revision draft +1; dataset clear deleted + `archived=false`; audit `recycle_item_restored`); `POST /api/v1/governance/recycle-bin/{module}/{id}/purge` super_admin + frasa governance persis `PERMANENT DELETE` (salah frasa → `400 PHRASE_MISMATCH`), menghapus aset/dataset + audit `recycle_item_purged`, idempoten.
- **Web/UI**: `GET /recycle-bin` (Inertia `Trash/Index`, props `items`, `next_cursor`, `policy`, `can_manage_policy`, `total_count`, `filters`, `projects`, `error`), `POST /recycle-bin/{module}/{id}/restore`, `POST /recycle-bin/{module}/{id}/purge`, `POST /trash/policy` dengan flash toast & error `general`; `DELETE /pages/{page}` dari Pages dengan konfirmasi. Halaman Apple HIG: filter modul (`Semua`/`Pages`/`Links`/`Masters`) + proyek, kartu kebijakan retensi (editable super_admin: switch auto purge, input 7–365, checkbox acknowledgment, simpan), daftar item tabel/kartu mobile (badge modul, proyek, waktu hapus + aktor, purge setelah, dampak `child_count`), dialog konfirmasi pulihkan, dialog hapus permanen dengan input frasa `PERMANENT DELETE`, pagination muat lebih banyak (append+dedupe), tombol **Hapus halaman** di PageEditor untuk pemilik/`deleteOthers` (`lib/access.ts canDeleteAsset`), nav **Recycle Bin** untuk izin `deleteOwn`/`deleteOthers`/`master`, komponen `ConfirmDialog` reusable (focus trap, Escape/backdrop, busy/error).
- **Test**: `governance_recycle_bin` 6 test (validasi policy + rewrite `purge_after` aset/dataset, soft delete permission/revisi/publik/audit, trash list visibility/filter/cursor/policy default, restore/purge + idempotensi + gate fitur/proyek archived, governance list module/filter/pagination/restore/purge dataset & aset + frasa, web `/recycle-bin` + `/trash/policy` + restore/purge + `DELETE /pages`); total 567 test, 45 migrasi.
- **Belum termasuk**: item microsite di recycle bin (tabel `microsites` terpisah belum punya soft delete/kolom deleted_by/purge_after), background sweep auto-purge terjadwal (policy & `purge_after` sudah dihitung tapi belum ada scheduler pembersih), pembersihan file/media upload terkait saat purge, endpoint daftar policy terpisah (policy dikirim di list trash/recycle-bin), dan `deleted_name` saat ini berisi nama penghapus (sama dengan `deleted_by_name`).

## Vertical Slice 32: Sample Responses Purge (Flagged `is_sample`)

- **API**: `GET /api/v1/workspace/sample-responses/stats` (izin `responses`) → `{ sample_count, can_purge }` (menghitung submission workspace dengan `is_sample=true`); `POST /api/v1/workspace/sample-responses/purge` (izin `settings`) menghapus hanya submission `is_sample=true` dan `traffic_events` sample (`source='sample'` atau `ip_hash` prefix `sample-data-traffic:`) dalam workspace aktif, mengurangi `assets.views` per aset terdampak dengan batas minimum 0, mencatat audit `sample_responses_purged`, dan mengembalikan `{ purged, message: "{purged} sample responses successfully purged" }` (idempoten; `purged: 0` bila tidak ada). Data submission/traffic nyata dan workspace lain tidak tersentuh; registry sample data tetap dapat dihapus aman setelahnya.
- **Test**: `sample_responses` 2 test (auth/permission `responses` vs `settings`, purge hanya baris sample + traffic sample, real submission/traffic tetap ada, decrement views clamp 0, idempotensi, audit, hapus sample data setelah purge); total 569 test, 45 migrasi.
- **Belum termasuk**: sample workspace terpisah (open/return/refresh/delete workspace sampel + read-only middleware + banner) dan endpoint UI khusus purge respons sample (API sudah tersedia; UI Settings → Data Sample tetap menghapus seluruh sample data terdaftar).

## UI / Design System (Apple HIG)

- **Referensi**: Apple Human Interface Guidelines (`https://developer.apple.com/design/human-interface-guidelines/`) — prinsip clarity, deference, depth; tipografi SF Pro/system stack dengan Inter fallback; palet netral `#f5f5f7`/`#1d1d1f`/`#6e6e73` + emerald `#0f7a4f` (kontras WCAG AA); permukaan `rounded-3xl` dengan hairline + soft ambient shadow; header frosted glass; tombol pill, input filled 44px, segmented tabs; modal sheet dengan backdrop blur; motion singkat yang menghormati `prefers-reduced-motion`.
- **Implementasi**: token & utility di `resources/css/app.css` (`card-surface`, `surface-inset`, `field-label`, `input-field`, `select-field`, `segmented*`, `chip`, `no-scrollbar`, shadow/animation tokens), primitives `components/ui/*`, shell `layouts/WorkspaceLayout.tsx`, dan seluruh halaman/komponen fitur (auth, publik, projects, pages, documents, library, links, master data, responses, reports, people, settings). Dokumentasi lengkap di `DESIGN_SYSTEM.md`.
- **Verifikasi**: `npm run types:check`, `npm run check` (134 file), `npm run build` lulus.

## Production Hardening

- **Security headers** global: `X-Frame-Options: SAMEORIGIN`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: strict-origin-when-cross-origin`, `Permissions-Policy: geolocation=(), microphone=(), camera=(self)`; saat `APP_DEBUG=false` ditambahkan `Content-Security-Policy` dengan nonce per-request (`script-src 'nonce-…' 'strict-dynamic'`, `frame-ancestors 'self'`, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`, `connect-src 'self'`, style/font mengizinkan `fonts.bunny.net`), dan `Strict-Transport-Security` untuk request HTTPS.
- **Trusted proxies & hosts**: set `TRUSTED_PROXIES` (IP/CIDR/`*`, dipisah koma) agar `request.ip()`, `X-Forwarded-Proto`, dan URL HTTPS dikenali di belakang reverse proxy; kosong = header forwarded diabaikan. Hanya pakai `*` bila port app tidak terekspos langsung (Compose bind `127.0.0.1`). `TRUSTED_HOSTS` (dipisah koma, selain host `APP_URL`) menambah hostname yang diizinkan `TrustHosts`, mis. hostname langsung ke server tanpa gateway depan.
- **Rate limit publik**: metadata link/halaman (GET), QR publik, redirect `/s`/`/r`, unlock/submit halaman, resolve/unlock link, accept/show undangan, dan login dibatasi per IP klien (setelah proxy tepercaya).
- **Login rate limit**: 5 percobaan/menit per kombinasi `email + IP` (framework rate limiter; `429` saat terlampaui).
- **CORS**: `/api/*` default mengizinkan semua origin untuk klien non-browser; set `CORS_ALLOWED_ORIGINS` (dipisah koma) untuk membatasi origin browser yang diizinkan.
- **Bootstrap produksi**: `db:seed production --force` (`database/seeders/production.rs`) hanya membuat role bawaan, satu workspace, dan satu `super_admin` aktif dari env `BOOTSTRAP_ADMIN_EMAIL`/`BOOTSTRAP_ADMIN_PASSWORD` (opsional `BOOTSTRAP_ADMIN_NAME`, `BOOTSTRAP_WORKSPACE_NAME`, `BOOTSTRAP_WORKSPACE_SLUG`); idempoten, tanpa workspace/proyek/user/token demo. Seeder default tetap untuk demo/staging saja. Detail di `DEPLOYMENT.md`.
- **CI runners**: 4 runner self-hosted di server 152.118.116.155 (`nuralink-feb`, `nuralink-feb-2`, `nuralink-feb-3`, `nuralink-feb-4`); job self-hosted di-skip untuk PR dari fork.
- **Deploy**: lihat `DEPLOYMENT.md`, `Dockerfile`, `docker-compose.yml`, `.env.production.example`, dan `ci/runner/` untuk self-hosted GitHub Actions runner di server `152.118.116.155`.

## Menjalankan Lokal

```powershell
# 1. PostgreSQL (port 5435, database nuralink)
docker run -d --name nuralink-postgres `
  -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=nuralink `
  -p 127.0.0.1:5435:5432 postgres:16-alpine

# 2. Lingkungan & dependency
#    Salin .env.example → .env lalu isi APP_KEY (atau: cargo run -- key:generate)
npm ci

# 3. Migrasi + data demo
cargo run -- migrate:fresh --seed

# 4. Aset frontend
npm run build

# 5. Jalankan server (http://localhost:8000)
cargo run
```

Untuk pengembangan frontend dengan hot reload: `npm run dev` (menjalankan server, queue worker, dan Vite).

### Akun & Token Demo

| Peran | Email | Password | Akses proyek |
| --- | --- | --- | --- |
| `admin` | `admin@nuralink.test` | `password` | Semua proyek workspace |
| `content_editor` | `editor@nuralink.test` | `password` | Hanya `Program Studi` |

Token API demo (admin): `nuralink-demo-token`

```powershell
curl.exe http://localhost:8000/api/v1/projects -H "Authorization: Bearer nuralink-demo-token" -H "Accept: application/json"
curl.exe -X POST http://localhost:8000/api/v1/projects `
  -H "Authorization: Bearer nuralink-demo-token" -H "Accept: application/json" -H "Content-Type: application/json" `
  -d '{\"name\":\" Proyek Baru \",\"description\":\"Contoh\"}'

curl.exe http://localhost:8000/api/v1/workspace/roles -H "Authorization: Bearer nuralink-demo-token" -H "Accept: application/json"
curl.exe http://localhost:8000/api/v1/workspace/users -H "Authorization: Bearer nuralink-demo-token" -H "Accept: application/json"
curl.exe -X POST http://localhost:8000/api/v1/workspace/roles `
  -H "Authorization: Bearer nuralink-demo-token" -H "Accept: application/json" -H "Content-Type: application/json" `
  -d '{\"id\":\"reader\",\"name\":\"Reader\",\"permissions\":[\"edit\"]}'
```

## Verifikasi

```powershell
cargo test                 # 569 feature test (auth, bootstrap, projects, roles, workspace_users, invitations, workspace_settings, shortlinks, master_data, pages, submissions, reports, reports_sharing, message_templates, documents, document_issuance, document_docx, audit, api_tokens, library, google_auth, visitor_sessions, session_persistence, auth_security, sample_data, sample_responses, notifications, notifications_auto, notification_channels, checkin_receipts, response_insights, job_center, governance_recycle_bin, operations, backup_restore, microsites, hardening)
cargo clippy --all-targets
cargo fmt --check
npm run types:check
npm run check
npm run build
```

## Catatan Slice & Langkah Berikutnya

- Tabel `api_tokens` adalah scaffolding slice untuk bearer token stateless; saat fase identity/mobile dirancang, tabel ini dapat direkonsiliasi dengan model sesi/token resmi.
- Konteks workspace pada sesi web saat ini diambil dari keanggotaan aktif pertama pengguna; pemilih workspace, undangan, reset password, rate limit login, dan audit belum termasuk slice ini.
- Validasi API memakai `422 VALIDATION_ERROR` (konvensi Laravel Rust) untuk semua kegagalan validasi, termasuk kasus password user yang di fixture lama tercatat `400`; status finalnya perlu diputuskan di fase parity. Body JSON malformed pada route API ditangani framework dengan status `400` dan body `{ "message": ... }` tanpa field `code: "INVALID_REQUEST"`.
- Shortlinks: pencatatan traffic berjalan sinkron di database (belum ada antrean async 5000 event/drop counter), body JSON malformed pada `unlock`/`resolve` memakai bentuk error 400 framework (tanpa `code: "INVALID_JSON"`), dan kegagalan rate limiter dipetakan ke 500. Helper murni (`merge_utm`, `validate_destination`, `categorize_referrer`, QR, dsb.) tersedia publik di `app::services::shortlinks` untuk parity test lanjutan.
- Master Data: `DATASET_IN_USE` saat arsip dan `MEMBER_PROFILE_OPTION_LIST_IN_USE` belum dicek (bergantung modul pages/member profile), `page-links` masih `{}`, public lookup/OTP belum ada, validasi option list memakai `422 VALIDATION_FAILED`, dan urutan option list memakai `lower(name)` lalu `id`.
- Pages/Submissions: tanpa branching/conditional logic, lampiran file, notes, OTP/Google sign-in, Turnstile, officer assignment/SLA, aksi anonymize/sample, dan status kustom; review hanya `start`/`approve`/`reject`/`reopen`; check-in operator + verifikasi receipt/tiket + revoke tiket sudah ada (PIN ter-hash, expiry RFC3339, gate fitur `pages`+`checkin`, rate limit 30/menit) dengan audit best-effort tanpa tabel timeline khusus dan tanpa scanner kamera; belum ada template/branching/readiness publish, slug draft dinormalisasi dan validasi ketat saat publish (`422 VALIDATION_FAILED`, bukan `400 INVALID_INPUT`), feature flag `pages` belum mengecek `workspace_features` di semua jalur, unlock stateless via body `unlock_token` (bukan cookie), `tracking_token` tidak ada, PIN di-hash SHA-256 deterministik, detail submission dikembalikan langsung tanpa notes/timeline, dan `client_ip`/`user_agent`/`idempotency_key`/`unique_key_value` masih dikembalikan untuk pengguna berizin sensitif.
- Reports/Exports: export job async via framework queue (`ProcessExportJob`, idempoten), ZIP nyata berisi manifest + submissions CSV/JSON + README (belum ada lampiran file submission); `export_jobs` belum punya `lease_token`/FK `project_id` dan DTO job tidak memuat field filter/snapshot; tanggal tidak valid diabaikan (bukan reset CSV); feature `reports` belum di-gate; malformed JSON `POST /exports` fallback ke CSV tanpa filter; direct CSV memakai label draft (fallback published), kolom officer/SLA kosong, batas cell budget belum penuh; web download error dirender default framework; dan endpoint response-analytics export/dashboard/shared report belum ada.
- Message Templates: katalog 13 grup (3 pilihan + 10 otomatis), teks footer peringatan berbahasa Indonesia, alias tab `message-templates` didukung, `GET /settings/templates` memakai otorisasi halaman Settings (editor 403, user `users`-only read-only), dan validasi panjang di frontend memakai code point (backend byte). Template `officer_notification` dan `respondent_receipt` sudah dipakai email otomatis submission; belum ada pengiriman terpisah untuk grup WhatsApp/Telegram, notifikasi petugas saat review, atau audit pengiriman template.
- Invitations: token undangan mentah dikembalikan sekali di respons create/resend API (dan flash `invite_url` web) karena belum ada delivery email; resend merotasi token/expiry pada baris yang sama; pending expired boleh di-resend; duplikat pending hanya dicek yang belum expired; proyek archived diizinkan; accept tidak auto-login; GET publik tanpa rate limit; web memetakan error validasi undangan ke field `general`.
- Document Studio (Settings & Templates): tanpa file library/media (referensi gambar hanya format UUID), tanpa HR presets/FEB-UI JPEG, tanpa issuance/print/DOCX/download, tanpa usage tracking/audit; `DELETE` API mewajibkan `expected_revision`; input JSON menerima alias camelCase; web Settings memakai fallback default untuk pengguna tanpa izin baca dokumen.
- Document Issuance (Print): hanya format `print` (tanpa DOCX/media/PDF server/timeline/audit/public supporting DOCX), rate limit 30/user/menit di service, `LETTER_NUMBER_IN_USE` tanpa field `attempts`, digest metadata disimpan di DB tetapi diredaksi dari DTO/riwayat, replay memakai digest serialisasi struct, `issued_at` memakai jam aplikasi, tanggal default & hitungan tahun mengikuti zona workspace, aturan `hr-single-participant` belum ada, workflow category belum dicek, dan lock registrasi mengandalkan unique index + retry.
- Audit Trail: hook best-effort (gagal insert audit tidak menggagalkan aksi), `document_issued`/`invitation_accepted` dicatat setelah commit, metadata jsonb selalu valid (fixture malformed metadata tidak dapat disuntik tanpa mengubah skema; jalur parse error tetap → 500 `INTERNAL_ERROR`), metadata beberapa hook kosong `{}`, belum ada retensi/cleanup, dan CSV diekspor di client (`nuralink-audit-log-YYYY-MM-DD.csv`).
- Document DOCX: render Word minimal tanpa embed gambar/logo nyata (blok image/signature jadi teks/placeholder), footer/letterhead tidak dirender di Word, preview DOCX memakai blok langsung tanpa evaluasi kondisi dan mengisi token 20 underscore (kecuali `workspace_name`), public supporting DOCX belum ada, dan `allow_docx_preview_when_disabled` mengizinkan preview meski ekspor Word mati.
- Role Presets: 9 starter permission presets + dependency hints di form People/Roles (`lib/rolePresets.ts`, `components/people/RolePresetsPicker.tsx`); client-side, tidak membuat role built-in baru.
- API Tokens: token mentah `nrl_` + 40 hex hanya tampil sekali; token mewarisi seluruh hak user saat ini (tanpa scope per token), list mencakup semua token workspace, revoke idempotent, `last_used_at` best-effort, dan metadata audit `token_prefix` teredaksi karena mengandung kata `token`.
- File Library: upload berupa raw binary body + query `?name=` (bukan multipart), allowlist MIME PNG/JPEG/PDF/DOCX/XLSX/CSV/TXT, maks 10 MiB, penyimpanan lokal `uploads/library` (tanpa shares/publik, usage tracking, antivirus, atau kuota); file dihapus best-effort saat soft delete.
- Google Sign-In: hanya untuk anggota workspace aktif yang sudah ada (tanpa auto-create/link email), memilih workspace dengan fitur `googleSignIn` aktif + kredensial workspace terbaru (fallback env server), allowed domain default `ui.ac.id` (bisa `*` atau daftar dipisah koma; `gmail.com` exempt dari `hd`), `public_status` melaporkan `configured == enabled`, belum ada visitor session Google untuk halaman publik/microsite maupun refresh token; `POST /api/v1/auth/google/start` tetap web-only (`GET /auth/google/redirect`).
- Belum ada fitur di luar Projects, Roles (+ preset UI), Workspace Users, Invitations, API Tokens, Settings/Features, Short Links, Master Data, Pages/Submissions, Reports/Exports, Message Templates, Document Studio (Settings/Templates/Issuance Print & DOCX), Audit Trail, File Library, Google Sign-In, session controls (change password/revoke sessions/forgot-reset password), Sample Data generator aman, dan perbaikan sesi database. Modul berikutnya sesuai blueprint: Notifications (outbox/queues/channels), Microsites, Backup, Google visitor sessions, Operations (health/maintenance/job center), dan penutupan deviasi parity.

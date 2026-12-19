# Deployment Nuralink ke Produksi

Panduan ini mencakup image Docker produksi (multi-stage), Docker Compose dengan PostgreSQL 16, konfigurasi environment, migrasi, health check, reverse proxy TLS, backup/restore, logging, rotasi deploy, catatan keamanan, dan checklist go-live. Semua perintah dijalankan dari root repo (`nurali/`).

## 1. Arsitektur singkat

- **Satu binary Rust** (`nuralink`) berisi aplikasi, route, migrasi (`database/migrations` di-embed saat compile), dan seeder. Runtime hanya butuh `public/` (termasuk `public/build` hasil Vite), `resources/views/`, dan `storage/` yang writable.
- **Dockerfile 3 stage**:
  1. `node:24-bookworm-slim` → `npm ci` → `npm run build` (aset Inertia/React/Vite ke `public/build`).
  2. `rust:1.100-bookworm` → `cargo build --release --locked` (binary `target/release/nuralink`).
  3. `debian:bookworm-slim` → user non-root `app` (UID 10001), `ca-certificates` + `curl`, binary, aset publik, `resources/views`, `storage/`; `HEALTHCHECK` ke `/up`.
- **Docker Compose**: service `db` (PostgreSQL 16, volume `nuralink_pgdata`, tanpa port ke host) dan `app` (port `8000:8000`, `env_file: .env.production`, auto-migrasi saat start).
- **Tidak ada secret yang di-bake ke image**. `.env`, `.env.*`, `target`, `node_modules`, `public/build` lokal, dan source test tidak masuk build context (lihat `.dockerignore`).

## 2. Prasyarat

- Docker Engine 23+ / Docker Desktop dengan **BuildKit** aktif (Dockerfile memakai cache mount BuildKit; di Linux set `DOCKER_BUILDKIT=1` bila perlu) dan Docker Compose v2 (`docker compose`).
- Akses internet ke Docker Hub, crates.io, dan registry npm **hanya saat build image** (dan saat `docker compose up` pertama untuk pull base image).
- Domain produksi dengan DNS mengarah ke server, serta reverse proxy TLS (Caddy/Nginx) atau load balancer.
- Port 8000 tidak perlu terbuka ke publik bila ada reverse proxy di host yang sama; PostgreSQL tidak pernah dipublikasikan ke host.
- Untuk CI: self-hosted GitHub Actions runner di server `152.118.116.155` dengan label `[self-hosted, linux, x64, nuralink]` yang sudah memiliki Rust 1.100.1 + clippy + rustfmt, Node 24, git, dan build-essential. Runner tidak memiliki Docker socket, sehingga CI tidak menjalankan `docker build`.

## 3. Menyiapkan `.env.production` dan `APP_KEY`

```bash
cp .env.production.example .env.production
chmod 600 .env.production
```

Isi minimal yang wajib disesuaikan:

| Variabel | Nilai produksi |
| --- | --- |
| `APP_ENV` | `production` |
| `APP_DEBUG` | `false` (jangan pernah `true` di produksi; halaman error debug membocorkan detail) |
| `APP_URL` | `https://domain-anda` (tanpa trailing slash) |
| `APP_KEY` | hasil generate (lihat di bawah), unik per lingkungan |
| `POSTGRES_PASSWORD` | password database kuat dan URL-safe |
| `DATABASE_URL` | `postgres://nuralink:<password-sama>@db:5432/nuralink` |
| `LOG_CHANNEL` / `LOG_LEVEL` | `stderr` / `info` |
| `SESSION_DRIVER` / `CACHE_STORE` / `QUEUE_CONNECTION` | `database` (dipakai bersama semua instance) |

Generate `APP_KEY` (format `base64:...`) — pilih salah satu:

```bash
# Opsi A: dari image yang sudah di-build (bypass entrypoint, tidak butuh database)
docker run --rm --entrypoint ./nuralink nuralink:latest key:generate --show

# Opsi B: dari binary release di host
./nuralink key:generate --show

# Opsi C: lewat Compose setelah .env.production ada dan image tersedia
docker compose --env-file .env.production run --rm --no-deps app ./nuralink key:generate --show

# Alternatif tanpa binary aplikasi (key AES-256-CBC 32 byte dalam base64):
openssl rand -base64 32 | sed 's/^/base64:/'
```

Tempel hasilnya ke `APP_KEY=...` di `.env.production`.

Catatan penting:

- `POSTGRES_PASSWORD` dan password di `DATABASE_URL` harus sama. Compose menginterpolasi `${POSTGRES_PASSWORD}` dari shell/`--env-file`; **jalankan Compose dengan `--env-file .env.production`** agar password di file dipakai untuk service `db` dan `app`. Tanpa `--env-file`, fallback `change-me-in-production` yang dipakai (dan itu tidak aman).
- Gunakan password URL-safe (mis. `openssl rand -hex 24`) atau percent-encode karakter khusus di `DATABASE_URL`. Jika nilai mengandung `$`, bungkus dengan kutip tunggal di file env.
- `.env.production` sudah ada di `.gitignore`; jangan commit. Simpan salinan aman `APP_KEY` di secret manager — restart/deploy butuh key yang sama agar cookie/sesi dan data terenkripsi tetap valid.
- `TZ=Asia/Jakarta` tidak wajib: framework memakai UTC untuk `laravel::now()`, sedangkan zona waktu workspace tersimpan di database. `TZ` hanya memengaruhi library/OS yang membaca zona waktu proses.
- `INERTIA_SSR=false` (SSR tidak dibangun oleh Dockerfile ini; bila kelak memakai SSR, build dengan `npm run build:ssr`, salin `bootstrap/ssr`, dan set `INERTIA_SSR=true`).

## 4. Build dan menjalankan dengan Docker Compose

```bash
# Build image (bisa juga sekaligus saat up)
docker compose --env-file .env.production build

# Jalankan database + app di background
docker compose --env-file .env.production up -d

# Atau sekaligus build + start
docker compose --env-file .env.production up -d --build
```

Perilaku container `app`:

- Entrypoint `docker/entrypoint.sh` menjalankan `./nuralink migrate --force` lalu `exec ./nuralink` saat command default (`./nuralink`). Set `RUN_MIGRATIONS=false` di environment container untuk mematikan migrasi otomatis (mis. bila migrasi dijalankan terpisah atau ada banyak replica).
- Perintah one-off (`./nuralink key:generate --show`, `./nuralink migrate:status`, `./nuralink db:seed --force`, `./nuralink queue:work`) tidak memicu migrasi otomatis; perintah tersebut dieksekusi apa adanya.
- `stop_grace_period: 30s` di Compose memberi ruang bagi graceful shutdown (`SERVER_SHUTDOWN_TIMEOUT=20`) sebelum SIGKILL.
- Service `worker` (`image: nuralink:latest`, command `./nuralink queue:work --sleep=3`, healthcheck image dinonaktifkan karena tidak melayani HTTP) memproses antrean database (mis. email reset password lewat `mail::queue` dengan `MAIL_MAILER=resend`/`log` dan `QUEUE_CONNECTION=database`). Ia berbagi volume `nuralink_uploads` dan environment yang sama dengan `app`, serta restart otomatis; jalankan `docker compose --env-file .env.production up -d --build` agar image `nuralink:latest` sudah terbangun sebelum worker start. Untuk mengirim email nyata isi `MAIL_MAILER=resend` dan `RESEND_API_KEY=...` di `.env.production`.
- Service `scheduler` (`image: nuralink:latest`, command `./nuralink schedule:work`, healthcheck nonaktif) menjalankan tugas berkala dari `src/console/mod.rs` (mis. `tickets:sla-alerts` tiap 5 menit untuk eskalasi SLA). Ia memakai environment dan volume yang sama dengan `app`/`worker` dan dibuat otomatis oleh `docker compose up -d --build`; cek log dengan `docker compose --env-file .env.production logs -f scheduler`.
- Database tidak punya port publik. `app` di-bind ke `127.0.0.1:8000` (hanya bisa diakses reverse proxy di host yang sama); sesuaikan `ports` di `docker-compose.yml` hanya bila Anda memang mengeksposnya lewat firewall.

Perintah operasional umum:

```bash
docker compose --env-file .env.production ps
docker compose --env-file .env.production logs -f app
docker compose --env-file .env.production logs -f worker
docker compose --env-file .env.production logs -f scheduler
docker compose --env-file .env.production logs -f db
docker compose --env-file .env.production exec app ./nuralink migrate:status
docker compose --env-file .env.production run --rm app ./nuralink route:list
```

Jangan menjalankan `docker compose down -v` di produksi: opsi `-v` menghapus volume `nuralink_pgdata` beserta seluruh data database. `docker compose down` biasa aman untuk volume.

## 5. Migrasi database

- Migrasi berjalan otomatis saat container `app` start (lihat entrypoint). Jika gagal, container berhenti dan tidak menjalankan server; periksa `docker compose ... logs app`.
- Migrasi manual (mis. sebelum mengganti versi pada deployment bertahap):

```bash
docker compose --env-file .env.production run --rm app ./nuralink migrate --force
docker compose --env-file .env.production run --rm app ./nuralink migrate:status
```

- Migrasi bersifat **forward-only** (tidak ada rollback). Jangan edit/rename file migrasi yang sudah pernah jalan di produksi; tambahkan migrasi baru. Untuk rolling deploy dengan dua versi hidup bersamaan, rancang migrasi secara kompatibel mundur (tambah kolom nullable dulu, isi data, baru hapus kolom di rilis berikutnya).
- `migrate:fresh` menghapus semua tabel — jangan pernah dijalankan di produksi.

## 6. Seeding: produksi vs demo

Seeder default (`./nuralink db:seed --force`) hanya untuk **staging/demo**: ia membuat role bawaan sekaligus data demo (workspace `PSB FEB UI`, proyek contoh, akun `admin@nuralink.test` dan `editor@nuralink.test` dengan password `password`, serta token API demo `nuralink-demo-token`). **Jangan jalankan seeder default di produksi.**

Untuk produksi gunakan seeder `production` yang hanya membuat role bawaan, satu workspace, dan satu akun `super_admin` aktif tanpa data demo. Seeder ini idempoten (aman dijalankan ulang; user yang sudah ada dipromosikan menjadi `super_admin` aktif dan password yang sudah ada tidak ditimpa).

```bash
# Wajib: BOOTSTRAP_ADMIN_EMAIL dan BOOTSTRAP_ADMIN_PASSWORD (8-72 byte).
# Opsional: BOOTSTRAP_WORKSPACE_NAME (default "Nuralink"), BOOTSTRAP_WORKSPACE_SLUG
# (diturunkan dari nama workspace), BOOTSTRAP_ADMIN_NAME (default "Super Admin").
docker compose --env-file .env.production run --rm \
  -e BOOTSTRAP_ADMIN_EMAIL=admin@domain-anda \
  -e BOOTSTRAP_ADMIN_PASSWORD='password-awal-yang-kuat' \
  -e BOOTSTRAP_WORKSPACE_NAME='Nuralink' \
  app ./nuralink db:seed production --force
```

Setelah bootstrap, hapus/rahasilkan variabel `BOOTSTRAP_ADMIN_PASSWORD` dari shell/secret, lalu login dan segera ganti password bila perlu. Database hasil `migrate --force` tetap kosong sampai seeder `production` dijalankan; role bawaan + workspace + super_admin adalah data minimum agar aplikasi dapat digunakan.

```bash
# Hanya untuk staging/demo, bukan produksi:
docker compose --env-file .env.production run --rm app ./nuralink db:seed --force
```

## 7. Health check `/up`

- `GET /up` adalah route kesehatan ringan di luar grup `web`/`api` (tetap melewati middleware global termasuk security headers) dan mengembalikan **HTTP 200** dengan body teks `OK` selama proses hidup.
- Dockerfile memiliki `HEALTHCHECK` yang memanggil `curl -fsS http://127.0.0.1:8000/up` dari dalam container. Cek status:

```bash
docker compose --env-file .env.production ps
curl -fsS -o /dev/null -w '%{http_code}\n' http://127.0.0.1:8000/up
curl -fsS http://127.0.0.1:8000/up   # OK
```

- Health check ini membuktikan proses hidup dan aplikasi bisa boot, **bukan** kesiapan database untuk query bisnis. Pantau juga `/login` dan log error; pertimbangkan monitoring eksternal (uptime probe ke `/up` via reverse proxy atau langsung ke port lokal).

### Login Google (opsional)

Login Google dapat dikonfigurasi per workspace oleh `super_admin` di **Settings → General → Integrasi Google** (Client ID, Client secret write-only yang dienkripsi dengan `APP_KEY`, Allowed domain, Redirect URI) lalu aktifkan fitur `googleSignIn` di tab Features. Redirect URI harus `https://domain-anda/auth/google/callback` dan didaftarkan di Google Cloud Console. Alternatif fallback server: isi `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_REDIRECT_URI` di `.env.production`. Login hanya untuk anggota workspace aktif yang email Google-nya terverifikasi dan sesuai allowed domain (default `ui.ac.id`; `*` untuk semua; `gmail.com` exempt dari klaim `hd`). Sesi web memakai `SESSION_DRIVER=database`; migrasi 097 mengubah `sessions.user_id` menjadi `uuid` agar sesi user UUID tersimpan benar.

## 8. Reverse proxy TLS dan header keamanan

Aplikasi mendengarkan HTTP polos di `0.0.0.0:8000` di dalam jaringan container. Terminasi TLS dilakukan reverse proxy di host (atau load balancer) yang meneruskan ke `127.0.0.1:8000`.

Penting:

- **Host header harus tetap domain di `APP_URL`** (atau subdomainnya). Di `APP_ENV=production`, `TrustHosts` menolak host lain dengan `400 Bad Request`; di sisi lain, cookie sesi `Secure` ditentukan dari `APP_URL` yang berawalan `https://`.
- Framework otomatis menambahkan `X-Frame-Options: SAMEORIGIN` dan `X-Content-Type-Options: nosniff` pada semua respons (termasuk error/static). Aplikasi juga mengirim `Referrer-Policy`, `Permissions-Policy`, `Content-Security-Policy` berbasis nonce saat `APP_DEBUG=false`, dan `Strict-Transport-Security` untuk request HTTPS (termasuk via `X-Forwarded-Proto` dari proxy tepercaya).
- **Proxy tepercaya**: isi `TRUSTED_PROXIES` di `.env.production` dengan IP/CIDR reverse proxy seperti yang terlihat oleh container app (mis. gateway jaringan Docker `172.16.0.0/12` atau IP container proxy; `127.0.0.1` bila proxy di host dan app memakai network host), atau `*` bila port app hanya di-bind ke `127.0.0.1` dan tidak bisa diakses langsung. Tanpa itu, `request.ip()` melihat IP proxy (rate limit per IP bisa salah bucket) dan `X-Forwarded-Proto: https` diabaikan sehingga HSTS tidak terkirim. Nilai tidak valid hanya di-log dan diabaikan (tidak panic).

- **Host tepercaya tambahan**: `TrustHosts` default menerima host `APP_URL` (dan subdomainnya). Bila app juga diakses lewat hostname lain yang langsung ke server/NPM (mis. `nurali.152.118.116.155.nip.io`), isi `TRUSTED_HOSTS` di `.env.production` (dipisah koma; mis. `TRUSTED_HOSTS=nurali.152.118.116.155.nip.io`). Nilai ini ditambahkan ke host `APP_URL`, bukan menggantikannya.

Contoh Caddy (TLS otomatis Let's Encrypt):

```caddyfile
nuralink.example.com {
    encode zstd gzip
    header {
        Strict-Transport-Security "max-age=31536000; includeSubDomains"
        Referrer-Policy "strict-origin-when-cross-origin"
        -Server
    }
    reverse_proxy 127.0.0.1:8000
}
```

Contoh Nginx (sertifikat TLS dari Let's Encrypt/certbot atau CA internal):

```nginx
server {
    listen 80;
    server_name nuralink.example.com;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl http2;
    server_name nuralink.example.com;

    ssl_certificate     /etc/letsencrypt/live/nuralink.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/nuralink.example.com/privkey.pem;

    add_header Strict-Transport-Security "max-age=31536000; includeSubDomains" always;
    add_header Referrer-Policy "strict-origin-when-cross-origin" always;
    # X-Frame-Options & X-Content-Type-Options sudah ditambahkan aplikasi;
    # tambahkan di sini hanya jika Anda mematikan middleware SecurityHeaders.

    client_max_body_size 16m;

    location / {
        proxy_pass http://127.0.0.1:8000;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_read_timeout 60s;
    }
}
```

Jangan meneruskan port 8000 langsung ke publik tanpa TLS/reverse proxy.

## 9. Backup dan restore PostgreSQL

Backup rutin (format custom `pg_dump`, aman untuk restore selektif):

```bash
docker compose --env-file .env.production exec -T db \
  pg_dump -U nuralink -d nuralink -Fc > "backup-nuralink-$(date +%F-%H%M%S).dump"
```

Simpan backup terenkripsi di lokasi offsite (S3/bucket dengan enkripsi, atau minimal terenkripsi sebelum keluar server), batasi akses, dan uji restore secara berkala. Backup juga `APP_KEY`/`.env.production` di secret manager secara terpisah — dump database tidak berisi `APP_KEY`.

Restore (hati-hati: menimpa objek database yang ada; lakukan saat maintenance):

```bash
# Uji dulu ke database kosong, atau restore ke produksi saat app dihentikan:
docker compose --env-file .env.production stop app
docker compose --env-file .env.production exec -T db \
  pg_restore -U nuralink -d nuralink --clean --if-exists --no-owner < backup-nuralink-YYYY-MM-DD-HHMMSS.dump
docker compose --env-file .env.production start app
```

Untuk restore ke volume baru, jalankan `db` saja, pastikan database `nuralink` ada, lalu restore sebelum `app` start. Jangan jalankan `down -v` sebelum backup terverifikasi.

### Manifest backup bertanda tangan (integritas artefak)

Nuralink menyediakan CLI operator untuk membuat manifest backup kanonik bertanda tangan HMAC-SHA256 dan memverifikasinya sebelum restore:

```bash
# Kunci aktif minimal 32 byte (hex:, base64:, atau raw) — simpan di secret manager, jangan di repo.
export TAUTAN_BACKUP_MANIFEST_SIGNING_KEY='base64:<32+ byte key>'
# Opsional untuk rotasi kunci (previous keys dipisah koma + deadline RFC3339):
# export TAUTAN_BACKUP_MANIFEST_SIGNING_PREVIOUS_KEYS='hex:<old key>'
# export TAUTAN_BACKUP_MANIFEST_SIGNING_PREVIOUS_UNTIL='2027-01-31T00:00:00Z'

# Tanda tangani manifest produksi (output eksklusif; gagal bila file sudah ada):
docker compose --env-file .env.production exec -T app \
  ./nuralink backup-manifest --input /tmp/manifest.json \
  --output /backups/manifest.signed.json --signature-output /backups/manifest.sig --production

# Verifikasi sebelum restore (default production; gunakan --production false untuk non-produksi):
docker compose --env-file .env.production exec -T app \
  ./nuralink backup-verify --manifest /backups/manifest.signed.json \
  --signature /backups/manifest.sig --target-deployment prod-dr
```

- Manifest (`schema_version=1`) memuat sumber, snapshot database (SHA-256/ukuran/WAL LSN), inventori objek berversi, konsistensi, retensi (`retain_days`, immutable, encryption at rest), dan RPO/RTO. Validasi production menolak environment `development`/`test` dan mewajibkan WAL start/stop + enkripsi objek; jendela retensi `created_at <= now < created_at + retain_days` (batas akhir eksklusif).
- File ditulis eksklusif (mode 0600 di Unix, direktori baru 0700), tidak pernah menimpa artefak yang sudah ada; kegagalan sidecar signature menghapus output kanonik baru. Canonical JSON + checksum SHA-256 + signature hex HMAC-SHA256 (kunci >= 32 byte) memastikan integritas byte-per-byte.
- Varian `_FILE` (mis. `TAUTAN_BACKUP_MANIFEST_SIGNING_KEY_FILE`) dibaca lebih dulu dan tidak fallback ke env biasa; isi file di-strip LF lalu CR dan wajib minimal 32 byte setelah decode. Previous keys membutuhkan deadline rotasi yang belum lewat.
- `--target-deployment` hanya diizinkan pada production, harus berbeda dari `source.deployment`, dan saat ini menghasilkan ringkasan rencana restore (`restore_plan=ready ...`) tanpa membaca storage target nyata.
- Bukti audit restore bertanda tangan disimpan oleh service `restore_audit` ke file eksklusif `{audit_uuid}.json`/`.sha256`/`.sig` (mode 0600) atau tabel PostgreSQL `restore_audit_records` (migrasi 118; payload JSONB kanonik + checksum SHA-256 + signature HMAC-SHA256, keyring rotasi active/previous, policy durability produksi mewajibkan failure domain berbeda, retensi > 0, immutable, dan encryption at rest).
- Eksekusi restore terprogram memakai `backup_restore`: `plan_restore`/`plan_restore_for_target` membangun `RestorePlan` dari manifest produksi, `execute_signed_restore` memvalidasi signed manifest + identitas provider DB/objek sebelum mutasi, memverifikasi hasil, dan menandatangani audit; `persist_signed_restore_audit` menyimpan evidence ke sink file/PostgreSQL. Endpoint HTTP database-backups dan transfer/restore archive belum tersedia.

## 10. Logging dan monitoring

- Default `LOG_CHANNEL=stderr`, `LOG_LEVEL=info`: log keluar ke stderr container dan ditangkap Docker logging driver. Lihat dengan `docker compose --env-file .env.production logs -f app`.
- Konfigurasikan rotasi log Docker daemon (mis. driver `json-file` dengan `max-size=10m`, `max-file=5`) atau kirim ke log agregator (Loki/ELK/CloudWatch) lewat driver logging, karena container tidak menulis file log aplikasi secara default.
- `LOG_FORMAT=json` dapat dipakai bila agregator membutuhkan log JSON terstruktur (field `request`, `command`, `job`, `time`, `level`, dll.).
- Pantau minimal: status container/healthcheck (`docker compose ps`), probe `/up`, error rate & status 5xx di log, penggunaan disk volume PostgreSQL, koneksi database, dan kegagalan migrasi saat deploy.
- Aplikasi belum menyediakan endpoint metrik Prometheus; jangan mengandalkan endpoint yang tidak ada. Untuk tracing/Sentry, framework menyediakan konfigurasi terkait (`SENTRY_DSN`, OpenTelemetry) namun integrasi tersebut di luar cakupan artefak deployment ini.

## 11. Rotasi deploy

Alur aman untuk rilis baru:

1. **Build image baru** dengan tag unik (mis. commit SHA) agar mudah rollback image:
   ```bash
   docker build -t nuralink:"$(git rev-parse --short HEAD)" .
   docker tag nuralink:"$(git rev-parse --short HEAD)" nuralink:latest
   ```
2. **Backup database** sebelum migrasi.
3. **Jalankan migrasi** sekali (sebelum/tanpa menunggu container baru start, atau biarkan entrypoint melakukannya sekali di container baru):
   ```bash
   docker compose --env-file .env.production run --rm app ./nuralink migrate --force
   ```
   Jika ingin mematikan migrasi otomatis di container server: set `RUN_MIGRATIONS=false` di `.env.production`.
4. **Rolling restart `app`**:
   - Compose satu instance: `docker compose --env-file .env.production up -d --no-build --force-recreate app` (ada jeda singkat; request in-flight diberi waktu `SERVER_SHUTDOWN_TIMEOUT`).
   - Tanpa downtime: jalankan instance baru dengan image baru di port internal lain (mis. 8001) atau di belakang load balancer/orchestrator, tunggu healthcheck `/up` hijau, alihkan trafik proxy, lalu hentikan instance lama. Pastikan migrasi kompatibel dengan kedua versi selama transisi.
5. **Verifikasi** `/up`, `/login`, log error, dan fungsi utama.
6. **Rollback** bila perlu: deploy image tag sebelumnya (migrasi forward-only perlu ditangani dengan migrasi koreksi baru, bukan rollback database).
7. Jika kelak ada queue worker (`./nuralink queue:work`) sebagai container/service terpisah, restart juga setiap deploy (mis. `queue:restart` lalu recreate container) karena worker memakai binary lama; scheduler (`schedule:run` tiap menit via cron/container terpisah) juga harus memakai binary baru.

## 12. Catatan `api_tokens`, rate limit, dan PID/PPID

- **`api_tokens`**: guard API stateless membaca `Authorization: Bearer <token>`, menghitung SHA-256 hex token, lalu mencari row `api_tokens` dengan `token_hash` cocok, `revoked_at IS NULL`, dan `expires_at` kosong/lebih besar dari `now()`. Token asli tidak disimpan (hanya hash), scoped ke satu `user_id` + `workspace_id`, dan user harus anggota aktif workspace tersebut. Saat ini belum ada UI/command manajemen token; token demo `nuralink-demo-token` hanya dibuat seeder demo (jangan dijalankan di produksi). Untuk produksi, buat/revoke token lewat tooling internal/SQL dengan hash SHA-256 dari token acak kuat; revoke dengan `UPDATE api_tokens SET revoked_at = now() WHERE id = ...`; jangan pernah menaruh token asli di log/repo.
- **Rate limit login**: `POST /login` dibatasi **5 percobaan per menit per kombinasi email + IP** (percobaan ke-6 mendapat `429 Too Many Requests`; counter disimpan di `CACHE_STORE`, jadi dengan `CACHE_STORE=database` berlaku lintas instance). Route `/api/v1` lainnya belum diberi throttle tambahan; tetap andalkan rate limiting di reverse proxy/WAF (mis. batasi `/login` dan `/api/v1`) serta monitoring.
- **CORS**: `src/config/cors.rs` membaca `CORS_ALLOWED_ORIGINS` (daftar origin dipisah koma). Jika kosong, default-nya `Allowed::Any` untuk `api/*` (tanpa credentials) agar klien non-browser tetap jalan; di produksi isi dengan origin web Anda, mis. `CORS_ALLOWED_ORIGINS=https://nuralink.example.com`, sehingga browser dari origin lain ditolak. Request mobile/API tanpa header `Origin` tidak terpengaruh CORS.
- **PID/PPID dan proses**: entrypoint memakai `exec "$@"`, sehingga `nuralink` menjadi **PID 1** di container dan menerima sinyal `SIGTERM`/`SIGINT` langsung. Server berhenti menerima koneksi baru, memberi waktu request berjalan hingga `SERVER_SHUTDOWN_TIMEOUT` (default 20 detik), lalu keluar; `stop_grace_period: 30s` di Compose mencegah SIGKILL terlalu cepat. Jangan membungkus start dengan shell tanpa `exec` dan jangan menjalankan server sebagai child background tanpa supervisi. Jika menambah proses latar (queue worker), jalankan sebagai service/container Compose terpisah (bukan child dari PID 1) agar lifecycle, restart, dan log-nya terkelola; proses yatim akan diadopsi PID 1 (PPID=1) dan tidak otomatis di-restart Docker. Batas default server: 8.192 koneksi (`SERVER_MAX_CONNECTIONS`) dan idle timeout 75 detik (`SERVER_IDLE_TIMEOUT`); jika diubah, jaga `SERVER_IDLE_TIMEOUT` lebih besar dari idle timeout upstream reverse proxy.

## 13. CI (`.github/workflows/ci.yml`)

Workflow CI berjalan di **self-hosted GitHub Actions runner** di server `152.118.116.155`, bukan GitHub-hosted `ubuntu-latest`:

- **Empat runner** berbagi label `[self-hosted, linux, x64, nuralink]`: `nuralink-feb`, `nuralink-feb-2`, `nuralink-feb-3`, `nuralink-feb-4` (`ci/runner/compose.yaml`). Masing-masing punya volume `runner-home`, direktori kerja, dan cache Cargo sendiri (`/home/feb/nuralink-runner{,-2,-3,-4}/_work/nurali/cargo-target`) sehingga job paralel tidak saling menimpa dan binary test tidak membawa path workspace runner lain.
- Job **Rust** memakai concurrency group `nuralink-ci-rust-db` (`cancel-in-progress: false`) agar pengujian yang memakai satu database PostgreSQL `nuralink_ci` berjalan berurutan antar-run; job **Frontend** tetap dapat berjalan paralel di runner lain. Semua job memakai `timeout-minutes: 30`.
- Runner sudah menyediakan Rust 1.100.1 + clippy + rustfmt dan Node 24; workflow hanya memakai `actions/checkout@v7` lalu langsung menjalankan perintah.
- Job **Rust**: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` dengan `DATABASE_URL=postgres://postgres:postgres@127.0.0.1:55433/nuralink_ci` (PostgreSQL test tersedia di host port 55433 karena runner memakai `network_mode: host`) dan cache target persisten per-runner `CARGO_TARGET_DIR=${{ github.workspace }}/../cargo-target`.
- Job **Frontend**: `npm ci`, `npm run types:check`, `npm run check`, `npm run build`.
- Trigger: push ke `main`, `pull_request`, dan `workflow_dispatch`; concurrency group workflow membatalkan run PR/branch yang sudah superseded. Untuk menambah/mengurangi runner, ubah service di `ci/runner/compose.yaml`, isi token registrasi baru di `.env` server, lalu `docker compose up -d --build` (lihat `ci/runner/.env.example`).
- Runner **tidak memiliki Docker socket**, jadi CI tidak membangun image. Build image produksi (`docker build -t nuralink:ci .`) diverifikasi manual di mesin dengan Docker, atau dijalankan di pipeline rilis terpisah yang memang punya akses Docker.

## 14. Checklist go-live

- [ ] `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL=https://...` sudah benar di `.env.production`.
- [ ] `APP_KEY` unik sudah digenerate, terisi, dibackup aman, dan berbeda dari key lokal/staging.
- [ ] `POSTGRES_PASSWORD` kuat; sama dengan password di `DATABASE_URL`; `.env.production` chmod 600 dan tidak masuk git; Compose dijalankan dengan `--env-file .env.production`.
- [ ] Port PostgreSQL tidak dipublikasikan ke host; port 8000 dibatasi firewall atau hanya `127.0.0.1`.
- [ ] TLS aktif (sertifikat valid, redirect HTTP→HTTPS, HSTS) dan reverse proxy meneruskan Host domain `APP_URL` + header `X-Forwarded-*`; pertimbangkan `trust_proxies` di `src/app.rs`.
- [ ] Data awal produksi sudah disiapkan tanpa menjalankan seeder demo; token demo `nuralink-demo-token` tidak ada di database produksi.
- [ ] Migrasi (`migrate --force`) berhasil dan `migrate:status` bersih; backup database dijadwalkan, terenkripsi, disimpan offsite, dan prosedur restore sudah diuji. Volume `nuralink_uploads` (artefak export di `/app/uploads`) ikut dibackup atau dijadwalkan pembersihan berkala; bila menjalankan lebih dari satu replica `app`, pastikan replika berbagi volume storage yang sama atau pindahkan artefak ke object storage.
- [ ] Logging terpusat/rotasi aktif, monitoring `/up` dan error 5xx berjalan, kapasitas disk volume dipantau.
- [ ] Rate limiting di reverse proxy/WAF dipertimbangkan untuk `/login` dan `/api/v1`; kebijakan CORS dan manajemen `api_tokens` ditinjau.
- [ ] Health check `GET /up` mengembalikan `200 OK` dan halaman `/login` tampil normal setelah deploy.
- [ ] CI hijau di self-hosted runner (format, clippy `-D warnings`, test dengan PostgreSQL `nuralink_ci`, typecheck, lint/format, build frontend) dan image Docker berhasil dibangun.

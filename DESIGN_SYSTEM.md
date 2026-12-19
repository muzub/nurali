# Nuralink Design System — Tactile Minimal × Royal Navy & Sun Gold

Nuralink memakai satu resep enam dimensi di setiap permukaan (app terautentikasi, auth, publik, dan dokumen):
**Tactile Minimal** (struktur) × **Soft Rounded 8px/12px** (shape) × **Royal Navy & Sun Gold** (warna) ×
**Crisp Smooth** (motion) × **Subtle** (depth) × **Plus Jakarta Sans + Tabular Mono** (tipografi).
Jangan mencampur token dari resep lain; utamakan whitespace, hairline border, dan restraint.

Sumber implementasi: `resources/css/app.css`, `resources/views/app.html`, `resources/js/components/ui/`,
`resources/js/layouts/WorkspaceLayout.tsx`, `resources/js/lib/theme.ts`, `resources/js/lib/micrositeTheme.ts`.

## 1. Structural Theme — Tactile Minimal

- Permukaan bersih dengan kontras kanvas tipis, border 1px tegas, dan elevasi terarah yang lembut.
  Kontrol interaktif terasa ringan saat hover/press tanpa shadow neumorfik berat.
- Skala spacing dasar 8px; padding kartu 20–24px (`p-5` / `p-6`), hierarki jelas.
- Kartu memakai `--surface` di atas kanvas `--bg`; area sekunder (sidebar, header tabel, well) memakai `--surface-2`.
- Tidak ada lagi token/class Soft Clay (`--neu-*`, `--shadow-raised/recessed`, `btn-clay*`, `clay-*`).

## 2. Shape Geometry — Soft Rounded

Dideklarasikan di root melalui `html[data-style="soft-rounded"]` sehingga geometri dapat diganti tanpa menyentuh markup:

```css
--r-sm: 6px;  /* badge, tag, chip, ikon kecil, item segmented */
--r-md: 8px;  /* tombol, input, select, nav item, well dalam */
--r-lg: 12px; /* kartu, panel, container, tabel wrapper */
--r-xl: 16px; /* dialog / overlay sheet */
```

- Optical nested rounding: container `--r-lg`, kontrol di dalamnya `--r-md`, badge/tag `--r-sm`.
- `rounded-full` hanya untuk avatar, titik status, knob toggle, progress bar, dan lingkaran dekoratif blur.
- Tailwind radius `rounded-sm/md/lg/2xl/3xl` dipetakan ke token di atas; `rounded-xl` legacy dipetakan ke `--r-lg`,
  sedangkan dialog memakai `rounded-[var(--r-xl)]` / `.ui-dialog`.

## 3. Color Palette — Royal Navy & Sun Gold

| Token | Light | CSS Variable | Dark |
| --- | --- | --- | --- |
| Background | `#F8F9FA` | `--bg` | `#0A1424` |
| Surface | `#FFFFFF` | `--surface` | `#111F36` |
| Surface Secondary | `#F1F5F9` | `--surface-2` | `#182947` |
| Text | `#0F172A` | `--text` | `#F1F5F9` |
| Text Muted | `#64748B` | `--text-muted` | `#94A3B8` |
| Primary | `#003366` | `--primary` | `#FFCC00` |
| Primary Hover | `#00264D` | `--primary-hover` | `#FFD84D` |
| Primary Contrast | `#FFFFFF` | `--primary-contrast` | `#0A1424` |
| Accent | `#FFCC00` | `--accent` | `#38BDF8` |
| Accent Text | `#9A6700` | `--accent-text` | `#7DD3FC` |
| Accent Contrast (CTA) | `#0F172A` | `--accent-contrast` | `#0A1424` |
| Border | `#E2E8F0` | `--border` | `#223554` |
| Success | `#16A34A` | `--success` | `#16A34A` |
| Warning | `#D97706` | `--warning` | `#D97706` |
| Danger | `#DC2626` | `--danger` | `#DC2626` |

- Dark mode aktif lewat `html[data-theme="dark"]` atau `prefers-color-scheme: dark` saat preferensi `system`.
  Token turunan (`--success-ink`, `--warning-ink`, `--danger-ink`, `--focus-ring`, `--row-hover`) di-mix dari palet di atas.
- Backdrop overlay: `rgb(15 23 42 / 0.35)` di kedua tema (`--backdrop`) + `blur(8px)`.
- Utility hue lama (`emerald-*`, `rose-*`, `amber-*`, `sky-*`, `violet-*`) di-remap di `@theme` ke
  `--success`/`--danger`/`--warning`/`--accent` (tint 10% untuk latar) sehingga halaman lama tetap on-palette.
- Warna domain (project/user color, halaman publik, tema microsite pilihan workspace, QR, pratinjau kertas cetak)
  adalah data/konten, bukan token UI. Preset microsite `warm`/`bold` mempertahankan palet kontennya sesuai
  `domains/microsite-design.md`, tetapi memakai geometry, shadow token, tipografi, dan motion resep ini.
- Chart/SVG membaca CSS variable saat paint (`var(--primary)`, `var(--accent)`, `var(--border)`, `var(--text-muted)`)
  dan `useThemeRevision()` di `lib/theme.ts` memaksa re-render saat tema berubah.

## 4. Motion Physics — Crisp Smooth

```css
--dur-fast: 150ms; /* hover, focus, press, warna, transform mikro */
--dur: 220ms;      /* modal, drawer, panel, entry animation */
--dur-slow: 320ms;
--ease: cubic-bezier(0.16, 1, 0.3, 1);
```

- Kelas `duration-*` legacy dipetakan ke `--dur-fast`; keyframes `fade-up`, `scale-in` (0.97 → 1), `fade-in`,
  `toast-in`, `panel-in` memakai `var(--dur) var(--ease)`.
- Tombol: hover `translateY(-1px)` + `--shadow-2`; active `scale(0.98)`; disabled 50% opacity.
  Kartu interaktif: hover `--shadow-2` + border primary; active `scale(0.995)`.
- `prefers-reduced-motion: reduce` memaksa durasi animasi/transisi ~0 dan mematikan smooth scroll.

## 5. Elevation / Depth — Subtle

Single-source shadow token; tidak ada hard-coded `box-shadow` untuk elevasi di komponen (hanya definisi token di `:root`):

```css
--shadow-1: 0 1px 2px rgb(15 23 42 / 0.05);
--shadow-2: 0 4px 12px -2px rgb(15 23 42 / 0.08), 0 2px 4px -2px rgb(15 23 42 / 0.04);
--shadow-3: 0 16px 32px -8px rgb(15 23 42 / 0.14), 0 4px 8px -4px rgb(15 23 42 / 0.06);
```

- Tailwind `shadow-xs/sm/card/segment` → `--shadow-1`; `shadow-md/lg/float/card-hover` → `--shadow-2`;
  `shadow-xl/2xl/modal` → `--shadow-3`.
- Kartu `card-surface`: `--surface` di atas `--bg`, radius `--r-lg`, border 1px `--border`, `--shadow-1`.
- Dialog `.ui-dialog`: radius `--r-xl`, border 1px, `--shadow-3`. Drawer memakai `.drawer-panel` (`--shadow-3`).
- Ring fokus input (`0 0 0 3px var(--focus-ring)`) adalah focus ring fungsional, bukan elevasi.

## 6. Typography — Clean Geometric Sans

- **Display & UI**: `'Plus Jakarta Sans', 'Inter', system-ui, -apple-system, sans-serif`.
- **Mono / Numeric**: `'JetBrains Mono', ui-monospace, monospace`; `font-variant-numeric: tabular-nums`
  di-enforce pada `.font-mono`, KPI, tabel, dan elemen `<time>`.
- Font di-host sendiri sebagai variable font WOFF2 di `public/fonts/` (latin + latin-ext) dan di-preload di
  `resources/views/app.html`; tidak ada dependensi Google Fonts runtime.
- Skala 1.2: `--fs-xs: 0.75rem; --fs-sm: 0.875rem; --fs-base: 0.9375rem; --fs-lg: 1.125rem;
  --fs-xl: 1.35rem; --fs-display: 1.75rem`.
- Display: tracking `-0.02em`, weight `700`, line-height `1.2` (class `.font-display`).
  Body: tracking `0`, weight `400`, line-height `1.55`. Label: sentence-case, `12.5px`, weight `500`,
  warna `--text`, margin-bottom `6px` (`.field-label`).
- Ukuran px arbitrary legacy (`text-[11px]`…`text-[40px]`) dipetakan ke token skala di atas; satu-satunya
  pengecualian adalah label chart `11px` (`.chart-label`).

## 7. Component Guidelines (implementasi)

- **Buttons** (`components/ui/Button.tsx` → `buttonClasses`): `.btn` + `.btn-sm|md` + varian
  `.btn-primary|secondary|ghost|danger|accent`. Radius `--r-md`; primary solid `--primary` + `--primary-contrast`;
  secondary `--surface` + border `--border` + `--text`; accent CTA jarang (dipakai di submit Login) `--accent` +
  `--accent-contrast`; danger memakai tint 10% `--danger`; hover lift + `--shadow-2`; active `scale(0.98)`;
  disabled 50%; focus-visible outline 2px `--primary`.
- **Inputs** (`input-field`, `select-field`, `Field.tsx`): radius `--r-md`, border 1px `--border` di `--surface`,
  focus border solid `--primary` + ring 3px `rgb(0 51 102 / 0.16)` (`--focus-ring`), state invalid `--danger`,
  readonly `--surface-2`; label `.field-label`; select chevron token (`--select-chevron`).
- **Cards** (`card-surface`, opsional `.card-interactive`): surface, radius `--r-lg`, border 1px, `--shadow-1`,
  hover shadow-2 untuk interaktif; padding 20–24px. Well dalam `.surface-inset`: `--surface-2`, border 1px, radius `--r-md`.
- **Tables**: header sticky di `--surface-2`, `--fs-xs`, weight 600, `--text-muted`; hairline baris 1px `--border`;
  hover baris `--row-hover` (`rgb(0 51 102 / 0.03)` di light); indikator sortable `.sort-indicator`/`[data-sort]`
  berwarna `--primary`; semua tabel `tabular-nums`.
- **Charts** (`ActivityChart.tsx`): SVG murni; seri cycle `--primary` → `--accent` → `--success` → `--warning` →
  `--danger`; gridline dashed `--border`; label `--text-muted` 11px tabular-nums; re-render via `useThemeRevision()`.
- **Overlays** (`ConfirmDialog.tsx` → `.ui-overlay`, `.ui-dialog`; modal kustom memakai class yang sama):
  backdrop `rgb(15 23 42 / .35)` + `blur(8px)`; dialog radius `--r-xl` + `--shadow-3`; masuk dengan fade +
  `scale(0.97 → 1)` selama `--dur`; tutup via ESC, klik backdrop, atau tombol close; focus trap + restore.
- **Feedback**: `.alert` + `.alert-success|warning|danger|info|neutral` dan `.badge` + tone semantic memakai
  tint 10% + border tipis + teks semantic ink yang terbaca; toast shell memakai `.alert-success`.
- **Navigation** (`WorkspaceLayout.tsx`): sidebar desktop 17rem (`app-sidebar`, latar `--surface-2`, border kanan 1px)
  dengan tiga grup (Workspace / Data & Layanan / Administrasi); item `.nav-item` radius `--r-md`, ikon SVG inline,
  hover surface + border + `--shadow-1`, aktif solid `--primary` + `--primary-contrast`; header mobile + drawer
  (`animate-panel-in`, overlay blur) dengan tombol menu, tema, dan avatar; tile user + tombol Tema (Sistem/Terang/Gelap)
  dan Keluar di bawah; brand mark `BrandMark` (`--accent` + `--accent-contrast`). Visibilitas nav mengikuti `hasPermission`.
- **Auth/Public** (`AuthShell.tsx`, `Login.tsx`, `ForgotPassword.tsx`, `ResetPassword.tsx`, `Error.tsx`,
  `Invitations/Activate.tsx`, `Pages/Public.tsx`, `SharedReport/Public.tsx`, `Microsites/Public.tsx`):
  kanvas `--bg` + garis aksen atas `--primary`, kartu `card-surface`, panel brand `Login` memakai `--surface-2`,
  brand mark accent, tipografi display, alert semantic, tombol accent CTA di Login.
- **Theme** (`lib/theme.ts`, inline bootstrap di `app.html`): preferensi `nuralink-theme` (`system` default),
  `data-theme` dipasang sebelum paint untuk mencegah flash, event `nuralink:themechange` dipancarkan saat tema berubah;
  `useThemeRevision()` dipakai chart.

## Accessibility Checklist

- Fokus keyboard terlihat: outline 2px `--primary` offset 2px; input menampilkan ring 3px + border primary.
- Kontras: teks utama `#0F172A` di `#F8F9FA/#FFFFFF`, primary navy + putih, accent gold + ink `#0F172A`,
  dark `#F1F5F9` di `#0A1424/#111F36`, primary gold + ink `#0A1424`; teks muted memenuhi AA untuk body.
- Target sentuh: tombol compact 36px, standar 40px, CTA utama 44–48px; tombol ikon memiliki `aria-label`.
- Dialog: `role="dialog"`/`alertdialog`, `aria-modal`, focus trap + focus restore, scroll lock, ESC/backdrop/close.
- Status tidak hanya lewat warna (badge/alert selalu berteks); `prefers-reduced-motion` dihormati; tema mengikuti
  `prefers-color-scheme` secara default.

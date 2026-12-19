# Nuralink Design System — Soft Neumorphism / Clay × Sun Gold & Royal Navy

Nuralink uses one six-dimensional recipe across every authenticated, auth, and public surface.
Never mix tokens from other recipes; when in doubt, prefer restraint and consistency.

## 1. Structural Theme — Soft Neumorphism / Clay

- Tactile extruded plastic: surfaces are shaped by dual light/dark soft shadows on the canvas;
  inputs are recessed wells and active states press in.
- Tokens: `--neu-dark = color-mix(in srgb, var(--text) 16%, var(--bg))`,
  `--neu-light = color-mix(in srgb, white 65%, var(--bg))` (dark mode derives both from the
  dark surface/text tokens).
- Raised surfaces: `--shadow-raised` (5px 5px 12px dark / -5px -5px 12px light), small
  `--shadow-raised-sm` (3px/8px), hover `--shadow-raised-hover` (8px/14px).
- Recessed wells: `--shadow-recessed` and `--shadow-recessed-sm` (same dual pair, inset).
- Values use **Avenir Next** 700 (`--font-display`/`--font-sans` stack with Avenir, Segoe UI,
  system fallbacks; no external display font).

## 2. Shape Geometry — Soft Rounded (8px)

- Declared on root: `html[data-style="soft-rounded"]`, with `--r-sm: 6px; --r-md: 8px; --r-lg: 12px`.
- Tailwind radius tokens (`rounded-sm/md/lg/xl/2xl/3xl`) map to these three radii so geometry can
  be swapped in CSS without touching component markup. Circles (`rounded-full`) are reserved for
  avatars, toggle knobs and status dots; buttons, badges, inputs, cards, tabs and dialogs use
  6/8/12px.

## 3. Color Palette — Sun Gold & Royal Navy

| Token | HEX | CSS Variable |
| --- | --- | --- |
| Background | `#F8F9FA` | `--bg` |
| Surface | `#FFFFFF` | `--surface` |
| Text | `#231F20` | `--text` |
| Text muted | `#6C757D` | `--text-muted` |
| Primary | `#FFCC00` | `--primary` (ink `--primary-contrast: #231F20`) |
| Accent | `#003366` | `--accent` |
| Border | `#E2E8F0` | `--border` |
| Success | `#16A34A` | `--success` |
| Warning | `#D97706` | `--warning` |
| Danger | `#DC2626` | `--danger` |

- Dark mode (`html[data-theme="dark"]` or `prefers-color-scheme: dark` when no explicit theme):
  `--bg #0A1424`, `--surface #12203A`, `--surface-2 #162844`, `--text #E8EDF5`,
  `--text-muted #94A3B8`, `--border #22304A`.
- Legacy hue utilities (`emerald-*`, `rose-*`, `amber-*`, `sky-*`, `violet-*`) are re-mapped in
  `@theme` onto `--success`/`--danger`/`--warning`/`--accent` tints so no off-recipe hues appear.
- Charts/SVG read CSS variables at paint time (`var(--primary)`, `var(--accent)`, `var(--border)`,
  `var(--text-muted)`) so they repaint automatically on theme/palette change.
- Theme bootstrap lives in `resources/js/lib/theme.ts`; `initializeTheme()` in `app.tsx` resolves
  localStorage `nuralink-theme` (`system` default → follows OS) and applies `data-theme`; the
  sidebar/mobile header provides a Tema button cycling Sistem → Terang → Gelap.

## 4. Motion Physics — Mechanical Stepped

- `--dur: 420ms`, `--ease: steps(5, end)`; exposed globally via `--dur`/`--ease` and Tailwind
  defaults (`--ease-apple: var(--ease)`).
- Entry animations (`animate-fade-up`, `animate-scale-in`, `animate-fade-in`, `animate-toast-in`)
  use `var(--dur) var(--ease)`.
- Spinners tick in 8 frames (`steps(8, end)`); progress bars step in 12 frames
  (`[role="progressbar"]` uses `steps(12, end)`).
- Buttons lift 1px on hover with `--shadow-1`, press in on active (`--shadow-recessed-sm`).
- `prefers-reduced-motion: reduce` collapses animation/transition durations globally.

## 5. Elevation / Depth — Subtle

- `--shadow-1`, `--shadow-2`, `--shadow-3` carry the elevation system: one soft shadow per step,
  tight blur, low opacity. Never hard-code `box-shadow`; reference these tokens or the raised/
  recessed pairs.
- Tailwind `shadow-xs/sm/md/lg/xl/2xl` and `shadow-card/card-hover/float/modal/segment` map to
  these tokens.

## 6. Typography — Auto (follow theme)

- Inherit the active structural theme font stack (`--font-sans`/`--font-display`); no separate
  display face is loaded (web font loading removed from `resources/views/app.html`).
- Modular ratio **1.2** scale on `:root`, used everywhere (Tailwind `text-*` and legacy arbitrary
  classes map to the same tokens):
  `--fs-xs: 0.65625rem` (10.5px label) · `--fs-sm: 0.7875rem` · `--fs-base: 0.945rem` ·
  `--fs-lg: 1.134rem` · `--fs-xl: 1.3608rem` · `--fs-2xl: 1.633rem` · `--fs-3xl: 1.9596rem` ·
  `--fs-display: 2.3515rem`.
- Headings use `font-display` and bold values (700); body inherits the sans stack.

## 7. Component Guidelines (implemented in `resources/css/app.css` + `components/ui/`)

- **Buttons** (`Button.tsx` → `buttonClasses`): `btn-clay` + `btn-clay-sm|md` + variant
  (`btn-clay-primary|secondary|ghost|danger`), radius `var(--r-md)` (8px); primary = solid
  `--primary` with `--primary-contrast` ink, hover lifts 1px + `--shadow-1`, active presses in,
  disabled 50% opacity, focus-visible gold outline.
- **Inputs** (`input-field`, `select-field`, `Field.tsx`): 1px `--border` on `--surface`,
  recessed `--shadow-recessed-sm`; focus = solid `--primary` border + 3px ring at primary 22%;
  labels use `.field-label` — uppercase, `--fs-xs` (10.5px), `0.1em` tracking, `--text-muted`.
- **Cards** (`card-surface`): `--surface` on `--bg`, 1px `--border`, radius `--r-lg`, raised
  neumorphic shadow; hover lifts to `--shadow-raised-hover`; nested wells use `surface-inset`.
- **Tables**: sticky headers on `--surface-2` with uppercase micro labels (`--text-muted`,
  0.08em tracking); 1px row hairlines from `--border`; hover row tinted primary 6%.
- **Charts**: SVG/CSS only; series cycle `--primary` → `--accent` → `--success` → `--warning` →
  `--danger`; gridlines `--border`; labels `--text-muted` at `var(--fs-xs)`.
- **Overlays** (`ConfirmDialog.tsx` → `clay-overlay`, `clay-dialog`): backdrop
  `rgb(5 8 14 / .55)` + 5px blur; dialog radius `--r-lg`, surface + border + subtle elevation;
  enters with active motion, closes on ESC/backdrop/explicit close with focus trap/restore.
- **Feedback**: success/warning/danger use only `--success`/`--warning`/`--danger` semantic tints
  (`clay-badge-*` and mapped legacy utilities); never raw hues.
- **Navigation** (`WorkspaceLayout.tsx`): clay sidebar on desktop (17rem, grouped sections
  Workspace / Data & Layanan / Administrasi), recessed mobile top bar + slide-in drawer, 8px clay
  nav items with inline SVG icons, active item = Royal Navy `--accent` with Sun Gold icon, user
  tile + Tema/Keluar controls at the bottom; all visibility rules follow `hasPermission`.
- **Badges** (`Badge.tsx` → `clay-badge` tones): 6px radius, 1px semantic border/tint, readable
  text label; never color alone.
- **EmptyState / ConfirmDialog / Field** live in `components/ui/`; reusable accessible primitives.

## Accessibility Checklist

- Focus-visible outline uses `--primary` with 2px offset; inputs show a visible focus ring.
- Contrast: ink `#231F20` on background/surface and on primary gold passes WCAG AA; muted text
  and semantic text tints are mixed with `--text` to stay readable in both themes.
- Interactive controls keep ≥36px compact / ≥44px primary hit areas; icon-only buttons have
  `aria-label`, dialogs use `role="alertdialog"`/`aria-modal` with focus trap and ESC.
- Status is never conveyed by color alone (badges include text/icons; table headers are textual).
- `prefers-reduced-motion` respected; theme follows `prefers-color-scheme` by default and can be
  changed from the shell.

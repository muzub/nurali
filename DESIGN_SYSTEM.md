# Nuralink Design System

Nuralink's interface follows **Apple's Human Interface Guidelines (HIG)** —
<https://developer.apple.com/design/human-interface-guidelines/> — adapted to a
responsive web dashboard rather than imitating macOS chrome.

Reference pages the system was aligned against:

- Foundations: [Color](https://developer.apple.com/design/human-interface-guidelines/color),
  [Typography](https://developer.apple.com/design/human-interface-guidelines/typography),
  [Layout](https://developer.apple.com/design/human-interface-guidelines/layout),
  [Materials](https://developer.apple.com/design/human-interface-guidelines/materials),
  [Motion](https://developer.apple.com/design/human-interface-guidelines/motion),
  [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility),
  [Branding](https://developer.apple.com/design/human-interface-guidelines/branding)
- Components: [Buttons](https://developer.apple.com/design/human-interface-guidelines/buttons),
  [Text fields](https://developer.apple.com/design/human-interface-guidelines/text-fields),
  [Segmented controls](https://developer.apple.com/design/human-interface-guidelines/segmented-controls),
  [Lists and tables](https://developer.apple.com/design/human-interface-guidelines/lists-and-tables),
  [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets),
  [Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts)

## Principles

1. **Clarity** — content first; sentence-case labels, one primary action per view,
   obvious active navigation and unambiguous status badges (never color alone).
2. **Deference** — minimal chrome. Translucent bars only where they help hierarchy
   (sticky header, modal header); inputs and grouped controls use soft fills instead
   of heavy outlines.
3. **Depth** — layered surfaces built from a hairline border (`border-black/5`) plus a
   soft ambient shadow, not double borders or saturated blocks.
4. **Calm brand tint** — Apple-like neutrals carry the interface; a single refined
   emerald (`--color-primary`) marks primary actions, focus and selection. Semantic
   colors (emerald / amber / rose / sky) appear only as soft tinted fills.
5. **Motion with purpose** — short (0.2–0.42s), decelerating, never blocking input,
   and disabled under `prefers-reduced-motion`.

## Tokens

All tokens live in `resources/css/app.css` under `@theme` (Tailwind v4) and compile to
normal utilities (`bg-canvas`, `text-ink`, `border-line`, `shadow-card`, …).

### Color

| Token           | Value     | Usage                                                        |
| --------------- | --------- | ------------------------------------------------------------ |
| `canvas`        | `#f5f5f7` | App background (system-like light gray)                      |
| `panel`         | `#ffffff` | Elevated cards, sheets, bars                                 |
| `ink`           | `#1d1d1f` | Primary label / headings                                     |
| `muted`         | `#6e6e73` | Secondary label, descriptions, placeholders                  |
| `line`          | `#e5e5ea` | Hairline separator token (prefer `border-black/5` on cards)  |
| `primary`       | `#0f7a4f` | Brand emerald: primary buttons, links, focus, active states  |
| `primary-hover` | `#0b6240` | Primary hover/pressed                                        |
| `focus`         | `#0f7a4f` | `outline-focus` for `focus-visible` rings                    |

Contrast (WCAG AA verified): white on `primary` **5.36:1**, `primary` on canvas
**4.92:1**, `ink` on canvas **15.46:1**, `muted` on white **5.07:1**, `muted` on
canvas **4.66:1**. Soft semantic fills also pass AA with their paired text:
`emerald-700` on `emerald-50` (5.21:1), `rose-700` on `rose-50` (5.72:1),
`amber-800` on `amber-50` (6.84:1), `sky-700` on `sky-50` (5.57:1).

### Typography

- `--font-sans`: `-apple-system, BlinkMacSystemFont, 'SF Pro Text', 'SF Pro Display', 'Inter', 'Helvetica Neue', Arial, sans-serif, …emoji`
- `--font-display`: same stack with `'SF Pro Display'` first (SF Pro on Apple devices, Inter elsewhere)
- `resources/views/app.html` loads only Inter `400;500;600;700` from `fonts.bunny.net` (plus `preconnect`) as the web fallback.
- Body: `15px`, `line-height: 1.55`, antialiased, `text-rendering: optimizeLegibility`; headings use `text-wrap: balance`, paragraphs `text-wrap: pretty`.

Type ramp used across screens:

| Role                 | Classes                                                                 |
| -------------------- | ----------------------------------------------------------------------- |
| Page title           | `font-display text-[28px] sm:text-[34px] font-semibold tracking-[-0.03em]` |
| Auth / public title  | `font-display text-[26px] font-semibold tracking-[-0.025em]`            |
| Section headline     | `font-display text-[17px] font-semibold tracking-[-0.01em]` (HIG Headline 17) |
| Sub-headline         | `text-[15px] font-semibold`                                             |
| Body / description   | `text-[15px] leading-relaxed`                                           |
| Secondary text       | `text-sm leading-relaxed text-muted`                                    |
| Caption / metadata   | `text-xs text-muted` (12px) or `text-[11px]` for caption-2 IDs           |
| Field label          | `field-label` → `13px` medium `text-ink/80`, sentence case              |

Rules: no ALL-CAPS labels, no extra display typefaces, avoid light weights; use
`font-display` only for headings, brand marks and stat numbers.

### Layout & spacing

- 8pt spacing rhythm (`gap-2/3/4/6`, `p-6` cards, `p-6 sm:p-8` auth sheets).
- Content column: `max-w-7xl` with `px-4 sm:px-6 lg:px-8 py-8 sm:py-10`.
- Sticky frosted header (min-height 60px on `sm+`, grows only if the navigation wraps
  for roles with many menus): `sticky top-0 z-30 border-b border-black/5 bg-white/90 backdrop-blur-2xl backdrop-saturate-150 supports-[backdrop-filter]:bg-white/70`.
- Primary navigation sits in a grouped track (`rounded-3xl bg-black/[0.04] p-1`, which
  clamps to a capsule on a single row) with elevated white active pills. On mobile it
  scrolls horizontally (`no-scrollbar`); on `sm+` it wraps inside the track so no menu
  is ever clipped.
- Sidebars in two-column workspaces are `lg:sticky lg:top-24`.
- Touch targets: 44px (`h-11`) for inputs and primary actions, 36px (`h-9`) minimum for
  compact desktop buttons; switches expand their hit area with `before:-inset-2`.

### Surfaces, radii & depth

| Token / utility   | Definition |
| ----------------- | ---------- |
| `shadow-card`     | `0 1px 2px rgba(0,0,0,.04), 0 16px 40px -24px rgba(0,0,0,.18)` |
| `shadow-card-hover` | `0 1px 2px rgba(0,0,0,.05), 0 22px 48px -24px rgba(0,0,0,.22)` |
| `shadow-float`    | `0 2px 6px rgba(0,0,0,.05), 0 18px 44px -18px rgba(0,0,0,.22)` — auth/public cards, toasts, paper preview |
| `shadow-modal`    | `0 24px 80px -16px rgba(0,0,0,.35), 0 8px 24px -8px rgba(0,0,0,.14)` |
| `shadow-segment`  | `0 1px 3px rgba(0,0,0,.10), 0 1px 1px rgba(0,0,0,.04)` — active nav/segment pills |

- **Cards** — `.card-surface` (`rounded-3xl border border-black/5 bg-white shadow-card`); interactive cards add `transition-[border-color,box-shadow] duration-200 hover:border-primary/25 hover:shadow-card-hover`.
- **Soft info bars / toolbars** — `rounded-2xl border border-black/5 bg-white px-5 py-3.5 text-[13px] shadow-card`.
- **Inset panels** — `.surface-inset` or `rounded-2xl border border-black/5 bg-black/[0.025]`; nested list rows use `rounded-2xl border border-black/5 bg-black/[0.02] p-4`.
- **Dashed empty/drop zones** — `rounded-2xl border border-dashed border-black/10 bg-black/[0.02]`.
- **Auth / public sheets** — `rounded-[28px] bg-white shadow-float ring-1 ring-black/5` over a radial emerald wash on `bg-canvas`.
- **Semantic notices** — `rounded-2xl border border-{tone}-200/70 bg-{tone}-50 px-3.5 py-2.5 text-[13px]` (`rose`, `amber`, `emerald`, `sky`).
- **Modals** — overlay `fixed inset-0 z-50 bg-black/25 backdrop-blur-md animate-fade-in`; panel `rounded-[28px] bg-white shadow-modal ring-1 ring-black/5 animate-scale-in` with a frosted header.
- **Confirmation sheets** (e.g. `SampleDataSettings.tsx`) — destructive confirmations reuse the modal overlay with a panel that is a bottom sheet on mobile (`items-end rounded-t-[28px] p-6`) and a centered dialog on `sm+` (`sm:items-center sm:rounded-[28px] sm:p-7`). Structure: soft rose icon circle + 20px title + safety copy, a `surface-inset` summary of exactly what changes, an unchecked acknowledgment checkbox that gates the destructive button, Cancel + destructive actions, busy labels with `aria-busy`, a `role="alert"` error slot, and Escape/backdrop close while idle with focus trap, focus restore and body scroll lock.

### Motion

- `--ease-apple: cubic-bezier(0.22, 1, 0.36, 1)` → `ease-apple`.
- `animate-fade-up` (0.42s, page content on mount; `backwards` fill so the finishing transform is released and `position: fixed` overlays inside content stay viewport-anchored), `animate-scale-in` (0.26s, auth cards/modals), `animate-fade-in` (0.28s, tab panels/modal backdrop), `animate-toast-in` (0.36s, flash toast).
- Buttons press with `active:scale-[0.98]`; all transitions stay in the 200–420ms range.
- `@media (prefers-reduced-motion: reduce)` collapses animation/transition durations globally; never rely on motion as the only feedback.

## Reusable CSS utilities

Defined with `@utility` in `resources/css/app.css`:

| Utility | Purpose |
| ------- | ------- |
| `card-surface` | Standard elevated card (24px radius, hairline, `shadow-card`). Add padding per use (`p-6`). |
| `surface-inset` | Quiet inset panel (`rounded-2xl border-black/5 bg-black/[0.025]`). |
| `field-label` | 13px medium `text-ink/80` sentence-case label. |
| `input-field` | Filled input/textarea base: `rounded-xl`, `bg-black/[0.035]`, 15px, hover tint, emerald focus ring (`ring-4 ring-primary/10`), disabled styling. Pair with height (`h-11`, auth `h-12`, compact `h-10`) and `min-h-[92px] py-2.5 leading-relaxed` for textareas. |
| `select-field` | Native select matching `input-field` with an inline chevron; pair with `h-11`. |
| `segmented` / `segmented-item` / `segmented-item-active` / `segmented-item-idle` | Capsule segmented controls / tab lists. Container keeps `role="tablist"`; items keep `role="tab"` and `aria-selected`. |
| `chip` | Capsule stat pill for header summary counts (`text-muted` label + `text-[13px] font-semibold text-ink` value). |
| `no-scrollbar` | Hide scrollbars on horizontally scrollable nav/track elements (still scrollable). |

## Core primitives (`resources/js/components/ui/`)

- **Button** (`Button.tsx`, `buttonClasses(variant, size, extra)`): capsule (`rounded-full`) with `h-9 px-4 text-[13px]` (`sm`) and `h-11 px-5 text-[15px]` (`md`), `active:scale-[0.98]`, `focus-visible:outline-2 outline-offset-2 outline-focus`, `disabled:opacity-50`.
  - `primary`: emerald with top highlight and hover glow; `secondary`: soft neutral fill `bg-black/[0.055]`; `ghost`: text-only with subtle hover fill; `danger`: soft `bg-rose-50 text-rose-700`.
  - Use `buttonClasses(...)` for Inertia `<Link as="button">` and `<a>` actions so they match `<Button>`.
- **Badge** (`Badge.tsx`): capsule, `px-2.5 py-1 text-xs font-medium`, tones `neutral` / `primary` / `success` / `info` / `warning` / `danger` using soft tinted fills without heavy borders. Use for statuses alongside text, never as the sole status indicator.
- **EmptyState** (`EmptyState.tsx`): centered soft dashed surface (`rounded-3xl border-dashed border-black/10 bg-white/70`) that reads well both standalone and nested inside a card, with a soft emerald circular illustration, 17px headline, description and optional action.
- **Field** (`Field.tsx`): `FieldShell` (label + `role="alert"` error or hint) and `TextField` / `TextareaField` built on `input-field` (`h-11`). Use `FieldShell` + `select-field h-11` for selects.
- **Switches** (feature flags, `ToggleField`): `role="switch"`, track `h-7 w-12 rounded-full` (`bg-primary` on, `bg-black/15` off), white `h-5 w-5` knob with `ease-apple` translation.
- **ConfirmDialog** (`ConfirmDialog.tsx`): accessible `role="alertdialog"` confirmation sheet (bottom sheet on mobile, centered dialog on `sm+`) with soft icon circle, title, description, optional summary/field `children`, `role="alert"` error slot (with optional action such as "Muat ulang halaman"), busy confirm button, focus trap, focus restore, body scroll lock and Escape/backdrop close while idle. Used for recycle-bin restore/purge and page delete confirmations.

## Patterns

- **Page header** (in `WorkspaceLayout`): 28→34px semibold title, 15px muted description (`max-w-2xl`), right-aligned action buttons; summary chips row directly underneath.
- **Lists & tables**: header cells `text-xs font-medium text-muted`, rows separated by `border-t border-black/5` / `divide-black/5`, row padding `py-3`, hover `hover:bg-black/[0.02]`, wrapped in `rounded-2xl border border-black/5 bg-white`. Selectable sidebar rows use `rounded-2xl border p-4`; active `border-primary/40 bg-primary/[0.06] ring-1 ring-primary/15`, idle `border-black/5 bg-white hover:border-primary/20`.
- **Auth & public pages**: calm radial-emerald canvas, centered `rounded-[28px]` sheet, sleeker gradient brand mark, 48px inputs, full-width capsule submit, visible status/error banners. Keep every existing link, demo hint, Google button and copy.
- **Toasts / banners**: flash toast is a floating `rounded-2xl` emerald-tinted banner (`role="status"`, `animate-toast-in`, `shadow-float`); inline errors stay as soft rose rounded-2xl notices with `role="alert"`.
- **Status & stats panels** (`SampleDataSettings.tsx`): overview `card-surface` with a soft emerald icon circle, status `Badge`, meta strip and `surface-inset` safety bullets; stat grid (`grid-cols-2 lg:grid-cols-4`) with 13px muted labels and 24px `tabular-nums` values, the headline tile accented `border-primary/15 bg-primary/[0.06]`; sticky `340px` aside holds the one-click CTA / danger zone / read-only note.
- **Icons**: inline SVG only, 1.7–2.2 stroke width, `aria-hidden="true"` when decorative; no icon fonts, emoji or external UI libraries.

## Accessibility checklist for new UI

- Semantic HTML and existing ARIA (`role`, `aria-label`, `aria-current`, `aria-selected`, `aria-checked`, `aria-describedby`, `role="alert"` / `status`) must be preserved.
- Visible `focus-visible` outline (`outline-2 outline-offset-2 outline-focus`) on every interactive element; inputs show the emerald ring instead.
- Text contrast ≥ 4.5:1; never use color alone for status (pair with label/icon).
- Interactive targets ≥ 44px on mobile (≥ 36px compact desktop); inputs 44px tall.
- All UI copy goes through existing Indonesian strings / localization; sentence case, no ALL-CAPS.
- Motion respects `prefers-reduced-motion`; nothing blocks the main thread.

## Verification

```powershell
npm run types:check
npm run check        # run `npm run check:fix` first if formatting fails
npm run build
```

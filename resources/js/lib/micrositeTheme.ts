import type { MicrositeThemeStyle } from '../types/microsites';

export const DEFAULT_MICROSITE_ACCENT = '#0f7a4f';

const HEX_PATTERN = /^#[0-9a-fA-F]{6}$/;

export function isValidHexColor(value: string): boolean {
    return HEX_PATTERN.test(value.trim());
}

export function normalizeHexColor(value: string): string | null {
    const trimmed = value.trim();

    return HEX_PATTERN.test(trimmed) ? trimmed.toLowerCase() : null;
}

export function resolveMicrositeThemeStyle(value: string): MicrositeThemeStyle {
    return value === 'warm' || value === 'bold' ? value : 'minimal';
}

function parseHex(value: string): [number, number, number] | null {
    const normalized = normalizeHexColor(value);

    if (!normalized) {
        return null;
    }

    return [
        Number.parseInt(normalized.slice(1, 3), 16),
        Number.parseInt(normalized.slice(3, 5), 16),
        Number.parseInt(normalized.slice(5, 7), 16),
    ];
}

function toHexChannel(channel: number): string {
    return Math.max(0, Math.min(255, Math.round(channel)))
        .toString(16)
        .padStart(2, '0');
}

function toHex(rgb: [number, number, number]): string {
    return `#${toHexChannel(rgb[0])}${toHexChannel(rgb[1])}${toHexChannel(rgb[2])}`;
}

/** Mixes `base` toward `mixWith`; `weight` 0 returns base, 1 returns mixWith. */
export function mixHex(base: string, mixWith: string, weight: number): string {
    const from = parseHex(base) ?? [15, 122, 79];
    const to = parseHex(mixWith) ?? [255, 255, 255];
    const amount = Math.max(0, Math.min(1, weight));

    return toHex([
        from[0] + (to[0] - from[0]) * amount,
        from[1] + (to[1] - from[1]) * amount,
        from[2] + (to[2] - from[2]) * amount,
    ]);
}

function channelLuminance(channel: number): number {
    const value = channel / 255;

    return value <= 0.03928 ? value / 12.92 : Math.pow((value + 0.055) / 1.055, 2.4);
}

export function relativeLuminance(color: string): number {
    const rgb = parseHex(color);

    if (!rgb) {
        return 0;
    }

    return 0.2126 * channelLuminance(rgb[0]) + 0.7152 * channelLuminance(rgb[1]) + 0.0722 * channelLuminance(rgb[2]);
}

export function contrastRatio(a: string, b: string): number {
    const first = relativeLuminance(a);
    const second = relativeLuminance(b);
    const lighter = Math.max(first, second);
    const darker = Math.min(first, second);

    return (lighter + 0.05) / (darker + 0.05);
}

/** Picks white or ink for text placed directly on `background`, whichever has more contrast. */
export function readableTextOn(background: string): '#ffffff' | '#1d1d1f' {
    const bg = normalizeHexColor(background) ?? DEFAULT_MICROSITE_ACCENT;

    return contrastRatio(bg, '#ffffff') >= contrastRatio(bg, '#1d1d1f') ? '#ffffff' : '#1d1d1f';
}

/**
 * Returns an accent-derived color that keeps at least 4.5:1 contrast when used as text or
 * icon fill on `surface` (darkening on light surfaces, lightening on dark surfaces).
 */
export function accentForSurface(accent: string, surface: string): string {
    const start = normalizeHexColor(accent) ?? DEFAULT_MICROSITE_ACCENT;
    const surfaceHex = normalizeHexColor(surface) ?? '#ffffff';

    if (contrastRatio(start, surfaceHex) >= 4.5) {
        return start;
    }

    const target = relativeLuminance(surfaceHex) > 0.45 ? '#000000' : '#ffffff';

    for (let step = 1; step <= 20; step += 1) {
        const candidate = mixHex(start, target, step * 0.05);

        if (contrastRatio(candidate, surfaceHex) >= 4.5) {
            return candidate;
        }
    }

    return target;
}

/** Gradient for a hero panel without an image. Stops only move toward the chosen text color. */
export function heroGradient(accent: string, style: MicrositeThemeStyle, textColor: string): string {
    if (style === 'bold') {
        return `linear-gradient(135deg, ${accent} 0%, ${mixHex(accent, textColor, 0.3)} 100%)`;
    }

    if (style === 'warm') {
        return `linear-gradient(135deg, ${accent} 0%, ${mixHex(accent, textColor, 0.12)} 55%, ${mixHex(accent, textColor, 0.24)} 100%)`;
    }

    return `linear-gradient(135deg, ${accent} 0%, ${mixHex(accent, textColor, 0.14)} 100%)`;
}

export interface PublicThemeTokens {
    /** Effective card surface color (hex) used to guarantee readable accent text. */
    surfaceHex: string;
    page: string;
    card: string;
    panel: string;
    heading: string;
    body: string;
    muted: string;
    chip: string;
    linkCard: string;
    divider: string;
    footer: string;
    /** Two-digit hex alpha appended to the accent for the ambient canvas glow. */
    glowAlpha: string;
}

export const PUBLIC_THEMES: Record<MicrositeThemeStyle, PublicThemeTokens> = {
    minimal: {
        surfaceHex: '#ffffff',
        page: 'bg-canvas text-ink',
        card: 'rounded-[var(--r-lg)] border border-black/5 bg-white shadow-card',
        panel: 'rounded-2xl border border-black/5 bg-black/[0.025]',
        heading: 'text-ink',
        body: 'text-ink/85',
        muted: 'text-muted',
        chip: 'bg-black/[0.045] text-ink/80',
        linkCard: 'border-black/5 bg-white hover:border-primary/25 hover:shadow-card-hover',
        divider: 'border-black/5',
        footer: 'text-muted',
        glowAlpha: '26',
    },
    warm: {
        surfaceHex: '#fffdf9',
        page: 'bg-[#f7f1e7] text-[#2b2118]',
        card: 'rounded-[var(--r-lg)] border border-[#e9dfd0] bg-[#fffdf9] shadow-[0_1px_2px_rgba(80,54,24,0.05),0_16px_40px_-24px_rgba(80,54,24,0.22)]',
        panel: 'rounded-2xl border border-[#eadfce] bg-[#f9f3e9]',
        heading: 'text-[#2b2118]',
        body: 'text-[#3b2f24]',
        muted: 'text-[#7a6a5a]',
        chip: 'bg-[#f1e7d8] text-[#5c4a38]',
        linkCard: 'border-[#e9dfd0] bg-[#fffdf9] hover:border-[#d9c9b3] hover:shadow-card-hover',
        divider: 'border-[#eadfce]',
        footer: 'text-[#7a6a5a]',
        glowAlpha: '2e',
    },
    bold: {
        // Slightly lighter than the card so accent text stays readable on inset panels too.
        surfaceHex: '#25262b',
        page: 'bg-[#101114] text-white',
        card: 'rounded-[var(--r-lg)] border border-white/10 bg-[#17181c] shadow-float',
        panel: 'rounded-2xl border border-white/10 bg-white/[0.045]',
        heading: 'text-white',
        body: 'text-white/85',
        muted: 'text-white/65',
        chip: 'bg-white/10 text-white/85',
        linkCard: 'border-white/10 bg-white/[0.05] hover:border-white/25 hover:bg-white/[0.08]',
        divider: 'border-white/10',
        footer: 'text-white/55',
        glowAlpha: '3d',
    },
};

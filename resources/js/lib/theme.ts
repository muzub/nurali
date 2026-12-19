import { useEffect, useState } from 'react';

export type ThemePreference = 'system' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

export const THEME_CHANGE_EVENT = 'nuralink:themechange';

const STORAGE_KEY = 'nuralink-theme';

export function isThemePreference(value: string | null): value is ThemePreference {
    return value === 'system' || value === 'light' || value === 'dark';
}

export function readThemePreference(): ThemePreference {
    if (typeof window === 'undefined') {
        return 'system';
    }
    const stored = window.localStorage.getItem(STORAGE_KEY);
    return isThemePreference(stored) ? stored : 'system';
}

export function resolveTheme(preference: ThemePreference): ResolvedTheme {
    if (preference !== 'system') {
        return preference;
    }
    if (typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches) {
        return 'dark';
    }
    return 'light';
}

export function applyThemePreference(preference: ThemePreference): void {
    if (typeof document === 'undefined') {
        return;
    }
    const resolved = resolveTheme(preference);
    const root = document.documentElement;
    const changed = root.dataset.theme !== resolved || root.dataset.themePreference !== preference;

    root.dataset.theme = resolved;
    root.dataset.themePreference = preference;

    if (changed) {
        window.dispatchEvent(
            new CustomEvent(THEME_CHANGE_EVENT, {
                detail: { preference, theme: resolved },
            }),
        );
    }
}

export function saveThemePreference(preference: ThemePreference): void {
    if (typeof window !== 'undefined') {
        window.localStorage.setItem(STORAGE_KEY, preference);
    }
    applyThemePreference(preference);
}

export function initializeTheme(): void {
    if (typeof window === 'undefined') {
        return;
    }
    applyThemePreference(readThemePreference());
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    media.addEventListener('change', () => {
        if (readThemePreference() === 'system') {
            applyThemePreference('system');
        }
    });
}

/**
 * Re-renders SVG/canvas charts whenever the resolved theme changes so art painted from
 * CSS custom properties (`var(--primary)`, `var(--border)`, …) is always current.
 */
export function useThemeRevision(): number {
    const [revision, setRevision] = useState(0);

    useEffect(() => {
        if (typeof window === 'undefined') {
            return;
        }

        const bump = () => setRevision((current) => current + 1);
        window.addEventListener(THEME_CHANGE_EVENT, bump);

        const media = window.matchMedia('(prefers-color-scheme: dark)');
        media.addEventListener('change', bump);

        return () => {
            window.removeEventListener(THEME_CHANGE_EVENT, bump);
            media.removeEventListener('change', bump);
        };
    }, []);

    return revision;
}

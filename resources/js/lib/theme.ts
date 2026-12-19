export type ThemePreference = 'system' | 'light' | 'dark';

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

export function resolveTheme(preference: ThemePreference): 'light' | 'dark' {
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
    document.documentElement.dataset.theme = resolved;
    document.documentElement.dataset.themePreference = preference;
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

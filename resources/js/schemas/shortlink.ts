export const SHORTLINK_THEMES = ['feb-slate', 'feb-gold', 'ocean-blue', 'emerald', 'violet'] as const;

export type ShortLinkTheme = (typeof SHORTLINK_THEMES)[number];

export const SHORTLINK_THEME_LABELS: Record<ShortLinkTheme, string> = {
    'feb-slate': 'FEB Slate',
    'feb-gold': 'FEB Gold',
    'ocean-blue': 'Ocean Blue',
    emerald: 'Emerald',
    violet: 'Violet',
};

export type LinkFormValues = {
    project_id: string;
    target: string;
    title: string;
    slug: string;
    description: string;
    protected: boolean;
    password: string;
    expires: string;
    redirect_mode: string;
    delay_seconds: number;
    status_code: number;
    open_in_new_tab: boolean;
    custom_title: string;
    custom_message: string;
    button_label: string;
    notice_text: string;
    theme_color: string;
    show_branding: boolean;
    fallback_url: string;
    max_clicks: number;
    pass_query: boolean;
    utm_source: string;
    utm_medium: string;
    utm_campaign: string;
    utm_term: string;
    utm_content: string;
    og_title: string;
    og_desc: string;
};

export type LinkFormErrors = Partial<Record<keyof LinkFormValues, string>> & { form?: string };

const SLUG_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const SCHEME_PATTERN = /^[a-z][a-z0-9+.-]*:\/\//i;

function hasWhitespaceOrControl(value: string): boolean {
    if (/\s/.test(value)) {
        return true;
    }

    for (let index = 0; index < value.length; index += 1) {
        const code = value.charCodeAt(index);

        if (code <= 31 || code === 127) {
            return true;
        }
    }

    return false;
}

const LINK_FORM_FIELDS: ReadonlySet<string> = new Set<string>([
    'project_id',
    'target',
    'title',
    'slug',
    'description',
    'protected',
    'password',
    'expires',
    'redirect_mode',
    'delay_seconds',
    'status_code',
    'open_in_new_tab',
    'custom_title',
    'custom_message',
    'button_label',
    'notice_text',
    'theme_color',
    'show_branding',
    'fallback_url',
    'max_clicks',
    'pass_query',
    'utm_source',
    'utm_medium',
    'utm_campaign',
    'utm_term',
    'utm_content',
    'og_title',
    'og_desc',
]);

export function createDefaultLinkFormValues(): LinkFormValues {
    return {
        project_id: '',
        target: '',
        title: '',
        slug: '',
        description: '',
        protected: false,
        password: '',
        expires: '',
        redirect_mode: 'timer',
        delay_seconds: 5,
        status_code: 302,
        open_in_new_tab: false,
        custom_title: '',
        custom_message: '',
        button_label: '',
        notice_text: '',
        theme_color: SHORTLINK_THEMES[0],
        show_branding: true,
        fallback_url: '',
        max_clicks: 0,
        pass_query: true,
        utm_source: '',
        utm_medium: '',
        utm_campaign: '',
        utm_term: '',
        utm_content: '',
        og_title: '',
        og_desc: '',
    };
}

export function isShortLinkTheme(value: string): value is ShortLinkTheme {
    return (SHORTLINK_THEMES as readonly string[]).includes(value);
}

export function safeUrl(raw: string): string | null {
    if (typeof raw !== 'string') {
        return null;
    }

    const trimmed = raw.trim();

    if (!trimmed) {
        return null;
    }

    const candidate = SCHEME_PATTERN.test(trimmed) ? trimmed : `https://${trimmed}`;

    if (hasWhitespaceOrControl(candidate)) {
        return null;
    }

    const authority = candidate.replace(SCHEME_PATTERN, '').split(/[/?#]/, 1)[0] ?? '';

    if (!authority || authority.includes('@')) {
        return null;
    }

    try {
        const parsed = new URL(candidate);

        if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
            return null;
        }

        if (!parsed.hostname) {
            return null;
        }

        if (parsed.username || parsed.password) {
            return null;
        }

        return parsed.toString();
    } catch {
        return null;
    }
}

export function slugify(raw: string): string {
    return raw
        .normalize('NFKD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 64)
        .replace(/-+$/g, '');
}

export function validateLinkForm(
    values: LinkFormValues,
    opts: { isNew: boolean; passwordSet: boolean; now?: Date },
): LinkFormErrors {
    const errors: LinkFormErrors = {};
    const now = opts.now ?? new Date();

    if (!safeUrl(values.target ?? '')) {
        errors.target = 'Masukkan URL tujuan yang valid.';
    }

    const slug = (values.slug ?? '').trim();

    if (slug && (slug.length < 3 || slug.length > 64 || !SLUG_PATTERN.test(slug))) {
        errors.slug = 'Slug harus 3–64 huruf kecil, angka, atau tanda hubung tunggal.';
    }

    const password = values.password ?? '';

    if (values.protected && !opts.passwordSet && password.length < 4) {
        errors.password = 'Gunakan password minimal 4 karakter.';
    }

    const expires = (values.expires ?? '').trim();

    if (expires) {
        const timestamp = Date.parse(expires);

        if (Number.isNaN(timestamp) || timestamp <= now.getTime()) {
            errors.expires = 'Pilih waktu kedaluwarsa setelah waktu aplikasi.';
        }
    }

    const fallback = (values.fallback_url ?? '').trim();

    if (fallback && !safeUrl(fallback)) {
        errors.fallback_url = 'Masukkan URL fallback yang valid.';
    }

    if (values.redirect_mode === 'timer') {
        const delay = values.delay_seconds;

        if (!Number.isInteger(delay) || delay < 1 || delay > 30) {
            errors.delay_seconds = 'Jeda 1–30 detik.';
        }
    }

    if (values.max_clicks !== undefined) {
        if (!Number.isInteger(values.max_clicks) || values.max_clicks < 0) {
            errors.max_clicks = 'Maksimal klik harus bilangan bulat 0 atau lebih.';
        }
    }

    if (values.theme_color !== undefined && !isShortLinkTheme(values.theme_color)) {
        errors.theme_color = 'Pilih tema tampilan yang valid.';
    }

    return errors;
}

export function hasErrors(errors: LinkFormErrors): boolean {
    return Object.values(errors).some(Boolean);
}

export function normalizeLinkServerErrors(raw: Record<string, string | undefined>): LinkFormErrors {
    const normalized: LinkFormErrors = {};

    for (const [key, value] of Object.entries(raw)) {
        if (typeof value !== 'string' || value.trim() === '') {
            continue;
        }

        let field = key;

        if (field.startsWith('initial_draft.')) {
            field = field.slice('initial_draft.'.length);
        }

        if (field.startsWith('draft.')) {
            field = field.slice('draft.'.length);
        }

        if (field.startsWith('link.')) {
            field = field.slice('link.'.length);
        }

        if (field.startsWith('utm.')) {
            field = `utm_${field.slice('utm.'.length)}`;
        }

        if (LINK_FORM_FIELDS.has(field)) {
            normalized[field as keyof LinkFormValues] = value;
        } else if (!normalized.form) {
            normalized.form = value;
        }
    }

    return normalized;
}

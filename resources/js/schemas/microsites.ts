import {
    DEFAULT_MICROSITE_ACCENT,
    isValidHexColor,
    normalizeHexColor,
    resolveMicrositeThemeStyle,
} from '../lib/micrositeTheme';
import type {
    MicrositeBlock,
    MicrositeBlockType,
    MicrositeContent,
    MicrositeDetailDto,
    MicrositeFaqItem,
    MicrositeLinkItem,
    MicrositeProfile,
    MicrositeSocialItem,
    MicrositeStatItem,
    MicrositeTheme,
    MicrositeThemeStyle,
} from '../types/microsites';

export const MAX_MICROSITE_BLOCKS = 20;
export const MAX_MICROSITE_LINKS = 20;
export const MAX_MICROSITE_STATS = 12;
export const MAX_MICROSITE_FAQ = 20;
export const MAX_MICROSITE_SOCIAL_ITEMS = 20;

export const MICROSITE_REVISION_CONFLICT_MESSAGE = 'Microsite berubah di tempat lain. Muat ulang sebelum menyimpan.';

// Mirrors the validation limits in `src/services/microsites.rs`.
export const MICROSITE_LIMITS = {
    title: 160,
    description: 1000,
    slugMin: 3,
    slugMax: 64,
    displayName: 120,
    headline: 160,
    bio: 2000,
    avatarUrl: 1000,
    email: 255,
    phone: 50,
    location: 160,
    blockId: 64,
    blockTitle: 160,
    heroSubtitle: 300,
    heroImageUrl: 1000,
    heroCtaLabel: 60,
    heroCtaUrl: 1000,
    textBody: 5000,
    linkLabel: 80,
    linkUrl: 1000,
    linkDescription: 200,
    contactAddress: 300,
    contactWebsite: 500,
    contactInstagram: 200,
    contactWhatsapp: 50,
    statLabel: 80,
    statValue: 40,
    faqQuestion: 200,
    faqAnswer: 1000,
    mapAddress: 300,
    mapUrl: 1000,
    mapQuery: 160,
    mapLabel: 60,
} as const;

export const MICROSITE_BLOCK_TYPES: readonly {
    value: MicrositeBlockType;
    label: string;
    description: string;
}[] = [
    { value: 'hero', label: 'Hero', description: 'Banner besar dengan judul, gambar, dan tombol aksi.' },
    { value: 'text', label: 'Teks', description: 'Paragraf atau cerita singkat dalam kartu yang mudah dibaca.' },
    { value: 'links', label: 'Tautan', description: 'Daftar tautan penting beserta deskripsi singkat.' },
    { value: 'contact', label: 'Kontak', description: 'Email, telepon, alamat, situs web, dan media sosial.' },
    { value: 'stats', label: 'Statistik', description: 'Angka atau pencapaian utama dalam kartu ringkas.' },
    { value: 'faq', label: 'FAQ', description: 'Pertanyaan yang sering diajukan beserta jawabannya.' },
    { value: 'map', label: 'Peta', description: 'Peta Google Maps dari tautan lokasi atau alamat.' },
];

const BLOCK_TYPE_LABELS: Record<string, string> = {
    hero: 'Hero',
    text: 'Teks',
    links: 'Tautan',
    contact: 'Kontak',
    stats: 'Statistik',
    faq: 'FAQ',
    map: 'Peta',
};

export function micrositeBlockTypeLabel(type: string): string {
    return BLOCK_TYPE_LABELS[type] ?? type;
}

export const MICROSITE_THEME_STYLES: readonly {
    value: MicrositeThemeStyle;
    label: string;
    description: string;
}[] = [
    { value: 'minimal', label: 'Minimal', description: 'Bersih dan netral dengan permukaan terang.' },
    { value: 'warm', label: 'Hangat', description: 'Permukaan krem lembut dengan nuansa ramah.' },
    { value: 'bold', label: 'Berani', description: 'Latar gelap kontras tinggi dengan aksen menonjol.' },
];

const THEME_STYLES: ReadonlySet<string> = new Set(['minimal', 'warm', 'bold']);

export function micrositeBlockItemLimit(type: MicrositeBlockType): number {
    if (type === 'links') {
        return MAX_MICROSITE_LINKS;
    }

    if (type === 'stats') {
        return MAX_MICROSITE_STATS;
    }

    if (type === 'faq') {
        return MAX_MICROSITE_FAQ;
    }

    return 0;
}

export function createMicrositeLinkItem(): MicrositeLinkItem {
    return { label: '', url: '', description: '' };
}

export function createMicrositeStatItem(): MicrositeStatItem {
    return { label: '', value: '' };
}

export function createMicrositeFaqItem(): MicrositeFaqItem {
    return { question: '', answer: '' };
}

export type MicrositeEditorFormValues = {
    title: string;
    description: string;
    slug: string;
    color: string;
    content: MicrositeContent;
    protected: boolean;
    password: string;
};

export type MicrositeEditorErrors = Partial<Record<string, string>> & { form?: string };

export type MicrositeCreateFormValues = {
    project_id: string;
    title: string;
    description: string;
    slug: string;
};

export type MicrositeCreateErrors = Partial<Record<'title' | 'description' | 'slug' | 'project_id' | 'form', string>>;

const SLUG_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;

function hasControlOrWhitespace(value: string): boolean {
    for (const character of value) {
        const code = character.codePointAt(0) ?? 0;

        if (code <= 0x1f || code === 0x7f || /\s/.test(character)) {
            return true;
        }
    }

    return false;
}

export function slugifyMicrositeSlug(raw: string): string {
    return raw
        .normalize('NFKD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, MICROSITE_LIMITS.slugMax)
        .replace(/-+$/g, '');
}

export function isValidMicrositeSlug(raw: string): boolean {
    const slug = raw.trim();

    return (
        slug.length >= MICROSITE_LIMITS.slugMin && slug.length <= MICROSITE_LIMITS.slugMax && SLUG_PATTERN.test(slug)
    );
}

export function isHttpUrl(value: string): boolean {
    const trimmed = value.trim();

    if (trimmed === '' || hasControlOrWhitespace(trimmed)) {
        return false;
    }

    try {
        const url = new URL(trimmed);

        return (url.protocol === 'http:' || url.protocol === 'https:') && url.hostname !== '';
    } catch {
        return false;
    }
}

// Mirrors the backend's basic email check: exactly one "@" with non-empty local and domain parts.
export function isBasicEmail(value: string): boolean {
    const trimmed = value.trim();

    if (trimmed === '' || hasControlOrWhitespace(trimmed)) {
        return false;
    }

    const at = trimmed.indexOf('@');

    if (at <= 0) {
        return false;
    }

    const domain = trimmed.slice(at + 1);

    return domain !== '' && !domain.includes('@');
}

function charCount(value: string): number {
    return Array.from(value).length;
}

export function emptyMicrositeProfile(): MicrositeProfile {
    return {
        display_name: '',
        headline: '',
        bio: '',
        avatar_url: '',
        avatarMediaId: '',
        email: '',
        phone: '',
        location: '',
        show_avatar: true,
        show_title: true,
        show_bio: true,
        show_socials: true,
        show_branding: true,
        social_items: [],
    };
}

export function defaultMicrositeTheme(): MicrositeTheme {
    return { accent: DEFAULT_MICROSITE_ACCENT, style: 'minimal', backgroundMediaId: '' };
}

function randomBlockId(): string {
    if (typeof globalThis.crypto !== 'undefined' && typeof globalThis.crypto.randomUUID === 'function') {
        try {
            return globalThis.crypto.randomUUID();
        } catch {
            // Fall back to the random suffix below when randomUUID is unavailable.
        }
    }

    return `blk-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

export function createBlockId(existingIds: Iterable<string>): string {
    const taken = new Set(existingIds);

    for (let attempt = 0; attempt < 8; attempt += 1) {
        const candidate = randomBlockId();

        if (!taken.has(candidate)) {
            return candidate;
        }
    }

    let suffix = 1;
    let candidate = randomBlockId();

    while (taken.has(candidate)) {
        candidate = `${randomBlockId()}-${suffix}`;
        suffix += 1;
    }

    return candidate;
}

export function createMicrositeBlock(type: MicrositeBlockType, existing: MicrositeBlock[]): MicrositeBlock {
    const id = createBlockId(existing.map((block) => block.id));

    if (type === 'hero') {
        return {
            id,
            type: 'hero',
            title: '',
            subtitle: '',
            image_url: '',
            cta_label: '',
            cta_url: '',
        };
    }

    if (type === 'text') {
        return { id, type: 'text', title: '', body: '' };
    }

    if (type === 'links') {
        return { id, type: 'links', title: '', items: [createMicrositeLinkItem()] };
    }

    if (type === 'contact') {
        return {
            id,
            type: 'contact',
            title: '',
            email: '',
            phone: '',
            address: '',
            website: '',
            instagram: '',
            whatsapp: '',
        };
    }

    if (type === 'stats') {
        return { id, type: 'stats', title: '', items: [createMicrositeStatItem()] };
    }

    if (type === 'map') {
        return {
            id,
            type: 'map',
            title: '',
            address: '',
            url: '',
            map_query: '',
            map_label: '',
        };
    }

    return { id, type: 'faq', title: '', items: [createMicrositeFaqItem()] };
}

function asRecord(value: unknown): Record<string, unknown> | null {
    return typeof value === 'object' && value !== null && !Array.isArray(value)
        ? (value as Record<string, unknown>)
        : null;
}

function asText(value: unknown): string {
    return typeof value === 'string' ? value : '';
}

function asArray(value: unknown): unknown[] {
    return Array.isArray(value) ? value : [];
}

function asBoolean(value: unknown, fallback: boolean): boolean {
    return typeof value === 'boolean' ? value : fallback;
}

export function normalizeMicrositeSocialItems(raw: unknown): MicrositeSocialItem[] {
    const items: MicrositeSocialItem[] = [];
    for (const entry of asArray(raw)) {
        const map = asRecord(entry);
        if (!map) {
            continue;
        }
        const id = asText(map.id).trim();
        const platform = asText(map.platform).trim();
        if (id === '' || platform === '') {
            continue;
        }
        items.push({
            id,
            platform,
            label: asText(map.label),
            icon: asText(map.icon),
            url: asText(map.url),
            active: asBoolean(map.active, true),
        });
        if (items.length >= MAX_MICROSITE_SOCIAL_ITEMS) {
            break;
        }
    }
    return items;
}

export function normalizeMicrositeProfile(raw: unknown): MicrositeProfile {
    const map = asRecord(raw) ?? {};

    return {
        display_name: asText(map.display_name),
        headline: asText(map.headline),
        bio: asText(map.bio),
        avatar_url: asText(map.avatar_url),
        avatarMediaId: asText(map.avatarMediaId) || asText(map.avatar_media_id),
        email: asText(map.email),
        phone: asText(map.phone),
        location: asText(map.location),
        show_avatar: asBoolean(map.show_avatar, true),
        show_title: asBoolean(map.show_title, true),
        show_bio: asBoolean(map.show_bio, true),
        show_socials: asBoolean(map.show_socials, true),
        show_branding: asBoolean(map.show_branding, true),
        social_items: normalizeMicrositeSocialItems(map.social_items),
    };
}

export function normalizeMicrositeTheme(raw: unknown, fallbackAccent = DEFAULT_MICROSITE_ACCENT): MicrositeTheme {
    const map = asRecord(raw) ?? {};
    const accent =
        normalizeHexColor(asText(map.accent)) ?? normalizeHexColor(fallbackAccent) ?? DEFAULT_MICROSITE_ACCENT;

    return {
        accent,
        style: resolveMicrositeThemeStyle(asText(map.style)),
        backgroundMediaId: asText(map.backgroundMediaId) || asText(map.background_media_id),
    };
}

function normalizeLinkItem(raw: unknown): MicrositeLinkItem {
    const map = asRecord(raw) ?? {};

    return {
        label: asText(map.label),
        url: asText(map.url),
        description: asText(map.description),
    };
}

function normalizeStatItem(raw: unknown): MicrositeStatItem {
    const map = asRecord(raw) ?? {};

    return { label: asText(map.label), value: asText(map.value) };
}

function normalizeFaqItem(raw: unknown): MicrositeFaqItem {
    const map = asRecord(raw) ?? {};

    return { question: asText(map.question), answer: asText(map.answer) };
}

function normalizeBlockId(raw: unknown, index: number, type: string, seen: Set<string>): string {
    const rawId = asText(raw).trim();
    const base = rawId.slice(0, MICROSITE_LIMITS.blockId) || `blok-${index + 1}-${type}`;
    let candidate = base;
    let suffix = 2;

    while (seen.has(candidate)) {
        const suffixText = `-${suffix}`;
        candidate = `${base.slice(0, MICROSITE_LIMITS.blockId - suffixText.length)}${suffixText}`;
        suffix += 1;
    }

    seen.add(candidate);

    return candidate;
}

export function normalizeMicrositeBlock(
    raw: unknown,
    index: number,
    seenIds: Set<string> = new Set<string>(),
): MicrositeBlock | null {
    const map = asRecord(raw);

    if (!map) {
        return null;
    }

    const type = asText(map.type);

    if (
        type !== 'hero' &&
        type !== 'text' &&
        type !== 'links' &&
        type !== 'contact' &&
        type !== 'stats' &&
        type !== 'faq' &&
        type !== 'map'
    ) {
        return null;
    }

    const id = normalizeBlockId(map.id, index, type, seenIds);

    if (type === 'hero') {
        return {
            id,
            type: 'hero',
            title: asText(map.title),
            subtitle: asText(map.subtitle),
            image_url: asText(map.image_url),
            cta_label: asText(map.cta_label),
            cta_url: asText(map.cta_url),
        };
    }

    if (type === 'text') {
        return {
            id,
            type: 'text',
            title: asText(map.title),
            body: asText(map.body),
            protected: map.protected === true,
            protectedKeySet: map.protectedKeySet === true,
            passcode: asText(map.passcode),
            locked: map.locked === true,
        };
    }

    if (type === 'links') {
        return {
            id,
            type: 'links',
            title: asText(map.title),
            items: asArray(map.items).map(normalizeLinkItem),
        };
    }

    if (type === 'contact') {
        return {
            id,
            type: 'contact',
            title: asText(map.title),
            email: asText(map.email),
            phone: asText(map.phone),
            address: asText(map.address),
            website: asText(map.website),
            instagram: asText(map.instagram),
            whatsapp: asText(map.whatsapp),
        };
    }

    if (type === 'stats') {
        return {
            id,
            type: 'stats',
            title: asText(map.title),
            items: asArray(map.items).map(normalizeStatItem),
        };
    }

    if (type === 'map') {
        return {
            id,
            type: 'map',
            title: asText(map.title),
            address: asText(map.address),
            url: asText(map.url),
            map_query: asText(map.map_query) || asText(map.mapQuery),
            map_label: asText(map.map_label) || asText(map.mapLabel),
        };
    }

    return {
        id,
        type: 'faq',
        title: asText(map.title),
        items: asArray(map.items).map(normalizeFaqItem),
    };
}

export function normalizeMicrositeContent(raw: unknown, opts: { accent?: string | null } = {}): MicrositeContent {
    const map = asRecord(raw) ?? {};
    const theme = normalizeMicrositeTheme(map.theme, opts.accent ?? DEFAULT_MICROSITE_ACCENT);
    const seenIds = new Set<string>();
    const blocks: MicrositeBlock[] = [];

    asArray(map.blocks).forEach((item, index) => {
        const block = normalizeMicrositeBlock(item, index, seenIds);

        if (block) {
            blocks.push(block);
        }
    });

    return {
        profile: normalizeMicrositeProfile(map.profile),
        theme,
        blocks,
    };
}

export function micrositeEditorValuesFromDetail(detail: MicrositeDetailDto): MicrositeEditorFormValues {
    const microsite = detail.microsite;
    const fallbackAccent = normalizeHexColor(microsite.color) ?? DEFAULT_MICROSITE_ACCENT;
    const content = normalizeMicrositeContent(detail.content, { accent: fallbackAccent });
    const accent = normalizeHexColor(content.theme.accent) ?? fallbackAccent;

    return {
        title: microsite.title ?? '',
        description: microsite.description ?? '',
        slug: microsite.slug ?? '',
        color: accent,
        protected: detail.protected === true,
        password: '',
        content: {
            profile: { ...content.profile },
            theme: { ...content.theme, accent },
            blocks: content.blocks,
        },
    };
}

export function createDefaultMicrositeCreateValues(): MicrositeCreateFormValues {
    return { project_id: '', title: '', description: '', slug: '' };
}

export function hasErrors(errors: Record<string, string | undefined>): boolean {
    return Object.values(errors).some((value) => typeof value === 'string' && value.trim() !== '');
}

const MEDIA_ID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function validateMediaIdField(errors: MicrositeEditorErrors, key: string, value: string, label: string): void {
    const trimmed = (value ?? '').trim();

    if (trimmed !== '' && !MEDIA_ID_PATTERN.test(trimmed)) {
        errors[key] = `${label} tidak valid.`;
    }
}

function validateText(
    errors: MicrositeEditorErrors,
    key: string,
    value: string,
    max: number,
    label: string,
    required = false,
): void {
    const trimmed = (value ?? '').trim();

    if (trimmed === '') {
        if (required) {
            errors[key] ??= `${label} wajib diisi.`;
        }

        return;
    }

    if (charCount(trimmed) > max) {
        errors[key] ??= `${label} maksimal ${max} karakter.`;
    }
}

function validateUrlField(
    errors: MicrositeEditorErrors,
    key: string,
    value: string,
    max: number,
    label: string,
    required = false,
): void {
    const trimmed = (value ?? '').trim();

    if (trimmed === '') {
        if (required) {
            errors[key] ??= `${label} wajib diisi.`;
        }

        return;
    }

    if (charCount(trimmed) > max) {
        errors[key] ??= `${label} maksimal ${max} karakter.`;
        return;
    }

    if (!isHttpUrl(trimmed)) {
        errors[key] ??= `${label} harus berupa URL http atau https yang valid.`;
    }
}

function validateEmailField(
    errors: MicrositeEditorErrors,
    key: string,
    value: string,
    max: number,
    label: string,
): void {
    const trimmed = (value ?? '').trim();

    if (trimmed === '') {
        return;
    }

    if (charCount(trimmed) > max) {
        errors[key] ??= `${label} maksimal ${max} karakter.`;
        return;
    }

    if (!isBasicEmail(trimmed)) {
        errors[key] ??= `Format ${label.toLowerCase()} tidak valid.`;
    }
}

function validateBlock(
    block: MicrositeBlock,
    index: number,
    errors: MicrositeEditorErrors,
    seenIds: Set<string>,
): void {
    const prefix = `block-${index}`;
    const id = (block.id ?? '').trim();

    if (id === '') {
        errors[prefix] ??= 'ID blok wajib diisi.';
    } else if (charCount(id) > MICROSITE_LIMITS.blockId) {
        errors[prefix] ??= `ID blok maksimal ${MICROSITE_LIMITS.blockId} karakter.`;
    } else if (seenIds.has(id)) {
        errors[prefix] ??= `ID blok "${id}" duplikat.`;
    } else {
        seenIds.add(id);
    }

    const titleKey = `${prefix}-title`;
    validateText(errors, titleKey, block.title, MICROSITE_LIMITS.blockTitle, 'Judul blok');

    if (block.type === 'hero') {
        if ((block.title ?? '').trim() === '') {
            errors[titleKey] ??= 'Judul hero wajib diisi.';
        }

        validateText(errors, `${prefix}-subtitle`, block.subtitle, MICROSITE_LIMITS.heroSubtitle, 'Subjudul');
        validateUrlField(errors, `${prefix}-image_url`, block.image_url, MICROSITE_LIMITS.heroImageUrl, 'URL gambar');
        validateText(errors, `${prefix}-cta_label`, block.cta_label, MICROSITE_LIMITS.heroCtaLabel, 'Label tombol');
        validateUrlField(errors, `${prefix}-cta_url`, block.cta_url, MICROSITE_LIMITS.heroCtaUrl, 'URL tombol');
        return;
    }

    if (block.type === 'text') {
        validateText(errors, `${prefix}-body`, block.body, MICROSITE_LIMITS.textBody, 'Isi teks', true);
        return;
    }

    if (block.type === 'links') {
        const items = Array.isArray(block.items) ? block.items : [];

        if (items.length > MAX_MICROSITE_LINKS) {
            errors[`${prefix}-items`] ??= `Maksimal ${MAX_MICROSITE_LINKS} tautan per blok.`;
        }

        items.forEach((item, itemIndex) => {
            const itemPrefix = `${prefix}-item-${itemIndex}`;
            validateText(errors, `${itemPrefix}-label`, item.label, MICROSITE_LIMITS.linkLabel, 'Label tautan', true);
            validateUrlField(errors, `${itemPrefix}-url`, item.url, MICROSITE_LIMITS.linkUrl, 'URL tautan', true);
            validateText(
                errors,
                `${itemPrefix}-description`,
                item.description,
                MICROSITE_LIMITS.linkDescription,
                'Deskripsi tautan',
            );
        });
        return;
    }

    if (block.type === 'contact') {
        validateEmailField(errors, `${prefix}-email`, block.email, MICROSITE_LIMITS.email, 'Email');
        validateText(errors, `${prefix}-phone`, block.phone, MICROSITE_LIMITS.phone, 'Telepon');
        validateText(errors, `${prefix}-address`, block.address, MICROSITE_LIMITS.contactAddress, 'Alamat');
        validateUrlField(errors, `${prefix}-website`, block.website, MICROSITE_LIMITS.contactWebsite, 'Situs web');
        validateText(errors, `${prefix}-instagram`, block.instagram, MICROSITE_LIMITS.contactInstagram, 'Instagram');
        validateText(errors, `${prefix}-whatsapp`, block.whatsapp, MICROSITE_LIMITS.contactWhatsapp, 'WhatsApp');
        return;
    }

    if (block.type === 'stats') {
        const items = Array.isArray(block.items) ? block.items : [];

        if (items.length > MAX_MICROSITE_STATS) {
            errors[`${prefix}-items`] ??= `Maksimal ${MAX_MICROSITE_STATS} item statistik per blok.`;
        }

        items.forEach((item, itemIndex) => {
            const itemPrefix = `${prefix}-item-${itemIndex}`;
            validateText(
                errors,
                `${itemPrefix}-label`,
                item.label,
                MICROSITE_LIMITS.statLabel,
                'Label statistik',
                true,
            );
            validateText(
                errors,
                `${itemPrefix}-value`,
                item.value,
                MICROSITE_LIMITS.statValue,
                'Nilai statistik',
                true,
            );
        });
        return;
    }

    if (block.type === 'map') {
        validateText(errors, `${prefix}-address`, block.address, MICROSITE_LIMITS.mapAddress, 'Alamat lokasi');
        validateUrlField(errors, `${prefix}-url`, block.url, MICROSITE_LIMITS.mapUrl, 'URL Google Maps');
        validateText(errors, `${prefix}-map_query`, block.map_query, MICROSITE_LIMITS.mapQuery, 'Query peta');
        validateText(errors, `${prefix}-map_label`, block.map_label, MICROSITE_LIMITS.mapLabel, 'Label tautan peta');
        return;
    }

    const items = Array.isArray(block.items) ? block.items : [];

    if (items.length > MAX_MICROSITE_FAQ) {
        errors[`${prefix}-items`] ??= `Maksimal ${MAX_MICROSITE_FAQ} item FAQ per blok.`;
    }

    items.forEach((item, itemIndex) => {
        const itemPrefix = `${prefix}-item-${itemIndex}`;
        validateText(errors, `${itemPrefix}-question`, item.question, MICROSITE_LIMITS.faqQuestion, 'Pertanyaan', true);
        validateText(errors, `${itemPrefix}-answer`, item.answer, MICROSITE_LIMITS.faqAnswer, 'Jawaban', true);
    });
}

export function validateMicrositeCreateForm(values: MicrositeCreateFormValues): MicrositeCreateErrors {
    const errors: MicrositeCreateErrors = {};
    const title = values.title.trim();
    const description = values.description.trim();
    const slug = values.slug.trim();

    if (title === '') {
        errors.title = 'Judul microsite wajib diisi.';
    } else if (charCount(title) > MICROSITE_LIMITS.title) {
        errors.title = `Judul microsite maksimal ${MICROSITE_LIMITS.title} karakter.`;
    }

    if (charCount(description) > MICROSITE_LIMITS.description) {
        errors.description = `Deskripsi maksimal ${MICROSITE_LIMITS.description} karakter.`;
    }

    if (slug !== '' && !isValidMicrositeSlug(slug)) {
        errors.slug = 'Slug harus 3–64 huruf kecil, angka, atau tanda hubung tunggal.';
    }

    return errors;
}

export function validateMicrositeEditorForm(
    values: MicrositeEditorFormValues,
    opts: { forPublish?: boolean } = {},
): MicrositeEditorErrors {
    const errors: MicrositeEditorErrors = {};
    const title = values.title.trim();
    const slug = values.slug.trim();

    if (title === '') {
        errors.title = 'Judul microsite wajib diisi.';
    } else if (charCount(title) > MICROSITE_LIMITS.title) {
        errors.title = `Judul microsite maksimal ${MICROSITE_LIMITS.title} karakter.`;
    }

    if (charCount(values.description.trim()) > MICROSITE_LIMITS.description) {
        errors.description = `Deskripsi maksimal ${MICROSITE_LIMITS.description} karakter.`;
    }

    if (slug === '') {
        if (opts.forPublish) {
            errors.slug = 'Slug wajib diisi sebelum menerbitkan.';
        }
    } else if (!isValidMicrositeSlug(slug)) {
        errors.slug = 'Slug harus 3–64 huruf kecil, angka, atau tanda hubung tunggal.';
    }

    const profile = values.content.profile;
    validateText(errors, 'profile.display_name', profile.display_name, MICROSITE_LIMITS.displayName, 'Nama tampilan');
    validateText(errors, 'profile.headline', profile.headline, MICROSITE_LIMITS.headline, 'Headline');
    validateText(errors, 'profile.bio', profile.bio, MICROSITE_LIMITS.bio, 'Bio');
    validateUrlField(errors, 'profile.avatar_url', profile.avatar_url, MICROSITE_LIMITS.avatarUrl, 'URL avatar');
    validateMediaIdField(errors, 'profile.avatarMediaId', profile.avatarMediaId, 'ID media avatar');
    validateMediaIdField(errors, 'theme.backgroundMediaId', values.content.theme.backgroundMediaId, 'ID media latar');
    validateEmailField(errors, 'profile.email', profile.email, MICROSITE_LIMITS.email, 'Email');
    validateText(errors, 'profile.phone', profile.phone, MICROSITE_LIMITS.phone, 'Telepon');
    validateText(errors, 'profile.location', profile.location, MICROSITE_LIMITS.location, 'Lokasi');

    if (!isValidHexColor(values.content.theme.accent)) {
        errors['theme.accent'] = 'Warna aksen harus berformat heksadesimal #RRGGBB.';
    }

    if (!THEME_STYLES.has(values.content.theme.style)) {
        errors['theme.style'] = 'Gaya tampilan harus Minimal, Hangat, atau Berani.';
    }

    const blocks = Array.isArray(values.content.blocks) ? values.content.blocks : [];

    if (blocks.length > MAX_MICROSITE_BLOCKS) {
        errors.blocks = `Microsite maksimal ${MAX_MICROSITE_BLOCKS} blok.`;
    }

    const seenBlockIds = new Set<string>();

    blocks.forEach((block, index) => validateBlock(block, index, errors, seenBlockIds));

    return errors;
}

export function buildMicrositeCreatePayload(values: MicrositeCreateFormValues) {
    const slug = values.slug.trim();

    return {
        project_id: values.project_id ? values.project_id : null,
        title: values.title.trim(),
        description: values.description.trim(),
        ...(slug !== '' ? { slug } : {}),
    };
}

function defaultDisplayName(title: string): string {
    return Array.from(title.trim()).slice(0, MICROSITE_LIMITS.displayName).join('').trim();
}

function trimBlock(block: MicrositeBlock): MicrositeBlock {
    const id = block.id.trim();

    if (block.type === 'hero') {
        return {
            id,
            type: 'hero',
            title: block.title.trim(),
            subtitle: block.subtitle.trim(),
            image_url: block.image_url.trim(),
            cta_label: block.cta_label.trim(),
            cta_url: block.cta_url.trim(),
        };
    }

    if (block.type === 'text') {
        const passcode = (block.passcode ?? '').trim();
        return {
            id,
            type: 'text',
            title: block.title.trim(),
            body: block.body.trim(),
            protected: block.protected === true,
            ...(passcode !== '' ? { passcode } : {}),
        };
    }

    if (block.type === 'links') {
        return {
            id,
            type: 'links',
            title: block.title.trim(),
            items: (block.items ?? []).map((item) => ({
                label: item.label.trim(),
                url: item.url.trim(),
                description: item.description.trim(),
            })),
        };
    }

    if (block.type === 'contact') {
        return {
            id,
            type: 'contact',
            title: block.title.trim(),
            email: block.email.trim(),
            phone: block.phone.trim(),
            address: block.address.trim(),
            website: block.website.trim(),
            instagram: block.instagram.trim(),
            whatsapp: block.whatsapp.trim(),
        };
    }

    if (block.type === 'stats') {
        return {
            id,
            type: 'stats',
            title: block.title.trim(),
            items: (block.items ?? []).map((item) => ({ label: item.label.trim(), value: item.value.trim() })),
        };
    }

    if (block.type === 'map') {
        return {
            id,
            type: 'map',
            title: block.title.trim(),
            address: block.address.trim(),
            url: block.url.trim(),
            map_query: block.map_query.trim(),
            map_label: block.map_label.trim(),
        };
    }

    return {
        id,
        type: 'faq',
        title: block.title.trim(),
        items: (block.items ?? []).map((item) => ({
            question: item.question.trim(),
            answer: item.answer.trim(),
        })),
    };
}

function buildContentSnapshot(values: MicrositeEditorFormValues) {
    const title = values.title.trim();
    const accent =
        normalizeHexColor(values.content.theme.accent) ?? normalizeHexColor(values.color) ?? DEFAULT_MICROSITE_ACCENT;
    const profile = values.content.profile;
    const displayName = profile.display_name.trim() || defaultDisplayName(title);
    const avatarMediaId = (profile.avatarMediaId ?? '').trim();
    const backgroundMediaId = (values.content.theme.backgroundMediaId ?? '').trim();

    return {
        profile: {
            display_name: displayName,
            headline: profile.headline.trim(),
            bio: profile.bio.trim(),
            avatar_url: profile.avatar_url.trim(),
            ...(avatarMediaId !== '' ? { avatarMediaId } : {}),
            email: profile.email.trim(),
            phone: profile.phone.trim(),
            location: profile.location.trim(),
            show_avatar: profile.show_avatar !== false,
            show_title: profile.show_title !== false,
            show_bio: profile.show_bio !== false,
            show_socials: profile.show_socials !== false,
            show_branding: profile.show_branding !== false,
            social_items: (Array.isArray(profile.social_items) ? profile.social_items : []).map((item) => ({
                id: item.id.trim(),
                platform: item.platform.trim(),
                label: item.label.trim(),
                icon: item.icon.trim(),
                url: item.url.trim(),
                active: item.active !== false,
            })),
        },
        theme: {
            accent,
            style: values.content.theme.style,
            ...(backgroundMediaId !== '' ? { backgroundMediaId } : {}),
        },
        blocks: (Array.isArray(values.content.blocks) ? values.content.blocks : []).map(trimBlock),
    };
}

export function buildMicrositeDraftPayload(values: MicrositeEditorFormValues, expectedRevision: number) {
    const content = buildContentSnapshot(values);

    const password = values.password.trim();

    return {
        expected_revision: expectedRevision,
        title: values.title.trim(),
        description: values.description.trim(),
        slug: values.slug.trim(),
        color: content.theme.accent,
        content,
        protected: values.protected,
        ...(password !== '' ? { password } : {}),
    };
}

export function micrositeEditorSnapshot(values: MicrositeEditorFormValues): string {
    const content = buildContentSnapshot(values);

    return JSON.stringify({
        title: values.title.trim(),
        description: values.description.trim(),
        slug: values.slug.trim(),
        color: content.theme.accent,
        protected: values.protected,
        passwordEntered: values.password.trim() !== '',
        content,
    });
}

export function isMicrositeDirty(values: MicrositeEditorFormValues, detail: MicrositeDetailDto): boolean {
    return micrositeEditorSnapshot(values) !== micrositeEditorSnapshot(micrositeEditorValuesFromDetail(detail));
}

function cleanErrorMessage(value: unknown): string | null {
    return typeof value === 'string' && value.trim() !== '' ? value.trim() : null;
}

function localizeMicrositeMessage(raw: string): string {
    const message = raw.trim();
    const lowered = message.toLowerCase();

    if (lowered.includes('slug is already in use')) {
        return 'Slug sudah digunakan oleh microsite aktif lain. Pilih slug lain.';
    }

    if (lowered.includes('slug must be 3-64')) {
        return 'Slug harus 3–64 huruf kecil, angka, atau tanda hubung tunggal.';
    }

    if (lowered.includes('accent must be a #rrggbb') || lowered.includes('color must be a #rrggbb')) {
        return 'Warna aksen harus berformat heksadesimal #RRGGBB.';
    }

    if (lowered.includes('style must be one of')) {
        return 'Gaya tampilan harus Minimal, Hangat, atau Berani.';
    }

    if (lowered === 'title is required') {
        return 'Judul microsite wajib diisi.';
    }

    if (lowered === 'password is required') {
        return 'Kata sandi wajib diisi untuk melindungi microsite.';
    }

    if (lowered.includes('title may not be greater than 160')) {
        return 'Judul microsite maksimal 160 karakter.';
    }

    if (lowered.includes('description may not be greater than 1000')) {
        return 'Deskripsi maksimal 1000 karakter.';
    }

    return message
        .replace(/blocks\[(\d+)\]/gi, (_match, index: string) => `Blok #${Number.parseInt(index, 10) + 1}`)
        .replace(/items\[(\d+)\]/gi, (_match, index: string) => `item #${Number.parseInt(index, 10) + 1}`)
        .replace(/ is required/gi, ' wajib diisi')
        .replace(/ may not be greater than (\d+) characters/gi, ' maksimal $1 karakter')
        .replace(/ may not have more than (\d+) items/gi, ' maksimal $1 item')
        .replace(/ must be a valid http or https URL/gi, ' harus berupa URL http atau https yang valid')
        .replace(/ must be a valid email address/gi, ' harus berupa alamat email yang valid')
        .replace(/ must not contain control characters/gi, ' tidak boleh berisi karakter kontrol')
        .replace(/ has duplicate id/gi, ' memiliki ID duplikat')
        .replace(/ has unknown type/gi, ' memiliki tipe yang tidak dikenal');
}

export function isMicrositeRevisionConflict(raw: Record<string, string | undefined> | null | undefined): boolean {
    if (!raw) {
        return false;
    }

    return Object.entries(raw).some(([key, value]) => {
        const loweredKey = key.toLowerCase();
        const text = `${loweredKey} ${typeof value === 'string' ? value : ''}`.toLowerCase();

        return (
            loweredKey === 'expected_revision' ||
            loweredKey === 'revision' ||
            loweredKey.endsWith('.expected_revision') ||
            text.includes('revision_conflict') ||
            text.includes('revision conflict') ||
            text.includes('conflict') ||
            text.includes('konflik') ||
            text.includes('di tempat lain')
        );
    });
}

export function firstErrorMessage(
    errors: Record<string, string | undefined> | null | undefined,
    fallback: string | null = null,
): string | null {
    if (!errors) {
        return fallback;
    }

    for (const value of Object.values(errors)) {
        const message = cleanErrorMessage(value);

        if (message) {
            return localizeMicrositeMessage(message);
        }
    }

    return fallback;
}

export function normalizeMicrositeCreateServerErrors(
    raw: Record<string, string | undefined> | null | undefined,
): MicrositeCreateErrors {
    const errors: MicrositeCreateErrors = {};

    if (!raw) {
        return errors;
    }

    const fields: ReadonlySet<string> = new Set(['title', 'description', 'slug', 'project_id']);

    for (const [rawKey, rawValue] of Object.entries(raw)) {
        const cleaned = cleanErrorMessage(rawValue);

        if (!cleaned) {
            continue;
        }

        const message = localizeMicrositeMessage(cleaned);
        let key = rawKey.toLowerCase().replace(/^microsite\./, '');

        if (key.startsWith('draft.')) {
            key = key.slice('draft.'.length);
        }

        if (fields.has(key)) {
            const target = key as keyof MicrositeCreateErrors;

            if (!errors[target]) {
                errors[target] = message;
            }
        } else if (!errors.form) {
            errors.form = message;
        }
    }

    return errors;
}

const PROFILE_SERVER_FIELDS: ReadonlySet<string> = new Set([
    'display_name',
    'headline',
    'bio',
    'avatar_url',
    'avatarMediaId',
    'email',
    'phone',
    'location',
]);

const BLOCK_SCALAR_FIELDS: ReadonlySet<string> = new Set([
    'title',
    'subtitle',
    'image_url',
    'cta_label',
    'cta_url',
    'body',
    'email',
    'phone',
    'address',
    'website',
    'instagram',
    'whatsapp',
]);

const EMBEDDED_BLOCK_PATH = /blocks\[(\d+)\](?:\.items\[(\d+)\])?(?:\.([a-z_]+))?/i;

function applyServerError(errors: MicrositeEditorErrors, rawKey: string, message: string): void {
    let key = rawKey
        .toLowerCase()
        .trim()
        .replace(/\[(\d+)\]/g, '.$1');
    let changed = true;

    while (changed) {
        changed = false;

        for (const prefix of ['draft.', 'microsite.', 'microsite_draft.']) {
            if (key.startsWith(prefix)) {
                key = key.slice(prefix.length);
                changed = true;
            }
        }

        if (key.startsWith('content.')) {
            key = key.slice('content.'.length);
            changed = true;
        }
    }

    if (key === 'title' || key === 'description' || key === 'slug') {
        errors[key] ??= message;
        return;
    }

    if (key === 'color') {
        errors['theme.accent'] ??= message;
        return;
    }

    if (key.startsWith('profile.')) {
        const field = key.slice('profile.'.length).split('.')[0] ?? '';

        if (PROFILE_SERVER_FIELDS.has(field)) {
            errors[`profile.${field}`] ??= message;
        } else {
            errors.form ??= message;
        }

        return;
    }

    if (key === 'theme' || key.startsWith('theme.')) {
        const field = key === 'theme' ? '' : key.slice('theme.'.length).split('.')[0];

        if (field === 'accent') {
            errors['theme.accent'] ??= message;
        } else if (field === 'style') {
            errors['theme.style'] ??= message;
        } else if (field === 'backgroundMediaId') {
            errors['theme.backgroundMediaId'] ??= message;
        } else {
            errors.form ??= message;
        }

        return;
    }

    if (key === 'content') {
        errors.form ??= message;
        return;
    }

    const blockMatch = /^blocks(?:\.(\d+))?(?:\.(.*))?$/.exec(key);

    if (blockMatch) {
        const indexText = blockMatch[1];
        const sub = blockMatch[2] ?? '';

        if (indexText === undefined) {
            errors.blocks ??= message;
            return;
        }

        const index = Number.parseInt(indexText, 10);

        if (sub === '') {
            errors[`block-${index}`] ??= message;
            return;
        }

        const parts = sub.split('.').filter(Boolean);

        if (parts[0] === 'items') {
            const itemIndexText = parts[1];
            const itemField = parts[2];

            if (
                itemIndexText !== undefined &&
                /^\d+$/.test(itemIndexText) &&
                itemField &&
                /^[a-z_]+$/.test(itemField)
            ) {
                errors[`block-${index}-item-${itemIndexText}-${itemField}`] ??= message;
            } else {
                errors[`block-${index}-items`] ??= message;
            }

            return;
        }

        const field = parts[0] ?? '';

        if (BLOCK_SCALAR_FIELDS.has(field)) {
            errors[`block-${index}-${field}`] ??= message;
        } else {
            errors[`block-${index}`] ??= message;
        }

        return;
    }

    if (key === 'blocks' || key.startsWith('blocks.')) {
        errors.blocks ??= message;
        return;
    }

    if (key === 'form' || key === 'general' || key === 'error' || key === 'publication' || key === 'request') {
        errors.form ??= message;
        return;
    }

    errors.form ??= message;
}

export function normalizeMicrositeServerErrors(
    raw: Record<string, string | undefined> | null | undefined,
): MicrositeEditorErrors {
    const errors: MicrositeEditorErrors = {};

    if (!raw) {
        return errors;
    }

    const conflict = isMicrositeRevisionConflict(raw);

    for (const [rawKey, rawValue] of Object.entries(raw)) {
        const cleaned = cleanErrorMessage(rawValue);

        if (!cleaned) {
            continue;
        }

        const message = localizeMicrositeMessage(cleaned);
        const loweredKey = rawKey.toLowerCase();
        const embedded = EMBEDDED_BLOCK_PATH.exec(cleaned);

        if (
            embedded &&
            (loweredKey === 'content.blocks' || loweredKey === 'blocks' || loweredKey.endsWith('.blocks'))
        ) {
            const index = Number.parseInt(embedded[1], 10);
            const itemIndex = embedded[2];
            const field = embedded[3]?.toLowerCase();
            let target: string;

            if (itemIndex !== undefined) {
                target = field ? `block-${index}-item-${itemIndex}-${field}` : `block-${index}-items`;
            } else if (field) {
                target =
                    field === 'items'
                        ? `block-${index}-items`
                        : BLOCK_SCALAR_FIELDS.has(field)
                          ? `block-${index}-${field}`
                          : `block-${index}`;
            } else {
                target = `block-${index}`;
            }

            errors[target] ??= message;
            continue;
        }

        applyServerError(errors, rawKey, message);
    }

    if (conflict) {
        errors.form = MICROSITE_REVISION_CONFLICT_MESSAGE;
    }

    return errors;
}

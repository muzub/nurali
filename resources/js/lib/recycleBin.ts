// Shared, render-free helpers for the Recycle Bin page and its dialogs.
import type { RecycleItem, TrashPolicy } from '../types/recycleBin';

export type TrashModuleTone = 'emerald' | 'sky' | 'amber' | 'violet' | 'neutral';
export type TrashHttpAction = 'restore' | 'purge' | 'policy';

export interface TrashModuleMeta {
    label: string;
    tone: TrashModuleTone;
}

export interface RecycleFilters {
    module: string | null;
    project_id: string | null;
}

export interface TrashModuleOption {
    value: string;
    label: string;
}

export interface TrashHttpExceptionLike {
    status?: number;
    data?: unknown;
}

export interface PolicyFormErrors {
    retention_days?: string;
    acknowledge_permanent_deletion?: string;
}

export interface PolicySubmissionErrors {
    fields: PolicyFormErrors;
    general: string | null;
}

export const PURGE_CONFIRMATION_PHRASE = 'PERMANENT DELETE';
export const MIN_RETENTION_DAYS = 7;
export const MAX_RETENTION_DAYS = 365;
export const DEFAULT_RETENTION_DAYS = 30;
export const NETWORK_ERROR_MESSAGE = 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.';

export const EMPTY_RECYCLE_FILTERS: RecycleFilters = { module: null, project_id: null };

export const DEFAULT_TRASH_POLICY: TrashPolicy = {
    auto_purge: false,
    retention_days: DEFAULT_RETENTION_DAYS,
    updated_at: null,
};

export const TRASH_MODULE_OPTIONS: readonly TrashModuleOption[] = [
    { value: '', label: 'Semua' },
    { value: 'pages', label: 'Pages' },
    { value: 'links', label: 'Links' },
    { value: 'masters', label: 'Masters' },
];

// Modules the backend accepts as a `module` filter value (microsites are listed without a filter pill).
const KNOWN_MODULE_FILTERS: readonly string[] = ['pages', 'links', 'masters'];
const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const HEX_COLOR_PATTERN = /^#[0-9a-fA-F]{6}$/;
const CODE_LIKE_PATTERN = /^[A-Z0-9_.:/-]+$/;
const CONFLICT_PATTERN = /revision[_ ]?conflict|conflict|konflik/i;

function clean(value: string | null | undefined): string {
    return typeof value === 'string' ? value.trim() : '';
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function safeCount(value: number | null | undefined): number {
    return typeof value === 'number' && Number.isFinite(value) && value > 0 ? Math.trunc(value) : 0;
}

export function formatCount(value: number | null | undefined): string {
    return safeCount(value).toLocaleString('id-ID');
}

export function normalizeHexColor(value: string | null | undefined): string | null {
    const color = clean(value);

    return HEX_COLOR_PATTERN.test(color) ? color : null;
}

export function trashModuleMeta(module: string | null | undefined): TrashModuleMeta {
    switch (clean(module).toLowerCase()) {
        case 'pages':
        case 'page':
            return { label: 'Pages', tone: 'emerald' };
        case 'links':
        case 'link':
            return { label: 'Links', tone: 'sky' };
        case 'masters':
        case 'master':
        case 'masterdata':
        case 'dataset':
        case 'datasets':
            return { label: 'Masters', tone: 'amber' };
        case 'microsites':
        case 'microsite':
            return { label: 'Microsites', tone: 'violet' };
        default:
            return { label: clean(module) || 'Item', tone: 'neutral' };
    }
}

export function recycleItemTitle(item: Pick<RecycleItem, 'title' | 'slug'>): string {
    return clean(item.title) || clean(item.slug) || 'Tanpa judul';
}

export function recycleItemSlug(item: Pick<RecycleItem, 'slug'>): string {
    return clean(item.slug);
}

export function recycleItemActor(item: Pick<RecycleItem, 'deleted_by_name' | 'deleted_name'>): string {
    return clean(item.deleted_by_name) || clean(item.deleted_name);
}

export function recycleItemProject(item: Pick<RecycleItem, 'project_name'>): string {
    return clean(item.project_name);
}

// Appends a cursor page while skipping items that are already listed (cursor drift).
export function mergeRecycleItems(existing: RecycleItem[], incoming: RecycleItem[]): RecycleItem[] {
    if (incoming.length === 0) {
        return existing;
    }

    const seen = new Set(existing.map((item) => item.id));
    const appended = incoming.filter((item) => !seen.has(item.id));

    return appended.length === 0 ? existing : [...existing, ...appended];
}

export function normalizeRecycleFilters(filters: Partial<RecycleFilters> | null | undefined): RecycleFilters {
    const module = clean(filters?.module).toLowerCase();
    const projectId = clean(filters?.project_id);

    return {
        module: module === '' || module === 'all' ? null : module,
        project_id: projectId === '' ? null : projectId,
    };
}

export function countActiveRecycleFilters(filters: RecycleFilters | null | undefined): number {
    if (!filters) {
        return 0;
    }

    return [filters.module, filters.project_id].filter((value) => {
        const token = clean(value).toLowerCase();

        return token !== '' && token !== 'all';
    }).length;
}

// Query params for normal navigation: echoed server filters are kept, while empty values and
// `cursor` are omitted so the list restarts at the first page.
export function recycleBinParams(
    filters: RecycleFilters | null | undefined,
    overrides: Partial<RecycleFilters> = {},
): Record<string, string> {
    const merged: RecycleFilters = { ...EMPTY_RECYCLE_FILTERS, ...filters, ...overrides };
    const params: Record<string, string> = {};
    const module = clean(merged.module).toLowerCase();

    if (module !== '' && module !== 'all') {
        params.module = module;
    }

    const projectId = clean(merged.project_id);

    if (projectId !== '') {
        params.project_id = projectId;
    }

    return params;
}

// Recovery params for the error state: drops values the backend is known to reject so
// "Coba lagi" cannot be trapped in a failure loop by an invalid filter pasted into the URL.
export function sanitizedRecycleBinParams(filters: RecycleFilters | null | undefined): Record<string, string> {
    const params: Record<string, string> = {};
    const module = clean(filters?.module).toLowerCase();

    if (KNOWN_MODULE_FILTERS.includes(module)) {
        params.module = module;
    }

    const projectId = clean(filters?.project_id);

    if (UUID_PATTERN.test(projectId)) {
        params.project_id = projectId;
    }

    return params;
}

export function normalizeTrashPolicy(policy: TrashPolicy | null | undefined): TrashPolicy {
    const days =
        typeof policy?.retention_days === 'number' && Number.isFinite(policy.retention_days)
            ? Math.trunc(policy.retention_days)
            : DEFAULT_RETENTION_DAYS;
    const updatedAt = clean(policy?.updated_at);

    return {
        auto_purge: Boolean(policy?.auto_purge),
        retention_days: days > 0 ? days : DEFAULT_RETENTION_DAYS,
        updated_at: updatedAt === '' ? null : updatedAt,
    };
}

export function parseRetentionDays(raw: string | number | null | undefined): number | null {
    const text = typeof raw === 'number' ? String(raw) : clean(raw);

    if (!/^\d+$/.test(text)) {
        return null;
    }

    const value = Number(text);

    return Number.isInteger(value) && value >= MIN_RETENTION_DAYS && value <= MAX_RETENTION_DAYS ? value : null;
}

export function validatePolicyForm(values: {
    auto_purge: boolean;
    retention_days: string;
    acknowledge_permanent_deletion: boolean;
}): PolicyFormErrors {
    const errors: PolicyFormErrors = {};

    if (parseRetentionDays(values.retention_days) === null) {
        errors.retention_days = `Masa retensi harus berupa angka bulat antara ${MIN_RETENTION_DAYS} dan ${MAX_RETENTION_DAYS} hari.`;
    }

    if (values.auto_purge && !values.acknowledge_permanent_deletion) {
        errors.acknowledge_permanent_deletion = 'Centang pernyataan pemahaman sebelum mengaktifkan hapus otomatis.';
    }

    return errors;
}

export function hasPolicyFormErrors(errors: PolicyFormErrors): boolean {
    return Boolean(errors.retention_days) || Boolean(errors.acknowledge_permanent_deletion);
}

// Maps Inertia validation errors (`errors.general` first) to a single message.
export function resolveTrashErrors(
    errors: Record<string, string | undefined> | null | undefined,
    fallback: string,
): string {
    if (!errors) {
        return fallback;
    }

    const general = clean(errors.general);

    if (general !== '') {
        return general;
    }

    for (const value of Object.values(errors)) {
        const message = clean(value);

        if (message !== '') {
            return message;
        }
    }

    return fallback;
}

// Splits Inertia validation errors for POST /trash/policy into field-level and general messages.
export function resolvePolicyErrors(
    raw: Record<string, string | undefined> | null | undefined,
    fallback: string,
): PolicySubmissionErrors {
    const fields: PolicyFormErrors = {};
    let general = '';
    let firstOther = '';

    for (const [rawKey, rawValue] of Object.entries(raw ?? {})) {
        const message = clean(rawValue);

        if (message === '') {
            continue;
        }

        const key = rawKey.trim().toLowerCase();

        if (key === 'retention_days') {
            if (!fields.retention_days) {
                fields.retention_days = message;
            }
        } else if (key === 'acknowledge_permanent_deletion' || key === 'acknowledge') {
            if (!fields.acknowledge_permanent_deletion) {
                fields.acknowledge_permanent_deletion = message;
            }
        } else if (key === 'general') {
            if (general === '') {
                general = message;
            }
        } else if (firstOther === '') {
            firstOther = message;
        }
    }

    const resolvedGeneral = general !== '' ? general : firstOther;

    if (resolvedGeneral !== '') {
        return { fields, general: resolvedGeneral };
    }

    if (hasPolicyFormErrors(fields)) {
        return { fields, general: null };
    }

    return { fields, general: fallback };
}

interface InspectedExceptionPayload {
    message: string;
    code: string;
    fieldMessage: string;
    text: string;
}

function inspectExceptionPayload(data: unknown): InspectedExceptionPayload {
    const result: InspectedExceptionPayload = { message: '', code: '', fieldMessage: '', text: '' };
    const texts: string[] = [];
    const queue: unknown[] = [data];
    let visited = 0;

    while (queue.length > 0 && visited < 80) {
        const current = queue.shift();
        visited += 1;

        if (typeof current === 'string') {
            const text = current.trim();

            if (text !== '') {
                texts.push(text);
            }

            continue;
        }

        if (Array.isArray(current)) {
            queue.push(...current);
            continue;
        }

        if (!isRecord(current)) {
            continue;
        }

        for (const [key, value] of Object.entries(current)) {
            const lowerKey = key.toLowerCase();

            if (typeof value === 'string') {
                const text = value.trim();

                if (text === '') {
                    continue;
                }

                texts.push(text);

                if ((lowerKey === 'message' || lowerKey === 'detail') && result.message === '') {
                    result.message = text;
                }

                if ((lowerKey === 'code' || lowerKey === 'error_code') && result.code === '') {
                    result.code = text;
                }

                if ((lowerKey === 'general' || lowerKey === 'error') && result.fieldMessage === '') {
                    result.fieldMessage = text;
                }
            } else if (Array.isArray(value)) {
                if (lowerKey === 'field_errors' || lowerKey === 'errors') {
                    const first = value.find(
                        (entry): entry is string => typeof entry === 'string' && entry.trim() !== '',
                    );

                    if (first && result.fieldMessage === '') {
                        result.fieldMessage = first.trim();
                    }
                }

                queue.push(value);
            } else if (isRecord(value)) {
                if (lowerKey === 'field_errors' || lowerKey === 'errors') {
                    for (const entry of Object.values(value)) {
                        if (typeof entry === 'string' && entry.trim() !== '') {
                            if (result.fieldMessage === '') {
                                result.fieldMessage = entry.trim();
                            }

                            break;
                        }
                    }
                }

                queue.push(value);
            }
        }
    }

    result.text = texts.join(' ');

    return result;
}

function exceptionStatus(response: TrashHttpExceptionLike): number {
    return typeof response.status === 'number' && Number.isFinite(response.status) ? response.status : 0;
}

// Maps an HTTP exception from restore, purge or policy requests to a friendly message.
export function resolveTrashHttpException(
    response: TrashHttpExceptionLike,
    action: TrashHttpAction,
    fallback: string,
): string {
    const status = exceptionStatus(response);
    const payload = inspectExceptionPayload(response.data);
    const serverMessage = payload.message !== '' && !CODE_LIKE_PATTERN.test(payload.message) ? payload.message : '';
    const conflictText = `${payload.code} ${payload.message} ${payload.fieldMessage}`;

    if (status === 409 || CONFLICT_PATTERN.test(conflictText)) {
        if (action === 'restore') {
            return 'Item berubah atau tidak dapat dipulihkan. Muat ulang halaman lalu coba lagi.';
        }

        if (action === 'purge') {
            return 'Item berubah di tempat lain. Muat ulang halaman lalu coba lagi.';
        }
    }

    if (status === 401) {
        return 'Sesi Anda telah berakhir. Muat ulang halaman untuk masuk kembali.';
    }

    if (status === 429) {
        return 'Terlalu banyak permintaan. Coba lagi sebentar.';
    }

    if (action === 'restore') {
        if (status === 403) {
            return 'Anda tidak dapat memulihkan item ini.';
        }

        if (status === 404) {
            return 'Item tidak ditemukan.';
        }
    } else if (action === 'purge') {
        if (status === 403) {
            return 'Hanya Super Admin yang dapat menghapus permanen item ini.';
        }

        if (status === 404) {
            return 'Item tidak ditemukan.';
        }

        if (status === 400) {
            return serverMessage !== ''
                ? serverMessage
                : `Frasa konfirmasi tidak cocok. Ketik ${PURGE_CONFIRMATION_PHRASE} untuk menghapus permanen.`;
        }
    } else {
        if (status === 403) {
            return 'Hanya Super Admin yang dapat mengubah kebijakan retensi.';
        }

        if (status === 400 || status === 422) {
            return serverMessage !== ''
                ? serverMessage
                : 'Kebijakan retensi tidak valid. Periksa kembali masa retensi lalu coba lagi.';
        }
    }

    if (serverMessage !== '') {
        return serverMessage;
    }

    if (status > 0) {
        return `Permintaan gagal diproses (HTTP ${status}). Coba lagi beberapa saat lagi.`;
    }

    return fallback;
}

// Maps an HTTP exception while loading the next cursor page.
export function resolveTrashListHttpException(response: TrashHttpExceptionLike, fallback: string): string {
    const status = exceptionStatus(response);

    if (status === 409) {
        return 'Halaman sudah kedaluwarsa. Muat ulang halaman lalu coba lagi.';
    }

    if (status === 429) {
        return 'Terlalu banyak permintaan. Coba lagi sebentar.';
    }

    if (status === 401) {
        return 'Sesi Anda telah berakhir. Muat ulang halaman untuk masuk kembali.';
    }

    const payload = inspectExceptionPayload(response.data);
    const serverMessage = payload.message !== '' && !CODE_LIKE_PATTERN.test(payload.message) ? payload.message : '';

    if (serverMessage !== '') {
        return serverMessage;
    }

    if (status > 0) {
        return `Permintaan gagal diproses (HTTP ${status}). ${fallback}`;
    }

    return fallback;
}

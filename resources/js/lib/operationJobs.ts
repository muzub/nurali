// Shared, render-free helpers for the Operations job center page.
import type { JobFilters, JobItem } from '../types/operations';

export type JobBadgeTone = 'neutral' | 'primary' | 'success' | 'info' | 'warning' | 'danger';
export type JobAction = 'cancel' | 'retry';
export type JobStatusGlyph = 'clock' | 'progress' | 'check' | 'cross' | 'blocked' | 'unknown' | 'dot';

export interface JobFilterOption {
    value: string;
    label: string;
}

export interface JobKindMeta {
    label: string;
    tone: JobBadgeTone;
}

export interface JobStatusMeta {
    label: string;
    tone: JobBadgeTone;
    glyph: JobStatusGlyph;
}

export interface JobActionFailure {
    message: string;
    duplicateRisk: boolean;
}

export interface JobHttpExceptionLike {
    status?: number;
    data?: unknown;
}

export const EMPTY_JOB_FILTERS: JobFilters = {
    kind: null,
    status: null,
    project_id: null,
    from: null,
    until: null,
    limit: 0,
};

export const JOB_KIND_OPTIONS: readonly JobFilterOption[] = [
    { value: 'export', label: 'Export' },
    { value: 'email', label: 'Email' },
];

export const JOB_STATUS_OPTIONS: readonly JobFilterOption[] = [
    { value: 'queued', label: 'Antri' },
    { value: 'processing', label: 'Diproses' },
    { value: 'pending', label: 'Menunggu' },
    { value: 'completed', label: 'Berhasil' },
    { value: 'sent', label: 'Terkirim' },
    { value: 'failed', label: 'Gagal' },
    { value: 'cancelled', label: 'Dibatalkan' },
    { value: 'delivery_unknown', label: 'Tidak pasti' },
];

// Mirrors the backend's accepted filter values (`VALID_STATUS_FILTERS`), including aliases that
// never appear as item statuses but are valid in the URL and must survive an error-state retry.
const KNOWN_KINDS: readonly string[] = ['export', 'email', 'suite'];
const KNOWN_STATUSES: readonly string[] = [
    'queued',
    'running',
    'retry_wait',
    'needs_attention',
    'cancel_requested',
    'cancelled',
    'succeeded',
    'pending',
    'processing',
    'sent',
    'failed',
    'delivery_unknown',
    'completed',
];
const ACTIVE_STATUSES: readonly string[] = ['queued', 'pending', 'processing', 'running'];
const DUPLICATE_DELIVERY_CODE = 'DUPLICATE_DELIVERY_RISK';
const CONFIRM_DUPLICATE_KEY = 'CONFIRM_DUPLICATE_DELIVERY';
const DUPLICATE_DELIVERY_HINT =
    'Status pengiriman belum pasti. Centang konfirmasi kemungkinan pengiriman ganda untuk mencoba lagi.';
const DUPLICATE_RISK_PATTERN = /DUPLICATE_DELIVERY_RISK|duplicate delivery|deliver the email twice|pengiriman ganda/i;
const DUPLICATE_JARGON_PATTERN = /DUPLICATE_DELIVERY_RISK|duplicate delivery|deliver the email twice/i;
const CODE_LIKE_PATTERN = /^[A-Z0-9_.:/-]+$/;
const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const RFC3339_PATTERN = /^\d{4}-\d{2}-\d{2}[Tt ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?([Zz]|[+-]\d{2}:\d{2})$/;
const MIN_LIMIT = 1;
const MAX_LIMIT = 50;

function clean(value: string | null | undefined): string {
    return typeof value === 'string' ? value.trim() : '';
}

function normalizeToken(value: string | null | undefined): string {
    return clean(value).toUpperCase();
}

export function normalizeJobStatus(status: string | null | undefined): string {
    return clean(status).toLowerCase();
}

export function jobKey(job: Pick<JobItem, 'kind' | 'id'>): string {
    return `${job.kind}:${job.id}`;
}

export function shortId(value: string | null | undefined, length = 8): string {
    const trimmed = clean(value);

    if (trimmed === '') {
        return '—';
    }

    return trimmed.length <= length ? trimmed : trimmed.slice(0, length);
}

// Appends a cursor page while skipping jobs that are already listed (cursor drift).
export function mergeJobPages(existing: JobItem[], incoming: JobItem[]): JobItem[] {
    if (incoming.length === 0) {
        return existing;
    }

    const seen = new Set(existing.map(jobKey));
    const appended = incoming.filter((job) => !seen.has(jobKey(job)));

    return appended.length === 0 ? existing : [...existing, ...appended];
}

export function isActiveJob(job: Pick<JobItem, 'status'>): boolean {
    return ACTIVE_STATUSES.includes(normalizeJobStatus(job.status));
}

export function jobKindOptionLabel(kind: string): string {
    const normalized = normalizeJobStatus(kind);

    if (normalized === 'export') {
        return 'Export';
    }

    if (normalized === 'email') {
        return 'Email';
    }

    if (normalized === 'suite') {
        return 'Suite';
    }

    return clean(kind) || '—';
}

export function jobKindMeta(kind: string | null | undefined): JobKindMeta {
    const normalized = normalizeJobStatus(kind);

    if (normalized === 'export') {
        return { label: 'Export', tone: 'primary' };
    }

    if (normalized === 'email') {
        return { label: 'Email', tone: 'info' };
    }

    return { label: clean(kind) || 'Job', tone: 'neutral' };
}

export function jobStatusMeta(status: string | null | undefined): JobStatusMeta {
    switch (normalizeJobStatus(status)) {
        case 'queued':
            return { label: 'Antri', tone: 'warning', glyph: 'clock' };
        case 'pending':
            return { label: 'Menunggu', tone: 'warning', glyph: 'clock' };
        case 'processing':
            return { label: 'Diproses', tone: 'info', glyph: 'progress' };
        case 'running':
            return { label: 'Berjalan', tone: 'info', glyph: 'progress' };
        case 'completed':
        case 'succeeded':
            return { label: 'Berhasil', tone: 'success', glyph: 'check' };
        case 'sent':
            return { label: 'Terkirim', tone: 'success', glyph: 'check' };
        case 'failed':
            return { label: 'Gagal', tone: 'danger', glyph: 'cross' };
        case 'cancelled':
            return { label: 'Dibatalkan', tone: 'neutral', glyph: 'blocked' };
        case 'delivery_unknown':
            return { label: 'Tidak pasti', tone: 'warning', glyph: 'unknown' };
        case 'retry_wait':
            return { label: 'Menunggu percobaan ulang', tone: 'warning', glyph: 'clock' };
        case 'needs_attention':
            return { label: 'Perlu perhatian', tone: 'warning', glyph: 'unknown' };
        case 'cancel_requested':
            return { label: 'Pembatalan diminta', tone: 'neutral', glyph: 'blocked' };
        default:
            return { label: clean(status) || '—', tone: 'neutral', glyph: 'dot' };
    }
}

// Label for a status <option>; unknown/echoed values keep their raw code so the select stays truthful.
export function jobStatusOptionLabel(status: string): string {
    const meta = jobStatusMeta(status);
    const raw = clean(status);

    if (raw === '') {
        return '—';
    }

    if (meta.label.toLowerCase() === raw.toLowerCase()) {
        return raw;
    }

    return `${meta.label} (${raw})`;
}

// Only actions this UI knows how to confirm are returned, in display order.
export function knownJobActions(job: Pick<JobItem, 'actions'>): JobAction[] {
    const actions = Array.isArray(job.actions) ? job.actions : [];
    const normalized = actions
        .filter((action): action is string => typeof action === 'string')
        .map((action) => action.trim().toLowerCase());
    const result: JobAction[] = [];

    if (normalized.includes('retry')) {
        result.push('retry');
    }

    if (normalized.includes('cancel')) {
        result.push('cancel');
    }

    return result;
}

export function needsDuplicateConfirmation(job: Pick<JobItem, 'status'>, action: JobAction): boolean {
    return action === 'retry' && normalizeJobStatus(job.status) === 'delivery_unknown';
}

export function jobStepsLabel(job: Pick<JobItem, 'steps_done' | 'steps_total'>): string {
    const total = Number.isFinite(job.steps_total) ? Math.trunc(job.steps_total) : 0;

    if (total <= 0) {
        return '—';
    }

    const done = Number.isFinite(job.steps_done) ? Math.max(0, Math.trunc(job.steps_done)) : 0;

    return `${done}/${total}`;
}

export function countActiveFilters(filters: JobFilters | null | undefined): number {
    if (!filters) {
        return 0;
    }

    return [filters.kind, filters.status, filters.project_id, filters.from, filters.until].filter(
        (value) => clean(value) !== '',
    ).length;
}

function clampLimit(value: number | null | undefined): number | null {
    if (typeof value !== 'number' || !Number.isFinite(value)) {
        return null;
    }

    const limit = Math.trunc(value);

    return limit >= MIN_LIMIT && limit <= MAX_LIMIT ? limit : null;
}

function isRfc3339Like(value: string): boolean {
    return RFC3339_PATTERN.test(value) && !Number.isNaN(Date.parse(value));
}

// Query params for normal navigation: echoed server filters (including non-UI ones) are kept as-is,
// empty values are omitted, and `cursor` is never included so the list restarts at the first page.
export function operationsParams(
    filters: JobFilters | null | undefined,
    overrides: Partial<JobFilters> = {},
): Record<string, string> {
    const merged: JobFilters = { ...EMPTY_JOB_FILTERS, ...filters, ...overrides };
    const params: Record<string, string> = {};

    const kind = clean(merged.kind);

    if (kind !== '') {
        params.kind = kind;
    }

    const status = clean(merged.status);

    if (status !== '') {
        params.status = status;
    }

    const projectId = clean(merged.project_id);

    if (projectId !== '') {
        params.project_id = projectId;
    }

    const from = clean(merged.from);

    if (from !== '') {
        params.from = from;
    }

    const until = clean(merged.until);

    if (until !== '') {
        params.until = until;
    }

    const limit = clampLimit(merged.limit);

    if (limit !== null) {
        params.limit = String(limit);
    }

    return params;
}

// Recovery params for the error state: drops values the backend is known to reject so
// "Coba lagi" can succeed after an invalid filter was pasted into the URL.
export function sanitizedOperationsParams(filters: JobFilters | null | undefined): Record<string, string> {
    const source = filters ?? EMPTY_JOB_FILTERS;
    const params: Record<string, string> = {};

    const kind = normalizeJobStatus(source.kind);

    if (KNOWN_KINDS.includes(kind)) {
        params.kind = kind;
    }

    const status = normalizeJobStatus(source.status);

    if (KNOWN_STATUSES.includes(status)) {
        params.status = status;
    }

    const projectId = clean(source.project_id);

    if (UUID_PATTERN.test(projectId)) {
        params.project_id = projectId;
    }

    const from = clean(source.from);
    const until = clean(source.until);
    const validFrom = isRfc3339Like(from);
    const validUntil = isRfc3339Like(until);
    // An inverted range is rejected by the backend, so both bounds are dropped on retry.
    const rangeInverted = validFrom && validUntil && Date.parse(from) > Date.parse(until);

    if (validFrom && !rangeInverted) {
        params.from = from;
    }

    if (validUntil && !rangeInverted) {
        params.until = until;
    }

    const limit = clampLimit(source.limit);

    if (limit !== null) {
        params.limit = String(limit);
    }

    return params;
}

export function jobActionPayload(
    job: Pick<JobItem, 'updated_at'>,
    confirmDuplicateDelivery: boolean,
): Record<string, string | boolean> {
    const payload: Record<string, string | boolean> = { expected_updated_at: job.updated_at };

    if (confirmDuplicateDelivery) {
        payload.confirm_duplicate_delivery = true;
    }

    return payload;
}

function mentionsDuplicateRisk(value: string): boolean {
    return DUPLICATE_RISK_PATTERN.test(value);
}

function humanDuplicateMessage(candidate: string): string {
    const trimmed = candidate.trim();

    // Code-only strings and the backend's untranslated risk text become an actionable hint.
    if (trimmed === '' || CODE_LIKE_PATTERN.test(trimmed) || DUPLICATE_JARGON_PATTERN.test(trimmed)) {
        return DUPLICATE_DELIVERY_HINT;
    }

    return trimmed;
}

// Maps Inertia validation errors (`errors.general` first) to a dialog message.
export function resolveJobErrors(
    errors: Record<string, string | undefined> | null | undefined,
    fallback: string,
): JobActionFailure {
    let general = '';
    let first = '';
    let duplicateText = '';
    let duplicateRisk = false;

    for (const [key, value] of Object.entries(errors ?? {})) {
        const text = clean(value);

        if (text === '') {
            continue;
        }

        const mentionsDuplicate = mentionsDuplicateRisk(text);
        const normalizedKey = normalizeToken(key);

        if (mentionsDuplicate || normalizedKey === DUPLICATE_DELIVERY_CODE || normalizedKey === CONFIRM_DUPLICATE_KEY) {
            duplicateRisk = true;

            if (mentionsDuplicate && duplicateText === '') {
                duplicateText = text;
            }
        }

        if (first === '') {
            first = text;
        }

        if (key === 'general' && general === '') {
            general = text;
        }
    }

    const candidate = general !== '' ? general : first;

    if (duplicateRisk) {
        return {
            message: humanDuplicateMessage(mentionsDuplicateRisk(candidate) ? candidate : duplicateText),
            duplicateRisk: true,
        };
    }

    return { message: candidate === '' ? fallback : candidate, duplicateRisk: false };
}

interface InspectedPayload {
    code: string;
    message: string;
    duplicateRisk: boolean;
}

function inspectErrorPayload(data: unknown): InspectedPayload {
    const result: InspectedPayload = { code: '', message: '', duplicateRisk: false };
    const queue: unknown[] = [data];
    let visited = 0;

    while (queue.length > 0 && visited < 80) {
        const current = queue.shift();
        visited += 1;

        if (typeof current === 'string') {
            if (mentionsDuplicateRisk(current)) {
                result.duplicateRisk = true;
            }

            continue;
        }

        if (Array.isArray(current)) {
            queue.push(...current);
            continue;
        }

        if (current === null || typeof current !== 'object') {
            continue;
        }

        for (const [key, value] of Object.entries(current as Record<string, unknown>)) {
            if (typeof value === 'string') {
                const text = value.trim();

                if (text === '') {
                    continue;
                }

                const lowerKey = key.toLowerCase();

                if (mentionsDuplicateRisk(text) || normalizeToken(key) === CONFIRM_DUPLICATE_KEY) {
                    result.duplicateRisk = true;
                }

                if ((lowerKey === 'code' || lowerKey === 'error_code') && result.code === '') {
                    result.code = text;
                }

                if (
                    (lowerKey === 'message' || lowerKey === 'detail' || lowerKey === 'error') &&
                    result.message === ''
                ) {
                    result.message = text;
                }
            } else if (value !== null && typeof value === 'object') {
                queue.push(value);
            }
        }
    }

    if (normalizeToken(result.code) === DUPLICATE_DELIVERY_CODE) {
        result.duplicateRisk = true;
    }

    return result;
}

function exceptionStatus(response: JobHttpExceptionLike): number {
    return typeof response.status === 'number' && Number.isFinite(response.status) ? response.status : 0;
}

// Maps an HTTP exception from POST /operations/jobs/{kind}/{id}/{action} to a friendly message.
export function resolveJobHttpException(response: JobHttpExceptionLike, fallback: string): JobActionFailure {
    const status = exceptionStatus(response);
    const payload = inspectErrorPayload(response.data);

    if (payload.duplicateRisk) {
        return { message: humanDuplicateMessage(payload.message || payload.code), duplicateRisk: true };
    }

    switch (status) {
        case 409:
            return { message: 'Job berubah. Muat ulang halaman lalu coba lagi.', duplicateRisk: false };
        case 403:
            return { message: 'Anda tidak dapat menjalankan tindakan ini.', duplicateRisk: false };
        case 404:
            return { message: 'Job tidak ditemukan.', duplicateRisk: false };
        case 429:
            return { message: 'Terlalu banyak aksi. Coba lagi sebentar.', duplicateRisk: false };
        default:
            break;
    }

    const serverMessage = payload.message !== '' && !CODE_LIKE_PATTERN.test(payload.message) ? payload.message : '';

    if (serverMessage !== '') {
        return { message: serverMessage, duplicateRisk: false };
    }

    if (status === 401) {
        return { message: 'Sesi Anda telah berakhir. Muat ulang halaman untuk masuk kembali.', duplicateRisk: false };
    }

    if (status === 422) {
        return { message: 'Permintaan tidak valid. Muat ulang halaman lalu coba lagi.', duplicateRisk: false };
    }

    if (status > 0) {
        return {
            message: `Permintaan gagal diproses (HTTP ${status}). Coba lagi beberapa saat lagi.`,
            duplicateRisk: false,
        };
    }

    return { message: fallback, duplicateRisk: false };
}

// Maps an HTTP exception while loading the list or the next cursor page.
export function resolveListHttpException(response: JobHttpExceptionLike, fallback: string): string {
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

    const payload = inspectErrorPayload(response.data);
    const serverMessage = payload.message !== '' && !CODE_LIKE_PATTERN.test(payload.message) ? payload.message : '';

    if (serverMessage !== '') {
        return serverMessage;
    }

    if (status > 0) {
        return `Permintaan gagal diproses (HTTP ${status}). ${fallback}`;
    }

    return fallback;
}

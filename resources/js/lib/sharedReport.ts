import { parseContentDispositionFilename, readJson } from './documentIssuance';
import type { SharedReportSettings } from '../types/pages';
import type {
    SharedReport,
    SharedReportExportFormat,
    SharedReportExportRequest,
    SharedReportFieldMetric,
    SharedReportMeta,
    SharedReportMetaSettings,
    SharedReportRecord,
    SharedReportUnlockResponse,
} from '../types/sharedReports';
import { parseApiError, type ParsedApiError } from '../schemas/publicPage';

export { readJson as readSharedReportJson };

const RATE_LIMITED_MESSAGE = 'Terlalu banyak percobaan. Coba lagi sebentar.';
const REPORT_DISABLED_MESSAGE = 'Laporan tidak tersedia.';

const SHARED_REPORT_ERROR_MESSAGES: Record<string, string> = {
    PASSWORD_REQUIRED: 'Password salah atau belum diisi.',
    INVALID_PASSWORD: 'Password salah atau belum diisi.',
    INVALID_REPORT_IDENTITY: 'Identitas tidak ditemukan atau tidak unik. Periksa kembali NIP/ID Anda.',
    GRANT_REQUIRED: 'Token akses tidak valid atau sudah kedaluwarsa.',
    GRANT_INVALID: 'Token akses tidak valid atau sudah kedaluwarsa.',
    SCHEDULE_RESTRICTED: 'Laporan sedang tidak dapat diakses sesuai jadwal.',
    RATE_LIMITED: RATE_LIMITED_MESSAGE,
    REPORT_DISABLED: REPORT_DISABLED_MESSAGE,
    EXPORT_DISABLED: 'Unduhan laporan tidak diizinkan untuk tautan ini.',
    INVALID_DATE: 'Rentang tanggal unduhan tidak valid.',
    UNSUPPORTED_FORMAT: 'Format unduhan tidak didukung.',
    INVALID_BODY: 'Permintaan tidak valid. Muat ulang halaman lalu coba lagi.',
};

export const SHARED_REPORT_EXPORT_FORMATS: readonly SharedReportExportFormat[] = ['csv', 'xlsx', 'pdf'];

export function sharedReportPublicPath(slug: string): string {
    return `/shared-report/${encodeURIComponent(slug)}`;
}

export function sharedReportMetaUrl(slug: string): string {
    return `/api/v1/public/reports/${encodeURIComponent(slug)}/meta`;
}

export function sharedReportDataUrl(slug: string, opts: { password?: string; grant?: string } = {}): string {
    const params = new URLSearchParams();
    const password = opts.password ?? '';
    const grant = (opts.grant ?? '').trim();

    if (password !== '') {
        params.set('password', password);
    }

    if (grant !== '') {
        params.set('grant', grant);
    }

    const query = params.toString();

    return `/api/v1/public/reports/${encodeURIComponent(slug)}${query !== '' ? `?${query}` : ''}`;
}

export function sharedReportUnlockUrl(slug: string): string {
    return `/api/v1/public/reports/${encodeURIComponent(slug)}/unlock`;
}

export function sharedReportExportUrl(slug: string): string {
    return `/api/v1/public/reports/${encodeURIComponent(slug)}/export`;
}

export function sharedReportRequestHeaders(grant = ''): Record<string, string> {
    const token = grant.trim();

    return {
        Accept: 'application/json',
        ...(token !== '' ? { 'X-Report-Grant': token } : {}),
    };
}

export function grantFromSearch(search: string): string {
    try {
        return (new URLSearchParams(search).get('grant') ?? '').trim();
    } catch {
        return '';
    }
}

export function buildSharedReportExportPayload(
    format: SharedReportExportFormat,
    opts: { password?: string; grant?: string } = {},
): SharedReportExportRequest {
    const password = (opts.password ?? '').trim();
    const grant = (opts.grant ?? '').trim();

    return {
        format,
        ...(password !== '' ? { password } : {}),
        ...(grant !== '' ? { grant } : {}),
    };
}

export function sharedReportErrorMessage(
    status: number,
    err: ParsedApiError,
    fallback = 'Terjadi kendala saat memproses permintaan. Coba lagi beberapa saat lagi.',
): string {
    const code = err.code.trim().toUpperCase();
    const mapped = SHARED_REPORT_ERROR_MESSAGES[code];

    if (mapped) {
        return mapped;
    }

    if (status === 429) {
        return RATE_LIMITED_MESSAGE;
    }

    if (status === 404) {
        return REPORT_DISABLED_MESSAGE;
    }

    const message = err.message.trim();

    return message !== '' ? message : fallback;
}

export function filenameFromContentDisposition(header: string | null | undefined, fallback: string): string {
    const parsed = parseContentDispositionFilename(typeof header === 'string' ? header : null);

    return parsed !== null && parsed !== '' ? parsed : fallback;
}

export function triggerBlobDownload(blob: Blob, filename: string): void {
    if (typeof document === 'undefined' || typeof URL === 'undefined' || typeof URL.createObjectURL !== 'function') {
        return;
    }

    const url = URL.createObjectURL(blob);

    try {
        const anchor = document.createElement('a');
        anchor.href = url;
        anchor.download = filename;
        anchor.rel = 'noopener';
        anchor.style.display = 'none';
        (document.body ?? document.documentElement).appendChild(anchor);
        anchor.click();
        anchor.remove();
    } finally {
        URL.revokeObjectURL(url);
    }
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function asString(value: unknown, fallback = ''): string {
    return typeof value === 'string' ? value : fallback;
}

function asBoolean(value: unknown, fallback = false): boolean {
    return typeof value === 'boolean' ? value : fallback;
}

function asFiniteNumber(value: unknown): number | null {
    return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function asNullableString(value: unknown): string | null {
    return typeof value === 'string' && value.trim() !== '' ? value : null;
}

function parseStringArray(value: unknown): string[] {
    if (!Array.isArray(value)) {
        return [];
    }

    return value.filter((item): item is string => typeof item === 'string' && item.trim() !== '');
}

function parseMetaSettings(value: unknown): SharedReportMetaSettings {
    const raw = isRecord(value) ? value : {};

    return {
        enabled: asBoolean(raw.enabled),
        id_scoped: asBoolean(raw.id_scoped),
        protected: asBoolean(raw.protected),
        start_at: asNullableString(raw.start_at),
        end_at: asNullableString(raw.end_at),
        visible_fields: parseStringArray(raw.visible_fields),
        allow_export: asBoolean(raw.allow_export),
    };
}

export function parseSharedReportMeta(value: unknown): SharedReportMeta | null {
    if (!isRecord(value) || !isRecord(value.settings)) {
        return null;
    }

    const slug = asString(value.slug).trim();

    if (slug === '') {
        return null;
    }

    return {
        asset_id: asString(value.asset_id),
        title: asString(value.title),
        description: asString(value.description),
        slug,
        settings: parseMetaSettings(value.settings),
    };
}

function parseReportSettings(value: unknown): SharedReportSettings {
    const raw = isRecord(value) ? value : {};

    return {
        enabled: asBoolean(raw.enabled),
        id_scoped: asBoolean(raw.id_scoped),
        protected: asBoolean(raw.protected),
        password_set: asBoolean(raw.password_set),
        start_at: asNullableString(raw.start_at),
        end_at: asNullableString(raw.end_at),
        visible_fields: parseStringArray(raw.visible_fields),
        allow_export: asBoolean(raw.allow_export),
    };
}

function parseMetric(value: unknown, fallbackId: string): SharedReportFieldMetric | null {
    if (!isRecord(value)) {
        return null;
    }

    const fieldId = asString(value.field_id, fallbackId).trim() || fallbackId.trim();

    if (fieldId === '') {
        return null;
    }

    const totalAnswers = asFiniteNumber(value.total_answers);
    const ratingAverage = asFiniteNumber(value.rating_average);
    const optionCounts: Record<string, number> = {};

    if (isRecord(value.option_counts)) {
        for (const [option, rawCount] of Object.entries(value.option_counts)) {
            const count = asFiniteNumber(rawCount);

            if (option.trim() !== '' && count !== null) {
                optionCounts[option] = count;
            }
        }
    }

    return {
        field_id: fieldId,
        label: asString(value.label),
        type: asString(value.type),
        total_answers: totalAnswers !== null ? Math.max(0, totalAnswers) : 0,
        ...(Object.keys(optionCounts).length > 0 ? { option_counts: optionCounts } : {}),
        ...(ratingAverage !== null ? { rating_average: ratingAverage } : {}),
    };
}

function parseRecord(value: unknown): SharedReportRecord | null {
    if (!isRecord(value)) {
        return null;
    }

    const answers: Record<string, string> = {};

    if (isRecord(value.answers)) {
        for (const [key, rawValue] of Object.entries(value.answers)) {
            const fieldId = key.trim();

            if (fieldId === '' || rawValue === null || rawValue === undefined) {
                continue;
            }

            let text = '';

            if (typeof rawValue === 'string') {
                text = rawValue;
            } else if (typeof rawValue === 'number' && Number.isFinite(rawValue)) {
                text = String(rawValue);
            } else if (typeof rawValue === 'boolean') {
                text = rawValue ? 'true' : 'false';
            }

            if (text !== '') {
                answers[fieldId] = text;
            }
        }
    }

    return {
        id: asString(value.id),
        receipt: asString(value.receipt),
        submitted_at: asString(value.submitted_at),
        answers,
    };
}

export function parseSharedReport(value: unknown): SharedReport | null {
    if (!isRecord(value) || !('records' in value || 'metrics' in value)) {
        return null;
    }

    const metrics: Record<string, SharedReportFieldMetric> = {};

    if (isRecord(value.metrics)) {
        for (const [key, rawMetric] of Object.entries(value.metrics)) {
            const metric = parseMetric(rawMetric, key);

            if (metric !== null) {
                metrics[metric.field_id] = metric;
            }
        }
    }

    const records = Array.isArray(value.records)
        ? value.records.map(parseRecord).filter((record): record is SharedReportRecord => record !== null)
        : [];
    const totalSubmissions = asFiniteNumber(value.total_submissions);

    return {
        asset_id: asString(value.asset_id),
        title: asString(value.title),
        description: asString(value.description),
        slug: asString(value.slug).trim(),
        total_submissions: totalSubmissions !== null ? Math.max(0, totalSubmissions) : records.length,
        metrics,
        records,
        settings: parseReportSettings(value.settings),
    };
}

export function parseSharedReportResponse(value: unknown): SharedReport | null {
    if (!isRecord(value)) {
        return null;
    }

    return parseSharedReport(value.report);
}

export function parseSharedReportUnlockResponse(value: unknown): SharedReportUnlockResponse | null {
    if (!isRecord(value)) {
        return null;
    }

    const report = parseSharedReport(value.report);

    if (report === null) {
        return null;
    }

    const grant = asString(value.grant).trim();

    return grant !== '' ? { grant, report } : { report };
}

export interface SharedReportColumn {
    fieldId: string;
    label: string;
    type: string;
}

export function sharedReportColumns(report: SharedReport): SharedReportColumn[] {
    const metrics = report.metrics ?? {};
    const records = report.records ?? [];
    const ids: string[] = [];
    const seen = new Set<string>();
    const add = (rawId: string) => {
        const id = rawId.trim();

        if (id === '' || seen.has(id)) {
            return;
        }

        seen.add(id);
        ids.push(id);
    };

    const visibleFields = Array.isArray(report.settings?.visible_fields) ? report.settings.visible_fields : [];

    if (visibleFields.length > 0) {
        visibleFields.forEach(add);
    } else {
        Object.keys(metrics).forEach(add);
    }

    for (const record of records) {
        for (const key of Object.keys(record.answers ?? {})) {
            add(key);
        }
    }

    return ids.map((fieldId) => {
        const metric = metrics[fieldId];

        return {
            fieldId,
            label: metric && metric.label.trim() !== '' ? metric.label.trim() : fieldId,
            type: metric?.type ?? '',
        };
    });
}

export interface SharedReportOptionCount {
    option: string;
    count: number;
}

export function sortedOptionCounts(metric: SharedReportFieldMetric): SharedReportOptionCount[] {
    return Object.entries(metric.option_counts ?? {})
        .map(([option, count]) => ({ option, count: Number.isFinite(count) ? count : 0 }))
        .sort((left, right) => right.count - left.count || left.option.localeCompare(right.option, 'id'));
}

export function sharedReportErrorFromBody(body: unknown): ParsedApiError {
    return parseApiError(body);
}

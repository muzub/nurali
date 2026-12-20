import type { ResponseQueryCell, ResponseQueryComparison, ResponseQueryRequest, ResponseQueryResult } from '../types';

function readXsrfToken(): string | null {
    if (typeof document === 'undefined') {
        return null;
    }
    const entry = document.cookie
        .split(';')
        .map((part) => part.trim())
        .find((part) => part.startsWith('XSRF-TOKEN='));
    if (!entry) {
        return null;
    }
    try {
        return decodeURIComponent(entry.slice('XSRF-TOKEN='.length));
    } catch {
        return entry.slice('XSRF-TOKEN='.length);
    }
}

export async function fetchResponseQuery(
    assetId: string,
    query: ResponseQueryRequest,
    signal?: AbortSignal,
): Promise<ResponseQueryResult> {
    const headers: Record<string, string> = {
        Accept: 'application/json',
        'Content-Type': 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
    };
    const xsrf = readXsrfToken();
    if (xsrf) {
        headers['X-XSRF-TOKEN'] = xsrf;
    }
    const response = await fetch(`/responses/${encodeURIComponent(assetId)}/query`, {
        method: 'POST',
        credentials: 'same-origin',
        headers,
        body: JSON.stringify(query),
        ...(signal ? { signal } : {}),
    });
    if (!response.ok) {
        let message = 'Respons gagal dimuat. Coba lagi.';
        try {
            const body = (await response.json()) as { message?: unknown; code?: unknown };
            if (typeof body.code === 'string' && body.code === 'INVALID_QUERY') {
                message = 'Filter atau pencarian tidak valid. Periksa kembali pilihan Anda.';
            } else if (typeof body.message === 'string' && body.message.trim() !== '') {
                message = body.message.trim();
            }
        } catch {
            // Keep fallback error when error body is not JSON.
        }
        throw new Error(message);
    }
    return (await response.json()) as ResponseQueryResult;
}

export function cellStateLabel(state: string): string {
    switch (state) {
        case 'answered':
            return 'Terjawab';
        case 'missing':
            return 'Kosong';
        case 'invalid':
            return 'Tidak valid';
        case 'not_applicable':
            return 'Tidak berlaku';
        case 'not_present':
            return 'Tidak ada di versi ini';
        case 'unknown_timezone':
            return 'Zona waktu tidak diketahui';
        case 'unverified_lookup':
            return 'Lookup belum terverifikasi';
        case 'restricted':
            return 'Dibatasi';
        default:
            return state;
    }
}

export function cellText(cell: ResponseQueryCell | undefined): string {
    if (!cell) {
        return '—';
    }
    if (cell.state !== 'answered' && cell.state !== 'unknown_timezone') {
        return cellStateLabel(cell.state);
    }
    if (typeof cell.display === 'string' && cell.display !== '') {
        return cell.display;
    }
    if (Array.isArray(cell.value)) {
        return cell.value.map((item) => String(item)).join(', ');
    }
    if (cell.value === null || cell.value === undefined) {
        return '—';
    }
    if (typeof cell.value === 'string' || typeof cell.value === 'number' || typeof cell.value === 'boolean') {
        return String(cell.value);
    }
    return JSON.stringify(cell.value);
}

export function comparisonDelta(
    current: number,
    comparison: ResponseQueryComparison | null | undefined,
): { difference: number; percentage: string | null } {
    const baseline = comparison?.total ?? 0;
    const difference = current - baseline;
    if (baseline === 0) {
        return { difference, percentage: null };
    }
    const percent = (100 * difference) / baseline;
    const rounded = Math.round(percent * 10) / 10;
    const sign = rounded > 0 ? '+' : '';
    return { difference, percentage: `${sign}${rounded.toFixed(1)}%` };
}

export function responseQueryTimeZoneLabel(zone: string): string {
    switch (zone) {
        case 'UTC':
            return 'UTC';
        case 'Asia/Jakarta':
            return 'WIB (Asia/Jakarta)';
        case 'Asia/Makassar':
            return 'WITA (Asia/Makassar)';
        case 'Asia/Jayapura':
            return 'WIT (Asia/Jayapura)';
        default:
            return zone;
    }
}

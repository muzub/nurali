import { parseApiError } from '../schemas/publicPage';
import type {
    LibraryAsset,
    LibraryAssetEnvelope,
    LibraryShareInput,
    LibraryShareList,
    UpdateLibraryAssetRequest,
} from '../types';

export class LibraryRequestError extends Error {
    status: number;
    code: string;

    constructor(message: string, status: number, code: string) {
        super(message);
        this.name = 'LibraryRequestError';
        this.status = status;
        this.code = code;
    }
}

function cookieValue(name: string): string {
    if (typeof document === 'undefined') {
        return '';
    }

    for (const part of document.cookie.split(';')) {
        const separator = part.indexOf('=');

        if (separator === -1) {
            continue;
        }

        if (part.slice(0, separator).trim() === name) {
            const raw = part.slice(separator + 1).trim();

            try {
                return decodeURIComponent(raw);
            } catch {
                return raw;
            }
        }
    }

    return '';
}

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

async function requestJson<T>(url: string, init: RequestInit = {}): Promise<T> {
    const headers = new Headers(init.headers);
    headers.set('Accept', 'application/json');

    const method = (init.method ?? 'GET').toUpperCase();

    if (method !== 'GET' && method !== 'HEAD') {
        const token = cookieValue('XSRF-TOKEN');

        if (token !== '') {
            headers.set('X-XSRF-TOKEN', token);
        }
    }

    if (init.body !== undefined && !headers.has('Content-Type')) {
        headers.set('Content-Type', 'application/json');
    }

    let response: Response;

    try {
        response = await fetch(url, {
            ...init,
            method,
            headers,
            credentials: 'same-origin',
            cache: 'no-store',
        });
    } catch {
        throw new LibraryRequestError(
            'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.',
            0,
            'NETWORK_ERROR',
        );
    }

    const body = await readJson(response);

    if (!response.ok) {
        const parsed = parseApiError(body);
        const firstFieldError = Object.values(parsed.field_errors)[0];
        const message =
            parsed.message.trim() || firstFieldError || 'Permintaan tidak dapat diproses. Silakan coba lagi.';

        throw new LibraryRequestError(message, response.status, parsed.code.trim().toUpperCase());
    }

    return body as T;
}

export async function fetchLibraryAsset(assetId: string): Promise<LibraryAsset> {
    return requestJson<LibraryAsset>(`/library-assets/${encodeURIComponent(assetId)}`);
}

export async function updateLibraryAsset(assetId: string, payload: UpdateLibraryAssetRequest): Promise<LibraryAsset> {
    const envelope = await requestJson<LibraryAssetEnvelope>(`/library-assets/${encodeURIComponent(assetId)}`, {
        method: 'PATCH',
        body: JSON.stringify(payload),
    });

    return envelope.asset;
}

export async function fetchLibraryShares(assetId: string): Promise<LibraryShareList> {
    return requestJson<LibraryShareList>(`/library-assets/${encodeURIComponent(assetId)}/shares`);
}

export async function replaceLibraryShares(assetId: string, shares: LibraryShareInput[]): Promise<LibraryShareList> {
    return requestJson<LibraryShareList>(`/library-assets/${encodeURIComponent(assetId)}/shares`, {
        method: 'PUT',
        body: JSON.stringify({ shares }),
    });
}

export function libraryRequestErrorMessage(error: unknown, fallback: string): string {
    if (error instanceof LibraryRequestError) {
        if (error.code === 'REVISION_CONFLICT') {
            return 'File telah diubah di tempat lain. Muat ulang halaman lalu coba lagi.';
        }

        if (error.code === 'SLUG_TAKEN') {
            return 'Slug tautan publik sudah dipakai file lain. Gunakan slug lain.';
        }

        if (error.status === 401 || error.status === 403) {
            return 'Anda tidak memiliki izin untuk mengubah file ini.';
        }

        return error.message.trim() || fallback;
    }

    return fallback;
}

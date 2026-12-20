import { parseApiError, type ParsedApiError } from '../schemas/publicPage';
import type { PublicLibraryAsset } from '../types';

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function asString(value: unknown, fallback = ''): string {
    return typeof value === 'string' ? value : fallback;
}

function asBoolean(value: unknown, fallback: boolean): boolean {
    return typeof value === 'boolean' ? value : fallback;
}

function asInteger(value: unknown, fallback = 0): number {
    return typeof value === 'number' && Number.isFinite(value) ? Math.trunc(value) : fallback;
}

function asNullableInteger(value: unknown): number | null | undefined {
    if (value === null || value === undefined) {
        return value === null ? null : undefined;
    }

    return typeof value === 'number' && Number.isFinite(value) ? Math.trunc(value) : undefined;
}

function asNullableString(value: unknown): string | null | undefined {
    if (value === null || value === undefined) {
        return value === null ? null : undefined;
    }

    return typeof value === 'string' ? value : undefined;
}

export function publicLibraryMetaUrl(slug: string): string {
    return `/api/v1/public/library/${encodeURIComponent(slug)}`;
}

export function publicLibraryUnlockUrl(slug: string): string {
    return `/api/v1/public/library/${encodeURIComponent(slug)}/unlock`;
}

export function publicLibraryContentUrl(slug: string, download = false): string {
    const base = `/api/v1/public/library/${encodeURIComponent(slug)}/content`;

    return download ? `${base}?download=1` : base;
}

export function publicLibraryThumbUrl(slug: string): string {
    return `/api/v1/public/library/${encodeURIComponent(slug)}/thumb`;
}

export function parsePublicLibraryAsset(value: unknown): PublicLibraryAsset | null {
    if (!isRecord(value)) {
        return null;
    }

    const slug = asString(value.slug).trim();
    const title = asString(value.title).trim();

    if (slug === '' || title === '') {
        return null;
    }

    const expiresAt = asNullableString(value.expires_at);
    const downloadsLeft = asNullableInteger(value.downloads_left);

    return {
        slug,
        title,
        description: asString(value.description),
        category: asString(value.category, 'other'),
        mime_type: asString(value.mime_type, 'application/octet-stream'),
        file_ext: asString(value.file_ext),
        size_bytes: asInteger(value.size_bytes),
        original_name: asString(value.original_name),
        workspace_name: asString(value.workspace_name),
        owner_name: asString(value.owner_name),
        allow_download: asBoolean(value.allow_download, false),
        password_required: asBoolean(value.password_required, false),
        unlocked: asBoolean(value.unlocked, false),
        expired: asBoolean(value.expired, false),
        ...(downloadsLeft !== undefined ? { downloads_left: downloadsLeft } : {}),
        ...(expiresAt !== undefined ? { expires_at: expiresAt } : {}),
        download_count: asInteger(value.download_count),
        view_count: asInteger(value.view_count),
        version: asInteger(value.version, 1),
    };
}

export function parsePublicLibraryErrorMessage(status: number, err: ParsedApiError): string {
    const code = err.code.trim().toUpperCase();

    switch (code) {
        case 'INVALID_SLUG':
            return 'Alamat tautan file tidak valid.';
        case 'NOT_FOUND':
            return 'Tautan file tidak ditemukan, sudah dihapus, atau tidak lagi dibagikan.';
        case 'LINK_EXPIRED':
            return 'Tautan file ini sudah kedaluwarsa.';
        case 'PASSWORD_REQUIRED':
            return 'Password diperlukan untuk membuka file ini.';
        case 'INVALID_PASSWORD':
            return 'Password yang dimasukkan salah.';
        case 'DOWNLOAD_LIMIT':
            return 'Batas unduhan untuk tautan ini sudah habis.';
        case 'DOWNLOAD_DISABLED':
            return 'Pemilik file menonaktifkan unduhan untuk tautan ini.';
        case 'RATE_LIMITED':
            return 'Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi.';
        case 'INVALID_BODY':
            return 'Permintaan tidak valid. Muat ulang halaman lalu coba lagi.';
        case 'SERVICE_UNAVAILABLE':
            return 'Layanan sedang tidak tersedia. Coba lagi beberapa saat lagi.';
        default:
            if (status === 429) {
                return 'Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi.';
            }

            if (status >= 500) {
                return 'Terjadi kendala di server. Coba lagi beberapa saat lagi.';
            }

            return err.message.trim() || 'Terjadi kendala saat memproses permintaan. Coba lagi beberapa saat lagi.';
    }
}

export async function readPublicLibraryJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

export function extractPublicLibraryError(body: unknown): ParsedApiError {
    return parseApiError(body);
}

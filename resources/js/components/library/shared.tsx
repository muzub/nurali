import { formatBytes } from '../../lib/reportExport';
import type { LibraryAsset } from '../../types';

export const LIBRARY_FORMAT_HINT = 'Format yang didukung: PNG, JPEG, PDF, DOCX, XLSX, CSV, TXT.';
export const DEFAULT_MAX_SIZE_BYTES = 10 * 1024 * 1024;

export type LibraryBadgeTone = 'neutral' | 'success' | 'info' | 'warning' | 'danger';

export interface LibraryFileKind {
    extension: string;
    tone: LibraryBadgeTone;
    description: string;
}

export function normalizeMaxSizeBytes(maxSizeBytes: number): number {
    return Number.isFinite(maxSizeBytes) && maxSizeBytes > 0 ? maxSizeBytes : DEFAULT_MAX_SIZE_BYTES;
}

export function maxSizeMessage(maxSizeBytes: number): string {
    return `Ukuran file melebihi batas ${formatBytes(normalizeMaxSizeBytes(maxSizeBytes))}.`;
}

export function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function mapUploadErrorCode(code: string, maxSizeBytes: number): string | null {
    switch (code) {
        case 'FILE_TOO_LARGE':
            return maxSizeMessage(maxSizeBytes);
        case 'UNSUPPORTED_FILE_TYPE':
            return `Tipe file tidak didukung. ${LIBRARY_FORMAT_HINT}`;
        case 'INVALID_INPUT':
            return 'File tidak valid atau kosong.';
        default:
            return null;
    }
}

export function resolveUploadErrorMessage(status: number, body: unknown, maxSizeBytes: number): string {
    const record = isRecord(body) ? body : {};
    const code = typeof record.code === 'string' ? record.code.trim().toUpperCase() : '';
    const rawMessage = typeof record.message === 'string' ? record.message.trim() : '';
    const mapped = code !== '' ? mapUploadErrorCode(code, maxSizeBytes) : null;

    if (mapped !== null) {
        return mapped;
    }

    if (rawMessage !== '') {
        return rawMessage;
    }

    if (status === 413) {
        return maxSizeMessage(maxSizeBytes);
    }

    if (status === 401 || status === 403) {
        return 'Anda tidak memiliki izin atau sesi telah berakhir. Muat ulang halaman lalu coba lagi.';
    }

    return 'Gagal mengunggah file. Silakan coba lagi.';
}

export function firstErrorMessage(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message ?? fallback;
}

function extensionFromName(name: string | null | undefined): string {
    if (typeof name !== 'string') {
        return '';
    }

    const match = /\.([a-z0-9]{1,8})$/i.exec(name.trim());

    return match?.[1] ? match[1].toUpperCase() : '';
}

function imageExtension(mimeType: string, name: string): string {
    switch (mimeType) {
        case 'image/png':
            return 'PNG';
        case 'image/jpeg':
        case 'image/jpg':
            return 'JPG';
        case 'image/gif':
            return 'GIF';
        case 'image/webp':
            return 'WEBP';
        default:
            return extensionFromName(name) || 'IMG';
    }
}

export function getLibraryFileKind(asset: LibraryAsset): LibraryFileKind {
    const mimeType = (asset.mime_type || '').trim().toLowerCase();
    const name = asset.name || asset.original_name || '';
    const fallbackExtension = extensionFromName(name) || extensionFromName(asset.original_name) || 'FILE';

    if (mimeType.includes('pdf') || fallbackExtension === 'PDF') {
        return { extension: 'PDF', tone: 'danger', description: 'Dokumen PDF' };
    }

    if (mimeType.includes('wordprocessingml') || mimeType.includes('msword') || fallbackExtension === 'DOCX') {
        return { extension: 'DOCX', tone: 'info', description: 'Dokumen Word' };
    }

    if (mimeType.includes('spreadsheetml') || mimeType.includes('ms-excel') || fallbackExtension === 'XLSX') {
        return { extension: 'XLSX', tone: 'success', description: 'Spreadsheet Excel' };
    }

    if (mimeType.includes('csv') || fallbackExtension === 'CSV') {
        return { extension: 'CSV', tone: 'warning', description: 'Data CSV' };
    }

    if (mimeType === 'text/plain' || mimeType.startsWith('text/') || fallbackExtension === 'TXT') {
        return { extension: 'TXT', tone: 'neutral', description: 'Dokumen teks' };
    }

    if (asset.is_image || mimeType.startsWith('image/')) {
        return { extension: imageExtension(mimeType, name), tone: 'info', description: 'Gambar' };
    }

    return { extension: fallbackExtension, tone: 'neutral', description: 'Berkas' };
}

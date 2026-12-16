import type { SubmissionDocumentsView } from '../types';

export const ISSUE_ERROR_MESSAGES: Record<string, string> = {
    INVALID_INPUT: 'Data penerbitan tidak valid. Periksa kembali isian form.',
    FORMAT_DISABLED: 'Format ini dinonaktifkan untuk halaman ini.',
    LETTER_NUMBER_REQUIRED: 'Nomor surat wajib diisi.',
    LETTER_NUMBER_IN_USE: 'Nomor surat sudah digunakan. Gunakan nomor lain.',
    SIGNER_REQUIRED: 'Nama dan jabatan penanda tangan wajib diisi.',
    SIGNATURE_CONFIRM_REQUIRED: 'Konfirmasi gambar tanda tangan terlebih dahulu.',
    SUBMISSION_ANONYMIZED: 'Submisi telah dianonimkan.',
    SUBMISSION_REJECTED: 'Submisi ditolak; dokumen tidak dapat diterbitkan.',
    APPROVAL_REQUIRED: 'Submisi harus disetujui sebelum dokumen diterbitkan.',
    REVISION_CONFLICT: 'Data berubah; muat ulang.',
    ISSUANCE_INPUTS_CHANGED: 'Data masukan berubah; muat ulang lalu coba lagi.',
    RATE_LIMITED: 'Terlalu banyak permintaan. Tunggu sebentar lalu coba lagi.',
    FORBIDDEN: 'Anda tidak memiliki izin untuk menerbitkan dokumen.',
    NOT_FOUND: 'Data tidak ditemukan.',
};

export interface IssueApiError {
    code: string;
    message: string;
    fieldErrors: Record<string, string>;
    reloadRecommended: boolean;
}

export function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

export function isJsonResponse(response: Response): boolean {
    const contentType = (response.headers.get('Content-Type') ?? '').toLowerCase();

    return contentType.includes('application/json') || contentType.includes('+json');
}

export async function parseErrorResponse(response: Response, fallback: string): Promise<IssueApiError> {
    if (isJsonResponse(response)) {
        const body = await readJson(response);

        return parseIssueError(response.status, body, fallback);
    }

    return parseIssueError(response.status, null, fallback);
}

export function parseContentDispositionFilename(header: string | null): string | null {
    if (typeof header !== 'string') {
        return null;
    }

    const value = header.trim();

    if (value === '') {
        return null;
    }

    const extendedMatch = /filename\*\s*=\s*(?:UTF-8''|utf-8'')([^;]+)/i.exec(value);
    let raw = '';

    if (extendedMatch?.[1]) {
        raw = extendedMatch[1].trim().replace(/^"|"$/g, '');
    } else {
        const quotedMatch = /filename\s*=\s*"((?:[^"\\]|\\.)*)"/i.exec(value);

        if (quotedMatch?.[1] !== undefined) {
            raw = quotedMatch[1].replace(/\\(.)/g, '$1');
        } else {
            const plainMatch = /filename\s*=\s*([^;]+)/i.exec(value);

            if (plainMatch?.[1] !== undefined) {
                raw = plainMatch[1].trim().replace(/^['"]|['"]$/g, '');
            }
        }
    }

    if (raw.trim() === '') {
        return null;
    }

    let decoded = raw;

    try {
        decoded = decodeURIComponent(raw);
    } catch {
        decoded = raw;
    }

    const cleaned = decoded.trim();

    return cleaned === '' ? null : cleaned;
}

export interface BinaryDownloadResult {
    fileName: string;
    recordId: string | null;
}

export async function downloadBinaryResponse(response: Response, fallbackName: string): Promise<BinaryDownloadResult> {
    const blob = await response.blob();

    if (blob.size === 0) {
        throw new Error('Berkas dokumen kosong dari server.');
    }

    const headerName = parseContentDispositionFilename(response.headers.get('Content-Disposition'));
    const fallback = fallbackName.trim() || 'document.docx';
    const fileName = headerName ?? fallback;
    const rawRecordId = response.headers.get('X-Document-Record-Id');
    const recordId = typeof rawRecordId === 'string' && rawRecordId.trim() !== '' ? rawRecordId.trim() : null;
    const url = URL.createObjectURL(blob);

    try {
        const anchor = document.createElement('a');
        anchor.href = url;
        anchor.download = fileName;
        anchor.rel = 'noopener';
        anchor.style.display = 'none';
        const parent = document.body ?? document.documentElement;
        parent.appendChild(anchor);
        anchor.click();
        anchor.remove();
    } finally {
        URL.revokeObjectURL(url);
    }

    return { fileName, recordId };
}

function defaultStatusMessage(status: number, fallback: string): string {
    if (status === 403) {
        return 'Anda tidak memiliki izin untuk melakukan aksi ini.';
    }

    if (status === 404) {
        return 'Data tidak ditemukan.';
    }

    if (status === 429) {
        return ISSUE_ERROR_MESSAGES.RATE_LIMITED;
    }

    return fallback;
}

export function parseIssueError(status: number, body: unknown, fallback: string): IssueApiError {
    const record = isRecord(body) ? body : {};
    const code = typeof record.code === 'string' ? record.code.trim().toUpperCase() : '';
    const rawMessage = typeof record.message === 'string' ? record.message.trim() : '';
    const fieldErrors: Record<string, string> = {};

    if (isRecord(record.field_errors)) {
        for (const [key, value] of Object.entries(record.field_errors)) {
            if (typeof value === 'string' && value.trim() !== '' && key.trim() !== '') {
                fieldErrors[key.trim()] = value.trim();
            }
        }
    }

    const mapped = code !== '' ? ISSUE_ERROR_MESSAGES[code] : undefined;
    const message = mapped ?? (rawMessage !== '' ? rawMessage : defaultStatusMessage(status, fallback));

    return {
        code,
        message,
        fieldErrors,
        reloadRecommended: code === 'REVISION_CONFLICT' || code === 'ISSUANCE_INPUTS_CHANGED',
    };
}

export function blockedReasonMessage(view: SubmissionDocumentsView): string {
    const custom = (view.blocked_message ?? '').trim();

    if (custom !== '') {
        return custom;
    }

    const reason = (view.blocked_reason ?? '').trim().toLowerCase();

    if (reason === 'anonymized' || reason === 'anonymised') {
        return 'Submisi telah dianonimkan.';
    }

    if (reason === 'rejected') {
        return 'Submisi ditolak; dokumen tidak dapat diterbitkan.';
    }

    if (reason === 'approval_required') {
        return 'Submisi harus disetujui sebelum dokumen diterbitkan.';
    }

    return 'Dokumen tidak dapat diterbitkan untuk submisi ini.';
}

export function parseVerifiedRows(raw: string): string[][] {
    return raw
        .replace(/\r\n?/g, '\n')
        .split('\n')
        .filter((line) => line.trim() !== '')
        .map((line) => line.split('\t'));
}

export function validateVerifiedRows(rows: string[][], expectedColumns: number): string | null {
    if (rows.length === 0) {
        return null;
    }

    const target = expectedColumns > 0 ? expectedColumns : (rows[0]?.length ?? 0);

    for (let index = 0; index < rows.length; index += 1) {
        const row = rows[index] ?? [];

        if (row.length !== target) {
            return `Baris ${index + 1} harus memiliki ${target} sel (saat ini ${row.length}). Pisahkan sel dengan Tab.`;
        }
    }

    return null;
}

export function generateIssueKey(): string {
    const cryptoObj = typeof globalThis !== 'undefined' ? globalThis.crypto : undefined;

    if (cryptoObj && typeof cryptoObj.randomUUID === 'function') {
        return cryptoObj.randomUUID();
    }

    const bytes = new Uint8Array(16);

    if (cryptoObj && typeof cryptoObj.getRandomValues === 'function') {
        cryptoObj.getRandomValues(bytes);
    } else {
        for (let index = 0; index < bytes.length; index += 1) {
            bytes[index] = Math.floor(Math.random() * 256);
        }
    }

    bytes[6] = ((bytes[6] ?? 0) & 0x0f) | 0x40;
    bytes[8] = ((bytes[8] ?? 0) & 0x3f) | 0x80;

    const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');

    return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

export function issueFormatLabel(format: string): string {
    const normalized = (format || '').trim().toLowerCase();

    if (normalized === 'print') {
        return 'Cetak';
    }

    if (normalized === 'docx') {
        return 'Word (.docx)';
    }

    return normalized !== '' ? normalized.toUpperCase() : '—';
}

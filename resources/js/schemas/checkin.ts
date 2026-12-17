import type { PublicReceiptVerification, PublicVerificationKind } from '../types/checkin';
import type { ParsedApiError } from './publicPage';

export const CHECKIN_PIN_PATTERN = /^\d{4,6}$/;

export function isValidCheckinPin(value: string): boolean {
    return CHECKIN_PIN_PATTERN.test(value.trim());
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function asString(value: unknown, fallback = ''): string {
    return typeof value === 'string' ? value : fallback;
}

function nonEmpty(value: unknown): string {
    return typeof value === 'string' ? value.trim() : '';
}

export function parsePublicVerification(body: unknown, kind: PublicVerificationKind): PublicReceiptVerification | null {
    if (!isRecord(body)) {
        return null;
    }

    const raw = kind === 'receipt' ? body.receipt : body.ticket;

    if (!isRecord(raw)) {
        return null;
    }

    const receiptNumber = nonEmpty(raw.receipt_number);

    if (receiptNumber === '') {
        return null;
    }

    return {
        status_label: asString(raw.status_label),
        status_category: asString(raw.status_category),
        receipt_number: receiptNumber,
        asset_title: asString(raw.asset_title),
        slug: asString(raw.slug),
        version: typeof raw.version === 'number' && Number.isFinite(raw.version) ? raw.version : 0,
        status: asString(raw.status),
        submitted_at: asString(raw.submitted_at),
    };
}

export function verificationErrorMessage(kind: PublicVerificationKind, status: number, err: ParsedApiError): string {
    const code = err.code.trim().toUpperCase();

    if (kind === 'receipt' && (status === 404 || code === 'RECEIPT_NOT_FOUND')) {
        return 'Receipt tidak ditemukan.';
    }

    if (kind === 'ticket' && (status === 404 || code === 'TICKET_NOT_FOUND')) {
        return 'Tiket tidak ditemukan atau sudah dicabut.';
    }

    if (status === 429) {
        return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
    }

    return err.message.trim() || 'Verifikasi gagal. Coba lagi beberapa saat lagi.';
}

export interface CheckinFormValues {
    asset_id: string;
    reference: string;
    pin: string;
}

export interface CheckinFieldErrors {
    asset_id?: string;
    reference?: string;
    pin?: string;
}

export function validateCheckinForm(values: CheckinFormValues): CheckinFieldErrors {
    const errors: CheckinFieldErrors = {};
    const assetId = values.asset_id.trim();
    const reference = values.reference.trim();
    const pin = values.pin.trim();

    if (assetId === '') {
        errors.asset_id = 'Pilih event terlebih dahulu.';
    }

    if (reference === '') {
        errors.reference = 'Referensi tiket atau ID pengajuan wajib diisi.';
    }

    if (pin === '') {
        errors.pin = 'PIN petugas wajib diisi.';
    } else if (!CHECKIN_PIN_PATTERN.test(pin)) {
        errors.pin = 'PIN petugas harus 4–6 digit angka.';
    }

    return errors;
}

export interface NormalizedCheckinErrors {
    general: string[];
    fields: CheckinFieldErrors;
}

const CHECKIN_FIELD_KEYS: Record<string, keyof CheckinFieldErrors> = {
    asset_id: 'asset_id',
    event: 'asset_id',
    reference: 'reference',
    pin: 'pin',
};

export function normalizeCheckinErrors(
    raw: Record<string, string | undefined> | null | undefined,
): NormalizedCheckinErrors {
    const general: string[] = [];
    const fields: CheckinFieldErrors = {};

    if (!raw) {
        return { general, fields };
    }

    const generalMessage = nonEmpty(raw.general);

    if (generalMessage !== '') {
        general.push(generalMessage);
    }

    for (const [rawKey, rawValue] of Object.entries(raw)) {
        const message = nonEmpty(rawValue);

        if (message === '') {
            continue;
        }

        const key = rawKey.trim().toLowerCase();

        if (key === 'general') {
            continue;
        }

        const field = CHECKIN_FIELD_KEYS[key];

        if (field) {
            if (!fields[field]) {
                fields[field] = message;
            }
        } else {
            general.push(message);
        }
    }

    return { general, fields };
}

export interface HttpExceptionLike {
    status?: number;
    data?: unknown;
}

// Inertia v3 passes HTTP error responses (403/429/...) to `onHttpException` with the
// parsed response body, which can be the Error page payload or a JSON problem object.
export function httpExceptionMessage(response: HttpExceptionLike, fallback: string): string {
    const status = typeof response.status === 'number' ? response.status : 0;

    if (status === 429) {
        return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
    }

    if (status === 403) {
        return 'Anda tidak memiliki izin untuk melakukan aksi ini.';
    }

    if (status === 401) {
        return 'Sesi Anda telah berakhir. Silakan masuk kembali.';
    }

    const data = isRecord(response.data) ? response.data : null;
    const props = data && isRecord(data.props) ? data.props : null;
    const errorProp = props && isRecord(props.error) ? props.error : null;
    const fieldErrors = data && isRecord(data.field_errors) ? data.field_errors : null;
    const serverMessage = nonEmpty(errorProp?.message) || nonEmpty(data?.message);

    if (serverMessage !== '') {
        return serverMessage;
    }

    if (fieldErrors) {
        const firstMessage = Object.values(fieldErrors)
            .map(nonEmpty)
            .find((message) => message !== '');

        if (firstMessage) {
            return firstMessage;
        }
    }

    return fallback;
}

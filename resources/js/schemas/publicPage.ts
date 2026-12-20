import type { Choice, HtmlFieldInfo, PageField, PublicPage, PublicPageHtml, PublicPageSettings } from '../types/pages';

export type PublicAnswerValue = string | string[] | boolean;
export type PublicAnswers = Record<string, PublicAnswerValue>;

export interface PublicReceipt {
    submission_id: string;
    receipt_number: string;
    submitted_at: string;
    status: string;
    status_label: string;
    status_category: string;
    ticket_token?: string;
    tracking_token?: string;
}

export interface ParsedApiError {
    code: string;
    message: string;
    field_errors: Record<string, string>;
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function asString(value: unknown, fallback = ''): string {
    return typeof value === 'string' ? value : fallback;
}

function asBoolean(value: unknown, fallback: boolean): boolean {
    return typeof value === 'boolean' ? value : fallback;
}

function parseChoice(value: unknown): Choice | null {
    if (!isRecord(value)) {
        return null;
    }

    const id = asString(value.id);
    const label = asString(value.label);

    if (id === '' && label === '') {
        return null;
    }

    return { id: id || label, label };
}

export function parsePageField(value: unknown): PageField | null {
    if (!isRecord(value)) {
        return null;
    }

    const id = asString(value.id);

    if (id === '') {
        return null;
    }

    const options = Array.isArray(value.options)
        ? value.options.map(parseChoice).filter((option): option is Choice => option !== null)
        : [];
    const masterId = asString(value.master_id, asString(value.masterId)).trim();
    const rawMasterVersion = value.master_version ?? value.masterVersion;
    const masterVersion =
        typeof rawMasterVersion === 'number' && Number.isFinite(rawMasterVersion) ? rawMasterVersion : null;
    const keyColumn = asString(value.key_column, asString(value.keyColumn)).trim();
    const lookupField = asString(value.lookup_field, asString(value.lookupField)).trim();
    const lookupColumn = asString(value.lookup_column, asString(value.lookupColumn)).trim();

    return {
        id,
        type: asString(value.type, 'short'),
        label: asString(value.label),
        required: asBoolean(value.required, false),
        description: asString(value.description),
        placeholder: asString(value.placeholder),
        options,
        sensitive: asBoolean(value.sensitive, false),
        default_value: asString(value.default_value),
        ...(masterId !== ''
            ? {
                  master_id: masterId,
                  master_version: masterVersion,
                  key_column: keyColumn,
                  lookup_field: lookupField,
                  lookup_column: lookupColumn,
              }
            : {}),
    };
}

export function isPublicLookupField(field: PageField): boolean {
    return (
        typeof field.master_id === 'string' &&
        field.master_id.trim() !== '' &&
        field.master_id.trim() !== '00000000-0000-0000-0000-000000000000'
    );
}

export interface PublicLookupResult {
    found: boolean;
    key: string;
    dataset_id: string;
    version: number;
    field_values: Record<string, string>;
}

export interface PublicLookupOtpStart {
    challenge_id: string;
    message: string;
}

export function parsePublicLookupResult(value: unknown): PublicLookupResult | null {
    if (!isRecord(value) || typeof value.found !== 'boolean') {
        return null;
    }

    const fieldValues: Record<string, string> = {};

    if (isRecord(value.field_values)) {
        for (const [fieldId, raw] of Object.entries(value.field_values)) {
            if (fieldId !== '' && typeof raw === 'string') {
                fieldValues[fieldId] = raw;
            }
        }
    }

    return {
        found: value.found,
        key: asString(value.key),
        dataset_id: asString(value.dataset_id),
        version: typeof value.version === 'number' && Number.isFinite(value.version) ? value.version : 0,
        field_values: fieldValues,
    };
}

export function parsePublicLookupOtpStart(value: unknown): PublicLookupOtpStart | null {
    if (!isRecord(value)) {
        return null;
    }

    const challengeId = asString(value.challenge_id);

    if (challengeId === '') {
        return null;
    }

    return {
        challenge_id: challengeId,
        message: asString(value.message),
    };
}

function parsePublicSettings(value: unknown): PublicPageSettings {
    const raw = isRecord(value) ? value : {};

    return {
        locale: asString(raw.locale, 'id'),
        collect_responses: asBoolean(raw.collect_responses, true),
        allow_manual: asBoolean(raw.allow_manual, true),
        receipt: asBoolean(raw.receipt, true),
        approval: asBoolean(raw.approval, false),
        protected: asBoolean(raw.protected, false),
        password_set: asBoolean(raw.password_set, false),
        start_at: typeof raw.start_at === 'string' ? raw.start_at : null,
        end_at: typeof raw.end_at === 'string' ? raw.end_at : null,
        unique_key: asBoolean(raw.unique_key, false),
        unique_field_id: typeof raw.unique_field_id === 'string' ? raw.unique_field_id : null,
        ticket: asBoolean(raw.ticket, false),
        show_tracking_stages: asBoolean(raw.show_tracking_stages, false),
        result_mode: asString(raw.result_mode, 'personal'),
    };
}

export const VISITOR_SIGN_IN_REQUIRED_CODE = 'VISITOR_SIGN_IN_REQUIRED';

const VISITOR_SIGN_IN_ERROR_MESSAGES: Record<string, string> = {
    access_denied: 'Akses Google dibatalkan.',
    invalid_state: 'Sesi login tidak valid atau sudah kedaluwarsa. Silakan coba lagi.',
    provider_error: 'Gagal memproses login Google. Coba lagi beberapa saat.',
    google_unavailable: 'Login Google belum dikonfigurasi untuk workspace ini.',
    domain_rejected: 'Akun Google Anda tidak diizinkan untuk formulir ini.',
    unavailable: 'Halaman atau sesi login tidak tersedia.',
};

const VISITOR_SIGN_IN_ERROR_FALLBACK = 'Login Google gagal. Silakan coba lagi.';

export const VISITOR_SESSION_EXPIRED_MESSAGE =
    'Sesi masuk Google Anda telah berakhir. Silakan masuk kembali untuk melanjutkan.';

export function visitorSignInErrorMessage(code: string | null | undefined): string | null {
    if (typeof code !== 'string') {
        return null;
    }

    const normalized = code.trim().toLowerCase();

    if (normalized === '') {
        return null;
    }

    return VISITOR_SIGN_IN_ERROR_MESSAGES[normalized] ?? VISITOR_SIGN_IN_ERROR_FALLBACK;
}

function parseHtmlField(value: unknown): HtmlFieldInfo | null {
    if (!isRecord(value)) {
        return null;
    }
    const id = asString(value.id);
    const name = asString(value.name);

    if (id === '' || name === '') {
        return null;
    }

    return {
        id,
        name,
        type: asString(value.type, 'text'),
        required: asBoolean(value.required, false),
        sensitive: asBoolean(value.sensitive, false),
    };
}

function parsePublicHtml(value: unknown): PublicPageHtml | null {
    if (!isRecord(value)) {
        return null;
    }
    const source = asString(value.source);
    if (source.trim() === '') {
        return null;
    }
    const fields = Array.isArray(value.fields)
        ? value.fields.map(parseHtmlField).filter((field): field is HtmlFieldInfo => field !== null)
        : [];

    return {
        file_name: asString(value.file_name, 'index.html') || 'index.html',
        source,
        fields,
        collect: asBoolean(value.collect, false),
    };
}

export function parsePublicPage(value: unknown): PublicPage | null {
    if (!isRecord(value)) {
        return null;
    }

    const assetId = asString(value.asset_id);
    const slug = asString(value.slug);

    if (assetId === '' || slug === '') {
        return null;
    }

    const fields = Array.isArray(value.fields)
        ? value.fields.map(parsePageField).filter((field): field is PageField => field !== null)
        : null;
    const visitorEmail =
        typeof value.visitor_email === 'string' && value.visitor_email.trim() !== ''
            ? value.visitor_email.trim()
            : null;
    const visitorSignInConfigured =
        typeof value.visitor_sign_in_configured === 'boolean' ? value.visitor_sign_in_configured : undefined;

    return {
        asset_id: assetId,
        type: asString(value.type, 'page'),
        title: asString(value.title),
        description: asString(value.description),
        slug,
        version: typeof value.version === 'number' && Number.isFinite(value.version) ? value.version : 1,
        color: asString(value.color, '#10b981'),
        locked: asBoolean(value.locked, false),
        fields,
        html: parsePublicHtml(value.html),
        settings: parsePublicSettings(value.settings),
        require_ui_sign_in: asBoolean(value.require_ui_sign_in, false),
        visitor_signed_in: asBoolean(value.visitor_signed_in, false),
        visitor_email: visitorEmail,
        ...(visitorSignInConfigured !== undefined ? { visitor_sign_in_configured: visitorSignInConfigured } : {}),
    };
}

export function parseUnlockResponse(value: unknown): { page: PublicPage; unlock_token: string } | null {
    if (!isRecord(value)) {
        return null;
    }

    const page = parsePublicPage(value.page);
    const unlockToken = asString(value.unlock_token);

    if (!page || unlockToken === '') {
        return null;
    }

    return { page, unlock_token: unlockToken };
}

export function parsePublicReceipt(value: unknown): PublicReceipt | null {
    if (!isRecord(value)) {
        return null;
    }

    const receiptNumber = asString(value.receipt_number);

    if (receiptNumber === '') {
        return null;
    }

    const ticketToken = asString(value.ticket_token);
    const trackingToken = asString(value.tracking_token);

    return {
        submission_id: asString(value.submission_id),
        receipt_number: receiptNumber,
        submitted_at: asString(value.submitted_at),
        status: asString(value.status),
        status_label: asString(value.status_label),
        status_category: asString(value.status_category),
        ...(ticketToken !== '' ? { ticket_token: ticketToken } : {}),
        ...(trackingToken !== '' ? { tracking_token: trackingToken } : {}),
    };
}

export function parseSubmitResponse(value: unknown): PublicReceipt | null {
    if (!isRecord(value) || value.success !== true) {
        return null;
    }

    return parsePublicReceipt(value.receipt);
}

export function parseApiError(value: unknown): ParsedApiError {
    if (!isRecord(value)) {
        return { code: '', message: '', field_errors: {} };
    }

    const fieldErrors: Record<string, string> = {};

    if (isRecord(value.field_errors)) {
        for (const [key, raw] of Object.entries(value.field_errors)) {
            if (typeof raw === 'string' && raw.trim() !== '') {
                fieldErrors[key] = raw;
            }
        }
    }

    return {
        code: asString(value.code),
        message: asString(value.message),
        field_errors: fieldErrors,
    };
}

const CONTENT_TYPES: ReadonlySet<string> = new Set(['heading', 'markdown', 'break']);
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export function buildInitialAnswers(fields: PageField[]): PublicAnswers {
    const answers: PublicAnswers = {};

    for (const field of fields) {
        if (CONTENT_TYPES.has(field.type)) {
            continue;
        }

        const defaultValue = field.type === 'file' ? '' : (field.default_value ?? '');

        if (field.type === 'checkboxes') {
            const optionLabels = new Set((field.options ?? []).map((option) => option.label));
            const defaults =
                defaultValue.trim() === ''
                    ? []
                    : defaultValue
                          .split(',')
                          .map((value) => value.trim())
                          .filter((value) => value !== '' && (optionLabels.size === 0 || optionLabels.has(value)));

            answers[field.id] = defaults;
        } else if (field.type === 'terms') {
            answers[field.id] = defaultValue.trim().toLowerCase() === 'true';
        } else if (field.type === 'rating') {
            answers[field.id] = /^[1-5]$/.test(defaultValue.trim()) ? defaultValue.trim() : '';
        } else {
            answers[field.id] = defaultValue;
        }
    }

    return answers;
}

export function validatePublicAnswers(fields: PageField[], answers: PublicAnswers): Record<string, string> {
    const errors: Record<string, string> = {};

    for (const field of fields) {
        if (CONTENT_TYPES.has(field.type)) {
            continue;
        }

        const value = answers[field.id];

        if (field.type === 'terms') {
            if (field.required && value !== true) {
                errors[field.id] = 'Persetujuan wajib dicentang.';
            }

            continue;
        }

        if (field.type === 'checkboxes') {
            const selected = Array.isArray(value) ? value : [];

            if (field.required && selected.length === 0) {
                errors[field.id] = 'Pilih minimal satu opsi.';
            }

            continue;
        }

        const text = typeof value === 'string' ? value.trim() : '';

        if (field.required && text === '') {
            errors[field.id] =
                field.type === 'rating'
                    ? 'Pilih rating 1–5.'
                    : field.type === 'file'
                      ? 'Wajib diunggah.'
                      : 'Wajib diisi.';
            continue;
        }

        if (text === '') {
            continue;
        }

        if (field.type === 'file') {
            if (!UUID_PATTERN.test(text)) {
                errors[field.id] = 'Unggah ulang berkas.';
            }
            continue;
        }

        if (field.type === 'email' && !EMAIL_PATTERN.test(text)) {
            errors[field.id] = 'Format email tidak valid.';
            continue;
        }

        if (field.type === 'number' && !Number.isFinite(Number(text))) {
            errors[field.id] = 'Masukkan angka yang valid.';
            continue;
        }

        if (field.type === 'rating' && !/^[1-5]$/.test(text)) {
            errors[field.id] = 'Pilih rating 1–5.';
            continue;
        }

        if (field.type === 'dropdown' || field.type === 'choice') {
            const optionLabels = (field.options ?? []).map((option) => option.label).filter((label) => label !== '');

            if (optionLabels.length > 0 && !optionLabels.includes(text)) {
                errors[field.id] = 'Pilih salah satu opsi yang tersedia.';
            }
        }
    }

    return errors;
}

export function buildPublicAnswersPayload(fields: PageField[], answers: PublicAnswers): Record<string, unknown> {
    const payload: Record<string, unknown> = {};

    for (const field of fields) {
        if (CONTENT_TYPES.has(field.type)) {
            continue;
        }

        const value = answers[field.id];

        if (field.type === 'terms') {
            payload[field.id] = value === true;
            continue;
        }

        if (field.type === 'checkboxes') {
            const selected = Array.isArray(value)
                ? value.filter((item): item is string => typeof item === 'string' && item.trim() !== '')
                : [];

            if (selected.length > 0) {
                payload[field.id] = selected;
            }

            continue;
        }

        if (typeof value === 'string') {
            const trimmed = value.trim();

            if (trimmed !== '') {
                payload[field.id] = trimmed;
            }
        }
    }

    return payload;
}

export function createIdempotencyKey(): string {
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

import type { HtmlFieldInfo } from '../types';

export const MAX_HTML_UPLOAD_BYTES = 500_000;
export const HTML_HEIGHT_MIN = 280;
export const HTML_HEIGHT_MAX = 12_000;
export const HTML_HEIGHT_CEILING = 100_000;
export const HTML_VALUE_MAX_CHARS = 20_000;
export const HTML_ARRAY_MAX_ITEMS = 100;
export const HTML_ARRAY_ITEM_MAX_CHARS = 1_000;
export const HTML_REQUEST_ID_MAX_CHARS = 100;

export interface HtmlValidationResult {
    clean_html: string;
    fields: HtmlFieldInfo[];
    form_count: number;
    has_inputs: boolean;
    size_bytes: number;
    warnings?: string[];
}

export type SandboxValues = Record<string, string | string[]>;

export type SandboxIncomingMessage =
    | { type: 'tautan:ready' }
    | { type: 'tautan:height'; height: number }
    | { type: 'tautan:draft'; values: SandboxValues }
    | { type: 'tautan:submit'; values: SandboxValues; requestId: string };

export interface SandboxRestoreMessage {
    type: 'tautan:restore';
    token: string;
    values: SandboxValues;
}

export interface SandboxResultMessage {
    type: 'tautan:result';
    token: string;
    success: boolean;
    message: string;
}

export function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function htmlFileError(fileName: string, size: number): string | null {
    const lower = fileName.trim().toLowerCase();
    if (!(lower.endsWith('.htm') || lower.endsWith('.html'))) {
        return 'Pilih berkas dengan ekstensi .htm atau .html.';
    }
    if (!Number.isFinite(size) || size <= 0) {
        return 'Berkas HTML kosong.';
    }
    if (size > MAX_HTML_UPLOAD_BYTES) {
        return 'Berkas HTML maksimal 500 KB.';
    }
    return null;
}

export function formatHtmlBytes(size: number): string {
    if (!Number.isFinite(size) || size < 0) {
        return '0 B';
    }
    if (size < 1024) {
        return `${Math.round(size)} B`;
    }
    return `${(size / 1024).toFixed(1)} KB`;
}

export function parseHtmlValidationResult(value: unknown): HtmlValidationResult | null {
    if (!isRecord(value) || typeof value.clean_html !== 'string' || value.clean_html.trim() === '') {
        return null;
    }
    const fields: HtmlFieldInfo[] = [];
    if (Array.isArray(value.fields)) {
        for (const item of value.fields) {
            if (!isRecord(item)) {
                continue;
            }
            const id = typeof item.id === 'string' ? item.id : '';
            const name = typeof item.name === 'string' ? item.name : '';
            if (id === '' || name === '') {
                continue;
            }
            fields.push({
                id,
                name,
                type: typeof item.type === 'string' ? item.type : 'text',
                required: item.required === true,
                sensitive: item.sensitive === true,
            });
        }
    }
    const warnings = Array.isArray(value.warnings)
        ? value.warnings.filter((warning): warning is string => typeof warning === 'string' && warning.trim() !== '')
        : [];
    return {
        clean_html: value.clean_html,
        fields,
        form_count: typeof value.form_count === 'number' && Number.isFinite(value.form_count) ? value.form_count : 0,
        has_inputs: value.has_inputs === true,
        size_bytes: typeof value.size_bytes === 'number' && Number.isFinite(value.size_bytes) ? value.size_bytes : 0,
        ...(warnings.length > 0 ? { warnings } : {}),
    };
}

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

export async function inspectHtmlSource(html: string): Promise<HtmlValidationResult> {
    const headers: Record<string, string> = {
        Accept: 'application/json',
        'Content-Type': 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
    };
    const xsrf = readXsrfToken();
    if (xsrf) {
        headers['X-XSRF-TOKEN'] = xsrf;
    }
    const response = await fetch('/pages/html/validate', {
        method: 'POST',
        credentials: 'same-origin',
        headers,
        body: JSON.stringify({ html }),
    });
    let body: unknown = null;
    try {
        body = (await response.json()) as unknown;
    } catch {
        body = null;
    }
    if (!response.ok) {
        const message =
            isRecord(body) && typeof body.message === 'string' && body.message.trim() !== ''
                ? body.message.trim()
                : 'HTML gagal diperiksa.';
        throw new Error(translateHtmlApiError(message));
    }
    const parsed = parseHtmlValidationResult(body);
    if (!parsed) {
        throw new Error('Respons validasi HTML tidak valid.');
    }
    return parsed;
}

export function translateHtmlApiError(message: string): string {
    const lowered = message.toLowerCase();
    if (lowered.includes('too large') || lowered.includes('500 kb')) {
        return 'Berkas HTML maksimal 500 KB.';
    }
    if (lowered.includes('too many')) {
        return 'HTML maksimal memiliki 100 field unik.';
    }
    if (lowered.includes('reserved')) {
        return 'Nama field HTML mengandung nama yang tidak diizinkan.';
    }
    if (lowered.includes('validation failed') || lowered.includes('kosong')) {
        return 'HTML tidak boleh kosong.';
    }
    if (lowered.includes('invalid payload') || lowered.includes('json')) {
        return 'Payload HTML tidak valid.';
    }
    return message;
}

export function createBridgeToken(): string {
    const cryptoObj = typeof globalThis !== 'undefined' ? globalThis.crypto : undefined;
    const bytes = new Uint8Array(16);
    if (cryptoObj && typeof cryptoObj.getRandomValues === 'function') {
        cryptoObj.getRandomValues(bytes);
    } else {
        for (let index = 0; index < bytes.length; index += 1) {
            bytes[index] = Math.floor(Math.random() * 256);
        }
    }
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

export function clampSandboxHeight(raw: number): number {
    if (!Number.isFinite(raw)) {
        return HTML_HEIGHT_MIN;
    }
    return Math.min(HTML_HEIGHT_MAX, Math.max(HTML_HEIGHT_MIN, Math.round(raw)));
}

function parseSandboxValues(raw: unknown, allowedIds: ReadonlySet<string>): SandboxValues | null {
    if (!isRecord(raw)) {
        return null;
    }
    const values: SandboxValues = {};
    for (const [fieldId, rawValue] of Object.entries(raw)) {
        if (!allowedIds.has(fieldId)) {
            continue;
        }
        if (typeof rawValue === 'string') {
            if (rawValue.length > HTML_VALUE_MAX_CHARS) {
                return null;
            }
            values[fieldId] = rawValue;
            continue;
        }
        if (Array.isArray(rawValue)) {
            if (rawValue.length > HTML_ARRAY_MAX_ITEMS) {
                return null;
            }
            const items: string[] = [];
            for (const item of rawValue) {
                if (typeof item !== 'string' || item.length > HTML_ARRAY_ITEM_MAX_CHARS) {
                    return null;
                }
                items.push(item);
            }
            values[fieldId] = items;
            continue;
        }
        return null;
    }
    return values;
}

export function parseSandboxMessage(
    raw: unknown,
    allowedIds: ReadonlySet<string>,
    expectedToken: string,
): SandboxIncomingMessage | null {
    if (!isRecord(raw)) {
        return null;
    }
    if (typeof raw.token !== 'string' || raw.token !== expectedToken || typeof raw.type !== 'string') {
        return null;
    }
    switch (raw.type) {
        case 'tautan:ready':
            return { type: 'tautan:ready' };
        case 'tautan:height': {
            if (typeof raw.height !== 'number' || !Number.isFinite(raw.height) || raw.height < 0) {
                return null;
            }
            if (raw.height > HTML_HEIGHT_CEILING) {
                return null;
            }
            return { type: 'tautan:height', height: clampSandboxHeight(raw.height) };
        }
        case 'tautan:draft': {
            const values = parseSandboxValues(raw.values, allowedIds);
            return values ? { type: 'tautan:draft', values } : null;
        }
        case 'tautan:submit': {
            const values = parseSandboxValues(raw.values, allowedIds);
            if (!values) {
                return null;
            }
            if (
                typeof raw.requestId !== 'string' ||
                raw.requestId.length === 0 ||
                raw.requestId.length > HTML_REQUEST_ID_MAX_CHARS
            ) {
                return null;
            }
            return { type: 'tautan:submit', values, requestId: raw.requestId };
        }
        default:
            return null;
    }
}

export function loadSavedDraft(storageKey: string | null): SandboxValues | null {
    if (!storageKey || typeof window === 'undefined') {
        return null;
    }
    try {
        const raw = window.localStorage.getItem(storageKey);
        if (!raw) {
            return null;
        }
        const parsed = JSON.parse(raw) as unknown;
        if (!isRecord(parsed)) {
            return null;
        }
        const values: SandboxValues = {};
        for (const [key, value] of Object.entries(parsed)) {
            if (typeof value === 'string') {
                values[key] = value;
            } else if (Array.isArray(value) && value.every((item) => typeof item === 'string')) {
                values[key] = value as string[];
            }
        }
        return Object.keys(values).length > 0 ? values : null;
    } catch {
        return null;
    }
}

export function saveDraft(storageKey: string | null, values: SandboxValues): void {
    if (!storageKey || typeof window === 'undefined') {
        return;
    }
    try {
        if (Object.keys(values).length === 0) {
            window.localStorage.removeItem(storageKey);
            return;
        }
        window.localStorage.setItem(storageKey, JSON.stringify(values));
    } catch {
        // Storage may be unavailable (private mode/quota); the form keeps working in memory.
    }
}

export function clearSavedDraft(storageKey: string | null): void {
    if (!storageKey || typeof window === 'undefined') {
        return;
    }
    try {
        window.localStorage.removeItem(storageKey);
    } catch {
        // Ignore storage cleanup failures.
    }
}

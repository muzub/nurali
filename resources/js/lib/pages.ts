// Shared helpers for the Pages soft-delete (move to Recycle Bin) confirmation flow.
import { firstErrorMessage, isPageRevisionConflict } from '../schemas/pages';

export interface PageHttpExceptionLike {
    status?: number;
    data?: unknown;
}

export interface PageDeleteFailure {
    message: string;
    conflict: boolean;
}

export const PAGE_DELETE_CONFLICT_MESSAGE = 'Halaman berubah di tempat lain. Muat ulang halaman sebelum menghapus.';

const CODE_LIKE_PATTERN = /^[A-Z0-9_.:/-]+$/;
const CONFLICT_PATTERN = /revision[_ ]?conflict|conflict/i;
const DELETE_CONFLICT_MESSAGE_PATTERN =
    /revision[_ ]?conflict|conflict|konflik|halaman berubah|di tempat lain|stale revision/i;

function clean(value: unknown): string {
    return typeof value === 'string' ? value.trim() : '';
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function exceptionStatus(response: PageHttpExceptionLike): number {
    return typeof response.status === 'number' && Number.isFinite(response.status) ? response.status : 0;
}

interface InspectedPageException {
    message: string;
    code: string;
    fieldMessage: string;
}

function inspectExceptionPayload(data: unknown): InspectedPageException {
    const result: InspectedPageException = { message: '', code: '', fieldMessage: '' };
    const queue: unknown[] = [data];
    let visited = 0;

    while (queue.length > 0 && visited < 80) {
        const current = queue.shift();
        visited += 1;

        if (Array.isArray(current)) {
            queue.push(...current);
            continue;
        }

        if (!isRecord(current)) {
            continue;
        }

        for (const [key, value] of Object.entries(current)) {
            const lowerKey = key.toLowerCase();

            if (typeof value === 'string') {
                const text = value.trim();

                if (text === '') {
                    continue;
                }

                if ((lowerKey === 'message' || lowerKey === 'detail') && result.message === '') {
                    result.message = text;
                }

                if ((lowerKey === 'code' || lowerKey === 'error_code') && result.code === '') {
                    result.code = text;
                }

                if ((lowerKey === 'general' || lowerKey === 'error') && result.fieldMessage === '') {
                    result.fieldMessage = text;
                }
            } else if (Array.isArray(value)) {
                if (lowerKey === 'field_errors' || lowerKey === 'errors') {
                    const first = value.find(
                        (entry): entry is string => typeof entry === 'string' && entry.trim() !== '',
                    );

                    if (first && result.fieldMessage === '') {
                        result.fieldMessage = first.trim();
                    }
                }

                queue.push(value);
            } else if (isRecord(value)) {
                if (lowerKey === 'field_errors' || lowerKey === 'errors') {
                    for (const entry of Object.values(value)) {
                        if (typeof entry === 'string' && entry.trim() !== '') {
                            if (result.fieldMessage === '') {
                                result.fieldMessage = entry.trim();
                            }

                            break;
                        }
                    }
                }

                queue.push(value);
            }
        }
    }

    return result;
}

// Maps Inertia validation errors from DELETE /pages/{page} to a dialog message.
export function resolvePageDeleteErrors(
    raw: Record<string, string | undefined> | null | undefined,
    fallback: string,
): PageDeleteFailure {
    if (isPageRevisionConflict(raw)) {
        return { message: PAGE_DELETE_CONFLICT_MESSAGE, conflict: true };
    }

    const general = clean(raw?.general);

    if (general !== '') {
        if (DELETE_CONFLICT_MESSAGE_PATTERN.test(general)) {
            return { message: PAGE_DELETE_CONFLICT_MESSAGE, conflict: true };
        }

        return { message: general, conflict: false };
    }

    return { message: firstErrorMessage(raw) ?? fallback, conflict: false };
}

// Maps an HTTP exception from DELETE /pages/{page} to a dialog message.
export function resolvePageDeleteHttpException(response: PageHttpExceptionLike, fallback: string): PageDeleteFailure {
    const status = exceptionStatus(response);
    const payload = inspectExceptionPayload(response.data);
    const serverMessage = payload.message !== '' && !CODE_LIKE_PATTERN.test(payload.message) ? payload.message : '';
    const conflictText = `${payload.code} ${payload.message} ${payload.fieldMessage}`;

    if (status === 409 || CONFLICT_PATTERN.test(conflictText)) {
        return { message: PAGE_DELETE_CONFLICT_MESSAGE, conflict: true };
    }

    if (status === 403) {
        return { message: 'Anda tidak memiliki izin untuk menghapus halaman ini.', conflict: false };
    }

    if (status === 404) {
        return { message: 'Halaman tidak ditemukan atau sudah dihapus.', conflict: false };
    }

    if (status === 401) {
        return { message: 'Sesi Anda telah berakhir. Muat ulang halaman untuk masuk kembali.', conflict: false };
    }

    if (status === 429) {
        return { message: 'Terlalu banyak permintaan. Coba lagi sebentar.', conflict: false };
    }

    if (serverMessage !== '') {
        return { message: serverMessage, conflict: false };
    }

    if (status > 0) {
        return {
            message: `Permintaan gagal diproses (HTTP ${status}). Coba lagi beberapa saat lagi.`,
            conflict: false,
        };
    }

    return { message: fallback, conflict: false };
}

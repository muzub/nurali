import type { AcceptInvitationResult, PublicInvitation } from '../types/invitations';

export type InvitationFormValues = {
    email: string;
    role_id: string;
    project_ids: string[];
};

export type InvitationFormErrors = Partial<Record<keyof InvitationFormValues | 'general', string>>;

const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export function validateInvitationForm(values: InvitationFormValues): InvitationFormErrors {
    const errors: InvitationFormErrors = {};
    const email = values.email.trim();

    if (!email) {
        errors.email = 'Email wajib diisi.';
    } else if (!EMAIL_PATTERN.test(email)) {
        errors.email = 'Format email tidak valid.';
    } else if (email.length > 255) {
        errors.email = 'Email maksimal 255 karakter.';
    }

    if (!values.role_id.trim()) {
        errors.role_id = 'Role wajib dipilih.';
    }

    if (!Array.isArray(values.project_ids)) {
        errors.project_ids = 'Daftar proyek tidak valid.';
    }

    return errors;
}

export function hasErrors(errors: InvitationFormErrors): boolean {
    return Object.values(errors).some(Boolean);
}

export interface InvitationApiError {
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

export function parsePublicInvitation(value: unknown): PublicInvitation | null {
    if (!isRecord(value)) {
        return null;
    }

    const email = asString(value.email);
    const workspaceName = asString(value.workspace_name);

    if (email === '' || workspaceName === '') {
        return null;
    }

    return {
        existing_account: asBoolean(value.existing_account, false),
        valid: asBoolean(value.valid, false),
        email,
        workspace_name: workspaceName,
        role_name: asString(value.role_name),
        expires_at: asString(value.expires_at),
    };
}

export function parseAcceptInvitationResult(value: unknown): AcceptInvitationResult | null {
    if (!isRecord(value) || value.accepted !== true) {
        return null;
    }

    const userId = asString(value.user_id);
    const workspaceId = asString(value.workspace_id);
    const email = asString(value.email);

    if (userId === '' || workspaceId === '' || email === '') {
        return null;
    }

    return {
        accepted: true,
        user_id: userId,
        workspace_id: workspaceId,
        email,
        name: asString(value.name),
        role_id: asString(value.role_id),
        workspace_name: asString(value.workspace_name),
    };
}

export function parseInvitationApiError(value: unknown): InvitationApiError {
    if (!isRecord(value)) {
        return { code: '', message: '', field_errors: {} };
    }

    const fieldErrors: Record<string, string> = {};

    if (isRecord(value.field_errors)) {
        for (const [key, raw] of Object.entries(value.field_errors)) {
            if (typeof raw === 'string' && raw.trim() !== '') {
                fieldErrors[key] = raw;
            } else if (Array.isArray(raw)) {
                const first = raw.find((item): item is string => typeof item === 'string' && item.trim() !== '');

                if (first) {
                    fieldErrors[key] = first;
                }
            }
        }
    }

    return {
        code: asString(value.code),
        message: asString(value.message),
        field_errors: fieldErrors,
    };
}

export function acceptInvitationErrorMessage(status: number, error: InvitationApiError): string {
    switch (error.code) {
        case 'INVITATION_NOT_FOUND':
        case 'INVALID_TOKEN':
            return 'Undangan tidak ditemukan atau sudah kedaluwarsa.';
        case 'ACCEPT_FAILED':
            return 'Gagal menerima undangan. Silakan coba lagi beberapa saat lagi.';
        case 'INVITATION_AUTH_REQUIRED':
            return 'Password salah atau kredensial akun tidak valid. Periksa kembali lalu coba lagi.';
        case 'VALIDATION_FAILED':
            return 'Periksa kembali data yang diisi.';
        case 'INVALID_REQUEST':
            return 'Permintaan tidak valid. Muat ulang halaman lalu coba lagi.';
        case 'RATE_LIMITED':
            return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
        default:
            break;
    }

    if (status === 404) {
        return 'Undangan tidak ditemukan atau sudah kedaluwarsa.';
    }

    if (status === 429) {
        return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
    }

    return error.message.trim() || 'Gagal menerima undangan. Silakan coba lagi beberapa saat lagi.';
}

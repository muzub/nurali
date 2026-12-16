export const DEFAULT_USER_COLOR = '#10b981';

export const USER_COLOR_PRESETS = ['#10b981', '#3b82f6', '#8b5cf6', '#f59e0b', '#ef4444', '#64748b'] as const;

export type WorkspaceUserFormMode = 'create' | 'edit';

export type WorkspaceUserFormValues = {
    name: string;
    email: string;
    phone: string;
    color: string;
    role_id: string;
    password: string;
    is_active: boolean;
    project_ids: string[];
};

export type WorkspaceUserFormErrors = Partial<
    Record<'name' | 'email' | 'phone' | 'color' | 'role_id' | 'password' | 'project_ids', string>
>;

const HEX_COLOR = /^#[0-9a-fA-F]{6}$/;
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export function validateWorkspaceUserForm(
    values: WorkspaceUserFormValues,
    mode: WorkspaceUserFormMode = 'create',
): WorkspaceUserFormErrors {
    const errors: WorkspaceUserFormErrors = {};
    const name = values.name.trim();

    if (!name) {
        errors.name = 'Nama wajib diisi.';
    } else if (name.length > 255) {
        errors.name = 'Nama maksimal 255 karakter.';
    }

    if (mode === 'create') {
        const email = values.email.trim();

        if (!email) {
            errors.email = 'Email wajib diisi.';
        } else if (!EMAIL_PATTERN.test(email)) {
            errors.email = 'Format email tidak valid.';
        } else if (email.length > 255) {
            errors.email = 'Email maksimal 255 karakter.';
        }
    }

    if (values.phone.trim().length > 64) {
        errors.phone = 'Telepon maksimal 64 karakter.';
    }

    if (!HEX_COLOR.test(values.color.trim())) {
        errors.color = 'Warna harus berupa hex seperti #10b981.';
    }

    if (!values.role_id.trim()) {
        errors.role_id = 'Role wajib dipilih.';
    }

    if (values.password.length > 0 && values.password.length < 8) {
        errors.password = 'Password minimal 8 karakter.';
    }

    if (!Array.isArray(values.project_ids)) {
        errors.project_ids = 'Daftar proyek tidak valid.';
    }

    return errors;
}

export function hasErrors(errors: WorkspaceUserFormErrors): boolean {
    return Object.values(errors).some(Boolean);
}

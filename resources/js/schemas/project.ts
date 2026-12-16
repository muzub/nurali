export const DEFAULT_PROJECT_COLOR = '#10b981';

export const PROJECT_COLOR_PRESETS = ['#10b981', '#3b82f6', '#8b5cf6', '#f59e0b', '#ef4444', '#64748b'] as const;

export type ProjectFormValues = {
    name: string;
    description: string;
    color: string;
};

export type ProjectFormErrors = Partial<Record<keyof ProjectFormValues, string>>;

const HEX_COLOR = /^#[0-9a-fA-F]{6}$/;

export function validateProjectForm(values: ProjectFormValues): ProjectFormErrors {
    const errors: ProjectFormErrors = {};
    const name = values.name.trim();

    if (!name) {
        errors.name = 'Nama proyek wajib diisi.';
    } else if (name.length > 255) {
        errors.name = 'Nama proyek maksimal 255 karakter.';
    }

    if (values.description.trim().length > 1000) {
        errors.description = 'Deskripsi maksimal 1000 karakter.';
    }

    if (!HEX_COLOR.test(values.color.trim())) {
        errors.color = 'Warna harus berupa hex seperti #10b981.';
    }

    return errors;
}

export function hasErrors(errors: Record<string, string | undefined>): boolean {
    return Object.values(errors).some(Boolean);
}

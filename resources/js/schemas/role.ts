import type { PermissionDto } from '../types/role';

export type RoleFormValues = {
    id: string;
    name: string;
    description: string;
    permissions: string[];
};

export type RoleFormMode = 'create' | 'edit';

export type RoleFormErrors = Partial<Record<keyof RoleFormValues | 'role', string>>;

const ROLE_ID_PATTERN = /^[a-z0-9][a-z0-9_-]{0,63}$/;

export function validateRoleForm(values: RoleFormValues, mode: RoleFormMode = 'create'): RoleFormErrors {
    const errors: RoleFormErrors = {};

    if (mode === 'create') {
        const id = values.id.trim();

        if (!id) {
            errors.id = 'ID role wajib diisi.';
        } else if (!ROLE_ID_PATTERN.test(id)) {
            errors.id =
                'ID harus diawali huruf kecil atau angka, dan hanya boleh berisi huruf kecil, angka, - atau _ (maksimal 64 karakter).';
        }
    }

    const name = values.name.trim();

    if (!name) {
        errors.name = 'Nama role wajib diisi.';
    } else if (name.length > 100) {
        errors.name = 'Nama role maksimal 100 karakter.';
    }

    if (values.description.trim().length > 1000) {
        errors.description = 'Deskripsi maksimal 1000 karakter.';
    }

    if (!Array.isArray(values.permissions)) {
        errors.permissions = 'Daftar izin tidak valid.';
    }

    return errors;
}

export function orderPermissions(selected: string[], catalog: PermissionDto[]): string[] {
    const selectedSet = new Set(selected);
    const catalogIds = new Set(catalog.map((permission) => permission.id));
    const ordered = catalog.filter((permission) => selectedSet.has(permission.id)).map((permission) => permission.id);

    for (const id of selected) {
        if (!catalogIds.has(id) && !ordered.includes(id)) {
            ordered.push(id);
        }
    }

    return ordered;
}

export function hasErrors(errors: RoleFormErrors): boolean {
    return Object.values(errors).some(Boolean);
}

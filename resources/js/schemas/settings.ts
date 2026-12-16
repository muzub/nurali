export const WORKSPACE_TIMEZONES = ['Asia/Jakarta', 'Asia/Makassar', 'Asia/Jayapura', 'Asia/Singapore', 'UTC'] as const;

export type SettingsFormValues = {
    name: string;
    timezone: string;
    default_role_id: string;
};

export type SettingsFormErrors = Partial<Record<keyof SettingsFormValues, string>>;

export function validateSettingsForm(values: SettingsFormValues): SettingsFormErrors {
    const errors: SettingsFormErrors = {};
    const name = values.name.trim();

    if (!name) {
        errors.name = 'Nama workspace wajib diisi.';
    } else if (name.length > 255) {
        errors.name = 'Nama workspace maksimal 255 karakter.';
    }

    const timezone = values.timezone.trim();

    if (!timezone) {
        errors.timezone = 'Timezone wajib diisi.';
    } else if (timezone.length > 64) {
        errors.timezone = 'Timezone maksimal 64 karakter.';
    }

    return errors;
}

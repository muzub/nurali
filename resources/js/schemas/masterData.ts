import type { DataRow } from '../types/masterData';

export const MAX_OPTION_LIST_ALIASES = 20;
export const MAX_OPTION_LINE_LENGTH = 255;
export const MAX_DATASET_COLUMNS = 100;
export const MAX_DATASET_ROWS = 10000;

export const DATASET_CONFLICT_MESSAGE = 'Dataset berubah di tempat lain. Muat ulang sebelum menyimpan.';
export const OPTION_LIST_CONFLICT_MESSAGE = 'Option list berubah di tempat lain. Muat ulang sebelum menyimpan.';

export type DatasetFormValues = {
    title: string;
    description: string;
    key_column: string;
    columns: string[];
    rows: DataRow[];
};

export type DatasetCreateFormValues = DatasetFormValues & {
    project_id: string;
};

export type DatasetFormErrors = Partial<
    Record<'title' | 'description' | 'project_id' | 'key_column' | 'columns' | 'rows' | 'general', string>
>;

export type OptionListFormValues = {
    name: string;
    options: string[] | string;
};

export type OptionListCreateFormValues = {
    project_id: string;
    name: string;
    options_text: string;
};

export type OptionListFormErrors = Partial<Record<'name' | 'options' | 'project_id' | 'general', string>>;

export type PublicationFormValues = {
    official: boolean;
    aliases: string[];
    projects: string[];
    parents: Record<string, string>;
};

export type PublicationFormErrors = Partial<
    Record<'official' | 'aliases' | 'projects' | 'parents' | 'general', string>
>;

export function hasErrors(errors: Record<string, string | undefined>): boolean {
    return Object.values(errors).some(Boolean);
}

export function normalizeOptionLines(text: string): string[] {
    return text
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter((line) => line !== '');
}

export function normalizeOptions(options: string[] | string | null | undefined): string[] {
    const list = typeof options === 'string' ? options.split(/\r?\n/) : Array.isArray(options) ? options : [];

    return list.map((option) => (typeof option === 'string' ? option.trim() : '')).filter((option) => option !== '');
}

export function normalizeDataRows(rows: DataRow[], columns: string[]): DataRow[] {
    const normalizedColumns = (columns ?? []).map((column) => column.trim()).filter((column) => column !== '');

    return (rows ?? []).map((row) => {
        const next: DataRow = {};

        for (const column of normalizedColumns) {
            const value = row?.[column];
            next[column] = typeof value === 'string' ? value : '';
        }

        return next;
    });
}

export function nextColumnName(columns: string[]): string {
    const existing = new Set((columns ?? []).map((column) => column.trim().toLowerCase()));
    let candidate = 'Kolom Baru';
    let suffix = 2;

    while (existing.has(candidate.toLowerCase())) {
        candidate = `Kolom Baru ${suffix}`;
        suffix += 1;
    }

    return candidate;
}

export function validateDatasetForm(values: DatasetFormValues): DatasetFormErrors {
    const errors: DatasetFormErrors = {};
    const title = (values.title ?? '').trim();

    if (title === '') {
        errors.title = 'Judul dataset wajib diisi.';
    } else if (title.length > 255) {
        errors.title = 'Judul dataset maksimal 255 karakter.';
    }

    const columns = values.columns ?? [];
    const normalizedColumns = columns.map((column) => (typeof column === 'string' ? column.trim() : ''));

    if (columns.length === 0) {
        errors.columns = 'Dataset harus memiliki minimal 1 kolom.';
    } else if (columns.length > MAX_DATASET_COLUMNS) {
        errors.columns = `Dataset maksimal ${MAX_DATASET_COLUMNS} kolom.`;
    } else {
        const seen = new Set<string>();
        let hasBlank = false;
        let hasDuplicate = false;

        for (const column of normalizedColumns) {
            if (column === '') {
                hasBlank = true;
                break;
            }

            const folded = column.toLowerCase();

            if (seen.has(folded)) {
                hasDuplicate = true;
                break;
            }

            seen.add(folded);
        }

        if (hasBlank) {
            errors.columns = 'Nama kolom tidak boleh kosong.';
        } else if (hasDuplicate) {
            errors.columns = 'Nama kolom harus unik (tanpa membedakan huruf besar/kecil).';
        }
    }

    const keyColumn = (values.key_column ?? '').trim();

    if (keyColumn === '') {
        errors.key_column = 'Kolom kunci wajib dipilih.';
    } else if (!normalizedColumns.includes(keyColumn)) {
        errors.key_column = 'Kolom kunci harus salah satu dari kolom yang tersedia.';
    }

    const rows = values.rows ?? [];

    if (rows.length === 0) {
        errors.rows = 'Dataset harus memiliki minimal 1 baris data.';
    } else if (rows.length > MAX_DATASET_ROWS) {
        errors.rows = `Dataset maksimal ${MAX_DATASET_ROWS} baris.`;
    } else if (keyColumn !== '' && normalizedColumns.includes(keyColumn)) {
        const firstIndexByKey = new Map<string, number>();
        let blankRow: number | null = null;
        let duplicateKey: string | null = null;
        let duplicateFirstRow = 0;
        let duplicateSecondRow = 0;

        for (let index = 0; index < rows.length; index += 1) {
            const rawValue = rows[index]?.[keyColumn];
            const key = typeof rawValue === 'string' ? rawValue.trim() : '';

            if (key === '') {
                if (blankRow === null) {
                    blankRow = index;
                }
                continue;
            }

            const previous = firstIndexByKey.get(key);

            if (previous === undefined) {
                firstIndexByKey.set(key, index);
            } else if (duplicateKey === null) {
                duplicateKey = key;
                duplicateFirstRow = previous;
                duplicateSecondRow = index;
            }
        }

        if (blankRow !== null) {
            errors.rows = `Baris ${blankRow + 1}: nilai kolom kunci "${keyColumn}" wajib diisi.`;
        } else if (duplicateKey !== null) {
            errors.rows = `Nilai kunci duplikat "${duplicateKey}" pada baris ${duplicateFirstRow + 1} dan ${duplicateSecondRow + 1}.`;
        }
    }

    return errors;
}

export function validateOptionListForm(values: OptionListFormValues): OptionListFormErrors {
    const errors: OptionListFormErrors = {};
    const name = (values.name ?? '').trim();

    if (name === '') {
        errors.name = 'Nama option list wajib diisi.';
    } else if (name.length > 255) {
        errors.name = 'Nama option list maksimal 255 karakter.';
    }

    const options = normalizeOptions(values.options ?? []);

    if (options.length === 0) {
        errors.options = 'Isi minimal 1 opsi (satu opsi per baris).';
    } else if (options.some((option) => option.length > MAX_OPTION_LINE_LENGTH)) {
        errors.options = `Setiap opsi maksimal ${MAX_OPTION_LINE_LENGTH} karakter.`;
    }

    return errors;
}

export type ParsedParents = {
    parents: Record<string, string>;
    formatErrors: string[];
};

export function parseParentLines(text: string): ParsedParents {
    const parents: Record<string, string> = {};
    const formatErrors: string[] = [];
    const lines = (text ?? '').split(/\r?\n/);

    lines.forEach((rawLine, lineIndex) => {
        const line = rawLine.trim();

        if (line === '') {
            return;
        }

        const tabIndex = line.indexOf('\t');

        if (tabIndex === -1) {
            formatErrors.push(`Baris ${lineIndex + 1}: gunakan format Opsi<TAB>Parent.`);
            return;
        }

        const key = line.slice(0, tabIndex).trim();
        const parent = line.slice(tabIndex + 1).trim();

        if (key === '') {
            formatErrors.push(`Baris ${lineIndex + 1}: nama opsi pada pemetaan parent wajib diisi.`);
            return;
        }

        parents[key] = parent;
    });

    return { parents, formatErrors };
}

export function formatParentLines(parents: Record<string, string> | null | undefined): string {
    return Object.entries(parents ?? {})
        .map(([key, parent]) => `${key}\t${parent}`)
        .join('\n');
}

export function validatePublicationForm(
    values: PublicationFormValues,
    options: string[],
    validProjectIds?: string[],
): PublicationFormErrors {
    const errors: PublicationFormErrors = {};

    const aliases = normalizeOptions(values.aliases ?? []);

    if (aliases.length > MAX_OPTION_LIST_ALIASES) {
        errors.aliases = `Alias maksimal ${MAX_OPTION_LIST_ALIASES}.`;
    } else if (aliases.some((alias) => alias.length > MAX_OPTION_LINE_LENGTH)) {
        errors.aliases = `Setiap alias maksimal ${MAX_OPTION_LINE_LENGTH} karakter.`;
    } else {
        const seen = new Set<string>();

        for (const alias of aliases) {
            const folded = alias.toLowerCase();

            if (seen.has(folded)) {
                errors.aliases = `Alias "${alias}" duplikat (tanpa membedakan huruf besar/kecil).`;
                break;
            }

            seen.add(folded);
        }
    }

    const rawProjects = Array.isArray(values.projects) ? values.projects : [];
    const projects = rawProjects.map((project) => (typeof project === 'string' ? project.trim() : ''));

    if (rawProjects.some((project) => typeof project !== 'string' || project.trim() === '')) {
        errors.projects = 'Grant proyek tidak valid.';
    } else if (validProjectIds && projects.some((project) => !validProjectIds.includes(project))) {
        errors.projects = 'Grant proyek berisi proyek yang tidak dikenal.';
    }

    const optionSet = new Set(normalizeOptions(options ?? []));
    const parents = values.parents ?? {};
    const parentMessages: string[] = [];

    for (const [rawKey, rawParent] of Object.entries(parents)) {
        const key = (rawKey ?? '').trim();
        const parent = typeof rawParent === 'string' ? rawParent.trim() : '';

        if (key === '') {
            parentMessages.push('Nama opsi pada pemetaan parent tidak boleh kosong.');
            continue;
        }

        if (!optionSet.has(key)) {
            parentMessages.push(`Opsi "${key}" pada pemetaan parent tidak ada di daftar opsi.`);
        }

        if (parent === '') {
            parentMessages.push(`Parent untuk "${key}" tidak boleh kosong.`);
        }
    }

    if (parentMessages.length > 0) {
        const shown = parentMessages.slice(0, 2).join(' ');
        errors.parents = parentMessages.length > 2 ? `${shown} (+${parentMessages.length - 2} masalah lain)` : shown;
    }

    return errors;
}

function cleanError(value: unknown): string | null {
    return typeof value === 'string' && value.trim() !== '' ? value.trim() : null;
}

export function firstErrorMessage(
    errors: Record<string, string | undefined> | null | undefined,
    fallback: string | null = null,
): string | null {
    if (!errors) {
        return fallback;
    }

    for (const value of Object.values(errors)) {
        const message = cleanError(value);

        if (message) {
            return message;
        }
    }

    return fallback;
}

export function isConflictError(errors: Record<string, string | undefined> | null | undefined): boolean {
    if (!errors) {
        return false;
    }

    return Object.entries(errors).some(([key, value]) => {
        const loweredKey = key.toLowerCase();
        const text = `${loweredKey} ${typeof value === 'string' ? value : ''}`.toLowerCase();

        return (
            loweredKey === 'expected_version' ||
            loweredKey === 'expected_updated_at' ||
            text.includes('version_conflict') ||
            text.includes('publication_conflict') ||
            text.includes('conflict') ||
            text.includes('konflik') ||
            text.includes('di tempat lain')
        );
    });
}

function stripPrefixes(field: string, prefixes: readonly string[]): string {
    let next = field;

    for (const prefix of prefixes) {
        if (next.startsWith(prefix)) {
            next = next.slice(prefix.length);
        }
    }

    return next;
}

export function normalizeDatasetServerErrors(
    raw: Record<string, string | undefined> | null | undefined,
): DatasetFormErrors {
    const errors: DatasetFormErrors = {};

    if (!raw) {
        return errors;
    }

    const fields: ReadonlySet<string> = new Set([
        'title',
        'description',
        'project_id',
        'key_column',
        'columns',
        'rows',
    ]);

    for (const [key, value] of Object.entries(raw)) {
        const message = cleanError(value);

        if (!message) {
            continue;
        }

        let field = stripPrefixes(key.toLowerCase(), ['dataset.', 'version.', 'data.']);

        if (!fields.has(field) && field !== 'general' && field.includes('.')) {
            const base = field.split('.')[0];
            if (fields.has(base)) {
                field = base;
            }
        }

        if (fields.has(field)) {
            const target = field as keyof DatasetFormErrors;

            if (!errors[target]) {
                errors[target] = message;
            }
        } else if (field === 'general' || field === 'form' || field === 'error') {
            errors.general = message;
        } else if (!errors.general) {
            errors.general = message;
        }
    }

    return errors;
}

export function normalizeOptionListServerErrors(
    raw: Record<string, string | undefined> | null | undefined,
): OptionListFormErrors {
    const errors: OptionListFormErrors = {};

    if (!raw) {
        return errors;
    }

    const fields: ReadonlySet<string> = new Set(['name', 'options', 'project_id']);

    for (const [key, value] of Object.entries(raw)) {
        const message = cleanError(value);

        if (!message) {
            continue;
        }

        let field = stripPrefixes(key.toLowerCase(), ['option_list.', 'option-list.']);

        if (!fields.has(field) && field !== 'general' && field.includes('.')) {
            const base = field.split('.')[0];
            if (fields.has(base)) {
                field = base;
            }
        }

        if (fields.has(field)) {
            const target = field as keyof OptionListFormErrors;

            if (!errors[target]) {
                errors[target] = message;
            }
        } else if (field === 'general' || field === 'form' || field === 'error') {
            errors.general = message;
        } else if (!errors.general) {
            errors.general = message;
        }
    }

    return errors;
}

export function normalizePublicationServerErrors(
    raw: Record<string, string | undefined> | null | undefined,
): PublicationFormErrors {
    const errors: PublicationFormErrors = {};

    if (!raw) {
        return errors;
    }

    const fields: ReadonlySet<string> = new Set(['official', 'aliases', 'projects', 'parents']);

    for (const [key, value] of Object.entries(raw)) {
        const message = cleanError(value);

        if (!message) {
            continue;
        }

        let field = stripPrefixes(key.toLowerCase(), ['publication.']);

        if (!fields.has(field) && field !== 'general' && field.includes('.')) {
            const base = field.split('.')[0];
            if (fields.has(base)) {
                field = base;
            }
        }

        if (fields.has(field)) {
            const target = field as keyof PublicationFormErrors;

            if (!errors[target]) {
                errors[target] = message;
            }
        } else if (!errors.general) {
            errors.general = message;
        }
    }

    return errors;
}

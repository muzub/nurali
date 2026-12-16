import type { FormEvent } from 'react';

import { safeUrl, type LinkFormErrors, type LinkFormValues } from '../../schemas/shortlink';
import type { Project } from '../../types';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';

const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas';

interface LinkCreateFormProps {
    idPrefix: string;
    values: LinkFormValues;
    errors: LinkFormErrors;
    projects: Project[];
    processing: boolean;
    onChange: (patch: Partial<LinkFormValues>) => void;
    onTitleChange: (value: string) => void;
    onSlugChange: (value: string) => void;
    onSubmit: () => void;
}

export default function LinkCreateForm({
    idPrefix,
    values,
    errors,
    projects,
    processing,
    onChange,
    onTitleChange,
    onSlugChange,
    onSubmit,
}: LinkCreateFormProps) {
    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        onSubmit();
    }

    function normalizeTargetOnBlur() {
        const normalized = safeUrl(values.target);

        if (normalized) {
            onChange({ target: normalized });
        }
    }

    return (
        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
            {errors.form ? (
                <p
                    role="alert"
                    className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-800"
                >
                    {errors.form}
                </p>
            ) : null}

            <TextField
                id={`${idPrefix}-target`}
                label="URL tujuan"
                placeholder="https://example.com/tujuan"
                value={values.target}
                onChange={(event) => onChange({ target: event.target.value })}
                onBlur={normalizeTargetOnBlur}
                error={errors.target}
                hint="Boleh tanpa https:// — akan dilengkapi otomatis."
                inputMode="url"
                autoComplete="url"
                required
            />

            <TextField
                id={`${idPrefix}-title`}
                label="Judul"
                placeholder="Contoh: Panduan PMB"
                value={values.title}
                onChange={(event) => onTitleChange(event.target.value)}
                error={errors.title}
                hint="Opsional."
                autoComplete="off"
            />

            <TextField
                id={`${idPrefix}-slug`}
                label="Slug"
                placeholder="panduan-pmb"
                value={values.slug}
                onChange={(event) => onSlugChange(event.target.value)}
                error={errors.slug}
                hint="Opsional, 3–64 huruf kecil, angka, atau tanda hubung tunggal."
                autoComplete="off"
                spellCheck={false}
                className="font-mono"
            />

            <FieldShell id={`${idPrefix}-project`} label="Proyek" error={errors.project_id} hint="Opsional.">
                <select
                    id={`${idPrefix}-project`}
                    value={values.project_id}
                    onChange={(event) => onChange({ project_id: event.target.value })}
                    aria-invalid={errors.project_id ? true : undefined}
                    aria-describedby={errors.project_id ? `${idPrefix}-project-error` : undefined}
                    className={selectClasses}
                >
                    <option value="">Tanpa proyek</option>
                    {projects.map((project) => (
                        <option key={project.id} value={project.id}>
                            {project.name}
                            {project.is_archived ? ' (diarsipkan)' : ''}
                        </option>
                    ))}
                </select>
            </FieldShell>

            <div className="flex items-center gap-2 pt-1">
                <Button type="submit" disabled={processing}>
                    {processing ? 'Membuat…' : 'Buat tautan'}
                </Button>
            </div>
        </form>
    );
}

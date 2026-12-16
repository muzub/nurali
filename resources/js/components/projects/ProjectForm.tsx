import { useEffect, useState } from 'react';

import {
    PROJECT_COLOR_PRESETS,
    hasErrors,
    validateProjectForm,
    type ProjectFormErrors,
    type ProjectFormValues,
} from '../../schemas/project';
import Button from '../ui/Button';
import { TextField, TextareaField } from '../ui/Field';

interface ProjectFormProps {
    idPrefix: string;
    values: ProjectFormValues;
    onChange: (field: keyof ProjectFormValues, value: string) => void;
    onSubmit: () => void;
    processing: boolean;
    serverErrors?: Partial<Record<keyof ProjectFormValues, string>>;
    submitLabel: string;
    submittingLabel: string;
    onCancel?: () => void;
}

export default function ProjectForm({
    idPrefix,
    values,
    onChange,
    onSubmit,
    processing,
    serverErrors = {},
    submitLabel,
    submittingLabel,
    onCancel,
}: ProjectFormProps) {
    const [clientErrors, setClientErrors] = useState<ProjectFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [values.name, values.description, values.color]);

    const errors: ProjectFormErrors = { ...clientErrors, ...serverErrors };

    function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
        event.preventDefault();

        const nextErrors = validateProjectForm(values);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        onSubmit();
    }

    return (
        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
            <TextField
                id={`${idPrefix}-name`}
                label="Nama proyek"
                placeholder="Contoh: Program Studi"
                value={values.name}
                onChange={(event) => onChange('name', event.target.value)}
                error={errors.name}
                maxLength={255}
                required
                autoComplete="off"
            />

            <TextareaField
                id={`${idPrefix}-description`}
                label="Deskripsi"
                placeholder="Tujuan singkat proyek ini…"
                value={values.description}
                onChange={(event) => onChange('description', event.target.value)}
                error={errors.description}
                maxLength={1000}
            />

            <div className="flex flex-col gap-2">
                <span className="text-xs font-semibold tracking-wide text-ink/80 uppercase">Warna proyek</span>
                <div className="flex flex-wrap items-center gap-2">
                    <input
                        id={`${idPrefix}-color`}
                        type="color"
                        value={/^#[0-9a-fA-F]{6}$/.test(values.color) ? values.color : '#10b981'}
                        onChange={(event) => onChange('color', event.target.value)}
                        aria-label="Pilih warna proyek"
                        className="h-9 w-11 cursor-pointer rounded-lg border border-line bg-white p-1"
                    />
                    {PROJECT_COLOR_PRESETS.map((preset) => (
                        <button
                            key={preset}
                            type="button"
                            onClick={() => onChange('color', preset)}
                            aria-label={`Gunakan warna ${preset}`}
                            aria-pressed={values.color.toLowerCase() === preset}
                            className={`h-7 w-7 rounded-full border-2 transition-transform hover:scale-110 ${
                                values.color.toLowerCase() === preset
                                    ? 'border-ink'
                                    : 'border-white shadow-sm ring-1 ring-line'
                            }`}
                            style={{ backgroundColor: preset }}
                        />
                    ))}
                    <span className="ml-1 font-mono text-xs text-muted">{values.color}</span>
                </div>
                {errors.color ? (
                    <p role="alert" className="text-xs text-rose-700">
                        {errors.color}
                    </p>
                ) : null}
            </div>

            <div className="flex items-center gap-2 pt-1">
                <Button type="submit" disabled={processing}>
                    {processing ? submittingLabel : submitLabel}
                </Button>
                {onCancel ? (
                    <Button type="button" variant="ghost" onClick={onCancel} disabled={processing}>
                        Batal
                    </Button>
                ) : null}
            </div>
        </form>
    );
}

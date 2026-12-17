import { useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import {
    hasErrors,
    normalizeOptionLines,
    normalizeOptionListServerErrors,
    validateOptionListForm,
    type OptionListCreateFormValues,
    type OptionListFormErrors,
} from '../../schemas/masterData';
import type { Project } from '../../types';
import Button from '../ui/Button';
import { TextareaField, TextField } from '../ui/Field';
import { cardClasses, ErrorBanner, ProjectSelectField } from './shared';

interface OptionListCreatePanelProps {
    projects: Project[];
}

export default function OptionListCreatePanel({ projects }: OptionListCreatePanelProps) {
    const form = useForm<OptionListCreateFormValues>({
        project_id: '',
        name: '',
        options_text: '',
    });
    const [clientErrors, setClientErrors] = useState<OptionListFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [form.data]);

    const idPrefix = 'option-list-create';
    const serverErrors = normalizeOptionListServerErrors(form.errors);
    const errors: OptionListFormErrors = { ...clientErrors, ...serverErrors };
    const optionCount = normalizeOptionLines(form.data.options_text).length;

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (form.processing) {
            return;
        }

        const options = normalizeOptionLines(form.data.options_text);
        const nextErrors = validateOptionListForm({ name: form.data.name, options });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => ({
            project_id: data.project_id ? data.project_id : null,
            name: data.name.trim(),
            options: normalizeOptionLines(data.options_text),
        }));
        form.post('/master-data/option-lists', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setClientErrors({});
                form.clearErrors();
            },
        });
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <section
                aria-label="Option list baru"
                className="rounded-2xl border border-black/5 bg-white px-5 py-4 shadow-card"
            >
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Option list baru
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Buat daftar opsi referensi. Setelah tersimpan, option list dapat dipublikasikan sebagai daftar resmi
                    dan diberikan grant ke proyek tertentu.
                </p>
            </section>

            <form onSubmit={handleSubmit} noValidate className={cardClasses}>
                <div className="mb-4">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Detail option list
                    </h2>
                    <p className="mt-1 text-xs text-muted">Nama, proyek pemilik opsional, dan daftar opsi.</p>
                </div>

                <div className="flex flex-col gap-4">
                    <ErrorBanner message={errors.general} />

                    <TextField
                        id={`${idPrefix}-name`}
                        label="Nama"
                        placeholder="Contoh: Program Studi"
                        value={form.data.name}
                        onChange={(event) => form.setData('name', event.target.value)}
                        error={errors.name}
                        maxLength={255}
                        required
                        autoComplete="off"
                    />

                    <ProjectSelectField
                        id={`${idPrefix}-project`}
                        value={form.data.project_id}
                        projects={projects}
                        error={errors.project_id}
                        onChange={(value) => form.setData('project_id', value)}
                    />

                    <div>
                        <TextareaField
                            id={`${idPrefix}-options`}
                            label="Opsi"
                            placeholder={'Contoh:\nTeknik Informatika\nSistem Informasi'}
                            rows={8}
                            value={form.data.options_text}
                            onChange={(event) => form.setData('options_text', event.target.value)}
                            error={errors.options}
                            hint="Satu opsi per baris. Baris kosong diabaikan; spasi di awal/akhir dipangkas."
                            required
                        />
                        <p className="mt-1 text-[11px] text-muted">{optionCount} opsi terdeteksi.</p>
                    </div>

                    <div className="flex flex-wrap items-center gap-3 pt-1">
                        <Button type="submit" disabled={form.processing}>
                            {form.processing ? 'Membuat…' : 'Buat option list'}
                        </Button>
                    </div>
                </div>
            </form>
        </div>
    );
}

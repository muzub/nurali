import { useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import {
    buildPageCreatePayload,
    createDefaultPageCreateValues,
    hasErrors,
    normalizePageCreateServerErrors,
    slugifyPageSlug,
    validatePageCreateForm,
    type PageCreateErrors,
    type PageCreateFormValues,
} from '../../schemas/pages';
import type { Project } from '../../types';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import { pageCardClasses, pageSelectClasses, PageErrorBanner } from './shared';

interface PageCreateFormProps {
    projects: Project[];
}

export default function PageCreateForm({ projects }: PageCreateFormProps) {
    const form = useForm<PageCreateFormValues>(createDefaultPageCreateValues());
    const [clientErrors, setClientErrors] = useState<PageCreateErrors>({});
    const [slugTouched, setSlugTouched] = useState(false);

    useEffect(() => {
        setClientErrors({});
    }, [form.data]);

    const idPrefix = 'page-create';
    const serverErrors = normalizePageCreateServerErrors(form.errors);
    const errors: PageCreateErrors = { ...clientErrors, ...serverErrors };

    function handleTitleChange(value: string) {
        form.setData((previous) => {
            const suggested = slugifyPageSlug(value);

            return {
                ...previous,
                title: value,
                slug: slugTouched ? previous.slug : suggested.length >= 3 ? suggested : '',
            };
        });
    }

    function handleSlugChange(value: string) {
        setSlugTouched(value.trim() !== '');
        form.setData('slug', value);
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (form.processing) {
            return;
        }

        const nextErrors = validatePageCreateForm(form.data);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => buildPageCreatePayload(data));
        form.post('/pages', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setClientErrors({});
                setSlugTouched(false);
            },
        });
    }

    return (
        <section aria-label="Halaman baru" className={pageCardClasses}>
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Halaman baru
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Buat halaman formulir baru. Judul wajib diisi; slug akan disarankan otomatis dari judul dan dapat
                    diubah sebelum disimpan.
                </p>
            </div>

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                <PageErrorBanner message={errors.form} />

                <TextField
                    id={`${idPrefix}-title`}
                    label="Judul"
                    placeholder="Contoh: Pendaftaran Peserta Seminar"
                    value={form.data.title}
                    onChange={(event) => handleTitleChange(event.target.value)}
                    error={errors.title}
                    maxLength={255}
                    required
                    autoComplete="off"
                />

                <FieldShell id={`${idPrefix}-project`} label="Proyek" error={errors.project_id} hint="Opsional.">
                    <select
                        id={`${idPrefix}-project`}
                        value={form.data.project_id}
                        onChange={(event) => form.setData('project_id', event.target.value)}
                        aria-invalid={errors.project_id ? true : undefined}
                        aria-describedby={errors.project_id ? `${idPrefix}-project-error` : undefined}
                        className={pageSelectClasses}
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

                <TextField
                    id={`${idPrefix}-slug`}
                    label="Slug"
                    placeholder="pendaftaran-seminar"
                    value={form.data.slug}
                    onChange={(event) => handleSlugChange(event.target.value)}
                    error={errors.slug}
                    hint="Opsional, 3–64 huruf kecil, angka, atau tanda hubung tunggal."
                    autoComplete="off"
                    spellCheck={false}
                    className="font-mono"
                />

                <TextareaField
                    id={`${idPrefix}-description`}
                    label="Deskripsi"
                    placeholder="Ringkasan singkat tentang halaman ini (opsional)"
                    rows={2}
                    value={form.data.description}
                    onChange={(event) => form.setData('description', event.target.value)}
                    error={errors.description}
                />

                <div className="flex items-center gap-2 pt-1">
                    <Button type="submit" disabled={form.processing}>
                        {form.processing ? 'Membuat…' : 'Buat halaman'}
                    </Button>
                </div>
            </form>
        </section>
    );
}

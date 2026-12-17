import { useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import {
    buildMicrositeCreatePayload,
    createDefaultMicrositeCreateValues,
    hasErrors,
    MICROSITE_LIMITS,
    normalizeMicrositeCreateServerErrors,
    slugifyMicrositeSlug,
    validateMicrositeCreateForm,
    type MicrositeCreateErrors,
    type MicrositeCreateFormValues,
} from '../../schemas/microsites';
import type { Project } from '../../types';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import { MicrositeErrorBanner, micrositeCardClasses, micrositeSelectClasses } from './shared';

interface MicrositeCreateFormProps {
    projects: Project[];
}

export default function MicrositeCreateForm({ projects }: MicrositeCreateFormProps) {
    const form = useForm<MicrositeCreateFormValues>(createDefaultMicrositeCreateValues());
    const [clientErrors, setClientErrors] = useState<MicrositeCreateErrors>({});
    const [slugTouched, setSlugTouched] = useState(false);

    useEffect(() => {
        setClientErrors({});
    }, [form.data]);

    const idPrefix = 'microsite-create';
    const serverErrors = normalizeMicrositeCreateServerErrors(form.errors);
    const errors: MicrositeCreateErrors = { ...clientErrors, ...serverErrors };

    function handleTitleChange(value: string) {
        form.setData((previous) => {
            const suggested = slugifyMicrositeSlug(value);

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

        const nextErrors = validateMicrositeCreateForm(form.data);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => buildMicrositeCreatePayload(data));
        form.post('/microsites', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setClientErrors({});
                setSlugTouched(false);
            },
        });
    }

    return (
        <section id="microsite-create" aria-label="Microsite baru" className={`${micrositeCardClasses} scroll-mt-24`}>
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Microsite baru
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Buat microsite baru untuk profil atau layanan Anda. Judul wajib diisi; slug disarankan otomatis dari
                    judul dan dapat diubah. Setelah dibuat, Anda dapat menyusun profil, tema, dan blok konten.
                </p>
            </div>

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                <MicrositeErrorBanner message={errors.form} />

                <TextField
                    id={`${idPrefix}-title`}
                    label="Judul"
                    placeholder="Contoh: Studio Kopi Nusantara"
                    value={form.data.title}
                    onChange={(event) => handleTitleChange(event.target.value)}
                    error={errors.title}
                    maxLength={MICROSITE_LIMITS.title}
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
                        className={micrositeSelectClasses}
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
                    placeholder="studio-kopi-nusantara"
                    value={form.data.slug}
                    onChange={(event) => handleSlugChange(event.target.value)}
                    error={errors.slug}
                    hint="Opsional, 3–64 huruf kecil, angka, atau tanda hubung tunggal. Jika kosong, slug dibuat dari judul."
                    maxLength={MICROSITE_LIMITS.slugMax}
                    autoComplete="off"
                    spellCheck={false}
                    className="font-mono"
                />

                <TextareaField
                    id={`${idPrefix}-description`}
                    label="Deskripsi"
                    placeholder="Ringkasan singkat tentang microsite ini (opsional)"
                    rows={3}
                    value={form.data.description}
                    onChange={(event) => form.setData('description', event.target.value)}
                    error={errors.description}
                    maxLength={MICROSITE_LIMITS.description}
                />

                <div className="flex items-center gap-2 pt-1">
                    <Button type="submit" disabled={form.processing}>
                        {form.processing ? 'Membuat…' : 'Buat microsite'}
                    </Button>
                </div>
            </form>
        </section>
    );
}

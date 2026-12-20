import { router, useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import {
    buildMicrositeDraftPayload,
    firstErrorMessage,
    hasErrors,
    isMicrositeDirty,
    isMicrositeRevisionConflict,
    MICROSITE_LIMITS,
    MICROSITE_REVISION_CONFLICT_MESSAGE,
    micrositeEditorValuesFromDetail,
    normalizeMicrositeServerErrors,
    validateMicrositeEditorForm,
    type MicrositeEditorErrors,
    type MicrositeEditorFormValues,
} from '../../schemas/microsites';
import type {
    MicrositeAbilities,
    MicrositeBlock,
    MicrositeDetailDto,
    MicrositeProfile,
    MicrositeTheme,
} from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';
import { TextareaField, TextField } from '../ui/Field';
import MicrositeBlocksBuilder from './MicrositeBlocksBuilder';
import MicrositeProfileSection from './MicrositeProfileSection';
import MicrositeStatusBadge from './MicrositeStatusBadge';
import MicrositeThemeSection from './MicrositeThemeSection';
import { MicrositeErrorBanner, MicrositeSection } from './shared';

interface MicrositeEditorProps {
    detail: MicrositeDetailDto;
    abilities: MicrositeAbilities;
}

function revealFirstError() {
    if (typeof window === 'undefined') {
        return;
    }

    window.requestAnimationFrame(() => {
        const target = document.querySelector<HTMLElement>('[aria-invalid="true"]');

        if (!target) {
            return;
        }

        const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        target.scrollIntoView({ behavior: reduceMotion ? 'auto' : 'smooth', block: 'center' });
        target.focus({ preventScroll: true });
    });
}

export default function MicrositeEditor({ detail, abilities }: MicrositeEditorProps) {
    const { microsite } = detail;
    const form = useForm<MicrositeEditorFormValues>(micrositeEditorValuesFromDetail(detail));

    const [clientErrors, setClientErrors] = useState<MicrositeEditorErrors>({});
    const [publishErrors, setPublishErrors] = useState<MicrositeEditorErrors>({});
    const [publishConflict, setPublishConflict] = useState(false);
    const [actionError, setActionError] = useState<string | null>(null);
    const [busyAction, setBusyAction] = useState<'saving-publish' | 'publishing' | 'deactivating' | null>(null);
    const [confirmingDeactivate, setConfirmingDeactivate] = useState(false);

    useEffect(() => {
        setClientErrors({});
        setPublishErrors({});
        setPublishConflict(false);
        setActionError(null);
    }, [form.data]);

    const idPrefix = `microsite-editor-${microsite.id}`;
    const editable = abilities.edit;
    const canPublish = abilities.publish;
    const busy = form.processing || busyAction !== null;
    const published = microsite.status === 'Published';
    const title = microsite.title.trim() || microsite.slug.trim() || 'Microsite';
    const updatedAt = formatDate(microsite.updated_at) || '—';
    const publishedAt = microsite.published_at ? formatDate(microsite.published_at) : '';
    const publishedVersion =
        typeof microsite.published_version === 'number' && microsite.published_version > 0
            ? microsite.published_version
            : null;
    const publicSlug = detail.published_slug?.trim() || detail.published?.slug?.trim() || microsite.slug.trim();
    const dirty = editable && isMicrositeDirty(form.data, detail);

    const serverErrors = normalizeMicrositeServerErrors(form.errors);
    const errors: MicrositeEditorErrors = { ...clientErrors, ...publishErrors, ...serverErrors };
    const conflict = isMicrositeRevisionConflict(form.errors) || publishConflict;
    const generalError = conflict ? MICROSITE_REVISION_CONFLICT_MESSAGE : (errors.form ?? actionError);

    function handleProfileChange(patch: Partial<MicrositeProfile>) {
        form.setData((previous) => ({
            ...previous,
            content: {
                ...previous.content,
                profile: { ...previous.content.profile, ...patch },
            },
        }));
    }

    function handleThemeChange(patch: Partial<MicrositeTheme>) {
        form.setData((previous) => {
            const theme = { ...previous.content.theme, ...patch };

            return {
                ...previous,
                color: patch.accent !== undefined ? patch.accent : previous.color,
                content: { ...previous.content, theme },
            };
        });
    }

    function handleBlocksChange(blocks: MicrositeBlock[]) {
        form.setData((previous) => ({
            ...previous,
            content: { ...previous.content, blocks },
        }));
    }

    function handleSave() {
        if (!editable || busy) {
            return;
        }

        setActionError(null);
        setPublishConflict(false);
        setConfirmingDeactivate(false);
        setPublishErrors({});

        const nextErrors = validateMicrositeEditorForm(form.data);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            setActionError('Periksa kembali isian yang ditandai sebelum menyimpan.');
            revealFirstError();
            return;
        }

        form.transform((data) => buildMicrositeDraftPayload(data, microsite.revision));
        form.put(`/microsites/${microsite.id}/draft`, {
            preserveScroll: true,
            onSuccess: () => {
                form.clearErrors();
                setClientErrors({});
                setPublishErrors({});
                setPublishConflict(false);
                setActionError(null);
            },
            onError: (rawErrors) => {
                const normalized = normalizeMicrositeServerErrors(rawErrors);
                setPublishConflict(isMicrositeRevisionConflict(rawErrors));
                setActionError(normalized.form ?? firstErrorMessage(rawErrors, 'Gagal menyimpan draft microsite.'));
            },
        });
    }

    function handleFormSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        handleSave();
    }

    function handlePublish() {
        if (!canPublish || busy) {
            return;
        }

        setActionError(null);
        setConfirmingDeactivate(false);
        setPublishErrors({});
        setPublishConflict(false);

        if (!editable) {
            setBusyAction('publishing');
            router.post(
                `/microsites/${microsite.id}/publish`,
                {},
                {
                    preserveScroll: true,
                    onSuccess: () => {
                        form.clearErrors();
                        setActionError(null);
                        setPublishConflict(false);
                        setPublishErrors({});
                    },
                    onError: (rawErrors) => {
                        const normalized = normalizeMicrositeServerErrors(rawErrors);
                        setPublishErrors(normalized);
                        setPublishConflict(isMicrositeRevisionConflict(rawErrors));
                        setActionError(firstErrorMessage(rawErrors, 'Gagal menerbitkan microsite.'));
                    },
                    onFinish: () => setBusyAction(null),
                },
            );
            return;
        }

        const nextErrors = validateMicrositeEditorForm(form.data, { forPublish: true });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            setActionError('Periksa kembali isian yang ditandai sebelum menerbitkan.');
            revealFirstError();
            return;
        }

        setBusyAction('saving-publish');
        form.transform((data) => buildMicrositeDraftPayload(data, microsite.revision));
        form.put(`/microsites/${microsite.id}/draft`, {
            preserveScroll: true,
            onSuccess: () => {
                form.clearErrors();
                setClientErrors({});
                setPublishErrors({});
                setPublishConflict(false);
                setActionError(null);
                setBusyAction('publishing');
                router.post(
                    `/microsites/${microsite.id}/publish`,
                    {},
                    {
                        preserveScroll: true,
                        onSuccess: () => {
                            setActionError(null);
                            setPublishConflict(false);
                            setPublishErrors({});
                        },
                        onError: (rawErrors) => {
                            const normalized = normalizeMicrositeServerErrors(rawErrors);
                            setPublishErrors(normalized);
                            setPublishConflict(isMicrositeRevisionConflict(rawErrors));
                            setActionError(firstErrorMessage(rawErrors, 'Gagal menerbitkan microsite.'));
                        },
                        onFinish: () => setBusyAction(null),
                    },
                );
            },
            onError: (rawErrors) => {
                setBusyAction(null);
                const normalized = normalizeMicrositeServerErrors(rawErrors);
                setPublishErrors(normalized);
                setPublishConflict(isMicrositeRevisionConflict(rawErrors));
                setActionError(firstErrorMessage(rawErrors, 'Gagal menyimpan draft sebelum menerbitkan.'));
            },
            onFinish: () => {
                setBusyAction((current) => (current === 'saving-publish' ? null : current));
            },
        });
    }

    function handleDeactivate() {
        if (!canPublish || busy) {
            return;
        }

        setActionError(null);
        setPublishErrors({});
        setPublishConflict(false);
        setBusyAction('deactivating');
        router.post(
            `/microsites/${microsite.id}/deactivate`,
            {},
            {
                preserveScroll: true,
                onSuccess: () => {
                    setConfirmingDeactivate(false);
                },
                onError: (rawErrors) => {
                    setActionError(firstErrorMessage(rawErrors, 'Gagal menonaktifkan microsite.'));
                },
                onFinish: () => setBusyAction(null),
            },
        );
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <section aria-label="Ringkasan microsite" className="flex flex-col gap-3 card-surface px-5 py-4 text-xs">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex min-w-0 flex-col gap-1.5">
                        <div className="flex flex-wrap items-center gap-2">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                {title}
                            </h2>
                            <MicrositeStatusBadge status={microsite.status} />
                            <Badge tone="info">Draft rev {microsite.revision}</Badge>
                            {published && publishedVersion !== null ? (
                                <Badge tone="success">Terbit v{publishedVersion}</Badge>
                            ) : null}
                            {busy ? (
                                <Badge tone="info">Menyimpan…</Badge>
                            ) : editable ? (
                                <Badge tone={dirty ? 'warning' : 'neutral'}>
                                    {dirty ? 'Belum disimpan' : 'Tersimpan'}
                                </Badge>
                            ) : null}
                        </div>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted">
                            <span>
                                <span className="font-semibold text-ink/70">Slug:</span>{' '}
                                <code className="font-mono text-[11px] text-ink/80">/m/{microsite.slug || '—'}</code>
                            </span>
                            {published && publicSlug !== '' && publicSlug !== microsite.slug.trim() ? (
                                <span>
                                    <span className="font-semibold text-ink/70">Slug terbit:</span>{' '}
                                    <code className="font-mono text-[11px] text-ink/80">/m/{publicSlug}</code>
                                </span>
                            ) : null}
                            {published && publishedVersion !== null ? (
                                <span>
                                    <span className="font-semibold text-ink/70">Versi terbit:</span> v{publishedVersion}
                                    {publishedAt ? ` · ${publishedAt}` : ''}
                                </span>
                            ) : null}
                            <span>
                                <span className="font-semibold text-ink/70">Diperbarui:</span>{' '}
                                <time dateTime={microsite.updated_at} title={microsite.updated_at}>
                                    {updatedAt}
                                </time>
                            </span>
                        </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        {published && publicSlug !== '' ? (
                            <a
                                href={`/m/${publicSlug}`}
                                target="_blank"
                                rel="noopener noreferrer"
                                className={buttonClasses('secondary', 'sm')}
                            >
                                Lihat halaman
                            </a>
                        ) : null}
                        {canPublish && published ? (
                            <Button
                                type="button"
                                variant="danger"
                                size="sm"
                                onClick={() => setConfirmingDeactivate(true)}
                                disabled={busy}
                            >
                                {busyAction === 'deactivating' ? 'Menonaktifkan…' : 'Nonaktifkan'}
                            </Button>
                        ) : null}
                    </div>
                </div>

                {confirmingDeactivate ? (
                    <div
                        role="alertdialog"
                        aria-label="Konfirmasi nonaktifkan microsite"
                        className="flex flex-col gap-2 alert alert-danger"
                    >
                        <p className="leading-relaxed">
                            Nonaktifkan microsite ini? Halaman publik tidak dapat diakses sampai diterbitkan ulang.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                            <Button type="button" variant="danger" size="sm" onClick={handleDeactivate} disabled={busy}>
                                Ya, nonaktifkan
                            </Button>
                            <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                onClick={() => setConfirmingDeactivate(false)}
                                disabled={busy}
                            >
                                Batal
                            </Button>
                        </div>
                    </div>
                ) : null}

                {!editable ? (
                    <p className="surface-inset px-3 py-2.5 leading-relaxed text-muted">
                        Mode baca saja: Anda dapat melihat konfigurasi microsite, tetapi perubahan membutuhkan izin{' '}
                        <span className="font-mono">edit</span>.
                    </p>
                ) : null}
                {!canPublish ? (
                    <p className="surface-inset px-3 py-2.5 leading-relaxed text-muted">
                        Penerbitan dan penonaktifan microsite membutuhkan izin{' '}
                        <span className="font-mono">publish</span>.
                    </p>
                ) : null}
            </section>

            <form onSubmit={handleFormSubmit} noValidate className="flex flex-col gap-4">
                <MicrositeSection
                    title="Informasi dasar"
                    description="Judul, slug, dan deskripsi microsite. Slug boleh kosong saat masih draft, tetapi wajib valid sebelum diterbitkan."
                >
                    <div className="flex flex-col gap-4">
                        <TextField
                            id={`${idPrefix}-title`}
                            label="Judul"
                            placeholder="Contoh: Studio Kopi Nusantara"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                            error={errors.title}
                            maxLength={MICROSITE_LIMITS.title}
                            required
                            disabled={!editable || busy}
                            autoComplete="off"
                        />

                        <TextField
                            id={`${idPrefix}-slug`}
                            label="Slug"
                            placeholder="studio-kopi-nusantara"
                            value={form.data.slug}
                            onChange={(event) => form.setData('slug', event.target.value)}
                            error={errors.slug}
                            hint="3–64 huruf kecil, angka, atau tanda hubung tunggal. Kosongkan saat draft bila belum siap diterbitkan."
                            maxLength={MICROSITE_LIMITS.slugMax}
                            autoComplete="off"
                            spellCheck={false}
                            disabled={!editable || busy}
                            className="font-mono"
                        />

                        <TextareaField
                            id={`${idPrefix}-description`}
                            label="Deskripsi"
                            placeholder="Ringkasan singkat tentang microsite ini…"
                            rows={3}
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                            error={errors.description}
                            maxLength={MICROSITE_LIMITS.description}
                            disabled={!editable || busy}
                        />
                    </div>
                </MicrositeSection>

                <MicrositeSection
                    title="Perlindungan akses"
                    description="Saat aktif, pengunjung harus memasukkan kata sandi sebelum melihat isi microsite. Kata sandi disimpan dalam bentuk hash dan tidak ditampilkan kembali."
                >
                    <div className="flex flex-col gap-4">
                        <label className="flex cursor-pointer items-center gap-2 text-sm text-ink">
                            <input
                                type="checkbox"
                                checked={form.data.protected}
                                onChange={(event) => {
                                    const checked = event.target.checked;
                                    form.setData((previous) => ({
                                        ...previous,
                                        protected: checked,
                                        password: checked ? previous.password : '',
                                    }));
                                }}
                                disabled={!editable || busy}
                                className="h-4 w-4 accent-primary"
                            />
                            Lindungi microsite dengan kata sandi
                        </label>

                        <TextField
                            id={`${idPrefix}-password`}
                            label="Kata sandi"
                            type="password"
                            placeholder={detail.password_set ? 'Kosongkan untuk mempertahankan' : 'Masukkan kata sandi'}
                            value={form.data.password}
                            onChange={(event) => form.setData('password', event.target.value)}
                            error={errors.password}
                            hint={
                                detail.password_set
                                    ? 'Kata sandi sudah tersimpan. Isi hanya jika ingin menggantinya; kosongkan untuk mempertahankan.'
                                    : 'Wajib diisi saat mengaktifkan perlindungan.'
                            }
                            disabled={!editable || busy || !form.data.protected}
                            autoComplete="new-password"
                            maxLength={200}
                        />
                    </div>
                </MicrositeSection>

                <MicrositeProfileSection
                    micrositeId={microsite.id}
                    profile={form.data.content.profile}
                    errors={errors}
                    disabled={!editable || busy}
                    onChange={handleProfileChange}
                />

                <MicrositeThemeSection
                    micrositeId={microsite.id}
                    theme={form.data.content.theme}
                    errors={errors}
                    disabled={!editable || busy}
                    onChange={handleThemeChange}
                />

                <MicrositeBlocksBuilder
                    blocks={form.data.content.blocks}
                    errors={errors}
                    disabled={!editable || busy}
                    onChange={handleBlocksChange}
                />

                <section aria-label="Aksi microsite" className="flex flex-col gap-3 card-surface p-5 sm:p-6">
                    <MicrositeErrorBanner message={generalError} conflict={conflict} onReload={() => router.reload()} />

                    <div className="flex flex-wrap items-center gap-2">
                        {editable ? (
                            <Button type="submit" disabled={busy}>
                                {form.processing ? 'Menyimpan…' : 'Simpan draf'}
                            </Button>
                        ) : null}
                        {canPublish ? (
                            <Button type="button" variant="secondary" onClick={handlePublish} disabled={busy}>
                                {busyAction === 'saving-publish' || busyAction === 'publishing'
                                    ? 'Menerbitkan…'
                                    : 'Terbitkan'}
                            </Button>
                        ) : null}
                    </div>

                    {editable ? (
                        <p className="text-xs leading-relaxed text-muted">
                            {dirty ? 'Ada perubahan yang belum disimpan. ' : 'Semua perubahan sudah tersimpan. '}
                            Draft disimpan dengan pengecekan revisi (revisi saat ini {microsite.revision}). Jika terjadi
                            konflik, muat ulang halaman sebelum menyimpan ulang.
                        </p>
                    ) : null}
                    {editable && canPublish ? (
                        <p className="text-xs leading-relaxed text-muted">
                            Tombol Terbitkan menyimpan draft terlebih dahulu, lalu menerbitkan versi terbaru ke halaman
                            publik.
                        </p>
                    ) : null}
                    {!canPublish ? (
                        <p className="text-xs leading-relaxed text-muted">
                            Tombol Terbitkan dan Nonaktifkan membutuhkan izin <span className="font-mono">publish</span>
                            .
                        </p>
                    ) : null}
                </section>
            </form>
        </div>
    );
}

import { router, useForm } from '@inertiajs/react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import { checkPageReadiness } from '../../lib/pageReadiness';
import { sharedReportPublicPath } from '../../lib/sharedReport';
import {
    PAGE_REVISION_CONFLICT_MESSAGE,
    buildDraftPayload,
    firstErrorMessage,
    hasErrors,
    isPageRevisionConflict,
    normalizePageServerErrors,
    pageEditorValuesFromDetail,
    validatePageEditorForm,
    type PageEditorErrors,
    type PageEditorFormValues,
} from '../../schemas/pages';
import type {
    Dataset,
    PageAbilities,
    PageDetail,
    PageTemplate,
    ReadinessIssue,
    ReadinessReport,
    StageTagCatalog,
} from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';
import { TextareaField, TextField } from '../ui/Field';
import DeletePageDialog from './DeletePageDialog';
import HtmlSandboxUploader from './HtmlSandboxUploader';
import PageFieldsBuilder from './PageFieldsBuilder';
import PageReadinessPanel from './PageReadinessPanel';
import PageSettingsPanel from './PageSettingsPanel';
import PageStatusBadge from './PageStatusBadge';
import PageTemplatePicker from './PageTemplatePicker';
import StageTagManager from './StageTagManager';
import { PageErrorBanner, PageSection } from './shared';

interface PageEditorProps {
    detail: PageDetail;
    abilities: PageAbilities;
    canDelete: boolean;
    datasets: Dataset[];
    stageTags: StageTagCatalog | null;
    canManageStageTags: boolean;
    pageTemplates: PageTemplate[];
}

export default function PageEditor({
    detail,
    abilities,
    canDelete,
    datasets,
    stageTags,
    canManageStageTags,
    pageTemplates,
}: PageEditorProps) {
    const { asset, draft } = detail;
    const form = useForm<PageEditorFormValues>(pageEditorValuesFromDetail(detail));
    const [builderDatasets, setBuilderDatasets] = useState<Dataset[]>(datasets);
    const syncedDraftRevision = useRef(draft.revision);

    useEffect(() => {
        setBuilderDatasets(datasets);
    }, [datasets]);

    useEffect(() => {
        if (syncedDraftRevision.current === draft.revision) {
            return;
        }
        syncedDraftRevision.current = draft.revision;
        const nextValues = pageEditorValuesFromDetail(detail);
        form.setDefaults(nextValues);
        form.setData(nextValues);
        form.clearErrors();
        setClientErrors({});
        setPublishErrors({});
        setPublishConflict(false);
        setActionError(null);
        setReadiness(null);
        setReadinessError(null);
    }, [draft.revision]);

    const [clientErrors, setClientErrors] = useState<PageEditorErrors>({});
    const [publishErrors, setPublishErrors] = useState<PageEditorErrors>({});
    const [publishConflict, setPublishConflict] = useState(false);
    const [actionError, setActionError] = useState<string | null>(null);
    const [busyAction, setBusyAction] = useState<'saving-publish' | 'publishing' | 'deactivating' | null>(null);
    const [confirmingDeactivate, setConfirmingDeactivate] = useState(false);
    const [confirmingDelete, setConfirmingDelete] = useState(false);
    const [readiness, setReadiness] = useState<ReadinessReport | null>(null);
    const [readinessError, setReadinessError] = useState<string | null>(null);
    const [readinessChecking, setReadinessChecking] = useState(false);
    const [readinessVisible, setReadinessVisible] = useState(false);

    useEffect(() => {
        setClientErrors({});
        setPublishErrors({});
        setPublishConflict(false);
        setActionError(null);
        setReadiness(null);
        setReadinessError(null);
        setReadinessVisible(false);
    }, [form.data]);

    const idPrefix = `page-editor-${asset.id}`;
    const editable = abilities.edit;
    const canPublish = abilities.publish;
    const busy = form.processing || busyAction !== null;
    const passwordSet = draft.settings.password_set;
    const htmlCollectActive = Boolean(draft.settings.html_collect && draft.settings.html_source);
    const checkinPinSet = Boolean(draft.settings.checkin_pin_set);
    const sharedReportPasswordSet = Boolean(draft.settings.shared_report?.password_set);
    const sharedReportSlug = form.data.slug.trim() || asset.slug.trim();
    const sharedReportUrl = sharedReportSlug !== '' ? sharedReportPublicPath(sharedReportSlug) : null;
    const published = asset.status === 'Published';
    const title = asset.title.trim() || asset.slug.trim() || 'Halaman';
    const updatedAt = formatDate(draft.updated_at || asset.updated_at) || '—';

    const serverErrors = normalizePageServerErrors(form.errors);
    const errors: PageEditorErrors = { ...clientErrors, ...publishErrors, ...serverErrors };
    const conflict = isPageRevisionConflict(form.errors) || publishConflict;
    const generalError = conflict ? PAGE_REVISION_CONFLICT_MESSAGE : (errors.form ?? actionError);

    function handleTitleChange(value: string) {
        form.setData('title', value);
    }

    function handleSave() {
        if (!editable || busy) {
            return;
        }

        setActionError(null);
        setPublishConflict(false);
        setConfirmingDeactivate(false);

        const nextErrors = validatePageEditorForm(form.data, { passwordSet, sharedReportPasswordSet });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => buildDraftPayload(data, draft.revision));
        form.put(`/pages/${asset.id}/draft`, {
            preserveScroll: true,
            onSuccess: () => {
                form.clearErrors();
                form.setData((previous) => ({
                    ...previous,
                    settings: {
                        ...previous.settings,
                        password: '',
                        checkin_pin: '',
                        shared_report: { ...previous.settings.shared_report, password: '' },
                    },
                }));
                setClientErrors({});
                setPublishErrors({});
                setPublishConflict(false);
                setActionError(null);
            },
        });
    }

    function handleFormSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        handleSave();
    }

    async function handleCheckReadiness(fingerprint?: string) {
        if (!editable || readinessChecking) {
            return;
        }
        setReadinessVisible(true);
        if (busy) {
            return;
        }
        if (form.isDirty) {
            setReadiness(null);
            setReadinessError('Simpan draft terlebih dahulu sebelum memeriksa kesiapan.');
            return;
        }
        setReadinessChecking(true);
        setReadinessError(null);
        try {
            const report = await checkPageReadiness(asset.id, draft.revision, fingerprint);
            setReadiness(report);
        } catch (cause) {
            setReadiness(null);
            setReadinessError(cause instanceof Error ? cause.message : 'Kesiapan halaman gagal diperiksa. Coba lagi.');
        } finally {
            setReadinessChecking(false);
        }
    }

    function handleFocusReadinessIssue(issue: ReadinessIssue) {
        if (issue.field_id) {
            const index = form.data.fields.findIndex((field) => field.id.trim() === issue.field_id);
            if (index >= 0) {
                const element = document.getElementById(`page-field-${index}-label`);
                if (element) {
                    element.scrollIntoView({ block: 'center' });
                    element.focus();
                    return;
                }
            }
        }
        const targetId =
            issue.fix_target === 'settings'
                ? 'page-setting-collect-responses'
                : issue.fix_target === 'fields'
                  ? 'page-add-field-type'
                  : 'page-editor-readiness-panel';
        const target = document.getElementById(targetId);
        if (target) {
            target.scrollIntoView({ block: 'center' });
            if (target instanceof HTMLElement) {
                target.focus();
            }
        }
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
                `/pages/${asset.id}/publish`,
                {},
                {
                    preserveScroll: true,
                    onSuccess: () => {
                        form.clearErrors();
                        setActionError(null);
                        setPublishConflict(false);
                    },
                    onError: (serverErrorsRaw) => {
                        const normalized = normalizePageServerErrors(serverErrorsRaw);
                        setPublishErrors(normalized);
                        setPublishConflict(isPageRevisionConflict(serverErrorsRaw));
                        setActionError(firstErrorMessage(serverErrorsRaw, 'Gagal mempublikasikan halaman.'));
                    },
                    onFinish: () => setBusyAction(null),
                },
            );
            return;
        }

        const nextErrors = validatePageEditorForm(form.data, { passwordSet, sharedReportPasswordSet });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        setBusyAction('saving-publish');
        form.transform((data) => buildDraftPayload(data, draft.revision));
        form.put(`/pages/${asset.id}/draft`, {
            preserveScroll: true,
            onSuccess: () => {
                form.clearErrors();
                form.setData((previous) => ({
                    ...previous,
                    settings: {
                        ...previous.settings,
                        password: '',
                        checkin_pin: '',
                        shared_report: { ...previous.settings.shared_report, password: '' },
                    },
                }));
                setClientErrors({});
                setPublishErrors({});
                setPublishConflict(false);
                setActionError(null);
                setBusyAction('publishing');
                router.post(
                    `/pages/${asset.id}/publish`,
                    {},
                    {
                        preserveScroll: true,
                        onError: (serverErrorsRaw) => {
                            const normalized = normalizePageServerErrors(serverErrorsRaw);
                            setPublishErrors(normalized);
                            setPublishConflict(isPageRevisionConflict(serverErrorsRaw));
                            setActionError(firstErrorMessage(serverErrorsRaw, 'Gagal mempublikasikan halaman.'));
                        },
                        onFinish: () => setBusyAction(null),
                    },
                );
            },
            onError: (serverErrorsRaw) => {
                setBusyAction(null);
                setActionError(firstErrorMessage(serverErrorsRaw, 'Gagal menyimpan draft sebelum publish.'));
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
            `/pages/${asset.id}/deactivate`,
            {},
            {
                preserveScroll: true,
                onSuccess: () => {
                    setConfirmingDeactivate(false);
                },
                onError: (serverErrorsRaw) => {
                    setActionError(firstErrorMessage(serverErrorsRaw, 'Gagal menonaktifkan halaman.'));
                },
                onFinish: () => setBusyAction(null),
            },
        );
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <section aria-label="Ringkasan halaman" className="flex flex-col gap-3 card-surface px-5 py-4 text-xs">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex min-w-0 flex-col gap-1.5">
                        <div className="flex flex-wrap items-center gap-2">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                {title}
                            </h2>
                            <PageStatusBadge status={asset.status} />
                            <Badge tone="info">Draft rev {draft.revision}</Badge>
                        </div>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted">
                            <span>
                                <span className="font-semibold text-ink/70">Slug:</span>{' '}
                                <code className="font-mono text-[11px] text-ink/80">/p/{asset.slug || '—'}</code>
                            </span>
                            <span>
                                <span className="font-semibold text-ink/70">Revisi aset:</span> {asset.revision}
                            </span>
                            <span>
                                <span className="font-semibold text-ink/70">Diperbarui:</span>{' '}
                                <time dateTime={draft.updated_at || asset.updated_at} title={asset.updated_at}>
                                    {updatedAt}
                                </time>
                            </span>
                        </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        {published ? (
                            <a
                                href={`/p/${asset.slug}`}
                                target="_blank"
                                rel="noopener noreferrer"
                                className={buttonClasses('secondary', 'sm')}
                            >
                                Lihat halaman publik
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
                        {canDelete ? (
                            <Button
                                type="button"
                                variant="danger"
                                size="sm"
                                onClick={() => setConfirmingDelete(true)}
                                disabled={busy || confirmingDelete}
                                aria-haspopup="dialog"
                                title="Pindahkan halaman ke Recycle Bin"
                            >
                                Hapus halaman
                            </Button>
                        ) : null}
                    </div>
                </div>

                {confirmingDeactivate ? (
                    <div
                        role="alertdialog"
                        aria-label="Konfirmasi nonaktifkan halaman"
                        className="flex flex-col gap-2 alert alert-danger"
                    >
                        <p className="leading-relaxed">
                            Nonaktifkan halaman ini? Halaman publik tidak dapat diakses sampai dipublikasikan ulang.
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
                        Mode baca saja: Anda dapat melihat konfigurasi halaman, tetapi perubahan membutuhkan izin{' '}
                        <span className="font-mono">edit</span>.
                    </p>
                ) : null}
                {!canPublish ? (
                    <p className="surface-inset px-3 py-2.5 leading-relaxed text-muted">
                        Publikasi dan penonaktifan halaman membutuhkan izin <span className="font-mono">publish</span>.
                    </p>
                ) : null}
            </section>

            {readinessVisible || readiness !== null || readinessChecking || readinessError ? (
                <PageReadinessPanel
                    report={readiness}
                    checking={readinessChecking}
                    error={readinessError}
                    onCheckAgain={() => handleCheckReadiness(readiness?.fingerprint)}
                    onFocusIssue={handleFocusReadinessIssue}
                />
            ) : null}

            <form onSubmit={handleFormSubmit} noValidate className="flex flex-col gap-4">
                <PageSection title="Metadata" description="Judul, slug, dan deskripsi halaman.">
                    <div className="flex flex-col gap-4">
                        <TextField
                            id={`${idPrefix}-title`}
                            label="Judul"
                            placeholder="Contoh: Pendaftaran Peserta Seminar"
                            value={form.data.title}
                            onChange={(event) => handleTitleChange(event.target.value)}
                            error={errors.title}
                            maxLength={255}
                            required
                            disabled={!editable || busy}
                            autoComplete="off"
                        />

                        <TextField
                            id={`${idPrefix}-slug`}
                            label="Slug"
                            placeholder="pendaftaran-seminar"
                            value={form.data.slug}
                            onChange={(event) => form.setData('slug', event.target.value)}
                            error={errors.slug}
                            hint="3–64 huruf kecil, angka, atau tanda hubung tunggal. Kosongkan saat draft bila belum siap dipublikasikan."
                            autoComplete="off"
                            spellCheck={false}
                            disabled={!editable || busy}
                            className="font-mono"
                        />

                        <TextareaField
                            id={`${idPrefix}-description`}
                            label="Deskripsi"
                            placeholder="Ringkasan singkat tentang halaman ini…"
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                            error={errors.description}
                            disabled={!editable || busy}
                        />
                    </div>
                </PageSection>

                <PageTemplatePicker
                    assetId={asset.id}
                    draftRevision={draft.revision}
                    disabled={!editable || busy}
                    dirty={form.isDirty}
                    templates={pageTemplates}
                />

                <HtmlSandboxUploader
                    assetId={asset.id}
                    draftRevision={draft.revision}
                    settings={draft.settings}
                    disabled={!editable || busy}
                    dirty={form.isDirty}
                />

                <PageFieldsBuilder
                    fields={form.data.fields}
                    errors={errors}
                    disabled={!editable || busy}
                    datasets={builderDatasets}
                    projectId={asset.project_id ?? ''}
                    onChange={(fields) => form.setData('fields', fields)}
                    onDatasetCreated={(dataset) =>
                        setBuilderDatasets((previous) => [
                            dataset,
                            ...previous.filter((item) => item.id !== dataset.id),
                        ])
                    }
                />

                <PageSettingsPanel
                    settings={form.data.settings}
                    fields={form.data.fields}
                    errors={errors}
                    disabled={!editable || busy}
                    passwordSet={passwordSet}
                    checkinPinSet={checkinPinSet}
                    sharedReportPasswordSet={sharedReportPasswordSet}
                    sharedReportUrl={sharedReportUrl}
                    collectResponsesLocked={htmlCollectActive}
                    onChange={(patch) =>
                        form.setData((previous) => ({
                            ...previous,
                            settings: { ...previous.settings, ...patch },
                        }))
                    }
                />

                <section aria-label="Aksi halaman" className="flex flex-col gap-3 card-surface p-5 sm:p-6">
                    <PageErrorBanner message={generalError} conflict={conflict} onReload={() => router.reload()} />

                    <div className="flex flex-wrap items-center gap-2">
                        {editable ? (
                            <Button type="submit" disabled={busy}>
                                {form.processing ? 'Menyimpan…' : 'Simpan draft'}
                            </Button>
                        ) : null}
                        {editable ? (
                            <Button
                                type="button"
                                variant="secondary"
                                onClick={() => handleCheckReadiness()}
                                disabled={busy || readinessChecking}
                            >
                                {readinessChecking ? 'Memeriksa kesiapan…' : 'Periksa kesiapan'}
                            </Button>
                        ) : null}
                        {canPublish ? (
                            <Button type="button" variant="secondary" onClick={handlePublish} disabled={busy}>
                                {busyAction === 'saving-publish' || busyAction === 'publishing'
                                    ? 'Mempublikasikan…'
                                    : 'Publish'}
                            </Button>
                        ) : null}
                    </div>

                    {editable ? (
                        <p className="text-xs text-muted">
                            Draft disimpan dengan pengecekan revisi. Jika terjadi konflik, muat ulang halaman sebelum
                            menyimpan ulang.
                        </p>
                    ) : null}
                    {!canPublish ? (
                        <p className="text-xs leading-relaxed text-muted">
                            Tombol Publish membutuhkan izin <span className="font-mono">publish</span>.
                        </p>
                    ) : null}
                </section>
            </form>

            {stageTags ? (
                <StageTagManager assetId={asset.id} catalog={stageTags} canManage={canManageStageTags} />
            ) : null}

            {confirmingDelete ? (
                <DeletePageDialog key={asset.id} asset={asset} onClose={() => setConfirmingDelete(false)} />
            ) : null}
        </div>
    );
}

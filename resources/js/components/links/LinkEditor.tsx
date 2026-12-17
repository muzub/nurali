import { Link, router, useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { formatDate } from '../../lib/format';
import {
    hasErrors,
    normalizeLinkServerErrors,
    safeUrl,
    validateLinkForm,
    type LinkFormErrors,
    type LinkFormValues,
} from '../../schemas/shortlink';
import type { Asset, AssetDetail, ShortLinkAbilities } from '../../types';
import Button, { buttonClasses } from '../ui/Button';
import CopyButton from './CopyButton';
import LinkDistributionPanel from './LinkDistributionPanel';
import LinkEditorFields from './LinkEditorFields';
import LinkStatusBadge from './LinkStatusBadge';

function formValuesFromDetail({ asset, draft }: AssetDetail): LinkFormValues {
    const link = draft.link;
    const utm = link.utm ?? {};

    return {
        project_id: asset.project_id ?? '',
        target: link.target ?? '',
        title: asset.title ?? '',
        slug: asset.slug ?? '',
        description: asset.description ?? '',
        protected: Boolean(link.protected),
        password: '',
        expires: link.expires ?? '',
        redirect_mode: link.redirect_mode ?? 'timer',
        delay_seconds: typeof link.delay_seconds === 'number' ? link.delay_seconds : 5,
        status_code: typeof link.status_code === 'number' ? link.status_code : 302,
        open_in_new_tab: Boolean(link.open_in_new_tab),
        custom_title: link.custom_title ?? '',
        custom_message: link.custom_message ?? '',
        button_label: link.button_label ?? '',
        notice_text: link.notice_text ?? '',
        theme_color: link.theme_color || 'feb-slate',
        show_branding: link.show_branding ?? true,
        fallback_url: link.fallback_url ?? '',
        max_clicks: typeof link.max_clicks === 'number' ? link.max_clicks : 0,
        pass_query: link.pass_query ?? true,
        utm_source: utm.source ?? utm.utm_source ?? '',
        utm_medium: utm.medium ?? utm.utm_medium ?? '',
        utm_campaign: utm.campaign ?? utm.utm_campaign ?? '',
        utm_term: utm.term ?? utm.utm_term ?? '',
        utm_content: utm.content ?? utm.utm_content ?? '',
        og_title: link.og_title ?? '',
        og_desc: link.og_desc ?? '',
    };
}

function buildDraftPayload(data: LinkFormValues, expectedRevision: number) {
    const utm: Record<string, string> = {};
    const source = data.utm_source.trim();
    const medium = data.utm_medium.trim();
    const campaign = data.utm_campaign.trim();
    const term = data.utm_term.trim();
    const content = data.utm_content.trim();

    if (source) {
        utm.source = source;
    }

    if (medium) {
        utm.medium = medium;
    }

    if (campaign) {
        utm.campaign = campaign;
    }

    if (term) {
        utm.term = term;
    }

    if (content) {
        utm.content = content;
    }

    const expires = data.expires.trim();
    const password = data.password;

    return {
        expected_revision: expectedRevision,
        title: data.title.trim(),
        description: data.description.trim(),
        slug: data.slug.trim(),
        link: {
            target: safeUrl(data.target) ?? data.target.trim(),
            protected: data.protected,
            ...(password.length > 0 ? { password } : {}),
            expires: expires ? expires : null,
            utm,
            redirect_mode: data.redirect_mode,
            delay_seconds: data.delay_seconds,
            status_code: data.status_code,
            open_in_new_tab: data.open_in_new_tab,
            custom_title: data.custom_title.trim(),
            custom_message: data.custom_message.trim(),
            button_label: data.button_label.trim(),
            notice_text: data.notice_text.trim(),
            theme_color: data.theme_color,
            show_branding: data.show_branding,
            fallback_url: data.fallback_url.trim(),
            max_clicks: data.max_clicks,
            pass_query: data.pass_query,
            og_title: data.og_title.trim(),
            og_desc: data.og_desc.trim(),
        },
    };
}

function firstErrorMessage(errors: Record<string, string | undefined>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message?.trim() ?? fallback;
}

function AnalyticsCard({ asset }: { asset: Asset }) {
    const ctr = asset.views > 0 ? `${Math.round((asset.clicks / asset.views) * 100)}%` : '—';

    return (
        <section
            aria-label="Ringkasan analytics"
            className="rounded-3xl border border-black/5 bg-white p-6 shadow-card"
        >
            <div className="mb-3">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Analytics
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">Ringkasan dari data aset saat ini.</p>
            </div>
            <dl className="grid grid-cols-3 gap-2">
                <div className="rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5">
                    <dt className="text-xs font-medium text-muted">Views</dt>
                    <dd className="mt-0.5 font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                        {asset.views}
                    </dd>
                </div>
                <div className="rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5">
                    <dt className="text-xs font-medium text-muted">Clicks</dt>
                    <dd className="mt-0.5 font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                        {asset.clicks}
                    </dd>
                </div>
                <div className="rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5">
                    <dt className="text-xs font-medium text-muted">CTR</dt>
                    <dd className="mt-0.5 font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                        {ctr}
                    </dd>
                </div>
            </dl>
        </section>
    );
}

interface LinkEditorProps {
    detail: AssetDetail;
    abilities: ShortLinkAbilities;
}

export default function LinkEditor({ detail, abilities }: LinkEditorProps) {
    const { asset, draft } = detail;
    const form = useForm<LinkFormValues>(formValuesFromDetail(detail));

    const [clientErrors, setClientErrors] = useState<LinkFormErrors>({});
    const [publishErrors, setPublishErrors] = useState<LinkFormErrors>({});
    const [actionError, setActionError] = useState<string | null>(null);
    const [busyAction, setBusyAction] = useState<'saving-publish' | 'publishing' | 'deactivating' | null>(null);
    const [confirmingDeactivate, setConfirmingDeactivate] = useState(false);
    const [origin, setOrigin] = useState('');

    useEffect(() => {
        setOrigin(window.location.origin);
    }, []);

    useEffect(() => {
        setClientErrors({});
        setPublishErrors({});
        setActionError(null);
    }, [form.data]);

    const serverErrors = normalizeLinkServerErrors(form.errors);
    const errors: LinkFormErrors = { ...clientErrors, ...publishErrors, ...serverErrors };
    const editable = abilities.edit;
    const canPublish = abilities.publish;
    const busy = form.processing || busyAction !== null;
    const passwordSet = draft.link.password_set;
    const published = asset.status === 'Published';
    const title = asset.title.trim() || asset.slug.trim() || 'Tautan';
    const publicUrl = origin ? `${origin}/s/${asset.slug}` : `/s/${asset.slug}`;
    const updatedAt = formatDate(asset.updated_at) || '—';
    const generalError = errors.form ?? actionError;

    function handleChange(patch: Partial<LinkFormValues>) {
        form.setData((previous) => ({ ...previous, ...patch }));
        setActionError(null);
    }

    function handleSave() {
        if (!editable || busy) {
            return;
        }

        setActionError(null);
        setConfirmingDeactivate(false);

        const nextErrors = validateLinkForm(form.data, { isNew: false, passwordSet });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => buildDraftPayload(data, draft.revision));
        form.put(`/links/${asset.id}/draft`, {
            preserveScroll: true,
            onSuccess: () => {
                form.clearErrors();
                form.setData('password', '');
                setClientErrors({});
                setPublishErrors({});
                setActionError(null);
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

        if (!editable) {
            setBusyAction('publishing');
            router.post(
                `/links/${asset.id}/publish`,
                {},
                {
                    preserveScroll: true,
                    onSuccess: () => {
                        form.clearErrors();
                        setActionError(null);
                    },
                    onError: (errors) => {
                        const normalized = normalizeLinkServerErrors(errors);
                        setPublishErrors(normalized);
                        setActionError(firstErrorMessage(errors, 'Gagal mempublikasikan tautan.'));
                    },
                    onFinish: () => setBusyAction(null),
                },
            );
            return;
        }

        const nextErrors = validateLinkForm(form.data, { isNew: false, passwordSet });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        setBusyAction('saving-publish');
        form.transform((data) => buildDraftPayload(data, draft.revision));
        form.put(`/links/${asset.id}/draft`, {
            preserveScroll: true,
            onSuccess: () => {
                form.clearErrors();
                form.setData('password', '');
                setClientErrors({});
                setPublishErrors({});
                setActionError(null);
                setBusyAction('publishing');
                router.post(
                    `/links/${asset.id}/publish`,
                    {},
                    {
                        preserveScroll: true,
                        onError: (errors) => {
                            const normalized = normalizeLinkServerErrors(errors);
                            setPublishErrors(normalized);
                            setActionError(firstErrorMessage(errors, 'Gagal mempublikasikan tautan.'));
                        },
                        onFinish: () => setBusyAction(null),
                    },
                );
            },
            onError: (errors) => {
                setBusyAction(null);
                setActionError(firstErrorMessage(errors, 'Gagal menyimpan draft sebelum publish.'));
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
        setBusyAction('deactivating');
        router.post(
            `/links/${asset.id}/deactivate`,
            {},
            {
                preserveScroll: true,
                onSuccess: () => {
                    setConfirmingDeactivate(false);
                },
                onError: (errors) => {
                    setActionError(firstErrorMessage(errors, 'Gagal menonaktifkan tautan.'));
                },
                onFinish: () => setBusyAction(null),
            },
        );
    }

    return (
        <WorkspaceLayout
            title={title}
            description="Editor tautan pendek: atur tujuan, pengalihan, keamanan, tampilan, dan distribusi."
            actions={
                <>
                    <LinkStatusBadge status={asset.status} />
                    <Link href="/links" className={buttonClasses('secondary', 'sm')}>
                        Kembali ke Links
                    </Link>
                </>
            }
        >
            <div className="flex flex-col gap-6">
                <section
                    aria-label="Ringkasan tautan"
                    className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-black/5 bg-white px-5 py-3.5 text-[13px] shadow-card"
                >
                    <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
                        <div className="flex items-center gap-2">
                            <span className="font-semibold text-muted">Slug</span>
                            <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink">
                                /s/{asset.slug || '—'}
                            </code>
                        </div>
                        <div className="flex items-center gap-2">
                            <span className="font-semibold text-muted">Revisi</span>
                            <span className="font-medium text-ink">{asset.revision}</span>
                        </div>
                        <div className="flex items-center gap-2">
                            <span className="font-semibold text-muted">Diperbarui</span>
                            <time dateTime={asset.updated_at} title={asset.updated_at} className="text-ink/80">
                                {updatedAt}
                            </time>
                        </div>
                    </div>

                    {published ? (
                        <div className="flex flex-wrap items-center gap-2">
                            <a
                                href={`/s/${asset.slug}`}
                                target="_blank"
                                rel="noopener noreferrer"
                                className="font-mono text-xs font-medium text-primary hover:underline"
                            >
                                /s/{asset.slug}
                            </a>
                            <CopyButton text={publicUrl} />
                        </div>
                    ) : (
                        <span className="text-muted">Tautan publik aktif setelah dipublikasikan.</span>
                    )}
                </section>

                <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_320px]">
                    <form onSubmit={handleFormSubmit} noValidate className="flex flex-col gap-6">
                        <section
                            aria-label="Aksi tautan"
                            className="flex flex-col gap-3 rounded-3xl border border-black/5 bg-white p-6 shadow-card"
                        >
                            <div className="flex flex-wrap items-center gap-2">
                                <Button type="submit" disabled={!editable || busy}>
                                    {form.processing ? 'Menyimpan…' : 'Simpan draft'}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    onClick={handlePublish}
                                    disabled={!canPublish || busy}
                                >
                                    {busyAction === 'saving-publish' || busyAction === 'publishing'
                                        ? 'Mempublikasikan…'
                                        : 'Publish'}
                                </Button>
                                {canPublish && asset.status === 'Published' ? (
                                    <Button
                                        type="button"
                                        variant="danger"
                                        onClick={() => setConfirmingDeactivate(true)}
                                        disabled={busy}
                                    >
                                        {busyAction === 'deactivating' ? 'Menonaktifkan…' : 'Nonaktifkan'}
                                    </Button>
                                ) : null}
                            </div>

                            {!editable ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Butuh izin <span className="font-mono">edit</span> untuk mengubah atau menyimpan
                                    draft. Anda tetap dapat mempublikasikan pengaturan yang sudah tersimpan.
                                </p>
                            ) : null}
                            {!canPublish ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Butuh izin publish untuk mempublikasikan atau menonaktifkan tautan ini.
                                </p>
                            ) : null}

                            {confirmingDeactivate ? (
                                <div
                                    role="alertdialog"
                                    aria-label="Konfirmasi nonaktifkan tautan"
                                    className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-3 text-xs text-rose-900"
                                >
                                    <p className="leading-relaxed">
                                        Nonaktifkan tautan ini? Pengunjung tidak akan diarahkan ke tujuan sampai tautan
                                        dipublikasikan ulang.
                                    </p>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Button
                                            type="button"
                                            variant="danger"
                                            size="sm"
                                            onClick={handleDeactivate}
                                            disabled={busy}
                                        >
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

                            {generalError ? (
                                <p
                                    role="alert"
                                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-800"
                                >
                                    {generalError}
                                </p>
                            ) : null}
                        </section>

                        <LinkEditorFields
                            idPrefix={`link-editor-${asset.id}`}
                            values={form.data}
                            errors={errors}
                            onChange={handleChange}
                            disabled={!editable || busy}
                            passwordSet={passwordSet}
                        />
                    </form>

                    <aside className="flex flex-col gap-4">
                        <LinkDistributionPanel detail={detail} publicUrl={publicUrl} />
                        <AnalyticsCard asset={asset} />
                    </aside>
                </div>
            </div>
        </WorkspaceLayout>
    );
}

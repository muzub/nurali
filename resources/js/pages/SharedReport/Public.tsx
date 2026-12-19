import { Head } from '@inertiajs/react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import Badge from '../../components/ui/Badge';
import Button from '../../components/ui/Button';
import { formatDateTime } from '../../lib/format';
import {
    SHARED_REPORT_EXPORT_FORMATS,
    buildSharedReportExportPayload,
    filenameFromContentDisposition,
    grantFromSearch,
    parseSharedReportMeta,
    parseSharedReportResponse,
    parseSharedReportUnlockResponse,
    readSharedReportJson,
    sharedReportColumns,
    sharedReportDataUrl,
    sharedReportErrorMessage,
    sharedReportExportUrl,
    sharedReportMetaUrl,
    sharedReportRequestHeaders,
    sharedReportUnlockUrl,
    sortedOptionCounts,
    triggerBlobDownload,
    type SharedReportColumn,
} from '../../lib/sharedReport';
import { fieldTypeLabel } from '../../schemas/pages';
import { parseApiError } from '../../schemas/publicPage';
import type {
    SharedReport,
    SharedReportExportFormat,
    SharedReportFieldMetric,
    SharedReportMeta,
    SharedReportRecord,
} from '../../types';

interface SharedReportPublicProps {
    slug: string;
}

const UNAVAILABLE_MESSAGE = 'Laporan tidak tersedia atau belum dibagikan.';
const CONNECTION_ERROR_MESSAGE = 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.';

export default function Public({ slug }: SharedReportPublicProps) {
    const [reloadKey, setReloadKey] = useState(0);
    const [metaLoading, setMetaLoading] = useState(true);
    const [meta, setMeta] = useState<SharedReportMeta | null>(null);
    const [metaError, setMetaError] = useState<string | null>(null);
    const [metaRetryable, setMetaRetryable] = useState(false);
    const [report, setReport] = useState<SharedReport | null>(null);
    const [reportLoading, setReportLoading] = useState(false);
    const [accessError, setAccessError] = useState<string | null>(null);
    const [unlocking, setUnlocking] = useState(false);
    const [password, setPassword] = useState('');
    const [identity, setIdentity] = useState('');
    const [grant, setGrant] = useState('');
    const [exporting, setExporting] = useState<SharedReportExportFormat | null>(null);
    const [exportError, setExportError] = useState<string | null>(null);

    const metaRequestRef = useRef(0);
    const dataRequestRef = useRef(0);

    useEffect(() => {
        const metaRequestId = metaRequestRef.current + 1;
        metaRequestRef.current = metaRequestId;
        const dataRequestId = dataRequestRef.current + 1;
        dataRequestRef.current = dataRequestId;
        const controller = new AbortController();
        const initialGrant = typeof window !== 'undefined' ? grantFromSearch(window.location.search) : '';

        setMetaLoading(true);
        setMeta(null);
        setMetaError(null);
        setMetaRetryable(false);
        setReport(null);
        setReportLoading(false);
        setAccessError(null);
        setUnlocking(false);
        setPassword('');
        setIdentity('');
        setGrant(initialGrant);
        setExporting(null);
        setExportError(null);

        const isCurrent = () => metaRequestRef.current === metaRequestId && dataRequestRef.current === dataRequestId;

        async function fetchReport(token: string, options: { quietUnauthorized?: boolean } = {}) {
            setReportLoading(true);

            try {
                const response = await fetch(sharedReportDataUrl(slug, { grant: token }), {
                    method: 'GET',
                    headers: sharedReportRequestHeaders(token),
                    credentials: 'omit',
                    cache: 'no-store',
                    signal: controller.signal,
                });
                const body = await readSharedReportJson(response);

                if (!isCurrent()) {
                    return;
                }

                if (response.ok) {
                    const parsed = parseSharedReportResponse(body);

                    if (parsed === null) {
                        setAccessError('Respons server tidak valid. Coba lagi beberapa saat lagi.');
                        return;
                    }

                    setReport(parsed);
                    setAccessError(null);
                    return;
                }

                const err = parseApiError(body);

                if (err.code.trim().toUpperCase() === 'REPORT_DISABLED' || response.status === 404) {
                    setMetaError(UNAVAILABLE_MESSAGE);
                    return;
                }

                if (options.quietUnauthorized && response.status === 401) {
                    // Protected reports still need the password even when a grant link is opened;
                    // keep the token in the access card and let the visitor enter the password.
                    return;
                }

                setAccessError(sharedReportErrorMessage(response.status, err));
            } catch {
                if (isCurrent() && !controller.signal.aborted) {
                    setAccessError(CONNECTION_ERROR_MESSAGE);
                }
            } finally {
                if (isCurrent()) {
                    setReportLoading(false);
                }
            }
        }

        async function load() {
            try {
                const response = await fetch(sharedReportMetaUrl(slug), {
                    method: 'GET',
                    headers: { Accept: 'application/json' },
                    credentials: 'omit',
                    cache: 'no-store',
                    signal: controller.signal,
                });
                const body = await readSharedReportJson(response);

                if (!isCurrent()) {
                    return;
                }

                if (!response.ok) {
                    const err = parseApiError(body);
                    const code = err.code.trim().toUpperCase();

                    if (response.status === 404 || code === 'REPORT_DISABLED') {
                        setMetaError(UNAVAILABLE_MESSAGE);
                        setMetaRetryable(false);
                    } else {
                        setMetaError(sharedReportErrorMessage(response.status, err));
                        setMetaRetryable(
                            response.status === 429 || response.status >= 500 || code === 'SCHEDULE_RESTRICTED',
                        );
                    }

                    return;
                }

                const parsed = parseSharedReportMeta(body);

                if (parsed === null) {
                    setMetaError('Data laporan tidak valid atau tidak tersedia.');
                    setMetaRetryable(false);
                    return;
                }

                setMeta(parsed);

                const gated = parsed.settings.protected || parsed.settings.id_scoped;

                if (!gated) {
                    void fetchReport('');
                } else if (parsed.settings.id_scoped && initialGrant !== '') {
                    void fetchReport(initialGrant, { quietUnauthorized: parsed.settings.protected });
                }
            } catch {
                if (isCurrent() && !controller.signal.aborted) {
                    setMetaError(CONNECTION_ERROR_MESSAGE);
                    setMetaRetryable(true);
                }
            } finally {
                if (isCurrent()) {
                    setMetaLoading(false);
                }
            }
        }

        void load();

        return () => {
            controller.abort();
        };
    }, [slug, reloadKey]);

    async function handleUnlockSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (meta === null || unlocking) {
            return;
        }

        const gateProtected = meta.settings.protected;
        const gateIdScoped = meta.settings.id_scoped;
        const trimmedPassword = password.trim();
        const trimmedGrant = grant.trim();
        const trimmedIdentity = identity.trim();

        if (gateProtected && trimmedPassword === '') {
            setAccessError('Password salah atau belum diisi.');
            return;
        }

        if (!gateProtected && gateIdScoped && trimmedGrant === '') {
            setAccessError('Masukkan token akses untuk membuka laporan.');
            return;
        }

        const requestId = dataRequestRef.current + 1;
        dataRequestRef.current = requestId;
        const metaRequestId = metaRequestRef.current;
        const isCurrent = () => dataRequestRef.current === requestId && metaRequestRef.current === metaRequestId;

        setUnlocking(true);
        setAccessError(null);
        setExportError(null);

        try {
            const response = await fetch(sharedReportUnlockUrl(slug), {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    ...(trimmedGrant !== '' ? { 'X-Report-Grant': trimmedGrant } : {}),
                },
                credentials: 'omit',
                body: JSON.stringify({
                    password: trimmedPassword,
                    ...(trimmedGrant !== '' ? { grant: trimmedGrant } : {}),
                    ...(trimmedIdentity !== '' ? { identity: trimmedIdentity } : {}),
                }),
            });
            const body = await readSharedReportJson(response);

            if (!isCurrent()) {
                return;
            }

            if (response.ok) {
                const parsed = parseSharedReportUnlockResponse(body);

                if (parsed === null) {
                    setAccessError('Respons server tidak valid. Coba lagi beberapa saat lagi.');
                    return;
                }

                if (parsed.grant !== undefined) {
                    setGrant(parsed.grant);
                }

                setIdentity('');
                setReport(parsed.report);
                setAccessError(null);
                return;
            }

            const err = parseApiError(body);

            if (err.code.trim().toUpperCase() === 'REPORT_DISABLED' || response.status === 404) {
                setMetaError(sharedReportErrorMessage(response.status, err));
                setMeta(null);
                return;
            }

            setAccessError(sharedReportErrorMessage(response.status, err));
        } catch {
            if (isCurrent()) {
                setAccessError(CONNECTION_ERROR_MESSAGE);
            }
        } finally {
            if (isCurrent()) {
                setUnlocking(false);
            }
        }
    }

    async function handleExport(format: SharedReportExportFormat) {
        if (exporting !== null) {
            return;
        }

        const metaRequestId = metaRequestRef.current;

        setExporting(format);
        setExportError(null);

        try {
            const response = await fetch(sharedReportExportUrl(slug), {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json, application/octet-stream;q=0.9, */*;q=0.8',
                    ...(grant.trim() !== '' ? { 'X-Report-Grant': grant.trim() } : {}),
                },
                credentials: 'omit',
                body: JSON.stringify(buildSharedReportExportPayload(format, { password, grant })),
            });

            if (metaRequestRef.current !== metaRequestId) {
                return;
            }

            if (!response.ok) {
                const body = await readSharedReportJson(response);
                const err = parseApiError(body);

                setExportError(
                    sharedReportErrorMessage(
                        response.status,
                        err,
                        `Gagal menyiapkan unduhan ${format.toUpperCase()}. Coba lagi beberapa saat lagi.`,
                    ),
                );
                return;
            }

            const blob = await response.blob();
            const fallbackName = `${(report?.slug.trim() || slug).toLowerCase()}-shared-report.${format}`;
            const filename = filenameFromContentDisposition(response.headers.get('Content-Disposition'), fallbackName);

            triggerBlobDownload(blob, filename);
        } catch {
            if (metaRequestRef.current === metaRequestId) {
                setExportError(
                    'Tidak dapat terhubung ke server saat menyiapkan unduhan. Periksa koneksi lalu coba lagi.',
                );
            }
        } finally {
            if (metaRequestRef.current === metaRequestId) {
                setExporting(null);
            }
        }
    }

    const loading = metaError === null && (metaLoading || (reportLoading && report === null));
    const metaTitle = (meta?.title ?? '').trim();
    const reportTitle = (report?.title ?? '').trim();
    const gateTitle = reportTitle || metaTitle || 'Laporan bersama';
    const gateDescription = (report?.description ?? meta?.description ?? '').trim();
    const gateProtected = Boolean(meta?.settings.protected);
    const gateIdScoped = Boolean(meta?.settings.id_scoped);
    const hasAccessInputs = gateProtected || gateIdScoped;
    const headTitle = `${reportTitle || metaTitle || 'Laporan'} · Laporan Bersama`;

    return (
        <>
            <Head title={headTitle} />

            <div className="relative min-h-screen overflow-hidden bg-canvas font-sans text-ink">
                <div className="relative h-1 w-full bg-primary" aria-hidden="true" />
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-x-0 top-0 h-72"
                    style={{
                        background: 'radial-gradient(48rem 20rem at 50% 0%, rgba(15,122,79,0.12), transparent 70%)',
                    }}
                />

                <main className="relative mx-auto flex w-full max-w-5xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    {metaError !== null ? (
                        <StatusCard
                            tone={metaRetryable ? 'danger' : 'neutral'}
                            title={metaRetryable ? 'Gagal memuat laporan' : 'Laporan tidak tersedia'}
                            message={metaError}
                            onRetry={metaRetryable ? () => setReloadKey((current) => current + 1) : undefined}
                        />
                    ) : loading ? (
                        <LoadingSkeleton />
                    ) : report !== null ? (
                        <ReportView
                            report={report}
                            meta={meta}
                            slug={slug}
                            exporting={exporting}
                            exportError={exportError}
                            onExport={(format) => {
                                void handleExport(format);
                            }}
                        />
                    ) : meta !== null ? (
                        <section
                            aria-labelledby="shared-report-access-heading"
                            className="animate-scale-in mx-auto flex w-full max-w-xl flex-col gap-5 rounded-[var(--r-lg)] border border-black/5 bg-white p-6 shadow-float sm:p-8"
                        >
                            <div className="flex items-start gap-3">
                                <span
                                    className="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-primary/10 text-primary"
                                    aria-hidden="true"
                                >
                                    <svg
                                        viewBox="0 0 24 24"
                                        fill="none"
                                        stroke="currentColor"
                                        strokeWidth="1.8"
                                        className="h-5 w-5"
                                    >
                                        <rect x="5" y="10.5" width="14" height="9.5" rx="2" />
                                        <path d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7" />
                                    </svg>
                                </span>
                                <div className="min-w-0">
                                    <p className="text-xs font-medium text-muted">Laporan bersama</p>
                                    <h1
                                        id="shared-report-access-heading"
                                        className="mt-0.5 font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] break-words text-ink"
                                    >
                                        {gateTitle}
                                    </h1>
                                    <p className="mt-1 text-sm leading-relaxed text-muted">
                                        {!hasAccessInputs
                                            ? 'Laporan belum dapat dimuat saat ini. Coba lagi beberapa saat lagi.'
                                            : gateProtected && gateIdScoped
                                              ? 'Masukkan password dan NIP/ID pegawai atau token akses untuk membuka laporan Anda.'
                                              : gateProtected
                                                ? 'Masukkan password untuk membuka laporan.'
                                                : 'Masukkan token akses untuk membuka laporan Anda.'}
                                    </p>
                                </div>
                            </div>

                            {gateDescription !== '' ? (
                                <p className="rounded-2xl border border-black/5 bg-black/[0.025] px-3.5 py-2.5 text-sm leading-relaxed break-words whitespace-pre-wrap text-muted">
                                    {gateDescription}
                                </p>
                            ) : null}

                            {hasAccessInputs ? (
                                <form onSubmit={handleUnlockSubmit} noValidate className="flex flex-col gap-4">
                                    {gateProtected ? (
                                        <div className="flex flex-col gap-1.5">
                                            <label htmlFor="shared-report-password" className="field-label">
                                                Password
                                            </label>
                                            <input
                                                id="shared-report-password"
                                                type="password"
                                                value={password}
                                                onChange={(event) => {
                                                    setPassword(event.target.value);
                                                    setAccessError(null);
                                                }}
                                                placeholder="Masukkan password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                disabled={unlocking}
                                                className="input-field h-11"
                                            />
                                        </div>
                                    ) : null}

                                    {gateProtected && gateIdScoped ? (
                                        <div className="flex flex-col gap-1.5">
                                            <label htmlFor="shared-report-identity" className="field-label">
                                                NIP / ID pegawai (opsional)
                                            </label>
                                            <input
                                                id="shared-report-identity"
                                                type="text"
                                                value={identity}
                                                onChange={(event) => {
                                                    setIdentity(event.target.value);
                                                    setAccessError(null);
                                                }}
                                                placeholder="Contoh: 199001012020011001"
                                                autoComplete="off"
                                                spellCheck={false}
                                                disabled={unlocking}
                                                aria-describedby="shared-report-identity-hint"
                                                className="input-field h-11"
                                            />
                                            <p
                                                id="shared-report-identity-hint"
                                                className="text-[13px] leading-snug text-muted"
                                            >
                                                Isi untuk membuka laporan milik Anda tanpa token akses.
                                            </p>
                                        </div>
                                    ) : null}

                                    {gateIdScoped ? (
                                        <div className="flex flex-col gap-1.5">
                                            <label htmlFor="shared-report-grant" className="field-label">
                                                Token akses
                                            </label>
                                            <input
                                                id="shared-report-grant"
                                                type="text"
                                                value={grant}
                                                onChange={(event) => {
                                                    setGrant(event.target.value);
                                                    setAccessError(null);
                                                }}
                                                placeholder="Tempel token akses"
                                                autoComplete="off"
                                                autoCapitalize="off"
                                                spellCheck={false}
                                                disabled={unlocking}
                                                aria-describedby="shared-report-grant-hint"
                                                className="input-field h-11 font-mono"
                                            />
                                            <p
                                                id="shared-report-grant-hint"
                                                className="text-[13px] leading-snug text-muted"
                                            >
                                                {gateProtected
                                                    ? 'Opsional bila Anda mengisi NIP/ID pegawai di atas.'
                                                    : 'Masukkan token akses yang Anda terima untuk membuka laporan.'}
                                            </p>
                                        </div>
                                    ) : null}

                                    {accessError !== null ? (
                                        <div
                                            id="shared-report-access-error"
                                            role="alert"
                                            className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                                        >
                                            {accessError}
                                        </div>
                                    ) : null}

                                    <div className="flex flex-wrap items-center gap-2 pt-1">
                                        <Button type="submit" disabled={unlocking} aria-busy={unlocking || undefined}>
                                            {unlocking ? 'Membuka…' : 'Buka laporan'}
                                        </Button>
                                    </div>
                                </form>
                            ) : (
                                <div className="flex flex-col gap-3">
                                    {accessError !== null ? (
                                        <div
                                            role="alert"
                                            className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                                        >
                                            {accessError}
                                        </div>
                                    ) : null}
                                    <div>
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            onClick={() => setReloadKey((current) => current + 1)}
                                        >
                                            Coba lagi
                                        </Button>
                                    </div>
                                </div>
                            )}
                        </section>
                    ) : (
                        <StatusCard tone="neutral" title="Laporan tidak tersedia" message={UNAVAILABLE_MESSAGE} />
                    )}

                    <footer className="text-center text-[11px] text-muted">Dibagikan melalui Nuralink</footer>
                </main>
            </div>
        </>
    );
}

function StatusCard({
    tone,
    title,
    message,
    onRetry,
}: {
    tone: 'neutral' | 'danger';
    title: string;
    message: string;
    onRetry?: () => void;
}) {
    return (
        <section className="animate-scale-in mx-auto flex w-full max-w-xl flex-col items-center gap-3 rounded-[var(--r-lg)] border border-black/5 bg-white p-8 text-center shadow-float sm:p-10">
            <span
                aria-hidden="true"
                className={`flex h-14 w-14 items-center justify-center rounded-full ring-1 ${
                    tone === 'danger'
                        ? 'bg-rose-50 text-rose-700 ring-rose-200/70'
                        : 'bg-primary/10 text-primary ring-primary/10'
                }`}
            >
                {tone === 'danger' ? (
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.8"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        className="h-6 w-6"
                    >
                        <circle cx="12" cy="12" r="8.5" />
                        <path d="M12 7.5v5.5M12 16.2v.3" />
                    </svg>
                ) : (
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.8"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        className="h-6 w-6"
                    >
                        <circle cx="11" cy="11" r="6.5" />
                        <path d="m16 16 4 4M8.5 11h5" />
                    </svg>
                )}
            </span>
            <h1 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink sm:text-[26px]">
                {title}
            </h1>
            <p
                role={tone === 'danger' ? 'alert' : undefined}
                className="max-w-md text-[15px] leading-relaxed text-muted"
            >
                {message}
            </p>
            {onRetry ? (
                <div className="pt-2">
                    <Button type="button" onClick={onRetry}>
                        Coba lagi
                    </Button>
                </div>
            ) : null}
        </section>
    );
}

function LoadingSkeleton() {
    return (
        <div role="status" aria-live="polite" className="flex flex-col gap-5">
            <span className="sr-only">Memuat laporan…</span>

            <div
                aria-hidden="true"
                className="animate-pulse rounded-[var(--r-lg)] border border-black/5 bg-white p-6 shadow-card sm:p-8"
            >
                <div className="flex flex-wrap gap-2">
                    <div className="h-6 w-32 rounded-full bg-black/[0.05]" />
                    <div className="h-6 w-24 rounded-full bg-black/[0.05]" />
                </div>
                <div className="mt-4 h-8 w-2/3 max-w-md rounded-full bg-black/[0.07]" />
                <div className="mt-3 h-3.5 w-full rounded-full bg-black/[0.045]" />
                <div className="mt-2 h-3.5 w-4/5 rounded-full bg-black/[0.045]" />
            </div>

            <div
                aria-hidden="true"
                className="animate-pulse rounded-3xl border border-black/5 bg-white p-6 shadow-card"
            >
                <div className="h-4 w-32 rounded-full bg-black/[0.06]" />
                <div className="mt-4 h-9 w-24 rounded-full bg-black/[0.07]" />
            </div>

            <div
                aria-hidden="true"
                className="animate-pulse rounded-3xl border border-black/5 bg-white p-6 shadow-card"
            >
                <div className="h-5 w-44 rounded-full bg-black/[0.07]" />
                <div className="mt-4 grid gap-3 sm:grid-cols-2">
                    <div className="h-24 rounded-2xl bg-black/[0.04]" />
                    <div className="h-24 rounded-2xl bg-black/[0.04]" />
                </div>
            </div>

            <div
                aria-hidden="true"
                className="animate-pulse rounded-3xl border border-black/5 bg-white p-6 shadow-card"
            >
                <div className="h-5 w-40 rounded-full bg-black/[0.07]" />
                <div className="mt-4 flex flex-col gap-2">
                    <div className="h-9 rounded-xl bg-black/[0.04]" />
                    <div className="h-9 rounded-xl bg-black/[0.04]" />
                    <div className="h-9 rounded-xl bg-black/[0.04]" />
                </div>
            </div>
        </div>
    );
}

interface ReportViewProps {
    report: SharedReport;
    meta: SharedReportMeta | null;
    slug: string;
    exporting: SharedReportExportFormat | null;
    exportError: string | null;
    onExport: (format: SharedReportExportFormat) => void;
}

function ReportView({ report, meta, slug, exporting, exportError, onExport }: ReportViewProps) {
    const title = report.title.trim() || meta?.title.trim() || 'Laporan bersama';
    const description = report.description.trim() || meta?.description.trim() || '';
    const slugLabel = report.slug.trim() || meta?.slug.trim() || slug;
    const allowExport = report.settings.allow_export || Boolean(meta?.settings.allow_export);
    const metrics = Object.values(report.metrics ?? {});
    const visibleMetrics = metrics.filter((metric) => metric.total_answers > 0);
    const columns = sharedReportColumns(report);
    const records = report.records ?? [];

    return (
        <div className="animate-fade-up flex flex-col gap-5">
            <header className="flex flex-col gap-3 rounded-[var(--r-lg)] border border-black/5 bg-white p-6 shadow-float sm:p-8">
                <div className="flex flex-wrap items-center gap-2">
                    <Badge tone="primary">Laporan bersama</Badge>
                    <code className="rounded-md bg-black/[0.05] px-2 py-0.5 font-mono text-[11px] text-ink/75">
                        {slugLabel}
                    </code>
                </div>
                <h1 className="font-display text-[28px] leading-tight font-semibold tracking-[-0.03em] break-words text-ink sm:text-[34px]">
                    {title}
                </h1>
                {description !== '' ? (
                    <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-muted">{description}</p>
                ) : null}
            </header>

            <section
                aria-label="Ringkasan laporan"
                className="flex flex-wrap items-center justify-between gap-4 rounded-3xl border border-primary/15 bg-primary/[0.06] p-5 shadow-card sm:p-6"
            >
                <div className="min-w-0">
                    <h2 className="text-[13px] font-medium text-primary">Total responden</h2>
                    <p className="mt-1 text-sm leading-relaxed text-ink/80">
                        Jumlah rekaman yang dapat ditampilkan pada laporan ini.
                    </p>
                </div>
                <p className="font-display text-[34px] leading-none font-semibold tracking-[-0.03em] tabular-nums text-ink">
                    {report.total_submissions}
                </p>
            </section>

            <section
                aria-labelledby="shared-report-metrics-heading"
                className="rounded-3xl border border-black/5 bg-white p-6 shadow-card"
            >
                <div className="mb-4">
                    <h2
                        id="shared-report-metrics-heading"
                        className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink"
                    >
                        Ringkasan jawaban
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Distribusi jawaban dari rekaman yang dapat ditampilkan.
                    </p>
                </div>

                {visibleMetrics.length === 0 ? (
                    <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-sm text-muted">
                        Belum ada jawaban yang dapat dirangkum.
                    </p>
                ) : (
                    <div className="grid gap-3 sm:grid-cols-2">
                        {visibleMetrics.map((metric) => (
                            <MetricCard key={metric.field_id} metric={metric} />
                        ))}
                    </div>
                )}
            </section>

            <section
                aria-labelledby="shared-report-records-heading"
                className="rounded-3xl border border-black/5 bg-white p-6 shadow-card"
            >
                <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                    <div>
                        <h2
                            id="shared-report-records-heading"
                            className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink"
                        >
                            Rekaman jawaban
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Daftar responden yang dapat ditampilkan pada laporan ini.
                        </p>
                    </div>
                    <Badge tone="neutral">{records.length} rekaman</Badge>
                </div>

                {records.length === 0 ? (
                    <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-8 text-center text-sm text-muted">
                        Belum ada responden yang dapat ditampilkan.
                    </p>
                ) : (
                    <div
                        role="region"
                        aria-label="Tabel rekaman laporan"
                        tabIndex={0}
                        className="no-scrollbar overflow-x-auto rounded-2xl border border-black/5 bg-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                    >
                        <table className="w-full min-w-[560px] text-left text-sm">
                            <thead>
                                <tr className="text-xs font-medium text-muted">
                                    <th scope="col" className="px-4 py-2.5 font-medium whitespace-nowrap">
                                        Receipt
                                    </th>
                                    <th scope="col" className="px-4 py-2.5 font-medium whitespace-nowrap">
                                        Tanggal
                                    </th>
                                    {columns.map((column) => (
                                        <th key={column.fieldId} scope="col" className="px-4 py-2.5 font-medium">
                                            <span className="block max-w-[16rem] break-words whitespace-normal">
                                                {column.label}
                                            </span>
                                        </th>
                                    ))}
                                </tr>
                            </thead>
                            <tbody>
                                {records.map((record, index) => (
                                    <RecordRow
                                        key={record.id || `${record.receipt}-${index}`}
                                        record={record}
                                        columns={columns}
                                    />
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </section>

            {allowExport ? (
                <section
                    aria-labelledby="shared-report-export-heading"
                    className="flex flex-col gap-4 rounded-3xl border border-black/5 bg-white p-6 shadow-card"
                >
                    <div>
                        <h2
                            id="shared-report-export-heading"
                            className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink"
                        >
                            Unduh laporan
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Simpan laporan lengkap dalam format CSV, Excel (XLSX), atau PDF.
                        </p>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        {SHARED_REPORT_EXPORT_FORMATS.map((format) => (
                            <Button
                                key={format}
                                type="button"
                                variant={format === 'csv' ? 'primary' : 'secondary'}
                                onClick={() => onExport(format)}
                                disabled={exporting !== null}
                                aria-busy={exporting === format || undefined}
                            >
                                {exporting === format ? 'Menyiapkan…' : `Unduh ${format.toUpperCase()}`}
                            </Button>
                        ))}
                    </div>

                    {exportError !== null ? (
                        <div
                            role="alert"
                            className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                        >
                            {exportError}
                        </div>
                    ) : null}
                </section>
            ) : null}
        </div>
    );
}

function formatPercent(value: number): string {
    const rounded = Math.round(value * 10) / 10;

    return Number.isInteger(rounded) ? String(rounded) : rounded.toFixed(1);
}

function MetricCard({ metric }: { metric: SharedReportFieldMetric }) {
    const label = metric.label.trim() || metric.field_id;
    const optionCounts = sortedOptionCounts(metric);
    const total = metric.total_answers;
    const ratingAverage =
        typeof metric.rating_average === 'number' && Number.isFinite(metric.rating_average)
            ? metric.rating_average
            : null;
    const typeLabel = metric.type.trim() !== '' ? fieldTypeLabel(metric.type) : '';

    return (
        <article className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
            <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                    <h3 className="text-[15px] leading-snug font-semibold break-words text-ink">{label}</h3>
                    <p className="mt-0.5 text-xs text-muted">
                        {typeLabel !== '' ? `${typeLabel} · ` : ''}
                        <span className="tabular-nums">{total}</span> jawaban
                    </p>
                </div>
            </div>

            {optionCounts.length > 0 ? (
                <ul className="flex flex-col gap-2.5">
                    {optionCounts.map(({ option, count }) => {
                        const percent = total > 0 ? Math.min(100, Math.max(0, (count / total) * 100)) : 0;
                        const percentLabel = formatPercent(percent);

                        return (
                            <li key={option} className="flex flex-col gap-1">
                                <div className="flex items-baseline justify-between gap-3 text-xs">
                                    <span className="min-w-0 break-words text-ink">{option}</span>
                                    <span className="shrink-0 whitespace-nowrap tabular-nums text-muted">
                                        <span className="font-semibold text-ink">{count}</span> · {percentLabel}%
                                    </span>
                                </div>
                                <div className="h-2 overflow-hidden rounded-full bg-black/[0.06]" aria-hidden="true">
                                    <div className="h-full rounded-full bg-primary" style={{ width: `${percent}%` }} />
                                </div>
                            </li>
                        );
                    })}
                </ul>
            ) : null}

            {ratingAverage !== null ? (
                <div className="flex items-baseline gap-2">
                    <span className="font-display text-[24px] leading-none font-semibold tracking-[-0.02em] tabular-nums text-ink">
                        {ratingAverage.toFixed(1)}
                    </span>
                    <span className="text-xs text-muted">Rata-rata</span>
                </div>
            ) : null}
        </article>
    );
}

function RecordRow({ record, columns }: { record: SharedReportRecord; columns: SharedReportColumn[] }) {
    const submittedLabel = formatDateTime(record.submitted_at) || record.submitted_at.trim() || '—';

    return (
        <tr className="border-t border-black/5 align-top transition-colors hover:bg-black/[0.02]">
            <td className="px-4 py-3">
                <span className="font-mono text-xs break-all text-ink">{record.receipt.trim() || '—'}</span>
            </td>
            <td className="px-4 py-3 text-xs whitespace-nowrap text-ink/80">
                {record.submitted_at.trim() !== '' ? (
                    <time dateTime={record.submitted_at} title={record.submitted_at}>
                        {submittedLabel}
                    </time>
                ) : (
                    '—'
                )}
            </td>
            {columns.map((column) => {
                const rawValue = record.answers?.[column.fieldId];
                const value = typeof rawValue === 'string' && rawValue.trim() !== '' ? rawValue : '—';

                return (
                    <td
                        key={column.fieldId}
                        className="max-w-[18rem] min-w-[7rem] px-4 py-3 text-[13px] leading-relaxed break-words whitespace-pre-wrap text-ink/90"
                    >
                        {value}
                    </td>
                );
            })}
        </tr>
    );
}

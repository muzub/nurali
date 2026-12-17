import { Head, router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import JobActionDialog from '../../components/operations/JobActionDialog';
import JobFiltersCard from '../../components/operations/JobFiltersCard';
import JobsList from '../../components/operations/JobsList';
import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import {
    countActiveFilters,
    EMPTY_JOB_FILTERS,
    isActiveJob,
    mergeJobPages,
    operationsParams,
    resolveListHttpException,
    sanitizedOperationsParams,
    type JobAction,
} from '../../lib/operationJobs';
import type { JobFilters, JobItem, JobPage, OperationsIndexProps } from '../../types';

const EMPTY_JOB_PAGE: JobPage = { items: [], next_cursor: null, sheets_jobs_available: false };

function normalizeCursor(value: string | null | undefined): string | null {
    if (typeof value !== 'string') {
        return null;
    }

    const trimmed = value.trim();

    return trimmed === '' ? null : trimmed;
}

export default function Index({ jobs, filters, error }: OperationsIndexProps) {
    const jobsPage = jobs ?? EMPTY_JOB_PAGE;
    const safeFilters = filters ?? EMPTY_JOB_FILTERS;
    const errorMessage = typeof error === 'string' ? error.trim() : '';
    const hasError = errorMessage !== '';

    const [items, setItems] = useState<JobItem[]>(() => (Array.isArray(jobsPage.items) ? jobsPage.items : []));
    const [nextCursor, setNextCursor] = useState<string | null>(() => normalizeCursor(jobsPage.next_cursor));
    const [navigating, setNavigating] = useState(false);
    const [refreshing, setRefreshing] = useState(false);
    const [loadingMore, setLoadingMore] = useState(false);
    const [loadMoreError, setLoadMoreError] = useState<string | null>(null);
    const [pendingAction, setPendingAction] = useState<{ item: JobItem; action: JobAction } | null>(null);
    // Set right before a cursor request so the next `jobs` prop is appended instead of replacing the list.
    const appendRequestRef = useRef(false);

    useEffect(() => {
        const offStart = router.on('start', () => setNavigating(true));
        const offFinish = router.on('finish', () => setNavigating(false));
        const handlePopState = () => {
            appendRequestRef.current = false;
        };

        window.addEventListener('popstate', handlePopState);

        return () => {
            offStart();
            offFinish();
            window.removeEventListener('popstate', handlePopState);
        };
    }, []);

    // Every fresh `jobs` prop (filters, refresh, post-action redirect, history) replaces the
    // local list; only a load-more response flagged above is merged into what is already shown.
    useEffect(() => {
        const pageItems = Array.isArray(jobsPage.items) ? jobsPage.items : [];
        const append = appendRequestRef.current;
        appendRequestRef.current = false;

        setItems((previous) => (append ? mergeJobPages(previous, pageItems) : pageItems));
        setNextCursor(normalizeCursor(jobsPage.next_cursor));
        setLoadMoreError(null);
    }, [jobsPage]);

    const activeFilterCount = countActiveFilters(safeFilters);
    const hasActiveFilters = activeFilterCount > 0;
    const runningCount = items.filter(isActiveJob).length;

    function applyFilters(overrides: Partial<Pick<JobFilters, 'kind' | 'status'>>) {
        appendRequestRef.current = false;
        setLoadMoreError(null);

        // Server-echoed filters (including non-UI ones) are preserved; `cursor` is never sent.
        router.get('/operations', operationsParams(safeFilters, overrides), {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    function resetFilters() {
        appendRequestRef.current = false;
        setLoadMoreError(null);

        router.get('/operations', {}, { preserveState: true, preserveScroll: true, replace: true });
    }

    function reload() {
        if (refreshing) {
            return;
        }

        appendRequestRef.current = false;
        setLoadMoreError(null);

        // In the error state, retry with only the filter values the backend accepts so an invalid
        // query parameter cannot trap the page in a failure loop.
        const params = hasError ? sanitizedOperationsParams(safeFilters) : operationsParams(safeFilters);

        router.get('/operations', params, {
            preserveState: true,
            preserveScroll: true,
            replace: true,
            onStart: () => setRefreshing(true),
            onFinish: () => setRefreshing(false),
        });
    }

    function loadMore() {
        if (nextCursor === null || loadingMore || navigating) {
            return;
        }

        appendRequestRef.current = true;
        setLoadMoreError(null);
        setLoadingMore(true);

        router.get(
            '/operations',
            { ...operationsParams(safeFilters), cursor: nextCursor },
            {
                preserveState: true,
                preserveScroll: true,
                replace: true,
                // Keep the address bar filter-only so refresh and browser history never reopen a cursor page.
                preserveUrl: true,
                onHttpException: (response) => {
                    appendRequestRef.current = false;
                    setLoadMoreError(
                        resolveListHttpException(
                            response,
                            'Gagal memuat job berikutnya. Coba lagi beberapa saat lagi.',
                        ),
                    );

                    return false;
                },
                onNetworkError: () => {
                    appendRequestRef.current = false;
                    setLoadMoreError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');

                    return false;
                },
                onFinish: () => setLoadingMore(false),
            },
        );
    }

    function openActionDialog(item: JobItem, action: JobAction) {
        // No list request may stay flagged as "append" while the confirmation modal is open.
        appendRequestRef.current = false;
        setPendingAction({ item, action });
    }

    function closeActionDialog() {
        appendRequestRef.current = false;
        setPendingAction(null);
    }

    return (
        <>
            <Head title="Operations · Nuralink" />

            <WorkspaceLayout
                title="Operations"
                description="Pantau job ekspor dan pengiriman email workspace: status, langkah yang selesai, percobaan, dan tindakan lanjutan."
                actions={
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={reload}
                        disabled={refreshing}
                        aria-busy={refreshing || undefined}
                    >
                        {refreshing ? 'Memuat…' : 'Muat ulang'}
                    </Button>
                }
            >
                {hasError ? (
                    <>
                        <div
                            role="alert"
                            className="flex flex-col gap-3 rounded-2xl border border-rose-200/70 bg-rose-50 px-4 py-3.5 text-[13px] text-rose-700 sm:flex-row sm:items-center sm:justify-between sm:gap-4"
                        >
                            <div className="flex items-start gap-2.5">
                                <svg
                                    aria-hidden="true"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="1.8"
                                    strokeLinecap="round"
                                    className="mt-0.5 h-[18px] w-[18px] shrink-0"
                                >
                                    <circle cx="12" cy="12" r="8.5" />
                                    <path d="M12 7.75v4.75" />
                                    <path d="M12 15.8h.01" strokeWidth="2.4" />
                                </svg>
                                <p className="leading-relaxed">
                                    <span className="font-semibold text-rose-800">Daftar job belum dapat dimuat.</span>{' '}
                                    {errorMessage}
                                </p>
                            </div>
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={reload}
                                disabled={refreshing}
                                className="w-fit"
                            >
                                {refreshing ? 'Memuat…' : 'Coba lagi'}
                            </Button>
                        </div>

                        <EmptyState
                            title="Belum ada job untuk ditampilkan"
                            description={
                                hasActiveFilters
                                    ? 'Filter yang dipakai mungkin tidak valid atau daftar job sedang tidak dapat dibaca. Pilih Coba lagi untuk mencoba ulang dengan filter yang sudah dirapikan, atau reset filter untuk melihat semua job.'
                                    : 'Job ekspor dan email yang dijalankan di workspace ini akan muncul di sini setelah halaman berhasil dimuat ulang.'
                            }
                            action={
                                hasActiveFilters ? (
                                    <Button type="button" variant="secondary" size="sm" onClick={resetFilters}>
                                        Reset filter
                                    </Button>
                                ) : undefined
                            }
                        />
                    </>
                ) : (
                    <>
                        <section
                            aria-label="Tentang pusat job"
                            className="surface-inset flex flex-col gap-3 p-4 text-[13px] leading-relaxed text-muted sm:flex-row sm:items-start sm:gap-4 sm:p-5"
                        >
                            <span
                                aria-hidden="true"
                                className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-primary/10 text-primary ring-1 ring-primary/10"
                            >
                                <svg
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="1.8"
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    className="h-[18px] w-[18px]"
                                >
                                    <circle cx="12" cy="12" r="8.5" />
                                    <path d="M12 11v5" />
                                    <path d="M12 7.8h.01" strokeWidth="2.2" />
                                </svg>
                            </span>
                            <div className="min-w-0 flex-1">
                                <h2 className="text-[13px] leading-5 font-semibold text-ink">
                                    Cara membaca daftar job
                                </h2>
                                <p className="mt-0.5">
                                    Setiap baris mewakili satu job ekspor atau pengiriman email. Kolom Langkah
                                    menunjukkan progres (selesai/total), dan Kode error hanya terisi bila job gagal.
                                </p>
                                <ul className="mt-2 flex flex-col gap-1.5">
                                    <li className="flex items-start gap-2">
                                        <span
                                            aria-hidden="true"
                                            className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted/70"
                                        />
                                        <span>
                                            <span className="font-medium text-ink/80">Coba lagi</span> menjadwalkan
                                            ulang job yang gagal;{' '}
                                            <span className="font-medium text-ink/80">Batalkan</span> menghentikan job
                                            yang belum selesai. Tindakan hanya muncul bila peran Anda diizinkan.
                                        </span>
                                    </li>
                                    <li className="flex items-start gap-2">
                                        <span
                                            aria-hidden="true"
                                            className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-muted/70"
                                        />
                                        <span>
                                            Detail sensitif tidak ditampilkan di halaman ini: alamat penerima, subjek,
                                            isi email, dan pesan kesalahan mentah tidak pernah dimuat.
                                        </span>
                                    </li>
                                </ul>
                            </div>
                        </section>

                        <JobFiltersCard
                            filters={safeFilters}
                            loadedCount={items.length}
                            runningCount={runningCount}
                            activeFilterCount={activeFilterCount}
                            onChange={applyFilters}
                            onReset={resetFilters}
                        />

                        <section aria-label="Daftar job" className="card-surface flex flex-col gap-4 p-5 sm:p-6">
                            <div className="flex flex-wrap items-start justify-between gap-3">
                                <div className="min-w-0">
                                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                        Daftar job
                                    </h2>
                                    <p className="mt-1 text-xs leading-relaxed text-muted">
                                        Job terbaru tampil lebih dulu. Muat ulang halaman untuk melihat status terbaru.
                                    </p>
                                </div>
                                <p role="status" className="sr-only">
                                    {`${items.length} job ditampilkan${runningCount > 0 ? `, ${runningCount} sedang berjalan` : ''}.`}
                                </p>
                            </div>

                            {items.length === 0 ? (
                                <EmptyState
                                    title={hasActiveFilters ? 'Tidak ada job yang cocok' : 'Belum ada job'}
                                    description={
                                        hasActiveFilters
                                            ? 'Tidak ada job ekspor atau email yang cocok dengan filter saat ini. Reset filter untuk melihat semua job.'
                                            : 'Job ekspor dan pengiriman email yang dijalankan di workspace ini akan muncul di sini beserta status dan langkahnya.'
                                    }
                                    action={
                                        hasActiveFilters ? (
                                            <Button type="button" variant="secondary" size="sm" onClick={resetFilters}>
                                                Reset filter
                                            </Button>
                                        ) : undefined
                                    }
                                />
                            ) : (
                                <div
                                    aria-busy={navigating || loadingMore || undefined}
                                    className={`flex flex-col gap-4 transition-opacity duration-200 ${
                                        navigating ? 'opacity-60' : 'opacity-100'
                                    }`}
                                >
                                    <JobsList items={items} onAction={openActionDialog} />

                                    {loadMoreError !== null ? (
                                        <div
                                            role="alert"
                                            className="flex items-start gap-2.5 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                                        >
                                            <svg
                                                aria-hidden="true"
                                                viewBox="0 0 24 24"
                                                fill="none"
                                                stroke="currentColor"
                                                strokeWidth="1.8"
                                                strokeLinecap="round"
                                                className="mt-0.5 h-4 w-4 shrink-0"
                                            >
                                                <circle cx="12" cy="12" r="8.5" />
                                                <path d="M12 7.75v4.75" />
                                                <path d="M12 15.8h.01" strokeWidth="2.4" />
                                            </svg>
                                            <p>{loadMoreError}</p>
                                        </div>
                                    ) : null}

                                    {nextCursor !== null ? (
                                        <div className="flex justify-center border-t border-black/5 pt-4">
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                size="md"
                                                onClick={loadMore}
                                                disabled={loadingMore || navigating}
                                                aria-busy={loadingMore || undefined}
                                                className="w-full sm:w-auto"
                                            >
                                                {loadingMore ? 'Memuat…' : 'Muat lebih banyak'}
                                            </Button>
                                        </div>
                                    ) : null}
                                </div>
                            )}
                        </section>
                    </>
                )}
            </WorkspaceLayout>

            {pendingAction !== null ? (
                <JobActionDialog
                    key={`${pendingAction.item.kind}:${pendingAction.item.id}:${pendingAction.action}`}
                    item={pendingAction.item}
                    action={pendingAction.action}
                    onClose={closeActionDialog}
                />
            ) : null}
        </>
    );
}

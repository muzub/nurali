import { Head, router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import PurgeItemDialog from '../../components/trash/PurgeItemDialog';
import RestoreItemDialog from '../../components/trash/RestoreItemDialog';
import TrashFiltersCard from '../../components/trash/TrashFiltersCard';
import TrashItemsList from '../../components/trash/TrashItemsList';
import TrashPolicyCard from '../../components/trash/TrashPolicyCard';
import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import {
    NETWORK_ERROR_MESSAGE,
    countActiveRecycleFilters,
    formatCount,
    mergeRecycleItems,
    normalizeRecycleFilters,
    normalizeTrashPolicy,
    recycleBinParams,
    resolveTrashListHttpException,
    sanitizedRecycleBinParams,
    type RecycleFilters,
} from '../../lib/recycleBin';
import type { RecycleBinIndexProps, RecycleItem, RecycleProject } from '../../types';

type PendingAction = { kind: 'restore' | 'purge'; item: RecycleItem } | null;

const LOAD_MORE_FALLBACK = 'Gagal memuat item berikutnya. Coba lagi beberapa saat lagi.';

function normalizeCursor(value: string | null | undefined): string | null {
    if (typeof value !== 'string') {
        return null;
    }

    const trimmed = value.trim();

    return trimmed === '' ? null : trimmed;
}

function normalizeProjects(projects: RecycleProject[] | null | undefined): RecycleProject[] {
    if (!Array.isArray(projects)) {
        return [];
    }

    return projects.filter(
        (project): project is RecycleProject =>
            typeof project === 'object' &&
            project !== null &&
            typeof project.id === 'string' &&
            typeof project.name === 'string',
    );
}

export default function Index({
    items: itemsProp,
    next_cursor: nextCursorProp,
    policy,
    can_manage_policy: canManagePolicy,
    total_count: totalCount,
    filters,
    projects,
    error,
}: RecycleBinIndexProps) {
    const safeFilters = normalizeRecycleFilters(filters);
    const safePolicy = normalizeTrashPolicy(policy);
    const safeProjects = normalizeProjects(projects);
    const errorMessage = typeof error === 'string' ? error.trim() : '';
    const hasError = errorMessage !== '';

    const [items, setItems] = useState<RecycleItem[]>(() => (Array.isArray(itemsProp) ? itemsProp : []));
    const [nextCursor, setNextCursor] = useState<string | null>(() => normalizeCursor(nextCursorProp));
    const [navigating, setNavigating] = useState(false);
    const [refreshing, setRefreshing] = useState(false);
    const [loadingMore, setLoadingMore] = useState(false);
    const [loadMoreError, setLoadMoreError] = useState<string | null>(null);
    const [pending, setPending] = useState<PendingAction>(null);
    // Set right before a cursor request so the next `items` prop is appended instead of replacing the list.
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

    // Every fresh `items` prop (filters, refresh, post-action redirect, history) replaces the local
    // list; only a load-more response flagged above is merged into what is already shown.
    useEffect(() => {
        const pageItems = Array.isArray(itemsProp) ? itemsProp : [];
        const append = appendRequestRef.current;
        appendRequestRef.current = false;

        setItems((previous) => (append ? mergeRecycleItems(previous, pageItems) : pageItems));
        setNextCursor(normalizeCursor(nextCursorProp));
        setLoadMoreError(null);
    }, [itemsProp, nextCursorProp]);

    const activeFilterCount = countActiveRecycleFilters(safeFilters);
    const hasActiveFilters = activeFilterCount > 0;

    function applyFilters(overrides: Partial<RecycleFilters>) {
        appendRequestRef.current = false;
        setLoadMoreError(null);

        router.get('/recycle-bin', recycleBinParams(safeFilters, overrides), {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }

    function resetFilters() {
        appendRequestRef.current = false;
        setLoadMoreError(null);

        router.get('/recycle-bin', {}, { preserveState: true, preserveScroll: true, replace: true });
    }

    function reload() {
        if (refreshing) {
            return;
        }

        appendRequestRef.current = false;
        setLoadMoreError(null);

        // In the error state, retry with only the filter values the backend accepts so an invalid
        // query parameter cannot trap the page in a failure loop.
        const params = hasError ? sanitizedRecycleBinParams(safeFilters) : recycleBinParams(safeFilters);

        router.get('/recycle-bin', params, {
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
            '/recycle-bin',
            { ...recycleBinParams(safeFilters), cursor: nextCursor },
            {
                preserveState: true,
                preserveScroll: true,
                replace: true,
                // Keep the address bar filter-only so refresh and browser history never reopen a cursor page.
                preserveUrl: true,
                onHttpException: (response) => {
                    appendRequestRef.current = false;
                    setLoadMoreError(resolveTrashListHttpException(response, LOAD_MORE_FALLBACK));

                    return false;
                },
                onNetworkError: () => {
                    appendRequestRef.current = false;
                    setLoadMoreError(NETWORK_ERROR_MESSAGE);

                    return false;
                },
                onFinish: () => setLoadingMore(false),
            },
        );
    }

    function openRestore(item: RecycleItem) {
        // No list request may stay flagged as "append" while a confirmation dialog is open.
        appendRequestRef.current = false;
        setPending({ kind: 'restore', item });
    }

    function openPurge(item: RecycleItem) {
        appendRequestRef.current = false;
        setPending({ kind: 'purge', item });
    }

    function closeDialog() {
        appendRequestRef.current = false;
        setPending(null);
    }

    return (
        <>
            <Head title="Recycle Bin · Nuralink" />

            <WorkspaceLayout
                title="Recycle Bin"
                description="Item terhapus dapat dipulihkan atau dihapus permanen sesuai kebijakan retensi workspace."
                actions={
                    <span className="chip" title="Total item terhapus di recycle bin">
                        <span>Total item</span>
                        <span className="text-[13px] font-semibold text-ink tabular-nums">
                            {formatCount(totalCount)}
                        </span>
                    </span>
                }
            >
                {hasError ? (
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
                                <span className="font-semibold text-rose-800">Recycle bin belum dapat dimuat.</span>{' '}
                                {errorMessage}
                            </p>
                        </div>
                        <div className="flex shrink-0 flex-wrap items-center gap-2">
                            {hasActiveFilters ? (
                                <Button
                                    type="button"
                                    variant="secondary"
                                    size="sm"
                                    onClick={resetFilters}
                                    className="w-fit"
                                >
                                    Reset filter
                                </Button>
                            ) : null}
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={reload}
                                disabled={refreshing}
                                aria-busy={refreshing || undefined}
                                className="w-fit"
                            >
                                {refreshing ? 'Memuat…' : 'Coba lagi'}
                            </Button>
                        </div>
                    </div>
                ) : null}

                <TrashFiltersCard
                    filters={safeFilters}
                    projects={safeProjects}
                    loadedCount={items.length}
                    activeFilterCount={activeFilterCount}
                    onChange={applyFilters}
                    onReset={resetFilters}
                />

                <TrashPolicyCard policy={safePolicy} canManage={Boolean(canManagePolicy)} />

                <section aria-label="Daftar item terhapus" className="card-surface flex flex-col gap-4 p-5 sm:p-6">
                    <div className="flex flex-wrap items-start justify-between gap-3">
                        <div className="min-w-0">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Item terhapus
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Item yang paling baru dihapus tampil lebih dulu. Pulihkan untuk mengembalikan item
                                sebagai Inactive, atau hapus permanen bila Anda memiliki izinnya.
                            </p>
                        </div>
                        <p role="status" className="sr-only">
                            {`${items.length} item ditampilkan.`}
                        </p>
                    </div>

                    {hasError ? (
                        <EmptyState
                            title="Daftar item belum dapat dimuat"
                            description="Filter yang dipakai mungkin tidak valid atau daftar item sedang tidak dapat dibaca. Pilih Coba lagi untuk mencoba ulang dengan filter yang sudah dirapikan, atau reset filter untuk melihat semua item."
                        />
                    ) : items.length === 0 ? (
                        <EmptyState
                            title={hasActiveFilters ? 'Tidak ada item untuk filter ini.' : 'Recycle bin kosong.'}
                            description={
                                hasActiveFilters
                                    ? 'Tidak ada item terhapus yang cocok dengan filter saat ini. Reset filter untuk melihat semua item.'
                                    : 'Item yang dihapus dari modul workspace akan muncul di sini dan dapat dipulihkan selama belum dihapus permanen.'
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
                            <TrashItemsList items={items} onRestore={openRestore} onPurge={openPurge} />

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
            </WorkspaceLayout>

            {pending !== null && pending.kind === 'restore' ? (
                <RestoreItemDialog
                    key={`restore:${pending.item.origin_module}:${pending.item.id}`}
                    item={pending.item}
                    onClose={closeDialog}
                />
            ) : null}

            {pending !== null && pending.kind === 'purge' ? (
                <PurgeItemDialog
                    key={`purge:${pending.item.origin_module}:${pending.item.id}`}
                    item={pending.item}
                    onClose={closeDialog}
                />
            ) : null}
        </>
    );
}

import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import ResponseDashboardPanel from '../../components/responses/ResponseDashboardPanel';
import ResponseDetail from '../../components/responses/ResponseDetail';
import ResponsesList from '../../components/responses/ResponsesList';
import { buttonClasses } from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import { FieldShell } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { hasPermission } from '../../lib/access';
import type { ResponsesIndexProps, SharedPageProps } from '../../types';

const selectClasses = 'select-field h-11';

export default function Index({
    pages,
    selected_page_id,
    submissions,
    pagination,
    selected,
    abilities,
    clarifications = [],
    clarification_stage_tags = [],
    clarification_can_create = false,
    discussion = null,
    discussion_mentions = [],
    notes = null,
    review_state = null,
}: ResponsesIndexProps) {
    const inertiaPage = usePage<SharedPageProps>();
    const canCheckin = hasPermission(inertiaPage.props.auth?.user ?? null, 'checkin');
    const selectedPage = pages.find((page) => page.id === selected_page_id) ?? null;
    const missingSelectedPage = selected_page_id !== null && selectedPage === null;
    const [activeTab, setActiveTab] = useState<'list' | 'dashboard'>('list');

    useEffect(() => {
        setActiveTab('list');
    }, [selected_page_id]);

    function handlePageChange(value: string) {
        if (value === '') {
            router.get('/responses', {}, { preserveState: true });
            return;
        }

        router.get('/responses', { page: value }, { preserveState: true });
    }

    return (
        <>
            <Head title="Responses · Nuralink" />

            <WorkspaceLayout
                title="Responses"
                description="Tinjau jawaban formulir yang masuk, periksa detail respons, kelola tahap review, dan buka dashboard kustom per halaman."
                actions={
                    canCheckin ? (
                        <Link href="/check-in" className={buttonClasses('secondary', 'sm')}>
                            Buka Check-in
                        </Link>
                    ) : undefined
                }
            >
                <section aria-label="Filter halaman" className="card-surface p-5 sm:p-6">
                    <div className="grid gap-3 sm:grid-cols-[minmax(0,340px)_minmax(0,1fr)] sm:items-end">
                        <FieldShell
                            id="responses-page-filter"
                            label="Halaman"
                            hint="Pilih halaman formulir untuk melihat daftar respons."
                        >
                            <select
                                id="responses-page-filter"
                                value={selected_page_id ?? ''}
                                onChange={(event) => handlePageChange(event.target.value)}
                                className={selectClasses}
                            >
                                <option value="">Pilih halaman…</option>
                                {missingSelectedPage && selected_page_id ? (
                                    <option value={selected_page_id}>{selected_page_id}</option>
                                ) : null}
                                {pages.map((page) => (
                                    <option key={page.id} value={page.id}>
                                        {page.title.trim() || page.slug || 'Tanpa judul'}
                                        {page.status === 'Published' ? '' : ` · ${page.status}`}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>

                        {selectedPage ? (
                            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 surface-inset px-3 py-2.5 text-xs text-muted sm:justify-between">
                                <span className="min-w-0">
                                    <span className="font-semibold text-ink/70">Halaman:</span>{' '}
                                    <span className="text-ink">
                                        {selectedPage.title.trim() || selectedPage.slug || 'Tanpa judul'}
                                    </span>{' '}
                                    <code className="font-mono text-[11px] text-ink/70">/p/{selectedPage.slug}</code>
                                </span>
                                <span>
                                    <span className="font-semibold text-ink/70">Total:</span> {pagination.total} respons
                                </span>
                            </div>
                        ) : null}
                    </div>
                </section>

                {selected_page_id ? (
                    <div className="flex flex-wrap items-center gap-2" role="tablist" aria-label="Tampilan respons">
                        <button
                            type="button"
                            role="tab"
                            aria-selected={activeTab === 'list'}
                            onClick={() => setActiveTab('list')}
                            className={buttonClasses(activeTab === 'list' ? 'primary' : 'secondary', 'sm')}
                        >
                            Daftar respons
                        </button>
                        <button
                            type="button"
                            role="tab"
                            aria-selected={activeTab === 'dashboard'}
                            onClick={() => setActiveTab('dashboard')}
                            className={buttonClasses(activeTab === 'dashboard' ? 'primary' : 'secondary', 'sm')}
                        >
                            Dashboard
                        </button>
                    </div>
                ) : null}

                {!selected_page_id ? (
                    <EmptyState
                        title="Pilih halaman"
                        description="Pilih halaman formulir terlebih dahulu untuk melihat daftar respons yang masuk."
                    />
                ) : activeTab === 'dashboard' ? (
                    <div role="tabpanel" aria-label="Dashboard kustom halaman">
                        <ResponseDashboardPanel
                            key={selected_page_id}
                            pageId={selected_page_id}
                            pageTitle={selectedPage?.title.trim() || selectedPage?.slug || 'Halaman'}
                        />
                    </div>
                ) : submissions.length === 0 ? (
                    <EmptyState
                        title="Belum ada respons"
                        description="Halaman ini belum memiliki respons yang masuk, atau semua respons tidak dapat ditampilkan untuk peran Anda."
                    />
                ) : selected ? (
                    <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,420px)]">
                        <div className="min-w-0">
                            <ResponsesList
                                selectedPageId={selected_page_id}
                                submissions={submissions}
                                pagination={pagination}
                                selectedSubmissionId={selected.id}
                            />
                        </div>
                        <aside className="min-w-0 lg:sticky lg:top-24">
                            <ResponseDetail
                                key={selected.id}
                                submission={selected}
                                abilities={abilities}
                                assetId={selected_page_id ?? selected.asset_id}
                                pageTitle={selectedPage?.title}
                                clarifications={clarifications}
                                clarificationStageTags={clarification_stage_tags}
                                clarificationCanCreate={clarification_can_create}
                                discussion={discussion}
                                discussionMentions={discussion_mentions}
                                notes={notes ?? null}
                                reviewState={review_state ?? null}
                            />
                        </aside>
                    </div>
                ) : (
                    <ResponsesList
                        selectedPageId={selected_page_id}
                        submissions={submissions}
                        pagination={pagination}
                        selectedSubmissionId={null}
                    />
                )}
            </WorkspaceLayout>
        </>
    );
}

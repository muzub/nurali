import { Head, router } from '@inertiajs/react';

import ResponseDetail from '../../components/responses/ResponseDetail';
import ResponsesList from '../../components/responses/ResponsesList';
import EmptyState from '../../components/ui/EmptyState';
import { FieldShell } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import type { ResponsesIndexProps } from '../../types';

const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas disabled:text-muted';

export default function Index({
    pages,
    selected_page_id,
    submissions,
    pagination,
    selected,
    abilities,
}: ResponsesIndexProps) {
    const selectedPage = pages.find((page) => page.id === selected_page_id) ?? null;
    const missingSelectedPage = selected_page_id !== null && selectedPage === null;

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
                description="Tinjau jawaban formulir yang masuk, periksa detail respons, dan kelola tahap review."
            >
                <section
                    aria-label="Filter halaman"
                    className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
                >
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
                            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 rounded-xl border border-line/70 bg-canvas/50 px-3 py-2.5 text-xs text-muted sm:justify-between">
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

                {!selected_page_id ? (
                    <EmptyState
                        title="Pilih halaman"
                        description="Pilih halaman formulir terlebih dahulu untuk melihat daftar respons yang masuk."
                    />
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

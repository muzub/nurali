import { Head, router } from '@inertiajs/react';

import PageStatusBadge from '../../components/pages/PageStatusBadge';
import ExportCreatePanel from '../../components/reports/ExportCreatePanel';
import ExportJobsList from '../../components/reports/ExportJobsList';
import ReportAccessNotes from '../../components/reports/ReportAccessNotes';
import EmptyState from '../../components/ui/EmptyState';
import { FieldShell } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import type { ExportJob, ReportsIndexProps } from '../../types';

const selectClasses = 'select-field h-11';

function normalizeStatus(status: string): string {
    return (status || '').trim().toLowerCase();
}

function latestJob(jobs: ExportJob[]): ExportJob | null {
    return jobs.reduce<ExportJob | null>((latest, job) => {
        if (latest === null) {
            return job;
        }

        const currentTime = new Date(job.created_at).getTime();
        const latestTime = new Date(latest.created_at).getTime();

        if (Number.isNaN(currentTime)) {
            return latest;
        }

        if (Number.isNaN(latestTime) || currentTime > latestTime) {
            return job;
        }

        return latest;
    }, null);
}

export default function Index({ pages, selected_page_id, jobs, abilities }: ReportsIndexProps) {
    const pageOptions = pages.filter((page) => !page.type || page.type === 'page');
    const hasPages = pageOptions.length > 0;
    const hasSelection = typeof selected_page_id === 'string' && selected_page_id.trim() !== '';
    const selectedPage = hasSelection ? (pageOptions.find((page) => page.id === selected_page_id) ?? null) : null;
    const missingSelectedPage = hasSelection && selectedPage === null;
    const completedCount = jobs.filter((job) => normalizeStatus(job.status) === 'completed').length;
    const lastJob = latestJob(jobs);

    function handlePageChange(value: string) {
        if (value === '') {
            router.get('/reports', {}, { preserveState: true });
            return;
        }

        router.get('/reports', { page: value }, { preserveState: true });
    }

    return (
        <>
            <Head title="Reports · Nuralink" />

            <WorkspaceLayout
                title="Reports"
                description="Buat dan unduh ekspor tanggapan halaman dalam format CSV, Excel, PDF, atau arsip ZIP."
            >
                <section
                    aria-label="Filter halaman"
                    className="rounded-3xl border border-black/5 bg-white p-6 shadow-card"
                >
                    <div className="grid gap-3 sm:grid-cols-[minmax(0,340px)_minmax(0,1fr)] sm:items-end">
                        <FieldShell
                            id="reports-page-filter"
                            label="Halaman"
                            hint="Pilih halaman formulir untuk membuat dan melihat riwayat export."
                        >
                            <select
                                id="reports-page-filter"
                                value={hasSelection ? (selected_page_id ?? '') : ''}
                                onChange={(event) => handlePageChange(event.target.value)}
                                className={selectClasses}
                                disabled={!hasPages && !hasSelection}
                            >
                                <option value="">{hasPages ? 'Pilih halaman…' : 'Belum ada halaman'}</option>
                                {missingSelectedPage && selected_page_id ? (
                                    <option value={selected_page_id}>{selected_page_id}</option>
                                ) : null}
                                {pageOptions.map((page) => (
                                    <option key={page.id} value={page.id}>
                                        {page.title.trim() || page.slug || 'Tanpa judul'}
                                        {page.status === 'Published' ? '' : ` · ${page.status}`}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>

                        {selectedPage ? (
                            <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs text-muted sm:justify-between">
                                <span className="min-w-0">
                                    <span className="font-semibold text-ink/70">Halaman:</span>{' '}
                                    <span className="text-ink">
                                        {selectedPage.title.trim() || selectedPage.slug || 'Tanpa judul'}
                                    </span>{' '}
                                    <code className="font-mono text-[11px] text-ink/70">/p/{selectedPage.slug}</code>
                                </span>
                                <span className="flex shrink-0 items-center gap-2">
                                    <PageStatusBadge status={selectedPage.status} />
                                    <span>{jobs.length} export</span>
                                </span>
                            </div>
                        ) : missingSelectedPage ? (
                            <p className="rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs leading-relaxed text-muted">
                                Halaman terpilih tidak ditemukan di daftar halaman yang dapat diakses; menampilkan
                                riwayat berdasarkan ID halaman.
                            </p>
                        ) : null}
                    </div>
                </section>

                <ReportAccessNotes abilities={abilities} />

                {!hasSelection ? (
                    hasPages ? (
                        <EmptyState
                            title="Pilih halaman"
                            description="Pilih halaman formulir terlebih dahulu untuk membuat export dan melihat riwayat export halaman."
                        />
                    ) : (
                        <EmptyState
                            title="Belum ada halaman"
                            description="Belum ada halaman formulir di workspace ini yang dapat dipilih untuk diekspor."
                        />
                    )
                ) : (
                    <>
                        <div className="flex flex-wrap items-center gap-2">
                            <SummaryStat label="Total job" value={jobs.length} />
                            <SummaryStat label="Completed" value={completedCount} />
                            <SummaryStat label="Baris terakhir" value={lastJob ? lastJob.row_count : '—'} />
                        </div>

                        <div
                            className={`grid items-start gap-6 ${
                                abilities.export ? 'lg:grid-cols-[minmax(0,1fr)_minmax(0,380px)]' : 'grid-cols-1'
                            }`}
                        >
                            <div className={`min-w-0 ${abilities.export ? 'order-2 lg:order-1' : ''}`}>
                                <ExportJobsList jobs={jobs} />
                            </div>

                            {abilities.export ? (
                                <aside className="order-1 min-w-0 lg:sticky lg:top-24 lg:order-2">
                                    <ExportCreatePanel key={selected_page_id ?? ''} assetId={selected_page_id ?? ''} />
                                </aside>
                            ) : null}
                        </div>
                    </>
                )}
            </WorkspaceLayout>
        </>
    );
}

function SummaryStat({ label, value }: { label: string; value: number | string }) {
    return (
        <div className="chip">
            <span className="text-muted">{label}</span>
            <span className="text-[13px] font-semibold text-ink">{value}</span>
        </div>
    );
}

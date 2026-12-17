import { Head, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import ActivityChart from '../../components/analytics/ActivityChart';
import AnalyticsFilterBar from '../../components/analytics/AnalyticsFilterBar';
import OverviewCards from '../../components/analytics/OverviewCards';
import PageSummaryList from '../../components/analytics/PageSummaryList';
import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import {
    buildAnalyticsParams,
    DEFAULT_TIMEZONE,
    formatAnalyticsTimestamp,
    normalizePeriodDays,
} from '../../lib/analytics';
import type { AnalyticsFilters, AnalyticsIndexProps } from '../../types';

type FilterOverrides = Partial<Pick<AnalyticsFilters, 'project_id' | 'days' | 'timezone'>>;

export default function Index({ overview, projects, filters, page_summaries, error }: AnalyticsIndexProps) {
    const [loading, setLoading] = useState(false);
    const errorMessage = typeof error === 'string' ? error.trim() : '';
    const hasError = errorMessage !== '';
    const projectList = projects ?? [];
    const pageSummaries = page_summaries ?? [];
    const currentTimezone = filters.timezone.trim() || DEFAULT_TIMEZONE;
    const activeDays = normalizePeriodDays(filters.days);
    const dataAsOf = formatAnalyticsTimestamp(overview.data_as_of, currentTimezone);
    const selectedProject = projectList.find((project) => project.id === filters.project_id) ?? null;
    const projectLabel = selectedProject ? selectedProject.name.trim() || 'Tanpa nama' : 'Semua proyek';

    useEffect(() => {
        const offStart = router.on('start', () => setLoading(true));
        const offFinish = router.on('finish', () => setLoading(false));

        return () => {
            offStart();
            offFinish();
        };
    }, []);

    function handleFilterChange(overrides: FilterOverrides) {
        const params = buildAnalyticsParams(
            { project_id: filters.project_id, days: activeDays, timezone: filters.timezone },
            overrides,
        );

        router.get('/analytics', params, { preserveState: true, preserveScroll: true, replace: true });
    }

    function handleRetry() {
        // The server echoes normalized filters alongside an error, so re-requesting with
        // them recovers from invalid query params as well as transient failures.
        const params = buildAnalyticsParams({
            project_id: filters.project_id,
            days: activeDays,
            timezone: filters.timezone,
        });

        router.get('/analytics', params, { preserveState: true, preserveScroll: true, replace: true });
    }

    return (
        <>
            <Head title="Analytics · Nuralink" />

            <WorkspaceLayout
                title="Analytics"
                description="Pantau tren respons, klik tautan, dan halaman paling aktif. Insights dihitung langsung dari respons workspace dan tidak menyertakan data sample."
                actions={
                    !hasError && dataAsOf !== '' ? (
                        <span className="chip">
                            <span>Data per</span>
                            <span className="text-[13px] font-semibold text-ink tabular-nums">{dataAsOf}</span>
                        </span>
                    ) : undefined
                }
            >
                <AnalyticsFilterBar
                    filters={{ project_id: filters.project_id, days: activeDays, timezone: currentTimezone }}
                    projects={projectList}
                    onChange={handleFilterChange}
                />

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
                                    <span className="font-semibold text-rose-800">Insights belum dapat dimuat.</span>{' '}
                                    {errorMessage}
                                </p>
                            </div>
                            <Button
                                variant="secondary"
                                size="sm"
                                onClick={handleRetry}
                                disabled={loading}
                                className="w-fit"
                            >
                                {loading ? 'Memuat…' : 'Coba lagi'}
                            </Button>
                        </div>

                        <EmptyState
                            title="Belum ada data untuk ditampilkan"
                            description="Periksa kembali filter proyek, periode, atau zona waktu di atas. Setelah filter diperbaiki, insights akan dimuat ulang secara otomatis."
                        />
                    </>
                ) : (
                    <div
                        aria-busy={loading}
                        className={`flex flex-col gap-6 transition-opacity duration-200 ${
                            loading ? 'opacity-60' : 'opacity-100'
                        }`}
                    >
                        <OverviewCards overview={overview} />
                        <ActivityChart timeSeries={overview.time_series ?? []} />
                        <PageSummaryList pages={pageSummaries} />
                        <AnalyticsNotes projectLabel={projectLabel} days={activeDays} timezone={currentTimezone} />
                    </div>
                )}
            </WorkspaceLayout>
        </>
    );
}

function AnalyticsNotes({ projectLabel, days, timezone }: { projectLabel: string; days: number; timezone: string }) {
    return (
        <footer className="surface-inset flex flex-col gap-1 px-4 py-3.5 text-xs leading-relaxed text-muted">
            <p>
                <span className="font-semibold text-ink/70">Cakupan data:</span> {projectLabel}, {days} hari terakhir,
                zona waktu <span className="font-medium text-ink/80">{timezone}</span>. Data sample tidak diikutsertakan
                dan insights dihitung real-time dari respons workspace.
            </p>
        </footer>
    );
}

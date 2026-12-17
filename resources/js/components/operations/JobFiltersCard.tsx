import {
    JOB_KIND_OPTIONS,
    JOB_STATUS_OPTIONS,
    jobKindOptionLabel,
    jobStatusOptionLabel,
    type JobFilterOption,
} from '../../lib/operationJobs';
import type { JobFilters } from '../../types';
import Button from '../ui/Button';
import { FieldShell } from '../ui/Field';

type UiFilterOverrides = Partial<Pick<JobFilters, 'kind' | 'status'>>;

interface JobFiltersCardProps {
    filters: JobFilters;
    loadedCount: number;
    runningCount: number;
    activeFilterCount: number;
    onChange: (overrides: UiFilterOverrides) => void;
    onReset: () => void;
}

const selectClasses = 'select-field h-11';

function clean(value: string | null | undefined): string {
    return typeof value === 'string' ? value.trim() : '';
}

export default function JobFiltersCard({
    filters,
    loadedCount,
    runningCount,
    activeFilterCount,
    onChange,
    onReset,
}: JobFiltersCardProps) {
    const selectedKind = clean(filters.kind);
    const selectedStatus = clean(filters.status);

    // Filters pasted into the URL may not be one of the presets; keep them selectable and visible.
    const kindOptions: readonly JobFilterOption[] =
        selectedKind !== '' && !JOB_KIND_OPTIONS.some((option) => option.value === selectedKind)
            ? [...JOB_KIND_OPTIONS, { value: selectedKind, label: jobKindOptionLabel(selectedKind) }]
            : JOB_KIND_OPTIONS;
    const statusOptions: readonly JobFilterOption[] =
        selectedStatus !== '' && !JOB_STATUS_OPTIONS.some((option) => option.value === selectedStatus)
            ? [...JOB_STATUS_OPTIONS, { value: selectedStatus, label: jobStatusOptionLabel(selectedStatus) }]
            : JOB_STATUS_OPTIONS;

    return (
        <section aria-label="Filter job" className="card-surface flex flex-col gap-4 p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Filter job
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Saring berdasarkan jenis atau status. Mengubah filter memuat ulang daftar dari halaman pertama.
                    </p>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                    <span className="chip" title="Jumlah job yang sudah dimuat di daftar">
                        <span>Dimuat</span>
                        <span className="text-[13px] font-semibold text-ink tabular-nums">{loadedCount}</span>
                    </span>
                    <span
                        className="chip"
                        title="Job berstatus antre, menunggu, atau sedang diproses di antara job yang sudah dimuat"
                    >
                        <span>Sedang berjalan</span>
                        <span className="text-[13px] font-semibold text-ink tabular-nums">{runningCount}</span>
                    </span>
                </div>
            </div>

            <div className="grid gap-3 sm:grid-cols-[minmax(0,220px)_minmax(0,240px)_minmax(0,1fr)] sm:items-end sm:gap-4">
                <FieldShell id="operations-kind-filter" label="Jenis job">
                    <select
                        id="operations-kind-filter"
                        value={selectedKind}
                        onChange={(event) => onChange({ kind: event.target.value === '' ? null : event.target.value })}
                        className={selectClasses}
                    >
                        <option value="">Semua jenis</option>
                        {kindOptions.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                <FieldShell id="operations-status-filter" label="Status">
                    <select
                        id="operations-status-filter"
                        value={selectedStatus}
                        onChange={(event) =>
                            onChange({ status: event.target.value === '' ? null : event.target.value })
                        }
                        className={selectClasses}
                    >
                        <option value="">Semua status</option>
                        {statusOptions.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                <div className="flex flex-wrap items-center gap-2 sm:justify-end sm:self-end sm:pb-1">
                    {activeFilterCount > 0 ? (
                        <>
                            <span className="text-xs text-muted">{activeFilterCount} filter aktif</span>
                            <Button type="button" variant="secondary" size="sm" onClick={onReset}>
                                Reset filter
                            </Button>
                        </>
                    ) : (
                        <span className="text-xs text-muted">Menampilkan semua job.</span>
                    )}
                </div>
            </div>
        </section>
    );
}

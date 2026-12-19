import { TRASH_MODULE_OPTIONS, type RecycleFilters } from '../../lib/recycleBin';
import type { RecycleProject } from '../../types';
import Button from '../ui/Button';
import { FieldShell } from '../ui/Field';

interface TrashFiltersCardProps {
    filters: RecycleFilters;
    projects: RecycleProject[];
    loadedCount: number;
    activeFilterCount: number;
    onChange: (overrides: Partial<RecycleFilters>) => void;
    onReset: () => void;
}

const selectClasses = 'select-field h-11';

function clean(value: string | null | undefined): string {
    return typeof value === 'string' ? value.trim() : '';
}

export default function TrashFiltersCard({
    filters,
    projects,
    loadedCount,
    activeFilterCount,
    onChange,
    onReset,
}: TrashFiltersCardProps) {
    const selectedModule = clean(filters.module).toLowerCase();
    const selectedProjectId = clean(filters.project_id);
    const missingProject = selectedProjectId !== '' && !projects.some((project) => project.id === selectedProjectId);

    return (
        <section aria-label="Filter recycle bin" className="card-surface flex flex-col gap-4 p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Filter item
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Saring item terhapus berdasarkan modul atau proyek. Mengubah filter memuat ulang daftar dari
                        halaman pertama.
                    </p>
                </div>
                <span className="chip" title="Jumlah item yang sudah dimuat di daftar">
                    <span>Dimuat</span>
                    <span className="text-[13px] font-semibold text-ink tabular-nums">{loadedCount}</span>
                </span>
            </div>

            <div className="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between lg:gap-4">
                <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:gap-4">
                    <div className="flex flex-col gap-1.5">
                        <span id="trash-module-filter-label" className="field-label">
                            Modul
                        </span>
                        <div
                            role="group"
                            aria-labelledby="trash-module-filter-label"
                            className="segmented w-fit max-w-full"
                        >
                            {TRASH_MODULE_OPTIONS.map((option) => {
                                const active = selectedModule === option.value;

                                return (
                                    <button
                                        key={option.value === '' ? 'all' : option.value}
                                        type="button"
                                        aria-pressed={active}
                                        onClick={() => {
                                            if (!active) {
                                                onChange({ module: option.value === '' ? null : option.value });
                                            }
                                        }}
                                        className={`segmented-item ${
                                            active ? 'segmented-item-active' : 'segmented-item-idle'
                                        }`}
                                    >
                                        {option.label}
                                    </button>
                                );
                            })}
                        </div>
                    </div>

                    <div className="sm:w-[240px]">
                        <FieldShell id="trash-project-filter" label="Proyek">
                            <select
                                id="trash-project-filter"
                                value={selectedProjectId}
                                onChange={(event) =>
                                    onChange({ project_id: event.target.value === '' ? null : event.target.value })
                                }
                                className={selectClasses}
                            >
                                <option value="">Semua proyek</option>
                                {missingProject ? (
                                    <option value={selectedProjectId}>{selectedProjectId} (tidak ditemukan)</option>
                                ) : null}
                                {projects.map((project) => (
                                    <option key={project.id} value={project.id}>
                                        {project.name.trim() || 'Tanpa nama'}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>
                    </div>
                </div>

                <div className="flex flex-wrap items-center gap-2 sm:pb-1 lg:justify-end">
                    {activeFilterCount > 0 ? (
                        <>
                            <span className="text-xs text-muted">{activeFilterCount} filter aktif</span>
                            <Button type="button" variant="secondary" size="sm" onClick={onReset}>
                                Reset filter
                            </Button>
                        </>
                    ) : (
                        <span className="text-xs text-muted">Menampilkan semua item terhapus.</span>
                    )}
                </div>
            </div>
        </section>
    );
}

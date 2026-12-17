import { PERIOD_OPTIONS, timezoneOptions } from '../../lib/analytics';
import type { AnalyticsFilters, AnalyticsProject } from '../../types';
import { FieldShell } from '../ui/Field';

type FilterOverrides = Partial<Pick<AnalyticsFilters, 'project_id' | 'days' | 'timezone'>>;

interface AnalyticsFilterBarProps {
    filters: AnalyticsFilters;
    projects: AnalyticsProject[];
    onChange: (overrides: FilterOverrides) => void;
}

const selectClasses = 'select-field h-11';

export default function AnalyticsFilterBar({ filters, projects, onChange }: AnalyticsFilterBarProps) {
    const selectedProjectId = filters.project_id ?? '';
    const missingProject = selectedProjectId !== '' && !projects.some((project) => project.id === selectedProjectId);
    const currentTimezone = filters.timezone.trim() || 'UTC';
    const zones = timezoneOptions(currentTimezone);

    function handleProjectChange(value: string) {
        onChange({ project_id: value === '' ? null : value });
    }

    return (
        <section aria-label="Filter analytics" className="card-surface p-5 sm:p-6">
            <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_auto_minmax(0,300px)] lg:items-end lg:gap-5">
                <FieldShell id="analytics-project-filter" label="Proyek">
                    <select
                        id="analytics-project-filter"
                        value={selectedProjectId}
                        onChange={(event) => handleProjectChange(event.target.value)}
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

                <div className="flex flex-col gap-1.5">
                    <span id="analytics-period-label" className="field-label">
                        Periode
                    </span>
                    <div role="group" aria-labelledby="analytics-period-label" className="segmented w-fit max-w-full">
                        {PERIOD_OPTIONS.map((days) => {
                            const active = filters.days === days;

                            return (
                                <button
                                    key={days}
                                    type="button"
                                    aria-pressed={active}
                                    onClick={() => {
                                        if (!active) {
                                            onChange({ days });
                                        }
                                    }}
                                    className={`segmented-item ${
                                        active ? 'segmented-item-active' : 'segmented-item-idle'
                                    }`}
                                >
                                    {days} hari
                                </button>
                            );
                        })}
                    </div>
                </div>

                <FieldShell id="analytics-timezone-filter" label="Zona waktu">
                    <select
                        id="analytics-timezone-filter"
                        value={currentTimezone}
                        onChange={(event) => onChange({ timezone: event.target.value })}
                        className={selectClasses}
                    >
                        {zones.map((zone) => (
                            <option key={zone.value} value={zone.value}>
                                {zone.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>
            </div>
        </section>
    );
}

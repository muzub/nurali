import { Link } from '@inertiajs/react';
import { useEffect, useMemo, useState } from 'react';

import { formatDate } from '../../lib/format';
import { DEFAULT_MICROSITE_ACCENT, normalizeHexColor } from '../../lib/micrositeTheme';
import type { Microsite, MicrositeDetailDto, MicrositeStatus, Project } from '../../types';
import CopyButton from '../links/CopyButton';
import Button, { buttonClasses } from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import MicrositeStatusBadge from './MicrositeStatusBadge';
import { micrositeSelectClasses } from './shared';

type StatusFilter = 'all' | MicrositeStatus;

const STATUS_FILTERS: readonly { value: StatusFilter; label: string }[] = [
    { value: 'all', label: 'Semua' },
    { value: 'Draft', label: 'Draft' },
    { value: 'Published', label: 'Published' },
    { value: 'Inactive', label: 'Inactive' },
];

interface MicrositeCatalogProps {
    microsites: Microsite[];
    projects: Project[];
    selected: MicrositeDetailDto | null;
    canCreate: boolean;
}

export default function MicrositeCatalog({ microsites, projects, selected, canCreate }: MicrositeCatalogProps) {
    const [query, setQuery] = useState('');
    const [statusFilter, setStatusFilter] = useState<StatusFilter>('all');
    const [projectFilter, setProjectFilter] = useState('all');
    const [origin, setOrigin] = useState('');

    useEffect(() => {
        setOrigin(window.location.origin);
    }, []);

    const needle = query.trim().toLowerCase();
    const selectedId = selected?.microsite.id ?? null;
    const projectsById = useMemo(() => new Map(projects.map((project) => [project.id, project])), [projects]);

    const statusCounts = useMemo(() => {
        const counts: Record<StatusFilter, number> = { all: microsites.length, Draft: 0, Published: 0, Inactive: 0 };

        for (const microsite of microsites) {
            if (microsite.status === 'Draft' || microsite.status === 'Published' || microsite.status === 'Inactive') {
                counts[microsite.status] += 1;
            }
        }

        return counts;
    }, [microsites]);

    const filtered = useMemo(() => {
        return microsites.filter((microsite) => {
            if (statusFilter !== 'all' && microsite.status !== statusFilter) {
                return false;
            }

            if (projectFilter === 'none') {
                if (microsite.project_id) {
                    return false;
                }
            } else if (projectFilter !== 'all' && (microsite.project_id ?? '') !== projectFilter) {
                return false;
            }

            if (needle !== '') {
                const haystack =
                    `${microsite.title} ${microsite.slug} ${microsite.description} ${microsite.owner_name ?? ''}`.toLowerCase();

                if (!haystack.includes(needle)) {
                    return false;
                }
            }

            return true;
        });
    }, [microsites, needle, projectFilter, statusFilter]);

    const hasActiveFilter = needle !== '' || statusFilter !== 'all' || projectFilter !== 'all';

    function resetFilters() {
        setQuery('');
        setStatusFilter('all');
        setProjectFilter('all');
    }

    return (
        <section
            aria-label="Katalog microsite"
            className="flex flex-col gap-4 rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24"
        >
            <div className="flex items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Katalog microsite
                    </h2>
                    <p className="mt-1 text-xs text-muted">
                        {microsites.length} microsite · pilih kartu untuk membuka editor
                    </p>
                </div>
                {canCreate && selectedId ? (
                    <Link href="/microsites" preserveScroll className={buttonClasses('secondary', 'sm')}>
                        Microsite baru
                    </Link>
                ) : null}
            </div>

            <TextField
                id="microsite-search"
                label="Cari microsite"
                placeholder="Cari judul, slug, atau deskripsi…"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                autoComplete="off"
            />

            <div
                role="group"
                aria-label="Filter status microsite"
                className="flex flex-wrap items-center gap-1 rounded-3xl bg-black/[0.045] p-1"
            >
                {STATUS_FILTERS.map((option) => {
                    const active = statusFilter === option.value;

                    return (
                        <button
                            key={option.value}
                            type="button"
                            aria-pressed={active}
                            onClick={() => setStatusFilter(option.value)}
                            className={`inline-flex h-8 items-center gap-1.5 rounded-full px-3 text-xs font-medium transition-colors duration-200 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus ${
                                active
                                    ? 'bg-white text-ink shadow-segment ring-1 ring-black/5'
                                    : 'text-muted hover:text-ink'
                            }`}
                        >
                            <span>{option.label}</span>
                            <span className="text-[11px] tabular-nums opacity-70">{statusCounts[option.value]}</span>
                        </button>
                    );
                })}
            </div>

            {projects.length > 0 ? (
                <FieldShell id="microsite-filter-project" label="Filter proyek">
                    <select
                        id="microsite-filter-project"
                        value={projectFilter}
                        onChange={(event) => setProjectFilter(event.target.value)}
                        className={micrositeSelectClasses}
                    >
                        <option value="all">Semua proyek</option>
                        <option value="none">Tanpa proyek</option>
                        {projects.map((project) => (
                            <option key={project.id} value={project.id}>
                                {project.name}
                                {project.is_archived ? ' (diarsipkan)' : ''}
                            </option>
                        ))}
                    </select>
                </FieldShell>
            ) : null}

            {hasActiveFilter && microsites.length > 0 ? (
                <div className="flex flex-wrap items-center justify-between gap-2">
                    <p className="text-[11px] text-muted">
                        Menampilkan {filtered.length} dari {microsites.length} microsite.
                    </p>
                    <button
                        type="button"
                        onClick={resetFilters}
                        className="rounded-full text-[11px] font-medium text-primary transition-colors hover:text-primary-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                    >
                        Hapus filter
                    </button>
                </div>
            ) : null}

            {microsites.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Belum ada microsite di workspace ini.
                </p>
            ) : filtered.length === 0 ? (
                <div className="flex flex-col items-center gap-3 rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center">
                    <p className="text-xs leading-relaxed text-muted">
                        Tidak ada microsite yang cocok dengan pencarian atau filter.
                    </p>
                    <Button type="button" variant="secondary" size="sm" onClick={resetFilters}>
                        Hapus filter
                    </Button>
                </div>
            ) : (
                <div className="flex flex-col gap-2.5 lg:max-h-[max(18rem,calc(100vh-28rem))] lg:overflow-y-auto lg:pr-1">
                    {filtered.map((microsite) => {
                        const active = microsite.id === selectedId;
                        const title = microsite.title.trim() || 'Tanpa judul';
                        const slug = microsite.slug.trim();
                        const publicUrl = origin ? `${origin}/m/${slug}` : `/m/${slug}`;
                        const color = normalizeHexColor(microsite.color) ?? DEFAULT_MICROSITE_ACCENT;
                        const project = microsite.project_id ? projectsById.get(microsite.project_id) : undefined;
                        const projectLabel = microsite.project_id
                            ? (project?.name ?? '—') + (project?.is_archived ? ' (diarsipkan)' : '')
                            : 'Tanpa proyek';
                        const ownerLabel = microsite.owner_name?.trim() || '—';

                        return (
                            <article
                                key={microsite.id}
                                aria-current={active ? 'page' : undefined}
                                className={`flex flex-col gap-2.5 rounded-2xl border p-4 transition-colors ${
                                    active
                                        ? 'border-primary/40 bg-primary/[0.06] ring-1 ring-primary/15'
                                        : 'border-black/5 bg-white hover:border-primary/20 hover:bg-black/[0.02]'
                                }`}
                            >
                                <div className="flex items-start justify-between gap-2">
                                    <div className="flex min-w-0 items-start gap-2.5">
                                        <span
                                            className="mt-1 h-3.5 w-3.5 shrink-0 rounded-md ring-2 ring-white"
                                            style={{ backgroundColor: color }}
                                            aria-hidden="true"
                                        />
                                        <div className="min-w-0">
                                            <h3 className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                                {title}
                                            </h3>
                                            <p className="mt-0.5 text-[11px] text-muted">
                                                <code className="font-mono text-[11px] text-ink/75">
                                                    /m/{slug || '—'}
                                                </code>
                                            </p>
                                        </div>
                                    </div>
                                    <div className="shrink-0">
                                        <MicrositeStatusBadge status={microsite.status} />
                                    </div>
                                </div>

                                {microsite.description.trim() !== '' ? (
                                    <p className="line-clamp-2 text-xs leading-relaxed text-muted">
                                        {microsite.description}
                                    </p>
                                ) : null}

                                <dl className="grid grid-cols-2 gap-2 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2 text-[11px]">
                                    <div className="min-w-0">
                                        <dt className="text-muted">Proyek</dt>
                                        <dd className="mt-0.5 truncate font-medium text-ink" title={projectLabel}>
                                            {projectLabel}
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Pemilik</dt>
                                        <dd className="mt-0.5 truncate text-ink/85" title={ownerLabel}>
                                            {ownerLabel}
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Diperbarui</dt>
                                        <dd className="mt-0.5 text-ink/85">
                                            <time dateTime={microsite.updated_at} title={microsite.updated_at}>
                                                {formatDate(microsite.updated_at) || '—'}
                                            </time>
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Versi terbit</dt>
                                        <dd className="mt-0.5 text-ink/85">
                                            {microsite.status === 'Published' &&
                                            typeof microsite.published_version === 'number'
                                                ? `v${microsite.published_version}`
                                                : '—'}
                                        </dd>
                                    </div>
                                </dl>

                                <div className="flex flex-wrap items-center gap-1.5 border-t border-black/8 pt-2.5">
                                    <Link
                                        href={`/microsites/${microsite.id}`}
                                        className={buttonClasses('secondary', 'sm')}
                                    >
                                        Buka
                                    </Link>
                                    {microsite.status === 'Published' && slug !== '' ? (
                                        <>
                                            <a
                                                href={`/m/${slug}`}
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                className={buttonClasses('ghost', 'sm')}
                                            >
                                                Halaman publik
                                            </a>
                                            <CopyButton text={publicUrl} label="Salin" />
                                        </>
                                    ) : null}
                                </div>
                            </article>
                        );
                    })}
                </div>
            )}
        </section>
    );
}

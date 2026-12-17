import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '../../lib/format';
import type { Dataset } from '../../types';
import Badge from '../ui/Badge';
import { buttonClasses } from '../ui/Button';
import { TextField } from '../ui/Field';

interface DatasetCatalogProps {
    datasets: Dataset[];
    selectedId: string | null;
    canCreate: boolean;
}

export default function DatasetCatalog({ datasets, selectedId, canCreate }: DatasetCatalogProps) {
    const [query, setQuery] = useState('');
    const needle = query.trim().toLowerCase();
    const filtered =
        needle === ''
            ? datasets
            : datasets.filter(
                  (dataset) =>
                      dataset.title.toLowerCase().includes(needle) ||
                      dataset.description.toLowerCase().includes(needle),
              );

    return (
        <section
            aria-label="Daftar dataset"
            className="flex flex-col gap-4 rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24"
        >
            <div className="flex items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Daftar dataset
                    </h2>
                    <p className="mt-1 text-xs text-muted">
                        {datasets.length} dataset · pilih kartu untuk membuka editor
                    </p>
                </div>
                {canCreate && selectedId ? (
                    <Link href="/master-data" preserveScroll className={buttonClasses('secondary', 'sm')}>
                        Dataset baru
                    </Link>
                ) : null}
            </div>

            <TextField
                id="dataset-search"
                label="Cari dataset"
                placeholder="Cari judul atau deskripsi…"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                autoComplete="off"
            />

            {needle !== '' && datasets.length > 0 ? (
                <p className="text-[11px] text-muted">
                    Menampilkan {filtered.length} dari {datasets.length} dataset.
                </p>
            ) : null}

            {datasets.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Belum ada dataset di workspace ini.
                </p>
            ) : filtered.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Tidak ada dataset yang cocok dengan pencarian.
                </p>
            ) : (
                <div className="flex flex-col gap-2.5 lg:max-h-[calc(100vh-22rem)] lg:overflow-y-auto lg:pr-1">
                    {filtered.map((dataset) => {
                        const active = dataset.id === selectedId;
                        const title = dataset.title.trim() || 'Tanpa judul';
                        const description = dataset.description.trim();

                        return (
                            <Link
                                key={dataset.id}
                                href={`/master-data?dataset=${encodeURIComponent(dataset.id)}`}
                                preserveScroll
                                aria-current={active ? 'page' : undefined}
                                className={`flex flex-col gap-2 rounded-2xl border p-4 transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus ${
                                    active
                                        ? 'border-primary/40 bg-primary/[0.06] ring-1 ring-primary/15'
                                        : 'border-black/5 bg-white hover:border-primary/20 hover:bg-black/[0.02]'
                                }`}
                            >
                                <div className="flex items-start justify-between gap-2">
                                    <h3 className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                        {title}
                                    </h3>
                                    <div className="flex shrink-0 flex-wrap items-center justify-end gap-1">
                                        {dataset.archived ? <Badge tone="warning">Diarsipkan</Badge> : null}
                                        <Badge tone="info">v{dataset.version}</Badge>
                                    </div>
                                </div>

                                {description !== '' ? (
                                    <p className="line-clamp-2 text-xs leading-relaxed text-muted">{description}</p>
                                ) : null}

                                <dl className="grid grid-cols-3 gap-2 text-[11px]">
                                    <div>
                                        <dt className="text-muted">Baris</dt>
                                        <dd className="mt-0.5 font-medium text-ink">{dataset.row_count}</dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Kolom kunci</dt>
                                        <dd className="mt-0.5 truncate font-mono text-ink" title={dataset.key_column}>
                                            {dataset.key_column || '—'}
                                        </dd>
                                    </div>
                                    <div>
                                        <dt className="text-muted">Diperbarui</dt>
                                        <dd className="mt-0.5 text-ink/85">
                                            <time dateTime={dataset.updated_at} title={dataset.updated_at}>
                                                {formatDate(dataset.updated_at) || '—'}
                                            </time>
                                        </dd>
                                    </div>
                                </dl>
                            </Link>
                        );
                    })}
                </div>
            )}
        </section>
    );
}

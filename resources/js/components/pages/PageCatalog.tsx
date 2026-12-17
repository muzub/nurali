import { Link } from '@inertiajs/react';
import { useEffect, useMemo, useState } from 'react';

import { formatDate } from '../../lib/format';
import type { PageAsset, PageDetail } from '../../types';
import { buttonClasses } from '../ui/Button';
import { TextField } from '../ui/Field';
import CopyButton from '../links/CopyButton';
import PageStatusBadge from './PageStatusBadge';

interface PageCatalogProps {
    pages: PageAsset[];
    selected: PageDetail | null;
    canCreate: boolean;
}

function fieldCountFor(asset: PageAsset, selected: PageDetail | null): number | null {
    if (selected && selected.asset.id === asset.id) {
        return selected.draft.fields?.length ?? 0;
    }

    if ('field_count' in asset && typeof asset.field_count === 'number') {
        return asset.field_count;
    }

    if ('fields_count' in asset && typeof asset.fields_count === 'number') {
        return asset.fields_count;
    }

    return null;
}

export default function PageCatalog({ pages, selected, canCreate }: PageCatalogProps) {
    const [query, setQuery] = useState('');
    const [origin, setOrigin] = useState('');
    const needle = query.trim().toLowerCase();

    useEffect(() => {
        setOrigin(window.location.origin);
    }, []);

    const filtered = useMemo(() => {
        if (needle === '') {
            return pages;
        }

        return pages.filter(
            (page) => page.title.toLowerCase().includes(needle) || page.slug.toLowerCase().includes(needle),
        );
    }, [needle, pages]);

    const selectedId = selected?.asset.id ?? null;

    return (
        <section
            aria-label="Katalog halaman"
            className="flex flex-col gap-4 rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24"
        >
            <div className="flex items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Katalog halaman
                    </h2>
                    <p className="mt-1 text-xs text-muted">{pages.length} halaman · pilih kartu untuk membuka editor</p>
                </div>
                {canCreate && selectedId ? (
                    <Link href="/pages" preserveScroll className={buttonClasses('secondary', 'sm')}>
                        Halaman baru
                    </Link>
                ) : null}
            </div>

            <TextField
                id="page-search"
                label="Cari halaman"
                placeholder="Cari judul atau slug…"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                autoComplete="off"
            />

            {needle !== '' && pages.length > 0 ? (
                <p className="text-[11px] text-muted">
                    Menampilkan {filtered.length} dari {pages.length} halaman.
                </p>
            ) : null}

            {pages.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Belum ada halaman di workspace ini.
                </p>
            ) : filtered.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Tidak ada halaman yang cocok dengan pencarian.
                </p>
            ) : (
                <div className="flex flex-col gap-2.5 lg:max-h-[calc(100vh-22rem)] lg:overflow-y-auto lg:pr-1">
                    {filtered.map((asset) => {
                        const active = asset.id === selectedId;
                        const title = asset.title.trim() || 'Tanpa judul';
                        const slug = asset.slug.trim();
                        const publicUrl = origin ? `${origin}/p/${slug}` : `/p/${slug}`;
                        const fieldCount = fieldCountFor(asset, selected);
                        const color = /^#[0-9a-fA-F]{6}$/.test(asset.color) ? asset.color : '#10b981';

                        return (
                            <article
                                key={asset.id}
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
                                                    /p/{slug || '—'}
                                                </code>
                                            </p>
                                        </div>
                                    </div>
                                    <div className="shrink-0">
                                        <PageStatusBadge status={asset.status} />
                                    </div>
                                </div>

                                <dl className="grid grid-cols-2 gap-2 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2 text-[11px]">
                                    <div>
                                        <dt className="text-muted">Jumlah field</dt>
                                        <dd className="mt-0.5 font-medium text-ink">
                                            {fieldCount !== null ? fieldCount : '—'}
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Diperbarui</dt>
                                        <dd className="mt-0.5 text-ink/85">
                                            <time dateTime={asset.updated_at} title={asset.updated_at}>
                                                {formatDate(asset.updated_at) || '—'}
                                            </time>
                                        </dd>
                                    </div>
                                </dl>

                                <div className="flex flex-wrap items-center gap-1.5 border-t border-black/8 pt-2.5">
                                    <Link href={`/pages/${asset.id}`} className={buttonClasses('secondary', 'sm')}>
                                        Buka
                                    </Link>
                                    {asset.status === 'Published' ? (
                                        <>
                                            <a
                                                href={`/p/${asset.slug}`}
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

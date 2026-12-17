import { Link } from '@inertiajs/react';

import { formatDate } from '../../lib/format';
import { safeUrl } from '../../schemas/shortlink';
import type { Asset } from '../../types';
import { buttonClasses } from '../ui/Button';
import CopyButton from './CopyButton';
import LinkStatusBadge from './LinkStatusBadge';

interface LinkCatalogCardProps {
    asset: Asset;
    target?: string | null;
    publicUrl: string;
}

function targetHost(target?: string | null): string {
    if (!target) {
        return '-';
    }

    const normalized = safeUrl(target);

    if (!normalized) {
        return '-';
    }

    try {
        return new URL(normalized).host;
    } catch {
        return '-';
    }
}

export default function LinkCatalogCard({ asset, target, publicUrl }: LinkCatalogCardProps) {
    const host = targetHost(target);
    const updatedAt = formatDate(asset.updated_at) || '—';
    const title = asset.title.trim() || 'Tanpa judul';
    const slug = asset.slug.trim();
    const color = /^#[0-9a-fA-F]{6}$/.test(asset.color) ? asset.color : '#10b981';

    return (
        <article className="flex flex-col gap-3 rounded-3xl border border-black/5 bg-white p-6 shadow-card transition-[border-color,box-shadow] duration-200 hover:border-primary/25 hover:shadow-card-hover">
            <div className="flex items-start justify-between gap-3">
                <div className="flex min-w-0 items-start gap-3">
                    <span
                        className="mt-1 h-4 w-4 shrink-0 rounded-md ring-2 ring-white"
                        style={{ backgroundColor: color }}
                        aria-hidden="true"
                    />
                    <div className="min-w-0">
                        <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                            {title}
                        </h3>
                        <p className="mt-0.5 text-xs text-muted">
                            <code className="font-mono text-[11px] text-ink/75">/s/{slug || '—'}</code>
                        </p>
                    </div>
                </div>
                <LinkStatusBadge status={asset.status} />
            </div>

            <dl className="grid grid-cols-2 gap-x-4 gap-y-2 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs sm:grid-cols-4">
                <div className="col-span-2 min-w-0 sm:col-span-1">
                    <dt className="text-xs font-medium text-muted">Tujuan</dt>
                    <dd className="mt-0.5 truncate text-ink/85" title={host}>
                        {host}
                    </dd>
                </div>
                <div>
                    <dt className="text-xs font-medium text-muted">Clicks</dt>
                    <dd className="mt-0.5 font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        {asset.clicks}
                    </dd>
                </div>
                <div>
                    <dt className="text-xs font-medium text-muted">Views</dt>
                    <dd className="mt-0.5 font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        {asset.views}
                    </dd>
                </div>
                <div>
                    <dt className="text-xs font-medium text-muted">Diperbarui</dt>
                    <dd className="mt-0.5 text-ink/85" title={asset.updated_at}>
                        <time dateTime={asset.updated_at}>{updatedAt}</time>
                    </dd>
                </div>
            </dl>

            <div className="flex flex-wrap items-center gap-2 border-t border-black/8 pt-3">
                <Link href={`/links/${asset.id}`} className={buttonClasses('secondary', 'sm')}>
                    Buka editor
                </Link>
                {asset.status === 'Published' ? (
                    <>
                        <a
                            href={`/s/${asset.slug}`}
                            target="_blank"
                            rel="noopener noreferrer"
                            className={buttonClasses('ghost', 'sm')}
                        >
                            Buka tautan publik
                        </a>
                        <CopyButton text={publicUrl} />
                    </>
                ) : null}
            </div>
        </article>
    );
}

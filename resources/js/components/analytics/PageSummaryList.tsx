import { Link } from '@inertiajs/react';

import { formatCount, safeCount } from '../../lib/analytics';
import type { AnalyticsPageSummary } from '../../types';
import Badge from '../ui/Badge';

interface PageSummaryListProps {
    pages: AnalyticsPageSummary[];
}

function responsesHref(assetId: string): string {
    return `/responses?asset=${encodeURIComponent(assetId)}`;
}

export default function PageSummaryList({ pages }: PageSummaryListProps) {
    const items = pages ?? [];

    return (
        <section aria-labelledby="analytics-pages-heading" className="card-surface overflow-hidden">
            <div className="flex flex-col gap-2 px-5 py-4 sm:flex-row sm:items-start sm:justify-between sm:gap-4 sm:px-6 sm:py-5">
                <div className="min-w-0">
                    <h2
                        id="analytics-pages-heading"
                        className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink"
                    >
                        Halaman
                    </h2>
                    <p className="mt-1 max-w-2xl text-xs leading-relaxed text-muted">
                        Halaman aktif pada filter terpilih beserta jumlah respons dan yang menunggu tindakan. Pilih
                        halaman untuk membuka daftar responsnya.
                    </p>
                </div>
                {items.length > 0 ? (
                    <span className="chip w-fit shrink-0">
                        <span>Halaman</span>
                        <span className="text-[13px] font-semibold text-ink tabular-nums">
                            {formatCount(items.length)}
                        </span>
                    </span>
                ) : null}
            </div>

            {items.length === 0 ? (
                <div className="px-5 pb-5 sm:px-6 sm:pb-6">
                    <div className="flex flex-col items-center justify-center gap-1.5 surface-inset border-dashed px-5 py-10 text-center">
                        <p className="text-[15px] leading-snug font-semibold text-ink">
                            Belum ada halaman aktif di proyek ini.
                        </p>
                        <p className="max-w-sm text-xs leading-relaxed text-muted">
                            Pilih proyek lain atau ubah periode untuk melihat halaman yang memiliki respons.
                        </p>
                    </div>
                </div>
            ) : (
                <>
                    <div
                        aria-hidden="true"
                        className="hidden border-t border-[var(--border)] bg-[var(--surface-2)] px-6 py-2.5 text-xs font-semibold text-muted sm:grid sm:grid-cols-[minmax(0,1fr)_96px_112px_24px] sm:gap-x-4"
                    >
                        <span>Halaman</span>
                        <span className="text-right">Respons</span>
                        <span className="text-right">Menunggu</span>
                        <span />
                    </div>

                    <ul className="divide-y divide-[var(--border)] border-t border-[var(--border)] sm:border-t-0">
                        {items.map((item) => {
                            const title = item.title.trim() || item.slug.trim() || 'Tanpa judul';
                            const slug = item.slug.trim();
                            const responses = safeCount(item.responses);
                            const pending = safeCount(item.pending);

                            return (
                                <li key={item.asset_id}>
                                    <Link
                                        href={responsesHref(item.asset_id)}
                                        className="group grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-2 px-5 py-3.5 transition-colors duration-150 hover:bg-[var(--row-hover)] focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-focus sm:grid-cols-[minmax(0,1fr)_96px_112px_24px] sm:px-6"
                                    >
                                        <div className="min-w-0">
                                            <p className="truncate text-[15px] leading-snug font-medium text-ink">
                                                {title}
                                            </p>
                                            <p className="mt-0.5 truncate font-mono text-[11px] text-muted">
                                                {slug !== '' ? `/p/${slug}` : '—'}
                                            </p>
                                        </div>

                                        <div className="col-span-2 row-start-2 flex flex-wrap items-center gap-x-4 gap-y-1.5 sm:contents">
                                            <span className="inline-flex items-center gap-1.5 sm:col-start-2 sm:row-start-1 sm:justify-self-end">
                                                <span className="text-[11px] text-muted sm:sr-only">Respons</span>
                                                <span className="font-mono text-sm font-semibold text-ink tabular-nums sm:text-base">
                                                    {formatCount(responses)}
                                                </span>
                                            </span>
                                            <span className="inline-flex items-center gap-1.5 sm:col-start-3 sm:row-start-1 sm:justify-self-end">
                                                <span className="text-[11px] text-muted sm:sr-only">Menunggu</span>
                                                {pending > 0 ? (
                                                    <Badge tone="warning">{formatCount(pending)}</Badge>
                                                ) : (
                                                    <span className="font-mono text-sm text-muted tabular-nums sm:text-base">
                                                        0
                                                    </span>
                                                )}
                                            </span>
                                        </div>

                                        <svg
                                            aria-hidden="true"
                                            viewBox="0 0 20 20"
                                            fill="none"
                                            stroke="currentColor"
                                            strokeWidth="1.8"
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            className="col-start-2 row-start-1 h-4 w-4 justify-self-end text-muted/70 transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-primary sm:col-start-4"
                                        >
                                            <path d="m7.5 5 5 5-5 5" />
                                        </svg>
                                    </Link>
                                </li>
                            );
                        })}
                    </ul>
                </>
            )}
        </section>
    );
}

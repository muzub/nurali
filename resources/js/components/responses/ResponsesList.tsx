import { Link } from '@inertiajs/react';

import { formatDate } from '../../lib/format';
import type { Submission, SubmissionPagination } from '../../types';
import Badge from '../ui/Badge';
import { buttonClasses } from '../ui/Button';
import { ReviewStageBadge, SubmissionStatusBadge } from './SubmissionBadges';

interface ResponsesListProps {
    selectedPageId: string;
    submissions: Submission[];
    pagination: SubmissionPagination;
    selectedSubmissionId: string | null;
}

export default function ResponsesList({
    selectedPageId,
    submissions,
    pagination,
    selectedSubmissionId,
}: ResponsesListProps) {
    const page = Math.max(1, pagination.page || 1);
    const totalPages = Math.max(1, pagination.total_pages || 1);
    const prevDisabled = page <= 1;
    const nextDisabled = page >= totalPages;
    const prevHref = `/responses?page=${selectedPageId}&page_no=${Math.max(1, page - 1)}`;
    const nextHref = `/responses?page=${selectedPageId}&page_no=${Math.min(totalPages, page + 1)}`;

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <div className="flex flex-col gap-3">
                {submissions.map((submission) => {
                    const active = submission.id === selectedSubmissionId;
                    const answerCount = Object.keys(submission.answers ?? {}).length;
                    const detailHref = `/responses?page=${selectedPageId}&submission=${submission.id}&page_no=${page}`;

                    return (
                        <article
                            key={submission.id}
                            aria-current={active ? 'true' : undefined}
                            className={`flex flex-col gap-3 rounded-2xl border p-4 transition-colors ${
                                active
                                    ? 'border-primary bg-primary/10 ring-1 ring-primary/30'
                                    : 'border-line bg-white hover:border-focus/60'
                            }`}
                        >
                            <div className="flex flex-wrap items-start justify-between gap-2">
                                <div className="min-w-0">
                                    <p className="font-mono text-sm font-bold break-all text-ink">
                                        {submission.receipt_number.trim() || '—'}
                                    </p>
                                    <p className="mt-1 text-xs text-muted">
                                        <time dateTime={submission.created_at} title={submission.created_at}>
                                            {formatDate(submission.created_at) || '—'}
                                        </time>
                                    </p>
                                </div>
                                <div className="flex shrink-0 flex-wrap items-center justify-end gap-1.5">
                                    <SubmissionStatusBadge status={submission.status} />
                                    <ReviewStageBadge stage={submission.review_stage} />
                                    {submission.is_sample ? <Badge tone="warning">Sampel</Badge> : null}
                                </div>
                            </div>

                            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line/70 pt-3 text-xs">
                                <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted">
                                    <span>
                                        <span className="font-semibold text-ink/70">Jumlah jawaban:</span> {answerCount}
                                    </span>
                                    <span>
                                        <span className="font-semibold text-ink/70">Revisi review:</span>{' '}
                                        {submission.review_revision}
                                    </span>
                                </div>
                                <Link href={detailHref} preserveScroll className={buttonClasses('secondary', 'sm')}>
                                    Lihat detail
                                </Link>
                            </div>
                        </article>
                    );
                })}
            </div>

            <nav
                aria-label="Navigasi halaman respons"
                className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-line bg-white px-4 py-3 text-xs shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
            >
                <span className="text-muted">
                    Halaman {page} dari {totalPages} · {pagination.total} respons
                </span>
                <div className="flex items-center gap-2">
                    {prevDisabled ? (
                        <span
                            aria-disabled="true"
                            className={buttonClasses('secondary', 'sm', 'pointer-events-none opacity-50')}
                        >
                            Sebelumnya
                        </span>
                    ) : (
                        <Link href={prevHref} className={buttonClasses('secondary', 'sm')}>
                            Sebelumnya
                        </Link>
                    )}
                    {nextDisabled ? (
                        <span
                            aria-disabled="true"
                            className={buttonClasses('secondary', 'sm', 'pointer-events-none opacity-50')}
                        >
                            Berikutnya
                        </span>
                    ) : (
                        <Link href={nextHref} className={buttonClasses('secondary', 'sm')}>
                            Berikutnya
                        </Link>
                    )}
                </div>
            </nav>
        </div>
    );
}

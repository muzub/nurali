import { router } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '../../lib/format';
import { formatSubmissionAnswer, resolveReviewErrors } from '../../schemas/responses';
import type { ResponseAbilities, Submission } from '../../types';
import DocumentIssueModal from '../documents/DocumentIssueModal';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { ReviewStageBadge, SubmissionStatusBadge } from './SubmissionBadges';

type ReviewAction = 'start' | 'approve' | 'reject' | 'reopen';

const textareaClasses =
    'w-full rounded-lg border border-line bg-white px-3 py-2 text-sm text-ink placeholder:text-muted/70 transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas disabled:text-muted';

const cardClasses = 'rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]';

interface ResponseDetailProps {
    submission: Submission;
    abilities: ResponseAbilities;
    assetId: string;
    pageTitle?: string;
}

export default function ResponseDetail({ submission, abilities, assetId, pageTitle }: ResponseDetailProps) {
    const [reason, setReason] = useState('');
    const [acknowledged, setAcknowledged] = useState(false);
    const [pendingAction, setPendingAction] = useState<ReviewAction | null>(null);
    const [actionError, setActionError] = useState<string | null>(null);
    const [conflict, setConflict] = useState(false);
    const [issueOpen, setIssueOpen] = useState(false);

    const busy = pendingAction !== null;
    const stage = (submission.review_stage || '').trim().toLowerCase();
    const isFinalStage = stage === 'approved' || stage === 'rejected' || stage === 'reviewed';
    const answers = Object.values(submission.answers ?? {});
    const canReview = abilities.review;
    const canDecide = abilities.decide;
    const reviewReason = (submission.review_reason ?? '').trim();
    const reasonId = `review-reason-${submission.id}`;
    const ackId = `review-reopen-ack-${submission.id}`;

    function handleReasonChange(value: string) {
        setReason(value);

        if (!conflict) {
            setActionError(null);
        }
    }

    function handleAcknowledgedChange(checked: boolean) {
        setAcknowledged(checked);

        if (!conflict) {
            setActionError(null);
        }
    }

    function sendAction(action: ReviewAction) {
        if (busy) {
            return;
        }

        setActionError(null);
        setConflict(false);
        const trimmedReason = reason.trim();

        if (action === 'reject' && trimmedReason === '') {
            setActionError('Alasan penolakan wajib diisi.');
            return;
        }

        if (action === 'reopen' && !acknowledged) {
            setActionError('Centang pernyataan dampak sebelum membuka kembali.');
            return;
        }

        const payload: Record<string, string | number | boolean> = {
            action,
            expected_revision: submission.review_revision,
        };

        if (action !== 'start' && trimmedReason !== '') {
            payload.reason = trimmedReason;
        }

        if (action === 'reopen') {
            payload.acknowledge_impact = true;
        }

        setPendingAction(action);
        router.patch(`/responses/${submission.id}/status`, payload, {
            preserveScroll: true,
            onSuccess: () => {
                setReason('');
                setAcknowledged(false);
                setActionError(null);
                setConflict(false);
            },
            onError: (errors) => {
                const resolution = resolveReviewErrors(errors, 'Gagal memperbarui status review.');
                setActionError(resolution.message);
                setConflict(resolution.conflict);
            },
            onFinish: () => setPendingAction(null),
        });
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <section aria-label="Detail respons" className={cardClasses}>
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">Nomor receipt</p>
                        <h2 className="mt-0.5 font-mono text-lg font-bold break-all text-ink">
                            {submission.receipt_number.trim() || '—'}
                        </h2>
                        <p className="mt-1 text-xs text-muted">
                            <time dateTime={submission.created_at} title={submission.created_at}>
                                {formatDate(submission.created_at) || '—'}
                            </time>{' '}
                            · Versi form v{submission.version}
                        </p>
                    </div>
                    <div className="flex shrink-0 flex-wrap items-center justify-end gap-1.5">
                        <SubmissionStatusBadge status={submission.status} />
                        <ReviewStageBadge stage={submission.review_stage} />
                        {submission.is_sample ? <Badge tone="warning">Sampel</Badge> : null}
                    </div>
                </div>

                <dl className="mt-4 grid grid-cols-2 gap-2 rounded-xl border border-line/70 bg-canvas/50 px-3 py-2.5 text-xs sm:grid-cols-4">
                    <div>
                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">Status</dt>
                        <dd className="mt-0.5 font-medium break-words text-ink">{submission.status || '—'}</dd>
                    </div>
                    <div>
                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">Tahap</dt>
                        <dd className="mt-0.5 font-medium break-words text-ink">{submission.review_stage || '—'}</dd>
                    </div>
                    <div>
                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">Revisi review</dt>
                        <dd className="mt-0.5 font-medium text-ink">{submission.review_revision}</dd>
                    </div>
                    <div>
                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">Diperbarui</dt>
                        <dd className="mt-0.5 text-ink/85">
                            <time dateTime={submission.updated_at} title={submission.updated_at}>
                                {formatDate(submission.updated_at) || '—'}
                            </time>
                        </dd>
                    </div>
                </dl>
            </section>

            <section aria-label="Jawaban responden" className={cardClasses}>
                <div className="mb-3">
                    <h2 className="font-display text-base font-bold text-ink">Jawaban</h2>
                    <p className="mt-1 text-xs text-muted">{answers.length} jawaban tersimpan.</p>
                </div>

                {answers.length === 0 ? (
                    <p className="rounded-xl border border-dashed border-line bg-canvas/50 px-4 py-5 text-center text-xs text-muted">
                        Belum ada jawaban pada respons ini.
                    </p>
                ) : (
                    <dl className="flex flex-col gap-2.5">
                        {answers.map((answer, index) => {
                            const formatted = formatSubmissionAnswer(answer.value);

                            return (
                                <div
                                    key={`${answer.field_id}-${index}`}
                                    className="rounded-xl border border-line bg-canvas/40 px-3 py-2.5"
                                >
                                    <dt className="text-xs font-semibold break-words text-ink/80">
                                        {answer.label.trim() || answer.field_id}
                                    </dt>
                                    <dd
                                        className={`mt-1 text-sm break-words whitespace-pre-wrap ${
                                            formatted.redacted ? 'text-muted italic' : 'text-ink'
                                        }`}
                                    >
                                        {formatted.text}
                                    </dd>
                                </div>
                            );
                        })}
                    </dl>
                )}
            </section>

            {reviewReason !== '' ? (
                <section aria-label="Alasan review" className={cardClasses}>
                    <h2 className="font-display text-base font-bold text-ink">Riwayat alasan review</h2>
                    <p className="mt-2 rounded-xl border border-line bg-canvas/40 px-3 py-2.5 text-sm break-words whitespace-pre-wrap text-ink/85">
                        {reviewReason}
                    </p>
                </section>
            ) : null}

            <section aria-label="Aksi review" className={cardClasses}>
                <div className="mb-3">
                    <h2 className="font-display text-base font-bold text-ink">Aksi review</h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Kelola tahap peninjauan dan keputusan untuk respons ini.
                    </p>
                </div>

                <div className="flex flex-col gap-3">
                    {actionError ? (
                        <div
                            role="alert"
                            className="flex flex-col gap-2 rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-xs text-rose-800"
                        >
                            <p className="leading-relaxed">{actionError}</p>
                            {conflict ? (
                                <div>
                                    <Button type="button" variant="secondary" size="sm" onClick={() => router.reload()}>
                                        Muat ulang halaman
                                    </Button>
                                </div>
                            ) : null}
                        </div>
                    ) : null}

                    {!canReview ? (
                        <p className="rounded-xl border border-line bg-canvas/60 px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Mode baca saja: Anda hanya dapat melihat detail respons. Aksi review membutuhkan izin
                            review.
                        </p>
                    ) : null}

                    {!canDecide ? (
                        <p className="rounded-xl border border-line bg-canvas/60 px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Keputusan review (setujui, tolak, atau buka kembali) membutuhkan izin{' '}
                            <span className="font-mono">approve</span>.
                        </p>
                    ) : null}

                    {canReview ? (
                        <>
                            {stage === 'received' ? (
                                <div>
                                    <Button type="button" onClick={() => sendAction('start')} disabled={busy}>
                                        {pendingAction === 'start' ? 'Memulai…' : 'Mulai review'}
                                    </Button>
                                </div>
                            ) : null}

                            {stage === 'in_review' && canDecide ? (
                                <div className="flex flex-col gap-3">
                                    <div className="flex flex-col gap-1.5">
                                        <label
                                            htmlFor={reasonId}
                                            className="text-xs font-semibold tracking-wide text-ink/80 uppercase"
                                        >
                                            Alasan review
                                        </label>
                                        <textarea
                                            id={reasonId}
                                            rows={3}
                                            value={reason}
                                            onChange={(event) => handleReasonChange(event.target.value)}
                                            placeholder="Tuliskan alasan persetujuan atau penolakan…"
                                            disabled={busy}
                                            className={textareaClasses}
                                        />
                                        <p className="text-xs text-muted">
                                            Opsional untuk menyetujui; wajib diisi untuk menolak.
                                        </p>
                                    </div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Button type="button" onClick={() => sendAction('approve')} disabled={busy}>
                                            {pendingAction === 'approve' ? 'Menyetujui…' : 'Setujui'}
                                        </Button>
                                        <Button
                                            type="button"
                                            variant="danger"
                                            onClick={() => sendAction('reject')}
                                            disabled={busy}
                                        >
                                            {pendingAction === 'reject' ? 'Menolak…' : 'Tolak'}
                                        </Button>
                                    </div>
                                </div>
                            ) : null}

                            {isFinalStage && canDecide ? (
                                <div className="flex flex-col gap-3">
                                    <label
                                        htmlFor={ackId}
                                        className="flex cursor-pointer items-start gap-2.5 rounded-xl border border-line bg-canvas/60 px-3 py-2.5 text-sm leading-relaxed text-ink"
                                    >
                                        <input
                                            id={ackId}
                                            type="checkbox"
                                            checked={acknowledged}
                                            onChange={(event) => handleAcknowledgedChange(event.target.checked)}
                                            disabled={busy}
                                            className="mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                                        />
                                        <span>Saya memahami dampak pembukaan kembali</span>
                                    </label>
                                    <div className="flex flex-col gap-1.5">
                                        <label
                                            htmlFor={reasonId}
                                            className="text-xs font-semibold tracking-wide text-ink/80 uppercase"
                                        >
                                            Alasan membuka kembali
                                        </label>
                                        <textarea
                                            id={reasonId}
                                            rows={3}
                                            value={reason}
                                            onChange={(event) => handleReasonChange(event.target.value)}
                                            placeholder="Opsional…"
                                            disabled={busy}
                                            className={textareaClasses}
                                        />
                                    </div>
                                    <div>
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            onClick={() => sendAction('reopen')}
                                            disabled={busy}
                                        >
                                            {pendingAction === 'reopen' ? 'Membuka kembali…' : 'Buka kembali'}
                                        </Button>
                                    </div>
                                </div>
                            ) : null}

                            {stage === 'in_review' && !canDecide ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Respons sedang dalam tahap review. Keputusan akhir membutuhkan izin approve.
                                </p>
                            ) : null}

                            {isFinalStage && !canDecide ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Respons sudah diputuskan. Membuka kembali membutuhkan izin approve.
                                </p>
                            ) : null}

                            {stage !== 'received' && stage !== 'in_review' && !isFinalStage ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Tahap review saat ini tidak memiliki aksi yang tersedia.
                                </p>
                            ) : null}
                        </>
                    ) : null}
                </div>
            </section>

            {canDecide ? (
                <section aria-label="Dokumen respons" className={cardClasses}>
                    <div className="mb-3">
                        <h2 className="font-display text-base font-bold text-ink">Dokumen</h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Terbitkan surat atau dokumen resmi dari respons ini menggunakan template halaman.
                        </p>
                    </div>
                    <Button type="button" onClick={() => setIssueOpen(true)}>
                        Terbitkan Dokumen
                    </Button>
                </section>
            ) : null}

            {issueOpen ? (
                <DocumentIssueModal
                    assetId={assetId}
                    submissionId={submission.id}
                    pageTitle={pageTitle}
                    submissionReceipt={submission.receipt_number}
                    onClose={() => setIssueOpen(false)}
                />
            ) : null}
        </div>
    );
}

import { router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { formatDate, formatDateTime } from '../../lib/format';
import { httpExceptionMessage } from '../../schemas/checkin';
import { formatSubmissionAnswer, resolveReviewErrors } from '../../schemas/responses';
import {
    buildReviewCheckPayload,
    initialReviewCheckDrafts,
    validateReviewChecks,
    type ReviewCheckDraft,
} from '../../schemas/reviewChecks';
import type {
    DiscussionMention,
    DiscussionThread,
    ResponseAbilities,
    ReviewState,
    StaffClarification,
    StageTag,
    Submission,
    SubmissionNote,
} from '../../types';
import DocumentIssueModal from '../documents/DocumentIssueModal';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import ClarificationPanel from './ClarificationPanel';
import DiscussionPanel from './DiscussionPanel';
import ReviewChecksPanel from './ReviewChecksPanel';
import {
    AssignedOfficerBadge,
    ReviewStageBadge,
    SubmissionSlaBadge,
    SubmissionStatusBadge,
    TicketBadges,
    TicketSlaBadge,
} from './SubmissionBadges';

type ReviewAction = 'start' | 'approve' | 'reject' | 'reopen';

const textareaClasses = 'input-field min-h-[92px] py-2.5 leading-relaxed';

const cardClasses = 'card-surface p-5 sm:p-6';

function firstErrorText(errors: Record<string, string | undefined> | null | undefined, fallback: string): string {
    if (!errors) {
        return fallback;
    }

    for (const value of Object.values(errors)) {
        if (typeof value === 'string' && value.trim() !== '') {
            return value.trim();
        }
    }

    return fallback;
}

interface ResponseDetailProps {
    submission: Submission;
    abilities: ResponseAbilities;
    assetId: string;
    pageTitle?: string;
    clarifications: StaffClarification[];
    clarificationStageTags: StageTag[];
    clarificationCanCreate: boolean;
    discussion: DiscussionThread | null;
    discussionMentions: DiscussionMention[];
    notes: SubmissionNote[] | null;
    reviewState: ReviewState | null;
}

export default function ResponseDetail({
    submission,
    abilities,
    assetId,
    pageTitle,
    clarifications,
    clarificationStageTags,
    clarificationCanCreate,
    discussion,
    discussionMentions,
    notes,
    reviewState,
}: ResponseDetailProps) {
    const [reason, setReason] = useState('');
    const [acknowledged, setAcknowledged] = useState(false);
    const [pendingAction, setPendingAction] = useState<ReviewAction | null>(null);
    const [actionError, setActionError] = useState<string | null>(null);
    const [conflict, setConflict] = useState(false);
    const [issueOpen, setIssueOpen] = useState(false);
    const [confirmingRevoke, setConfirmingRevoke] = useState(false);
    const [revoking, setRevoking] = useState(false);
    const [revokeError, setRevokeError] = useState<string | null>(null);
    const [claiming, setClaiming] = useState(false);
    const [note, setNote] = useState('');
    const [noteError, setNoteError] = useState<string | null>(null);
    const [savingNote, setSavingNote] = useState(false);
    const [checkDrafts, setCheckDrafts] = useState<ReviewCheckDraft[]>(() => initialReviewCheckDrafts(reviewState));

    useEffect(() => {
        setCheckDrafts(initialReviewCheckDrafts(reviewState));
    }, [reviewState]);

    const busy = pendingAction !== null || revoking || claiming;
    const stage = (submission.review_stage || '').trim().toLowerCase();
    const isFinalStage = stage === 'approved' || stage === 'rejected' || stage === 'reviewed';
    const answers = Object.values(submission.answers ?? {});
    const canReview = abilities.review;
    const canDecide = abilities.decide;
    const reviewReason = (submission.review_reason ?? '').trim();
    const reasonId = `review-reason-${submission.id}`;
    const ackId = `review-reopen-ack-${submission.id}`;
    const checkedInAt = typeof submission.checked_in_at === 'string' ? submission.checked_in_at.trim() : '';
    const ticketRevokedAt = typeof submission.ticket_revoked_at === 'string' ? submission.ticket_revoked_at.trim() : '';
    const hasTicket = Boolean(submission.has_ticket);
    const hasTicketActivity = hasTicket || checkedInAt !== '' || ticketRevokedAt !== '';
    const hasActiveTicket = hasTicket && ticketRevokedAt === '';
    const canRevokeTicket = canReview && canDecide && hasActiveTicket;
    const checksEditable = canReview && (stage === 'received' || stage === 'in_review');

    function handleSaveNote() {
        if (savingNote) {
            return;
        }
        const trimmed = note.trim();
        if (trimmed === '') {
            setNoteError('Catatan tidak boleh kosong.');
            return;
        }
        setSavingNote(true);
        setNoteError(null);
        router.post(
            `/responses/${assetId}/${submission.id}/notes`,
            { note: trimmed },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setNote('');
                    setNoteError(null);
                },
                onError: (errors) => {
                    setNoteError(firstErrorText(errors, 'Catatan gagal disimpan.'));
                },
                onFinish: () => setSavingNote(false),
            },
        );
    }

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

        let checkPayload: ReturnType<typeof buildReviewCheckPayload> = [];
        if (action !== 'reopen') {
            const checkIssue = validateReviewChecks(checkDrafts, reviewState, action);
            if (checkIssue) {
                setActionError(checkIssue);
                return;
            }
            checkPayload = buildReviewCheckPayload(checkDrafts);
        }

        const payload: {
            action: ReviewAction;
            expected_revision: number;
            reason?: string;
            acknowledge_impact?: boolean;
            checks?: ReturnType<typeof buildReviewCheckPayload>;
        } = {
            action,
            expected_revision: submission.review_revision,
        };

        if (action !== 'start' && trimmedReason !== '') {
            payload.reason = trimmedReason;
        }

        if (action === 'reopen') {
            payload.acknowledge_impact = true;
        }

        if (action !== 'reopen' && checkPayload.length > 0) {
            payload.checks = checkPayload;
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

    function claimTask() {
        if (busy) {
            return;
        }

        setActionError(null);
        setConflict(false);
        setClaiming(true);
        router.post(
            `/responses/${encodeURIComponent(assetId)}/${encodeURIComponent(submission.id)}/claim`,
            {},
            {
                preserveScroll: true,
                onSuccess: () => {
                    setActionError(null);
                    setConflict(false);
                },
                onError: (errors) => {
                    setActionError(firstErrorText(errors, 'Gagal mengklaim tugas. Coba lagi beberapa saat lagi.'));
                },
                onFinish: () => setClaiming(false),
            },
        );
    }

    function revokeTicket() {
        if (busy) {
            return;
        }

        setRevokeError(null);
        setRevoking(true);
        router.post(
            `/responses/${encodeURIComponent(assetId)}/${encodeURIComponent(submission.id)}/ticket/revoke`,
            {},
            {
                preserveScroll: true,
                onStart: () => setRevoking(true),
                onSuccess: () => {
                    setConfirmingRevoke(false);
                    setRevokeError(null);
                },
                onError: (errors) => {
                    setRevokeError(firstErrorText(errors, 'Gagal mencabut tiket. Coba lagi beberapa saat lagi.'));
                },
                onHttpException: (response) => {
                    setRevokeError(
                        httpExceptionMessage(response, 'Gagal mencabut tiket. Coba lagi beberapa saat lagi.'),
                    );
                    return false;
                },
                onNetworkError: () => {
                    setRevokeError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
                },
                onFinish: () => setRevoking(false),
            },
        );
    }

    function cancelRevoke() {
        if (revoking) {
            return;
        }

        setConfirmingRevoke(false);
        setRevokeError(null);
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <section aria-label="Detail respons" className={cardClasses}>
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        <p className="text-xs font-medium text-muted">Nomor receipt</p>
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
                    <div className="flex min-w-0 max-w-full flex-wrap items-center justify-end gap-1.5">
                        <SubmissionStatusBadge status={submission.status} />
                        <ReviewStageBadge stage={submission.review_stage} />
                        <SubmissionSlaBadge submission={submission} />
                        <TicketSlaBadge submission={submission} />
                        <AssignedOfficerBadge submission={submission} />
                        {submission.is_sample ? <Badge tone="warning">Sampel</Badge> : null}
                        <TicketBadges submission={submission} />
                        {canReview && !isFinalStage ? (
                            <Button type="button" variant="secondary" size="sm" onClick={claimTask} disabled={busy}>
                                {claiming ? 'Mengklaim…' : 'Klaim tugas'}
                            </Button>
                        ) : null}
                    </div>
                </div>

                <dl className="mt-4 grid grid-cols-2 gap-2 surface-inset px-3 py-2.5 text-xs sm:grid-cols-4">
                    <div>
                        <dt className="text-xs font-medium text-muted">Status</dt>
                        <dd className="mt-0.5 font-medium break-words text-ink">{submission.status || '—'}</dd>
                    </div>
                    <div>
                        <dt className="text-xs font-medium text-muted">Tahap</dt>
                        <dd className="mt-0.5 font-medium break-words text-ink">{submission.review_stage || '—'}</dd>
                    </div>
                    <div>
                        <dt className="text-xs font-medium text-muted">Revisi review</dt>
                        <dd className="mt-0.5 font-medium text-ink">{submission.review_revision}</dd>
                    </div>
                    <div>
                        <dt className="text-xs font-medium text-muted">Diperbarui</dt>
                        <dd className="mt-0.5 text-ink/85">
                            <time dateTime={submission.updated_at} title={submission.updated_at}>
                                {formatDate(submission.updated_at) || '—'}
                            </time>
                        </dd>
                    </div>
                    {(submission.assigned_officer_name ?? '').trim() !== '' ||
                    (submission.assigned_officer_email ?? '').trim() !== '' ? (
                        <div>
                            <dt className="text-xs font-medium text-muted">Petugas</dt>
                            <dd className="mt-0.5 font-medium break-words text-ink">
                                {(submission.assigned_officer_name ?? '').trim() ||
                                    (submission.assigned_officer_email ?? '').trim()}
                            </dd>
                        </div>
                    ) : null}
                    {typeof submission.sla_remaining_minutes === 'number' && (submission.sla_status ?? '') !== '' ? (
                        <div>
                            <dt className="text-xs font-medium text-muted">SLA</dt>
                            <dd className="mt-0.5 font-medium text-ink">
                                {submission.sla_status === 'breached'
                                    ? 'Terlambat'
                                    : submission.sla_status === 'warning'
                                      ? 'Peringatan'
                                      : 'Normal'}{' '}
                                · {Math.max(0, Math.round(submission.sla_elapsed_minutes ?? 0))} menit terpakai
                            </dd>
                        </div>
                    ) : null}
                    {submission.ticket_sla ? (
                        <div>
                            <dt className="text-xs font-medium text-muted">SLA tiket</dt>
                            <dd className="mt-0.5 font-medium break-words text-ink">
                                {submission.ticket_sla.status === 'breached'
                                    ? 'Terlambat'
                                    : submission.ticket_sla.status === 'warning'
                                      ? 'Peringatan'
                                      : 'Normal'}{' '}
                                ·{' '}
                                {submission.ticket_sla.mode === 'paused'
                                    ? 'dijeda'
                                    : submission.ticket_sla.mode === 'stopped'
                                      ? 'berhenti'
                                      : 'berjalan'}{' '}
                                — {Math.max(0, Math.round(submission.ticket_sla.elapsed_minutes))}/
                                {submission.ticket_sla.target_hours * 60} menit
                                {typeof submission.ticket_sla.due_at === 'string' &&
                                submission.ticket_sla.due_at.trim() !== ''
                                    ? ` · jatuh tempo ${formatDateTime(submission.ticket_sla.due_at) || submission.ticket_sla.due_at}`
                                    : ''}
                            </dd>
                        </div>
                    ) : null}
                </dl>
            </section>

            <section aria-label="Jawaban responden" className={cardClasses}>
                <div className="mb-3">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Jawaban
                    </h2>
                    <p className="mt-1 text-xs text-muted">{answers.length} jawaban tersimpan.</p>
                </div>

                {answers.length === 0 ? (
                    <p className="surface-inset border-dashed px-4 py-5 text-center text-xs text-muted">
                        Belum ada jawaban pada respons ini.
                    </p>
                ) : (
                    <dl className="flex flex-col gap-2.5">
                        {answers.map((answer, index) => {
                            const formatted = formatSubmissionAnswer(answer.value);

                            return (
                                <div key={`${answer.field_id}-${index}`} className="surface-inset px-3 py-2.5">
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
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Riwayat alasan review
                    </h2>
                    <p className="mt-2 surface-inset px-3 py-2.5 text-sm break-words whitespace-pre-wrap text-ink/85">
                        {reviewReason}
                    </p>
                </section>
            ) : null}

            <ReviewChecksPanel
                reviewState={reviewState}
                drafts={checkDrafts}
                editable={checksEditable}
                disabled={busy}
                onChange={setCheckDrafts}
            />

            <section aria-label="Aksi review" className={cardClasses}>
                <div className="mb-3">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Aksi review
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Kelola tahap peninjauan dan keputusan untuk respons ini.
                    </p>
                </div>

                <div className="flex flex-col gap-3">
                    {actionError ? (
                        <div role="alert" className="flex flex-col gap-2 alert alert-danger">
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
                        <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Mode baca saja: Anda hanya dapat melihat detail respons. Aksi review membutuhkan izin
                            review.
                        </p>
                    ) : null}

                    {!canDecide ? (
                        <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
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
                                        <label htmlFor={reasonId} className="text-[12.5px] font-medium text-ink">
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
                                        className="flex cursor-pointer items-start gap-2.5 surface-inset px-3 py-2.5 text-sm leading-relaxed text-ink"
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
                                        <label htmlFor={reasonId} className="text-[12.5px] font-medium text-ink">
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

                            {stage === 'waiting_for_sender' ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Menunggu jawaban klarifikasi dari responden. Keputusan review tersedia setelah
                                    responden menjawab.
                                </p>
                            ) : null}

                            {stage !== 'received' &&
                            stage !== 'in_review' &&
                            stage !== 'waiting_for_sender' &&
                            !isFinalStage ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Tahap review saat ini tidak memiliki aksi yang tersedia.
                                </p>
                            ) : null}
                        </>
                    ) : null}
                </div>
            </section>

            {canDecide && notes !== null ? (
                <section aria-label="Catatan staf" className={cardClasses}>
                    <div className="mb-3">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Catatan staf
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Catatan internal hanya terlihat oleh petugas dan diurutkan dari yang terlama.
                        </p>
                    </div>
                    {notes.length === 0 ? (
                        <p className="surface-inset border-dashed px-3 py-2.5 text-xs text-muted">Belum ada catatan.</p>
                    ) : (
                        <ol className="mb-3 flex flex-col gap-2">
                            {notes.map((item) => (
                                <li key={item.id} className="surface-inset px-3 py-2.5">
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <span className="text-xs font-semibold text-ink">{item.author_name}</span>
                                        <time
                                            dateTime={item.created_at}
                                            title={item.created_at}
                                            className="text-xs text-muted"
                                        >
                                            {formatDateTime(item.created_at) || item.created_at}
                                        </time>
                                    </div>
                                    <p className="mt-1 text-sm leading-relaxed break-words whitespace-pre-wrap text-ink">
                                        {item.note}
                                    </p>
                                </li>
                            ))}
                        </ol>
                    )}
                    <div className="flex flex-col gap-2">
                        <label htmlFor={`staff-note-${submission.id}`} className="field-label">
                            Tambah catatan
                        </label>
                        <textarea
                            id={`staff-note-${submission.id}`}
                            value={note}
                            onChange={(event) => {
                                setNote(event.target.value);
                                if (noteError) {
                                    setNoteError(null);
                                }
                            }}
                            rows={3}
                            maxLength={5000}
                            disabled={savingNote || busy}
                            placeholder="Tulis catatan internal untuk tim…"
                            className={textareaClasses}
                            aria-invalid={noteError ? true : undefined}
                        />
                        {noteError ? (
                            <p role="alert" className="text-xs text-[var(--danger-ink)]">
                                {noteError}
                            </p>
                        ) : null}
                        <div>
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={handleSaveNote}
                                disabled={savingNote || busy}
                            >
                                {savingNote ? 'Menyimpan…' : 'Simpan catatan'}
                            </Button>
                        </div>
                    </div>
                </section>
            ) : null}

            <ClarificationPanel
                assetId={assetId}
                submission={submission}
                clarifications={clarifications}
                stageTags={clarificationStageTags}
                canCreate={clarificationCanCreate}
            />

            {discussion ? (
                <DiscussionPanel
                    assetId={assetId}
                    submission={submission}
                    thread={discussion}
                    mentionCandidates={discussionMentions}
                />
            ) : null}

            {hasTicketActivity ? (
                <section aria-label="Tiket dan check-in" className={cardClasses}>
                    <div className="mb-3">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Tiket &amp; check-in
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Status tiket peserta untuk check-in di lokasi.
                        </p>
                    </div>

                    <div className="flex flex-col gap-3">
                        <div className="flex flex-wrap items-center gap-2">
                            <TicketBadges submission={submission} />
                        </div>

                        {checkedInAt !== '' || ticketRevokedAt !== '' ? (
                            <dl className="flex flex-col gap-2 surface-inset px-3 py-2.5 text-xs">
                                {checkedInAt !== '' ? (
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <dt className="font-medium text-muted">Waktu check-in</dt>
                                        <dd className="text-ink">
                                            <time dateTime={checkedInAt} title={checkedInAt}>
                                                {formatDateTime(checkedInAt) || checkedInAt}
                                            </time>
                                        </dd>
                                    </div>
                                ) : null}
                                {ticketRevokedAt !== '' ? (
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <dt className="font-medium text-muted">Waktu pencabutan tiket</dt>
                                        <dd className="text-ink">
                                            <time dateTime={ticketRevokedAt} title={ticketRevokedAt}>
                                                {formatDateTime(ticketRevokedAt) || ticketRevokedAt}
                                            </time>
                                        </dd>
                                    </div>
                                ) : null}
                            </dl>
                        ) : null}

                        {revokeError ? (
                            <div role="alert" className="flex flex-col gap-2 alert alert-danger">
                                <p className="leading-relaxed">{revokeError}</p>
                            </div>
                        ) : null}

                        {canRevokeTicket ? (
                            confirmingRevoke ? (
                                <div
                                    role="alertdialog"
                                    aria-label="Konfirmasi cabut tiket"
                                    className="flex flex-col gap-2 alert alert-danger"
                                >
                                    <p className="leading-relaxed">
                                        Cabut tiket pengajuan ini? Tiket tidak bisa dipakai check-in lagi.
                                    </p>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Button
                                            type="button"
                                            variant="danger"
                                            size="sm"
                                            onClick={revokeTicket}
                                            disabled={busy}
                                            aria-busy={revoking || undefined}
                                        >
                                            {revoking ? 'Mencabut…' : 'Ya, cabut tiket'}
                                        </Button>
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="sm"
                                            onClick={cancelRevoke}
                                            disabled={busy}
                                        >
                                            Batal
                                        </Button>
                                    </div>
                                </div>
                            ) : (
                                <div>
                                    <Button
                                        type="button"
                                        variant="danger"
                                        size="sm"
                                        onClick={() => {
                                            setRevokeError(null);
                                            setConfirmingRevoke(true);
                                        }}
                                        disabled={busy}
                                    >
                                        Cabut tiket
                                    </Button>
                                </div>
                            )
                        ) : hasActiveTicket ? (
                            <p className="text-xs leading-relaxed text-muted">
                                Pencabutan tiket membutuhkan izin <span className="font-mono">responses</span> dan{' '}
                                <span className="font-mono">approve</span>.
                            </p>
                        ) : null}
                    </div>
                </section>
            ) : null}

            {canDecide ? (
                <section aria-label="Dokumen respons" className={cardClasses}>
                    <div className="mb-3">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Dokumen
                        </h2>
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

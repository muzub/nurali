import { router } from '@inertiajs/react';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';

import {
    jobActionPayload,
    jobStepsLabel,
    needsDuplicateConfirmation,
    normalizeJobStatus,
    resolveJobErrors,
    resolveJobHttpException,
    type JobAction,
    type JobActionFailure,
} from '../../lib/operationJobs';
import type { JobItem } from '../../types';
import Button from '../ui/Button';
import { JobKindBadge, JobStatusBadge } from './JobBadges';

interface JobActionDialogProps {
    item: JobItem;
    action: JobAction;
    onClose: () => void;
}

const FOCUSABLE_SELECTOR =
    'button:not([disabled]), input:not([disabled]), [href], select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const DUPLICATE_ACK_ID = 'job-action-duplicate-ack';
const NETWORK_ERROR = 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.';

function dialogTitle(action: JobAction): string {
    return action === 'cancel' ? 'Batalkan job ini?' : 'Jadwalkan ulang job ini?';
}

function dialogDescription(item: JobItem, action: JobAction): string {
    if (action === 'cancel') {
        return 'Job yang masih antre atau sedang diproses akan dihentikan dan tidak dilanjutkan lagi. Job yang sudah selesai atau gagal tidak terpengaruh.';
    }

    const kind = normalizeJobStatus(item.kind);

    if (kind === 'email') {
        return 'Job pengiriman email akan dijadwalkan ulang ke antrean. Jika email sebelumnya ternyata sudah terkirim, penerima dapat menerima email yang sama lebih dari sekali.';
    }

    if (kind === 'export') {
        return 'Job ekspor akan dijadwalkan ulang ke antrean untuk diproses ulang dari awal.';
    }

    return 'Job akan dijadwalkan ulang ke antrean untuk diproses kembali.';
}

function BlockIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            className={className}
            aria-hidden="true"
        >
            <circle cx="12" cy="12" r="8.5" />
            <path d="m6.2 6.2 11.6 11.6" />
        </svg>
    );
}

function RetryIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <path d="M19.5 12a7.5 7.5 0 1 1-2.3-5.4" />
            <path d="M19.5 4.5v4.2h-4.2" />
        </svg>
    );
}

export default function JobActionDialog({ item, action, onClose }: JobActionDialogProps) {
    const [confirmDuplicate, setConfirmDuplicate] = useState(false);
    const [duplicateRisk, setDuplicateRisk] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [submitting, setSubmitting] = useState(false);
    const dialogRef = useRef<HTMLDivElement>(null);
    const previousFocusRef = useRef<HTMLElement | null>(null);

    const isCancel = action === 'cancel';
    const code = typeof item.code === 'string' ? item.code.trim() : '';
    const jobId = typeof item.id === 'string' ? item.id.trim() : '';
    const showDuplicateConfirm = action === 'retry' && (needsDuplicateConfirmation(item, action) || duplicateRisk);

    useEffect(() => {
        previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        const previousOverflow = document.body.style.overflow;
        document.body.style.overflow = 'hidden';
        const focusTimer = window.setTimeout(() => dialogRef.current?.focus(), 0);

        return () => {
            window.clearTimeout(focusTimer);
            document.body.style.overflow = previousOverflow;

            if (previousFocusRef.current?.isConnected) {
                previousFocusRef.current.focus();
            }
        };
    }, []);

    function requestClose() {
        if (submitting) {
            return;
        }

        onClose();
    }

    function applyFailure(failure: JobActionFailure) {
        setError(failure.message);

        if (failure.duplicateRisk) {
            setDuplicateRisk(true);
        }
    }

    function handleDuplicateChange(checked: boolean) {
        setConfirmDuplicate(checked);

        if (error !== null) {
            setError(null);
        }
    }

    function submit() {
        if (submitting) {
            return;
        }

        setError(null);

        const payload = jobActionPayload(item, action === 'retry' && showDuplicateConfirm && confirmDuplicate);
        const fallback = isCancel
            ? 'Gagal membatalkan job. Coba lagi beberapa saat lagi.'
            : 'Gagal menjadwalkan ulang job. Coba lagi beberapa saat lagi.';
        const url = `/operations/jobs/${encodeURIComponent(item.kind)}/${encodeURIComponent(item.id)}/${action}`;

        router.post(url, payload, {
            preserveScroll: true,
            preserveState: true,
            onStart: () => {
                setSubmitting(true);
                setError(null);
            },
            onSuccess: () => onClose(),
            onError: (errors) => applyFailure(resolveJobErrors(errors, fallback)),
            onHttpException: (response) => {
                applyFailure(resolveJobHttpException(response, fallback));

                return false;
            },
            onNetworkError: () => {
                setError(NETWORK_ERROR);

                return false;
            },
            onFinish: () => setSubmitting(false),
        });
    }

    function handleDialogKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (event.key === 'Escape') {
            event.preventDefault();
            requestClose();

            return;
        }

        if (event.key !== 'Tab') {
            return;
        }

        const container = dialogRef.current;

        if (!container) {
            return;
        }

        const focusable = Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));

        if (focusable.length === 0) {
            event.preventDefault();
            container.focus();

            return;
        }

        const first = focusable[0];
        const last = focusable[focusable.length - 1];

        if (!container.contains(document.activeElement)) {
            event.preventDefault();
            first.focus();
        } else if (event.shiftKey && (document.activeElement === first || document.activeElement === container)) {
            event.preventDefault();
            last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
            event.preventDefault();
            first.focus();
        }
    }

    return (
        <div
            className="ui-overlay animate-fade-in fixed inset-0 z-50 flex items-end justify-center p-0 sm:items-center sm:p-4"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) {
                    requestClose();
                }
            }}
        >
            <div
                ref={dialogRef}
                role="alertdialog"
                aria-modal="true"
                aria-labelledby="job-action-dialog-title"
                aria-describedby="job-action-dialog-description"
                tabIndex={-1}
                onKeyDown={handleDialogKeyDown}
                className="ui-dialog animate-scale-in relative flex max-h-[92vh] w-full max-w-md flex-col gap-5 overflow-y-auto rounded-t-[var(--r-xl)] p-6 outline-none sm:rounded-[var(--r-xl)] sm:p-7"
            >
                <div className="flex items-start gap-3.5">
                    <span
                        aria-hidden="true"
                        className={`flex h-11 w-11 shrink-0 items-center justify-center rounded-[var(--r-md)] border ${
                            isCancel
                                ? 'border-[color-mix(in_srgb,var(--danger)_26%,var(--border))] bg-[color-mix(in_srgb,var(--danger)_10%,var(--surface))] text-[var(--danger-ink)]'
                                : 'border-[color-mix(in_srgb,var(--primary)_22%,var(--border))] bg-[color-mix(in_srgb,var(--primary)_10%,var(--surface))] text-primary'
                        }`}
                    >
                        {isCancel ? <BlockIcon className="h-5 w-5" /> : <RetryIcon className="h-5 w-5" />}
                    </span>
                    <div className="min-w-0">
                        <h2
                            id="job-action-dialog-title"
                            className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink"
                        >
                            {dialogTitle(action)}
                        </h2>
                        <p id="job-action-dialog-description" className="mt-1.5 text-[15px] leading-relaxed text-muted">
                            {dialogDescription(item, action)}
                        </p>
                    </div>
                </div>

                <dl className="surface-inset flex flex-col gap-2 p-4 text-[13px]">
                    <div className="flex items-center justify-between gap-3">
                        <dt className="shrink-0 text-muted">Jenis</dt>
                        <dd>
                            <JobKindBadge kind={item.kind} />
                        </dd>
                    </div>
                    <div className="flex items-start justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 pt-0.5 text-muted">Job ID</dt>
                        <dd className="min-w-0 text-right">
                            <code
                                title={jobId}
                                className="font-mono text-[11px] leading-snug break-all text-ink select-all"
                            >
                                {jobId || '—'}
                            </code>
                        </dd>
                    </div>
                    <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 text-muted">Status</dt>
                        <dd>
                            <JobStatusBadge status={item.status} />
                        </dd>
                    </div>
                    <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 text-muted">Langkah</dt>
                        <dd className="text-right font-medium text-ink tabular-nums">{jobStepsLabel(item)}</dd>
                    </div>
                    {code !== '' ? (
                        <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                            <dt className="shrink-0 text-muted">Kode error</dt>
                            <dd className="min-w-0 text-right">
                                <code
                                    title={code}
                                    className="inline-block max-w-full rounded-[var(--r-sm)] border border-[color-mix(in_srgb,var(--danger)_26%,var(--border))] bg-[color-mix(in_srgb,var(--danger)_10%,var(--surface))] px-1.5 py-0.5 font-mono text-xs leading-snug font-medium break-all text-[var(--danger-ink)]"
                                >
                                    {code}
                                </code>
                            </dd>
                        </div>
                    ) : null}
                </dl>

                {showDuplicateConfirm ? (
                    <label
                        htmlFor={DUPLICATE_ACK_ID}
                        className={`flex items-start gap-3 surface-inset px-3.5 py-3 text-[13px] leading-relaxed text-ink transition-colors ${
                            submitting ? 'cursor-not-allowed opacity-60' : 'cursor-pointer hover:bg-black/[0.035]'
                        }`}
                    >
                        <input
                            id={DUPLICATE_ACK_ID}
                            type="checkbox"
                            checked={confirmDuplicate}
                            onChange={(event) => handleDuplicateChange(event.target.checked)}
                            disabled={submitting}
                            className="mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                        />
                        <span>
                            <span className="font-medium">Konfirmasi kemungkinan pengiriman ganda</span>
                            <span className="mt-0.5 block text-xs leading-relaxed text-muted">
                                Saya memahami email ini mungkin sudah terkirim sebelumnya dan tetap ingin mencoba lagi.
                            </span>
                        </span>
                    </label>
                ) : null}

                {error !== null ? (
                    <p role="alert" className="alert alert-danger">
                        {error}
                    </p>
                ) : null}

                <div className="flex flex-col-reverse gap-2 sm:flex-row sm:items-center sm:justify-end">
                    <Button type="button" variant="secondary" onClick={requestClose} disabled={submitting}>
                        {isCancel ? 'Tutup' : 'Batal'}
                    </Button>
                    <Button
                        type="button"
                        variant={isCancel ? 'danger' : 'primary'}
                        onClick={submit}
                        disabled={submitting}
                        aria-busy={submitting || undefined}
                    >
                        {submitting ? 'Memproses…' : isCancel ? 'Batalkan job' : 'Jadwalkan ulang'}
                    </Button>
                </div>
            </div>
        </div>
    );
}

import { useState, type FormEvent } from 'react';

import { formatDateTime } from '../../lib/format';
import { parsePublicVerification, verificationErrorMessage } from '../../schemas/checkin';
import { parseApiError } from '../../schemas/publicPage';
import type { PublicReceiptVerification, PublicVerificationKind } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';

type BadgeTone = 'neutral' | 'success' | 'info' | 'warning' | 'danger' | 'primary';

interface PublicVerifyPanelProps {
    slug: string;
}

interface VerificationResult {
    kind: PublicVerificationKind;
    data: PublicReceiptVerification;
}

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

function toneFor(value: string): BadgeTone | null {
    if (value === '') {
        return null;
    }

    if (
        ['approved', 'accepted', 'completed', 'success', 'verified', 'active', 'checked_in', 'checked-in'].includes(
            value,
        )
    ) {
        return 'success';
    }

    if (['rejected', 'declined', 'revoked', 'expired', 'failed', 'cancelled', 'canceled'].includes(value)) {
        return 'danger';
    }

    if (['pending', 'waiting'].includes(value)) {
        return 'warning';
    }

    if (['in_review', 'in review', 'processing', 'received', 'submitted'].includes(value)) {
        return 'info';
    }

    return null;
}

function verificationTone(category: string, status: string): BadgeTone {
    return toneFor(category.trim().toLowerCase()) ?? toneFor(status.trim().toLowerCase()) ?? ('neutral' as const);
}

export default function PublicVerifyPanel({ slug }: PublicVerifyPanelProps) {
    const [mode, setMode] = useState<PublicVerificationKind>('receipt');
    const [receiptValue, setReceiptValue] = useState('');
    const [ticketValue, setTicketValue] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const [result, setResult] = useState<VerificationResult | null>(null);
    const [error, setError] = useState<string | null>(null);

    const inputValue = mode === 'receipt' ? receiptValue : ticketValue;
    const trimmedValue = inputValue.trim();
    const isReceipt = mode === 'receipt';
    const inputId = 'public-verify-input';
    const hintId = 'public-verify-input-hint';

    function switchMode(next: PublicVerificationKind) {
        if (submitting || next === mode) {
            return;
        }

        setMode(next);
        setResult(null);
        setError(null);
    }

    function handleInputChange(value: string) {
        if (mode === 'receipt') {
            setReceiptValue(value);
        } else {
            setTicketValue(value);
        }

        if (error) {
            setError(null);
        }

        if (result) {
            setResult(null);
        }
    }

    async function verify(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (submitting) {
            return;
        }

        const query = trimmedValue;

        if (query === '') {
            setResult(null);
            setError(isReceipt ? 'Masukkan nomor receipt terlebih dahulu.' : 'Masukkan token tiket terlebih dahulu.');
            return;
        }

        const activeMode = mode;

        setSubmitting(true);
        setResult(null);
        setError(null);

        try {
            const segment = activeMode === 'receipt' ? 'receipts' : 'tickets';
            const response = await fetch(
                `/api/v1/public/pages/${encodeURIComponent(slug)}/${segment}/${encodeURIComponent(query)}`,
                {
                    method: 'GET',
                    headers: { Accept: 'application/json' },
                    credentials: 'omit',
                    cache: 'no-store',
                },
            );
            const body = await readJson(response);

            if (response.ok) {
                const parsed = parsePublicVerification(body, activeMode);

                if (!parsed) {
                    setError('Respons server tidak valid. Coba lagi beberapa saat lagi.');
                    return;
                }

                setResult({ kind: activeMode, data: parsed });
                return;
            }

            const err = parseApiError(body);
            setError(verificationErrorMessage(activeMode, response.status, err));
        } catch {
            setError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setSubmitting(false);
        }
    }

    return (
        <section
            aria-label="Verifikasi receipt dan tiket"
            className="rounded-[var(--r-lg)] border border-black/5 bg-white p-6 shadow-float sm:p-8"
        >
            <div className="flex items-start gap-3">
                <span
                    className="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-primary/10 text-primary"
                    aria-hidden="true"
                >
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" className="h-5 w-5">
                        <path
                            d="M12 3.5 5.5 6v5.2c0 4.1 2.7 7.6 6.5 9.3 3.8-1.7 6.5-5.2 6.5-9.3V6L12 3.5Z"
                            strokeLinejoin="round"
                        />
                        <path d="m9 12.2 2.1 2.1 4-4.2" strokeLinecap="round" strokeLinejoin="round" />
                    </svg>
                </span>
                <div className="min-w-0">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Verifikasi receipt &amp; tiket
                    </h2>
                    <p className="mt-1 text-sm leading-relaxed text-muted">
                        Periksa keaslian receipt atau tiket tanpa perlu masuk.
                    </p>
                </div>
            </div>

            <div role="tablist" aria-label="Jenis verifikasi" className="segmented mt-4 w-fit max-w-full">
                <button
                    type="button"
                    role="tab"
                    id="public-verify-tab-receipt"
                    aria-selected={isReceipt}
                    aria-controls="public-verify-panel"
                    disabled={submitting}
                    onClick={() => switchMode('receipt')}
                    className={`segmented-item disabled:cursor-not-allowed disabled:opacity-60 ${
                        isReceipt ? 'segmented-item-active' : 'segmented-item-idle'
                    }`}
                >
                    Receipt
                </button>
                <button
                    type="button"
                    role="tab"
                    id="public-verify-tab-ticket"
                    aria-selected={!isReceipt}
                    aria-controls="public-verify-panel"
                    disabled={submitting}
                    onClick={() => switchMode('ticket')}
                    className={`segmented-item disabled:cursor-not-allowed disabled:opacity-60 ${
                        !isReceipt ? 'segmented-item-active' : 'segmented-item-idle'
                    }`}
                >
                    Tiket
                </button>
            </div>

            <form
                id="public-verify-panel"
                role="tabpanel"
                aria-labelledby={isReceipt ? 'public-verify-tab-receipt' : 'public-verify-tab-ticket'}
                onSubmit={verify}
                noValidate
                className="mt-4 flex flex-col gap-3"
            >
                <div className="flex flex-col gap-1.5">
                    <label htmlFor={inputId} className="field-label">
                        {isReceipt ? 'Nomor receipt' : 'Token tiket'}
                    </label>
                    <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
                        <input
                            id={inputId}
                            name={isReceipt ? 'receipt' : 'ticket'}
                            type="text"
                            value={inputValue}
                            onChange={(event) => handleInputChange(event.target.value)}
                            placeholder={isReceipt ? 'RC-2026-...' : 'tt_...'}
                            autoComplete="off"
                            autoCapitalize="off"
                            spellCheck={false}
                            disabled={submitting}
                            aria-describedby={hintId}
                            className="input-field h-11 font-mono sm:flex-1"
                        />
                        <Button type="submit" disabled={submitting || trimmedValue === ''} className="w-full sm:w-auto">
                            {submitting ? 'Memverifikasi…' : 'Verifikasi'}
                        </Button>
                    </div>
                    <p id={hintId} className="text-[13px] leading-snug text-muted">
                        {isReceipt
                            ? 'Masukkan nomor receipt yang tertera pada bukti pengiriman.'
                            : 'Tempel token tiket yang diawali tt_ dari bukti pengiriman.'}
                    </p>
                </div>
            </form>

            {error ? (
                <div
                    role="alert"
                    className="mt-4 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                >
                    {error}
                </div>
            ) : null}

            {result ? (
                <section
                    aria-label="Hasil verifikasi"
                    aria-live="polite"
                    className="animate-fade-in mt-4 flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.025] p-4 sm:p-5"
                >
                    <div className="flex flex-wrap items-start justify-between gap-2">
                        <div className="min-w-0">
                            <p className="text-xs font-medium text-muted">
                                {result.kind === 'receipt' ? 'Receipt terverifikasi' : 'Tiket terverifikasi'}
                            </p>
                            <h3 className="mt-0.5 font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                {result.data.asset_title.trim() || 'Halaman tanpa judul'}
                            </h3>
                        </div>
                        <Badge tone={verificationTone(result.data.status_category, result.data.status)}>
                            {result.data.status_label.trim() || result.data.status.trim() || 'Terkirim'}
                        </Badge>
                    </div>

                    <dl className="flex flex-col gap-3 text-sm sm:flex-row sm:flex-wrap sm:gap-x-6">
                        <div className="min-w-0">
                            <dt className="text-xs font-medium text-muted">Nomor receipt</dt>
                            <dd className="mt-0.5 font-mono text-sm font-semibold break-all text-ink">
                                {result.data.receipt_number}
                            </dd>
                        </div>
                        <div>
                            <dt className="text-xs font-medium text-muted">Waktu pengiriman</dt>
                            <dd className="mt-0.5 text-ink">
                                {result.data.submitted_at.trim() !== '' ? (
                                    <time dateTime={result.data.submitted_at} title={result.data.submitted_at}>
                                        {formatDateTime(result.data.submitted_at) || result.data.submitted_at}
                                    </time>
                                ) : (
                                    '—'
                                )}
                            </dd>
                        </div>
                        <div>
                            <dt className="text-xs font-medium text-muted">Versi form</dt>
                            <dd className="mt-0.5 text-ink">
                                {result.data.version > 0 ? `v${result.data.version}` : '—'}
                            </dd>
                        </div>
                        {result.data.slug.trim() !== '' ? (
                            <div className="min-w-0">
                                <dt className="text-xs font-medium text-muted">Halaman</dt>
                                <dd className="mt-0.5 font-mono text-xs break-all text-ink/80">
                                    /p/{result.data.slug}
                                </dd>
                            </div>
                        ) : null}
                    </dl>
                </section>
            ) : null}
        </section>
    );
}

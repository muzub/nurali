import { router, usePage } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { formatDateTime } from '../../lib/format';
import type { SharedPageProps, StaffClarification, StageTag, Submission } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';

interface ClarificationPanelProps {
    assetId: string;
    submission: Submission;
    clarifications: StaffClarification[];
    stageTags: StageTag[];
    canCreate: boolean;
}

function firstError(errors: Record<string, string | undefined>, fallback: string): string {
    for (const value of Object.values(errors)) {
        if (typeof value === 'string' && value.trim() !== '') {
            return value.trim();
        }
    }
    return fallback;
}

function formatFileSize(bytes: number): string {
    if (bytes >= 1024 * 1024) {
        return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    }
    if (bytes >= 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${bytes} B`;
}

export default function ClarificationPanel({
    assetId,
    submission,
    clarifications,
    stageTags,
    canCreate,
}: ClarificationPanelProps) {
    const page = usePage<SharedPageProps>();
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const flashLink = typeof flash.clarification_link === 'string' ? flash.clarification_link : '';

    const [message, setMessage] = useState('');
    const [recipientName, setRecipientName] = useState('');
    const [recipientPhone, setRecipientPhone] = useState('');
    const [ttlDays, setTtlDays] = useState('7');
    const [stageTagId, setStageTagId] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [copied, setCopied] = useState(false);

    const stage = (submission.review_stage || '').trim().toLowerCase();
    const canRequest = canCreate && stage === 'in_review';

    async function copyLink() {
        if (flashLink === '') {
            return;
        }
        try {
            await navigator.clipboard.writeText(flashLink);
            setCopied(true);
            window.setTimeout(() => setCopied(false), 2000);
        } catch {
            setCopied(false);
        }
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!canRequest || submitting) {
            return;
        }
        const trimmedMessage = message.trim();
        if (trimmedMessage === '') {
            setError('Pesan klarifikasi wajib diisi.');
            return;
        }
        setError(null);
        setSubmitting(true);
        const parsedTtl = Number(ttlDays);
        router.post(
            `/responses/${assetId}/${submission.id}/clarifications`,
            {
                expected_revision: submission.review_revision,
                officer_message: trimmedMessage,
                recipient_name: recipientName.trim() === '' ? null : recipientName.trim(),
                recipient_phone: recipientPhone.trim() === '' ? null : recipientPhone.trim(),
                ttl_days: Number.isFinite(parsedTtl) ? parsedTtl : 7,
                stage_tag_id: stageTagId === '' ? null : stageTagId,
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setMessage('');
                    setRecipientName('');
                    setRecipientPhone('');
                    setStageTagId('');
                    setError(null);
                },
                onError: (errors) => setError(firstError(errors, 'Permintaan klarifikasi gagal dibuat.')),
                onFinish: () => setSubmitting(false),
            },
        );
    }

    return (
        <section aria-label="Klarifikasi responden" className="card-surface p-5 sm:p-6">
            <div className="mb-3">
                <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Klarifikasi
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Minta informasi tambahan kepada responden melalui tautan aman sekali jawab.
                </p>
            </div>

            <div className="flex flex-col gap-3">
                {flashLink !== '' ? (
                    <div className="flex flex-col gap-2 surface-inset px-3 py-2.5">
                        <p className="text-xs font-semibold text-ink">Tautan klarifikasi terbaru</p>
                        <code className="font-mono text-xs break-all text-ink/85">{flashLink}</code>
                        <div className="flex flex-wrap items-center gap-2">
                            <Button type="button" variant="secondary" size="sm" onClick={() => void copyLink()}>
                                {copied ? 'Tersalin' : 'Salin tautan'}
                            </Button>
                            <a href={flashLink} target="_blank" rel="noreferrer" className={buttonClassesLink()}>
                                Buka halaman responden
                            </a>
                        </div>
                        <p className="text-xs text-muted">
                            Tautan hanya ditampilkan sekali di sini. Bagikan kepada responden sebelum menutup halaman.
                        </p>
                    </div>
                ) : null}

                {clarifications.length === 0 ? (
                    <p className="surface-inset border-dashed px-4 py-4 text-center text-xs text-muted">
                        Belum ada permintaan klarifikasi untuk respons ini.
                    </p>
                ) : (
                    <ol className="flex flex-col gap-2.5">
                        {clarifications.map((clarification) => {
                            const submitted = clarification.status === 'submitted';
                            const files = clarification.files ?? [];
                            return (
                                <li key={clarification.id} className="flex flex-col gap-2 surface-inset px-3 py-2.5">
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <div className="flex flex-wrap items-center gap-1.5">
                                            <Badge tone={submitted ? 'success' : 'warning'}>
                                                {submitted ? 'Sudah dijawab' : 'Menunggu jawaban'}
                                            </Badge>
                                            {clarification.viewed_at ? <Badge tone="info">Sudah dibaca</Badge> : null}
                                        </div>
                                        <time
                                            dateTime={clarification.created_at}
                                            title={clarification.created_at}
                                            className="text-xs text-muted"
                                        >
                                            {formatDateTime(clarification.created_at) || clarification.created_at}
                                        </time>
                                    </div>
                                    <div className="text-xs text-muted">
                                        Kepada{' '}
                                        <span className="font-medium text-ink">
                                            {clarification.recipient_name || 'Respondent'}
                                        </span>
                                        {clarification.recipient_phone.trim() !== '' ? (
                                            <> · {clarification.recipient_phone}</>
                                        ) : null}
                                        {' · '}oleh {clarification.officer_name || 'Petugas'}
                                    </div>
                                    <p className="text-sm break-words whitespace-pre-wrap text-ink">
                                        {clarification.officer_message}
                                    </p>
                                    {files.length > 0 ? (
                                        <ul className="flex flex-wrap gap-2">
                                            {files.map((file) => (
                                                <li key={file.file_id}>
                                                    <a
                                                        href={`/responses/${assetId}/${submission.id}/clarifications/files/${file.file_id}`}
                                                        target="_blank"
                                                        rel="noreferrer"
                                                        className="chip text-xs"
                                                        title={`${file.original_filename} (${formatFileSize(file.file_size)})`}
                                                    >
                                                        {file.original_filename} · {formatFileSize(file.file_size)}
                                                    </a>
                                                </li>
                                            ))}
                                        </ul>
                                    ) : null}
                                    {submitted ? (
                                        <div className="rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] px-3 py-2">
                                            <p className="text-xs font-semibold text-muted">Jawaban responden</p>
                                            <p className="mt-1 text-sm break-words whitespace-pre-wrap text-ink">
                                                {clarification.reply_text.trim() || '(tanpa teks)'}
                                            </p>
                                            {clarification.submitted_at ? (
                                                <p className="mt-1 text-xs text-muted">
                                                    Dijawab{' '}
                                                    {formatDateTime(clarification.submitted_at) ||
                                                        clarification.submitted_at}
                                                </p>
                                            ) : null}
                                        </div>
                                    ) : (
                                        <p className="text-xs text-muted">
                                            Berlaku sampai{' '}
                                            {formatDateTime(clarification.expires_at) || clarification.expires_at}
                                        </p>
                                    )}
                                </li>
                            );
                        })}
                    </ol>
                )}

                {canRequest ? (
                    <form
                        onSubmit={handleSubmit}
                        noValidate
                        className="flex flex-col gap-3 border-t border-[var(--border)] pt-4"
                    >
                        <h3 className="text-sm font-semibold text-ink">Minta klarifikasi baru</h3>
                        {error ? (
                            <p role="alert" className="alert alert-danger">
                                {error}
                            </p>
                        ) : null}
                        <TextareaField
                            id={`clarification-message-${submission.id}`}
                            label="Pesan untuk responden"
                            placeholder="Tuliskan informasi atau dokumen yang perlu dilengkapi…"
                            value={message}
                            onChange={(event) => {
                                setMessage(event.target.value);
                                if (error) setError(null);
                            }}
                            maxLength={2000}
                            required
                            rows={4}
                            disabled={submitting}
                        />
                        <div className="grid gap-3 sm:grid-cols-2">
                            <TextField
                                id={`clarification-name-${submission.id}`}
                                label="Nama penerima"
                                placeholder="Respondent"
                                value={recipientName}
                                onChange={(event) => setRecipientName(event.target.value)}
                                maxLength={200}
                                disabled={submitting}
                                autoComplete="off"
                            />
                            <TextField
                                id={`clarification-phone-${submission.id}`}
                                label="Nomor telepon"
                                placeholder="Opsional, contoh 0812 3456 789"
                                value={recipientPhone}
                                onChange={(event) => setRecipientPhone(event.target.value)}
                                maxLength={32}
                                disabled={submitting}
                                autoComplete="off"
                            />
                        </div>
                        <div className="grid gap-3 sm:grid-cols-2">
                            <FieldShell id={`clarification-ttl-${submission.id}`} label="Masa berlaku tautan">
                                <select
                                    id={`clarification-ttl-${submission.id}`}
                                    value={ttlDays}
                                    onChange={(event) => setTtlDays(event.target.value)}
                                    disabled={submitting}
                                    className="select-field h-11"
                                >
                                    {[1, 2, 3, 4, 5, 6, 7].map((days) => (
                                        <option key={days} value={String(days)}>
                                            {days} hari
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>
                            <FieldShell id={`clarification-stage-${submission.id}`} label="Tahap setelah permintaan">
                                <select
                                    id={`clarification-stage-${submission.id}`}
                                    value={stageTagId}
                                    onChange={(event) => setStageTagId(event.target.value)}
                                    disabled={submitting || stageTags.length === 0}
                                    className="select-field h-11"
                                >
                                    <option value="">
                                        {stageTags.length === 0 ? 'Belum ada stage tag' : 'Pertahankan tahap saat ini'}
                                    </option>
                                    {stageTags.map((tag) => (
                                        <option key={tag.id} value={tag.id}>
                                            #{tag.position} {tag.name}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>
                        </div>
                        <div>
                            <Button type="submit" disabled={submitting}>
                                {submitting ? 'Membuat…' : 'Buat tautan klarifikasi'}
                            </Button>
                        </div>
                    </form>
                ) : stage === 'waiting_for_sender' ? (
                    <p className="text-xs leading-relaxed text-muted">
                        Menunggu jawaban klarifikasi dari responden. Tautan klarifikasi dapat dibuat lagi setelah
                        responden menjawab.
                    </p>
                ) : stage === 'in_review' && !canCreate ? (
                    <p className="text-xs leading-relaxed text-muted">
                        Membuat klarifikasi membutuhkan izin <span className="font-mono">responses</span> dan{' '}
                        <span className="font-mono">approve</span>.
                    </p>
                ) : null}
            </div>
        </section>
    );
}

function buttonClassesLink(): string {
    return 'btn btn-secondary btn-sm';
}

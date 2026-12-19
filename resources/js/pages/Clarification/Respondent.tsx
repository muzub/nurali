import { Head } from '@inertiajs/react';
import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from 'react';

import Badge from '../../components/ui/Badge';
import Button from '../../components/ui/Button';
import { formatDateTime } from '../../lib/format';
import type { ClarificationFile, PublicClarification, PublicReply } from '../../types';

interface RespondentClarificationProps {
    token: string;
    initial: PublicClarification | null;
    error_code: string | null;
    error_message: string | null;
}

const MAX_UPLOAD_BYTES = 10 * 1024 * 1024;

function formatFileSize(bytes: number): string {
    if (bytes >= 1024 * 1024) {
        return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    }
    if (bytes >= 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${bytes} B`;
}

function errorPageMessage(code: string | null, fallback: string | null): string {
    switch ((code ?? '').trim()) {
        case 'NOT_FOUND':
            return 'Tautan klarifikasi tidak ditemukan atau sudah tidak berlaku.';
        case 'EXPIRED':
            return 'Tautan klarifikasi ini sudah kedaluwarsa.';
        case 'RATE_LIMITED':
            return 'Terlalu banyak permintaan. Tunggu beberapa saat lalu coba lagi.';
        case 'RATE_LIMITER_UNAVAILABLE':
        case 'SERVICE_UNAVAILABLE':
            return 'Layanan sedang sibuk. Coba lagi beberapa saat lagi.';
        default:
            return (fallback ?? '').trim() || 'Tautan klarifikasi tidak dapat dibuka.';
    }
}

function replyErrorText(status: number, code: string, message: string): string {
    if (status === 409 || code === 'ALREADY_USED') {
        return 'Tautan ini sudah digunakan untuk mengirim jawaban.';
    }
    if (status === 410 || code === 'EXPIRED') {
        return 'Tautan klarifikasi sudah kedaluwarsa.';
    }
    if (status === 429 || code === 'RATE_LIMITED') {
        return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
    }
    if (code === 'VALIDATION_FAILED') {
        return 'Tulis jawaban atau lampirkan minimal satu berkas.';
    }
    if (code === 'UNSUPPORTED_MEDIA') {
        return 'Format berkas tidak didukung. Gunakan JPEG, PNG, WebP, GIF, PDF, atau teks biasa.';
    }
    if (code === 'FILE_TOO_LARGE') {
        return 'Ukuran berkas melebihi batas 10 MB.';
    }
    return message.trim() || 'Gagal mengirim jawaban. Coba lagi beberapa saat lagi.';
}

export default function RespondentClarification({
    token,
    initial,
    error_code,
    error_message,
}: RespondentClarificationProps) {
    const [detail, setDetail] = useState<PublicClarification | null>(initial);
    const [isNew, setIsNew] = useState(Boolean(initial?.is_new));
    const [replyText, setReplyText] = useState('');
    const [stagedFiles, setStagedFiles] = useState<ClarificationFile[]>([]);
    const [uploading, setUploading] = useState(false);
    const [uploadError, setUploadError] = useState('');
    const [replyBusy, setReplyBusy] = useState(false);
    const [replyError, setReplyError] = useState('');
    const fileInputRef = useRef<HTMLInputElement>(null);
    const viewedRef = useRef(false);

    useEffect(() => {
        if (!initial || !initial.is_new || viewedRef.current) {
            return;
        }
        viewedRef.current = true;
        const markViewed = async () => {
            try {
                await fetch(`/api/v1/public/clarifications/${encodeURIComponent(token)}/view`, {
                    method: 'POST',
                    headers: { Accept: 'application/json' },
                    credentials: 'same-origin',
                    cache: 'no-store',
                });
            } catch {
                // The badge hides optimistically; the next load retries the first-read marker.
            }
        };
        void markViewed();
    }, [initial, token]);

    async function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
        const selected = Array.from(event.target.files ?? []);
        event.target.value = '';
        if (selected.length === 0 || uploading) {
            return;
        }
        setUploadError('');
        setUploading(true);
        try {
            for (const file of selected) {
                if (file.size > MAX_UPLOAD_BYTES) {
                    setUploadError(`Berkas ${file.name} melebihi batas 10 MB.`);
                    continue;
                }
                const form = new FormData();
                form.append('file', file, file.name);
                const response = await fetch(`/api/v1/public/clarifications/${encodeURIComponent(token)}/upload`, {
                    method: 'POST',
                    headers: { Accept: 'application/json' },
                    credentials: 'same-origin',
                    cache: 'no-store',
                    body: form,
                });
                let payload: unknown = null;
                try {
                    payload = await response.json();
                } catch {
                    payload = null;
                }
                if (!response.ok) {
                    const record = (payload ?? {}) as Record<string, unknown>;
                    const code = typeof record.code === 'string' ? record.code : '';
                    const message = typeof record.message === 'string' ? record.message : '';
                    setUploadError(replyErrorText(response.status, code, message));
                    continue;
                }
                const uploaded = payload as ClarificationFile;
                if (uploaded && typeof uploaded.file_id === 'string') {
                    setStagedFiles((current) =>
                        current.some((entry) => entry.file_id === uploaded.file_id) ? current : [...current, uploaded],
                    );
                }
            }
        } catch {
            setUploadError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setUploading(false);
        }
    }

    function removeStagedFile(fileId: string) {
        setStagedFiles((current) => current.filter((file) => file.file_id !== fileId));
    }

    async function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (replyBusy || !detail) {
            return;
        }
        const text = replyText.trim();
        if (text === '' && stagedFiles.length === 0) {
            setReplyError('Tulis jawaban atau lampirkan minimal satu berkas.');
            return;
        }
        setReplyError('');
        setReplyBusy(true);
        try {
            const response = await fetch(`/api/v1/public/clarifications/${encodeURIComponent(token)}/reply`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({ reply_text: text, file_ids: stagedFiles.map((file) => file.file_id) }),
            });
            let payload: unknown = null;
            try {
                payload = await response.json();
            } catch {
                payload = null;
            }
            if (!response.ok) {
                const record = (payload ?? {}) as Record<string, unknown>;
                const code = typeof record.code === 'string' ? record.code : '';
                const message = typeof record.message === 'string' ? record.message : '';
                setReplyError(replyErrorText(response.status, code, message));
                return;
            }
            const record = (payload ?? {}) as { success?: boolean; clarification?: PublicReply };
            if (!record.success || !record.clarification) {
                setReplyError('Respons server tidak valid.');
                return;
            }
            setDetail((current) =>
                current
                    ? {
                          ...current,
                          ...record.clarification!,
                          is_new: false,
                          guidance_files: current.guidance_files,
                          confirmation_template: current.confirmation_template,
                      }
                    : current,
            );
            setIsNew(false);
            setReplyText('');
            setStagedFiles([]);
            setReplyError('');
        } catch {
            setReplyError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setReplyBusy(false);
        }
    }

    if (!detail) {
        return (
            <>
                <Head title="Klarifikasi · Nuralink" />
                <div className="min-h-screen bg-canvas font-sans text-ink">
                    <div className="h-1 w-full bg-primary" aria-hidden="true" />
                    <main className="mx-auto flex w-full max-w-2xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                        <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                            <p className="text-xs font-semibold tracking-wide text-muted uppercase">Klarifikasi</p>
                            <h1 className="font-display text-lg leading-tight font-semibold tracking-[-0.02em] text-ink">
                                Tautan tidak dapat dibuka
                            </h1>
                        </header>
                        <section role="alert" className="alert alert-danger">
                            {errorPageMessage(error_code, error_message)}
                        </section>
                    </main>
                </div>
            </>
        );
    }

    const submitted = detail.status === 'submitted';
    const guidance = detail.guidance_files ?? [];
    const replyFiles = detail.files ?? [];
    const expiresLabel = formatDateTime(detail.expires_at) || detail.expires_at;

    return (
        <>
            <Head title={`Klarifikasi ${detail.form_title} · Nuralink`} />
            <div className="min-h-screen bg-canvas font-sans text-ink">
                <div className="h-1 w-full bg-primary" aria-hidden="true" />
                <main className="mx-auto flex w-full max-w-2xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                        <p className="text-xs font-semibold tracking-wide text-muted uppercase">
                            Permintaan klarifikasi
                        </p>
                        <h1 className="font-display text-2xl leading-tight font-semibold tracking-[-0.03em] break-words text-ink">
                            {detail.form_title || 'Formulir'}
                        </h1>
                        <div className="flex flex-wrap items-center gap-2 text-xs text-muted">
                            <span className="font-mono text-ink/80">{detail.receipt_number}</span>
                            <Badge tone={submitted ? 'success' : 'warning'}>
                                {submitted ? 'Sudah dijawab' : 'Menunggu jawaban Anda'}
                            </Badge>
                        </div>
                        <p className="text-sm leading-relaxed text-muted">
                            Halo {detail.recipient_name || 'Responden'}, petugas memerlukan informasi tambahan untuk
                            memproses permintaan Anda.
                        </p>
                    </header>

                    <section aria-label="Pesan petugas" className="flex flex-col gap-3 card-surface p-6 sm:p-8">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Pesan petugas
                            </h2>
                            {isNew ? <Badge tone="warning">Baru</Badge> : null}
                        </div>
                        <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-ink">
                            {detail.officer_message}
                        </p>
                        <p className="text-xs text-muted">
                            {detail.officer_name || 'Petugas'}
                            {detail.created_at ? ` · ${formatDateTime(detail.created_at) || detail.created_at}` : ''}
                        </p>
                        {!submitted ? (
                            <p className="surface-inset px-3 py-2.5 text-xs text-muted">
                                Jawab sebelum <span className="font-medium text-ink">{expiresLabel}</span>.
                            </p>
                        ) : null}
                    </section>

                    {guidance.length > 0 ? (
                        <section aria-label="Lampiran panduan" className="flex flex-col gap-3 card-surface p-6 sm:p-8">
                            <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Lampiran panduan
                            </h2>
                            <ul className="flex flex-col gap-2">
                                {guidance.map((file) => (
                                    <li key={file.file_id}>
                                        <a
                                            href={file.preview_url}
                                            target="_blank"
                                            rel="noreferrer"
                                            className="flex flex-wrap items-center justify-between gap-2 surface-inset px-3 py-2.5 text-sm text-ink hover:text-primary"
                                        >
                                            <span className="min-w-0 break-all">{file.original_filename}</span>
                                            <span className="text-xs text-muted">{formatFileSize(file.file_size)}</span>
                                        </a>
                                    </li>
                                ))}
                            </ul>
                        </section>
                    ) : null}

                    {submitted ? (
                        <>
                            <section aria-label="Jawaban Anda" className="flex flex-col gap-3 card-surface p-6 sm:p-8">
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                        Jawaban Anda
                                    </h2>
                                    {detail.submitted_at ? (
                                        <time dateTime={detail.submitted_at} className="text-xs text-muted">
                                            {formatDateTime(detail.submitted_at) || detail.submitted_at}
                                        </time>
                                    ) : null}
                                </div>
                                <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-ink">
                                    {detail.reply_text.trim() || '(tanpa teks)'}
                                </p>
                                {replyFiles.length > 0 ? (
                                    <ul className="flex flex-col gap-2">
                                        {replyFiles.map((file) => (
                                            <li key={file.file_id}>
                                                <a
                                                    href={file.preview_url}
                                                    target="_blank"
                                                    rel="noreferrer"
                                                    className="flex flex-wrap items-center justify-between gap-2 surface-inset px-3 py-2.5 text-sm text-ink hover:text-primary"
                                                >
                                                    <span className="min-w-0 break-all">{file.original_filename}</span>
                                                    <span className="text-xs text-muted">
                                                        {formatFileSize(file.file_size)}
                                                    </span>
                                                </a>
                                            </li>
                                        ))}
                                    </ul>
                                ) : null}
                            </section>
                            <section
                                aria-label="Konfirmasi"
                                className="flex flex-col gap-2 surface-inset p-5 text-sm leading-relaxed text-ink"
                            >
                                <p className="font-semibold">Jawaban berhasil dikirim</p>
                                <p className="text-muted">
                                    {detail.confirmation_template?.body?.trim() ||
                                        'Terima kasih. Petugas akan meninjau jawaban Anda.'}
                                </p>
                            </section>
                        </>
                    ) : (
                        <form
                            onSubmit={handleSubmit}
                            noValidate
                            className="flex flex-col gap-4 card-surface p-6 sm:p-8"
                        >
                            <div>
                                <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Tulis jawaban
                                </h2>
                                <p className="mt-1 text-xs leading-relaxed text-muted">
                                    Sertakan penjelasan dan lampiran yang diminta. Anda hanya dapat mengirim satu kali.
                                </p>
                            </div>

                            <div className="flex flex-col">
                                <label htmlFor="clarification-reply" className="field-label">
                                    Jawaban
                                </label>
                                <textarea
                                    id="clarification-reply"
                                    rows={5}
                                    value={replyText}
                                    onChange={(event) => {
                                        setReplyText(event.target.value);
                                        if (replyError) setReplyError('');
                                    }}
                                    placeholder="Tulis jawaban Anda di sini…"
                                    disabled={replyBusy}
                                    className="input-field min-h-[120px] py-2.5 leading-relaxed"
                                />
                            </div>

                            <div className="flex flex-col gap-2">
                                <label htmlFor="clarification-files" className="field-label">
                                    Lampiran berkas
                                </label>
                                <input
                                    ref={fileInputRef}
                                    id="clarification-files"
                                    type="file"
                                    multiple
                                    accept="image/jpeg,image/png,image/webp,image/gif,application/pdf,text/plain,.jpg,.jpeg,.png,.webp,.gif,.pdf,.txt"
                                    onChange={(event) => void handleFileChange(event)}
                                    disabled={uploading || replyBusy}
                                    className="input-field h-11 py-2 text-sm"
                                />
                                <p className="text-xs text-muted">
                                    JPEG, PNG, WebP, GIF, PDF, atau teks biasa. Maksimal 10 MB per berkas.
                                </p>
                                {uploading ? <p className="text-xs text-muted">Mengunggah berkas…</p> : null}
                                {uploadError ? (
                                    <p role="alert" className="text-xs text-[var(--danger-ink)]">
                                        {uploadError}
                                    </p>
                                ) : null}
                                {stagedFiles.length > 0 ? (
                                    <ul className="flex flex-col gap-2">
                                        {stagedFiles.map((file) => (
                                            <li
                                                key={file.file_id}
                                                className="flex flex-wrap items-center justify-between gap-2 surface-inset px-3 py-2 text-xs"
                                            >
                                                <span className="flex min-w-0 flex-col">
                                                    <span className="break-all text-ink">{file.original_filename}</span>
                                                    <span className="text-muted">
                                                        {formatFileSize(file.file_size)} · {file.mime_type}
                                                    </span>
                                                </span>
                                                <div className="flex items-center gap-2">
                                                    <a
                                                        href={file.preview_url}
                                                        target="_blank"
                                                        rel="noreferrer"
                                                        className="font-medium text-primary hover:underline"
                                                    >
                                                        Pratinjau
                                                    </a>
                                                    <button
                                                        type="button"
                                                        onClick={() => removeStagedFile(file.file_id)}
                                                        disabled={replyBusy}
                                                        className="font-medium text-[var(--danger-ink)] hover:underline disabled:opacity-50"
                                                    >
                                                        Hapus
                                                    </button>
                                                </div>
                                            </li>
                                        ))}
                                    </ul>
                                ) : null}
                            </div>

                            {replyError ? (
                                <p role="alert" className="alert alert-danger">
                                    {replyError}
                                </p>
                            ) : null}

                            <div>
                                <Button type="submit" disabled={replyBusy || uploading}>
                                    {replyBusy ? 'Mengirim…' : 'Kirim jawaban'}
                                </Button>
                            </div>
                        </form>
                    )}
                </main>
            </div>
        </>
    );
}

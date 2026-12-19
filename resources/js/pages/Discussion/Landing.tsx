import { Head } from '@inertiajs/react';
import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from 'react';

import Badge from '../../components/ui/Badge';
import Button from '../../components/ui/Button';
import { FieldShell, TextareaField } from '../../components/ui/Field';
import { formatDateTime, formatFileSize } from '../../lib/format';
import type {
    DiscussionAttachment,
    PublicDiscussionActionResponse,
    PublicDiscussionAnswer,
    PublicDiscussionContext,
    PublicDiscussionLogoutResponse,
} from '../../types';

interface DiscussionLandingProps {
    token: string | null;
}

interface ApiErrorPayload {
    code?: unknown;
    message?: unknown;
}

const MAX_ATTACHMENTS = 5;
const MAX_ATTACHMENT_BYTES = 10 * 1024 * 1024;

function newActionId(): string {
    if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
        return crypto.randomUUID();
    }
    return `action-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

async function readJson(response: Response): Promise<unknown> {
    try {
        return await response.json();
    } catch {
        return null;
    }
}

function apiErrorCode(payload: unknown): string {
    if (payload && typeof payload === 'object' && 'code' in payload) {
        const code = (payload as ApiErrorPayload).code;
        if (typeof code === 'string') {
            return code;
        }
    }
    return '';
}

function apiErrorMessage(payload: unknown): string {
    if (payload && typeof payload === 'object' && 'message' in payload) {
        const message = (payload as ApiErrorPayload).message;
        if (typeof message === 'string') {
            return message.trim();
        }
    }
    return '';
}

function discussionErrorText(status: number, code: string, message: string): string {
    if (status === 410 || code === 'LINK_EXPIRED') {
        return 'Tautan atau sesi diskusi ini sudah kedaluwarsa. Minta tautan baru kepada petugas.';
    }
    if (status === 401 || code === 'LINK_INVALID') {
        return 'Tautan diskusi tidak valid atau sudah dicabut. Minta tautan baru kepada petugas.';
    }
    if (code === 'CSRF_ERROR') {
        return 'Sesi diskusi tidak valid. Muat ulang halaman lalu coba lagi.';
    }
    if (status === 403 || code === 'FORBIDDEN') {
        return 'Anda tidak memiliki akses ke diskusi ini.';
    }
    if (status === 429 || code === 'RATE_LIMITED') {
        return 'Terlalu banyak permintaan. Tunggu sebentar lalu coba lagi.';
    }
    if (status === 503 || code === 'DISCUSSION_UNAVAILABLE' || code === 'RATE_LIMITER_UNAVAILABLE') {
        return 'Layanan diskusi sedang sibuk. Coba lagi beberapa saat lagi.';
    }
    return message || 'Permintaan diskusi gagal diproses. Coba lagi beberapa saat lagi.';
}

function isFatalSessionError(status: number, code: string): boolean {
    return (
        status === 401 || status === 410 || code === 'LINK_INVALID' || code === 'LINK_EXPIRED' || code === 'FORBIDDEN'
    );
}

function renderTemplate(text: string, context: PublicDiscussionContext): string {
    return text
        .replaceAll('{{form_title}}', context.page.title)
        .replaceAll('{{receipt_number}}', context.page.receipt)
        .replaceAll('{{status}}', context.response.status)
        .replaceAll('{{officer_name}}', context.viewer.name)
        .replaceAll('{{author_name}}', context.viewer.name);
}

function formatAnswerValue(value: unknown): string {
    if (value === null || value === undefined) {
        return '';
    }
    if (typeof value === 'string') {
        return value;
    }
    if (typeof value === 'number' || typeof value === 'boolean') {
        return String(value);
    }
    if (Array.isArray(value)) {
        return value.map((item) => formatAnswerValue(item)).join(', ');
    }
    try {
        return JSON.stringify(value) ?? '';
    } catch {
        return '';
    }
}

function answerKey(answer: PublicDiscussionAnswer): string {
    return answer.field_id;
}

export default function DiscussionLanding({ token }: DiscussionLandingProps) {
    const [context, setContext] = useState<PublicDiscussionContext | null>(null);
    const [loading, setLoading] = useState(true);
    const [fatalError, setFatalError] = useState<string | null>(null);
    const [signedOut, setSignedOut] = useState(false);
    const [body, setBody] = useState('');
    const [templateId, setTemplateId] = useState('');
    const [sending, setSending] = useState(false);
    const [actionError, setActionError] = useState<string | null>(null);
    const [attachments, setAttachments] = useState<DiscussionAttachment[]>([]);
    const [uploading, setUploading] = useState(false);
    const [attachmentError, setAttachmentError] = useState<string | null>(null);
    const [loggingOut, setLoggingOut] = useState(false);
    const actionIdRef = useRef(newActionId());

    useEffect(() => {
        let cancelled = false;

        async function load() {
            setLoading(true);
            setFatalError(null);
            setSignedOut(false);
            try {
                const rawToken = (token ?? '').trim();
                if (rawToken !== '') {
                    const exchange = await fetch('/api/v1/public/discussion-access/exchange', {
                        method: 'POST',
                        headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                        credentials: 'same-origin',
                        cache: 'no-store',
                        body: JSON.stringify({ token: rawToken }),
                    });
                    const exchangePayload = await readJson(exchange);
                    if (!exchange.ok) {
                        if (!cancelled) {
                            const code = apiErrorCode(exchangePayload);
                            setFatalError(discussionErrorText(exchange.status, code, apiErrorMessage(exchangePayload)));
                            setLoading(false);
                        }
                        return;
                    }
                    if (typeof window !== 'undefined' && window.location.pathname !== '/discussion-access') {
                        window.history.replaceState({}, '', '/discussion-access');
                    }
                }

                const response = await fetch('/api/v1/public/discussion-access/context', {
                    headers: { Accept: 'application/json' },
                    credentials: 'same-origin',
                    cache: 'no-store',
                });
                const payload = await readJson(response);
                if (!response.ok) {
                    if (!cancelled) {
                        const code = apiErrorCode(payload);
                        setFatalError(discussionErrorText(response.status, code, apiErrorMessage(payload)));
                        setLoading(false);
                    }
                    return;
                }
                if (!cancelled) {
                    setContext(payload as PublicDiscussionContext);
                    setLoading(false);
                }
            } catch {
                if (!cancelled) {
                    setFatalError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
                    setLoading(false);
                }
            }
        }

        void load();
        return () => {
            cancelled = true;
        };
    }, [token]);

    function applyTemplate(id: string) {
        setTemplateId(id);
        if (!context) {
            return;
        }
        const template = context.reply_templates.find((item) => item.id === id);
        if (template && template.body.trim() !== '') {
            setBody(renderTemplate(template.body, context));
        }
    }

    async function handleAttachmentChange(event: ChangeEvent<HTMLInputElement>) {
        if (!context) {
            return;
        }
        const files = Array.from(event.target.files ?? []);
        event.target.value = '';
        if (files.length === 0) {
            return;
        }
        if (attachments.length + files.length > MAX_ATTACHMENTS) {
            setAttachmentError(`Maksimal ${MAX_ATTACHMENTS} lampiran per pesan.`);
            return;
        }
        setUploading(true);
        setAttachmentError(null);
        try {
            for (const file of files) {
                if (file.size > MAX_ATTACHMENT_BYTES) {
                    throw new Error('Ukuran setiap lampiran maksimal 10 MB.');
                }
                const formData = new FormData();
                formData.append('file', file);
                const response = await fetch('/api/v1/public/discussion-access/attachments', {
                    method: 'POST',
                    headers: {
                        Accept: 'application/json',
                        'X-CSRF-Token': context.csrf_token,
                    },
                    credentials: 'same-origin',
                    cache: 'no-store',
                    body: formData,
                });
                const payload = await readJson(response);
                if (!response.ok) {
                    const code = apiErrorCode(payload);
                    if (isFatalSessionError(response.status, code)) {
                        setContext(null);
                        setFatalError(discussionErrorText(response.status, code, apiErrorMessage(payload)));
                        return;
                    }
                    throw new Error(discussionErrorText(response.status, code, apiErrorMessage(payload)));
                }
                const uploaded = payload as DiscussionAttachment;
                setAttachments((current) => (current.length >= MAX_ATTACHMENTS ? current : [...current, uploaded]));
            }
        } catch (cause) {
            setAttachmentError(cause instanceof Error ? cause.message : 'Lampiran gagal diunggah.');
        } finally {
            setUploading(false);
        }
    }

    function removeAttachment(attachmentId: string) {
        setAttachments((current) => current.filter((attachment) => attachment.id !== attachmentId));
        setAttachmentError(null);
    }

    async function handleSend(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!context || sending || !context.capabilities.can_send_message) {
            return;
        }
        const trimmed = body.trim();
        if (trimmed === '') {
            setActionError('Tulis pesan terlebih dahulu.');
            return;
        }
        setActionError(null);
        setSending(true);
        try {
            const response = await fetch('/api/v1/public/discussion-access/actions', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'X-CSRF-Token': context.csrf_token,
                },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({
                    body: trimmed,
                    client_action_id: actionIdRef.current,
                    notify_emails: false,
                    attachment_ids: attachments.map((attachment) => attachment.id),
                }),
            });
            const payload = await readJson(response);
            if (!response.ok) {
                const code = apiErrorCode(payload);
                if (isFatalSessionError(response.status, code)) {
                    setContext(null);
                    setFatalError(discussionErrorText(response.status, code, apiErrorMessage(payload)));
                    return;
                }
                setActionError(discussionErrorText(response.status, code, apiErrorMessage(payload)));
                return;
            }
            const result = payload as PublicDiscussionActionResponse;
            if (!result || !Array.isArray(result.messages)) {
                setActionError('Respons server tidak valid.');
                return;
            }
            setContext((current) =>
                current
                    ? {
                          ...current,
                          messages: result.messages,
                          response: {
                              ...current.response,
                              status: result.status ?? current.response.status,
                          },
                      }
                    : current,
            );
            setBody('');
            setTemplateId('');
            setActionError(null);
            setAttachments([]);
            setAttachmentError(null);
            actionIdRef.current = newActionId();
        } catch {
            setActionError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setSending(false);
        }
    }

    async function handleLogout() {
        if (!context || loggingOut) {
            return;
        }
        setLoggingOut(true);
        try {
            const response = await fetch('/api/v1/public/discussion-access/logout', {
                method: 'POST',
                headers: { Accept: 'application/json', 'X-CSRF-Token': context.csrf_token },
                credentials: 'same-origin',
                cache: 'no-store',
            });
            const payload = await readJson(response);
            if (!response.ok) {
                const code = apiErrorCode(payload);
                if (isFatalSessionError(response.status, code)) {
                    setContext(null);
                    setFatalError(discussionErrorText(response.status, code, apiErrorMessage(payload)));
                    return;
                }
                setActionError(discussionErrorText(response.status, code, apiErrorMessage(payload)));
                return;
            }
            const result = payload as PublicDiscussionLogoutResponse;
            if (result && result.success) {
                setContext(null);
                setSignedOut(true);
            }
        } catch {
            setActionError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setLoggingOut(false);
        }
    }

    if (loading) {
        return (
            <>
                <Head title="Diskusi — Nuralink" />
                <div className="min-h-screen bg-canvas font-sans text-ink">
                    <div className="h-1 w-full bg-primary" aria-hidden="true" />
                    <main className="mx-auto flex w-full max-w-3xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                        <section className="card-surface p-6 sm:p-8">
                            <p className="text-sm text-muted" role="status">
                                Memuat diskusi…
                            </p>
                        </section>
                    </main>
                </div>
            </>
        );
    }

    if (signedOut) {
        return (
            <>
                <Head title="Diskusi — Nuralink" />
                <div className="min-h-screen bg-canvas font-sans text-ink">
                    <div className="h-1 w-full bg-primary" aria-hidden="true" />
                    <main className="mx-auto flex w-full max-w-3xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                        <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                            <p className="text-xs font-semibold tracking-wide text-muted uppercase">Diskusi</p>
                            <h1 className="font-display text-2xl leading-tight font-semibold tracking-[-0.03em] text-ink">
                                Anda telah keluar
                            </h1>
                            <p className="text-sm leading-relaxed text-muted">
                                Sesi diskusi di peramban ini sudah diakhiri. Buka kembali tautan undangan dari email
                                Anda untuk melanjutkan diskusi.
                            </p>
                        </header>
                    </main>
                </div>
            </>
        );
    }

    if (!context) {
        return (
            <>
                <Head title="Diskusi — Nuralink" />
                <div className="min-h-screen bg-canvas font-sans text-ink">
                    <div className="h-1 w-full bg-primary" aria-hidden="true" />
                    <main className="mx-auto flex w-full max-w-3xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                        <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                            <p className="text-xs font-semibold tracking-wide text-muted uppercase">Diskusi</p>
                            <h1 className="font-display text-2xl leading-tight font-semibold tracking-[-0.03em] text-ink">
                                Tautan tidak dapat dibuka
                            </h1>
                        </header>
                        <section role="alert" className="alert alert-danger">
                            {fatalError ?? 'Tautan diskusi tidak dapat dibuka.'}
                        </section>
                    </main>
                </div>
            </>
        );
    }

    const replyTemplates = context.reply_templates.filter((template) => template.group === 'discussion_reply');
    const statusLabel = context.response.status.replaceAll('_', ' ');

    return (
        <>
            <Head title={`Diskusi ${context.page.title} — Nuralink`} />
            <div className="min-h-screen bg-canvas font-sans text-ink">
                <div className="h-1 w-full bg-primary" aria-hidden="true" />
                <main className="mx-auto flex w-full max-w-3xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                        <p className="text-xs font-semibold tracking-wide text-muted uppercase">Diskusi petugas</p>
                        <h1 className="font-display text-2xl leading-tight font-semibold tracking-[-0.03em] break-words text-ink">
                            {context.page.title || 'Formulir'}
                        </h1>
                        <div className="flex flex-wrap items-center gap-2 text-xs text-muted">
                            <span className="font-mono text-ink/80">{context.page.receipt}</span>
                            <Badge tone="info">{statusLabel}</Badge>
                            <Badge tone={context.viewer.is_external ? 'neutral' : 'success'}>
                                {context.viewer.role_label ||
                                    (context.viewer.is_external ? 'Petugas Eksternal' : 'Petugas')}
                            </Badge>
                        </div>
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <p className="text-sm leading-relaxed text-muted">
                                Masuk sebagai <span className="font-medium text-ink">{context.viewer.name}</span>
                            </p>
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => void handleLogout()}
                                disabled={loggingOut}
                            >
                                {loggingOut ? 'Keluar…' : 'Keluar'}
                            </Button>
                        </div>
                    </header>

                    {fatalError ? (
                        <section role="alert" className="alert alert-danger">
                            {fatalError}
                        </section>
                    ) : null}

                    {context.capabilities.can_view_answers ? (
                        <section aria-label="Ringkasan jawaban" className="flex flex-col gap-3 card-surface p-6 sm:p-8">
                            <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Ringkasan jawaban
                            </h2>
                            {context.response.answers.length === 0 ? (
                                <p className="surface-inset border-dashed px-4 py-4 text-center text-xs text-muted">
                                    Tidak ada jawaban yang dapat ditampilkan.
                                </p>
                            ) : (
                                <dl className="flex flex-col gap-2.5">
                                    {context.response.answers.map((answer) => (
                                        <div key={answerKey(answer)} className="surface-inset px-3 py-2.5">
                                            <dt className="text-xs font-medium text-muted">{answer.label}</dt>
                                            <dd className="mt-1 text-sm leading-relaxed break-words whitespace-pre-wrap text-ink">
                                                {formatAnswerValue(answer.value)}
                                            </dd>
                                        </div>
                                    ))}
                                </dl>
                            )}
                        </section>
                    ) : null}

                    <section aria-label="Percakapan diskusi" className="flex flex-col gap-3 card-surface p-6 sm:p-8">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Percakapan
                            </h2>
                            <Badge tone="neutral">{context.messages.length} pesan</Badge>
                        </div>
                        {context.messages.length === 0 ? (
                            <p className="surface-inset border-dashed px-4 py-4 text-center text-xs text-muted">
                                Belum ada pesan. Mulai percakapan dengan tim.
                            </p>
                        ) : (
                            <ol className="flex flex-col gap-2.5">
                                {context.messages.map((message) => (
                                    <li key={message.id} className="flex flex-col gap-1.5 surface-inset px-3 py-2.5">
                                        <div className="flex flex-wrap items-center justify-between gap-2">
                                            <div className="flex flex-wrap items-center gap-1.5">
                                                <span className="text-sm font-semibold text-ink">
                                                    {message.authorName}
                                                </span>
                                                {message.roleLabel ? (
                                                    <Badge tone="neutral">
                                                        {message.roleLabel.replaceAll('_', ' ')}
                                                    </Badge>
                                                ) : null}
                                            </div>
                                            <time
                                                dateTime={message.createdAt}
                                                title={message.createdAt}
                                                className="text-xs text-muted"
                                            >
                                                {formatDateTime(message.createdAt) || message.createdAt}
                                            </time>
                                        </div>
                                        <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-ink">
                                            {message.body}
                                        </p>
                                        {message.attachments && message.attachments.length > 0 ? (
                                            <ul className="flex flex-wrap gap-1.5">
                                                {message.attachments.map((attachment) => (
                                                    <li key={attachment.id}>
                                                        <a
                                                            href={`/api/v1/public/discussion-access/files/${attachment.id}`}
                                                            className="btn btn-secondary btn-sm"
                                                            target="_blank"
                                                            rel="noreferrer"
                                                        >
                                                            {attachment.name} ({formatFileSize(attachment.size)})
                                                        </a>
                                                    </li>
                                                ))}
                                            </ul>
                                        ) : null}
                                    </li>
                                ))}
                            </ol>
                        )}
                    </section>

                    {context.capabilities.can_send_message ? (
                        <form onSubmit={handleSend} noValidate className="flex flex-col gap-3 card-surface p-6 sm:p-8">
                            <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Tulis pesan
                            </h2>
                            {actionError ? (
                                <p role="alert" className="alert alert-danger">
                                    {actionError}
                                </p>
                            ) : null}
                            {replyTemplates.length > 0 ? (
                                <FieldShell id="discussion-landing-template" label="Template balasan">
                                    <select
                                        id="discussion-landing-template"
                                        value={templateId}
                                        onChange={(event) => applyTemplate(event.target.value)}
                                        disabled={sending}
                                        className="select-field h-11"
                                    >
                                        <option value="">Pilih template…</option>
                                        {replyTemplates.map((template) => (
                                            <option key={template.id} value={template.id}>
                                                {template.name}
                                            </option>
                                        ))}
                                    </select>
                                </FieldShell>
                            ) : null}
                            <TextareaField
                                id="discussion-landing-body"
                                label="Pesan"
                                placeholder="Tulis balasan atau pertanyaan untuk tim…"
                                value={body}
                                onChange={(event) => {
                                    setBody(event.target.value);
                                    if (actionError) setActionError(null);
                                }}
                                maxLength={5000}
                                required
                                rows={4}
                                disabled={sending}
                            />
                            <div className="flex flex-col gap-2">
                                <FieldShell
                                    id="discussion-landing-attachments"
                                    label="Lampiran (opsional)"
                                    hint="Maksimal 5 lampiran per pesan, 10 MB per file (gambar, PDF, atau teks)."
                                    error={attachmentError ?? undefined}
                                >
                                    <input
                                        id="discussion-landing-attachments"
                                        type="file"
                                        multiple
                                        accept="image/png,image/jpeg,image/webp,image/gif,application/pdf,text/plain"
                                        onChange={(event) => void handleAttachmentChange(event)}
                                        disabled={sending || uploading || attachments.length >= MAX_ATTACHMENTS}
                                        aria-invalid={attachmentError ? true : undefined}
                                        className="input-field h-11 py-2 text-xs"
                                    />
                                </FieldShell>
                                {uploading ? (
                                    <p role="status" className="text-xs text-muted">
                                        Mengunggah lampiran.
                                    </p>
                                ) : null}
                                {attachments.length > 0 ? (
                                    <ul className="flex flex-wrap gap-1.5">
                                        {attachments.map((attachment) => (
                                            <li key={attachment.id} className="flex items-center gap-1.5 chip">
                                                <span>
                                                    {attachment.name} ({formatFileSize(attachment.size)})
                                                </span>
                                                <button
                                                    type="button"
                                                    onClick={() => removeAttachment(attachment.id)}
                                                    disabled={sending}
                                                    aria-label={`Hapus lampiran ${attachment.name}`}
                                                    className="text-xs font-semibold text-muted hover:text-ink disabled:opacity-50"
                                                >
                                                    Hapus
                                                </button>
                                            </li>
                                        ))}
                                    </ul>
                                ) : null}
                            </div>
                            <div>
                                <Button type="submit" disabled={sending || uploading}>
                                    {sending ? 'Mengirim…' : 'Kirim pesan'}
                                </Button>
                            </div>
                        </form>
                    ) : null}
                </main>
            </div>
        </>
    );
}

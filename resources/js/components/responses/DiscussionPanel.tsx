import { router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from 'react';

import { formatDateTime, formatFileSize } from '../../lib/format';
import type {
    DiscussionAttachment,
    DiscussionMention,
    DiscussionThread,
    SharedPageProps,
    Submission,
} from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import AccessListSheet from './AccessListSheet';

const MAX_ATTACHMENTS = 5;
const MAX_ATTACHMENT_BYTES = 10 * 1024 * 1024;

function readXsrfToken(): string | null {
    if (typeof document === 'undefined') {
        return null;
    }
    const entry = document.cookie
        .split(';')
        .map((part) => part.trim())
        .find((part) => part.startsWith('XSRF-TOKEN='));
    if (!entry) {
        return null;
    }
    try {
        return decodeURIComponent(entry.slice('XSRF-TOKEN='.length));
    } catch {
        return entry.slice('XSRF-TOKEN='.length);
    }
}

async function uploadDiscussionAttachment(
    assetId: string,
    submissionId: string,
    file: File,
): Promise<DiscussionAttachment> {
    const formData = new FormData();
    formData.append('file', file);
    const headers: Record<string, string> = {
        Accept: 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
    };
    const xsrf = readXsrfToken();
    if (xsrf) {
        headers['X-XSRF-TOKEN'] = xsrf;
    }
    const response = await fetch(
        `/responses/${encodeURIComponent(assetId)}/${encodeURIComponent(submissionId)}/discussion/attachments`,
        {
            method: 'POST',
            credentials: 'same-origin',
            headers,
            body: formData,
        },
    );
    if (!response.ok) {
        let message = 'Lampiran gagal diunggah.';
        try {
            const body = (await response.json()) as { message?: unknown };
            if (typeof body.message === 'string' && body.message.trim() !== '') {
                message = body.message.trim();
            }
        } catch {
            // Keep the fallback message when the error body is not JSON.
        }
        throw new Error(message);
    }
    return (await response.json()) as DiscussionAttachment;
}

interface DiscussionPanelProps {
    assetId: string;
    submission: Submission;
    thread: DiscussionThread;
    mentionCandidates: DiscussionMention[];
}

function mentionKey(mention: Pick<DiscussionMention, 'user_id' | 'officer_id'>): string {
    return `${mention.user_id ?? ''}:${mention.officer_id ?? ''}`;
}

function newActionId(): string {
    if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
        return crypto.randomUUID();
    }
    return `action-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

function firstError(errors: Record<string, string | undefined>, fallback: string): string {
    for (const value of Object.values(errors)) {
        if (typeof value === 'string' && value.trim() !== '') {
            return value.trim();
        }
    }
    return fallback;
}

function renderTemplate(text: string, thread: DiscussionThread): string {
    return text
        .replaceAll('{{form_title}}', thread.pageTitle)
        .replaceAll('{{receipt_number}}', thread.receipt)
        .replaceAll('{{status}}', thread.status)
        .replaceAll('{{officer_name}}', 'Petugas')
        .replaceAll('{{author_name}}', 'Petugas');
}

export default function DiscussionPanel({ assetId, submission, thread, mentionCandidates }: DiscussionPanelProps) {
    const page = usePage<SharedPageProps>();
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const flashWhatsAppLink = typeof flash.discussion_whatsapp_link === 'string' ? flash.discussion_whatsapp_link : '';
    const flashDiscussionLink = typeof flash.discussion_link === 'string' ? flash.discussion_link : '';
    const autoReadRef = useRef(false);

    const [body, setBody] = useState('');
    const [templateId, setTemplateId] = useState('');
    const [selectedMentions, setSelectedMentions] = useState<string[]>([]);
    const [notifyEmails, setNotifyEmails] = useState(true);
    const [sending, setSending] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [attachments, setAttachments] = useState<DiscussionAttachment[]>([]);
    const [uploading, setUploading] = useState(false);
    const [attachmentError, setAttachmentError] = useState<string | null>(null);
    const actionIdRef = useRef(newActionId());

    const [waPhone, setWaPhone] = useState('');
    const [waTarget, setWaTarget] = useState('');
    const [waMessage, setWaMessage] = useState('');
    const [waSending, setWaSending] = useState(false);
    const [waError, setWaError] = useState<string | null>(null);
    const [copied, setCopied] = useState(false);

    const [linkOfficerId, setLinkOfficerId] = useState('');
    const [linkSending, setLinkSending] = useState(false);
    const [linkError, setLinkError] = useState<string | null>(null);
    const [linkCopied, setLinkCopied] = useState(false);
    const [accessOpen, setAccessOpen] = useState(false);

    useEffect(() => {
        if (thread.unreadCount <= 0 || autoReadRef.current) {
            return;
        }
        autoReadRef.current = true;
        router.post(
            `/responses/${assetId}/${submission.id}/discussion/read`,
            {},
            { preserveScroll: true, preserveState: true },
        );
    }, [assetId, submission.id, thread.unreadCount]);

    async function copyWhatsAppLink() {
        if (flashWhatsAppLink === '') {
            return;
        }
        try {
            await navigator.clipboard.writeText(flashWhatsAppLink);
            setCopied(true);
            window.setTimeout(() => setCopied(false), 2000);
        } catch {
            setCopied(false);
        }
    }

    async function copyDiscussionLink() {
        if (flashDiscussionLink === '') {
            return;
        }
        try {
            await navigator.clipboard.writeText(flashDiscussionLink);
            setLinkCopied(true);
            window.setTimeout(() => setLinkCopied(false), 2000);
        } catch {
            setLinkCopied(false);
        }
    }

    function toggleMention(key: string) {
        setSelectedMentions((current) =>
            current.includes(key) ? current.filter((value) => value !== key) : [...current, key],
        );
    }

    function applyTemplate(id: string) {
        setTemplateId(id);
        const template = thread.messageTemplates.find((item) => item.id === id);
        if (template && template.body.trim() !== '') {
            setBody(renderTemplate(template.body, thread));
        }
    }

    async function handleAttachmentChange(event: ChangeEvent<HTMLInputElement>) {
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
                const uploaded = await uploadDiscussionAttachment(assetId, submission.id, file);
                setAttachments((current) => (current.length >= MAX_ATTACHMENTS ? current : [...current, uploaded]));
            }
        } catch (cause) {
            setAttachmentError(cause instanceof Error ? cause.message : 'Lampiran gagal diunggah.');
        } finally {
            setUploading(false);
        }
    }

    function removeAttachment(attachmentId: string) {
        setAttachments((current) => current.filter((item) => item.id !== attachmentId));
    }

    function handleSend(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (sending || uploading || !thread.capabilities.canSendMessage) {
            return;
        }
        const trimmed = body.trim();
        if (trimmed === '') {
            setError('Tulis pesan diskusi terlebih dahulu.');
            return;
        }
        const mentions = mentionCandidates
            .filter((candidate) => selectedMentions.includes(mentionKey(candidate)))
            .map((candidate) => ({
                user_id: candidate.user_id ?? undefined,
                officer_id: candidate.officer_id ?? undefined,
                name: candidate.name,
            }));
        setError(null);
        setSending(true);
        router.post(
            `/responses/${assetId}/${submission.id}/discussion/actions`,
            {
                body: trimmed,
                client_action_id: actionIdRef.current,
                mentions,
                notify_emails: notifyEmails,
                attachment_ids: attachments.map((item) => item.id),
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setBody('');
                    setTemplateId('');
                    setSelectedMentions([]);
                    setAttachments([]);
                    setAttachmentError(null);
                    setError(null);
                    actionIdRef.current = newActionId();
                },
                onError: (errors) => setError(firstError(errors, 'Pesan diskusi gagal dikirim.')),
                onFinish: () => setSending(false),
            },
        );
    }

    function handleWhatsApp(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (waSending) {
            return;
        }
        if (waPhone.trim() === '') {
            setWaError('Nomor WhatsApp wajib diisi.');
            return;
        }
        setWaError(null);
        setWaSending(true);
        router.post(
            `/responses/${assetId}/${submission.id}/whatsapp-intent`,
            {
                phone: waPhone.trim(),
                target_name: waTarget.trim(),
                message: waMessage.trim(),
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setWaMessage('');
                    setWaError(null);
                },
                onError: (errors) => setWaError(firstError(errors, 'Tautan WhatsApp gagal disiapkan.')),
                onFinish: () => setWaSending(false),
            },
        );
    }

    function handleIssueLink(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (linkSending) {
            return;
        }
        if (linkOfficerId.trim() === '') {
            setLinkError('Pilih petugas terlebih dahulu.');
            return;
        }
        setLinkError(null);
        setLinkSending(true);
        router.post(
            `/responses/${assetId}/${submission.id}/discussion/links`,
            { page_officer_id: linkOfficerId },
            {
                preserveScroll: true,
                onSuccess: () => setLinkError(null),
                onError: (errors) => setLinkError(firstError(errors, 'Tautan diskusi gagal dibuat.')),
                onFinish: () => setLinkSending(false),
            },
        );
    }

    const replyTemplates = thread.messageTemplates.filter((template) => template.group === 'discussion_reply');
    const linkOfficers = mentionCandidates.filter(
        (candidate, index, all) =>
            Boolean(candidate.officer_id) &&
            all.findIndex((other) => other.officer_id === candidate.officer_id) === index,
    );

    return (
        <section aria-label="Diskusi internal" className="card-surface p-5 sm:p-6">
            <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Diskusi internal
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Koordinasi petugas untuk respons ini. Mention rekan dengan notifikasi email opsional.
                    </p>
                </div>
                <div className="flex flex-wrap items-center gap-1.5">
                    {thread.unreadCount > 0 ? <Badge tone="warning">{thread.unreadCount} belum dibaca</Badge> : null}
                    {thread.assignedOfficerName ? (
                        <Badge tone="info">Petugas: {thread.assignedOfficerName}</Badge>
                    ) : null}
                    <Button type="button" variant="secondary" size="sm" onClick={() => setAccessOpen(true)}>
                        Siapa yang punya akses
                    </Button>
                </div>
            </div>

            <div className="flex flex-col gap-4">
                {thread.messages.length === 0 ? (
                    <p className="surface-inset border-dashed px-4 py-4 text-center text-xs text-muted">
                        Belum ada pesan diskusi. Mulai percakapan dengan tim.
                    </p>
                ) : (
                    <ol className="flex flex-col gap-2.5">
                        {thread.messages.map((message) => {
                            const link =
                                message.metadata &&
                                typeof message.metadata === 'object' &&
                                typeof (message.metadata as Record<string, unknown>).link === 'string'
                                    ? String((message.metadata as Record<string, unknown>).link)
                                    : '';
                            const whatsapp = message.kind === 'whatsapp_intent';
                            return (
                                <li
                                    key={message.id}
                                    className={`flex flex-col gap-1.5 px-3 py-2.5 ${
                                        whatsapp
                                            ? 'surface-inset border border-[color-mix(in_srgb,var(--warning)_30%,var(--border))]'
                                            : 'surface-inset'
                                    }`}
                                >
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <div className="flex flex-wrap items-center gap-1.5">
                                            <span className="text-sm font-semibold text-ink">{message.authorName}</span>
                                            {message.roleLabel ? (
                                                <Badge tone="neutral">{message.roleLabel.replaceAll('_', ' ')}</Badge>
                                            ) : null}
                                            {whatsapp ? <Badge tone="warning">WhatsApp</Badge> : null}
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
                                                        href={`/responses/${assetId}/${submission.id}/discussion/attachments/${attachment.id}`}
                                                        className="btn btn-secondary btn-sm"
                                                        download={attachment.name}
                                                    >
                                                        {attachment.name} ({formatFileSize(attachment.size)})
                                                    </a>
                                                </li>
                                            ))}
                                        </ul>
                                    ) : null}
                                    {message.mentions && message.mentions.length > 0 ? (
                                        <div className="flex flex-wrap gap-1.5">
                                            {message.mentions.map((mention, index) => (
                                                <Badge key={`${mentionKey(mention)}-${index}`} tone="info">
                                                    @{mention.name}
                                                </Badge>
                                            ))}
                                        </div>
                                    ) : null}
                                    {whatsapp && link.startsWith('https://wa.me/') ? (
                                        <div>
                                            <a
                                                href={link}
                                                target="_blank"
                                                rel="noreferrer"
                                                className="btn btn-secondary btn-sm"
                                            >
                                                Buka WhatsApp
                                            </a>
                                        </div>
                                    ) : null}
                                </li>
                            );
                        })}
                    </ol>
                )}

                {flashWhatsAppLink !== '' ? (
                    <div className="flex flex-col gap-2 surface-inset px-3 py-2.5">
                        <p className="text-xs font-semibold text-ink">Tautan WhatsApp terbaru</p>
                        <code className="font-mono text-xs break-all text-ink/85">{flashWhatsAppLink}</code>
                        <div className="flex flex-wrap items-center gap-2">
                            <Button type="button" variant="secondary" size="sm" onClick={() => void copyWhatsAppLink()}>
                                {copied ? 'Tersalin' : 'Salin tautan'}
                            </Button>
                            <a
                                href={flashWhatsAppLink}
                                target="_blank"
                                rel="noreferrer"
                                className="btn btn-secondary btn-sm"
                            >
                                Buka WhatsApp
                            </a>
                        </div>
                    </div>
                ) : null}

                {linkOfficers.length > 0 ? (
                    <form
                        onSubmit={handleIssueLink}
                        noValidate
                        className="flex flex-col gap-3 border-t border-[var(--border)] pt-4"
                    >
                        <div>
                            <h3 className="text-sm font-semibold text-ink">Undang petugas eksternal</h3>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Buat tautan diskusi sementara untuk petugas terdaftar di halaman ini. Tautan berlaku 14
                                hari dan dapat dibuka tanpa akun workspace.
                            </p>
                        </div>
                        {linkError ? (
                            <p role="alert" className="alert alert-danger">
                                {linkError}
                            </p>
                        ) : null}
                        <div className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-end">
                            <FieldShell id={`discussion-link-officer-${submission.id}`} label="Petugas">
                                <select
                                    id={`discussion-link-officer-${submission.id}`}
                                    value={linkOfficerId}
                                    onChange={(event) => {
                                        setLinkOfficerId(event.target.value);
                                        if (linkError) setLinkError(null);
                                    }}
                                    disabled={linkSending}
                                    className="select-field h-11"
                                >
                                    <option value="">Pilih petugas…</option>
                                    {linkOfficers.map((officer) => (
                                        <option key={officer.officer_id} value={officer.officer_id}>
                                            {officer.name}
                                            {officer.user_id ? '' : ' (eksternal)'}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>
                            <Button type="submit" variant="secondary" disabled={linkSending}>
                                {linkSending ? 'Membuat…' : 'Buat tautan diskusi'}
                            </Button>
                        </div>
                        {flashDiscussionLink !== '' ? (
                            <div className="flex flex-col gap-2 surface-inset px-3 py-2.5">
                                <p className="text-xs font-semibold text-ink">Tautan diskusi petugas</p>
                                <code className="font-mono text-xs break-all text-ink/85">{flashDiscussionLink}</code>
                                <div className="flex flex-wrap items-center gap-2">
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        size="sm"
                                        onClick={() => void copyDiscussionLink()}
                                    >
                                        {linkCopied ? 'Tersalin' : 'Salin tautan'}
                                    </Button>
                                    <a
                                        href={flashDiscussionLink}
                                        target="_blank"
                                        rel="noreferrer"
                                        className="btn btn-secondary btn-sm"
                                    >
                                        Buka tautan
                                    </a>
                                </div>
                            </div>
                        ) : null}
                    </form>
                ) : null}

                {thread.capabilities.canSendMessage ? (
                    <form
                        onSubmit={handleSend}
                        noValidate
                        className="flex flex-col gap-3 border-t border-[var(--border)] pt-4"
                    >
                        <h3 className="text-sm font-semibold text-ink">Tulis pesan</h3>
                        {error ? (
                            <p role="alert" className="alert alert-danger">
                                {error}
                            </p>
                        ) : null}

                        {replyTemplates.length > 0 ? (
                            <FieldShell id={`discussion-template-${submission.id}`} label="Template balasan">
                                <select
                                    id={`discussion-template-${submission.id}`}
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
                            id={`discussion-body-${submission.id}`}
                            label="Pesan"
                            placeholder="Tulis catatan atau pertanyaan untuk tim…"
                            value={body}
                            onChange={(event) => {
                                setBody(event.target.value);
                                if (error) setError(null);
                            }}
                            maxLength={5000}
                            required
                            rows={3}
                            disabled={sending}
                        />

                        {mentionCandidates.length > 0 ? (
                            <fieldset className="flex flex-col gap-2">
                                <legend className="field-label">Mention</legend>
                                <div className="flex max-h-40 flex-wrap gap-2 overflow-y-auto surface-inset p-2.5">
                                    {mentionCandidates.map((candidate) => {
                                        const key = mentionKey(candidate);
                                        const active = selectedMentions.includes(key);
                                        return (
                                            <button
                                                key={key}
                                                type="button"
                                                aria-pressed={active}
                                                onClick={() => toggleMention(key)}
                                                disabled={sending}
                                                className={`btn ${active ? 'btn-primary' : 'btn-secondary'} h-8 px-2.5 text-xs`}
                                            >
                                                {candidate.name}
                                                {candidate.officer_id && !candidate.user_id ? ' (petugas)' : ''}
                                            </button>
                                        );
                                    })}
                                </div>
                            </fieldset>
                        ) : null}

                        <div className="flex flex-col gap-2">
                            <FieldShell
                                id={`discussion-attachments-${submission.id}`}
                                label="Lampiran (opsional)"
                                hint="Maksimal 5 lampiran per pesan, 10 MB per file (gambar, PDF, atau teks)."
                                error={attachmentError ?? undefined}
                            >
                                <input
                                    id={`discussion-attachments-${submission.id}`}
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
                                    Mengunggah lampiran…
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

                        <label className="flex cursor-pointer items-start gap-2.5 text-sm leading-relaxed text-ink">
                            <input
                                type="checkbox"
                                checked={notifyEmails}
                                onChange={(event) => setNotifyEmails(event.target.checked)}
                                disabled={sending}
                                className="mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                            />
                            <span>Kirim notifikasi email ke penerima</span>
                        </label>

                        <div>
                            <Button type="submit" disabled={sending || uploading}>
                                {sending ? 'Mengirim…' : 'Kirim pesan'}
                            </Button>
                        </div>
                    </form>
                ) : null}

                <form
                    onSubmit={handleWhatsApp}
                    noValidate
                    className="flex flex-col gap-3 border-t border-[var(--border)] pt-4"
                >
                    <div>
                        <h3 className="text-sm font-semibold text-ink">Koordinasi WhatsApp</h3>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Siapkan tautan WhatsApp berisi draf pesan. Pesan tidak dikirim otomatis.
                        </p>
                    </div>
                    {waError ? (
                        <p role="alert" className="alert alert-danger">
                            {waError}
                        </p>
                    ) : null}
                    <div className="grid gap-3 sm:grid-cols-2">
                        <TextField
                            id={`discussion-wa-phone-${submission.id}`}
                            label="Nomor WhatsApp"
                            placeholder="0812 000 0000"
                            value={waPhone}
                            onChange={(event) => {
                                setWaPhone(event.target.value);
                                if (waError) setWaError(null);
                            }}
                            required
                            disabled={waSending}
                            autoComplete="off"
                            className="font-mono"
                        />
                        <TextField
                            id={`discussion-wa-target-${submission.id}`}
                            label="Nama tujuan"
                            placeholder="Officer"
                            value={waTarget}
                            onChange={(event) => setWaTarget(event.target.value)}
                            maxLength={200}
                            disabled={waSending}
                            autoComplete="off"
                        />
                    </div>
                    <TextareaField
                        id={`discussion-wa-message-${submission.id}`}
                        label="Draf pesan (opsional)"
                        placeholder="Contoh: Mohon lengkapi berkas persyaratan…"
                        value={waMessage}
                        onChange={(event) => setWaMessage(event.target.value)}
                        maxLength={5000}
                        rows={2}
                        disabled={waSending}
                    />
                    <div>
                        <Button type="submit" variant="secondary" disabled={waSending}>
                            {waSending ? 'Menyiapkan…' : 'Siapkan tautan WhatsApp'}
                        </Button>
                    </div>
                </form>
            </div>
            {accessOpen ? (
                <AccessListSheet assetId={assetId} submissionId={submission.id} onClose={() => setAccessOpen(false)} />
            ) : null}
        </section>
    );
}

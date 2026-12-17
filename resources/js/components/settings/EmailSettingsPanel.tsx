import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import type { EmailOutboxItem, EmailSettings, NotificationSettings, SharedPageProps } from '../../types';
import ToggleField from '../links/ToggleField';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { TextareaField } from '../ui/Field';

interface EmailSettingsPanelProps {
    settings: EmailSettings;
    items: EmailOutboxItem[];
    canManage: boolean;
    timezone?: string;
    notificationSettings: NotificationSettings;
}

type BadgeTone = 'neutral' | 'success' | 'warning' | 'danger';

type NotificationToggleKey =
    | 'officer_notifications_enabled'
    | 'respondent_receipt_enabled'
    | 'review_notifications_enabled';

const FALLBACK_TIMEZONE = 'Asia/Jakarta';
const MAX_OFFICER_RECIPIENTS = 50;
const MAX_OFFICER_RECIPIENTS_LENGTH = 4000;
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+$/;

const NOTIFICATION_TOGGLES: ReadonlyArray<{
    key: NotificationToggleKey;
    id: string;
    label: string;
    description: string;
}> = [
    {
        key: 'officer_notifications_enabled',
        id: 'email-notification-officer',
        label: 'Notifikasi petugas',
        description: 'Kirim email ke petugas saat ada pengajuan baru.',
    },
    {
        key: 'respondent_receipt_enabled',
        id: 'email-notification-respondent-receipt',
        label: 'Tanda terima responden',
        description: 'Kirim email tanda terima ke alamat email responden bila tersedia.',
    },
    {
        key: 'review_notifications_enabled',
        id: 'email-notification-review',
        label: 'Update review responden',
        description: 'Kirim email saat pengajuan disetujui atau ditolak.',
    },
];

function parseRecipientList(value: string): string[] {
    return value
        .split(',')
        .map((entry) => entry.trim())
        .filter((entry) => entry !== '');
}

function validateOfficerRecipients(value: string): string | null {
    const trimmed = value.trim();

    if (trimmed.length > MAX_OFFICER_RECIPIENTS_LENGTH) {
        return `Daftar penerima maksimal ${MAX_OFFICER_RECIPIENTS_LENGTH} karakter.`;
    }

    const entries = parseRecipientList(trimmed);

    if (entries.length > MAX_OFFICER_RECIPIENTS) {
        return `Maksimal ${MAX_OFFICER_RECIPIENTS} alamat email penerima (saat ini ${entries.length} alamat).`;
    }

    const invalid = entries.filter((entry) => !EMAIL_PATTERN.test(entry));

    if (invalid.length > 0) {
        const preview = invalid.slice(0, 3).join(', ');
        const remainder = invalid.length > 3 ? ', …' : '';

        return `Format email penerima tidak valid: ${preview}${remainder}. Pisahkan setiap alamat dengan koma.`;
    }

    return null;
}

function collectGeneralNotificationErrors(errors: Record<string, string | undefined>): string[] {
    const messages: string[] = [];

    for (const [key, value] of Object.entries(errors)) {
        if (key === 'officer_recipients' || typeof value !== 'string') {
            continue;
        }

        const message = value.trim();

        if (message !== '' && !messages.includes(message)) {
            messages.push(message);
        }
    }

    return messages;
}

function MailIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <rect x="3.5" y="5.5" width="17" height="13" rx="3" />
            <path d="m4.5 8 6.4 4.6a2 2 0 0 0 2.2 0L19.5 8" />
        </svg>
    );
}

function formatTimestamp(value: string | null | undefined, timezone?: string): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '—';
    }

    try {
        return formatDate(value, timezone || FALLBACK_TIMEZONE) || '—';
    } catch {
        return formatDate(value) || '—';
    }
}

function firstErrorMessage(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message ?? fallback;
}

function purposeLabel(purpose: string): string {
    const normalized = purpose.trim();

    if (normalized === 'system_test') {
        return 'Email tes';
    }

    if (normalized === 'notification') {
        return 'Notifikasi';
    }

    return normalized || 'Email';
}

function statusBadge(status: string): { label: string; tone: BadgeTone } {
    const normalized = status.trim().toLowerCase();

    if (normalized === 'sent') {
        return { label: 'Terkirim', tone: 'success' };
    }

    if (normalized === 'pending') {
        return { label: 'Menunggu', tone: 'warning' };
    }

    if (normalized === 'failed') {
        return { label: 'Gagal', tone: 'danger' };
    }

    return { label: status.trim() || '—', tone: 'neutral' };
}

function mailerState(mailer: string): {
    isLog: boolean;
    isConfigured: boolean;
    badgeLabel: string;
    badgeTone: BadgeTone;
} {
    const normalized = mailer.trim().toLowerCase();

    if (normalized === '') {
        return { isLog: false, isConfigured: false, badgeLabel: 'Belum diatur', badgeTone: 'neutral' };
    }

    if (normalized === 'log') {
        return { isLog: true, isConfigured: true, badgeLabel: 'Hanya log', badgeTone: 'warning' };
    }

    return { isLog: false, isConfigured: true, badgeLabel: 'Terkonfigurasi', badgeTone: 'success' };
}

export default function EmailSettingsPanel({
    settings,
    items,
    canManage,
    timezone,
    notificationSettings,
}: EmailSettingsPanelProps) {
    const page = usePage<SharedPageProps>();
    const [sending, setSending] = useState(false);
    const [sendError, setSendError] = useState<string | null>(null);

    const form = useForm<NotificationSettings>({
        officer_notifications_enabled: notificationSettings.officer_notifications_enabled,
        respondent_receipt_enabled: notificationSettings.respondent_receipt_enabled,
        review_notifications_enabled: notificationSettings.review_notifications_enabled,
        officer_recipients: notificationSettings.officer_recipients,
    });
    const [recipientsClientError, setRecipientsClientError] = useState<string | null>(null);

    useEffect(() => {
        form.setData({
            officer_notifications_enabled: notificationSettings.officer_notifications_enabled,
            respondent_receipt_enabled: notificationSettings.respondent_receipt_enabled,
            review_notifications_enabled: notificationSettings.review_notifications_enabled,
            officer_recipients: notificationSettings.officer_recipients,
        });
        setRecipientsClientError(null);
        form.clearErrors();
    }, [
        notificationSettings.officer_notifications_enabled,
        notificationSettings.respondent_receipt_enabled,
        notificationSettings.review_notifications_enabled,
        notificationSettings.officer_recipients,
    ]);

    const serverErrors = form.errors as Record<string, string | undefined>;
    const serverRecipientsError =
        typeof serverErrors.officer_recipients === 'string' ? serverErrors.officer_recipients.trim() : '';
    const recipientsError = recipientsClientError ?? (serverRecipientsError !== '' ? serverRecipientsError : undefined);
    const generalNotificationErrors = collectGeneralNotificationErrors(serverErrors);
    const savedRecipients = parseRecipientList(notificationSettings.officer_recipients);

    const mailer = settings.mailer.trim();
    const mailerInfo = mailerState(mailer);
    const fromName = settings.from_name.trim();
    const fromAddress = settings.from_address.trim();
    const queueConnection = settings.queue_connection.trim();
    const currentEmail = page.props.auth?.user?.email?.trim() ?? '';

    function handleSendTest() {
        if (!canManage || sending) {
            return;
        }

        setSendError(null);
        router.post(
            '/settings/email/test',
            {},
            {
                preserveScroll: true,
                onStart: () => setSending(true),
                onFinish: () => setSending(false),
                onError: (errors) => {
                    setSendError(firstErrorMessage(errors, 'Gagal mengantrekan email tes. Silakan coba lagi.'));
                },
            },
        );
    }

    function handleSaveNotifications(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!canManage || form.processing) {
            return;
        }

        form.clearErrors();

        const clientError = validateOfficerRecipients(form.data.officer_recipients);
        setRecipientsClientError(clientError);

        if (clientError !== null) {
            return;
        }

        form.transform((data) => ({
            officer_notifications_enabled: data.officer_notifications_enabled === true,
            respondent_receipt_enabled: data.respondent_receipt_enabled === true,
            review_notifications_enabled: data.review_notifications_enabled === true,
            officer_recipients: data.officer_recipients.trim(),
        }));

        form.post('/settings/email/notifications', {
            preserveScroll: true,
            onSuccess: () => {
                setRecipientsClientError(null);
                form.clearErrors();
            },
        });
    }

    return (
        <div className="flex flex-col gap-6">
            <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
                <section aria-label="Email server" className="card-surface relative overflow-hidden p-6">
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute -top-24 -right-16 h-56 w-56 rounded-full bg-primary/[0.07] blur-3xl"
                    />

                    <div className="relative flex flex-col gap-5">
                        <div className="flex flex-wrap items-start justify-between gap-4">
                            <div className="flex min-w-0 items-start gap-4">
                                <span
                                    aria-hidden="true"
                                    className="flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-gradient-to-b from-primary/10 to-primary/5 text-primary ring-1 ring-primary/10"
                                >
                                    <MailIcon className="h-6 w-6" />
                                </span>
                                <div className="min-w-0">
                                    <h2 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                        Email server
                                    </h2>
                                    <p className="mt-1.5 max-w-xl text-[15px] leading-relaxed text-muted">
                                        Konfigurasi email dikelola server melalui environment variables; halaman ini
                                        hanya menampilkan ringkasannya.
                                    </p>
                                </div>
                            </div>
                            <Badge tone={mailerInfo.badgeTone}>{mailerInfo.badgeLabel}</Badge>
                        </div>

                        <dl className="surface-inset relative flex flex-col divide-y divide-black/5 text-[13px]">
                            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-4 py-3">
                                <dt className="font-medium text-muted">Mailer</dt>
                                <dd className="min-w-0">
                                    <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink">
                                        {mailer || '—'}
                                    </code>
                                </dd>
                            </div>
                            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-4 py-3">
                                <dt className="font-medium text-muted">Pengirim</dt>
                                <dd className="min-w-0 text-right break-words text-ink">
                                    {fromName || fromAddress ? (
                                        <>
                                            {fromName ? <span className="font-medium">{fromName}</span> : null}
                                            {fromAddress ? (
                                                <span className="font-mono text-xs break-all text-muted">
                                                    {fromName ? ' ' : ''}&lt;{fromAddress}&gt;
                                                </span>
                                            ) : null}
                                        </>
                                    ) : (
                                        '—'
                                    )}
                                </dd>
                            </div>
                            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-4 py-3">
                                <dt className="font-medium text-muted">Antrean</dt>
                                <dd className="min-w-0">
                                    <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink">
                                        {queueConnection || '—'}
                                    </code>
                                </dd>
                            </div>
                        </dl>

                        {mailerInfo.isLog ? (
                            <p
                                role="note"
                                className="relative rounded-2xl border border-amber-200/70 bg-amber-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-amber-900"
                            >
                                Mailer <span className="font-mono text-xs">log</span> hanya menulis email ke log server
                                dan tidak mengirimkannya ke alamat tujuan. Gunakan mailer lain, misalnya{' '}
                                <span className="font-mono text-xs">resend</span>, agar email benar-benar terkirim.
                            </p>
                        ) : mailerInfo.isConfigured ? (
                            <p
                                role="note"
                                className="relative rounded-2xl border border-emerald-200/70 bg-emerald-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-emerald-900"
                            >
                                Pengiriman email aktif melalui mailer{' '}
                                <span className="font-mono text-xs">{mailer.toLowerCase()}</span>. Pastikan kredensial
                                mailer di environment server sudah benar sebelum mengirim email tes.
                            </p>
                        ) : (
                            <p
                                role="note"
                                className="surface-inset relative px-3.5 py-2.5 text-[13px] leading-relaxed text-muted"
                            >
                                Mailer belum dikonfigurasi di environment server. Atur{' '}
                                <span className="font-mono text-xs">MAIL_MAILER</span> agar email dapat dikirim.
                            </p>
                        )}

                        <p className="relative text-xs leading-relaxed text-muted">
                            Environment variables terkait:{' '}
                            <code className="font-mono text-[11px] text-ink/80">MAIL_MAILER</code>,{' '}
                            <code className="font-mono text-[11px] text-ink/80">MAIL_FROM_ADDRESS</code>,{' '}
                            <code className="font-mono text-[11px] text-ink/80">MAIL_FROM_NAME</code>,{' '}
                            <code className="font-mono text-[11px] text-ink/80">QUEUE_CONNECTION</code>, dan opsional{' '}
                            <code className="font-mono text-[11px] text-ink/80">RESEND_API_KEY</code> untuk Resend.
                        </p>
                    </div>
                </section>

                <section aria-label="Email tes" className="card-surface flex flex-col gap-4 p-6 lg:sticky lg:top-24">
                    <div>
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Email tes
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Antrekan email tes ke akun yang sedang masuk melalui outbox untuk memverifikasi konfigurasi
                            server dan antrean.
                        </p>
                    </div>

                    <dl className="surface-inset p-3.5 text-[13px]">
                        <div className="flex items-center justify-between gap-3">
                            <dt className="shrink-0 text-muted">Penerima</dt>
                            <dd
                                className="min-w-0 truncate font-mono text-xs text-ink/85"
                                title={currentEmail || undefined}
                            >
                                {currentEmail || 'Akun saat ini'}
                            </dd>
                        </div>
                    </dl>

                    {canManage ? (
                        <div className="flex flex-col gap-2.5">
                            <div>
                                <Button type="button" onClick={handleSendTest} disabled={sending} aria-busy={sending}>
                                    {sending ? 'Mengirim…' : 'Kirim email tes'}
                                </Button>
                            </div>
                            <p className="text-xs leading-relaxed text-muted">
                                Email tes diantrekan lewat outbox lalu dikirim mengikuti koneksi antrean. Maksimal 2
                                permintaan per menit.
                            </p>
                            {sendError ? (
                                <p
                                    role="alert"
                                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                                >
                                    {sendError}
                                </p>
                            ) : null}
                        </div>
                    ) : (
                        <p role="note" className="surface-inset px-3.5 py-2.5 text-[13px] leading-relaxed text-muted">
                            Hanya Admin atau Super Admin dengan izin pengaturan yang dapat mengirim email tes.
                        </p>
                    )}
                </section>
            </div>

            <section aria-label="Notifikasi otomatis" className="card-surface flex flex-col gap-4 p-6">
                <div className="min-w-0">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Notifikasi otomatis
                    </h2>
                    <p className="mt-1 max-w-2xl text-xs leading-relaxed text-muted">
                        Atur email otomatis untuk pengajuan baru, tanda terima responden, dan pembaruan review. Semua
                        opsi nonaktif secara default.
                    </p>
                </div>

                <p role="note" className="surface-inset px-3.5 py-2.5 text-[13px] leading-relaxed text-muted">
                    Semua email otomatis masuk ke outbox dan memerlukan queue worker yang berjalan agar terkirim.
                    Kegagalan pengiriman tidak menghalangi pengajuan maupun review, dan setiap email dapat dipantau di
                    daftar Antrean &amp; riwayat email di bawah.
                </p>

                {canManage ? (
                    <form onSubmit={handleSaveNotifications} noValidate className="flex flex-col gap-4">
                        <div className="flex flex-col gap-3">
                            {NOTIFICATION_TOGGLES.map((toggle) => (
                                <ToggleField
                                    key={toggle.key}
                                    id={toggle.id}
                                    label={toggle.label}
                                    description={toggle.description}
                                    checked={form.data[toggle.key]}
                                    onChange={(checked) => {
                                        form.setData(toggle.key, checked);
                                        form.clearErrors();
                                    }}
                                    disabled={form.processing}
                                />
                            ))}
                        </div>

                        <TextareaField
                            id="email-notification-officer-recipients"
                            label="Penerima notifikasi petugas (opsional)"
                            placeholder="admin@example.com, petugas@example.com"
                            value={form.data.officer_recipients}
                            onChange={(event) => {
                                form.setData('officer_recipients', event.target.value);
                                form.clearErrors();
                                setRecipientsClientError(null);
                            }}
                            error={recipientsError}
                            hint="Pisahkan dengan koma. Kosongkan untuk mengirim ke semua Admin/Super Admin aktif workspace."
                            rows={2}
                            disabled={form.processing}
                            autoComplete="off"
                            spellCheck={false}
                            className="font-mono"
                        />

                        {generalNotificationErrors.length > 0 ? (
                            <div
                                role="alert"
                                className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                            >
                                {generalNotificationErrors.map((message) => (
                                    <p key={message}>{message}</p>
                                ))}
                            </div>
                        ) : null}

                        <div className="flex flex-wrap items-center gap-3 pt-1">
                            <Button type="submit" disabled={!canManage || form.processing} aria-busy={form.processing}>
                                {form.processing ? 'Menyimpan…' : 'Simpan pengaturan notifikasi'}
                            </Button>
                        </div>
                    </form>
                ) : (
                    <div className="flex flex-col gap-4">
                        <dl className="flex flex-col gap-2.5">
                            {NOTIFICATION_TOGGLES.map((toggle) => {
                                const enabled = notificationSettings[toggle.key];

                                return (
                                    <div
                                        key={toggle.key}
                                        className="flex items-start justify-between gap-4 rounded-2xl border border-black/5 bg-black/[0.025] px-4 py-3"
                                    >
                                        <div className="min-w-0">
                                            <dt className="text-sm font-medium text-ink">{toggle.label}</dt>
                                            <dd className="mt-0.5 text-xs leading-relaxed text-muted">
                                                {toggle.description}
                                            </dd>
                                        </div>
                                        <Badge tone={enabled ? 'success' : 'neutral'}>
                                            {enabled ? 'Aktif' : 'Nonaktif'}
                                        </Badge>
                                    </div>
                                );
                            })}

                            <div className="surface-inset flex flex-col gap-1 px-4 py-3">
                                <dt className="text-sm font-medium text-ink">Penerima notifikasi petugas</dt>
                                <dd className="text-xs leading-relaxed text-muted">
                                    {savedRecipients.length > 0 ? (
                                        <span className="font-mono break-all text-ink/85">
                                            {savedRecipients.join(', ')}
                                        </span>
                                    ) : (
                                        'Semua Admin/Super Admin aktif'
                                    )}
                                </dd>
                            </div>
                        </dl>

                        <p
                            role="note"
                            className="rounded-2xl border border-black/5 bg-black/[0.02] px-4 py-3 text-xs leading-relaxed text-muted"
                        >
                            Hanya Admin atau Super Admin dengan izin pengaturan yang dapat mengubah pengaturan
                            notifikasi.
                        </p>
                    </div>
                )}
            </section>

            <section aria-label="Antrean dan riwayat email" className="card-surface flex flex-col gap-4 p-6">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Antrean &amp; riwayat email
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Email terbaru di outbox workspace, termasuk email tes dan notifikasi yang diantrekan.
                        </p>
                    </div>
                    <div className="chip">
                        <span className="text-muted">Total</span>
                        <span className="text-[13px] font-semibold text-ink tabular-nums">{items.length}</span>
                    </div>
                </div>

                {items.length === 0 ? (
                    <EmptyState
                        title="Belum ada email di outbox."
                        description="Email tes atau notifikasi yang diantrekan akan tampil di sini."
                    />
                ) : (
                    <ul className="flex flex-col gap-2.5">
                        {items.map((item) => (
                            <OutboxItem key={item.id} item={item} timezone={timezone} />
                        ))}
                    </ul>
                )}
            </section>
        </div>
    );
}

function OutboxItem({ item, timezone }: { item: EmailOutboxItem; timezone?: string }) {
    const status = statusBadge(item.status);
    const subject = item.subject.trim() || 'Tanpa subjek';
    const recipient = item.recipient.trim() || '—';
    const attempts = Number.isFinite(item.attempts) && item.attempts > 0 ? Math.floor(item.attempts) : 0;
    const lastError = typeof item.last_error === 'string' ? item.last_error.trim() : '';
    const createdAt = formatTimestamp(item.created_at, timezone);
    const sentAt = formatTimestamp(item.sent_at, timezone);

    return (
        <li>
            <article className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
                <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="min-w-0 flex-1 basis-56">
                        <h3 className="text-[15px] leading-snug font-semibold break-words text-ink">{subject}</h3>
                        <p className="mt-0.5 truncate font-mono text-xs text-muted" title={recipient}>
                            {recipient}
                        </p>
                    </div>
                    <Badge tone={status.tone}>{status.label}</Badge>
                </div>

                <dl className="grid gap-x-4 gap-y-2 border-t border-black/5 pt-3 text-xs sm:grid-cols-2 lg:grid-cols-4">
                    <div className="min-w-0">
                        <dt className="font-medium text-muted">Jenis</dt>
                        <dd className="mt-0.5 break-words text-ink/85">{purposeLabel(item.purpose)}</dd>
                    </div>
                    <div className="min-w-0">
                        <dt className="font-medium text-muted">Dibuat</dt>
                        <dd className="mt-0.5 text-ink/85" title={item.created_at}>
                            {createdAt !== '—' ? <time dateTime={item.created_at}>{createdAt}</time> : '—'}
                        </dd>
                    </div>
                    <div className="min-w-0">
                        <dt className="font-medium text-muted">Terkirim</dt>
                        <dd className="mt-0.5 text-ink/85" title={item.sent_at ?? undefined}>
                            {item.sent_at && sentAt !== '—' ? <time dateTime={item.sent_at}>{sentAt}</time> : '—'}
                        </dd>
                    </div>
                    <div className="min-w-0">
                        <dt className="font-medium text-muted">Percobaan</dt>
                        <dd className="mt-0.5 tabular-nums text-ink/85">{attempts} kali</dd>
                    </div>
                </dl>

                {lastError !== '' ? (
                    <p className="rounded-xl border border-rose-200/70 bg-rose-50 px-3 py-2 text-xs leading-relaxed break-words whitespace-pre-wrap text-rose-800">
                        <span className="font-semibold">Kesalahan terakhir:</span> {lastError}
                    </p>
                ) : null}
            </article>
        </li>
    );
}

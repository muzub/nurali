import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import type { EmailOutboxItem, EmailSettings, NotificationSettings, SharedPageProps } from '../../types';
import ToggleField from '../links/ToggleField';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { TextareaField, TextField } from '../ui/Field';

interface EmailSettingsPanelProps {
    settings: EmailSettings;
    items: EmailOutboxItem[];
    canManage: boolean;
    timezone?: string;
    notificationSettings: NotificationSettings;
}

type BadgeTone = 'neutral' | 'success' | 'warning' | 'danger';

type ChannelKey = 'telegram' | 'whatsapp';

type NotificationToggleKey =
    | 'officer_notifications_enabled'
    | 'respondent_receipt_enabled'
    | 'review_notifications_enabled';

interface NotificationSettingsForm {
    officer_notifications_enabled: boolean;
    respondent_receipt_enabled: boolean;
    review_notifications_enabled: boolean;
    officer_recipients: string;
    telegram_enabled: boolean;
    telegram_chat_id: string;
    telegram_message_thread_id: string;
    telegram_bot_token: string;
    whatsapp_enabled: boolean;
    whatsapp_gateway_url: string;
    whatsapp_target: string;
    whatsapp_api_key: string;
}

interface NotificationSettingsPayload {
    officer_notifications_enabled: boolean;
    respondent_receipt_enabled: boolean;
    review_notifications_enabled: boolean;
    officer_recipients: string;
    telegram_enabled: boolean;
    telegram_chat_id: string;
    telegram_message_thread_id: number | null;
    telegram_bot_token?: string;
    whatsapp_enabled: boolean;
    whatsapp_gateway_url: string;
    whatsapp_target: string;
    whatsapp_api_key?: string;
}

type NotificationFieldErrorKey =
    | 'officer_recipients'
    | 'telegram_chat_id'
    | 'telegram_message_thread_id'
    | 'telegram_bot_token'
    | 'whatsapp_gateway_url'
    | 'whatsapp_target'
    | 'whatsapp_api_key';

type NotificationClientErrors = Partial<Record<NotificationFieldErrorKey, string>>;

type ErrorBag = Record<string, string | undefined>;

const FALLBACK_TIMEZONE = 'Asia/Jakarta';
const MAX_OFFICER_RECIPIENTS = 50;
const MAX_OFFICER_RECIPIENTS_LENGTH = 4000;
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+$/;
const MAX_CHANNEL_FIELD_LENGTH = 128;
const MAX_WHATSAPP_GATEWAY_URL_LENGTH = 1000;
const TELEGRAM_CHAT_ID_PATTERN = /^-?\d+$/;
const POSITIVE_INTEGER_PATTERN = /^\d+$/;
const CHANNEL_TEST_FALLBACK_ERROR = 'Tes kanal gagal dikirim.';

const FIELD_ERROR_KEYS: ReadonlySet<string> = new Set([
    'officer_recipients',
    'telegram_chat_id',
    'telegram_message_thread_id',
    'telegram_bot_token',
    'whatsapp_gateway_url',
    'whatsapp_target',
    'whatsapp_api_key',
]);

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

function threadIdToInput(value: number | null): string {
    return typeof value === 'number' && Number.isFinite(value) ? String(value) : '';
}

function validateTelegramChatId(value: string, enabled: boolean): string | null {
    const trimmed = value.trim();

    if (trimmed === '') {
        return enabled ? 'Chat / Group ID Telegram wajib diisi saat Telegram diaktifkan.' : null;
    }

    if (trimmed.length > MAX_CHANNEL_FIELD_LENGTH) {
        return `Chat / Group ID Telegram maksimal ${MAX_CHANNEL_FIELD_LENGTH} karakter.`;
    }

    if (!TELEGRAM_CHAT_ID_PATTERN.test(trimmed)) {
        return 'Chat / Group ID Telegram harus berupa angka dan boleh diawali tanda minus.';
    }

    return null;
}

function validateTelegramMessageThreadId(value: string): string | null {
    const trimmed = value.trim();

    if (trimmed === '') {
        return null;
    }

    if (!POSITIVE_INTEGER_PATTERN.test(trimmed)) {
        return 'Message thread ID harus berupa bilangan bulat positif.';
    }

    const parsed = Number(trimmed);

    if (!Number.isSafeInteger(parsed) || parsed <= 0) {
        return 'Message thread ID harus berupa bilangan bulat positif.';
    }

    return null;
}

function parseTelegramMessageThreadId(value: string): number | null {
    const trimmed = value.trim();
    const parsed = Number(trimmed);

    return trimmed !== '' && Number.isSafeInteger(parsed) && parsed > 0 ? parsed : null;
}

function validateTelegramBotToken(value: string, enabled: boolean, tokenSet: boolean): string | null {
    if (!enabled || tokenSet || value.trim() !== '') {
        return null;
    }

    return 'Token bot Telegram wajib diisi saat Telegram diaktifkan.';
}

function isPrivateIpv4(host: string): boolean {
    const match = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);

    if (!match) {
        return false;
    }

    const octets = match.slice(1).map((part) => Number(part));

    if (octets.some((octet) => octet > 255)) {
        return true;
    }

    const [first, second, third] = octets;

    return (
        first === 0 ||
        first === 10 ||
        first === 127 ||
        (first === 100 && second >= 64 && second <= 127) ||
        (first === 169 && second === 254) ||
        (first === 172 && second >= 16 && second <= 31) ||
        (first === 192 && second === 168) ||
        (first === 192 && second === 0 && third === 0) ||
        (first === 198 && (second === 18 || second === 19)) ||
        first >= 224
    );
}

function isPublicIpv6Literal(host: string): boolean {
    const inner = host.replace(/^\[|\]$/g, '').toLowerCase();

    if (!inner.includes(':')) {
        return false;
    }

    const firstHextet = inner.split(':')[0];

    if (firstHextet === '') {
        return false;
    }

    const first = Number.parseInt(firstHextet, 16);

    return Number.isFinite(first) && first >= 0x2000 && first <= 0x3fff;
}

function isPrivateOrLocalHost(hostname: string): boolean {
    const host = hostname.toLowerCase().replace(/\.+$/, '');

    if (host === '') {
        return true;
    }

    if (host.startsWith('[') || host.includes(':')) {
        return !isPublicIpv6Literal(host);
    }

    if (host === 'localhost' || host.endsWith('.localhost') || host.endsWith('.local') || host.endsWith('.internal')) {
        return true;
    }

    if (/^\d{1,3}(?:\.\d{1,3}){3}$/.test(host)) {
        return isPrivateIpv4(host);
    }

    // Nama host satu label (tanpa titik) bukan domain publik.
    return !host.includes('.');
}

function validateWhatsappGatewayUrl(value: string, enabled: boolean): string | null {
    const trimmed = value.trim();

    if (trimmed === '') {
        return enabled ? 'URL gateway WhatsApp wajib diisi saat WhatsApp diaktifkan.' : null;
    }

    if (trimmed.length > MAX_WHATSAPP_GATEWAY_URL_LENGTH) {
        return `URL gateway WhatsApp maksimal ${MAX_WHATSAPP_GATEWAY_URL_LENGTH} karakter.`;
    }

    if (/\s/.test(trimmed)) {
        return 'URL gateway WhatsApp tidak boleh mengandung spasi.';
    }

    let url: URL;

    try {
        url = new URL(trimmed);
    } catch {
        return 'URL gateway WhatsApp tidak valid. Gunakan format https://host/path.';
    }

    if (url.protocol !== 'https:') {
        return 'URL gateway WhatsApp harus menggunakan https://.';
    }

    if (url.port === '0') {
        return 'URL gateway WhatsApp tidak valid. Port 0 tidak diperbolehkan.';
    }

    if (url.username !== '' || url.password !== '') {
        return 'URL gateway WhatsApp tidak boleh berisi kredensial pengguna.';
    }

    if (trimmed.includes('?') || trimmed.includes('#') || url.search !== '' || url.hash !== '') {
        return 'URL gateway WhatsApp tidak boleh berisi query atau fragment.';
    }

    if (isPrivateOrLocalHost(url.hostname)) {
        return 'Host gateway WhatsApp harus host publik, bukan localhost, domain lokal, atau alamat IP privat.';
    }

    return null;
}

function validateWhatsappTarget(value: string, enabled: boolean): string | null {
    const trimmed = value.trim();

    if (trimmed === '') {
        return enabled ? 'Nomor / target WhatsApp wajib diisi saat WhatsApp diaktifkan.' : null;
    }

    if (trimmed.length > MAX_CHANNEL_FIELD_LENGTH) {
        return `Nomor / target WhatsApp maksimal ${MAX_CHANNEL_FIELD_LENGTH} karakter.`;
    }

    return null;
}

function validateNotificationForm(
    data: NotificationSettingsForm,
    saved: NotificationSettings,
): NotificationClientErrors {
    const errors: NotificationClientErrors = {};

    const recipientsError = validateOfficerRecipients(data.officer_recipients);

    if (recipientsError !== null) {
        errors.officer_recipients = recipientsError;
    }

    const chatIdError = validateTelegramChatId(data.telegram_chat_id, data.telegram_enabled);

    if (chatIdError !== null) {
        errors.telegram_chat_id = chatIdError;
    }

    const threadIdError = validateTelegramMessageThreadId(data.telegram_message_thread_id);

    if (threadIdError !== null) {
        errors.telegram_message_thread_id = threadIdError;
    }

    const tokenError = validateTelegramBotToken(
        data.telegram_bot_token,
        data.telegram_enabled,
        saved.telegram_bot_token_set,
    );

    if (tokenError !== null) {
        errors.telegram_bot_token = tokenError;
    }

    const gatewayUrlError = validateWhatsappGatewayUrl(data.whatsapp_gateway_url, data.whatsapp_enabled);

    if (gatewayUrlError !== null) {
        errors.whatsapp_gateway_url = gatewayUrlError;
    }

    const targetError = validateWhatsappTarget(data.whatsapp_target, data.whatsapp_enabled);

    if (targetError !== null) {
        errors.whatsapp_target = targetError;
    }

    return errors;
}

function collectGeneralNotificationErrors(errors: ErrorBag): string[] {
    const messages: string[] = [];

    for (const [key, value] of Object.entries(errors)) {
        if (FIELD_ERROR_KEYS.has(key) || typeof value !== 'string') {
            continue;
        }

        const message = value.trim();

        if (message !== '' && !messages.includes(message)) {
            messages.push(message);
        }
    }

    return messages;
}

function channelTestErrorMessage(errors: Record<string, string>, channel: ChannelKey): string {
    const candidates = [errors.general, errors[channel], errors.channel];

    for (const candidate of candidates) {
        if (typeof candidate === 'string' && candidate.trim() !== '') {
            return candidate.trim();
        }
    }

    return firstErrorMessage(errors, CHANNEL_TEST_FALLBACK_ERROR);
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
    const [testingTelegram, setTestingTelegram] = useState(false);
    const [testingWhatsapp, setTestingWhatsapp] = useState(false);
    const [telegramTestError, setTelegramTestError] = useState<string | null>(null);
    const [whatsappTestError, setWhatsappTestError] = useState<string | null>(null);

    const form = useForm<NotificationSettingsForm>({
        officer_notifications_enabled: notificationSettings.officer_notifications_enabled,
        respondent_receipt_enabled: notificationSettings.respondent_receipt_enabled,
        review_notifications_enabled: notificationSettings.review_notifications_enabled,
        officer_recipients: notificationSettings.officer_recipients,
        telegram_enabled: notificationSettings.telegram_enabled,
        telegram_chat_id: notificationSettings.telegram_chat_id,
        telegram_message_thread_id: threadIdToInput(notificationSettings.telegram_message_thread_id),
        telegram_bot_token: '',
        whatsapp_enabled: notificationSettings.whatsapp_enabled,
        whatsapp_gateway_url: notificationSettings.whatsapp_gateway_url,
        whatsapp_target: notificationSettings.whatsapp_target,
        whatsapp_api_key: '',
    });
    const [clientErrors, setClientErrors] = useState<NotificationClientErrors>({});

    useEffect(() => {
        form.setData({
            officer_notifications_enabled: notificationSettings.officer_notifications_enabled,
            respondent_receipt_enabled: notificationSettings.respondent_receipt_enabled,
            review_notifications_enabled: notificationSettings.review_notifications_enabled,
            officer_recipients: notificationSettings.officer_recipients,
            telegram_enabled: notificationSettings.telegram_enabled,
            telegram_chat_id: notificationSettings.telegram_chat_id,
            telegram_message_thread_id: threadIdToInput(notificationSettings.telegram_message_thread_id),
            telegram_bot_token: '',
            whatsapp_enabled: notificationSettings.whatsapp_enabled,
            whatsapp_gateway_url: notificationSettings.whatsapp_gateway_url,
            whatsapp_target: notificationSettings.whatsapp_target,
            whatsapp_api_key: '',
        });
        setClientErrors({});
        form.clearErrors();
    }, [
        notificationSettings.officer_notifications_enabled,
        notificationSettings.respondent_receipt_enabled,
        notificationSettings.review_notifications_enabled,
        notificationSettings.officer_recipients,
        notificationSettings.telegram_enabled,
        notificationSettings.telegram_chat_id,
        notificationSettings.telegram_message_thread_id,
        notificationSettings.telegram_bot_token_set,
        notificationSettings.whatsapp_enabled,
        notificationSettings.whatsapp_gateway_url,
        notificationSettings.whatsapp_target,
        notificationSettings.whatsapp_api_key_set,
    ]);

    const serverErrors = form.errors as ErrorBag;

    function serverFieldError(key: NotificationFieldErrorKey): string | undefined {
        const message = serverErrors[key];

        return typeof message === 'string' && message.trim() !== '' ? message.trim() : undefined;
    }

    const recipientsError = clientErrors.officer_recipients ?? serverFieldError('officer_recipients');
    const telegramChatIdError = clientErrors.telegram_chat_id ?? serverFieldError('telegram_chat_id');
    const telegramThreadIdError =
        clientErrors.telegram_message_thread_id ?? serverFieldError('telegram_message_thread_id');
    const telegramBotTokenError = clientErrors.telegram_bot_token ?? serverFieldError('telegram_bot_token');
    const whatsappGatewayUrlError = clientErrors.whatsapp_gateway_url ?? serverFieldError('whatsapp_gateway_url');
    const whatsappTargetError = clientErrors.whatsapp_target ?? serverFieldError('whatsapp_target');
    const whatsappApiKeyError = clientErrors.whatsapp_api_key ?? serverFieldError('whatsapp_api_key');
    const generalNotificationErrors = collectGeneralNotificationErrors(serverErrors);
    const savedRecipients = parseRecipientList(notificationSettings.officer_recipients);
    const savedTelegramChatId = notificationSettings.telegram_chat_id.trim();
    const savedTelegramThreadId = threadIdToInput(notificationSettings.telegram_message_thread_id);
    const savedWhatsappGatewayUrl = notificationSettings.whatsapp_gateway_url.trim();
    const savedWhatsappTarget = notificationSettings.whatsapp_target.trim();
    const telegramTestReady =
        (notificationSettings.telegram_bot_token_set || form.data.telegram_bot_token.trim() !== '') &&
        form.data.telegram_chat_id.trim() !== '';
    const whatsappTestReady = form.data.whatsapp_gateway_url.trim() !== '' && form.data.whatsapp_target.trim() !== '';

    const mailer = settings.mailer.trim();
    const mailerInfo = mailerState(mailer);
    const fromName = settings.from_name.trim();
    const fromAddress = settings.from_address.trim();
    const queueConnection = settings.queue_connection.trim();
    const currentEmail = page.props.auth?.user?.email?.trim() ?? '';

    function clearClientError(key: NotificationFieldErrorKey) {
        form.clearErrors();
        setClientErrors((previous) => {
            if (!(key in previous)) {
                return previous;
            }

            const next = { ...previous };
            delete next[key];

            return next;
        });
    }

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

    function handleTestChannel(channel: ChannelKey) {
        if (!canManage) {
            return;
        }

        if (channel === 'telegram') {
            if (testingTelegram || !telegramTestReady) {
                return;
            }

            setTelegramTestError(null);
        } else {
            if (testingWhatsapp || !whatsappTestReady) {
                return;
            }

            setWhatsappTestError(null);
        }

        router.post(
            '/settings/email/channels/test',
            { channel },
            {
                preserveScroll: true,
                onStart: () => {
                    if (channel === 'telegram') {
                        setTestingTelegram(true);
                    } else {
                        setTestingWhatsapp(true);
                    }
                },
                onFinish: () => {
                    if (channel === 'telegram') {
                        setTestingTelegram(false);
                    } else {
                        setTestingWhatsapp(false);
                    }
                },
                onError: (errors) => {
                    const message = channelTestErrorMessage(errors, channel);

                    if (channel === 'telegram') {
                        setTelegramTestError(message);
                    } else {
                        setWhatsappTestError(message);
                    }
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

        const nextErrors = validateNotificationForm(form.data, notificationSettings);
        setClientErrors(nextErrors);

        if (Object.values(nextErrors).some(Boolean)) {
            return;
        }

        form.transform((data): NotificationSettingsPayload => {
            const payload: NotificationSettingsPayload = {
                officer_notifications_enabled: data.officer_notifications_enabled === true,
                respondent_receipt_enabled: data.respondent_receipt_enabled === true,
                review_notifications_enabled: data.review_notifications_enabled === true,
                officer_recipients: data.officer_recipients.trim(),
                telegram_enabled: data.telegram_enabled === true,
                telegram_chat_id: data.telegram_chat_id.trim(),
                telegram_message_thread_id: parseTelegramMessageThreadId(data.telegram_message_thread_id),
                whatsapp_enabled: data.whatsapp_enabled === true,
                whatsapp_gateway_url: data.whatsapp_gateway_url.trim(),
                whatsapp_target: data.whatsapp_target.trim(),
            };

            const telegramBotToken = data.telegram_bot_token.trim();

            if (telegramBotToken !== '') {
                payload.telegram_bot_token = telegramBotToken;
            }

            const whatsappApiKey = data.whatsapp_api_key.trim();

            if (whatsappApiKey !== '') {
                payload.whatsapp_api_key = whatsappApiKey;
            }

            return payload;
        });

        form.post('/settings/email/notifications', {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                form.clearErrors();
                form.setData((current) => ({
                    ...current,
                    telegram_bot_token: '',
                    whatsapp_api_key: '',
                }));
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
                                clearClientError('officer_recipients');
                            }}
                            error={recipientsError}
                            hint="Pisahkan dengan koma. Kosongkan untuk mengirim ke semua Admin/Super Admin aktif workspace."
                            rows={2}
                            disabled={form.processing}
                            autoComplete="off"
                            spellCheck={false}
                            className="font-mono"
                        />

                        <div className="flex flex-col gap-3 border-t border-black/8 pt-4">
                            <div className="min-w-0">
                                <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Kanal notifikasi
                                </h3>
                                <p className="mt-1 max-w-2xl text-xs leading-relaxed text-muted">
                                    Notifikasi otomatis yang sama juga dapat dikirim ke Telegram dan/atau WhatsApp.
                                    Kedua kanal nonaktif secara default dan boleh diisi sebelum diaktifkan.
                                </p>
                            </div>

                            <div className="grid items-start gap-4 lg:grid-cols-2">
                                <article aria-label="Kanal Telegram" className="surface-inset flex flex-col gap-3 p-4">
                                    <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="min-w-0">
                                            <h4 className="text-[15px] leading-snug font-semibold text-ink">
                                                Telegram
                                            </h4>
                                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                                Kirim notifikasi ke chat atau grup melalui bot Telegram.
                                            </p>
                                        </div>
                                        <Badge
                                            tone={notificationSettings.telegram_bot_token_set ? 'success' : 'neutral'}
                                        >
                                            {notificationSettings.telegram_bot_token_set
                                                ? 'Token tersimpan'
                                                : 'Belum diisi'}
                                        </Badge>
                                    </div>

                                    <ToggleField
                                        id="email-channel-telegram-enabled"
                                        label="Aktifkan Telegram"
                                        description="Notifikasi otomatis juga dikirim melalui bot Telegram."
                                        checked={form.data.telegram_enabled}
                                        onChange={(checked) => {
                                            form.setData('telegram_enabled', checked);
                                            form.clearErrors();
                                        }}
                                        disabled={form.processing}
                                    />

                                    <TextField
                                        id="email-channel-telegram-chat-id"
                                        label="Chat / Group ID Telegram"
                                        placeholder="-1001234567890"
                                        value={form.data.telegram_chat_id}
                                        onChange={(event) => {
                                            form.setData('telegram_chat_id', event.target.value);
                                            clearClientError('telegram_chat_id');
                                        }}
                                        error={telegramChatIdError}
                                        hint="ID chat atau grup; grup biasanya diawali tanda minus."
                                        disabled={form.processing}
                                        autoComplete="off"
                                        spellCheck={false}
                                        className="font-mono"
                                    />

                                    <TextField
                                        id="email-channel-telegram-thread-id"
                                        label="Message thread ID (opsional)"
                                        placeholder="Contoh: 42"
                                        value={form.data.telegram_message_thread_id}
                                        onChange={(event) => {
                                            form.setData('telegram_message_thread_id', event.target.value);
                                            clearClientError('telegram_message_thread_id');
                                        }}
                                        error={telegramThreadIdError}
                                        hint="Isi hanya untuk mengirim ke topik tertentu di grup forum Telegram."
                                        inputMode="numeric"
                                        disabled={form.processing}
                                        autoComplete="off"
                                        spellCheck={false}
                                        className="font-mono"
                                    />

                                    <TextField
                                        id="email-channel-telegram-bot-token"
                                        label="Token bot Telegram"
                                        type="password"
                                        placeholder={
                                            notificationSettings.telegram_bot_token_set
                                                ? 'Tersimpan — kosongkan untuk mempertahankan'
                                                : 'Belum diisi'
                                        }
                                        value={form.data.telegram_bot_token}
                                        onChange={(event) => {
                                            form.setData('telegram_bot_token', event.target.value);
                                            clearClientError('telegram_bot_token');
                                        }}
                                        error={telegramBotTokenError}
                                        hint="Hanya ditulis; token tersimpan tidak ditampilkan kembali."
                                        disabled={form.processing}
                                        autoComplete="new-password"
                                        spellCheck={false}
                                    />
                                </article>

                                <article aria-label="Kanal WhatsApp" className="surface-inset flex flex-col gap-3 p-4">
                                    <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="min-w-0">
                                            <h4 className="text-[15px] leading-snug font-semibold text-ink">
                                                WhatsApp
                                            </h4>
                                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                                Kirim notifikasi ke nomor atau target melalui gateway WhatsApp.
                                            </p>
                                        </div>
                                        <Badge tone={notificationSettings.whatsapp_api_key_set ? 'success' : 'neutral'}>
                                            {notificationSettings.whatsapp_api_key_set
                                                ? 'API key tersimpan'
                                                : 'Belum diisi'}
                                        </Badge>
                                    </div>

                                    <ToggleField
                                        id="email-channel-whatsapp-enabled"
                                        label="Aktifkan WhatsApp"
                                        description="Notifikasi otomatis juga dikirim melalui gateway WhatsApp."
                                        checked={form.data.whatsapp_enabled}
                                        onChange={(checked) => {
                                            form.setData('whatsapp_enabled', checked);
                                            form.clearErrors();
                                        }}
                                        disabled={form.processing}
                                    />

                                    <TextField
                                        id="email-channel-whatsapp-gateway-url"
                                        label="URL gateway WhatsApp"
                                        placeholder="https://gateway.example.com/notify"
                                        value={form.data.whatsapp_gateway_url}
                                        onChange={(event) => {
                                            form.setData('whatsapp_gateway_url', event.target.value);
                                            clearClientError('whatsapp_gateway_url');
                                        }}
                                        error={whatsappGatewayUrlError}
                                        hint="Wajib https:// dengan host publik; tanpa kredensial, query, atau fragment."
                                        disabled={form.processing}
                                        autoComplete="off"
                                        spellCheck={false}
                                        inputMode="url"
                                        className="font-mono"
                                    />

                                    <TextField
                                        id="email-channel-whatsapp-target"
                                        label="Nomor / target WhatsApp"
                                        placeholder="6281234567890"
                                        value={form.data.whatsapp_target}
                                        onChange={(event) => {
                                            form.setData('whatsapp_target', event.target.value);
                                            clearClientError('whatsapp_target');
                                        }}
                                        error={whatsappTargetError}
                                        hint="Contoh: 6281234567890 (format internasional tanpa tanda +)."
                                        disabled={form.processing}
                                        autoComplete="off"
                                        spellCheck={false}
                                        className="font-mono"
                                    />

                                    <TextField
                                        id="email-channel-whatsapp-api-key"
                                        label="API key gateway WhatsApp"
                                        type="password"
                                        placeholder={
                                            notificationSettings.whatsapp_api_key_set
                                                ? 'Tersimpan — kosongkan untuk mempertahankan'
                                                : 'Belum diisi'
                                        }
                                        value={form.data.whatsapp_api_key}
                                        onChange={(event) => {
                                            form.setData('whatsapp_api_key', event.target.value);
                                            clearClientError('whatsapp_api_key');
                                        }}
                                        error={whatsappApiKeyError}
                                        hint="Opsional; hanya ditulis dan tidak ditampilkan kembali."
                                        disabled={form.processing}
                                        autoComplete="new-password"
                                        spellCheck={false}
                                    />
                                </article>
                            </div>
                        </div>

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

                        <div className="flex flex-col gap-3 border-t border-black/8 pt-4">
                            <div className="min-w-0">
                                <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Kanal notifikasi
                                </h3>
                                <p className="mt-1 max-w-2xl text-xs leading-relaxed text-muted">
                                    Ringkasan konfigurasi kanal Telegram dan WhatsApp yang tersimpan.
                                </p>
                            </div>

                            <div className="grid items-start gap-4 lg:grid-cols-2">
                                <article aria-label="Kanal Telegram" className="surface-inset flex flex-col gap-3 p-4">
                                    <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="min-w-0">
                                            <h4 className="text-[15px] leading-snug font-semibold text-ink">
                                                Telegram
                                            </h4>
                                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                                Notifikasi otomatis melalui bot Telegram.
                                            </p>
                                        </div>
                                        <Badge tone={notificationSettings.telegram_enabled ? 'success' : 'neutral'}>
                                            {notificationSettings.telegram_enabled ? 'Aktif' : 'Nonaktif'}
                                        </Badge>
                                    </div>

                                    <dl className="flex flex-col gap-2 text-[13px]">
                                        <div className="flex items-start justify-between gap-3">
                                            <dt className="shrink-0 text-muted">Chat / Group ID</dt>
                                            <dd className="min-w-0 text-right font-mono text-xs break-all text-ink/85">
                                                {savedTelegramChatId || '—'}
                                            </dd>
                                        </div>
                                        <div className="flex items-start justify-between gap-3">
                                            <dt className="shrink-0 text-muted">Message thread ID</dt>
                                            <dd className="min-w-0 text-right font-mono text-xs text-ink/85">
                                                {savedTelegramThreadId || '—'}
                                            </dd>
                                        </div>
                                        <div className="flex items-center justify-between gap-3">
                                            <dt className="text-muted">Token bot</dt>
                                            <dd>
                                                <Badge
                                                    tone={
                                                        notificationSettings.telegram_bot_token_set
                                                            ? 'success'
                                                            : 'neutral'
                                                    }
                                                >
                                                    {notificationSettings.telegram_bot_token_set
                                                        ? 'Tersimpan'
                                                        : 'Belum diisi'}
                                                </Badge>
                                            </dd>
                                        </div>
                                    </dl>
                                </article>

                                <article aria-label="Kanal WhatsApp" className="surface-inset flex flex-col gap-3 p-4">
                                    <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="min-w-0">
                                            <h4 className="text-[15px] leading-snug font-semibold text-ink">
                                                WhatsApp
                                            </h4>
                                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                                Notifikasi otomatis melalui gateway WhatsApp.
                                            </p>
                                        </div>
                                        <Badge tone={notificationSettings.whatsapp_enabled ? 'success' : 'neutral'}>
                                            {notificationSettings.whatsapp_enabled ? 'Aktif' : 'Nonaktif'}
                                        </Badge>
                                    </div>

                                    <dl className="flex flex-col gap-2 text-[13px]">
                                        <div className="flex items-start justify-between gap-3">
                                            <dt className="shrink-0 text-muted">URL gateway</dt>
                                            <dd className="min-w-0 text-right font-mono text-xs break-all text-ink/85">
                                                {savedWhatsappGatewayUrl || '—'}
                                            </dd>
                                        </div>
                                        <div className="flex items-start justify-between gap-3">
                                            <dt className="shrink-0 text-muted">Nomor / target</dt>
                                            <dd className="min-w-0 text-right font-mono text-xs break-all text-ink/85">
                                                {savedWhatsappTarget || '—'}
                                            </dd>
                                        </div>
                                        <div className="flex items-center justify-between gap-3">
                                            <dt className="text-muted">API key</dt>
                                            <dd>
                                                <Badge
                                                    tone={
                                                        notificationSettings.whatsapp_api_key_set
                                                            ? 'success'
                                                            : 'neutral'
                                                    }
                                                >
                                                    {notificationSettings.whatsapp_api_key_set
                                                        ? 'Tersimpan'
                                                        : 'Belum diisi'}
                                                </Badge>
                                            </dd>
                                        </div>
                                    </dl>
                                </article>
                            </div>
                        </div>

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

            {canManage ? (
                <section aria-label="Tes kanal" className="card-surface flex flex-col gap-4 p-6">
                    <div className="min-w-0">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Tes kanal
                        </h2>
                        <p className="mt-1 max-w-2xl text-xs leading-relaxed text-muted">
                            Kirim pesan tes ke Telegram atau WhatsApp memakai konfigurasi yang tersimpan untuk
                            memverifikasi koneksi kanal. Pesan tes dikirim langsung oleh server; kanal nonaktif tetap
                            dapat diuji selama kredensial dan tujuan sudah lengkap.
                        </p>
                    </div>

                    <div className="grid items-start gap-4 lg:grid-cols-2">
                        <ChannelTestPanel
                            title="Telegram"
                            description="Pesan tes dikirim ke chat atau grup Telegram yang tersimpan."
                            enabled={notificationSettings.telegram_enabled}
                            ready={telegramTestReady}
                            hint="Simpan konfigurasi terlebih dahulu. Token bot dan chat/group ID perlu diisi agar pesan tes dapat dikirim."
                            testing={testingTelegram}
                            error={telegramTestError}
                            testLabel="Tes Telegram"
                            onTest={() => handleTestChannel('telegram')}
                        />
                        <ChannelTestPanel
                            title="WhatsApp"
                            description="Pesan tes dikirim ke nomor atau target WhatsApp melalui gateway yang tersimpan."
                            enabled={notificationSettings.whatsapp_enabled}
                            ready={whatsappTestReady}
                            hint="Simpan konfigurasi terlebih dahulu. URL gateway dan nomor/target WhatsApp perlu diisi agar pesan tes dapat dikirim."
                            testing={testingWhatsapp}
                            error={whatsappTestError}
                            testLabel="Tes WhatsApp"
                            onTest={() => handleTestChannel('whatsapp')}
                        />
                    </div>
                </section>
            ) : null}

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

interface ChannelTestPanelProps {
    title: string;
    description: string;
    enabled: boolean;
    ready: boolean;
    hint: string;
    testing: boolean;
    error: string | null;
    testLabel: string;
    onTest: () => void;
}

function ChannelTestPanel({
    title,
    description,
    enabled,
    ready,
    hint,
    testing,
    error,
    testLabel,
    onTest,
}: ChannelTestPanelProps) {
    return (
        <article aria-label={`Tes ${title}`} className="surface-inset flex flex-col gap-3 p-4">
            <div className="flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                    <h3 className="text-[15px] leading-snug font-semibold text-ink">{title}</h3>
                    <p className="mt-0.5 text-xs leading-relaxed text-muted">{description}</p>
                </div>
                <Badge tone={enabled ? 'success' : 'neutral'}>{enabled ? 'Aktif' : 'Nonaktif'}</Badge>
            </div>

            <div className="flex flex-wrap items-center gap-2">
                <Button
                    type="button"
                    variant="secondary"
                    onClick={onTest}
                    disabled={!ready || testing}
                    aria-busy={testing}
                >
                    {testing ? 'Mengirim…' : testLabel}
                </Button>
            </div>

            {!ready ? <p className="text-xs leading-relaxed text-muted">{hint}</p> : null}

            {error ? (
                <p
                    role="alert"
                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                >
                    {error}
                </p>
            ) : null}
        </article>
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

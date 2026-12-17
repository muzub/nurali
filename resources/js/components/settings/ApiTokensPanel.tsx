import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import type { ApiToken } from '../../types';
import CopyButton from '../links/CopyButton';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { TextField } from '../ui/Field';

type CreateTokenFormValues = {
    name: string;
    expires_in_days: number | null;
};

type CreateTokenErrors = {
    name?: string;
    expires_in_days?: string;
    general?: string;
};

type ApiTokensFlashProps = {
    flash?: {
        toast?: string;
        api_token_raw?: string;
        api_token_raw_created?: string;
    };
    [key: string]: unknown;
};

interface ApiTokensPanelProps {
    tokens: ApiToken[];
    canEdit: boolean;
}

const MAX_TOKEN_NAME_LENGTH = 100;
const MAX_EXPIRES_IN_DAYS = 365;

function nonEmpty(value: string | null | undefined): string | null {
    return typeof value === 'string' && value.trim() !== '' ? value.trim() : null;
}

function extractFieldErrors(errors: object): Record<string, string> {
    const result: Record<string, string> = {};

    for (const [key, value] of Object.entries(errors)) {
        if (typeof value === 'string' && value.trim() !== '') {
            result[key] = value;
        }
    }

    return result;
}

function normalizeCreateErrors(raw: Record<string, string>): CreateTokenErrors {
    const next: CreateTokenErrors = {};

    if (raw.name) {
        next.name = raw.name;
    }

    if (raw.expires_in_days) {
        next.expires_in_days = raw.expires_in_days;
    }

    if (raw.general) {
        next.general = raw.general;
    } else {
        const other = Object.entries(raw).find(([key]) => key !== 'name' && key !== 'expires_in_days');

        if (other) {
            next.general = other[1];
        }
    }

    return next;
}

function validateCreateTokenForm(values: CreateTokenFormValues): CreateTokenErrors {
    const errors: CreateTokenErrors = {};
    const name = values.name.trim();

    if (name === '') {
        errors.name = 'Nama token wajib diisi.';
    } else if (name.length > MAX_TOKEN_NAME_LENGTH) {
        errors.name = `Nama token maksimal ${MAX_TOKEN_NAME_LENGTH} karakter.`;
    }

    if (values.expires_in_days !== null) {
        if (
            !Number.isInteger(values.expires_in_days) ||
            values.expires_in_days < 1 ||
            values.expires_in_days > MAX_EXPIRES_IN_DAYS
        ) {
            errors.expires_in_days = `Kedaluwarsa harus bilangan bulat 1–${MAX_EXPIRES_IN_DAYS} hari.`;
        }
    }

    return errors;
}

function firstErrorMessage(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message ?? fallback;
}

function formatTimestamp(value: string | null | undefined): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '—';
    }

    return formatDate(value) || '—';
}

function tokenStatus(token: ApiToken): {
    label: string;
    tone: 'success' | 'warning' | 'danger';
} {
    if (token.is_revoked) {
        return { label: 'Dicabut', tone: 'danger' };
    }

    if (token.is_expired) {
        return { label: 'Kedaluwarsa', tone: 'warning' };
    }

    return { label: 'Aktif', tone: 'success' };
}

export default function ApiTokensPanel({ tokens, canEdit }: ApiTokensPanelProps) {
    const page = usePage<ApiTokensFlashProps>();
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const flashRawToken =
        typeof flash.api_token_raw === 'string' && flash.api_token_raw.trim() !== ''
            ? flash.api_token_raw.trim()
            : typeof flash.api_token_raw_created === 'string' && flash.api_token_raw_created.trim() !== ''
              ? flash.api_token_raw_created.trim()
              : null;

    const form = useForm<CreateTokenFormValues>({ name: '', expires_in_days: null });
    const [clientErrors, setClientErrors] = useState<CreateTokenErrors>({});
    const [newToken, setNewToken] = useState<string | null>(flashRawToken);
    const [newTokenName, setNewTokenName] = useState<string | null>(null);
    const lastFlashToken = useRef<string | null>(flashRawToken);
    const pendingCreatedName = useRef<string | null>(null);

    useEffect(() => {
        if (flashRawToken === null || flashRawToken === lastFlashToken.current) {
            return;
        }

        lastFlashToken.current = flashRawToken;
        setNewToken(flashRawToken);
        setNewTokenName(pendingCreatedName.current);
        pendingCreatedName.current = null;
    }, [flashRawToken]);

    const serverErrors = normalizeCreateErrors(extractFieldErrors(form.errors));
    const errors: CreateTokenErrors = {
        name: clientErrors.name ?? serverErrors.name,
        expires_in_days: clientErrors.expires_in_days ?? serverErrors.expires_in_days,
        general: serverErrors.general,
    };

    const totalCount = tokens.length;
    const activeCount = tokens.filter((token) => !token.is_revoked && !token.is_expired).length;
    const inactiveCount = totalCount - activeCount;

    const expiresValue =
        form.data.expires_in_days === null || Number.isNaN(form.data.expires_in_days)
            ? ''
            : String(form.data.expires_in_days);

    function clearServerErrors() {
        if (form.hasErrors) {
            form.clearErrors();
        }
    }

    function handleNameChange(value: string) {
        form.setData('name', value);
        setClientErrors((previous) => {
            if (!previous.name) {
                return previous;
            }

            const next = { ...previous };
            delete next.name;
            return next;
        });
        clearServerErrors();
    }

    function handleExpiresChange(raw: string) {
        const trimmed = raw.trim();
        let next: number | null = null;

        if (trimmed !== '') {
            const parsed = Number(trimmed);
            next = Number.isFinite(parsed) ? parsed : Number.NaN;
        }

        form.setData('expires_in_days', next);
        setClientErrors((previous) => {
            if (!previous.expires_in_days) {
                return previous;
            }

            const nextErrors = { ...previous };
            delete nextErrors.expires_in_days;
            return nextErrors;
        });
        clearServerErrors();
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!canEdit || form.processing) {
            return;
        }

        const nextErrors = validateCreateTokenForm(form.data);
        setClientErrors(nextErrors);

        if (Object.keys(nextErrors).length > 0) {
            return;
        }

        const trimmedName = form.data.name.trim();

        form.clearErrors();
        form.transform((data) => {
            const payload: { name: string; expires_in_days?: number } = { name: data.name.trim() };

            if (data.expires_in_days !== null && Number.isInteger(data.expires_in_days)) {
                payload.expires_in_days = data.expires_in_days;
            }

            return payload;
        });
        pendingCreatedName.current = trimmedName;
        form.post('/settings/api-tokens', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setClientErrors({});
            },
            onError: () => {
                pendingCreatedName.current = null;
            },
        });
    }

    function dismissNewToken() {
        setNewToken(null);
        setNewTokenName(null);
    }

    return (
        <div className="flex flex-col gap-4">
            {newToken ? (
                <section
                    aria-label="Token API baru"
                    className="flex flex-col gap-3 rounded-2xl border border-amber-200/70 bg-amber-50/70 p-5 shadow-card"
                >
                    <div className="flex flex-wrap items-start justify-between gap-2">
                        <div>
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Token API baru
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-amber-900">
                                {newTokenName ? (
                                    <>
                                        Token <span className="font-semibold">{newTokenName}</span> berhasil
                                        dibuat.{' '}
                                    </>
                                ) : null}
                                <span className="font-semibold">
                                    Salin sekarang — token tidak akan ditampilkan lagi.
                                </span>
                            </p>
                        </div>
                        <Badge tone="warning">Hanya sekali</Badge>
                    </div>

                    <code className="block rounded-xl border border-amber-200/70 bg-white px-3 py-2 font-mono text-xs break-all text-ink">
                        {newToken}
                    </code>

                    <div className="flex flex-wrap items-center gap-2">
                        <CopyButton text={newToken} label="Salin" />
                        <Button type="button" variant="secondary" size="sm" onClick={dismissNewToken}>
                            Sembunyikan
                        </Button>
                    </div>

                    <p className="text-[11px] leading-relaxed text-amber-900/80">
                        Demi keamanan, token mentah hanya ditampilkan sekali setelah dibuat dan tidak dapat dilihat lagi
                        setelah halaman ditinggalkan atau kartu ini disembunyikan.
                    </p>
                </section>
            ) : null}

            <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
                <section aria-label="Daftar token API" className="flex flex-col gap-4">
                    <dl className="grid gap-2 sm:grid-cols-3">
                        <StatBox label="Total token" value={totalCount} />
                        <StatBox label="Aktif" value={activeCount} />
                        <StatBox label="Dicabut / kedaluwarsa" value={inactiveCount} />
                    </dl>

                    {tokens.length === 0 ? (
                        <EmptyState
                            title="Belum ada token API."
                            description={
                                canEdit
                                    ? 'Buat token pertama melalui panel Buat token baru untuk mulai mengakses API.'
                                    : 'Token API yang dibuat untuk workspace ini akan tampil di sini.'
                            }
                        />
                    ) : (
                        <div className="flex flex-col gap-3">
                            {tokens.map((token) => (
                                <ApiTokenCard key={token.id} token={token} canEdit={canEdit} />
                            ))}
                        </div>
                    )}
                </section>

                {canEdit ? (
                    <aside
                        aria-label="Buat token baru"
                        className="rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24"
                    >
                        <div className="mb-4">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Buat token baru
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Token API dipakai untuk mengakses endpoint <span className="font-mono">/api/v1</span>{' '}
                                dengan header <span className="font-mono">Authorization: Bearer &lt;token&gt;</span>.
                            </p>
                        </div>

                        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                            {errors.general ? (
                                <p
                                    role="alert"
                                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                                >
                                    {errors.general}
                                </p>
                            ) : null}

                            <TextField
                                id="api-token-name"
                                label="Nama"
                                placeholder="Contoh: Integrasi Android"
                                value={form.data.name}
                                onChange={(event) => handleNameChange(event.target.value)}
                                error={errors.name}
                                hint={`Wajib diisi, maksimal ${MAX_TOKEN_NAME_LENGTH} karakter.`}
                                maxLength={MAX_TOKEN_NAME_LENGTH}
                                required
                                disabled={form.processing}
                                autoComplete="off"
                            />

                            <TextField
                                id="api-token-expires-in-days"
                                label="Kedaluwarsa (hari)"
                                type="number"
                                min={1}
                                max={MAX_EXPIRES_IN_DAYS}
                                step={1}
                                inputMode="numeric"
                                placeholder="Kosong = tanpa kedaluwarsa"
                                value={expiresValue}
                                onChange={(event) => handleExpiresChange(event.target.value)}
                                error={errors.expires_in_days}
                                hint={`Opsional, isi angka 1–${MAX_EXPIRES_IN_DAYS}. Kosongkan agar token tidak kedaluwarsa.`}
                                disabled={form.processing}
                            />

                            <div className="flex items-center gap-2 pt-1">
                                <Button type="submit" disabled={form.processing}>
                                    {form.processing ? 'Membuat…' : 'Buat token'}
                                </Button>
                            </div>
                        </form>
                    </aside>
                ) : (
                    <aside
                        role="note"
                        className="rounded-3xl border border-black/5 bg-white/75 p-5 text-[13px] leading-relaxed text-muted"
                    >
                        Pembuatan dan pencabutan token API membutuhkan izin <span className="font-mono">settings</span>,
                        jadi panel ini hanya dapat dilihat.
                    </aside>
                )}
            </div>
        </div>
    );
}

function StatBox({ label, value }: { label: string; value: number }) {
    return (
        <div className="rounded-2xl border border-black/5 bg-white px-3.5 py-2.5">
            <dt className="text-xs font-medium text-muted">{label}</dt>
            <dd className="mt-0.5 font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                {value}
            </dd>
        </div>
    );
}

function ApiTokenCard({ token, canEdit }: { token: ApiToken; canEdit: boolean }) {
    const [confirmingRevoke, setConfirmingRevoke] = useState(false);
    const [revoking, setRevoking] = useState(false);
    const [actionError, setActionError] = useState<string | null>(null);

    const status = tokenStatus(token);
    const prefix = token.token_prefix.trim();
    const prefixLabel = prefix !== '' ? `${prefix}…` : '—';
    const name = nonEmpty(token.name) ?? 'Tanpa nama';
    const owner = nonEmpty(token.user_name) ?? nonEmpty(token.user_email) ?? '—';
    const createdAt = formatTimestamp(token.created_at);
    const expiresAt = token.expires_at ? formatTimestamp(token.expires_at) : null;
    const lastUsedAt = token.last_used_at ? formatTimestamp(token.last_used_at) : null;

    function revokeToken() {
        if (revoking) {
            return;
        }

        setActionError(null);
        router.delete(`/settings/api-tokens/${token.id}`, {
            preserveScroll: true,
            onStart: () => setRevoking(true),
            onFinish: () => setRevoking(false),
            onSuccess: () => setConfirmingRevoke(false),
            onError: (errors) => setActionError(firstErrorMessage(errors, 'Gagal mencabut token. Silakan coba lagi.')),
        });
    }

    return (
        <article className="rounded-3xl border border-black/5 bg-white p-6 shadow-card transition-[border-color,box-shadow] duration-200 hover:border-primary/25 hover:shadow-card-hover">
            <div className="flex flex-col gap-3">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                            <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-all text-ink">
                                {name}
                            </h3>
                            <Badge tone={status.tone}>{status.label}</Badge>
                        </div>
                        <p className="mt-1 text-xs text-muted">
                            Prefix{' '}
                            <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink/85">
                                {prefixLabel}
                            </code>
                        </p>
                    </div>
                </div>

                <dl className="grid gap-x-4 gap-y-2 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs sm:grid-cols-2 lg:grid-cols-4">
                    <div className="min-w-0">
                        <dt className="text-xs font-medium text-muted">Pemilik</dt>
                        <dd className="mt-0.5 break-words text-ink/85" title={nonEmpty(token.user_email) ?? undefined}>
                            {owner}
                        </dd>
                    </div>
                    <div className="min-w-0">
                        <dt className="text-xs font-medium text-muted">Dibuat</dt>
                        <dd className="mt-0.5 text-ink/85" title={token.created_at}>
                            <time dateTime={token.created_at}>{createdAt}</time>
                        </dd>
                    </div>
                    <div className="min-w-0">
                        <dt className="text-xs font-medium text-muted">Kedaluwarsa</dt>
                        <dd className="mt-0.5 text-ink/85" title={token.expires_at ?? undefined}>
                            {token.expires_at ? (
                                <time dateTime={token.expires_at}>{expiresAt}</time>
                            ) : (
                                'Tidak kedaluwarsa'
                            )}
                        </dd>
                    </div>
                    <div className="min-w-0">
                        <dt className="text-xs font-medium text-muted">Terakhir dipakai</dt>
                        <dd className="mt-0.5 text-ink/85" title={token.last_used_at ?? undefined}>
                            {token.last_used_at ? (
                                <time dateTime={token.last_used_at}>{lastUsedAt}</time>
                            ) : (
                                'Belum pernah'
                            )}
                        </dd>
                    </div>
                </dl>

                {actionError ? (
                    <p
                        role="alert"
                        className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                    >
                        {actionError}
                    </p>
                ) : null}

                {canEdit && !token.is_revoked ? (
                    confirmingRevoke ? (
                        <div className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 p-3.5">
                            <p className="text-xs leading-relaxed text-rose-900">
                                Cabut token <span className="font-semibold">{name}</span>? Aplikasi yang memakai token
                                ini akan langsung ditolak.
                            </p>
                            <div className="flex flex-wrap items-center gap-2">
                                <Button
                                    type="button"
                                    variant="danger"
                                    size="sm"
                                    onClick={revokeToken}
                                    disabled={revoking}
                                >
                                    {revoking ? 'Mencabut…' : 'Ya, cabut'}
                                </Button>
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => {
                                        if (!revoking) {
                                            setConfirmingRevoke(false);
                                        }
                                    }}
                                    disabled={revoking}
                                >
                                    Batal
                                </Button>
                            </div>
                        </div>
                    ) : (
                        <div className="flex flex-wrap items-center gap-2 border-t border-black/8 pt-3">
                            <Button
                                type="button"
                                variant="danger"
                                size="sm"
                                onClick={() => {
                                    setActionError(null);
                                    setConfirmingRevoke(true);
                                }}
                                disabled={revoking}
                                aria-expanded={confirmingRevoke}
                            >
                                Cabut
                            </Button>
                        </div>
                    )
                ) : null}
            </div>
        </article>
    );
}

import { Head, Link } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import Badge from '../../components/ui/Badge';
import Button, { buttonClasses } from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import { TextField } from '../../components/ui/Field';
import { formatDate } from '../../lib/format';
import {
    acceptInvitationErrorMessage,
    parseAcceptInvitationResult,
    parseInvitationApiError,
    parsePublicInvitation,
} from '../../schemas/invitations';
import type { AcceptInvitationResult, PublicInvitation } from '../../types';

interface ActivateProps {
    token: string;
}

interface LoadError {
    message: string;
    retryable: boolean;
}

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

const cardClasses = 'rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] sm:p-6';

export default function Activate({ token }: ActivateProps) {
    const [loading, setLoading] = useState(true);
    const [loadError, setLoadError] = useState<LoadError | null>(null);
    const [invitation, setInvitation] = useState<PublicInvitation | null>(null);
    const [name, setName] = useState('');
    const [password, setPassword] = useState('');
    const [confirmPassword, setConfirmPassword] = useState('');
    const [showPassword, setShowPassword] = useState(false);
    const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
    const [formError, setFormError] = useState<string | null>(null);
    const [submitting, setSubmitting] = useState(false);
    const [result, setResult] = useState<AcceptInvitationResult | null>(null);
    const [reloadKey, setReloadKey] = useState(0);

    useEffect(() => {
        let cancelled = false;

        setLoading(true);
        setLoadError(null);
        setInvitation(null);
        setName('');
        setPassword('');
        setConfirmPassword('');
        setShowPassword(false);
        setFieldErrors({});
        setFormError(null);
        setSubmitting(false);
        setResult(null);

        async function load() {
            try {
                const response = await fetch(`/api/v1/public/invitations/${encodeURIComponent(token)}`, {
                    method: 'GET',
                    headers: { Accept: 'application/json' },
                    credentials: 'omit',
                    cache: 'no-store',
                });
                const body = await readJson(response);

                if (cancelled) {
                    return;
                }

                if (!response.ok) {
                    setLoadError({
                        message: 'Undangan tidak ditemukan atau sudah kedaluwarsa.',
                        retryable: false,
                    });
                    return;
                }

                const parsed = parsePublicInvitation(body);

                if (!parsed || !parsed.valid) {
                    setLoadError({
                        message: 'Undangan tidak ditemukan atau sudah kedaluwarsa.',
                        retryable: false,
                    });
                    return;
                }

                setInvitation(parsed);
            } catch {
                if (!cancelled) {
                    setLoadError({
                        message: 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.',
                        retryable: true,
                    });
                }
            } finally {
                if (!cancelled) {
                    setLoading(false);
                }
            }
        }

        void load();

        return () => {
            cancelled = true;
        };
    }, [token, reloadKey]);

    function clearFieldError(key: string) {
        setFieldErrors((previous) => {
            if (!(key in previous)) {
                return previous;
            }

            const next = { ...previous };
            delete next[key];

            return next;
        });
    }

    async function acceptInvitation(current: PublicInvitation) {
        setSubmitting(true);
        setFormError(null);

        try {
            const payload = current.existing_account ? { password } : { name: name.trim(), password };

            const response = await fetch(`/api/v1/public/invitations/${encodeURIComponent(token)}/accept`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'omit',
                body: JSON.stringify(payload),
            });
            const body = await readJson(response);

            if (response.ok) {
                const parsed = parseAcceptInvitationResult(body);

                if (!parsed) {
                    setFormError('Respons server tidak valid. Silakan coba lagi beberapa saat lagi.');
                    return;
                }

                setResult(parsed);
                setPassword('');
                setConfirmPassword('');
                setFieldErrors({});
                setFormError(null);
                return;
            }

            const apiError = parseInvitationApiError(body);
            setFieldErrors(apiError.field_errors);
            setFormError(acceptInvitationErrorMessage(response.status, apiError));
        } catch {
            setFormError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setSubmitting(false);
        }
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!invitation || submitting) {
            return;
        }

        const nextErrors: Record<string, string> = {};

        if (!invitation.existing_account) {
            const trimmedName = name.trim();

            if (!trimmedName) {
                nextErrors.name = 'Nama lengkap wajib diisi.';
            } else if (trimmedName.length > 255) {
                nextErrors.name = 'Nama maksimal 255 karakter.';
            }
        }

        if (password === '') {
            nextErrors.password = 'Password wajib diisi.';
        } else if (!invitation.existing_account && password.length < 8) {
            nextErrors.password = 'Password minimal 8 karakter.';
        }

        if (!invitation.existing_account) {
            if (confirmPassword === '') {
                nextErrors.confirm_password = 'Konfirmasi password wajib diisi.';
            } else if (confirmPassword !== password) {
                nextErrors.confirm_password = 'Konfirmasi password tidak sama.';
            }
        }

        setFieldErrors(nextErrors);

        if (Object.keys(nextErrors).length > 0) {
            setFormError(null);
            return;
        }

        void acceptInvitation(invitation);
    }

    const confirmError = fieldErrors.confirm_password ?? fieldErrors.password_confirmation;
    const successRole = invitation?.role_name.trim() || result?.role_id || '—';

    return (
        <>
            <Head title="Aktivasi Undangan · Nuralink" />

            <div className="min-h-screen bg-canvas font-sans text-ink">
                <div className="h-1.5 w-full bg-primary" aria-hidden="true" />

                <main className="mx-auto flex w-full max-w-xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    <div className="flex items-center justify-center gap-3">
                        <span className="flex h-9 w-9 items-center justify-center rounded-xl bg-primary font-display text-base font-extrabold text-white shadow-sm">
                            N
                        </span>
                        <span className="font-display text-lg font-extrabold tracking-tight">Nuralink</span>
                    </div>

                    {loading ? (
                        <section role="status" className={`${cardClasses} text-center`}>
                            <p className="text-sm text-muted">Memuat undangan…</p>
                        </section>
                    ) : null}

                    {!loading && loadError ? (
                        <EmptyState
                            title={loadError.retryable ? 'Gagal memuat undangan' : 'Undangan tidak tersedia'}
                            description={loadError.message}
                            action={
                                <div className="flex flex-wrap items-center justify-center gap-2">
                                    {loadError.retryable ? (
                                        <Button
                                            variant="secondary"
                                            size="sm"
                                            onClick={() => setReloadKey((current) => current + 1)}
                                        >
                                            Coba lagi
                                        </Button>
                                    ) : null}
                                    <Link href="/login" className={buttonClasses('primary', 'sm')}>
                                        Masuk ke Nuralink
                                    </Link>
                                </div>
                            }
                        />
                    ) : null}

                    {!loading && !loadError && result ? (
                        <section
                            aria-label="Undangan diterima"
                            className={`${cardClasses} flex flex-col items-center gap-4 text-center`}
                        >
                            <span
                                className="flex h-12 w-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200"
                                aria-hidden="true"
                            >
                                <svg
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="2.2"
                                    className="h-6 w-6"
                                >
                                    <path d="m5 12.5 4.2 4.2L19 7" strokeLinecap="round" strokeLinejoin="round" />
                                </svg>
                            </span>
                            <div>
                                <h1 className="font-display text-2xl font-extrabold tracking-tight text-ink">
                                    Selamat, Anda sudah bergabung!
                                </h1>
                                <p className="mt-1 text-sm leading-relaxed text-muted">
                                    Akun Anda sudah aktif dan siap digunakan untuk masuk ke Nuralink.
                                </p>
                            </div>

                            <dl className="flex w-full max-w-md flex-col rounded-xl border border-line bg-canvas/50 px-4 py-2 text-left text-sm">
                                <div className="flex items-center justify-between gap-3 border-b border-line/70 py-2">
                                    <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                        Nama
                                    </dt>
                                    <dd className="text-right font-medium break-words text-ink">
                                        {result.name || '—'}
                                    </dd>
                                </div>
                                <div className="flex items-center justify-between gap-3 border-b border-line/70 py-2">
                                    <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                        Email
                                    </dt>
                                    <dd className="text-right break-all text-ink">{result.email}</dd>
                                </div>
                                <div className="flex items-center justify-between gap-3 border-b border-line/70 py-2">
                                    <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                        Workspace
                                    </dt>
                                    <dd className="text-right font-medium text-ink">
                                        {result.workspace_name || invitation?.workspace_name || '—'}
                                    </dd>
                                </div>
                                <div className="flex items-center justify-between gap-3 py-2">
                                    <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                        Role
                                    </dt>
                                    <dd className="text-right text-ink">
                                        <Badge tone="info">{successRole}</Badge>
                                    </dd>
                                </div>
                            </dl>

                            <Link href="/login" className={buttonClasses('primary', 'md')}>
                                Masuk ke Nuralink
                            </Link>
                            <p className="text-xs leading-relaxed text-muted">
                                Akun sudah aktif. Gunakan email dan password Anda untuk masuk.
                            </p>
                        </section>
                    ) : null}

                    {!loading && !loadError && !result && invitation ? (
                        <section aria-label="Aktivasi undangan" className={`${cardClasses} flex flex-col gap-5`}>
                            <header className="flex flex-col gap-1.5">
                                <span className="text-xs font-semibold tracking-[0.16em] text-primary uppercase">
                                    Undangan workspace
                                </span>
                                <h1 className="font-display text-2xl font-extrabold tracking-tight break-words text-ink">
                                    Gabung ke {invitation.workspace_name}
                                </h1>
                                <p className="text-sm leading-relaxed text-muted">
                                    Anda diundang untuk bergabung ke workspace ini dengan role yang sudah ditentukan.
                                </p>
                            </header>

                            <dl className="grid gap-x-4 gap-y-2 rounded-xl border border-line bg-canvas/60 p-4 text-sm sm:grid-cols-[110px_minmax(0,1fr)]">
                                <dt className="text-xs font-semibold tracking-wide text-muted uppercase sm:pt-0.5">
                                    Workspace
                                </dt>
                                <dd className="mb-1 font-medium break-words text-ink sm:mb-0">
                                    {invitation.workspace_name}
                                </dd>
                                <dt className="text-xs font-semibold tracking-wide text-muted uppercase sm:pt-0.5">
                                    Email
                                </dt>
                                <dd className="mb-1 break-all text-ink sm:mb-0">{invitation.email}</dd>
                                <dt className="text-xs font-semibold tracking-wide text-muted uppercase sm:pt-0.5">
                                    Role
                                </dt>
                                <dd className="mb-1 sm:mb-0">
                                    <Badge tone="info">{invitation.role_name || '—'}</Badge>
                                </dd>
                                <dt className="text-xs font-semibold tracking-wide text-muted uppercase sm:pt-0.5">
                                    Kedaluwarsa
                                </dt>
                                <dd className="text-ink">
                                    {formatDate(invitation.expires_at) ? (
                                        <time dateTime={invitation.expires_at} title={invitation.expires_at}>
                                            {formatDate(invitation.expires_at)}
                                        </time>
                                    ) : (
                                        '—'
                                    )}
                                </dd>
                            </dl>

                            {invitation.existing_account ? (
                                <p
                                    role="note"
                                    className="rounded-xl border border-sky-200 bg-sky-50 px-4 py-3 text-xs leading-relaxed text-sky-900"
                                >
                                    Email ini sudah memiliki akun. Masukkan password akun Anda untuk bergabung ke
                                    workspace ini.
                                </p>
                            ) : (
                                <p
                                    role="note"
                                    className="rounded-xl border border-line bg-canvas/60 px-4 py-3 text-xs leading-relaxed text-muted"
                                >
                                    Buat akun baru untuk bergabung. Isi nama lengkap dan password minimal 8 karakter.
                                </p>
                            )}

                            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                                {!invitation.existing_account ? (
                                    <TextField
                                        id="activate-name"
                                        label="Nama lengkap"
                                        placeholder="Nama lengkap"
                                        value={name}
                                        onChange={(event) => {
                                            setName(event.target.value);
                                            clearFieldError('name');
                                        }}
                                        error={fieldErrors.name}
                                        maxLength={255}
                                        required
                                        disabled={submitting}
                                        autoComplete="name"
                                    />
                                ) : null}

                                <div className="flex flex-col gap-2">
                                    <TextField
                                        id="activate-password"
                                        label={invitation.existing_account ? 'Password akun' : 'Password'}
                                        type={showPassword ? 'text' : 'password'}
                                        placeholder="••••••••"
                                        value={password}
                                        onChange={(event) => {
                                            setPassword(event.target.value);
                                            clearFieldError('password');
                                        }}
                                        error={fieldErrors.password}
                                        hint={invitation.existing_account ? undefined : 'Minimal 8 karakter.'}
                                        required
                                        disabled={submitting}
                                        autoComplete={invitation.existing_account ? 'current-password' : 'new-password'}
                                    />
                                    <label className="flex w-fit cursor-pointer items-center gap-2 text-xs text-muted">
                                        <input
                                            type="checkbox"
                                            checked={showPassword}
                                            onChange={(event) => setShowPassword(event.target.checked)}
                                            className="h-3.5 w-3.5 cursor-pointer accent-primary"
                                        />
                                        Tampilkan password
                                    </label>
                                </div>

                                {!invitation.existing_account ? (
                                    <TextField
                                        id="activate-confirm-password"
                                        label="Konfirmasi password"
                                        type={showPassword ? 'text' : 'password'}
                                        placeholder="Ulangi password"
                                        value={confirmPassword}
                                        onChange={(event) => {
                                            setConfirmPassword(event.target.value);
                                            clearFieldError('confirm_password');
                                            clearFieldError('password_confirmation');
                                        }}
                                        error={confirmError}
                                        required
                                        disabled={submitting}
                                        autoComplete="new-password"
                                    />
                                ) : null}

                                {formError ? (
                                    <div
                                        role="alert"
                                        className="rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-xs leading-relaxed text-rose-800"
                                    >
                                        {formError}
                                    </div>
                                ) : null}

                                <div className="pt-1">
                                    <Button type="submit" className="w-full" disabled={submitting}>
                                        {submitting ? 'Memproses…' : 'Gabung workspace'}
                                    </Button>
                                </div>
                            </form>
                        </section>
                    ) : null}

                    <footer className="text-center text-[11px] text-muted">Aktivasi undangan Nuralink</footer>
                </main>
            </div>
        </>
    );
}

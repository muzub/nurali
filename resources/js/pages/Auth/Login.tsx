import { Form, Head, Link, usePage } from '@inertiajs/react';

import { buttonClasses } from '../../components/ui/Button';
import type { SharedPageProps } from '../../types';

const inputClasses = 'input-field h-12';

const GOOGLE_AUTH_ERROR_MESSAGES: Record<string, string> = {
    invalid_state: 'Sesi login Google tidak valid atau sudah kedaluwarsa. Silakan coba lagi.',
    access_denied: 'Akses Google dibatalkan.',
    provider_error: 'Gagal memproses login Google. Silakan coba lagi.',
    domain_rejected: 'Akun Google Anda tidak diizinkan untuk workspace ini.',
    account_not_linked: 'Akun Google ini belum terhubung ke anggota workspace aktif.',
    google_unavailable: 'Login Google belum dikonfigurasi atau tidak aktif.',
};

const GOOGLE_AUTH_ERROR_FALLBACK = 'Gagal masuk dengan Google. Silakan coba lagi.';

export default function Login() {
    const page = usePage<SharedPageProps>();
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const flashToast = typeof flash.toast === 'string' ? flash.toast.trim() : '';
    const statusToast = typeof page.props.status === 'string' ? page.props.status.trim() : '';
    const toast = flashToast !== '' ? flashToast : statusToast !== '' ? statusToast : null;
    const googleAuth = page.props.google_auth;
    const googleAuthError = page.props.google_auth_error;
    const googleErrorMessage = googleAuthError
        ? (GOOGLE_AUTH_ERROR_MESSAGES[googleAuthError] ?? GOOGLE_AUTH_ERROR_FALLBACK)
        : null;
    const showGoogleSignIn = Boolean(googleAuth?.configured && googleAuth?.enabled);
    const hasBanner = Boolean(toast || googleErrorMessage);

    return (
        <>
            <Head title="Masuk · Nuralink" />

            <div className="relative flex min-h-screen items-center justify-center overflow-hidden bg-canvas px-4 py-10 font-sans text-ink">
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 bg-[radial-gradient(60rem_40rem_at_15%_-10%,color-mix(in_srgb,var(--primary)_18%,transparent),transparent_60%),radial-gradient(50rem_34rem_at_100%_110%,color-mix(in_srgb,var(--accent)_18%,transparent),transparent_55%)]"
                />

                <div className="card-surface animate-scale-in relative grid w-full max-w-4xl overflow-hidden rounded-[var(--r-lg)] md:grid-cols-[1.05fr_1fr]">
                    <aside className="relative hidden flex-col justify-between overflow-hidden bg-gradient-to-br from-[#003366] via-[#002a56] to-[#001d3d] p-10 text-white md:flex">
                        <div
                            aria-hidden="true"
                            className="pointer-events-none absolute -top-24 -right-24 h-72 w-72 rounded-full bg-[#FFCC00]/20 blur-3xl"
                        />
                        <div
                            aria-hidden="true"
                            className="pointer-events-none absolute -bottom-28 -left-20 h-72 w-72 rounded-full bg-[#FFCC00]/10 blur-3xl"
                        />

                        <div className="relative flex items-center gap-3">
                            <span className="flex h-10 w-10 items-center justify-center rounded-[var(--r-md)] border border-[#FFCC00]/50 bg-[#FFCC00] font-display text-lg font-bold text-[#231F20] shadow-[var(--shadow-1)]">
                                N
                            </span>
                            <span className="font-display text-[17px] font-semibold tracking-[-0.02em]">Nuralink</span>
                        </div>

                        <div className="relative flex flex-col gap-3.5">
                            <p className="text-[13px] font-medium text-white/75">Workspace operator</p>
                            <h2 className="font-display text-[28px] leading-[1.18] font-semibold tracking-[-0.025em] text-balance">
                                Satu workspace untuk formulir, microsite, tautan, dan layanan Anda.
                            </h2>
                            <p className="max-w-sm text-[15px] leading-relaxed text-white/80">
                                Masuk untuk mengelola proyek workspace. Backend yang sama melayani web dan API mobile
                                tanpa duplikasi logika.
                            </p>
                        </div>

                        <p className="relative text-xs text-white/65">Web-first · Mobile-ready</p>
                    </aside>

                    <main className="flex flex-col justify-center p-7 sm:p-10">
                        <div className="mb-7 flex items-center gap-2.5 md:hidden">
                            <span className="flex h-9 w-9 items-center justify-center rounded-[var(--r-md)] border border-[color-mix(in_srgb,var(--primary)_65%,var(--text))] bg-[var(--primary)] font-display text-[15px] font-bold text-[var(--primary-contrast)] shadow-[var(--shadow-raised-sm)]">
                                N
                            </span>
                            <span className="font-display text-[17px] font-bold tracking-[-0.01em]">Nuralink</span>
                        </div>

                        <h1 className="font-display text-[26px] leading-tight font-semibold tracking-[-0.025em]">
                            Masuk
                        </h1>
                        <p className="mt-1.5 text-[15px] leading-relaxed text-muted">
                            Gunakan email dan kata sandi akun workspace Anda.
                        </p>

                        {toast ? (
                            <div
                                role="status"
                                className="mt-6 rounded-2xl border border-emerald-200/70 bg-emerald-50 px-4 py-3 text-[13px] leading-relaxed text-emerald-900"
                            >
                                {toast}
                            </div>
                        ) : null}

                        {googleErrorMessage ? (
                            <div
                                role="alert"
                                className={`${toast ? 'mt-3' : 'mt-6'} rounded-2xl border border-rose-200/70 bg-rose-50 px-4 py-3 text-[13px] leading-relaxed text-rose-800`}
                            >
                                {googleErrorMessage}
                            </div>
                        ) : null}

                        <Form
                            action="/login"
                            method="post"
                            className={`${hasBanner ? 'mt-4' : 'mt-6'} flex flex-col gap-4`}
                        >
                            {({ errors, processing }) => (
                                <>
                                    <div className="flex flex-col gap-1.5">
                                        <label htmlFor="email" className="field-label">
                                            Email
                                        </label>
                                        <input
                                            id="email"
                                            name="email"
                                            type="email"
                                            autoComplete="username"
                                            placeholder="nama@institusi.ac.id"
                                            className={inputClasses}
                                            required
                                        />
                                        {errors.email ? (
                                            <p role="alert" className="text-[13px] text-rose-700">
                                                {errors.email}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div className="flex flex-col gap-1.5">
                                        <div className="flex items-center justify-between gap-3">
                                            <label htmlFor="password" className="field-label">
                                                Kata sandi
                                            </label>
                                            <Link
                                                href="/forgot-password"
                                                className="rounded-[var(--r-sm)] text-[13px] font-semibold text-accent underline-offset-2 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                                            >
                                                Lupa kata sandi?
                                            </Link>
                                        </div>
                                        <input
                                            id="password"
                                            name="password"
                                            type="password"
                                            autoComplete="current-password"
                                            placeholder="••••••••"
                                            className={inputClasses}
                                            required
                                        />
                                        {errors.password ? (
                                            <p role="alert" className="text-[13px] text-rose-700">
                                                {errors.password}
                                            </p>
                                        ) : null}
                                    </div>

                                    <button
                                        type="submit"
                                        disabled={processing}
                                        className={buttonClasses('primary', 'md', 'mt-1 h-12 w-full')}
                                    >
                                        {processing ? 'Memproses…' : 'Masuk'}
                                    </button>
                                </>
                            )}
                        </Form>

                        {showGoogleSignIn ? (
                            <>
                                <div className="mt-6 flex items-center gap-3" aria-hidden="true">
                                    <span className="h-px flex-1 bg-black/8" />
                                    <span className="text-xs font-medium text-muted">atau</span>
                                    <span className="h-px flex-1 bg-black/8" />
                                </div>
                                <a
                                    href="/auth/google/redirect"
                                    className={buttonClasses('secondary', 'md', 'mt-4 h-12 w-full')}
                                >
                                    Masuk dengan Google
                                </a>
                            </>
                        ) : null}

                        <div className="mt-6 rounded-2xl bg-black/[0.03] px-4 py-3 text-[13px] leading-relaxed text-muted">
                            <span className="font-semibold text-ink">Akun demo lokal:</span> admin@nuralink.test ·
                            password <span className="font-mono">password</span>
                        </div>
                    </main>
                </div>
            </div>
        </>
    );
}

import { Form, Head, Link, usePage } from '@inertiajs/react';

import { buttonClasses } from '../../components/ui/Button';
import BrandMark from '../../components/ui/BrandMark';
import type { SharedPageProps } from '../../types';

const inputClasses = 'input-field h-11';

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

            <div className="relative flex min-h-screen items-center justify-center bg-canvas px-4 py-10 font-sans text-ink">
                <div className="pointer-events-none absolute inset-x-0 top-0 h-1 bg-primary" aria-hidden="true" />

                <div className="card-surface relative grid w-full max-w-4xl overflow-hidden md:grid-cols-[1.02fr_1fr]">
                    <aside className="relative hidden flex-col justify-between gap-10 border-r border-[var(--border)] bg-[var(--surface-2)] p-8 md:flex lg:p-10">
                        <div className="flex items-center gap-3">
                            <BrandMark />
                            <span className="font-display text-lg text-ink">Nuralink</span>
                        </div>

                        <div className="flex flex-col gap-4">
                            <span className="chip w-fit text-[var(--accent-text)]">Workspace operator</span>
                            <h2 className="font-display text-4xl text-balance text-ink">
                                Satu workspace untuk formulir, microsite, tautan, dan layanan Anda.
                            </h2>
                            <p className="max-w-sm text-sm leading-relaxed text-muted">
                                Masuk untuk mengelola proyek workspace. Backend yang sama melayani web dan API mobile
                                tanpa duplikasi logika.
                            </p>
                        </div>

                        <div className="surface-inset flex items-center gap-3 px-4 py-3">
                            <span className="h-2 w-2 shrink-0 rounded-full bg-[var(--accent)]" aria-hidden="true" />
                            <p className="text-xs font-medium text-muted">Web-first · Mobile-ready · API parity</p>
                        </div>
                    </aside>

                    <main className="flex flex-col justify-center p-6 sm:p-8 lg:p-10">
                        <div className="mb-7 flex items-center gap-2.5 md:hidden">
                            <BrandMark size="sm" />
                            <span className="font-display text-lg text-ink">Nuralink</span>
                        </div>

                        <h1 className="font-display text-4xl text-ink">Masuk</h1>
                        <p className="mt-2 text-sm leading-relaxed text-muted">
                            Gunakan email dan kata sandi akun workspace Anda.
                        </p>

                        {toast ? (
                            <div role="status" className="alert alert-success mt-5">
                                {toast}
                            </div>
                        ) : null}

                        {googleErrorMessage ? (
                            <div role="alert" className={`alert alert-danger ${toast ? 'mt-3' : 'mt-5'}`}>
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
                                    <div className="flex flex-col">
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
                                            <p role="alert" className="mt-1.5 text-xs text-[var(--danger-ink)]">
                                                {errors.email}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div className="flex flex-col">
                                        <div className="flex items-center justify-between gap-3">
                                            <label htmlFor="password" className="field-label">
                                                Kata sandi
                                            </label>
                                            <Link
                                                href="/forgot-password"
                                                className="mb-1.5 rounded-[var(--r-sm)] text-xs font-medium text-primary underline-offset-2 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--primary)]"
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
                                            <p role="alert" className="mt-1.5 text-xs text-[var(--danger-ink)]">
                                                {errors.password}
                                            </p>
                                        ) : null}
                                    </div>

                                    <button
                                        type="submit"
                                        disabled={processing}
                                        className={buttonClasses('accent', 'md', 'mt-1 h-12 w-full')}
                                    >
                                        {processing ? 'Memproses…' : 'Masuk'}
                                    </button>
                                </>
                            )}
                        </Form>

                        {showGoogleSignIn ? (
                            <>
                                <div className="mt-6 flex items-center gap-3" aria-hidden="true">
                                    <span className="h-px flex-1 bg-[var(--border)]" />
                                    <span className="text-xs font-medium text-muted">atau</span>
                                    <span className="h-px flex-1 bg-[var(--border)]" />
                                </div>
                                <a
                                    href="/auth/google/redirect"
                                    className={buttonClasses('secondary', 'md', 'mt-4 h-12 w-full')}
                                >
                                    Masuk dengan Google
                                </a>
                            </>
                        ) : null}

                        {import.meta.env.DEV ? (
                            <div className="surface-inset mt-6 px-4 py-3 text-xs leading-relaxed text-muted">
                                <span className="font-semibold text-ink">Akun demo lokal:</span> admin@nuralink.test ·
                                password <span className="font-mono text-ink">password</span>
                            </div>
                        ) : null}
                    </main>
                </div>
            </div>
        </>
    );
}

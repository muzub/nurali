import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { buttonClasses } from '../../components/ui/Button';
import type { SharedPageProps } from '../../types';

const inputClasses = 'input-field h-12';

const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

interface ForgotPasswordFormValues {
    email: string;
}

export default function ForgotPassword() {
    const page = usePage<SharedPageProps>();
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const flashToast = typeof flash.toast === 'string' ? flash.toast.trim() : '';
    const statusToast = typeof page.props.status === 'string' ? page.props.status.trim() : '';
    const toast = flashToast !== '' ? flashToast : statusToast !== '' ? statusToast : null;

    const form = useForm<ForgotPasswordFormValues>({ email: '' });
    const [clientError, setClientError] = useState<string | null>(null);
    const [sent, setSent] = useState(false);

    const emailError = clientError ?? form.errors.email;

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (form.processing) {
            return;
        }

        const email = form.data.email.trim();

        if (email === '') {
            setClientError('Email wajib diisi.');
            return;
        }

        if (!EMAIL_PATTERN.test(email)) {
            setClientError('Format email tidak valid.');
            return;
        }

        setClientError(null);
        form.transform(() => ({ email }));
        form.post('/forgot-password', {
            preserveScroll: true,
            onSuccess: () => {
                setSent(true);
                form.reset('email');
                form.clearErrors();
            },
            onError: () => {
                setSent(false);
            },
        });
    }

    return (
        <>
            <Head title="Lupa Kata Sandi · Nuralink" />

            <div className="relative flex min-h-screen items-center justify-center overflow-hidden bg-canvas px-4 py-10 font-sans text-ink">
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 bg-[radial-gradient(56rem_36rem_at_50%_-10%,rgba(15,122,79,0.10),transparent_60%)]"
                />

                <div className="relative w-full max-w-md">
                    <div className="mb-6 flex items-center justify-center gap-2.5">
                        <span className="flex h-10 w-10 items-center justify-center rounded-[13px] bg-gradient-to-b from-primary to-primary-hover font-display text-lg font-bold text-white shadow-[0_1px_2px_rgba(0,0,0,0.14),inset_0_1px_0_rgba(255,255,255,0.22)]">
                            N
                        </span>
                        <span className="font-display text-[17px] font-semibold tracking-[-0.02em]">Nuralink</span>
                    </div>

                    <main className="animate-scale-in rounded-[var(--r-lg)] bg-white p-7 shadow-float ring-1 ring-black/5 sm:p-9">
                        <h1 className="font-display text-[26px] leading-tight font-semibold tracking-[-0.025em]">
                            Lupa kata sandi?
                        </h1>
                        <p className="mt-1.5 text-[15px] leading-relaxed text-muted">
                            Masukkan email akun workspace Anda. Kami akan mengirimkan tautan untuk mengatur ulang kata
                            sandi.
                        </p>

                        {toast ? (
                            <div
                                role="status"
                                className="mt-6 rounded-2xl border border-emerald-200/70 bg-emerald-50 px-4 py-3 text-[13px] leading-relaxed text-emerald-900"
                            >
                                {toast}
                            </div>
                        ) : null}

                        <form
                            onSubmit={handleSubmit}
                            noValidate
                            className={`${toast ? 'mt-4' : 'mt-6'} flex flex-col gap-4`}
                        >
                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="email" className="field-label">
                                    Email
                                </label>
                                <input
                                    id="email"
                                    name="email"
                                    type="email"
                                    autoComplete="email"
                                    placeholder="nama@institusi.ac.id"
                                    value={form.data.email}
                                    onChange={(event) => {
                                        form.setData('email', event.target.value);
                                        setClientError(null);
                                        setSent(false);

                                        if (form.errors.email) {
                                            form.clearErrors('email');
                                        }
                                    }}
                                    aria-invalid={emailError ? true : undefined}
                                    aria-describedby={emailError ? 'email-error' : undefined}
                                    className={inputClasses}
                                    disabled={form.processing}
                                    required
                                />
                                {emailError ? (
                                    <p id="email-error" role="alert" className="text-[13px] text-rose-700">
                                        {emailError}
                                    </p>
                                ) : null}
                            </div>

                            {sent ? (
                                <p
                                    role="status"
                                    className="rounded-2xl border border-black/5 bg-black/[0.025] px-4 py-3 text-[13px] leading-relaxed text-muted"
                                >
                                    Jika email terdaftar, tautan reset password telah dikirim. Periksa kotak masuk dan
                                    folder spam Anda sebelum mencoba lagi.
                                </p>
                            ) : null}

                            <button
                                type="submit"
                                disabled={form.processing}
                                className={buttonClasses('primary', 'md', 'mt-1 h-12 w-full')}
                            >
                                {form.processing ? 'Mengirim…' : 'Kirim tautan reset'}
                            </button>
                        </form>

                        <p className="mt-6 text-center text-[13px] text-muted">
                            Ingat kata sandi Anda?{' '}
                            <Link
                                href="/login"
                                className="rounded-md font-medium text-primary underline-offset-2 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                            >
                                Kembali untuk masuk
                            </Link>
                        </p>
                    </main>
                </div>
            </div>
        </>
    );
}

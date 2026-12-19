import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import AuthShell from '../../components/auth/AuthShell';
import { buttonClasses } from '../../components/ui/Button';
import type { SharedPageProps } from '../../types';

const inputClasses = 'input-field h-11';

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

            <AuthShell
                title="Lupa kata sandi?"
                description="Masukkan email akun workspace Anda. Kami akan mengirimkan tautan untuk mengatur ulang kata sandi."
                footer={
                    <>
                        Ingat kata sandi Anda?{' '}
                        <Link
                            href="/login"
                            className="rounded-[var(--r-sm)] font-medium text-primary underline-offset-2 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--primary)]"
                        >
                            Kembali untuk masuk
                        </Link>
                    </>
                }
            >
                {toast ? (
                    <div role="status" className="alert alert-success mb-4">
                        {toast}
                    </div>
                ) : null}

                <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                    <div className="flex flex-col">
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
                            <p id="email-error" role="alert" className="mt-1.5 text-xs text-[var(--danger-ink)]">
                                {emailError}
                            </p>
                        ) : null}
                    </div>

                    {sent ? (
                        <p role="status" className="alert alert-neutral">
                            Jika email terdaftar, tautan reset password telah dikirim. Periksa kotak masuk dan folder
                            spam Anda sebelum mencoba lagi.
                        </p>
                    ) : null}

                    <button
                        type="submit"
                        disabled={form.processing}
                        className={buttonClasses('primary', 'md', 'mt-1 h-11 w-full')}
                    >
                        {form.processing ? 'Mengirim…' : 'Kirim tautan reset'}
                    </button>
                </form>
            </AuthShell>
        </>
    );
}

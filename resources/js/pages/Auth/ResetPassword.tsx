import { Head, Link, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { buttonClasses } from '../../components/ui/Button';

const inputClasses = 'input-field h-12';

const MIN_PASSWORD_LENGTH = 8;

interface ResetPasswordProps {
    token: string;
    email: string;
}

interface ResetPasswordFormValues {
    token: string;
    email: string;
    password: string;
    password_confirmation: string;
}

type ResetPasswordFieldErrors = Partial<Record<'password' | 'password_confirmation', string>>;

function validateResetPassword(values: ResetPasswordFormValues): ResetPasswordFieldErrors {
    const errors: ResetPasswordFieldErrors = {};

    if (values.password === '') {
        errors.password = 'Password baru wajib diisi.';
    } else if (values.password.length < MIN_PASSWORD_LENGTH) {
        errors.password = `Password baru minimal ${MIN_PASSWORD_LENGTH} karakter.`;
    }

    if (values.password_confirmation === '') {
        errors.password_confirmation = 'Konfirmasi password wajib diisi.';
    } else if (values.password_confirmation !== values.password) {
        errors.password_confirmation = 'Konfirmasi password tidak sama.';
    }

    return errors;
}

export default function ResetPassword({ token, email }: ResetPasswordProps) {
    const form = useForm<ResetPasswordFormValues>({
        token,
        email,
        password: '',
        password_confirmation: '',
    });
    const [clientErrors, setClientErrors] = useState<ResetPasswordFieldErrors>({});

    const emailError = form.errors.email;
    const tokenError = form.errors.token;
    const passwordError = clientErrors.password ?? form.errors.password;
    const confirmationError = clientErrors.password_confirmation ?? form.errors.password_confirmation;

    function clearFieldError(field: keyof ResetPasswordFieldErrors) {
        setClientErrors((previous) => {
            if (!(field in previous)) {
                return previous;
            }

            const next = { ...previous };
            delete next[field];

            return next;
        });

        if (form.errors[field]) {
            form.clearErrors(field);
        }
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (form.processing) {
            return;
        }

        const nextErrors = validateResetPassword(form.data);
        setClientErrors(nextErrors);

        if (Object.keys(nextErrors).length > 0) {
            return;
        }

        form.post('/reset-password', {
            preserveScroll: true,
            onSuccess: () => {
                form.setData('password', '');
                form.setData('password_confirmation', '');
                form.clearErrors();
                setClientErrors({});
            },
        });
    }

    return (
        <>
            <Head title="Reset Kata Sandi · Nuralink" />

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
                            Atur ulang kata sandi
                        </h1>
                        <p className="mt-1.5 text-[15px] leading-relaxed text-muted">
                            Buat password baru untuk akun workspace Anda. Password minimal {MIN_PASSWORD_LENGTH}{' '}
                            karakter.
                        </p>

                        <form onSubmit={handleSubmit} noValidate className="mt-6 flex flex-col gap-4">
                            {tokenError ? (
                                <div
                                    role="alert"
                                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-4 py-3 text-[13px] leading-relaxed text-rose-800"
                                >
                                    {tokenError}
                                </div>
                            ) : null}

                            <input type="hidden" name="token" value={form.data.token} readOnly />

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="email" className="field-label">
                                    Email
                                </label>
                                <input
                                    id="email"
                                    name="email"
                                    type="email"
                                    autoComplete="username"
                                    value={form.data.email}
                                    readOnly
                                    aria-invalid={emailError ? true : undefined}
                                    aria-describedby={emailError ? 'email-error' : undefined}
                                    className={`${inputClasses} cursor-default bg-black/[0.025] text-muted focus:border-transparent focus:bg-black/[0.025] focus:ring-0`}
                                />
                                {emailError ? (
                                    <p
                                        id="email-error"
                                        role="alert"
                                        className="text-[13px] leading-relaxed text-rose-700"
                                    >
                                        {emailError}
                                    </p>
                                ) : null}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="password" className="field-label">
                                    Password baru
                                </label>
                                <input
                                    id="password"
                                    name="password"
                                    type="password"
                                    autoComplete="new-password"
                                    placeholder="••••••••"
                                    value={form.data.password}
                                    onChange={(event) => {
                                        form.setData('password', event.target.value);
                                        clearFieldError('password');
                                    }}
                                    aria-invalid={passwordError ? true : undefined}
                                    aria-describedby={passwordError ? 'password-error' : undefined}
                                    className={inputClasses}
                                    disabled={form.processing}
                                    required
                                />
                                {passwordError ? (
                                    <p id="password-error" role="alert" className="text-[13px] text-rose-700">
                                        {passwordError}
                                    </p>
                                ) : (
                                    <p className="text-[13px] text-muted">Minimal {MIN_PASSWORD_LENGTH} karakter.</p>
                                )}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="password_confirmation" className="field-label">
                                    Konfirmasi password baru
                                </label>
                                <input
                                    id="password_confirmation"
                                    name="password_confirmation"
                                    type="password"
                                    autoComplete="new-password"
                                    placeholder="Ulangi password baru"
                                    value={form.data.password_confirmation}
                                    onChange={(event) => {
                                        form.setData('password_confirmation', event.target.value);
                                        clearFieldError('password_confirmation');
                                    }}
                                    aria-invalid={confirmationError ? true : undefined}
                                    aria-describedby={confirmationError ? 'password-confirmation-error' : undefined}
                                    className={inputClasses}
                                    disabled={form.processing}
                                    required
                                />
                                {confirmationError ? (
                                    <p
                                        id="password-confirmation-error"
                                        role="alert"
                                        className="text-[13px] text-rose-700"
                                    >
                                        {confirmationError}
                                    </p>
                                ) : null}
                            </div>

                            <button
                                type="submit"
                                disabled={form.processing}
                                className={buttonClasses('primary', 'md', 'mt-1 h-12 w-full')}
                            >
                                {form.processing ? 'Menyimpan…' : 'Simpan password baru'}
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

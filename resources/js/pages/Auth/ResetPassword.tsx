import { Head, Link, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import AuthShell from '../../components/auth/AuthShell';
import { buttonClasses } from '../../components/ui/Button';

const inputClasses = 'input-field h-11';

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

            <AuthShell
                title="Atur ulang kata sandi"
                description={`Buat password baru untuk akun workspace Anda. Password minimal ${MIN_PASSWORD_LENGTH} karakter.`}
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
                <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                    {tokenError ? (
                        <div role="alert" className="alert alert-danger">
                            {tokenError}
                        </div>
                    ) : null}

                    <input type="hidden" name="token" value={form.data.token} readOnly />

                    <div className="flex flex-col">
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
                            className={`${inputClasses} cursor-default`}
                        />
                        {emailError ? (
                            <p id="email-error" role="alert" className="mt-1.5 text-xs text-[var(--danger-ink)]">
                                {emailError}
                            </p>
                        ) : null}
                    </div>

                    <div className="flex flex-col">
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
                            aria-describedby={passwordError ? 'password-error' : 'password-hint'}
                            className={inputClasses}
                            disabled={form.processing}
                            required
                        />
                        {passwordError ? (
                            <p id="password-error" role="alert" className="mt-1.5 text-xs text-[var(--danger-ink)]">
                                {passwordError}
                            </p>
                        ) : (
                            <p id="password-hint" className="mt-1.5 text-xs text-muted">
                                Minimal {MIN_PASSWORD_LENGTH} karakter.
                            </p>
                        )}
                    </div>

                    <div className="flex flex-col">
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
                                className="mt-1.5 text-xs text-[var(--danger-ink)]"
                            >
                                {confirmationError}
                            </p>
                        ) : null}
                    </div>

                    <button
                        type="submit"
                        disabled={form.processing}
                        className={buttonClasses('primary', 'md', 'mt-1 h-11 w-full')}
                    >
                        {form.processing ? 'Menyimpan…' : 'Simpan password baru'}
                    </button>
                </form>
            </AuthShell>
        </>
    );
}

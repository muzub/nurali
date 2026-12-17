import { router, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import Button from '../ui/Button';
import { TextField } from '../ui/Field';

type ChangePasswordFormValues = {
    old_password: string;
    new_password: string;
    new_password_confirmation: string;
};

type ChangePasswordErrors = Partial<Record<keyof ChangePasswordFormValues | 'general', string>>;

const MIN_PASSWORD_LENGTH = 8;

function validateChangePassword(values: ChangePasswordFormValues): ChangePasswordErrors {
    const errors: ChangePasswordErrors = {};

    if (values.old_password === '') {
        errors.old_password = 'Password saat ini wajib diisi.';
    }

    if (values.new_password === '') {
        errors.new_password = 'Password baru wajib diisi.';
    } else if (values.new_password.length < MIN_PASSWORD_LENGTH) {
        errors.new_password = `Password baru minimal ${MIN_PASSWORD_LENGTH} karakter.`;
    }

    if (values.new_password_confirmation === '') {
        errors.new_password_confirmation = 'Konfirmasi password baru wajib diisi.';
    } else if (values.new_password_confirmation !== values.new_password) {
        errors.new_password_confirmation = 'Konfirmasi password baru tidak sama.';
    }

    return errors;
}

function normalizeServerErrors(raw: Record<string, string>): ChangePasswordErrors {
    const next: ChangePasswordErrors = {};

    for (const [key, value] of Object.entries(raw)) {
        if (typeof value !== 'string' || value.trim() === '') {
            continue;
        }

        if (key === 'old_password' || key === 'new_password' || key === 'new_password_confirmation') {
            next[key] = value;
        } else if (!next.general) {
            next.general = value;
        }
    }

    return next;
}

function firstErrorMessage(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message ?? fallback;
}

export default function SecuritySettings() {
    const form = useForm<ChangePasswordFormValues>({
        old_password: '',
        new_password: '',
        new_password_confirmation: '',
    });
    const [clientErrors, setClientErrors] = useState<ChangePasswordErrors>({});
    const [revoking, setRevoking] = useState(false);
    const [revokeError, setRevokeError] = useState<string | null>(null);

    const serverErrors = normalizeServerErrors(form.errors as Record<string, string>);
    const errors: ChangePasswordErrors = {
        old_password: clientErrors.old_password ?? serverErrors.old_password,
        new_password: clientErrors.new_password ?? serverErrors.new_password,
        new_password_confirmation: clientErrors.new_password_confirmation ?? serverErrors.new_password_confirmation,
        general: serverErrors.general,
    };

    function clearFieldError(field: keyof ChangePasswordFormValues) {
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

        const nextErrors = validateChangePassword(form.data);
        setClientErrors(nextErrors);

        if (Object.keys(nextErrors).length > 0) {
            return;
        }

        form.post('/settings/security/password', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                form.clearErrors();
                setClientErrors({});
            },
        });
    }

    function revokeOtherSessions() {
        if (revoking) {
            return;
        }

        setRevokeError(null);
        router.post(
            '/settings/security/revoke-sessions',
            {},
            {
                preserveScroll: true,
                onStart: () => setRevoking(true),
                onFinish: () => setRevoking(false),
                onError: (nextErrors) => {
                    setRevokeError(firstErrorMessage(nextErrors, 'Gagal mengeluarkan sesi lain. Silakan coba lagi.'));
                },
            },
        );
    }

    return (
        <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
            <section aria-label="Ubah password" className="rounded-3xl border border-black/5 bg-white p-6 shadow-card">
                <div className="mb-4">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Ubah password
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Perbarui password akun Anda. Setelah password diubah, semua sesi lain akan dikeluarkan secara
                        otomatis.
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
                        id="security-old-password"
                        label="Password saat ini"
                        type="password"
                        placeholder="••••••••"
                        value={form.data.old_password}
                        onChange={(event) => {
                            form.setData('old_password', event.target.value);
                            clearFieldError('old_password');
                        }}
                        error={errors.old_password}
                        required
                        disabled={form.processing}
                        autoComplete="current-password"
                    />

                    <TextField
                        id="security-new-password"
                        label="Password baru"
                        type="password"
                        placeholder="Minimal 8 karakter"
                        value={form.data.new_password}
                        onChange={(event) => {
                            form.setData('new_password', event.target.value);
                            clearFieldError('new_password');
                        }}
                        error={errors.new_password}
                        hint={`Minimal ${MIN_PASSWORD_LENGTH} karakter.`}
                        required
                        disabled={form.processing}
                        autoComplete="new-password"
                    />

                    <TextField
                        id="security-new-password-confirmation"
                        label="Konfirmasi password baru"
                        type="password"
                        placeholder="Ulangi password baru"
                        value={form.data.new_password_confirmation}
                        onChange={(event) => {
                            form.setData('new_password_confirmation', event.target.value);
                            clearFieldError('new_password_confirmation');
                        }}
                        error={errors.new_password_confirmation}
                        required
                        disabled={form.processing}
                        autoComplete="new-password"
                    />

                    <div className="flex items-center gap-2 pt-1">
                        <Button type="submit" disabled={form.processing}>
                            {form.processing ? 'Menyimpan…' : 'Simpan password'}
                        </Button>
                    </div>
                </form>
            </section>

            <aside
                aria-label="Keluarkan semua sesi lain"
                className="rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24"
            >
                <div className="mb-4">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Keluarkan semua sesi lain
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Semua perangkat dan browser lain yang sedang masuk ke akun Anda akan otomatis logout. Sesi saat
                        ini tetap aktif.
                    </p>
                </div>

                {revokeError ? (
                    <p
                        role="alert"
                        className="mb-3 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                    >
                        {revokeError}
                    </p>
                ) : null}

                <div className="flex items-center gap-2">
                    <Button type="button" variant="danger" onClick={revokeOtherSessions} disabled={revoking}>
                        {revoking ? 'Mengeluarkan…' : 'Keluarkan sesi lain'}
                    </Button>
                </div>

                <p className="mt-4 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs leading-relaxed text-muted">
                    Sesi di perangkat ini tidak ikut dikeluarkan, sehingga Anda tetap dapat melanjutkan pekerjaan tanpa
                    perlu masuk ulang.
                </p>
            </aside>
        </div>
    );
}

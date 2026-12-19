import { router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import Button from '../ui/Button';
import ConfirmDialog from '../ui/ConfirmDialog';
import { FieldShell } from '../ui/Field';

const RESET_PHRASE = 'RESET MY WORKSPACE DATA';

function firstError(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');
    return message ?? fallback;
}

export default function FactoryResetPanel() {
    const [password, setPassword] = useState('');
    const [phrase, setPhrase] = useState('');
    const [acknowledged, setAcknowledged] = useState(false);
    const [dialogOpen, setDialogOpen] = useState(false);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const phraseMatches = phrase.trim() === RESET_PHRASE;
    const formReady = password !== '' && phraseMatches && acknowledged;

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!formReady) {
            setError('Isi password, ketik frasa konfirmasi dengan tepat, dan centang pernyataan pemahaman.');
            return;
        }
        setError(null);
        setDialogOpen(true);
    }

    function handleConfirm() {
        if (busy) {
            return;
        }
        setBusy(true);
        setError(null);
        router.post(
            '/governance/factory-reset',
            { password, phrase: phrase.trim() },
            {
                onSuccess: () => {
                    setDialogOpen(false);
                },
                onError: (errors) => {
                    setError(firstError(errors, 'Reset pabrik gagal dijalankan. Periksa password lalu coba lagi.'));
                },
                onFinish: () => setBusy(false),
            },
        );
    }

    return (
        <section
            aria-labelledby="governance-reset-heading"
            className="card-surface flex flex-col gap-4 border-[color-mix(in_srgb,var(--danger)_28%,var(--border))] p-5 sm:p-6"
        >
            <div className="flex flex-col gap-1.5">
                <h2 id="governance-reset-heading" className="font-display text-lg text-[var(--danger-ink)]">
                    Reset Pabrik
                </h2>
                <p className="text-sm leading-relaxed text-muted">
                    Mengembalikan workspace ke kondisi pabrik: proyek, halaman, respons, dataset, option list,
                    microsite, template &amp; dokumen terbit, snapshot, undangan, pengaturan notifikasi, serta seluruh
                    anggota selain Anda dihapus permanen. Sebuah proyek <strong className="text-ink">General</strong>{' '}
                    baru dibuat untuk Anda, semua sesi workspace dicabut, dan Anda harus masuk kembali.
                </p>
            </div>

            <div role="note" className="alert alert-danger">
                Tindakan ini tidak dapat dibatalkan. Data workspace lain dan akun pengguna tidak terhapus.
            </div>

            <form onSubmit={handleSubmit} className="flex flex-col gap-4" noValidate>
                <div className="grid gap-4 sm:grid-cols-2">
                    <FieldShell id="governance-reset-password" label="Password akun Anda">
                        <input
                            id="governance-reset-password"
                            type="password"
                            autoComplete="current-password"
                            value={password}
                            onChange={(event) => setPassword(event.target.value)}
                            className="input-field h-11"
                            disabled={busy}
                        />
                    </FieldShell>
                    <FieldShell
                        id="governance-reset-phrase"
                        label="Frasa konfirmasi"
                        hint={`Ketik persis: ${RESET_PHRASE}`}
                    >
                        <input
                            id="governance-reset-phrase"
                            type="text"
                            autoComplete="off"
                            spellCheck={false}
                            value={phrase}
                            onChange={(event) => setPhrase(event.target.value)}
                            placeholder={RESET_PHRASE}
                            className="input-field h-11 font-mono"
                            disabled={busy}
                        />
                    </FieldShell>
                </div>

                <label className="flex items-start gap-2.5 text-sm leading-relaxed text-ink">
                    <input
                        type="checkbox"
                        checked={acknowledged}
                        onChange={(event) => setAcknowledged(event.target.checked)}
                        className="mt-0.5 h-4 w-4 shrink-0 accent-[var(--danger)]"
                        disabled={busy}
                    />
                    <span>
                        Saya memahami seluruh data workspace selain akun saya akan dihapus permanen dan tidak dapat
                        dipulihkan.
                    </span>
                </label>

                {error && !dialogOpen ? (
                    <div role="alert" className="alert alert-danger">
                        {error}
                    </div>
                ) : null}

                <div className="flex justify-end">
                    <Button type="submit" variant="danger" disabled={!formReady || busy}>
                        Lanjutkan reset pabrik…
                    </Button>
                </div>
            </form>

            {dialogOpen ? (
                <ConfirmDialog
                    tone="danger"
                    icon={
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="1.8"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            className="h-5 w-5"
                            aria-hidden="true"
                        >
                            <path d="M12 4 3 20h18L12 4Z" />
                            <path d="M12 10v4M12 17h.01" />
                        </svg>
                    }
                    title="Reset pabrik workspace?"
                    description="Seluruh data workspace akan dihapus permanen, sesi dicabut, dan Anda akan diarahkan ke halaman masuk. Tindakan ini tidak dapat dibatalkan."
                    busy={busy}
                    confirmLabel="Ya, reset sekarang"
                    busyLabel="Mereset workspace…"
                    cancelLabel="Batal"
                    error={error}
                    onConfirm={handleConfirm}
                    onClose={() => {
                        if (!busy) {
                            setDialogOpen(false);
                        }
                    }}
                />
            ) : null}
        </section>
    );
}

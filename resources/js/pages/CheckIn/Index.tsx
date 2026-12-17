import { Head, router } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import { FieldShell, TextField } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import {
    httpExceptionMessage,
    normalizeCheckinErrors,
    validateCheckinForm,
    type CheckinFieldErrors,
} from '../../schemas/checkin';
import type { CheckinEvent, CheckinIndexProps } from '../../types';

function resolveInitialAsset(events: CheckinEvent[], initialAssetId: string | null): string {
    if (initialAssetId !== null && events.some((event) => event.asset_id === initialAssetId)) {
        return initialAssetId;
    }

    return events.length === 1 ? (events[0]?.asset_id ?? '') : '';
}

function eventLabel(event: CheckinEvent): string {
    return event.title.trim() || event.slug.trim() || event.asset_id;
}

export default function Index({ events, can_checkin, initial_asset_id }: CheckinIndexProps) {
    const eventList = Array.isArray(events) ? events : [];
    const allowed = Boolean(can_checkin);
    const requestedAssetId =
        typeof initial_asset_id === 'string' && initial_asset_id.trim() !== '' ? initial_asset_id.trim() : null;

    const [assetId, setAssetId] = useState(() => (allowed ? resolveInitialAsset(eventList, requestedAssetId) : ''));
    const [reference, setReference] = useState('');
    const [pin, setPin] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const [errorMessages, setErrorMessages] = useState<string[]>([]);
    const [fieldErrors, setFieldErrors] = useState<CheckinFieldErrors>({});

    useEffect(() => {
        if (!allowed || eventList.length === 0) {
            return;
        }

        setAssetId((current) => {
            if (current !== '' && eventList.some((event) => event.asset_id === current)) {
                return current;
            }

            return resolveInitialAsset(eventList, requestedAssetId);
        });
    }, [allowed, eventList, requestedAssetId]);

    function clearGeneralErrors() {
        setErrorMessages((current) => (current.length > 0 ? [] : current));
    }

    function handleAssetChange(value: string) {
        setAssetId(value);
        setFieldErrors((current) => (current.asset_id ? { ...current, asset_id: undefined } : current));
        clearGeneralErrors();
    }

    function handleReferenceChange(value: string) {
        setReference(value);
        setFieldErrors((current) => (current.reference ? { ...current, reference: undefined } : current));
        clearGeneralErrors();
    }

    function handlePinChange(value: string) {
        setPin(value);
        setFieldErrors((current) => (current.pin ? { ...current, pin: undefined } : current));
        clearGeneralErrors();
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (submitting || !allowed) {
            return;
        }

        const values = { asset_id: assetId, reference: reference.trim(), pin: pin.trim() };
        const nextErrors = validateCheckinForm(values);

        setFieldErrors(nextErrors);
        setErrorMessages([]);

        if (Object.keys(nextErrors).length > 0) {
            return;
        }

        setSubmitting(true);
        router.post('/check-in', values, {
            preserveScroll: true,
            onStart: () => setSubmitting(true),
            onSuccess: () => {
                setReference('');
                setPin('');
                setFieldErrors({});
                setErrorMessages([]);
            },
            onError: (serverErrors) => {
                const normalized = normalizeCheckinErrors(serverErrors);
                setFieldErrors(normalized.fields);
                setErrorMessages(Array.from(new Set(normalized.general)));
            },
            onHttpException: (response) => {
                setErrorMessages([
                    httpExceptionMessage(response, 'Check-in gagal diproses. Coba lagi beberapa saat lagi.'),
                ]);
                return false;
            },
            onNetworkError: () => {
                setErrorMessages(['Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.']);
            },
            onFinish: () => setSubmitting(false),
        });
    }

    return (
        <>
            <Head title="Check-in · Nuralink" />

            <WorkspaceLayout
                title="Check-in"
                description="Catat kehadiran peserta di lokasi dengan token tiket atau ID pengajuan dan PIN petugas."
            >
                {!allowed ? (
                    <section
                        role="alert"
                        aria-label="Akses check-in ditolak"
                        className="flex items-start gap-3 rounded-3xl border border-amber-200/70 bg-amber-50 px-5 py-4 text-amber-900 shadow-card"
                    >
                        <span
                            className="flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl bg-amber-100 text-amber-800"
                            aria-hidden="true"
                        >
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.8"
                                className="h-5 w-5"
                            >
                                <rect x="5" y="10.5" width="14" height="9.5" rx="2" />
                                <path d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7" />
                            </svg>
                        </span>
                        <div className="min-w-0">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em]">
                                Anda tidak memiliki izin check-in.
                            </h2>
                            <p className="mt-1 text-[13px] leading-relaxed text-amber-900/80">
                                Hubungi administrator workspace untuk meminta izin{' '}
                                <span className="font-mono">checkin</span> pada peran Anda.
                            </p>
                        </div>
                    </section>
                ) : eventList.length === 0 ? (
                    <EmptyState
                        title="Belum ada event dengan tiket aktif."
                        description="Aktifkan opsi tiket pada halaman yang sudah dipublikasikan di menu Pages agar event dapat dipilih untuk check-in."
                    />
                ) : (
                    <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
                        <section
                            aria-label="Form check-in"
                            className="min-w-0 rounded-3xl border border-black/5 bg-white p-6 shadow-card"
                        >
                            <div className="mb-4">
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Form check-in
                                </h2>
                                <p className="mt-1 text-xs leading-relaxed text-muted">
                                    Pilih event, tempel referensi tiket atau ID pengajuan, lalu masukkan PIN petugas.
                                </p>
                            </div>

                            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                                {errorMessages.length > 0 ? (
                                    <div
                                        role="alert"
                                        className="flex flex-col gap-1 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                                    >
                                        {errorMessages.map((message, index) => (
                                            <p key={message} className={index === 0 ? 'font-medium' : undefined}>
                                                {message}
                                            </p>
                                        ))}
                                    </div>
                                ) : null}

                                <FieldShell
                                    id="checkin-event"
                                    label="Event"
                                    error={fieldErrors.asset_id}
                                    hint="Hanya halaman Published dengan tiket aktif yang tersedia."
                                >
                                    <select
                                        id="checkin-event"
                                        name="asset_id"
                                        value={assetId}
                                        onChange={(event) => handleAssetChange(event.target.value)}
                                        required
                                        disabled={submitting}
                                        aria-invalid={fieldErrors.asset_id ? true : undefined}
                                        aria-describedby={fieldErrors.asset_id ? 'checkin-event-error' : undefined}
                                        className="select-field h-11"
                                    >
                                        <option value="">Pilih event…</option>
                                        {eventList.map((event) => (
                                            <option key={event.asset_id} value={event.asset_id}>
                                                {eventLabel(event)}
                                            </option>
                                        ))}
                                    </select>
                                </FieldShell>

                                <TextField
                                    id="checkin-reference"
                                    name="reference"
                                    label="Referensi tiket / ID pengajuan"
                                    placeholder="tt_... atau UUID pengajuan"
                                    hint="Tempel token tiket (tt_...) atau UUID pengajuan."
                                    value={reference}
                                    onChange={(event) => handleReferenceChange(event.target.value)}
                                    error={fieldErrors.reference}
                                    autoComplete="off"
                                    autoCapitalize="off"
                                    spellCheck={false}
                                    disabled={submitting}
                                    required
                                    className="font-mono"
                                />

                                <TextField
                                    id="checkin-pin"
                                    name="pin"
                                    label="PIN petugas"
                                    type="password"
                                    inputMode="numeric"
                                    pattern="[0-9]*"
                                    maxLength={6}
                                    placeholder="4–6 digit"
                                    hint="4–6 digit angka PIN check-in halaman."
                                    value={pin}
                                    onChange={(event) => handlePinChange(event.target.value)}
                                    error={fieldErrors.pin}
                                    autoComplete="off"
                                    spellCheck={false}
                                    disabled={submitting}
                                    required
                                />

                                <div className="flex flex-wrap items-center gap-3 pt-1">
                                    <Button type="submit" disabled={submitting} aria-busy={submitting || undefined}>
                                        {submitting ? 'Memproses…' : 'Check-in'}
                                    </Button>
                                    <p className="text-xs text-muted">
                                        PIN dikosongkan otomatis setelah check-in berhasil.
                                    </p>
                                </div>
                            </form>
                        </section>

                        <aside className="flex min-w-0 flex-col gap-4 lg:sticky lg:top-24">
                            <section
                                aria-label="Panduan check-in"
                                className="rounded-3xl border border-black/5 bg-white p-6 shadow-card"
                            >
                                <div className="flex items-center gap-2.5">
                                    <span
                                        className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary"
                                        aria-hidden="true"
                                    >
                                        <svg
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            strokeWidth="1.8"
                                            className="h-5 w-5"
                                        >
                                            <path
                                                d="M5 8.5A2.5 2.5 0 0 1 7.5 6h9A2.5 2.5 0 0 1 19 8.5v2a1.5 1.5 0 0 0 0 3v2a2.5 2.5 0 0 1-2.5 2.5h-9A2.5 2.5 0 0 1 5 15.5v-2a1.5 1.5 0 0 0 0-3v-2Z"
                                                strokeLinejoin="round"
                                            />
                                            <path d="M10 6v12" strokeDasharray="2 2.5" strokeLinecap="round" />
                                        </svg>
                                    </span>
                                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                        Panduan check-in
                                    </h2>
                                </div>

                                <ol className="mt-4 flex flex-col gap-3 text-sm leading-relaxed text-ink/85">
                                    <li className="flex gap-2.5">
                                        <span className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary/10 text-[11px] font-semibold text-primary">
                                            1
                                        </span>
                                        <span>
                                            Pilih event yang sedang berlangsung. Daftar event hanya memuat halaman{' '}
                                            <span className="font-medium">Published</span> yang memiliki tiket aktif.
                                        </span>
                                    </li>
                                    <li className="flex gap-2.5">
                                        <span className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary/10 text-[11px] font-semibold text-primary">
                                            2
                                        </span>
                                        <span>
                                            Tempel token tiket (<code className="font-mono text-xs">tt_...</code>) atau
                                            UUID pengajuan dari peserta.
                                        </span>
                                    </li>
                                    <li className="flex gap-2.5">
                                        <span className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary/10 text-[11px] font-semibold text-primary">
                                            3
                                        </span>
                                        <span>
                                            Masukkan PIN petugas 4–6 digit sesuai pengaturan halaman, lalu tekan{' '}
                                            <span className="font-medium">Check-in</span>.
                                        </span>
                                    </li>
                                </ol>

                                <p className="mt-4 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs leading-relaxed text-muted">
                                    Tiket yang sudah dicabut, sudah check-in, atau PIN yang kedaluwarsa tidak dapat
                                    dipakai untuk check-in.
                                </p>
                            </section>
                        </aside>
                    </div>
                )}
            </WorkspaceLayout>
        </>
    );
}

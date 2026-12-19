import { Head } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import Button from '../../components/ui/Button';
import { formatDate } from '../../lib/format';

interface TrackingIndexProps {
    slug: string;
    token?: string | null;
}

interface TrackingEvent {
    label: string;
    at: string;
}

interface TrackingStage {
    name: string;
    color?: string | null;
    state: string;
}

interface RequestTracking {
    title: string;
    reference: string;
    status: string;
    stage?: string | null;
    category: string;
    submitted_at: string;
    updated_at: string;
    decision?: string | null;
    events: TrackingEvent[];
    stages?: TrackingStage[];
}

interface ParsedError {
    code: string;
    message: string;
}

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function asString(value: unknown, fallback = ''): string {
    return typeof value === 'string' ? value : fallback;
}

function parseTracking(value: unknown): RequestTracking | null {
    if (!isRecord(value) || typeof value.reference !== 'string') {
        return null;
    }
    const events = Array.isArray(value.events)
        ? value.events
              .filter(isRecord)
              .map((event) => ({ label: asString(event.label), at: asString(event.at) }))
              .filter((event) => event.label !== '')
        : [];
    const stages = Array.isArray(value.stages)
        ? value.stages
              .filter(isRecord)
              .map((stage) => ({
                  name: asString(stage.name),
                  color: typeof stage.color === 'string' ? stage.color : null,
                  state: asString(stage.state, 'upcoming'),
              }))
              .filter((stage) => stage.name !== '')
        : [];
    return {
        title: asString(value.title),
        reference: value.reference,
        status: asString(value.status),
        stage: typeof value.stage === 'string' ? value.stage : null,
        category: asString(value.category, 'pending'),
        submitted_at: asString(value.submitted_at),
        updated_at: asString(value.updated_at),
        decision: typeof value.decision === 'string' ? value.decision : null,
        events,
        stages,
    };
}

function parseError(value: unknown): ParsedError {
    if (!isRecord(value)) {
        return { code: '', message: '' };
    }
    return { code: asString(value.code), message: asString(value.message) };
}

function errorText(status: number, error: ParsedError, fallback: string): string {
    if (status === 404 || error.code === 'TRACKING_NOT_FOUND') {
        return 'Permintaan tidak ditemukan atau tautan sudah kedaluwarsa.';
    }
    if (status === 429 || error.code === 'RATE_LIMITED') {
        return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
    }
    return error.message.trim() || fallback;
}

function stageStateLabel(state: string): string {
    if (state === 'done') return 'Selesai';
    if (state === 'current') return 'Saat ini';
    if (state === 'stopped') return 'Dihentikan';
    return 'Berikutnya';
}

export default function TrackingIndex({ slug, token = null }: TrackingIndexProps) {
    const [tokenInput, setTokenInput] = useState(token ?? '');
    const [tracking, setTracking] = useState<RequestTracking | null>(null);
    const [trackingError, setTrackingError] = useState('');
    const [loading, setLoading] = useState(false);

    const [reference, setReference] = useState('');
    const [contact, setContact] = useState('');
    const [recoveryBusy, setRecoveryBusy] = useState(false);
    const [recoveryMessage, setRecoveryMessage] = useState('');
    const [recoveryError, setRecoveryError] = useState('');

    async function submitTracking(value: string) {
        const trimmed = value.trim();
        if (loading) return;
        if (trimmed === '') {
            setTrackingError('Masukkan token tracking dari bukti pengiriman.');
            return;
        }
        setLoading(true);
        setTrackingError('');
        setTracking(null);
        try {
            const response = await fetch(`/api/v1/public/pages/${encodeURIComponent(slug)}/track`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({ token: trimmed }),
            });
            const body = await readJson(response);
            if (!response.ok) {
                setTrackingError(errorText(response.status, parseError(body), 'Gagal memuat status permintaan.'));
                return;
            }
            const parsed = parseTracking(body);
            if (!parsed) {
                setTrackingError('Respons server tidak valid.');
                return;
            }
            setTracking(parsed);
        } catch {
            setTrackingError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setLoading(false);
        }
    }

    useEffect(() => {
        if (typeof token === 'string' && token.trim() !== '') {
            void submitTracking(token);
        }
        // Only auto-submit once for the URL token on mount/slug change.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [slug]);

    function handleTrackSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        void submitTracking(tokenInput);
    }

    async function handleRecovery(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (recoveryBusy) return;
        setRecoveryBusy(true);
        setRecoveryMessage('');
        setRecoveryError('');
        try {
            const response = await fetch(`/api/v1/public/pages/${encodeURIComponent(slug)}/track/recover`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({ reference, contact }),
            });
            const body = await readJson(response);
            if (response.ok) {
                setRecoveryMessage(
                    'Permintaan pemulihan diterima. Jika data cocok, tautan tracking baru akan dikirim ke kontak terdaftar.',
                );
                setReference('');
                setContact('');
                return;
            }
            const err = parseError(body);
            if (response.status === 429 || err.code === 'RATE_LIMITED') {
                setRecoveryError('Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.');
            } else if (response.status === 404) {
                setRecoveryError('Halaman tidak ditemukan atau tidak aktif.');
            } else {
                setRecoveryError(err.message.trim() || 'Gagal mengirim permintaan pemulihan.');
            }
        } catch {
            setRecoveryError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setRecoveryBusy(false);
        }
    }

    const title = tracking?.title.trim() || 'Lacak Permintaan';

    return (
        <>
            <Head title={`${title} · Nuralink`} />
            <div className="min-h-screen bg-canvas font-sans text-ink">
                <div className="h-1 w-full bg-primary" aria-hidden="true" />
                <main className="mx-auto flex w-full max-w-2xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                        <p className="text-xs font-semibold tracking-wide text-muted uppercase">Lacak permintaan</p>
                        <h1 className="font-display text-[28px] leading-tight font-semibold tracking-[-0.03em] break-words text-ink">
                            {title}
                        </h1>
                        <p className="text-sm leading-relaxed text-muted">
                            Masukkan token tracking dari bukti pengiriman formulir untuk melihat status permintaan Anda.
                        </p>
                    </header>

                    <form
                        onSubmit={handleTrackSubmit}
                        noValidate
                        className="flex flex-col gap-4 card-surface p-6 sm:p-8"
                    >
                        <div className="flex flex-col">
                            <label htmlFor="track-token" className="field-label">
                                Token tracking
                            </label>
                            <textarea
                                id="track-token"
                                rows={2}
                                value={tokenInput}
                                onChange={(event) => setTokenInput(event.target.value)}
                                placeholder="tr_RC-..."
                                autoComplete="off"
                                spellCheck={false}
                                className="input-field min-h-[68px] py-2.5 font-mono text-xs leading-relaxed"
                            />
                        </div>
                        {trackingError ? (
                            <p role="alert" className="text-xs leading-relaxed text-rose-700">
                                {trackingError}
                            </p>
                        ) : null}
                        <div>
                            <Button type="submit" disabled={loading}>
                                {loading ? 'Memuat…' : 'Lacak permintaan'}
                            </Button>
                        </div>
                    </form>

                    {tracking ? (
                        <section aria-label="Status permintaan" className="flex flex-col gap-4 card-surface p-6 sm:p-8">
                            <div className="flex flex-wrap items-start justify-between gap-2">
                                <div>
                                    <h2 className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                        {tracking.status}
                                    </h2>
                                    <p className="mt-1 font-mono text-xs break-all text-muted">{tracking.reference}</p>
                                </div>
                                {tracking.stage ? <span className="badge badge-info">{tracking.stage}</span> : null}
                            </div>
                            {tracking.decision ? (
                                <div className="surface-inset px-3 py-2.5 text-sm leading-relaxed text-ink">
                                    <span className="font-semibold">Catatan keputusan:</span> {tracking.decision}
                                </div>
                            ) : null}
                            {tracking.stages && tracking.stages.length > 0 ? (
                                <ol className="flex flex-col gap-2">
                                    {tracking.stages.map((stage, index) => (
                                        <li
                                            key={`${stage.name}-${index}`}
                                            className="flex items-center justify-between gap-2 surface-inset px-3 py-2 text-sm"
                                        >
                                            <span className="text-ink">{stage.name}</span>
                                            <span className="text-xs font-medium text-muted">
                                                {stageStateLabel(stage.state)}
                                            </span>
                                        </li>
                                    ))}
                                </ol>
                            ) : null}
                            <div className="flex flex-col gap-2">
                                <h3 className="text-xs font-semibold text-ink">Riwayat</h3>
                                <ul className="flex flex-col gap-2">
                                    {tracking.events.map((event, index) => (
                                        <li key={index} className="flex flex-wrap justify-between gap-2 text-xs">
                                            <span className="text-ink">{event.label}</span>
                                            <time dateTime={event.at} className="text-muted">
                                                {formatDate(event.at) || event.at}
                                            </time>
                                        </li>
                                    ))}
                                </ul>
                            </div>
                        </section>
                    ) : null}

                    <section aria-label="Pemulihan tautan" className="flex flex-col gap-3 card-surface p-6">
                        <div>
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Kehilangan tautan tracking?
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Minta tautan baru dengan nomor referensi dan kontak asli yang Anda gunakan saat mengisi
                                formulir.
                            </p>
                        </div>
                        <form onSubmit={handleRecovery} noValidate className="flex flex-col gap-3">
                            <div className="grid gap-3 sm:grid-cols-2">
                                <div className="flex flex-col">
                                    <label htmlFor="track-reference" className="field-label">
                                        Nomor referensi
                                    </label>
                                    <input
                                        id="track-reference"
                                        value={reference}
                                        onChange={(event) => setReference(event.target.value)}
                                        placeholder="RC-..."
                                        className="input-field h-11 font-mono text-sm"
                                        autoComplete="off"
                                    />
                                </div>
                                <div className="flex flex-col">
                                    <label htmlFor="track-contact" className="field-label">
                                        Email / WhatsApp
                                    </label>
                                    <input
                                        id="track-contact"
                                        value={contact}
                                        onChange={(event) => setContact(event.target.value)}
                                        placeholder="nama@email.test"
                                        className="input-field h-11"
                                        autoComplete="email"
                                    />
                                </div>
                            </div>
                            {recoveryError ? (
                                <p role="alert" className="text-xs leading-relaxed text-rose-700">
                                    {recoveryError}
                                </p>
                            ) : null}
                            {recoveryMessage ? (
                                <p role="status" className="text-xs leading-relaxed text-[var(--success-ink)]">
                                    {recoveryMessage}
                                </p>
                            ) : null}
                            <div>
                                <Button type="submit" variant="secondary" size="sm" disabled={recoveryBusy}>
                                    {recoveryBusy ? 'Mengirim…' : 'Kirim permintaan pemulihan'}
                                </Button>
                            </div>
                        </form>
                    </section>

                    <footer className="text-center text-xs text-muted">
                        <a href={`/p/${encodeURIComponent(slug)}`} className="underline underline-offset-2">
                            Kembali ke formulir
                        </a>
                        <span className="mx-2" aria-hidden="true">
                            ·
                        </span>
                        Dikirim melalui Nuralink
                    </footer>
                </main>
            </div>
        </>
    );
}

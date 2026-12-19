import { Head } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import Badge from '../../components/ui/Badge';
import Button from '../../components/ui/Button';
import { formatDateTime } from '../../lib/format';
import type { PublicActionPreview } from '../../types';

interface ActionLandingProps {
    token: string | null;
}

function payloadString(payload: unknown, key: string): string {
    if (payload !== null && typeof payload === 'object' && key in payload) {
        const value = (payload as Record<string, unknown>)[key];
        if (typeof value === 'string') {
            return value;
        }
    }
    return '';
}

function actionLabel(action: string): string {
    switch (action.trim().toLowerCase()) {
        case 'approve':
            return 'Setujui pengajuan';
        case 'reject':
            return 'Tolak pengajuan';
        case 'claim':
            return 'Klaim tugas review';
        case 'reviewed':
        case 'in_progress':
        case 'progress':
            return 'Tandai sedang ditinjau';
        default:
            return action;
    }
}

function statusLabel(status: string): string {
    switch (status.trim().toLowerCase()) {
        case 'approved':
            return 'Disetujui';
        case 'rejected':
            return 'Ditolak';
        case 'reviewed':
            return 'Ditinjau';
        case 'pending':
            return 'Menunggu';
        case 'in_review':
            return 'Dalam review';
        case 'received':
            return 'Diterima';
        default:
            return status.replaceAll('_', ' ');
    }
}

function formatExpiry(expiresAt: number): string {
    if (!Number.isFinite(expiresAt) || expiresAt <= 0) {
        return '-';
    }
    const iso = new Date(expiresAt * 1000).toISOString();
    return formatDateTime(iso) || iso;
}

export default function ActionLanding({ token }: ActionLandingProps) {
    const [state, setState] = useState<'checking' | 'ready' | 'error'>('checking');
    const [preview, setPreview] = useState<PublicActionPreview | null>(null);
    const [error, setError] = useState('');
    const [retryable, setRetryable] = useState(false);
    const [attempt, setAttempt] = useState(0);

    useEffect(() => {
        let cancelled = false;

        async function load() {
            const trimmed = (token ?? '').trim();
            if (trimmed === '') {
                setError('Tautan aksi tidak valid atau tidak lengkap.');
                setRetryable(false);
                setState('error');
                return;
            }
            setState('checking');
            setError('');
            setRetryable(false);
            try {
                const response = await fetch(`/api/v1/public/actions/${encodeURIComponent(trimmed)}`, {
                    credentials: 'omit',
                    cache: 'no-store',
                    headers: {
                        Accept: 'application/json',
                        'X-Requested-With': 'XMLHttpRequest',
                    },
                });
                const payload = (await response.json().catch(() => null)) as unknown;
                if (cancelled) {
                    return;
                }
                if (!response.ok) {
                    const code = payloadString(payload, 'code');
                    const message = payloadString(payload, 'message').trim();
                    if (response.status === 410 || code === 'TOKEN_EXPIRED') {
                        setError('Tautan aksi ini sudah kedaluwarsa. Silakan tinjau respons di dashboard.');
                    } else if (code === 'INVALID_ACTION') {
                        setError('Aksi pada tautan ini tidak dikenali.');
                    } else if (response.status === 404) {
                        setError('Respons atau halaman untuk tautan ini sudah tidak tersedia.');
                    } else if (response.status >= 500 || code === 'CONFIG_ERROR' || code === 'LOOKUP_FAILED') {
                        setError(message || 'Layanan aksi sedang tidak tersedia. Coba lagi sebentar lagi.');
                    } else {
                        setError('Tautan aksi tidak valid atau telah diubah.');
                    }
                    setRetryable(response.status >= 500 || code === 'CONFIG_ERROR' || code === 'LOOKUP_FAILED');
                    setState('error');
                    return;
                }
                setPreview(payload as PublicActionPreview);
                setState('ready');
            } catch {
                if (cancelled) {
                    return;
                }
                setError('Tautan aksi tidak dapat dimuat. Periksa koneksi lalu coba lagi.');
                setRetryable(true);
                setState('error');
            }
        }

        void load();

        return () => {
            cancelled = true;
        };
    }, [token, attempt]);

    return (
        <>
            <Head title="Aksi review - Nuralink" />
            <div className="min-h-screen bg-canvas font-sans text-ink">
                <div className="h-1 w-full bg-primary" aria-hidden="true" />
                <main className="mx-auto flex w-full max-w-xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                        <p className="text-xs font-semibold tracking-wide text-muted uppercase">Aksi review</p>
                        <h1 className="font-display text-2xl leading-tight font-semibold tracking-[-0.03em] text-ink">
                            Tautan aksi notifikasi
                        </h1>
                        <p className="text-sm leading-relaxed text-muted">
                            Pratinjau ini hanya menampilkan konteks pengajuan. Keputusan review selalu dibuat setelah
                            Anda masuk ke workspace.
                        </p>
                    </header>

                    {state === 'checking' ? (
                        <section className="card-surface p-6 sm:p-8">
                            <p className="text-sm text-muted" role="status">
                                Memeriksa tautan aksi…
                            </p>
                        </section>
                    ) : null}

                    {state === 'error' ? (
                        <section className="card-surface flex flex-col gap-4 p-6 sm:p-8">
                            <div role="alert" className="alert alert-danger">
                                {error}
                            </div>
                            <div className="flex flex-wrap items-center gap-2">
                                {retryable ? (
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        onClick={() => setAttempt((value) => value + 1)}
                                    >
                                        Coba lagi
                                    </Button>
                                ) : null}
                                <a href="/analytics" className="btn btn-primary btn-md">
                                    Masuk untuk meninjau
                                </a>
                            </div>
                        </section>
                    ) : null}

                    {state === 'ready' && preview !== null ? (
                        <section className="card-surface flex flex-col gap-5 p-6 sm:p-8">
                            <div className="flex flex-wrap items-start justify-between gap-3">
                                <div className="min-w-0">
                                    <h2 className="font-display text-xl leading-snug font-semibold tracking-[-0.01em] text-ink">
                                        {actionLabel(preview.action)}
                                    </h2>
                                    <p className="mt-1 text-xs text-muted">
                                        Petugas: <span className="font-medium text-ink">{preview.officer || '-'}</span>
                                    </p>
                                </div>
                                <Badge tone={preview.already_used ? 'warning' : 'success'}>
                                    {preview.already_used ? 'Sudah digunakan' : 'Tautan aktif'}
                                </Badge>
                            </div>

                            <dl className="grid gap-3 sm:grid-cols-2">
                                <div className="surface-inset flex flex-col gap-1 px-3 py-2.5">
                                    <dt className="text-xs text-muted">Nomor receipt</dt>
                                    <dd className="font-mono text-sm break-all text-ink">{preview.receipt_number}</dd>
                                </div>
                                <div className="surface-inset flex flex-col gap-1 px-3 py-2.5">
                                    <dt className="text-xs text-muted">Status saat ini</dt>
                                    <dd className="text-sm font-medium text-ink">
                                        {statusLabel(preview.current_status)}
                                    </dd>
                                </div>
                                <div className="surface-inset flex flex-col gap-1 px-3 py-2.5">
                                    <dt className="text-xs text-muted">Status tujuan</dt>
                                    <dd className="text-sm font-medium text-ink">
                                        {statusLabel(preview.target_status)}
                                    </dd>
                                </div>
                                <div className="surface-inset flex flex-col gap-1 px-3 py-2.5">
                                    <dt className="text-xs text-muted">Berlaku sampai</dt>
                                    <dd className="text-sm font-medium text-ink">{formatExpiry(preview.expires_at)}</dd>
                                </div>
                            </dl>

                            {preview.already_used ? (
                                <p className="text-xs leading-relaxed text-muted">
                                    Tautan ini pernah dipakai. Anda tetap dapat membuka dashboard untuk melihat kondisi
                                    pengajuan terbaru.
                                </p>
                            ) : null}

                            <div className="flex flex-wrap items-center gap-2 border-t border-[var(--border)] pt-4">
                                <a href="/analytics" className="btn btn-primary btn-md">
                                    Masuk untuk meninjau
                                </a>
                            </div>
                        </section>
                    ) : null}
                </main>
            </div>
        </>
    );
}

import { Head } from '@inertiajs/react';
import { useEffect, useState, type ReactNode } from 'react';

import MicrositePublicView from '../../components/microsites/MicrositePublicView';
import Button from '../../components/ui/Button';
import { parseApiError } from '../../schemas/publicPage';
import { parsePublicMicrosite } from '../../schemas/publicMicrosite';
import type { PublicMicrositeDto } from '../../types';

interface PublicMicrositeProps {
    slug: string;
}

type LoadState = 'loading' | 'ready' | 'not-found' | 'error';

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

export default function Public({ slug }: PublicMicrositeProps) {
    const [state, setState] = useState<LoadState>('loading');
    const [microsite, setMicrosite] = useState<PublicMicrositeDto | null>(null);
    const [errorMessage, setErrorMessage] = useState('');
    const [reloadKey, setReloadKey] = useState(0);

    useEffect(() => {
        let cancelled = false;

        setState('loading');
        setMicrosite(null);
        setErrorMessage('');

        async function load() {
            try {
                const response = await fetch(`/api/v1/public/microsites/${encodeURIComponent(slug)}`, {
                    method: 'GET',
                    headers: { Accept: 'application/json' },
                    credentials: 'omit',
                    cache: 'no-store',
                });
                const body = await readJson(response);

                if (cancelled) {
                    return;
                }

                if (response.status === 404) {
                    setState('not-found');
                    return;
                }

                if (!response.ok) {
                    const err = parseApiError(body);
                    setErrorMessage(err.message.trim() || 'Gagal memuat microsite. Coba lagi beberapa saat lagi.');
                    setState('error');
                    return;
                }

                const parsed = parsePublicMicrosite(body);

                if (!parsed) {
                    setErrorMessage('Data microsite tidak valid atau tidak tersedia.');
                    setState('error');
                    return;
                }

                setMicrosite(parsed);
                setState('ready');
            } catch {
                if (!cancelled) {
                    setErrorMessage('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
                    setState('error');
                }
            }
        }

        void load();

        return () => {
            cancelled = true;
        };
    }, [slug, reloadKey]);

    const title = microsite?.title.trim() || microsite?.content.profile.display_name.trim() || 'Microsite';

    return (
        <>
            <Head title={state === 'ready' ? `${title} · Nuralink` : 'Nuralink'} />

            {state === 'ready' && microsite ? (
                <MicrositePublicView microsite={microsite} />
            ) : state === 'not-found' ? (
                <PublicMessageShell>
                    <span
                        aria-hidden="true"
                        className="flex h-14 w-14 items-center justify-center rounded-full bg-primary/10 text-primary ring-1 ring-primary/10"
                    >
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="1.8"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            className="h-6 w-6"
                        >
                            <circle cx="11" cy="11" r="6.5" />
                            <path d="m16 16 4 4M8.5 11h5" />
                        </svg>
                    </span>
                    <h1 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink sm:text-[26px]">
                        Microsite tidak ditemukan
                    </h1>
                    <p className="max-w-md text-[15px] leading-relaxed text-muted">
                        Tautan ini tidak tersedia, sudah dinonaktifkan, atau belum dipublikasikan.
                    </p>
                </PublicMessageShell>
            ) : state === 'error' ? (
                <PublicMessageShell>
                    <span
                        aria-hidden="true"
                        className="flex h-14 w-14 items-center justify-center rounded-full bg-rose-50 text-rose-700 ring-1 ring-rose-200/70"
                    >
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="1.8"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            className="h-6 w-6"
                        >
                            <circle cx="12" cy="12" r="8.5" />
                            <path d="M12 7.5v5.5M12 16.2v.3" />
                        </svg>
                    </span>
                    <h1 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink sm:text-[26px]">
                        Gagal memuat microsite
                    </h1>
                    <p role="alert" className="max-w-md text-[15px] leading-relaxed text-muted">
                        {errorMessage}
                    </p>
                    <div className="pt-2">
                        <Button type="button" onClick={() => setReloadKey((key) => key + 1)}>
                            Coba lagi
                        </Button>
                    </div>
                </PublicMessageShell>
            ) : (
                <PublicLoadingSkeleton />
            )}
        </>
    );
}

function PublicMessageShell({ children }: { children: ReactNode }) {
    return (
        <div className="relative min-h-screen overflow-hidden bg-canvas font-sans text-ink">
            <div className="relative h-1 w-full bg-primary" aria-hidden="true" />
            <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-x-0 top-0 h-72"
                style={{ background: 'radial-gradient(48rem 20rem at 50% 0%, rgba(15,122,79,0.12), transparent 70%)' }}
            />
            <main className="relative mx-auto flex w-full max-w-xl items-center px-4 py-12 sm:px-6 sm:py-16">
                <section className="flex w-full flex-col items-center gap-3 rounded-[var(--r-lg)] border border-black/5 bg-white p-8 text-center shadow-float sm:p-10">
                    {children}
                </section>
            </main>
        </div>
    );
}

function PublicLoadingSkeleton() {
    return (
        <div className="relative min-h-screen overflow-hidden bg-canvas font-sans text-ink">
            <div className="relative h-1 w-full bg-primary/70" aria-hidden="true" />
            <main
                role="status"
                aria-live="polite"
                className="relative mx-auto flex w-full max-w-5xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12"
            >
                <span className="sr-only">Memuat microsite…</span>

                <div
                    aria-hidden="true"
                    className="animate-pulse rounded-[var(--r-lg)] border border-black/5 bg-white p-6 shadow-card sm:p-8"
                >
                    <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:gap-6">
                        <div className="h-20 w-20 shrink-0 rounded-[var(--r-lg)] bg-black/[0.06] sm:h-24 sm:w-24" />
                        <div className="flex flex-1 flex-col gap-2.5">
                            <div className="h-7 w-2/3 max-w-xs rounded-full bg-black/[0.07]" />
                            <div className="h-4 w-1/2 max-w-[14rem] rounded-full bg-black/[0.05]" />
                        </div>
                    </div>
                    <div className="mt-6 flex flex-col gap-2">
                        <div className="h-3.5 w-full rounded-full bg-black/[0.045]" />
                        <div className="h-3.5 w-5/6 rounded-full bg-black/[0.045]" />
                    </div>
                    <div className="mt-5 flex flex-wrap gap-2">
                        <div className="h-7 w-28 rounded-full bg-black/[0.05]" />
                        <div className="h-7 w-24 rounded-full bg-black/[0.05]" />
                    </div>
                </div>

                <div
                    aria-hidden="true"
                    className="animate-pulse rounded-[var(--r-lg)] border border-black/5 bg-white p-6 shadow-card sm:p-8"
                >
                    <div className="h-5 w-40 rounded-full bg-black/[0.07]" />
                    <div className="mt-4 flex flex-col gap-2">
                        <div className="h-3.5 w-full rounded-full bg-black/[0.045]" />
                        <div className="h-3.5 w-11/12 rounded-full bg-black/[0.045]" />
                        <div className="h-3.5 w-3/5 rounded-full bg-black/[0.045]" />
                    </div>
                </div>

                <div
                    aria-hidden="true"
                    className="animate-pulse rounded-[var(--r-lg)] border border-black/5 bg-white p-6 shadow-card sm:p-8"
                >
                    <div className="h-5 w-32 rounded-full bg-black/[0.07]" />
                    <div className="mt-4 grid gap-3 sm:grid-cols-2">
                        <div className="h-16 rounded-2xl bg-black/[0.04]" />
                        <div className="h-16 rounded-2xl bg-black/[0.04]" />
                    </div>
                </div>
            </main>
        </div>
    );
}

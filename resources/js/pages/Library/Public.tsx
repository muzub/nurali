import { Head } from '@inertiajs/react';
import { useEffect, useState, type FormEvent, type ReactNode } from 'react';

import Badge from '../../components/ui/Badge';
import Button from '../../components/ui/Button';
import { parseContentDispositionFilename } from '../../lib/documentIssuance';
import { formatDateTime } from '../../lib/format';
import {
    extractPublicLibraryError,
    parsePublicLibraryAsset,
    parsePublicLibraryErrorMessage,
    publicLibraryContentUrl,
    publicLibraryMetaUrl,
    publicLibraryThumbUrl,
    publicLibraryUnlockUrl,
    readPublicLibraryJson,
} from '../../lib/publicLibrary';
import { formatBytes } from '../../lib/reportExport';
import { triggerBlobDownload } from '../../lib/sharedReport';
import type { PublicLibraryAsset } from '../../types';

interface PublicLibraryProps {
    slug: string;
}

type LoadState = 'loading' | 'ready' | 'not-found' | 'error';

const CATEGORY_LABELS: Record<string, string> = {
    image: 'Gambar',
    video: 'Video',
    audio: 'Audio',
    document: 'Dokumen',
    archive: 'Arsip',
    other: 'Berkas',
};

function categoryLabel(category: string): string {
    return CATEGORY_LABELS[category.trim().toLowerCase()] ?? 'Berkas';
}

function categoryTone(category: string): 'neutral' | 'info' | 'success' | 'warning' | 'primary' {
    switch (category.trim().toLowerCase()) {
        case 'image':
            return 'info';
        case 'video':
            return 'primary';
        case 'audio':
            return 'success';
        case 'document':
            return 'warning';
        default:
            return 'neutral';
    }
}

async function fetchMeta(slug: string): Promise<Response> {
    return fetch(publicLibraryMetaUrl(slug), {
        method: 'GET',
        headers: { Accept: 'application/json' },
        credentials: 'same-origin',
        cache: 'no-store',
    });
}

export default function Public({ slug }: PublicLibraryProps) {
    const [loadState, setLoadState] = useState<LoadState>('loading');
    const [meta, setMeta] = useState<PublicLibraryAsset | null>(null);
    const [loadMessage, setLoadMessage] = useState('');
    const [reloadKey, setReloadKey] = useState(0);
    const [password, setPassword] = useState('');
    const [unlocking, setUnlocking] = useState(false);
    const [unlockError, setUnlockError] = useState<string | null>(null);
    const [downloading, setDownloading] = useState(false);
    const [downloadError, setDownloadError] = useState<string | null>(null);
    const [previewFailed, setPreviewFailed] = useState(false);

    useEffect(() => {
        let cancelled = false;

        setLoadState('loading');
        setMeta(null);
        setLoadMessage('');
        setUnlockError(null);
        setDownloadError(null);
        setPassword('');
        setPreviewFailed(false);

        async function load() {
            try {
                const response = await fetchMeta(slug);
                const body = await readPublicLibraryJson(response);

                if (cancelled) {
                    return;
                }

                if (response.status === 404) {
                    setLoadState('not-found');
                    return;
                }

                if (!response.ok) {
                    const err = extractPublicLibraryError(body);

                    if (err.code.trim().toUpperCase() === 'NOT_FOUND') {
                        setLoadState('not-found');
                        return;
                    }

                    setLoadMessage(parsePublicLibraryErrorMessage(response.status, err));
                    setLoadState('error');
                    return;
                }

                const parsed = parsePublicLibraryAsset(body);

                if (parsed === null) {
                    setLoadMessage('Data tautan file tidak valid atau tidak tersedia.');
                    setLoadState('error');
                    return;
                }

                setMeta(parsed);
                setLoadState('ready');
            } catch {
                if (!cancelled) {
                    setLoadMessage('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
                    setLoadState('error');
                }
            }
        }

        void load();

        return () => {
            cancelled = true;
        };
    }, [slug, reloadKey]);

    async function handleUnlock(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (unlocking || meta === null) {
            return;
        }

        const trimmed = password.trim();

        if (trimmed === '') {
            setUnlockError('Password wajib diisi untuk membuka file ini.');
            return;
        }

        setUnlocking(true);
        setUnlockError(null);

        try {
            const response = await fetch(publicLibraryUnlockUrl(slug), {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({ password: trimmed }),
            });
            const body = await readPublicLibraryJson(response);

            if (!response.ok) {
                const err = extractPublicLibraryError(body);
                setUnlockError(parsePublicLibraryErrorMessage(response.status, err));
                return;
            }

            setMeta((current) => (current ? { ...current, unlocked: true } : current));
            setPassword('');
            setUnlockError(null);
            setPreviewFailed(false);
        } catch {
            setUnlockError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setUnlocking(false);
        }
    }

    async function handleDownload() {
        if (downloading || meta === null) {
            return;
        }

        setDownloading(true);
        setDownloadError(null);

        try {
            const response = await fetch(publicLibraryContentUrl(slug, true), {
                method: 'GET',
                headers: { Accept: '*/*' },
                credentials: 'same-origin',
                cache: 'no-store',
            });

            if (!response.ok) {
                const body = await readPublicLibraryJson(response);
                const err = extractPublicLibraryError(body);
                setDownloadError(parsePublicLibraryErrorMessage(response.status, err));

                if (response.status === 401) {
                    setMeta((current) => (current ? { ...current, unlocked: false } : current));
                } else if (response.status === 410) {
                    setMeta((current) => (current ? { ...current, expired: true } : current));
                }

                return;
            }

            const blob = await response.blob();
            const fallbackName = meta.original_name.trim() || meta.title.trim() || 'file';
            const filename =
                parseContentDispositionFilename(response.headers.get('Content-Disposition')) ?? fallbackName;

            triggerBlobDownload(blob, filename);

            try {
                const refreshed = await fetchMeta(slug);
                const refreshedBody = await readPublicLibraryJson(refreshed);

                if (refreshed.ok) {
                    const parsed = parsePublicLibraryAsset(refreshedBody);

                    if (parsed !== null) {
                        setMeta(parsed);
                    }
                }
            } catch {
                // Download already started; metadata refresh is best-effort.
            }
        } catch {
            setDownloadError('Tidak dapat terhubung ke server saat mengunduh file. Periksa koneksi lalu coba lagi.');
        } finally {
            setDownloading(false);
        }
    }

    const headTitle = meta !== null ? `${meta.title} · Nuralink` : 'Tautan File · Nuralink';

    return (
        <>
            <Head title={headTitle} />

            <div className="relative min-h-screen overflow-hidden bg-canvas font-sans text-ink">
                <div className="relative h-1 w-full bg-primary" aria-hidden="true" />
                <main className="relative mx-auto flex w-full max-w-5xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    {loadState === 'not-found' ? (
                        <PublicMessageShell>
                            <span
                                aria-hidden="true"
                                className="flex h-14 w-14 items-center justify-center rounded-[var(--r-md)] border border-primary/20 bg-primary/10 text-primary"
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
                            <h1 className="font-display text-xl leading-tight font-semibold text-ink sm:text-2xl">
                                Tautan file tidak ditemukan
                            </h1>
                            <p className="max-w-md text-base leading-relaxed text-muted">
                                Tautan ini tidak tersedia, sudah dihapus, atau tidak lagi dibagikan secara publik.
                            </p>
                        </PublicMessageShell>
                    ) : loadState === 'error' ? (
                        <PublicMessageShell>
                            <span
                                aria-hidden="true"
                                className="flex h-14 w-14 items-center justify-center rounded-[var(--r-md)] border border-[color-mix(in_srgb,var(--danger)_26%,var(--border))] bg-[color-mix(in_srgb,var(--danger)_10%,var(--surface))] text-[var(--danger-ink)]"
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
                            <h1 className="font-display text-xl leading-tight font-semibold text-ink sm:text-2xl">
                                Gagal memuat tautan file
                            </h1>
                            <p role="alert" className="max-w-md text-base leading-relaxed text-muted">
                                {loadMessage}
                            </p>
                            <div className="pt-2">
                                <Button type="button" onClick={() => setReloadKey((current) => current + 1)}>
                                    Coba lagi
                                </Button>
                            </div>
                        </PublicMessageShell>
                    ) : loadState === 'loading' || meta === null ? (
                        <PublicLoadingSkeleton />
                    ) : (
                        <div className="animate-fade-up flex flex-col gap-5">
                            <header className="flex flex-col gap-4 card-surface p-6 sm:p-8">
                                <div className="flex flex-wrap items-center gap-2">
                                    <Badge tone={categoryTone(meta.category)}>{categoryLabel(meta.category)}</Badge>
                                    {meta.file_ext !== '' ? (
                                        <Badge tone="neutral">{meta.file_ext.toUpperCase()}</Badge>
                                    ) : null}
                                    {meta.password_required ? <Badge tone="warning">Berpassword</Badge> : null}
                                    {meta.expired ? <Badge tone="danger">Kedaluwarsa</Badge> : null}
                                    {!meta.allow_download ? <Badge tone="neutral">Unduhan nonaktif</Badge> : null}
                                </div>
                                <div>
                                    <h1 className="font-display text-2xl leading-tight font-semibold break-words text-ink sm:text-3xl">
                                        {meta.title}
                                    </h1>
                                    {meta.description.trim() !== '' ? (
                                        <p className="mt-2 text-sm leading-relaxed break-words whitespace-pre-wrap text-muted">
                                            {meta.description}
                                        </p>
                                    ) : null}
                                </div>
                                <p className="text-xs text-muted">
                                    Dibagikan oleh {meta.owner_name.trim() || 'pengelola'}
                                    {meta.workspace_name.trim() !== '' ? ` · ${meta.workspace_name}` : ''}
                                </p>
                            </header>

                            {meta.expired ? (
                                <div role="alert" className="alert alert-warning">
                                    Tautan file ini sudah kedaluwarsa dan tidak dapat dibuka atau diunduh lagi.
                                </div>
                            ) : null}

                            {!meta.expired && meta.password_required && !meta.unlocked ? (
                                <section
                                    aria-labelledby="public-library-unlock-heading"
                                    className="flex flex-col gap-4 card-surface p-6 sm:p-8"
                                >
                                    <div className="flex items-start gap-3">
                                        <span
                                            aria-hidden="true"
                                            className="flex h-11 w-11 shrink-0 items-center justify-center rounded-[var(--r-md)] border border-primary/20 bg-primary/10 text-primary"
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
                                            <h2
                                                id="public-library-unlock-heading"
                                                className="font-display text-lg font-semibold text-ink"
                                            >
                                                File ini dilindungi password
                                            </h2>
                                            <p className="mt-1 text-sm leading-relaxed text-muted">
                                                Masukkan password yang Anda terima untuk melihat dan mengunduh file.
                                            </p>
                                        </div>
                                    </div>
                                    <form onSubmit={handleUnlock} noValidate className="flex flex-col gap-3">
                                        <div className="flex flex-col">
                                            <label htmlFor="public-library-password" className="field-label">
                                                Password
                                            </label>
                                            <input
                                                id="public-library-password"
                                                type="password"
                                                value={password}
                                                onChange={(event) => {
                                                    setPassword(event.target.value);
                                                    setUnlockError(null);
                                                }}
                                                placeholder="Masukkan password"
                                                autoComplete="off"
                                                spellCheck={false}
                                                disabled={unlocking}
                                                className="input-field h-11"
                                            />
                                        </div>
                                        {unlockError ? (
                                            <p role="alert" className="alert alert-danger">
                                                {unlockError}
                                            </p>
                                        ) : null}
                                        <div>
                                            <Button
                                                type="submit"
                                                disabled={unlocking}
                                                aria-busy={unlocking || undefined}
                                            >
                                                {unlocking ? 'Membuka…' : 'Buka file'}
                                            </Button>
                                        </div>
                                    </form>
                                </section>
                            ) : null}

                            {!meta.expired && meta.unlocked ? (
                                <section
                                    aria-labelledby="public-library-preview-heading"
                                    className="flex flex-col gap-4 card-surface p-5 sm:p-6"
                                >
                                    <div className="flex flex-wrap items-start justify-between gap-3">
                                        <div>
                                            <h2
                                                id="public-library-preview-heading"
                                                className="font-display text-lg font-semibold text-ink"
                                            >
                                                Pratinjau file
                                            </h2>
                                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                                {meta.original_name.trim() || meta.title} ·{' '}
                                                {formatBytes(meta.size_bytes)}
                                            </p>
                                        </div>
                                        {meta.allow_download &&
                                        (meta.downloads_left === undefined ||
                                            meta.downloads_left === null ||
                                            meta.downloads_left > 0) ? (
                                            <Button
                                                type="button"
                                                onClick={() => {
                                                    void handleDownload();
                                                }}
                                                disabled={downloading}
                                                aria-busy={downloading || undefined}
                                            >
                                                {downloading ? 'Menyiapkan unduhan…' : 'Unduh file'}
                                            </Button>
                                        ) : null}
                                    </div>

                                    <FilePreview
                                        meta={meta}
                                        previewFailed={previewFailed}
                                        onPreviewFailed={() => setPreviewFailed(true)}
                                    />

                                    {!meta.allow_download ? (
                                        <p className="alert alert-neutral">
                                            Pemilik file menonaktifkan unduhan untuk tautan ini.
                                        </p>
                                    ) : meta.downloads_left === 0 ? (
                                        <p className="alert alert-warning">
                                            Batas unduhan untuk tautan ini sudah habis. Anda masih dapat melihat
                                            pratinjau file.
                                        </p>
                                    ) : null}

                                    {downloadError ? (
                                        <p role="alert" className="alert alert-danger">
                                            {downloadError}
                                        </p>
                                    ) : null}
                                </section>
                            ) : null}

                            <section aria-label="Detail file" className="card-surface p-5 sm:p-6">
                                <dl className="grid gap-4 text-sm sm:grid-cols-2 lg:grid-cols-3">
                                    <DetailItem label="Nama asli" value={meta.original_name.trim() || '—'} mono />
                                    <DetailItem label="Tipe MIME" value={meta.mime_type.trim() || '—'} mono />
                                    <DetailItem label="Ukuran" value={formatBytes(meta.size_bytes)} />
                                    <DetailItem label="Pemilik" value={meta.owner_name.trim() || '—'} />
                                    <DetailItem label="Workspace" value={meta.workspace_name.trim() || '—'} />
                                    <DetailItem
                                        label="Kedaluwarsa"
                                        value={
                                            meta.expires_at
                                                ? formatDateTime(meta.expires_at) || meta.expires_at
                                                : 'Tidak kedaluwarsa'
                                        }
                                    />
                                    <DetailItem label="Dilihat" value={String(meta.view_count)} />
                                    <DetailItem label="Diunduh" value={String(meta.download_count)} />
                                    <DetailItem
                                        label="Sisa unduhan"
                                        value={
                                            meta.downloads_left === undefined || meta.downloads_left === null
                                                ? 'Tanpa batas'
                                                : String(meta.downloads_left)
                                        }
                                    />
                                </dl>
                            </section>
                        </div>
                    )}

                    <footer className="text-center text-xs text-muted">Dibagikan melalui Nuralink</footer>
                </main>
            </div>
        </>
    );
}

function DetailItem({ label, value, mono = false }: { label: string; value: string; mono?: boolean }) {
    return (
        <div className="min-w-0">
            <dt className="text-xs text-muted">{label}</dt>
            <dd className={`mt-0.5 text-sm break-words text-ink ${mono ? 'font-mono' : ''}`}>{value}</dd>
        </div>
    );
}

function FilePreview({
    meta,
    previewFailed,
    onPreviewFailed,
}: {
    meta: PublicLibraryAsset;
    previewFailed: boolean;
    onPreviewFailed: () => void;
}) {
    const category = meta.category.trim().toLowerCase();
    const mime = meta.mime_type.trim().toLowerCase();
    const contentUrl = publicLibraryContentUrl(meta.slug);

    if (category === 'image' && !previewFailed) {
        return (
            <div className="flex min-h-64 items-center justify-center overflow-hidden rounded-[var(--r-lg)] border border-[var(--border)] bg-[var(--surface-2)] p-2">
                <img
                    src={publicLibraryThumbUrl(meta.slug)}
                    alt={meta.title}
                    loading="lazy"
                    className="max-h-[70vh] w-auto max-w-full rounded-[var(--r-md)] object-contain"
                    onError={onPreviewFailed}
                />
            </div>
        );
    }

    if (category === 'video') {
        return (
            <div className="overflow-hidden rounded-[var(--r-lg)] border border-[var(--border)] bg-black/5">
                {/* eslint-disable-next-line jsx-a11y/media-has-caption */}
                <video controls preload="metadata" className="max-h-[70vh] w-full">
                    <source src={contentUrl} type={meta.mime_type} />
                    Browser Anda tidak mendukung pratinjau video.
                </video>
            </div>
        );
    }

    if (category === 'audio') {
        return (
            <div className="rounded-[var(--r-lg)] border border-[var(--border)] bg-[var(--surface-2)] p-4">
                {/* eslint-disable-next-line jsx-a11y/media-has-caption */}
                <audio controls preload="metadata" className="w-full">
                    <source src={contentUrl} type={meta.mime_type} />
                    Browser Anda tidak mendukung pratinjau audio.
                </audio>
            </div>
        );
    }

    if (mime === 'application/pdf') {
        return (
            <iframe
                title={`Pratinjau ${meta.title}`}
                src={contentUrl}
                className="h-[70vh] min-h-96 w-full rounded-[var(--r-lg)] border border-[var(--border)] bg-[var(--surface-2)]"
            />
        );
    }

    return (
        <div className="flex min-h-48 flex-col items-center justify-center gap-3 rounded-[var(--r-lg)] border border-dashed border-[var(--border)] bg-[var(--surface-2)] p-6 text-center">
            <span className="flex h-12 w-12 items-center justify-center rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] text-muted">
                <svg
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.6"
                    aria-hidden="true"
                    className="h-6 w-6"
                >
                    <path d="M7 3.5h6.5L18 8v11a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5Z" />
                    <path d="M13.5 3.5V8H18" />
                    <path d="M9 12.5h6M9 15.5h6" />
                </svg>
            </span>
            <div>
                <p className="text-sm font-medium text-ink">Pratinjau langsung tidak tersedia untuk tipe file ini.</p>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Gunakan tombol unduh untuk menyimpan file ke perangkat Anda.
                </p>
            </div>
        </div>
    );
}

function PublicMessageShell({ children }: { children: ReactNode }) {
    return (
        <section className="animate-scale-in mx-auto flex w-full max-w-xl flex-col items-center gap-3 card-surface p-8 text-center sm:p-10">
            {children}
        </section>
    );
}

function PublicLoadingSkeleton() {
    return (
        <div role="status" aria-live="polite" className="flex flex-col gap-5">
            <span className="sr-only">Memuat tautan file…</span>
            <div aria-hidden="true" className="animate-pulse card-surface p-6 sm:p-8">
                <div className="flex gap-2">
                    <div className="h-6 w-24 rounded-[var(--r-sm)] bg-[var(--border)]" />
                    <div className="h-6 w-16 rounded-[var(--r-sm)] bg-[var(--border)]" />
                </div>
                <div className="mt-4 h-8 w-2/3 max-w-md rounded-[var(--r-sm)] bg-[var(--border)]" />
                <div className="mt-3 h-3.5 w-full rounded-[var(--r-sm)] bg-[var(--border)]" />
                <div className="mt-2 h-3.5 w-4/5 rounded-[var(--r-sm)] bg-[var(--border)]" />
            </div>
            <div aria-hidden="true" className="animate-pulse card-surface p-5 sm:p-6">
                <div className="h-5 w-36 rounded-[var(--r-sm)] bg-[var(--border)]" />
                <div className="mt-4 h-64 w-full rounded-[var(--r-lg)] bg-[var(--surface-2)]" />
            </div>
        </div>
    );
}

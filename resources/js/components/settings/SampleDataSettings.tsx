import { router } from '@inertiajs/react';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';

import { formatDate } from '../../lib/format';
import type { SampleDataStatus } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';

interface SampleDataSettingsProps {
    status: SampleDataStatus;
    canManage: boolean;
    timezone?: string;
}

type SampleStatKey =
    | 'items_count'
    | 'published_pages_count'
    | 'links_count'
    | 'submissions_count'
    | 'datasets_count'
    | 'option_lists_count'
    | 'library_assets_count'
    | 'document_templates_count';

interface SampleStat {
    key: SampleStatKey;
    label: string;
    accent?: boolean;
}

const STATS: SampleStat[] = [
    { key: 'items_count', label: 'Total item', accent: true },
    { key: 'published_pages_count', label: 'Halaman terbit' },
    { key: 'links_count', label: 'Link' },
    { key: 'submissions_count', label: 'Submission' },
    { key: 'datasets_count', label: 'Dataset' },
    { key: 'option_lists_count', label: 'Option list' },
    { key: 'library_assets_count', label: 'Library' },
    { key: 'document_templates_count', label: 'Template dokumen' },
];

const INCLUDED_ITEMS = [
    'Proyek data contoh yang terpisah dari proyek asli',
    'Halaman formulir terbit beserta submission contoh',
    'Tautan pendek, dataset, dan option list',
    'File library dan template dokumen',
];

const DELETE_ACK_ID = 'sample-data-delete-acknowledge';

const FOCUSABLE_SELECTOR =
    'button:not([disabled]), input:not([disabled]), [href], select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

function safeCount(value: number): number {
    return Number.isFinite(value) && value > 0 ? value : 0;
}

function formatCount(value: number): string {
    return safeCount(value).toLocaleString('id-ID');
}

function formatGeneratedAt(value: string | null, timezone?: string): string {
    if (!value) {
        return '';
    }

    try {
        return formatDate(value, timezone || 'Asia/Jakarta') || '';
    } catch {
        return formatDate(value) || '';
    }
}

function firstErrorMessage(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message ?? fallback;
}

function FlaskIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <path d="M9 3h6" />
            <path d="M10 3v5.3l-4.7 8.4A2.4 2.4 0 0 0 7.5 20h9a2.4 2.4 0 0 0 2.2-3.3L14 8.3V3" />
            <path d="M7.6 14.5h8.8" />
        </svg>
    );
}

function CheckIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 20 20"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <path d="m4.5 10.5 3.2 3.2 7.8-7.4" />
        </svg>
    );
}

function LockIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <rect x="5" y="10.5" width="14" height="9.5" rx="2.5" />
            <path d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7" />
        </svg>
    );
}

function TrashIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <path d="M5 7h14" />
            <path d="M9.5 7V5.5A1.5 1.5 0 0 1 11 4h2a1.5 1.5 0 0 1 1.5 1.5V7" />
            <path d="m7 7 .8 11.1A2 2 0 0 0 9.8 20h4.4a2 2 0 0 0 2-1.9L17 7" />
            <path d="M10.5 11v5M13.5 11v5" />
        </svg>
    );
}

export default function SampleDataSettings({ status, canManage, timezone }: SampleDataSettingsProps) {
    const [generating, setGenerating] = useState(false);
    const [generateError, setGenerateError] = useState<string | null>(null);
    const [deleteOpen, setDeleteOpen] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const [deleteError, setDeleteError] = useState<string | null>(null);
    const [acknowledged, setAcknowledged] = useState(false);
    const dialogRef = useRef<HTMLDivElement>(null);
    const previousFocusRef = useRef<HTMLElement | null>(null);

    const exists = Boolean(status.exists);
    const projectName = status.project_name?.trim() || 'Proyek data contoh';
    const generatedAt = formatGeneratedAt(status.generated_at, timezone);
    const canGenerate = canManage && !exists;

    useEffect(() => {
        if (!deleteOpen) {
            return;
        }

        previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        const previousOverflow = document.body.style.overflow;
        document.body.style.overflow = 'hidden';
        const focusTimer = window.setTimeout(() => dialogRef.current?.focus(), 0);

        return () => {
            window.clearTimeout(focusTimer);
            document.body.style.overflow = previousOverflow;

            if (previousFocusRef.current?.isConnected) {
                previousFocusRef.current.focus();
            }
        };
    }, [deleteOpen]);

    function handleGenerate() {
        if (!canGenerate || generating) {
            return;
        }

        setGenerateError(null);
        router.post(
            '/settings/sample-data/generate',
            {},
            {
                preserveScroll: true,
                onStart: () => setGenerating(true),
                onFinish: () => setGenerating(false),
                onError: (errors) => {
                    setGenerateError(firstErrorMessage(errors, 'Gagal membuat data contoh. Silakan coba lagi.'));
                },
            },
        );
    }

    function openDeleteModal() {
        if (!exists || !canManage || deleting) {
            return;
        }

        setAcknowledged(false);
        setDeleteError(null);
        setDeleteOpen(true);
    }

    function closeDeleteModal() {
        if (deleting) {
            return;
        }

        setDeleteOpen(false);
        setAcknowledged(false);
        setDeleteError(null);
    }

    function handleDelete() {
        if (!acknowledged || deleting) {
            return;
        }

        setDeleteError(null);
        router.post(
            '/settings/sample-data/delete',
            { acknowledge: true },
            {
                preserveScroll: true,
                onStart: () => setDeleting(true),
                onFinish: () => setDeleting(false),
                onSuccess: () => {
                    setDeleteOpen(false);
                    setAcknowledged(false);
                    setDeleteError(null);
                },
                onError: (errors) => {
                    setDeleteError(firstErrorMessage(errors, 'Gagal menghapus data contoh. Silakan coba lagi.'));
                },
            },
        );
    }

    function handleDialogKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (event.key === 'Escape') {
            event.preventDefault();
            closeDeleteModal();
            return;
        }

        if (event.key !== 'Tab') {
            return;
        }

        const container = dialogRef.current;

        if (!container) {
            return;
        }

        const focusable = Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));

        if (focusable.length === 0) {
            event.preventDefault();
            container.focus();
            return;
        }

        const first = focusable[0];
        const last = focusable[focusable.length - 1];

        if (!container.contains(document.activeElement)) {
            event.preventDefault();
            first.focus();
        } else if (event.shiftKey && (document.activeElement === first || document.activeElement === container)) {
            event.preventDefault();
            last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
            event.preventDefault();
            first.focus();
        }
    }

    return (
        <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
            <div className="flex min-w-0 flex-col gap-6">
                <section aria-label="Tentang data contoh" className="card-surface relative overflow-hidden p-6">
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute -top-24 -right-16 h-56 w-56 rounded-full bg-primary/[0.07] blur-3xl"
                    />

                    <div className="relative flex flex-wrap items-start justify-between gap-4">
                        <div className="flex min-w-0 items-start gap-4">
                            <span
                                aria-hidden="true"
                                className="flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-gradient-to-b from-primary/10 to-primary/5 text-primary ring-1 ring-primary/10"
                            >
                                <FlaskIcon className="h-6 w-6" />
                            </span>
                            <div className="min-w-0">
                                <h2 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                    Data contoh
                                </h2>
                                <p className="mt-1.5 max-w-xl text-[15px] leading-relaxed text-muted">
                                    Data kampus fiktif untuk menjelajahi Nuralink tanpa menyiapkan isi dari awal:
                                    halaman formulir, tautan, dataset, option list, file library, template dokumen, dan
                                    submission contoh.
                                </p>
                            </div>
                        </div>
                        <Badge tone={exists ? 'success' : 'neutral'}>
                            {exists ? 'Aktif' : 'Belum ada data contoh'}
                        </Badge>
                    </div>

                    {exists ? (
                        <div className="relative mt-5 flex flex-wrap items-center gap-x-4 gap-y-2 text-[13px] text-muted">
                            <span className="inline-flex min-w-0 items-center gap-2">
                                <span className="shrink-0 font-medium text-ink/70">Proyek</span>
                                <span className="truncate font-medium text-ink">{projectName}</span>
                            </span>
                            <span className="hidden h-4 w-px bg-black/10 sm:block" aria-hidden="true" />
                            <span className="inline-flex items-center gap-2">
                                <span className="font-medium text-ink/70">Dibuat</span>
                                {generatedAt && status.generated_at ? (
                                    <time
                                        dateTime={status.generated_at}
                                        title={status.generated_at}
                                        className="text-ink/80"
                                    >
                                        {generatedAt}
                                    </time>
                                ) : (
                                    <span className="text-ink/80">—</span>
                                )}
                            </span>
                        </div>
                    ) : null}

                    <div className="surface-inset relative mt-5 flex flex-col gap-2.5 p-4 text-[13px] leading-relaxed text-muted">
                        <p className="flex items-start gap-2.5">
                            <CheckIcon className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                            <span>
                                Data contoh bersifat fiktif — email berakhiran{' '}
                                <span className="font-mono text-xs text-ink/80">@example.test</span> dan tautan{' '}
                                <span className="font-mono text-xs text-ink/80">example.com</span> — untuk eksplorasi,
                                demo, atau pelatihan.
                            </span>
                        </p>
                        <p className="flex items-start gap-2.5">
                            <CheckIcon className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                            <span>
                                Setiap record yang dibuat generator tercatat di registry data contoh, sehingga
                                penghapusan hanya mengenai data contoh dan tidak menyentuh data asli workspace.
                            </span>
                        </p>
                    </div>
                </section>

                {exists ? (
                    <section aria-label="Ringkasan data contoh" className="card-surface flex flex-col gap-4 p-6">
                        <div>
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Ringkasan data contoh
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Jumlah record aktif yang terdaftar sebagai data contoh di workspace ini.
                            </p>
                        </div>

                        <dl className="grid grid-cols-2 gap-3 lg:grid-cols-4">
                            {STATS.map((stat) => (
                                <div
                                    key={stat.key}
                                    className={`flex min-w-0 flex-col gap-1.5 rounded-2xl border px-4 py-3.5 ${
                                        stat.accent
                                            ? 'border-primary/15 bg-primary/[0.06]'
                                            : 'border-black/5 bg-black/[0.02]'
                                    }`}
                                >
                                    <dt
                                        className={`text-[13px] leading-snug font-medium ${
                                            stat.accent ? 'text-primary/80' : 'text-muted'
                                        }`}
                                    >
                                        {stat.label}
                                    </dt>
                                    <dd
                                        className={`font-display text-[24px] leading-none font-semibold tracking-[-0.02em] tabular-nums ${
                                            stat.accent ? 'text-primary' : 'text-ink'
                                        }`}
                                    >
                                        {formatCount(status[stat.key])}
                                    </dd>
                                </div>
                            ))}
                        </dl>
                    </section>
                ) : (
                    <section
                        aria-label="Belum ada data contoh"
                        className="card-surface flex flex-col items-center gap-2 px-6 py-12 text-center"
                    >
                        <span
                            aria-hidden="true"
                            className="mb-2 flex h-14 w-14 items-center justify-center rounded-full bg-gradient-to-b from-primary/10 to-primary/5 text-primary ring-1 ring-primary/10"
                        >
                            <FlaskIcon className="h-7 w-7" />
                        </span>
                        <h2 className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                            Belum ada data contoh
                        </h2>
                        <p className="max-w-md text-[15px] leading-relaxed text-muted">
                            {canManage
                                ? 'Buat data contoh untuk langsung melihat Nuralink terisi. Seluruh isinya fiktif, terdaftar aman, dan dapat dihapus kapan saja tanpa menyentuh data asli.'
                                : 'Data contoh belum dibuat untuk workspace ini. Status akan tampil di sini setelah Admin atau Super Admin membuatnya.'}
                        </p>
                        {canManage ? (
                            <>
                                <div className="mt-4">
                                    <Button
                                        type="button"
                                        onClick={handleGenerate}
                                        disabled={generating}
                                        aria-busy={generating}
                                    >
                                        {generating ? 'Membuat data contoh…' : 'Buat data contoh'}
                                    </Button>
                                </div>
                                {generateError ? (
                                    <p
                                        role="alert"
                                        className="mt-3 max-w-md rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                                    >
                                        {generateError}
                                    </p>
                                ) : null}
                            </>
                        ) : null}
                    </section>
                )}
            </div>

            <aside className="flex flex-col gap-4 lg:sticky lg:top-24">
                {canManage ? (
                    exists ? (
                        <section aria-label="Kelola data contoh" className="card-surface flex flex-col gap-4 p-6">
                            <div>
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Kelola data contoh
                                </h2>
                                <p className="mt-1 text-xs leading-relaxed text-muted">
                                    Data contoh sudah tersedia di workspace ini.
                                </p>
                            </div>

                            <div className="surface-inset flex items-start gap-3 p-3.5">
                                <span
                                    aria-hidden="true"
                                    className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary/10 text-primary"
                                >
                                    <CheckIcon className="h-3 w-3" />
                                </span>
                                <div className="min-w-0 text-[13px] leading-relaxed">
                                    <p className="font-medium text-ink">Data contoh sudah dibuat</p>
                                    <p className="mt-0.5 text-muted">
                                        Generator bersifat idempoten: membuat ulang tidak akan menggandakan data selama
                                        data contoh masih ada.
                                    </p>
                                </div>
                            </div>

                            <div className="flex flex-col gap-3 border-t border-black/5 pt-4">
                                <div>
                                    <h3 className="text-[13px] leading-5 font-medium text-ink/80">Hapus data contoh</h3>
                                    <p className="mt-1 text-xs leading-relaxed text-muted">
                                        Menghapus hanya membuang record yang terdaftar sebagai data contoh. Data asli
                                        workspace Anda dan workspace lain tidak disentuh.
                                    </p>
                                </div>
                                <div>
                                    <Button
                                        type="button"
                                        variant="danger"
                                        onClick={openDeleteModal}
                                        disabled={deleting}
                                    >
                                        Hapus data contoh
                                    </Button>
                                </div>
                            </div>
                        </section>
                    ) : (
                        <section aria-label="Isi data contoh" className="card-surface flex flex-col gap-4 p-6">
                            <div>
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Yang akan dibuat
                                </h2>
                                <p className="mt-1 text-xs leading-relaxed text-muted">
                                    Satu klik menyiapkan workspace contoh yang lengkap dan saling terhubung.
                                </p>
                            </div>

                            <ul className="flex flex-col gap-2.5 text-[13px] leading-relaxed text-ink/80">
                                {INCLUDED_ITEMS.map((item) => (
                                    <li key={item} className="flex items-start gap-2.5">
                                        <CheckIcon className="mt-1 h-3.5 w-3.5 shrink-0 text-primary" />
                                        <span>{item}</span>
                                    </li>
                                ))}
                            </ul>

                            <p className="rounded-2xl bg-black/[0.025] px-3.5 py-2.5 text-xs leading-relaxed text-muted">
                                Data contoh dapat dihapus kapan saja dalam satu langkah.
                            </p>
                        </section>
                    )
                ) : (
                    <section aria-label="Akses data contoh" className="card-surface flex flex-col gap-3 p-6">
                        <div className="flex items-center gap-2.5">
                            <span
                                aria-hidden="true"
                                className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-black/[0.05] text-muted"
                            >
                                <LockIcon className="h-4 w-4" />
                            </span>
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Hanya baca
                            </h2>
                        </div>
                        <p className="text-[13px] leading-relaxed text-muted">
                            Hanya Admin atau Super Admin dengan izin pengaturan yang dapat membuat atau menghapus data
                            contoh.
                        </p>
                    </section>
                )}
            </aside>

            {deleteOpen ? (
                <div
                    className="animate-fade-in fixed inset-0 z-50 flex items-end justify-center bg-black/25 p-0 backdrop-blur-md sm:items-center sm:p-4"
                    onMouseDown={(event) => {
                        if (event.target === event.currentTarget) {
                            closeDeleteModal();
                        }
                    }}
                >
                    <div
                        ref={dialogRef}
                        role="dialog"
                        aria-modal="true"
                        aria-labelledby="sample-data-delete-title"
                        aria-describedby="sample-data-delete-description"
                        tabIndex={-1}
                        onKeyDown={handleDialogKeyDown}
                        className="animate-scale-in relative flex max-h-[92vh] w-full max-w-md flex-col gap-5 overflow-y-auto rounded-t-[28px] bg-white p-6 shadow-modal ring-1 ring-black/5 outline-none sm:rounded-[var(--r-lg)] sm:p-7"
                    >
                        <div className="flex items-start gap-3.5">
                            <span
                                aria-hidden="true"
                                className="flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-rose-50 text-rose-700 ring-1 ring-rose-200/70"
                            >
                                <TrashIcon className="h-5 w-5" />
                            </span>
                            <div className="min-w-0">
                                <h2
                                    id="sample-data-delete-title"
                                    className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink"
                                >
                                    Hapus data contoh?
                                </h2>
                                <p
                                    id="sample-data-delete-description"
                                    className="mt-1.5 text-[15px] leading-relaxed text-muted"
                                >
                                    Hanya data yang dibuat oleh generator data contoh yang akan dihapus. Data asli
                                    workspace Anda dan workspace lain tidak disentuh.
                                </p>
                            </div>
                        </div>

                        <dl className="surface-inset flex flex-col gap-2 p-4 text-[13px]">
                            <div className="flex items-center justify-between gap-3">
                                <dt className="shrink-0 text-muted">Proyek</dt>
                                <dd className="min-w-0 truncate text-right font-medium text-ink">{projectName}</dd>
                            </div>
                            <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                                <dt className="shrink-0 text-muted">Record terdaftar</dt>
                                <dd className="text-right font-medium tabular-nums text-ink">
                                    {formatCount(status.items_count)} item
                                </dd>
                            </div>
                        </dl>

                        <label
                            htmlFor={DELETE_ACK_ID}
                            className={`flex items-start gap-3 rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-3 text-[13px] leading-relaxed text-ink transition-colors ${
                                deleting ? 'cursor-not-allowed opacity-60' : 'cursor-pointer hover:bg-black/[0.035]'
                            }`}
                        >
                            <input
                                id={DELETE_ACK_ID}
                                type="checkbox"
                                checked={acknowledged}
                                onChange={(event) => {
                                    setAcknowledged(event.target.checked);

                                    if (deleteError) {
                                        setDeleteError(null);
                                    }
                                }}
                                disabled={deleting}
                                className="mt-0.5 h-4 w-4 shrink-0 accent-rose-600 disabled:cursor-not-allowed"
                            />
                            <span>Saya mengerti data contoh akan dihapus</span>
                        </label>

                        {deleteError ? (
                            <p
                                role="alert"
                                className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                            >
                                {deleteError}
                            </p>
                        ) : null}

                        <div className="flex flex-col-reverse gap-2 sm:flex-row sm:items-center sm:justify-end">
                            <Button type="button" variant="secondary" onClick={closeDeleteModal} disabled={deleting}>
                                Batal
                            </Button>
                            <Button
                                type="button"
                                variant="danger"
                                onClick={handleDelete}
                                disabled={!acknowledged || deleting}
                                aria-busy={deleting}
                            >
                                {deleting ? 'Menghapus data contoh…' : 'Hapus data contoh'}
                            </Button>
                        </div>
                    </div>
                </div>
            ) : null}
        </div>
    );
}

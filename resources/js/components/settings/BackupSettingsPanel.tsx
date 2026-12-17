import { router } from '@inertiajs/react';
import { useRef, useState, type ChangeEvent, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import type { BackupArchive, BackupCounts } from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';
import EmptyState from '../ui/EmptyState';

interface BackupSettingsPanelProps {
    canManage: boolean;
    timezone?: string;
}

interface BackupRestoreErrors {
    backup?: string;
    phrase?: string;
    acknowledge?: string;
    general?: string;
}

type BackupParseResult = { ok: true; archive: BackupArchive } | { ok: false; error: string };

interface BackupCountItem {
    key: keyof BackupCounts;
    label: string;
}

const FALLBACK_TIMEZONE = 'Asia/Jakarta';
const MAX_BACKUP_BYTES = 5 * 1024 * 1024;
const BACKUP_SCHEMA_VERSION = 1;
const RESTORE_PHRASE = 'RESTORE WORKSPACE';
const FILE_READ_ERROR = 'File backup gagal dibaca. Coba lagi atau pilih file lain.';
const FALLBACK_GENERAL_ERROR = 'Gagal memulihkan backup. Periksa kembali file dan konfirmasi Anda, lalu coba lagi.';

const INCLUDED_ITEMS = [
    'Proyek dan dataset',
    'Option list',
    'Halaman/tautan beserta draft dan versi terbit',
    'Submission',
    'Template dokumen',
    'Fitur dan template pesan',
];

const EXCLUDED_ITEMS = [
    'Pengguna, membership, dan role',
    'Password dan token API',
    'Audit',
    'File library',
    'Data workspace lain',
];

const COUNT_ITEMS: BackupCountItem[] = [
    { key: 'projects', label: 'Proyek' },
    { key: 'datasets', label: 'Dataset' },
    { key: 'option_lists', label: 'Option list' },
    { key: 'assets', label: 'Halaman/Link' },
    { key: 'submissions', label: 'Submission' },
    { key: 'document_templates', label: 'Template dokumen' },
    { key: 'features', label: 'Fitur' },
    { key: 'message_templates', label: 'Template pesan' },
];

const COUNT_KEYS = COUNT_ITEMS.map((item) => item.key);

function ArchiveIcon({ className }: { className?: string }) {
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
            <rect x="3.5" y="4.5" width="17" height="4.5" rx="1.5" />
            <path d="M5 9v8.5a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9" />
            <path d="M9.5 13.5h5" />
        </svg>
    );
}

function DownloadIcon({ className }: { className?: string }) {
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
            <path d="M12 4.5v10.5" />
            <path d="m7.8 11 4.2 4.2 4.2-4.2" />
            <path d="M5 19.5h14" />
        </svg>
    );
}

function UploadIcon({ className }: { className?: string }) {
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
            <path d="M12 15.5V5" />
            <path d="m7.8 8.9 4.2-4.2 4.2 4.2" />
            <path d="M5 19.5h14" />
        </svg>
    );
}

function RestoreIcon({ className }: { className?: string }) {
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
            <path d="M3.5 12a8.5 8.5 0 1 0 8.5-8.5c-2.4 0-4.6 1-6.2 2.5L3.5 8.3" />
            <path d="M3.5 3.8v4.5h4.5" />
        </svg>
    );
}

function AlertIcon({ className }: { className?: string }) {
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
            <circle cx="12" cy="12" r="8.5" />
            <path d="M12 7.8v4.8" />
            <path d="M12 16h.01" />
        </svg>
    );
}

function FileIcon({ className }: { className?: string }) {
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
            <path d="M7.5 3.5h6.2l4.8 4.8v10.2a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2Z" />
            <path d="M13.5 3.8v4.6h4.6" />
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

function XIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 20 20"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <path d="m5.5 5.5 9 9M14.5 5.5l-9 9" />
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

function safeCount(value: number): number {
    return Number.isFinite(value) && value > 0 ? Math.floor(value) : 0;
}

function formatCount(value: number): string {
    return safeCount(value).toLocaleString('id-ID');
}

function formatFileSize(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) {
        return '0 B';
    }

    if (bytes < 1024) {
        return `${Math.round(bytes)} B`;
    }

    const units = ['KB', 'MB', 'GB'];
    let value = bytes / 1024;
    let unitIndex = 0;

    while (value >= 1024 && unitIndex < units.length - 1) {
        value /= 1024;
        unitIndex += 1;
    }

    const formatted = new Intl.NumberFormat('id-ID', { maximumFractionDigits: value >= 10 ? 0 : 1 }).format(value);

    return `${formatted} ${units[unitIndex]}`;
}

function formatExportedAt(value: string, timezone?: string): string {
    try {
        return formatDate(value, timezone || FALLBACK_TIMEZONE) || value;
    } catch {
        return formatDate(value) || value;
    }
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function parseBackupArchive(text: string): BackupParseResult {
    let parsed: unknown;

    try {
        parsed = JSON.parse(text) as unknown;
    } catch {
        return {
            ok: false,
            error: 'File bukan JSON yang valid. Pastikan file berasal dari fitur Unduh backup Nuralink.',
        };
    }

    if (!isRecord(parsed)) {
        return {
            ok: false,
            error: 'Struktur file backup tidak dikenali. Pastikan file berasal dari fitur Unduh backup Nuralink.',
        };
    }

    if (parsed.schema_version !== BACKUP_SCHEMA_VERSION) {
        return {
            ok: false,
            error: 'Versi backup tidak didukung. Hanya file backup dengan schema_version 1 yang dapat dipulihkan.',
        };
    }

    if (typeof parsed.workspace_name !== 'string' || typeof parsed.exported_at !== 'string') {
        return {
            ok: false,
            error: 'File backup tidak lengkap: workspace_name dan exported_at harus berupa teks.',
        };
    }

    const summary = parsed.summary;

    if (!isRecord(summary) || !isRecord(summary.counts)) {
        return {
            ok: false,
            error: 'File backup tidak lengkap: ringkasan jumlah data (summary.counts) tidak ditemukan.',
        };
    }

    const counts = summary.counts;
    const countsValid = COUNT_KEYS.every((key) => {
        const value = counts[key];

        return typeof value === 'number' && Number.isFinite(value) && value >= 0;
    });

    if (!countsValid) {
        return {
            ok: false,
            error: 'File backup tidak lengkap: jumlah data pada summary.counts harus berupa angka yang valid.',
        };
    }

    return { ok: true, archive: parsed as unknown as BackupArchive };
}

function removeError(errors: BackupRestoreErrors, key: keyof BackupRestoreErrors): BackupRestoreErrors {
    if (!(key in errors)) {
        return errors;
    }

    const next = { ...errors };
    delete next[key];

    return next;
}

function normalizeRestoreErrors(raw: Record<string, string>): BackupRestoreErrors {
    const next: BackupRestoreErrors = {};
    const read = (key: string): string | null => {
        const value = (raw as Record<string, unknown>)[key];

        return typeof value === 'string' && value.trim() !== '' ? value : null;
    };

    const backup = read('backup');
    const phrase = read('phrase');
    const acknowledge = read('acknowledge');
    const general = read('general');

    if (backup) {
        next.backup = backup;
    }

    if (phrase) {
        next.phrase = phrase;
    }

    if (acknowledge) {
        next.acknowledge = acknowledge;
    }

    if (general) {
        next.general = general;
    } else {
        const known = new Set(['backup', 'phrase', 'acknowledge', 'general']);
        const fallback = Object.entries(raw).find(
            ([key, value]) => !known.has(key) && typeof value === 'string' && value.trim() !== '',
        );

        if (fallback) {
            next.general = fallback[1];
        }
    }

    if (!next.backup && !next.phrase && !next.acknowledge && !next.general) {
        next.general = FALLBACK_GENERAL_ERROR;
    }

    return next;
}

function restoreActionHint({
    busy,
    canRestore,
    hasArchive,
    acknowledged,
    phraseMatches,
}: {
    busy: boolean;
    canRestore: boolean;
    hasArchive: boolean;
    acknowledged: boolean;
    phraseMatches: boolean;
}): string {
    if (busy) {
        return 'Jangan tutup halaman ini selama pemulihan berlangsung.';
    }

    if (canRestore) {
        return 'Konten workspace saat ini akan diganti dengan isi file backup yang dipilih.';
    }

    if (!hasArchive) {
        return 'Pilih file backup JSON yang valid untuk dipratinjau sebelum memulihkan.';
    }

    if (!acknowledged && !phraseMatches) {
        return 'Centang pernyataan dan ketik frasa konfirmasi untuk mengaktifkan tombol.';
    }

    if (!acknowledged) {
        return 'Centang pernyataan bahwa konten workspace saat ini akan diganti.';
    }

    if (!phraseMatches) {
        return 'Ketik frasa RESTORE WORKSPACE persis seperti yang diminta untuk mengaktifkan tombol.';
    }

    return 'Lengkapi konfirmasi untuk mengaktifkan tombol.';
}

export default function BackupSettingsPanel({ canManage, timezone }: BackupSettingsPanelProps) {
    const [selectedFile, setSelectedFile] = useState<{ name: string; size: number } | null>(null);
    const [archive, setArchive] = useState<BackupArchive | null>(null);
    const [clientError, setClientError] = useState<string | null>(null);
    const [reading, setReading] = useState(false);
    const [acknowledged, setAcknowledged] = useState(false);
    const [phrase, setPhrase] = useState('');
    const [busy, setBusy] = useState(false);
    const [errors, setErrors] = useState<BackupRestoreErrors>({});
    const readRequestRef = useRef(0);
    const submittingRef = useRef(false);
    const fileInputRef = useRef<HTMLInputElement>(null);

    const controlsDisabled = busy || reading;
    const phraseMatches = phrase === RESTORE_PHRASE;
    const canRestore = canManage && archive !== null && acknowledged && phraseMatches && !controlsDisabled;
    const exportedAt = archive ? formatExportedAt(archive.exported_at, timezone) || '—' : '—';
    const actionHint = restoreActionHint({
        busy,
        canRestore,
        hasArchive: archive !== null,
        acknowledged,
        phraseMatches,
    });

    function resetRestoreState() {
        readRequestRef.current += 1;

        if (fileInputRef.current) {
            fileInputRef.current.value = '';
        }

        setSelectedFile(null);
        setArchive(null);
        setClientError(null);
        setReading(false);
        setAcknowledged(false);
        setPhrase('');
        setErrors({});
    }

    function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
        const input = event.currentTarget;
        const file = input.files?.[0] ?? null;
        input.value = '';

        if (!file || !canManage || busy || reading) {
            return;
        }

        readRequestRef.current += 1;
        const requestId = readRequestRef.current;

        setSelectedFile({ name: file.name, size: file.size });
        setArchive(null);
        setClientError(null);
        setErrors({});
        setAcknowledged(false);
        setPhrase('');

        if (file.size > MAX_BACKUP_BYTES) {
            setReading(false);
            setClientError(
                `Ukuran file ${file.name} (${formatFileSize(file.size)}) melebihi batas 5 MB. Pilih file backup yang lebih kecil.`,
            );
            return;
        }

        setReading(true);

        void file
            .text()
            .then((text) => {
                if (readRequestRef.current !== requestId) {
                    return;
                }

                const result = parseBackupArchive(text);

                if (!result.ok) {
                    setClientError(result.error);
                    return;
                }

                setArchive(result.archive);
                setClientError(null);
            })
            .catch(() => {
                if (readRequestRef.current !== requestId) {
                    return;
                }

                setClientError(FILE_READ_ERROR);
            })
            .finally(() => {
                if (readRequestRef.current === requestId) {
                    setReading(false);
                }
            });
    }

    function handleAcknowledgedChange(checked: boolean) {
        setAcknowledged(checked);
        setErrors((previous) => removeError(previous, 'acknowledge'));
    }

    function handlePhraseChange(value: string) {
        setPhrase(value);
        setErrors((previous) => removeError(previous, 'phrase'));
    }

    function handleRestore(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!canRestore || archive === null || submittingRef.current) {
            return;
        }

        submittingRef.current = true;

        // The parsed archive is sent untouched so the backend validates the exact file contents.
        // Inertia's payload type only describes flat FormData-convertible objects, hence the cast.
        const payload = {
            backup: archive,
            acknowledge: true,
            phrase,
        } as unknown as Record<string, string | number | boolean | null>;

        router.post('/settings/backup/restore', payload, {
            preserveScroll: true,
            onStart: () => {
                setBusy(true);
                setErrors({});
            },
            onFinish: () => {
                submittingRef.current = false;
                setBusy(false);
            },
            onSuccess: () => {
                resetRestoreState();
            },
            onError: (raw) => {
                setErrors(normalizeRestoreErrors(raw));
            },
        });
    }

    return (
        <div className="flex flex-col gap-6">
            <section aria-label="Tentang backup workspace" className="card-surface relative overflow-hidden p-6">
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute -top-24 -right-16 h-56 w-56 rounded-full bg-primary/[0.07] blur-3xl"
                />

                <div className="relative flex flex-col gap-5">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div className="flex min-w-0 items-start gap-4">
                            <span
                                aria-hidden="true"
                                className="flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-gradient-to-b from-primary/10 to-primary/5 text-primary ring-1 ring-primary/10"
                            >
                                <ArchiveIcon className="h-6 w-6" />
                            </span>
                            <div className="min-w-0">
                                <h2 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                    Backup workspace
                                </h2>
                                <p className="mt-1.5 max-w-xl text-[15px] leading-relaxed text-muted">
                                    Unduh isi workspace sebagai satu file JSON, lalu pulihkan kembali dari file tersebut
                                    saat diperlukan.
                                </p>
                            </div>
                        </div>
                        <Badge tone={canManage ? 'success' : 'neutral'}>JSON · Skema {BACKUP_SCHEMA_VERSION}</Badge>
                    </div>

                    <div className="grid gap-3 md:grid-cols-2">
                        <div className="surface-inset flex flex-col gap-3 p-4">
                            <h3 className="text-[13px] leading-5 font-semibold text-ink">Termasuk dalam backup</h3>
                            <ul className="flex flex-col gap-2 text-[13px] leading-relaxed text-muted">
                                {INCLUDED_ITEMS.map((item) => (
                                    <li key={item} className="flex items-start gap-2.5">
                                        <CheckIcon className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                                        <span>{item}</span>
                                    </li>
                                ))}
                            </ul>
                        </div>

                        <div className="surface-inset flex flex-col gap-3 p-4">
                            <h3 className="text-[13px] leading-5 font-semibold text-ink">Tidak termasuk</h3>
                            <ul className="flex flex-col gap-2 text-[13px] leading-relaxed text-muted">
                                {EXCLUDED_ITEMS.map((item) => (
                                    <li key={item} className="flex items-start gap-3">
                                        <XIcon className="mt-0.5 h-4 w-4 shrink-0 text-muted" />
                                        <span>{item}</span>
                                    </li>
                                ))}
                            </ul>
                        </div>
                    </div>

                    <p
                        role="note"
                        className="relative rounded-2xl border border-amber-200/70 bg-amber-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-amber-900"
                    >
                        Memulihkan backup akan mengganti seluruh konten workspace saat ini dengan isi backup. Tindakan
                        ini tidak dapat dibatalkan.
                    </p>
                </div>
            </section>

            {!canManage ? (
                <section aria-label="Akses backup" className="card-surface flex items-start gap-3.5 p-6">
                    <span
                        aria-hidden="true"
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-black/[0.05] text-muted"
                    >
                        <LockIcon className="h-5 w-5" />
                    </span>
                    <div className="min-w-0">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Hanya baca
                        </h2>
                        <p role="note" className="mt-1 text-[13px] leading-relaxed text-muted">
                            Hanya Super Admin yang dapat mengekspor atau memulihkan backup workspace.
                        </p>
                    </div>
                </section>
            ) : (
                <>
                    <section aria-label="Unduh backup" className="card-surface flex flex-col gap-4 p-6">
                        <div className="flex flex-wrap items-start justify-between gap-4">
                            <div className="min-w-0 max-w-2xl">
                                <div className="flex flex-wrap items-center gap-2">
                                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                        Unduh backup
                                    </h2>
                                    <Badge tone="success">JSON</Badge>
                                </div>
                                <p className="mt-1 text-[13px] leading-relaxed text-muted">
                                    Simpan salinan isi workspace saat ini sebagai file JSON. File diunduh dengan nama{' '}
                                    <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink">
                                        nuralink-backup-*.json
                                    </code>{' '}
                                    dan dapat dipakai untuk memulihkan workspace kapan saja.
                                </p>
                            </div>
                            <div className="shrink-0">
                                <a href="/settings/backup/export" className={buttonClasses('primary', 'md')}>
                                    <DownloadIcon className="h-4 w-4" />
                                    Unduh backup JSON
                                </a>
                            </div>
                        </div>

                        <p className="surface-inset px-3.5 py-2.5 text-xs leading-relaxed text-muted">
                            File backup memuat isi workspace secara utuh. Simpan di lokasi yang aman karena siapa pun
                            yang memegang file tersebut dapat membaca datanya.
                        </p>
                    </section>

                    <section
                        aria-label="Pulihkan backup"
                        aria-busy={busy}
                        className="card-surface flex flex-col gap-5 p-6"
                    >
                        <div className="flex min-w-0 items-start gap-4">
                            <span
                                aria-hidden="true"
                                className="flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-rose-50 text-rose-700 ring-1 ring-rose-200/70"
                            >
                                <RestoreIcon className="h-5 w-5" />
                            </span>
                            <div className="min-w-0">
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Pulihkan backup
                                </h2>
                                <p className="mt-1 max-w-2xl text-[13px] leading-relaxed text-muted">
                                    Pilih file backup JSON hasil Unduh backup (maksimal 5 MB), periksa pratinjaunya,
                                    lalu konfirmasi untuk mengganti konten workspace saat ini.
                                </p>
                            </div>
                        </div>

                        <div role="group" aria-labelledby="backup-restore-file-label" className="flex flex-col gap-1.5">
                            <span id="backup-restore-file-label" className="field-label">
                                File backup
                            </span>
                            <div className="relative">
                                <input
                                    ref={fileInputRef}
                                    id="backup-restore-file"
                                    type="file"
                                    accept=".json,application/json"
                                    onChange={handleFileChange}
                                    disabled={controlsDisabled}
                                    aria-label="Pilih file backup JSON"
                                    aria-describedby="backup-restore-file-hint"
                                    className="peer sr-only"
                                />
                                <label
                                    htmlFor="backup-restore-file"
                                    className={`flex flex-col items-start gap-3 rounded-2xl border border-dashed border-black/10 bg-black/[0.02] p-4 transition-colors duration-200 sm:flex-row sm:items-center sm:gap-4 peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-focus ${
                                        controlsDisabled
                                            ? 'cursor-not-allowed opacity-60'
                                            : 'cursor-pointer hover:border-primary/25 hover:bg-primary/[0.03]'
                                    }`}
                                >
                                    <span
                                        aria-hidden="true"
                                        className="flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-white text-primary shadow-[0_1px_2px_rgba(0,0,0,0.04)] ring-1 ring-black/5"
                                    >
                                        <UploadIcon className="h-5 w-5" />
                                    </span>
                                    <span className="min-w-0 flex-1">
                                        <span className="block text-[15px] leading-snug font-semibold text-ink">
                                            {reading
                                                ? 'Membaca file backup…'
                                                : selectedFile
                                                  ? 'Ganti file backup'
                                                  : 'Pilih file backup JSON'}
                                        </span>
                                        <span
                                            id="backup-restore-file-hint"
                                            className="mt-0.5 block text-xs leading-relaxed text-muted"
                                        >
                                            Format <span className="font-mono text-[11px]">.json</span> dari fitur Unduh
                                            backup, maksimal 5 MB.
                                        </span>
                                    </span>
                                    <span
                                        aria-hidden="true"
                                        className={buttonClasses('secondary', 'sm', 'pointer-events-none')}
                                    >
                                        {reading ? 'Membaca…' : selectedFile ? 'Ganti file' : 'Pilih file'}
                                    </span>
                                </label>
                            </div>
                        </div>

                        {clientError ? (
                            <p
                                role="alert"
                                className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed break-words text-rose-800"
                            >
                                {clientError}
                            </p>
                        ) : null}

                        {selectedFile ? (
                            <div className="surface-inset flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-3.5 py-3 text-[13px]">
                                <div className="flex min-w-0 items-center gap-2">
                                    <FileIcon className="h-4 w-4 shrink-0 text-muted" />
                                    <span className="sr-only">File dipilih:</span>
                                    <span className="truncate font-medium text-ink" title={selectedFile.name}>
                                        {selectedFile.name}
                                    </span>
                                </div>
                                <span className="shrink-0 text-xs text-muted tabular-nums">
                                    {formatFileSize(selectedFile.size)}
                                </span>
                            </div>
                        ) : null}

                        {archive ? (
                            <div className="surface-inset flex flex-col gap-4 p-4 sm:p-5">
                                <div className="flex flex-wrap items-start justify-between gap-3">
                                    <div className="min-w-0">
                                        <p className="text-xs font-medium text-muted">Pratinjau backup</p>
                                        <h3 className="mt-1 font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                            {archive.workspace_name.trim() || '—'}
                                        </h3>
                                        <p className="mt-1 text-xs leading-relaxed text-muted">
                                            Diekspor{' '}
                                            <time
                                                dateTime={archive.exported_at}
                                                title={archive.exported_at}
                                                className="font-medium text-ink/80"
                                            >
                                                {exportedAt}
                                            </time>
                                        </p>
                                    </div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Badge tone="info">Skema v{archive.schema_version}</Badge>
                                    </div>
                                </div>

                                <dl className="grid grid-cols-2 gap-3 lg:grid-cols-4">
                                    {COUNT_ITEMS.map((item) => (
                                        <div
                                            key={item.key}
                                            className="flex min-w-0 flex-col gap-1.5 rounded-2xl border border-black/5 bg-white px-4 py-3"
                                        >
                                            <dt className="text-xs leading-snug font-medium text-muted">
                                                {item.label}
                                            </dt>
                                            <dd className="font-display text-[22px] leading-none font-semibold tracking-[-0.02em] text-ink tabular-nums">
                                                {formatCount(archive.summary.counts[item.key])}
                                            </dd>
                                        </div>
                                    ))}
                                </dl>
                            </div>
                        ) : !selectedFile ? (
                            <EmptyState
                                title="Belum ada file backup dipilih"
                                description="Pilih file JSON hasil Unduh backup untuk melihat pratinjau workspace dan jumlah data sebelum memulihkan."
                            />
                        ) : null}

                        <p
                            role="note"
                            className="flex items-start gap-2.5 rounded-2xl border border-amber-200/70 bg-amber-50 px-3.5 py-3 text-[13px] leading-relaxed text-amber-900"
                        >
                            <AlertIcon className="mt-0.5 h-4 w-4 shrink-0" />
                            <span>
                                Memulihkan backup akan mengganti seluruh konten workspace saat ini dengan isi backup.
                                Pengguna, role, token API, audit, file library, dan workspace lain tidak tersentuh.
                                Tindakan ini tidak dapat dibatalkan.
                            </span>
                        </p>

                        <form
                            onSubmit={handleRestore}
                            noValidate
                            aria-busy={busy}
                            className="flex flex-col gap-4 border-t border-black/5 pt-5"
                        >
                            <div className="flex flex-col gap-1.5">
                                <label
                                    htmlFor="backup-restore-acknowledge"
                                    className={`flex items-start gap-3 rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-3 text-[13px] leading-relaxed text-ink transition-colors ${
                                        controlsDisabled
                                            ? 'cursor-not-allowed opacity-60'
                                            : 'cursor-pointer hover:bg-black/[0.035]'
                                    }`}
                                >
                                    <input
                                        id="backup-restore-acknowledge"
                                        type="checkbox"
                                        checked={acknowledged}
                                        onChange={(event) => handleAcknowledgedChange(event.target.checked)}
                                        disabled={controlsDisabled}
                                        aria-invalid={errors.acknowledge ? true : undefined}
                                        aria-describedby={
                                            errors.acknowledge ? 'backup-restore-acknowledge-error' : undefined
                                        }
                                        className="mt-0.5 h-4 w-4 shrink-0 accent-rose-600 disabled:cursor-not-allowed"
                                    />
                                    <span>Saya mengerti konten workspace saat ini akan diganti</span>
                                </label>
                                {errors.acknowledge ? (
                                    <p
                                        id="backup-restore-acknowledge-error"
                                        role="alert"
                                        className="text-[13px] leading-snug text-rose-700"
                                    >
                                        {errors.acknowledge}
                                    </p>
                                ) : null}
                            </div>

                            <div className="flex flex-col gap-1.5">
                                <label htmlFor="backup-restore-phrase" className="field-label">
                                    Ketik RESTORE WORKSPACE untuk konfirmasi
                                </label>
                                <input
                                    id="backup-restore-phrase"
                                    type="text"
                                    value={phrase}
                                    onChange={(event) => handlePhraseChange(event.target.value)}
                                    placeholder={RESTORE_PHRASE}
                                    autoComplete="off"
                                    autoCapitalize="off"
                                    autoCorrect="off"
                                    spellCheck={false}
                                    disabled={controlsDisabled}
                                    aria-invalid={errors.phrase ? true : undefined}
                                    aria-describedby={
                                        errors.phrase ? 'backup-restore-phrase-error' : 'backup-restore-phrase-hint'
                                    }
                                    className="input-field h-11 font-mono text-[14px] tracking-wide"
                                />
                                {errors.phrase ? (
                                    <p
                                        id="backup-restore-phrase-error"
                                        role="alert"
                                        className="text-[13px] leading-snug text-rose-700"
                                    >
                                        {errors.phrase}
                                    </p>
                                ) : (
                                    <p id="backup-restore-phrase-hint" className="text-xs leading-relaxed text-muted">
                                        {phrase !== '' && !phraseMatches ? (
                                            <span className="font-medium text-amber-800">
                                                Frasa belum cocok. Ketik persis{' '}
                                                <span className="font-mono text-[11px]">{RESTORE_PHRASE}</span> — huruf
                                                kapital semua, satu spasi, tanpa spasi tambahan.
                                            </span>
                                        ) : (
                                            <>
                                                Harus sama persis: huruf kapital semua, satu spasi, tanpa spasi tambahan
                                                di awal atau akhir.{' '}
                                                <span className="font-mono text-[11px] text-ink/70">
                                                    {RESTORE_PHRASE}
                                                </span>
                                            </>
                                        )}
                                    </p>
                                )}
                            </div>

                            {errors.backup ? (
                                <p
                                    role="alert"
                                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed break-words text-rose-800"
                                >
                                    {errors.backup}
                                </p>
                            ) : null}

                            {errors.general ? (
                                <p
                                    role="alert"
                                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                                >
                                    {errors.general}
                                </p>
                            ) : null}

                            <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
                                <Button
                                    type="submit"
                                    variant="danger"
                                    disabled={!canRestore}
                                    aria-busy={busy}
                                    aria-describedby="backup-restore-action-hint"
                                >
                                    <RestoreIcon className="h-4 w-4" />
                                    {busy ? 'Memulihkan…' : 'Pulihkan backup'}
                                </Button>
                                <p id="backup-restore-action-hint" className="text-xs leading-relaxed text-muted">
                                    {actionHint}
                                </p>
                            </div>
                        </form>
                    </section>
                </>
            )}
        </div>
    );
}

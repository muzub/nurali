import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';

import {
    fetchLibraryAsset,
    fetchLibraryShares,
    libraryRequestErrorMessage,
    replaceLibraryShares,
    updateLibraryAsset,
} from '../../lib/library';
import { formatBytes } from '../../lib/reportExport';
import type {
    LibraryAsset,
    LibraryAssetShare,
    LibraryShareAccessLevel,
    LibraryShareInput,
    LibrarySharePrincipalType,
    LibraryShareTarget,
    LibraryShareTargets,
    LibraryVisibility,
    UpdateLibraryAssetRequest,
} from '../../types';
import ToggleField from '../links/ToggleField';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';

const FOCUSABLE_SELECTOR =
    'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';

const VISIBILITY_OPTIONS: ReadonlyArray<{ value: LibraryVisibility; label: string; description: string }> = [
    { value: 'private', label: 'Pribadi', description: 'Hanya pengelola dan penerima berbagi eksplisit.' },
    { value: 'shared_users', label: 'Pengguna terpilih', description: 'Hanya penerima daftar berbagi di bawah.' },
    { value: 'project', label: 'Proyek', description: 'Anggota proyek yang ditugaskan dapat menggunakan file.' },
    { value: 'workspace', label: 'Workspace', description: 'Semua anggota workspace dapat menggunakan file.' },
    { value: 'public_link', label: 'Tautan publik', description: 'Dapat dibuka lewat tautan /f/{slug}.' },
];

const PRINCIPAL_TYPE_OPTIONS: ReadonlyArray<{ value: LibrarySharePrincipalType; label: string }> = [
    { value: 'user', label: 'Pengguna' },
    { value: 'role', label: 'Peran' },
    { value: 'project', label: 'Proyek' },
];

const ACCESS_LEVEL_OPTIONS: ReadonlyArray<{ value: LibraryShareAccessLevel; label: string }> = [
    { value: 'view', label: 'Lihat' },
    { value: 'use', label: 'Gunakan' },
    { value: 'edit', label: 'Ubah & bagikan' },
];

const EMPTY_TARGETS: LibraryShareTargets = { users: [], roles: [], projects: [] };

interface LibrarySharePanelProps {
    asset: LibraryAsset;
    targets?: LibraryShareTargets;
    onClose: () => void;
    onAssetUpdated: (asset: LibraryAsset) => void;
    onRefreshAssets: () => void;
}

interface ShareDraft {
    key: string;
    id?: string;
    principal_type: LibrarySharePrincipalType;
    principal_id: string;
    access_level: LibraryShareAccessLevel;
    expires_at: string;
    granted_by_name?: string | null;
}

function padTwo(value: number): string {
    return String(value).padStart(2, '0');
}

function toLocalDateTimeInput(value: string | null | undefined): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '';
    }

    const date = new Date(value);

    if (Number.isNaN(date.getTime())) {
        return '';
    }

    return `${date.getFullYear()}-${padTwo(date.getMonth() + 1)}-${padTwo(date.getDate())}T${padTwo(date.getHours())}:${padTwo(date.getMinutes())}`;
}

function localDateTimeToIso(value: string): string | null {
    const trimmed = value.trim();

    if (trimmed === '') {
        return null;
    }

    const date = new Date(trimmed);

    if (Number.isNaN(date.getTime())) {
        return null;
    }

    return date.toISOString();
}

function asPrincipalType(value: string): LibrarySharePrincipalType {
    return value === 'role' || value === 'project' ? value : 'user';
}

function asAccessLevel(value: string): LibraryShareAccessLevel {
    return value === 'use' || value === 'edit' ? value : 'view';
}

function asVisibility(value: string): LibraryVisibility {
    switch (value) {
        case 'shared_users':
        case 'project':
        case 'workspace':
        case 'public_link':
            return value;
        default:
            return 'private';
    }
}

function principalTypeLabel(value: string): string {
    return PRINCIPAL_TYPE_OPTIONS.find((option) => option.value === value)?.label ?? 'Principal';
}

function visibilityLabel(value: string): string {
    return VISIBILITY_OPTIONS.find((option) => option.value === value)?.label ?? value;
}

function visibilityTone(value: string): 'neutral' | 'info' | 'warning' | 'success' | 'primary' {
    switch (value) {
        case 'public_link':
            return 'primary';
        case 'workspace':
            return 'success';
        case 'project':
            return 'info';
        case 'shared_users':
            return 'warning';
        default:
            return 'neutral';
    }
}

function targetOptionsFor(targets: LibraryShareTargets, type: LibrarySharePrincipalType): LibraryShareTarget[] {
    if (type === 'role') {
        return targets.roles;
    }

    if (type === 'project') {
        return targets.projects;
    }

    return targets.users;
}

function resolvePrincipalLabel(targets: LibraryShareTargets, type: string, id: string): string {
    const options = targetOptionsFor(targets, asPrincipalType(type));
    const match = options.find((option) => option.id === id);

    if (match) {
        return match.label;
    }

    return id;
}

function draftFromShare(share: LibraryAssetShare): ShareDraft {
    return {
        key: share.id,
        id: share.id,
        principal_type: asPrincipalType(share.principal_type),
        principal_id: share.principal_id,
        access_level: asAccessLevel(share.access_level),
        expires_at: toLocalDateTimeInput(share.expires_at),
        granted_by_name: share.granted_by_name ?? null,
    };
}

export default function LibrarySharePanel({
    asset,
    targets = EMPTY_TARGETS,
    onClose,
    onAssetUpdated,
    onRefreshAssets,
}: LibrarySharePanelProps) {
    const titleId = useId();
    const descriptionId = useId();
    const dialogRef = useRef<HTMLDivElement>(null);
    const previousFocusRef = useRef<HTMLElement | null>(null);
    const draftSequence = useRef(0);

    const [revision, setRevision] = useState(asset.revision);
    const [title, setTitle] = useState(asset.name);
    const [description, setDescription] = useState(asset.description ?? '');
    const [altText, setAltText] = useState(asset.alt_text ?? '');
    const [folder, setFolder] = useState(asset.folder ?? '');
    const [tagsText, setTagsText] = useState((asset.tags ?? []).join(', '));
    const [visibility, setVisibility] = useState<LibraryVisibility>(asVisibility(asset.visibility));
    const [allowDownload, setAllowDownload] = useState(asset.allow_download ?? true);
    const [slug, setSlug] = useState(asset.slug ?? '');
    const [password, setPassword] = useState('');
    const [clearPassword, setClearPassword] = useState(false);
    const [expiresAt, setExpiresAt] = useState(toLocalDateTimeInput(asset.expires_at));
    const [maxDownloads, setMaxDownloads] = useState(
        typeof asset.max_downloads === 'number' ? String(asset.max_downloads) : '',
    );

    const [metadataBusy, setMetadataBusy] = useState(false);
    const [metadataError, setMetadataError] = useState<string | null>(null);
    const [metadataSuccess, setMetadataSuccess] = useState<string | null>(null);

    const [shareDrafts, setShareDrafts] = useState<ShareDraft[]>([]);
    const [sharesLoading, setSharesLoading] = useState(true);
    const [sharesError, setSharesError] = useState<string | null>(null);
    const [sharesSuccess, setSharesSuccess] = useState<string | null>(null);
    const [sharesBusy, setSharesBusy] = useState(false);

    const [addType, setAddType] = useState<LibrarySharePrincipalType>('user');
    const [addPrincipalId, setAddPrincipalId] = useState('');
    const [addAccessLevel, setAddAccessLevel] = useState<LibraryShareAccessLevel>('view');
    const [addExpiresAt, setAddExpiresAt] = useState('');

    useEffect(() => {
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
    }, []);

    useEffect(() => {
        setRevision(asset.revision);
    }, [asset.revision]);

    useEffect(() => {
        let cancelled = false;
        setSharesLoading(true);
        setSharesError(null);

        fetchLibraryShares(asset.id)
            .then((result) => {
                if (!cancelled) {
                    setShareDrafts(result.shares.map(draftFromShare));
                }
            })
            .catch((error: unknown) => {
                if (!cancelled) {
                    setSharesError(libraryRequestErrorMessage(error, 'Gagal memuat daftar berbagi.'));
                }
            })
            .finally(() => {
                if (!cancelled) {
                    setSharesLoading(false);
                }
            });

        return () => {
            cancelled = true;
        };
    }, [asset.id]);

    const busy = metadataBusy || sharesBusy;

    function requestClose() {
        if (busy) {
            return;
        }

        onClose();
    }

    function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (event.key === 'Escape') {
            event.preventDefault();
            requestClose();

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

    async function handleMetadataSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (metadataBusy) {
            return;
        }

        setMetadataError(null);
        setMetadataSuccess(null);

        const trimmedTitle = title.trim();

        if (trimmedTitle === '') {
            setMetadataError('Judul file wajib diisi.');
            return;
        }

        const trimmedSlug = slug.trim();

        if (trimmedSlug !== '' && !/^[a-z0-9-]{1,120}$/.test(trimmedSlug)) {
            setMetadataError('Slug harus 1–120 karakter huruf kecil, angka, atau tanda hubung.');
            return;
        }

        const trimmedMax = maxDownloads.trim();
        let maxDownloadsValue: number | null = null;

        if (trimmedMax !== '') {
            if (!/^\d+$/.test(trimmedMax)) {
                setMetadataError('Batas unduhan harus bilangan bulat nol atau lebih.');
                return;
            }

            maxDownloadsValue = Number(trimmedMax);

            if (!Number.isSafeInteger(maxDownloadsValue)) {
                setMetadataError('Batas unduhan terlalu besar.');
                return;
            }
        }

        let expiresAtValue: string | null = null;

        if (expiresAt.trim() !== '') {
            expiresAtValue = localDateTimeToIso(expiresAt);

            if (expiresAtValue === null) {
                setMetadataError('Tanggal kedaluwarsa tidak valid.');
                return;
            }
        }

        const payload: UpdateLibraryAssetRequest = {
            expected_revision: revision,
            title: trimmedTitle,
            description: description.trim(),
            alt_text: altText.trim(),
            folder: folder.trim(),
            tags: tagsText
                .split(',')
                .map((tag) => tag.trim())
                .filter((tag) => tag !== ''),
            visibility,
            allow_download: allowDownload,
            slug: trimmedSlug,
            expires_at: expiresAtValue,
            max_downloads: maxDownloadsValue,
        };

        if (clearPassword) {
            payload.password = '';
        } else if (password.trim() !== '') {
            payload.password = password.trim();
        }

        setMetadataBusy(true);

        try {
            const updated = await updateLibraryAsset(asset.id, payload);
            setRevision(updated.revision);
            setSlug(updated.slug ?? '');
            setPassword('');
            setClearPassword(false);
            setMetadataSuccess('Pengaturan file disimpan.');
            onAssetUpdated(updated);
        } catch (error: unknown) {
            setMetadataError(libraryRequestErrorMessage(error, 'Gagal menyimpan pengaturan file.'));
        } finally {
            setMetadataBusy(false);
        }
    }

    function handleAddShare() {
        setSharesError(null);
        setSharesSuccess(null);

        const trimmedId = addPrincipalId.trim();

        if (trimmedId === '') {
            setSharesError('Pilih atau isi principal yang akan diberi akses.');
            return;
        }

        if (shareDrafts.some((draft) => draft.principal_type === addType && draft.principal_id === trimmedId)) {
            setSharesError('Principal tersebut sudah ada dalam daftar berbagi.');
            return;
        }

        draftSequence.current += 1;
        setShareDrafts((current) => [
            ...current,
            {
                key: `new-${draftSequence.current}`,
                principal_type: addType,
                principal_id: trimmedId,
                access_level: addAccessLevel,
                expires_at: addExpiresAt,
            },
        ]);
        setAddPrincipalId('');
        setAddExpiresAt('');
    }

    function handleRemoveDraft(key: string) {
        setSharesError(null);
        setSharesSuccess(null);
        setShareDrafts((current) => current.filter((draft) => draft.key !== key));
    }

    function handleShareDraftChange(key: string, patch: Partial<ShareDraft>) {
        setSharesSuccess(null);
        setShareDrafts((current) => current.map((draft) => (draft.key === key ? { ...draft, ...patch } : draft)));
    }

    async function handleSharesSave() {
        if (sharesBusy) {
            return;
        }

        setSharesError(null);
        setSharesSuccess(null);

        const inputs: LibraryShareInput[] = [];

        for (const draft of shareDrafts) {
            const expiresIso = localDateTimeToIso(draft.expires_at);

            if (draft.expires_at.trim() !== '' && expiresIso === null) {
                setSharesError('Tanggal kedaluwarsa berbagi tidak valid.');
                return;
            }

            inputs.push({
                ...(draft.id ? { id: draft.id } : {}),
                principal_type: draft.principal_type,
                principal_id: draft.principal_id.trim(),
                access_level: draft.access_level,
                expires_at: expiresIso,
            });
        }

        setSharesBusy(true);

        try {
            const result = await replaceLibraryShares(asset.id, inputs);
            setShareDrafts(result.shares.map(draftFromShare));
            setRevision((current) => current + 1);
            setSharesSuccess('Daftar berbagi disimpan.');
            onRefreshAssets();

            try {
                const fresh = await fetchLibraryAsset(asset.id);
                setRevision(fresh.revision);
                onAssetUpdated(fresh);
            } catch {
                // The share save already succeeded; the parent reload will refresh revision shortly.
            }
        } catch (error: unknown) {
            setSharesError(libraryRequestErrorMessage(error, 'Gagal menyimpan daftar berbagi.'));
        } finally {
            setSharesBusy(false);
        }
    }

    const addOptions = targetOptionsFor(targets, addType);
    const publicUrl = visibility === 'public_link' && slug.trim() !== '' ? `/f/${slug.trim()}` : '';
    const selectedVisibility = VISIBILITY_OPTIONS.find((option) => option.value === visibility);
    const selectedMaxDownloads = typeof asset.max_downloads === 'number' ? asset.max_downloads : null;

    return (
        <div
            className="ui-overlay animate-fade-in fixed inset-0 z-50 flex items-end justify-center p-0 sm:items-center sm:p-4"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) {
                    requestClose();
                }
            }}
        >
            <div
                ref={dialogRef}
                role="dialog"
                aria-modal="true"
                aria-labelledby={titleId}
                aria-describedby={descriptionId}
                aria-busy={busy || undefined}
                tabIndex={-1}
                onKeyDown={handleKeyDown}
                className="ui-dialog animate-scale-in relative flex max-h-[92vh] w-full max-w-3xl flex-col gap-5 overflow-y-auto rounded-t-[var(--r-xl)] p-5 outline-none sm:rounded-[var(--r-xl)] sm:p-7"
            >
                <button
                    type="button"
                    onClick={requestClose}
                    disabled={busy}
                    aria-label="Tutup panel berbagi"
                    className="absolute top-4 right-4 inline-flex h-8 w-8 items-center justify-center rounded-[var(--r-sm)] text-muted transition-colors duration-150 hover:bg-[var(--surface-2)] hover:text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--primary)] disabled:pointer-events-none disabled:opacity-50"
                >
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.8"
                        strokeLinecap="round"
                        className="h-4 w-4"
                        aria-hidden="true"
                    >
                        <path d="m6 6 12 12M18 6 6 18" />
                    </svg>
                </button>

                <div className="flex flex-col gap-2 pr-8">
                    <div className="flex flex-wrap items-center gap-2">
                        <Badge tone={visibilityTone(visibility)}>{visibilityLabel(visibility)}</Badge>
                        {asset.password_set ? <Badge tone="warning">Berpassword</Badge> : null}
                        <span className="font-mono text-xs text-muted">rev {revision}</span>
                    </div>
                    <h2 id={titleId} className="font-display text-xl text-ink">
                        Bagikan &amp; atur file
                    </h2>
                    <p id={descriptionId} className="text-sm leading-relaxed text-muted">
                        Atur metadata, tautan publik, dan daftar penerima akses untuk{' '}
                        <span className="font-medium break-all text-ink">{asset.original_name || asset.name}</span>.
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-x-4 gap-y-1 surface-inset px-4 py-3 text-xs text-muted">
                    <span>{formatBytes(asset.size_bytes)}</span>
                    <span className="break-all font-mono">{asset.mime_type}</span>
                    <span>
                        {asset.view_count} dilihat · {asset.download_count} diunduh
                    </span>
                    {selectedMaxDownloads !== null ? <span>Batas unduhan {selectedMaxDownloads}</span> : null}
                </div>

                <form onSubmit={handleMetadataSubmit} noValidate className="flex flex-col gap-4">
                    <div>
                        <h3 className="font-display text-base font-semibold text-ink">Metadata &amp; tautan publik</h3>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted">
                            Perubahan disimpan dengan revisi {revision}. Jika file berubah di tempat lain, muat ulang
                            halaman sebelum menyimpan lagi.
                        </p>
                    </div>

                    <div className="grid gap-4 sm:grid-cols-2">
                        <TextField
                            id="library-share-title"
                            label="Judul"
                            value={title}
                            onChange={(event) => {
                                setTitle(event.target.value);
                                setMetadataError(null);
                                setMetadataSuccess(null);
                            }}
                            maxLength={255}
                            disabled={metadataBusy}
                        />
                        <TextField
                            id="library-share-folder"
                            label="Folder"
                            value={folder}
                            onChange={(event) => setFolder(event.target.value)}
                            placeholder="Contoh: laporan/2026"
                            maxLength={255}
                            disabled={metadataBusy}
                        />
                    </div>

                    <TextareaField
                        id="library-share-description"
                        label="Deskripsi"
                        value={description}
                        onChange={(event) => setDescription(event.target.value)}
                        rows={2}
                        placeholder="Keterangan singkat isi file"
                        disabled={metadataBusy}
                    />

                    <div className="grid gap-4 sm:grid-cols-2">
                        <TextField
                            id="library-share-alt-text"
                            label="Teks alternatif gambar"
                            value={altText}
                            onChange={(event) => setAltText(event.target.value)}
                            placeholder="Untuk aksesibilitas gambar"
                            maxLength={500}
                            disabled={metadataBusy}
                        />
                        <TextField
                            id="library-share-tags"
                            label="Tag"
                            value={tagsText}
                            onChange={(event) => setTagsText(event.target.value)}
                            placeholder="Pisahkan dengan koma"
                            disabled={metadataBusy}
                        />
                    </div>

                    <div className="grid gap-4 sm:grid-cols-2">
                        <FieldShell
                            id="library-share-visibility"
                            label="Visibilitas"
                            hint={selectedVisibility?.description}
                        >
                            <select
                                id="library-share-visibility"
                                value={visibility}
                                onChange={(event) => {
                                    setVisibility(asVisibility(event.target.value));
                                    setMetadataError(null);
                                    setMetadataSuccess(null);
                                }}
                                disabled={metadataBusy}
                                className="select-field h-11"
                            >
                                {VISIBILITY_OPTIONS.map((option) => (
                                    <option key={option.value} value={option.value}>
                                        {option.label}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>

                        <TextField
                            id="library-share-slug"
                            label="Slug tautan publik"
                            value={slug}
                            onChange={(event) => {
                                setSlug(event.target.value);
                                setMetadataError(null);
                                setMetadataSuccess(null);
                            }}
                            placeholder="contoh: laporan-qa-2026"
                            maxLength={120}
                            hint="Huruf kecil, angka, dan tanda hubung. Kosongkan agar dibuat dari judul saat visibilitas tautan publik."
                            disabled={metadataBusy}
                            className="font-mono"
                        />
                    </div>

                    {visibility === 'public_link' ? (
                        <div className="flex flex-wrap items-center justify-between gap-3 surface-inset px-4 py-3">
                            <div className="min-w-0">
                                <p className="text-xs font-medium text-muted">URL publik</p>
                                {publicUrl !== '' ? (
                                    <a
                                        href={publicUrl}
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        className="mt-1 block font-mono text-sm break-all text-primary underline decoration-primary/40 underline-offset-4 hover:text-primary-hover"
                                    >
                                        {publicUrl}
                                    </a>
                                ) : (
                                    <p className="mt-1 text-sm text-muted">
                                        Slug akan dibuat otomatis dari judul saat disimpan.
                                    </p>
                                )}
                            </div>
                            {publicUrl !== '' ? (
                                <a
                                    href={publicUrl}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    className="btn btn-secondary btn-sm"
                                >
                                    Buka tautan
                                </a>
                            ) : null}
                        </div>
                    ) : null}

                    <ToggleField
                        id="library-share-allow-download"
                        label="Izinkan unduhan"
                        description="Saat nonaktif, pengunjung tautan publik hanya dapat melihat pratinjau."
                        checked={allowDownload}
                        onChange={(checked) => {
                            setAllowDownload(checked);
                            setMetadataSuccess(null);
                        }}
                        disabled={metadataBusy}
                    />

                    <div className="grid gap-4 sm:grid-cols-2">
                        <TextField
                            id="library-share-password"
                            label="Password tautan publik"
                            type="password"
                            value={password}
                            onChange={(event) => {
                                setPassword(event.target.value);
                                setMetadataError(null);
                                setMetadataSuccess(null);
                            }}
                            placeholder={asset.password_set ? 'Kosongkan jika tidak diubah' : 'Opsional'}
                            autoComplete="new-password"
                            disabled={metadataBusy || clearPassword}
                            hint={
                                asset.password_set
                                    ? 'Password lama tidak ditampilkan. Isi password baru untuk menggantinya.'
                                    : 'Pengunjung harus memasukkan password sebelum membuka file.'
                            }
                        />

                        <div className="flex flex-col gap-3">
                            <TextField
                                id="library-share-expires-at"
                                label="Kedaluwarsa"
                                type="datetime-local"
                                value={expiresAt}
                                onChange={(event) => {
                                    setExpiresAt(event.target.value);
                                    setMetadataSuccess(null);
                                }}
                                hint="Kosongkan jika tautan tidak kedaluwarsa."
                                disabled={metadataBusy}
                            />
                            {asset.password_set ? (
                                <label className="flex items-start gap-2 text-xs leading-relaxed text-muted">
                                    <input
                                        type="checkbox"
                                        checked={clearPassword}
                                        onChange={(event) => {
                                            setClearPassword(event.target.checked);
                                            setMetadataError(null);
                                            setMetadataSuccess(null);
                                        }}
                                        disabled={metadataBusy}
                                        className="mt-0.5 h-4 w-4 accent-[var(--primary)]"
                                    />
                                    <span>Hapus password saat menyimpan</span>
                                </label>
                            ) : null}
                        </div>
                    </div>

                    <TextField
                        id="library-share-max-downloads"
                        label="Batas unduhan"
                        type="number"
                        min={0}
                        step={1}
                        value={maxDownloads}
                        onChange={(event) => {
                            setMaxDownloads(event.target.value);
                            setMetadataError(null);
                            setMetadataSuccess(null);
                        }}
                        placeholder="Tanpa batas"
                        hint={`Kosongkan untuk tanpa batas. Jumlah unduhan saat ini: ${asset.download_count}.`}
                        disabled={metadataBusy}
                    />

                    {metadataError ? (
                        <p role="alert" className="alert alert-danger">
                            {metadataError}
                        </p>
                    ) : null}
                    {metadataSuccess ? (
                        <p role="status" className="alert alert-success">
                            {metadataSuccess}
                        </p>
                    ) : null}

                    <div className="flex flex-wrap items-center justify-end gap-2 border-t border-[var(--border)] pt-4">
                        <Button type="button" variant="secondary" onClick={requestClose} disabled={busy}>
                            Tutup
                        </Button>
                        <Button type="submit" disabled={metadataBusy} aria-busy={metadataBusy || undefined}>
                            {metadataBusy ? 'Menyimpan…' : 'Simpan pengaturan'}
                        </Button>
                    </div>
                </form>

                <section
                    aria-labelledby="library-shares-heading"
                    className="flex flex-col gap-4 border-t border-[var(--border)] pt-5"
                >
                    <div>
                        <h3 id="library-shares-heading" className="font-display text-base font-semibold text-ink">
                            Berbagi dengan pengguna, peran, atau proyek
                        </h3>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted">
                            Penerima daftar berbagi bisa melihat file. Tingkat akses lebih tinggi mencakup akses di
                            bawahnya; izin ubah juga mengizinkan pengelolaan berbagi.
                        </p>
                    </div>

                    {sharesLoading ? (
                        <p role="status" className="text-sm text-muted">
                            Memuat daftar berbagi…
                        </p>
                    ) : (
                        <>
                            {shareDrafts.length === 0 ? (
                                <p className="surface-inset border-dashed px-4 py-5 text-center text-sm text-muted">
                                    Belum ada penerima berbagi untuk file ini.
                                </p>
                            ) : (
                                <ul className="flex flex-col gap-2">
                                    {shareDrafts.map((draft) => {
                                        const options = targetOptionsFor(targets, draft.principal_type);
                                        return (
                                            <li
                                                key={draft.key}
                                                className="flex flex-col gap-3 surface-inset p-3.5 sm:flex-row sm:items-end"
                                            >
                                                <div className="min-w-0 flex-1">
                                                    <p className="text-xs font-medium text-muted">
                                                        {principalTypeLabel(draft.principal_type)}
                                                    </p>
                                                    <p className="mt-0.5 text-sm font-medium break-all text-ink">
                                                        {resolvePrincipalLabel(
                                                            targets,
                                                            draft.principal_type,
                                                            draft.principal_id,
                                                        )}
                                                    </p>
                                                    <p className="mt-0.5 font-mono text-xs break-all text-muted">
                                                        {draft.principal_id}
                                                    </p>
                                                    {draft.granted_by_name ? (
                                                        <p className="mt-1 text-[11px] text-muted">
                                                            Dibagikan oleh {draft.granted_by_name}
                                                        </p>
                                                    ) : null}
                                                    {options.length > 0 ? null : (
                                                        <p className="mt-1 text-[11px] text-muted">
                                                            ID utama (UUID untuk pengguna/proyek, ID peran untuk peran).
                                                        </p>
                                                    )}
                                                </div>

                                                <div className="grid w-full gap-2 sm:w-auto sm:grid-cols-2">
                                                    <FieldShell id={`library-share-level-${draft.key}`} label="Akses">
                                                        <select
                                                            id={`library-share-level-${draft.key}`}
                                                            value={draft.access_level}
                                                            onChange={(event) =>
                                                                handleShareDraftChange(draft.key, {
                                                                    access_level: asAccessLevel(event.target.value),
                                                                })
                                                            }
                                                            disabled={sharesBusy}
                                                            className="select-field h-10"
                                                        >
                                                            {ACCESS_LEVEL_OPTIONS.map((option) => (
                                                                <option key={option.value} value={option.value}>
                                                                    {option.label}
                                                                </option>
                                                            ))}
                                                        </select>
                                                    </FieldShell>
                                                    <FieldShell
                                                        id={`library-share-expiry-${draft.key}`}
                                                        label="Kedaluwarsa"
                                                    >
                                                        <input
                                                            id={`library-share-expiry-${draft.key}`}
                                                            type="datetime-local"
                                                            value={draft.expires_at}
                                                            onChange={(event) =>
                                                                handleShareDraftChange(draft.key, {
                                                                    expires_at: event.target.value,
                                                                })
                                                            }
                                                            disabled={sharesBusy}
                                                            className="input-field h-10"
                                                        />
                                                    </FieldShell>
                                                </div>

                                                <Button
                                                    type="button"
                                                    variant="ghost"
                                                    size="sm"
                                                    onClick={() => handleRemoveDraft(draft.key)}
                                                    disabled={sharesBusy}
                                                    aria-label={`Hapus akses ${resolvePrincipalLabel(
                                                        targets,
                                                        draft.principal_type,
                                                        draft.principal_id,
                                                    )}`}
                                                >
                                                    Hapus
                                                </Button>
                                            </li>
                                        );
                                    })}
                                </ul>
                            )}

                            <div className="flex flex-col gap-3 surface-inset p-4">
                                <p className="text-sm font-medium text-ink">Tambah penerima</p>
                                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                                    <FieldShell id="library-share-add-type" label="Jenis principal">
                                        <select
                                            id="library-share-add-type"
                                            value={addType}
                                            onChange={(event) => {
                                                setAddType(asPrincipalType(event.target.value));
                                                setAddPrincipalId('');
                                                setSharesError(null);
                                            }}
                                            disabled={sharesBusy}
                                            className="select-field h-10"
                                        >
                                            {PRINCIPAL_TYPE_OPTIONS.map((option) => (
                                                <option key={option.value} value={option.value}>
                                                    {option.label}
                                                </option>
                                            ))}
                                        </select>
                                    </FieldShell>

                                    <FieldShell id="library-share-add-principal" label="Principal">
                                        {addOptions.length > 0 ? (
                                            <select
                                                id="library-share-add-principal"
                                                value={addPrincipalId}
                                                onChange={(event) => {
                                                    setAddPrincipalId(event.target.value);
                                                    setSharesError(null);
                                                }}
                                                disabled={sharesBusy}
                                                className="select-field h-10"
                                            >
                                                <option value="">Pilih…</option>
                                                {addOptions.map((option) => (
                                                    <option key={option.id} value={option.id}>
                                                        {option.label}
                                                        {option.detail ? ` — ${option.detail}` : ''}
                                                    </option>
                                                ))}
                                            </select>
                                        ) : (
                                            <input
                                                id="library-share-add-principal"
                                                type="text"
                                                value={addPrincipalId}
                                                onChange={(event) => {
                                                    setAddPrincipalId(event.target.value);
                                                    setSharesError(null);
                                                }}
                                                placeholder={addType === 'role' ? 'ID peran' : 'UUID pengguna/proyek'}
                                                disabled={sharesBusy}
                                                spellCheck={false}
                                                autoComplete="off"
                                                className="input-field h-10 font-mono"
                                            />
                                        )}
                                    </FieldShell>

                                    <FieldShell id="library-share-add-level" label="Akses">
                                        <select
                                            id="library-share-add-level"
                                            value={addAccessLevel}
                                            onChange={(event) => setAddAccessLevel(asAccessLevel(event.target.value))}
                                            disabled={sharesBusy}
                                            className="select-field h-10"
                                        >
                                            {ACCESS_LEVEL_OPTIONS.map((option) => (
                                                <option key={option.value} value={option.value}>
                                                    {option.label}
                                                </option>
                                            ))}
                                        </select>
                                    </FieldShell>

                                    <FieldShell id="library-share-add-expiry" label="Kedaluwarsa (opsional)">
                                        <input
                                            id="library-share-add-expiry"
                                            type="datetime-local"
                                            value={addExpiresAt}
                                            onChange={(event) => setAddExpiresAt(event.target.value)}
                                            disabled={sharesBusy}
                                            className="input-field h-10"
                                        />
                                    </FieldShell>
                                </div>

                                <div className="flex flex-wrap items-center gap-2">
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        size="sm"
                                        onClick={handleAddShare}
                                        disabled={sharesBusy || addPrincipalId.trim() === ''}
                                    >
                                        Tambah ke daftar
                                    </Button>
                                    {addOptions.length === 0 ? (
                                        <span className="text-xs text-muted">
                                            Katalog {principalTypeLabel(addType).toLowerCase()} tidak tersedia untuk
                                            peran Anda; isi ID secara manual.
                                        </span>
                                    ) : null}
                                </div>
                            </div>

                            {sharesError ? (
                                <p role="alert" className="alert alert-danger">
                                    {sharesError}
                                </p>
                            ) : null}
                            {sharesSuccess ? (
                                <p role="status" className="alert alert-success">
                                    {sharesSuccess}
                                </p>
                            ) : null}

                            <div className="flex flex-wrap items-center justify-between gap-2">
                                <p className="text-xs text-muted">
                                    {shareDrafts.length} penerima dalam daftar. Menyimpan akan mengganti seluruh daftar
                                    berbagi dan menaikkan revisi file.
                                </p>
                                <Button
                                    type="button"
                                    onClick={() => {
                                        void handleSharesSave();
                                    }}
                                    disabled={sharesBusy}
                                    aria-busy={sharesBusy || undefined}
                                >
                                    {sharesBusy ? 'Menyimpan…' : 'Simpan daftar berbagi'}
                                </Button>
                            </div>
                        </>
                    )}
                </section>
            </div>
        </div>
    );
}

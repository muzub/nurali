import { router } from '@inertiajs/react';
import { useState } from 'react';
import { createPortal } from 'react-dom';

import { formatDate } from '../../lib/format';
import { formatBytes } from '../../lib/reportExport';
import type { LibraryAsset, LibraryShareTargets } from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';
import LibrarySharePanel from './LibrarySharePanel';
import { firstErrorMessage, getLibraryFileKind } from './shared';

interface LibraryAssetCardProps {
    asset: LibraryAsset;
    canDelete: boolean;
    canShare: boolean;
    shareTargets?: LibraryShareTargets;
    onAssetUpdated?: (asset: LibraryAsset) => void;
    onRefreshAssets?: () => void;
}

const VISIBILITY_LABELS: Record<
    string,
    { label: string; tone: 'neutral' | 'info' | 'warning' | 'success' | 'primary' }
> = {
    private: { label: 'Pribadi', tone: 'neutral' },
    shared_users: { label: 'Berbagi', tone: 'warning' },
    project: { label: 'Proyek', tone: 'info' },
    workspace: { label: 'Workspace', tone: 'success' },
    public_link: { label: 'Publik', tone: 'primary' },
};

export default function LibraryAssetCard({
    asset,
    canDelete,
    canShare,
    shareTargets,
    onAssetUpdated,
    onRefreshAssets,
}: LibraryAssetCardProps) {
    const [imageFailed, setImageFailed] = useState(false);
    const [confirmingDelete, setConfirmingDelete] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const [deleteError, setDeleteError] = useState<string | null>(null);
    const [shareOpen, setShareOpen] = useState(false);

    const kind = getLibraryFileKind(asset);
    const showImage = asset.is_image && !imageFailed;
    const displayName = asset.name.trim() || asset.original_name.trim() || 'Tanpa nama';
    const originalName = asset.original_name.trim();
    const mimeLabel = asset.mime_type.trim() || 'application/octet-stream';
    const uploader =
        typeof asset.uploaded_by_name === 'string' && asset.uploaded_by_name.trim() !== ''
            ? asset.uploaded_by_name.trim()
            : '—';
    const createdAt = formatDate(asset.created_at);
    const webDownloadUrl = typeof asset.web_download_url === 'string' ? asset.web_download_url.trim() : '';
    const apiDownloadUrl = typeof asset.download_url === 'string' ? asset.download_url.trim() : '';
    const downloadHref = webDownloadUrl || apiDownloadUrl;
    const downloadName = originalName || displayName;
    const visibility = VISIBILITY_LABELS[asset.visibility] ?? VISIBILITY_LABELS.private;
    const folder = (asset.folder ?? '').trim();
    const description = (asset.description ?? '').trim();
    const publicUrl = typeof asset.public_url === 'string' ? asset.public_url.trim() : '';

    function handleDelete() {
        if (deleting) {
            return;
        }

        setDeleteError(null);
        router.delete(`/library-assets/${asset.id}`, {
            preserveScroll: true,
            onStart: () => setDeleting(true),
            onFinish: () => setDeleting(false),
            onSuccess: () => setConfirmingDelete(false),
            onError: (errors) => setDeleteError(firstErrorMessage(errors, 'Gagal menghapus file. Silakan coba lagi.')),
        });
    }

    const downloadAction =
        downloadHref !== '' ? (
            <a
                href={downloadHref}
                download={downloadName || undefined}
                className={buttonClasses('secondary', 'sm', 'flex-1')}
            >
                Unduh
            </a>
        ) : (
            <span
                aria-disabled="true"
                className={buttonClasses('secondary', 'sm', 'pointer-events-none flex-1 opacity-60')}
            >
                Unduh
            </span>
        );

    return (
        <article className="flex h-full flex-col overflow-hidden card-surface card-interactive">
            <div className="relative flex h-52 items-center justify-center overflow-hidden border-b border-black/5 bg-black/[0.02] p-2">
                <span className="absolute top-2 left-2 z-10">
                    <Badge tone={kind.tone}>{kind.extension}</Badge>
                </span>
                <span className="absolute top-2 right-2 z-10">
                    <Badge tone={visibility.tone}>{visibility.label}</Badge>
                </span>

                {showImage ? (
                    <img
                        src={asset.web_download_url}
                        alt={displayName}
                        loading="lazy"
                        className="max-h-48 w-full rounded-[var(--r-md)] object-cover"
                        onError={(event) => {
                            event.currentTarget.style.display = 'none';
                            setImageFailed(true);
                        }}
                    />
                ) : (
                    <div className="flex h-full w-full flex-col items-center justify-center gap-2 rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] text-muted">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            aria-hidden="true"
                            className="h-10 w-10"
                            stroke="currentColor"
                            strokeWidth="1.5"
                        >
                            <path d="M7 3.5h6.5L18 8v11a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5Z" />
                            <path d="M13.5 3.5V8H18" />
                            <path d="M9 12.5h6M9 15.5h6" />
                        </svg>
                        <span className="text-[11px] font-medium text-muted">{kind.description}</span>
                    </div>
                )}
            </div>

            <div className="flex flex-1 flex-col gap-3 p-5">
                <div className="min-w-0">
                    <h3 className="text-sm font-medium break-all text-ink" title={originalName || displayName}>
                        {displayName}
                    </h3>
                    <p className="mt-1 font-mono text-[11px] break-all text-muted">{mimeLabel}</p>
                    {description !== '' ? (
                        <p className="mt-1.5 line-clamp-2 text-xs leading-relaxed text-muted">{description}</p>
                    ) : null}
                </div>

                <dl className="grid grid-cols-2 gap-x-3 gap-y-2 text-[11px]">
                    <div className="min-w-0">
                        <dt className="text-muted">Ukuran</dt>
                        <dd className="mt-0.5 font-medium text-ink">{formatBytes(asset.size_bytes)}</dd>
                    </div>
                    <div className="min-w-0">
                        <dt className="text-muted">Tanggal</dt>
                        <dd className="mt-0.5 text-ink/85">
                            {createdAt ? (
                                <time dateTime={asset.created_at} title={asset.created_at}>
                                    {createdAt}
                                </time>
                            ) : (
                                '—'
                            )}
                        </dd>
                    </div>
                    <div className="col-span-2 min-w-0">
                        <dt className="text-muted">Pengunggah</dt>
                        <dd className="mt-0.5 truncate text-ink/85" title={uploader}>
                            {uploader}
                        </dd>
                    </div>
                    {folder !== '' ? (
                        <div className="col-span-2 min-w-0">
                            <dt className="text-muted">Folder</dt>
                            <dd className="mt-0.5 truncate font-mono text-ink/85" title={folder}>
                                {folder}
                            </dd>
                        </div>
                    ) : null}
                </dl>

                {publicUrl !== '' ? (
                    <a
                        href={publicUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="block truncate font-mono text-[11px] text-primary underline decoration-primary/40 underline-offset-4 hover:text-primary-hover"
                        title={publicUrl}
                    >
                        {publicUrl}
                    </a>
                ) : null}

                {deleteError ? (
                    <p role="alert" className="alert alert-danger">
                        {deleteError}
                    </p>
                ) : null}

                <div className="mt-auto border-t border-black/8 pt-3">
                    {canDelete && confirmingDelete ? (
                        <div className="flex flex-col gap-2 alert alert-danger p-3.5">
                            <p className="text-xs leading-relaxed text-rose-900">Yakin hapus file ini?</p>
                            <div className="flex flex-wrap items-center gap-2">
                                <Button
                                    type="button"
                                    variant="danger"
                                    size="sm"
                                    onClick={handleDelete}
                                    disabled={deleting}
                                >
                                    {deleting ? 'Menghapus…' : 'Ya, hapus'}
                                </Button>
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => {
                                        if (!deleting) {
                                            setConfirmingDelete(false);
                                            setDeleteError(null);
                                        }
                                    }}
                                    disabled={deleting}
                                >
                                    Batal
                                </Button>
                            </div>
                        </div>
                    ) : (
                        <div className="flex flex-wrap items-center gap-2">
                            {downloadAction}
                            {canShare ? (
                                <Button
                                    type="button"
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => {
                                        setConfirmingDelete(false);
                                        setDeleteError(null);
                                        setShareOpen(true);
                                    }}
                                    disabled={deleting}
                                >
                                    Bagikan
                                </Button>
                            ) : null}
                            {canDelete ? (
                                <Button
                                    type="button"
                                    variant="danger"
                                    size="sm"
                                    className="flex-1"
                                    onClick={() => {
                                        setDeleteError(null);
                                        setConfirmingDelete(true);
                                    }}
                                    disabled={deleting}
                                    aria-expanded={confirmingDelete}
                                >
                                    Hapus
                                </Button>
                            ) : null}
                        </div>
                    )}
                </div>
            </div>

            {shareOpen && typeof document !== 'undefined'
                ? createPortal(
                      <LibrarySharePanel
                          asset={asset}
                          targets={shareTargets}
                          onClose={() => setShareOpen(false)}
                          onAssetUpdated={(updated) => {
                              onAssetUpdated?.(updated);
                          }}
                          onRefreshAssets={() => {
                              onRefreshAssets?.();
                          }}
                      />,
                      document.body,
                  )
                : null}
        </article>
    );
}

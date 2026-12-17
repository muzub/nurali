import { router } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '../../lib/format';
import { formatBytes } from '../../lib/reportExport';
import type { LibraryAsset } from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';
import { firstErrorMessage, getLibraryFileKind } from './shared';

interface LibraryAssetCardProps {
    asset: LibraryAsset;
    canDelete: boolean;
}

export default function LibraryAssetCard({ asset, canDelete }: LibraryAssetCardProps) {
    const [imageFailed, setImageFailed] = useState(false);
    const [confirmingDelete, setConfirmingDelete] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const [deleteError, setDeleteError] = useState<string | null>(null);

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
        <article className="flex h-full flex-col overflow-hidden rounded-3xl border border-black/5 bg-white shadow-card transition-[border-color,box-shadow] duration-200 hover:border-primary/25 hover:shadow-card-hover">
            <div className="relative flex h-52 items-center justify-center overflow-hidden border-b border-black/5 bg-black/[0.02] p-2">
                <span className="absolute top-2 left-2 z-10">
                    <Badge tone={kind.tone}>{kind.extension}</Badge>
                </span>

                {showImage ? (
                    <img
                        src={asset.web_download_url}
                        alt={displayName}
                        loading="lazy"
                        className="max-h-48 w-full rounded-xl object-cover"
                        onError={(event) => {
                            event.currentTarget.style.display = 'none';
                            setImageFailed(true);
                        }}
                    />
                ) : (
                    <div className="flex h-full w-full flex-col items-center justify-center gap-2 rounded-xl border border-black/5 bg-white text-muted">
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

            <div className="flex flex-1 flex-col gap-3 p-4">
                <div className="min-w-0">
                    <h3 className="text-sm font-medium break-all text-ink" title={originalName || displayName}>
                        {displayName}
                    </h3>
                    <p className="mt-1 font-mono text-[11px] break-all text-muted">{mimeLabel}</p>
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
                </dl>

                {deleteError ? (
                    <p
                        role="alert"
                        className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                    >
                        {deleteError}
                    </p>
                ) : null}

                <div className="mt-auto border-t border-black/8 pt-3">
                    {canDelete && confirmingDelete ? (
                        <div className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 p-3.5">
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
        </article>
    );
}

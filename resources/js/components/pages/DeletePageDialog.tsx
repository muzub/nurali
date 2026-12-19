import { router } from '@inertiajs/react';
import { useState } from 'react';

import { NETWORK_ERROR_MESSAGE } from '../../lib/recycleBin';
import { resolvePageDeleteErrors, resolvePageDeleteHttpException } from '../../lib/pages';
import type { PageAsset } from '../../types';
import Button from '../ui/Button';
import ConfirmDialog from '../ui/ConfirmDialog';

interface DeletePageDialogProps {
    asset: PageAsset;
    onClose: () => void;
}

const FALLBACK_ERROR = 'Gagal menghapus halaman. Coba lagi beberapa saat lagi.';

function TrashIcon() {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-5 w-5"
            aria-hidden="true"
        >
            <path d="M5 7h14" />
            <path d="M9.5 7V5.5A1.5 1.5 0 0 1 11 4h2a1.5 1.5 0 0 1 1.5 1.5V7" />
            <path d="m7 7 .8 11.1A2 2 0 0 0 9.8 20h4.4a2 2 0 0 0 2-1.9L17 7" />
            <path d="M10.5 11v5M13.5 11v5" />
        </svg>
    );
}

export default function DeletePageDialog({ asset, onClose }: DeletePageDialogProps) {
    const [error, setError] = useState<string | null>(null);
    const [conflict, setConflict] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const [reloading, setReloading] = useState(false);

    const title = asset.title.trim() || asset.slug.trim() || 'Halaman';
    const slug = asset.slug.trim();
    const status = asset.status.trim();

    function submit() {
        if (deleting) {
            return;
        }

        setError(null);
        setConflict(false);

        router.delete(`/pages/${encodeURIComponent(asset.id)}`, {
            data: { expected_revision: asset.revision },
            preserveScroll: true,
            onStart: () => {
                setDeleting(true);
                setError(null);
            },
            onSuccess: () => onClose(),
            onError: (errors) => {
                const failure = resolvePageDeleteErrors(errors, FALLBACK_ERROR);
                setConflict(failure.conflict);
                setError(failure.message);
            },
            onHttpException: (response) => {
                const failure = resolvePageDeleteHttpException(response, FALLBACK_ERROR);
                setConflict(failure.conflict);
                setError(failure.message);

                return false;
            },
            onNetworkError: () => {
                setError(NETWORK_ERROR_MESSAGE);

                return false;
            },
            onFinish: () => setDeleting(false),
        });
    }

    function reload() {
        if (reloading || deleting) {
            return;
        }

        setReloading(true);
        router.reload({
            onSuccess: () => {
                setConflict(false);
                setError(null);
            },
            onFinish: () => setReloading(false),
        });
    }

    return (
        <ConfirmDialog
            tone="danger"
            icon={<TrashIcon />}
            title="Hapus halaman?"
            description="Halaman dipindahkan ke Recycle Bin dan akses publik dicabut."
            busy={deleting}
            confirmLabel="Hapus halaman"
            busyLabel="Menghapus…"
            error={error}
            errorAction={
                conflict ? (
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={reload}
                        disabled={reloading || deleting}
                        aria-busy={reloading || undefined}
                    >
                        {reloading ? 'Memuat ulang…' : 'Muat ulang halaman'}
                    </Button>
                ) : undefined
            }
            onConfirm={submit}
            onClose={onClose}
        >
            <div className="flex flex-col gap-3">
                <dl className="surface-inset flex flex-col gap-2 p-4 text-[13px]">
                    <div className="flex items-start justify-between gap-3">
                        <dt className="shrink-0 text-muted">Halaman</dt>
                        <dd className="min-w-0 text-right font-medium break-words text-ink">{title}</dd>
                    </div>
                    {slug !== '' ? (
                        <div className="flex items-start justify-between gap-3 border-t border-black/5 pt-2">
                            <dt className="shrink-0 text-muted">Slug</dt>
                            <dd className="min-w-0 text-right">
                                <code className="font-mono text-[11px] break-all text-ink/80">/p/{slug}</code>
                            </dd>
                        </div>
                    ) : null}
                    <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 text-muted">Status</dt>
                        <dd className="text-right text-ink/85">{status || '—'}</dd>
                    </div>
                </dl>
                <p className="text-xs leading-relaxed text-muted">
                    Halaman dapat dipulihkan dari Recycle Bin selama belum dihapus permanen.
                </p>
            </div>
        </ConfirmDialog>
    );
}

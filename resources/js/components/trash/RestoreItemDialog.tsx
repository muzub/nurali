import { router } from '@inertiajs/react';
import { useState } from 'react';

import { formatDateTime } from '../../lib/format';
import {
    NETWORK_ERROR_MESSAGE,
    recycleItemProject,
    recycleItemTitle,
    resolveTrashErrors,
    resolveTrashHttpException,
} from '../../lib/recycleBin';
import type { RecycleItem } from '../../types';
import ConfirmDialog from '../ui/ConfirmDialog';
import TrashModuleBadge from './TrashModuleBadge';

interface RestoreItemDialogProps {
    item: RecycleItem;
    onClose: () => void;
}

const FALLBACK_ERROR = 'Gagal memulihkan item. Coba lagi beberapa saat lagi.';

function RestoreIcon() {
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
            <path d="M5 12a7 7 0 1 0 2.1-5" />
            <path d="M5 5v4.2h4.2" />
        </svg>
    );
}

export default function RestoreItemDialog({ item, onClose }: RestoreItemDialogProps) {
    const [error, setError] = useState<string | null>(null);
    const [submitting, setSubmitting] = useState(false);

    const title = recycleItemTitle(item);
    const projectName = recycleItemProject(item);
    const deletedAt = formatDateTime(item.deleted_at);

    function submit() {
        if (submitting) {
            return;
        }

        setError(null);
        const url = `/recycle-bin/${encodeURIComponent(item.origin_module)}/${encodeURIComponent(item.id)}/restore`;

        router.post(
            url,
            {},
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => {
                    setSubmitting(true);
                    setError(null);
                },
                onSuccess: () => onClose(),
                onError: (errors) => setError(resolveTrashErrors(errors, FALLBACK_ERROR)),
                onHttpException: (response) => {
                    setError(resolveTrashHttpException(response, 'restore', FALLBACK_ERROR));

                    return false;
                },
                onNetworkError: () => {
                    setError(NETWORK_ERROR_MESSAGE);

                    return false;
                },
                onFinish: () => setSubmitting(false),
            },
        );
    }

    return (
        <ConfirmDialog
            tone="primary"
            icon={<RestoreIcon />}
            title="Pulihkan item?"
            description="Item akan dipulihkan sebagai Inactive dan perlu diterbitkan ulang untuk tampil publik."
            busy={submitting}
            confirmLabel="Pulihkan"
            busyLabel="Memulihkan…"
            error={error}
            onConfirm={submit}
            onClose={onClose}
        >
            <div className="flex flex-col gap-3">
                <dl className="surface-inset flex flex-col gap-2 p-4 text-[13px]">
                    <div className="flex items-start justify-between gap-3">
                        <dt className="shrink-0 text-muted">Item</dt>
                        <dd className="min-w-0 text-right font-medium break-words text-ink">{title}</dd>
                    </div>
                    <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 text-muted">Modul</dt>
                        <dd>
                            <TrashModuleBadge module={item.origin_module} />
                        </dd>
                    </div>
                    <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 text-muted">Proyek</dt>
                        <dd className="min-w-0 truncate text-right text-ink/85" title={projectName || undefined}>
                            {projectName || '—'}
                        </dd>
                    </div>
                    <div className="flex items-center justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 text-muted">Dihapus</dt>
                        <dd className="text-right text-xs text-ink/85 tabular-nums">{deletedAt || '—'}</dd>
                    </div>
                </dl>
                <p className="text-xs leading-relaxed text-muted">
                    Item kembali ke daftar aktif modulnya dan tetap berada di proyek asalnya.
                </p>
            </div>
        </ConfirmDialog>
    );
}

import { router } from '@inertiajs/react';
import { useState } from 'react';

import {
    NETWORK_ERROR_MESSAGE,
    PURGE_CONFIRMATION_PHRASE,
    recycleItemProject,
    recycleItemTitle,
    resolveTrashErrors,
    resolveTrashHttpException,
    safeCount,
} from '../../lib/recycleBin';
import type { RecycleItem } from '../../types';
import ConfirmDialog from '../ui/ConfirmDialog';
import { FieldShell } from '../ui/Field';
import TrashModuleBadge from './TrashModuleBadge';

interface PurgeItemDialogProps {
    item: RecycleItem;
    onClose: () => void;
}

const FALLBACK_ERROR = 'Gagal menghapus permanen item. Coba lagi beberapa saat lagi.';
const PHRASE_INPUT_ID = 'trash-purge-confirmation-phrase';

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

export default function PurgeItemDialog({ item, onClose }: PurgeItemDialogProps) {
    const [phrase, setPhrase] = useState('');
    const [error, setError] = useState<string | null>(null);
    const [submitting, setSubmitting] = useState(false);

    const title = recycleItemTitle(item);
    const projectName = recycleItemProject(item);
    const children = safeCount(item.child_count);
    const responses = safeCount(item.responses);
    const attachments = safeCount(item.attachments);
    const phraseMatches = phrase === PURGE_CONFIRMATION_PHRASE;

    function handlePhraseChange(value: string) {
        setPhrase(value);

        if (error !== null) {
            setError(null);
        }
    }

    function submit() {
        if (submitting || !phraseMatches) {
            return;
        }

        setError(null);
        const url = `/recycle-bin/${encodeURIComponent(item.origin_module)}/${encodeURIComponent(item.id)}/purge`;

        router.post(
            url,
            { confirmation_phrase: phrase },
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
                    setError(resolveTrashHttpException(response, 'purge', FALLBACK_ERROR));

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
            tone="danger"
            icon={<TrashIcon />}
            title="Hapus permanen item?"
            description="Tindakan ini tidak dapat dibatalkan. Item yang dihapus permanen tidak dapat dipulihkan kembali."
            busy={submitting}
            confirmLabel="Hapus permanen"
            busyLabel="Menghapus…"
            confirmDisabled={!phraseMatches}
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
                    <div className="flex items-start justify-between gap-3 border-t border-black/5 pt-2">
                        <dt className="shrink-0 pt-0.5 text-muted">Dampak</dt>
                        <dd className="min-w-0 text-right">
                            <span className="block font-medium text-ink tabular-nums">{children} item turunan</span>
                            <span className="block text-[11px] text-muted tabular-nums">
                                {responses} respons · {attachments} lampiran
                            </span>
                        </dd>
                    </div>
                </dl>

                <p
                    role="note"
                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                >
                    {children > 0
                        ? `Menghapus permanen juga akan menghapus ${children} item turunan (${responses} respons · ${attachments} lampiran) secara permanen.`
                        : 'Tidak ada respons atau lampiran terkait yang tercatat untuk item ini.'}
                </p>

                <FieldShell
                    id={PHRASE_INPUT_ID}
                    label="Frasa konfirmasi"
                    hint={`Ketik ${PURGE_CONFIRMATION_PHRASE} untuk mengonfirmasi.`}
                >
                    <input
                        id={PHRASE_INPUT_ID}
                        type="text"
                        value={phrase}
                        onChange={(event) => handlePhraseChange(event.target.value)}
                        disabled={submitting}
                        autoComplete="off"
                        autoCapitalize="off"
                        spellCheck={false}
                        placeholder={PURGE_CONFIRMATION_PHRASE}
                        className="input-field h-11 font-mono"
                        onKeyDown={(event) => {
                            if (event.key === 'Enter') {
                                event.preventDefault();
                                submit();
                            }
                        }}
                    />
                </FieldShell>
            </div>
        </ConfirmDialog>
    );
}

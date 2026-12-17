import { router } from '@inertiajs/react';
import { useState } from 'react';

import {
    DOCUMENT_TEMPLATE_CONFLICT_MESSAGE,
    documentPurposeLabel,
    firstDocumentError,
    isDocumentRevisionConflict,
    normalizeDocumentErrors,
} from '../../lib/documents';
import { formatDate } from '../../lib/format';
import type { DocumentAbilities, DocumentTemplate } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { DocumentErrorBanner, documentCardClasses } from './shared';

interface DocumentTemplateCatalogProps {
    templates: DocumentTemplate[];
    selectedTemplateId: string | null;
    creating: boolean;
    abilities: DocumentAbilities;
    onSelect: (templateId: string) => void;
    onCreate: () => void;
}

export default function DocumentTemplateCatalog({
    templates,
    selectedTemplateId,
    creating,
    abilities,
    onSelect,
    onCreate,
}: DocumentTemplateCatalogProps) {
    const [confirmingId, setConfirmingId] = useState<string | null>(null);
    const [deletingId, setDeletingId] = useState<string | null>(null);
    const [actionError, setActionError] = useState<string | null>(null);
    const [actionConflict, setActionConflict] = useState(false);

    function handleDelete(template: DocumentTemplate) {
        if (deletingId !== null) {
            return;
        }

        setDeletingId(template.id);
        setActionError(null);
        setActionConflict(false);

        router.delete(`/documents/templates/${template.id}?expected_revision=${template.revision}`, {
            preserveScroll: true,
            onSuccess: () => {
                setConfirmingId(null);
                setActionError(null);
                setActionConflict(false);
            },
            onError: (raw) => {
                const rawErrors = raw as Record<string, string | undefined>;
                const errors = normalizeDocumentErrors(rawErrors);
                const conflict = isDocumentRevisionConflict(rawErrors);

                setActionConflict(conflict);
                setActionError(
                    conflict
                        ? DOCUMENT_TEMPLATE_CONFLICT_MESSAGE
                        : (errors.general ??
                              firstDocumentError(errors) ??
                              'Gagal menghapus template. Silakan coba lagi.'),
                );
            },
            onFinish: () => setDeletingId(null),
        });
    }

    function handleReload() {
        router.reload({
            onSuccess: () => {
                setActionError(null);
                setActionConflict(false);
                setConfirmingId(null);
            },
        });
    }

    return (
        <section
            aria-label="Katalog template dokumen"
            className={`${documentCardClasses} flex flex-col gap-4 lg:sticky lg:top-24`}
        >
            <div className="flex items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Template halaman
                    </h2>
                    <p className="mt-1 text-xs text-muted">
                        {templates.length} template · pilih kartu untuk {abilities.edit ? 'mengedit' : 'melihat detail'}
                    </p>
                </div>
                {abilities.create ? (
                    <Button type="button" variant="secondary" size="sm" onClick={onCreate}>
                        + Template baru
                    </Button>
                ) : null}
            </div>

            <DocumentErrorBanner message={actionError} conflict={actionConflict} onReload={handleReload} />

            {templates.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Belum ada template dokumen untuk halaman ini.
                    {abilities.create ? ' Gunakan tombol "+ Template baru" untuk membuat template pertama.' : ''}
                </p>
            ) : (
                <div className="flex flex-col gap-2.5 lg:max-h-[calc(100vh-20rem)] lg:overflow-y-auto lg:pr-1">
                    {templates.map((template) => {
                        const active = !creating && template.id === selectedTemplateId;
                        const name = template.name.trim() || 'Template tanpa nama';
                        const purpose =
                            template.purpose === 'supporting' || template.purpose === 'reference'
                                ? template.purpose
                                : null;
                        const confirming = confirmingId === template.id;
                        const deleting = deletingId === template.id;

                        return (
                            <article
                                key={template.id}
                                aria-current={active ? 'page' : undefined}
                                className={`flex flex-col gap-2.5 rounded-2xl border p-4 transition-colors ${
                                    active
                                        ? 'border-primary/40 bg-primary/[0.06] ring-1 ring-primary/15'
                                        : 'border-black/5 bg-white hover:border-primary/20 hover:bg-black/[0.02]'
                                }`}
                            >
                                <button
                                    type="button"
                                    onClick={() => onSelect(template.id)}
                                    aria-pressed={active}
                                    className="flex w-full flex-col gap-2.5 text-left focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                                >
                                    <h3 className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                        {name}
                                    </h3>

                                    <div className="flex flex-wrap items-center gap-1.5">
                                        {template.is_default ? <Badge tone="info">Default</Badge> : null}
                                        <Badge tone={template.is_active ? 'success' : 'neutral'}>
                                            {template.is_active ? 'Aktif' : 'Nonaktif'}
                                        </Badge>
                                        {purpose ? <Badge tone="warning">{documentPurposeLabel(purpose)}</Badge> : null}
                                    </div>

                                    <dl className="grid grid-cols-2 gap-2 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2 text-[11px]">
                                        <div>
                                            <dt className="text-muted">Prioritas</dt>
                                            <dd className="mt-0.5 font-medium text-ink">
                                                {template.priority === 0 ? '0 (otomatis)' : template.priority}
                                            </dd>
                                        </div>
                                        <div>
                                            <dt className="text-muted">Ukuran kertas</dt>
                                            <dd className="mt-0.5 font-medium text-ink">{template.page_size || '—'}</dd>
                                        </div>
                                        <div>
                                            <dt className="text-muted">Revisi</dt>
                                            <dd className="mt-0.5 font-mono text-ink">rev {template.revision}</dd>
                                        </div>
                                        <div className="min-w-0">
                                            <dt className="text-muted">Diperbarui</dt>
                                            <dd className="mt-0.5 text-ink/85">
                                                <time dateTime={template.updated_at} title={template.updated_at}>
                                                    {formatDate(template.updated_at) || '—'}
                                                </time>
                                            </dd>
                                        </div>
                                    </dl>
                                </button>

                                {abilities.edit || abilities.delete ? (
                                    <div className="flex flex-wrap items-center gap-1.5 border-t border-black/8 pt-2.5">
                                        {abilities.edit ? (
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                size="sm"
                                                onClick={() => onSelect(template.id)}
                                            >
                                                Edit
                                            </Button>
                                        ) : null}
                                        {abilities.delete ? (
                                            <Button
                                                type="button"
                                                variant="danger"
                                                size="sm"
                                                onClick={() => setConfirmingId(confirming ? null : template.id)}
                                                disabled={deletingId !== null}
                                            >
                                                Hapus
                                            </Button>
                                        ) : null}
                                    </div>
                                ) : null}

                                {confirming ? (
                                    <div
                                        role="alertdialog"
                                        aria-label={`Konfirmasi hapus template ${name}`}
                                        className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-3 text-xs text-rose-900"
                                    >
                                        <p className="leading-relaxed">
                                            Hapus template &ldquo;{name}&rdquo;? Tindakan ini tidak dapat dibatalkan.
                                        </p>
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Button
                                                type="button"
                                                variant="danger"
                                                size="sm"
                                                onClick={() => handleDelete(template)}
                                                disabled={deletingId !== null}
                                            >
                                                {deleting ? 'Menghapus…' : 'Ya, hapus'}
                                            </Button>
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="sm"
                                                onClick={() => setConfirmingId(null)}
                                                disabled={deletingId !== null}
                                            >
                                                Batal
                                            </Button>
                                        </div>
                                    </div>
                                ) : null}
                            </article>
                        );
                    })}
                </div>
            )}
        </section>
    );
}

import { Head, Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import DocumentTemplateCatalog from '../../components/documents/DocumentTemplateCatalog';
import DocumentTemplateEditor from '../../components/documents/DocumentTemplateEditor';
import { documentCardClasses, documentSelectClasses } from '../../components/documents/shared';
import PageStatusBadge from '../../components/pages/PageStatusBadge';
import { buttonClasses } from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import { FieldShell } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import type { DocumentAbilities, DocumentSettings, DocumentTemplate, DocumentsIndexProps } from '../../types';

export default function Index({
    pages,
    selected_asset_id,
    templates,
    document_settings,
    abilities,
}: DocumentsIndexProps) {
    const pageAssets = pages.filter((page) => page.type === 'page');
    const selectedPage = selected_asset_id ? (pageAssets.find((page) => page.id === selected_asset_id) ?? null) : null;
    const missingSelectedPage = selected_asset_id !== null && selectedPage === null;

    function handlePageChange(value: string) {
        if (value === '') {
            router.get('/documents', {}, { preserveState: true });
            return;
        }

        router.get('/documents', { asset_id: value }, { preserveState: true });
    }

    return (
        <>
            <Head title="Documents · Nuralink" />

            <WorkspaceLayout
                title="Documents"
                description="Studio dokumen per halaman: kelola template, letterhead, blok konten, dan aturan penerbitan dokumen."
            >
                <section aria-label="Pilih halaman" className={documentCardClasses}>
                    <div className="grid gap-3 sm:grid-cols-[minmax(0,340px)_minmax(0,1fr)] sm:items-end">
                        <FieldShell
                            id="documents-page-select"
                            label="Halaman"
                            hint="Pilih halaman formulir untuk mengelola template dokumennya."
                        >
                            <select
                                id="documents-page-select"
                                value={selected_asset_id ?? ''}
                                onChange={(event) => handlePageChange(event.target.value)}
                                className={documentSelectClasses}
                                disabled={pageAssets.length === 0}
                            >
                                <option value="">Pilih halaman…</option>
                                {missingSelectedPage && selected_asset_id ? (
                                    <option value={selected_asset_id}>{selected_asset_id} (tidak ditemukan)</option>
                                ) : null}
                                {pageAssets.map((page) => (
                                    <option key={page.id} value={page.id}>
                                        {page.title.trim() || page.slug || 'Tanpa judul'} · {page.status}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>

                        {selectedPage ? (
                            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs text-muted">
                                <PageStatusBadge status={selectedPage.status} />
                                <span className="min-w-0 font-medium text-ink">
                                    {selectedPage.title.trim() || 'Tanpa judul'}
                                </span>
                                <code className="font-mono text-[11px] text-ink/70">/p/{selectedPage.slug || '—'}</code>
                                <span className="sm:ml-auto">{templates.length} template</span>
                            </div>
                        ) : null}
                    </div>
                </section>

                {pageAssets.length === 0 ? (
                    <EmptyState
                        title="Belum ada halaman"
                        description="Belum ada halaman di workspace ini. Buat halaman terlebih dahulu di menu Pages untuk mulai mengelola template dokumen."
                        action={
                            <Link href="/pages" preserveScroll className={buttonClasses('secondary', 'sm')}>
                                Buka Pages
                            </Link>
                        }
                    />
                ) : selected_asset_id === null ? (
                    <EmptyState title="Pilih halaman" description="Pilih halaman untuk mengelola template dokumen." />
                ) : (
                    <DocumentsWorkspace
                        key={selected_asset_id}
                        assetId={selected_asset_id}
                        templates={templates}
                        documentSettings={document_settings}
                        abilities={abilities}
                    />
                )}
            </WorkspaceLayout>
        </>
    );
}

function DocumentsWorkspace({
    assetId,
    templates,
    documentSettings,
    abilities,
}: {
    assetId: string;
    templates: DocumentTemplate[];
    documentSettings: DocumentSettings;
    abilities: DocumentAbilities;
}) {
    const [selectedTemplateId, setSelectedTemplateId] = useState<string | null>(null);
    const [creating, setCreating] = useState(false);

    useEffect(() => {
        if (selectedTemplateId && !templates.some((template) => template.id === selectedTemplateId)) {
            setSelectedTemplateId(null);
        }
    }, [templates, selectedTemplateId]);

    const selectedTemplate =
        selectedTemplateId !== null ? (templates.find((template) => template.id === selectedTemplateId) ?? null) : null;

    function handleSelectTemplate(templateId: string) {
        setCreating(false);
        setSelectedTemplateId(templateId);
    }

    function handleCreate() {
        setSelectedTemplateId(null);
        setCreating(true);
    }

    const emptyDescription = abilities.edit
        ? 'Pilih template di kiri untuk mengedit, atau buat template baru dengan tombol "+ Template baru".'
        : abilities.create
          ? 'Pilih template di kiri untuk melihat detail, atau buat template baru.'
          : 'Pilih template di kiri untuk melihat detail. Peran Anda tidak memiliki izin create/edit untuk mengubah template.';

    return (
        <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,360px)_minmax(0,1fr)]">
            <DocumentTemplateCatalog
                templates={templates}
                selectedTemplateId={selectedTemplateId}
                creating={creating}
                abilities={abilities}
                onSelect={handleSelectTemplate}
                onCreate={handleCreate}
            />

            <div className="min-w-0">
                {creating ? (
                    <DocumentTemplateEditor
                        key={`create-${assetId}-${documentSettings.revision}`}
                        mode="create"
                        assetId={assetId}
                        documentSettings={documentSettings}
                        canEdit={abilities.create}
                        onSaved={() => setCreating(false)}
                        onCancel={() => setCreating(false)}
                    />
                ) : selectedTemplate ? (
                    <DocumentTemplateEditor
                        key={`${selectedTemplate.id}:${selectedTemplate.revision}:${abilities.edit ? 'edit' : 'view'}`}
                        mode={abilities.edit ? 'edit' : 'view'}
                        assetId={assetId}
                        template={selectedTemplate}
                        documentSettings={documentSettings}
                        canEdit={abilities.edit}
                        onCancel={() => setSelectedTemplateId(null)}
                    />
                ) : (
                    <EmptyState title="Pilih template" description={emptyDescription} />
                )}
            </div>
        </div>
    );
}

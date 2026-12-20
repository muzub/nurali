import { Head, Link, usePage } from '@inertiajs/react';

import PageCatalog from '../../components/pages/PageCatalog';
import PageCreateForm from '../../components/pages/PageCreateForm';
import PageEditor from '../../components/pages/PageEditor';
import { buttonClasses } from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { canDeleteAsset } from '../../lib/access';
import type { PagesIndexProps, SharedPageProps } from '../../types';

export default function Index({
    pages,
    selected,
    projects,
    abilities,
    datasets = [],
    stage_tags = null,
    can_manage_stage_tags = false,
    page_templates = [],
}: PagesIndexProps) {
    const inertiaPage = usePage<SharedPageProps>();
    const user = inertiaPage.props.auth?.user ?? null;
    const canDeleteSelected = selected !== null && canDeleteAsset(user, selected.asset.owner_id);
    const publishedCount = pages.filter((page) => page.status === 'Published').length;
    const draftCount = pages.filter((page) => page.status === 'Draft').length;
    const inactiveCount = pages.filter((page) => page.status === 'Inactive').length;

    return (
        <>
            <Head title="Pages · Nuralink" />

            <WorkspaceLayout
                title="Pages"
                description="Kelola halaman formulir workspace: susun field, atur pengaturan publikasi, dan bagikan halaman publik."
                actions={
                    selected ? (
                        <Link href="/pages" preserveScroll className={buttonClasses('secondary', 'sm')}>
                            Kembali ke katalog
                        </Link>
                    ) : undefined
                }
            >
                <div className="flex flex-wrap items-center gap-2">
                    <Stat label="Total" value={pages.length} />
                    <Stat label="Published" value={publishedCount} />
                    <Stat label="Draft" value={draftCount} />
                    <Stat label="Inactive" value={inactiveCount} />
                </div>

                <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,380px)_minmax(0,1fr)]">
                    <PageCatalog pages={pages} selected={selected} canCreate={abilities.create} />

                    <div className="min-w-0">
                        {selected ? (
                            <PageEditor
                                key={selected.asset.id}
                                detail={selected}
                                abilities={abilities}
                                canDelete={canDeleteSelected}
                                datasets={datasets}
                                stageTags={stage_tags}
                                canManageStageTags={can_manage_stage_tags}
                                pageTemplates={page_templates}
                            />
                        ) : abilities.create ? (
                            <PageCreateForm projects={projects} />
                        ) : (
                            <EmptyState
                                title="Pilih halaman"
                                description="Pilih halaman di kiri untuk membuka editor. Peran Anda tidak memiliki izin create untuk membuat halaman baru."
                            />
                        )}
                    </div>
                </div>
            </WorkspaceLayout>
        </>
    );
}

function Stat({ label, value }: { label: string; value: number }) {
    return (
        <div className="chip">
            <span className="text-muted">{label}</span>
            <span className="text-[13px] font-semibold text-ink">{value}</span>
        </div>
    );
}

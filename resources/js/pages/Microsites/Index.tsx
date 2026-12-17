import { Head, Link } from '@inertiajs/react';

import MicrositeCatalog from '../../components/microsites/MicrositeCatalog';
import MicrositeCreateForm from '../../components/microsites/MicrositeCreateForm';
import MicrositeEditor from '../../components/microsites/MicrositeEditor';
import { buttonClasses } from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import type { MicrositesIndexProps } from '../../types';

export default function Index({ microsites, selected = null, projects = [], abilities }: MicrositesIndexProps) {
    const publishedCount = microsites.filter((microsite) => microsite.status === 'Published').length;
    const draftCount = microsites.filter((microsite) => microsite.status === 'Draft').length;
    const inactiveCount = microsites.filter((microsite) => microsite.status === 'Inactive').length;
    const selectedTitle = selected
        ? selected.microsite.title.trim() || selected.microsite.slug.trim() || 'Microsite'
        : null;

    return (
        <>
            <Head title={selectedTitle ? `${selectedTitle} · Microsites · Nuralink` : 'Microsites · Nuralink'} />

            <WorkspaceLayout
                title="Microsites"
                description="Kelola microsite workspace: susun profil, tema, dan blok konten, lalu terbitkan halaman publiknya."
                actions={
                    selected ? (
                        <Link href="/microsites" preserveScroll className={buttonClasses('secondary', 'sm')}>
                            Kembali ke katalog
                        </Link>
                    ) : abilities.create ? (
                        <a href="#microsite-create" className={buttonClasses('primary', 'sm')}>
                            Buat microsite
                        </a>
                    ) : undefined
                }
            >
                <div className="flex flex-wrap items-center gap-2">
                    <Stat label="Total" value={microsites.length} />
                    <Stat label="Published" value={publishedCount} />
                    <Stat label="Draft" value={draftCount} />
                    <Stat label="Inactive" value={inactiveCount} />
                </div>

                <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,380px)_minmax(0,1fr)]">
                    <MicrositeCatalog
                        microsites={microsites}
                        projects={projects}
                        selected={selected}
                        canCreate={abilities.create}
                    />

                    <div className="min-w-0">
                        {selected ? (
                            <MicrositeEditor key={selected.microsite.id} detail={selected} abilities={abilities} />
                        ) : abilities.create ? (
                            <MicrositeCreateForm projects={projects} />
                        ) : (
                            <EmptyState
                                title={microsites.length === 0 ? 'Belum ada microsite' : 'Pilih microsite'}
                                description={
                                    microsites.length === 0
                                        ? 'Belum ada microsite di workspace ini. Peran Anda tidak memiliki izin create untuk membuat microsite baru.'
                                        : 'Pilih microsite di kiri untuk membuka editor. Peran Anda tidak memiliki izin create untuk membuat microsite baru.'
                                }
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

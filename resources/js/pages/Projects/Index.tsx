import { Head, useForm } from '@inertiajs/react';
import { useState } from 'react';

import ProjectCard from '../../components/projects/ProjectCard';
import ProjectForm from '../../components/projects/ProjectForm';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import {
    DEFAULT_PROJECT_COLOR,
    hasErrors,
    validateProjectForm,
    type ProjectFormErrors,
    type ProjectFormValues,
} from '../../schemas/project';
import type { ProjectsIndexProps } from '../../types';

export default function Index({ projects, abilities }: ProjectsIndexProps) {
    const [createClientErrors, setCreateClientErrors] = useState<ProjectFormErrors>({});

    const createForm = useForm<ProjectFormValues>({
        name: '',
        description: '',
        color: DEFAULT_PROJECT_COLOR,
    });

    const activeCount = projects.filter((project) => !project.is_archived).length;
    const archivedCount = projects.length - activeCount;

    function submitCreate() {
        const nextErrors = validateProjectForm(createForm.data);
        setCreateClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        createForm.post('/projects', {
            preserveScroll: true,
            onSuccess: () => {
                createForm.reset();
                setCreateClientErrors({});
            },
        });
    }

    const createErrors: ProjectFormErrors = { ...createClientErrors, ...createForm.errors };

    return (
        <>
            <Head title="Projects · Nuralink" />

            <WorkspaceLayout
                title="Projects"
                description="Kelola proyek workspace. Anggota hanya melihat proyek yang ditugaskan kepada mereka; arsip tetap tersedia lewat filter."
            >
                <div className="flex flex-wrap items-center gap-2">
                    <Stat label="Total" value={projects.length} />
                    <Stat label="Aktif" value={activeCount} />
                    <Stat label="Diarsipkan" value={archivedCount} />
                </div>

                <div
                    className={`grid items-start gap-6 ${
                        abilities.create ? 'lg:grid-cols-[minmax(0,1fr)_340px]' : 'grid-cols-1'
                    }`}
                >
                    <section aria-label="Daftar proyek" className="flex flex-col gap-4">
                        {projects.length === 0 ? (
                            <EmptyState
                                title="Belum ada proyek"
                                description={
                                    abilities.create
                                        ? 'Mulai dengan membuat proyek pertama untuk workspace ini.'
                                        : 'Anda belum ditugaskan ke proyek mana pun. Hubungi administrator workspace.'
                                }
                            />
                        ) : (
                            <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-2">
                                {projects.map((project) => (
                                    <ProjectCard key={project.id} project={project} abilities={abilities} />
                                ))}
                            </div>
                        )}
                    </section>

                    {abilities.create ? (
                        <aside className="sticky top-24 rounded-3xl border border-black/5 bg-white p-6 shadow-card">
                            <div className="mb-4">
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Proyek baru
                                </h2>
                                <p className="mt-1 text-xs text-muted">
                                    Nama akan dirapikan otomatis dan warna default memakai hijau Nuralink.
                                </p>
                            </div>
                            <ProjectForm
                                idPrefix="create-project"
                                values={createForm.data}
                                onChange={(field, value) => createForm.setData(field, value)}
                                onSubmit={submitCreate}
                                processing={createForm.processing}
                                serverErrors={createErrors}
                                submitLabel="Buat proyek"
                                submittingLabel="Membuat…"
                            />
                        </aside>
                    ) : (
                        <aside className="rounded-3xl border border-black/5 bg-white/75 p-5 text-[13px] leading-relaxed text-muted">
                            Peran Anda tidak memiliki izin <span className="font-mono">create</span>, jadi formulir
                            proyek baru disembunyikan.
                        </aside>
                    )}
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

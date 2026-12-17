import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '../../lib/format';
import type { ProjectFormValues } from '../../schemas/project';
import type { Project, ProjectAbilities } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import ProjectForm from './ProjectForm';

interface ProjectCardProps {
    project: Project;
    abilities: ProjectAbilities;
    timezone?: string;
}

export default function ProjectCard({ project, abilities, timezone = 'Asia/Jakarta' }: ProjectCardProps) {
    const [editing, setEditing] = useState(false);

    const editForm = useForm<ProjectFormValues>({
        name: project.name,
        description: project.description,
        color: project.color,
    });

    const archiveForm = useForm({});

    function startEditing() {
        editForm.setData({
            name: project.name,
            description: project.description,
            color: project.color,
        });
        editForm.clearErrors();
        setEditing(true);
    }

    function submitEdit() {
        editForm.put(`/projects/${project.id}`, {
            preserveScroll: true,
            onSuccess: () => setEditing(false),
        });
    }

    function toggleArchive() {
        const options = { preserveScroll: true };

        if (project.is_archived) {
            archiveForm.delete(`/projects/${project.id}/archive`, options);
        } else {
            archiveForm.post(`/projects/${project.id}/archive`, options);
        }
    }

    const canEdit = abilities.update;
    const canArchive = abilities.archive;

    return (
        <article
            className={`rounded-3xl border border-black/5 bg-white p-6 shadow-card transition-[border-color,box-shadow] duration-200 hover:shadow-card-hover ${
                project.is_archived ? 'opacity-80' : 'hover:border-primary/25'
            }`}
        >
            {editing ? (
                <div className="flex flex-col gap-4">
                    <div className="flex items-center justify-between gap-3">
                        <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Edit proyek
                        </h3>
                        <span className="font-mono text-[11px] text-muted">{project.id.slice(0, 8)}</span>
                    </div>
                    <ProjectForm
                        idPrefix={`edit-${project.id}`}
                        values={editForm.data}
                        onChange={(field, value) => editForm.setData(field, value)}
                        onSubmit={submitEdit}
                        processing={editForm.processing}
                        serverErrors={editForm.errors}
                        submitLabel="Simpan perubahan"
                        submittingLabel="Menyimpan…"
                        onCancel={() => {
                            editForm.clearErrors();
                            setEditing(false);
                        }}
                    />
                </div>
            ) : (
                <div className="flex flex-col gap-3">
                    <div className="flex items-start justify-between gap-3">
                        <div className="flex min-w-0 items-start gap-3">
                            <span
                                className="mt-1 h-4 w-4 shrink-0 rounded-md ring-2 ring-white"
                                style={{ backgroundColor: project.color }}
                                aria-hidden="true"
                            />
                            <div className="min-w-0">
                                <h3 className="truncate font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    {project.name}
                                </h3>
                                <p className="mt-0.5 text-xs text-muted">
                                    Dibuat {formatDate(project.created_at, timezone)} · {project.color}
                                </p>
                            </div>
                        </div>
                        {project.is_archived ? (
                            <Badge tone="warning">Diarsipkan</Badge>
                        ) : (
                            <Badge tone="success">Aktif</Badge>
                        )}
                    </div>

                    <p className="min-h-10 text-sm leading-relaxed text-ink/75">
                        {project.description || <span className="text-muted italic">Belum ada deskripsi.</span>}
                    </p>

                    {(canEdit || canArchive) && (
                        <div className="flex flex-wrap items-center gap-2 border-t border-black/8 pt-3">
                            {canEdit ? (
                                <Button variant="secondary" size="sm" onClick={startEditing}>
                                    Edit
                                </Button>
                            ) : null}
                            {canArchive ? (
                                <Button
                                    variant={project.is_archived ? 'secondary' : 'danger'}
                                    size="sm"
                                    onClick={toggleArchive}
                                    disabled={archiveForm.processing}
                                >
                                    {archiveForm.processing
                                        ? 'Memproses…'
                                        : project.is_archived
                                          ? 'Pulihkan'
                                          : 'Arsipkan'}
                                </Button>
                            ) : null}
                        </div>
                    )}
                </div>
            )}
        </article>
    );
}

import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '../../lib/format';
import {
    DEFAULT_USER_COLOR,
    type WorkspaceUserFormErrors,
    type WorkspaceUserFormValues,
} from '../../schemas/workspaceUser';
import type { Project, Role, WorkspaceUser, WorkspaceUserAbilities } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import UserForm from './UserForm';

interface UserCardProps {
    user: WorkspaceUser;
    roles: Role[];
    projects: Project[];
    abilities: WorkspaceUserAbilities;
    timezone?: string;
}

function getInitials(name: string): string {
    const parts = name
        .trim()
        .split(/\s+/)
        .filter((part) => part.length > 0);

    if (parts.length === 0) {
        return '?';
    }

    return parts
        .slice(0, 2)
        .map((part) => part.charAt(0).toUpperCase())
        .join('');
}

function normalizeColor(color: string): string {
    return /^#[0-9a-fA-F]{6}$/.test(color) ? color : DEFAULT_USER_COLOR;
}

export default function UserCard({ user, roles, projects, abilities, timezone = 'Asia/Jakarta' }: UserCardProps) {
    const [editing, setEditing] = useState(false);

    const editForm = useForm<WorkspaceUserFormValues>({
        name: user.name,
        email: user.email,
        phone: user.phone ?? '',
        color: normalizeColor(user.color),
        role_id: user.role_id,
        password: '',
        is_active: user.is_active,
        project_ids: user.project_ids,
    });

    const editErrors = editForm.errors as WorkspaceUserFormErrors;
    const projectMap = new Map(projects.map((project) => [project.id, project]));
    const phone = user.phone?.trim();
    const joinedAt = formatDate(user.joined_at, timezone);
    const roleLabel = user.role_name || user.role_id;
    const avatarColor = normalizeColor(user.color);

    function startEditing() {
        editForm.setData({
            name: user.name,
            email: user.email,
            phone: user.phone ?? '',
            color: normalizeColor(user.color),
            role_id: user.role_id,
            password: '',
            is_active: user.is_active,
            project_ids: user.project_ids,
        });
        editForm.clearErrors();
        setEditing(true);
    }

    function submitEdit() {
        editForm.transform((data) => ({
            name: data.name,
            phone: data.phone,
            color: data.color,
            role_id: data.role_id,
            is_active: data.is_active,
            project_ids: data.project_ids,
            ...(data.password ? { password: data.password } : {}),
        }));
        editForm.patch(`/people/users/${user.id}`, {
            preserveScroll: true,
            onSuccess: () => setEditing(false),
        });
    }

    return (
        <article
            className={`rounded-3xl border border-black/5 bg-white p-6 shadow-card transition-[border-color,box-shadow] duration-200 hover:shadow-card-hover ${
                editing ? 'border-primary/40' : 'hover:border-primary/25'
            }`}
        >
            {editing ? (
                <div className="flex flex-col gap-4">
                    <div className="flex items-center justify-between gap-3">
                        <div className="min-w-0">
                            <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Edit anggota
                            </h3>
                            <p className="mt-0.5 truncate text-xs text-muted">{user.email}</p>
                        </div>
                        <span className="shrink-0 font-mono text-[11px] text-muted">{user.id.slice(0, 8)}</span>
                    </div>
                    <UserForm
                        idPrefix={`edit-user-${user.id}`}
                        mode="edit"
                        values={editForm.data}
                        onChange={(patch) => editForm.setData((previous) => ({ ...previous, ...patch }))}
                        roles={roles}
                        projects={projects}
                        onSubmit={submitEdit}
                        processing={editForm.processing}
                        serverErrors={editErrors}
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
                    <div className="flex flex-wrap items-start justify-between gap-3">
                        <div className="flex min-w-0 items-start gap-3">
                            <span
                                className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-sm font-bold text-white shadow-sm ring-2 ring-white"
                                style={{ backgroundColor: avatarColor }}
                                aria-hidden="true"
                            >
                                {getInitials(user.name)}
                            </span>
                            <div className="min-w-0">
                                <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                    {user.name}
                                </h3>
                                <p className="mt-0.5 text-xs break-all text-muted">{user.email}</p>
                                {phone ? <p className="mt-0.5 text-xs text-muted">Telepon: {phone}</p> : null}
                                {joinedAt ? (
                                    <p className="mt-0.5 text-[11px] text-muted">Bergabung {joinedAt}</p>
                                ) : null}
                            </div>
                        </div>
                        <div className="flex flex-wrap items-center gap-1.5">
                            <Badge tone="info">{roleLabel}</Badge>
                            {user.is_active ? (
                                <Badge tone="success">Aktif</Badge>
                            ) : (
                                <Badge tone="neutral">Nonaktif</Badge>
                            )}
                        </div>
                    </div>

                    <div className="flex flex-col gap-1.5">
                        <span className="text-xs font-medium text-muted">Proyek</span>
                        {user.project_ids.length === 0 ? (
                            <p className="text-xs text-muted italic">Belum ada proyek</p>
                        ) : (
                            <ul className="flex flex-wrap gap-1.5">
                                {user.project_ids.map((projectId) => {
                                    const project = projectMap.get(projectId);

                                    return (
                                        <li
                                            key={projectId}
                                            className="inline-flex items-center gap-1.5 rounded-full bg-black/[0.055] px-2.5 py-1 text-xs font-medium text-ink/75"
                                        >
                                            <span
                                                className="h-2 w-2 shrink-0 rounded-full"
                                                style={{ backgroundColor: project?.color || '#64748b' }}
                                                aria-hidden="true"
                                            />
                                            <span>{project ? project.name : projectId}</span>
                                            {project?.is_archived ? (
                                                <span className="text-muted">(diarsipkan)</span>
                                            ) : null}
                                        </li>
                                    );
                                })}
                            </ul>
                        )}
                    </div>

                    {abilities.update ? (
                        <div className="flex flex-wrap items-center gap-2 border-t border-black/8 pt-3">
                            <Button variant="secondary" size="sm" onClick={startEditing}>
                                Edit
                            </Button>
                        </div>
                    ) : null}
                </div>
            )}
        </article>
    );
}

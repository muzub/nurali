import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { orderPermissions, type RoleFormErrors, type RoleFormValues } from '../../schemas/role';
import type { PermissionDto, Role } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import RoleForm from './RoleForm';

interface RoleCardProps {
    role: Role;
    permissionCatalog: PermissionDto[];
    canManage: boolean;
}

export default function RoleCard({ role, permissionCatalog, canManage }: RoleCardProps) {
    const [editing, setEditing] = useState(false);
    const [confirmingDelete, setConfirmingDelete] = useState(false);

    const editForm = useForm<RoleFormValues>({
        id: role.id,
        name: role.name,
        description: role.description,
        permissions: orderPermissions(role.permissions, permissionCatalog),
    });

    const deleteForm = useForm<{ role?: string }>({});

    const editErrors = editForm.errors as RoleFormErrors;
    const permissionLabels = new Map(permissionCatalog.map((permission) => [permission.id, permission.label]));
    const canModify = canManage && !role.is_builtin;

    function startEditing() {
        editForm.setData({
            id: role.id,
            name: role.name,
            description: role.description,
            permissions: orderPermissions(role.permissions, permissionCatalog),
        });
        editForm.clearErrors();
        setConfirmingDelete(false);
        setEditing(true);
    }

    function submitEdit() {
        editForm.transform((data) => ({
            name: data.name,
            description: data.description,
            permissions: data.permissions,
        }));
        editForm.put(`/people/roles/${role.id}`, {
            preserveScroll: true,
            onSuccess: () => setEditing(false),
        });
    }

    function confirmDelete() {
        deleteForm.delete(`/people/roles/${role.id}`, {
            preserveScroll: true,
            onSuccess: () => setConfirmingDelete(false),
        });
    }

    function cancelDeleteConfirm() {
        deleteForm.clearErrors();
        setConfirmingDelete(false);
    }

    return (
        <article
            className={`rounded-2xl border bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] transition-colors ${
                editing ? 'border-focus/60' : 'border-line hover:border-focus/60'
            }`}
        >
            {editing ? (
                <div className="flex flex-col gap-4">
                    <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0">
                            <h3 className="font-display text-base font-bold text-ink">Edit role</h3>
                            <p className="mt-0.5 font-mono text-[11px] text-muted">{role.id}</p>
                        </div>
                        <Badge tone={role.is_builtin ? 'info' : 'neutral'}>
                            {role.is_builtin ? 'Bawaan' : 'Kustom'}
                        </Badge>
                    </div>

                    {editErrors.role ? (
                        <p
                            role="alert"
                            className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-800"
                        >
                            {editErrors.role}
                        </p>
                    ) : null}

                    <RoleForm
                        idPrefix={`edit-role-${role.id}`}
                        mode="edit"
                        values={editForm.data}
                        onChange={(patch) => editForm.setData((previous) => ({ ...previous, ...patch }))}
                        permissionCatalog={permissionCatalog}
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
                    <div className="flex flex-col gap-1">
                        <div className="flex flex-wrap items-center gap-2">
                            <h3 className="font-display text-base font-bold break-words text-ink">{role.name}</h3>
                            {role.is_builtin ? <Badge tone="info">Bawaan</Badge> : <Badge tone="neutral">Kustom</Badge>}
                        </div>
                        <p className="font-mono text-[11px] text-muted">{role.id}</p>
                    </div>

                    <p className="min-h-10 text-sm leading-relaxed text-ink/75">
                        {role.description || <span className="text-muted italic">Belum ada deskripsi.</span>}
                    </p>

                    <div className="flex flex-col gap-1.5">
                        <span className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                            Izin ({role.permissions.length})
                        </span>
                        {role.permissions.length === 0 ? (
                            <p className="text-xs text-muted italic">Belum ada izin yang ditetapkan.</p>
                        ) : (
                            <ul className="flex flex-wrap gap-1.5">
                                {role.permissions.map((permissionId) => (
                                    <li
                                        key={permissionId}
                                        title={permissionId}
                                        className="inline-flex items-center rounded-full border border-line bg-canvas px-2.5 py-0.5 text-[11px] font-medium text-ink/80"
                                    >
                                        {permissionLabels.get(permissionId) ?? permissionId}
                                    </li>
                                ))}
                            </ul>
                        )}
                    </div>

                    {canModify ? (
                        <div className="flex flex-col gap-2 border-t border-line/70 pt-3">
                            <div className="flex flex-wrap items-center gap-2">
                                <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={startEditing}
                                    disabled={deleteForm.processing}
                                >
                                    Edit
                                </Button>
                                <Button
                                    variant="danger"
                                    size="sm"
                                    onClick={() => setConfirmingDelete(true)}
                                    disabled={deleteForm.processing}
                                    aria-expanded={confirmingDelete}
                                >
                                    Hapus
                                </Button>
                            </div>

                            {confirmingDelete ? (
                                <div className="flex flex-col gap-2 rounded-xl border border-rose-200 bg-rose-50/60 p-3">
                                    <p className="text-xs leading-relaxed text-rose-900">
                                        Hapus role <span className="font-semibold">{role.name}</span>? Tindakan ini
                                        tidak dapat dibatalkan.
                                    </p>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Button
                                            variant="danger"
                                            size="sm"
                                            onClick={confirmDelete}
                                            disabled={deleteForm.processing}
                                        >
                                            {deleteForm.processing ? 'Menghapus…' : 'Ya, hapus'}
                                        </Button>
                                        <Button
                                            variant="ghost"
                                            size="sm"
                                            onClick={cancelDeleteConfirm}
                                            disabled={deleteForm.processing}
                                        >
                                            Batal
                                        </Button>
                                    </div>
                                </div>
                            ) : null}

                            {deleteForm.errors.role ? (
                                <p role="alert" className="text-xs text-rose-700">
                                    {deleteForm.errors.role}
                                </p>
                            ) : null}
                        </div>
                    ) : null}
                </div>
            )}
        </article>
    );
}

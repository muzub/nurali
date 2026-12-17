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
            className={`rounded-3xl border border-black/5 bg-white p-6 shadow-card transition-[border-color,box-shadow] duration-200 hover:shadow-card-hover ${
                editing ? 'border-primary/40' : 'hover:border-primary/25'
            }`}
        >
            {editing ? (
                <div className="flex flex-col gap-4">
                    <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0">
                            <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Edit role
                            </h3>
                            <p className="mt-0.5 font-mono text-[11px] text-muted">{role.id}</p>
                        </div>
                        <Badge tone={role.is_builtin ? 'info' : 'neutral'}>
                            {role.is_builtin ? 'Bawaan' : 'Kustom'}
                        </Badge>
                    </div>

                    {editErrors.role ? (
                        <p
                            role="alert"
                            className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-800"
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
                            <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                {role.name}
                            </h3>
                            {role.is_builtin ? <Badge tone="info">Bawaan</Badge> : <Badge tone="neutral">Kustom</Badge>}
                        </div>
                        <p className="font-mono text-[11px] text-muted">{role.id}</p>
                    </div>

                    <p className="min-h-10 text-sm leading-relaxed text-ink/75">
                        {role.description || <span className="text-muted italic">Belum ada deskripsi.</span>}
                    </p>

                    <div className="flex flex-col gap-1.5">
                        <span className="text-xs font-medium text-muted">Izin ({role.permissions.length})</span>
                        {role.permissions.length === 0 ? (
                            <p className="text-xs text-muted italic">Belum ada izin yang ditetapkan.</p>
                        ) : (
                            <ul className="flex flex-wrap gap-1.5">
                                {role.permissions.map((permissionId) => (
                                    <li
                                        key={permissionId}
                                        title={permissionId}
                                        className="inline-flex items-center rounded-full bg-black/[0.055] px-2.5 py-1 text-xs font-medium text-ink/75"
                                    >
                                        {permissionLabels.get(permissionId) ?? permissionId}
                                    </li>
                                ))}
                            </ul>
                        )}
                    </div>

                    {canModify ? (
                        <div className="flex flex-col gap-2 border-t border-black/8 pt-3">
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
                                <div className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 p-3.5">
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

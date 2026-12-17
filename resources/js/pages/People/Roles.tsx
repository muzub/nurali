import { Head, useForm } from '@inertiajs/react';

import RoleCard from '../../components/people/RoleCard';
import RoleForm from '../../components/people/RoleForm';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { type RoleFormErrors, type RoleFormValues } from '../../schemas/role';
import type { RolesIndexProps } from '../../types';

export default function Roles({ roles, permission_catalog, abilities }: RolesIndexProps) {
    const createForm = useForm<RoleFormValues>({
        id: '',
        name: '',
        description: '',
        permissions: [],
    });

    const createErrors = createForm.errors as RoleFormErrors;
    const manage = abilities.manage;
    const builtinCount = roles.filter((role) => role.is_builtin).length;
    const customCount = roles.length - builtinCount;

    function submitCreate() {
        createForm.transform((data) => ({
            id: data.id,
            name: data.name,
            description: data.description,
            permissions: data.permissions,
        }));
        createForm.post('/people/roles', {
            preserveScroll: true,
            onSuccess: () => {
                createForm.reset();
                createForm.clearErrors();
            },
        });
    }

    return (
        <>
            <Head title="Roles · Nuralink" />

            <WorkspaceLayout title="Roles" description="Kelola peran dan izin akses anggota workspace.">
                <div className="flex flex-wrap items-center gap-2">
                    <Stat label="Total" value={roles.length} />
                    <Stat label="Bawaan" value={builtinCount} />
                    <Stat label="Kustom" value={customCount} />
                </div>

                <div
                    className={`grid items-start gap-6 ${
                        manage ? 'lg:grid-cols-[minmax(0,1fr)_340px]' : 'grid-cols-1'
                    }`}
                >
                    <section aria-label="Daftar role" className="flex flex-col gap-4">
                        {roles.length === 0 ? (
                            <EmptyState
                                title="Belum ada role"
                                description="Role bawaan dan kustom workspace akan tampil di sini."
                            />
                        ) : (
                            <div className="grid items-start gap-4 md:grid-cols-2">
                                {roles.map((role) => (
                                    <RoleCard
                                        key={role.id}
                                        role={role}
                                        permissionCatalog={permission_catalog}
                                        canManage={manage}
                                    />
                                ))}
                            </div>
                        )}
                    </section>

                    {manage ? (
                        <aside className="rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24">
                            <div className="mb-4">
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Role baru
                                </h2>
                                <p className="mt-1 text-xs text-muted">
                                    Buat role kustom dengan memilih izin yang sesuai. Role bawaan tidak dapat diubah.
                                </p>
                            </div>
                            {createErrors.role ? (
                                <p
                                    role="alert"
                                    className="mb-3 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-800"
                                >
                                    {createErrors.role}
                                </p>
                            ) : null}
                            <RoleForm
                                idPrefix="create-role"
                                mode="create"
                                values={createForm.data}
                                onChange={(patch) => createForm.setData((previous) => ({ ...previous, ...patch }))}
                                permissionCatalog={permission_catalog}
                                onSubmit={submitCreate}
                                processing={createForm.processing}
                                serverErrors={createErrors}
                                submitLabel="Buat role"
                                submittingLabel="Membuat…"
                            />
                        </aside>
                    ) : (
                        <aside className="rounded-3xl border border-black/5 bg-white/75 p-5 text-[13px] leading-relaxed text-muted">
                            Pengelolaan role membutuhkan izin <span className="font-mono">users</span>, jadi formulir
                            role baru dan aksi edit/hapus disembunyikan. Daftar role tetap dapat dilihat.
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

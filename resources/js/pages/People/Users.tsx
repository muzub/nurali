import { Head, useForm } from '@inertiajs/react';

import UserCard from '../../components/people/UserCard';
import UserForm from '../../components/people/UserForm';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import {
    DEFAULT_USER_COLOR,
    type WorkspaceUserFormErrors,
    type WorkspaceUserFormValues,
} from '../../schemas/workspaceUser';
import type { UsersIndexProps } from '../../types';

export default function Users({ users, roles, projects, abilities }: UsersIndexProps) {
    const createForm = useForm<WorkspaceUserFormValues>({
        name: '',
        email: '',
        phone: '',
        color: DEFAULT_USER_COLOR,
        role_id: '',
        password: '',
        is_active: true,
        project_ids: [],
    });

    const createErrors = createForm.errors as WorkspaceUserFormErrors;
    const activeCount = users.filter((user) => user.is_active).length;
    const inactiveCount = users.length - activeCount;

    function submitCreate() {
        createForm.transform((data) => ({
            name: data.name,
            email: data.email,
            phone: data.phone,
            color: data.color,
            role_id: data.role_id,
            password: data.password,
            project_ids: data.project_ids,
        }));
        createForm.post('/people/users', {
            preserveScroll: true,
            onSuccess: () => {
                createForm.reset();
                createForm.clearErrors();
            },
        });
    }

    return (
        <>
            <Head title="Users · Nuralink" />

            <WorkspaceLayout
                title="Users"
                description="Kelola anggota workspace, peran, status aktif, dan penugasan proyek."
            >
                <div className="flex flex-wrap items-center gap-2">
                    <Stat label="Total" value={users.length} />
                    <Stat label="Aktif" value={activeCount} />
                    <Stat label="Nonaktif" value={inactiveCount} />
                </div>

                {!abilities.update ? (
                    <div className="rounded-2xl border border-black/5 bg-black/[0.02] px-4 py-3 text-xs leading-relaxed text-muted">
                        Peran Anda tidak memiliki izin mengubah anggota, jadi tombol edit dan formulir perubahan data
                        disembunyikan.
                    </div>
                ) : null}

                <div
                    className={`grid items-start gap-6 ${
                        abilities.create ? 'lg:grid-cols-[minmax(0,1fr)_340px]' : 'grid-cols-1'
                    }`}
                >
                    <section aria-label="Daftar anggota" className="flex flex-col gap-4">
                        {users.length === 0 ? (
                            <EmptyState
                                title="Belum ada anggota"
                                description={
                                    abilities.create
                                        ? 'Mulai dengan menambahkan anggota pertama ke workspace ini.'
                                        : 'Belum ada anggota yang dapat ditampilkan untuk workspace ini.'
                                }
                            />
                        ) : (
                            <div className="flex flex-col gap-4">
                                {users.map((user) => (
                                    <UserCard
                                        key={user.id}
                                        user={user}
                                        roles={roles}
                                        projects={projects}
                                        abilities={abilities}
                                    />
                                ))}
                            </div>
                        )}
                    </section>

                    {abilities.create ? (
                        <aside className="rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24">
                            <div className="mb-4">
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Anggota baru
                                </h2>
                                <p className="mt-1 text-xs text-muted">
                                    Tambahkan anggota ke workspace ini. Password dapat diatur kemudian jika dikosongkan.
                                </p>
                            </div>
                            <UserForm
                                idPrefix="create-user"
                                mode="create"
                                values={createForm.data}
                                onChange={(patch) => createForm.setData((previous) => ({ ...previous, ...patch }))}
                                roles={roles}
                                projects={projects}
                                onSubmit={submitCreate}
                                processing={createForm.processing}
                                serverErrors={createErrors}
                                submitLabel="Tambah anggota"
                                submittingLabel="Menambahkan…"
                            />
                        </aside>
                    ) : (
                        <aside className="rounded-3xl border border-black/5 bg-white/75 p-5 text-[13px] leading-relaxed text-muted">
                            Peran Anda tidak memiliki izin menambah anggota, jadi formulir anggota baru disembunyikan.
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

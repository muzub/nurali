import { Head, useForm, usePage } from '@inertiajs/react';

import InvitationCard from '../../components/invitations/InvitationCard';
import InvitationForm from '../../components/invitations/InvitationForm';
import LatestInviteLinkCard from '../../components/invitations/LatestInviteLinkCard';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { type InvitationFormErrors, type InvitationFormValues } from '../../schemas/invitations';
import type { InvitationsIndexProps } from '../../types';

type InvitationsFlashProps = {
    flash?: {
        invite_url?: string;
        toast?: string;
    };
    [key: string]: unknown;
};

function normalizeErrors(raw: Record<string, string>): InvitationFormErrors {
    const next: InvitationFormErrors = {};

    for (const [key, value] of Object.entries(raw)) {
        if (typeof value !== 'string' || value.trim() === '') {
            continue;
        }

        if (key === 'email' || key === 'role_id' || key === 'project_ids' || key === 'general') {
            next[key] = value;
        } else if (!next.general) {
            next.general = value;
        }
    }

    return next;
}

export default function Invitations({ invitations, roles, projects, abilities }: InvitationsIndexProps) {
    const page = usePage<InvitationsFlashProps>();
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const rawInviteUrl = typeof flash.invite_url === 'string' ? flash.invite_url.trim() : '';
    const latestInviteUrl = rawInviteUrl !== '' ? rawInviteUrl : null;

    const defaultRoleId = roles.some((role) => role.id === 'content_editor') ? 'content_editor' : '';
    const createForm = useForm<InvitationFormValues>({
        email: '',
        role_id: defaultRoleId,
        project_ids: [],
    });

    const createErrors = normalizeErrors(createForm.errors);
    const pendingInvitations = invitations.filter((invitation) => !invitation.accepted_at);
    const pendingCount = pendingInvitations.length;
    const roleCount = roles.length;

    function submitCreate() {
        createForm.transform((data) => ({
            email: data.email.trim(),
            role_id: data.role_id,
            project_ids: data.project_ids,
        }));
        createForm.post('/people/invitations', {
            preserveScroll: true,
            onSuccess: () => {
                createForm.reset();
                createForm.clearErrors();
            },
        });
    }

    return (
        <>
            <Head title="Invitations · Nuralink" />

            <WorkspaceLayout
                title="Invitations"
                description="Undang staf ke workspace ini dan kelola tautan undangan yang masih pending."
            >
                <div className="flex flex-wrap items-center gap-2">
                    <Stat label="Pending" value={pendingCount} />
                    <Stat label="Role tersedia" value={roleCount} />
                </div>

                {latestInviteUrl ? <LatestInviteLinkCard inviteUrl={latestInviteUrl} /> : null}

                {!abilities.create ? (
                    <div className="rounded-2xl border border-black/5 bg-black/[0.02] px-4 py-3 text-xs leading-relaxed text-muted">
                        Peran Anda tidak memiliki izin membuat undangan, jadi formulir undangan staf disembunyikan.
                    </div>
                ) : null}

                <div
                    className={`grid items-start gap-6 ${
                        abilities.create ? 'lg:grid-cols-[minmax(0,1fr)_360px]' : 'grid-cols-1'
                    }`}
                >
                    <section aria-label="Daftar undangan pending" className="flex flex-col gap-4">
                        {pendingInvitations.length === 0 ? (
                            <EmptyState
                                title="Belum ada undangan pending."
                                description={
                                    abilities.create
                                        ? 'Kirim undangan pertama kepada staf melalui panel Undang staf.'
                                        : 'Undangan yang belum diterima akan tampil di sini.'
                                }
                            />
                        ) : (
                            <div className="flex flex-col gap-4">
                                {pendingInvitations.map((invitation) => (
                                    <InvitationCard key={invitation.id} invitation={invitation} projects={projects} />
                                ))}
                            </div>
                        )}
                    </section>

                    {abilities.create ? (
                        <aside className="rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24">
                            <div className="mb-4">
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Undang staf
                                </h2>
                                <p className="mt-1 text-xs leading-relaxed text-muted">
                                    Kirim undangan aktivasi ke email staf. Mereka akan bergabung dengan role dan proyek
                                    yang dipilih setelah mengaktifkan akun.
                                </p>
                            </div>
                            <InvitationForm
                                idPrefix="create-invitation"
                                values={createForm.data}
                                onChange={(patch) => createForm.setData((previous) => ({ ...previous, ...patch }))}
                                roles={roles}
                                projects={projects}
                                onSubmit={submitCreate}
                                processing={createForm.processing}
                                serverErrors={createErrors}
                            />
                        </aside>
                    ) : (
                        <aside className="rounded-3xl border border-black/5 bg-white/75 p-5 text-[13px] leading-relaxed text-muted">
                            Pengelolaan undangan membutuhkan izin <span className="font-mono">users</span>, jadi
                            formulir undangan baru disembunyikan.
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

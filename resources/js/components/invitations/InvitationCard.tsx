import { router } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '../../lib/format';
import type { Invitation, Project } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';

interface InvitationCardProps {
    invitation: Invitation;
    projects: Project[];
    timezone?: string;
}

type BusyAction = 'resend' | 'delete' | null;

function firstErrorMessage(errors: Record<string, string>): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message ?? 'Aksi gagal diproses. Silakan coba lagi beberapa saat lagi.';
}

export default function InvitationCard({ invitation, projects, timezone = 'Asia/Jakarta' }: InvitationCardProps) {
    const [busyAction, setBusyAction] = useState<BusyAction>(null);
    const [actionError, setActionError] = useState<string | null>(null);
    const [confirmingRevoke, setConfirmingRevoke] = useState(false);

    const projectMap = new Map(projects.map((project) => [project.id, project]));
    const expiresLabel = formatDate(invitation.expires_at, timezone);
    const expiresTime = new Date(invitation.expires_at).getTime();
    const expired = Number.isFinite(expiresTime) && expiresTime < Date.now();
    const roleLabel = invitation.role_name || invitation.role_id;
    const invitedBy = invitation.invited_by_name.trim() || '—';

    function resendInvitation() {
        if (busyAction !== null) {
            return;
        }

        setActionError(null);
        setConfirmingRevoke(false);
        router.post(
            `/people/invitations/${invitation.id}/resend`,
            {},
            {
                preserveScroll: true,
                onStart: () => setBusyAction('resend'),
                onFinish: () => setBusyAction((current) => (current === 'resend' ? null : current)),
                onError: (errors) => setActionError(firstErrorMessage(errors)),
            },
        );
    }

    function revokeInvitation() {
        if (busyAction !== null) {
            return;
        }

        setActionError(null);
        router.delete(`/people/invitations/${invitation.id}`, {
            preserveScroll: true,
            onStart: () => setBusyAction('delete'),
            onFinish: () => setBusyAction((current) => (current === 'delete' ? null : current)),
            onSuccess: () => setConfirmingRevoke(false),
            onError: (errors) => setActionError(firstErrorMessage(errors)),
        });
    }

    function cancelRevoke() {
        if (busyAction !== null) {
            return;
        }

        setConfirmingRevoke(false);
    }

    return (
        <article className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] transition-colors hover:border-focus/60">
            <div className="flex flex-col gap-3">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-1.5">
                            <h3 className="font-display text-base font-bold break-all text-ink">{invitation.email}</h3>
                            <Badge tone="info">{roleLabel}</Badge>
                            {expired ? <Badge tone="warning">Kedaluwarsa</Badge> : null}
                        </div>
                        <p className="mt-1 text-xs text-muted">Diundang oleh {invitedBy}</p>
                        <p className="mt-0.5 text-[11px] text-muted">
                            Kedaluwarsa{' '}
                            {expiresLabel ? (
                                <time dateTime={invitation.expires_at} title={invitation.expires_at}>
                                    {expiresLabel}
                                </time>
                            ) : (
                                '—'
                            )}
                        </p>
                    </div>
                </div>

                <div className="flex flex-col gap-1.5">
                    <span className="text-[11px] font-semibold tracking-wide text-muted uppercase">Proyek</span>
                    {invitation.project_ids.length === 0 ? (
                        <p className="text-xs text-muted italic">Tanpa proyek</p>
                    ) : (
                        <ul className="flex flex-wrap gap-1.5">
                            {invitation.project_ids.map((projectId) => {
                                const project = projectMap.get(projectId);

                                return (
                                    <li
                                        key={projectId}
                                        className="inline-flex items-center gap-1.5 rounded-full border border-line bg-canvas px-2.5 py-0.5 text-[11px] font-medium text-ink/80"
                                    >
                                        <span
                                            className="h-2 w-2 shrink-0 rounded-full"
                                            style={{ backgroundColor: project?.color || '#64748b' }}
                                            aria-hidden="true"
                                        />
                                        <span>{project ? project.name : projectId}</span>
                                        {project?.is_archived ? <span className="text-muted">(diarsipkan)</span> : null}
                                    </li>
                                );
                            })}
                        </ul>
                    )}
                </div>

                {actionError ? (
                    <p
                        role="alert"
                        className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs leading-relaxed text-rose-800"
                    >
                        {actionError}
                    </p>
                ) : null}

                {confirmingRevoke ? (
                    <div className="flex flex-col gap-2 rounded-xl border border-rose-200 bg-rose-50/60 p-3">
                        <p className="text-xs leading-relaxed text-rose-900">
                            Cabut undangan untuk <span className="font-semibold">{invitation.email}</span>? Tautan
                            undangan tidak dapat dipakai lagi.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                variant="danger"
                                size="sm"
                                onClick={revokeInvitation}
                                disabled={busyAction !== null}
                            >
                                {busyAction === 'delete' ? 'Mencabut…' : 'Ya, cabut'}
                            </Button>
                            <Button variant="ghost" size="sm" onClick={cancelRevoke} disabled={busyAction !== null}>
                                Batal
                            </Button>
                        </div>
                    </div>
                ) : (
                    <div className="flex flex-wrap items-center gap-2 border-t border-line/70 pt-3">
                        <Button variant="secondary" size="sm" onClick={resendInvitation} disabled={busyAction !== null}>
                            {busyAction === 'resend' ? 'Mengirim…' : 'Kirim ulang'}
                        </Button>
                        <Button
                            variant="danger"
                            size="sm"
                            onClick={() => {
                                setActionError(null);
                                setConfirmingRevoke(true);
                            }}
                            disabled={busyAction !== null}
                            aria-expanded={confirmingRevoke}
                        >
                            Cabut
                        </Button>
                    </div>
                )}
            </div>
        </article>
    );
}

import { formatDateTime } from '../../lib/format';
import type { Submission } from '../../types';
import Badge from '../ui/Badge';

type Tone = 'neutral' | 'success' | 'info' | 'warning' | 'danger';

function statusTone(status: string): Tone {
    const lowered = status.toLowerCase();

    if (['approved', 'accepted', 'completed', 'success', 'verified', 'active', 'published'].includes(lowered)) {
        return 'success';
    }

    if (['rejected', 'declined', 'expired', 'revoked', 'failed'].includes(lowered)) {
        return 'warning';
    }

    if (['pending', 'received', 'submitted', 'new', 'processing', 'in_review', 'in review'].includes(lowered)) {
        return 'info';
    }

    return 'neutral';
}

const STAGE_LABELS: Record<string, string> = {
    received: 'Diterima',
    in_review: 'Dalam review',
    waiting_for_sender: 'Menunggu jawaban',
    approved: 'Disetujui',
    rejected: 'Ditolak',
    reviewed: 'Ditinjau',
};

function stageTone(stage: string): Tone {
    const lowered = stage.toLowerCase();

    if (lowered === 'approved') {
        return 'success';
    }

    if (lowered === 'rejected') {
        return 'warning';
    }

    if (lowered === 'in_review' || lowered === 'reviewed' || lowered === 'waiting_for_sender') {
        return 'info';
    }

    return 'neutral';
}

export function SubmissionStatusBadge({ status }: { status: string }) {
    const label = status.trim() || '—';

    return <Badge tone={statusTone(label)}>{label}</Badge>;
}

export function ReviewStageBadge({ stage }: { stage: string }) {
    const lowered = stage.trim().toLowerCase();
    const label = STAGE_LABELS[lowered] ?? (stage.trim() || '—');

    return (
        <span title={stage.trim() || undefined}>
            <Badge tone={stageTone(lowered)}>{label}</Badge>
        </span>
    );
}

const SLA_LABELS: Record<string, string> = {
    normal: 'SLA normal',
    warning: 'SLA peringatan',
    breached: 'SLA terlambat',
};

function slaTone(status: string): Tone {
    if (status === 'breached') {
        return 'danger';
    }

    if (status === 'warning') {
        return 'warning';
    }

    return 'success';
}

export function SubmissionSlaBadge({
    submission,
}: {
    submission: Pick<Submission, 'sla_status' | 'sla_elapsed_minutes' | 'sla_remaining_minutes' | 'sla_due_at'>;
}) {
    const status = (submission.sla_status ?? '').trim().toLowerCase();

    if (status === '') {
        return null;
    }

    const parts: string[] = [];
    if (typeof submission.sla_elapsed_minutes === 'number') {
        parts.push(`${Math.max(0, Math.round(submission.sla_elapsed_minutes))} menit terpakai`);
    }
    if (typeof submission.sla_remaining_minutes === 'number') {
        parts.push(`${Math.round(submission.sla_remaining_minutes)} menit tersisa`);
    }
    const due = typeof submission.sla_due_at === 'string' ? formatDateTime(submission.sla_due_at) : '';
    if (due !== '') {
        parts.push(`jatuh tempo ${due}`);
    }

    return (
        <span title={parts.join(' · ') || undefined}>
            <Badge tone={slaTone(status)}>{SLA_LABELS[status] ?? status}</Badge>
        </span>
    );
}

const TICKET_SLA_MODE_LABELS: Record<string, string> = {
    running: 'berjalan',
    paused: 'dijeda',
    stopped: 'berhenti',
};

export function TicketSlaBadge({ submission }: { submission: Pick<Submission, 'ticket_sla'> }) {
    const sla = submission.ticket_sla;

    if (!sla) {
        return null;
    }

    const status = (sla.status ?? '').trim().toLowerCase();
    const mode = (sla.mode ?? '').trim().toLowerCase();
    const modeSuffix = mode === 'running' ? '' : ` (${TICKET_SLA_MODE_LABELS[mode] ?? mode})`;
    const parts: string[] = [
        `${Math.max(0, Math.round(sla.elapsed_minutes))} menit dari target ${sla.target_hours} jam`,
    ];
    const due = typeof sla.due_at === 'string' ? formatDateTime(sla.due_at) : '';
    if (due !== '') {
        parts.push(`jatuh tempo ${due}`);
    }

    return (
        <span title={parts.join(' · ') || undefined}>
            <Badge tone={slaTone(status)}>{`SLA tiket: ${SLA_LABELS[status] ?? status}${modeSuffix}`}</Badge>
        </span>
    );
}

export function AssignedOfficerBadge({
    submission,
}: {
    submission: Pick<Submission, 'assigned_officer_name' | 'assigned_officer_email'>;
}) {
    const name = (submission.assigned_officer_name ?? '').trim();
    const email = (submission.assigned_officer_email ?? '').trim();
    const label = name || email;

    if (label === '') {
        return null;
    }

    return (
        <span title={email || name || undefined}>
            <Badge tone="info">Petugas: {label}</Badge>
        </span>
    );
}

function trimmedTime(value: string | null | undefined): string {
    return typeof value === 'string' ? value.trim() : '';
}

function TicketTimestampBadge({ label, at, tone }: { label: string; at: string; tone: 'success' | 'danger' }) {
    const formatted = formatDateTime(at);

    return (
        <span className="inline-flex flex-wrap items-center gap-1.5">
            <Badge tone={tone}>{label}</Badge>
            <time dateTime={at} title={at} className="text-[11px] text-muted">
                {formatted || at}
            </time>
        </span>
    );
}

export function TicketBadges({
    submission,
}: {
    submission: Pick<Submission, 'has_ticket' | 'checked_in_at' | 'ticket_revoked_at'>;
}) {
    const checkedInAt = trimmedTime(submission.checked_in_at);
    const revokedAt = trimmedTime(submission.ticket_revoked_at);
    const active = Boolean(submission.has_ticket) && checkedInAt === '' && revokedAt === '';

    if (checkedInAt === '' && revokedAt === '' && !active) {
        return null;
    }

    return (
        <>
            {checkedInAt !== '' ? (
                <TicketTimestampBadge tone="success" label="Sudah check-in" at={checkedInAt} />
            ) : null}
            {revokedAt !== '' ? <TicketTimestampBadge tone="danger" label="Tiket dicabut" at={revokedAt} /> : null}
            {active ? <Badge tone="primary">Tiket aktif</Badge> : null}
        </>
    );
}

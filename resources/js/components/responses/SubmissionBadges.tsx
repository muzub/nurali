import { formatDateTime } from '../../lib/format';
import type { Submission } from '../../types';
import Badge from '../ui/Badge';

type Tone = 'neutral' | 'success' | 'info' | 'warning';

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

    if (lowered === 'in_review' || lowered === 'reviewed') {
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

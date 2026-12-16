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

import { exportFormatLabel } from '../../lib/reportExport';
import Badge from '../ui/Badge';

function normalizeStatus(status: string): string {
    return (status || '').trim().toLowerCase();
}

export function ExportFormatBadge({ format }: { format: string }) {
    return <Badge tone="neutral">{exportFormatLabel(format)}</Badge>;
}

export function ExportStatusBadge({ status }: { status: string }) {
    const normalized = normalizeStatus(status);

    if (normalized === 'completed') {
        return <Badge tone="success">completed</Badge>;
    }

    if (normalized === 'failed') {
        return <Badge tone="danger">failed</Badge>;
    }

    return <Badge tone="neutral">{normalized || '—'}</Badge>;
}

import { exportFormatLabel } from '../../lib/reportExport';
import Badge from '../ui/Badge';

const failedBadgeClasses =
    'inline-flex items-center rounded-full bg-rose-50 px-2.5 py-0.5 text-[11px] font-semibold text-rose-800 ring-1 ring-inset ring-rose-200';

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
        return <span className={failedBadgeClasses}>failed</span>;
    }

    return <Badge tone="neutral">{normalized || '—'}</Badge>;
}

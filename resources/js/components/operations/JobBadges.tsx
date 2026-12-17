import { jobKindMeta, jobStatusMeta, type JobStatusGlyph } from '../../lib/operationJobs';
import Badge from '../ui/Badge';

const glyphClasses = 'h-3 w-3 shrink-0';

function StatusGlyph({ glyph }: { glyph: JobStatusGlyph }) {
    switch (glyph) {
        case 'clock':
            return (
                <svg
                    viewBox="0 0 12 12"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    className={glyphClasses}
                    aria-hidden="true"
                >
                    <circle cx="6" cy="6" r="4.25" />
                    <path d="M6 3.5V6l1.7 1.1" />
                </svg>
            );
        case 'progress':
            return (
                <svg
                    viewBox="0 0 12 12"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    className={glyphClasses}
                    aria-hidden="true"
                >
                    <path d="M10.25 6a4.25 4.25 0 1 1-1.3-3.05" />
                    <path d="M9.5 1.3v2.2H7.3" />
                </svg>
            );
        case 'check':
            return (
                <svg
                    viewBox="0 0 12 12"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.7"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    className={glyphClasses}
                    aria-hidden="true"
                >
                    <path d="m2.6 6.3 2.2 2.2 4.6-4.7" />
                </svg>
            );
        case 'cross':
            return (
                <svg
                    viewBox="0 0 12 12"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.6"
                    strokeLinecap="round"
                    className={glyphClasses}
                    aria-hidden="true"
                >
                    <path d="m3.2 3.2 5.6 5.6M8.8 3.2 3.2 8.8" />
                </svg>
            );
        case 'blocked':
            return (
                <svg
                    viewBox="0 0 12 12"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                    className={glyphClasses}
                    aria-hidden="true"
                >
                    <circle cx="6" cy="6" r="4.25" />
                    <path d="M3.8 6h4.4" />
                </svg>
            );
        case 'unknown':
            return (
                <svg
                    viewBox="0 0 12 12"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    className={glyphClasses}
                    aria-hidden="true"
                >
                    <circle cx="6" cy="6" r="4.25" />
                    <path d="M4.7 4.6a1.35 1.35 0 0 1 2.6.5c0 .8-1.3 1-1.3 1.8" />
                    <path d="M6 8.9h.01" strokeWidth="1.8" />
                </svg>
            );
        default:
            return <span aria-hidden="true" className="h-1.5 w-1.5 shrink-0 rounded-full bg-current" />;
    }
}

export function JobKindBadge({ kind }: { kind: string }) {
    const meta = jobKindMeta(kind);

    return <Badge tone={meta.tone}>{meta.label}</Badge>;
}

export function JobStatusBadge({ status }: { status: string }) {
    const meta = jobStatusMeta(status);

    return (
        <Badge tone={meta.tone}>
            <StatusGlyph glyph={meta.glyph} />
            <span>{meta.label}</span>
        </Badge>
    );
}

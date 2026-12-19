import { trashModuleMeta, type TrashModuleTone } from '../../lib/recycleBin';

const toneClasses: Record<TrashModuleTone, string> = {
    emerald:
        'border-[color-mix(in_srgb,var(--success)_26%,var(--border))] bg-[color-mix(in_srgb,var(--success)_10%,var(--surface))] text-[var(--success-ink)]',
    sky: 'border-[color-mix(in_srgb,var(--accent)_26%,var(--border))] bg-[color-mix(in_srgb,var(--accent)_10%,var(--surface))] text-[var(--accent-text)]',
    amber: 'border-[color-mix(in_srgb,var(--warning)_26%,var(--border))] bg-[color-mix(in_srgb,var(--warning)_10%,var(--surface))] text-[var(--warning-ink)]',
    violet: 'border-[color-mix(in_srgb,var(--accent)_26%,var(--border))] bg-[color-mix(in_srgb,var(--accent)_10%,var(--surface))] text-[var(--accent-text)]',
    neutral: 'border-[var(--border)] bg-[var(--surface-2)] text-muted',
};

function ModuleIcon({ module }: { module: string }) {
    const normalized = module.trim().toLowerCase();

    if (normalized === 'pages' || normalized === 'page') {
        return (
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
                className="h-3.5 w-3.5 shrink-0"
                aria-hidden="true"
            >
                <rect x="5" y="3.5" width="14" height="17" rx="2.5" />
                <path d="M9 9h6M9 12.5h6M9 16h3.5" />
            </svg>
        );
    }

    if (normalized === 'links' || normalized === 'link') {
        return (
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
                className="h-3.5 w-3.5 shrink-0"
                aria-hidden="true"
            >
                <path d="M10.4 13.6a4 4 0 0 0 5.7 0l2.2-2.2a4 4 0 0 0-5.7-5.7l-1.1 1.1" />
                <path d="M13.6 10.4a4 4 0 0 0-5.7 0l-2.2 2.2a4 4 0 0 0 5.7 5.7l1.1-1.1" />
            </svg>
        );
    }

    if (
        normalized === 'masters' ||
        normalized === 'master' ||
        normalized === 'masterdata' ||
        normalized === 'dataset' ||
        normalized === 'datasets'
    ) {
        return (
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
                className="h-3.5 w-3.5 shrink-0"
                aria-hidden="true"
            >
                <ellipse cx="12" cy="6" rx="6.5" ry="2.6" />
                <path d="M5.5 6v6c0 1.45 2.9 2.6 6.5 2.6s6.5-1.15 6.5-2.6V6" />
                <path d="M5.5 12v6c0 1.45 2.9 2.6 6.5 2.6s6.5-1.15 6.5-2.6v-6" />
            </svg>
        );
    }

    if (normalized === 'microsites' || normalized === 'microsite') {
        return (
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
                className="h-3.5 w-3.5 shrink-0"
                aria-hidden="true"
            >
                <circle cx="12" cy="12" r="8.5" />
                <path d="M3.5 12h17" />
                <path d="M12 3.5c2.4 2.3 3.6 5.2 3.6 8.5s-1.2 6.2-3.6 8.5c-2.4-2.3-3.6-5.2-3.6-8.5s1.2-6.2 3.6-8.5Z" />
            </svg>
        );
    }

    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-3.5 w-3.5 shrink-0"
            aria-hidden="true"
        >
            <path d="M4.5 7.5 12 4l7.5 3.5v9L12 20l-7.5-3.5v-9Z" />
            <path d="M4.5 7.5 12 11l7.5-3.5M12 11v9" />
        </svg>
    );
}

export default function TrashModuleBadge({ module }: { module: string | null | undefined }) {
    const meta = trashModuleMeta(module);

    return (
        <span
            className={`inline-flex items-center gap-1 rounded-[var(--r-sm)] border px-2.5 py-1 text-xs leading-none font-medium whitespace-nowrap ${toneClasses[meta.tone]}`}
        >
            <ModuleIcon module={module ?? ''} />
            {meta.label}
        </span>
    );
}

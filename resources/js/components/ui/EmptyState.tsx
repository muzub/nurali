import type { ReactNode } from 'react';

export default function EmptyState({
    title,
    description,
    action,
}: {
    title: string;
    description: string;
    action?: ReactNode;
}) {
    return (
        <div className="surface-inset flex flex-col items-center justify-center gap-2 border-dashed px-6 py-12 text-center">
            <div
                className="mb-2 flex h-12 w-12 items-center justify-center rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] text-[var(--primary)]"
                aria-hidden="true"
            >
                <svg viewBox="0 0 24 24" fill="none" className="h-5 w-5" stroke="currentColor" strokeWidth="1.8">
                    <path
                        d="M4 7.5A2.5 2.5 0 0 1 6.5 5h3.2l1.8 2H17.5A2.5 2.5 0 0 1 20 9.5v7A2.5 2.5 0 0 1 17.5 19h-11A2.5 2.5 0 0 1 4 16.5v-9Z"
                        strokeLinejoin="round"
                    />
                </svg>
            </div>
            <h3 className="font-display text-lg text-ink">{title}</h3>
            <p className="max-w-sm text-sm leading-relaxed text-muted">{description}</p>
            {action ? <div className="mt-3">{action}</div> : null}
        </div>
    );
}

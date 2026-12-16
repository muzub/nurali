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
        <div className="flex flex-col items-center justify-center gap-2 rounded-2xl border border-dashed border-line bg-white/70 px-6 py-12 text-center">
            <div
                className="flex h-11 w-11 items-center justify-center rounded-xl bg-canvas text-primary ring-1 ring-line"
                aria-hidden="true"
            >
                <svg viewBox="0 0 24 24" fill="none" className="h-5 w-5" stroke="currentColor" strokeWidth="1.8">
                    <path d="M4 7.5A2.5 2.5 0 0 1 6.5 5h3.2l1.8 2H17.5A2.5 2.5 0 0 1 20 9.5v7A2.5 2.5 0 0 1 17.5 19h-11A2.5 2.5 0 0 1 4 16.5v-9Z" />
                </svg>
            </div>
            <h3 className="font-display text-base font-bold text-ink">{title}</h3>
            <p className="max-w-sm text-sm text-muted">{description}</p>
            {action ? <div className="mt-2">{action}</div> : null}
        </div>
    );
}

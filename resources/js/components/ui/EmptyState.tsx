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
        <div className="flex flex-col items-center justify-center gap-2 rounded-3xl border border-dashed border-black/10 bg-white/70 px-6 py-14 text-center">
            <div
                className="mb-2 flex h-14 w-14 items-center justify-center rounded-full bg-gradient-to-b from-primary/10 to-primary/5 text-primary ring-1 ring-primary/10"
                aria-hidden="true"
            >
                <svg viewBox="0 0 24 24" fill="none" className="h-6 w-6" stroke="currentColor" strokeWidth="1.7">
                    <path
                        d="M4 7.5A2.5 2.5 0 0 1 6.5 5h3.2l1.8 2H17.5A2.5 2.5 0 0 1 20 9.5v7A2.5 2.5 0 0 1 17.5 19h-11A2.5 2.5 0 0 1 4 16.5v-9Z"
                        strokeLinejoin="round"
                    />
                </svg>
            </div>
            <h3 className="text-[17px] leading-snug font-semibold tracking-[-0.015em] text-ink">{title}</h3>
            <p className="max-w-sm text-sm leading-relaxed text-muted">{description}</p>
            {action ? <div className="mt-3">{action}</div> : null}
        </div>
    );
}

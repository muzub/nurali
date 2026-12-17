import type { ReactNode } from 'react';

import Button from '../ui/Button';

export const micrositeCardClasses = 'card-surface p-6';

export const micrositeSelectClasses = 'select-field h-11';

export function MicrositeSection({
    title,
    description,
    action,
    children,
}: {
    title: string;
    description?: string;
    action?: ReactNode;
    children: ReactNode;
}) {
    return (
        <section className={micrositeCardClasses}>
            <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        {title}
                    </h2>
                    {description ? <p className="mt-1 text-xs leading-relaxed text-muted">{description}</p> : null}
                </div>
                {action ? <div className="shrink-0">{action}</div> : null}
            </div>
            {children}
        </section>
    );
}

export function MicrositeErrorBanner({
    message,
    conflict = false,
    onReload,
}: {
    message?: string | null;
    conflict?: boolean;
    onReload?: () => void;
}) {
    if (!message) {
        return null;
    }

    return (
        <div
            role="alert"
            className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-800"
        >
            <p className="leading-relaxed">{message}</p>
            {conflict && onReload ? (
                <div>
                    <Button type="button" variant="secondary" size="sm" onClick={onReload}>
                        Muat ulang halaman
                    </Button>
                </div>
            ) : null}
        </div>
    );
}

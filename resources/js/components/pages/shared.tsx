import type { ReactNode } from 'react';

import Button from '../ui/Button';

export const pageCardClasses = 'rounded-3xl border border-black/5 bg-white p-6 shadow-card';

export const pageSelectClasses = 'select-field h-11';

export function PageSection({
    title,
    description,
    children,
}: {
    title: string;
    description?: string;
    children: ReactNode;
}) {
    return (
        <section className={pageCardClasses}>
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    {title}
                </h2>
                {description ? <p className="mt-1 text-xs leading-relaxed text-muted">{description}</p> : null}
            </div>
            {children}
        </section>
    );
}

export function PageErrorBanner({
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

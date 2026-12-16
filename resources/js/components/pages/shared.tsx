import type { ReactNode } from 'react';

import Button from '../ui/Button';

export const pageCardClasses = 'rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]';

export const pageSelectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas disabled:text-muted';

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
                <h2 className="font-display text-base font-bold text-ink">{title}</h2>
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
            className="flex flex-col gap-2 rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-xs text-rose-800"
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

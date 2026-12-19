import type { ReactNode } from 'react';

import BrandMark from '../ui/BrandMark';

interface AuthShellProps {
    title: string;
    description: ReactNode;
    children: ReactNode;
    footer?: ReactNode;
    width?: 'md' | 'lg';
}

/**
 * Shared frame for password recovery, invitation activation and other public auth cards:
 * cool canvas, subtle top accent, crisp surface card, restrained typography.
 */
export default function AuthShell({ title, description, children, footer, width = 'md' }: AuthShellProps) {
    const maxWidth = width === 'lg' ? 'max-w-xl' : 'max-w-md';

    return (
        <div className="relative flex min-h-screen items-center justify-center bg-canvas px-4 py-10 font-sans text-ink">
            <div className="pointer-events-none absolute inset-x-0 top-0 h-1 bg-primary" aria-hidden="true" />

            <div className={`relative w-full ${maxWidth}`}>
                <div className="mb-6 flex items-center justify-center gap-2.5">
                    <BrandMark />
                    <span className="font-display text-lg text-ink">Nuralink</span>
                </div>

                <main className="card-surface animate-scale-in p-6 sm:p-8">
                    <div className={footer ? 'mb-6' : 'mb-0'}>
                        <h1 className="font-display text-4xl break-words text-ink">{title}</h1>
                        <div className="mt-2 text-sm leading-relaxed text-muted">{description}</div>
                    </div>

                    {children}
                </main>

                {footer ? <div className="mt-6 text-center text-sm text-muted">{footer}</div> : null}
            </div>
        </div>
    );
}

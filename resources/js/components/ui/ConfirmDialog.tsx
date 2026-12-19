import { useEffect, useId, useRef, type KeyboardEvent, type ReactNode } from 'react';

import Button from './Button';

type ConfirmTone = 'primary' | 'danger';

interface ConfirmDialogProps {
    tone?: ConfirmTone;
    icon: ReactNode;
    title: string;
    description: ReactNode;
    children?: ReactNode;
    error?: string | null;
    errorAction?: ReactNode;
    busy?: boolean;
    confirmLabel: string;
    busyLabel: string;
    cancelLabel?: string;
    confirmDisabled?: boolean;
    onConfirm: () => void;
    onClose: () => void;
}

const FOCUSABLE_SELECTOR =
    'button:not([disabled]), input:not([disabled]), [href], select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

const iconToneClasses: Record<ConfirmTone, string> = {
    primary: 'bg-primary/10 text-primary ring-primary/15',
    danger: 'bg-rose-50 text-rose-700 ring-rose-200/70',
};

// Accessible confirmation sheet (HIG alerts): bottom sheet on mobile, centered dialog on `sm+`,
// with focus trap, focus restore, body scroll lock and Escape/backdrop close while idle.
export default function ConfirmDialog({
    tone = 'primary',
    icon,
    title,
    description,
    children,
    error = null,
    errorAction,
    busy = false,
    confirmLabel,
    busyLabel,
    cancelLabel = 'Batal',
    confirmDisabled = false,
    onConfirm,
    onClose,
}: ConfirmDialogProps) {
    const titleId = useId();
    const descriptionId = useId();
    const dialogRef = useRef<HTMLDivElement>(null);
    const previousFocusRef = useRef<HTMLElement | null>(null);

    useEffect(() => {
        previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        const previousOverflow = document.body.style.overflow;
        document.body.style.overflow = 'hidden';
        const focusTimer = window.setTimeout(() => dialogRef.current?.focus(), 0);

        return () => {
            window.clearTimeout(focusTimer);
            document.body.style.overflow = previousOverflow;

            if (previousFocusRef.current?.isConnected) {
                previousFocusRef.current.focus();
            }
        };
    }, []);

    function requestClose() {
        if (busy) {
            return;
        }

        onClose();
    }

    function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (event.key === 'Escape') {
            event.preventDefault();
            requestClose();

            return;
        }

        if (event.key !== 'Tab') {
            return;
        }

        const container = dialogRef.current;

        if (!container) {
            return;
        }

        const focusable = Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));

        if (focusable.length === 0) {
            event.preventDefault();
            container.focus();

            return;
        }

        const first = focusable[0];
        const last = focusable[focusable.length - 1];

        if (!container.contains(document.activeElement)) {
            event.preventDefault();
            first.focus();
        } else if (event.shiftKey && (document.activeElement === first || document.activeElement === container)) {
            event.preventDefault();
            last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
            event.preventDefault();
            first.focus();
        }
    }

    return (
        <div
            className="animate-fade-in fixed inset-0 z-50 flex items-end justify-center bg-black/25 p-0 backdrop-blur-md sm:items-center sm:p-4"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) {
                    requestClose();
                }
            }}
        >
            <div
                ref={dialogRef}
                role="alertdialog"
                aria-modal="true"
                aria-labelledby={titleId}
                aria-describedby={descriptionId}
                aria-busy={busy || undefined}
                tabIndex={-1}
                onKeyDown={handleKeyDown}
                className="animate-scale-in relative flex max-h-[92vh] w-full max-w-md flex-col gap-5 overflow-y-auto rounded-t-[28px] bg-white p-6 shadow-modal ring-1 ring-black/5 outline-none sm:rounded-[28px] sm:p-7"
            >
                <div className="flex items-start gap-3.5">
                    <span
                        aria-hidden="true"
                        className={`flex h-11 w-11 shrink-0 items-center justify-center rounded-full ring-1 ${iconToneClasses[tone]}`}
                    >
                        {icon}
                    </span>
                    <div className="min-w-0">
                        <h2
                            id={titleId}
                            className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink"
                        >
                            {title}
                        </h2>
                        <p id={descriptionId} className="mt-1.5 text-[15px] leading-relaxed text-muted">
                            {description}
                        </p>
                    </div>
                </div>

                {children}

                {error !== null && error !== '' ? (
                    <div
                        role="alert"
                        className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                    >
                        <p>{error}</p>
                        {errorAction ? <div>{errorAction}</div> : null}
                    </div>
                ) : null}

                <div className="flex flex-col-reverse gap-2 sm:flex-row sm:items-center sm:justify-end">
                    <Button type="button" variant="secondary" onClick={requestClose} disabled={busy}>
                        {cancelLabel}
                    </Button>
                    <Button
                        type="button"
                        variant={tone === 'danger' ? 'danger' : 'primary'}
                        onClick={onConfirm}
                        disabled={busy || confirmDisabled}
                        aria-busy={busy || undefined}
                    >
                        {busy ? busyLabel : confirmLabel}
                    </Button>
                </div>
            </div>
        </div>
    );
}

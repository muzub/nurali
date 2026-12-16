import type { InputHTMLAttributes, ReactNode, TextareaHTMLAttributes } from 'react';

interface FieldShellProps {
    id: string;
    label: string;
    error?: string;
    hint?: string;
    children: ReactNode;
}

export function FieldShell({ id, label, error, hint, children }: FieldShellProps) {
    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={id} className="text-xs font-semibold tracking-wide text-ink/80 uppercase">
                {label}
            </label>
            {children}
            {error ? (
                <p id={`${id}-error`} role="alert" className="text-xs text-rose-700">
                    {error}
                </p>
            ) : hint ? (
                <p className="text-xs text-muted">{hint}</p>
            ) : null}
        </div>
    );
}

const controlClasses =
    'w-full rounded-lg border border-line bg-white px-3 text-sm text-ink placeholder:text-muted/70 transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas';

interface TextFieldProps extends InputHTMLAttributes<HTMLInputElement> {
    id: string;
    label: string;
    error?: string;
    hint?: string;
}

export function TextField({ id, label, error, hint, className = '', ...props }: TextFieldProps) {
    return (
        <FieldShell id={id} label={label} error={error} hint={hint}>
            <input
                id={id}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? `${id}-error` : undefined}
                className={`${controlClasses} h-10 ${className}`}
                {...props}
            />
        </FieldShell>
    );
}

interface TextareaFieldProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
    id: string;
    label: string;
    error?: string;
    hint?: string;
}

export function TextareaField({ id, label, error, hint, className = '', rows = 3, ...props }: TextareaFieldProps) {
    return (
        <FieldShell id={id} label={label} error={error} hint={hint}>
            <textarea
                id={id}
                rows={rows}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? `${id}-error` : undefined}
                className={`${controlClasses} py-2 ${className}`}
                {...props}
            />
        </FieldShell>
    );
}

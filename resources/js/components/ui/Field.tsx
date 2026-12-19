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
        <div className="flex flex-col">
            <label htmlFor={id} className="field-label">
                {label}
            </label>
            {children}
            {error ? (
                <p id={`${id}-error`} role="alert" className="mt-1.5 text-xs leading-snug text-[var(--danger-ink)]">
                    {error}
                </p>
            ) : hint ? (
                <p className="mt-1.5 text-xs leading-snug text-muted">{hint}</p>
            ) : null}
        </div>
    );
}

const controlClasses = 'input-field';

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
                className={`${controlClasses} h-11 ${className}`}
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
                className={`${controlClasses} min-h-[92px] py-2.5 leading-relaxed ${className}`}
                {...props}
            />
        </FieldShell>
    );
}

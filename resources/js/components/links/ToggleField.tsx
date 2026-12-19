interface ToggleFieldProps {
    id: string;
    label: string;
    description?: string;
    checked: boolean;
    onChange: (checked: boolean) => void;
    disabled?: boolean;
}

export default function ToggleField({ id, label, description, checked, onChange, disabled = false }: ToggleFieldProps) {
    return (
        <div className="flex items-center justify-between gap-3 surface-inset px-3 py-2.5">
            <span className="flex min-w-0 flex-col">
                <span id={`${id}-label`} className="text-sm font-medium text-ink">
                    {label}
                </span>
                {description ? (
                    <span id={`${id}-description`} className="text-xs leading-relaxed text-muted">
                        {description}
                    </span>
                ) : null}
            </span>
            <button
                id={id}
                type="button"
                role="switch"
                aria-checked={checked}
                aria-labelledby={`${id}-label`}
                aria-describedby={description ? `${id}-description` : undefined}
                disabled={disabled}
                onClick={() => onChange(!checked)}
                className={`relative inline-flex h-7 w-12 shrink-0 items-center rounded-full border transition-colors duration-150 before:absolute before:-inset-2 before:content-[''] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-50 ${
                    checked ? 'border-transparent bg-primary' : 'border-[var(--border)] bg-[var(--surface-2)]'
                }`}
            >
                <span
                    aria-hidden="true"
                    className={`inline-block h-5 w-5 rounded-full border border-[var(--border)] shadow-sm transition-transform duration-150 ease-[var(--ease)] ${
                        checked
                            ? 'translate-x-[26px] bg-[var(--primary-contrast)]'
                            : 'translate-x-0.5 bg-[var(--surface)]'
                    }`}
                />
            </button>
        </div>
    );
}

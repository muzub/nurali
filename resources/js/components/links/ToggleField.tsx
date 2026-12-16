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
        <div className="flex items-center justify-between gap-3 rounded-xl border border-line bg-canvas/60 px-3 py-2.5">
            <span className="flex min-w-0 flex-col">
                <span id={`${id}-label`} className="text-sm font-medium text-ink">
                    {label}
                </span>
                {description ? <span className="text-xs leading-relaxed text-muted">{description}</span> : null}
            </span>
            <button
                id={id}
                type="button"
                role="switch"
                aria-checked={checked}
                aria-labelledby={`${id}-label`}
                disabled={disabled}
                onClick={() => onChange(!checked)}
                className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-50 ${
                    checked ? 'border-primary bg-primary' : 'border-line bg-line/80'
                }`}
            >
                <span
                    aria-hidden="true"
                    className={`inline-block h-4 w-4 rounded-full bg-white shadow-sm transition-transform ${
                        checked ? 'translate-x-6' : 'translate-x-1'
                    }`}
                />
            </button>
        </div>
    );
}

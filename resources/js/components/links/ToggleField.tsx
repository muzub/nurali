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
        <div className="flex items-center justify-between gap-3 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5">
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
                className={`relative inline-flex h-7 w-12 shrink-0 items-center rounded-full border transition-colors duration-200 before:absolute before:-inset-2 before:content-[''] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-50 ${
                    checked ? 'border-transparent bg-primary' : 'border-transparent bg-black/15'
                }`}
            >
                <span
                    aria-hidden="true"
                    className={`inline-block h-5 w-5 rounded-full bg-white shadow-[0_1px_3px_rgba(0,0,0,0.25)] transition-transform duration-200 ease-apple ${
                        checked ? 'translate-x-[26px]' : 'translate-x-0.5'
                    }`}
                />
            </button>
        </div>
    );
}

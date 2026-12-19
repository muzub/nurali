import type { PublicAnswerValue } from '../../schemas/publicPage';
import type { PageField } from '../../types';

const inputClasses = 'input-field h-11';

const textareaClasses = 'input-field min-h-[92px] py-2.5 leading-relaxed';

interface PublicFormFieldProps {
    field: PageField;
    value: PublicAnswerValue | undefined;
    error?: string;
    disabled: boolean;
    onChange: (value: PublicAnswerValue) => void;
}

export default function PublicFormField({ field, value, error, disabled, onChange }: PublicFormFieldProps) {
    const controlId = `public-field-${field.id}`;
    const errorId = `${controlId}-error`;
    const descriptionId = field.description ? `${controlId}-description` : undefined;
    const describedBy = error ? errorId : descriptionId;
    const requiredMark = field.required ? <span className="text-rose-600"> *</span> : null;
    const options = field.options ?? [];

    if (field.type === 'break') {
        return <hr className="border-black/8" />;
    }

    if (field.type === 'heading') {
        return (
            <div className="flex flex-col gap-1">
                <h2 className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] break-words text-ink">
                    {field.label}
                </h2>
                {field.description ? <p className="text-sm leading-relaxed text-muted">{field.description}</p> : null}
            </div>
        );
    }

    if (field.type === 'markdown') {
        return (
            <div className="flex flex-col gap-1">
                <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-ink/85">{field.label}</p>
                {field.description ? <p className="text-xs leading-relaxed text-muted">{field.description}</p> : null}
            </div>
        );
    }

    if (field.type === 'terms') {
        return (
            <div className="flex flex-col gap-1.5">
                <label className="flex items-start gap-2.5 text-sm leading-relaxed text-ink">
                    <input
                        id={controlId}
                        type="checkbox"
                        checked={value === true}
                        onChange={(event) => onChange(event.target.checked)}
                        disabled={disabled}
                        aria-invalid={error ? true : undefined}
                        aria-describedby={describedBy}
                        className="mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                    />
                    <span>
                        {field.label || 'Persetujuan'}
                        {requiredMark}
                    </span>
                </label>
                {field.description ? (
                    <p id={descriptionId} className="pl-6 text-xs leading-relaxed text-muted">
                        {field.description}
                    </p>
                ) : null}
                {error ? (
                    <p id={errorId} role="alert" className="pl-6 text-xs text-rose-700">
                        {error}
                    </p>
                ) : null}
            </div>
        );
    }

    if (field.type === 'checkboxes') {
        const selected = Array.isArray(value) ? value : [];

        function toggle(label: string, checked: boolean) {
            if (checked) {
                onChange(selected.includes(label) ? selected : [...selected, label]);
            } else {
                onChange(selected.filter((item) => item !== label));
            }
        }

        return (
            <fieldset className="flex flex-col gap-1.5">
                <legend className="text-[12.5px] font-medium text-ink">
                    {field.label}
                    {requiredMark}
                </legend>
                {field.description ? (
                    <p id={descriptionId} className="text-xs leading-relaxed text-muted">
                        {field.description}
                    </p>
                ) : null}
                <div className="mt-1 flex flex-col gap-2">
                    {options.length === 0 ? (
                        <p className="text-xs text-muted">Belum ada pilihan.</p>
                    ) : (
                        options.map((option, optionIndex) => {
                            const checked = selected.includes(option.label);

                            return (
                                <label
                                    key={option.id || `${option.label}-${optionIndex}`}
                                    className="flex items-center gap-2.5 text-sm text-ink"
                                >
                                    <input
                                        type="checkbox"
                                        checked={checked}
                                        onChange={(event) => toggle(option.label, event.target.checked)}
                                        disabled={disabled}
                                        aria-describedby={describedBy}
                                        className="h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                                    />
                                    <span>{option.label}</span>
                                </label>
                            );
                        })
                    )}
                </div>
                {error ? (
                    <p id={errorId} role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                ) : null}
            </fieldset>
        );
    }

    if (field.type === 'choice') {
        const current = typeof value === 'string' ? value : '';

        return (
            <fieldset className="flex flex-col gap-1.5">
                <legend className="text-[12.5px] font-medium text-ink">
                    {field.label}
                    {requiredMark}
                </legend>
                {field.description ? (
                    <p id={descriptionId} className="text-xs leading-relaxed text-muted">
                        {field.description}
                    </p>
                ) : null}
                <div className="mt-1 flex flex-col gap-2">
                    {options.length === 0 ? (
                        <p className="text-xs text-muted">Belum ada pilihan.</p>
                    ) : (
                        options.map((option, optionIndex) => (
                            <label
                                key={option.id || `${option.label}-${optionIndex}`}
                                className="flex items-center gap-2.5 text-sm text-ink"
                            >
                                <input
                                    type="radio"
                                    name={`public-radio-${field.id}`}
                                    value={option.label}
                                    checked={current === option.label}
                                    onChange={() => onChange(option.label)}
                                    disabled={disabled}
                                    aria-describedby={describedBy}
                                    className="h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                                />
                                <span>{option.label}</span>
                            </label>
                        ))
                    )}
                </div>
                {error ? (
                    <p id={errorId} role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                ) : null}
            </fieldset>
        );
    }

    if (field.type === 'rating') {
        const current = typeof value === 'string' ? value : '';

        return (
            <div className="flex flex-col gap-1.5">
                <span id={`${controlId}-label`} className="text-[12.5px] font-medium text-ink">
                    {field.label}
                    {requiredMark}
                </span>
                {field.description ? (
                    <p id={descriptionId} className="text-xs leading-relaxed text-muted">
                        {field.description}
                    </p>
                ) : null}
                <div
                    id={controlId}
                    role="group"
                    aria-labelledby={`${controlId}-label`}
                    aria-describedby={describedBy}
                    className="mt-1 flex flex-wrap items-center gap-1.5"
                >
                    {[1, 2, 3, 4, 5].map((number) => {
                        const ratingValue = String(number);
                        const active = current === ratingValue;

                        return (
                            <button
                                key={number}
                                type="button"
                                aria-pressed={active}
                                disabled={disabled}
                                onClick={() => onChange(active && !field.required ? '' : ratingValue)}
                                className={`h-11 w-11 rounded-[var(--r-md)] border text-[15px] font-semibold transition-[background-color,border-color,box-shadow,transform] duration-150 active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-60 ${
                                    active
                                        ? 'border-transparent bg-primary text-[var(--primary-contrast)] shadow-sm'
                                        : 'border-black/5 bg-white text-ink hover:border-primary/25 hover:bg-black/[0.02]'
                                }`}
                            >
                                {number}
                            </button>
                        );
                    })}
                    {current !== '' ? <span className="ml-1 text-xs text-muted">{current} / 5</span> : null}
                </div>
                {error ? (
                    <p id={errorId} role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                ) : null}
            </div>
        );
    }

    if (field.type === 'dropdown') {
        const current = typeof value === 'string' ? value : '';

        return (
            <div className="flex flex-col gap-1.5">
                <label htmlFor={controlId} className="text-[12.5px] font-medium text-ink">
                    {field.label}
                    {requiredMark}
                </label>
                {field.description ? (
                    <p id={descriptionId} className="text-xs leading-relaxed text-muted">
                        {field.description}
                    </p>
                ) : null}
                <select
                    id={controlId}
                    value={current}
                    onChange={(event) => onChange(event.target.value)}
                    disabled={disabled}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={describedBy}
                    className="select-field h-11"
                >
                    <option value="">{field.placeholder || 'Pilih…'}</option>
                    {options.map((option, optionIndex) => (
                        <option key={option.id || `${option.label}-${optionIndex}`} value={option.label}>
                            {option.label}
                        </option>
                    ))}
                </select>
                {error ? (
                    <p id={errorId} role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                ) : null}
            </div>
        );
    }

    if (field.type === 'paragraph') {
        const current = typeof value === 'string' ? value : '';

        return (
            <div className="flex flex-col gap-1.5">
                <label htmlFor={controlId} className="text-[12.5px] font-medium text-ink">
                    {field.label}
                    {requiredMark}
                </label>
                {field.description ? (
                    <p id={descriptionId} className="text-xs leading-relaxed text-muted">
                        {field.description}
                    </p>
                ) : null}
                <textarea
                    id={controlId}
                    rows={4}
                    value={current}
                    onChange={(event) => onChange(event.target.value)}
                    placeholder={field.placeholder}
                    disabled={disabled}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={describedBy}
                    className={textareaClasses}
                />
                {error ? (
                    <p id={errorId} role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                ) : null}
            </div>
        );
    }

    const current = typeof value === 'string' ? value : '';
    let inputType = 'text';
    let inputMode: 'text' | 'decimal' | 'tel' | 'numeric' | undefined;
    let autoComplete = 'off';
    let step: string | undefined;

    if (field.type === 'email') {
        inputType = 'email';
        autoComplete = 'email';
    } else if (field.type === 'number') {
        inputType = 'number';
        inputMode = 'decimal';
        step = 'any';
    } else if (field.type === 'date') {
        inputType = 'date';
    } else if (field.type === 'phone') {
        inputType = 'tel';
        inputMode = 'tel';
        autoComplete = 'tel';
    } else if (field.type === 'pin') {
        inputType = 'password';
        inputMode = 'numeric';
        autoComplete = 'off';
    }

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={controlId} className="text-[12.5px] font-medium text-ink">
                {field.label}
                {requiredMark}
            </label>
            {field.description ? (
                <p id={descriptionId} className="text-xs leading-relaxed text-muted">
                    {field.description}
                </p>
            ) : null}
            <input
                id={controlId}
                type={inputType}
                value={current}
                onChange={(event) => onChange(event.target.value)}
                placeholder={field.placeholder}
                disabled={disabled}
                inputMode={inputMode}
                autoComplete={autoComplete}
                step={step}
                aria-invalid={error ? true : undefined}
                aria-describedby={describedBy}
                className={inputClasses}
            />
            {error ? (
                <p id={errorId} role="alert" className="text-xs text-rose-700">
                    {error}
                </p>
            ) : null}
        </div>
    );
}

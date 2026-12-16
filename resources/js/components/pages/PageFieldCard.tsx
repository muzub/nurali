import {
    PAGE_FIELD_TYPES,
    createChoice,
    isOptionFieldType,
    supportsDefaultValue,
    supportsPlaceholder,
    uniqueOptionId,
    type PageEditorErrors,
} from '../../schemas/pages';
import type { PageField } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import { pageSelectClasses } from './shared';

const inputClasses =
    'h-9 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink placeholder:text-muted/70 transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas disabled:text-muted';

interface PageFieldCardProps {
    field: PageField;
    index: number;
    total: number;
    errors: PageEditorErrors;
    disabled: boolean;
    onChange: (field: PageField) => void;
    onRemove: () => void;
    onMoveUp: () => void;
    onMoveDown: () => void;
}

export default function PageFieldCard({
    field,
    index,
    total,
    errors,
    disabled,
    onChange,
    onRemove,
    onMoveUp,
    onMoveDown,
}: PageFieldCardProps) {
    const idPrefix = `page-field-${index}`;
    const options = Array.isArray(field.options) ? field.options : [];
    const isOption = isOptionFieldType(field.type);

    function update(patch: Partial<PageField>) {
        onChange({ ...field, ...patch });
    }

    function handleTypeChange(nextType: string) {
        const nextOptions = isOptionFieldType(nextType)
            ? options.length > 0
                ? options
                : [createChoice('Opsi 1', [])]
            : [];

        update({
            type: nextType,
            options: nextOptions,
            placeholder: supportsPlaceholder(nextType) ? field.placeholder : '',
            default_value: supportsDefaultValue(nextType) ? field.default_value : '',
        });
    }

    function handleOptionLabelChange(optionIndex: number, label: string) {
        const current = options[optionIndex];

        if (!current) {
            return;
        }

        const others = options.filter((_, currentIndex) => currentIndex !== optionIndex);
        const otherIds = others.map((option) => option.id);
        const expectedAutoId = uniqueOptionId(current.label, otherIds);
        const shouldAutoId = current.id === '' || current.id === expectedAutoId;
        const nextId = shouldAutoId ? uniqueOptionId(label, otherIds) : current.id;
        const nextOptions = options.map((option, currentIndex) =>
            currentIndex === optionIndex ? { ...option, id: nextId, label } : option,
        );

        update({ options: nextOptions });
    }

    function handleAddOption() {
        const usedLabels = new Set(options.map((option) => option.label.trim().toLowerCase()));
        let number = options.length + 1;
        let label = `Opsi ${number}`;

        while (usedLabels.has(label.toLowerCase())) {
            number += 1;
            label = `Opsi ${number}`;
        }

        update({
            options: [...options, createChoice(label, options)],
        });
    }

    function handleRemoveOption(optionIndex: number) {
        update({ options: options.filter((_, currentIndex) => currentIndex !== optionIndex) });
    }

    const defaultValueError = errors[`field-${index}-default`];

    return (
        <article className="flex flex-col gap-4 rounded-xl border border-line bg-canvas/30 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                    <Badge tone="neutral">Field #{index + 1}</Badge>
                    <code className="rounded-md bg-canvas px-1.5 py-0.5 font-mono text-[11px] text-ink/75 ring-1 ring-line">
                        {field.id || '—'}
                    </code>
                </div>
                {!disabled ? (
                    <div className="flex flex-wrap items-center gap-1.5">
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            onClick={onMoveUp}
                            disabled={index === 0}
                            aria-label="Pindahkan field ke atas"
                        >
                            Naik
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            onClick={onMoveDown}
                            disabled={index === total - 1}
                            aria-label="Pindahkan field ke bawah"
                        >
                            Turun
                        </Button>
                        <Button type="button" variant="danger" size="sm" onClick={onRemove}>
                            Hapus
                        </Button>
                    </div>
                ) : null}
            </div>

            {errors[`field-${index}`] ? (
                <p role="alert" className="text-xs text-rose-700">
                    {errors[`field-${index}`]}
                </p>
            ) : null}

            <div className="grid gap-4 md:grid-cols-2">
                <TextField
                    id={`${idPrefix}-label`}
                    label="Label"
                    placeholder="Label yang ditampilkan ke pengisi"
                    value={field.label}
                    onChange={(event) => update({ label: event.target.value })}
                    error={errors[`field-${index}-label`]}
                    hint={field.type === 'break' ? 'Opsional untuk Pemisah.' : undefined}
                    disabled={disabled}
                    autoComplete="off"
                />

                <TextField
                    id={`${idPrefix}-id`}
                    label="ID field"
                    value={field.id}
                    readOnly
                    error={errors[`field-${index}-id`]}
                    hint="Dibuat otomatis dari label saat field ditambahkan."
                    className="bg-canvas font-mono text-xs"
                />

                <FieldShell id={`${idPrefix}-type`} label="Tipe">
                    <select
                        id={`${idPrefix}-type`}
                        value={field.type}
                        onChange={(event) => handleTypeChange(event.target.value)}
                        className={pageSelectClasses}
                        disabled={disabled}
                    >
                        {PAGE_FIELD_TYPES.map((type) => (
                            <option key={type.value} value={type.value}>
                                {type.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                <div className="flex flex-wrap items-end gap-2 md:pb-0.5">
                    <label
                        htmlFor={`${idPrefix}-required`}
                        className={`flex h-10 flex-1 items-center gap-2 rounded-lg border border-line bg-white px-3 text-sm text-ink ${
                            disabled ? 'cursor-not-allowed opacity-60' : 'cursor-pointer'
                        }`}
                    >
                        <input
                            id={`${idPrefix}-required`}
                            type="checkbox"
                            checked={field.required}
                            onChange={(event) => update({ required: event.target.checked })}
                            disabled={disabled}
                            className="h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                        />
                        <span>Required</span>
                    </label>
                    <label
                        htmlFor={`${idPrefix}-sensitive`}
                        className={`flex h-10 flex-1 items-center gap-2 rounded-lg border border-line bg-white px-3 text-sm text-ink ${
                            disabled ? 'cursor-not-allowed opacity-60' : 'cursor-pointer'
                        }`}
                    >
                        <input
                            id={`${idPrefix}-sensitive`}
                            type="checkbox"
                            checked={field.sensitive}
                            onChange={(event) => update({ sensitive: event.target.checked })}
                            disabled={disabled}
                            className="h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                        />
                        <span>Sensitive</span>
                    </label>
                </div>

                <div className="md:col-span-2">
                    <TextField
                        id={`${idPrefix}-description`}
                        label="Deskripsi"
                        placeholder="Teks bantuan singkat (opsional)"
                        value={field.description}
                        onChange={(event) => update({ description: event.target.value })}
                        disabled={disabled}
                        autoComplete="off"
                    />
                </div>

                {supportsPlaceholder(field.type) ? (
                    <TextField
                        id={`${idPrefix}-placeholder`}
                        label="Placeholder"
                        placeholder="Placeholder input (opsional)"
                        value={field.placeholder}
                        onChange={(event) => update({ placeholder: event.target.value })}
                        disabled={disabled}
                        autoComplete="off"
                    />
                ) : null}

                {supportsDefaultValue(field.type) ? (
                    isOption ? (
                        <FieldShell
                            id={`${idPrefix}-default`}
                            label="Nilai default"
                            error={defaultValueError}
                            hint="Opsional."
                        >
                            <select
                                id={`${idPrefix}-default`}
                                value={field.default_value}
                                onChange={(event) => update({ default_value: event.target.value })}
                                aria-invalid={defaultValueError ? true : undefined}
                                aria-describedby={defaultValueError ? `${idPrefix}-default-error` : undefined}
                                className={pageSelectClasses}
                                disabled={disabled}
                            >
                                <option value="">Tanpa default</option>
                                {field.default_value !== '' &&
                                !options.some((option) => option.label === field.default_value) ? (
                                    <option value={field.default_value}>{field.default_value}</option>
                                ) : null}
                                {options
                                    .filter((option) => option.label.trim() !== '')
                                    .map((option, optionIndex) => (
                                        <option key={`${option.id}-${optionIndex}`} value={option.label}>
                                            {option.label}
                                        </option>
                                    ))}
                            </select>
                        </FieldShell>
                    ) : field.type === 'rating' ? (
                        <FieldShell
                            id={`${idPrefix}-default`}
                            label="Nilai default"
                            error={defaultValueError}
                            hint="Opsional, 1–5."
                        >
                            <select
                                id={`${idPrefix}-default`}
                                value={field.default_value}
                                onChange={(event) => update({ default_value: event.target.value })}
                                aria-invalid={defaultValueError ? true : undefined}
                                aria-describedby={defaultValueError ? `${idPrefix}-default-error` : undefined}
                                className={pageSelectClasses}
                                disabled={disabled}
                            >
                                <option value="">Tanpa default</option>
                                {[1, 2, 3, 4, 5].map((value) => (
                                    <option key={value} value={String(value)}>
                                        {value}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>
                    ) : (
                        <TextField
                            id={`${idPrefix}-default`}
                            label="Nilai default"
                            placeholder="Nilai awal (opsional)"
                            value={field.default_value}
                            onChange={(event) => update({ default_value: event.target.value })}
                            error={defaultValueError}
                            hint="Opsional."
                            disabled={disabled}
                            autoComplete="off"
                        />
                    )
                ) : null}

                {isOption ? (
                    <div className="md:col-span-2">
                        <FieldShell
                            id={`${idPrefix}-options`}
                            label="Pilihan"
                            error={errors[`field-${index}-options`]}
                            hint="Label wajib diisi; ID dibuat otomatis dari label dan harus unik."
                        >
                            <div id={`${idPrefix}-options`} className="flex flex-col gap-2">
                                {options.length === 0 ? (
                                    <p className="rounded-lg border border-dashed border-line bg-white px-3 py-2 text-xs text-muted">
                                        Belum ada pilihan. Tambahkan minimal satu pilihan.
                                    </p>
                                ) : null}
                                {options.map((option, optionIndex) => (
                                    <div
                                        key={optionIndex}
                                        className="flex flex-col gap-2 rounded-lg border border-line bg-white p-2.5 sm:flex-row sm:items-center"
                                    >
                                        <code
                                            className="max-w-full truncate rounded-md bg-canvas px-2 py-1 font-mono text-[11px] text-ink/75 ring-1 ring-line sm:w-40 sm:shrink-0"
                                            title={option.id}
                                        >
                                            {option.id || '—'}
                                        </code>
                                        <input
                                            aria-label={`Label pilihan ${optionIndex + 1}`}
                                            value={option.label}
                                            onChange={(event) =>
                                                handleOptionLabelChange(optionIndex, event.target.value)
                                            }
                                            placeholder="Label pilihan"
                                            disabled={disabled}
                                            className={`${inputClasses} sm:flex-1`}
                                        />
                                        {!disabled ? (
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="sm"
                                                onClick={() => handleRemoveOption(optionIndex)}
                                            >
                                                Hapus
                                            </Button>
                                        ) : null}
                                    </div>
                                ))}
                                {!disabled ? (
                                    <div>
                                        <Button type="button" variant="secondary" size="sm" onClick={handleAddOption}>
                                            Tambah pilihan
                                        </Button>
                                    </div>
                                ) : null}
                            </div>
                        </FieldShell>
                    </div>
                ) : null}
            </div>
        </article>
    );
}

import { DOCUMENT_CONDITION_OPERATORS, DOCUMENT_CONDITION_OPERATOR_LABELS, emptyCondition } from '../../lib/documents';
import type { FieldCondition } from '../../types';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import { documentSelectClasses } from './shared';

interface DocumentConditionEditorProps {
    idPrefix: string;
    value: FieldCondition | null;
    errors?: { operator?: string; value?: string };
    label?: string;
    hint?: string;
    disabled?: boolean;
    onChange: (next: FieldCondition | null) => void;
}

export default function DocumentConditionEditor({
    idPrefix,
    value,
    errors = {},
    label,
    hint,
    disabled = false,
    onChange,
}: DocumentConditionEditorProps) {
    const operator = value?.operator || 'equals';
    const isEmptyOperator = operator === 'is_empty' || operator === 'is_not_empty';

    function update(patch: Partial<FieldCondition>) {
        const base = value ?? emptyCondition();
        onChange({ ...base, ...patch });
    }

    function handleOperatorChange(nextOperator: string) {
        const base = value ?? emptyCondition();

        if (nextOperator === 'is_empty' || nextOperator === 'is_not_empty') {
            onChange({ ...base, operator: nextOperator, value: '' });
            return;
        }

        onChange({ ...base, operator: nextOperator });
    }

    return (
        <div className="flex flex-col gap-2">
            {label || (value !== null && !disabled) ? (
                <div className="flex flex-wrap items-center justify-between gap-2">
                    {label ? (
                        <p className="text-xs font-semibold tracking-wide text-ink/80 uppercase">{label}</p>
                    ) : (
                        <span />
                    )}
                    {value !== null && !disabled ? (
                        <Button type="button" variant="ghost" size="sm" onClick={() => onChange(null)}>
                            Hapus kondisi
                        </Button>
                    ) : null}
                </div>
            ) : null}

            <div className="grid gap-3 md:grid-cols-[minmax(0,1fr)_minmax(0,200px)_minmax(0,1fr)]">
                <TextField
                    id={`${idPrefix}-field`}
                    label="Field ID"
                    placeholder="id_field"
                    value={value?.field_id ?? ''}
                    onChange={(event) => update({ field_id: event.target.value })}
                    hint="Kosong = tanpa kondisi."
                    disabled={disabled}
                    autoComplete="off"
                    spellCheck={false}
                    className="font-mono"
                />

                <FieldShell id={`${idPrefix}-operator`} label="Operator" error={errors.operator}>
                    <select
                        id={`${idPrefix}-operator`}
                        value={operator}
                        onChange={(event) => handleOperatorChange(event.target.value)}
                        aria-invalid={errors.operator ? true : undefined}
                        aria-describedby={errors.operator ? `${idPrefix}-operator-error` : undefined}
                        className={documentSelectClasses}
                        disabled={disabled}
                    >
                        {DOCUMENT_CONDITION_OPERATORS.map((option) => (
                            <option key={option} value={option}>
                                {DOCUMENT_CONDITION_OPERATOR_LABELS[option] ?? option}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                <TextField
                    id={`${idPrefix}-value`}
                    label="Nilai"
                    placeholder={isEmptyOperator ? '(tidak dipakai)' : 'Nilai pembanding'}
                    value={value?.value ?? ''}
                    onChange={(event) => update({ value: event.target.value })}
                    error={errors.value}
                    disabled={disabled || isEmptyOperator}
                    autoComplete="off"
                />
            </div>

            {hint ? <p className="text-xs leading-relaxed text-muted">{hint}</p> : null}
        </div>
    );
}

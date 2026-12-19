import { useState } from 'react';

import { MAX_PAGE_FIELDS, PAGE_FIELD_TYPES, createPageField, type PageEditorErrors } from '../../schemas/pages';
import type { Dataset, PageField } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell } from '../ui/Field';
import BuilderLookupTools from './BuilderLookupTools';
import PageFieldCard from './PageFieldCard';
import { pageCardClasses, pageSelectClasses } from './shared';

interface PageFieldsBuilderProps {
    fields: PageField[];
    errors: PageEditorErrors;
    disabled: boolean;
    datasets: Dataset[];
    projectId: string;
    onChange: (fields: PageField[]) => void;
    onDatasetCreated: (dataset: Dataset) => void;
}

export default function PageFieldsBuilder({
    fields,
    errors,
    disabled,
    datasets,
    projectId,
    onChange,
    onDatasetCreated,
}: PageFieldsBuilderProps) {
    const [newType, setNewType] = useState('short');
    const atLimit = fields.length >= MAX_PAGE_FIELDS;

    function handleAddField() {
        if (disabled || atLimit) {
            return;
        }

        onChange([...fields, createPageField(newType, fields)]);
    }

    function handleChangeField(index: number, next: PageField) {
        onChange(fields.map((field, currentIndex) => (currentIndex === index ? next : field)));
    }

    function handleRemoveField(index: number) {
        onChange(fields.filter((_, currentIndex) => currentIndex !== index));
    }

    function handleMoveField(index: number, direction: -1 | 1) {
        const target = index + direction;

        if (target < 0 || target >= fields.length) {
            return;
        }

        const next = [...fields];
        const [item] = next.splice(index, 1);

        if (!item) {
            return;
        }

        next.splice(target, 0, item);
        onChange(next);
    }

    return (
        <section aria-label="Fields halaman" className={pageCardClasses}>
            <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Fields
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Susun pertanyaan dan blok konten sesuai urutan tampil di halaman publik.
                    </p>
                </div>
                <Badge tone={fields.length > MAX_PAGE_FIELDS ? 'warning' : 'neutral'}>
                    {fields.length} / {MAX_PAGE_FIELDS} field
                </Badge>
            </div>

            {disabled ? (
                <p className="mb-4 surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                    Mode baca saja: field hanya dapat dilihat. Perubahan membutuhkan izin{' '}
                    <span className="font-mono">edit</span>.
                </p>
            ) : (
                <>
                    <BuilderLookupTools
                        projectId={projectId}
                        disabled={disabled}
                        fields={fields}
                        onFieldsAdded={(added) => onChange([...fields, ...added])}
                        onDatasetCreated={onDatasetCreated}
                    />
                    <div className="mb-4 flex flex-col gap-2 surface-inset p-3">
                        <div className="flex flex-wrap items-end gap-2">
                            <div className="w-full sm:w-60">
                                <FieldShell id="page-add-field-type" label="Tipe field baru">
                                    <select
                                        id="page-add-field-type"
                                        value={newType}
                                        onChange={(event) => setNewType(event.target.value)}
                                        className={pageSelectClasses}
                                        disabled={atLimit}
                                    >
                                        {PAGE_FIELD_TYPES.map((type) => (
                                            <option key={type.value} value={type.value}>
                                                {type.label}
                                            </option>
                                        ))}
                                    </select>
                                </FieldShell>
                            </div>
                            <Button type="button" variant="secondary" onClick={handleAddField} disabled={atLimit}>
                                Tambah field
                            </Button>
                        </div>
                        {atLimit ? (
                            <p role="status" className="text-xs text-amber-800">
                                Batas maksimal {MAX_PAGE_FIELDS} field tercapai. Hapus field lain untuk menambah field
                                baru.
                            </p>
                        ) : null}
                    </div>
                </>
            )}

            {errors.fields ? (
                <p role="alert" className="mb-4 alert alert-danger">
                    {errors.fields}
                </p>
            ) : null}

            {fields.length === 0 ? (
                <p className="surface-inset border-dashed px-4 py-8 text-center text-xs leading-relaxed text-muted">
                    Belum ada field. Gunakan tombol Tambah field untuk mulai menyusun halaman.
                </p>
            ) : (
                <div className="flex flex-col gap-3">
                    {fields.map((field, index) => (
                        <PageFieldCard
                            key={`${field.id || 'field'}-${index}`}
                            field={field}
                            index={index}
                            total={fields.length}
                            errors={errors}
                            disabled={disabled}
                            datasets={datasets}
                            allFields={fields}
                            projectId={projectId}
                            onChange={(next) => handleChangeField(index, next)}
                            onRemove={() => handleRemoveField(index)}
                            onMoveUp={() => handleMoveField(index, -1)}
                            onMoveDown={() => handleMoveField(index, 1)}
                        />
                    ))}
                </div>
            )}
        </section>
    );
}

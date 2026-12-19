import {
    PAGE_FIELD_TYPES,
    createChoice,
    isContentFieldType,
    isOptionFieldType,
    supportsDefaultValue,
    supportsPlaceholder,
    uniqueOptionId,
    type PageEditorErrors,
} from '../../schemas/pages';
import type { Dataset, PageField } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import { pageSelectClasses } from './shared';

const inputClasses = 'input-field h-10';
const ZERO_UUID = '00000000-0000-0000-0000-000000000000';

interface PageFieldCardProps {
    field: PageField;
    index: number;
    total: number;
    errors: PageEditorErrors;
    disabled: boolean;
    datasets: Dataset[];
    allFields: PageField[];
    projectId: string;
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
    datasets,
    allFields,
    projectId,
    onChange,
    onRemove,
    onMoveUp,
    onMoveDown,
}: PageFieldCardProps) {
    const idPrefix = `page-field-${index}`;
    const options = Array.isArray(field.options) ? field.options : [];
    const isOption = isOptionFieldType(field.type);
    const pageProjectId = projectId.trim() || ZERO_UUID;
    const projectDatasets = datasets.filter((dataset) => dataset.project_id === pageProjectId);
    const boundDataset = field.master_id
        ? projectDatasets.find((dataset) => dataset.id === field.master_id)
        : undefined;
    const boundDatasetMissing = Boolean(field.master_id) && !boundDataset;
    const showLookupBinding = field.type === 'lookup' || Boolean(field.master_id);
    const lookupTriggers = allFields.filter(
        (candidate) =>
            candidate.id !== field.id &&
            candidate.id.trim() !== '' &&
            (candidate.type === 'lookup' || Boolean(candidate.master_id)),
    );
    const currentTrigger = field.lookup_field
        ? allFields.find((candidate) => candidate.id === field.lookup_field)
        : undefined;
    const currentTriggerDataset = currentTrigger?.master_id
        ? datasets.find((dataset) => dataset.id === currentTrigger.master_id)
        : undefined;
    const showAutofill =
        !showLookupBinding &&
        !isContentFieldType(field.type) &&
        field.type !== 'terms' &&
        (lookupTriggers.length > 0 || Boolean(field.lookup_field) || Boolean(field.lookup_column));
    const autofillColumns = currentTriggerDataset?.columns ?? [];
    const bindingError = errors[`field-${index}-binding`];

    function update(patch: Partial<PageField>) {
        onChange({ ...field, ...patch });
    }

    function handleTypeChange(nextType: string) {
        const nextOptions = isOptionFieldType(nextType)
            ? options.length > 0
                ? options
                : [createChoice('Opsi 1', [])]
            : [];
        const next: PageField = {
            ...field,
            type: nextType,
            options: nextOptions,
            placeholder: supportsPlaceholder(nextType) ? field.placeholder : '',
            default_value: supportsDefaultValue(nextType) ? field.default_value : '',
        };

        if (nextType === 'lookup') {
            next.lookup_field = '';
            next.lookup_column = '';
        }
        if (field.type === 'lookup' && nextType !== 'lookup') {
            next.master_id = null;
            next.master_version = null;
            next.key_column = '';
        }
        if (isContentFieldType(nextType)) {
            next.master_id = null;
            next.master_version = null;
            next.key_column = '';
            next.lookup_field = '';
            next.lookup_column = '';
        }

        onChange(next);
    }

    function handleDatasetChange(datasetId: string) {
        const dataset = projectDatasets.find((candidate) => candidate.id === datasetId);

        if (!dataset) {
            update({ master_id: null, master_version: null, key_column: '' });
            return;
        }

        update({
            master_id: dataset.id,
            master_version: dataset.version,
            key_column: dataset.key_column,
        });
    }

    function handleTriggerChange(triggerId: string) {
        if (triggerId === '') {
            update({ lookup_field: '', lookup_column: '' });
            return;
        }

        const trigger = lookupTriggers.find((candidate) => candidate.id === triggerId);
        const columns = trigger?.master_id
            ? (datasets.find((dataset) => dataset.id === trigger.master_id)?.columns ?? [])
            : [];
        const currentColumn = field.lookup_column ?? '';

        update({
            lookup_field: triggerId,
            lookup_column: columns.includes(currentColumn) ? currentColumn : '',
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
        <article className="flex flex-col gap-4 surface-inset p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                    <Badge tone="neutral">Field #{index + 1}</Badge>
                    <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink/75">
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
            {bindingError ? (
                <p role="alert" className="text-xs text-rose-700">
                    {bindingError}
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
                        className={`flex h-10 flex-1 items-center gap-2 rounded-xl border border-black/5 bg-white px-3 text-sm text-ink ${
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
                        className={`flex h-10 flex-1 items-center gap-2 rounded-xl border border-black/5 bg-white px-3 text-sm text-ink ${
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
                                    <p className="surface-inset border-dashed px-3 py-2 text-xs text-muted">
                                        Belum ada pilihan. Tambahkan minimal satu pilihan.
                                    </p>
                                ) : null}
                                {options.map((option, optionIndex) => (
                                    <div
                                        key={optionIndex}
                                        className="flex flex-col gap-2 rounded-xl border border-black/5 bg-white p-2.5 sm:flex-row sm:items-center"
                                    >
                                        <code
                                            className="max-w-full truncate rounded-md bg-black/[0.05] px-2 py-1 font-mono text-[11px] text-ink/75 ring-1 ring-black/5 sm:w-40 sm:shrink-0"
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

                {showLookupBinding ? (
                    <div className="flex flex-col gap-3 surface-inset p-3 md:col-span-2">
                        <div>
                            <p className="text-xs font-semibold text-ink">Binding lookup data master</p>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                Hubungkan field ini ke dataset master aktif di proyek halaman. Publikasi memerlukan
                                dataset, versi, dan kolom kunci yang cocok dengan snapshot dataset.
                            </p>
                        </div>
                        {projectDatasets.length === 0 && !field.master_id ? (
                            <p className="text-xs leading-relaxed text-muted">
                                Belum ada dataset master aktif di proyek ini. Buat dataset di menu Master Data terlebih
                                dahulu, lalu kembali ke editor halaman.
                            </p>
                        ) : null}
                        {boundDatasetMissing ? (
                            <p role="alert" className="text-xs leading-relaxed text-rose-700">
                                Dataset terikat tidak ditemukan di proyek ini. Pilih dataset lain atau kosongkan binding
                                sebelum publish.
                            </p>
                        ) : null}
                        <div className="grid gap-3 md:grid-cols-3">
                            <FieldShell id={`${idPrefix}-master-dataset`} label="Dataset master">
                                <select
                                    id={`${idPrefix}-master-dataset`}
                                    value={field.master_id ?? ''}
                                    onChange={(event) => handleDatasetChange(event.target.value)}
                                    disabled={disabled || projectDatasets.length === 0}
                                    className={pageSelectClasses}
                                >
                                    <option value="">
                                        {projectDatasets.length === 0 ? 'Tidak ada dataset' : 'Pilih dataset…'}
                                    </option>
                                    {boundDatasetMissing && field.master_id ? (
                                        <option value={field.master_id}>{field.master_id} (tidak tersedia)</option>
                                    ) : null}
                                    {projectDatasets.map((dataset) => (
                                        <option key={dataset.id} value={dataset.id}>
                                            {dataset.title} (v{dataset.version}, {dataset.row_count} baris)
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>
                            <FieldShell id={`${idPrefix}-master-version`} label="Versi dataset">
                                <select
                                    id={`${idPrefix}-master-version`}
                                    value={
                                        boundDataset
                                            ? String(
                                                  typeof field.master_version === 'number' && field.master_version > 0
                                                      ? field.master_version
                                                      : boundDataset.version,
                                              )
                                            : ''
                                    }
                                    onChange={(event) => {
                                        const version = Number(event.target.value);
                                        update({
                                            master_version: Number.isInteger(version) && version > 0 ? version : null,
                                        });
                                    }}
                                    disabled={disabled || !boundDataset}
                                    className={pageSelectClasses}
                                >
                                    {!boundDataset ? <option value="">Pilih dataset dulu</option> : null}
                                    {boundDataset
                                        ? Array.from({ length: boundDataset.version }, (_, offset) => {
                                              const version = boundDataset.version - offset;
                                              return (
                                                  <option key={version} value={String(version)}>
                                                      Versi {version}
                                                      {version === boundDataset.version ? ' (terbaru)' : ''}
                                                  </option>
                                              );
                                          })
                                        : null}
                                </select>
                            </FieldShell>
                            <FieldShell id={`${idPrefix}-master-key`} label="Kolom kunci">
                                <select
                                    id={`${idPrefix}-master-key`}
                                    value={field.key_column ?? ''}
                                    onChange={(event) => update({ key_column: event.target.value })}
                                    disabled={disabled || !boundDataset}
                                    className={pageSelectClasses}
                                >
                                    <option value="">
                                        {boundDataset ? 'Pilih kolom kunci…' : 'Pilih dataset dulu'}
                                    </option>
                                    {boundDataset?.columns.map((column) => (
                                        <option key={column} value={column}>
                                            {column}
                                            {column === boundDataset.key_column ? ' (default)' : ''}
                                        </option>
                                    ))}
                                    {boundDataset &&
                                    field.key_column &&
                                    !boundDataset.columns.includes(field.key_column) ? (
                                        <option value={field.key_column}>{field.key_column} (tidak ada)</option>
                                    ) : null}
                                </select>
                            </FieldShell>
                        </div>
                        <p className="text-xs leading-relaxed text-muted">
                            Responden memasukkan nilai kolom kunci lalu menekan <strong>Cek data</strong>; field
                            dependen diisi dari kolom yang dipetakan. Jika lookup menyentuh field sensitif atau email
                            termapping, responden memverifikasi kode email terlebih dahulu.
                        </p>
                    </div>
                ) : null}

                {showAutofill ? (
                    <div className="flex flex-col gap-3 surface-inset p-3 md:col-span-2">
                        <div>
                            <p className="text-xs font-semibold text-ink">Autofill dari lookup (opsional)</p>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                Isi field ini otomatis dari kolom dataset saat lookup pada field sumber berhasil.
                            </p>
                        </div>
                        <div className="grid gap-3 md:grid-cols-2">
                            <FieldShell id={`${idPrefix}-lookup-trigger`} label="Field lookup sumber">
                                <select
                                    id={`${idPrefix}-lookup-trigger`}
                                    value={field.lookup_field ?? ''}
                                    onChange={(event) => handleTriggerChange(event.target.value)}
                                    disabled={disabled}
                                    className={pageSelectClasses}
                                >
                                    <option value="">Tidak ada</option>
                                    {lookupTriggers.map((trigger) => (
                                        <option key={trigger.id} value={trigger.id}>
                                            {trigger.label || trigger.id} ({trigger.id})
                                        </option>
                                    ))}
                                    {field.lookup_field &&
                                    !lookupTriggers.some((trigger) => trigger.id === field.lookup_field) ? (
                                        <option value={field.lookup_field}>
                                            {field.lookup_field} (tidak ditemukan)
                                        </option>
                                    ) : null}
                                </select>
                            </FieldShell>
                            <FieldShell id={`${idPrefix}-lookup-column`} label="Kolom dataset">
                                <select
                                    id={`${idPrefix}-lookup-column`}
                                    value={field.lookup_column ?? ''}
                                    onChange={(event) => update({ lookup_column: event.target.value })}
                                    disabled={disabled || autofillColumns.length === 0}
                                    className={pageSelectClasses}
                                >
                                    <option value="">
                                        {autofillColumns.length === 0 ? 'Pilih field lookup dulu' : 'Pilih kolom…'}
                                    </option>
                                    {autofillColumns.map((column) => (
                                        <option key={column} value={column}>
                                            {column}
                                        </option>
                                    ))}
                                    {field.lookup_column &&
                                    autofillColumns.length > 0 &&
                                    !autofillColumns.includes(field.lookup_column) ? (
                                        <option value={field.lookup_column}>{field.lookup_column} (tidak ada)</option>
                                    ) : null}
                                </select>
                            </FieldShell>
                        </div>
                        {(field.type === 'email' || field.type === 'phone') && field.lookup_column ? (
                            <p className="text-xs leading-relaxed text-muted">
                                Untuk kolom email/telepon, aktifkan <strong>Sensitive</strong> agar lookup dilindungi
                                verifikasi email.
                            </p>
                        ) : null}
                    </div>
                ) : null}
            </div>
        </article>
    );
}

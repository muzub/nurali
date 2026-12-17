import { useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import type { ParsedDataset } from '../../lib/masterCsv';
import {
    hasErrors,
    nextColumnName,
    normalizeDataRows,
    normalizeDatasetServerErrors,
    validateDatasetForm,
    type DatasetCreateFormValues,
    type DatasetFormErrors,
} from '../../schemas/masterData';
import type { Project } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import CsvImportPanel from './CsvImportPanel';
import DatasetTableEditor from './DatasetTableEditor';
import { cardClasses, ErrorBanner, ProjectSelectField, selectClasses } from './shared';

const DEFAULT_COLUMN = 'ID';

interface DatasetCreatePanelProps {
    projects: Project[];
}

export default function DatasetCreatePanel({ projects }: DatasetCreatePanelProps) {
    const form = useForm<DatasetCreateFormValues>({
        project_id: '',
        title: '',
        description: '',
        key_column: DEFAULT_COLUMN,
        columns: [DEFAULT_COLUMN],
        rows: [{ [DEFAULT_COLUMN]: '' }],
    });
    const [clientErrors, setClientErrors] = useState<DatasetFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [form.data]);

    const idPrefix = 'dataset-create';
    const serverErrors = normalizeDatasetServerErrors(form.errors);
    const errors: DatasetFormErrors = { ...clientErrors, ...serverErrors };

    const keyOptions = form.data.columns.filter((column) => column.trim() !== '');
    const keySelectValue = keyOptions.includes(form.data.key_column) ? form.data.key_column : '';

    function handleAddColumn() {
        const name = nextColumnName(form.data.columns);
        form.setData((previous) => ({
            ...previous,
            columns: [...previous.columns, name],
            key_column: previous.key_column.trim() === '' ? name : previous.key_column,
        }));
    }

    function handleApplyImport(result: ParsedDataset) {
        const newColumns = [...result.preview.columns];

        form.setData((previous) => {
            const nextKey = newColumns.includes(result.preview.detected_key)
                ? result.preview.detected_key
                : newColumns.includes(previous.key_column)
                  ? previous.key_column
                  : (newColumns[0] ?? '');

            return {
                ...previous,
                columns: newColumns,
                key_column: nextKey,
                rows: result.rows.map((row) => ({ ...row })),
            };
        });
    }

    function handleFormSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (form.processing) {
            return;
        }

        const nextErrors = validateDatasetForm(form.data);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => ({
            project_id: data.project_id ? data.project_id : null,
            title: data.title.trim(),
            description: data.description.trim(),
            key_column: data.key_column.trim(),
            columns: data.columns.map((column) => column.trim()),
            rows: normalizeDataRows(data.rows, data.columns),
        }));
        form.post('/master-data/datasets', {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                form.clearErrors();
            },
        });
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <section
                aria-label="Dataset baru"
                className="rounded-2xl border border-black/5 bg-white px-5 py-4 shadow-card"
            >
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Dataset baru
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Mulai dari tabel manual atau tempel/unggah CSV/TSV. Dataset yang dibuat akan tersimpan sebagai versi
                    1 dan dapat diubah lagi kapan saja.
                </p>
            </section>

            <form onSubmit={handleFormSubmit} noValidate className="flex flex-col gap-4">
                <section aria-label="Metadata dataset baru" className={cardClasses}>
                    <div className="mb-4">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Metadata
                        </h2>
                        <p className="mt-1 text-xs text-muted">
                            Beri nama dataset dan pilih proyek pemilik bila diperlukan.
                        </p>
                    </div>

                    <div className="flex flex-col gap-4">
                        <TextField
                            id={`${idPrefix}-title`}
                            label="Judul"
                            placeholder="Contoh: Program Studi"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                            error={errors.title}
                            maxLength={255}
                            required
                            autoComplete="off"
                        />

                        <TextareaField
                            id={`${idPrefix}-description`}
                            label="Deskripsi"
                            placeholder="Deskripsi singkat isi dataset (opsional)"
                            rows={2}
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                            error={errors.description}
                        />

                        <ProjectSelectField
                            id={`${idPrefix}-project`}
                            value={form.data.project_id}
                            projects={projects}
                            error={errors.project_id}
                            onChange={(value) => form.setData('project_id', value)}
                        />

                        <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end">
                            <FieldShell
                                id={`${idPrefix}-key`}
                                label="Kolom kunci"
                                error={errors.key_column}
                                hint="Nilai kolom ini harus unik dan tidak kosong di setiap baris."
                            >
                                <select
                                    id={`${idPrefix}-key`}
                                    value={keySelectValue}
                                    onChange={(event) => form.setData('key_column', event.target.value)}
                                    aria-invalid={errors.key_column ? true : undefined}
                                    aria-describedby={errors.key_column ? `${idPrefix}-key-error` : undefined}
                                    className={selectClasses}
                                    disabled={keyOptions.length === 0}
                                >
                                    {keyOptions.length === 0 ? <option value="">Belum ada kolom</option> : null}
                                    {keyOptions.length > 0 && !keyOptions.includes(form.data.key_column) ? (
                                        <option value="">Pilih kolom kunci…</option>
                                    ) : null}
                                    {keyOptions.map((column) => (
                                        <option key={column} value={column}>
                                            {column}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>

                            <Button type="button" variant="secondary" onClick={handleAddColumn}>
                                Tambah kolom
                            </Button>
                        </div>

                        {errors.columns ? (
                            <p role="alert" className="text-xs text-rose-700">
                                {errors.columns}
                            </p>
                        ) : null}

                        <div className="flex flex-wrap items-center gap-1.5">
                            <span className="text-xs font-medium text-muted">Kolom</span>
                            {form.data.columns.map((column, index) => (
                                <code
                                    key={`${column}-${index}`}
                                    className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink/80"
                                >
                                    {column}
                                </code>
                            ))}
                        </div>
                    </div>
                </section>

                <section aria-label="Impor data" className={cardClasses}>
                    <div className="mb-4">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Impor data (opsional)
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Tempel data CSV/TSV atau unggah berkas, lalu pratinjau dan terapkan untuk mengganti kolom
                            serta baris di editor.
                        </p>
                    </div>
                    <CsvImportPanel idPrefix={`${idPrefix}-import`} onApply={handleApplyImport} />
                </section>

                <section aria-label="Data dataset baru" className={cardClasses}>
                    <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                        <div>
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Data
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Isi nilai setiap sel. Halaman menampilkan 25 baris; gunakan tombol Sebelumnya/Berikutnya
                                untuk berpindah halaman.
                            </p>
                        </div>
                        <Badge tone="neutral">{form.data.rows.length} baris</Badge>
                    </div>

                    <DatasetTableEditor
                        idPrefix={`${idPrefix}-table`}
                        columns={form.data.columns}
                        rows={form.data.rows}
                        keyColumn={form.data.key_column}
                        error={errors.rows}
                        onChangeRows={(rows) => form.setData('rows', rows)}
                    />
                </section>

                <section aria-label="Simpan dataset" className={cardClasses}>
                    <div className="flex flex-col gap-3">
                        <ErrorBanner message={errors.general} />

                        <div className="flex flex-wrap items-center gap-3">
                            <Button type="submit" disabled={form.processing}>
                                {form.processing ? 'Menyimpan…' : 'Simpan dataset'}
                            </Button>
                            <p className="text-xs text-muted">
                                Validasi klien dan server akan dijalankan sebelum dataset disimpan.
                            </p>
                        </div>
                    </div>
                </section>
            </form>
        </div>
    );
}

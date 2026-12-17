import { router, useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import type { ParsedDataset } from '../../lib/masterCsv';
import {
    DATASET_CONFLICT_MESSAGE,
    firstErrorMessage,
    hasErrors,
    isConflictError,
    nextColumnName,
    normalizeDataRows,
    normalizeDatasetServerErrors,
    validateDatasetForm,
    type DatasetFormErrors,
    type DatasetFormValues,
} from '../../schemas/masterData';
import type { DatasetDetail, MasterDataAbilities } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import CsvImportPanel from './CsvImportPanel';
import DatasetTableEditor from './DatasetTableEditor';
import { cardClasses, ErrorBanner, selectClasses } from './shared';

function formValuesFromDetail({ dataset, version }: DatasetDetail): DatasetFormValues {
    const columns = version.columns.length > 0 ? version.columns : dataset.columns;
    const rows = version.rows ?? [];
    const rawKey = columns.includes(version.key_column)
        ? version.key_column
        : columns.includes(dataset.key_column)
          ? dataset.key_column
          : (columns[0] ?? '');

    return {
        title: dataset.title ?? '',
        description: dataset.description ?? '',
        key_column: rawKey,
        columns: [...columns],
        rows: rows.map((row) => ({ ...row })),
    };
}

interface DatasetEditorProps {
    detail: DatasetDetail;
    abilities: MasterDataAbilities;
}

export default function DatasetEditor({ detail, abilities }: DatasetEditorProps) {
    const { dataset } = detail;
    const form = useForm<DatasetFormValues>(formValuesFromDetail(detail));
    const [clientErrors, setClientErrors] = useState<DatasetFormErrors>({});
    const [actionError, setActionError] = useState<string | null>(null);
    const [confirmingArchive, setConfirmingArchive] = useState(false);
    const [archiving, setArchiving] = useState(false);

    useEffect(() => {
        setClientErrors({});
        setActionError(null);
    }, [form.data]);

    const idPrefix = `dataset-editor-${dataset.id}`;
    const editable = abilities.edit;
    const canArchive = editable && abilities.delete && !dataset.archived;
    const busy = form.processing || archiving;

    const serverErrors = normalizeDatasetServerErrors(form.errors);
    const errors: DatasetFormErrors = { ...clientErrors, ...serverErrors };
    const conflict = isConflictError(form.errors);
    const generalError = conflict ? DATASET_CONFLICT_MESSAGE : (errors.general ?? actionError);

    const keyOptions = form.data.columns.filter((column) => column.trim() !== '');
    const keySelectValue = keyOptions.includes(form.data.key_column) ? form.data.key_column : '';

    function handleAddColumn() {
        if (!editable) {
            return;
        }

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
            const nextKey = newColumns.includes(previous.key_column)
                ? previous.key_column
                : newColumns.includes(result.preview.detected_key)
                  ? result.preview.detected_key
                  : (newColumns[0] ?? '');

            return {
                ...previous,
                columns: newColumns,
                key_column: nextKey,
                rows: result.rows.map((row) => ({ ...row })),
            };
        });
    }

    function handleSave() {
        if (!editable || busy) {
            return;
        }

        setActionError(null);
        setConfirmingArchive(false);

        const nextErrors = validateDatasetForm(form.data);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => ({
            title: data.title.trim(),
            description: data.description.trim(),
            key_column: data.key_column.trim(),
            columns: data.columns.map((column) => column.trim()),
            rows: normalizeDataRows(data.rows, data.columns),
            expected_version: dataset.version,
        }));
        form.put(`/master-data/datasets/${dataset.id}`, {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                setActionError(null);
                setConfirmingArchive(false);
            },
        });
    }

    function handleFormSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        handleSave();
    }

    function handleArchive() {
        if (!canArchive || busy) {
            return;
        }

        setActionError(null);
        form.clearErrors();
        setArchiving(true);
        router.delete(`/master-data/datasets/${dataset.id}`, {
            preserveScroll: true,
            onSuccess: () => {
                setConfirmingArchive(false);
            },
            onError: (serverErrorsRaw) => {
                const normalized = normalizeDatasetServerErrors(serverErrorsRaw);
                setActionError(normalized.general ?? firstErrorMessage(serverErrorsRaw, 'Gagal mengarsipkan dataset.'));
            },
            onFinish: () => setArchiving(false),
        });
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <section
                aria-label="Ringkasan dataset"
                className="flex flex-col gap-3 rounded-3xl border border-black/5 bg-white px-5 py-4 text-xs shadow-card"
            >
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex min-w-0 flex-col gap-1.5">
                        <div className="flex flex-wrap items-center gap-2">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                {dataset.title.trim() || 'Tanpa judul'}
                            </h2>
                            <Badge tone="info">v{dataset.version}</Badge>
                            {dataset.archived ? <Badge tone="warning">Diarsipkan</Badge> : null}
                        </div>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted">
                            <span>
                                <span className="font-semibold text-ink/70">Baris:</span> {form.data.rows.length}
                            </span>
                            <span>
                                <span className="font-semibold text-ink/70">Kolom kunci:</span>{' '}
                                <code className="font-mono text-[11px] text-ink/80">{form.data.key_column || '—'}</code>
                            </span>
                            <span>
                                <span className="font-semibold text-ink/70">Diperbarui:</span>{' '}
                                <time dateTime={dataset.updated_at} title={dataset.updated_at}>
                                    {formatDate(dataset.updated_at) || '—'}
                                </time>
                            </span>
                        </div>
                    </div>
                    {canArchive ? (
                        <Button
                            type="button"
                            variant="danger"
                            size="sm"
                            onClick={() => setConfirmingArchive(true)}
                            disabled={busy}
                        >
                            Arsipkan
                        </Button>
                    ) : null}
                </div>

                {confirmingArchive ? (
                    <div
                        role="alertdialog"
                        aria-label="Konfirmasi arsipkan dataset"
                        className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-3 text-xs text-rose-900"
                    >
                        <p className="leading-relaxed">
                            Arsipkan dataset ini? Dataset tidak lagi tampil sebagai data aktif, tetapi riwayat versinya
                            tetap tersimpan.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                            <Button type="button" variant="danger" size="sm" onClick={handleArchive} disabled={busy}>
                                {archiving ? 'Mengarsipkan…' : 'Ya, arsipkan'}
                            </Button>
                            <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                onClick={() => setConfirmingArchive(false)}
                                disabled={busy}
                            >
                                Batal
                            </Button>
                        </div>
                    </div>
                ) : null}
            </section>

            {!editable ? (
                <p className="rounded-2xl border border-black/5 bg-black/[0.02] px-4 py-3 text-xs leading-relaxed text-muted">
                    Anda hanya dapat melihat dataset ini. Perubahan membutuhkan izin{' '}
                    <span className="font-mono">edit</span>; tombol simpan dan arsipkan disembunyikan.
                </p>
            ) : null}

            <form onSubmit={handleFormSubmit} noValidate className="flex flex-col gap-4">
                <section aria-label="Metadata dataset" className={cardClasses}>
                    <div className="mb-4">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Metadata
                        </h2>
                        <p className="mt-1 text-xs text-muted">Judul, deskripsi, dan kolom kunci dataset.</p>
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
                            disabled={!editable}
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
                            disabled={!editable}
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
                                    disabled={!editable || keyOptions.length === 0}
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

                            {editable ? (
                                <Button type="button" variant="secondary" onClick={handleAddColumn}>
                                    Tambah kolom
                                </Button>
                            ) : null}
                        </div>

                        {errors.columns ? (
                            <p role="alert" className="text-xs text-rose-700">
                                {errors.columns}
                            </p>
                        ) : null}

                        {form.data.columns.length > 0 ? (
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
                        ) : null}
                    </div>
                </section>

                {editable ? (
                    <section aria-label="Impor data" className={cardClasses}>
                        <div className="mb-4">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Impor / ganti data
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Tempel data CSV/TSV atau unggah berkas, lalu pratinjau sebelum mengganti seluruh kolom
                                dan baris di editor. Data lama baru berubah setelah Anda menekan Simpan perubahan.
                            </p>
                        </div>
                        <CsvImportPanel idPrefix={`${idPrefix}-import`} onApply={handleApplyImport} />
                    </section>
                ) : null}

                <section aria-label="Data dataset" className={cardClasses}>
                    <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                        <div>
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Data
                            </h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Edit nilai sel langsung di tabel. Halaman menampilkan 25 baris; gunakan tombol
                                Sebelumnya/Berikutnya untuk berpindah halaman.
                            </p>
                        </div>
                        <Badge tone="neutral">{form.data.rows.length} baris</Badge>
                    </div>

                    <DatasetTableEditor
                        idPrefix={`${idPrefix}-table`}
                        columns={form.data.columns}
                        rows={form.data.rows}
                        keyColumn={form.data.key_column}
                        disabled={!editable}
                        error={errors.rows}
                        onChangeRows={(rows) => form.setData('rows', rows)}
                    />
                </section>

                <section aria-label="Simpan perubahan" className={cardClasses}>
                    <div className="flex flex-col gap-3">
                        <ErrorBanner message={generalError} conflict={conflict} onReload={() => router.reload()} />

                        {editable ? (
                            <div className="flex flex-wrap items-center gap-3">
                                <Button type="submit" disabled={busy}>
                                    {form.processing ? 'Menyimpan…' : 'Simpan perubahan'}
                                </Button>
                                <p className="text-xs text-muted">Jika gagal karena konflik, muat ulang halaman.</p>
                            </div>
                        ) : (
                            <p className="text-xs leading-relaxed text-muted">
                                Butuh izin <span className="font-mono">edit</span> untuk menyimpan perubahan dataset.
                            </p>
                        )}
                    </div>
                </section>
            </form>
        </div>
    );
}

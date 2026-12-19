import { useState } from 'react';

import {
    buildLookupFieldsFromPaste,
    chooseLookupKeyColumn,
    parseLookupPaste,
    validateLookupKeys,
    type ParsedLookupPaste,
} from '../../schemas/lookupPaste';
import type { Dataset, PageField } from '../../types';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import { pageSelectClasses } from './shared';

const ZERO_UUID = '00000000-0000-0000-0000-000000000000';

interface BuilderLookupToolsProps {
    projectId: string;
    disabled: boolean;
    fields: PageField[];
    onFieldsAdded: (fields: PageField[]) => void;
    onDatasetCreated: (dataset: Dataset) => void;
}

function readXsrfToken(): string | null {
    if (typeof document === 'undefined') {
        return null;
    }
    const entry = document.cookie
        .split(';')
        .map((part) => part.trim())
        .find((part) => part.startsWith('XSRF-TOKEN='));
    if (!entry) {
        return null;
    }
    try {
        return decodeURIComponent(entry.slice('XSRF-TOKEN='.length));
    } catch {
        return entry.slice('XSRF-TOKEN='.length);
    }
}

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function parseCreatedDataset(value: unknown): Dataset | null {
    if (!isRecord(value) || typeof value.id !== 'string' || !Array.isArray(value.columns)) {
        return null;
    }
    if (typeof value.version !== 'number' || typeof value.key_column !== 'string') {
        return null;
    }

    return value as unknown as Dataset;
}

function errorMessageFromBody(body: unknown, fallback: string): string {
    if (!isRecord(body)) {
        return fallback;
    }
    if (isRecord(body.field_errors)) {
        const first = Object.values(body.field_errors).find((entry) => typeof entry === 'string' && entry !== '');
        if (typeof first === 'string') {
            return first;
        }
    }
    return typeof body.message === 'string' && body.message.trim() !== '' ? body.message : fallback;
}

export default function BuilderLookupTools({
    projectId,
    disabled,
    fields,
    onFieldsAdded,
    onDatasetCreated,
}: BuilderLookupToolsProps) {
    const [open, setOpen] = useState(false);
    const [rawText, setRawText] = useState('');
    const [title, setTitle] = useState('');
    const [table, setTable] = useState<ParsedLookupPaste | null>(null);
    const [keyColumn, setKeyColumn] = useState('');
    const [parseError, setParseError] = useState('');
    const [saveError, setSaveError] = useState('');
    const [success, setSuccess] = useState('');
    const [saving, setSaving] = useState(false);

    function resetAnalysis() {
        setTable(null);
        setKeyColumn('');
        setParseError('');
        setSaveError('');
        setSuccess('');
    }

    function analyze() {
        setParseError('');
        setSaveError('');
        setSuccess('');

        const parsed = parseLookupPaste(rawText);

        if (!parsed.ok) {
            setTable(null);
            setKeyColumn('');
            setParseError(parsed.error);
            return;
        }

        setTable(parsed.table);
        setKeyColumn(chooseLookupKeyColumn(parsed.table.columns));
    }

    async function saveDatasetAndCreateFields() {
        if (saving || disabled || !table || keyColumn === '') {
            return;
        }

        const trimmedTitle = title.trim();
        if (trimmedTitle === '') {
            setSaveError('Judul dataset wajib diisi.');
            return;
        }

        const keyValidation = validateLookupKeys(table.rows, keyColumn);
        if (keyValidation.blankCount > 0) {
            setSaveError(`Kolom kunci "${keyColumn}" memiliki ${keyValidation.blankCount} baris kosong.`);
            return;
        }
        if (keyValidation.duplicateKeys.length > 0) {
            const sample = keyValidation.duplicateKeys.slice(0, 3).join(', ');
            setSaveError(`Kolom kunci "${keyColumn}" duplikat: ${sample}.`);
            return;
        }

        setSaving(true);
        setSaveError('');
        setSuccess('');

        try {
            const headers: Record<string, string> = {
                Accept: 'application/json',
                'Content-Type': 'application/json',
            };
            const xsrf = readXsrfToken();
            if (xsrf) {
                headers['X-XSRF-TOKEN'] = xsrf;
            }

            const response = await fetch('/pages/lookup-dataset', {
                method: 'POST',
                credentials: 'same-origin',
                headers,
                body: JSON.stringify({
                    project_id: projectId.trim() || ZERO_UUID,
                    title: trimmedTitle,
                    key_column: keyColumn,
                    columns: table.columns,
                    rows: table.rows,
                }),
            });
            const body = await readJson(response);

            if (!response.ok) {
                setSaveError(errorMessageFromBody(body, 'Gagal menyimpan dataset lookup.'));
                return;
            }

            const dataset = parseCreatedDataset(body);
            if (!dataset) {
                setSaveError('Respons server dataset tidak valid.');
                return;
            }

            const generated = buildLookupFieldsFromPaste(
                {
                    id: dataset.id,
                    version: dataset.version,
                    columns: dataset.columns,
                    key_column: dataset.key_column,
                },
                keyColumn,
                fields,
            );
            onDatasetCreated(dataset);
            if (generated.length > 0) {
                onFieldsAdded(generated);
            }

            setSuccess(
                `Dataset "${dataset.title ?? trimmedTitle}" tersimpan (versi ${dataset.version}) dan ${generated.length} field lookup/autofill ditambahkan. Simpan draft halaman untuk menyimpan field tersebut.`,
            );
            setTitle('');
            setRawText('');
            setTable(null);
            setKeyColumn('');
        } catch {
            setSaveError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setSaving(false);
        }
    }

    const keyValidation = table ? validateLookupKeys(table.rows, keyColumn) : null;
    const keyError =
        keyValidation && keyValidation.blankCount > 0
            ? `Ada ${keyValidation.blankCount} baris dengan kunci kosong.`
            : keyValidation && keyValidation.duplicateKeys.length > 0
              ? `Kunci duplikat: ${keyValidation.duplicateKeys.slice(0, 3).join(', ')}.`
              : '';

    return (
        <div className="mb-4 flex flex-col gap-3 surface-inset p-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="min-w-0">
                    <p className="text-xs font-semibold text-ink">Smart paste dataset lookup</p>
                    <p className="mt-0.5 text-xs leading-relaxed text-muted">
                        Tempel CSV/TSV (minimal 2 kolom), simpan sebagai dataset master, lalu buat field lookup +
                        autofill otomatis di proyek halaman ini.
                    </p>
                </div>
                <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    onClick={() => setOpen((current) => !current)}
                    aria-expanded={open}
                >
                    {open ? 'Tutup smart paste' : 'Buka smart paste'}
                </Button>
            </div>

            {open ? (
                <div className="flex flex-col gap-3">
                    {!disabled ? (
                        <>
                            <div className="grid gap-3 md:grid-cols-2">
                                <TextField
                                    id="builder-lookup-title"
                                    label="Judul dataset"
                                    placeholder="Contoh: Data Mahasiswa"
                                    value={title}
                                    onChange={(event) => setTitle(event.target.value)}
                                    disabled={saving}
                                    maxLength={255}
                                    autoComplete="off"
                                />
                                <div className="flex flex-col justify-end">
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        size="sm"
                                        disabled={saving || rawText.trim() === ''}
                                        onClick={analyze}
                                        className="h-10"
                                    >
                                        Analisis data tempelan
                                    </Button>
                                </div>
                            </div>
                            <FieldShell
                                id="builder-lookup-paste"
                                label="Data CSV/TSV"
                                hint="Baris pertama = header kolom. Pemisah koma, titik koma, atau tab; nilai berisi kutip didukung."
                                error={parseError || undefined}
                            >
                                <textarea
                                    id="builder-lookup-paste"
                                    rows={5}
                                    value={rawText}
                                    onChange={(event) => {
                                        setRawText(event.target.value);
                                        if (table) {
                                            resetAnalysis();
                                        }
                                    }}
                                    placeholder={'NIM\tNama\tEmail\nA123\tAlice\talice@example.test'}
                                    disabled={saving}
                                    className="input-field min-h-[120px] py-2.5 font-mono text-xs leading-relaxed"
                                />
                            </FieldShell>

                            {table ? (
                                <div className="flex flex-col gap-3">
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <p className="text-xs text-muted">
                                            {table.columns.length} kolom, {table.rows.length} baris data.
                                        </p>
                                        <div className="w-full sm:w-56">
                                            <FieldShell
                                                id="builder-lookup-key-column"
                                                label="Kolom kunci"
                                                error={keyError || undefined}
                                            >
                                                <select
                                                    id="builder-lookup-key-column"
                                                    value={keyColumn}
                                                    onChange={(event) => setKeyColumn(event.target.value)}
                                                    disabled={saving}
                                                    className={pageSelectClasses}
                                                >
                                                    {table.columns.map((column) => (
                                                        <option key={column} value={column}>
                                                            {column}
                                                        </option>
                                                    ))}
                                                </select>
                                            </FieldShell>
                                        </div>
                                    </div>

                                    <div className="overflow-x-auto rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)]">
                                        <table className="w-full text-left text-xs">
                                            <thead>
                                                <tr className="border-b border-[var(--border)] bg-[var(--surface-2)]">
                                                    {table.columns.map((column) => (
                                                        <th key={column} className="px-2.5 py-2 font-semibold text-ink">
                                                            {column}
                                                            {column === keyColumn ? ' (kunci)' : ''}
                                                        </th>
                                                    ))}
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {table.rows.slice(0, 5).map((row, rowIndex) => (
                                                    <tr
                                                        key={rowIndex}
                                                        className="border-b border-[var(--border)] last:border-b-0"
                                                    >
                                                        {table.columns.map((column) => (
                                                            <td
                                                                key={column}
                                                                className="max-w-[220px] truncate px-2.5 py-1.5 text-ink/85"
                                                            >
                                                                {row[column] || '—'}
                                                            </td>
                                                        ))}
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                    {table.rows.length > 5 ? (
                                        <p className="text-xs text-muted">
                                            Menampilkan 5 dari {table.rows.length} baris.
                                        </p>
                                    ) : null}

                                    <div className="flex flex-wrap items-center gap-2">
                                        <Button
                                            type="button"
                                            variant="primary"
                                            size="sm"
                                            disabled={saving || keyError !== '' || title.trim() === ''}
                                            onClick={() => {
                                                void saveDatasetAndCreateFields();
                                            }}
                                        >
                                            {saving ? 'Menyimpan…' : 'Simpan dataset & buat field'}
                                        </Button>
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="sm"
                                            disabled={saving}
                                            onClick={() => {
                                                resetAnalysis();
                                                setRawText('');
                                                setTitle('');
                                            }}
                                        >
                                            Bersihkan
                                        </Button>
                                    </div>
                                    <p className="text-xs leading-relaxed text-muted">
                                        Kolom non-kunci dibuat sebagai field autofill: kolom email/telepon menjadi field
                                        sensitif, lainnya short text. Anda dapat menyesuaikan pemetaan setelahnya.
                                    </p>
                                </div>
                            ) : null}
                        </>
                    ) : (
                        <p className="text-xs leading-relaxed text-muted">
                            Smart paste membutuhkan izin edit halaman dan izin master data.
                        </p>
                    )}

                    {saveError ? (
                        <p role="alert" className="text-xs leading-relaxed text-rose-700">
                            {saveError}
                        </p>
                    ) : null}
                    {success ? (
                        <p role="status" className="text-xs leading-relaxed text-[var(--success-ink)]">
                            {success}
                        </p>
                    ) : null}
                </div>
            ) : null}
        </div>
    );
}

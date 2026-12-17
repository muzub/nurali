import { useState, type ChangeEvent } from 'react';

import { MAX_IMPORT_BYTES, parseCsvToDataset, type ParsedDataset } from '../../lib/masterCsv';
import Button from '../ui/Button';
import { FieldShell, TextareaField } from '../ui/Field';

interface CsvImportPanelProps {
    idPrefix: string;
    disabled?: boolean;
    onApply: (result: ParsedDataset) => void;
}

function delimiterLabel(delimiter: string): string {
    if (delimiter === '\t') {
        return 'Tab';
    }

    if (delimiter === ';') {
        return 'Titik koma (;)';
    }

    if (delimiter === ',') {
        return 'Koma (,)';
    }

    return delimiter || '—';
}

export default function CsvImportPanel({ idPrefix, disabled = false, onApply }: CsvImportPanelProps) {
    const [text, setText] = useState('');
    const [parsed, setParsed] = useState<ParsedDataset | null>(null);
    const [parseError, setParseError] = useState<string | null>(null);
    const [fileName, setFileName] = useState<string | null>(null);
    const [applied, setApplied] = useState(false);

    function updateText(next: string) {
        setText(next);
        setParsed(null);
        setParseError(null);
        setApplied(false);
    }

    function handleParse() {
        setApplied(false);
        const result = parseCsvToDataset(text);

        if ('error' in result) {
            setParsed(null);
            setParseError(result.error);
            return;
        }

        setParsed(result);
        setParseError(null);
    }

    function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
        const file = event.target.files?.[0];

        if (!file) {
            return;
        }

        setParsed(null);
        setParseError(null);
        setApplied(false);

        event.target.value = '';

        if (file.size > MAX_IMPORT_BYTES) {
            setFileName(null);
            setParseError('Ukuran berkas melebihi batas 5 MB.');
            return;
        }

        const reader = new FileReader();
        reader.onload = () => {
            const content = typeof reader.result === 'string' ? reader.result : '';
            setText(content);
            setFileName(file.name);

            const result = parseCsvToDataset(content);

            if ('error' in result) {
                setParsed(null);
                setParseError(result.error);
                return;
            }

            setParsed(result);
            setParseError(null);
        };
        reader.onerror = () => {
            setFileName(null);
            setParseError('Berkas gagal dibaca. Coba lagi.');
        };
        reader.readAsText(file);
    }

    function handleApply() {
        if (!parsed) {
            return;
        }

        onApply(parsed);
        setApplied(true);
    }

    const preview = parsed?.preview ?? null;
    const previewRowCount = preview ? Math.min(10, preview.sample_rows.length) : 0;

    return (
        <div className="flex flex-col gap-4">
            <TextareaField
                id={`${idPrefix}-text`}
                label="Tempel data CSV / TSV"
                rows={5}
                value={text}
                onChange={(event) => updateText(event.target.value)}
                placeholder={'id,nama\n001,Contoh'}
                hint="Pisahkan kolom dengan koma, titik koma, atau tab. Baris pertama header dideteksi otomatis."
                disabled={disabled}
                spellCheck={false}
                className="font-mono text-xs"
            />

            <FieldShell
                id={`${idPrefix}-file`}
                label="Unggah berkas CSV / TSV"
                hint={fileName ? `Berkas dimuat: ${fileName}` : 'Format .csv, .tsv, atau .txt, maksimal 5 MB.'}
            >
                <input
                    id={`${idPrefix}-file`}
                    type="file"
                    accept=".csv,.tsv,.txt,text/csv,text/tab-separated-values,text/plain"
                    onChange={handleFileChange}
                    disabled={disabled}
                    className="block w-full cursor-pointer rounded-xl bg-black/[0.035] text-[13px] text-muted transition-colors file:mr-3 file:cursor-pointer file:rounded-xl file:border-0 file:bg-white file:px-4 file:py-2.5 file:text-[13px] file:font-medium file:text-ink file:shadow-sm file:ring-1 file:ring-black/5 hover:file:bg-black/[0.03] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-60"
                />
            </FieldShell>

            <div className="flex flex-wrap items-center gap-2">
                <Button type="button" variant="secondary" size="sm" onClick={handleParse} disabled={disabled}>
                    Parse &amp; Preview
                </Button>
                {text.trim() === '' ? (
                    <span className="text-xs text-muted">Tempel data atau pilih berkas terlebih dahulu.</span>
                ) : null}
            </div>

            {parseError ? (
                <p
                    role="alert"
                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3 py-2 text-xs leading-relaxed text-rose-800"
                >
                    {parseError}
                </p>
            ) : null}

            {preview && parsed ? (
                <div className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.025] p-4">
                    <dl className="grid grid-cols-2 gap-x-4 gap-y-2 text-xs sm:grid-cols-4">
                        <div>
                            <dt className="text-xs font-medium text-muted">Kolom</dt>
                            <dd className="mt-0.5 font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                {preview.columns.length}
                            </dd>
                        </div>
                        <div>
                            <dt className="text-xs font-medium text-muted">Baris</dt>
                            <dd className="mt-0.5 font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                {preview.total_rows}
                            </dd>
                        </div>
                        <div>
                            <dt className="text-xs font-medium text-muted">Delimiter</dt>
                            <dd className="mt-0.5 text-ink/85">{delimiterLabel(preview.delimiter)}</dd>
                        </div>
                        <div>
                            <dt className="text-xs font-medium text-muted">Header</dt>
                            <dd className="mt-0.5 text-ink/85">{preview.has_header ? 'Terdeteksi' : 'Tidak'}</dd>
                        </div>
                        <div>
                            <dt className="text-xs font-medium text-muted">Key terdeteksi</dt>
                            <dd className="mt-0.5 truncate font-mono text-[11px] text-ink" title={preview.detected_key}>
                                {preview.detected_key || '—'}
                            </dd>
                        </div>
                        <div>
                            <dt className="text-xs font-medium text-muted">Key kosong</dt>
                            <dd
                                className={`mt-0.5 font-semibold ${
                                    preview.blank_keys > 0 ? 'text-amber-800' : 'text-ink/85'
                                }`}
                            >
                                {preview.blank_keys}
                            </dd>
                        </div>
                        <div className="col-span-2">
                            <dt className="text-xs font-medium text-muted">Duplikat</dt>
                            <dd className="mt-0.5 text-ink/85">
                                {preview.duplicates.length === 0 ? (
                                    'Tidak ada duplikat kunci.'
                                ) : (
                                    <span className="flex flex-wrap gap-1">
                                        {preview.duplicates.slice(0, 8).map((duplicate) => (
                                            <span
                                                key={duplicate.key}
                                                className="inline-flex items-center rounded-md bg-amber-50 px-1.5 py-0.5 font-mono text-[11px] text-amber-800 ring-1 ring-amber-200"
                                            >
                                                {duplicate.key} ×{duplicate.count}
                                            </span>
                                        ))}
                                        {preview.duplicates.length > 8 ? (
                                            <span className="text-[11px] text-muted">
                                                +{preview.duplicates.length - 8} lainnya
                                            </span>
                                        ) : null}
                                    </span>
                                )}
                            </dd>
                        </div>
                    </dl>

                    <div className="flex flex-wrap items-center gap-1.5">
                        <span className="text-xs font-medium text-muted">Kolom</span>
                        {preview.columns.map((column, index) => (
                            <code
                                key={`${column}-${index}`}
                                className="rounded-md bg-white px-1.5 py-0.5 font-mono text-[11px] text-ink/80 ring-1 ring-black/5"
                            >
                                {column}
                            </code>
                        ))}
                    </div>

                    <div className="overflow-x-auto rounded-2xl border border-black/5 bg-white">
                        <table className="min-w-full text-left text-xs">
                            <thead className="bg-black/[0.025]">
                                <tr>
                                    {preview.columns.map((column, index) => (
                                        <th
                                            key={`${column}-${index}`}
                                            scope="col"
                                            className="px-3.5 py-3 text-xs font-medium whitespace-nowrap text-muted"
                                        >
                                            {column}
                                        </th>
                                    ))}
                                </tr>
                            </thead>
                            <tbody>
                                {preview.sample_rows.slice(0, 10).map((row, rowIndex) => (
                                    <tr
                                        key={rowIndex}
                                        className="border-t border-black/5 transition-colors hover:bg-black/[0.02]"
                                    >
                                        {preview.columns.map((column, columnIndex) => {
                                            const value = row[column] ?? '';

                                            return (
                                                <td
                                                    key={`${column}-${columnIndex}`}
                                                    title={value}
                                                    className="max-w-[220px] truncate px-3 py-1.5 whitespace-nowrap text-ink/85"
                                                >
                                                    {value === '' ? '—' : value}
                                                </td>
                                            );
                                        })}
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>

                    <p className="text-[11px] text-muted">
                        Menampilkan {previewRowCount} dari {preview.total_rows} baris data.
                    </p>

                    <div className="flex flex-wrap items-center gap-2">
                        <Button type="button" size="sm" onClick={handleApply} disabled={disabled}>
                            Terapkan ke editor
                        </Button>
                        {applied ? (
                            <span role="status" className="text-xs font-medium text-emerald-700">
                                Data diterapkan ke editor. Jangan lupa menyimpan perubahan.
                            </span>
                        ) : null}
                    </div>
                </div>
            ) : null}
        </div>
    );
}

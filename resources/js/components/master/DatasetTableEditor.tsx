import { useEffect, useMemo, useState } from 'react';

import type { DataRow } from '../../types';
import Button from '../ui/Button';

const PAGE_SIZE = 25;

interface DatasetTableEditorProps {
    idPrefix: string;
    columns: string[];
    rows: DataRow[];
    keyColumn: string;
    disabled?: boolean;
    error?: string;
    onChangeRows: (rows: DataRow[]) => void;
}

type RowDiagnostic = 'Kosong' | 'Duplikat' | null;

export default function DatasetTableEditor({
    idPrefix,
    columns,
    rows,
    keyColumn,
    disabled = false,
    error,
    onChangeRows,
}: DatasetTableEditorProps) {
    const [page, setPage] = useState(0);
    const pageCount = Math.max(1, Math.ceil(rows.length / PAGE_SIZE));
    const currentPage = Math.min(page, pageCount - 1);

    useEffect(() => {
        if (page > pageCount - 1) {
            setPage(pageCount - 1);
        }
    }, [page, pageCount]);

    const diagnostics = useMemo<RowDiagnostic[]>(() => {
        const counts = new Map<string, number>();

        for (const row of rows) {
            const key = (row[keyColumn] ?? '').trim();

            if (key !== '') {
                counts.set(key, (counts.get(key) ?? 0) + 1);
            }
        }

        return rows.map((row) => {
            const key = (row[keyColumn] ?? '').trim();

            if (key === '') {
                return 'Kosong';
            }

            if ((counts.get(key) ?? 0) > 1) {
                return 'Duplikat';
            }

            return null;
        });
    }, [rows, keyColumn]);

    const start = currentPage * PAGE_SIZE;
    const visibleRows = rows.slice(start, start + PAGE_SIZE);

    function updateCell(rowIndex: number, column: string, value: string) {
        onChangeRows(rows.map((row, index) => (index === rowIndex ? { ...row, [column]: value } : row)));
    }

    function removeRow(rowIndex: number) {
        onChangeRows(rows.filter((_, index) => index !== rowIndex));
    }

    function addRow() {
        if (columns.length === 0) {
            return;
        }

        const blankRow: DataRow = {};

        for (const column of columns) {
            blankRow[column] = '';
        }

        onChangeRows([...rows, blankRow]);
        setPage(Math.floor(rows.length / PAGE_SIZE));
    }

    const cellBaseClasses =
        'h-9 w-full min-w-[120px] rounded-lg border bg-white px-2.5 text-xs text-ink transition duration-200 focus:border-primary/40 focus:ring-2 focus:ring-primary/10 focus:outline-none disabled:bg-black/[0.025] disabled:text-muted';

    return (
        <div className="flex flex-col gap-3">
            {columns.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs text-muted">
                    Tambahkan minimal satu kolom untuk mulai mengisi data.
                </p>
            ) : (
                <div className="overflow-x-auto rounded-2xl border border-black/5 bg-white">
                    <table className="min-w-full border-collapse text-left text-xs">
                        <thead className="bg-black/[0.025]">
                            <tr>
                                <th scope="col" className="w-10 px-2 py-3 text-xs font-medium text-muted">
                                    #
                                </th>
                                {columns.map((column, index) => (
                                    <th
                                        key={`${column}-${index}`}
                                        scope="col"
                                        className="px-2.5 py-3 text-xs font-medium whitespace-nowrap text-muted"
                                    >
                                        {column}
                                        {column === keyColumn ? (
                                            <span className="ml-1.5 rounded bg-primary/10 px-1 py-0.5 text-[11px] font-semibold text-primary normal-case">
                                                kunci
                                            </span>
                                        ) : null}
                                    </th>
                                ))}
                                {!disabled ? (
                                    <th
                                        scope="col"
                                        className="w-16 px-2.5 py-3 text-right text-xs font-medium text-muted"
                                    >
                                        Aksi
                                    </th>
                                ) : null}
                            </tr>
                        </thead>
                        <tbody>
                            {visibleRows.length === 0 ? (
                                <tr className="border-t border-black/5">
                                    <td
                                        colSpan={columns.length + (disabled ? 1 : 2)}
                                        className="px-3 py-6 text-center text-xs text-muted"
                                    >
                                        Belum ada baris. Klik &ldquo;Tambah baris&rdquo; untuk menambah data.
                                    </td>
                                </tr>
                            ) : (
                                visibleRows.map((row, offset) => {
                                    const rowIndex = start + offset;
                                    const diagnostic = diagnostics[rowIndex] ?? null;
                                    const hasRowError = diagnostic !== null;

                                    return (
                                        <tr
                                            key={rowIndex}
                                            className={`border-t border-black/5 align-top transition-colors ${
                                                hasRowError ? 'bg-rose-50/40' : 'hover:bg-black/[0.015]'
                                            }`}
                                        >
                                            <td className="px-2 py-2 text-[11px] text-muted">{rowIndex + 1}</td>
                                            {columns.map((column, columnIndex) => {
                                                const isKeyCell = column === keyColumn;
                                                const cellError = isKeyCell && diagnostic !== null;
                                                const value = row[column] ?? '';

                                                return (
                                                    <td key={`${column}-${columnIndex}`} className="px-2 py-1.5">
                                                        <input
                                                            id={`${idPrefix}-${rowIndex}-${columnIndex}`}
                                                            type="text"
                                                            value={value}
                                                            onChange={(event) =>
                                                                updateCell(rowIndex, column, event.target.value)
                                                            }
                                                            aria-label={`Baris ${rowIndex + 1} kolom ${column}`}
                                                            aria-invalid={cellError ? true : undefined}
                                                            disabled={disabled}
                                                            className={`${cellBaseClasses} ${
                                                                cellError
                                                                    ? 'border-rose-300 bg-rose-50/60 focus:border-rose-400'
                                                                    : 'border-black/5'
                                                            }`}
                                                        />
                                                        {cellError ? (
                                                            <p className="mt-0.5 text-[11px] font-medium text-rose-700">
                                                                {diagnostic === 'Kosong'
                                                                    ? 'Kunci wajib diisi'
                                                                    : 'Kunci duplikat'}
                                                            </p>
                                                        ) : null}
                                                    </td>
                                                );
                                            })}
                                            {!disabled ? (
                                                <td className="px-2 py-1.5 text-right">
                                                    <Button
                                                        type="button"
                                                        variant="ghost"
                                                        size="sm"
                                                        onClick={() => removeRow(rowIndex)}
                                                        aria-label={`Hapus baris ${rowIndex + 1}`}
                                                        className="text-rose-700 hover:bg-rose-50"
                                                    >
                                                        Hapus
                                                    </Button>
                                                </td>
                                            ) : null}
                                        </tr>
                                    );
                                })
                            )}
                        </tbody>
                    </table>
                </div>
            )}

            <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted">
                    {rows.length === 0
                        ? 'Belum ada baris.'
                        : `Menampilkan ${start + 1}–${Math.min(start + PAGE_SIZE, rows.length)} dari ${rows.length} baris`}
                    {pageCount > 1 ? ` · Halaman ${currentPage + 1} dari ${pageCount}` : ''}
                </p>
                <div className="flex items-center gap-2">
                    {!disabled ? (
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={addRow}
                            disabled={columns.length === 0}
                        >
                            Tambah baris
                        </Button>
                    ) : null}
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={() => setPage(Math.max(0, currentPage - 1))}
                        disabled={currentPage <= 0}
                    >
                        Sebelumnya
                    </Button>
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={() => setPage(Math.min(pageCount - 1, currentPage + 1))}
                        disabled={currentPage >= pageCount - 1}
                    >
                        Berikutnya
                    </Button>
                </div>
            </div>

            {error ? (
                <p
                    role="alert"
                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                >
                    {error}
                </p>
            ) : null}
        </div>
    );
}

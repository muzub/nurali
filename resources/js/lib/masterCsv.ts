import type { DataRow, ImportPreview } from '../types/masterData';

export const MAX_IMPORT_BYTES = 5 * 1024 * 1024;
export const MAX_IMPORT_COLUMNS = 100;
export const MAX_IMPORT_ROWS = 10000;
export const MAX_PREVIEW_ROWS = 20;

export type CsvDelimiter = '\t' | ',' | ';';

export type ParsedDataset = {
    preview: ImportPreview;
    rows: DataRow[];
};

export type ParseDatasetResult = ParsedDataset | { error: string };

const HEADER_WORDS: ReadonlySet<string> = new Set([
    'id',
    'name',
    'kode',
    'code',
    'nip',
    'nim',
    'key',
    'email',
    'phone',
    'status',
    'title',
    'option',
    'department',
    'division',
    'faculty',
    'role',
    'batch',
    'size',
    'supervisor',
]);

const KEY_WORDS: ReadonlySet<string> = new Set(['key', 'code', 'kode', 'nip', 'nim']);

const RESERVED_COLUMNS: ReadonlySet<string> = new Set(['__proto__', 'constructor', 'prototype']);

const DELIMITER_CANDIDATES: readonly CsvDelimiter[] = ['\t', ';', ','];

function stripLeading(text: string): string {
    return text.replace(/^\uFEFF/, '').replace(/^[\r\n]+/, '');
}

function countOutsideQuotes(text: string, delimiter: string): number {
    let count = 0;
    let inQuotes = false;

    for (let index = 0; index < text.length; index += 1) {
        const char = text[index];

        if (char === '"') {
            if (inQuotes && text[index + 1] === '"') {
                index += 1;
                continue;
            }

            inQuotes = !inQuotes;
        } else if (!inQuotes && char === delimiter) {
            count += 1;
        }
    }

    return count;
}

export function detectDelimiter(text: string): CsvDelimiter {
    const source = stripLeading(text);
    let best: CsvDelimiter = ',';
    let bestCount = 0;

    for (const candidate of DELIMITER_CANDIDATES) {
        const count = countOutsideQuotes(source, candidate);

        if (count > bestCount) {
            best = candidate;
            bestCount = count;
        }
    }

    return best;
}

function parseRows(source: string, delimiter: CsvDelimiter): string[][] {
    const rows: string[][] = [];
    let row: string[] = [];
    let cell = '';
    let inQuotes = false;
    let index = 0;

    function pushCell() {
        row.push(cell.trim());
        cell = '';
    }

    function pushRow() {
        pushCell();

        if (row.some((value) => value !== '')) {
            rows.push(row);
        }

        row = [];
    }

    while (index < source.length) {
        const char = source[index];

        if (inQuotes) {
            if (char === '"') {
                if (source[index + 1] === '"') {
                    cell += '"';
                    index += 2;
                    continue;
                }

                inQuotes = false;
                index += 1;
                continue;
            }

            cell += char;
            index += 1;
            continue;
        }

        if (char === '"' && cell.trim() === '') {
            inQuotes = true;
            cell = '';
            index += 1;
            continue;
        }

        if (char === delimiter) {
            pushCell();
            index += 1;
            continue;
        }

        if (char === '\r' || char === '\n') {
            if (char === '\r' && source[index + 1] === '\n') {
                index += 1;
            }

            pushRow();
            index += 1;
            continue;
        }

        cell += char;
        index += 1;
    }

    if (inQuotes) {
        throw new Error('Tanda kutip ganda tidak ditutup dengan benar.');
    }

    if (cell !== '' || row.length > 0) {
        pushRow();
    }

    return rows;
}

function trimTrailingEmptyCells(cells: string[]): string[] {
    const next = [...cells];

    while (next.length > 0 && next[next.length - 1] === '') {
        next.pop();
    }

    return next;
}

function hasHeaderWord(value: string): boolean {
    const tokens = value
        .toLowerCase()
        .split(/[^a-z0-9]+/)
        .filter((token) => token !== '');

    return tokens.some((token) => HEADER_WORDS.has(token));
}

function uniqueColumnNames(raw: string[]): string[] {
    const used = new Set<string>();
    const result: string[] = [];

    raw.forEach((value, index) => {
        const base = value.trim() || `Column ${index + 1}`;
        let candidate = base;
        let suffix = 2;

        while (used.has(candidate.toLowerCase())) {
            candidate = `${base} ${suffix}`;
            suffix += 1;
        }

        used.add(candidate.toLowerCase());
        result.push(candidate);
    });

    return result;
}

function detectKeyColumn(columns: string[]): string {
    if (columns.length === 0) {
        return '';
    }

    const lowered = columns.map((column) => column.toLowerCase());
    const exactId = lowered.findIndex((column) => column === 'id');

    if (exactId >= 0) {
        return columns[exactId];
    }

    const containsId = lowered.findIndex((column) => column.includes('id'));

    if (containsId >= 0) {
        return columns[containsId];
    }

    const keyword = lowered.findIndex((column) => KEY_WORDS.has(column));

    if (keyword >= 0) {
        return columns[keyword];
    }

    return columns[0];
}

function emptyPreview(delimiter: CsvDelimiter): ImportPreview {
    return {
        columns: [],
        sample_rows: [],
        total_rows: 0,
        detected_key: '',
        duplicates: [],
        blank_keys: 0,
        has_header: false,
        delimiter,
    };
}

function parseDataset(text: string): ParsedDataset {
    const source = stripLeading(text);
    const delimiter = detectDelimiter(source);

    if (source.trim() === '') {
        return { preview: emptyPreview(delimiter), rows: [] };
    }

    const rawRows = parseRows(source, delimiter)
        .map(trimTrailingEmptyCells)
        .filter((cells) => cells.length > 0);

    if (rawRows.length === 0) {
        return { preview: emptyPreview(delimiter), rows: [] };
    }

    const firstRow = rawRows[0];
    const hasHeader = firstRow.some(hasHeaderWord);
    const headerCells = hasHeader ? firstRow : [];
    const dataCells = hasHeader ? rawRows.slice(1) : rawRows;
    const width = Math.max(headerCells.length, ...dataCells.map((cells) => cells.length), 0);

    if (width === 0) {
        return { preview: emptyPreview(delimiter), rows: [] };
    }

    const baseHeader = Array.from({ length: width }, (_, index) => headerCells[index] ?? '');
    const columns = uniqueColumnNames(baseHeader);
    const rows: DataRow[] = dataCells.map((cells) => {
        const row: DataRow = {};

        columns.forEach((column, index) => {
            row[column] = (cells[index] ?? '').trim();
        });

        return row;
    });

    const keyColumn = detectKeyColumn(columns);
    const counts = new Map<string, number>();
    let blankKeys = 0;

    for (const row of rows) {
        const key = (row[keyColumn] ?? '').trim();

        if (key === '') {
            blankKeys += 1;
            continue;
        }

        counts.set(key, (counts.get(key) ?? 0) + 1);
    }

    const duplicates = Array.from(counts.entries())
        .filter(([, count]) => count > 1)
        .map(([key, count]) => ({ key, count }));

    const preview: ImportPreview = {
        columns,
        sample_rows: rows.slice(0, MAX_PREVIEW_ROWS).map((row) => ({ ...row })),
        total_rows: rows.length,
        detected_key: keyColumn,
        duplicates,
        blank_keys: blankKeys,
        has_header: hasHeader,
        delimiter,
    };

    return { preview, rows };
}

export function parseDelimitedText(text: string): ImportPreview {
    return parseDataset(typeof text === 'string' ? text : '').preview;
}

function byteLength(text: string): number {
    if (typeof TextEncoder !== 'undefined') {
        return new TextEncoder().encode(text).length;
    }

    return text.length;
}

export function parseCsvToDataset(text: string): ParseDatasetResult {
    const input = typeof text === 'string' ? text : '';

    if (byteLength(input) > MAX_IMPORT_BYTES) {
        return { error: 'Ukuran data melebihi batas 5 MB.' };
    }

    let parsed: ParsedDataset;

    try {
        parsed = parseDataset(input);
    } catch (error) {
        return { error: error instanceof Error && error.message ? error.message : 'Data tidak dapat dibaca.' };
    }

    const { preview, rows } = parsed;

    if (preview.columns.length === 0) {
        return { error: 'Tidak ada kolom yang terdeteksi dari data.' };
    }

    if (preview.columns.length > MAX_IMPORT_COLUMNS) {
        return {
            error: `Jumlah kolom (${preview.columns.length}) melebihi batas ${MAX_IMPORT_COLUMNS} kolom.`,
        };
    }

    const reserved = preview.columns.find((column) => RESERVED_COLUMNS.has(column.toLowerCase()));

    if (reserved) {
        return { error: `Nama kolom "${reserved}" tidak diizinkan.` };
    }

    if (rows.length === 0) {
        return { error: 'Tidak ada baris data untuk diimpor.' };
    }

    if (rows.length > MAX_IMPORT_ROWS) {
        return {
            error: `Jumlah baris (${rows.length}) melebihi batas ${MAX_IMPORT_ROWS} baris.`,
        };
    }

    return { preview, rows };
}

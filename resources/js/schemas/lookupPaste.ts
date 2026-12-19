import { uniqueFieldId } from './pages';
import type { PageField } from '../types';

export interface ParsedLookupPaste {
    columns: string[];
    rows: Record<string, string>[];
}

export type ParseLookupPasteResult = { ok: true; table: ParsedLookupPaste } | { ok: false; error: string };

function detectDelimiter(raw: string): string {
    let inQuotes = false;
    const counts: Record<string, number> = { '\t': 0, ';': 0, ',': 0 };

    for (let index = 0; index < raw.length; index += 1) {
        const character = raw[index];

        if (character === '"') {
            if (inQuotes && raw[index + 1] === '"') {
                index += 1;
            } else {
                inQuotes = !inQuotes;
            }
            continue;
        }

        if (inQuotes) {
            continue;
        }

        if (character === '\n' || character === '\r') {
            break;
        }

        if (character === '\t' || character === ';' || character === ',') {
            counts[character] = (counts[character] ?? 0) + 1;
        }
    }

    if ((counts['\t'] ?? 0) > Math.max(counts[';'] ?? 0, counts[','] ?? 0)) {
        return '\t';
    }

    if ((counts[';'] ?? 0) > (counts[','] ?? 0)) {
        return ';';
    }

    return ',';
}

function parseDelimited(raw: string, delimiter: string): string[][] {
    const records: string[][] = [];
    let row: string[] = [];
    let cell = '';
    let inQuotes = false;

    function endRow() {
        row.push(cell);
        cell = '';
        if (row.some((value) => value.trim() !== '')) {
            records.push(row);
        }
        row = [];
    }

    for (let index = 0; index < raw.length; index += 1) {
        const character = raw[index];

        if (inQuotes) {
            if (character === '"') {
                if (raw[index + 1] === '"') {
                    cell += '"';
                    index += 1;
                } else {
                    inQuotes = false;
                }
            } else {
                cell += character;
            }
            continue;
        }

        if (character === '"' && cell.trim() === '') {
            cell = '';
            inQuotes = true;
            continue;
        }

        if (character === delimiter) {
            row.push(cell);
            cell = '';
            continue;
        }

        if (character === '\r') {
            if (raw[index + 1] === '\n') {
                index += 1;
            }
            endRow();
            continue;
        }

        if (character === '\n') {
            endRow();
            continue;
        }

        cell += character;
    }

    if (inQuotes) {
        throw new Error('Tanda kutip tidak ditutup dengan benar.');
    }

    if (cell !== '' || row.length > 0) {
        endRow();
    }

    return records;
}

export function parseLookupPaste(rawInput: string): ParseLookupPasteResult {
    const raw = rawInput.replace(/^\uFEFF/, '');

    if (raw.trim() === '') {
        return { ok: false, error: 'Tempel data minimal 2 kolom dan 1 baris.' };
    }

    let records: string[][];
    try {
        records = parseDelimited(raw, detectDelimiter(raw));
    } catch (error) {
        return { ok: false, error: error instanceof Error ? error.message : 'Data tidak dapat dibaca.' };
    }

    if (records.length < 2) {
        return { ok: false, error: 'Data harus memiliki baris header dan minimal 1 baris isi.' };
    }

    const columns = (records[0] ?? []).map((value) => value.trim());

    if (columns.length < 2) {
        return { ok: false, error: 'Data harus memiliki minimal 2 kolom.' };
    }

    if (columns.some((column) => column === '')) {
        return { ok: false, error: 'Semua kolom header wajib memiliki nama.' };
    }

    const seenColumns = new Set<string>();
    for (const column of columns) {
        const normalized = column.toLowerCase();
        if (seenColumns.has(normalized)) {
            return { ok: false, error: `Kolom "${column}" duplikat di header.` };
        }
        seenColumns.add(normalized);
    }

    const dataRecords = records.slice(1);

    if (dataRecords.length === 0) {
        return { ok: false, error: 'Data harus memiliki minimal 1 baris isi.' };
    }

    if (dataRecords.length > 10000) {
        return { ok: false, error: 'Data maksimal 10.000 baris.' };
    }

    const rows: Record<string, string>[] = dataRecords.map((record) => {
        const row: Record<string, string> = {};
        columns.forEach((column, index) => {
            row[column] = (record[index] ?? '').trim();
        });
        return row;
    });

    return { ok: true, table: { columns, rows } };
}

export function chooseLookupKeyColumn(columns: string[]): string {
    const normalized = columns.map((column) => column.trim().toLowerCase());
    const idMatch = normalized.find((column) => column.split(/[^a-z0-9]+/).includes('id'));
    if (idMatch !== undefined) {
        return columns[normalized.indexOf(idMatch)] ?? columns[0] ?? '';
    }

    const keyMatch = normalized.find(
        (column) => column.includes('kode') || column.includes('code') || column.includes('key'),
    );
    if (keyMatch !== undefined) {
        return columns[normalized.indexOf(keyMatch)] ?? columns[0] ?? '';
    }

    return columns[0] ?? '';
}

export interface LookupKeyValidation {
    blankCount: number;
    duplicateKeys: string[];
}

export function validateLookupKeys(rows: Record<string, string>[], keyColumn: string): LookupKeyValidation {
    let blankCount = 0;
    const seen = new Set<string>();
    const duplicates: string[] = [];
    const duplicateSet = new Set<string>();

    for (const row of rows) {
        const raw = row[keyColumn] ?? '';
        const trimmed = raw.trim();
        if (trimmed === '') {
            blankCount += 1;
            continue;
        }
        const folded = trimmed.toLowerCase();
        if (seen.has(folded)) {
            if (!duplicateSet.has(folded)) {
                duplicateSet.add(folded);
                duplicates.push(trimmed);
            }
        } else {
            seen.add(folded);
        }
    }

    return { blankCount, duplicateKeys: duplicates };
}

function dependentFieldForColumn(column: string, triggerId: string, existingIds: string[]): PageField {
    const normalized = column.trim().toLowerCase();
    const isEmail = normalized.includes('email') || normalized.includes('e-mail') || normalized.includes('surel');
    const isPhone =
        normalized.includes('phone') ||
        normalized.includes('telepon') ||
        normalized.includes('telp') ||
        normalized.includes('whatsapp') ||
        normalized.includes('handphone') ||
        normalized.split(/[^a-z0-9]+/).includes('wa') ||
        normalized.split(/[^a-z0-9]+/).includes('hp');

    return {
        id: uniqueFieldId(column, existingIds),
        type: isEmail ? 'email' : isPhone ? 'phone' : 'short',
        label: column,
        required: false,
        description: '',
        placeholder: '',
        options: [],
        sensitive: isEmail || isPhone,
        default_value: '',
        lookup_field: triggerId,
        lookup_column: column,
    };
}

export function buildLookupFieldsFromPaste(
    dataset: { id: string; version: number; columns: string[]; key_column: string },
    keyColumn: string,
    existingFields: PageField[],
): PageField[] {
    const existingIds = existingFields.map((field) => field.id);
    const triggerId = uniqueFieldId(`${keyColumn} lookup`, existingIds);
    const trigger: PageField = {
        id: triggerId,
        type: 'lookup',
        label: keyColumn,
        required: true,
        description: '',
        placeholder: `Masukkan ${keyColumn}`,
        options: [],
        sensitive: false,
        default_value: '',
        master_id: dataset.id,
        master_version: dataset.version,
        key_column: keyColumn || dataset.key_column,
    };

    const dependents: PageField[] = [];
    const usedIds = [...existingIds, triggerId];

    for (const column of dataset.columns) {
        if (column === keyColumn) {
            continue;
        }
        const field = dependentFieldForColumn(column, triggerId, usedIds);
        usedIds.push(field.id);
        dependents.push(field);
    }

    return [trigger, ...dependents];
}

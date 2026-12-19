// RFC4180-ish parser mirroring `src/services/governance.rs::parse_csv`:
// strips a UTF-8 BOM, sniffs delimiter from the first record (tab > semicolon > comma),
// supports quoted cells with embedded newlines/escaped quotes, skips `#` comment rows,
// allows variable widths and trims cells.

export type GovernanceDelimiter = '\t' | ';' | ',';

export function sniffGovernanceDelimiter(input: string): GovernanceDelimiter {
    let inQuotes = false;
    let tabs = 0;
    let commas = 0;
    let semicolons = 0;

    for (let index = 0; index < input.length; index += 1) {
        const current = input[index];

        if (inQuotes) {
            if (current === '"') {
                if (input[index + 1] === '"') {
                    index += 1;
                    continue;
                }
                inQuotes = false;
            }
            continue;
        }

        if (current === '"') {
            inQuotes = true;
        } else if (current === '\t') {
            tabs += 1;
        } else if (current === ',') {
            commas += 1;
        } else if (current === ';') {
            semicolons += 1;
        } else if (current === '\n' || current === '\r') {
            break;
        }
    }

    if (tabs > commas && tabs > semicolons) {
        return '\t';
    }

    if (semicolons > commas) {
        return ';';
    }

    return ',';
}

export function parseGovernanceCsv(raw: string): string[][] {
    const input = raw.startsWith('\uFEFF') ? raw.slice(1) : raw;

    if (input.trim() === '') {
        return [];
    }

    const delimiter = sniffGovernanceDelimiter(input);
    const chars = Array.from(input);
    const rows: string[][] = [];
    let row: string[] = [];
    let field = '';
    let inQuotes = false;
    let fieldStarted = false;
    let atRowStart = true;
    let index = 0;

    while (index < chars.length) {
        const current = chars[index];

        if (inQuotes) {
            if (current === '"') {
                if (index + 1 < chars.length && chars[index + 1] === '"') {
                    field += '"';
                    index += 2;
                    continue;
                }
                inQuotes = false;
                index += 1;
                continue;
            }
            field += current;
            index += 1;
            continue;
        }

        if (!fieldStarted && field === '' && (current === ' ' || current === '\t')) {
            index += 1;
            continue;
        }

        if (atRowStart && row.length === 0 && !fieldStarted && current === '#') {
            while (index < chars.length && chars[index] !== '\n') {
                index += 1;
            }
            if (index < chars.length) {
                index += 1;
            }
            atRowStart = true;
            continue;
        }

        if (current === '"' && !fieldStarted && field === '') {
            inQuotes = true;
            fieldStarted = true;
            atRowStart = false;
            index += 1;
            continue;
        }

        if (current === delimiter) {
            row.push(field.trim());
            field = '';
            fieldStarted = false;
            atRowStart = false;
            index += 1;
            continue;
        }

        if (current === '\r' || current === '\n') {
            if (current === '\r' && index + 1 < chars.length && chars[index + 1] === '\n') {
                index += 1;
            }
            if (fieldStarted || field !== '' || row.length > 0) {
                row.push(field.trim());
                field = '';
                fieldStarted = false;
                if (!(row.length === 1 && row[0] === '')) {
                    rows.push(row);
                } else {
                    row = [];
                }
            }
            atRowStart = true;
            index += 1;
            continue;
        }

        field += current;
        fieldStarted = true;
        atRowStart = false;
        index += 1;
    }

    if (inQuotes) {
        throw new Error('Tanda kutip ganda tidak ditutup dengan benar.');
    }

    if (fieldStarted || field !== '' || row.length > 0) {
        row.push(field.trim());
        if (!(row.length === 1 && row[0] === '')) {
            rows.push(row);
        }
    }

    return rows;
}

export function normalizeGovernanceHeaders(headers: string[]): string[] {
    return headers.map((header) => header.trim().toLowerCase());
}

/** Maps parsed CSV data rows to the normalized header keys expected by BulkCommitRequest. */
export function buildGovernanceCommitRows(rawCsv: string): { headers: string[]; rows: Record<string, string>[] } {
    const table = parseGovernanceCsv(rawCsv);

    if (table.length === 0) {
        throw new Error('CSV kosong.');
    }

    const headers = normalizeGovernanceHeaders(table[0]);
    const rows = table.slice(1).map((dataRow) => {
        const mapped = Object.create(null) as Record<string, string>;
        headers.forEach((header, index) => {
            mapped[header] = (dataRow[index] ?? '').trim();
        });
        return mapped;
    });

    return { headers, rows };
}

export function governanceErrorMessage(body: unknown, fallback: string): string {
    if (typeof body !== 'object' || body === null) {
        return fallback;
    }

    const record = body as Record<string, unknown>;
    const fieldErrors = record.field_errors;

    if (typeof fieldErrors === 'object' && fieldErrors !== null) {
        const first = Object.values(fieldErrors as Record<string, unknown>).find(
            (value): value is string => typeof value === 'string' && value.trim() !== '',
        );
        if (first) {
            return first;
        }
    }

    return typeof record.message === 'string' && record.message.trim() !== '' ? record.message : fallback;
}

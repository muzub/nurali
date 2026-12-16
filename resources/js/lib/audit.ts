import type { AuditEvent } from '../types/audit';

export interface AuditRow {
    id: string;
    at: string;
    user: string;
    action: string;
    actionLabel: string;
    target: string;
    metadata: Record<string, unknown>;
}

function trimmed(value: string | null | undefined): string {
    return typeof value === 'string' ? value.trim() : '';
}

export function auditUserName(event: AuditEvent): string {
    return trimmed(event.actor_name) || trimmed(event.actor_email) || trimmed(event.user_id) || 'System';
}

export function auditTarget(event: AuditEvent): string {
    const type = trimmed(event.target_type);
    const id = trimmed(event.target_id);

    if (type !== '' && id !== '') {
        return `${type}:${id}`;
    }

    return type || id;
}

export function auditActionLabel(action: string): string {
    const source = typeof action === 'string' ? action : '';
    const words = source
        .replace(/[_.\-/]+/g, ' ')
        .trim()
        .split(/\s+/)
        .filter((word) => word !== '');

    if (words.length === 0) {
        return 'Aksi';
    }

    return words.map((word) => word.charAt(0).toUpperCase() + word.slice(1)).join(' ');
}

export function mapAuditRows(events: AuditEvent[]): AuditRow[] {
    return events.map((event) => ({
        id: event.id,
        at: event.created_at,
        user: auditUserName(event),
        action: event.action,
        actionLabel: auditActionLabel(event.action),
        target: auditTarget(event),
        metadata: event.metadata ?? {},
    }));
}

export function filterAuditRows(rows: AuditRow[], search: string, action: string): AuditRow[] {
    const query = (search ?? '').trim().toLowerCase();
    const selectedAction = action ?? '';

    return rows.filter((row) => {
        if (selectedAction !== '' && row.action !== selectedAction) {
            return false;
        }

        if (query === '') {
            return true;
        }

        return (
            row.action.toLowerCase().includes(query) ||
            row.target.toLowerCase().includes(query) ||
            row.user.toLowerCase().includes(query)
        );
    });
}

function csvCell(value: string): string {
    const text = typeof value === 'string' ? value : '';

    if (/[",\r\n]/.test(text)) {
        return `"${text.replace(/"/g, '""')}"`;
    }

    return text;
}

export function auditCsv(events: AuditEvent[]): string {
    const lines = ['ID,Action,Target,User,Timestamp'];

    for (const event of events) {
        lines.push(
            [
                typeof event.id === 'string' ? event.id : '',
                typeof event.action === 'string' ? event.action : '',
                auditTarget(event),
                auditUserName(event),
                typeof event.created_at === 'string' ? event.created_at : '',
            ]
                .map(csvCell)
                .join(','),
        );
    }

    return lines.join('\n');
}

export function auditCsvFilename(date = new Date()): string {
    const year = String(date.getUTCFullYear()).padStart(4, '0');
    const month = String(date.getUTCMonth() + 1).padStart(2, '0');
    const day = String(date.getUTCDate()).padStart(2, '0');

    return `nuralink-audit-log-${year}-${month}-${day}.csv`;
}

export function formatDate(value: string, timeZone = 'Asia/Jakarta'): string {
    const date = new Date(value);

    if (Number.isNaN(date.getTime())) {
        return '';
    }

    return new Intl.DateTimeFormat('en-GB', {
        day: '2-digit',
        month: 'short',
        year: 'numeric',
        timeZone,
    }).format(date);
}

export function formatDateTime(value: string | null | undefined, timeZone = 'Asia/Jakarta'): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '';
    }

    const date = new Date(value);

    if (Number.isNaN(date.getTime())) {
        return '';
    }

    const dateLabel = formatDate(value, timeZone);

    if (dateLabel === '') {
        return '';
    }

    const timeLabel = new Intl.DateTimeFormat('en-GB', {
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
        timeZone,
    }).format(date);

    return `${dateLabel} · ${timeLabel}`;
}

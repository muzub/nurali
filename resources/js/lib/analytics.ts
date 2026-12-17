import type { AnalyticsFilters } from '../types/analytics';
import { formatDateTime } from './format';

export const PERIOD_OPTIONS = [7, 30, 90] as const;
export type PeriodDays = (typeof PERIOD_OPTIONS)[number];
export const DEFAULT_PERIOD_DAYS: PeriodDays = 30;
export const DEFAULT_TIMEZONE = 'UTC';

export interface TimezoneOption {
    value: string;
    label: string;
}

export const TIMEZONE_OPTIONS: TimezoneOption[] = [
    { value: 'UTC', label: 'UTC' },
    { value: 'Asia/Jakarta', label: 'WIB · Asia/Jakarta (UTC+7)' },
    { value: 'Asia/Makassar', label: 'WITA · Asia/Makassar (UTC+8)' },
    { value: 'Asia/Jayapura', label: 'WIT · Asia/Jayapura (UTC+9)' },
];

const numberFormatter = new Intl.NumberFormat('id-ID');
const shortDateFormatter = new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short', timeZone: 'UTC' });
const longDateFormatter = new Intl.DateTimeFormat('id-ID', {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    year: 'numeric',
    timeZone: 'UTC',
});
const DATE_ONLY_PATTERN = /^\d{4}-\d{2}-\d{2}$/;

export function safeCount(value: number | null | undefined): number {
    return typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : 0;
}

export function formatCount(value: number | null | undefined): string {
    return numberFormatter.format(safeCount(value));
}

export function normalizePeriodDays(days: number | null | undefined): PeriodDays {
    return days === 7 || days === 30 || days === 90 ? days : DEFAULT_PERIOD_DAYS;
}

export function timezoneOptions(current: string): TimezoneOption[] {
    const value = current.trim();

    if (value === '' || TIMEZONE_OPTIONS.some((option) => option.value === value)) {
        return TIMEZONE_OPTIONS;
    }

    return [...TIMEZONE_OPTIONS, { value, label: `${value} (saat ini)` }];
}

export function buildAnalyticsParams(
    filters: Pick<AnalyticsFilters, 'project_id' | 'days' | 'timezone'>,
    overrides: Partial<Pick<AnalyticsFilters, 'project_id' | 'days' | 'timezone'>> = {},
): Record<string, string> {
    const projectId = (overrides.project_id !== undefined ? overrides.project_id : filters.project_id)?.trim() ?? '';
    const days = normalizePeriodDays(overrides.days !== undefined ? overrides.days : filters.days);
    const timezone = (overrides.timezone !== undefined ? overrides.timezone : filters.timezone)?.trim() ?? '';
    const params: Record<string, string> = { days: String(days) };

    if (projectId !== '') {
        params.project_id = projectId;
    }

    if (timezone !== '') {
        params.timezone = timezone;
    }

    return params;
}

function parseSeriesDate(value: string): Date | null {
    const trimmed = value.trim();

    if (trimmed === '') {
        return null;
    }

    // Date-only buckets come from the backend as YYYY-MM-DD; pin them to UTC so the
    // label never shifts to the previous day in negative-offset timezones.
    const date = DATE_ONLY_PATTERN.test(trimmed) ? new Date(`${trimmed}T00:00:00Z`) : new Date(trimmed);

    return Number.isNaN(date.getTime()) ? null : date;
}

export function formatShortSeriesDate(value: string): string {
    const date = parseSeriesDate(value);

    return date ? shortDateFormatter.format(date) : value;
}

export function formatLongSeriesDate(value: string): string {
    const date = parseSeriesDate(value);

    return date ? longDateFormatter.format(date) : value;
}

export function formatAnalyticsTimestamp(value: string | null | undefined, timezone: string): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '';
    }

    try {
        return formatDateTime(value, timezone.trim() || DEFAULT_TIMEZONE);
    } catch {
        return formatDateTime(value);
    }
}

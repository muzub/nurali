import { Link } from '@inertiajs/react';
import { useEffect, useMemo, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import { cellText, comparisonDelta, fetchResponseQuery, responseQueryTimeZoneLabel } from '../../lib/responseQuery';
import type {
    ResponseQueryColumn,
    ResponseQueryComparisonEffect,
    ResponseQueryRequest,
    ResponseQueryResult,
    ResponseQueryRow,
} from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';

interface ResponseListPaneProps {
    selectedPageId: string;
    selectedSubmissionId: string | null;
}

interface FilterFormState {
    searchText: string;
    searchField: string;
    dateFrom: string;
    dateTo: string;
    comparisonFrom: string;
    comparisonTo: string;
    timezone: string;
    reviewStatus: string;
    selected: Record<string, string[]>;
    sortField: string;
    sortDir: 'asc' | 'desc';
}

type AppliedQuery = FilterFormState & { page: number };

const EMPTY_FORM: FilterFormState = {
    searchText: '',
    searchField: '',
    dateFrom: '',
    dateTo: '',
    comparisonFrom: '',
    comparisonTo: '',
    timezone: 'UTC',
    reviewStatus: '',
    selected: {},
    sortField: 'submitted',
    sortDir: 'desc',
};

const TIMEZONES = ['UTC', 'Asia/Jakarta', 'Asia/Makassar', 'Asia/Jayapura'];

const REVIEW_STATUS_OPTIONS = [
    { value: '', label: 'Semua status review' },
    { value: 'pending', label: 'Pending' },
    { value: 'approved', label: 'Approved' },
    { value: 'rejected', label: 'Rejected' },
    { value: 'not_applicable', label: 'Tidak berlaku' },
];

function buildRequest(query: AppliedQuery): ResponseQueryRequest {
    const request: ResponseQueryRequest = {
        page: query.page,
        limit: 20,
        sort: [{ field: query.sortField, direction: query.sortDir }],
    };
    const text = query.searchText.trim();
    if (text !== '') {
        request.search = {
            text,
            mode: 'contains',
            ...(query.searchField !== '' ? { field: query.searchField } : {}),
        };
    }
    request.date = {
        field: 'submitted',
        timezone: query.timezone,
        ...(query.dateFrom !== '' ? { from: query.dateFrom } : {}),
        ...(query.dateTo !== '' ? { to: query.dateTo } : {}),
    };
    if (query.comparisonFrom !== '' || query.comparisonTo !== '') {
        request.comparison = {
            date: {
                timezone: query.timezone,
                ...(query.comparisonFrom !== '' ? { from: query.comparisonFrom } : {}),
                ...(query.comparisonTo !== '' ? { to: query.comparisonTo } : {}),
            },
        };
    }
    if (query.reviewStatus !== '') {
        request.review_status = query.reviewStatus;
    }
    const filters = Object.entries(query.selected)
        .filter(([, values]) => values.length > 0)
        .map(([field, values]) => ({ field, operator: 'in', values }));
    if (filters.length > 0) {
        request.filters = filters;
    }
    return request;
}

function ReviewBadge({ row }: { row: ResponseQueryRow }) {
    if (row.review_policy_unknown) {
        return <Badge tone="warning">Kebijakan review tidak diketahui</Badge>;
    }
    if (!row.review_applicable) {
        return <Badge tone="neutral">Review tidak berlaku</Badge>;
    }
    const category = row.review_category;
    const tone =
        category === 'approved'
            ? 'success'
            : category === 'rejected'
              ? 'danger'
              : category === 'in_progress'
                ? 'info'
                : 'warning';
    return <Badge tone={tone}>{row.review_label || row.review_status || 'Pending'}</Badge>;
}

function sortLabel(column: ResponseQueryColumn): string {
    return column.label.trim() || column.field_id;
}

function signedCount(value: number): string {
    if (value > 0) {
        return `+${value}`;
    }
    return String(value);
}

function numericEffectText(value: string | null | undefined): string {
    return typeof value === 'string' && value !== '' ? value : '—';
}

function ComparisonEffectRow({ effect }: { effect: ResponseQueryComparisonEffect }) {
    return (
        <article className="flex flex-col gap-2.5 rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface-2)] p-3 text-xs">
            <div className="flex flex-wrap items-center gap-2">
                <h4 className="font-semibold text-ink">{effect.label || effect.key}</h4>
                <Badge tone="neutral">{effect.kind === 'number' ? 'Numerik' : 'Kategori'}</Badge>
                {effect.state === 'suppressed' ? <Badge tone="warning">Efek disembunyikan</Badge> : null}
            </div>
            {effect.reason ? (
                <p className="text-muted">
                    {effect.reason} · basis {effect.current_base_n} vs {effect.comparison_base_n}
                </p>
            ) : null}
            {effect.kind === 'number' ? (
                <>
                    <dl className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                        <div>
                            <dt className="text-muted">Rata-rata saat ini</dt>
                            <dd className="font-mono text-ink">{numericEffectText(effect.current_mean)}</dd>
                        </div>
                        <div>
                            <dt className="text-muted">Pembanding</dt>
                            <dd className="font-mono text-ink">{numericEffectText(effect.comparison_mean)}</dd>
                        </div>
                        <div>
                            <dt className="text-muted">Selisih mean</dt>
                            <dd className="font-mono text-ink">{numericEffectText(effect.mean_difference)}</dd>
                        </div>
                        <div>
                            <dt className="text-muted">Pooled mean</dt>
                            <dd className="font-mono text-ink">{numericEffectText(effect.pooled_mean)}</dd>
                        </div>
                    </dl>
                    {effect.state === 'available' ? (
                        <p className="text-muted">
                            Basis jawaban: {effect.current_base_n} saat ini vs {effect.comparison_base_n} pembanding
                            {effect.unit ? ` · satuan ${effect.unit}` : ''}.
                        </p>
                    ) : null}
                </>
            ) : (
                <>
                    {effect.options && effect.options.length > 0 ? (
                        <ul className="flex flex-col gap-1.5">
                            {effect.options.map((option) => (
                                <li
                                    key={option.value}
                                    className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--r-sm)] border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5"
                                >
                                    <span className="min-w-0 font-medium break-words text-ink">{option.label}</span>
                                    <span className="font-mono text-muted">
                                        {option.current_count} vs {option.comparison_count}
                                    </span>
                                    {option.state === 'available' ? (
                                        <span className="w-full font-mono text-muted sm:w-auto">
                                            {numericEffectText(option.current_rate)}% vs{' '}
                                            {numericEffectText(option.comparison_rate)}% · Δ{' '}
                                            {numericEffectText(option.difference_points)} poin · RR{' '}
                                            {numericEffectText(option.relative_risk)}
                                        </span>
                                    ) : (
                                        <span className="w-full text-muted sm:w-auto">
                                            {option.reason || 'Rasio disembunyikan'}
                                        </span>
                                    )}
                                </li>
                            ))}
                        </ul>
                    ) : (
                        <p className="text-muted">Distribusi opsi tidak tersedia atau disembunyikan.</p>
                    )}
                    {effect.options_truncated ? (
                        <p className="text-muted">Menampilkan maksimal 12 opsi dengan hitungan terbesar.</p>
                    ) : null}
                </>
            )}
        </article>
    );
}

function ComparisonPanel({ result }: { result: ResponseQueryResult }) {
    const comparison = result.comparison;
    if (!comparison) {
        return null;
    }
    const delta = comparisonDelta(result.total, comparison);
    const range = `${comparison.date.from || 'awal'} s.d. ${comparison.date.to || 'akhir'}`;
    const effects = comparison.effects ?? [];
    return (
        <section aria-label="Ringkasan perbandingan" className="flex flex-col gap-3 card-surface p-5">
            <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-base leading-snug font-semibold text-ink">Perbandingan periode</h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Pembanding: {range} · {responseQueryTimeZoneLabel(comparison.date.timezone)}
                        {comparison.versions.length > 0 ? ` · versi ${comparison.versions.join(', ')}` : ''}
                    </p>
                </div>
                <div className="flex flex-wrap items-center gap-1.5">
                    <Badge tone={comparison.state === 'incompatible' ? 'warning' : 'info'}>
                        {comparison.state === 'incompatible' ? 'Tidak kompatibel' : 'Tersedia'}
                    </Badge>
                    {comparison.state === 'available' && comparison.overlap ? (
                        <Badge tone="warning">Efek disembunyikan</Badge>
                    ) : null}
                </div>
            </div>

            {comparison.state === 'incompatible' ? (
                <p role="alert" className="alert alert-warning">
                    {comparison.reason || 'Filter atau pencarian tidak tersedia pada versi pembanding.'}
                </p>
            ) : (
                <>
                    <dl className="grid gap-3 text-xs sm:grid-cols-4">
                        <div className="surface-inset px-3 py-2.5">
                            <dt className="text-muted">Respons saat ini</dt>
                            <dd className="mt-1 font-mono text-base font-semibold text-ink">{result.total}</dd>
                        </div>
                        <div className="surface-inset px-3 py-2.5">
                            <dt className="text-muted">Respons pembanding</dt>
                            <dd className="mt-1 font-mono text-base font-semibold text-ink">{comparison.total}</dd>
                        </div>
                        <div className="surface-inset px-3 py-2.5">
                            <dt className="text-muted">Selisih</dt>
                            <dd className="mt-1 font-mono text-base font-semibold text-ink">
                                {signedCount(delta.difference)}
                            </dd>
                        </div>
                        <div className="surface-inset px-3 py-2.5">
                            <dt className="text-muted">Persentase</dt>
                            <dd className="mt-1 font-mono text-base font-semibold text-ink">
                                {delta.percentage ?? 'Tidak tersedia'}
                            </dd>
                        </div>
                    </dl>

                    {comparison.overlap && comparison.overlap_reason ? (
                        <p role="status" className="alert alert-warning">
                            {comparison.overlap_reason}
                        </p>
                    ) : null}

                    {!comparison.overlap && effects.length > 0 ? (
                        <div className="grid gap-3 md:grid-cols-2">
                            {effects.map((effect) => (
                                <ComparisonEffectRow key={effect.key} effect={effect} />
                            ))}
                        </div>
                    ) : !comparison.overlap ? (
                        <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Belum ada efek perbandingan yang dapat ditampilkan. Field sensitif/tidak berpasangan
                            dilewati, dan efek disembunyikan bila basis jawaban kurang dari 20.
                        </p>
                    ) : null}
                </>
            )}
        </section>
    );
}

export default function ResponseListPane({ selectedPageId, selectedSubmissionId }: ResponseListPaneProps) {
    const [form, setForm] = useState<FilterFormState>(EMPTY_FORM);
    const [applied, setApplied] = useState<AppliedQuery>({ ...EMPTY_FORM, page: 1 });
    const [result, setResult] = useState<ResponseQueryResult | null>(null);
    const [loading, setLoading] = useState(true);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        const controller = new AbortController();
        let cancelled = false;
        setLoading(true);
        setError(null);
        fetchResponseQuery(selectedPageId, buildRequest(applied), controller.signal)
            .then((response) => {
                if (!cancelled) {
                    setResult(response);
                }
            })
            .catch((cause: unknown) => {
                if (cancelled || (cause instanceof DOMException && cause.name === 'AbortError')) {
                    return;
                }
                setResult(null);
                setError(cause instanceof Error ? cause.message : 'Respons gagal dimuat. Coba lagi.');
            })
            .finally(() => {
                if (!cancelled) {
                    setLoading(false);
                }
            });
        return () => {
            cancelled = true;
            controller.abort();
        };
    }, [selectedPageId, applied]);

    const columns = useMemo(() => result?.columns ?? [], [result]);
    const sortableColumns = useMemo(() => columns.filter((column) => column.sortable), [columns]);
    const searchableColumns = useMemo(() => columns.filter((column) => column.searchable), [columns]);
    const columnById = useMemo(() => new Map(columns.map((column) => [column.field_id, column])), [columns]);
    const summaryColumns = useMemo(() => columns.filter((column) => !column.sensitive).slice(0, 8), [columns]);

    useEffect(() => {
        if (form.sortField === 'submitted' || form.sortField === 'receipt') {
            return;
        }
        if (result && !sortableColumns.some((column) => column.field_id === form.sortField)) {
            setForm((previous) => ({ ...previous, sortField: 'submitted', sortDir: 'desc' }));
        }
    }, [form.sortField, result, sortableColumns]);

    function handleApply(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        setApplied({ ...form, page: 1 });
    }

    function handleReset() {
        setForm(EMPTY_FORM);
        setApplied({ ...EMPTY_FORM, page: 1 });
    }

    function toggleFacetOption(field: string, value: string) {
        setForm((previous) => {
            const current = previous.selected[field] ?? [];
            const nextValues = current.includes(value) ? current.filter((item) => item !== value) : [...current, value];
            const nextSelected = { ...previous.selected };
            if (nextValues.length === 0) {
                delete nextSelected[field];
            } else {
                nextSelected[field] = nextValues;
            }
            return { ...previous, selected: nextSelected };
        });
    }

    function clearFacet(field: string) {
        setForm((previous) => {
            const nextSelected = { ...previous.selected };
            delete nextSelected[field];
            return { ...previous, selected: nextSelected };
        });
    }

    function goToPage(page: number) {
        setApplied((previous) => ({ ...previous, page: Math.max(1, page) }));
    }

    const totalPages = result ? Math.max(1, Math.ceil(result.total / Math.max(1, result.limit))) : 1;
    const page = result?.page ?? 1;

    return (
        <div className="flex min-w-0 flex-col gap-4">
            <form onSubmit={handleApply} noValidate className="flex flex-col gap-4 card-surface p-5">
                <div className="flex flex-wrap items-start justify-between gap-2">
                    <div>
                        <h2 className="font-display text-base leading-snug font-semibold text-ink">
                            Filter &amp; pencarian respons
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Cari berdasarkan receipt, nama, atau field yang diizinkan. Facet dihitung dari data yang
                            cocok tanpa filter bidang itu sendiri.
                        </p>
                    </div>
                    {result ? (
                        <div className="flex flex-wrap items-center gap-2 text-xs text-muted">
                            <Badge tone="neutral">{result.total} cocok</Badge>
                            {result.search_active ? <Badge tone="info">Pencarian aktif</Badge> : null}
                            <span>Zona: {responseQueryTimeZoneLabel(result.timezone)}</span>
                        </div>
                    ) : null}
                </div>

                <div className="grid gap-3 md:grid-cols-2">
                    <div className="flex flex-col">
                        <label htmlFor="response-query-search" className="field-label">
                            Kata kunci
                        </label>
                        <input
                            id="response-query-search"
                            type="search"
                            value={form.searchText}
                            onChange={(event) =>
                                setForm((previous) => ({ ...previous, searchText: event.target.value }))
                            }
                            placeholder="Contoh: Ani, Alpha, atau nomor receipt…"
                            maxLength={200}
                            autoComplete="off"
                            className="input-field h-10"
                        />
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor="response-query-search-field" className="field-label">
                            Cari pada
                        </label>
                        <select
                            id="response-query-search-field"
                            value={form.searchField}
                            onChange={(event) =>
                                setForm((previous) => ({ ...previous, searchField: event.target.value }))
                            }
                            className="select-field h-10"
                        >
                            <option value="">Semua field yang dapat dicari &amp; receipt</option>
                            <option value="receipt">Nomor receipt</option>
                            {searchableColumns.map((column) => (
                                <option key={column.field_id} value={column.field_id}>
                                    {sortLabel(column)}
                                    {column.sensitive ? ' (sensitif)' : ''}
                                </option>
                            ))}
                        </select>
                    </div>
                </div>

                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                    <div className="flex flex-col">
                        <label htmlFor="response-query-date-from" className="field-label">
                            Tanggal masuk dari
                        </label>
                        <input
                            id="response-query-date-from"
                            type="date"
                            value={form.dateFrom}
                            onChange={(event) => setForm((previous) => ({ ...previous, dateFrom: event.target.value }))}
                            className="input-field h-10"
                        />
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor="response-query-date-to" className="field-label">
                            Sampai
                        </label>
                        <input
                            id="response-query-date-to"
                            type="date"
                            value={form.dateTo}
                            onChange={(event) => setForm((previous) => ({ ...previous, dateTo: event.target.value }))}
                            className="input-field h-10"
                        />
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor="response-query-timezone" className="field-label">
                            Zona waktu tanggal
                        </label>
                        <select
                            id="response-query-timezone"
                            value={form.timezone}
                            onChange={(event) => setForm((previous) => ({ ...previous, timezone: event.target.value }))}
                            className="select-field h-10"
                        >
                            {TIMEZONES.map((zone) => (
                                <option key={zone} value={zone}>
                                    {responseQueryTimeZoneLabel(zone)}
                                </option>
                            ))}
                        </select>
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor="response-query-review-status" className="field-label">
                            Status review
                        </label>
                        <select
                            id="response-query-review-status"
                            value={form.reviewStatus}
                            onChange={(event) =>
                                setForm((previous) => ({ ...previous, reviewStatus: event.target.value }))
                            }
                            className="select-field h-10"
                        >
                            {REVIEW_STATUS_OPTIONS.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                    </div>
                </div>

                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                    <div className="flex flex-col">
                        <label htmlFor="response-query-comparison-from" className="field-label">
                            Tanggal pembanding dari
                        </label>
                        <input
                            id="response-query-comparison-from"
                            type="date"
                            value={form.comparisonFrom}
                            onChange={(event) =>
                                setForm((previous) => ({ ...previous, comparisonFrom: event.target.value }))
                            }
                            className="input-field h-10"
                        />
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor="response-query-comparison-to" className="field-label">
                            Sampai
                        </label>
                        <input
                            id="response-query-comparison-to"
                            type="date"
                            value={form.comparisonTo}
                            onChange={(event) =>
                                setForm((previous) => ({ ...previous, comparisonTo: event.target.value }))
                            }
                            className="input-field h-10"
                        />
                    </div>
                    <p className="self-end text-xs leading-relaxed text-muted sm:col-span-2">
                        Opsional. Isi rentang tanggal pembanding untuk menghitung selisih total dan efek
                        numerik/kategori. Efek disembunyikan bila tanggal dan versi tumpang tindih.
                    </p>
                </div>

                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                    <div className="flex flex-col">
                        <label htmlFor="response-query-sort-field" className="field-label">
                            Urutkan berdasarkan
                        </label>
                        <select
                            id="response-query-sort-field"
                            value={form.sortField}
                            onChange={(event) =>
                                setForm((previous) => ({ ...previous, sortField: event.target.value }))
                            }
                            className="select-field h-10"
                        >
                            <option value="submitted">Waktu masuk</option>
                            <option value="receipt">Nomor receipt</option>
                            {sortableColumns.map((column) => (
                                <option key={column.field_id} value={column.field_id}>
                                    {sortLabel(column)}
                                </option>
                            ))}
                        </select>
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor="response-query-sort-dir" className="field-label">
                            Arah urutan
                        </label>
                        <select
                            id="response-query-sort-dir"
                            value={form.sortDir}
                            onChange={(event) =>
                                setForm((previous) => ({
                                    ...previous,
                                    sortDir: event.target.value === 'asc' ? 'asc' : 'desc',
                                }))
                            }
                            className="select-field h-10"
                        >
                            <option value="desc">Menurun</option>
                            <option value="asc">Menaik</option>
                        </select>
                    </div>
                </div>

                {result && result.facets.length > 0 ? (
                    <div className="flex flex-col gap-2">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h3 className="text-xs font-semibold text-ink">Filter per pilihan</h3>
                            <span className="text-xs text-muted">Pilih satu atau lebih opsi lalu klik Terapkan.</span>
                        </div>
                        <div className="grid gap-2 md:grid-cols-2">
                            {result.facets.map((facet) => {
                                const column = columnById.get(facet.field);
                                if (!column || facet.options.length === 0) {
                                    return null;
                                }
                                const selected = form.selected[facet.field] ?? [];
                                return (
                                    <fieldset
                                        key={facet.field}
                                        className="flex flex-col gap-2 rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface-2)] p-3"
                                    >
                                        <legend className="flex w-full flex-wrap items-center justify-between gap-2 px-1 text-xs font-semibold text-ink">
                                            <span>{sortLabel(column)}</span>
                                            {selected.length > 0 ? (
                                                <button
                                                    type="button"
                                                    onClick={() => clearFacet(facet.field)}
                                                    className="text-xs font-medium text-primary hover:underline"
                                                >
                                                    Bersihkan
                                                </button>
                                            ) : null}
                                        </legend>
                                        <div className="flex flex-wrap gap-1.5">
                                            {facet.options.map((option) => {
                                                const active = selected.includes(option.value);
                                                return (
                                                    <button
                                                        key={`${facet.field}-${option.value}`}
                                                        type="button"
                                                        aria-pressed={active}
                                                        onClick={() => toggleFacetOption(facet.field, option.value)}
                                                        className={`inline-flex max-w-full items-center gap-1.5 rounded-[var(--r-sm)] border px-2.5 py-1 text-xs transition-colors ${
                                                            active
                                                                ? 'border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-contrast)]'
                                                                : 'border-[var(--border)] bg-[var(--surface)] text-ink hover:bg-[var(--row-hover)]'
                                                        }`}
                                                    >
                                                        <span className="truncate">{option.label}</span>
                                                        {typeof option.count === 'number' ? (
                                                            <span className="font-mono opacity-75">{option.count}</span>
                                                        ) : null}
                                                    </button>
                                                );
                                            })}
                                            {facet.has_more ? (
                                                <span className="self-center text-xs text-muted">+ opsi lain</span>
                                            ) : null}
                                        </div>
                                    </fieldset>
                                );
                            })}
                        </div>
                    </div>
                ) : null}

                {error ? (
                    <p role="alert" className="alert alert-danger">
                        {error}
                    </p>
                ) : null}

                <div className="flex flex-wrap items-center gap-2">
                    <Button type="submit" disabled={loading}>
                        {loading ? 'Memuat…' : 'Terapkan filter'}
                    </Button>
                    <Button type="button" variant="secondary" onClick={handleReset} disabled={loading}>
                        Reset
                    </Button>
                    {loading ? (
                        <span role="status" className="text-xs text-muted">
                            Memuat respons…
                        </span>
                    ) : null}
                </div>
            </form>

            {result ? (
                <>
                    {result.comparison ? <ComparisonPanel result={result} /> : null}
                    {result.rows.length === 0 ? (
                        <div className="flex flex-col items-start gap-2 card-surface p-5">
                            <p className="text-sm font-medium text-ink">Tidak ada respons yang cocok.</p>
                            <p className="text-xs leading-relaxed text-muted">
                                Coba longgarkan kata kunci, tanggal, status review, atau filter pilihan.
                            </p>
                            <Button type="button" variant="secondary" size="sm" onClick={handleReset}>
                                Reset filter
                            </Button>
                        </div>
                    ) : (
                        <div className="flex flex-col gap-3">
                            {result.rows.map((row) => {
                                const active = row.id === selectedSubmissionId;
                                const detailHref = `/responses?page=${encodeURIComponent(selectedPageId)}&submission=${encodeURIComponent(row.id)}&page_no=${page}`;
                                return (
                                    <article
                                        key={row.id}
                                        aria-current={active ? 'true' : undefined}
                                        className={`flex flex-col gap-3 rounded-[var(--r-lg)] border bg-[var(--surface)] p-4 transition-colors ${
                                            active
                                                ? 'border-[var(--primary)] shadow-[var(--shadow-1)]'
                                                : 'border-[var(--border)] hover:border-[var(--primary)]'
                                        }`}
                                    >
                                        <div className="flex flex-wrap items-start justify-between gap-2">
                                            <div className="min-w-0">
                                                <p className="font-mono text-sm font-bold break-all text-ink">
                                                    {row.receipt}
                                                </p>
                                                <p className="mt-1 text-xs text-muted">
                                                    <time dateTime={row.submitted_at} title={row.submitted_at}>
                                                        {formatDate(row.submitted_at) || row.submitted_at}
                                                    </time>
                                                    <span> · Versi {row.version}</span>
                                                    {row.assigned_officer_name || row.assigned_officer_email ? (
                                                        <span>
                                                            {' '}
                                                            · Petugas:{' '}
                                                            {row.assigned_officer_name || row.assigned_officer_email}
                                                        </span>
                                                    ) : (
                                                        <span> · Belum ditugaskan</span>
                                                    )}
                                                </p>
                                            </div>
                                            <div className="flex flex-wrap items-center justify-end gap-1.5">
                                                <ReviewBadge row={row} />
                                                {row.is_sample ? <Badge tone="warning">Sampel</Badge> : null}
                                                {row.cells &&
                                                Object.values(row.cells).some((cell) => cell.state === 'restricted') ? (
                                                    <Badge tone="neutral">Sebagian dibatasi</Badge>
                                                ) : null}
                                            </div>
                                        </div>
                                        {summaryColumns.length > 0 ? (
                                            <dl className="grid gap-x-4 gap-y-2 border-t border-[var(--border)] pt-3 text-xs sm:grid-cols-2">
                                                {summaryColumns.map((column) => {
                                                    const cell = row.cells[column.key];
                                                    return (
                                                        <div key={column.key} className="flex min-w-0 flex-col gap-0.5">
                                                            <dt className="truncate text-muted">{sortLabel(column)}</dt>
                                                            <dd className="break-words text-ink">{cellText(cell)}</dd>
                                                        </div>
                                                    );
                                                })}
                                            </dl>
                                        ) : null}
                                        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border)] pt-3 text-xs">
                                            <span className="text-muted">
                                                Tahap: {row.review_stage || '—'}
                                                {row.review_policy_unknown ? ' · kebijakan tidak diketahui' : ''}
                                            </span>
                                            <Link
                                                href={detailHref}
                                                preserveScroll
                                                className={buttonClasses('secondary', 'sm')}
                                            >
                                                Lihat detail
                                            </Link>
                                        </div>
                                    </article>
                                );
                            })}
                        </div>
                    )}

                    <nav
                        aria-label="Navigasi halaman respons"
                        className="flex flex-wrap items-center justify-between gap-3 card-surface px-4 py-3 text-xs"
                    >
                        <span className="text-muted">
                            Halaman {page} dari {totalPages} · {result.total} respons
                            {result.report_revision ? (
                                <span className="font-mono"> · {result.report_revision.slice(0, 24)}</span>
                            ) : null}
                        </span>
                        <div className="flex items-center gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => goToPage(page - 1)}
                                disabled={loading || page <= 1}
                            >
                                Sebelumnya
                            </Button>
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => goToPage(page + 1)}
                                disabled={loading || page >= totalPages}
                            >
                                Berikutnya
                            </Button>
                        </div>
                    </nav>
                </>
            ) : loading ? (
                <p role="status" className="card-surface p-5 text-xs text-muted">
                    Memuat respons…
                </p>
            ) : null}
        </div>
    );
}

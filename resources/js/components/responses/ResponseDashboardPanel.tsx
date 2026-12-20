import { useEffect, useRef, useState } from 'react';

import { formatAnalyticsTimestamp, formatCount } from '../../lib/analytics';
import {
    buildPresentationPayload,
    changeWidgetMeasure,
    changeWidgetType,
    createDefaultDashboard,
    createDefaultWidget,
    emptyPresentation,
    fieldOptionsFor,
    findDashboard,
    MAX_DASHBOARDS,
    MAX_WIDGETS_PER_DASHBOARD,
    MEASURE_OPTIONS,
    validatePresentationDraft,
    variantOptionsFor,
    WIDGET_TYPE_OPTIONS,
    widgetFieldMode,
    widgetTypeLabel,
} from '../../lib/responseDashboard';
import type {
    DashboardAggregate,
    DashboardColumn,
    DashboardFieldSummary,
    DashboardWidgetResult,
    PresentationDashboard,
    PresentationWidget,
    ResponsePresentation,
} from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { FieldShell } from '../ui/Field';

interface ResponseDashboardPanelProps {
    pageId: string;
    pageTitle: string;
}

interface ApiFailure {
    status: number;
    code: string;
    message: string;
}

type ApiResult<T> = { ok: true; data: T } | { ok: false; error: ApiFailure };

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

function failureFromBody(body: unknown, status: number): ApiFailure {
    if (typeof body === 'object' && body !== null) {
        const record = body as Record<string, unknown>;
        const code = typeof record.code === 'string' ? record.code : '';
        let message = typeof record.message === 'string' ? record.message.trim() : '';
        const fieldErrors = record.field_errors;
        if (message === '' && typeof fieldErrors === 'object' && fieldErrors !== null) {
            for (const value of Object.values(fieldErrors as Record<string, unknown>)) {
                if (typeof value === 'string' && value.trim() !== '') {
                    message = value.trim();
                    break;
                }
            }
        }
        return { status, code, message };
    }
    return { status, code: '', message: '' };
}

function localizeApiFailure(failure: ApiFailure, fallback: string): string {
    if (failure.code === 'PRESENTATION_CHANGED') {
        return 'Dashboard berubah di tempat lain. Muat ulang halaman sebelum menyimpan.';
    }
    if (failure.code === 'FORBIDDEN') {
        return 'Anda tidak memiliki akses ke dashboard halaman ini.';
    }
    if (failure.code === 'PRESENTATION_UNAVAILABLE' || failure.code === 'DASHBOARD_UNAVAILABLE') {
        return 'Dashboard belum dapat dimuat. Coba lagi beberapa saat lagi.';
    }
    return failure.message !== '' ? failure.message : fallback;
}

async function requestJson<T>(url: string, method: 'GET' | 'POST' | 'PUT', body?: unknown): Promise<ApiResult<T>> {
    const headers: Record<string, string> = {
        Accept: 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
    };
    if (method !== 'GET') {
        const xsrf = readXsrfToken();
        if (xsrf) {
            headers['X-XSRF-TOKEN'] = xsrf;
        }
    }
    if (body !== undefined) {
        headers['Content-Type'] = 'application/json';
    }
    try {
        const response = await fetch(url, {
            method,
            credentials: 'same-origin',
            headers,
            ...(method !== 'GET' && body !== undefined ? { body: JSON.stringify(body) } : {}),
        });
        const payload: unknown = await response.json().catch(() => null);
        if (!response.ok) {
            return { ok: false, error: failureFromBody(payload, response.status) };
        }
        return { ok: true, data: payload as T };
    } catch {
        return {
            ok: false,
            error: {
                status: 0,
                code: 'NETWORK',
                message: 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.',
            },
        };
    }
}

function normalizePresentation(raw: ResponsePresentation): ResponsePresentation {
    return {
        ...emptyPresentation(),
        ...raw,
        dashboards: (raw.dashboards ?? []).map((dashboard) => ({
            ...dashboard,
            widgets: dashboard.widgets ?? [],
        })),
    };
}

const SPAN_CLASSES: Record<number, string> = {
    1: 'md:col-span-1',
    2: 'md:col-span-2',
    3: 'md:col-span-2 xl:col-span-3',
};

function percentText(numerator: number, denominator: number): string {
    if (denominator <= 0) {
        return '0%';
    }
    const value = Math.round((numerator / denominator) * 1000) / 10;
    return `${value}%`;
}

function WidgetBody({ widget, result }: { widget: PresentationWidget; result: DashboardWidgetResult }) {
    if (result.state === 'needs_remapping') {
        return (
            <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                Widget perlu dipetakan ulang karena field atau konfigurasinya tidak lagi tersedia.
            </p>
        );
    }
    if (result.state === 'query_too_large') {
        return (
            <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                Terlalu banyak titik data untuk ditampilkan (lebih dari 120 hari). Persempit rentang tanggal.
            </p>
        );
    }
    if (result.state === 'empty') {
        return (
            <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                Belum ada data yang dapat dihitung untuk widget ini.
            </p>
        );
    }

    if (widget.type === 'metric') {
        const summary = result.summary;
        const isTotal = widget.measure === 'total' || widget.measure === '';
        return (
            <div className="flex flex-col gap-1.5">
                <div className="flex items-baseline gap-1.5">
                    <span className="font-display text-3xl leading-none font-semibold text-ink tabular-nums">
                        {result.value ?? '—'}
                    </span>
                    {result.unit ? <span className="text-base font-semibold text-muted">{result.unit}</span> : null}
                </div>
                <p className="text-xs leading-relaxed text-muted">
                    {isTotal
                        ? `${formatCount(result.base_n)} respons dalam cakupan`
                        : `Basis ${formatCount(result.base_n)} respons`}
                    {summary && !isTotal
                        ? ` · terjawab ${formatCount(summary.answered_n)} · kosong ${formatCount(summary.missing_n)}`
                        : ''}
                </p>
            </div>
        );
    }

    if (widget.type === 'category') {
        const items = (result.summary?.distribution ?? []).slice(0, 10);
        if (items.length === 0) {
            return <p className="text-xs leading-relaxed text-muted">Belum ada jawaban kategori.</p>;
        }
        const max = Math.max(...items.map((item) => item.count), 1);
        return (
            <div className="flex flex-col gap-2.5">
                {items.map((item) => {
                    const width = Math.round((item.count / max) * 100);
                    return (
                        <div key={item.value} className="flex flex-col gap-1">
                            <div className="flex items-center justify-between gap-2 text-xs">
                                <span className="min-w-0 truncate text-ink">{item.label || item.value}</span>
                                <span className="shrink-0 font-mono text-muted tabular-nums">
                                    {formatCount(item.count)}
                                </span>
                            </div>
                            <div className="h-2 overflow-hidden rounded-full bg-[var(--surface-2)]">
                                <div
                                    className="h-full rounded-full bg-[var(--primary)]"
                                    style={{ width: `${item.count > 0 ? Math.max(width, 2) : 0}%` }}
                                />
                            </div>
                        </div>
                    );
                })}
            </div>
        );
    }

    if (widget.type === 'histogram') {
        const buckets = result.summary?.histogram ?? [];
        if (buckets.length === 0) {
            return <p className="text-xs leading-relaxed text-muted">Belum ada jawaban numerik.</p>;
        }
        const max = Math.max(...buckets.map((bucket) => bucket.count), 1);
        return (
            <div className="flex flex-col gap-2.5">
                {buckets.map((bucket, index) => {
                    const width = Math.round((bucket.count / max) * 100);
                    return (
                        <div key={`${bucket.label}-${index}`} className="flex flex-col gap-1">
                            <div className="flex items-center justify-between gap-2 text-xs">
                                <span className="min-w-0 truncate text-ink">{bucket.label}</span>
                                <span className="shrink-0 font-mono text-muted tabular-nums">
                                    {formatCount(bucket.count)}
                                </span>
                            </div>
                            <div className="h-2 overflow-hidden rounded-full bg-[var(--surface-2)]">
                                <div
                                    className="h-full rounded-full bg-[var(--primary)]"
                                    style={{ width: `${bucket.count > 0 ? Math.max(width, 2) : 0}%` }}
                                />
                            </div>
                        </div>
                    );
                })}
            </div>
        );
    }

    if (widget.type === 'trend') {
        const buckets = result.time_series ?? [];
        if (buckets.length === 0) {
            return <p className="text-xs leading-relaxed text-muted">Belum ada data tren.</p>;
        }
        const max = Math.max(...buckets.map((bucket) => bucket.count), 1);
        return (
            <div className="flex flex-col gap-2">
                <div className="flex h-32 items-end gap-0.5" role="img" aria-label="Tren respons harian">
                    {buckets.map((bucket) => {
                        const height = bucket.count > 0 ? Math.max(4, Math.round((bucket.count / max) * 100)) : 2;
                        return (
                            <div
                                key={bucket.date}
                                className={`min-w-0 flex-1 rounded-t-[var(--r-sm)] ${
                                    bucket.count > 0 ? 'bg-[var(--primary)]' : 'bg-[var(--border)]'
                                }`}
                                style={{ height: `${height}%` }}
                                title={`${bucket.date}: ${formatCount(bucket.count)} respons`}
                            />
                        );
                    })}
                </div>
                <div className="flex items-center justify-between gap-2 font-mono text-xs text-muted">
                    <span>{buckets[0]?.date}</span>
                    <span>{buckets[buckets.length - 1]?.date}</span>
                </div>
            </div>
        );
    }

    if (widget.type === 'table') {
        const summaries: DashboardFieldSummary[] = result.summaries ?? [];
        if (summaries.length === 0) {
            return <p className="text-xs leading-relaxed text-muted">Belum ada ringkasan field.</p>;
        }
        return (
            <div className="flex flex-col divide-y divide-[var(--border)]">
                {summaries.map((summary) => (
                    <div key={summary.key} className="flex flex-col gap-1 py-2 first:pt-0 last:pb-0">
                        <div className="flex items-center justify-between gap-2 text-xs">
                            <span className="min-w-0 truncate font-medium text-ink">
                                {summary.label || summary.key}
                            </span>
                            <span className="shrink-0 font-mono text-muted tabular-nums">
                                {formatCount(summary.answered_n)}/{formatCount(summary.eligible_n)} (
                                {percentText(summary.answered_n, summary.eligible_n)})
                            </span>
                        </div>
                        {summary.distribution && summary.distribution.length > 0 ? (
                            <p className="truncate text-xs leading-relaxed text-muted">
                                {summary.distribution
                                    .slice(0, 3)
                                    .map((item) => `${item.label || item.value} (${formatCount(item.count)})`)
                                    .join(' · ')}
                            </p>
                        ) : summary.mean ? (
                            <p className="text-xs leading-relaxed text-muted">
                                Rata-rata {summary.mean}
                                {summary.median ? ` · median ${summary.median}` : ''}
                            </p>
                        ) : null}
                    </div>
                ))}
            </div>
        );
    }

    if (widget.type === 'narrative') {
        const narratives = result.narratives ?? [];
        if (narratives.length === 0) {
            return <p className="text-xs leading-relaxed text-muted">Belum ada narasi.</p>;
        }
        return (
            <ul className="flex flex-col gap-2">
                {narratives.map((narrative, index) => (
                    <li key={`${narrative.template}-${index}`} className="text-sm leading-relaxed text-ink">
                        {narrative.text}
                    </li>
                ))}
            </ul>
        );
    }

    return null;
}

function WidgetResultCard({ widget, result }: { widget: PresentationWidget; result: DashboardWidgetResult }) {
    const spanClass = SPAN_CLASSES[widget.span] ?? SPAN_CLASSES[1];
    return (
        <article className={`card-surface flex min-w-0 flex-col gap-3 p-4 sm:p-5 ${spanClass}`}>
            <div className="flex min-w-0 flex-col gap-1">
                <div className="flex flex-wrap items-center gap-2">
                    <span className="text-xs font-semibold tracking-wide text-muted uppercase">
                        {widgetTypeLabel(widget.type)}
                    </span>
                    {widget.type === 'metric' ? (
                        <Badge tone="neutral">
                            {MEASURE_OPTIONS.find((option) => option.value === widget.measure)?.label ?? widget.measure}
                        </Badge>
                    ) : null}
                </div>
                <h3 className="font-display text-base leading-snug font-semibold text-ink">
                    {widget.title.trim() || 'Widget'}
                </h3>
                {widget.description.trim() !== '' ? (
                    <p className="text-xs leading-relaxed text-muted">{widget.description.trim()}</p>
                ) : null}
            </div>
            <WidgetBody widget={widget} result={result} />
        </article>
    );
}

function WidgetEditorCard({
    widget,
    columns,
    disabled,
    canRemove,
    onChange,
    onRemove,
}: {
    widget: PresentationWidget;
    columns: DashboardColumn[];
    disabled: boolean;
    canRemove: boolean;
    onChange: (next: PresentationWidget) => void;
    onRemove: () => void;
}) {
    const inputIdBase = `dashboard-widget-${widget.id}`;
    const mode = widgetFieldMode(widget);
    const options = fieldOptionsFor(widget, columns);
    const variantOptions = variantOptionsFor(widget.type);
    const currentField = widget.fields[0] ?? '';
    const currentMissing =
        mode === 'single' && currentField !== '' && !options.some((col) => col.field_id === currentField);

    function handleTypeChange(nextType: string) {
        onChange(changeWidgetType(widget, nextType, columns));
    }

    function handleMeasureChange(nextMeasure: string) {
        onChange(changeWidgetMeasure(widget, nextMeasure, columns));
    }

    function toggleMultiField(fieldId: string, checked: boolean) {
        const next = checked
            ? Array.from(new Set([...widget.fields, fieldId]))
            : widget.fields.filter((id) => id !== fieldId);
        onChange({ ...widget, fields: next });
    }

    return (
        <fieldset className="flex flex-col gap-3 surface-inset p-3.5" disabled={disabled}>
            <legend className="sr-only">Pengaturan widget {widget.title || widgetTypeLabel(widget.type)}</legend>
            <div className="flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                    <p className="text-xs font-semibold text-ink">{widgetTypeLabel(widget.type)}</p>
                    <p className="text-xs leading-relaxed text-muted">Widget {widget.span} kolom pada grid hasil.</p>
                </div>
                <Button type="button" variant="ghost" size="sm" onClick={onRemove} disabled={disabled || !canRemove}>
                    Hapus widget
                </Button>
            </div>

            <div className="grid gap-3 md:grid-cols-2">
                <FieldShell id={`${inputIdBase}-title`} label="Judul widget">
                    <input
                        id={`${inputIdBase}-title`}
                        type="text"
                        value={widget.title}
                        onChange={(event) => onChange({ ...widget, title: event.target.value })}
                        maxLength={100}
                        disabled={disabled}
                        autoComplete="off"
                        className="input-field h-10"
                    />
                </FieldShell>

                <FieldShell id={`${inputIdBase}-type`} label="Tipe widget">
                    <select
                        id={`${inputIdBase}-type`}
                        value={widget.type}
                        onChange={(event) => handleTypeChange(event.target.value)}
                        disabled={disabled}
                        className="select-field h-10"
                    >
                        {WIDGET_TYPE_OPTIONS.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                {widget.type === 'metric' ? (
                    <FieldShell id={`${inputIdBase}-measure`} label="Ukuran metrik">
                        <select
                            id={`${inputIdBase}-measure`}
                            value={widget.measure || 'total'}
                            onChange={(event) => handleMeasureChange(event.target.value)}
                            disabled={disabled}
                            className="select-field h-10"
                        >
                            {MEASURE_OPTIONS.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                    </FieldShell>
                ) : null}

                {variantOptions.length > 0 ? (
                    <FieldShell id={`${inputIdBase}-variant`} label="Varian tampilan">
                        <select
                            id={`${inputIdBase}-variant`}
                            value={widget.variant}
                            onChange={(event) => onChange({ ...widget, variant: event.target.value })}
                            disabled={disabled}
                            className="select-field h-10"
                        >
                            {variantOptions.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                    </FieldShell>
                ) : null}

                <FieldShell id={`${inputIdBase}-span`} label="Lebar widget">
                    <select
                        id={`${inputIdBase}-span`}
                        value={String(widget.span)}
                        onChange={(event) => onChange({ ...widget, span: Number(event.target.value) })}
                        disabled={disabled}
                        className="select-field h-10"
                    >
                        <option value="1">Sempit (1 kolom)</option>
                        <option value="2">Sedang (2 kolom)</option>
                        <option value="3">Lebar (3 kolom)</option>
                    </select>
                </FieldShell>
            </div>

            {mode === 'single' ? (
                <FieldShell id={`${inputIdBase}-field`} label="Field">
                    <select
                        id={`${inputIdBase}-field`}
                        value={currentField}
                        onChange={(event) =>
                            onChange({ ...widget, fields: event.target.value ? [event.target.value] : [] })
                        }
                        disabled={disabled}
                        className="select-field h-10"
                    >
                        <option value="">Pilih field…</option>
                        {currentMissing ? (
                            <option value={currentField}>
                                {columns.length === 0 ? currentField : `${currentField} (tidak tersedia)`}
                            </option>
                        ) : null}
                        {options.map((column) => (
                            <option key={column.field_id} value={column.field_id}>
                                {column.label.trim() || column.field_id}
                            </option>
                        ))}
                    </select>
                    {columns.length === 0 ? (
                        <p className="mt-1.5 text-xs leading-relaxed text-muted">
                            Daftar field dimuat setelah dashboard pertama disimpan dan ditampilkan.
                        </p>
                    ) : null}
                </FieldShell>
            ) : null}

            {mode === 'multi' ? (
                <div className="flex flex-col gap-1.5">
                    <p className="field-label">Field</p>
                    {columns.length === 0 ? (
                        <p className="surface-inset px-3 py-2 text-xs leading-relaxed text-muted">
                            Daftar field dimuat setelah dashboard pertama disimpan dan ditampilkan.
                        </p>
                    ) : columns.length > 16 ? (
                        <select
                            id={`${inputIdBase}-fields`}
                            multiple
                            value={widget.fields}
                            onChange={(event) =>
                                onChange({
                                    ...widget,
                                    fields: Array.from(event.target.selectedOptions, (option) => option.value),
                                })
                            }
                            disabled={disabled}
                            className="select-field min-h-28 py-2"
                            aria-label="Field widget"
                        >
                            {columns.map((column) => (
                                <option key={column.field_id} value={column.field_id}>
                                    {column.label.trim() || column.field_id}
                                </option>
                            ))}
                        </select>
                    ) : (
                        <div className="flex max-h-44 flex-col gap-1.5 overflow-y-auto rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] p-2.5">
                            {columns.map((column) => (
                                <label
                                    key={column.field_id}
                                    className="flex cursor-pointer items-center gap-2 text-xs text-ink"
                                >
                                    <input
                                        type="checkbox"
                                        checked={widget.fields.includes(column.field_id)}
                                        onChange={(event) => toggleMultiField(column.field_id, event.target.checked)}
                                        disabled={disabled}
                                        className="h-4 w-4 accent-primary"
                                    />
                                    <span className="min-w-0 truncate">{column.label.trim() || column.field_id}</span>
                                </label>
                            ))}
                        </div>
                    )}
                </div>
            ) : null}
        </fieldset>
    );
}

export default function ResponseDashboardPanel({ pageId, pageTitle }: ResponseDashboardPanelProps) {
    const [presentation, setPresentation] = useState<ResponsePresentation>(emptyPresentation());
    const [dashboards, setDashboards] = useState<PresentationDashboard[]>([]);
    const [preferredId, setPreferredId] = useState('');
    const [selectedId, setSelectedId] = useState('');
    const [columns, setColumns] = useState<DashboardColumn[]>([]);
    const [aggregate, setAggregate] = useState<DashboardAggregate | null>(null);
    const [aggregateDashboardId, setAggregateDashboardId] = useState('');
    const [loading, setLoading] = useState(true);
    const [querying, setQuerying] = useState(false);
    const [saving, setSaving] = useState(false);
    const [dirty, setDirty] = useState(false);
    const [loadError, setLoadError] = useState('');
    const [actionError, setActionError] = useState('');
    const [notice, setNotice] = useState('');
    const [confirmDelete, setConfirmDelete] = useState(false);
    const [reloadKey, setReloadKey] = useState(0);
    const querySeqRef = useRef(0);

    const selectedDashboard = findDashboard(dashboards, selectedId);
    const busy = loading || saving || querying;

    async function runQuery(savedPresentation: ResponsePresentation, dashboardId: string) {
        const seq = ++querySeqRef.current;
        if (dashboardId === '') {
            setAggregate(null);
            setAggregateDashboardId('');
            setQuerying(false);
            return;
        }
        const target = findDashboard(savedPresentation.dashboards ?? [], dashboardId);
        if (!target || target.widgets.length === 0) {
            setAggregate(null);
            setAggregateDashboardId('');
            setQuerying(false);
            return;
        }
        setAggregate(null);
        setAggregateDashboardId('');
        setQuerying(true);
        setActionError('');
        const result = await requestJson<DashboardAggregate>(
            `/responses/${encodeURIComponent(pageId)}/dashboard/query`,
            'POST',
            { dashboard_id: dashboardId, revision: savedPresentation.revision, query: {} },
        );
        if (seq !== querySeqRef.current) {
            return;
        }
        setQuerying(false);
        if (result.ok) {
            setAggregate(result.data);
            setAggregateDashboardId(dashboardId);
            setColumns(result.data.columns ?? []);
        } else {
            setAggregate(null);
            setAggregateDashboardId('');
            setActionError(localizeApiFailure(result.error, 'Hasil dashboard gagal dimuat.'));
        }
    }

    useEffect(() => {
        let cancelled = false;
        querySeqRef.current += 1;
        setLoading(true);
        setLoadError('');
        setActionError('');
        setNotice('');
        setDirty(false);
        setConfirmDelete(false);
        setPresentation(emptyPresentation());
        setDashboards([]);
        setPreferredId('');
        setSelectedId('');
        setColumns([]);
        setAggregate(null);
        setAggregateDashboardId('');

        async function initialize() {
            const response = await requestJson<ResponsePresentation>(
                `/responses/${encodeURIComponent(pageId)}/dashboard/presentation`,
                'GET',
            );
            if (cancelled) {
                return;
            }
            if (!response.ok) {
                setLoadError(localizeApiFailure(response.error, 'Setelan dashboard gagal dimuat.'));
                setLoading(false);
                return;
            }
            const saved = normalizePresentation(response.data);
            setPresentation(saved);
            setDashboards(saved.dashboards);
            setPreferredId(saved.preferred_dashboard_id ?? '');
            const nextId =
                saved.preferred_dashboard_id &&
                saved.dashboards.some((item) => item.id === saved.preferred_dashboard_id)
                    ? saved.preferred_dashboard_id
                    : (saved.dashboards[0]?.id ?? '');
            setSelectedId(nextId);
            setLoading(false);
            if (nextId !== '') {
                await runQuery(saved, nextId);
            }
        }

        void initialize();
        return () => {
            cancelled = true;
            querySeqRef.current += 1;
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [pageId, reloadKey]);

    function updateSelected(patch: Partial<PresentationDashboard>) {
        if (!selectedDashboard) {
            return;
        }
        setDashboards((previous) =>
            previous.map((dashboard) =>
                dashboard.id === selectedDashboard.id ? { ...dashboard, ...patch } : dashboard,
            ),
        );
        setDirty(true);
        setNotice('');
        setActionError('');
        setConfirmDelete(false);
    }

    function replaceWidget(nextWidget: PresentationWidget) {
        if (!selectedDashboard) {
            return;
        }
        updateSelected({
            widgets: selectedDashboard.widgets.map((widget) => (widget.id === nextWidget.id ? nextWidget : widget)),
        });
    }

    function handleCreateDashboard() {
        if (dashboards.length >= MAX_DASHBOARDS) {
            setActionError(`Maksimal ${MAX_DASHBOARDS} dashboard per halaman.`);
            return;
        }
        const created = createDefaultDashboard(dashboards.map((dashboard) => dashboard.name));
        setDashboards((previous) => [...previous, created]);
        setSelectedId(created.id);
        setDirty(true);
        setNotice('');
        setActionError('');
        setConfirmDelete(false);
    }

    function handleSelectDashboard(id: string) {
        setSelectedId(id);
        setConfirmDelete(false);
        setActionError('');
        setNotice('');
        if (dirty) {
            return;
        }
        const savedDashboard = findDashboard(presentation.dashboards ?? [], id);
        if (!savedDashboard || savedDashboard.widgets.length === 0) {
            querySeqRef.current += 1;
            setAggregate(null);
            setAggregateDashboardId('');
            setQuerying(false);
            return;
        }
        void runQuery(presentation, id);
    }

    function handleDeleteDashboard() {
        if (!selectedDashboard) {
            return;
        }
        const remaining = dashboards.filter((dashboard) => dashboard.id !== selectedDashboard.id);
        setDashboards(remaining);
        if (preferredId === selectedDashboard.id) {
            setPreferredId('');
        }
        const nextId = remaining[0]?.id ?? '';
        setSelectedId(nextId);
        setDirty(true);
        setConfirmDelete(false);
        setNotice('');
        setActionError('');
        querySeqRef.current += 1;
        setAggregate(null);
        setAggregateDashboardId('');
        setQuerying(false);
    }

    function handleAddWidget() {
        if (!selectedDashboard) {
            return;
        }
        if (selectedDashboard.widgets.length >= MAX_WIDGETS_PER_DASHBOARD) {
            setActionError(`Maksimal ${MAX_WIDGETS_PER_DASHBOARD} widget per dashboard.`);
            return;
        }
        updateSelected({
            widgets: [...selectedDashboard.widgets, createDefaultWidget('metric', columns)],
        });
    }

    function handleRemoveWidget(widgetId: string) {
        if (!selectedDashboard || selectedDashboard.widgets.length <= 1) {
            return;
        }
        updateSelected({
            widgets: selectedDashboard.widgets.filter((widget) => widget.id !== widgetId),
        });
    }

    async function handleSave() {
        const validation = validatePresentationDraft(dashboards, preferredId);
        if (validation) {
            setActionError(validation);
            return;
        }
        setSaving(true);
        setActionError('');
        setNotice('');
        const payload = buildPresentationPayload(presentation, dashboards, preferredId, presentation.revision);
        const result = await requestJson<ResponsePresentation>(
            `/responses/${encodeURIComponent(pageId)}/dashboard/presentation`,
            'PUT',
            payload,
        );
        setSaving(false);
        if (!result.ok) {
            setActionError(localizeApiFailure(result.error, 'Dashboard gagal disimpan.'));
            return;
        }
        const saved = normalizePresentation(result.data);
        setPresentation(saved);
        setDashboards(saved.dashboards);
        setPreferredId(saved.preferred_dashboard_id ?? '');
        let nextSelected = selectedId;
        if (!saved.dashboards.some((dashboard) => dashboard.id === nextSelected)) {
            nextSelected =
                saved.preferred_dashboard_id &&
                saved.dashboards.some((item) => item.id === saved.preferred_dashboard_id)
                    ? saved.preferred_dashboard_id
                    : (saved.dashboards[0]?.id ?? '');
        }
        setSelectedId(nextSelected);
        setDirty(false);
        setConfirmDelete(false);
        setNotice('Dashboard tersimpan dan hasil diperbarui.');
        if (nextSelected !== '') {
            await runQuery(saved, nextSelected);
        } else {
            setAggregate(null);
            setAggregateDashboardId('');
        }
    }

    if (loading) {
        return (
            <section aria-label="Dashboard kustom" className="card-surface p-5 sm:p-6">
                <p role="status" className="text-sm text-muted">
                    Memuat setelan dashboard…
                </p>
            </section>
        );
    }

    if (loadError !== '') {
        return (
            <section aria-label="Dashboard kustom" className="flex flex-col gap-3 card-surface p-5 sm:p-6">
                <div
                    role="alert"
                    className="flex flex-col gap-3 alert alert-danger sm:flex-row sm:items-center sm:justify-between"
                >
                    <p className="leading-relaxed">{loadError}</p>
                    <Button variant="secondary" size="sm" onClick={() => setReloadKey((key) => key + 1)}>
                        Coba lagi
                    </Button>
                </div>
            </section>
        );
    }

    const showAggregate =
        !dirty &&
        aggregate !== null &&
        aggregateDashboardId === selectedId &&
        selectedDashboard !== null &&
        selectedDashboard.widgets.length > 0;
    const dataAsOf = aggregate ? formatAnalyticsTimestamp(aggregate.data_as_of, aggregate.timezone) : '';

    return (
        <div className="flex flex-col gap-4">
            <section aria-label="Pengaturan dashboard" className="flex flex-col gap-4 card-surface p-5 sm:p-6">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        <h2 className="font-display text-lg leading-snug font-semibold text-ink">Dashboard kustom</h2>
                        <p className="mt-1 max-w-2xl text-xs leading-relaxed text-muted">
                            Susun widget agregat privat untuk halaman{' '}
                            <span className="font-medium text-ink">{pageTitle}</span>. Setelan dashboard hanya tersimpan
                            untuk akun Anda dan dihitung dari respons non-sample.
                        </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                        {dirty ? <Badge tone="warning">Belum disimpan</Badge> : <Badge tone="neutral">Tersimpan</Badge>}
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={handleCreateDashboard}
                            disabled={busy || dashboards.length >= MAX_DASHBOARDS}
                        >
                            Dashboard baru
                        </Button>
                    </div>
                </div>

                {actionError !== '' ? (
                    <div
                        role="alert"
                        className="flex flex-col gap-2 alert alert-danger sm:flex-row sm:items-center sm:justify-between"
                    >
                        <p className="leading-relaxed">{actionError}</p>
                        {actionError.includes('Muat ulang') ? (
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => setReloadKey((key) => key + 1)}
                            >
                                Muat ulang
                            </Button>
                        ) : null}
                    </div>
                ) : null}

                {notice !== '' ? (
                    <p role="status" className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                        {notice}
                    </p>
                ) : null}

                {dashboards.length === 0 ? (
                    <EmptyState
                        title="Belum ada dashboard"
                        description="Buat dashboard pertama untuk menampilkan metrik, sebaran kategori, histogram, tren harian, tabel ringkasan, atau narasi dari respons halaman ini."
                        action={
                            <Button type="button" onClick={handleCreateDashboard} disabled={busy}>
                                Buat dashboard
                            </Button>
                        }
                    />
                ) : selectedDashboard ? (
                    <>
                        <div className="grid gap-3 md:grid-cols-[minmax(0,1fr)_auto] md:items-end">
                            <FieldShell
                                id="response-dashboard-select"
                                label="Dashboard aktif"
                                hint="Pilih dashboard yang ingin ditampilkan atau disunting."
                            >
                                <select
                                    id="response-dashboard-select"
                                    value={selectedId}
                                    onChange={(event) => handleSelectDashboard(event.target.value)}
                                    disabled={busy}
                                    className="select-field h-11"
                                >
                                    {dashboards.map((dashboard) => (
                                        <option key={dashboard.id} value={dashboard.id}>
                                            {dashboard.name.trim() || 'Tanpa nama'}
                                            {dashboard.id === preferredId ? ' (utama)' : ''}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>
                            <div className="flex flex-wrap items-center gap-2">
                                {preferredId !== selectedDashboard.id ? (
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        size="sm"
                                        onClick={() => {
                                            setPreferredId(selectedDashboard.id);
                                            setDirty(true);
                                            setNotice('');
                                            setActionError('');
                                        }}
                                        disabled={busy}
                                    >
                                        Jadikan utama
                                    </Button>
                                ) : (
                                    <Badge tone="info">Dashboard utama</Badge>
                                )}
                                {confirmDelete ? (
                                    <>
                                        <Button
                                            type="button"
                                            variant="danger"
                                            size="sm"
                                            onClick={handleDeleteDashboard}
                                            disabled={busy}
                                        >
                                            Ya, hapus
                                        </Button>
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="sm"
                                            onClick={() => setConfirmDelete(false)}
                                            disabled={busy}
                                        >
                                            Batal
                                        </Button>
                                    </>
                                ) : (
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="sm"
                                        onClick={() => setConfirmDelete(true)}
                                        disabled={busy}
                                    >
                                        Hapus dashboard
                                    </Button>
                                )}
                            </div>
                        </div>

                        <FieldShell
                            id="response-dashboard-name"
                            label="Nama dashboard"
                            hint="Nama 1–80 karakter dan unik di antara dashboard Anda."
                        >
                            <input
                                id="response-dashboard-name"
                                type="text"
                                value={selectedDashboard.name}
                                onChange={(event) => updateSelected({ name: event.target.value })}
                                maxLength={80}
                                disabled={busy}
                                autoComplete="off"
                                className="input-field h-11"
                            />
                        </FieldShell>

                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <div>
                                <h3 className="font-display text-base leading-snug font-semibold text-ink">
                                    Widget dashboard
                                </h3>
                                <p className="text-xs leading-relaxed text-muted">
                                    {selectedDashboard.widgets.length} / {MAX_WIDGETS_PER_DASHBOARD} widget. Field
                                    sensitif tidak tersedia untuk widget.
                                </p>
                            </div>
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={handleAddWidget}
                                disabled={busy || selectedDashboard.widgets.length >= MAX_WIDGETS_PER_DASHBOARD}
                            >
                                Tambah widget
                            </Button>
                        </div>

                        <div className="flex flex-col gap-3">
                            {selectedDashboard.widgets.map((widget) => (
                                <WidgetEditorCard
                                    key={widget.id}
                                    widget={widget}
                                    columns={columns}
                                    disabled={busy}
                                    canRemove={selectedDashboard.widgets.length > 1}
                                    onChange={replaceWidget}
                                    onRemove={() => handleRemoveWidget(widget.id)}
                                />
                            ))}
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                            <Button type="button" onClick={() => void handleSave()} disabled={busy}>
                                {saving ? 'Menyimpan…' : 'Simpan & tampilkan'}
                            </Button>
                            {querying ? (
                                <span role="status" className="text-xs text-muted">
                                    Menghitung hasil dashboard…
                                </span>
                            ) : null}
                            {dirty ? (
                                <span className="text-xs text-muted">
                                    Simpan perubahan untuk menerapkan dan melihat hasil terbaru.
                                </span>
                            ) : null}
                        </div>
                    </>
                ) : null}
            </section>

            {selectedDashboard && dirty ? (
                <section aria-label="Hasil dashboard" className="card-surface p-5 sm:p-6">
                    <p className="text-sm leading-relaxed text-muted">
                        Hasil dashboard akan diperbarui setelah perubahan disimpan.
                    </p>
                </section>
            ) : showAggregate && aggregate ? (
                <section aria-label="Hasil dashboard" className="flex flex-col gap-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="min-w-0">
                            <h2 className="font-display text-lg leading-snug font-semibold text-ink">
                                {selectedDashboard.name.trim() || 'Dashboard'}
                            </h2>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                {formatCount(aggregate.total)} respons · zona waktu {aggregate.timezone}
                                {dataAsOf !== '' ? ` · data per ${dataAsOf}` : ''}
                            </p>
                        </div>
                        <span className="chip">
                            <span>Widget</span>
                            <span className="text-xs font-semibold text-ink tabular-nums">
                                {aggregate.widgets.length}
                            </span>
                        </span>
                    </div>

                    <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                        {selectedDashboard.widgets.map((widget, index) => {
                            const result = aggregate.widgets[index];
                            if (!result) {
                                return null;
                            }
                            return <WidgetResultCard key={widget.id} widget={widget} result={result} />;
                        })}
                    </div>
                </section>
            ) : selectedDashboard && !dirty && querying ? (
                <section aria-label="Hasil dashboard" className="card-surface p-5 sm:p-6">
                    <p role="status" className="text-sm text-muted">
                        Menghitung hasil dashboard…
                    </p>
                </section>
            ) : null}
        </div>
    );
}

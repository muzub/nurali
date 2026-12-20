import type {
    DashboardColumn,
    PresentationDashboard,
    PresentationWidget,
    ResponsePresentation,
} from '../types/responseDashboard';

export const MAX_WIDGETS_PER_DASHBOARD = 8;
export const MAX_DASHBOARDS = 12;

export const WIDGET_TYPE_OPTIONS: { value: string; label: string }[] = [
    { value: 'metric', label: 'Metrik' },
    { value: 'category', label: 'Kategori' },
    { value: 'histogram', label: 'Histogram' },
    { value: 'trend', label: 'Tren' },
    { value: 'table', label: 'Tabel ringkasan' },
    { value: 'narrative', label: 'Narasi' },
];

export const MEASURE_OPTIONS: { value: string; label: string }[] = [
    { value: 'total', label: 'Total respons' },
    { value: 'answered', label: 'Terjawab' },
    { value: 'missing', label: 'Kosong' },
    { value: 'completion', label: 'Kelengkapan (%)' },
    { value: 'sum', label: 'Jumlah' },
    { value: 'mean', label: 'Rata-rata' },
    { value: 'median', label: 'Median' },
    { value: 'min', label: 'Minimum' },
    { value: 'max', label: 'Maksimum' },
];

export const NUMERIC_MEASURES = new Set(['sum', 'mean', 'median', 'min', 'max']);
const NUMERIC_FIELD_TYPES = new Set(['number', 'rating']);
const CATEGORY_FIELD_TYPES = new Set([
    'choice',
    'dropdown',
    'checkboxes',
    'rating',
    'terms',
    'lookup',
    'short',
    'number',
]);

const VARIANTS_BY_TYPE: Record<string, { value: string; label: string }[]> = {
    category: [
        { value: 'bar', label: 'Bar horizontal' },
        { value: 'column', label: 'Kolom' },
        { value: 'donut', label: 'Donut' },
        { value: 'pie', label: 'Pie' },
        { value: 'lollipop', label: 'Lollipop' },
    ],
    histogram: [
        { value: 'bar', label: 'Bar horizontal' },
        { value: 'column', label: 'Kolom' },
        { value: 'area', label: 'Area' },
        { value: 'line', label: 'Garis' },
    ],
    trend: [
        { value: 'line', label: 'Garis' },
        { value: 'bar', label: 'Bar' },
        { value: 'area', label: 'Area' },
        { value: 'column', label: 'Kolom' },
    ],
};

export function variantOptionsFor(type: string): { value: string; label: string }[] {
    return VARIANTS_BY_TYPE[type] ?? [];
}

export function widgetTypeLabel(type: string): string {
    return WIDGET_TYPE_OPTIONS.find((option) => option.value === type)?.label ?? type;
}

export function measureLabel(measure: string): string {
    return MEASURE_OPTIONS.find((option) => option.value === measure)?.label ?? measure;
}

function randomId(): string {
    if (typeof globalThis.crypto !== 'undefined' && typeof globalThis.crypto.randomUUID === 'function') {
        try {
            return globalThis.crypto.randomUUID();
        } catch {
            // fall through to generated UUID below
        }
    }
    const bytes = new Uint8Array(16);
    if (typeof globalThis.crypto !== 'undefined' && typeof globalThis.crypto.getRandomValues === 'function') {
        globalThis.crypto.getRandomValues(bytes);
    } else {
        for (let index = 0; index < bytes.length; index += 1) {
            bytes[index] = Math.floor(Math.random() * 256);
        }
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
    return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

export function fieldOptionsFor(widget: Pick<PresentationWidget, 'type' | 'measure'>, columns: DashboardColumn[]) {
    const type = widget.type;
    let pool = columns;
    if (type === 'metric' && NUMERIC_MEASURES.has(widget.measure)) {
        pool = columns.filter((column) => NUMERIC_FIELD_TYPES.has(column.type));
    } else if (type === 'category') {
        pool = columns.filter((column) => CATEGORY_FIELD_TYPES.has(column.type));
    } else if (type === 'histogram') {
        pool = columns.filter((column) => NUMERIC_FIELD_TYPES.has(column.type));
    }
    return pool;
}

export function widgetFieldMode(widget: Pick<PresentationWidget, 'type' | 'measure'>): 'none' | 'single' | 'multi' {
    if (widget.type === 'metric') {
        return widget.measure === 'total' || widget.measure === '' ? 'none' : 'single';
    }
    if (widget.type === 'category' || widget.type === 'histogram') {
        return 'single';
    }
    if (widget.type === 'trend') {
        return 'none';
    }
    if (widget.type === 'table' || widget.type === 'narrative') {
        return 'multi';
    }
    return 'none';
}

export function createDefaultWidget(type = 'metric', columns: DashboardColumn[] = []): PresentationWidget {
    const id = randomId();
    if (type === 'metric') {
        return {
            id,
            type,
            title: 'Total respons',
            description: '',
            fields: [],
            measure: 'total',
            variant: '',
            span: 1,
            remapped: false,
        };
    }
    if (type === 'category') {
        const field = columns.find((column) => CATEGORY_FIELD_TYPES.has(column.type));
        return {
            id,
            type,
            title: 'Sebaran kategori',
            description: '',
            fields: field ? [field.field_id] : [],
            measure: '',
            variant: 'bar',
            span: 1,
            remapped: false,
        };
    }
    if (type === 'histogram') {
        const field = columns.find((column) => NUMERIC_FIELD_TYPES.has(column.type));
        return {
            id,
            type,
            title: 'Sebaran nilai',
            description: '',
            fields: field ? [field.field_id] : [],
            measure: '',
            variant: 'bar',
            span: 1,
            remapped: false,
        };
    }
    if (type === 'trend') {
        return {
            id,
            type,
            title: 'Tren respons harian',
            description: '',
            fields: [],
            measure: '',
            variant: 'line',
            span: 2,
            remapped: false,
        };
    }
    if (type === 'table') {
        const field = columns[0];
        return {
            id,
            type,
            title: 'Ringkasan field',
            description: '',
            fields: field ? [field.field_id] : [],
            measure: '',
            variant: '',
            span: 2,
            remapped: false,
        };
    }
    return {
        id,
        type,
        title: 'Narasi ringkas',
        description: '',
        fields: [],
        measure: '',
        variant: '',
        span: 1,
        remapped: false,
    };
}

export function createDefaultDashboard(existingNames: string[] = []): PresentationDashboard {
    const used = new Set(existingNames.map((name) => name.trim().toLowerCase()));
    let index = existingNames.length + 1;
    while (used.has(`dashboard ${index}`)) {
        index += 1;
    }
    return {
        id: randomId(),
        name: `Dashboard ${index}`,
        kind: 'custom',
        preset: 'custom',
        config_version: 1,
        versions: [1],
        fields: [],
        time_field: 'submitted',
        timezone: 'UTC',
        remapped: false,
        widgets: [createDefaultWidget('metric')],
    };
}

export function changeWidgetType(
    widget: PresentationWidget,
    nextType: string,
    columns: DashboardColumn[],
): PresentationWidget {
    const defaults = createDefaultWidget(nextType, columns);
    return {
        ...widget,
        type: nextType,
        fields: defaults.fields,
        measure: defaults.measure,
        variant: defaults.variant,
        description: '',
    };
}

export function changeWidgetMeasure(
    widget: PresentationWidget,
    nextMeasure: string,
    columns: DashboardColumn[],
): PresentationWidget {
    if (nextMeasure === 'total') {
        return { ...widget, measure: nextMeasure, fields: [] };
    }
    const options = fieldOptionsFor({ type: 'metric', measure: nextMeasure }, columns);
    const current = widget.fields[0];
    const nextField = current && options.some((column) => column.field_id === current) ? current : options[0]?.field_id;
    return { ...widget, measure: nextMeasure, fields: nextField ? [nextField] : [] };
}

export function validatePresentationDraft(dashboards: PresentationDashboard[], preferredId: string): string | null {
    if (dashboards.length > MAX_DASHBOARDS) {
        return `Maksimal ${MAX_DASHBOARDS} dashboard.`;
    }
    const ids = new Set<string>();
    const names = new Set<string>();
    for (const dashboard of dashboards) {
        const name = dashboard.name.trim();
        if (name === '' || Array.from(name).length > 80) {
            return 'Nama dashboard wajib diisi dan maksimal 80 karakter.';
        }
        const lowered = name.toLowerCase();
        if (names.has(lowered)) {
            return 'Nama dashboard harus unik.';
        }
        names.add(lowered);
        if (ids.has(dashboard.id)) {
            return 'ID dashboard duplikat.';
        }
        ids.add(dashboard.id);
        if (dashboard.widgets.length === 0) {
            return `Dashboard "${name}" membutuhkan minimal satu widget.`;
        }
        if (dashboard.widgets.length > MAX_WIDGETS_PER_DASHBOARD) {
            return `Dashboard "${name}" maksimal ${MAX_WIDGETS_PER_DASHBOARD} widget.`;
        }
        const widgetIds = new Set<string>();
        for (const widget of dashboard.widgets) {
            const title = widget.title.trim();
            if (title === '' || Array.from(title).length > 100) {
                return 'Judul widget wajib diisi dan maksimal 100 karakter.';
            }
            if (widgetIds.has(widget.id)) {
                return 'ID widget duplikat.';
            }
            widgetIds.add(widget.id);
            if (!Number.isInteger(widget.span) || widget.span < 1 || widget.span > 3) {
                return 'Rentang kolom widget harus 1 sampai 3.';
            }
            const mode = widgetFieldMode(widget);
            const uniqueFields = new Set(widget.fields);
            if (uniqueFields.size !== widget.fields.length) {
                return 'Field widget tidak boleh duplikat.';
            }
            if (mode === 'none' && widget.fields.length > 0) {
                return 'Widget ini tidak membutuhkan field.';
            }
            if (mode === 'single' && widget.fields.length !== 1) {
                return 'Pilih tepat satu field untuk widget ini.';
            }
            if (widget.type === 'table' && widget.fields.length === 0) {
                return 'Widget tabel membutuhkan minimal satu field.';
            }
            if (
                widget.type === 'metric' &&
                (widget.measure === '' || !MEASURE_OPTIONS.some((m) => m.value === widget.measure))
            ) {
                return 'Pilih ukuran metrik yang valid.';
            }
            const variants = variantOptionsFor(widget.type);
            if (variants.length > 0 && !variants.some((variant) => variant.value === widget.variant)) {
                return 'Pilih varian tampilan widget yang valid.';
            }
            if (variants.length === 0 && widget.variant !== '') {
                return 'Widget ini tidak membutuhkan varian tampilan.';
            }
        }
    }
    if (preferredId !== '' && !ids.has(preferredId)) {
        return 'Dashboard utama harus dipilih dari daftar dashboard.';
    }
    return null;
}

function buildDashboardPayload(dashboard: PresentationDashboard) {
    const fields = Array.from(new Set(dashboard.widgets.flatMap((widget) => widget.fields)));
    return {
        id: dashboard.id,
        name: dashboard.name.trim(),
        kind: 'custom',
        preset: 'custom',
        config_version: 1,
        versions: [1],
        fields,
        time_field: 'submitted',
        timezone: 'UTC',
        remapped: false,
        widgets: dashboard.widgets.map((widget) => ({
            id: widget.id,
            type: widget.type,
            title: widget.title.trim(),
            description: widget.description.trim(),
            fields: widget.fields,
            measure: widget.measure,
            variant: widget.variant,
            span: widget.span,
            remapped: false,
        })),
    };
}

export function buildPresentationPayload(
    presentation: ResponsePresentation,
    dashboards: PresentationDashboard[],
    preferredId: string,
    revision: number,
) {
    const hasDashboards = dashboards.length > 0;
    const normalizedPreferred = dashboards.some((dashboard) => dashboard.id === preferredId) ? preferredId : '';
    return {
        revision,
        widget_config_version: 1,
        preset: hasDashboards ? 'custom' : 'overview',
        hidden_columns: presentation.hidden_columns ?? [],
        column_order: presentation.column_order ?? [],
        fields: presentation.fields ?? [],
        sort: presentation.sort ?? [],
        time_field: 'submitted',
        timezone: 'UTC',
        remapped: false,
        dashboards: dashboards.map(buildDashboardPayload),
        preferred_dashboard_id: normalizedPreferred,
    };
}

export function emptyPresentation(): ResponsePresentation {
    return {
        widget_config_version: 0,
        revision: 0,
        preset: 'overview',
        hidden_columns: [],
        column_order: [],
        fields: [],
        sort: [],
        time_field: 'submitted',
        timezone: 'UTC',
        remapped: false,
        dashboards: [],
        preferred_dashboard_id: '',
    };
}

export function findDashboard(dashboards: PresentationDashboard[], id: string): PresentationDashboard | null {
    return dashboards.find((dashboard) => dashboard.id === id) ?? null;
}

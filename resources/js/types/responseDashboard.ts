// Mirrors the presentation and dashboard query DTOs in `src/dto/response_presentation.rs`
// and `src/dto/response_dashboard.rs` (backend).

export type ResponsePresentationPreset = 'overview' | 'quality' | 'review' | 'custom';

export interface ResponsePresentationSort {
    field: string;
    direction: 'asc' | 'desc';
}

export interface PresentationWidget {
    id: string;
    type: string;
    title: string;
    description: string;
    fields: string[];
    measure: string;
    variant: string;
    span: number;
    remapped: boolean;
}

export interface PresentationDashboard {
    kind: string;
    config_version: number;
    versions: number[];
    widgets: PresentationWidget[];
    id: string;
    name: string;
    preset: string;
    fields: string[];
    time_field: string;
    timezone: string;
    remapped: boolean;
}

export interface ResponsePresentation {
    widget_config_version: number;
    revision: number;
    preset: string;
    hidden_columns: string[];
    column_order: string[];
    fields: string[];
    sort: ResponsePresentationSort[];
    time_field: string;
    timezone: string;
    remapped: boolean;
    dashboards: PresentationDashboard[];
    preferred_dashboard_id: string;
}

export interface DashboardOptionCount {
    value: string;
    label: string;
    count: number;
}

export interface DashboardHistogramBucket {
    label: string;
    lower: string;
    upper: string;
    count: number;
    last: boolean;
}

export interface DashboardFieldSummary {
    key: string;
    label: string;
    type: string;
    eligible_n: number;
    answered_n: number;
    missing_n: number;
    invalid_n: number;
    not_applicable_n: number;
    not_present_n: number;
    unknown_eligibility_n: number;
    unknown_timezone_n: number;
    unverified_lookup_n: number;
    mean?: string;
    median?: string;
    minimum?: string;
    maximum?: string;
    sum?: string;
    distribution?: DashboardOptionCount[];
    distribution_truncated?: boolean;
    other_selections_n?: number;
    histogram?: DashboardHistogramBucket[];
}

export interface DashboardBucket {
    date: string;
    count: number;
}

export interface DashboardNarrative {
    template: string;
    text: string;
    field?: string;
    base_n: number;
}

export interface DashboardWidgetResult {
    id: string;
    state: string;
    value?: string;
    unit?: string;
    base_n: number;
    summary?: DashboardFieldSummary;
    summaries?: DashboardFieldSummary[];
    time_series?: DashboardBucket[];
    granularity?: string;
    narratives?: DashboardNarrative[];
}

export interface DashboardColumn {
    key: string;
    field_id: string;
    label: string;
    type: string;
    versions: number[];
    sensitive: boolean;
    searchable: boolean;
    sortable: boolean;
    operators: string[];
    filter_mode: string;
    source: string;
}

export interface DashboardAggregate {
    asset_id: string;
    title: string;
    data_as_of: string;
    report_revision: string;
    completeness: string;
    timezone: string;
    total: number;
    search_active: boolean;
    available_versions: number[];
    columns: DashboardColumn[];
    facets: unknown[];
    has_approval_versions: boolean;
    can_save_presentation: boolean;
    widgets: DashboardWidgetResult[];
    warnings: string[];
}

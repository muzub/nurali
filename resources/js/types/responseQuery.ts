export interface ResponseQueryOption {
    value: string;
    label: string;
    count?: number | null;
}

export interface ResponseQuerySearch {
    text?: string;
    field?: string;
    mode?: string;
}

export interface ResponseQueryDate {
    field?: string;
    from?: string;
    to?: string;
    timezone?: string;
}

export interface ResponseQueryFilter {
    field: string;
    operator: string;
    values: string[];
}

export interface ResponseQuerySort {
    field: string;
    direction: string;
}

export interface ResponseQueryComparisonInput {
    date?: ResponseQueryDate;
    versions?: number[];
}

export interface ResponseQueryRequest {
    search?: ResponseQuerySearch;
    date?: ResponseQueryDate;
    filters?: ResponseQueryFilter[];
    sort?: ResponseQuerySort[];
    page?: number;
    limit?: number;
    versions?: number[];
    review_status?: string;
    review_category?: string;
    review_queue?: string;
    assigned_to?: string;
    option_field?: string;
    option_search?: string;
    option_offset?: number;
    comparison?: ResponseQueryComparisonInput;
}

export interface ResponseQueryColumn {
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
    options?: ResponseQueryOption[];
}

export interface ResponseQueryCell {
    state: string;
    value?: unknown;
    display?: string;
}

export interface ResponseQueryRow {
    id: string;
    receipt: string;
    submitted_at: string;
    version: number;
    review_revision: number;
    review_applicable: boolean;
    review_status?: string | null;
    review_stage: string;
    review_label: string;
    review_category: string;
    review_actions_allowed: boolean;
    review_policy_unknown: boolean;
    assigned_officer_id?: string | null;
    assigned_officer_name?: string | null;
    assigned_officer_email?: string | null;
    is_sample: boolean;
    cells: Record<string, ResponseQueryCell>;
}

export interface ResponseQueryFacet {
    field: string;
    mode: string;
    options: ResponseQueryOption[];
    has_more: boolean;
    offset: number;
}

export interface ResponseQueryFieldSummary {
    key: string;
    label: string;
    type: string;
    precision: number;
    eligible_n: number;
    answered_n: number;
    missing_n: number;
    invalid_n: number;
    not_applicable_n: number;
    not_present_n: number;
    unknown_eligibility_n: number;
    unknown_timezone_n: number;
    unverified_lookup_n: number;
    distribution?: ResponseQueryOption[];
    distribution_truncated: boolean;
    other_selections_n: number;
    unlisted_selections_n?: number;
    mean?: string | null;
    median?: string | null;
    minimum?: string | null;
    maximum?: string | null;
    sum?: string | null;
}

export interface ResponseQueryBucket {
    date: string;
    count: number;
}

export interface ResponseQueryNarrative {
    template: string;
    text: string;
    field?: string | null;
    base_n: number;
}

export interface ResponseQueryResolvedDateRange {
    field: string;
    from: string;
    to: string;
    timezone: string;
}

export interface ResponseQueryComparisonOptionEffect {
    value: string;
    label: string;
    current_count: number;
    comparison_count: number;
    current_rate?: string | null;
    comparison_rate?: string | null;
    difference_points?: string | null;
    relative_risk?: string | null;
    state: string;
    reason?: string | null;
}

export interface ResponseQueryComparisonEffect {
    key: string;
    label: string;
    kind: string;
    state: string;
    reason?: string | null;
    unit?: string | null;
    current_base_n: number;
    comparison_base_n: number;
    current_mean?: string | null;
    comparison_mean?: string | null;
    pooled_mean?: string | null;
    mean_difference?: string | null;
    options?: ResponseQueryComparisonOptionEffect[];
    options_truncated?: boolean | null;
}

export interface ResponseQueryComparison {
    state: string;
    reason?: string | null;
    total: number;
    date: ResponseQueryResolvedDateRange;
    versions: number[];
    field_summaries: ResponseQueryFieldSummary[];
    report_revision?: string | null;
    overlap?: boolean | null;
    overlap_reason?: string | null;
    effects?: ResponseQueryComparisonEffect[];
}

export interface ResponseQueryResult {
    policy_version: string;
    generated_at: string;
    project_id?: string | null;
    search_active: boolean;
    available_versions: number[];
    comparison?: ResponseQueryComparison | null;
    has_approval_versions: boolean;
    activity_granularity: string;
    activity_base_n: number;
    asset_id: string;
    title: string;
    data_as_of: string;
    report_revision: string;
    query_fingerprint: string;
    completeness: string;
    timezone: string;
    columns: ResponseQueryColumn[];
    rows: ResponseQueryRow[];
    total: number;
    page: number;
    limit: number;
    approval_scope_n: number;
    aging_pending_n: number;
    unknown_workflow_n: number;
    review_statuses: Record<string, number>;
    field_summaries: ResponseQueryFieldSummary[];
    time_series: ResponseQueryBucket[];
    narratives: ResponseQueryNarrative[];
    facets: ResponseQueryFacet[];
    warnings: string[];
    can_save_presentation: boolean;
}

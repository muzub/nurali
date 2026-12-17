// Mirrors the response analytics DTOs in `src/dto/` (backend).
export interface ResponseOverview {
    total_responses: number;
    actionable_pending: number;
    page_counts: Record<string, number>;
    page_pending_counts: Record<string, number>;
    time_series: Array<{ date: string; views: number; responses: number; clicks: number }>;
    data_as_of: string;
    timezone: string;
}

export interface AnalyticsProject {
    id: string;
    name: string;
}

export interface AnalyticsFilters {
    project_id: string | null;
    days: number;
    timezone: string;
}

export interface AnalyticsPageSummary {
    asset_id: string;
    title: string;
    slug: string;
    responses: number;
    pending: number;
}

export interface AnalyticsIndexProps {
    overview: ResponseOverview;
    projects: AnalyticsProject[];
    filters: AnalyticsFilters;
    page_summaries: AnalyticsPageSummary[];
    error?: string | null;
    [key: string]: unknown;
}

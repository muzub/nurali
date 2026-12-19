export interface ReviewAssignee {
    user_id: string;
    name: string;
    email: string;
    phone: string;
    role_label: string;
    active_queue: number;
    officer_id?: string | null;
    on_duty: boolean;
}

export interface OfficerKpi {
    id: string;
    display_name: string;
    role_label: string;
    kind: string;
    email?: string | null;
    phone?: string | null;
    on_duty: boolean;
    duty_schedule?: string | null;
    assigned_pages: string[];
    assigned_page_ids: string[];
    total_assigned: number;
    active_queue: number;
    resolved_count: number;
    total_reviews: number;
    messages_sent: number;
    total_chat_messages: number;
    status_breakdown: Record<string, number>;
    clarifications_sent: number;
    clarifications_replied: number;
    links_issued: number;
    links_opened: number;
    median_first_action_minutes: number;
    avg_first_response_minutes?: number | null;
    avg_resolution_minutes?: number | null;
    sla_breached_count: number;
    sla_breaches: number;
    sla_compliance_rate: number;
    active_within_range: boolean;
    last_active_at?: string | null;
    last_activity_at?: string | null;
}

export interface OfficersKpiReport {
    scope: string;
    date_from: string;
    date_to: string;
    total_officers: number;
    active_officers: number;
    internal_officers: number;
    external_officers: number;
    on_duty_now: number;
    total_queue_active: number;
    total_resolved: number;
    overall_sla_compliance: number;
    officers: OfficerKpi[];
}

export interface OfficersKpiFilters {
    kind?: string | null;
    search?: string | null;
    only_on_duty?: string | null;
    on_duty?: string | null;
    active_only?: string | null;
    only_active?: string | null;
    project_id?: string | null;
    asset_id?: string | null;
    from?: string | null;
    to?: string | null;
}

export interface OfficersIndexProps {
    report: OfficersKpiReport;
    filters: OfficersKpiFilters;
    assignees: ReviewAssignee[];
    can_reassign: boolean;
    [key: string]: unknown;
}

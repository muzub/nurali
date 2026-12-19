// Mirrors the page, public page, and response DTOs in `src/dto/` (backend).
import type { Dataset } from './masterData';
import type { Project } from './project';

export interface PageAsset {
    id: string;
    workspace_id: string;
    project_id?: string | null;
    owner_id: string;
    type: string;
    title: string;
    description: string;
    slug: string;
    status: 'Draft' | 'Published' | 'Inactive';
    color: string;
    revision: number;
    clicks: number;
    views: number;
    created_at: string;
    updated_at: string;
}

export interface Choice {
    id: string;
    label: string;
}

export interface PageField {
    id: string;
    type: string;
    label: string;
    required: boolean;
    description: string;
    placeholder: string;
    options: Choice[];
    sensitive: boolean;
    default_value: string;
    /** Optional master-data lookup binding (mirrors `FieldDto` di backend). */
    master_id?: string | null;
    master_version?: number | null;
    key_column?: string;
    lookup_field?: string;
    lookup_column?: string;
}

export interface SharedReportSettings {
    enabled: boolean;
    id_scoped: boolean;
    protected: boolean;
    password_set: boolean;
    start_at?: string | null;
    end_at?: string | null;
    visible_fields: string[];
    allow_export: boolean;
}

export interface SharedReportSettingsInput {
    enabled: boolean;
    id_scoped: boolean;
    protected: boolean;
    password?: string;
    start_at?: string | null;
    end_at?: string | null;
    visible_fields: string[];
    allow_export: boolean;
}

export interface PageOfficer {
    id: string;
    user_id?: string | null;
    email: string;
    name?: string | null;
    role?: string | null;
    start_time: string;
    end_time: string;
    days: string[];
    notes?: string | null;
    active: boolean;
}

export interface PageSettings {
    locale: string;
    collect_responses: boolean;
    allow_manual: boolean;
    receipt: boolean;
    approval: boolean;
    protected: boolean;
    password_set: boolean;
    checkin_pin_set: boolean;
    pin_expires?: string | null;
    start_at?: string | null;
    end_at?: string | null;
    unique_key: boolean;
    unique_field_id?: string | null;
    ticket: boolean;
    show_tracking_stages: boolean;
    result_mode: string;
    require_ui_sign_in: boolean;
    google_allowed_domains?: string | null;
    officers?: PageOfficer[];
    assignment_mode?: string;
    enable_sla_tracking?: boolean;
    sla_hours?: number;
    escalate_to_email?: string | null;
    escalation_timeout_hours?: number;
    shared_report: SharedReportSettings;
}

export interface PageDraft {
    asset_id: string;
    fields: PageField[];
    settings: PageSettings;
    revision: number;
    updated_by?: string | null;
    updated_at: string;
}

export interface PageDetail {
    asset: PageAsset;
    draft: PageDraft;
}

export interface PageAbilities {
    create: boolean;
    edit: boolean;
    publish: boolean;
}

export interface PagesIndexProps {
    pages: PageAsset[];
    selected: PageDetail | null;
    projects: Project[];
    abilities: PageAbilities;
    datasets?: Dataset[];
    [key: string]: unknown;
}

export interface SubmissionAnswer {
    field_id: string;
    type: string;
    label: string;
    value: unknown;
    pin_protected?: boolean;
    sensitive?: boolean;
}

export interface Submission {
    id: string;
    asset_id: string;
    workspace_id: string;
    project_id: string;
    version: number;
    status: string;
    review_stage: string;
    review_revision: number;
    review_reason?: string;
    receipt_number: string;
    idempotency_key?: string;
    unique_key_value?: string;
    answers: Record<string, SubmissionAnswer>;
    client_ip: string;
    user_agent: string;
    assigned_officer_id?: string;
    assigned_officer_name?: string;
    assigned_officer_email?: string;
    sla_status?: string;
    sla_elapsed_minutes?: number;
    sla_remaining_minutes?: number;
    sla_due_at?: string | null;
    sla_should_escalate?: boolean;
    is_sample: boolean;
    has_ticket: boolean;
    checked_in_at?: string | null;
    ticket_revoked_at?: string | null;
    created_at: string;
    updated_at: string;
}

export interface SubmissionPagination {
    page: number;
    limit: number;
    total: number;
    total_pages: number;
}

export interface ResponseAbilities {
    review: boolean;
    decide: boolean;
}

export interface ResponsesIndexProps {
    pages: PageAsset[];
    selected_page_id: string | null;
    submissions: Submission[];
    pagination: SubmissionPagination;
    selected: Submission | null;
    abilities: ResponseAbilities;
    [key: string]: unknown;
}

export interface PublicPageSettings {
    locale: string;
    collect_responses: boolean;
    allow_manual: boolean;
    receipt: boolean;
    approval: boolean;
    protected: boolean;
    password_set: boolean;
    start_at?: string | null;
    end_at?: string | null;
    unique_key: boolean;
    unique_field_id?: string | null;
    ticket: boolean;
    show_tracking_stages: boolean;
    result_mode: string;
}

export interface PublicPage {
    asset_id: string;
    type: string;
    title: string;
    description: string;
    slug: string;
    version: number;
    color: string;
    locked: boolean;
    fields?: PageField[] | null;
    settings: PublicPageSettings;
    require_ui_sign_in?: boolean;
    visitor_signed_in?: boolean;
    visitor_email?: string | null;
    visitor_sign_in_configured?: boolean;
}

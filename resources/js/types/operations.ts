// Mirrors the operations DTOs (system health & maintenance) in `src/dto/` (backend).
export interface HealthComponent {
    id: string;
    label: string;
    status: string;
    message: string;
}

export interface HealthQueues {
    email_pending: number;
    email_failed: number;
    jobs_pending: number;
    jobs_failed: number;
}

export interface SystemHealth {
    status: string;
    observed_at: string;
    version: string;
    uptime_seconds: number;
    components: HealthComponent[];
    queues: HealthQueues;
    maintenance: {
        blocked: boolean;
        status: string;
        message: string | null;
    };
}

export interface MaintenanceState {
    scope: string;
    status: string;
    active: boolean;
    message: string;
    revision: number;
    updated_at: string | null;
    updated_by: string | null;
}

export interface MaintenanceSnapshot {
    workspace: MaintenanceState;
    server: MaintenanceState;
    can_manage_workspace: boolean;
    can_manage_server: boolean;
}

// Mirrors the public maintenance status DTO (`/api/v1/public/maintenance`).
export interface PublicMaintenanceStatus {
    status: string;
    blocked: boolean;
    message?: string | null;
}

// Mirrors the operations job center DTOs in `src/dto/` (backend).
// Job DTOs never include sensitive email details (recipient, subject, body, raw errors).
export interface JobItem {
    kind: 'export' | 'email' | (string & {});
    id: string;
    status: string;
    created_at: string;
    updated_at: string;
    project_id?: string | null;
    resource_id?: string | null;
    resource_type: string;
    attempts: number;
    code?: string | null;
    steps_done: number;
    steps_total: number;
    actions: string[];
    request_id?: string | null;
}

export interface JobPage {
    items: JobItem[];
    next_cursor?: string | null;
    sheets_jobs_available: boolean;
}

export interface JobFilters {
    kind: string | null;
    status: string | null;
    project_id: string | null;
    from: string | null;
    until: string | null;
    limit: number;
}

export interface OperationsIndexProps {
    jobs: JobPage;
    filters: JobFilters;
    error?: string | null;
    [key: string]: unknown;
}

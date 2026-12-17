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

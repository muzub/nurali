import type { Project } from './project';

// Mirrors `app::dto::governance::SnapshotMetaDto`.
export interface GovernanceSnapshotMeta {
    id: string;
    workspace_id: string;
    created_by?: string | null;
    creator_name?: string | null;
    kind: string;
    format: string;
    filename: string;
    size_bytes: number;
    table_count: number;
    record_count: number;
    sha256: string;
    status: string;
    notes: string;
    created_at: string;
}

// Mirrors `app::dto::governance::SnapshotStatusDto`.
export interface GovernanceSnapshotStatus {
    database_engine: string;
    last_snapshot_at?: string | null;
    last_snapshot_meta?: GovernanceSnapshotMeta | null;
    scheduled_enabled: boolean;
    schedule_cron: string;
    next_scheduled_at: string;
    backup_retention_days: number;
    health: string;
    recent_snapshots: GovernanceSnapshotMeta[];
}

// Mirrors `app::dto::governance::RowErrorDto`.
export interface GovernanceRowError {
    row: number;
    column: string;
    value: string;
    message: string;
}

// Mirrors `app::dto::governance::StagingReportDto`.
export interface GovernanceStagingReport {
    entity: string;
    total_rows: number;
    valid_rows: number;
    invalid_rows: number;
    warnings: number;
    headers: string[];
    errors: GovernanceRowError[];
    preview_data: Record<string, string>[];
}

// Mirrors `app::dto::governance::BulkCommitResultDto`.
export interface GovernanceCommitResult {
    entity: string;
    imported: number;
    updated: number;
    created: number;
    skipped: number;
}

// Page props rendered by `Governance/Index` via `inertia::render`.
export interface GovernanceIndexProps {
    can_import: boolean;
    can_view_snapshots: boolean;
    can_manage_snapshots: boolean;
    can_factory_reset: boolean;
    snapshot_status: GovernanceSnapshotStatus | null;
    projects: Project[];
    [key: string]: unknown;
}

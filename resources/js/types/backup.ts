// Mirrors the workspace backup archive JSON contract (backend).
export interface BackupCounts {
    projects: number;
    datasets: number;
    option_lists: number;
    assets: number;
    submissions: number;
    document_templates: number;
    features: number;
    message_templates: number;
}

export interface BackupSummary {
    schema_version: number;
    exported_at: string;
    workspace_name: string;
    counts: BackupCounts;
}

export interface BackupArchive {
    schema_version: number;
    exported_at: string;
    workspace_name: string;
    summary: BackupSummary;
    data: Record<string, unknown>;
}

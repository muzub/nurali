// Mirrors the public shared report DTOs in `src/dto/` (backend).
import type { SharedReportSettings } from './pages';

export interface SharedReportFieldMetric {
    field_id: string;
    label: string;
    type: string;
    total_answers: number;
    option_counts?: Record<string, number>;
    rating_average?: number;
}

export interface SharedReportRecord {
    id: string;
    receipt: string;
    submitted_at: string;
    answers: Record<string, string>;
}

export interface SharedReport {
    asset_id: string;
    title: string;
    description: string;
    slug: string;
    total_submissions: number;
    metrics: Record<string, SharedReportFieldMetric>;
    records: SharedReportRecord[];
    settings: SharedReportSettings;
}

export interface SharedReportMetaSettings {
    enabled: boolean;
    id_scoped: boolean;
    protected: boolean;
    start_at?: string | null;
    end_at?: string | null;
    visible_fields: string[];
    allow_export: boolean;
}

export interface SharedReportMeta {
    asset_id: string;
    title: string;
    description: string;
    slug: string;
    settings: SharedReportMetaSettings;
}

export type SharedReportExportFormat = 'csv' | 'xlsx' | 'pdf';

export interface SharedReportUnlockRequest {
    password: string;
    grant?: string;
    identity?: string;
}

export interface SharedReportUnlockResponse {
    grant?: string;
    report: SharedReport;
}

export interface SharedReportExportRequest {
    password?: string;
    grant?: string;
    format: SharedReportExportFormat;
    dateFrom?: string;
    dateTo?: string;
}

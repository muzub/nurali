// Mirrors the report export DTOs in `src/dto/` (backend).
import type { PageAsset } from './pages';

export interface ExportJob {
    id: string;
    workspace_id: string;
    project_id?: string | null;
    asset_id: string;
    requester_id: string;
    format: string;
    status: 'queued' | 'processing' | 'completed' | 'failed' | (string & {});
    download_token?: string | null;
    file_name: string;
    file_size: number;
    row_count: number;
    error_message?: string | null;
    expires_at: string;
    created_at: string;
    updated_at: string;
}

export interface ReportAbilities {
    export: boolean;
    sensitive: boolean;
}

export interface ReportsIndexProps {
    pages: PageAsset[];
    selected_page_id: string | null;
    jobs: ExportJob[];
    abilities: ReportAbilities;
    [key: string]: unknown;
}

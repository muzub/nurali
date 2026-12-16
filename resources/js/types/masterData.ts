// Mirrors the master data DTOs in `src/dto/` (backend).
import type { Project } from './project';

export type DataRow = Record<string, string>;

export interface Dataset {
    id: string;
    workspace_id: string;
    project_id: string;
    title: string;
    description: string;
    key_column: string;
    columns: string[];
    version: number;
    archived: boolean;
    row_count: number;
    created_at: string;
    updated_at: string;
}

export interface DatasetVersion {
    id: string;
    dataset_id: string;
    version: number;
    key_column: string;
    columns: string[];
    row_count: number;
    rows: DataRow[];
    created_by?: string | null;
    created_at: string;
}

export interface DatasetDetail {
    dataset: Dataset;
    version: DatasetVersion;
}

export interface OptionListPublication {
    official: boolean;
    aliases: string[];
    projects: string[];
    parents: Record<string, string>;
}

export interface OptionList {
    id: string;
    workspace_id: string;
    project_id: string;
    name: string;
    options: string[];
    created_at: string;
    updated_at: string;
    publication: OptionListPublication;
}

export interface ImportPreview {
    columns: string[];
    sample_rows: DataRow[];
    total_rows: number;
    detected_key: string;
    duplicates: { key: string; count: number }[];
    blank_keys: number;
    has_header: boolean;
    delimiter: string;
}

export interface MasterDataAbilities {
    create: boolean;
    edit: boolean;
    delete: boolean;
    publish: boolean;
}

export interface MasterDataIndexProps {
    datasets: Dataset[];
    selected: DatasetDetail | null;
    option_lists: OptionList[];
    projects: Project[];
    tab?: string;
    abilities: MasterDataAbilities;
    [key: string]: unknown;
}

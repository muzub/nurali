// Mirrors the governance recycle-bin DTOs in `src/dto/` (backend). Keep in sync with the
// `Trash/Index` Inertia page props.
export interface RecycleItem {
    id: string;
    origin_module: string;
    title: string;
    slug?: string | null;
    project_id?: string | null;
    project_name?: string | null;
    project_color?: string | null;
    deleted_at: string;
    deleted_by?: string | null;
    deleted_name?: string | null;
    deleted_by_name?: string | null;
    purge_after?: string | null;
    responses: number;
    attachments: number;
    child_count: number;
    can_restore: boolean;
    can_purge: boolean;
}

export interface TrashPolicy {
    auto_purge: boolean;
    retention_days: number;
    updated_at?: string | null;
}

export interface RecycleProject {
    id: string;
    name: string;
}

export interface RecycleBinIndexProps {
    items: RecycleItem[];
    next_cursor?: string | null;
    policy: TrashPolicy;
    can_manage_policy: boolean;
    total_count: number;
    filters: { module: string | null; project_id: string | null };
    projects: RecycleProject[];
    error?: string | null;
    [key: string]: unknown;
}

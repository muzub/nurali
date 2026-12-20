// Mirrors the file library DTOs in `src/dto/` (backend).
export type LibraryVisibility = 'private' | 'shared_users' | 'project' | 'workspace' | 'public_link';
export type LibrarySharePrincipalType = 'user' | 'role' | 'project';
export type LibraryShareAccessLevel = 'view' | 'use' | 'edit';

export interface LibraryAsset {
    id: string;
    workspace_id: string;
    project_id: string;
    uploaded_by?: string | null;
    uploaded_by_name?: string | null;
    name: string;
    original_name: string;
    description: string;
    alt_text: string;
    folder: string;
    tags: string[];
    mime_type: string;
    size_bytes: number;
    sha256: string;
    is_image: boolean;
    download_url: string;
    web_download_url: string;
    visibility: LibraryVisibility;
    allow_download: boolean;
    slug: string;
    password_set: boolean;
    public_url?: string | null;
    expires_at?: string | null;
    max_downloads?: number | null;
    download_count: number;
    view_count: number;
    scan_status: string;
    revision: number;
    version: number;
    created_at: string;
    updated_at?: string | null;
}

export interface LibraryAbilities {
    upload: boolean;
    delete: boolean;
    share: boolean;
}

export interface LibraryShareTarget {
    id: string;
    label: string;
    detail: string;
}

export interface LibraryShareTargets {
    users: LibraryShareTarget[];
    roles: LibraryShareTarget[];
    projects: LibraryShareTarget[];
}

export interface LibraryAssetShare {
    id: string;
    workspace_id: string;
    file_asset_id: string;
    principal_type: string;
    principal_id: string;
    access_level: string;
    granted_by?: string | null;
    granted_by_name?: string | null;
    expires_at?: string | null;
    created_at: string;
}

export interface LibraryShareList {
    shares: LibraryAssetShare[];
}

export interface LibraryShareAccess {
    can_view: boolean;
    can_use: boolean;
    can_edit: boolean;
    is_owner: boolean;
    can_share: boolean;
    level: string;
}

export interface LibraryShareInput {
    id?: string | null;
    principal_type: LibrarySharePrincipalType;
    principal_id: string;
    access_level: LibraryShareAccessLevel;
    expires_at?: string | null;
}

export interface ReplaceLibrarySharesRequest {
    shares: LibraryShareInput[];
}

export interface UpdateLibraryAssetRequest {
    expected_revision: number;
    title?: string;
    description?: string;
    alt_text?: string;
    folder?: string;
    tags?: string[];
    visibility?: LibraryVisibility;
    allow_download?: boolean;
    slug?: string;
    password?: string;
    expires_at?: string | null;
    max_downloads?: number | null;
}

export interface LibraryAssetEnvelope {
    asset: LibraryAsset;
}

export interface PublicLibraryAsset {
    slug: string;
    title: string;
    description: string;
    category: string;
    mime_type: string;
    file_ext: string;
    size_bytes: number;
    original_name: string;
    workspace_name: string;
    owner_name: string;
    allow_download: boolean;
    password_required: boolean;
    unlocked: boolean;
    expired: boolean;
    downloads_left?: number | null;
    expires_at?: string | null;
    download_count: number;
    view_count: number;
    version: number;
}

export interface LibraryIndexProps {
    assets: LibraryAsset[];
    abilities: LibraryAbilities;
    max_size_bytes: number;
    share_targets?: LibraryShareTargets;
    [key: string]: unknown;
}

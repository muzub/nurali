// Mirrors the file library DTOs in `src/dto/` (backend).
export interface LibraryAsset {
    id: string;
    workspace_id: string;
    project_id: string;
    uploaded_by?: string | null;
    uploaded_by_name?: string | null;
    name: string;
    original_name: string;
    mime_type: string;
    size_bytes: number;
    sha256: string;
    is_image: boolean;
    download_url: string;
    web_download_url: string;
    created_at: string;
}

export interface LibraryAbilities {
    upload: boolean;
    delete: boolean;
}

export interface LibraryIndexProps {
    assets: LibraryAsset[];
    abilities: LibraryAbilities;
    max_size_bytes: number;
    [key: string]: unknown;
}

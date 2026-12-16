// Mirrors the short link DTOs in `src/dto/` (backend).
import type { Project } from './project';

export interface Asset {
    id: string;
    workspace_id: string;
    project_id?: string | null;
    owner_id: string;
    type: string;
    title: string;
    description: string;
    slug: string;
    status: 'Draft' | 'Published' | 'Inactive';
    color: string;
    revision: number;
    clicks: number;
    views: number;
    created_at: string;
    updated_at: string;
}

export interface LinkSettings {
    target: string;
    protected: boolean;
    password_set: boolean;
    expires?: string | null;
    utm: Record<string, string>;
    redirect_mode: 'timer' | 'instant' | 'manual';
    delay_seconds: number;
    status_code: 301 | 302 | 307;
    open_in_new_tab: boolean;
    custom_title: string;
    custom_message: string;
    button_label: string;
    notice_text: string;
    theme_color: string;
    show_branding: boolean;
    fallback_url: string;
    max_clicks: number;
    pass_query: boolean;
    og_title: string;
    og_desc: string;
}

export interface AssetDraft {
    asset_id: string;
    link: LinkSettings;
    revision: number;
    updated_by?: string | null;
    updated_at: string;
}

export interface AssetDetail {
    asset: Asset;
    draft: AssetDraft;
}

export interface ShortLinkAbilities {
    create: boolean;
    edit: boolean;
    publish: boolean;
}

export interface LinksIndexProps {
    links: Asset[];
    selected: AssetDetail | null;
    projects: Project[];
    abilities: ShortLinkAbilities;
    [key: string]: unknown;
}

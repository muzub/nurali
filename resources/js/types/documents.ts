// Mirrors the Document Studio DTOs in `src/dto/` (backend).
import type { PageAsset } from './pages';

export interface MarginsMm {
    top: number;
    right: number;
    bottom: number;
    left: number;
}

export interface Letterhead {
    preset?: string | null;
    banner_width_mm?: number | null;
    banner_height_mm?: number | null;
    banner_top_mm?: number | null;
    first_page_only?: boolean | null;
    layout: string;
    logo_size: string;
    logo_left_asset_id?: string | null;
    logo_right_asset_id?: string | null;
    line1: string;
    line2: string;
    line3: string;
    border_style: string;
}

export interface SignatoryPreset {
    id: string;
    label: string;
    role_title: string;
    signer_name: string;
    signer_nip: string;
    signature_image_asset_id?: string | null;
    is_default: boolean;
}

export interface DocumentSettings {
    revision: number;
    default_city: string;
    default_number_pattern: string;
    default_date_locale: string;
    footer_template: string;
    default_page_size: string;
    default_font_family: string;
    default_font_size_pt: number;
    default_margins_mm: MarginsMm;
    default_letterhead: Letterhead;
    default_signatories: SignatoryPreset[];
    require_approved_before_issue: boolean;
    require_letter_number: boolean;
    allow_print_export: boolean;
    allow_docx_export: boolean;
    allow_docx_preview_when_disabled: boolean;
}

export interface FieldCondition {
    field_id: string;
    operator: string;
    value: string;
}

export interface FieldRow {
    id: string;
    label: string;
    value_template: string;
    condition?: FieldCondition | null;
}

export interface DocumentBlock {
    id: string;
    type: string;
    title?: string | null;
    number_template?: string | null;
    attachment_label?: string | null;
    subject?: string | null;
    recipient_block?: string | null;
    show_date_right?: boolean | null;
    body?: string | null;
    align?: string | null;
    intro?: string | null;
    rows?: FieldRow[] | null;
    layout?: string | null;
    omit_signature_date?: boolean | null;
    city_template?: string | null;
    role_title?: string | null;
    signer_name?: string | null;
    signer_nip?: string | null;
    signature_image_asset_id?: string | null;
    secondary_role_title?: string | null;
    secondary_signer_name?: string | null;
    secondary_signer_nip?: string | null;
    library_asset_id?: string | null;
    caption?: string | null;
    width_mm?: number | null;
    items?: string[] | null;
    size_mm?: number | null;
    columns?: string[] | null;
    cells?: string[][] | null;
    use_verified_rows?: boolean | null;
    start_new_page?: boolean | null;
    condition?: FieldCondition | null;
}

export interface DocumentTemplate {
    id: string;
    workspace_id: string;
    asset_id: string;
    owner_id?: string | null;
    name: string;
    is_default: boolean;
    is_active: boolean;
    priority: number;
    match_rule?: FieldCondition | null;
    page_size: string;
    font_family: string;
    font_size_pt: number;
    margins_mm: MarginsMm;
    default_number_pattern: string;
    letterhead: Letterhead;
    letterhead_source: string;
    date_locale: string;
    purpose: string;
    required_fields: string[];
    blocks: DocumentBlock[];
    revision: number;
    created_at: string;
    updated_at: string;
    updated_by?: string | null;
}

export interface DocumentAbilities {
    create: boolean;
    edit: boolean;
    delete: boolean;
}

export interface DocumentsIndexProps {
    pages: PageAsset[];
    selected_asset_id: string | null;
    templates: DocumentTemplate[];
    document_settings: DocumentSettings;
    abilities: DocumentAbilities;
    [key: string]: unknown;
}

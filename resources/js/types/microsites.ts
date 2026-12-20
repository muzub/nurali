// Mirrors the microsite, public microsite, and content DTOs in `src/dto/microsites.rs` (backend).
import type { Project } from './project';

export interface MicrositeAbilities {
    create: boolean;
    edit: boolean;
    publish: boolean;
}

export type MicrositeStatus = 'Draft' | 'Published' | 'Inactive';

export interface Microsite {
    id: string;
    workspace_id: string;
    project_id: string | null;
    owner_id: string;
    owner_name?: string | null;
    title: string;
    description: string;
    slug: string;
    status: string;
    color: string;
    revision: number;
    updated_at: string;
    published_version?: number | null;
    published_at?: string | null;
}

export interface MicrositeSocialItem {
    id: string;
    platform: string;
    label: string;
    icon: string;
    url: string;
    active: boolean;
}

export interface MicrositeProfile {
    display_name: string;
    headline: string;
    bio: string;
    avatar_url: string;
    avatarMediaId: string;
    email: string;
    phone: string;
    location: string;
    show_avatar: boolean;
    show_title: boolean;
    show_bio: boolean;
    show_socials: boolean;
    show_branding: boolean;
    social_items: MicrositeSocialItem[];
}

export type MicrositeThemeStyle = 'minimal' | 'warm' | 'bold';

export interface MicrositeTheme {
    accent: string;
    style: MicrositeThemeStyle;
    backgroundMediaId: string;
}

export interface MicrositeLinkItem {
    label: string;
    url: string;
    description: string;
}

export interface MicrositeStatItem {
    label: string;
    value: string;
}

export interface MicrositeFaqItem {
    question: string;
    answer: string;
}

export interface MicrositeHeroBlock {
    id: string;
    type: 'hero';
    title: string;
    subtitle: string;
    image_url: string;
    cta_label: string;
    cta_url: string;
}

export interface MicrositeTextBlock {
    id: string;
    type: 'text';
    title: string;
    body: string;
    protected?: boolean;
    protectedKeySet?: boolean;
    passcode?: string;
    locked?: boolean;
}

export interface MicrositeLinksBlock {
    id: string;
    type: 'links';
    title: string;
    items: MicrositeLinkItem[];
}

export interface MicrositeContactBlock {
    id: string;
    type: 'contact';
    title: string;
    email: string;
    phone: string;
    address: string;
    website: string;
    instagram: string;
    whatsapp: string;
}

export interface MicrositeStatsBlock {
    id: string;
    type: 'stats';
    title: string;
    items: MicrositeStatItem[];
}

export interface MicrositeFaqBlock {
    id: string;
    type: 'faq';
    title: string;
    items: MicrositeFaqItem[];
}

export interface MicrositeMapBlock {
    id: string;
    type: 'map';
    title: string;
    address: string;
    url: string;
    map_query: string;
    map_label: string;
}

export type MicrositeBlock =
    | MicrositeHeroBlock
    | MicrositeTextBlock
    | MicrositeLinksBlock
    | MicrositeContactBlock
    | MicrositeStatsBlock
    | MicrositeFaqBlock
    | MicrositeMapBlock;

export type MicrositeBlockType = MicrositeBlock['type'];

export interface MicrositeContent {
    profile: MicrositeProfile;
    theme: MicrositeTheme;
    blocks: MicrositeBlock[];
}

export interface MicrositeListDto {
    microsites: Microsite[];
    abilities: MicrositeAbilities;
}

export interface PublishedMicrosite {
    version: number;
    title: string;
    description: string;
    slug: string;
    content: MicrositeContent;
    published_at: string;
}

export interface MicrositeDetailDto {
    microsite: Microsite;
    content: MicrositeContent;
    published: PublishedMicrosite | null;
    published_slug?: string | null;
    protected?: boolean;
    password_set?: boolean;
}

export interface PublicMicrositeDto {
    microsite_id: string;
    title: string;
    description: string;
    slug: string;
    version: number;
    color: string;
    content: MicrositeContent;
    published_at: string;
    protected?: boolean;
    locked?: boolean;
}

// Page props rendered by `Microsites/Index` via `inertia::render`.
export interface MicrositesIndexProps {
    microsites: Microsite[];
    selected?: MicrositeDetailDto | null;
    projects?: Project[];
    abilities: MicrositeAbilities;
    [key: string]: unknown;
}

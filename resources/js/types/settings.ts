import type { ApiToken } from './apiTokens';
import type { AuditEvent } from './audit';
import type { DocumentSettings } from './documents';
import type { MessageTemplatesDocument } from './messageTemplates';
import type { Role } from './role';

// Mirrors the settings DTOs in `src/dto/` (backend).
export interface WorkspaceSettings {
    id: string;
    name: string;
    slug: string;
    timezone: string;
    default_role_id: string;
    google_auth_allowed_domain: string;
    google_oauth_client_id: string;
    google_oauth_client_secret_set: boolean;
    google_oauth_redirect_uri: string;
    updated_at: string;
}

export interface FeatureFlag {
    key: string;
    label: string;
    description: string;
    enabled: boolean;
    experimental: boolean;
    super_admin_only: boolean;
}

export interface SettingsAbilities {
    update_settings: boolean;
    update_features: boolean;
}

export interface SettingsIndexProps {
    settings: WorkspaceSettings;
    features: FeatureFlag[];
    roles: Role[];
    abilities: SettingsAbilities;
    tab?: string;
    message_templates?: MessageTemplatesDocument;
    document_settings?: DocumentSettings;
    audit_events?: AuditEvent[];
    api_tokens?: ApiToken[];
    [key: string]: unknown;
}

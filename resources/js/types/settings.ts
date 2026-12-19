import type { ApiToken } from './apiTokens';
import type { AuditEvent } from './audit';
import type { DocumentSettings } from './documents';
import type { MessageTemplatesDocument } from './messageTemplates';
import type { EmailOutboxItem, EmailSettings, NotificationSettings } from './notifications';
import type { MaintenanceSnapshot, SystemHealth } from './operations';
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

// Mirrors `SampleDataStatusDto` in `src/dto/sample_data.rs`.
export interface SampleDataStatus {
    exists: boolean;
    items_count: number;
    published_pages_count: number;
    links_count: number;
    datasets_count: number;
    option_lists_count: number;
    library_assets_count: number;
    document_templates_count: number;
    submissions_count: number;
    project_name: string | null;
    generated_at: string | null;
}

export interface ServiceCalendar {
    enabled: boolean;
    timezone: string;
    weekdays: number[];
    opens: string;
    closes: string;
    holidays: string[];
}

export interface SettingsIndexProps {
    settings: WorkspaceSettings;
    features: FeatureFlag[];
    roles: Role[];
    abilities: SettingsAbilities;
    tab?: string;
    message_templates?: MessageTemplatesDocument;
    document_settings?: DocumentSettings;
    sample_data?: SampleDataStatus;
    email_settings?: EmailSettings;
    email_outbox?: EmailOutboxItem[];
    service_calendar?: ServiceCalendar;
    notification_settings?: NotificationSettings;
    system_health?: SystemHealth;
    maintenance?: MaintenanceSnapshot;
    audit_events?: AuditEvent[];
    api_tokens?: ApiToken[];
    [key: string]: unknown;
}

import { Head, router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import ApiTokensPanel from '../../components/settings/ApiTokensPanel';
import AuditLogPanel from '../../components/settings/AuditLogPanel';
import BackupSettingsPanel from '../../components/settings/BackupSettingsPanel';
import DocumentSettingsPanel from '../../components/settings/DocumentSettingsPanel';
import EmailSettingsPanel from '../../components/settings/EmailSettingsPanel';
import HealthSettingsPanel from '../../components/settings/HealthSettingsPanel';
import MaintenanceSettingsPanel from '../../components/settings/MaintenanceSettingsPanel';
import MessageTemplateSettings from '../../components/settings/MessageTemplateSettings';
import SampleDataSettings from '../../components/settings/SampleDataSettings';
import SecuritySettings from '../../components/settings/SecuritySettings';
import TicketSlaCalendar from '../../components/TicketSlaCalendar';
import Badge from '../../components/ui/Badge';
import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import { FieldShell, TextField } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { defaultDocumentSettings } from '../../lib/documents';
import { formatDate } from '../../lib/format';
import {
    WORKSPACE_TIMEZONES,
    validateSettingsForm,
    type SettingsFormErrors,
    type SettingsFormValues,
} from '../../schemas/settings';
import type {
    DocumentSettings,
    EmailOutboxItem,
    EmailSettings,
    FeatureFlag,
    MaintenanceSnapshot,
    MessageTemplatesDocument,
    NotificationSettings,
    SampleDataStatus,
    ServiceCalendar,
    SettingsIndexProps,
    SharedPageProps,
    SystemHealth,
} from '../../types';

type SettingsTab =
    | 'general'
    | 'features'
    | 'templates'
    | 'documents'
    | 'security'
    | 'sample-data'
    | 'email'
    | 'health'
    | 'maintenance'
    | 'backup'
    | 'audit'
    | 'api-tokens';

const EMPTY_MESSAGE_TEMPLATES: MessageTemplatesDocument = {
    revision: 0,
    groups: [],
    templates: [],
};

const EMPTY_DOCUMENT_SETTINGS: DocumentSettings = defaultDocumentSettings();

const EMPTY_SERVICE_CALENDAR: ServiceCalendar = {
    enabled: false,
    timezone: 'Asia/Jakarta',
    weekdays: [1, 2, 3, 4, 5],
    opens: '08:00',
    closes: '17:00',
    holidays: [],
};

const EMPTY_SAMPLE_DATA: SampleDataStatus = {
    exists: false,
    items_count: 0,
    published_pages_count: 0,
    links_count: 0,
    datasets_count: 0,
    option_lists_count: 0,
    library_assets_count: 0,
    document_templates_count: 0,
    submissions_count: 0,
    project_name: null,
    generated_at: null,
};

const EMPTY_EMAIL_SETTINGS: EmailSettings = {
    mailer: 'log',
    from_address: 'hello@example.com',
    from_name: 'Nuralink',
    queue_connection: 'database',
};

const EMPTY_NOTIFICATION_SETTINGS: NotificationSettings = {
    officer_notifications_enabled: false,
    respondent_receipt_enabled: false,
    review_notifications_enabled: false,
    officer_recipients: '',
    telegram_enabled: false,
    telegram_chat_id: '',
    telegram_message_thread_id: null,
    telegram_bot_token_set: false,
    whatsapp_enabled: false,
    whatsapp_gateway_url: '',
    whatsapp_target: '',
    whatsapp_api_key_set: false,
};

const EMPTY_SYSTEM_HEALTH: SystemHealth = {
    status: 'degraded',
    observed_at: '',
    version: '',
    uptime_seconds: 0,
    components: [],
    queues: {
        email_pending: 0,
        email_failed: 0,
        jobs_pending: 0,
        jobs_failed: 0,
    },
    maintenance: {
        blocked: false,
        status: 'off',
        message: null,
    },
};

const EMPTY_MAINTENANCE: MaintenanceSnapshot = {
    workspace: {
        scope: 'workspace',
        status: 'off',
        active: false,
        message: '',
        revision: 0,
        updated_at: null,
        updated_by: null,
    },
    server: {
        scope: 'server',
        status: 'off',
        active: false,
        message: '',
        revision: 0,
        updated_at: null,
        updated_by: null,
    },
    can_manage_workspace: false,
    can_manage_server: false,
};

function settingsTabFromProp(tab: string | undefined): SettingsTab {
    if (tab === 'documents' || tab === 'document-studio') {
        return 'documents';
    }

    if (tab === 'templates') {
        return 'templates';
    }

    if (tab === 'security') {
        return 'security';
    }

    if (tab === 'sample-data' || tab === 'sample_data') {
        return 'sample-data';
    }

    if (tab === 'email') {
        return 'email';
    }

    if (tab === 'health') {
        return 'health';
    }

    if (tab === 'maintenance') {
        return 'maintenance';
    }

    if (tab === 'backup') {
        return 'backup';
    }

    if (tab === 'audit') {
        return 'audit';
    }

    if (tab === 'api-tokens' || tab === 'api_tokens') {
        return 'api-tokens';
    }

    return tab === 'features' ? 'features' : 'general';
}

const selectClasses = 'select-field h-11';

const tabClasses = 'segmented-item';

function formatUpdatedAt(value: string, timezone: string): string {
    try {
        return formatDate(value, timezone || 'Asia/Jakarta') || '—';
    } catch {
        return formatDate(value) || '—';
    }
}

function firstErrorMessage(errors: Record<string, string>): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');

    return message ?? 'Gagal memperbarui fitur. Silakan coba lagi.';
}

export default function Settings({
    settings,
    features,
    roles,
    abilities,
    tab,
    message_templates,
    document_settings,
    sample_data,
    email_settings,
    email_outbox,
    service_calendar,
    notification_settings,
    system_health,
    maintenance,
    audit_events,
    api_tokens,
}: SettingsIndexProps) {
    const page = usePage<SharedPageProps>();
    const [activeTab, setActiveTab] = useState<SettingsTab>(() => settingsTabFromProp(tab));

    useEffect(() => {
        setActiveTab(settingsTabFromProp(tab));
    }, [tab]);

    const googleOAuthConfigured =
        settings.google_oauth_client_id.trim() !== '' &&
        settings.google_oauth_client_secret_set &&
        settings.google_oauth_redirect_uri.trim() !== '';

    const updatedAt = formatUpdatedAt(settings.updated_at, settings.timezone);
    const sampleData = sample_data ?? EMPTY_SAMPLE_DATA;
    const emailSettings = email_settings ?? EMPTY_EMAIL_SETTINGS;
    const emailOutbox: EmailOutboxItem[] = email_outbox ?? [];
    const serviceCalendar = service_calendar ?? EMPTY_SERVICE_CALENDAR;
    const notificationSettings = notification_settings ?? EMPTY_NOTIFICATION_SETTINGS;
    const systemHealth = system_health ?? EMPTY_SYSTEM_HEALTH;
    const maintenanceState = maintenance ?? EMPTY_MAINTENANCE;
    const currentRole = page.props.auth?.user?.role_id ?? '';
    const canManageSampleData = abilities.update_settings && (currentRole === 'super_admin' || currentRole === 'admin');
    const canManageEmail = abilities.update_settings && (currentRole === 'super_admin' || currentRole === 'admin');

    return (
        <>
            <Head title="Settings · Nuralink" />

            <WorkspaceLayout
                title="Settings"
                description="Kelola identitas workspace, zona waktu, role default, modul fitur yang aktif, template pesan, pengaturan dokumen, keamanan akun, data contoh, email, kesehatan sistem, mode maintenance, backup dan pemulihan workspace, log audit, dan token API."
            >
                <section
                    aria-label="Informasi workspace"
                    className="flex flex-wrap items-center gap-x-6 gap-y-2 card-surface px-5 py-3.5 text-[13px]"
                >
                    <div className="flex items-center gap-2">
                        <span className="font-semibold text-muted">Workspace</span>
                        <span className="font-medium text-ink">{settings.name}</span>
                    </div>
                    <div className="flex items-center gap-2">
                        <span className="font-semibold text-muted">Slug</span>
                        <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink">
                            {settings.slug || '—'}
                        </code>
                    </div>
                    <div className="flex items-center gap-2 sm:ml-auto">
                        <span className="font-semibold text-muted">Diperbarui</span>
                        <time dateTime={settings.updated_at} title={settings.updated_at} className="text-ink/80">
                            {updatedAt}
                        </time>
                    </div>
                </section>

                <div role="tablist" aria-label="Tab pengaturan" className="segmented">
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-general"
                        aria-selected={activeTab === 'general'}
                        aria-controls="settings-panel-general"
                        onClick={() => setActiveTab('general')}
                        className={`${tabClasses} ${
                            activeTab === 'general' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        General
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-features"
                        aria-selected={activeTab === 'features'}
                        aria-controls="settings-panel-features"
                        onClick={() => setActiveTab('features')}
                        className={`${tabClasses} ${
                            activeTab === 'features' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Features
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-templates"
                        aria-selected={activeTab === 'templates'}
                        aria-controls="settings-panel-templates"
                        onClick={() => setActiveTab('templates')}
                        className={`${tabClasses} ${
                            activeTab === 'templates' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Templates
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-documents"
                        aria-selected={activeTab === 'documents'}
                        aria-controls="settings-panel-documents"
                        onClick={() => setActiveTab('documents')}
                        className={`${tabClasses} ${
                            activeTab === 'documents' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Documents
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-security"
                        aria-selected={activeTab === 'security'}
                        aria-controls="settings-panel-security"
                        onClick={() => setActiveTab('security')}
                        className={`${tabClasses} ${
                            activeTab === 'security' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Security
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-sample-data"
                        aria-selected={activeTab === 'sample-data'}
                        aria-controls="settings-panel-sample-data"
                        onClick={() => setActiveTab('sample-data')}
                        className={`${tabClasses} ${
                            activeTab === 'sample-data' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Data Sample
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-email"
                        aria-selected={activeTab === 'email'}
                        aria-controls="settings-panel-email"
                        onClick={() => setActiveTab('email')}
                        className={`${tabClasses} ${activeTab === 'email' ? 'segmented-item-active' : 'segmented-item-idle'}`}
                    >
                        Email
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-health"
                        aria-selected={activeTab === 'health'}
                        aria-controls="settings-panel-health"
                        onClick={() => setActiveTab('health')}
                        className={`${tabClasses} ${
                            activeTab === 'health' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Health
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-maintenance"
                        aria-selected={activeTab === 'maintenance'}
                        aria-controls="settings-panel-maintenance"
                        onClick={() => setActiveTab('maintenance')}
                        className={`${tabClasses} ${
                            activeTab === 'maintenance' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Maintenance
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-backup"
                        aria-selected={activeTab === 'backup'}
                        aria-controls="settings-panel-backup"
                        onClick={() => setActiveTab('backup')}
                        className={`${tabClasses} ${
                            activeTab === 'backup' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Backup
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-audit"
                        aria-selected={activeTab === 'audit'}
                        aria-controls="settings-panel-audit"
                        onClick={() => setActiveTab('audit')}
                        className={`${tabClasses} ${
                            activeTab === 'audit' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        Audit
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-api-tokens"
                        aria-selected={activeTab === 'api-tokens'}
                        aria-controls="settings-panel-api-tokens"
                        onClick={() => setActiveTab('api-tokens')}
                        className={`${tabClasses} ${
                            activeTab === 'api-tokens' ? 'segmented-item-active' : 'segmented-item-idle'
                        }`}
                    >
                        API Tokens
                    </button>
                </div>

                {activeTab === 'general' ? (
                    <div
                        id="settings-panel-general"
                        role="tabpanel"
                        aria-labelledby="settings-tab-general"
                        className="animate-fade-in flex flex-col gap-6"
                    >
                        <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
                            <GeneralTab settings={settings} roles={roles} canEdit={abilities.update_settings} />
                            <GoogleIntegrationCard settings={settings} configured={googleOAuthConfigured} />
                        </div>
                        <TicketSlaCalendar calendar={serviceCalendar} canEdit={abilities.update_settings} />
                    </div>
                ) : activeTab === 'features' ? (
                    <div
                        id="settings-panel-features"
                        role="tabpanel"
                        aria-labelledby="settings-tab-features"
                        className="animate-fade-in flex flex-col gap-4"
                    >
                        <FeaturesTab
                            features={features}
                            canUpdate={abilities.update_features}
                            googleOAuthConfigured={googleOAuthConfigured}
                        />
                    </div>
                ) : activeTab === 'templates' ? (
                    <div
                        id="settings-panel-templates"
                        role="tabpanel"
                        aria-labelledby="settings-tab-templates"
                        className="animate-fade-in"
                    >
                        <MessageTemplateSettings
                            document={message_templates ?? EMPTY_MESSAGE_TEMPLATES}
                            canEdit={abilities.update_settings}
                        />
                    </div>
                ) : activeTab === 'documents' ? (
                    <div
                        id="settings-panel-documents"
                        role="tabpanel"
                        aria-labelledby="settings-tab-documents"
                        className="animate-fade-in"
                    >
                        <DocumentSettingsPanel
                            settings={document_settings ?? EMPTY_DOCUMENT_SETTINGS}
                            canEdit={abilities.update_settings}
                        />
                    </div>
                ) : activeTab === 'security' ? (
                    <div
                        id="settings-panel-security"
                        role="tabpanel"
                        aria-labelledby="settings-tab-security"
                        className="animate-fade-in"
                    >
                        <SecuritySettings />
                    </div>
                ) : activeTab === 'sample-data' ? (
                    <div
                        id="settings-panel-sample-data"
                        role="tabpanel"
                        aria-labelledby="settings-tab-sample-data"
                        className="animate-fade-in"
                    >
                        <SampleDataSettings
                            status={sampleData}
                            canManage={canManageSampleData}
                            timezone={settings.timezone}
                        />
                    </div>
                ) : activeTab === 'email' ? (
                    <div
                        id="settings-panel-email"
                        role="tabpanel"
                        aria-labelledby="settings-tab-email"
                        className="animate-fade-in"
                    >
                        <EmailSettingsPanel
                            settings={emailSettings}
                            items={emailOutbox}
                            canManage={canManageEmail}
                            timezone={settings.timezone}
                            notificationSettings={notificationSettings}
                        />
                    </div>
                ) : activeTab === 'health' ? (
                    <div
                        id="settings-panel-health"
                        role="tabpanel"
                        aria-labelledby="settings-tab-health"
                        className="animate-fade-in"
                    >
                        <HealthSettingsPanel health={systemHealth} timezone={settings.timezone} />
                    </div>
                ) : activeTab === 'maintenance' ? (
                    <div
                        id="settings-panel-maintenance"
                        role="tabpanel"
                        aria-labelledby="settings-tab-maintenance"
                        className="animate-fade-in"
                    >
                        <MaintenanceSettingsPanel maintenance={maintenanceState} timezone={settings.timezone} />
                    </div>
                ) : activeTab === 'backup' ? (
                    <div
                        id="settings-panel-backup"
                        role="tabpanel"
                        aria-labelledby="settings-tab-backup"
                        className="animate-fade-in"
                    >
                        <BackupSettingsPanel canManage={currentRole === 'super_admin'} timezone={settings.timezone} />
                    </div>
                ) : activeTab === 'audit' ? (
                    <div
                        id="settings-panel-audit"
                        role="tabpanel"
                        aria-labelledby="settings-tab-audit"
                        className="animate-fade-in"
                    >
                        <AuditLogPanel events={audit_events ?? []} />
                    </div>
                ) : (
                    <div
                        id="settings-panel-api-tokens"
                        role="tabpanel"
                        aria-labelledby="settings-tab-api-tokens"
                        className="animate-fade-in"
                    >
                        <ApiTokensPanel tokens={api_tokens ?? []} canEdit={abilities.update_settings} />
                    </div>
                )}
            </WorkspaceLayout>
        </>
    );
}

function GeneralTab({
    settings,
    roles,
    canEdit,
}: {
    settings: SettingsIndexProps['settings'];
    roles: SettingsIndexProps['roles'];
    canEdit: boolean;
}) {
    const form = useForm<SettingsFormValues>({
        name: settings.name,
        timezone: settings.timezone,
        default_role_id: settings.default_role_id ?? '',
    });

    const [clientErrors, setClientErrors] = useState<SettingsFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [form.data.name, form.data.timezone, form.data.default_role_id]);

    const errors: SettingsFormErrors = { ...clientErrors, ...form.errors };
    const roleKnown = roles.some((role) => role.id === form.data.default_role_id);

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!canEdit) {
            return;
        }

        const nextErrors = validateSettingsForm(form.data);
        setClientErrors(nextErrors);

        if (Object.values(nextErrors).some(Boolean)) {
            return;
        }

        form.transform((data) => ({
            name: data.name.trim(),
            timezone: data.timezone.trim(),
            default_role_id: data.default_role_id,
        }));
        form.patch('/settings', {
            preserveScroll: true,
            onSuccess: () => {
                form.clearErrors();
                setClientErrors({});
            },
        });
    }

    return (
        <section aria-label="Pengaturan umum" className="card-surface p-5 sm:p-6">
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Umum
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Perubahan berlaku untuk seluruh anggota workspace ini.
                </p>
            </div>

            {!canEdit ? (
                <p className="mb-4 surface-inset px-4 py-3 text-xs leading-relaxed text-muted">
                    Perubahan pengaturan membutuhkan izin <span className="font-mono">settings</span>, jadi formulir ini
                    hanya dapat dilihat.
                </p>
            ) : null}

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                <TextField
                    id="settings-name"
                    label="Nama workspace"
                    placeholder="Contoh: Nuralink"
                    value={form.data.name}
                    onChange={(event) => form.setData('name', event.target.value)}
                    error={errors.name}
                    maxLength={255}
                    required
                    disabled={!canEdit}
                    autoComplete="off"
                />

                <div className="flex flex-col gap-1.5">
                    <TextField
                        id="settings-timezone"
                        label="Timezone"
                        placeholder="Asia/Jakarta"
                        value={form.data.timezone}
                        onChange={(event) => form.setData('timezone', event.target.value)}
                        error={errors.timezone}
                        hint="Gunakan zona waktu IANA, contoh: Asia/Jakarta, Asia/Makassar, atau UTC."
                        maxLength={64}
                        required
                        disabled={!canEdit}
                        list="workspace-timezones"
                        autoComplete="off"
                        spellCheck={false}
                        className="font-mono"
                    />
                    <datalist id="workspace-timezones">
                        {WORKSPACE_TIMEZONES.map((timezone) => (
                            <option key={timezone} value={timezone} />
                        ))}
                    </datalist>
                </div>

                {roles.length > 0 ? (
                    <FieldShell id="settings-default-role" label="Default role" error={errors.default_role_id}>
                        <select
                            id="settings-default-role"
                            value={form.data.default_role_id}
                            onChange={(event) => form.setData('default_role_id', event.target.value)}
                            aria-invalid={errors.default_role_id ? true : undefined}
                            aria-describedby={errors.default_role_id ? 'settings-default-role-error' : undefined}
                            className={selectClasses}
                            disabled={!canEdit}
                        >
                            <option value="">Pilih role…</option>
                            {form.data.default_role_id && !roleKnown ? (
                                <option value={form.data.default_role_id}>
                                    {form.data.default_role_id} (tidak ditemukan)
                                </option>
                            ) : null}
                            {roles.map((role) => (
                                <option key={role.id} value={role.id}>
                                    {role.name} ({role.is_builtin ? 'Bawaan' : 'Kustom'})
                                </option>
                            ))}
                        </select>
                    </FieldShell>
                ) : (
                    <TextField
                        id="settings-default-role"
                        label="Default role"
                        placeholder="—"
                        value={form.data.default_role_id}
                        readOnly
                        disabled
                        error={errors.default_role_id}
                        hint="Daftar role membutuhkan izin users."
                        autoComplete="off"
                    />
                )}

                {canEdit ? (
                    <div className="flex items-center gap-2 pt-1">
                        <Button type="submit" disabled={form.processing}>
                            {form.processing ? 'Menyimpan…' : 'Simpan pengaturan'}
                        </Button>
                    </div>
                ) : null}
            </form>
        </section>
    );
}

function GoogleIntegrationCard({
    settings,
    configured,
}: {
    settings: SettingsIndexProps['settings'];
    configured: boolean;
}) {
    const page = usePage<SharedPageProps>();
    const isSuperAdmin = page.props.auth?.user?.role_id === 'super_admin';

    const [origin, setOrigin] = useState('');
    const [allowedDomain, setAllowedDomain] = useState(settings.google_auth_allowed_domain);
    const [clientId, setClientId] = useState(settings.google_oauth_client_id);
    const [clientSecret, setClientSecret] = useState('');
    const [redirectUri, setRedirectUri] = useState(settings.google_oauth_redirect_uri);
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string>>({});

    useEffect(() => {
        setOrigin(window.location.origin);
    }, []);

    useEffect(() => {
        setAllowedDomain(settings.google_auth_allowed_domain);
        setClientId(settings.google_oauth_client_id);
        setClientSecret('');
        setRedirectUri(settings.google_oauth_redirect_uri);
        setErrors({});
    }, [
        settings.google_auth_allowed_domain,
        settings.google_oauth_client_id,
        settings.google_oauth_client_secret_set,
        settings.google_oauth_redirect_uri,
        settings.updated_at,
    ]);

    const savedEffectiveDomain = settings.google_auth_allowed_domain.trim() || 'ui.ac.id';
    const editedEffectiveDomain = allowedDomain.trim() || 'ui.ac.id';
    const callbackPlaceholder = `${origin}/auth/google/callback`;

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!isSuperAdmin || processing) {
            return;
        }

        const secret = clientSecret.trim();
        const payload: Record<string, string> = {
            google_auth_allowed_domain: allowedDomain.trim(),
            google_oauth_client_id: clientId.trim(),
            google_oauth_redirect_uri: redirectUri.trim(),
        };

        if (secret !== '') {
            payload.google_oauth_client_secret = secret;
        }

        router.patch('/settings', payload, {
            preserveScroll: true,
            onStart: () => {
                setProcessing(true);
                setErrors({});
            },
            onFinish: () => setProcessing(false),
            onSuccess: () => {
                setClientSecret('');
                setErrors({});
            },
            onError: (nextErrors) => {
                setErrors(nextErrors as Record<string, string>);
            },
        });
    }

    return (
        <aside aria-label="Integrasi Google" className="card-surface p-5 sm:p-6 lg:sticky lg:top-24">
            <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Integrasi Google
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Konfigurasi OAuth workspace untuk login Google.
                    </p>
                </div>
                <Badge tone={configured ? 'success' : 'warning'}>
                    {configured ? 'Terkonfigurasi' : 'Belum dikonfigurasi'}
                </Badge>
            </div>

            {isSuperAdmin ? (
                <form
                    onSubmit={handleSubmit}
                    noValidate
                    className="mt-4 flex flex-col gap-4 border-t border-black/8 pt-4"
                >
                    <TextField
                        id="settings-google-allowed-domain"
                        label="Allowed domain"
                        placeholder="ui.ac.id"
                        value={allowedDomain}
                        onChange={(event) => setAllowedDomain(event.target.value)}
                        error={errors.google_auth_allowed_domain}
                        hint="Kosong = default ui.ac.id; pisahkan beberapa domain dengan koma; * untuk semua domain"
                        disabled={processing}
                        autoComplete="off"
                        spellCheck={false}
                        className="font-mono"
                    />

                    <TextField
                        id="settings-google-client-id"
                        label="Client ID"
                        placeholder="xxxx.apps.googleusercontent.com"
                        value={clientId}
                        onChange={(event) => setClientId(event.target.value)}
                        error={errors.google_oauth_client_id}
                        disabled={processing}
                        autoComplete="off"
                        spellCheck={false}
                        className="font-mono"
                    />

                    <TextField
                        id="settings-google-client-secret"
                        label="Client secret"
                        type="password"
                        placeholder={
                            settings.google_oauth_client_secret_set
                                ? 'Tersimpan — kosongkan untuk mempertahankan'
                                : 'Belum diisi'
                        }
                        value={clientSecret}
                        onChange={(event) => setClientSecret(event.target.value)}
                        error={errors.google_oauth_client_secret}
                        disabled={processing}
                        autoComplete="new-password"
                    />

                    <TextField
                        id="settings-google-redirect-uri"
                        label="Redirect URI"
                        placeholder={callbackPlaceholder}
                        value={redirectUri}
                        onChange={(event) => setRedirectUri(event.target.value)}
                        error={errors.google_oauth_redirect_uri}
                        hint="Harus berakhiran /auth/google/callback dan cocok dengan APP_URL"
                        disabled={processing}
                        autoComplete="off"
                        spellCheck={false}
                        className="font-mono"
                    />

                    <p className="text-xs leading-relaxed text-muted">
                        Allowed domain efektif:{' '}
                        <span className="font-mono break-all text-ink/85">{editedEffectiveDomain}</span>
                    </p>

                    <div className="flex items-center gap-2 pt-1">
                        <Button type="submit" disabled={processing}>
                            {processing ? 'Menyimpan…' : 'Simpan konfigurasi Google'}
                        </Button>
                    </div>
                </form>
            ) : (
                <>
                    <dl className="mt-4 flex flex-col gap-3 border-t border-black/8 pt-4">
                        <div className="flex flex-col gap-0.5">
                            <dt className="text-xs font-medium text-muted">Client ID</dt>
                            <dd className="font-mono text-xs break-all text-ink/85">
                                {settings.google_oauth_client_id.trim() || '—'}
                            </dd>
                        </div>
                        <div className="flex flex-col gap-0.5">
                            <dt className="text-xs font-medium text-muted">Client secret</dt>
                            <dd className="font-mono text-xs break-all text-ink/85">
                                {settings.google_oauth_client_secret_set ? 'Tersimpan' : 'Belum diisi'}
                            </dd>
                        </div>
                        <div className="flex flex-col gap-0.5">
                            <dt className="text-xs font-medium text-muted">Redirect URI</dt>
                            <dd className="font-mono text-xs break-all text-ink/85">
                                {settings.google_oauth_redirect_uri.trim() || '—'}
                            </dd>
                        </div>
                        <div className="flex flex-col gap-0.5">
                            <dt className="text-xs font-medium text-muted">Allowed domain</dt>
                            <dd className="font-mono text-xs break-all text-ink/85">{savedEffectiveDomain}</dd>
                        </div>
                    </dl>

                    <p className="mt-4 surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                        Hanya Super Admin yang dapat mengubah konfigurasi OAuth Google.
                    </p>
                </>
            )}
        </aside>
    );
}

function FeaturesTab({
    features,
    canUpdate,
    googleOAuthConfigured,
}: {
    features: FeatureFlag[];
    canUpdate: boolean;
    googleOAuthConfigured: boolean;
}) {
    const [busyKey, setBusyKey] = useState<string | null>(null);
    const [featureErrors, setFeatureErrors] = useState<Record<string, string>>({});

    const visibleFeatures = features.filter((feature) => feature.key !== 'planner');

    function toggleFeature(feature: FeatureFlag) {
        if (!canUpdate || busyKey !== null) {
            return;
        }

        const next = !feature.enabled;

        if (feature.key === 'googleSignIn' && !googleOAuthConfigured && next) {
            return;
        }

        setFeatureErrors((previous) => {
            if (!(feature.key in previous)) {
                return previous;
            }

            const nextErrors = { ...previous };
            delete nextErrors[feature.key];

            return nextErrors;
        });

        router.patch(
            `/settings/features/${feature.key}`,
            { enabled: next },
            {
                preserveScroll: true,
                onStart: () => setBusyKey(feature.key),
                onFinish: () => setBusyKey((current) => (current === feature.key ? null : current)),
                onError: (errors) => {
                    setFeatureErrors((previous) => ({
                        ...previous,
                        [feature.key]: firstErrorMessage(errors),
                    }));
                },
            },
        );
    }

    return (
        <>
            {!canUpdate ? (
                <p className="surface-inset px-4 py-3 text-xs leading-relaxed text-muted">
                    Hanya Super Admin dengan izin <span className="font-mono">features</span> yang dapat mengubah fitur.
                </p>
            ) : null}

            {visibleFeatures.length === 0 ? (
                <EmptyState
                    title="Belum ada fitur"
                    description="Fitur workspace yang dapat diatur akan tampil di sini."
                />
            ) : (
                <div className="flex flex-col gap-3">
                    {visibleFeatures.map((feature) => {
                        const isGoogleSignIn = feature.key === 'googleSignIn';
                        const googleIncomplete = isGoogleSignIn && !googleOAuthConfigured;
                        const googleEnableBlocked = googleIncomplete && !feature.enabled;
                        const busy = busyKey === feature.key;
                        const toggleDisabled = !canUpdate || busyKey !== null || googleEnableBlocked;
                        const error = featureErrors[feature.key];

                        return (
                            <article key={feature.key} className="card-surface p-5 sm:p-6">
                                <div className="flex items-start justify-between gap-4">
                                    <div className="flex min-w-0 flex-1 flex-col gap-2">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                                {feature.label}
                                            </h3>
                                            <code className="font-mono text-[11px] text-muted">{feature.key}</code>
                                            {feature.experimental ? <Badge tone="warning">Experimental</Badge> : null}
                                            {feature.super_admin_only ? <Badge tone="info">Super admin</Badge> : null}
                                        </div>
                                        <p className="text-sm leading-relaxed text-ink/75">{feature.description}</p>
                                        {googleIncomplete ? (
                                            <p className="alert alert-warning" role="note">
                                                Konfigurasi OAuth Google workspace belum lengkap
                                            </p>
                                        ) : null}
                                        {error ? (
                                            <p role="alert" className="text-xs font-medium text-rose-700">
                                                {error}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div className="flex shrink-0 items-center gap-2 pt-0.5">
                                        <span
                                            className="text-xs whitespace-nowrap text-muted"
                                            role={busy ? 'status' : undefined}
                                        >
                                            {busy ? 'Menyimpan…' : feature.enabled ? 'Aktif' : 'Nonaktif'}
                                        </span>
                                        <button
                                            type="button"
                                            role="switch"
                                            aria-checked={feature.enabled}
                                            aria-label={`${feature.enabled ? 'Nonaktifkan' : 'Aktifkan'} fitur ${feature.label}`}
                                            disabled={toggleDisabled}
                                            onClick={() => toggleFeature(feature)}
                                            className={`relative inline-flex h-7 w-12 shrink-0 items-center rounded-full border transition-colors duration-150 before:absolute before:-inset-2 before:content-[''] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-50 ${
                                                feature.enabled
                                                    ? 'border-transparent bg-primary'
                                                    : 'border-[var(--border)] bg-[var(--surface-2)]'
                                            }`}
                                        >
                                            <span
                                                aria-hidden="true"
                                                className={`inline-block h-5 w-5 rounded-full border border-[var(--border)] shadow-sm transition-transform duration-150 ease-[var(--ease)] ${
                                                    feature.enabled
                                                        ? 'translate-x-[26px] bg-[var(--primary-contrast)]'
                                                        : 'translate-x-0.5 bg-[var(--surface)]'
                                                }`}
                                            />
                                        </button>
                                    </div>
                                </div>
                            </article>
                        );
                    })}
                </div>
            )}
        </>
    );
}

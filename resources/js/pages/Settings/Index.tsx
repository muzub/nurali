import { Head, router, useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import ApiTokensPanel from '../../components/settings/ApiTokensPanel';
import AuditLogPanel from '../../components/settings/AuditLogPanel';
import DocumentSettingsPanel from '../../components/settings/DocumentSettingsPanel';
import MessageTemplateSettings from '../../components/settings/MessageTemplateSettings';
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
import type { DocumentSettings, FeatureFlag, MessageTemplatesDocument, SettingsIndexProps } from '../../types';

type SettingsTab = 'general' | 'features' | 'templates' | 'documents' | 'audit' | 'api-tokens';

const EMPTY_MESSAGE_TEMPLATES: MessageTemplatesDocument = {
    revision: 0,
    groups: [],
    templates: [],
};

const EMPTY_DOCUMENT_SETTINGS: DocumentSettings = defaultDocumentSettings();

function settingsTabFromProp(tab: string | undefined): SettingsTab {
    if (tab === 'documents' || tab === 'document-studio') {
        return 'documents';
    }

    if (tab === 'templates') {
        return 'templates';
    }

    if (tab === 'audit') {
        return 'audit';
    }

    if (tab === 'api-tokens' || tab === 'api_tokens') {
        return 'api-tokens';
    }

    return tab === 'features' ? 'features' : 'general';
}

const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas';

const tabClasses =
    'inline-flex h-9 items-center justify-center rounded-lg border px-4 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus';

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
    audit_events,
    api_tokens,
}: SettingsIndexProps) {
    const [activeTab, setActiveTab] = useState<SettingsTab>(() => settingsTabFromProp(tab));

    useEffect(() => {
        setActiveTab(settingsTabFromProp(tab));
    }, [tab]);

    const googleOAuthConfigured =
        settings.google_oauth_client_secret_set &&
        settings.google_oauth_client_id.trim() !== '' &&
        settings.google_oauth_redirect_uri.trim() !== '';

    const updatedAt = formatUpdatedAt(settings.updated_at, settings.timezone);

    return (
        <>
            <Head title="Settings · Nuralink" />

            <WorkspaceLayout
                title="Settings"
                description="Kelola identitas workspace, zona waktu, role default, modul fitur yang aktif, template pesan, pengaturan dokumen, log audit, dan token API."
            >
                <section
                    aria-label="Informasi workspace"
                    className="flex flex-wrap items-center gap-x-6 gap-y-2 rounded-2xl border border-line bg-white px-5 py-3.5 text-xs shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
                >
                    <div className="flex items-center gap-2">
                        <span className="font-semibold text-muted">Workspace</span>
                        <span className="font-medium text-ink">{settings.name}</span>
                    </div>
                    <div className="flex items-center gap-2">
                        <span className="font-semibold text-muted">Slug</span>
                        <code className="rounded-md bg-canvas px-1.5 py-0.5 font-mono text-[11px] text-ink">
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

                <div role="tablist" aria-label="Tab pengaturan" className="flex flex-wrap items-center gap-2">
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-general"
                        aria-selected={activeTab === 'general'}
                        aria-controls="settings-panel-general"
                        onClick={() => setActiveTab('general')}
                        className={`${tabClasses} ${
                            activeTab === 'general'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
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
                            activeTab === 'features'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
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
                            activeTab === 'templates'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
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
                            activeTab === 'documents'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
                        }`}
                    >
                        Documents
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="settings-tab-audit"
                        aria-selected={activeTab === 'audit'}
                        aria-controls="settings-panel-audit"
                        onClick={() => setActiveTab('audit')}
                        className={`${tabClasses} ${
                            activeTab === 'audit'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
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
                            activeTab === 'api-tokens'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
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
                        className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_340px]"
                    >
                        <GeneralTab settings={settings} roles={roles} canEdit={abilities.update_settings} />
                        <GoogleIntegrationCard settings={settings} configured={googleOAuthConfigured} />
                    </div>
                ) : activeTab === 'features' ? (
                    <div
                        id="settings-panel-features"
                        role="tabpanel"
                        aria-labelledby="settings-tab-features"
                        className="flex flex-col gap-4"
                    >
                        <FeaturesTab
                            features={features}
                            canUpdate={abilities.update_features}
                            googleOAuthConfigured={googleOAuthConfigured}
                        />
                    </div>
                ) : activeTab === 'templates' ? (
                    <div id="settings-panel-templates" role="tabpanel" aria-labelledby="settings-tab-templates">
                        <MessageTemplateSettings
                            document={message_templates ?? EMPTY_MESSAGE_TEMPLATES}
                            canEdit={abilities.update_settings}
                        />
                    </div>
                ) : activeTab === 'documents' ? (
                    <div id="settings-panel-documents" role="tabpanel" aria-labelledby="settings-tab-documents">
                        <DocumentSettingsPanel
                            settings={document_settings ?? EMPTY_DOCUMENT_SETTINGS}
                            canEdit={abilities.update_settings}
                        />
                    </div>
                ) : activeTab === 'audit' ? (
                    <div id="settings-panel-audit" role="tabpanel" aria-labelledby="settings-tab-audit">
                        <AuditLogPanel events={audit_events ?? []} />
                    </div>
                ) : (
                    <div id="settings-panel-api-tokens" role="tabpanel" aria-labelledby="settings-tab-api-tokens">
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
        <section
            aria-label="Pengaturan umum"
            className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
        >
            <div className="mb-4">
                <h2 className="font-display text-base font-bold text-ink">Umum</h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Perubahan berlaku untuk seluruh anggota workspace ini.
                </p>
            </div>

            {!canEdit ? (
                <p className="mb-4 rounded-xl border border-line bg-white/70 px-4 py-3 text-xs leading-relaxed text-muted">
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
    const clientId = settings.google_oauth_client_id.trim() || '—';
    const redirectUri = settings.google_oauth_redirect_uri.trim() || '—';
    const allowedDomain = settings.google_auth_allowed_domain.trim() || '—';

    return (
        <aside
            aria-label="Integrasi Google"
            className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] lg:sticky lg:top-24"
        >
            <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-base font-bold text-ink">Integrasi Google</h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Status konfigurasi OAuth workspace untuk login Google.
                    </p>
                </div>
                <Badge tone={configured ? 'success' : 'warning'}>
                    {configured ? 'Terkonfigurasi' : 'Belum dikonfigurasi'}
                </Badge>
            </div>

            <dl className="mt-4 flex flex-col gap-3 border-t border-line/70 pt-4">
                <div className="flex flex-col gap-0.5">
                    <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">Client ID</dt>
                    <dd className="font-mono text-xs break-all text-ink/85">{clientId}</dd>
                </div>
                <div className="flex flex-col gap-0.5">
                    <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">Redirect URI</dt>
                    <dd className="font-mono text-xs break-all text-ink/85">{redirectUri}</dd>
                </div>
                <div className="flex flex-col gap-0.5">
                    <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">Allowed domain</dt>
                    <dd className="font-mono text-xs break-all text-ink/85">{allowedDomain}</dd>
                </div>
            </dl>

            <p className="mt-4 rounded-xl border border-line bg-canvas px-3 py-2.5 text-xs leading-relaxed text-muted">
                Konfigurasi OAuth Google dikelola pada fase berikutnya.
            </p>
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
                <p className="rounded-xl border border-line bg-white/70 px-4 py-3 text-xs leading-relaxed text-muted">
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
                            <article
                                key={feature.key}
                                className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
                            >
                                <div className="flex items-start justify-between gap-4">
                                    <div className="flex min-w-0 flex-1 flex-col gap-2">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <h3 className="font-display text-base font-bold text-ink">
                                                {feature.label}
                                            </h3>
                                            <code className="font-mono text-[11px] text-muted">{feature.key}</code>
                                            {feature.experimental ? <Badge tone="warning">Experimental</Badge> : null}
                                            {feature.super_admin_only ? <Badge tone="info">Super admin</Badge> : null}
                                        </div>
                                        <p className="text-sm leading-relaxed text-ink/75">{feature.description}</p>
                                        {googleIncomplete ? (
                                            <p
                                                className="rounded-xl border border-amber-200 bg-amber-50 px-3 py-2 text-xs leading-relaxed text-amber-900"
                                                role="note"
                                            >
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
                                            className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-50 ${
                                                feature.enabled ? 'border-primary bg-primary' : 'border-line bg-line/80'
                                            }`}
                                        >
                                            <span
                                                aria-hidden="true"
                                                className={`inline-block h-4 w-4 rounded-full bg-white shadow-sm transition-transform ${
                                                    feature.enabled ? 'translate-x-6' : 'translate-x-1'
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

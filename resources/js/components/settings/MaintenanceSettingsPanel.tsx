import { router } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import { formatDate } from '../../lib/format';
import type { MaintenanceSnapshot, MaintenanceState } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';

interface MaintenanceSettingsPanelProps {
    maintenance: MaintenanceSnapshot;
    timezone?: string;
}

type MaintenanceScope = 'workspace' | 'server';
type BadgeTone = 'neutral' | 'success' | 'info' | 'warning' | 'danger';
type BusyAction = 'enter' | 'exit';

interface MaintenanceErrors {
    message?: string;
    acknowledge_write_pause?: string;
    general?: string;
}

interface ScopeMeta {
    value: MaintenanceScope;
    label: string;
    description: string;
    readOnlyNote: string;
}

const FALLBACK_TIMEZONE = 'Asia/Jakarta';
const MESSAGE_MAX_CHARS = 240;
const MESSAGE_MAX_BYTES = 240;
const DEFAULT_MESSAGE_PLACEHOLDER = 'Scheduled maintenance. Please try again later.';
const FALLBACK_GENERAL_ERROR = 'Gagal memperbarui mode maintenance. Silakan coba lagi.';

const tabClasses = 'segmented-item';

const SCOPES: ScopeMeta[] = [
    {
        value: 'workspace',
        label: 'Workspace',
        description: 'Hanya berlaku untuk workspace ini.',
        readOnlyNote:
            'Hanya Admin atau Super Admin dengan izin pengaturan yang dapat mengaktifkan atau menonaktifkan maintenance workspace.',
    },
    {
        value: 'server',
        label: 'Server',
        description: 'Berlaku untuk semua workspace di server ini.',
        readOnlyNote: 'Hanya Super Admin yang dapat mengelola mode maintenance untuk scope Server.',
    },
];

function WrenchIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76Z" />
        </svg>
    );
}

function CheckIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 20 20"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <path d="m4.5 10.5 3.2 3.2 7.8-7.4" />
        </svg>
    );
}

function LockIcon({ className }: { className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            <rect x="5" y="10.5" width="14" height="9.5" rx="2.5" />
            <path d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7" />
        </svg>
    );
}

function isStateActive(state: MaintenanceState): boolean {
    return (
        state.active === true || (typeof state.status === 'string' && state.status.trim().toLowerCase() === 'active')
    );
}

function stateBadge(state: MaintenanceState): { label: string; tone: BadgeTone } {
    return isStateActive(state) ? { label: 'Aktif', tone: 'warning' } : { label: 'Nonaktif', tone: 'neutral' };
}

function overviewBadge(workspaceActive: boolean, serverActive: boolean): { label: string; tone: BadgeTone } {
    if (serverActive) {
        return { label: 'Server aktif', tone: 'danger' };
    }

    if (workspaceActive) {
        return { label: 'Workspace aktif', tone: 'warning' };
    }

    return { label: 'Nonaktif', tone: 'neutral' };
}

function safeRevision(value: number): number {
    return Number.isFinite(value) && value > 0 ? Math.floor(value) : 0;
}

function formatTimestamp(value: string | null | undefined, timezone?: string): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '—';
    }

    const format = (zone: string): string => {
        const dateLabel = formatDate(value, zone);

        if (!dateLabel) {
            return '';
        }

        const date = new Date(value);

        if (Number.isNaN(date.getTime())) {
            return '';
        }

        const time = new Intl.DateTimeFormat('en-GB', {
            hour: '2-digit',
            minute: '2-digit',
            hour12: false,
            timeZone: zone,
        }).format(date);

        return `${dateLabel} · ${time}`;
    };

    try {
        return format(timezone || FALLBACK_TIMEZONE) || '—';
    } catch {
        return format(FALLBACK_TIMEZONE) || '—';
    }
}

function hasControlCharacter(value: string): boolean {
    for (let index = 0; index < value.length; index += 1) {
        const code = value.charCodeAt(index);

        if (code < 0x20 || (code >= 0x7f && code <= 0x9f)) {
            return true;
        }
    }

    return false;
}

function validateMessage(raw: string): string | null {
    if (raw === '') {
        return null;
    }

    if (hasControlCharacter(raw)) {
        return 'Pesan publik tidak boleh mengandung baris baru atau karakter kontrol.';
    }

    if (raw.includes('<') || raw.includes('>')) {
        return 'Pesan publik tidak boleh mengandung karakter < atau >.';
    }

    if (raw.length > MESSAGE_MAX_CHARS) {
        return 'Pesan publik maksimal 240 karakter.';
    }

    if (new TextEncoder().encode(raw).length > MESSAGE_MAX_BYTES) {
        return 'Pesan publik terlalu panjang (maksimal 240 byte).';
    }

    return null;
}

function removeError(errors: MaintenanceErrors, key: keyof MaintenanceErrors): MaintenanceErrors {
    if (!(key in errors)) {
        return errors;
    }

    const next = { ...errors };
    delete next[key];

    return next;
}

function normalizeErrors(raw: Record<string, string | undefined>): MaintenanceErrors {
    const next: MaintenanceErrors = {};

    if (typeof raw.message === 'string' && raw.message.trim() !== '') {
        next.message = raw.message;
    }

    if (typeof raw.acknowledge_write_pause === 'string' && raw.acknowledge_write_pause.trim() !== '') {
        next.acknowledge_write_pause = raw.acknowledge_write_pause;
    }

    if (typeof raw.general === 'string' && raw.general.trim() !== '') {
        next.general = raw.general;
    }

    if (!next.general) {
        const known = new Set(['message', 'acknowledge_write_pause', 'general']);
        const fallback = Object.entries(raw).find(
            ([key, value]) => !known.has(key) && typeof value === 'string' && value.trim() !== '',
        );

        if (fallback) {
            next.general = fallback[1];
        }
    }

    if (!next.general && !next.message && !next.acknowledge_write_pause) {
        next.general = FALLBACK_GENERAL_ERROR;
    }

    return next;
}

function GeneralError({ message }: { message: string }) {
    return (
        <p
            role="alert"
            className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
        >
            {message}
        </p>
    );
}

export default function MaintenanceSettingsPanel({ maintenance, timezone }: MaintenanceSettingsPanelProps) {
    const [selectedScope, setSelectedScope] = useState<MaintenanceScope>('workspace');
    const [message, setMessage] = useState('');
    const [acknowledged, setAcknowledged] = useState(false);
    const [busy, setBusy] = useState<BusyAction | null>(null);
    const [errors, setErrors] = useState<MaintenanceErrors>({});

    const workspaceState = maintenance.workspace;
    const serverState = maintenance.server;
    const canManageWorkspace = maintenance.can_manage_workspace === true;
    const canManageServer = maintenance.can_manage_server === true;
    const workspaceActive = isStateActive(workspaceState);
    const serverActive = isStateActive(serverState);
    const summary = overviewBadge(workspaceActive, serverActive);

    const selectedState = selectedScope === 'server' ? serverState : workspaceState;
    const selectedActive = isStateActive(selectedState);
    const canManageSelected = selectedScope === 'server' ? canManageServer : canManageWorkspace;
    const selectedMeta = SCOPES.find((scope) => scope.value === selectedScope) ?? SCOPES[0];
    const messageLength = message.length;

    useEffect(() => {
        if (selectedScope === 'server' && !canManageServer) {
            setSelectedScope('workspace');
            setMessage('');
            setAcknowledged(false);
            setErrors({});
        }
    }, [selectedScope, canManageServer]);

    useEffect(() => {
        setMessage('');
        setAcknowledged(false);
        setErrors((previous) => {
            if (!('message' in previous) && !('acknowledge_write_pause' in previous)) {
                return previous;
            }

            const next = { ...previous };
            delete next.message;
            delete next.acknowledge_write_pause;

            return next;
        });
    }, [selectedScope, selectedActive]);

    function selectScope(scope: MaintenanceScope) {
        if (busy !== null || scope === selectedScope) {
            return;
        }

        if (scope === 'server' && !canManageServer) {
            return;
        }

        setSelectedScope(scope);
        setMessage('');
        setAcknowledged(false);
        setErrors({});
    }

    function handleMessageChange(value: string) {
        setMessage(value);
        setErrors((previous) => removeError(previous, 'message'));
    }

    function handleAcknowledgedChange(checked: boolean) {
        setAcknowledged(checked);
        setErrors((previous) => removeError(previous, 'acknowledge_write_pause'));
    }

    function handleEnter(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (busy !== null || !canManageSelected || selectedActive) {
            return;
        }

        const trimmed = message.trim();
        const nextErrors: MaintenanceErrors = {};
        const messageError = validateMessage(trimmed);

        if (messageError) {
            nextErrors.message = messageError;
        }

        if (!acknowledged) {
            nextErrors.acknowledge_write_pause = 'Centang pernyataan ini untuk melanjutkan.';
        }

        if (nextErrors.message || nextErrors.acknowledge_write_pause) {
            setErrors(nextErrors);
            return;
        }

        setErrors({});
        router.post(
            '/settings/maintenance/enter',
            {
                scope: selectedScope,
                message: trimmed,
                acknowledge_write_pause: true,
                expected_revision: selectedState.revision,
            },
            {
                preserveScroll: true,
                onStart: () => setBusy('enter'),
                onFinish: () => setBusy(null),
                onSuccess: () => {
                    setMessage('');
                    setAcknowledged(false);
                    setErrors({});
                },
                onError: (raw) => {
                    setErrors(normalizeErrors(raw));
                },
            },
        );
    }

    function handleExit() {
        if (busy !== null || !canManageSelected || !selectedActive) {
            return;
        }

        setErrors({});
        router.post(
            '/settings/maintenance/exit',
            {
                scope: selectedScope,
                expected_revision: selectedState.revision,
            },
            {
                preserveScroll: true,
                onStart: () => setBusy('exit'),
                onFinish: () => setBusy(null),
                onSuccess: () => {
                    setErrors({});
                },
                onError: (raw) => {
                    setErrors(normalizeErrors(raw));
                },
            },
        );
    }

    return (
        <div className="flex flex-col gap-6">
            <section aria-label="Tentang mode maintenance" className="card-surface relative overflow-hidden p-6">
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute -top-24 -right-16 h-56 w-56 rounded-full bg-primary/[0.07] blur-3xl"
                />

                <div className="relative flex flex-col gap-5">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div className="flex min-w-0 items-start gap-4">
                            <span
                                aria-hidden="true"
                                className="flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-gradient-to-b from-primary/10 to-primary/5 text-primary ring-1 ring-primary/10"
                            >
                                <WrenchIcon className="h-6 w-6" />
                            </span>
                            <div className="min-w-0">
                                <h2 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                    Mode maintenance
                                </h2>
                                <p className="mt-1.5 max-w-xl text-[15px] leading-relaxed text-muted">
                                    Jeda operasi tulis untuk pemeliharaan tanpa menutup akses baca. Operator tetap dapat
                                    menonaktifkan mode ini dari halaman ini.
                                </p>
                            </div>
                        </div>
                        <Badge tone={summary.tone}>{summary.label}</Badge>
                    </div>

                    <ul className="surface-inset relative flex flex-col gap-2.5 p-4 text-[13px] leading-relaxed text-muted">
                        <li className="flex items-start gap-2.5">
                            <CheckIcon className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                            <span>
                                Operasi tulis seperti <code className="font-mono text-xs text-ink/80">POST</code>,{' '}
                                <code className="font-mono text-xs text-ink/80">PUT</code>,{' '}
                                <code className="font-mono text-xs text-ink/80">PATCH</code>, dan{' '}
                                <code className="font-mono text-xs text-ink/80">DELETE</code> dijeda, sedangkan akses
                                baca (<code className="font-mono text-xs text-ink/80">GET</code>) tetap tersedia.
                            </span>
                        </li>
                        <li className="flex items-start gap-2.5">
                            <CheckIcon className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                            <span>
                                Halaman login dan endpoint maintenance tetap dapat diakses agar operator dapat
                                menonaktifkan mode ini kembali.
                            </span>
                        </li>
                        <li className="flex items-start gap-2.5">
                            <CheckIcon className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                            <span>
                                <span className="font-medium text-ink/80">Scope Workspace</span> hanya berlaku untuk
                                workspace ini, sedangkan <span className="font-medium text-ink/80">scope Server</span>{' '}
                                berlaku untuk semua workspace di server.
                            </span>
                        </li>
                    </ul>
                </div>
            </section>

            <section aria-label="Status maintenance per scope" className="flex flex-col gap-4">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Status per scope
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Kondisi maintenance terkini untuk workspace ini dan seluruh server.
                    </p>
                </div>

                <div className="grid gap-4 md:grid-cols-2">
                    <ScopeCard
                        scope="workspace"
                        state={workspaceState}
                        selected={selectedScope === 'workspace'}
                        timezone={timezone}
                    />
                    <ScopeCard
                        scope="server"
                        state={serverState}
                        selected={selectedScope === 'server'}
                        timezone={timezone}
                    />
                </div>
            </section>

            <section aria-label="Kelola mode maintenance" className="card-surface flex flex-col gap-5 p-6">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Kelola mode maintenance
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Pilih scope, lalu aktifkan atau nonaktifkan mode maintenance.
                    </p>
                </div>

                <div className="flex flex-col gap-2">
                    <span id="maintenance-scope-label" className="field-label">
                        Scope
                    </span>
                    <div role="group" aria-labelledby="maintenance-scope-label" className="segmented w-fit max-w-full">
                        {SCOPES.map((scope) => {
                            const isServer = scope.value === 'server';
                            const active = selectedScope === scope.value;
                            const disabled = busy !== null || (isServer && !canManageServer);

                            return (
                                <button
                                    key={scope.value}
                                    type="button"
                                    aria-pressed={active}
                                    disabled={disabled}
                                    onClick={() => selectScope(scope.value)}
                                    className={`${tabClasses} ${
                                        active ? 'segmented-item-active' : 'segmented-item-idle'
                                    } disabled:cursor-not-allowed disabled:opacity-50`}
                                >
                                    {scope.label}
                                </button>
                            );
                        })}
                    </div>
                    <p className="text-xs leading-relaxed text-muted">
                        {selectedMeta.description}
                        {!canManageServer ? ' Hanya Super Admin yang dapat mengelola scope Server.' : ''}
                    </p>
                </div>

                {!canManageSelected ? (
                    <div role="note" className="surface-inset flex items-start gap-3 p-4">
                        <span
                            aria-hidden="true"
                            className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-black/[0.05] text-muted"
                        >
                            <LockIcon className="h-4 w-4" />
                        </span>
                        <div className="min-w-0 text-[13px] leading-relaxed">
                            <p className="font-medium text-ink">Hanya baca</p>
                            <p className="mt-0.5 text-muted">{selectedMeta.readOnlyNote}</p>
                        </div>
                    </div>
                ) : selectedActive ? (
                    <div className="flex flex-col gap-4 border-t border-black/5 pt-5">
                        <div>
                            <h3 className="text-[15px] leading-snug font-semibold text-ink">
                                Nonaktifkan maintenance {selectedMeta.label.toLowerCase()}
                            </h3>
                            <p className="mt-1 max-w-2xl text-[13px] leading-relaxed text-muted">
                                {selectedScope === 'server'
                                    ? 'Menonaktifkan maintenance scope Server akan memulihkan operasi tulis untuk semua workspace di server ini.'
                                    : 'Menonaktifkan maintenance scope Workspace akan memulihkan operasi tulis untuk workspace ini.'}{' '}
                                Operasi tulis yang sempat tertunda dapat dikirim ulang setelah mode ini nonaktif.
                            </p>
                        </div>

                        {errors.general ? <GeneralError message={errors.general} /> : null}

                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                type="button"
                                variant="primary"
                                onClick={handleExit}
                                disabled={busy !== null}
                                aria-busy={busy === 'exit'}
                            >
                                {busy === 'exit' ? 'Menonaktifkan…' : 'Nonaktifkan maintenance'}
                            </Button>
                        </div>
                    </div>
                ) : (
                    <form
                        onSubmit={handleEnter}
                        noValidate
                        className="flex flex-col gap-4 border-t border-black/5 pt-5"
                    >
                        <div>
                            <h3 className="text-[15px] leading-snug font-semibold text-ink">
                                Aktifkan maintenance {selectedMeta.label.toLowerCase()}
                            </h3>
                            <p className="mt-1 max-w-2xl text-[13px] leading-relaxed text-muted">
                                {selectedScope === 'server'
                                    ? 'Mode maintenance scope Server akan menjeda operasi tulis untuk semua workspace di server ini. Akses baca tetap tersedia.'
                                    : 'Mode maintenance scope Workspace akan menjeda operasi tulis untuk workspace ini. Akses baca tetap tersedia.'}
                            </p>
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <div className="flex items-baseline justify-between gap-3">
                                <label htmlFor="maintenance-message" className="field-label">
                                    Pesan publik (opsional)
                                </label>
                                <span
                                    className={`text-[11px] tabular-nums ${
                                        messageLength > MESSAGE_MAX_CHARS ? 'font-semibold text-rose-700' : 'text-muted'
                                    }`}
                                >
                                    {messageLength}/{MESSAGE_MAX_CHARS}
                                </span>
                            </div>
                            <textarea
                                id="maintenance-message"
                                rows={3}
                                value={message}
                                onChange={(event) => handleMessageChange(event.target.value)}
                                placeholder={DEFAULT_MESSAGE_PLACEHOLDER}
                                maxLength={MESSAGE_MAX_CHARS}
                                disabled={busy !== null}
                                aria-invalid={errors.message ? true : undefined}
                                aria-describedby={
                                    errors.message ? 'maintenance-message-error' : 'maintenance-message-hint'
                                }
                                className="input-field min-h-[92px] py-2.5 leading-relaxed"
                            />
                            {errors.message ? (
                                <p
                                    id="maintenance-message-error"
                                    role="alert"
                                    className="text-[13px] leading-snug text-rose-700"
                                >
                                    {errors.message}
                                </p>
                            ) : (
                                <p id="maintenance-message-hint" className="text-[13px] leading-snug text-muted">
                                    Maksimal 240 karakter, tanpa baris baru dan tanpa karakter &lt; atau &gt;. Kosongkan
                                    untuk memakai pesan bawaan{' '}
                                    <span className="font-mono text-xs">{DEFAULT_MESSAGE_PLACEHOLDER}</span>.
                                </p>
                            )}
                        </div>

                        <div className="flex flex-col gap-1.5">
                            <label
                                htmlFor="maintenance-acknowledge"
                                className={`flex items-start gap-3 rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-3 text-[13px] leading-relaxed text-ink transition-colors ${
                                    busy !== null
                                        ? 'cursor-not-allowed opacity-60'
                                        : 'cursor-pointer hover:bg-black/[0.035]'
                                }`}
                            >
                                <input
                                    id="maintenance-acknowledge"
                                    type="checkbox"
                                    checked={acknowledged}
                                    onChange={(event) => handleAcknowledgedChange(event.target.checked)}
                                    disabled={busy !== null}
                                    aria-invalid={errors.acknowledge_write_pause ? true : undefined}
                                    aria-describedby={
                                        errors.acknowledge_write_pause ? 'maintenance-acknowledge-error' : undefined
                                    }
                                    className="mt-0.5 h-4 w-4 shrink-0 accent-amber-600 disabled:cursor-not-allowed"
                                />
                                <span>Saya mengerti operasi tulis akan dijeda selama maintenance</span>
                            </label>
                            {errors.acknowledge_write_pause ? (
                                <p
                                    id="maintenance-acknowledge-error"
                                    role="alert"
                                    className="text-[13px] leading-snug text-rose-700"
                                >
                                    {errors.acknowledge_write_pause}
                                </p>
                            ) : null}
                        </div>

                        {errors.general ? <GeneralError message={errors.general} /> : null}

                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                type="submit"
                                variant="danger"
                                disabled={busy !== null}
                                aria-busy={busy === 'enter'}
                            >
                                {busy === 'enter' ? 'Mengaktifkan…' : 'Aktifkan maintenance'}
                            </Button>
                        </div>
                    </form>
                )}
            </section>
        </div>
    );
}

function ScopeCard({
    scope,
    state,
    selected,
    timezone,
}: {
    scope: MaintenanceScope;
    state: MaintenanceState;
    selected: boolean;
    timezone?: string;
}) {
    const meta = SCOPES.find((item) => item.value === scope) ?? SCOPES[0];
    const badge = stateBadge(state);
    const currentMessage = typeof state.message === 'string' ? state.message.trim() : '';
    const revision = safeRevision(state.revision);
    const updatedAt = formatTimestamp(state.updated_at, timezone);
    const updatedBy = typeof state.updated_by === 'string' ? state.updated_by.trim() : '';

    return (
        <article
            aria-label={`Status maintenance scope ${meta.label}`}
            className={`card-surface flex flex-col gap-4 p-6 transition-shadow duration-200 ${
                selected ? 'ring-1 ring-primary/30' : ''
            }`}
        >
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                        <h3 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            {meta.label}
                        </h3>
                        {selected ? <Badge tone="primary">Dipilih</Badge> : null}
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-muted">{meta.description}</p>
                </div>
                <Badge tone={badge.tone}>{badge.label}</Badge>
            </div>

            <div className="surface-inset flex flex-col gap-1 p-4">
                <p className="text-xs font-medium text-muted">Pesan saat ini</p>
                <p className="text-[13px] leading-relaxed break-words whitespace-pre-wrap text-ink/85">
                    {currentMessage || '—'}
                </p>
            </div>

            <dl className="grid grid-cols-2 gap-x-4 gap-y-3 text-xs">
                <div className="min-w-0">
                    <dt className="font-medium text-muted">Revisi</dt>
                    <dd className="mt-0.5 tabular-nums text-ink/85">{revision}</dd>
                </div>
                <div className="min-w-0">
                    <dt className="font-medium text-muted">Diperbarui</dt>
                    <dd className="mt-0.5 text-ink/85" title={state.updated_at ?? undefined}>
                        {state.updated_at && updatedAt !== '—' ? (
                            <time dateTime={state.updated_at}>{updatedAt}</time>
                        ) : (
                            '—'
                        )}
                    </dd>
                </div>
                <div className="col-span-2 min-w-0">
                    <dt className="font-medium text-muted">Diperbarui oleh</dt>
                    <dd className="mt-0.5 font-mono text-[11px] break-all text-ink/85">{updatedBy || '—'}</dd>
                </div>
            </dl>
        </article>
    );
}

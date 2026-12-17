import { router } from '@inertiajs/react';
import { useState } from 'react';

import { formatDate } from '../../lib/format';
import type { HealthComponent, HealthQueues, SystemHealth } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';

interface HealthSettingsPanelProps {
    health: SystemHealth;
    timezone?: string;
}

type BadgeTone = 'neutral' | 'success' | 'info' | 'warning' | 'danger';

type QueueKey = keyof HealthQueues;

interface QueueStat {
    key: QueueKey;
    label: string;
    failed?: boolean;
}

const FALLBACK_TIMEZONE = 'Asia/Jakarta';

const EMPTY_QUEUES: HealthQueues = {
    email_pending: 0,
    email_failed: 0,
    jobs_pending: 0,
    jobs_failed: 0,
};

const EMPTY_MAINTENANCE_STATUS: SystemHealth['maintenance'] = {
    blocked: false,
    status: 'off',
    message: null,
};

const QUEUE_STATS: QueueStat[] = [
    { key: 'email_pending', label: 'Email menunggu' },
    { key: 'email_failed', label: 'Email gagal', failed: true },
    { key: 'jobs_pending', label: 'Job antre' },
    { key: 'jobs_failed', label: 'Job gagal', failed: true },
];

function PulseIcon({ className }: { className?: string }) {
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
            <path d="M3 12h4l2.2-5.5 3.6 11L15 12h6" />
        </svg>
    );
}

function RefreshIcon({ className }: { className?: string }) {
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
            <path d="M20 11a8 8 0 0 0-14.3-4.3L4 8.5" />
            <path d="M4 4v4.5h4.5" />
            <path d="M4 13a8 8 0 0 0 14.3 4.3L20 15.5" />
            <path d="M20 20v-4.5h-4.5" />
        </svg>
    );
}

function safeCount(value: number): number {
    return Number.isFinite(value) && value > 0 ? Math.floor(value) : 0;
}

function formatCount(value: number): string {
    return safeCount(value).toLocaleString('id-ID');
}

function formatUptime(value: number): string {
    const total = Number.isFinite(value) && value > 0 ? Math.floor(value) : 0;
    const days = Math.floor(total / 86400);
    const hours = Math.floor((total % 86400) / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;

    if (days > 0) {
        return [`${days} hari`, hours > 0 ? `${hours} jam` : '', minutes > 0 ? `${minutes} menit` : '']
            .filter(Boolean)
            .join(' ');
    }

    if (hours > 0) {
        return [`${hours} jam`, minutes > 0 ? `${minutes} menit` : ''].filter(Boolean).join(' ');
    }

    if (minutes > 0) {
        return [`${minutes} menit`, seconds > 0 ? `${seconds} detik` : ''].filter(Boolean).join(' ');
    }

    return `${seconds} detik`;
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

function overallStatusBadge(status: string): { label: string; tone: BadgeTone } {
    const normalized = typeof status === 'string' ? status.trim().toLowerCase() : '';

    if (normalized === 'healthy') {
        return { label: 'Sehat', tone: 'success' };
    }

    if (normalized === 'degraded') {
        return { label: 'Perlu perhatian', tone: 'warning' };
    }

    return { label: status?.trim() || 'Tidak diketahui', tone: 'neutral' };
}

function componentStatusBadge(status: string): { label: string; tone: BadgeTone } {
    const normalized = typeof status === 'string' ? status.trim().toLowerCase() : '';

    if (normalized === 'ok') {
        return { label: 'OK', tone: 'success' };
    }

    if (normalized === 'degraded') {
        return { label: 'Terganggu', tone: 'warning' };
    }

    if (normalized === 'unavailable') {
        return { label: 'Tidak tersedia', tone: 'danger' };
    }

    if (normalized === 'not_configured') {
        return { label: 'Belum dikonfigurasi', tone: 'neutral' };
    }

    return { label: status?.trim() || 'Tidak diketahui', tone: 'neutral' };
}

export default function HealthSettingsPanel({ health, timezone }: HealthSettingsPanelProps) {
    const [refreshing, setRefreshing] = useState(false);

    const statusBadge = overallStatusBadge(health.status);
    const components = Array.isArray(health.components) ? health.components : [];
    const queues = health.queues ?? EMPTY_QUEUES;
    const maintenance = health.maintenance ?? EMPTY_MAINTENANCE_STATUS;
    const observedAt = formatTimestamp(health.observed_at, timezone);
    const hasObservation = observedAt !== '—';
    const version = typeof health.version === 'string' ? health.version.trim() : '';
    const uptime = hasObservation ? formatUptime(health.uptime_seconds) : '—';
    const maintenanceMessage = typeof maintenance.message === 'string' ? maintenance.message.trim() : '';

    function handleRefresh() {
        if (refreshing) {
            return;
        }

        router.reload({
            only: ['system_health', 'maintenance'],
            onStart: () => setRefreshing(true),
            onFinish: () => setRefreshing(false),
        });
    }

    return (
        <div className="flex flex-col gap-6">
            <section aria-label="Ringkasan kesehatan sistem" className="card-surface relative overflow-hidden p-6">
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
                                <PulseIcon className="h-6 w-6" />
                            </span>
                            <div className="min-w-0">
                                <h2 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                    Kesehatan sistem
                                </h2>
                                <p className="mt-1.5 max-w-xl text-[15px] leading-relaxed text-muted">
                                    Ringkasan kondisi komponen, antrean email dan job, serta status maintenance yang
                                    diamati server. Halaman ini hanya menampilkan data.
                                </p>
                            </div>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                            <Badge tone={statusBadge.tone}>{statusBadge.label}</Badge>
                            <Button
                                type="button"
                                variant="secondary"
                                onClick={handleRefresh}
                                disabled={refreshing}
                                aria-busy={refreshing}
                            >
                                <RefreshIcon className="h-4 w-4" />
                                {refreshing ? 'Menyegarkan…' : 'Segarkan'}
                            </Button>
                        </div>
                    </div>

                    <div className="relative flex flex-wrap items-center gap-2.5">
                        <div className="chip">
                            <span className="text-muted">Diamati</span>
                            {hasObservation ? (
                                <time
                                    dateTime={health.observed_at}
                                    title={health.observed_at}
                                    className="text-[13px] font-semibold text-ink"
                                >
                                    {observedAt}
                                </time>
                            ) : (
                                <span className="text-[13px] font-semibold text-ink">—</span>
                            )}
                        </div>
                        <div className="chip">
                            <span className="text-muted">Versi</span>
                            <span className="font-mono text-xs font-semibold text-ink">{version || '—'}</span>
                        </div>
                        <div className="chip">
                            <span className="text-muted">Uptime</span>
                            <span className="text-[13px] font-semibold text-ink tabular-nums">{uptime}</span>
                        </div>
                    </div>

                    {maintenance.blocked ? (
                        <p
                            role="note"
                            className="relative rounded-2xl border border-amber-200/70 bg-amber-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-amber-900"
                        >
                            <span className="font-semibold">Mode maintenance aktif.</span>{' '}
                            {maintenanceMessage || 'Operasi tulis sedang dijeda sementara; akses baca tetap tersedia.'}
                        </p>
                    ) : (
                        <p
                            role="note"
                            className="relative rounded-2xl border border-emerald-200/70 bg-emerald-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-emerald-900"
                        >
                            Tidak ada maintenance aktif.
                        </p>
                    )}
                </div>
            </section>

            <section aria-label="Komponen sistem" className="card-surface flex flex-col gap-4 p-6">
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Komponen sistem
                        </h2>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Status setiap komponen yang dipantau server.
                        </p>
                    </div>
                    <div className="chip">
                        <span className="text-muted">Komponen</span>
                        <span className="text-[13px] font-semibold text-ink tabular-nums">{components.length}</span>
                    </div>
                </div>

                {components.length === 0 ? (
                    <EmptyState
                        title="Belum ada data komponen"
                        description="Status komponen sistem akan tampil di sini setelah pemantauan tersedia."
                    />
                ) : (
                    <ul className="grid gap-3 sm:grid-cols-2">
                        {components.map((component, index) => (
                            <ComponentRow
                                key={component.id || `${component.label || 'komponen'}-${index}`}
                                component={component}
                            />
                        ))}
                    </ul>
                )}
            </section>

            <section aria-label="Antrean email dan job" className="card-surface flex flex-col gap-4 p-6">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Antrean
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Jumlah email dan job yang menunggu atau gagal diproses.
                    </p>
                </div>

                <dl className="grid grid-cols-2 gap-3 lg:grid-cols-4">
                    {QUEUE_STATS.map((stat) => {
                        const value = safeCount(queues[stat.key]);
                        const alert = Boolean(stat.failed) && value > 0;

                        return (
                            <div
                                key={stat.key}
                                className={`flex min-w-0 flex-col gap-1.5 rounded-2xl border px-4 py-3.5 ${
                                    alert ? 'border-rose-200/70 bg-rose-50' : 'border-black/5 bg-black/[0.02]'
                                }`}
                            >
                                <dt
                                    className={`text-[13px] leading-snug font-medium ${
                                        alert ? 'text-rose-800' : 'text-muted'
                                    }`}
                                >
                                    {stat.label}
                                </dt>
                                <dd
                                    className={`font-display text-[24px] leading-none font-semibold tracking-[-0.02em] tabular-nums ${
                                        alert ? 'text-rose-700' : 'text-ink'
                                    }`}
                                >
                                    {formatCount(value)}
                                </dd>
                            </div>
                        );
                    })}
                </dl>
            </section>
        </div>
    );
}

function ComponentRow({ component }: { component: HealthComponent }) {
    const badge = componentStatusBadge(component.status);
    const label = typeof component.label === 'string' ? component.label.trim() : '';
    const identifier = typeof component.id === 'string' ? component.id.trim() : '';
    const message = typeof component.message === 'string' ? component.message.trim() : '';

    return (
        <li className="flex flex-col gap-2 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
            <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                    <h3 className="text-[15px] leading-snug font-semibold break-words text-ink">
                        {label || identifier || 'Komponen'}
                    </h3>
                    <code className="mt-0.5 block font-mono text-[11px] break-all text-muted">{identifier || '—'}</code>
                </div>
                <Badge tone={badge.tone}>{badge.label}</Badge>
            </div>
            <p className="text-[13px] leading-relaxed break-words text-ink/75">{message || '—'}</p>
        </li>
    );
}

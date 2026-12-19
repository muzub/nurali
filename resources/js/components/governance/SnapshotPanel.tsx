import { router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { formatDateTime } from '../../lib/format';
import type { GovernanceSnapshotMeta, GovernanceSnapshotStatus } from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { FieldShell } from '../ui/Field';

interface SnapshotPanelProps {
    status: GovernanceSnapshotStatus | null;
    canView: boolean;
    canManage: boolean;
}

function formatBytes(value: number): string {
    if (!Number.isFinite(value) || value <= 0) {
        return '0 B';
    }
    if (value < 1024) {
        return `${value} B`;
    }
    if (value < 1024 * 1024) {
        return `${(value / 1024).toFixed(1)} KB`;
    }
    return `${(value / (1024 * 1024)).toFixed(2)} MB`;
}

function formatTimestamp(value: string | null | undefined, treatEpochAsUnscheduled = false): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '-';
    }
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) {
        return '-';
    }
    if (treatEpochAsUnscheduled && date.getUTCFullYear() <= 1970) {
        return 'Tidak dijadwalkan';
    }
    return formatDateTime(value) || '-';
}

function healthLabel(status: GovernanceSnapshotStatus): { label: string; tone: 'success' | 'warning' | 'neutral' } {
    if (status.health === 'manual_only') {
        return { label: 'Manual saja', tone: 'warning' };
    }
    if (status.health === 'healthy') {
        return { label: 'Sehat', tone: 'success' };
    }
    return { label: status.health || '-', tone: 'neutral' };
}

function firstError(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');
    return message ?? fallback;
}

function SnapshotRow({ snapshot, canManage }: { snapshot: GovernanceSnapshotMeta; canManage: boolean }) {
    return (
        <tr>
            <td className="px-4 py-3 align-top">
                <p className="font-mono text-xs break-all text-ink">{snapshot.filename}</p>
                <p className="mt-1 font-mono text-xs text-muted" title={snapshot.sha256}>
                    SHA-256 {snapshot.sha256.slice(0, 12)}…
                </p>
            </td>
            <td className="px-4 py-3 align-top">
                <div className="flex flex-wrap items-center gap-1.5">
                    <Badge tone={snapshot.format === 'json' ? 'info' : 'primary'}>
                        {snapshot.format.toUpperCase()}
                    </Badge>
                    <Badge tone="neutral">{snapshot.kind}</Badge>
                </div>
            </td>
            <td className="px-4 py-3 align-top font-mono text-xs text-ink">{formatBytes(snapshot.size_bytes)}</td>
            <td className="px-4 py-3 align-top text-xs text-muted">
                <span className="font-mono text-ink">{snapshot.record_count.toLocaleString('id-ID')}</span> baris ·{' '}
                <span className="font-mono text-ink">{snapshot.table_count}</span> tabel
            </td>
            <td className="px-4 py-3 align-top text-xs text-muted">
                <p className="text-ink">{snapshot.creator_name || '-'}</p>
                <time dateTime={snapshot.created_at} className="font-mono text-xs">
                    {formatTimestamp(snapshot.created_at)}
                </time>
            </td>
            <td className="px-4 py-3 text-right align-top">
                {canManage ? (
                    <a
                        href={`/governance/snapshots/${encodeURIComponent(snapshot.id)}/download`}
                        className={buttonClasses('secondary', 'sm')}
                        download
                    >
                        Unduh
                    </a>
                ) : (
                    <span className="text-xs text-muted">Super Admin</span>
                )}
            </td>
        </tr>
    );
}

export default function SnapshotPanel({ status, canView, canManage }: SnapshotPanelProps) {
    const [kind, setKind] = useState<'json' | 'sql'>('json');
    const [triggering, setTriggering] = useState(false);
    const [triggerError, setTriggerError] = useState<string | null>(null);

    if (!canView) {
        return null;
    }

    function handleTrigger(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (triggering) {
            return;
        }
        setTriggerError(null);
        setTriggering(true);
        router.post(
            '/governance/snapshots/trigger',
            { kind },
            {
                preserveScroll: true,
                onSuccess: () => setTriggerError(null),
                onError: (errors) => setTriggerError(firstError(errors, 'Snapshot gagal dibuat. Coba lagi.')),
                onFinish: () => setTriggering(false),
            },
        );
    }

    const recent = status?.recent_snapshots ?? [];
    const health = status ? healthLabel(status) : null;

    return (
        <section aria-labelledby="governance-snapshot-heading" className="card-surface flex flex-col gap-5 p-5 sm:p-6">
            <div className="flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
                <div className="min-w-0">
                    <h2 id="governance-snapshot-heading" className="font-display text-lg text-ink">
                        Snapshot &amp; Ekspor Workspace
                    </h2>
                    <p className="mt-1 text-sm leading-relaxed text-muted">
                        Snapshot menyimpan salinan terenkripsi data workspace (tanpa byte file fisik, kredensial akun,
                        token sesi, atau secret) dan memverifikasi SHA-256 saat diunduh.
                    </p>
                </div>
                {health ? <Badge tone={health.tone}>{health.label}</Badge> : null}
            </div>

            {status ? (
                <dl className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                    <div className="surface-inset flex flex-col gap-1 p-4">
                        <dt className="text-xs text-muted">Engine database</dt>
                        <dd className="font-mono text-sm font-medium text-ink">{status.database_engine}</dd>
                    </div>
                    <div className="surface-inset flex flex-col gap-1 p-4">
                        <dt className="text-xs text-muted">Penjadwalan</dt>
                        <dd className="text-sm font-medium text-ink">
                            {status.scheduled_enabled ? 'Aktif' : 'Nonaktif'}
                            <span className="block font-mono text-xs font-normal text-muted">
                                {status.schedule_cron}
                            </span>
                        </dd>
                    </div>
                    <div className="surface-inset flex flex-col gap-1 p-4">
                        <dt className="text-xs text-muted">Snapshot terakhir</dt>
                        <dd className="font-mono text-sm text-ink">{formatTimestamp(status.last_snapshot_at)}</dd>
                    </div>
                    <div className="surface-inset flex flex-col gap-1 p-4">
                        <dt className="text-xs text-muted">Jadwal berikutnya</dt>
                        <dd className="font-mono text-sm text-ink">
                            {formatTimestamp(status.next_scheduled_at, true)}
                            <span className="block text-xs font-normal text-muted">
                                Retensi backup {status.backup_retention_days} hari
                            </span>
                        </dd>
                    </div>
                </dl>
            ) : (
                <div className="alert alert-info">
                    Status snapshot tidak tersedia untuk peran Anda. Riwayat dan ekspor hanya dapat diakses Admin atau
                    Super Admin.
                </div>
            )}

            {canManage && status ? (
                <div className="flex flex-col gap-4 border-t border-[var(--border)] pt-5">
                    <form onSubmit={handleTrigger} className="flex flex-col gap-3 sm:flex-row sm:items-end">
                        <div className="sm:w-64">
                            <FieldShell
                                id="governance-snapshot-kind"
                                label="Format snapshot baru"
                                hint="JSON untuk snapshot terstruktur, SQL untuk dump PostgreSQL."
                            >
                                <select
                                    id="governance-snapshot-kind"
                                    value={kind}
                                    onChange={(event) => setKind(event.target.value === 'sql' ? 'sql' : 'json')}
                                    className="select-field h-11"
                                    disabled={triggering}
                                >
                                    <option value="json">JSON (tautan_snapshot_*.json)</option>
                                    <option value="sql">SQL (tautan_backup_*.sql)</option>
                                </select>
                            </FieldShell>
                        </div>
                        <Button
                            type="submit"
                            variant="primary"
                            disabled={triggering}
                            aria-busy={triggering || undefined}
                        >
                            {triggering ? 'Membuat snapshot…' : 'Buat snapshot'}
                        </Button>
                    </form>
                    {triggerError ? (
                        <div role="alert" className="alert alert-danger">
                            {triggerError}
                        </div>
                    ) : null}

                    <div className="flex flex-wrap items-center gap-2">
                        <span className="text-xs font-medium text-muted">Ekspor langsung (tanpa riwayat):</span>
                        <a
                            href="/governance/snapshots/export-json"
                            className={buttonClasses('secondary', 'sm')}
                            download
                        >
                            Unduh JSON
                        </a>
                        <a
                            href="/governance/snapshots/export-sql"
                            className={buttonClasses('secondary', 'sm')}
                            download
                        >
                            Unduh SQL
                        </a>
                    </div>
                </div>
            ) : canView ? (
                <p className="text-xs leading-relaxed text-muted">
                    Hanya Super Admin yang dapat membuat snapshot, mengunduh riwayat, dan menjalankan ekspor langsung.
                </p>
            ) : null}

            <div className="flex flex-col gap-3">
                <h3 className="font-display text-base font-semibold text-ink">Riwayat snapshot</h3>
                {recent.length === 0 ? (
                    <EmptyState
                        title="Belum ada snapshot tersimpan."
                        description={
                            canManage
                                ? 'Buat snapshot JSON atau SQL pertama untuk mulai memiliki riwayat cadangan workspace.'
                                : 'Snapshot yang dibuat Super Admin akan tampil di sini beserta metadatanya.'
                        }
                    />
                ) : (
                    <div className="overflow-x-auto rounded-[var(--r-lg)] border border-[var(--border)]">
                        <table className="w-full min-w-[860px] text-left">
                            <thead>
                                <tr>
                                    <th className="px-4 py-3 text-left text-xs font-semibold text-muted">Berkas</th>
                                    <th className="px-4 py-3 text-left text-xs font-semibold text-muted">Format</th>
                                    <th className="px-4 py-3 text-left text-xs font-semibold text-muted">Ukuran</th>
                                    <th className="px-4 py-3 text-left text-xs font-semibold text-muted">Isi</th>
                                    <th className="px-4 py-3 text-left text-xs font-semibold text-muted">Dibuat</th>
                                    <th className="px-4 py-3 text-right text-xs font-semibold text-muted">Aksi</th>
                                </tr>
                            </thead>
                            <tbody>
                                {recent.map((snapshot) => (
                                    <SnapshotRow key={snapshot.id} snapshot={snapshot} canManage={canManage} />
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </div>
        </section>
    );
}

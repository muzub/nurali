import { Head, router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import Badge from '../../components/ui/Badge';
import Button from '../../components/ui/Button';
import { FieldShell } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { formatDateTime } from '../../lib/format';
import type { OfficerKpi, OfficersIndexProps, OfficersKpiReport, ReviewAssignee } from '../../types';

function formatMinutes(value: number | null | undefined): string {
    if (typeof value !== 'number' || Number.isNaN(value)) {
        return '—';
    }
    return `${Math.round(value * 10) / 10} mnt`;
}

const EMPTY_VALUE = '\u2014';

function weightedResolutionHours(officers: OfficerKpi[]): number | null {
    let weight = 0;
    let weightedMinutes = 0;
    for (const officer of officers) {
        const reviews = Math.max(0, officer.total_reviews);
        if (reviews === 0) {
            continue;
        }
        const minutes =
            typeof officer.avg_resolution_minutes === 'number' && !Number.isNaN(officer.avg_resolution_minutes)
                ? officer.avg_resolution_minutes
                : officer.median_first_action_minutes;
        if (typeof minutes !== 'number' || Number.isNaN(minutes)) {
            continue;
        }
        weight += reviews;
        weightedMinutes += reviews * minutes;
    }
    if (weight <= 0) {
        return null;
    }
    return Math.round((weightedMinutes / weight / 60) * 10) / 10;
}

function csvCell(value: string | number | boolean | null | undefined): string {
    if (value === null || value === undefined) {
        return '';
    }
    const text = String(value);
    return /[",\r\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

function exportKpiCsv(report: OfficersKpiReport) {
    const header = [
        'nama',
        'jenis',
        'peran',
        'on_duty',
        'email',
        'telepon',
        'ditugaskan',
        'antrean_aktif',
        'selesai',
        'review',
        'pesan',
        'klarifikasi_dikirim',
        'klarifikasi_dibalas',
        'tautan_dibuat',
        'tautan_dibuka',
        'median_aksi_pertama_menit',
        'rata_rata_respons_menit',
        'rata_rata_penyelesaian_menit',
        'pelanggaran_sla',
        'kepatuhan_sla_persen',
        'aktif_dalam_rentang',
        'halaman',
    ];
    const rows = report.officers.map((officer) => [
        officer.display_name,
        officer.kind,
        officer.role_label,
        officer.on_duty,
        officer.email ?? '',
        officer.phone ?? '',
        officer.total_assigned,
        officer.active_queue,
        officer.resolved_count,
        officer.total_reviews,
        officer.messages_sent,
        officer.clarifications_sent,
        officer.clarifications_replied,
        officer.links_issued,
        officer.links_opened,
        officer.median_first_action_minutes,
        officer.avg_first_response_minutes ?? '',
        officer.avg_resolution_minutes ?? '',
        officer.sla_breached_count,
        officer.sla_compliance_rate,
        officer.active_within_range,
        officer.assigned_pages.join('; '),
    ]);
    const lines = [header, ...rows].map((row) => row.map((cell) => csvCell(cell)).join(','));
    const blob = new Blob([`\uFEFF${lines.join('\r\n')}\r\n`], { type: 'text/csv;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    const today = new Date().toISOString().slice(0, 10);
    link.href = url;
    link.download = `kpi-petugas-${report.scope}-${today}.csv`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
}

function complianceTone(rate: number): 'success' | 'warning' | 'danger' {
    if (rate >= 90) {
        return 'success';
    }
    if (rate >= 70) {
        return 'warning';
    }
    return 'danger';
}

function SummaryCard({ label, value, hint }: { label: string; value: string; hint?: string }) {
    return (
        <div className="card-surface flex min-w-0 flex-col gap-1 p-4">
            <p className="text-xs font-medium text-muted">{label}</p>
            <p className="font-display text-xl leading-tight font-semibold text-ink tabular-nums">{value}</p>
            {hint ? <p className="text-xs text-muted">{hint}</p> : null}
        </div>
    );
}

function Metric({ label, value }: { label: string; value: string }) {
    return (
        <div className="surface-inset flex flex-col gap-0.5 px-3 py-2">
            <dt className="text-xs font-medium text-muted">{label}</dt>
            <dd className="text-sm font-semibold text-ink tabular-nums">{value}</dd>
        </div>
    );
}

function OfficerCard({ officer }: { officer: OfficerKpi }) {
    const statusEntries = Object.entries(officer.status_breakdown ?? {});
    const lastActive = formatDateTime(officer.last_activity_at ?? officer.last_active_at ?? '');
    const schedule = (officer.duty_schedule ?? '').trim();

    return (
        <article className="card-surface flex flex-col gap-4 p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                    <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                        {officer.display_name}
                    </h2>
                    <p className="mt-1 text-xs text-muted">
                        {officer.role_label || 'Petugas'}
                        {officer.email ? ` · ${officer.email}` : ''}
                        {officer.phone ? ` · ${officer.phone}` : ''}
                    </p>
                </div>
                <div className="flex flex-wrap items-center justify-end gap-1.5">
                    <Badge tone={officer.kind === 'internal' ? 'info' : 'neutral'}>
                        {officer.kind === 'internal' ? 'Internal' : 'Eksternal'}
                    </Badge>
                    {officer.on_duty ? <Badge tone="success">On duty</Badge> : <Badge tone="neutral">Off duty</Badge>}
                    {officer.active_within_range ? <Badge tone="primary">Aktif</Badge> : null}
                    <Badge tone={complianceTone(officer.sla_compliance_rate)}>
                        SLA {officer.sla_compliance_rate.toFixed(1)}%
                    </Badge>
                </div>
            </div>

            <dl className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <Metric label="Ditugaskan" value={String(officer.total_assigned)} />
                <Metric label="Antrean aktif" value={String(officer.active_queue)} />
                <Metric label="Review" value={String(officer.total_reviews)} />
                <Metric label="Selesai" value={String(officer.resolved_count)} />
                <Metric label="Pesan" value={String(officer.messages_sent)} />
                <Metric
                    label="Klarifikasi"
                    value={`${officer.clarifications_sent} / ${officer.clarifications_replied}`}
                />
                <Metric label="Tautan diskusi" value={`${officer.links_issued} / ${officer.links_opened}`} />
                <Metric label="Pelanggaran SLA" value={String(officer.sla_breached_count)} />
                <Metric label="Median aksi pertama" value={formatMinutes(officer.median_first_action_minutes)} />
                <Metric label="Rata-rata respons" value={formatMinutes(officer.avg_first_response_minutes)} />
                <Metric label="Rata-rata penyelesaian" value={formatMinutes(officer.avg_resolution_minutes)} />
                <Metric label="Aktivitas terakhir" value={lastActive || '—'} />
            </dl>

            <div className="flex flex-wrap items-center gap-1.5">
                {officer.assigned_pages.length > 0 ? (
                    officer.assigned_pages.map((page) => (
                        <Badge key={page} tone="neutral">
                            {page}
                        </Badge>
                    ))
                ) : (
                    <span className="text-xs text-muted">Belum terdaftar di roster halaman.</span>
                )}
                {schedule !== '' ? <Badge tone="info">Jadwal {schedule}</Badge> : null}
                {statusEntries.map(([status, count]) => (
                    <Badge key={status} tone="neutral">
                        {status.replaceAll('_', ' ')}: {count}
                    </Badge>
                ))}
            </div>
        </article>
    );
}

export default function OfficersIndex({ report, filters, assignees, can_reassign }: OfficersIndexProps) {
    const [fromOfficerId, setFromOfficerId] = useState('');
    const [toUserId, setToUserId] = useState('');
    const [reason, setReason] = useState('');
    const [notifyAssignee, setNotifyAssignee] = useState(true);
    const [postToChat, setPostToChat] = useState(true);
    const [reassigning, setReassigning] = useState(false);
    const [reassignError, setReassignError] = useState<string | null>(null);

    const availableAssignees: ReviewAssignee[] = assignees.filter((assignee) => assignee.user_id !== fromOfficerId);
    const kindValue = (filters.kind ?? '').trim();
    const onlyOnDuty = (filters.only_on_duty ?? filters.on_duty ?? '').trim() === 'true';
    const activeOnly = (filters.active_only ?? filters.only_active ?? '').trim() === 'true';
    const scopeLabel = report.scope === 'page' ? 'Lingkup halaman' : 'Lingkup workspace';
    const resolutionHours = weightedResolutionHours(report.officers);

    function handleFromChange(value: string) {
        setFromOfficerId(value);
        if (toUserId === value) {
            setToUserId('');
        }
    }

    function handleReassign(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (reassigning) {
            return;
        }
        if (fromOfficerId.trim() === '') {
            setReassignError('Pilih petugas sumber terlebih dahulu.');
            return;
        }
        if (toUserId.trim() === '') {
            setReassignError('Pilih petugas tujuan terlebih dahulu.');
            return;
        }
        setReassignError(null);
        setReassigning(true);
        router.post(
            '/officers/reassign',
            {
                from_officer_id: fromOfficerId,
                to_user_id: toUserId,
                reason: reason.trim(),
                notify_assignee: notifyAssignee,
                post_to_team_chat: postToChat,
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setReason('');
                    setReassignError(null);
                },
                onError: (errors) => {
                    const message = Object.values(errors).find(
                        (value) => typeof value === 'string' && value.trim() !== '',
                    );
                    setReassignError(typeof message === 'string' ? message : 'Penugasan ulang gagal diproses.');
                },
                onFinish: () => setReassigning(false),
            },
        );
    }

    return (
        <>
            <Head title="Petugas — Nuralink" />
            <WorkspaceLayout
                title="Petugas"
                description="KPI beban kerja, respons, penyelesaian, klarifikasi, tautan diskusi, dan kepatuhan SLA petugas dalam lingkup proyek yang dapat Anda akses."
                actions={
                    <div className="flex flex-wrap items-center gap-2">
                        <button type="button" className="btn btn-secondary btn-sm" onClick={() => exportKpiCsv(report)}>
                            Ekspor CSV
                        </button>
                        <span className="chip">{scopeLabel}</span>
                    </div>
                }
            >
                <div className="flex flex-col gap-5">
                    <form method="get" action="/officers" className="card-surface flex flex-col gap-4 p-5 sm:p-6">
                        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
                            <FieldShell id="officers-filter-search" label="Cari">
                                <input
                                    id="officers-filter-search"
                                    name="search"
                                    type="search"
                                    defaultValue={filters.search ?? ''}
                                    placeholder="Nama, email, telepon, peran…"
                                    className="input-field h-11"
                                />
                            </FieldShell>
                            <FieldShell id="officers-filter-kind" label="Jenis">
                                <select
                                    id="officers-filter-kind"
                                    name="kind"
                                    defaultValue={kindValue}
                                    className="select-field h-11"
                                >
                                    <option value="">Semua</option>
                                    <option value="internal">Internal</option>
                                    <option value="external">Eksternal</option>
                                </select>
                            </FieldShell>
                            <FieldShell id="officers-filter-from" label="Dari tanggal">
                                <input
                                    id="officers-filter-from"
                                    name="from"
                                    type="date"
                                    defaultValue={report.date_from}
                                    className="input-field h-11 font-mono"
                                />
                            </FieldShell>
                            <FieldShell id="officers-filter-to" label="Sampai tanggal">
                                <input
                                    id="officers-filter-to"
                                    name="to"
                                    type="date"
                                    defaultValue={report.date_to}
                                    className="input-field h-11 font-mono"
                                />
                            </FieldShell>
                            <div className="flex flex-col justify-end gap-2">
                                <label className="flex cursor-pointer items-center gap-2 text-sm text-ink">
                                    <input
                                        type="checkbox"
                                        name="only_on_duty"
                                        value="true"
                                        defaultChecked={onlyOnDuty}
                                        className="h-4 w-4 accent-primary"
                                    />
                                    Hanya on duty
                                </label>
                                <label className="flex cursor-pointer items-center gap-2 text-sm text-ink">
                                    <input
                                        type="checkbox"
                                        name="active_only"
                                        value="true"
                                        defaultChecked={activeOnly}
                                        className="h-4 w-4 accent-primary"
                                    />
                                    Hanya yang aktif
                                </label>
                            </div>
                        </div>
                        {filters.asset_id ? <input type="hidden" name="asset_id" value={filters.asset_id} /> : null}
                        {filters.project_id ? (
                            <input type="hidden" name="project_id" value={filters.project_id} />
                        ) : null}
                        <div className="flex flex-wrap items-center gap-2">
                            <Button type="submit" variant="secondary">
                                Terapkan filter
                            </Button>
                            <a href="/officers" className="btn btn-ghost btn-sm">
                                Reset
                            </a>
                        </div>
                    </form>

                    <section aria-label="Ringkasan KPI" className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                        <SummaryCard
                            label="Petugas"
                            value={String(report.total_officers)}
                            hint={`${report.internal_officers} internal · ${report.external_officers} eksternal`}
                        />
                        <SummaryCard
                            label="Aktif dalam rentang"
                            value={String(report.active_officers)}
                            hint={`${report.on_duty_now} on duty saat ini`}
                        />
                        <SummaryCard
                            label="Antrean aktif"
                            value={String(report.total_queue_active)}
                            hint="Respons belum final"
                        />
                        <SummaryCard
                            label="Selesai"
                            value={String(report.total_resolved)}
                            hint="Keputusan approved/rejected"
                        />
                        <SummaryCard
                            label="Kepatuhan SLA keseluruhan"
                            value={`${report.overall_sla_compliance.toFixed(1)}%`}
                            hint={report.scope === 'page' ? 'Lingkup halaman' : 'Lingkup workspace'}
                        />
                        <SummaryCard
                            label="Jam penyelesaian tertimbang"
                            value={resolutionHours === null ? EMPTY_VALUE : `${resolutionHours.toFixed(1)} jam`}
                            hint="Tertimbang jumlah review; fallback median aksi pertama"
                        />
                        <SummaryCard
                            label="Rentang tanggal"
                            value={
                                report.date_from || report.date_to
                                    ? `${report.date_from || '…'} – ${report.date_to || '…'}`
                                    : '90 hari terakhir'
                            }
                            hint={
                                report.date_from === '' && report.date_to === '' ? 'Default tanpa batas akhir' : 'UTC'
                            }
                        />
                    </section>

                    {report.officers.length === 0 ? (
                        <section className="card-surface flex flex-col items-center gap-2 p-8 text-center">
                            <h2 className="font-display text-lg font-semibold text-ink">
                                Belum ada petugas yang cocok
                            </h2>
                            <p className="max-w-xl text-sm leading-relaxed text-muted">
                                Tidak ada petugas pada lingkup ini untuk filter yang dipilih. Ubah filter atau pastikan
                                proyek dan roster petugas halaman sudah dikonfigurasi.
                            </p>
                        </section>
                    ) : (
                        <section aria-label="Daftar KPI petugas" className="grid gap-4 xl:grid-cols-2">
                            {report.officers.map((officer) => (
                                <OfficerCard key={officer.id} officer={officer} />
                            ))}
                        </section>
                    )}

                    {can_reassign ? (
                        <form
                            onSubmit={handleReassign}
                            noValidate
                            className="card-surface flex flex-col gap-4 p-5 sm:p-6"
                        >
                            <div>
                                <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                    Alihkan penugasan massal
                                </h2>
                                <p className="mt-1 text-xs leading-relaxed text-muted">
                                    Pindahkan seluruh respons aktif yang saat ini ditugaskan ke petugas sumber kepada
                                    petugas tujuan. Respons final tidak diubah.
                                </p>
                            </div>
                            {reassignError ? (
                                <p role="alert" className="alert alert-danger">
                                    {reassignError}
                                </p>
                            ) : null}
                            <div className="grid gap-3 sm:grid-cols-2">
                                <FieldShell id="officers-reassign-from" label="Dari petugas">
                                    <select
                                        id="officers-reassign-from"
                                        value={fromOfficerId}
                                        onChange={(event) => handleFromChange(event.target.value)}
                                        disabled={reassigning}
                                        className="select-field h-11"
                                    >
                                        <option value="">Pilih petugas sumber…</option>
                                        {report.officers.map((officer) => (
                                            <option key={officer.id} value={officer.id}>
                                                {officer.display_name} ({officer.active_queue} antrean)
                                            </option>
                                        ))}
                                    </select>
                                </FieldShell>
                                <FieldShell id="officers-reassign-to" label="Ke petugas">
                                    <select
                                        id="officers-reassign-to"
                                        value={toUserId}
                                        onChange={(event) => setToUserId(event.target.value)}
                                        disabled={reassigning}
                                        className="select-field h-11"
                                    >
                                        <option value="">Pilih petugas tujuan…</option>
                                        {availableAssignees.map((assignee) => (
                                            <option key={assignee.user_id} value={assignee.user_id}>
                                                {assignee.name} · {assignee.role_label}
                                            </option>
                                        ))}
                                    </select>
                                </FieldShell>
                            </div>
                            <FieldShell id="officers-reassign-reason" label="Alasan (opsional)">
                                <textarea
                                    id="officers-reassign-reason"
                                    value={reason}
                                    onChange={(event) => setReason(event.target.value)}
                                    rows={2}
                                    maxLength={2000}
                                    disabled={reassigning}
                                    placeholder="Contoh: penyesuaian beban kerja mingguan…"
                                    className="input-field py-2.5 leading-relaxed"
                                />
                            </FieldShell>
                            <div className="flex flex-wrap items-center gap-4">
                                <label className="flex cursor-pointer items-center gap-2 text-sm text-ink">
                                    <input
                                        type="checkbox"
                                        checked={notifyAssignee}
                                        onChange={(event) => setNotifyAssignee(event.target.checked)}
                                        disabled={reassigning}
                                        className="h-4 w-4 accent-primary"
                                    />
                                    Kirim email ringkasan ke petugas tujuan
                                </label>
                                <label className="flex cursor-pointer items-center gap-2 text-sm text-ink">
                                    <input
                                        type="checkbox"
                                        checked={postToChat}
                                        onChange={(event) => setPostToChat(event.target.checked)}
                                        disabled={reassigning}
                                        className="h-4 w-4 accent-primary"
                                    />
                                    Catat handoff di diskusi tim
                                </label>
                            </div>
                            <div>
                                <Button type="submit" disabled={reassigning}>
                                    {reassigning ? 'Mengalihkan…' : 'Alihkan penugasan'}
                                </Button>
                            </div>
                        </form>
                    ) : null}
                </div>
            </WorkspaceLayout>
        </>
    );
}

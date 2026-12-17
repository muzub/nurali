import { useMemo, useState } from 'react';

import {
    auditActionLabel,
    auditCsv,
    auditCsvFilename,
    filterAuditRows,
    mapAuditRows,
    type AuditRow,
} from '../../lib/audit';
import { formatDate } from '../../lib/format';
import type { AuditEvent } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { FieldShell, TextField } from '../ui/Field';

const PAGE_SIZE = 20;

const selectClasses = 'select-field h-11';

interface AuditLogPanelProps {
    events: AuditEvent[];
}

export default function AuditLogPanel({ events }: AuditLogPanelProps) {
    const [search, setSearch] = useState('');
    const [action, setAction] = useState('');
    const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);

    const rows = useMemo(() => mapAuditRows(events), [events]);

    const actions = useMemo(() => {
        const distinct = new Set<string>();

        for (const event of events) {
            if (typeof event.action === 'string' && event.action !== '') {
                distinct.add(event.action);
            }
        }

        return Array.from(distinct).sort((a, b) => a.localeCompare(b, 'id', { sensitivity: 'base' }));
    }, [events]);

    const filtered = useMemo(() => filterAuditRows(rows, search, action), [rows, search, action]);
    const visibleRows = filtered.slice(0, visibleCount);
    const hasActiveFilter = search !== '' || action !== '';

    function handleSearchChange(value: string) {
        setSearch(value);
        setVisibleCount(PAGE_SIZE);
    }

    function handleActionChange(value: string) {
        setAction(value);
        setVisibleCount(PAGE_SIZE);
    }

    function handleReset() {
        setSearch('');
        setAction('');
        setVisibleCount(PAGE_SIZE);
    }

    function handleExport() {
        if (events.length === 0) {
            return;
        }

        const blob = new Blob([auditCsv(events)], { type: 'text/csv;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const anchor = document.createElement('a');

        anchor.href = url;
        anchor.download = auditCsvFilename();
        document.body.appendChild(anchor);
        anchor.click();
        anchor.remove();
        URL.revokeObjectURL(url);
    }

    return (
        <section
            aria-label="Log audit"
            className="flex flex-col gap-4 rounded-3xl border border-black/5 bg-white p-6 shadow-card"
        >
            <div>
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Log audit
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Aktivitas terbaru workspace, maksimal 100 event terakhir. Filter dan ekspor diproses di browser.
                </p>
            </div>

            <dl className="grid gap-2 sm:grid-cols-3">
                <div className="rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-2.5">
                    <dt className="text-xs font-medium text-muted">Total event</dt>
                    <dd className="mt-0.5 font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        {events.length}
                    </dd>
                </div>
                <div className="rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-2.5">
                    <dt className="text-xs font-medium text-muted">Jumlah cocok</dt>
                    <dd className="mt-0.5 font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        {filtered.length}
                    </dd>
                </div>
                <div className="rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-2.5">
                    <dt className="text-xs font-medium text-muted">Aksi unik</dt>
                    <dd className="mt-0.5 font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        {actions.length}
                    </dd>
                </div>
            </dl>

            <div className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
                <div className="grid gap-3 md:grid-cols-[minmax(0,1fr)_220px_auto] md:items-end">
                    <TextField
                        id="audit-search"
                        label="Cari"
                        placeholder="Cari aksi, target, atau pengguna…"
                        value={search}
                        onChange={(event) => handleSearchChange(event.target.value)}
                        autoComplete="off"
                    />
                    <FieldShell id="audit-action-filter" label="Aksi">
                        <select
                            id="audit-action-filter"
                            value={action}
                            onChange={(event) => handleActionChange(event.target.value)}
                            className={selectClasses}
                        >
                            <option value="">Semua aksi</option>
                            {actions.map((item) => (
                                <option key={item} value={item}>
                                    {auditActionLabel(item)}
                                </option>
                            ))}
                        </select>
                    </FieldShell>
                    <div className="flex flex-wrap items-center gap-2">
                        <Button type="button" variant="secondary" onClick={handleReset} disabled={!hasActiveFilter}>
                            Reset
                        </Button>
                        <Button type="button" variant="primary" onClick={handleExport} disabled={events.length === 0}>
                            Ekspor CSV
                        </Button>
                    </div>
                </div>
            </div>

            {events.length === 0 ? (
                <EmptyState
                    title="Belum ada aktivitas tercatat."
                    description="Aktivitas penting workspace akan tercatat dan tampil di sini."
                />
            ) : filtered.length === 0 ? (
                <EmptyState
                    title="Tidak ada event yang cocok dengan filter."
                    description="Coba ubah kata kunci pencarian atau pilih aksi lain."
                    action={
                        <Button type="button" variant="secondary" size="sm" onClick={handleReset}>
                            Reset filter
                        </Button>
                    }
                />
            ) : (
                <>
                    <ul className="flex flex-col gap-2.5">
                        {visibleRows.map((row) => (
                            <AuditEventRow key={row.id} row={row} />
                        ))}
                    </ul>

                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-black/8 pt-3">
                        <p className="text-[11px] text-muted">
                            Menampilkan {visibleRows.length} dari {filtered.length}
                        </p>
                        {filtered.length > visibleCount ? (
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => setVisibleCount((count) => count + PAGE_SIZE)}
                            >
                                Muat lebih banyak
                            </Button>
                        ) : null}
                    </div>
                </>
            )}
        </section>
    );
}

function AuditEventRow({ row }: { row: AuditRow }) {
    const metadata = row.metadata && typeof row.metadata === 'object' ? row.metadata : {};
    const hasMetadata = Object.keys(metadata).length > 0;

    return (
        <li>
            <article className="flex flex-col gap-2.5 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
                <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="flex min-w-0 flex-wrap items-center gap-2">
                        <Badge tone="info">{row.actionLabel}</Badge>
                        <code className="font-mono text-[11px] break-all text-muted">{row.action || '—'}</code>
                    </div>
                    <time dateTime={row.at} title={row.at} className="shrink-0 text-[11px] font-medium text-muted">
                        {formatDate(row.at) || '—'}
                    </time>
                </div>

                <dl className="grid gap-x-4 gap-y-1.5 text-xs sm:grid-cols-2">
                    <div className="flex min-w-0 gap-1.5">
                        <dt className="shrink-0 font-semibold text-muted">Pengguna</dt>
                        <dd className="min-w-0 break-words text-ink/85">{row.user}</dd>
                    </div>
                    <div className="flex min-w-0 gap-1.5">
                        <dt className="shrink-0 font-semibold text-muted">Target</dt>
                        <dd className="min-w-0 font-mono text-[11px] break-all text-ink/85">{row.target || '—'}</dd>
                    </div>
                </dl>

                {hasMetadata ? (
                    <details className="rounded-xl border border-black/5 bg-white px-3 py-2">
                        <summary className="cursor-pointer text-[11px] font-semibold text-muted select-none hover:text-ink">
                            Metadata
                        </summary>
                        <pre className="mt-2 overflow-x-auto font-mono text-[11px] leading-relaxed break-words whitespace-pre-wrap text-ink/85">
                            {JSON.stringify(metadata, null, 2)}
                        </pre>
                    </details>
                ) : null}
            </article>
        </li>
    );
}

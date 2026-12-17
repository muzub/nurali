import { router } from '@inertiajs/react';
import { useEffect } from 'react';

import { formatDate } from '../../lib/format';
import { formatBytes } from '../../lib/reportExport';
import type { ExportJob } from '../../types';
import Button, { buttonClasses } from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { ExportFormatBadge, ExportStatusBadge } from './ReportBadges';

const POLL_INTERVAL_MS = 2000;

function normalizeStatus(status: string): string {
    return (status || '').trim().toLowerCase();
}

function isPendingJob(job: ExportJob): boolean {
    const status = normalizeStatus(job.status);

    return status === 'queued' || status === 'processing';
}

function ExportJobCard({ job }: { job: ExportJob }) {
    const status = normalizeStatus(job.status);
    const completed = status === 'completed';
    const failed = status === 'failed';
    const token = typeof job.download_token === 'string' ? job.download_token.trim() : '';
    const errorMessage = typeof job.error_message === 'string' ? job.error_message.trim() : '';
    const fileName = typeof job.file_name === 'string' && job.file_name.trim() !== '' ? job.file_name.trim() : '—';
    const createdAt = formatDate(job.created_at);
    const expiresAt = formatDate(job.expires_at);
    const downloadHref = `/reports/download/${encodeURIComponent(token)}`;

    return (
        <article className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-1.5">
                    <ExportFormatBadge format={job.format} />
                    <ExportStatusBadge status={job.status} />
                </div>
            </div>

            <div className="min-w-0">
                <p className="font-mono text-sm font-semibold break-all text-ink">{fileName}</p>
                <dl className="mt-2.5 grid grid-cols-2 gap-2 rounded-xl border border-black/5 bg-white px-3 py-2 text-[11px] sm:grid-cols-4">
                    <div>
                        <dt className="text-muted">Jumlah baris</dt>
                        <dd className="mt-0.5 font-medium text-ink">{job.row_count} baris</dd>
                    </div>
                    <div>
                        <dt className="text-muted">Ukuran file</dt>
                        <dd className="mt-0.5 font-medium text-ink">{formatBytes(job.file_size)}</dd>
                    </div>
                    <div>
                        <dt className="text-muted">Dibuat</dt>
                        <dd className="mt-0.5 text-ink/85">
                            <time dateTime={job.created_at} title={job.created_at}>
                                {createdAt || '—'}
                            </time>
                        </dd>
                    </div>
                    <div>
                        <dt className="text-muted">Kedaluwarsa</dt>
                        <dd className="mt-0.5 text-ink/85">
                            <time dateTime={job.expires_at} title={job.expires_at}>
                                {expiresAt || '—'}
                            </time>
                        </dd>
                    </div>
                </dl>
            </div>

            {failed ? (
                <p
                    role="alert"
                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                >
                    {errorMessage || 'Export gagal tanpa pesan kesalahan.'}
                </p>
            ) : null}

            {completed ? (
                <div className="flex flex-wrap items-center justify-between gap-2 border-t border-black/8 pt-3">
                    <span className="text-[11px] text-muted">
                        File dapat diunduh hingga {expiresAt || 'masa kedaluwarsa'}.
                    </span>
                    {token !== '' ? (
                        <a href={downloadHref} className={buttonClasses('primary', 'sm')}>
                            Unduh
                        </a>
                    ) : (
                        <span className="text-[11px] text-muted">Token unduhan tidak tersedia.</span>
                    )}
                </div>
            ) : null}
        </article>
    );
}

export default function ExportJobsList({ jobs }: { jobs: ExportJob[] }) {
    const hasPending = jobs.some(isPendingJob);

    useEffect(() => {
        if (!hasPending) {
            return;
        }

        const timer = window.setInterval(() => {
            router.reload({ only: ['jobs'] });
        }, POLL_INTERVAL_MS);

        return () => window.clearInterval(timer);
    }, [hasPending]);

    function reloadStatus() {
        router.reload({ only: ['jobs'] });
    }

    return (
        <section aria-label="Daftar export" className="rounded-3xl border border-black/5 bg-white p-6 shadow-card">
            <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Export jobs
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        {hasPending
                            ? 'Ada export yang masih diproses; status diperbarui otomatis setiap 2 detik.'
                            : 'Riwayat export halaman ini, terbaru lebih dulu.'}
                    </p>
                </div>
                {hasPending ? (
                    <Button type="button" variant="secondary" size="sm" onClick={reloadStatus}>
                        Muat ulang status
                    </Button>
                ) : null}
            </div>

            {jobs.length === 0 ? (
                <EmptyState
                    title="Belum ada export untuk halaman ini."
                    description="Buat export melalui panel Buat export untuk menghasilkan file CSV, XLSX, PDF, atau ZIP."
                />
            ) : (
                <div className="flex flex-col gap-3">
                    {jobs.map((job) => (
                        <ExportJobCard key={job.id} job={job} />
                    ))}
                </div>
            )}
        </section>
    );
}

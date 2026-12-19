import { formatDateTime } from '../../lib/format';
import { jobKey, jobStepsLabel, knownJobActions, shortId, type JobAction } from '../../lib/operationJobs';
import type { JobItem } from '../../types';
import Button from '../ui/Button';
import { JobKindBadge, JobStatusBadge } from './JobBadges';

interface JobsListProps {
    items: JobItem[];
    onAction: (item: JobItem, action: JobAction) => void;
}

function trimmed(value: string | null | undefined): string {
    return typeof value === 'string' ? value.trim() : '';
}

function attemptsValue(job: Pick<JobItem, 'attempts'>): number {
    return Number.isFinite(job.attempts) ? Math.max(0, Math.trunc(job.attempts)) : 0;
}

function JobTimestamp({ value, stacked = false }: { value: string; stacked?: boolean }) {
    const raw = trimmed(value);
    const formatted = formatDateTime(raw);

    if (formatted === '') {
        return <span className="text-muted">—</span>;
    }

    if (!stacked) {
        return (
            <time dateTime={raw} title={raw} className="text-xs whitespace-nowrap text-ink/85 tabular-nums">
                {formatted}
            </time>
        );
    }

    const parts = formatted.split(' · ');
    const datePart = parts[0] ?? formatted;
    const timePart = parts[1] ?? '';

    return (
        <time
            dateTime={raw}
            title={raw}
            className="block text-xs leading-snug whitespace-nowrap text-ink/85 tabular-nums"
        >
            <span className="block">{datePart}</span>
            {timePart !== '' ? <span className="block text-[11px] text-muted">{timePart}</span> : null}
        </time>
    );
}

function ResourceValue({ job }: { job: JobItem }) {
    const id = trimmed(job.resource_id);

    if (id === '') {
        return <span className="text-muted">—</span>;
    }

    const type = trimmed(job.resource_type);
    const title = type === '' ? id : `${type}: ${id}`;

    return (
        <code title={title} className="font-mono text-xs text-ink/75 select-all">
            {shortId(id)}
        </code>
    );
}

function ErrorCode({ code }: { code: string }) {
    return (
        <code
            title={code}
            className="inline-block max-w-full rounded-[var(--r-sm)] border border-[color-mix(in_srgb,var(--danger)_26%,var(--border))] bg-[color-mix(in_srgb,var(--danger)_10%,var(--surface))] px-1.5 py-0.5 align-middle font-mono text-xs leading-snug font-medium break-all text-[var(--danger-ink)]"
        >
            {code}
        </code>
    );
}

function StepsValue({ job }: { job: JobItem }) {
    const label = jobStepsLabel(job);

    if (label === '—') {
        return <span className="text-muted">—</span>;
    }

    return (
        <span className="text-xs whitespace-nowrap text-ink/85 tabular-nums" title={`Langkah selesai: ${label}`}>
            {label}
        </span>
    );
}

function actionLabel(action: JobAction): string {
    return action === 'cancel' ? 'Batalkan' : 'Coba lagi';
}

function JobActionButtons({
    job,
    onAction,
    size,
}: {
    job: JobItem;
    onAction: JobsListProps['onAction'];
    size: 'sm' | 'md';
}) {
    const actions = knownJobActions(job);
    const short = shortId(job.id);

    return (
        <>
            {actions.map((action) => (
                <Button
                    key={action}
                    type="button"
                    variant={action === 'cancel' ? 'danger' : 'secondary'}
                    size={size}
                    onClick={() => onAction(job, action)}
                    aria-label={`${actionLabel(action)} job ${short}`}
                >
                    {actionLabel(action)}
                </Button>
            ))}
        </>
    );
}

export default function JobsList({ items, onAction }: JobsListProps) {
    return (
        <>
            <div className="hidden overflow-x-auto rounded-2xl border border-black/5 bg-white lg:block">
                <table className="w-full min-w-[920px] border-collapse text-left text-[13px]">
                    <caption className="sr-only">Daftar job operasional, terbaru lebih dulu</caption>
                    <thead>
                        <tr className="border-b border-black/5 text-xs font-medium text-muted">
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Jenis
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Job ID
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Status
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Dibuat
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Diperbarui
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Resource
                            </th>
                            <th scope="col" className="px-3 py-2.5 text-right font-medium">
                                Percobaan
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Kode error
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Langkah
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Aksi
                            </th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-black/5">
                        {items.map((job) => {
                            const actions = knownJobActions(job);
                            const code = trimmed(job.code);

                            return (
                                <tr key={jobKey(job)} className="align-middle transition-colors hover:bg-black/[0.02]">
                                    <td className="px-3 py-3">
                                        <JobKindBadge kind={job.kind} />
                                    </td>
                                    <td className="px-3 py-3">
                                        <code title={job.id} className="font-mono text-xs text-ink/80 select-all">
                                            {shortId(job.id)}
                                        </code>
                                    </td>
                                    <td className="px-3 py-3">
                                        <JobStatusBadge status={job.status} />
                                    </td>
                                    <td className="px-3 py-3">
                                        <JobTimestamp value={job.created_at} stacked />
                                    </td>
                                    <td className="px-3 py-3">
                                        <JobTimestamp value={job.updated_at} stacked />
                                    </td>
                                    <td className="px-3 py-3">
                                        <ResourceValue job={job} />
                                    </td>
                                    <td className="px-3 py-3 text-right text-xs text-ink/85 tabular-nums">
                                        {attemptsValue(job)}
                                    </td>
                                    <td className="max-w-[140px] px-3 py-3">
                                        {code !== '' ? (
                                            <ErrorCode code={code} />
                                        ) : (
                                            <span className="text-muted">—</span>
                                        )}
                                    </td>
                                    <td className="px-3 py-3">
                                        <StepsValue job={job} />
                                    </td>
                                    <td className="px-3 py-3">
                                        {actions.length > 0 ? (
                                            <div className="flex flex-wrap items-center gap-1.5">
                                                <JobActionButtons job={job} onAction={onAction} size="sm" />
                                            </div>
                                        ) : (
                                            <span className="text-xs text-muted">—</span>
                                        )}
                                    </td>
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </div>

            <ul className="flex flex-col gap-3 lg:hidden">
                {items.map((job) => {
                    const actions = knownJobActions(job);
                    const code = trimmed(job.code);

                    return (
                        <li key={jobKey(job)}>
                            <article className="flex flex-col gap-3 surface-inset p-4">
                                <div className="flex flex-wrap items-start justify-between gap-2">
                                    <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                                        <JobKindBadge kind={job.kind} />
                                        <JobStatusBadge status={job.status} />
                                    </div>
                                    <code title={job.id} className="font-mono text-xs text-ink/75 select-all">
                                        {shortId(job.id)}
                                    </code>
                                </div>

                                <dl className="grid grid-cols-2 gap-x-3 gap-y-2.5 text-xs">
                                    <div className="min-w-0">
                                        <dt className="text-muted">Dibuat</dt>
                                        <dd className="mt-0.5">
                                            <JobTimestamp value={job.created_at} />
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Diperbarui</dt>
                                        <dd className="mt-0.5">
                                            <JobTimestamp value={job.updated_at} />
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Resource</dt>
                                        <dd className="mt-0.5">
                                            <ResourceValue job={job} />
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Percobaan</dt>
                                        <dd className="mt-0.5 text-ink/85 tabular-nums">{attemptsValue(job)}</dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Langkah</dt>
                                        <dd className="mt-0.5">
                                            <StepsValue job={job} />
                                        </dd>
                                    </div>
                                    {code !== '' ? (
                                        <div className="min-w-0">
                                            <dt className="text-muted">Kode error</dt>
                                            <dd className="mt-0.5">
                                                <ErrorCode code={code} />
                                            </dd>
                                        </div>
                                    ) : null}
                                </dl>

                                {actions.length > 0 ? (
                                    <div className="flex flex-wrap items-center gap-2 border-t border-black/8 pt-3">
                                        <JobActionButtons job={job} onAction={onAction} size="md" />
                                    </div>
                                ) : null}
                            </article>
                        </li>
                    );
                })}
            </ul>
        </>
    );
}

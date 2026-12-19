import { formatDate } from '../../lib/format';
import type { ReadinessIssue, ReadinessReport } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';

interface PageReadinessPanelProps {
    report: ReadinessReport | null;
    checking: boolean;
    error: string | null;
    onCheckAgain: () => void;
    onFocusIssue: (issue: ReadinessIssue) => void;
}

export default function PageReadinessPanel({
    report,
    checking,
    error,
    onCheckAgain,
    onFocusIssue,
}: PageReadinessPanelProps) {
    const blockers = report?.issues.filter((issue) => issue.severity === 'blocker') ?? [];
    const warnings = report?.issues.filter((issue) => issue.severity !== 'blocker') ?? [];

    return (
        <section
            id="page-editor-readiness-panel"
            tabIndex={-1}
            aria-label="Kesiapan halaman"
            className="flex flex-col gap-3 card-surface p-5 sm:p-6"
        >
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Kesiapan halaman
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Pemeriksaan draft tersimpan sebelum publikasi: field, pengaturan, dataset, dan tautan.
                    </p>
                </div>
                {report ? (
                    <div className="flex flex-wrap items-center gap-2">
                        <Badge tone={report.status === 'ready' ? 'success' : 'danger'}>
                            {report.status === 'ready' ? 'Siap dipublikasikan' : 'Terblokir'}
                        </Badge>
                        <Badge tone="neutral">Draft rev {report.revision}</Badge>
                    </div>
                ) : null}
            </div>

            {error ? (
                <p role="alert" className="alert alert-danger">
                    {error}
                </p>
            ) : null}

            {checking && !report ? (
                <p role="status" className="surface-inset px-3 py-2.5 text-xs text-muted">
                    Memeriksa kesiapan halaman…
                </p>
            ) : null}

            {report ? (
                <>
                    <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted">
                        <span>
                            <span className="font-semibold text-ink/70">Blocker:</span> {blockers.length}
                        </span>
                        <span>
                            <span className="font-semibold text-ink/70">Peringatan:</span> {warnings.length}
                        </span>
                        <span>
                            <span className="font-semibold text-ink/70">Diperiksa:</span>{' '}
                            <time dateTime={report.checked_at}>{formatDate(report.checked_at) || '—'}</time>
                        </span>
                    </div>

                    {report.issues.length === 0 ? (
                        <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Tidak ada blocker atau peringatan. Draft siap dipublikasikan.
                        </p>
                    ) : (
                        <ul className="flex flex-col gap-2">
                            {report.issues.map((issue, index) => (
                                <li
                                    key={`${issue.code}-${index}`}
                                    className="flex flex-col gap-2 surface-inset p-3 sm:flex-row sm:items-start sm:justify-between"
                                >
                                    <div className="flex min-w-0 flex-col gap-1">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Badge tone={issue.severity === 'blocker' ? 'danger' : 'warning'}>
                                                {issue.severity === 'blocker' ? 'Blocker' : 'Peringatan'}
                                            </Badge>
                                            <code className="font-mono text-[11px] text-ink/80">{issue.code}</code>
                                            {issue.field_id ? (
                                                <span className="text-[11px] text-muted">
                                                    Field: <code className="font-mono">{issue.field_id}</code>
                                                </span>
                                            ) : null}
                                        </div>
                                        <p className="text-xs leading-relaxed text-ink/85">{issue.message}</p>
                                    </div>
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        size="sm"
                                        onClick={() => onFocusIssue(issue)}
                                    >
                                        Tuju
                                    </Button>
                                </li>
                            ))}
                        </ul>
                    )}
                </>
            ) : null}

            <div className="flex flex-wrap items-center gap-2">
                <Button type="button" variant="secondary" size="sm" onClick={onCheckAgain} disabled={checking}>
                    {checking ? 'Memeriksa kesiapan…' : report ? 'Periksa lagi' : 'Periksa kesiapan'}
                </Button>
            </div>
        </section>
    );
}

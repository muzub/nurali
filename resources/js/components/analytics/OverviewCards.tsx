import type { ReactNode } from 'react';

import { formatCount, safeCount } from '../../lib/analytics';
import type { ResponseOverview } from '../../types';

interface OverviewCardsProps {
    overview: ResponseOverview;
}

type StatTone = 'primary' | 'neutral' | 'warning' | 'info';

interface StatCard {
    label: string;
    value: number;
    caption: string;
    icon: ReactNode;
    tone: StatTone;
}

const iconToneClasses: Record<StatTone, string> = {
    primary:
        'border-[color-mix(in_srgb,var(--primary)_22%,var(--border))] bg-[color-mix(in_srgb,var(--primary)_10%,var(--surface))] text-primary',
    neutral: 'border-[var(--border)] bg-[var(--surface-2)] text-muted',
    warning:
        'border-[color-mix(in_srgb,var(--warning)_26%,var(--border))] bg-[color-mix(in_srgb,var(--warning)_10%,var(--surface))] text-[var(--warning-ink)]',
    info: 'border-[color-mix(in_srgb,var(--accent)_26%,var(--border))] bg-[color-mix(in_srgb,var(--accent)_10%,var(--surface))] text-accent-text',
};

const labelToneClasses: Record<StatTone, string> = {
    primary: 'text-primary',
    neutral: 'text-muted',
    warning: 'text-muted',
    info: 'text-muted',
};

const valueToneClasses: Record<StatTone, string> = {
    primary: 'text-primary',
    neutral: 'text-ink',
    warning: 'text-ink',
    info: 'text-ink',
};

function InboxIcon() {
    return (
        <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-[18px] w-[18px]"
        >
            <path d="M4 13h4l1.5 2.5h5L16 13h4" />
            <path d="M5.6 6.2 4 13v4.5A1.5 1.5 0 0 0 5.5 19h13a1.5 1.5 0 0 0 1.5-1.5V13l-1.6-6.8A2 2 0 0 0 16.5 4.7h-9a2 2 0 0 0-1.9 1.5Z" />
        </svg>
    );
}

function ClockIcon() {
    return (
        <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-[18px] w-[18px]"
        >
            <circle cx="12" cy="12" r="8.5" />
            <path d="M12 7.5V12l3 1.8" />
        </svg>
    );
}

function PageIcon() {
    return (
        <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-[18px] w-[18px]"
        >
            <rect x="4" y="5" width="16" height="14" rx="2.5" />
            <path d="M8 9.5h8M8 13h5" />
        </svg>
    );
}

function ClickIcon() {
    return (
        <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-[18px] w-[18px]"
        >
            <path d="M9 4.5v2.8M5.4 5.9l2 2M4 9.5h2.8" />
            <path d="m10.5 10.5 8.8 3.4-3.9 1.6-1.6 3.9-3.3-8.9Z" />
        </svg>
    );
}

export default function OverviewCards({ overview }: OverviewCardsProps) {
    const totalResponses = safeCount(overview.total_responses);
    const pending = safeCount(overview.actionable_pending);
    const activePages = Object.keys(overview.page_counts ?? {}).length;
    const totalClicks = (overview.time_series ?? []).reduce((sum, point) => sum + safeCount(point.clicks), 0);

    const cards: StatCard[] = [
        {
            label: 'Total respons',
            value: totalResponses,
            caption: 'Tidak termasuk data sample.',
            icon: <InboxIcon />,
            tone: 'primary',
        },
        {
            label: 'Menunggu tindakan',
            value: pending,
            caption: 'Respons tertunda yang dapat ditindaklanjuti.',
            icon: <ClockIcon />,
            tone: pending > 0 ? 'warning' : 'neutral',
        },
        {
            label: 'Halaman aktif',
            value: activePages,
            caption: 'Halaman dengan respons pada filter ini.',
            icon: <PageIcon />,
            tone: 'neutral',
        },
        {
            label: 'Total klik tautan',
            value: totalClicks,
            caption: 'Klik tautan pada periode terpilih.',
            icon: <ClickIcon />,
            tone: 'info',
        },
    ];

    return (
        <ul aria-label="Ringkasan insights" className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
            {cards.map((card) => (
                <li key={card.label} className="card-surface flex min-w-0 flex-col gap-3 p-5 sm:p-6">
                    <div className="flex items-start justify-between gap-3">
                        <p className={`text-sm leading-snug font-medium ${labelToneClasses[card.tone]}`}>
                            {card.label}
                        </p>
                        <span
                            aria-hidden="true"
                            className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--r-md)] border ${iconToneClasses[card.tone]}`}
                        >
                            {card.icon}
                        </span>
                    </div>
                    <p
                        className={`font-mono text-4xl leading-none font-bold tracking-[-0.02em] tabular-nums ${valueToneClasses[card.tone]}`}
                    >
                        {formatCount(card.value)}
                    </p>
                    <p className="text-xs leading-relaxed text-muted">{card.caption}</p>
                </li>
            ))}
        </ul>
    );
}

import type { ReactNode } from 'react';

type Tone = 'neutral' | 'success' | 'info' | 'warning' | 'danger' | 'primary';

const tones: Record<Tone, string> = {
    neutral: 'clay-badge-neutral',
    primary: 'clay-badge-primary',
    success: 'clay-badge-success',
    info: 'clay-badge-info',
    warning: 'clay-badge-warning',
    danger: 'clay-badge-danger',
};

export default function Badge({ tone = 'neutral', children }: { tone?: Tone; children: ReactNode }) {
    return <span className={`clay-badge ${tones[tone]}`}>{children}</span>;
}

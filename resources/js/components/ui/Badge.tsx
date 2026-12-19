import type { ReactNode } from 'react';

type Tone = 'neutral' | 'success' | 'info' | 'warning' | 'danger' | 'primary';

const tones: Record<Tone, string> = {
    neutral: 'badge-neutral',
    primary: 'badge-primary',
    success: 'badge-success',
    info: 'badge-info',
    warning: 'badge-warning',
    danger: 'badge-danger',
};

export default function Badge({ tone = 'neutral', children }: { tone?: Tone; children: ReactNode }) {
    return <span className={`badge ${tones[tone]}`}>{children}</span>;
}

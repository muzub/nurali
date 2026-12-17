import Badge from '../ui/Badge';

function statusPresentation(status: string): {
    tone: 'neutral' | 'success' | 'info' | 'warning';
    label: string;
} {
    if (status === 'Published') {
        return { tone: 'success', label: 'Published' };
    }

    if (status === 'Draft') {
        return { tone: 'warning', label: 'Draft' };
    }

    if (status === 'Inactive') {
        return { tone: 'neutral', label: 'Inactive' };
    }

    return { tone: 'neutral', label: status || '—' };
}

export default function MicrositeStatusBadge({ status }: { status: string }) {
    const presentation = statusPresentation(status);

    return <Badge tone={presentation.tone}>{presentation.label}</Badge>;
}

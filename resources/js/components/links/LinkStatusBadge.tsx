import type { Asset } from '../../types';
import Badge from '../ui/Badge';

function statusPresentation(status: Asset['status']): {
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

    return { tone: 'neutral', label: String(status) };
}

export default function LinkStatusBadge({ status }: { status: Asset['status'] }) {
    const presentation = statusPresentation(status);

    return <Badge tone={presentation.tone}>{presentation.label}</Badge>;
}

import type { PageAsset } from '../../types';
import Badge from '../ui/Badge';

function statusPresentation(status: PageAsset['status']): {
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

export default function PageStatusBadge({ status }: { status: PageAsset['status'] }) {
    const presentation = statusPresentation(status);

    return <Badge tone={presentation.tone}>{presentation.label}</Badge>;
}

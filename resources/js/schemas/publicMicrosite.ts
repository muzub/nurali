import { normalizeHexColor } from '../lib/micrositeTheme';
import type { PublicMicrositeDto } from '../types/microsites';
import { normalizeMicrositeContent } from './microsites';

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function asString(value: unknown, fallback = ''): string {
    return typeof value === 'string' ? value : fallback;
}

export function parsePublicMicrosite(value: unknown): PublicMicrositeDto | null {
    if (!isRecord(value)) {
        return null;
    }

    const micrositeId = asString(value.microsite_id);
    const slug = asString(value.slug);

    if (micrositeId === '' || slug === '') {
        return null;
    }

    const color = normalizeHexColor(asString(value.color)) ?? '#0f7a4f';
    const content = normalizeMicrositeContent(value.content, { accent: color });

    return {
        microsite_id: micrositeId,
        title: asString(value.title),
        description: asString(value.description),
        slug,
        version: typeof value.version === 'number' && Number.isFinite(value.version) ? value.version : 1,
        color,
        content,
        published_at: asString(value.published_at),
        protected: value.protected === true,
        locked: value.locked === true,
    };
}

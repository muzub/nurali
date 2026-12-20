import { isHttpUrl } from '../schemas/microsites';
import type { MicrositeMapBlock } from '../types/microsites';

export const MAP_QUERY_MAX = 160;
export const MAP_LABEL_MAX = 60;

const GENERIC_MAP_TITLES = new Set(['find us', 'location', 'map']);
const COORDINATE_DECIMAL = '-?\\d+\\.\\d+';
const AT_COORDINATES = new RegExp(`@(${COORDINATE_DECIMAL}),(${COORDINATE_DECIMAL})`);
const PAIR_PATTERN = new RegExp(`^(${COORDINATE_DECIMAL}),(${COORDINATE_DECIMAL})$`);

export interface ParsedGoogleMapsUrl {
    url: string;
    placeName: string;
    embedUrl: string;
}

export function isGenericMapTitle(value: string): boolean {
    return GENERIC_MAP_TITLES.has(value.trim().toLowerCase());
}

export function sanitizeMapQuery(value: string): string {
    return value
        .replace(/[<>&"'`\\]/g, ' ')
        .replace(/\s+/g, ' ')
        .trim()
        .slice(0, MAP_QUERY_MAX)
        .trim();
}

export function decodeMapPart(raw: string): string {
    const normalized = raw.replace(/\+/g, ' ');
    try {
        return decodeURIComponent(normalized);
    } catch {
        return normalized;
    }
}

function mapsEmbedUrl(query: string): string {
    return `https://www.google.com/maps?${new URLSearchParams({ q: query, output: 'embed' }).toString()}`;
}

function embedCandidate(raw: string): string {
    const srcMatch = raw.match(/\bsrc\s*=\s*["']([^"']+)["']/i);
    if (srcMatch?.[1]) {
        return srcMatch[1].trim();
    }
    const trimmed = raw.trim();
    if (
        trimmed.length >= 2 &&
        ((trimmed.startsWith('"') && trimmed.endsWith('"')) || (trimmed.startsWith("'") && trimmed.endsWith("'")))
    ) {
        return trimmed.slice(1, -1).trim();
    }
    return trimmed;
}

export function safeGoogleMapsEmbedUrl(raw: string): string {
    const candidate = embedCandidate(raw);
    if (candidate === '' || !/^https:\/\//i.test(candidate)) {
        return '';
    }
    let url: URL;
    try {
        url = new URL(candidate);
    } catch {
        return '';
    }
    if (url.protocol !== 'https:' || url.username !== '' || url.password !== '') {
        return '';
    }
    if (url.port !== '' && url.port !== '443') {
        return '';
    }
    const host = url.hostname.toLowerCase();
    if (!(host === 'google.com' || host.endsWith('.google.com'))) {
        return '';
    }
    if (!url.pathname.startsWith('/maps')) {
        return '';
    }
    const looksLikeEmbed = url.pathname.includes('/maps/embed') || url.searchParams.get('output') === 'embed';
    if (!looksLikeEmbed) {
        return '';
    }
    return url.toString();
}

function extractCoordinates(raw: string): { lat: string; lng: string } | null {
    const atMatch = raw.match(AT_COORDINATES);
    if (atMatch?.[1] && atMatch[2]) {
        return { lat: atMatch[1], lng: atMatch[2] };
    }
    const queryString = raw.split('#')[0]?.split('?')[1] ?? '';
    for (const pair of queryString.split('&')) {
        const [rawKey, rawValue = ''] = pair.split('=');
        const key = decodeMapPart(rawKey);
        if (key !== 'q' && key !== 'll') {
            continue;
        }
        const value = decodeMapPart(rawValue).trim();
        const match = value.match(PAIR_PATTERN);
        if (match?.[1] && match[2]) {
            return { lat: match[1], lng: match[2] };
        }
    }
    return null;
}

function queryParam(raw: string, names: string[]): string {
    const queryString = raw.split('#')[0]?.split('?')[1] ?? '';
    for (const pair of queryString.split('&')) {
        const [rawKey, rawValue = ''] = pair.split('=');
        const key = decodeMapPart(rawKey);
        if (!names.includes(key)) {
            continue;
        }
        const value = decodeMapPart(rawValue).trim();
        if (value !== '') {
            return value;
        }
    }
    return '';
}

function extractPlaceFromPath(path: string): string {
    for (const marker of ['/place/', '/search/']) {
        const index = path.indexOf(marker);
        if (index === -1) {
            continue;
        }
        const rest = path.slice(index + marker.length);
        const end = rest.search(marker === '/place/' ? /[/@?#]/ : /[/?#]/);
        const segment = end === -1 ? rest : rest.slice(0, end);
        const decoded = decodeMapPart(segment).trim();
        if (decoded !== '') {
            return decoded;
        }
    }
    return '';
}

export function parseGoogleMapsUrl(raw: string): ParsedGoogleMapsUrl {
    const trimmed = raw.trim();
    if (trimmed === '') {
        return { url: '', placeName: '', embedUrl: '' };
    }
    const directEmbed = safeGoogleMapsEmbedUrl(trimmed);
    if (directEmbed !== '') {
        const q = new URL(directEmbed).searchParams.get('q')?.trim() ?? '';
        const place = q !== '' && !PAIR_PATTERN.test(q) ? sanitizeMapQuery(q) : '';
        return { url: directEmbed, placeName: place, embedUrl: directEmbed };
    }
    if (/^https?:\/\//i.test(trimmed)) {
        let url: URL;
        try {
            url = new URL(trimmed);
        } catch {
            return { url: trimmed, placeName: '', embedUrl: '' };
        }
        if (url.protocol !== 'http:' && url.protocol !== 'https:') {
            return { url: '', placeName: '', embedUrl: '' };
        }
        const pathPlace = extractPlaceFromPath(url.pathname);
        const coordinates = extractCoordinates(trimmed);
        const queryPlace = queryParam(trimmed, ['q', 'query']) || queryParam(trimmed, ['daddr']);
        const queryIsCoordinate = PAIR_PATTERN.test(queryPlace.trim());
        const placeName = sanitizeMapQuery(pathPlace !== '' ? pathPlace : queryIsCoordinate ? '' : queryPlace);
        const embedUrl =
            placeName !== ''
                ? mapsEmbedUrl(placeName)
                : coordinates
                  ? mapsEmbedUrl(`${coordinates.lat},${coordinates.lng}`)
                  : '';
        return { url: trimmed, placeName, embedUrl };
    }
    const freeText = sanitizeMapQuery(decodeMapPart(trimmed));
    if (freeText === '') {
        return { url: '', placeName: '', embedUrl: '' };
    }
    return { url: '', placeName: freeText, embedUrl: mapsEmbedUrl(freeText) };
}

function fallbackMapParts(
    block: Pick<MicrositeMapBlock, 'title' | 'address' | 'map_query'>,
    dropGenericTitle: boolean,
) {
    const title = sanitizeMapQuery(block.title);
    const address = sanitizeMapQuery(block.address);
    const query = sanitizeMapQuery(block.map_query);
    const parts: string[] = [];
    if (title !== '' && !(dropGenericTitle && isGenericMapTitle(title))) {
        parts.push(title);
    }
    if (address !== '') {
        parts.push(address);
    } else if (query !== '') {
        parts.push(query);
    }
    return parts;
}

export function mapEmbedUrl(block: Pick<MicrositeMapBlock, 'title' | 'address' | 'map_query' | 'url'>): string {
    const direct = safeGoogleMapsEmbedUrl(block.url);
    if (direct !== '') {
        return direct;
    }
    const parsed = parseGoogleMapsUrl(block.url);
    if (parsed.embedUrl !== '') {
        return parsed.embedUrl;
    }
    const parts = fallbackMapParts(block, true);
    return parts.length > 0 ? mapsEmbedUrl(parts.join(', ')) : '';
}

export function mapOpenUrl(block: Pick<MicrositeMapBlock, 'title' | 'address' | 'map_query' | 'url'>): string {
    const candidate = block.url.trim();
    if (candidate !== '' && isHttpUrl(candidate)) {
        return candidate;
    }
    const parts = fallbackMapParts(block, false);
    if (parts.length === 0) {
        return '';
    }
    return `https://www.google.com/maps/search/?api=1&query=${encodeURIComponent(parts.join(', '))}`;
}

export function mapLinkLabel(block: Pick<MicrositeMapBlock, 'map_label'>): string {
    const label = sanitizeMapQuery(block.map_label).slice(0, MAP_LABEL_MAX).trim();
    return label !== '' ? label : 'Buka di Google Maps';
}

export function mapLocationLine(block: Pick<MicrositeMapBlock, 'address' | 'map_query'>): string {
    return sanitizeMapQuery(block.address) || sanitizeMapQuery(block.map_query);
}

export function isShortGoogleMapsLink(raw: string): boolean {
    const value = raw.trim().toLowerCase();
    return value.includes('maps.app.goo.gl') || value.includes('goo.gl/maps');
}

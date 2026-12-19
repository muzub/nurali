import type { ReadinessReport } from '../types';

function readXsrfToken(): string | null {
    if (typeof document === 'undefined') {
        return null;
    }
    const entry = document.cookie
        .split(';')
        .map((part) => part.trim())
        .find((part) => part.startsWith('XSRF-TOKEN='));
    if (!entry) {
        return null;
    }
    try {
        return decodeURIComponent(entry.slice('XSRF-TOKEN='.length));
    } catch {
        return entry.slice('XSRF-TOKEN='.length);
    }
}

export async function checkPageReadiness(
    assetId: string,
    expectedRevision: number,
    fingerprint?: string,
): Promise<ReadinessReport> {
    const headers: Record<string, string> = {
        Accept: 'application/json',
        'Content-Type': 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
    };
    const xsrf = readXsrfToken();
    if (xsrf) {
        headers['X-XSRF-TOKEN'] = xsrf;
    }
    const response = await fetch(`/pages/${encodeURIComponent(assetId)}/readiness`, {
        method: 'POST',
        credentials: 'same-origin',
        headers,
        body: JSON.stringify({
            expectedRevision,
            ...(fingerprint && fingerprint !== '' ? { fingerprint } : {}),
        }),
    });
    if (!response.ok) {
        let message = 'Kesiapan halaman gagal diperiksa. Coba lagi.';
        try {
            const body = (await response.json()) as { message?: unknown };
            if (typeof body.message === 'string' && body.message.trim() !== '') {
                message = body.message.trim();
            }
        } catch {
            // Keep the fallback message when the error body is not JSON.
        }
        throw new Error(message);
    }
    return (await response.json()) as ReadinessReport;
}

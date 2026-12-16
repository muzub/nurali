export function formatBytes(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) {
        return '0 B';
    }

    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
    const value = bytes / 1024 ** exponent;
    const rounded = exponent === 0 ? Math.round(value) : Math.round(value * 10) / 10;

    return `${rounded} ${units[exponent]}`;
}

export function exportFormatLabel(format: string): string {
    const normalized = format.trim().toUpperCase();

    return normalized === '' ? 'CSV' : normalized;
}

function roundTo2(value: number): number {
    return Math.round(value * 100) / 100;
}

export function fitDashboardImage(
    canvas: { width: number; height: number },
    available: { widthMm: number; heightMm: number },
): { width: number; height: number } {
    const scale = Math.min(
        available.widthMm / Math.max(1, canvas.width),
        available.heightMm / Math.max(1, canvas.height),
    );
    const safeScale = Number.isFinite(scale) && scale > 0 ? scale : 0;

    return {
        width: roundTo2(Math.max(0, canvas.width) * safeScale),
        height: roundTo2(Math.max(0, canvas.height) * safeScale),
    };
}

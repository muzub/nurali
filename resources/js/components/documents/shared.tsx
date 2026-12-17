import type { ReactNode } from 'react';

import Button from '../ui/Button';

export const documentCardClasses = 'rounded-3xl border border-black/5 bg-white p-6 shadow-card';

export const documentSelectClasses = 'select-field h-11';

const LETTERHEAD_ERROR_KEYS = [
    'layout',
    'logo_size',
    'border_style',
    'preset',
    'logo_left_asset_id',
    'logo_right_asset_id',
    'line1',
    'line2',
    'line3',
    'banner_width_mm',
    'banner_height_mm',
    'banner_top_mm',
] as const;

export function letterheadErrorsFrom(
    errors: Record<string, string | undefined>,
    prefix: string,
): Record<string, string | undefined> {
    const result: Record<string, string | undefined> = {};

    for (const key of LETTERHEAD_ERROR_KEYS) {
        result[key] = errors[`${prefix}.${key}`];
    }

    return result;
}

export function DocumentSection({
    title,
    description,
    actions,
    children,
}: {
    title: string;
    description?: string;
    actions?: ReactNode;
    children: ReactNode;
}) {
    return (
        <section className={documentCardClasses}>
            <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        {title}
                    </h2>
                    {description ? <p className="mt-1 text-xs leading-relaxed text-muted">{description}</p> : null}
                </div>
                {actions ? <div className="flex shrink-0 items-center gap-2">{actions}</div> : null}
            </div>
            {children}
        </section>
    );
}

export function DocumentErrorBanner({
    message,
    conflict = false,
    onReload,
}: {
    message?: string | null;
    conflict?: boolean;
    onReload?: () => void;
}) {
    if (!message) {
        return null;
    }

    return (
        <div
            role="alert"
            className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-800"
        >
            <p className="leading-relaxed">{message}</p>
            {conflict && onReload ? (
                <div>
                    <Button type="button" variant="secondary" size="sm" onClick={onReload}>
                        Muat ulang halaman
                    </Button>
                </div>
            ) : null}
        </div>
    );
}

export function DocumentCheckbox({
    id,
    label,
    description,
    checked,
    onChange,
    disabled = false,
}: {
    id: string;
    label: string;
    description?: string;
    checked: boolean;
    onChange: (checked: boolean) => void;
    disabled?: boolean;
}) {
    return (
        <label
            htmlFor={id}
            className={`flex items-start gap-2.5 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 ${
                disabled ? 'cursor-not-allowed opacity-60' : 'cursor-pointer'
            }`}
        >
            <input
                id={id}
                type="checkbox"
                checked={checked}
                onChange={(event) => onChange(event.target.checked)}
                disabled={disabled}
                className="mt-0.5 h-4 w-4 shrink-0 accent-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
            />
            <span className="flex min-w-0 flex-col">
                <span className="text-sm font-medium text-ink">{label}</span>
                {description ? <span className="text-xs leading-relaxed text-muted">{description}</span> : null}
            </span>
        </label>
    );
}

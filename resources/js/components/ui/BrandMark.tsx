export default function BrandMark({ size = 'md' }: { size?: 'sm' | 'md' }) {
    const dimension = size === 'sm' ? 'h-9 w-9 text-base' : 'h-10 w-10 text-lg';
    return (
        <span
            aria-hidden="true"
            className={`flex ${dimension} shrink-0 items-center justify-center rounded-[var(--r-md)] border border-[color-mix(in_srgb,var(--accent)_78%,var(--text))] bg-accent font-display text-accent-contrast shadow-sm`}
        >
            N
        </span>
    );
}

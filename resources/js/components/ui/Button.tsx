import type { ButtonHTMLAttributes } from 'react';

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';
type Size = 'sm' | 'md';

const variants: Record<Variant, string> = {
    primary: 'bg-primary text-white hover:bg-primary-hover border-transparent shadow-sm',
    secondary: 'bg-white text-ink border-line hover:border-focus hover:bg-canvas',
    ghost: 'bg-transparent text-ink border-transparent hover:bg-line/60',
    danger: 'bg-white text-rose-700 border-rose-200 hover:bg-rose-50',
};

const sizes: Record<Size, string> = {
    sm: 'h-8 px-3 text-xs',
    md: 'h-10 px-4 text-sm',
};

export function buttonClasses(variant: Variant = 'primary', size: Size = 'md', extra = ''): string {
    return [
        'inline-flex items-center justify-center gap-2 rounded-lg border font-medium transition-colors',
        'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus',
        'disabled:cursor-not-allowed disabled:opacity-60',
        variants[variant],
        sizes[size],
        extra,
    ].join(' ');
}

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
    variant?: Variant;
    size?: Size;
}

export default function Button({
    variant = 'primary',
    size = 'md',
    className = '',
    type = 'button',
    ...props
}: ButtonProps) {
    return <button type={type} className={buttonClasses(variant, size, className)} {...props} />;
}

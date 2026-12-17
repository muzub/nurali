import type { ButtonHTMLAttributes } from 'react';

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';
type Size = 'sm' | 'md';

const variants: Record<Variant, string> = {
    primary:
        'border-transparent bg-primary text-white shadow-[0_1px_2px_rgba(0,0,0,0.12),inset_0_1px_0_rgba(255,255,255,0.14)] hover:bg-primary-hover hover:shadow-[0_6px_18px_-6px_rgba(15,122,79,0.55)]',
    secondary: 'border-transparent bg-black/[0.055] text-ink hover:bg-black/[0.085]',
    ghost: 'border-transparent bg-transparent text-ink/80 hover:bg-black/[0.05] hover:text-ink',
    danger: 'border-transparent bg-rose-50 text-rose-700 hover:bg-rose-100',
};

const sizes: Record<Size, string> = {
    sm: 'h-9 px-4 text-[13px]',
    md: 'h-11 px-5 text-[15px]',
};

export function buttonClasses(variant: Variant = 'primary', size: Size = 'md', extra = ''): string {
    return [
        'inline-flex shrink-0 items-center justify-center gap-2 rounded-full border font-medium whitespace-nowrap',
        'transition-[background-color,box-shadow,color,transform] duration-200 ease-apple',
        'active:scale-[0.98]',
        'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus',
        'disabled:pointer-events-none disabled:opacity-50',
        'no-underline',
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

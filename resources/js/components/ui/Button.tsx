import type { ButtonHTMLAttributes } from 'react';

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';
type Size = 'sm' | 'md';

const variants: Record<Variant, string> = {
    primary: 'btn-clay-primary',
    secondary: 'btn-clay-secondary',
    ghost: 'btn-clay-ghost',
    danger: 'btn-clay-danger',
};

const sizes: Record<Size, string> = {
    sm: 'btn-clay-sm',
    md: 'btn-clay-md',
};

export function buttonClasses(variant: Variant = 'primary', size: Size = 'md', extra = ''): string {
    return ['btn-clay', variants[variant], sizes[size], extra].join(' ').trim();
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

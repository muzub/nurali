import type { ButtonHTMLAttributes } from 'react';

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger' | 'accent';
type Size = 'sm' | 'md';

const variants: Record<Variant, string> = {
    primary: 'btn-primary',
    secondary: 'btn-secondary',
    ghost: 'btn-ghost',
    danger: 'btn-danger',
    accent: 'btn-accent',
};

const sizes: Record<Size, string> = {
    sm: 'btn-sm',
    md: 'btn-md',
};

export function buttonClasses(variant: Variant = 'primary', size: Size = 'md', extra = ''): string {
    return ['btn', variants[variant], sizes[size], extra].join(' ').trim();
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

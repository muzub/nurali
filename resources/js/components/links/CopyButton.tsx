import { useEffect, useRef, useState } from 'react';

import Button from '../ui/Button';

type CopyStatus = 'idle' | 'copied' | 'failed';

interface CopyButtonProps {
    text: string;
    label?: string;
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    size?: 'sm' | 'md';
    className?: string;
}

async function copyToClipboard(text: string): Promise<boolean> {
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
        try {
            await navigator.clipboard.writeText(text);
            return true;
        } catch {
            // Fall through to the legacy textarea fallback when clipboard access is denied.
        }
    }

    if (typeof document === 'undefined') {
        return false;
    }

    let textarea: HTMLTextAreaElement | null = null;

    try {
        textarea = document.createElement('textarea');
        textarea.value = text;
        textarea.setAttribute('readonly', '');
        textarea.style.position = 'fixed';
        textarea.style.top = '-9999px';
        textarea.style.opacity = '0';
        document.body.appendChild(textarea);
        textarea.focus();
        textarea.select();

        return document.execCommand('copy');
    } catch {
        return false;
    } finally {
        if (textarea?.parentNode) {
            textarea.parentNode.removeChild(textarea);
        }
    }
}

export default function CopyButton({
    text,
    label = 'Salin URL',
    variant = 'secondary',
    size = 'sm',
    className = '',
}: CopyButtonProps) {
    const [status, setStatus] = useState<CopyStatus>('idle');
    const timeoutRef = useRef<number | null>(null);

    useEffect(() => {
        return () => {
            if (timeoutRef.current !== null) {
                window.clearTimeout(timeoutRef.current);
            }
        };
    }, []);

    async function handleCopy() {
        const ok = await copyToClipboard(text);

        setStatus(ok ? 'copied' : 'failed');

        if (timeoutRef.current !== null) {
            window.clearTimeout(timeoutRef.current);
        }

        timeoutRef.current = window.setTimeout(() => setStatus('idle'), 2000);
    }

    return (
        <Button type="button" variant={variant} size={size} className={className} onClick={() => void handleCopy()}>
            {status === 'copied' ? 'Tersalin' : status === 'failed' ? 'Gagal menyalin' : label}
        </Button>
    );
}

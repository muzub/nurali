import type { ReactNode } from 'react';

export const MICRO_ICON_GROUPS: { label: string; icons: string[] }[] = [
    { label: 'Umum', icons: ['globe', 'link', 'external-link', 'mail', 'phone', 'map-pin', 'calendar', 'clock'] },
    { label: 'Komunikasi', icons: ['message-circle', 'whatsapp', 'send', 'at-sign', 'chat'] },
    { label: 'Media', icons: ['instagram', 'youtube', 'facebook', 'linkedin', 'twitter', 'camera', 'music', 'video'] },
    { label: 'Komunitas', icons: ['users', 'briefcase', 'heart', 'star'] },
];

const ICON_NAMES = new Set(MICRO_ICON_GROUPS.flatMap((group) => group.icons));

export function isMicroIconName(name: string): boolean {
    return ICON_NAMES.has(name.trim().toLowerCase());
}

export function resolveSocialIcon(item: { platform: string; icon?: string | null }): string {
    const explicit = (item.icon ?? '').trim().toLowerCase();
    if (ICON_NAMES.has(explicit)) {
        return explicit;
    }
    const platform = item.platform.trim().toLowerCase();
    if (platform.includes('instagram')) return 'instagram';
    if (platform.includes('whatsapp') || platform.includes('wa')) return 'whatsapp';
    if (platform.includes('youtube') || platform.includes('video')) return 'youtube';
    if (platform.includes('linkedin')) return 'linkedin';
    if (platform.includes('facebook')) return 'facebook';
    if (platform === 'x' || platform.includes('twitter')) return 'twitter';
    if (platform.includes('mail') || platform.includes('email') || platform.includes('surat')) return 'mail';
    if (platform.includes('phone') || platform.includes('tel') || platform.includes('telepon')) return 'phone';
    if (platform.includes('web') || platform.includes('situs') || platform.includes('website')) return 'globe';
    return 'link';
}

const ICON_PATHS: Record<string, ReactNode> = {
    globe: (
        <>
            <circle cx="12" cy="12" r="8.5" />
            <path d="M3.5 12h17M12 3.5c2.6 2.4 4 5.3 4 8.5s-1.4 6.1-4 8.5c-2.6-2.4-4-5.3-4-8.5s1.4-6.1 4-8.5Z" />
        </>
    ),
    link: (
        <>
            <path d="M10 13.5a4 4 0 0 0 5.7 0l2.6-2.6a4 4 0 0 0-5.7-5.7L11.2 6.6" />
            <path d="M14 10.5a4 4 0 0 0-5.7 0l-2.6 2.6a4 4 0 0 0 5.7 5.7l1.4-1.4" />
        </>
    ),
    'external-link': (
        <>
            <path d="M14 4.5h5.5V10M19 5l-8 8" />
            <path d="M18 14v4a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 4 18V7a1.5 1.5 0 0 1 1.5-1.5h4" />
        </>
    ),
    mail: (
        <>
            <rect x="3.5" y="5.5" width="17" height="13" rx="2.5" />
            <path d="m4.5 7.5 7.5 5.5 7.5-5.5" />
        </>
    ),
    phone: (
        <path d="M6.8 4.5h2.6l1.3 3.9-1.8 1.2a11.4 11.4 0 0 0 5.5 5.5l1.2-1.8 3.9 1.3v2.6a1.7 1.7 0 0 1-1.9 1.7A15.5 15.5 0 0 1 5.1 6.4a1.7 1.7 0 0 1 1.7-1.9Z" />
    ),
    'map-pin': (
        <>
            <path d="M12 21s7-5.4 7-11a7 7 0 1 0-14 0c0 5.6 7 11 7 11Z" />
            <circle cx="12" cy="10" r="2.5" />
        </>
    ),
    calendar: (
        <>
            <rect x="4" y="5.5" width="16" height="14.5" rx="2.5" />
            <path d="M8 3.5v4M16 3.5v4M4 10h16" />
        </>
    ),
    clock: (
        <>
            <circle cx="12" cy="12" r="8.5" />
            <path d="M12 7.5V12l3 2" />
        </>
    ),
    'message-circle': <path d="M20 11.6a8 8 0 0 1-11.9 7L4 20l1.5-4A8 8 0 1 1 20 11.6Z" />,
    whatsapp: (
        <>
            <path d="M20 11.6a8 8 0 0 1-11.9 7L4 20l1.5-4A8 8 0 1 1 20 11.6Z" />
            <path d="M9.2 8.4c.2-.3.4-.3.6-.3h.4c.2 0 .4 0 .6.4l.7 1.6c.1.2.1.4 0 .6l-.5.7c-.2.2-.2.3 0 .6a6 6 0 0 0 2.6 2.3c.2.2.4.1.6 0l.7-.8c.2-.2.4-.2.6-.1l1.6.8c.4.2.4.4.4.6 0 .5-.4 1.4-1.1 1.7-.6.3-1.4.4-2.3.1a9 9 0 0 1-4.3-2.7 7.8 7.8 0 0 1-1.6-3c-.2-.9 0-1.7.4-2.3Z" />
        </>
    ),
    send: <path d="M20.5 3.5 3.5 10l6 2.3 2.4 6.2 8.6-15ZM9.5 12.3l11-8.8" />,
    'at-sign': (
        <>
            <circle cx="12" cy="12" r="3.6" />
            <path d="M15.6 8.4v4.3a2.7 2.7 0 0 0 5.4 0V12a9 9 0 1 0-3.5 7.2" />
        </>
    ),
    chat: (
        <>
            <path d="M4 5.5h16v10H9l-5 4v-14Z" />
            <path d="M8 9.5h8M8 12.5h5" />
        </>
    ),
    instagram: (
        <>
            <rect x="4" y="4" width="16" height="16" rx="4.5" />
            <circle cx="12" cy="12" r="3.6" />
            <circle cx="16.8" cy="7.2" r="0.9" fill="currentColor" stroke="none" />
        </>
    ),
    youtube: (
        <>
            <rect x="3" y="6" width="18" height="12" rx="3.5" />
            <path d="m10.3 9.2 4.6 2.8-4.6 2.8V9.2Z" />
        </>
    ),
    facebook: (
        <path d="M14.5 8.5h2V5.2h-2.3c-2.3 0-3.7 1.4-3.7 3.8V11H8v3.2h2.5V21h3.3v-6.8h2.5l.5-3.2h-3V9.4c0-.6.2-.9.7-.9Z" />
    ),
    linkedin: (
        <>
            <rect x="4" y="4" width="16" height="16" rx="3" />
            <path d="M8 10v6M8 7.5v.1M11.5 16v-3.2a2 2 0 0 1 4 0V16M11.5 10v1" />
        </>
    ),
    twitter: <path d="M4.5 4.5 19.5 19.5M19.5 4.5 4.5 19.5" />,
    camera: (
        <>
            <path d="M4 8.5h3l1.5-2h7l1.5 2h3v10H4v-10Z" />
            <circle cx="12" cy="13.5" r="3.2" />
        </>
    ),
    music: (
        <>
            <path d="M9 18V6l10-2v12" />
            <circle cx="6.5" cy="18" r="2.5" />
            <circle cx="16.5" cy="16" r="2.5" />
        </>
    ),
    video: (
        <>
            <rect x="3.5" y="6.5" width="12" height="11" rx="2.5" />
            <path d="m15.5 10.5 5-2.5v8l-5-2.5" />
        </>
    ),
    users: (
        <>
            <circle cx="9" cy="9" r="3" />
            <path d="M3.5 19c.4-3 2.6-4.8 5.5-4.8s5.1 1.8 5.5 4.8" />
            <path d="M15.5 6.5a2.7 2.7 0 0 1 0 5.3M17 14.5c2 .4 3.2 1.9 3.5 4.5" />
        </>
    ),
    briefcase: (
        <>
            <rect x="3.5" y="7.5" width="17" height="11" rx="2.5" />
            <path d="M9 7.5V6a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 6v1.5M3.5 12.5h17" />
        </>
    ),
    heart: <path d="M12 20s-7-4.5-7-9.5A4 4 0 0 1 12 7.8 4 4 0 0 1 19 10.5c0 5-7 9.5-7 9.5Z" />,
    star: <path d="m12 4 2.4 5 5.6.8-4 3.9.9 5.5L12 16.6 7.1 19.2l1-5.5-4-3.9 5.5-.8L12 4Z" />,
};

export function MicroIcon({ name, className = 'h-4 w-4' }: { name: string; className?: string }) {
    const key = name.trim().toLowerCase();
    const path = ICON_PATHS[key] ?? ICON_PATHS.link;
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden="true"
        >
            {path}
        </svg>
    );
}

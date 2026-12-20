import { useEffect, useState, type FormEvent, type ReactNode } from 'react';

import { mapEmbedUrl, mapLinkLabel, mapLocationLine, mapOpenUrl } from '../../lib/micrositeMap';
import {
    accentForSurface,
    DEFAULT_MICROSITE_ACCENT,
    heroGradient,
    normalizeHexColor,
    PUBLIC_THEMES,
    readableTextOn,
    resolveMicrositeThemeStyle,
    type PublicThemeTokens,
} from '../../lib/micrositeTheme';
import { useThemeRevision } from '../../lib/theme';
import { isBasicEmail, isHttpUrl } from '../../schemas/microsites';
import { parseApiError } from '../../schemas/publicPage';
import { parsePublicMicrosite } from '../../schemas/publicMicrosite';
import Button from '../ui/Button';
import { MicroIcon, resolveSocialIcon } from './micro-icons';
import type {
    MicrositeBlock,
    MicrositeContactBlock,
    MicrositeFaqBlock,
    MicrositeHeroBlock,
    MicrositeLinksBlock,
    MicrositeMapBlock,
    MicrositeSocialItem,
    MicrositeStatsBlock,
    MicrositeTextBlock,
    MicrositeThemeStyle,
    PublicMicrositeDto,
} from '../../types';

interface ViewTheme {
    style: MicrositeThemeStyle;
    accent: string;
    /** Accent adjusted for text/icon use on the theme's card surface. */
    accentInk: string;
    /** Text color with best contrast directly on the accent fill. */
    accentText: string;
    tokens: PublicThemeTokens;
}

function buildViewTheme(microsite: PublicMicrositeDto, resolvedTheme: 'light' | 'dark'): ViewTheme {
    const style = resolveMicrositeThemeStyle(microsite.content.theme.style);
    const tokens = PUBLIC_THEMES[style];
    const accent =
        normalizeHexColor(microsite.content.theme.accent) ??
        normalizeHexColor(microsite.color) ??
        DEFAULT_MICROSITE_ACCENT;
    // The minimal preset follows the app canvas/surface tokens, so accent text must be
    // evaluated against the active dark surface; warm/bold keep their fixed palettes.
    const surfaceHex = style === 'minimal' && resolvedTheme === 'dark' ? '#111f36' : tokens.surfaceHex;

    return {
        style,
        accent,
        accentInk: accentForSurface(accent, surfaceHex),
        accentText: readableTextOn(accent),
        tokens,
    };
}

function SvgIcon({ children, className = 'h-4 w-4' }: { children: ReactNode; className?: string }) {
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
            {children}
        </svg>
    );
}

const icons = {
    pin: (
        <SvgIcon>
            <path d="M12 21s7-5.4 7-11a7 7 0 1 0-14 0c0 5.6 7 11 7 11Z" />
            <circle cx="12" cy="10" r="2.5" />
        </SvgIcon>
    ),
    mail: (
        <SvgIcon>
            <rect x="3.5" y="5.5" width="17" height="13" rx="2.5" />
            <path d="m4.5 7.5 7.5 5.5 7.5-5.5" />
        </SvgIcon>
    ),
    phone: (
        <SvgIcon>
            <path d="M6.8 4.5h2.6l1.3 3.9-1.8 1.2a11.4 11.4 0 0 0 5.5 5.5l1.2-1.8 3.9 1.3v2.6a1.7 1.7 0 0 1-1.9 1.7A15.5 15.5 0 0 1 5.1 6.4a1.7 1.7 0 0 1 1.7-1.9Z" />
        </SvgIcon>
    ),
    globe: (
        <SvgIcon>
            <circle cx="12" cy="12" r="8.5" />
            <path d="M3.5 12h17M12 3.5c2.6 2.4 4 5.3 4 8.5s-1.4 6.1-4 8.5c-2.6-2.4-4-5.3-4-8.5s1.4-6.1 4-8.5Z" />
        </SvgIcon>
    ),
    instagram: (
        <SvgIcon>
            <rect x="4" y="4" width="16" height="16" rx="4.5" />
            <circle cx="12" cy="12" r="3.6" />
            <circle cx="16.8" cy="7.2" r="0.9" fill="currentColor" stroke="none" />
        </SvgIcon>
    ),
    whatsapp: (
        <SvgIcon>
            <path d="M20 11.6a8 8 0 0 1-11.9 7L4 20l1.5-4A8 8 0 1 1 20 11.6Z" />
            <path d="M9.2 8.4c.2-.3.4-.3.6-.3h.4c.2 0 .4 0 .6.4l.7 1.6c.1.2.1.4 0 .6l-.5.7c-.1.2-.2.3 0 .6a6 6 0 0 0 2.6 2.3c.3.2.5.1.6 0l.7-.8c.2-.2.4-.2.6-.1l1.6.8c.4.2.4.4.4.6 0 .5-.4 1.4-1.1 1.7-.6.3-1.4.4-2.3.1a9 9 0 0 1-4.3-2.7 7.8 7.8 0 0 1-1.6-3c-.2-.9 0-1.7.4-2.3Z" />
        </SvgIcon>
    ),
    arrowUpRight: (
        <SvgIcon>
            <path d="M7.5 16.5 16.5 7.5M9 7.5h7.5V15" />
        </SvgIcon>
    ),
    chevronDown: (
        <SvgIcon>
            <path d="m6.5 9.5 5.5 5.5 5.5-5.5" />
        </SvgIcon>
    ),
};

function initialsFor(name: string, fallback: string): string {
    const source = name.trim() || fallback.trim() || 'N';
    const words = source.split(/\s+/).filter(Boolean).slice(0, 2);
    const initials = words.map((word) => Array.from(word)[0]?.toUpperCase() ?? '').join('');

    return initials || 'N';
}

function ProfileAvatar({
    url,
    name,
    fallback,
    accent,
    accentText,
}: {
    url: string;
    name: string;
    fallback: string;
    accent: string;
    accentText: string;
}) {
    const [failed, setFailed] = useState(false);

    useEffect(() => {
        setFailed(false);
    }, [url]);

    const trimmed = url.trim();
    const usable =
        trimmed !== '' &&
        (isHttpUrl(trimmed) || trimmed.startsWith('/api/v1/public/microsites/')) &&
        !trimmed.startsWith('//') &&
        !failed;

    if (usable) {
        return (
            <img
                src={trimmed}
                alt=""
                loading="lazy"
                referrerPolicy="no-referrer"
                onError={() => setFailed(true)}
                className="h-20 w-20 shrink-0 rounded-[var(--r-lg)] border border-[var(--border)] object-cover shadow-sm sm:h-24 sm:w-24"
            />
        );
    }

    return (
        <span
            aria-hidden="true"
            className="flex h-20 w-20 shrink-0 items-center justify-center rounded-[var(--r-lg)] font-display text-4xl shadow-sm sm:h-24 sm:w-24"
            style={{ backgroundColor: accent, color: accentText }}
        >
            {initialsFor(name, fallback)}
        </span>
    );
}

function BlockHeading({ title, tokens }: { title: string; tokens: PublicThemeTokens }) {
    const trimmed = title.trim();

    if (trimmed === '') {
        return null;
    }

    return (
        <h2
            className={`font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] break-words sm:text-[26px] ${tokens.heading}`}
        >
            {trimmed}
        </h2>
    );
}

function HeroBlockView({ block, theme }: { block: MicrositeHeroBlock; theme: ViewTheme }) {
    const { accent, accentText, style } = theme;
    const [imageFailed, setImageFailed] = useState(false);
    const imageUrl = block.image_url.trim();

    useEffect(() => {
        setImageFailed(false);
    }, [imageUrl]);

    const title = block.title.trim();
    const subtitle = block.subtitle.trim();
    const ctaLabel = block.cta_label.trim();
    const ctaUrl = block.cta_url.trim();
    const hasCta = ctaLabel !== '' && isHttpUrl(ctaUrl);

    if (title === '' && subtitle === '' && !hasCta) {
        return null;
    }

    if (imageUrl !== '' && isHttpUrl(imageUrl) && !imageFailed) {
        return (
            <section
                aria-label={title || 'Hero'}
                className="relative isolate overflow-hidden rounded-[var(--r-lg)] bg-[#101114] shadow-card"
            >
                <img
                    src={imageUrl}
                    alt=""
                    loading="lazy"
                    referrerPolicy="no-referrer"
                    onError={() => setImageFailed(true)}
                    className="absolute inset-0 h-full w-full object-cover"
                />
                <div
                    aria-hidden="true"
                    className="absolute inset-0"
                    style={{
                        background:
                            'linear-gradient(to top, rgba(0,0,0,0.86) 0%, rgba(0,0,0,0.52) 45%, rgba(0,0,0,0.18) 100%)',
                    }}
                />
                <div className="relative flex min-h-[320px] flex-col justify-end gap-4 p-6 sm:min-h-[400px] sm:p-10">
                    {title !== '' ? (
                        <h2 className="max-w-3xl font-display text-[28px] leading-[1.08] font-semibold tracking-[-0.03em] break-words text-white sm:text-[40px]">
                            {title}
                        </h2>
                    ) : null}
                    {subtitle !== '' ? (
                        <p className="max-w-2xl text-[16px] leading-relaxed break-words whitespace-pre-line text-white/85 sm:text-[18px]">
                            {subtitle}
                        </p>
                    ) : null}
                    {hasCta ? (
                        <div className="pt-1">
                            <a
                                href={ctaUrl}
                                target="_blank"
                                rel="noopener noreferrer"
                                className="inline-flex h-11 items-center justify-center gap-2 rounded-[var(--r-md)] px-5 text-sm font-semibold shadow-sm transition duration-150 ease-[var(--ease)] hover:-translate-y-px hover:shadow-md active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-white"
                                style={{ backgroundColor: accent, color: accentText }}
                            >
                                {ctaLabel}
                                {icons.arrowUpRight}
                            </a>
                        </div>
                    ) : null}
                </div>
            </section>
        );
    }

    const textColor = readableTextOn(accent);

    return (
        <section
            aria-label={title || 'Hero'}
            className="relative isolate overflow-hidden rounded-[var(--r-lg)] shadow-card"
            style={{ background: heroGradient(accent, style, textColor), color: textColor }}
        >
            <div
                aria-hidden="true"
                className="pointer-events-none absolute -top-24 -right-16 h-72 w-72 rounded-full blur-3xl"
                style={{ backgroundColor: 'rgba(255,255,255,0.16)' }}
            />
            <div
                aria-hidden="true"
                className="pointer-events-none absolute -bottom-28 -left-16 h-64 w-64 rounded-full blur-3xl"
                style={{ backgroundColor: 'rgba(255,255,255,0.08)' }}
            />
            <div className="relative flex min-h-[260px] flex-col justify-end gap-4 p-6 sm:min-h-[320px] sm:p-10">
                {title !== '' ? (
                    <h2 className="max-w-3xl font-display text-[28px] leading-[1.08] font-semibold tracking-[-0.03em] break-words sm:text-[40px]">
                        {title}
                    </h2>
                ) : null}
                {subtitle !== '' ? (
                    <p className="max-w-2xl text-[16px] leading-relaxed break-words whitespace-pre-line sm:text-[18px]">
                        {subtitle}
                    </p>
                ) : null}
                {hasCta ? (
                    <div className="pt-1">
                        <a
                            href={ctaUrl}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="inline-flex h-11 items-center justify-center gap-2 rounded-[var(--r-md)] px-5 text-sm font-semibold shadow-sm transition duration-150 ease-[var(--ease)] hover:-translate-y-px hover:shadow-md active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current"
                            style={{
                                backgroundColor: textColor === '#ffffff' ? '#ffffff' : '#1d1d1f',
                                color: textColor === '#ffffff' ? '#1d1d1f' : '#ffffff',
                            }}
                        >
                            {ctaLabel}
                            {icons.arrowUpRight}
                        </a>
                    </div>
                ) : null}
            </div>
        </section>
    );
}

function TextBlockView({ block, theme, slug }: { block: MicrositeTextBlock; theme: ViewTheme; slug: string }) {
    const { tokens, accent, accentInk } = theme;
    const [passcode, setPasscode] = useState('');
    const [unlockError, setUnlockError] = useState('');
    const [unlocking, setUnlocking] = useState(false);
    const [unlockedContent, setUnlockedContent] = useState<string | null>(null);
    const title = block.title.trim();
    const body = block.body.trim();
    const locked = block.protected === true && block.locked === true && unlockedContent === null;

    async function handleUnlock(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (unlocking) {
            return;
        }
        if (passcode.trim() === '') {
            setUnlockError('Masukkan passcode terlebih dahulu.');
            return;
        }
        setUnlocking(true);
        setUnlockError('');
        try {
            const response = await fetch(
                `/api/v1/public/microsites/${encodeURIComponent(slug)}/blocks/${encodeURIComponent(block.id)}/unlock`,
                {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                    credentials: 'same-origin',
                    cache: 'no-store',
                    body: JSON.stringify({ passcode }),
                },
            );
            const payload = (await response.json().catch(() => null)) as { content?: unknown } | null;
            if (!response.ok || !payload || typeof payload.content !== 'string') {
                const err = parseApiError(payload);
                setUnlockError(
                    err.code === 'INVALID_PASSCODE'
                        ? 'Passcode salah. Silakan coba lagi.'
                        : err.message.trim() || 'Gagal membuka blok. Coba lagi beberapa saat lagi.',
                );
                return;
            }
            setUnlockedContent(payload.content);
            setPasscode('');
            setUnlockError('');
        } catch {
            setUnlockError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setUnlocking(false);
        }
    }

    if (locked) {
        return (
            <section className={`${tokens.card} p-6 sm:p-8`} aria-label="Blok terkunci">
                <div className="flex items-start gap-3">
                    <span
                        aria-hidden="true"
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--r-md)]"
                        style={{ backgroundColor: `${accent}1f`, color: accentInk }}
                    >
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="1.8"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            className="h-5 w-5"
                        >
                            <rect x="5" y="10.5" width="14" height="9.5" rx="2.5" />
                            <path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5M12 14.5v2" />
                        </svg>
                    </span>
                    <div className="min-w-0">
                        <h2 className={`font-display text-[18px] leading-snug font-semibold ${tokens.heading}`}>
                            Konten terkunci
                        </h2>
                        <p className={`mt-1 text-sm leading-relaxed ${tokens.muted}`}>
                            Masukkan passcode untuk membuka blok ini.
                        </p>
                    </div>
                </div>
                <form onSubmit={handleUnlock} noValidate className="mt-4 flex flex-col gap-3">
                    <div className="flex flex-col gap-1.5">
                        <label htmlFor={`block-passcode-${block.id}`} className="field-label">
                            Passcode
                        </label>
                        <div className="flex flex-col gap-2 sm:flex-row">
                            <input
                                id={`block-passcode-${block.id}`}
                                type="password"
                                value={passcode}
                                onChange={(event) => {
                                    setPasscode(event.target.value);
                                    if (unlockError) {
                                        setUnlockError('');
                                    }
                                }}
                                disabled={unlocking}
                                autoComplete="off"
                                placeholder="Masukkan passcode blok"
                                aria-invalid={unlockError ? true : undefined}
                                className="input-field h-11 flex-1"
                            />
                            <Button type="submit" disabled={unlocking}>
                                {unlocking ? 'Membuka…' : 'Buka blok'}
                            </Button>
                        </div>
                        {unlockError ? (
                            <p role="alert" className="text-xs leading-snug text-[var(--danger-ink)]">
                                {unlockError}
                            </p>
                        ) : null}
                    </div>
                </form>
            </section>
        );
    }

    const visibleTitle = unlockedContent === null ? title : '';
    const visibleBody = unlockedContent ?? body;

    if (visibleTitle === '' && visibleBody === '') {
        return null;
    }

    return (
        <section className={`${tokens.card} p-6 sm:p-8`}>
            <BlockHeading title={visibleTitle} tokens={tokens} />
            {visibleBody !== '' ? (
                <p
                    className={`text-[15px] leading-[1.7] break-words whitespace-pre-line sm:text-[16px] ${visibleTitle !== '' ? 'mt-3' : ''} ${tokens.body}`}
                >
                    {visibleBody}
                </p>
            ) : null}
        </section>
    );
}

function LinksBlockView({ block, theme }: { block: MicrositeLinksBlock; theme: ViewTheme }) {
    const { tokens, accent, accentInk } = theme;
    const title = block.title.trim();
    const items = (block.items ?? [])
        .map((item) => ({ label: item.label.trim(), url: item.url.trim(), description: item.description.trim() }))
        .filter((item) => item.label !== '' && isHttpUrl(item.url));

    if (items.length === 0) {
        return null;
    }

    return (
        <section className={`${tokens.card} p-6 sm:p-8`}>
            <BlockHeading title={title} tokens={tokens} />
            <ul className={`flex flex-col gap-3 ${title !== '' ? 'mt-5' : ''}`}>
                {items.map((item, index) => (
                    <li key={`${item.url}-${index}`}>
                        <a
                            href={item.url}
                            target="_blank"
                            rel="noopener noreferrer"
                            className={`group flex items-center justify-between gap-4 rounded-[var(--r-md)] border p-4 transition-[border-color,box-shadow,background-color] duration-150 ease-[var(--ease)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current ${tokens.linkCard}`}
                        >
                            <span className="min-w-0">
                                <span className={`block text-[15px] font-semibold break-words ${tokens.heading}`}>
                                    {item.label}
                                </span>
                                {item.description !== '' ? (
                                    <span
                                        className={`mt-0.5 block text-sm leading-relaxed break-words ${tokens.muted}`}
                                    >
                                        {item.description}
                                    </span>
                                ) : null}
                            </span>
                            <span
                                aria-hidden="true"
                                className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--r-sm)] transition-transform duration-150 ease-[var(--ease)] group-hover:translate-x-0.5"
                                style={{ backgroundColor: `${accent}1f`, color: accentInk }}
                            >
                                {icons.arrowUpRight}
                            </span>
                        </a>
                    </li>
                ))}
            </ul>
        </section>
    );
}

function prettyUrl(raw: string): string {
    try {
        const url = new URL(raw);
        const path = url.pathname === '/' ? '' : url.pathname.replace(/\/+$/, '');

        return `${url.hostname.replace(/^www\./, '')}${path}`;
    } catch {
        return raw;
    }
}

function instagramHref(raw: string): { href: string | null; display: string } {
    const value = raw.trim();

    if (isHttpUrl(value)) {
        let handle = '';

        try {
            const url = new URL(value);
            const segment = url.pathname.split('/').filter(Boolean)[0] ?? '';

            if (segment !== '') {
                handle = `@${segment.replace(/^@+/, '')}`;
            }
        } catch {
            handle = '';
        }

        return { href: value, display: handle || prettyUrl(value) };
    }

    const handle = value.replace(/^@+/, '').trim();

    if (/^[A-Za-z0-9._]{1,60}$/.test(handle)) {
        return { href: `https://instagram.com/${handle}`, display: `@${handle}` };
    }

    return { href: null, display: value };
}

function whatsappHref(raw: string): { href: string | null; display: string } {
    const value = raw.trim();

    if (isHttpUrl(value)) {
        return { href: value, display: prettyUrl(value) };
    }

    const digits = value.replace(/[^\d]/g, '');

    if (digits.length >= 6 && digits.length <= 15) {
        return { href: `https://wa.me/${digits}`, display: value };
    }

    return { href: null, display: value };
}

interface ContactEntry {
    key: string;
    label: string;
    value: string;
    href?: string;
    external?: boolean;
    multiline?: boolean;
    icon: ReactNode;
}

function buildContactEntries(block: MicrositeContactBlock): ContactEntry[] {
    const entries: ContactEntry[] = [];
    const email = block.email.trim();
    const phone = block.phone.trim();
    const address = block.address.trim();
    const website = block.website.trim();
    const instagram = block.instagram.trim();
    const whatsapp = block.whatsapp.trim();

    if (email !== '') {
        entries.push({
            key: 'email',
            label: 'Email',
            value: email,
            href: isBasicEmail(email) ? `mailto:${email}` : undefined,
            icon: icons.mail,
        });
    }

    if (phone !== '') {
        const dialable = phone.replace(/[^\d+]/g, '');

        entries.push({
            key: 'phone',
            label: 'Telepon',
            value: phone,
            href: dialable !== '' ? `tel:${dialable}` : undefined,
            icon: icons.phone,
        });
    }

    if (address !== '') {
        entries.push({ key: 'address', label: 'Alamat', value: address, multiline: true, icon: icons.pin });
    }

    if (website !== '') {
        const usable = isHttpUrl(website);

        entries.push({
            key: 'website',
            label: 'Situs web',
            value: usable ? prettyUrl(website) : website,
            href: usable ? website : undefined,
            external: usable,
            icon: icons.globe,
        });
    }

    if (instagram !== '') {
        const { href, display } = instagramHref(instagram);

        entries.push({
            key: 'instagram',
            label: 'Instagram',
            value: display,
            href: href ?? undefined,
            external: href !== null,
            icon: icons.instagram,
        });
    }

    if (whatsapp !== '') {
        const { href, display } = whatsappHref(whatsapp);

        entries.push({
            key: 'whatsapp',
            label: 'WhatsApp',
            value: display,
            href: href ?? undefined,
            external: href !== null,
            icon: icons.whatsapp,
        });
    }

    return entries;
}

function ContactBlockView({ block, theme }: { block: MicrositeContactBlock; theme: ViewTheme }) {
    const { tokens, accent, accentInk } = theme;
    const title = block.title.trim();
    const entries = buildContactEntries(block);

    if (entries.length === 0) {
        return null;
    }

    return (
        <section className={`${tokens.card} p-6 sm:p-8`}>
            <BlockHeading title={title} tokens={tokens} />
            <div className={`grid gap-3 sm:grid-cols-2 ${title !== '' ? 'mt-5' : ''}`}>
                {entries.map((entry) => {
                    const rowClasses = `flex items-start gap-3 rounded-2xl border p-4 ${tokens.panel}`;
                    const inner = (
                        <>
                            <span
                                aria-hidden="true"
                                className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--r-md)]"
                                style={{ backgroundColor: `${accent}1a`, color: accentInk }}
                            >
                                {entry.icon}
                            </span>
                            <span className="min-w-0">
                                <span className={`block text-xs font-medium ${tokens.muted}`}>{entry.label}</span>
                                <span
                                    className={`mt-0.5 block text-sm font-semibold break-words ${
                                        entry.href ? 'group-hover:underline' : ''
                                    } ${entry.multiline ? 'whitespace-pre-line' : ''} ${tokens.heading}`}
                                >
                                    {entry.value}
                                </span>
                            </span>
                        </>
                    );

                    if (entry.href) {
                        return (
                            <a
                                key={entry.key}
                                href={entry.href}
                                {...(entry.external ? { target: '_blank', rel: 'noopener noreferrer' } : {})}
                                className={`group transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current ${rowClasses}`}
                            >
                                {inner}
                            </a>
                        );
                    }

                    return (
                        <div key={entry.key} className={rowClasses}>
                            {inner}
                        </div>
                    );
                })}
            </div>
        </section>
    );
}

function StatsBlockView({ block, theme }: { block: MicrositeStatsBlock; theme: ViewTheme }) {
    const { tokens, accentInk } = theme;
    const title = block.title.trim();
    const items = (block.items ?? [])
        .map((item) => ({ label: item.label.trim(), value: item.value.trim() }))
        .filter((item) => item.label !== '' || item.value !== '');

    if (items.length === 0) {
        return null;
    }

    const columns =
        items.length === 1 ? 'grid-cols-1' : items.length === 2 ? 'grid-cols-2' : 'grid-cols-2 sm:grid-cols-3';

    return (
        <section className={`${tokens.card} p-6 sm:p-8`}>
            <BlockHeading title={title} tokens={tokens} />
            <dl className={`grid gap-3 ${columns} ${title !== '' ? 'mt-5' : ''}`}>
                {items.map((item, index) => (
                    <div
                        key={`${item.label}-${index}`}
                        className={`flex flex-col-reverse gap-1.5 p-4 sm:p-5 ${tokens.panel}`}
                    >
                        <dt className={`text-xs leading-snug sm:text-[13px] ${tokens.muted}`}>{item.label}</dt>
                        <dd
                            className="font-mono text-4xl leading-none font-bold tracking-[-0.02em] tabular-nums break-words"
                            style={{ color: accentInk }}
                        >
                            {item.value || '—'}
                        </dd>
                    </div>
                ))}
            </dl>
        </section>
    );
}

function FaqBlockView({ block, theme }: { block: MicrositeFaqBlock; theme: ViewTheme }) {
    const { tokens, accentInk } = theme;
    const title = block.title.trim();
    const items = (block.items ?? [])
        .map((item) => ({ question: item.question.trim(), answer: item.answer.trim() }))
        .filter((item) => item.question !== '' && item.answer !== '');

    if (items.length === 0) {
        return null;
    }

    return (
        <section className={`${tokens.card} p-6 sm:p-8`}>
            <BlockHeading title={title} tokens={tokens} />
            <div className={`flex flex-col gap-2.5 ${title !== '' ? 'mt-5' : ''}`}>
                {items.map((item, index) => (
                    <details key={`${item.question}-${index}`} className={`group overflow-hidden ${tokens.panel}`}>
                        <summary
                            className={`flex cursor-pointer list-none items-center justify-between gap-3 px-4 py-3.5 text-left text-[15px] leading-snug font-semibold transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current [&::-webkit-details-marker]:hidden ${tokens.heading}`}
                        >
                            <span className="min-w-0 break-words">{item.question}</span>
                            <span
                                aria-hidden="true"
                                className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--r-sm)] transition-transform duration-150 ease-[var(--ease)] group-open:rotate-180"
                                style={{ backgroundColor: `${accentInk}1a`, color: accentInk }}
                            >
                                {icons.chevronDown}
                            </span>
                        </summary>
                        <p
                            className={`border-t px-4 py-3.5 text-sm leading-relaxed break-words whitespace-pre-line ${tokens.divider} ${tokens.body}`}
                        >
                            {item.answer}
                        </p>
                    </details>
                ))}
            </div>
        </section>
    );
}

function MapBlockView({ block, theme }: { block: MicrositeMapBlock; theme: ViewTheme }) {
    const { tokens, accent, accentInk, accentText } = theme;
    const [loaded, setLoaded] = useState(false);
    const title = block.title.trim();
    const location = mapLocationLine(block);
    const embedUrl = mapEmbedUrl(block);
    const openUrl = mapOpenUrl(block);
    const linkLabel = mapLinkLabel(block);

    useEffect(() => {
        setLoaded(false);
    }, [embedUrl]);

    if (title === '' && location === '' && embedUrl === '' && openUrl === '') {
        return null;
    }

    return (
        <section aria-label={title || 'Peta lokasi'} className={`${tokens.card} p-6 sm:p-8`}>
            <BlockHeading title={title} tokens={tokens} />
            {location !== '' ? (
                <p className={`text-sm leading-relaxed break-words ${title !== '' ? 'mt-1.5' : ''} ${tokens.muted}`}>
                    {location}
                </p>
            ) : null}

            {embedUrl !== '' ? (
                loaded ? (
                    <div className="mt-5 overflow-hidden rounded-[var(--r-md)] border border-[var(--border)]">
                        <iframe
                            src={embedUrl}
                            title={title || 'Peta lokasi'}
                            loading="lazy"
                            referrerPolicy="strict-origin-when-cross-origin"
                            sandbox="allow-scripts allow-same-origin allow-popups"
                            className="h-72 w-full border-0"
                        />
                    </div>
                ) : (
                    <div
                        className={`mt-5 flex flex-col items-start gap-3 rounded-2xl border p-4 sm:flex-row sm:items-center sm:justify-between ${tokens.panel}`}
                    >
                        <div className="flex min-w-0 items-start gap-3">
                            <span
                                aria-hidden="true"
                                className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--r-md)]"
                                style={{ backgroundColor: `${accent}1a`, color: accentInk }}
                            >
                                {icons.pin}
                            </span>
                            <div className="min-w-0">
                                <p className={`text-sm font-semibold ${tokens.heading}`}>Peta lokasi</p>
                                <p className={`text-xs leading-relaxed break-words ${tokens.muted}`}>
                                    {location !== '' ? location : 'Muat peta untuk melihat lokasi.'}
                                </p>
                            </div>
                        </div>
                        <button
                            type="button"
                            onClick={() => setLoaded(true)}
                            className="inline-flex shrink-0 items-center gap-1.5 rounded-[var(--r-sm)] px-3.5 py-2 text-xs leading-snug font-semibold transition-opacity hover:opacity-85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current"
                            style={{ backgroundColor: accent, color: accentText }}
                        >
                            Muat peta
                        </button>
                    </div>
                )
            ) : (
                <div className={`mt-5 rounded-2xl border p-4 ${tokens.panel}`}>
                    <p className={`text-sm leading-relaxed ${tokens.body}`}>
                        {location !== ''
                            ? 'Lokasi belum dapat disematkan di halaman ini. Buka tautan peta untuk melihat lokasinya.'
                            : 'Lokasi segera hadir.'}
                    </p>
                </div>
            )}

            {openUrl !== '' ? (
                <div className="mt-4">
                    <a
                        href={openUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="inline-flex items-center gap-1.5 rounded-[var(--r-sm)] text-sm font-semibold transition-opacity hover:opacity-80 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current"
                        style={{ color: accentInk }}
                    >
                        {linkLabel}
                        {icons.arrowUpRight}
                    </a>
                </div>
            ) : null}
        </section>
    );
}

function BlockRenderer({ block, theme, slug }: { block: MicrositeBlock; theme: ViewTheme; slug: string }) {
    switch (block.type) {
        case 'hero':
            return <HeroBlockView block={block} theme={theme} />;
        case 'text':
            return <TextBlockView block={block} theme={theme} slug={slug} />;
        case 'links':
            return <LinksBlockView block={block} theme={theme} />;
        case 'contact':
            return <ContactBlockView block={block} theme={theme} />;
        case 'stats':
            return <StatsBlockView block={block} theme={theme} />;
        case 'faq':
            return <FaqBlockView block={block} theme={theme} />;
        case 'map':
            return <MapBlockView block={block} theme={theme} />;
        default:
            return null;
    }
}

function socialItemHref(item: MicrositeSocialItem): { href: string; external: boolean } | null {
    if (item.active === false) {
        return null;
    }
    const value = item.url.trim();
    if (value === '') {
        return null;
    }
    if (isHttpUrl(value)) {
        return { href: value, external: true };
    }
    if (value.startsWith('mailto:') || value.startsWith('tel:')) {
        return { href: value, external: false };
    }
    if (isBasicEmail(value)) {
        return { href: `mailto:${value}`, external: false };
    }
    return null;
}

function vcardEscape(value: string): string {
    return value.replaceAll('\\', '\\\\').replace(/\r?\n/g, '\\n').replaceAll(';', '\\;').replaceAll(',', '\\,');
}

export function buildVCardContent(microsite: PublicMicrositeDto): string {
    const profile = microsite.content.profile;
    const name = profile.display_name.trim() || microsite.title.trim() || 'Contact';
    const lines = ['BEGIN:VCARD', 'VERSION:3.0', `FN:${vcardEscape(name)}`];
    const bio = profile.bio.trim();
    if (profile.show_bio !== false && bio !== '') {
        lines.push(`NOTE:${vcardEscape(bio)}`);
    }
    const phone = profile.phone.trim();
    if (phone !== '') {
        lines.push(`TEL:${phone}`);
    }
    const email = profile.email.trim();
    if (email !== '' && isBasicEmail(email)) {
        lines.push(`EMAIL:${email}`);
    }
    if (profile.show_socials !== false) {
        const firstUrl = (profile.social_items ?? []).find(
            (item) => item.active !== false && isHttpUrl(item.url.trim()),
        );
        if (firstUrl) {
            lines.push(`URL:${firstUrl.url.trim()}`);
        }
    }
    lines.push('END:VCARD');
    return `${lines.join('\r\n')}\r\n`;
}

function trackMicrositeClick(slug: string, blockId: string) {
    if (typeof fetch !== 'function') {
        return;
    }
    void fetch(`/api/v1/public/microsites/${encodeURIComponent(slug)}/clicks`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
        credentials: 'same-origin',
        keepalive: true,
        body: JSON.stringify({ blockId }),
    }).catch(() => {});
}

function downloadVCard(microsite: PublicMicrositeDto) {
    const blob = new Blob([buildVCardContent(microsite)], { type: 'text/vcard;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    const base = (microsite.slug.trim() || microsite.title.trim() || 'contact').replace(/[^A-Za-z0-9_-]/g, '-');
    link.href = url;
    link.download = `${base || 'contact'}.vcf`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
}

export default function MicrositePublicView({ microsite: initialMicrosite }: { microsite: PublicMicrositeDto }) {
    useThemeRevision();
    const [unlockedMicrosite, setUnlockedMicrosite] = useState<PublicMicrositeDto | null>(null);
    const [unlockPassword, setUnlockPassword] = useState('');
    const [unlockError, setUnlockError] = useState('');
    const [unlocking, setUnlocking] = useState(false);
    const [views, setViews] = useState<number | null>(null);
    const [viewsUnavailable, setViewsUnavailable] = useState(false);
    const microsite = unlockedMicrosite ?? initialMicrosite;
    const isLocked = microsite.locked === true;
    const slug = microsite.slug;

    useEffect(() => {
        if (isLocked) {
            return;
        }
        let cancelled = false;
        async function loadViews() {
            if (typeof document !== 'undefined' && document.hidden) {
                return;
            }
            try {
                const response = await fetch(`/api/v1/public/microsites/${encodeURIComponent(slug)}/visitor-count`, {
                    method: 'GET',
                    headers: { Accept: 'application/json' },
                    credentials: 'same-origin',
                    cache: 'no-store',
                });
                const body = (await response.json().catch(() => null)) as { views?: unknown } | null;
                if (!response.ok || !body || typeof body.views !== 'number') {
                    if (!cancelled) {
                        setViewsUnavailable(true);
                    }
                    return;
                }
                if (!cancelled) {
                    setViews(body.views);
                    setViewsUnavailable(false);
                }
            } catch {
                if (!cancelled) {
                    setViewsUnavailable(true);
                }
            }
        }
        void loadViews();
        const timer = window.setInterval(() => {
            void loadViews();
        }, 5000);
        const onVisibility = () => {
            if (!document.hidden) {
                void loadViews();
            }
        };
        document.addEventListener('visibilitychange', onVisibility);
        return () => {
            cancelled = true;
            window.clearInterval(timer);
            document.removeEventListener('visibilitychange', onVisibility);
        };
    }, [slug, isLocked]);

    async function handleUnlock(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (unlocking) {
            return;
        }
        if (unlockPassword.trim() === '') {
            setUnlockError('Masukkan kata sandi terlebih dahulu.');
            return;
        }
        setUnlocking(true);
        setUnlockError('');
        try {
            const response = await fetch(`/api/v1/public/microsites/${encodeURIComponent(slug)}/unlock`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({ password: unlockPassword }),
            });
            const body = (await response.json().catch(() => null)) as unknown;
            if (!response.ok) {
                const error = parseApiError(body);
                setUnlockError(
                    error.code === 'INVALID_PASSWORD'
                        ? 'Kata sandi salah. Silakan coba lagi.'
                        : error.message.trim() || 'Gagal membuka microsite. Coba lagi beberapa saat lagi.',
                );
                return;
            }
            const parsed = parsePublicMicrosite(body);
            if (!parsed || parsed.locked) {
                setUnlockError('Data microsite tidak valid atau tidak tersedia.');
                return;
            }
            setUnlockedMicrosite(parsed);
            setUnlockPassword('');
            setUnlockError('');
        } catch {
            setUnlockError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setUnlocking(false);
        }
    }

    const content = microsite.content;
    const resolvedTheme =
        typeof document !== 'undefined' && document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
    const theme = buildViewTheme(microsite, resolvedTheme);
    const { accent, accentInk, accentText, tokens } = theme;
    if (isLocked) {
        const lockTitle = microsite.title.trim() || content.profile.display_name.trim() || 'Microsite';
        const lockDescription = microsite.description.trim();

        return (
            <div className={`relative min-h-screen overflow-hidden font-sans antialiased ${tokens.page}`}>
                <div className="relative h-1 w-full" style={{ backgroundColor: accent }} aria-hidden="true" />
                <main className="relative mx-auto flex w-full max-w-xl items-center px-4 py-12 sm:px-6 sm:py-16">
                    <section
                        aria-label="Microsite terkunci"
                        className={`${tokens.card} flex w-full flex-col gap-4 p-6 sm:p-8`}
                    >
                        <span
                            aria-hidden="true"
                            className="flex h-12 w-12 items-center justify-center rounded-[var(--r-md)]"
                            style={{ backgroundColor: `${accent}1f`, color: accentInk }}
                        >
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.8"
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                className="h-6 w-6"
                            >
                                <rect x="5" y="10.5" width="14" height="9.5" rx="2.5" />
                                <path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5M12 14.5v2" />
                            </svg>
                        </span>
                        <div>
                            <h1
                                className={`font-display text-[24px] leading-tight font-semibold tracking-[-0.02em] break-words sm:text-[28px] ${tokens.heading}`}
                            >
                                {lockTitle}
                            </h1>
                            {lockDescription !== '' ? (
                                <p className={`mt-2 text-[15px] leading-relaxed break-words ${tokens.muted}`}>
                                    {lockDescription}
                                </p>
                            ) : null}
                        </div>
                        <p className={`text-sm leading-relaxed ${tokens.muted}`}>
                            Microsite ini dilindungi kata sandi. Masukkan kata sandi untuk melihat isinya.
                        </p>
                        <form onSubmit={handleUnlock} noValidate className="flex flex-col gap-3">
                            <div className="flex flex-col">
                                <label htmlFor="microsite-unlock-password" className="field-label">
                                    Kata sandi
                                </label>
                                <input
                                    id="microsite-unlock-password"
                                    type="password"
                                    value={unlockPassword}
                                    onChange={(event) => {
                                        setUnlockPassword(event.target.value);
                                        if (unlockError) {
                                            setUnlockError('');
                                        }
                                    }}
                                    disabled={unlocking}
                                    autoComplete="current-password"
                                    placeholder="Masukkan kata sandi microsite"
                                    aria-invalid={unlockError ? true : undefined}
                                    className="input-field h-11"
                                />
                                {unlockError ? (
                                    <p role="alert" className="mt-1.5 text-xs leading-snug text-[var(--danger-ink)]">
                                        {unlockError}
                                    </p>
                                ) : null}
                            </div>
                            <div>
                                <Button type="submit" disabled={unlocking}>
                                    {unlocking ? 'Membuka…' : 'Buka microsite'}
                                </Button>
                            </div>
                        </form>
                    </section>
                </main>
            </div>
        );
    }
    const profile = content.profile;
    const publicMediaBase = `/api/v1/public/microsites/${encodeURIComponent(microsite.slug)}/media/`;
    const avatarMediaId = (profile.avatarMediaId ?? '').trim();
    const backgroundMediaId = (content.theme.backgroundMediaId ?? '').trim();
    const avatarUrl =
        avatarMediaId !== '' ? `${publicMediaBase}${encodeURIComponent(avatarMediaId)}` : profile.avatar_url;
    const backgroundMediaUrl =
        backgroundMediaId !== '' ? `${publicMediaBase}${encodeURIComponent(backgroundMediaId)}` : '';
    const displayName = profile.display_name.trim() || microsite.title.trim() || 'Microsite';
    const headline = profile.headline.trim();
    const description = microsite.description.trim();
    const bio = profile.bio.trim();
    const location = profile.location.trim();
    const email = profile.email.trim();
    const phone = profile.phone.trim();
    const showAvatar = profile.show_avatar !== false;
    const showTitle = profile.show_title !== false;
    const showBio = profile.show_bio !== false;
    const showSocials = profile.show_socials !== false;
    const showBranding = profile.show_branding !== false;
    const socialLinks = (profile.social_items ?? [])
        .map((item) => ({ item, target: socialItemHref(item) }))
        .filter(
            (entry): entry is { item: MicrositeSocialItem; target: { href: string; external: boolean } } =>
                entry.target !== null,
        );

    const chips: { key: string; icon: ReactNode; content: ReactNode }[] = [];

    if (location !== '') {
        chips.push({ key: 'location', icon: icons.pin, content: <span className="break-words">{location}</span> });
    }

    if (email !== '') {
        chips.push({
            key: 'email',
            icon: icons.mail,
            content: isBasicEmail(email) ? (
                <a
                    href={`mailto:${email}`}
                    className="rounded-full break-all transition-opacity hover:opacity-75 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current"
                >
                    {email}
                </a>
            ) : (
                <span className="break-all">{email}</span>
            ),
        });
    }

    if (phone !== '') {
        const dialable = phone.replace(/[^\d+]/g, '');

        chips.push({
            key: 'phone',
            icon: icons.phone,
            content:
                dialable !== '' ? (
                    <a
                        href={`tel:${dialable}`}
                        className="rounded-full transition-opacity hover:opacity-75 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-current"
                    >
                        {phone}
                    </a>
                ) : (
                    <span>{phone}</span>
                ),
        });
    }

    return (
        <div
            className={`relative min-h-screen overflow-hidden font-sans antialiased ${tokens.page}`}
            onClickCapture={(event) => {
                const target = event.target as Element | null;
                const anchor = target?.closest?.('a[href]');
                if (!anchor) {
                    return;
                }
                const socialId = anchor.getAttribute('data-social-id');
                if (socialId) {
                    trackMicrositeClick(slug, `social:${socialId}`);
                    return;
                }
                const blockHost = anchor.closest('[data-block-id]');
                const blockId = blockHost?.getAttribute('data-block-id');
                if (blockId) {
                    trackMicrositeClick(slug, blockId);
                }
            }}
        >
            <div className="relative h-1 w-full" style={{ backgroundColor: accent }} aria-hidden="true" />
            {backgroundMediaUrl !== '' ? (
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 bg-cover bg-center opacity-20"
                    style={{ backgroundImage: `url("${backgroundMediaUrl}")` }}
                />
            ) : null}
            <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-x-0 top-0 h-[30rem]"
                style={{
                    background: `radial-gradient(58rem 24rem at 50% -12%, ${accent}${tokens.glowAlpha}, transparent 72%)`,
                }}
            />

            <main className="relative mx-auto flex w-full max-w-5xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                <header className={`${tokens.card} relative overflow-hidden p-6 sm:p-8`}>
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute -top-24 -right-20 h-64 w-64 rounded-full blur-3xl"
                        style={{ backgroundColor: `${accent}29` }}
                    />
                    <div className="relative flex flex-col gap-5">
                        <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:gap-6">
                            {showAvatar ? (
                                <ProfileAvatar
                                    url={avatarUrl}
                                    name={displayName}
                                    fallback={microsite.title}
                                    accent={accent}
                                    accentText={accentText}
                                />
                            ) : null}
                            {showTitle ? (
                                <div className="min-w-0">
                                    <h1
                                        className={`font-display text-[28px] leading-[1.1] font-semibold tracking-[-0.03em] break-words sm:text-[36px] ${tokens.heading}`}
                                    >
                                        {displayName}
                                    </h1>
                                    {headline !== '' ? (
                                        <p
                                            className="mt-1.5 text-[16px] leading-snug font-medium break-words sm:text-[18px]"
                                            style={{ color: accentInk }}
                                        >
                                            {headline}
                                        </p>
                                    ) : null}
                                </div>
                            ) : null}
                        </div>

                        {description !== '' || bio !== '' ? (
                            <div className="flex flex-col gap-2">
                                {description !== '' ? (
                                    <p
                                        className={`max-w-3xl text-sm leading-relaxed break-words whitespace-pre-line ${tokens.muted}`}
                                    >
                                        {description}
                                    </p>
                                ) : null}
                                {bio !== '' && bio !== description && showBio ? (
                                    <p
                                        className={`max-w-3xl text-[15px] leading-relaxed break-words whitespace-pre-line ${tokens.body}`}
                                    >
                                        {bio}
                                    </p>
                                ) : null}
                            </div>
                        ) : null}

                        {chips.length > 0 ? (
                            <div className="flex flex-wrap items-center gap-2">
                                {chips.map((chip) => (
                                    <span
                                        key={chip.key}
                                        className={`inline-flex max-w-full items-center gap-1.5 rounded-[var(--r-sm)] px-3 py-1.5 text-xs leading-snug font-medium ${tokens.chip}`}
                                    >
                                        <span aria-hidden="true" className="shrink-0" style={{ color: accentInk }}>
                                            {chip.icon}
                                        </span>
                                        <span className="min-w-0">{chip.content}</span>
                                    </span>
                                ))}
                                <button
                                    type="button"
                                    onClick={() => downloadVCard(microsite)}
                                    className={`inline-flex items-center gap-1.5 rounded-[var(--r-sm)] px-3 py-1.5 text-xs leading-snug font-medium transition-opacity hover:opacity-80 focus-visible:outline-2 focus-visible:outline-offset-2 ${tokens.chip}`}
                                >
                                    Simpan kontak
                                </button>
                            </div>
                        ) : null}

                        {showSocials && socialLinks.length > 0 ? (
                            <div aria-label="Tautan sosial" className="flex flex-wrap items-center gap-2">
                                {socialLinks.map(({ item, target }) => (
                                    <a
                                        key={item.id}
                                        href={target.href}
                                        data-social-id={item.id}
                                        target={target.external ? '_blank' : undefined}
                                        rel={target.external ? 'noopener noreferrer' : undefined}
                                        className={`inline-flex max-w-full items-center gap-1.5 rounded-[var(--r-sm)] px-3 py-1.5 text-xs leading-snug font-medium transition-opacity hover:opacity-80 focus-visible:outline-2 focus-visible:outline-offset-2 ${tokens.chip}`}
                                    >
                                        <span aria-hidden="true" className="shrink-0" style={{ color: accentInk }}>
                                            <MicroIcon name={resolveSocialIcon(item)} />
                                        </span>
                                        <span className="min-w-0 break-words">
                                            {item.label.trim() || item.platform}
                                        </span>
                                    </a>
                                ))}
                            </div>
                        ) : null}
                    </div>
                </header>

                {content.blocks.map((block, index) => (
                    <div key={`${block.id}-${index}`} data-block-id={block.id}>
                        <BlockRenderer block={block} theme={theme} slug={slug} />
                    </div>
                ))}

                <div className="flex flex-col items-center gap-0.5 pt-2 pb-3 text-center text-[11px]">
                    {views !== null ? (
                        <p className={tokens.footer}>Dikunjungi {views.toLocaleString('id-ID')} kali</p>
                    ) : viewsUnavailable ? (
                        <p className={tokens.footer}>Kunjungan tidak tersedia</p>
                    ) : null}
                    {showBranding ? <footer className={tokens.footer}>Dibuat dengan Nuralink</footer> : null}
                </div>
            </main>
        </div>
    );
}

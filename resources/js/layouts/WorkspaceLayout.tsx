import { Link, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';

import { buttonClasses } from '../components/ui/Button';
import BrandMark from '../components/ui/BrandMark';
import { hasPermission } from '../lib/access';
import { readThemePreference, resolveTheme, saveThemePreference, type ThemePreference } from '../lib/theme';
import type { SharedPageProps } from '../types';

interface WorkspaceLayoutProps {
    title: string;
    description?: string;
    actions?: ReactNode;
    children: ReactNode;
}

interface NavItem {
    href: string;
    label: string;
    icon: NavIconName;
}

interface NavGroup {
    label: string;
    items: NavItem[];
}

type NavIconName =
    | 'projects'
    | 'pages'
    | 'microsites'
    | 'documents'
    | 'library'
    | 'links'
    | 'master'
    | 'responses'
    | 'analytics'
    | 'reports'
    | 'checkin'
    | 'operations'
    | 'trash'
    | 'governance'
    | 'users'
    | 'invitations'
    | 'roles'
    | 'settings';

const ICON_PATHS: Record<NavIconName, ReactNode> = {
    projects: <path d="M4 7a2 2 0 0 1 2-2h3l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7Z" />,
    pages: (
        <>
            <path d="M7 3h7l4 4v14H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z" />
            <path d="M14 3v4h4M8.5 12h7M8.5 16h5" />
        </>
    ),
    microsites: (
        <>
            <rect x="4" y="4" width="16" height="16" rx="2" />
            <path d="M4 9h16M9 9v11" />
        </>
    ),
    documents: (
        <>
            <path d="M7 3h7l4 4v14H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z" />
            <path d="M14 3v4h4M8.5 13h7M8.5 17h4" />
        </>
    ),
    library: (
        <>
            <rect x="4" y="4" width="16" height="16" rx="2" />
            <circle cx="9" cy="9" r="1.5" />
            <path d="m5 17 4-4 3 3 3-4 4 5" />
        </>
    ),
    links: (
        <>
            <path d="M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1 1" />
            <path d="M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1-1" />
        </>
    ),
    master: (
        <>
            <ellipse cx="12" cy="6" rx="7" ry="3" />
            <path d="M5 6v6c0 1.66 3.13 3 7 3s7-1.34 7-3V6" />
            <path d="M5 12v6c0 1.66 3.13 3 7 3s7-1.34 7-3v-6" />
        </>
    ),
    responses: (
        <>
            <path d="M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H9l-5 4V6Z" />
            <path d="M8 9h8M8 13h5" />
        </>
    ),
    analytics: (
        <>
            <path d="M5 20V10M12 20V4M19 20v-7" />
            <path d="M3 20h18" />
        </>
    ),
    reports: (
        <>
            <rect x="5" y="4" width="14" height="17" rx="2" />
            <path d="M9 4V3h6v1M9 10h6M9 14h6M9 18h3" />
        </>
    ),
    checkin: (
        <>
            <rect x="4" y="4" width="16" height="16" rx="2" />
            <path d="m8 12 2.5 2.5L16 9" />
        </>
    ),
    operations: (
        <>
            <path d="M4 7h10M18 7h2M4 17h2M10 17h10" />
            <circle cx="16" cy="7" r="2" />
            <circle cx="8" cy="17" r="2" />
        </>
    ),
    trash: (
        <>
            <path d="M4 7h16M9 7V4h6v3M7 7l1 13h8l1-13" />
            <path d="M10 11v5M14 11v5" />
        </>
    ),
    governance: (
        <>
            <rect x="4" y="10" width="16" height="10" rx="2" />
            <path d="M8 10V7a4 4 0 0 1 8 0v3M12 14v2" />
        </>
    ),
    users: (
        <>
            <circle cx="9" cy="8" r="3" />
            <path d="M3.5 20a5.5 5.5 0 0 1 11 0M16 5.5a3 3 0 0 1 0 5.8M17 14.5a5 5 0 0 1 3.5 4.8" />
        </>
    ),
    invitations: (
        <>
            <rect x="3" y="5" width="18" height="14" rx="2" />
            <path d="m4 7 8 6 8-6" />
        </>
    ),
    roles: (
        <>
            <path d="M12 3 5 6v5c0 4.5 2.9 7.7 7 10 4.1-2.3 7-5.5 7-10V6l-7-3Z" />
            <path d="m9 12 2 2 4-4" />
        </>
    ),
    settings: (
        <>
            <circle cx="12" cy="12" r="3" />
            <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4" />
        </>
    ),
};

function NavIcon({ name }: { name: NavIconName }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-[1.125rem] w-[1.125rem]"
            aria-hidden="true"
        >
            {ICON_PATHS[name]}
        </svg>
    );
}

function isActive(url: string, href: string): boolean {
    return url === href || url.startsWith(`${href}/`) || url.startsWith(`${href}?`);
}

function SidebarLink({ item, url, onNavigate }: { item: NavItem; url: string; onNavigate: () => void }) {
    const active = isActive(url, item.href);
    return (
        <Link
            href={item.href}
            aria-current={active ? 'page' : undefined}
            onClick={onNavigate}
            className={`nav-item ${active ? 'nav-item-active' : ''}`}
        >
            <span className="nav-icon" aria-hidden="true">
                <NavIcon name={item.icon} />
            </span>
            <span className="truncate">{item.label}</span>
        </Link>
    );
}

function ThemeIcon({ theme }: { theme: 'light' | 'dark' }) {
    if (theme === 'dark') {
        return (
            <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                className="h-4 w-4"
                aria-hidden="true"
            >
                <path d="M20 15.5A8 8 0 0 1 8.5 4a8.5 8.5 0 1 0 11.5 11.5Z" strokeLinejoin="round" />
            </svg>
        );
    }
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            className="h-4 w-4"
            aria-hidden="true"
        >
            <circle cx="12" cy="12" r="4" />
            <path
                d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M19.1 4.9l-1.4 1.4M6.3 17.7l-1.4 1.4"
                strokeLinecap="round"
            />
        </svg>
    );
}

const THEME_ORDER: ThemePreference[] = ['system', 'light', 'dark'];
const THEME_LABEL: Record<ThemePreference, string> = {
    system: 'Sistem',
    light: 'Terang',
    dark: 'Gelap',
};

function SidebarContent({
    groups,
    url,
    userName,
    userEmail,
    workspaceName,
    themePreference,
    resolvedTheme,
    onCycleTheme,
    onNavigate,
}: {
    groups: NavGroup[];
    url: string;
    userName: string;
    userEmail: string;
    workspaceName: string | null;
    themePreference: ThemePreference;
    resolvedTheme: 'light' | 'dark';
    onCycleTheme: () => void;
    onNavigate: () => void;
}) {
    return (
        <>
            <div className="flex items-center gap-3 border-b border-[var(--border)] px-5 py-5">
                <Link
                    href="/projects"
                    onClick={onNavigate}
                    className="flex min-w-0 items-center gap-3 rounded-[var(--r-md)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--primary)]"
                >
                    <BrandMark />
                    <span className="flex min-w-0 flex-col leading-none">
                        <span className="font-display text-lg text-ink">Nuralink</span>
                        {workspaceName ? (
                            <span className="mt-1.5 truncate text-xs font-medium text-muted">{workspaceName}</span>
                        ) : null}
                    </span>
                </Link>
            </div>

            <div className="no-scrollbar flex-1 overflow-y-auto px-3 py-4">
                <nav aria-label="Navigasi utama" className="flex flex-col gap-5">
                    {groups.map((group) => (
                        <div key={group.label} className="flex flex-col gap-1">
                            <p className="nav-group-label">{group.label}</p>
                            {group.items.map((item) => (
                                <SidebarLink key={item.href} item={item} url={url} onNavigate={onNavigate} />
                            ))}
                        </div>
                    ))}
                </nav>
            </div>

            <div className="border-t border-[var(--border)] p-3">
                <div className="mb-2 flex items-center gap-2.5 rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] px-3 py-2.5">
                    <span
                        aria-hidden="true"
                        className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--r-sm)] bg-[var(--accent)] text-sm font-bold text-[var(--accent-contrast)]"
                    >
                        {userName.slice(0, 1).toUpperCase()}
                    </span>
                    <div className="min-w-0 flex-1 leading-tight">
                        <p className="truncate text-sm font-semibold text-ink">{userName}</p>
                        <p className="mt-0.5 truncate text-xs text-muted">{userEmail}</p>
                    </div>
                </div>
                <div className="grid grid-cols-[1fr_auto] gap-2">
                    <button
                        type="button"
                        onClick={onCycleTheme}
                        title={`Tema: ${THEME_LABEL[themePreference]} (klik untuk mengganti)`}
                        className={buttonClasses('secondary', 'sm', 'justify-between')}
                    >
                        <span className="flex items-center gap-2">
                            <ThemeIcon theme={resolvedTheme} />
                            Tema
                        </span>
                        <span className="text-xs font-medium text-muted">{THEME_LABEL[themePreference]}</span>
                    </button>
                    <Link
                        href="/logout"
                        method="post"
                        as="button"
                        onClick={onNavigate}
                        className={buttonClasses('ghost', 'sm', 'px-3')}
                    >
                        Keluar
                    </Link>
                </div>
            </div>
        </>
    );
}

export default function WorkspaceLayout({ title, description, actions, children }: WorkspaceLayoutProps) {
    const page = usePage<SharedPageProps>();
    const user = page.props.auth?.user ?? null;
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const toast = typeof flash.toast === 'string' ? flash.toast : null;
    const url = page.url;

    const [mobileOpen, setMobileOpen] = useState(false);
    const [themePreference, setThemePreference] = useState<ThemePreference>('system');

    useEffect(() => {
        setThemePreference(readThemePreference());
    }, []);

    useEffect(() => {
        setMobileOpen(false);
    }, [url]);

    useEffect(() => {
        if (!mobileOpen) {
            return;
        }
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setMobileOpen(false);
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [mobileOpen]);

    const resolvedTheme = resolveTheme(themePreference);
    const cycleTheme = () => {
        const next = THEME_ORDER[(THEME_ORDER.indexOf(themePreference) + 1) % THEME_ORDER.length];
        setThemePreference(next);
        saveThemePreference(next);
    };

    const features = page.props.features ?? {};
    const featureOn = (key: string) => features[key] !== false;
    const canManagePeople = hasPermission(user, 'users');
    const canViewSettings = hasPermission(user, 'settings') || canManagePeople;
    const canViewPages = hasPermission(user, 'create') || hasPermission(user, 'edit');
    const canViewMicrosites = canViewPages;
    const canViewDocuments =
        hasPermission(user, 'edit') || hasPermission(user, 'approve') || hasPermission(user, 'responses');
    const canViewLinks =
        hasPermission(user, 'create') || hasPermission(user, 'edit') || hasPermission(user, 'responses');
    const canViewMasterData = hasPermission(user, 'master');
    const canViewResponses = hasPermission(user, 'responses') && featureOn('pages');
    const canCheckin = hasPermission(user, 'checkin') && featureOn('checkin') && featureOn('pages');
    const canViewReports =
        hasPermission(user, 'responses') && hasPermission(user, 'export') && featureOn('reports') && featureOn('pages');
    const canViewOperations =
        hasPermission(user, 'create') || hasPermission(user, 'export') || hasPermission(user, 'settings');
    const canViewRecycleBin =
        hasPermission(user, 'deleteOwn') || hasPermission(user, 'deleteOthers') || hasPermission(user, 'master');
    const canViewGovernance = user?.role_id === 'admin' || hasPermission(user, 'create') || hasPermission(user, 'edit');

    const groups: NavGroup[] = [
        {
            label: 'Workspace',
            items: [
                { href: '/projects', label: 'Projects', icon: 'projects' },
                canViewPages && featureOn('pages') ? { href: '/pages', label: 'Pages', icon: 'pages' } : null,
                canViewMicrosites && featureOn('microsites')
                    ? { href: '/microsites', label: 'Microsites', icon: 'microsites' }
                    : null,
                canViewDocuments && featureOn('documentStudio')
                    ? { href: '/documents', label: 'Documents', icon: 'documents' }
                    : null,
                featureOn('assets') ? { href: '/library', label: 'Library', icon: 'library' } : null,
                canViewLinks && featureOn('links') ? { href: '/links', label: 'Links', icon: 'links' } : null,
                canViewMasterData && featureOn('master')
                    ? { href: '/master-data', label: 'Master Data', icon: 'master' }
                    : null,
            ].filter((item): item is NavItem => item !== null),
        },
        {
            label: 'Data & Layanan',
            items: [
                canViewResponses ? { href: '/responses', label: 'Responses', icon: 'responses' } : null,
                canViewResponses ? { href: '/officers', label: 'Petugas', icon: 'users' } : null,
                canViewResponses ? { href: '/analytics', label: 'Analytics', icon: 'analytics' } : null,
                canViewReports ? { href: '/reports', label: 'Reports', icon: 'reports' } : null,
                canCheckin ? { href: '/check-in', label: 'Check-in', icon: 'checkin' } : null,
                canViewOperations ? { href: '/operations', label: 'Operations', icon: 'operations' } : null,
                canViewRecycleBin ? { href: '/recycle-bin', label: 'Recycle Bin', icon: 'trash' } : null,
            ].filter((item): item is NavItem => item !== null),
        },
        {
            label: 'Administrasi',
            items: [
                canManagePeople ? { href: '/people/users', label: 'Users', icon: 'users' } : null,
                canManagePeople ? { href: '/people/invitations', label: 'Invitations', icon: 'invitations' } : null,
                canManagePeople ? { href: '/people/roles', label: 'Roles', icon: 'roles' } : null,
                canViewGovernance ? { href: '/governance', label: 'Governance', icon: 'governance' } : null,
                canViewSettings ? { href: '/settings', label: 'Settings', icon: 'settings' } : null,
            ].filter((item): item is NavItem => item !== null),
        },
    ].filter((group) => group.items.length > 0);

    const userName = user?.name ?? '';
    const userEmail = user?.email ?? '';
    const workspaceName = user?.workspace_name ?? null;

    return (
        <div className="min-h-screen bg-canvas font-sans text-ink lg:flex">
            {user ? (
                <aside className="app-sidebar sticky top-0 hidden h-screen w-[17rem] shrink-0 flex-col lg:flex">
                    <SidebarContent
                        groups={groups}
                        url={url}
                        userName={userName}
                        userEmail={userEmail}
                        workspaceName={workspaceName}
                        themePreference={themePreference}
                        resolvedTheme={resolvedTheme}
                        onCycleTheme={cycleTheme}
                        onNavigate={() => setMobileOpen(false)}
                    />
                </aside>
            ) : null}

            {user && mobileOpen ? (
                <div
                    className="ui-overlay animate-fade-in fixed inset-0 z-50 flex lg:hidden"
                    role="presentation"
                    onMouseDown={(event) => {
                        if (event.target === event.currentTarget) {
                            setMobileOpen(false);
                        }
                    }}
                >
                    <aside
                        className="app-sidebar drawer-panel animate-panel-in flex h-full w-[18rem] max-w-[86vw] flex-col"
                        aria-label="Menu navigasi"
                    >
                        <SidebarContent
                            groups={groups}
                            url={url}
                            userName={userName}
                            userEmail={userEmail}
                            workspaceName={workspaceName}
                            themePreference={themePreference}
                            resolvedTheme={resolvedTheme}
                            onCycleTheme={cycleTheme}
                            onNavigate={() => setMobileOpen(false)}
                        />
                    </aside>
                </div>
            ) : null}

            <div className="flex min-w-0 flex-1 flex-col">
                {user ? (
                    <header className="app-sidebar sticky top-0 z-30 flex items-center gap-3 border-r-0 border-b border-[var(--border)] px-4 py-3 lg:hidden">
                        <button
                            type="button"
                            aria-label="Buka menu navigasi"
                            aria-expanded={mobileOpen}
                            onClick={() => setMobileOpen(true)}
                            className={buttonClasses('secondary', 'sm', 'h-10 w-10 px-0')}
                        >
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="2"
                                strokeLinecap="round"
                                className="h-5 w-5"
                                aria-hidden="true"
                            >
                                <path d="M4 7h16M4 12h16M4 17h16" />
                            </svg>
                        </button>
                        <Link href="/projects" className="flex min-w-0 items-center gap-2.5">
                            <BrandMark size="sm" />
                            <span className="truncate font-display text-base text-ink">Nuralink</span>
                        </Link>
                        <div className="ml-auto flex items-center gap-2">
                            <button
                                type="button"
                                onClick={cycleTheme}
                                aria-label={`Ganti tema (saat ini: ${THEME_LABEL[themePreference]})`}
                                className={buttonClasses('secondary', 'sm', 'h-10 w-10 px-0')}
                            >
                                <ThemeIcon theme={resolvedTheme} />
                            </button>
                            <span
                                aria-hidden="true"
                                className="flex h-9 w-9 items-center justify-center rounded-[var(--r-sm)] bg-[var(--accent)] text-sm font-bold text-[var(--accent-contrast)]"
                            >
                                {userName.slice(0, 1).toUpperCase()}
                            </span>
                        </div>
                    </header>
                ) : null}

                <main className="mx-auto flex w-full max-w-[1320px] flex-col gap-6 px-4 py-6 sm:px-6 lg:px-8 lg:py-8">
                    {toast ? (
                        <div role="status" className="alert alert-success animate-toast-in font-medium">
                            <span
                                aria-hidden="true"
                                className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-[var(--r-sm)] bg-[var(--success)] text-white"
                            >
                                <svg
                                    viewBox="0 0 20 20"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="2.2"
                                    className="h-3 w-3"
                                >
                                    <path d="m4.5 10.5 3.2 3.2 7.8-7.4" strokeLinecap="round" strokeLinejoin="round" />
                                </svg>
                            </span>
                            <span className="min-w-0 flex-1 leading-relaxed">{toast}</span>
                        </div>
                    ) : null}

                    <div className="animate-fade-up flex flex-col gap-6">
                        <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
                            <div className="min-w-0">
                                <h1 className="font-display text-4xl text-ink">{title}</h1>
                                {description ? (
                                    <p className="mt-2 max-w-2xl text-base leading-relaxed text-muted">{description}</p>
                                ) : null}
                            </div>
                            {actions ? (
                                <div className="flex shrink-0 flex-wrap items-center gap-2">{actions}</div>
                            ) : null}
                        </div>

                        {children}
                    </div>
                </main>
            </div>
        </div>
    );
}

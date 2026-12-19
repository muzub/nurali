import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { buttonClasses } from '../components/ui/Button';
import { hasPermission } from '../lib/access';
import type { SharedPageProps } from '../types';

interface WorkspaceLayoutProps {
    title: string;
    description?: string;
    actions?: ReactNode;
    children: ReactNode;
}

interface NavLinkProps {
    href: string;
    active: boolean;
    children: ReactNode;
}

function isActive(url: string, href: string): boolean {
    return url === href || url.startsWith(`${href}/`) || url.startsWith(`${href}?`);
}

function NavLink({ href, active, children }: NavLinkProps) {
    return (
        <Link
            href={href}
            aria-current={active ? 'page' : undefined}
            className={`flex h-9 shrink-0 items-center rounded-full px-3 text-[13px] font-medium whitespace-nowrap transition-colors duration-200 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus ${
                active
                    ? 'bg-white text-ink shadow-segment ring-1 ring-black/5'
                    : 'text-muted hover:bg-black/[0.035] hover:text-ink'
            }`}
        >
            {children}
        </Link>
    );
}

export default function WorkspaceLayout({ title, description, actions, children }: WorkspaceLayoutProps) {
    const page = usePage<SharedPageProps>();
    const user = page.props.auth?.user ?? null;
    const flash = (page as { flash?: Record<string, unknown> }).flash ?? {};
    const toast = typeof flash.toast === 'string' ? flash.toast : null;
    const url = page.url;
    const canManagePeople = hasPermission(user, 'users');
    const canViewSettings = hasPermission(user, 'settings') || canManagePeople;
    const canViewPages = hasPermission(user, 'create') || hasPermission(user, 'edit');
    const canViewMicrosites = canViewPages;
    const canViewDocuments =
        hasPermission(user, 'edit') || hasPermission(user, 'approve') || hasPermission(user, 'responses');
    const canViewLinks =
        hasPermission(user, 'create') || hasPermission(user, 'edit') || hasPermission(user, 'responses');
    const canViewMasterData = hasPermission(user, 'master');
    const canViewResponses = hasPermission(user, 'responses');
    const canCheckin = hasPermission(user, 'checkin');
    const canViewReports = hasPermission(user, 'responses') && hasPermission(user, 'export');
    const canViewOperations =
        hasPermission(user, 'create') || hasPermission(user, 'export') || hasPermission(user, 'settings');
    const canViewRecycleBin =
        hasPermission(user, 'deleteOwn') || hasPermission(user, 'deleteOthers') || hasPermission(user, 'master');

    return (
        <div className="min-h-screen bg-canvas font-sans text-ink">
            <header className="sticky top-0 z-30 border-b border-black/5 bg-white/90 backdrop-blur-2xl backdrop-saturate-150 supports-[backdrop-filter]:bg-white/70">
                <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2.5 sm:min-h-[60px] sm:flex-nowrap sm:px-6 sm:py-2 lg:px-8">
                    <Link
                        href="/projects"
                        className="flex shrink-0 items-center gap-2.5 rounded-xl focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                    >
                        <span className="flex h-9 w-9 items-center justify-center rounded-[11px] bg-gradient-to-b from-primary to-primary-hover font-display text-[15px] font-bold text-white shadow-[0_1px_2px_rgba(0,0,0,0.14),inset_0_1px_0_rgba(255,255,255,0.22)]">
                            N
                        </span>
                        <span className="flex flex-col leading-none">
                            <span className="font-display text-[15px] font-semibold tracking-[-0.02em] text-ink">
                                Nuralink
                            </span>
                            {user ? (
                                <span className="mt-1 text-[11px] font-medium text-muted">{user.workspace_name}</span>
                            ) : null}
                        </span>
                    </Link>

                    {user ? (
                        <nav
                            aria-label="Navigasi utama"
                            className="no-scrollbar order-3 flex w-full max-w-full flex-nowrap items-center gap-0.5 overflow-x-auto rounded-3xl bg-black/[0.04] p-1 sm:order-none sm:mx-0 sm:w-auto sm:min-w-0 sm:flex-1 sm:flex-wrap sm:overflow-visible"
                        >
                            <NavLink href="/projects" active={isActive(url, '/projects')}>
                                Projects
                            </NavLink>
                            {canViewPages ? (
                                <NavLink href="/pages" active={isActive(url, '/pages')}>
                                    Pages
                                </NavLink>
                            ) : null}
                            {canViewMicrosites ? (
                                <NavLink href="/microsites" active={isActive(url, '/microsites')}>
                                    Microsites
                                </NavLink>
                            ) : null}
                            {canViewDocuments ? (
                                <NavLink href="/documents" active={isActive(url, '/documents')}>
                                    Documents
                                </NavLink>
                            ) : null}
                            <NavLink href="/library" active={isActive(url, '/library')}>
                                Library
                            </NavLink>
                            {canViewLinks ? (
                                <NavLink href="/links" active={isActive(url, '/links')}>
                                    Links
                                </NavLink>
                            ) : null}
                            {canViewMasterData ? (
                                <NavLink href="/master-data" active={isActive(url, '/master-data')}>
                                    Master Data
                                </NavLink>
                            ) : null}
                            {canViewResponses ? (
                                <NavLink href="/responses" active={isActive(url, '/responses')}>
                                    Responses
                                </NavLink>
                            ) : null}
                            {canViewResponses ? (
                                <NavLink href="/analytics" active={isActive(url, '/analytics')}>
                                    Analytics
                                </NavLink>
                            ) : null}
                            {canViewOperations ? (
                                <NavLink href="/operations" active={isActive(url, '/operations')}>
                                    Operations
                                </NavLink>
                            ) : null}
                            {canViewRecycleBin ? (
                                <NavLink href="/recycle-bin" active={isActive(url, '/recycle-bin')}>
                                    Recycle Bin
                                </NavLink>
                            ) : null}
                            {canCheckin ? (
                                <NavLink href="/check-in" active={isActive(url, '/check-in')}>
                                    Check-in
                                </NavLink>
                            ) : null}
                            {canViewReports ? (
                                <NavLink href="/reports" active={isActive(url, '/reports')}>
                                    Reports
                                </NavLink>
                            ) : null}
                            {canManagePeople ? (
                                <>
                                    <NavLink href="/people/users" active={isActive(url, '/people/users')}>
                                        Users
                                    </NavLink>
                                    <NavLink href="/people/invitations" active={isActive(url, '/people/invitations')}>
                                        Invitations
                                    </NavLink>
                                    <NavLink href="/people/roles" active={isActive(url, '/people/roles')}>
                                        Roles
                                    </NavLink>
                                </>
                            ) : null}
                            {canViewSettings ? (
                                <NavLink href="/settings" active={isActive(url, '/settings')}>
                                    Settings
                                </NavLink>
                            ) : null}
                        </nav>
                    ) : null}

                    {user ? (
                        <div className="ml-auto flex shrink-0 items-center gap-2">
                            <div className="flex items-center gap-2.5">
                                <span
                                    aria-hidden="true"
                                    title={`${user.name} · ${user.email}`}
                                    className="flex h-8 w-8 items-center justify-center rounded-full bg-primary/10 text-[13px] font-semibold text-primary ring-1 ring-primary/10"
                                >
                                    {user.name.slice(0, 1).toUpperCase()}
                                </span>
                                <div className="hidden max-w-[150px] leading-tight md:block">
                                    <p className="truncate text-[13px] font-semibold text-ink">{user.name}</p>
                                    <p className="truncate text-[11px] text-muted">{user.email}</p>
                                </div>
                            </div>
                            <span className="hidden h-5 w-px bg-black/10 md:block" aria-hidden="true" />
                            <Link href="/logout" method="post" as="button" className={buttonClasses('ghost', 'sm')}>
                                Keluar
                            </Link>
                        </div>
                    ) : null}
                </div>
            </header>

            <main className="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 py-8 sm:px-6 sm:py-10 lg:px-8">
                {toast ? (
                    <div
                        role="status"
                        className="animate-toast-in flex items-start gap-3 rounded-2xl bg-emerald-50/95 px-4 py-3.5 text-sm font-medium text-emerald-900 shadow-float ring-1 ring-emerald-600/15"
                    >
                        <span
                            aria-hidden="true"
                            className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-emerald-600 text-white"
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
                            <h1 className="font-display text-[28px] leading-[1.12] font-semibold tracking-[-0.03em] text-ink sm:text-[34px]">
                                {title}
                            </h1>
                            {description ? (
                                <p className="mt-2 max-w-2xl text-[15px] leading-relaxed text-muted">{description}</p>
                            ) : null}
                        </div>
                        {actions ? <div className="flex shrink-0 flex-wrap items-center gap-2">{actions}</div> : null}
                    </div>

                    {children}
                </div>
            </main>
        </div>
    );
}

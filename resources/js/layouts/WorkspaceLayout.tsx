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
            className={`flex h-8 shrink-0 items-center rounded-lg px-3 text-sm font-medium whitespace-nowrap transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus ${
                active ? 'bg-primary/10 text-primary' : 'text-ink/70 hover:bg-line/60 hover:text-ink'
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
    const canViewDocuments =
        hasPermission(user, 'edit') || hasPermission(user, 'approve') || hasPermission(user, 'responses');
    const canViewLinks =
        hasPermission(user, 'create') || hasPermission(user, 'edit') || hasPermission(user, 'responses');
    const canViewMasterData = hasPermission(user, 'master');
    const canViewResponses = hasPermission(user, 'responses');
    const canViewReports = hasPermission(user, 'responses') && hasPermission(user, 'export');

    return (
        <div className="min-h-screen bg-canvas font-sans text-ink">
            <header className="sticky top-0 z-20 border-b border-line bg-white/90 backdrop-blur">
                <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2.5 sm:h-16 sm:flex-nowrap sm:px-6 sm:py-0">
                    <Link
                        href="/projects"
                        className="flex shrink-0 items-center gap-3 rounded-lg focus-visible:outline-2 focus-visible:outline-focus"
                    >
                        <span className="flex h-9 w-9 items-center justify-center rounded-xl bg-primary font-display text-base font-extrabold text-white shadow-sm">
                            N
                        </span>
                        <span className="flex flex-col leading-tight">
                            <span className="font-display text-base font-extrabold tracking-tight">Nuralink</span>
                            {user ? <span className="text-[11px] text-muted">{user.workspace_name}</span> : null}
                        </span>
                    </Link>

                    {user ? (
                        <nav
                            aria-label="Navigasi utama"
                            className="order-3 -mx-1 flex w-full items-center gap-1 overflow-x-auto px-1 pb-0.5 sm:order-none sm:mx-0 sm:w-auto sm:flex-1 sm:overflow-visible sm:px-0 sm:pb-0"
                        >
                            <NavLink href="/projects" active={isActive(url, '/projects')}>
                                Projects
                            </NavLink>
                            {canViewPages ? (
                                <NavLink href="/pages" active={isActive(url, '/pages')}>
                                    Pages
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
                        <div className="ml-auto flex shrink-0 items-center gap-3">
                            <div className="hidden text-right sm:block">
                                <p className="text-sm font-semibold leading-tight text-ink">{user.name}</p>
                                <p className="text-[11px] text-muted">
                                    {user.email} · {user.role_id}
                                </p>
                            </div>
                            <span className="flex h-9 w-9 items-center justify-center rounded-full bg-canvas text-sm font-bold text-primary ring-1 ring-line">
                                {user.name.slice(0, 1).toUpperCase()}
                            </span>
                            <Link href="/logout" method="post" as="button" className={buttonClasses('ghost', 'sm')}>
                                Keluar
                            </Link>
                        </div>
                    ) : null}
                </div>
            </header>

            <main className="mx-auto flex max-w-6xl flex-col gap-6 px-4 py-8 sm:px-6">
                {toast ? (
                    <div
                        role="status"
                        className="rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-900"
                    >
                        {toast}
                    </div>
                ) : null}

                <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
                    <div>
                        <h1 className="font-display text-2xl font-extrabold tracking-tight text-ink sm:text-3xl">
                            {title}
                        </h1>
                        {description ? <p className="mt-1 max-w-2xl text-sm text-muted">{description}</p> : null}
                    </div>
                    {actions ? <div className="flex items-center gap-2">{actions}</div> : null}
                </div>

                {children}
            </main>
        </div>
    );
}

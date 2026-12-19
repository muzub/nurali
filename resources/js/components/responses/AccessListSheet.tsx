import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';

import type { AccessActor, AccessList } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';

interface AccessListSheetProps {
    assetId: string;
    submissionId: string;
    onClose: () => void;
}

interface AccessFilters {
    q: string;
    kind: string;
    capability: string;
}

const KIND_LABELS: Record<string, string> = {
    internal: 'Internal',
    external: 'Eksternal',
};

const SOURCE_LABELS: Record<string, string> = {
    workspace: 'Workspace',
    page: 'Roster halaman',
    link: 'Tautan diskusi',
};

const CAPABILITY_LABELS: Array<{ id: string; label: string }> = [
    { id: 'view', label: 'Lihat jawaban' },
    { id: 'chat', label: 'Kirim pesan' },
    { id: 'status', label: 'Ubah status' },
];

function buildAccessUrl(assetId: string, submissionId: string, filters: AccessFilters, after: string | null): string {
    const search = new URLSearchParams();
    const q = filters.q.trim();
    if (q !== '') search.set('q', q);
    if (filters.kind !== '') search.set('kind', filters.kind);
    if (filters.capability !== '') search.set('capability', filters.capability);
    search.set('limit', '100');
    if (after !== null && after !== '') search.set('after', after);
    return `/responses/${encodeURIComponent(assetId)}/${encodeURIComponent(submissionId)}/access?${search.toString()}`;
}

async function loadAccessList(
    assetId: string,
    submissionId: string,
    filters: AccessFilters,
    after: string | null = null,
): Promise<AccessList> {
    const response = await fetch(buildAccessUrl(assetId, submissionId, filters, after), {
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
        },
    });
    if (!response.ok) {
        let message = 'Daftar akses gagal dimuat.';
        try {
            const body = (await response.json()) as { message?: unknown };
            if (typeof body.message === 'string' && body.message.trim() !== '') {
                message = body.message.trim();
            }
        } catch {
            // Keep the fallback message when the error body is not JSON.
        }
        throw new Error(message);
    }
    return (await response.json()) as AccessList;
}

function actorCapabilityLabels(actor: AccessActor): string[] {
    const labels: string[] = [];
    if (actor.capabilities.view_answers) labels.push('Lihat jawaban');
    if (actor.capabilities.send_message) labels.push('Kirim pesan');
    if (actor.capabilities.change_status) labels.push('Ubah status');
    return labels;
}

export default function AccessListSheet({ assetId, submissionId, onClose }: AccessListSheetProps) {
    const titleId = useId();
    const descriptionId = useId();
    const searchId = useId();
    const kindId = useId();
    const capabilityId = useId();
    const dialogRef = useRef<HTMLDivElement>(null);
    const previousFocusRef = useRef<HTMLElement | null>(null);
    const requestRef = useRef(0);

    const [q, setQ] = useState('');
    const [debouncedQ, setDebouncedQ] = useState('');
    const [kind, setKind] = useState('');
    const [capability, setCapability] = useState('');
    const [actors, setActors] = useState<AccessActor[]>([]);
    const [total, setTotal] = useState(0);
    const [nextCursor, setNextCursor] = useState<string | null>(null);
    const [loading, setLoading] = useState(true);
    const [loadingMore, setLoadingMore] = useState(false);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        const previousOverflow = document.body.style.overflow;
        document.body.style.overflow = 'hidden';
        const focusTimer = window.setTimeout(() => dialogRef.current?.focus(), 0);

        return () => {
            window.clearTimeout(focusTimer);
            document.body.style.overflow = previousOverflow;
            if (previousFocusRef.current?.isConnected) {
                previousFocusRef.current.focus();
            }
        };
    }, []);

    useEffect(() => {
        const timer = window.setTimeout(() => setDebouncedQ(q), 250);
        return () => window.clearTimeout(timer);
    }, [q]);

    useEffect(() => {
        const requestId = ++requestRef.current;
        setLoading(true);
        setError(null);
        loadAccessList(assetId, submissionId, { q: debouncedQ, kind, capability })
            .then((data) => {
                if (requestId !== requestRef.current) return;
                setActors(data.actors);
                setTotal(data.total);
                setNextCursor(data.next_cursor);
            })
            .catch((cause: unknown) => {
                if (requestId !== requestRef.current) return;
                setError(cause instanceof Error ? cause.message : 'Daftar akses gagal dimuat.');
                setActors([]);
                setTotal(0);
                setNextCursor(null);
            })
            .finally(() => {
                if (requestId === requestRef.current) setLoading(false);
            });
    }, [assetId, submissionId, debouncedQ, kind, capability]);

    async function loadMore() {
        if (nextCursor === null || loadingMore || loading) {
            return;
        }
        setLoadingMore(true);
        setError(null);
        try {
            const data = await loadAccessList(assetId, submissionId, { q: debouncedQ, kind, capability }, nextCursor);
            setActors((current) => [...current, ...data.actors]);
            setTotal(data.total);
            setNextCursor(data.next_cursor);
        } catch (cause) {
            setError(cause instanceof Error ? cause.message : 'Daftar akses gagal dimuat.');
        } finally {
            setLoadingMore(false);
        }
    }

    function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (event.key === 'Escape') {
            event.preventDefault();
            onClose();
        }
    }

    return (
        <div
            className="ui-overlay animate-fade-in fixed inset-0 z-50 flex items-end justify-center p-0 sm:items-center sm:p-4"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) {
                    onClose();
                }
            }}
        >
            <div
                ref={dialogRef}
                role="dialog"
                aria-modal="true"
                aria-labelledby={titleId}
                aria-describedby={descriptionId}
                aria-busy={loading || loadingMore || undefined}
                tabIndex={-1}
                onKeyDown={handleKeyDown}
                className="ui-dialog animate-scale-in relative flex max-h-[92vh] w-full max-w-2xl flex-col gap-4 overflow-hidden rounded-t-[var(--r-xl)] p-5 outline-none sm:rounded-[var(--r-xl)] sm:p-6"
            >
                <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                        <h2
                            id={titleId}
                            className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink"
                        >
                            Siapa yang punya akses
                        </h2>
                        <p id={descriptionId} className="mt-1 text-xs leading-relaxed text-muted">
                            Cari anggota, petugas, atau penerima tautan yang dapat melihat dan menanggapi respons ini.
                        </p>
                    </div>
                    <button
                        type="button"
                        onClick={onClose}
                        aria-label="Tutup daftar akses"
                        className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--r-sm)] text-muted transition-colors duration-150 hover:bg-[var(--surface-2)] hover:text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--primary)]"
                    >
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="1.8"
                            strokeLinecap="round"
                            className="h-4 w-4"
                            aria-hidden="true"
                        >
                            <path d="m6 6 12 12M18 6 6 18" />
                        </svg>
                    </button>
                </div>

                <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto_auto]">
                    <div className="flex flex-col">
                        <label htmlFor={searchId} className="field-label">
                            Cari
                        </label>
                        <input
                            id={searchId}
                            type="search"
                            value={q}
                            onChange={(event) => setQ(event.target.value)}
                            placeholder="Nama atau peran…"
                            autoComplete="off"
                            className="input-field h-11"
                        />
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor={kindId} className="field-label">
                            Jenis
                        </label>
                        <select
                            id={kindId}
                            value={kind}
                            onChange={(event) => setKind(event.target.value)}
                            className="select-field h-11"
                        >
                            <option value="">Semua</option>
                            <option value="internal">Internal</option>
                            <option value="external">Eksternal</option>
                        </select>
                    </div>
                    <div className="flex flex-col">
                        <label htmlFor={capabilityId} className="field-label">
                            Akses
                        </label>
                        <select
                            id={capabilityId}
                            value={capability}
                            onChange={(event) => setCapability(event.target.value)}
                            className="select-field h-11"
                        >
                            <option value="">Semua</option>
                            {CAPABILITY_LABELS.map((item) => (
                                <option key={item.id} value={item.id}>
                                    {item.label}
                                </option>
                            ))}
                        </select>
                    </div>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted">
                    <span aria-live="polite">
                        {loading ? 'Memuat daftar akses…' : `${actors.length} dari ${total} aktor`}
                    </span>
                    {nextCursor !== null ? <span>Muat lebih banyak untuk melihat sisanya.</span> : null}
                </div>

                {error !== null ? (
                    <p role="alert" className="alert alert-danger">
                        {error}
                    </p>
                ) : null}

                {!loading && actors.length === 0 && error === null ? (
                    <p className="surface-inset border-dashed px-4 py-6 text-center text-xs text-muted">
                        Tidak ada aktor yang cocok dengan filter.
                    </p>
                ) : (
                    <ul className="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto pr-1">
                        {actors.map((actor, index) => {
                            const capabilityLabels = actorCapabilityLabels(actor);
                            const isActive = actor.access_state === 'active';
                            return (
                                <li
                                    key={`${actor.source}-${actor.display_name}-${actor.kind}-${index}`}
                                    className="surface-inset flex flex-col gap-2 px-3 py-2.5"
                                >
                                    <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="min-w-0">
                                            <p className="text-sm font-semibold break-words text-ink">
                                                {actor.display_name}
                                            </p>
                                            <p className="mt-0.5 text-xs text-muted">{actor.role_label}</p>
                                        </div>
                                        <div className="flex flex-wrap items-center gap-1.5">
                                            <Badge tone={actor.kind === 'internal' ? 'info' : 'neutral'}>
                                                {KIND_LABELS[actor.kind] ?? actor.kind}
                                            </Badge>
                                            <Badge tone={isActive ? 'success' : 'warning'}>
                                                {isActive ? 'Aktif' : 'Perlu tautan'}
                                            </Badge>
                                        </div>
                                    </div>
                                    <div className="flex flex-wrap items-center gap-1.5">
                                        <span className="chip">{SOURCE_LABELS[actor.source] ?? actor.source}</span>
                                        {typeof actor.page_count === 'number' ? (
                                            <span className="chip">{actor.page_count} entri roster</span>
                                        ) : null}
                                        {capabilityLabels.map((label) => (
                                            <Badge key={label} tone="primary">
                                                {label}
                                            </Badge>
                                        ))}
                                    </div>
                                </li>
                            );
                        })}
                    </ul>
                )}

                <div className="flex flex-wrap items-center justify-end gap-2 border-t border-[var(--border)] pt-3">
                    {nextCursor !== null ? (
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={() => void loadMore()}
                            disabled={loadingMore || loading}
                        >
                            {loadingMore ? 'Memuat…' : 'Muat lebih banyak'}
                        </Button>
                    ) : null}
                    <Button type="button" variant="secondary" size="sm" onClick={onClose}>
                        Tutup
                    </Button>
                </div>
            </div>
        </div>
    );
}

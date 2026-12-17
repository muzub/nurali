import { router } from '@inertiajs/react';
import { useMemo, useState } from 'react';

import { formatDate } from '../../lib/format';
import { matchesOptionList } from '../../lib/optionCatalog';
import { firstErrorMessage } from '../../schemas/masterData';
import type { MasterDataAbilities, OptionList, Project } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import { selectClasses } from './shared';

type SortKey = 'name' | 'newest' | 'options';

interface OptionListCatalogProps {
    optionLists: OptionList[];
    projects: Project[];
    selectedId: string | null;
    abilities: MasterDataAbilities;
    onSelect: (id: string) => void;
    onPublish: (id: string) => void;
    onCreateNew: () => void;
}

export default function OptionListCatalog({
    optionLists,
    projects,
    selectedId,
    abilities,
    onSelect,
    onPublish,
    onCreateNew,
}: OptionListCatalogProps) {
    const [query, setQuery] = useState('');
    const [sort, setSort] = useState<SortKey>('name');

    const filtered = useMemo(() => {
        const list = optionLists.filter((item) => matchesOptionList(item, query));
        const sorted = [...list];

        if (sort === 'name') {
            sorted.sort((a, b) => a.name.localeCompare(b.name, 'id', { sensitivity: 'base' }));
        } else if (sort === 'newest') {
            sorted.sort((a, b) => {
                const timeA = Date.parse(a.updated_at);
                const timeB = Date.parse(b.updated_at);

                if (!Number.isNaN(timeA) && !Number.isNaN(timeB) && timeA !== timeB) {
                    return timeB - timeA;
                }

                return b.updated_at.localeCompare(a.updated_at);
            });
        } else {
            sorted.sort(
                (a, b) =>
                    b.options.length - a.options.length || a.name.localeCompare(b.name, 'id', { sensitivity: 'base' }),
            );
        }

        return sorted;
    }, [optionLists, query, sort]);

    return (
        <section
            aria-label="Katalog option list"
            className="flex flex-col gap-4 rounded-3xl border border-black/5 bg-white p-6 shadow-card lg:sticky lg:top-24"
        >
            <div className="flex items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Katalog option list
                    </h2>
                    <p className="mt-1 text-xs text-muted">
                        {optionLists.length} option list · pilih kartu untuk mengedit atau mempublikasikan
                    </p>
                </div>
                {abilities.create && selectedId ? (
                    <Button type="button" variant="secondary" size="sm" onClick={onCreateNew}>
                        Option list baru
                    </Button>
                ) : null}
            </div>

            <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_150px]">
                <TextField
                    id="option-list-search"
                    label="Cari option list"
                    placeholder="Cari nama atau alias…"
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                    autoComplete="off"
                />
                <FieldShell id="option-list-sort" label="Urutkan">
                    <select
                        id="option-list-sort"
                        value={sort}
                        onChange={(event) => setSort(event.target.value as SortKey)}
                        className={selectClasses}
                    >
                        <option value="name">Nama</option>
                        <option value="newest">Terbaru</option>
                        <option value="options">Jumlah opsi</option>
                    </select>
                </FieldShell>
            </div>

            {optionLists.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Belum ada option list di workspace ini.
                </p>
            ) : filtered.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                    Tidak ada option list yang cocok dengan pencarian.
                </p>
            ) : (
                <>
                    <p className="text-[11px] text-muted">
                        Menampilkan {filtered.length} dari {optionLists.length} option list.
                    </p>
                    <div className="flex flex-col gap-2.5 lg:max-h-[calc(100vh-24rem)] lg:overflow-y-auto lg:pr-1">
                        {filtered.map((optionList) => (
                            <OptionListCard
                                key={optionList.id}
                                list={optionList}
                                projects={projects}
                                selected={optionList.id === selectedId}
                                abilities={abilities}
                                onSelect={onSelect}
                                onPublish={onPublish}
                            />
                        ))}
                    </div>
                </>
            )}
        </section>
    );
}

function OptionListCard({
    list,
    projects,
    selected,
    abilities,
    onSelect,
    onPublish,
}: {
    list: OptionList;
    projects: Project[];
    selected: boolean;
    abilities: MasterDataAbilities;
    onSelect: (id: string) => void;
    onPublish: (id: string) => void;
}) {
    const [confirmingDelete, setConfirmingDelete] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const [deleteError, setDeleteError] = useState<string | null>(null);

    const publication = list.publication;
    const isOfficial = publication.official;
    const aliases = publication.aliases ?? [];
    const grantIds = publication.projects ?? [];
    const parentEntries = Object.entries(publication.parents ?? {});
    const projectNames = new Map(projects.map((project) => [project.id, project.name]));
    const grantNames = grantIds.map((id) => projectNames.get(id) ?? id);
    const firstOptions = list.options.slice(0, 6);
    const remainingOptions = Math.max(0, list.options.length - firstOptions.length);

    function handleDelete() {
        if (deleting) {
            return;
        }

        setDeleteError(null);
        setDeleting(true);
        router.delete(`/master-data/option-lists/${list.id}`, {
            preserveScroll: true,
            onSuccess: () => {
                setConfirmingDelete(false);
            },
            onError: (serverErrors) => {
                setDeleteError(firstErrorMessage(serverErrors, 'Gagal menghapus option list.'));
            },
            onFinish: () => setDeleting(false),
        });
    }

    return (
        <article
            className={`flex flex-col gap-3 rounded-2xl border p-4 transition-colors ${
                selected
                    ? 'border-primary/40 bg-primary/[0.06] ring-1 ring-primary/15'
                    : 'border-black/5 bg-white hover:border-primary/20'
            }`}
        >
            <div className="flex items-start justify-between gap-2">
                <button
                    type="button"
                    onClick={() => onSelect(list.id)}
                    aria-current={selected ? 'true' : undefined}
                    className="min-w-0 text-left font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink hover:text-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                >
                    {list.name.trim() || 'Tanpa nama'}
                </button>
                {isOfficial ? (
                    <span className="shrink-0">
                        <Badge tone="success">Resmi</Badge>
                    </span>
                ) : null}
            </div>

            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-muted">
                <span className="font-semibold text-ink/75">{list.options.length} opsi</span>
                <span>{grantIds.length} grant proyek</span>
                <span>{parentEntries.length} parent</span>
                <span>
                    <time dateTime={list.updated_at} title={list.updated_at}>
                        {formatDate(list.updated_at) || '—'}
                    </time>
                </span>
            </div>

            <dl className="flex flex-col gap-1 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2 text-[11px]">
                <div className="flex gap-1.5">
                    <dt className="shrink-0 font-semibold text-muted">Status</dt>
                    <dd className="min-w-0 break-words text-ink/80">
                        {isOfficial ? 'Resmi (official)' : 'Belum resmi'}
                    </dd>
                </div>
                <div className="flex gap-1.5">
                    <dt className="shrink-0 font-semibold text-muted">Alias</dt>
                    <dd className="min-w-0 break-words text-ink/80">{aliases.length > 0 ? aliases.join(', ') : '—'}</dd>
                </div>
                <div className="flex gap-1.5">
                    <dt className="shrink-0 font-semibold text-muted">Grant</dt>
                    <dd className="min-w-0 break-words text-ink/80">
                        {grantNames.length > 0 ? grantNames.join(', ') : '—'}
                    </dd>
                </div>
                <div className="flex gap-1.5">
                    <dt className="shrink-0 font-semibold text-muted">Parent</dt>
                    <dd className="min-w-0 break-words text-ink/80">
                        {parentEntries.length > 0
                            ? parentEntries.map(([key, parent]) => `${key} → ${parent}`).join('; ')
                            : '—'}
                    </dd>
                </div>
            </dl>

            <div className="flex flex-wrap items-center gap-1.5">
                {firstOptions.map((option, index) => (
                    <span
                        key={`${option}-${index}`}
                        className="inline-flex max-w-full items-center truncate rounded-md bg-black/[0.05] px-2 py-0.5 text-[11px] text-ink/80 ring-1 ring-black/5"
                        title={option}
                    >
                        {option}
                    </span>
                ))}
                {remainingOptions > 0 ? (
                    <span className="rounded-md bg-primary/10 px-2 py-0.5 text-[11px] font-semibold text-primary">
                        +{remainingOptions}
                    </span>
                ) : null}
                {list.options.length === 0 ? <span className="text-[11px] text-muted">Belum ada opsi.</span> : null}
            </div>

            {deleteError ? (
                <p role="alert" className="text-xs leading-relaxed text-rose-700">
                    {deleteError}
                </p>
            ) : null}

            {confirmingDelete ? (
                <div
                    role="alertdialog"
                    aria-label={`Konfirmasi hapus ${list.name}`}
                    className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-900"
                >
                    <p className="leading-relaxed">Hapus option list ini? Tindakan ini tidak dapat dibatalkan.</p>
                    <div className="flex flex-wrap items-center gap-2">
                        <Button type="button" variant="danger" size="sm" onClick={handleDelete} disabled={deleting}>
                            {deleting ? 'Menghapus…' : 'Ya, hapus'}
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            onClick={() => {
                                setConfirmingDelete(false);
                                setDeleteError(null);
                            }}
                            disabled={deleting}
                        >
                            Batal
                        </Button>
                    </div>
                </div>
            ) : (
                <div className="flex flex-wrap items-center gap-1.5 border-t border-black/8 pt-3">
                    <Button type="button" variant="secondary" size="sm" onClick={() => onSelect(list.id)}>
                        {abilities.edit ? 'Edit' : 'Lihat'}
                    </Button>
                    {abilities.publish ? (
                        <Button type="button" variant="ghost" size="sm" onClick={() => onPublish(list.id)}>
                            Publikasi
                        </Button>
                    ) : null}
                    {abilities.delete ? (
                        <Button
                            type="button"
                            variant="danger"
                            size="sm"
                            onClick={() => {
                                setConfirmingDelete(true);
                                setDeleteError(null);
                            }}
                            disabled={deleting}
                        >
                            Hapus
                        </Button>
                    ) : null}
                </div>
            )}
        </article>
    );
}

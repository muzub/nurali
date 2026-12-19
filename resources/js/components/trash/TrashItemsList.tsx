import { formatDateTime } from '../../lib/format';
import {
    normalizeHexColor,
    recycleItemActor,
    recycleItemProject,
    recycleItemSlug,
    recycleItemTitle,
    safeCount,
} from '../../lib/recycleBin';
import type { RecycleItem } from '../../types';
import Button from '../ui/Button';
import TrashModuleBadge from './TrashModuleBadge';

interface TrashItemsListProps {
    items: RecycleItem[];
    onRestore: (item: RecycleItem) => void;
    onPurge: (item: RecycleItem) => void;
}

function TrashTimestamp({ value, stacked = false }: { value?: string | null; stacked?: boolean }) {
    const raw = typeof value === 'string' ? value.trim() : '';
    const formatted = raw === '' ? '' : formatDateTime(raw);

    if (formatted === '') {
        return <span className="text-muted">—</span>;
    }

    if (!stacked) {
        return (
            <time dateTime={raw} title={raw} className="text-xs whitespace-nowrap text-ink/85 tabular-nums">
                {formatted}
            </time>
        );
    }

    const parts = formatted.split(' · ');
    const datePart = parts[0] ?? formatted;
    const timePart = parts[1] ?? '';

    return (
        <time
            dateTime={raw}
            title={raw}
            className="block text-xs leading-snug whitespace-nowrap text-ink/85 tabular-nums"
        >
            <span className="block">{datePart}</span>
            {timePart !== '' ? <span className="block text-[11px] text-muted">{timePart}</span> : null}
        </time>
    );
}

function ProjectValue({ item }: { item: RecycleItem }) {
    const name = recycleItemProject(item);

    if (name === '') {
        return <span className="text-muted">—</span>;
    }

    const color = normalizeHexColor(item.project_color);

    return (
        <span className="inline-flex min-w-0 max-w-full items-center gap-2">
            <span
                aria-hidden="true"
                className={`h-2.5 w-2.5 shrink-0 rounded-full ${color === null ? 'bg-black/15' : ''}`}
                style={color === null ? undefined : { backgroundColor: color }}
            />
            <span className="truncate text-xs text-ink/85" title={name}>
                {name}
            </span>
        </span>
    );
}

function ImpactValue({ item }: { item: RecycleItem }) {
    const children = safeCount(item.child_count);
    const responses = safeCount(item.responses);
    const attachments = safeCount(item.attachments);

    return (
        <span className="block">
            <span className="block text-xs font-medium whitespace-nowrap text-ink/85 tabular-nums">
                {children} item
            </span>
            <span className="block text-[11px] whitespace-nowrap text-muted tabular-nums">
                {responses} respons · {attachments} lampiran
            </span>
        </span>
    );
}

function ItemActions({
    item,
    onRestore,
    onPurge,
    size,
}: {
    item: RecycleItem;
    onRestore: TrashItemsListProps['onRestore'];
    onPurge: TrashItemsListProps['onPurge'];
    size: 'sm' | 'md';
}) {
    const title = recycleItemTitle(item);

    return (
        <div className="flex flex-wrap items-center gap-1.5">
            {item.can_restore ? (
                <Button
                    type="button"
                    variant="secondary"
                    size={size}
                    onClick={() => onRestore(item)}
                    aria-label={`Pulihkan ${title}`}
                >
                    Pulihkan
                </Button>
            ) : (
                <span className="inline-flex" title="Anda tidak memiliki izin untuk memulihkan item ini.">
                    <Button
                        type="button"
                        variant="secondary"
                        size={size}
                        disabled
                        aria-label={`Pulihkan ${title} (tidak diizinkan)`}
                    >
                        Pulihkan
                    </Button>
                </span>
            )}
            {item.can_purge ? (
                <Button
                    type="button"
                    variant="danger"
                    size={size}
                    onClick={() => onPurge(item)}
                    aria-label={`Hapus permanen ${title}`}
                >
                    Hapus permanen
                </Button>
            ) : null}
        </div>
    );
}

function ItemIdentity({ item, headingLevel }: { item: RecycleItem; headingLevel: 'table' | 'card' }) {
    const title = recycleItemTitle(item);
    const slug = recycleItemSlug(item);

    return (
        <div className="flex min-w-0 flex-col items-start gap-1.5">
            <TrashModuleBadge module={item.origin_module} />
            <div className="min-w-0">
                {headingLevel === 'card' ? (
                    <h3 className="text-sm leading-snug font-semibold break-words text-ink" title={title}>
                        {title}
                    </h3>
                ) : (
                    <p className="text-[13px] leading-snug font-medium break-words text-ink" title={title}>
                        {title}
                    </p>
                )}
                {slug !== '' ? (
                    <code className="mt-0.5 block font-mono text-[11px] break-all text-ink/70">/{slug}</code>
                ) : null}
            </div>
        </div>
    );
}

export default function TrashItemsList({ items, onRestore, onPurge }: TrashItemsListProps) {
    return (
        <>
            <div className="hidden overflow-x-auto rounded-2xl border border-black/5 bg-white lg:block">
                <table className="w-full min-w-[920px] border-collapse text-left text-[13px]">
                    <caption className="sr-only">Daftar item terhapus di recycle bin, terbaru lebih dulu</caption>
                    <thead>
                        <tr className="border-b border-black/5 text-xs font-medium text-muted">
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Item
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Proyek
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Dihapus
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Purge setelah
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Dampak
                            </th>
                            <th scope="col" className="px-3 py-2.5 font-medium">
                                Aksi
                            </th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-black/5">
                        {items.map((item) => {
                            const actor = recycleItemActor(item);

                            return (
                                <tr key={item.id} className="align-middle transition-colors hover:bg-black/[0.02]">
                                    <td className="max-w-[280px] px-3 py-3">
                                        <ItemIdentity item={item} headingLevel="table" />
                                    </td>
                                    <td className="max-w-[170px] px-3 py-3">
                                        <ProjectValue item={item} />
                                    </td>
                                    <td className="px-3 py-3">
                                        <TrashTimestamp value={item.deleted_at} stacked />
                                        {actor !== '' ? (
                                            <span
                                                className="mt-0.5 block max-w-[140px] truncate text-[11px] text-muted"
                                                title={`Dihapus oleh ${actor}`}
                                            >
                                                oleh {actor}
                                            </span>
                                        ) : null}
                                    </td>
                                    <td className="px-3 py-3">
                                        <TrashTimestamp value={item.purge_after} stacked />
                                    </td>
                                    <td className="px-3 py-3">
                                        <ImpactValue item={item} />
                                    </td>
                                    <td className="px-3 py-3">
                                        <ItemActions item={item} onRestore={onRestore} onPurge={onPurge} size="sm" />
                                    </td>
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </div>

            <ul className="flex flex-col gap-3 lg:hidden">
                {items.map((item) => {
                    const actor = recycleItemActor(item);

                    return (
                        <li key={item.id}>
                            <article className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
                                <ItemIdentity item={item} headingLevel="card" />

                                <dl className="grid grid-cols-2 gap-x-3 gap-y-2.5 text-xs">
                                    <div className="min-w-0">
                                        <dt className="text-muted">Proyek</dt>
                                        <dd className="mt-0.5">
                                            <ProjectValue item={item} />
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Dihapus</dt>
                                        <dd className="mt-0.5">
                                            <TrashTimestamp value={item.deleted_at} stacked />
                                            {actor !== '' ? (
                                                <span className="mt-0.5 block text-[11px] break-words text-muted">
                                                    oleh {actor}
                                                </span>
                                            ) : null}
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Purge setelah</dt>
                                        <dd className="mt-0.5">
                                            <TrashTimestamp value={item.purge_after} stacked />
                                        </dd>
                                    </div>
                                    <div className="min-w-0">
                                        <dt className="text-muted">Dampak</dt>
                                        <dd className="mt-0.5">
                                            <ImpactValue item={item} />
                                        </dd>
                                    </div>
                                </dl>

                                <div className="border-t border-black/8 pt-3">
                                    <ItemActions item={item} onRestore={onRestore} onPurge={onPurge} size="md" />
                                </div>
                            </article>
                        </li>
                    );
                })}
            </ul>
        </>
    );
}

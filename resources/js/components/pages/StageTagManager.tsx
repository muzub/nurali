import { router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import type { StageTag, StageTagCatalog } from '../../types';
import ToggleField from '../links/ToggleField';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';

const COLORS = ['slate', 'blue', 'emerald', 'amber', 'rose', 'violet'] as const;

type TagColor = (typeof COLORS)[number];

const COLOR_LABELS: Record<TagColor, string> = {
    slate: 'Slate',
    blue: 'Biru',
    emerald: 'Emerald',
    amber: 'Amber',
    rose: 'Rose',
    violet: 'Violet',
};

function colorTone(color: string): 'neutral' | 'info' | 'success' | 'warning' | 'danger' | 'primary' {
    switch (color) {
        case 'blue':
            return 'info';
        case 'emerald':
            return 'success';
        case 'amber':
            return 'warning';
        case 'rose':
            return 'danger';
        case 'violet':
            return 'primary';
        default:
            return 'neutral';
    }
}

function firstError(errors: Record<string, string | undefined>, fallback: string): string {
    for (const value of Object.values(errors)) {
        if (typeof value === 'string' && value.trim() !== '') {
            return value.trim();
        }
    }
    return fallback;
}

interface StageTagManagerProps {
    assetId: string;
    catalog: StageTagCatalog;
    canManage: boolean;
}

interface TagFormState {
    name: string;
    color: TagColor;
    active: boolean;
    require_note: boolean;
    pause_sla: boolean;
}

const EMPTY_FORM: TagFormState = {
    name: '',
    color: 'slate',
    active: true,
    require_note: false,
    pause_sla: false,
};

export default function StageTagManager({ assetId, catalog, canManage }: StageTagManagerProps) {
    const [addForm, setAddForm] = useState<TagFormState>(EMPTY_FORM);
    const [editId, setEditId] = useState<string | null>(null);
    const [editForm, setEditForm] = useState<TagFormState>(EMPTY_FORM);
    const [editPosition, setEditPosition] = useState('1');
    const [addPosition, setAddPosition] = useState('');
    const [confirmingId, setConfirmingId] = useState<string | null>(null);
    const [busyId, setBusyId] = useState<string | null>(null);
    const [error, setError] = useState<string | null>(null);

    const tags = catalog.tags;

    function handleAdd(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!canManage || busyId !== null) {
            return;
        }
        setError(null);
        setBusyId('add');
        const payload: Record<string, string | number | boolean> = {
            expected_revision: catalog.revision,
            name: addForm.name,
            color: addForm.color,
            active: addForm.active,
            require_note: addForm.require_note,
            pause_sla: addForm.pause_sla,
        };
        if (addPosition.trim() !== '') {
            payload.position = Number(addPosition);
        }
        router.post(`/pages/${assetId}/stage-tags`, payload, {
            preserveScroll: true,
            onSuccess: () => {
                setAddForm(EMPTY_FORM);
                setAddPosition('');
                setError(null);
            },
            onError: (errors) => setError(firstError(errors, 'Stage tag gagal ditambahkan.')),
            onFinish: () => setBusyId(null),
        });
    }

    function startEdit(tag: StageTag) {
        setError(null);
        setConfirmingId(null);
        setEditId(tag.id);
        setEditForm({
            name: tag.name,
            color: (COLORS as readonly string[]).includes(tag.color) ? (tag.color as TagColor) : 'slate',
            active: tag.active,
            require_note: tag.require_note,
            pause_sla: tag.pause_sla,
        });
        setEditPosition(String(tag.position));
    }

    function handleEdit(event: FormEvent<HTMLFormElement>, tag: StageTag) {
        event.preventDefault();
        if (!canManage || busyId !== null) {
            return;
        }
        setError(null);
        setBusyId(tag.id);
        router.patch(
            `/pages/${assetId}/stage-tags/${tag.id}`,
            {
                expected_revision: catalog.revision,
                name: editForm.name,
                color: editForm.color,
                position: editPosition.trim() === '' ? tag.position : Number(editPosition),
                active: editForm.active,
                require_note: editForm.require_note,
                pause_sla: editForm.pause_sla,
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setEditId(null);
                    setError(null);
                },
                onError: (errors) => setError(firstError(errors, 'Stage tag gagal diperbarui.')),
                onFinish: () => setBusyId(null),
            },
        );
    }

    function handleDelete(tag: StageTag) {
        if (!canManage || busyId !== null) {
            return;
        }
        setBusyId(tag.id);
        setError(null);
        router.delete(`/pages/${assetId}/stage-tags/${tag.id}`, {
            data: { expected_revision: catalog.revision },
            preserveScroll: true,
            onSuccess: () => {
                setConfirmingId(null);
                setError(null);
            },
            onError: (errors) => setError(firstError(errors, 'Stage tag gagal dihapus.')),
            onFinish: () => setBusyId(null),
        });
    }

    const busy = busyId !== null;

    return (
        <section aria-label="Manajer stage tag" className="flex flex-col gap-4 card-surface p-5 sm:p-6">
            <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Tahap permintaan (stage tag)
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Urutan tahap yang ditampilkan pada halaman pelacakan publik. Revisi katalog saat ini:{' '}
                        <span className="font-mono">{catalog.revision}</span>.
                    </p>
                </div>
                <Badge tone="neutral">{tags.length} tag</Badge>
            </div>

            {!canManage ? (
                <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                    Mengelola stage tag membutuhkan izin <span className="font-mono">responses</span>,{' '}
                    <span className="font-mono">approve</span>, dan <span className="font-mono">settings</span>.
                </p>
            ) : null}

            {error ? (
                <p role="alert" className="alert alert-danger">
                    {error}
                </p>
            ) : null}

            {tags.length === 0 ? (
                <p className="surface-inset border-dashed px-4 py-5 text-center text-xs text-muted">
                    Belum ada stage tag. Tambahkan tahap pertama di bawah ini.
                </p>
            ) : (
                <ol className="flex flex-col gap-2">
                    {tags.map((tag) => {
                        const editing = editId === tag.id;
                        const confirming = confirmingId === tag.id;
                        const inUse = tag.in_use ?? 0;
                        return (
                            <li key={tag.id} className="flex flex-col gap-3 surface-inset px-3 py-2.5">
                                {editing ? (
                                    <form onSubmit={(event) => handleEdit(event, tag)} className="flex flex-col gap-3">
                                        <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_130px_100px]">
                                            <TextField
                                                id={`stage-tag-edit-name-${tag.id}`}
                                                label="Nama tahap"
                                                value={editForm.name}
                                                onChange={(event) =>
                                                    setEditForm((current) => ({ ...current, name: event.target.value }))
                                                }
                                                maxLength={64}
                                                required
                                                disabled={busy}
                                                autoComplete="off"
                                            />
                                            <FieldShell id={`stage-tag-edit-color-${tag.id}`} label="Warna">
                                                <select
                                                    id={`stage-tag-edit-color-${tag.id}`}
                                                    value={editForm.color}
                                                    onChange={(event) =>
                                                        setEditForm((current) => ({
                                                            ...current,
                                                            color: event.target.value as TagColor,
                                                        }))
                                                    }
                                                    disabled={busy}
                                                    className="select-field h-11"
                                                >
                                                    {COLORS.map((color) => (
                                                        <option key={color} value={color}>
                                                            {COLOR_LABELS[color]}
                                                        </option>
                                                    ))}
                                                </select>
                                            </FieldShell>
                                            <TextField
                                                id={`stage-tag-edit-position-${tag.id}`}
                                                label="Posisi"
                                                type="number"
                                                min={1}
                                                max={tags.length}
                                                value={editPosition}
                                                onChange={(event) => setEditPosition(event.target.value)}
                                                disabled={busy}
                                            />
                                        </div>
                                        <div className="grid gap-2 sm:grid-cols-3">
                                            <ToggleField
                                                id={`stage-tag-edit-active-${tag.id}`}
                                                label="Aktif"
                                                checked={editForm.active}
                                                onChange={(value) =>
                                                    setEditForm((current) => ({ ...current, active: value }))
                                                }
                                                disabled={busy}
                                            />
                                            <ToggleField
                                                id={`stage-tag-edit-note-${tag.id}`}
                                                label="Wajib catatan"
                                                checked={editForm.require_note}
                                                onChange={(value) =>
                                                    setEditForm((current) => ({ ...current, require_note: value }))
                                                }
                                                disabled={busy}
                                            />
                                            <ToggleField
                                                id={`stage-tag-edit-pause-${tag.id}`}
                                                label="Jeda SLA"
                                                checked={editForm.pause_sla}
                                                onChange={(value) =>
                                                    setEditForm((current) => ({ ...current, pause_sla: value }))
                                                }
                                                disabled={busy}
                                            />
                                        </div>
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Button type="submit" size="sm" disabled={busy}>
                                                {busyId === tag.id ? 'Menyimpan…' : 'Simpan'}
                                            </Button>
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="sm"
                                                onClick={() => setEditId(null)}
                                                disabled={busy}
                                            >
                                                Batal
                                            </Button>
                                        </div>
                                    </form>
                                ) : (
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <div className="flex min-w-0 flex-wrap items-center gap-2">
                                            <span className="font-mono text-xs text-muted">#{tag.position}</span>
                                            <span className="text-sm font-semibold break-words text-ink">
                                                {tag.name}
                                            </span>
                                            <Badge tone={colorTone(tag.color)}>{tag.color}</Badge>
                                            {!tag.active ? <Badge tone="neutral">Nonaktif</Badge> : null}
                                            {tag.require_note ? <Badge tone="info">Catatan wajib</Badge> : null}
                                            {tag.pause_sla ? <Badge tone="warning">Jeda SLA</Badge> : null}
                                            {inUse > 0 ? <Badge tone="neutral">Dipakai {inUse}</Badge> : null}
                                        </div>
                                        {canManage ? (
                                            <div className="flex flex-wrap items-center gap-1.5">
                                                {confirming ? (
                                                    <>
                                                        <span className="text-xs text-muted">Hapus tag ini?</span>
                                                        <Button
                                                            type="button"
                                                            variant="danger"
                                                            size="sm"
                                                            onClick={() => handleDelete(tag)}
                                                            disabled={busy}
                                                        >
                                                            {busyId === tag.id ? 'Menghapus…' : 'Ya, hapus'}
                                                        </Button>
                                                        <Button
                                                            type="button"
                                                            variant="ghost"
                                                            size="sm"
                                                            onClick={() => setConfirmingId(null)}
                                                            disabled={busy}
                                                        >
                                                            Batal
                                                        </Button>
                                                    </>
                                                ) : (
                                                    <>
                                                        <Button
                                                            type="button"
                                                            variant="secondary"
                                                            size="sm"
                                                            onClick={() => startEdit(tag)}
                                                            disabled={busy}
                                                        >
                                                            Ubah
                                                        </Button>
                                                        <Button
                                                            type="button"
                                                            variant="ghost"
                                                            size="sm"
                                                            onClick={() => {
                                                                setError(null);
                                                                setConfirmingId(tag.id);
                                                            }}
                                                            disabled={busy}
                                                        >
                                                            Hapus
                                                        </Button>
                                                    </>
                                                )}
                                            </div>
                                        ) : null}
                                    </div>
                                )}
                            </li>
                        );
                    })}
                </ol>
            )}

            {canManage ? (
                <form onSubmit={handleAdd} className="flex flex-col gap-3 border-t border-[var(--border)] pt-4">
                    <h3 className="text-sm font-semibold text-ink">Tambah stage tag</h3>
                    <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_130px_100px]">
                        <TextField
                            id="stage-tag-add-name"
                            label="Nama tahap"
                            placeholder="Contoh: Verifikasi berkas"
                            value={addForm.name}
                            onChange={(event) => setAddForm((current) => ({ ...current, name: event.target.value }))}
                            maxLength={64}
                            required
                            disabled={busy}
                            autoComplete="off"
                        />
                        <FieldShell id="stage-tag-add-color" label="Warna">
                            <select
                                id="stage-tag-add-color"
                                value={addForm.color}
                                onChange={(event) =>
                                    setAddForm((current) => ({ ...current, color: event.target.value as TagColor }))
                                }
                                disabled={busy}
                                className="select-field h-11"
                            >
                                {COLORS.map((color) => (
                                    <option key={color} value={color}>
                                        {COLOR_LABELS[color]}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>
                        <TextField
                            id="stage-tag-add-position"
                            label="Posisi"
                            type="number"
                            min={1}
                            max={tags.length + 1}
                            placeholder={String(tags.length + 1)}
                            value={addPosition}
                            onChange={(event) => setAddPosition(event.target.value)}
                            disabled={busy}
                            hint="Kosongkan untuk menaruh di akhir."
                        />
                    </div>
                    <div className="grid gap-2 sm:grid-cols-3">
                        <ToggleField
                            id="stage-tag-add-active"
                            label="Aktif"
                            checked={addForm.active}
                            onChange={(value) => setAddForm((current) => ({ ...current, active: value }))}
                            disabled={busy}
                        />
                        <ToggleField
                            id="stage-tag-add-note"
                            label="Wajib catatan"
                            checked={addForm.require_note}
                            onChange={(value) => setAddForm((current) => ({ ...current, require_note: value }))}
                            disabled={busy}
                        />
                        <ToggleField
                            id="stage-tag-add-pause"
                            label="Jeda SLA"
                            checked={addForm.pause_sla}
                            onChange={(value) => setAddForm((current) => ({ ...current, pause_sla: value }))}
                            disabled={busy}
                        />
                    </div>
                    <div>
                        <Button type="submit" disabled={busy}>
                            {busyId === 'add' ? 'Menambahkan…' : 'Tambah stage tag'}
                        </Button>
                    </div>
                </form>
            ) : null}
        </section>
    );
}

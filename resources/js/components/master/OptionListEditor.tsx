import { router, useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent, type KeyboardEvent } from 'react';

import { formatDate } from '../../lib/format';
import {
    OPTION_LIST_CONFLICT_MESSAGE,
    firstErrorMessage,
    formatParentLines,
    hasErrors,
    isConflictError,
    normalizeOptionLines,
    normalizeOptionListServerErrors,
    normalizePublicationServerErrors,
    parseParentLines,
    validateOptionListForm,
    validatePublicationForm,
    type OptionListFormErrors,
    type PublicationFormErrors,
} from '../../schemas/masterData';
import type { MasterDataAbilities, OptionList, OptionListPublication, Project } from '../../types';
import ToggleField from '../links/ToggleField';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import { cardClasses, ErrorBanner } from './shared';

interface OptionListEditorProps {
    list: OptionList;
    projects: Project[];
    abilities: MasterDataAbilities;
}

export default function OptionListEditor({ list, projects, abilities }: OptionListEditorProps) {
    const [confirmingDelete, setConfirmingDelete] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const [deleteError, setDeleteError] = useState<string | null>(null);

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
        <div className="flex min-w-0 flex-col gap-4">
            <section
                aria-label="Ringkasan option list"
                className="flex flex-col gap-3 rounded-3xl border border-black/5 bg-white px-5 py-4 text-xs shadow-card"
            >
                <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex min-w-0 flex-col gap-1.5">
                        <div className="flex flex-wrap items-center gap-2">
                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                {list.name.trim() || 'Tanpa nama'}
                            </h2>
                            {list.publication.official ? (
                                <Badge tone="success">Resmi</Badge>
                            ) : (
                                <Badge tone="neutral">Belum resmi</Badge>
                            )}
                        </div>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted">
                            <span>
                                <span className="font-semibold text-ink/70">Opsi:</span> {list.options.length}
                            </span>
                            <span>
                                <span className="font-semibold text-ink/70">Grant proyek:</span>{' '}
                                {list.publication.projects.length}
                            </span>
                            <span>
                                <span className="font-semibold text-ink/70">Diperbarui:</span>{' '}
                                <time dateTime={list.updated_at} title={list.updated_at}>
                                    {formatDate(list.updated_at) || '—'}
                                </time>
                            </span>
                        </div>
                    </div>

                    {abilities.delete ? (
                        <Button
                            type="button"
                            variant="danger"
                            size="sm"
                            onClick={() => {
                                setConfirmingDelete(true);
                                setDeleteError(null);
                            }}
                            disabled={deleting || confirmingDelete}
                        >
                            Hapus
                        </Button>
                    ) : null}
                </div>

                {confirmingDelete ? (
                    <div
                        role="alertdialog"
                        aria-label="Konfirmasi hapus option list"
                        className="flex flex-col gap-2 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-3 text-xs text-rose-900"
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
                ) : null}

                {deleteError ? (
                    <p role="alert" className="text-xs leading-relaxed text-rose-700">
                        {deleteError}
                    </p>
                ) : null}
            </section>

            <OptionListEditSection list={list} editable={abilities.edit} />
            <div id="option-list-publication-panel" className="scroll-mt-24">
                <PublicationSection list={list} projects={projects} canPublish={abilities.publish} />
            </div>
        </div>
    );
}

type OptionListEditValues = {
    name: string;
    options_text: string;
};

function OptionListEditSection({ list, editable }: { list: OptionList; editable: boolean }) {
    const form = useForm<OptionListEditValues>({
        name: list.name,
        options_text: list.options.join('\n'),
    });
    const [clientErrors, setClientErrors] = useState<OptionListFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [form.data]);

    const idPrefix = `option-list-edit-${list.id}`;
    const serverErrors = normalizeOptionListServerErrors(form.errors);
    const errors: OptionListFormErrors = { ...clientErrors, ...serverErrors };
    const conflict = isConflictError(form.errors);
    const generalError = conflict ? OPTION_LIST_CONFLICT_MESSAGE : (errors.general ?? null);
    const optionCount = normalizeOptionLines(form.data.options_text).length;

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!editable || form.processing) {
            return;
        }

        const options = normalizeOptionLines(form.data.options_text);
        const nextErrors = validateOptionListForm({ name: form.data.name, options });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform((data) => ({
            expected_updated_at: list.updated_at,
            name: data.name.trim(),
            options: normalizeOptionLines(data.options_text),
        }));
        form.put(`/master-data/option-lists/${list.id}`, {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                form.clearErrors();
            },
        });
    }

    return (
        <section aria-label="Detail option list" className={cardClasses}>
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Detail option list
                </h2>
                <p className="mt-1 text-xs text-muted">
                    Ubah nama dan daftar opsi. Perubahan disimpan dengan pengecekan versi (optimistic lock).
                </p>
            </div>

            {!editable ? (
                <p className="mb-4 rounded-2xl border border-black/5 bg-black/[0.02] px-4 py-3 text-xs leading-relaxed text-muted">
                    Perubahan option list membutuhkan izin <span className="font-mono">edit</span>, jadi formulir ini
                    hanya dapat dilihat.
                </p>
            ) : null}

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                <ErrorBanner message={generalError} conflict={conflict} onReload={() => router.reload()} />

                <TextField
                    id={`${idPrefix}-name`}
                    label="Nama"
                    value={form.data.name}
                    onChange={(event) => form.setData('name', event.target.value)}
                    error={errors.name}
                    maxLength={255}
                    required
                    disabled={!editable}
                    autoComplete="off"
                />

                <div>
                    <TextareaField
                        id={`${idPrefix}-options`}
                        label="Opsi"
                        rows={10}
                        value={form.data.options_text}
                        onChange={(event) => form.setData('options_text', event.target.value)}
                        error={errors.options}
                        hint="Satu opsi per baris. Baris kosong diabaikan; spasi di awal/akhir dipangkas."
                        disabled={!editable}
                        placeholder={'Contoh:\nTeknik Informatika\nSistem Informasi'}
                    />
                    <p className="mt-1 text-[11px] text-muted">{optionCount} opsi terdeteksi.</p>
                </div>

                {editable ? (
                    <div className="flex flex-wrap items-center gap-3">
                        <Button type="submit" disabled={form.processing}>
                            {form.processing ? 'Menyimpan…' : 'Simpan'}
                        </Button>
                        <p className="text-xs text-muted">Jika gagal karena konflik, muat ulang halaman.</p>
                    </div>
                ) : null}
            </form>
        </section>
    );
}

type PublicationEditValues = {
    official: boolean;
    aliases_text: string;
    projects: string[];
    parents_text: string;
};

function publicationValuesFrom(list: OptionList): PublicationEditValues {
    const publication = list.publication;

    return {
        official: Boolean(publication.official),
        aliases_text: (publication.aliases ?? []).join('\n'),
        projects: Array.isArray(publication.projects) ? [...publication.projects] : [],
        parents_text: formatParentLines(publication.parents ?? {}),
    };
}

function PublicationSection({
    list,
    projects,
    canPublish,
}: {
    list: OptionList;
    projects: Project[];
    canPublish: boolean;
}) {
    if (!canPublish) {
        return (
            <section aria-label="Publikasi option list" className={cardClasses}>
                <div className="mb-4">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Publikasi
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Pengaturan publikasi hanya dapat diubah dengan izin <span className="font-mono">publish</span>.
                        Berikut informasi publikasi saat ini.
                    </p>
                </div>
                <PublicationReadOnly publication={list.publication} projects={projects} />
            </section>
        );
    }

    return <PublicationFormSection list={list} projects={projects} />;
}

function PublicationReadOnly({ publication, projects }: { publication: OptionListPublication; projects: Project[] }) {
    const projectNames = new Map(projects.map((project) => [project.id, project.name]));
    const aliases = publication.aliases ?? [];
    const grants = publication.projects ?? [];
    const parentEntries = Object.entries(publication.parents ?? {});

    return (
        <dl className="flex flex-col gap-3 text-xs">
            <div className="flex flex-col gap-0.5">
                <dt className="text-xs font-medium text-muted">Status</dt>
                <dd>
                    <Badge tone={publication.official ? 'success' : 'neutral'}>
                        {publication.official ? 'Resmi (official)' : 'Belum resmi'}
                    </Badge>
                </dd>
            </div>
            <div>
                <dt className="text-xs font-medium text-muted">Alias</dt>
                <dd className="mt-0.5 break-words text-ink/85">{aliases.length > 0 ? aliases.join(', ') : '—'}</dd>
            </div>
            <div>
                <dt className="text-xs font-medium text-muted">Grant proyek</dt>
                <dd className="mt-0.5 break-words text-ink/85">
                    {grants.length > 0 ? grants.map((id) => projectNames.get(id) ?? id).join(', ') : '—'}
                </dd>
            </div>
            <div>
                <dt className="text-xs font-medium text-muted">Pemetaan parent</dt>
                <dd className="mt-0.5 text-ink/85">
                    {parentEntries.length > 0 ? (
                        <ul className="flex flex-col gap-0.5">
                            {parentEntries.map(([key, parent]) => (
                                <li key={key}>
                                    <code className="rounded bg-black/[0.05] px-1 py-0.5 font-mono text-[11px] text-ink/85">
                                        {key}
                                    </code>{' '}
                                    → {parent}
                                </li>
                            ))}
                        </ul>
                    ) : (
                        '—'
                    )}
                </dd>
            </div>
        </dl>
    );
}

function PublicationFormSection({ list, projects }: { list: OptionList; projects: Project[] }) {
    const form = useForm<PublicationEditValues>(publicationValuesFrom(list));
    const [clientErrors, setClientErrors] = useState<PublicationFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [form.data]);

    const idPrefix = `option-list-publication-${list.id}`;
    const serverErrors = normalizePublicationServerErrors(form.errors);
    const errors: PublicationFormErrors = { ...clientErrors, ...serverErrors };
    const conflict = isConflictError(form.errors);
    const generalError = conflict ? OPTION_LIST_CONFLICT_MESSAGE : (errors.general ?? null);
    const fieldsDisabled = !form.data.official;

    function toggleProject(projectId: string, checked: boolean) {
        form.setData((previous) => {
            const next = checked
                ? previous.projects.includes(projectId)
                    ? previous.projects
                    : [...previous.projects, projectId]
                : previous.projects.filter((id) => id !== projectId);

            return { ...previous, projects: next };
        });
    }

    function handleParentsKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
        if (event.key !== 'Tab' || event.shiftKey) {
            return;
        }

        event.preventDefault();
        const target = event.currentTarget;
        const start = target.selectionStart ?? form.data.parents_text.length;
        const end = target.selectionEnd ?? start;
        const next = `${form.data.parents_text.slice(0, start)}\t${form.data.parents_text.slice(end)}`;
        form.setData('parents_text', next);
        requestAnimationFrame(() => {
            const position = start + 1;
            target.setSelectionRange(position, position);
        });
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (form.processing) {
            return;
        }

        const official = form.data.official;
        const parsedParents = parseParentLines(form.data.parents_text);
        const aliases = official ? normalizeOptionLines(form.data.aliases_text) : [];
        const grantedProjects = official ? form.data.projects : [];
        const parents = official ? parsedParents.parents : {};

        const nextErrors = validatePublicationForm(
            { official, aliases, projects: grantedProjects, parents },
            list.options,
        );

        if (official && parsedParents.formatErrors.length > 0) {
            const formatMessage = parsedParents.formatErrors.slice(0, 2).join(' ');
            nextErrors.parents = nextErrors.parents ? `${nextErrors.parents} ${formatMessage}` : formatMessage;
        }

        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        form.transform(() => ({
            expected_updated_at: list.updated_at,
            official,
            aliases,
            projects: grantedProjects,
            parents,
        }));
        form.put(`/master-data/option-lists/${list.id}/publication`, {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                form.clearErrors();
            },
        });
    }

    return (
        <section aria-label="Publikasi option list" className={cardClasses}>
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Publikasi
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Jadikan option list resmi agar dapat dipakai lintas proyek lewat grant, alias, dan pemetaan parent.
                </p>
            </div>

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                <ErrorBanner message={generalError} conflict={conflict} onReload={() => router.reload()} />

                <ToggleField
                    id={`${idPrefix}-official`}
                    label="Jadikan option list resmi (official)"
                    description="Saat dinonaktifkan, alias, grant proyek, dan pemetaan parent akan dikosongkan ketika disimpan."
                    checked={form.data.official}
                    onChange={(checked) => form.setData('official', checked)}
                />

                <div className={fieldsDisabled ? 'flex flex-col gap-4 opacity-60' : 'flex flex-col gap-4'}>
                    <TextareaField
                        id={`${idPrefix}-aliases`}
                        label="Alias"
                        rows={3}
                        value={form.data.aliases_text}
                        onChange={(event) => form.setData('aliases_text', event.target.value)}
                        error={form.data.official ? errors.aliases : undefined}
                        hint="Satu alias per baris, maksimal 20 alias. Alias tidak boleh duplikat (tanpa membedakan huruf besar/kecil)."
                        placeholder={'Contoh:\nprodi'}
                        disabled={fieldsDisabled}
                    />

                    <FieldShell
                        id={`${idPrefix}-projects`}
                        label="Grant ke proyek"
                        error={form.data.official ? errors.projects : undefined}
                        hint="Pilih proyek yang boleh memakai option list resmi ini."
                    >
                        {projects.length === 0 ? (
                            <p className="rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2 text-xs text-muted">
                                Belum ada proyek di workspace ini.
                            </p>
                        ) : (
                            <div
                                id={`${idPrefix}-projects`}
                                className="flex max-h-48 flex-col gap-1.5 overflow-y-auto rounded-xl border border-black/5 bg-white px-3 py-2"
                            >
                                {projects.map((project) => (
                                    <label
                                        key={project.id}
                                        className={`flex items-center gap-2 text-sm ${
                                            fieldsDisabled ? 'text-muted' : 'text-ink'
                                        }`}
                                    >
                                        <input
                                            type="checkbox"
                                            checked={form.data.projects.includes(project.id)}
                                            onChange={(event) => toggleProject(project.id, event.target.checked)}
                                            disabled={fieldsDisabled}
                                            className="h-4 w-4 rounded border-black/8 accent-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed"
                                        />
                                        <span>
                                            {project.name}
                                            {project.is_archived ? ' (diarsipkan)' : ''}
                                        </span>
                                    </label>
                                ))}
                            </div>
                        )}
                    </FieldShell>

                    <TextareaField
                        id={`${idPrefix}-parents`}
                        label="Pemetaan parent"
                        rows={4}
                        value={form.data.parents_text}
                        onChange={(event) => form.setData('parents_text', event.target.value)}
                        onKeyDown={handleParentsKeyDown}
                        error={form.data.official ? errors.parents : undefined}
                        hint="Satu baris per pemetaan: Opsi<TAB>Parent. Tekan Tab untuk menyisipkan pemisah tab. Opsi harus ada di daftar opsi."
                        placeholder={'Contoh:\nTeknik Informatika\tFakultas Teknik'}
                        disabled={fieldsDisabled}
                        spellCheck={false}
                        autoComplete="off"
                        className="font-mono text-xs"
                    />
                </div>

                <div className="flex flex-wrap items-center gap-3">
                    <Button type="submit" disabled={form.processing}>
                        {form.processing ? 'Menyimpan…' : 'Simpan publikasi'}
                    </Button>
                    <p className="text-xs text-muted">Jika gagal karena konflik, muat ulang halaman.</p>
                </div>
            </form>
        </section>
    );
}

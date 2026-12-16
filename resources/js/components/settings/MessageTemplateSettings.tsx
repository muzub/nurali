import { router, useForm } from '@inertiajs/react';
import { useEffect, useMemo, useState, type FormEvent } from 'react';

import { fillMissingTemplates, validateTemplateDocument } from '../../lib/messageTemplates';
import type { MessageTemplate, MessageTemplateGroup, MessageTemplatesDocument } from '../../types';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import MessageTemplateEditor, { type TemplateEntry, type TemplateFieldPatch } from './MessageTemplateEditor';
import MessageTemplateGroupList from './MessageTemplateGroupList';

interface MessageTemplatesFormData {
    revision: number;
    templates: MessageTemplate[];
}

interface MessageTemplateSettingsProps {
    document: MessageTemplatesDocument;
    canEdit: boolean;
}

function prepareEditableTemplates(groups: MessageTemplateGroup[], templates: MessageTemplate[]): MessageTemplate[] {
    const channelByGroup = new Map(groups.map((group) => [group.id, group.channel]));

    return fillMissingTemplates(groups, templates).map((template) => ({
        id: template.id,
        group: template.group,
        name: template.name,
        subject: channelByGroup.get(template.group) === 'email' ? template.subject : '',
        body: template.body,
    }));
}

function buildPayloadTemplates(groups: MessageTemplateGroup[], templates: MessageTemplate[]): MessageTemplate[] {
    const channelByGroup = new Map(groups.map((group) => [group.id, group.channel]));

    return fillMissingTemplates(groups, templates).map((template) => ({
        id: template.id,
        group: template.group,
        name: template.name.trim(),
        subject: channelByGroup.get(template.group) === 'email' ? template.subject : '',
        body: template.body,
    }));
}

function templatesEqual(a: MessageTemplate[], b: MessageTemplate[]): boolean {
    return (
        a.length === b.length &&
        a.every(
            (template, index) =>
                template.id === b[index].id &&
                template.group === b[index].group &&
                template.name === b[index].name &&
                template.subject === b[index].subject &&
                template.body === b[index].body,
        )
    );
}

function slugify(value: string): string {
    const slug = value
        .toLowerCase()
        .normalize('NFKD')
        .replace(/[\u0300-\u036f]/g, '')
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '');

    return slug || 'template';
}

function nextTemplateId(name: string, templates: MessageTemplate[]): string {
    const usedIds = new Set(templates.map((template) => template.id));
    const slug = slugify(name);
    let sequence = 1;

    while (true) {
        const suffix = `-${sequence}`;
        const base = `custom-${slug}`.slice(0, Math.max(1, 80 - suffix.length));
        const candidate = `${base}${suffix}`;

        if (!usedIds.has(candidate)) {
            return candidate;
        }

        sequence += 1;
    }
}

function defaultTemplateSubject(group: MessageTemplateGroup): string {
    if (group.channel !== 'email') {
        return '';
    }

    if (group.variables.includes('form_title')) {
        return '{{form_title}}';
    }

    if (group.variables.length > 0) {
        return `{{${group.variables[0]}}}`;
    }

    return `Pesan ${group.label}`;
}

function extractFieldErrors(errors: object): Record<string, string> {
    const result: Record<string, string> = {};

    for (const [key, value] of Object.entries(errors)) {
        if (typeof value === 'string' && value.trim() !== '') {
            result[key] = value;
        }
    }

    return result;
}

function nonEmpty(value: string | null | undefined): string | null {
    return typeof value === 'string' && value.trim() !== '' ? value : null;
}

export default function MessageTemplateSettings({ document, canEdit }: MessageTemplateSettingsProps) {
    const [templates, setTemplates] = useState<MessageTemplate[]>(() =>
        prepareEditableTemplates(document.groups, document.templates),
    );
    const [selectedGroupId, setSelectedGroupId] = useState<string | null>(() => document.groups[0]?.id ?? null);
    const [selectedTemplateIndex, setSelectedTemplateIndex] = useState<number | null>(null);
    const [clientErrors, setClientErrors] = useState<Record<string, string>>({});
    const [serverError, setServerError] = useState<string | null>(null);
    const [reloading, setReloading] = useState(false);
    const form = useForm<MessageTemplatesFormData>({ revision: document.revision, templates: [] });

    useEffect(() => {
        setTemplates(prepareEditableTemplates(document.groups, document.templates));
        setSelectedGroupId((current) =>
            current && document.groups.some((group) => group.id === current)
                ? current
                : (document.groups[0]?.id ?? null),
        );
        setSelectedTemplateIndex(null);
        setClientErrors({});
        setServerError(null);
        form.clearErrors();
    }, [document]);

    const baselineTemplates = useMemo(() => prepareEditableTemplates(document.groups, document.templates), [document]);
    const dirty = useMemo(() => !templatesEqual(templates, baselineTemplates), [templates, baselineTemplates]);

    const selectedGroup = useMemo(
        () => document.groups.find((group) => group.id === selectedGroupId) ?? document.groups[0] ?? null,
        [document.groups, selectedGroupId],
    );

    const groupEntries: TemplateEntry[] = useMemo(() => {
        if (!selectedGroup) {
            return [];
        }

        return templates
            .map((template, index) => ({ template, index }))
            .filter((entry) => entry.template.group === selectedGroup.id);
    }, [templates, selectedGroup]);

    const activeEntry = useMemo(() => {
        if (groupEntries.length === 0) {
            return null;
        }

        if (selectedTemplateIndex !== null) {
            const match = groupEntries.find((entry) => entry.index === selectedTemplateIndex);

            if (match) {
                return match;
            }
        }

        return groupEntries[0];
    }, [groupEntries, selectedTemplateIndex]);

    const serverErrors = extractFieldErrors(form.errors);
    const mergedErrors: Record<string, string> = { ...clientErrors, ...serverErrors };
    const fieldErrorCount = Object.keys(mergedErrors).filter((key) => /^templates\.\d+\./.test(key)).length;
    const genericMessage =
        serverError ??
        nonEmpty(clientErrors.general) ??
        nonEmpty(clientErrors.templates) ??
        nonEmpty(serverErrors.general) ??
        nonEmpty(serverErrors.templates);

    const errorCountByGroup: Record<string, number> = {};

    for (const key of Object.keys(mergedErrors)) {
        if (!/^templates\.\d+\./.test(key)) {
            continue;
        }

        const match = /^templates\.(\d+)\./.exec(key);

        if (!match) {
            continue;
        }

        const template = templates[Number(match[1])];

        if (!template) {
            continue;
        }

        errorCountByGroup[template.group] = (errorCountByGroup[template.group] ?? 0) + 1;
    }

    const initialStock = selectedGroup
        ? (document.templates.find(
              (template) => template.id === selectedGroup.id && template.group === selectedGroup.id,
          ) ?? null)
        : null;
    const currentStock = selectedGroup
        ? templates.find((template) => template.id === selectedGroup.id && template.group === selectedGroup.id)
        : undefined;
    const canRestoreStock =
        initialStock !== null && (currentStock === undefined || !templatesEqual([currentStock], [initialStock]));

    const busy = form.processing || reloading;
    const editorCanEdit = canEdit && !busy;

    function clearServerFeedback() {
        setServerError(null);
        form.clearErrors();
    }

    function handleSelectGroup(groupId: string) {
        setSelectedGroupId(groupId);
        setSelectedTemplateIndex(null);
    }

    function handleSelectTemplate(index: number) {
        setSelectedTemplateIndex(index);
    }

    function handleChangeTemplate(index: number, patch: TemplateFieldPatch) {
        setTemplates((previous) =>
            previous.map((template, currentIndex) => (currentIndex === index ? { ...template, ...patch } : template)),
        );
        setClientErrors((previous) => {
            const next = { ...previous };

            for (const field of Object.keys(patch)) {
                delete next[`templates.${index}.${field}`];
            }

            return next;
        });
        clearServerFeedback();
    }

    function handleAddTemplate() {
        if (!canEdit || busy || !selectedGroup || !selectedGroup.selectable) {
            return;
        }

        const name = 'Template baru';
        const id = nextTemplateId(name, templates);
        const body =
            selectedGroup.required.length > 0
                ? selectedGroup.required.map((required) => `{{${required}}}`).join('\n')
                : 'Tulis isi pesan di sini.';
        const newTemplate: MessageTemplate = {
            id,
            group: selectedGroup.id,
            name,
            subject: defaultTemplateSubject(selectedGroup),
            body,
        };

        setTemplates([...templates, newTemplate]);
        setSelectedTemplateIndex(templates.length);
        setClientErrors({});
        clearServerFeedback();
    }

    function handleDeleteTemplate(index: number) {
        if (!canEdit || busy || !selectedGroup || !selectedGroup.selectable) {
            return;
        }

        setTemplates((previous) => previous.filter((_, currentIndex) => currentIndex !== index));
        setSelectedTemplateIndex((previous) => {
            if (previous === null) {
                return null;
            }

            if (previous === index) {
                return null;
            }

            return previous > index ? previous - 1 : previous;
        });
        setClientErrors({});
        clearServerFeedback();
    }

    function handleRestoreStock() {
        if (!canEdit || busy || !selectedGroup || !initialStock) {
            return;
        }

        const restored: MessageTemplate = {
            ...initialStock,
            subject: selectedGroup.channel === 'email' ? initialStock.subject : '',
        };
        const existingIndex = templates.findIndex((template) => template.id === initialStock.id);

        if (existingIndex >= 0) {
            setTemplates(
                templates.map((template, currentIndex) => (currentIndex === existingIndex ? restored : template)),
            );
            setSelectedTemplateIndex(existingIndex);
        } else {
            setTemplates([...templates, restored]);
            setSelectedTemplateIndex(templates.length);
        }

        setClientErrors({});
        clearServerFeedback();
    }

    function handleReload() {
        if (busy) {
            return;
        }

        setReloading(true);
        router.reload({
            only: ['message_templates'],
            onSuccess: () => {
                setClientErrors({});
                setServerError(null);
                form.clearErrors();
            },
            onFinish: () => setReloading(false),
        });
    }

    function handleSave() {
        if (!canEdit || busy) {
            return;
        }

        setServerError(null);

        const normalized = buildPayloadTemplates(document.groups, templates);
        const nextErrors = validateTemplateDocument(document.groups, normalized);
        setClientErrors(nextErrors);

        const errorKeys = Object.keys(nextErrors);

        if (errorKeys.length > 0) {
            const firstFieldKey = errorKeys.find((key) => /^templates\.\d+\./.test(key));
            const match = firstFieldKey ? /^templates\.(\d+)\./.exec(firstFieldKey) : null;

            if (match) {
                const nextIndex = Number(match[1]);
                const template = normalized[nextIndex];

                if (template) {
                    setSelectedGroupId(template.group);
                    setSelectedTemplateIndex(nextIndex);
                }
            }

            return;
        }

        form.clearErrors();
        form.setData({ revision: document.revision, templates: normalized });
        form.put('/settings/message-templates', {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                setServerError(null);
            },
            onError: (errors) => {
                const raw = errors as unknown as Record<string, string | undefined>;
                const general = nonEmpty(raw.general);
                const other = Object.values(raw).find((value): value is string => nonEmpty(value) !== null);

                setServerError(general ?? other ?? 'Gagal menyimpan template. Silakan coba lagi.');
            },
        });
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        handleSave();
    }

    if (document.groups.length === 0) {
        return (
            <EmptyState
                title="Template pesan belum tersedia"
                description="Katalog grup template belum dapat dimuat. Muat ulang untuk mengambil data terbaru."
                action={
                    <Button type="button" variant="secondary" size="sm" onClick={handleReload} disabled={busy}>
                        {reloading ? 'Memuat ulang…' : 'Muat ulang'}
                    </Button>
                }
            />
        );
    }

    return (
        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-5">
            {!canEdit ? (
                <p
                    role="note"
                    className="rounded-xl border border-line bg-white/70 px-4 py-3 text-xs leading-relaxed text-muted"
                >
                    Butuh izin settings untuk mengubah template.
                </p>
            ) : null}

            {genericMessage || fieldErrorCount > 0 ? (
                <div
                    role="alert"
                    className="rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-xs leading-relaxed text-rose-800"
                >
                    {genericMessage ? <p className="font-medium">{genericMessage}</p> : null}
                    {fieldErrorCount > 0 ? (
                        <p className={genericMessage ? 'mt-1' : undefined}>
                            Terdapat {fieldErrorCount} kesalahan pada isian template. Periksa kolom yang ditandai.
                        </p>
                    ) : null}
                </div>
            ) : null}

            <div className="grid items-start gap-6 lg:grid-cols-[280px_minmax(0,1fr)]">
                <MessageTemplateGroupList
                    groups={document.groups}
                    templates={templates}
                    selectedGroupId={selectedGroup?.id ?? null}
                    errorCountByGroup={errorCountByGroup}
                    onSelect={handleSelectGroup}
                />

                {selectedGroup ? (
                    <MessageTemplateEditor
                        group={selectedGroup}
                        entries={groupEntries}
                        activeEntry={activeEntry}
                        initialStock={initialStock}
                        canRestoreStock={canRestoreStock}
                        canEdit={editorCanEdit}
                        errors={mergedErrors}
                        onSelectTemplate={handleSelectTemplate}
                        onAddTemplate={handleAddTemplate}
                        onDeleteTemplate={handleDeleteTemplate}
                        onRestoreStock={handleRestoreStock}
                        onChangeTemplate={handleChangeTemplate}
                    />
                ) : null}
            </div>

            <section
                aria-label="Aksi template"
                className="sticky bottom-4 z-10 flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-line bg-white/95 px-5 py-3.5 shadow-[0_4px_16px_rgba(38,51,42,0.08)] backdrop-blur"
            >
                <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs">
                    <span className="flex items-center gap-1.5 text-muted">
                        <span>Revisi</span>{' '}
                        <span className="rounded-md bg-canvas px-1.5 py-0.5 font-mono text-[11px] font-semibold text-ink">
                            {document.revision}
                        </span>
                    </span>
                    <span
                        role="status"
                        className={`inline-flex items-center gap-1.5 font-medium ${
                            dirty ? 'text-amber-800' : 'text-muted'
                        }`}
                    >
                        <span
                            aria-hidden="true"
                            className={`h-1.5 w-1.5 rounded-full ${dirty ? 'bg-amber-500' : 'bg-emerald-500'}`}
                        />
                        {dirty ? 'Ada perubahan belum disimpan' : 'Tidak ada perubahan'}
                    </span>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    <Button type="button" variant="secondary" onClick={handleReload} disabled={busy}>
                        {reloading ? 'Memuat ulang…' : 'Muat ulang'}
                    </Button>
                    {canEdit ? (
                        <Button type="submit" disabled={!dirty || busy}>
                            {form.processing ? 'Menyimpan…' : 'Simpan template'}
                        </Button>
                    ) : null}
                </div>
            </section>
        </form>
    );
}

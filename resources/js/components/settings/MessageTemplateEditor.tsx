import { useRef } from 'react';

import {
    MAX_TEMPLATE_BODY_LENGTH,
    TELEGRAM_MAX_BODY_LENGTH,
    appendTemplateFooter,
    countCodePoints,
    renderSubject,
    renderTemplate,
    sampleTemplateValues,
} from '../../lib/messageTemplates';
import type { MessageTemplate, MessageTemplateGroup } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import { channelLabel, channelTone } from './MessageTemplateGroupList';

export type TemplateFieldPatch = Partial<Pick<MessageTemplate, 'id' | 'name' | 'subject' | 'body'>>;

export interface TemplateEntry {
    template: MessageTemplate;
    index: number;
}

interface MessageTemplateEditorProps {
    group: MessageTemplateGroup;
    entries: TemplateEntry[];
    activeEntry: TemplateEntry | null;
    initialStock: MessageTemplate | null;
    canRestoreStock: boolean;
    canEdit: boolean;
    errors: Record<string, string>;
    onSelectTemplate: (index: number) => void;
    onAddTemplate: () => void;
    onDeleteTemplate: (index: number) => void;
    onRestoreStock: () => void;
    onChangeTemplate: (index: number, patch: TemplateFieldPatch) => void;
}

export default function MessageTemplateEditor({
    group,
    entries,
    activeEntry,
    initialStock,
    canRestoreStock,
    canEdit,
    errors,
    onSelectTemplate,
    onAddTemplate,
    onDeleteTemplate,
    onRestoreStock,
    onChangeTemplate,
}: MessageTemplateEditorProps) {
    const bodyRef = useRef<HTMLTextAreaElement | null>(null);
    const template = activeEntry?.template ?? null;
    const templateIndex = activeEntry?.index ?? -1;
    const isEmail = group.channel === 'email';
    const isTelegram = group.channel === 'telegram';
    const isBuiltIn = template !== null && (!group.selectable || template.id === group.id);
    const sampleValues = sampleTemplateValues(group);
    const renderedBody = template ? renderTemplate(template.body, sampleValues) : '';
    const previewBody = template ? appendTemplateFooter(template.id, renderedBody) : '';
    const previewSubject = template && isEmail ? renderSubject(template.subject, sampleValues) : '';
    const footerAdded = previewBody !== renderedBody;
    const bodyLength = template ? countCodePoints(template.body) : 0;

    function fieldError(field: 'id' | 'name' | 'subject' | 'body'): string | undefined {
        if (templateIndex < 0) {
            return undefined;
        }

        return errors[`templates.${templateIndex}.${field}`];
    }

    function insertVariable(variable: string) {
        if (!template || !activeEntry || !canEdit) {
            return;
        }

        const token = `{{${variable}}}`;
        const textarea = bodyRef.current;
        const currentBody = template.body;
        const textareaFocused =
            textarea !== null && typeof document !== 'undefined' && document.activeElement === textarea;
        const rawStart = textareaFocused ? (textarea?.selectionStart ?? currentBody.length) : currentBody.length;
        const rawEnd = textareaFocused ? (textarea?.selectionEnd ?? currentBody.length) : currentBody.length;
        const start = Math.min(Math.max(rawStart, 0), currentBody.length);
        const end = Math.min(Math.max(rawEnd, start), currentBody.length);
        const nextBody = `${currentBody.slice(0, start)}${token}${currentBody.slice(end)}`;
        const cursor = start + token.length;

        onChangeTemplate(activeEntry.index, { body: nextBody });

        requestAnimationFrame(() => {
            const element = bodyRef.current;

            if (!element) {
                return;
            }

            element.focus();
            element.setSelectionRange(cursor, cursor);
        });
    }

    return (
        <section
            aria-label={`Editor grup ${group.label}`}
            className="rounded-3xl border border-black/5 bg-white p-6 shadow-card"
        >
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                        <h2 className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                            {group.label}
                        </h2>
                        <Badge tone={channelTone(group.channel)}>{channelLabel(group.channel)}</Badge>
                        <Badge tone={group.selectable ? 'info' : 'warning'}>
                            {group.selectable ? 'Pilihan' : 'Otomatis'}
                        </Badge>
                    </div>
                    <p className="mt-1 max-w-2xl text-xs leading-relaxed text-muted">
                        {group.selectable
                            ? 'Grup pilihan: boleh menambah, menghapus, atau mengubah template. Template bawaan dapat dipulihkan kapan saja.'
                            : 'Grup otomatis: wajib memiliki tepat satu template bawaan. ID dan grup tidak dapat diubah; hanya nama, subject, dan body yang dapat diedit.'}
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    {group.selectable ? (
                        <Button type="button" variant="secondary" size="sm" onClick={onAddTemplate} disabled={!canEdit}>
                            Tambah template
                        </Button>
                    ) : null}
                    {initialStock ? (
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={onRestoreStock}
                            disabled={!canEdit || !canRestoreStock}
                            title={canRestoreStock ? undefined : 'Template bawaan sudah sesuai dengan data awal.'}
                        >
                            Pulihkan bawaan
                        </Button>
                    ) : null}
                </div>
            </div>

            {group.selectable && entries.length > 0 ? (
                <div
                    role="group"
                    aria-label="Daftar template dalam grup"
                    className="mt-4 flex flex-wrap items-center gap-1.5 border-t border-black/8 pt-4"
                >
                    {entries.map((entry) => {
                        const selected = activeEntry?.index === entry.index;
                        const hasErrors = ['id', 'name', 'subject', 'body'].some((field) =>
                            Boolean(errors[`templates.${entry.index}.${field}`]),
                        );
                        const isStock = entry.template.id === group.id;

                        return (
                            <button
                                key={entry.index}
                                type="button"
                                onClick={() => onSelectTemplate(entry.index)}
                                aria-pressed={selected}
                                className={`inline-flex max-w-full items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium transition-colors duration-200 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus ${
                                    selected
                                        ? 'border-transparent bg-primary text-white shadow-sm'
                                        : 'border-black/5 bg-white text-ink hover:border-primary/20 hover:bg-black/[0.02]'
                                }`}
                            >
                                <span className="max-w-[15rem] truncate">
                                    {entry.template.name.trim() || entry.template.id || 'Tanpa nama'}
                                </span>
                                {isStock ? (
                                    <span
                                        className={`text-[11px] font-semibold ${
                                            selected ? 'text-white/80' : 'text-muted'
                                        }`}
                                    >
                                        Bawaan
                                    </span>
                                ) : null}
                                {hasErrors ? (
                                    <span
                                        aria-label="Ada kesalahan"
                                        className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                                            selected ? 'bg-amber-200' : 'bg-rose-500'
                                        }`}
                                    />
                                ) : null}
                            </button>
                        );
                    })}
                </div>
            ) : null}

            {template && activeEntry ? (
                <div className="mt-5 flex flex-col gap-4">
                    <div className="grid gap-4 md:grid-cols-2">
                        <TextField
                            id={`template-id-${templateIndex}`}
                            label="ID template"
                            value={template.id}
                            onChange={(event) => onChangeTemplate(templateIndex, { id: event.target.value })}
                            error={fieldError('id')}
                            hint={
                                isBuiltIn
                                    ? 'ID bawaan grup ini tidak dapat diubah.'
                                    : 'Huruf, angka, titik, garis bawah, atau tanda hubung; maksimal 80 karakter.'
                            }
                            maxLength={80}
                            readOnly={isBuiltIn}
                            disabled={!canEdit}
                            autoComplete="off"
                            spellCheck={false}
                            className={`font-mono ${isBuiltIn ? 'bg-canvas text-muted' : ''}`}
                        />
                        <TextField
                            id={`template-name-${templateIndex}`}
                            label="Nama template"
                            placeholder="Contoh: Konfirmasi penerimaan"
                            value={template.name}
                            onChange={(event) => onChangeTemplate(templateIndex, { name: event.target.value })}
                            error={fieldError('name')}
                            maxLength={100}
                            required
                            disabled={!canEdit}
                            autoComplete="off"
                        />
                    </div>

                    {isEmail ? (
                        <TextField
                            id={`template-subject-${templateIndex}`}
                            label="Subject"
                            placeholder="Contoh: {{form_title}}"
                            value={template.subject}
                            onChange={(event) => onChangeTemplate(templateIndex, { subject: event.target.value })}
                            error={fieldError('subject')}
                            hint="Wajib diisi untuk channel email. Jangan gunakan baris baru; maksimal 200 karakter."
                            maxLength={200}
                            required
                            disabled={!canEdit}
                            autoComplete="off"
                        />
                    ) : (
                        <p
                            role="note"
                            className="rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs leading-relaxed text-muted"
                        >
                            Channel ini tidak memakai subject. Subject akan disimpan kosong.
                        </p>
                    )}

                    <div>
                        <FieldShell id={`template-body-${templateIndex}`} label="Body" error={fieldError('body')}>
                            <textarea
                                ref={bodyRef}
                                id={`template-body-${templateIndex}`}
                                rows={10}
                                value={template.body}
                                onChange={(event) => onChangeTemplate(templateIndex, { body: event.target.value })}
                                aria-invalid={fieldError('body') ? true : undefined}
                                aria-describedby={
                                    fieldError('body') ? `template-body-${templateIndex}-error` : undefined
                                }
                                maxLength={MAX_TEMPLATE_BODY_LENGTH}
                                required
                                disabled={!canEdit}
                                className="input-field min-h-[92px] py-2.5 leading-relaxed disabled:bg-canvas"
                            />
                        </FieldShell>
                        <div className="mt-1.5 flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted">
                            <span>
                                Maksimal {MAX_TEMPLATE_BODY_LENGTH} karakter. Tulis variabel dengan format{' '}
                                <span className="font-mono">{'{{nama_variabel}}'}</span>.
                            </span>
                            {isTelegram ? (
                                <span
                                    className={
                                        bodyLength > TELEGRAM_MAX_BODY_LENGTH
                                            ? 'font-semibold text-rose-700'
                                            : 'font-medium text-ink/70'
                                    }
                                >
                                    {bodyLength}/{TELEGRAM_MAX_BODY_LENGTH} karakter
                                </span>
                            ) : null}
                        </div>
                    </div>

                    <div className="rounded-2xl border border-black/5 bg-black/[0.025] p-3.5">
                        <p className="text-[13px] font-medium text-ink/80">Variabel tersedia</p>
                        <p className="mt-1 text-xs leading-relaxed text-muted">
                            Klik variabel untuk menyisipkannya ke body pada posisi kursor. Tanda{' '}
                            <span className="font-semibold text-rose-700">*</span> wajib ada di body.
                        </p>

                        {group.variables.length > 0 ? (
                            <div className="mt-2.5 flex flex-wrap gap-1.5">
                                {group.variables.map((variable) => {
                                    const isRequired = group.required.includes(variable);

                                    return (
                                        <button
                                            key={variable}
                                            type="button"
                                            onMouseDown={(event) => event.preventDefault()}
                                            onClick={() => insertVariable(variable)}
                                            disabled={!canEdit}
                                            aria-label={`Sisipkan {{${variable}}}${isRequired ? ' (wajib di body)' : ''}`}
                                            title={isRequired ? 'Wajib di body' : 'Sisipkan variabel ke body'}
                                            className="inline-flex items-center gap-1 rounded-lg border border-black/5 bg-white px-2 py-1 font-mono text-[11px] text-ink transition-colors hover:border-primary/25 hover:bg-black/[0.035] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-60"
                                        >
                                            {`{{${variable}}}`}
                                            {isRequired ? (
                                                <span
                                                    aria-hidden="true"
                                                    className="font-sans font-semibold text-rose-700"
                                                >
                                                    *
                                                </span>
                                            ) : null}
                                        </button>
                                    );
                                })}
                            </div>
                        ) : (
                            <p className="mt-2.5 text-xs text-muted">Grup ini tidak memiliki variabel.</p>
                        )}

                        <p className="mt-2.5 text-xs leading-relaxed text-ink/75">
                            {group.required.length > 0 ? (
                                <>
                                    Wajib di body:{' '}
                                    <span className="font-mono text-[11px] text-ink">
                                        {group.required.map((required) => `{{${required}}}`).join(', ')}
                                    </span>
                                </>
                            ) : (
                                'Tidak ada variabel wajib di body.'
                            )}
                        </p>
                    </div>

                    <div className="rounded-2xl border border-black/5 bg-black/[0.025] p-3.5">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h3 className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                Pratinjau
                            </h3>
                            <span className="text-[11px] text-muted">Contoh data · {channelLabel(group.channel)}</span>
                        </div>

                        {isEmail ? (
                            <div className="mt-3 rounded-xl border border-black/5 bg-white px-3 py-2">
                                <p className="text-[11px] font-medium text-muted">Subject</p>
                                <p className="mt-0.5 text-sm font-semibold break-words text-ink">
                                    {previewSubject || '(subject kosong)'}
                                </p>
                            </div>
                        ) : null}

                        <div className="mt-2.5 rounded-xl border border-black/5 bg-white px-3 py-2.5">
                            <p className="text-[11px] font-medium text-muted">Body</p>
                            {previewBody ? (
                                <div className="mt-1 max-h-80 overflow-y-auto text-sm leading-relaxed break-words whitespace-pre-wrap text-ink">
                                    {previewBody}
                                </div>
                            ) : (
                                <p className="mt-1 text-xs text-muted">Belum ada isi pesan untuk ditampilkan.</p>
                            )}
                        </div>

                        <p className="mt-2 text-xs leading-relaxed text-muted">
                            {isEmail
                                ? 'Email dirender sebagai HTML aman dengan spasi dan baris baru dipertahankan.'
                                : 'Pesan ditampilkan sebagai teks biasa dengan spasi dan baris baru dipertahankan.'}
                            {footerAdded ? ' Footer keamanan ditambahkan otomatis saat pengiriman.' : ''}
                        </p>
                    </div>

                    {group.selectable ? (
                        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-black/8 pt-4">
                            <p className="text-xs leading-relaxed text-muted">
                                {isBuiltIn
                                    ? 'Template bawaan grup pilihan. Jika dihapus, dapat dipulihkan dengan "Pulihkan bawaan".'
                                    : 'Template kustom dapat dihapus kapan saja sebelum disimpan.'}
                            </p>
                            <Button
                                type="button"
                                variant="danger"
                                size="sm"
                                onClick={() => onDeleteTemplate(templateIndex)}
                                disabled={!canEdit}
                            >
                                Hapus template
                            </Button>
                        </div>
                    ) : null}
                </div>
            ) : (
                <div className="mt-5 rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-8 text-center">
                    <p className="text-sm font-medium text-ink">Belum ada template di grup ini.</p>
                    <p className="mt-1 text-xs text-muted">
                        {group.selectable
                            ? 'Gunakan tombol "Tambah template" untuk membuat template baru.'
                            : 'Template bawaan akan ditambahkan otomatis saat disimpan.'}
                    </p>
                </div>
            )}
        </section>
    );
}

import { router, useForm } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import {
    downloadBinaryResponse,
    isJsonResponse,
    parseErrorResponse,
    parseIssueError,
    readJson,
} from '../../lib/documentIssuance';
import {
    DOCUMENT_DATE_LOCALES,
    DOCUMENT_FONT_FAMILIES,
    DOCUMENT_FONT_SIZES,
    DOCUMENT_PAGE_SIZES,
    DOCUMENT_TEMPLATE_CONFLICT_MESSAGE,
    MAX_DOCUMENT_REQUIRED_FIELDS,
    buildDocumentTemplatePayload,
    createTemplateFormValues,
    firstDocumentError,
    isDocumentRevisionConflict,
    normalizeDocumentErrors,
    parseNumberInput,
    templateToFormValues,
    validateDocumentTemplateForm,
    type DocumentTemplateFormValues,
} from '../../lib/documents';
import { formatDate } from '../../lib/format';
import type { DocumentSettings, DocumentTemplate } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';
import DocumentBlocksBuilder from './DocumentBlocksBuilder';
import DocumentConditionEditor from './DocumentConditionEditor';
import DocumentLetterheadEditor from './DocumentLetterheadEditor';
import {
    DocumentCheckbox,
    DocumentErrorBanner,
    DocumentSection,
    documentCardClasses,
    documentSelectClasses,
    letterheadErrorsFrom,
} from './shared';

interface DocumentTemplateEditorProps {
    mode: 'create' | 'edit' | 'view';
    assetId: string;
    template?: DocumentTemplate | null;
    documentSettings: DocumentSettings;
    canEdit: boolean;
    onSaved?: () => void;
    onCancel?: () => void;
}

const MARGIN_FIELDS = [
    { key: 'top', label: 'Margin atas (mm)' },
    { key: 'right', label: 'Margin kanan (mm)' },
    { key: 'bottom', label: 'Margin bawah (mm)' },
    { key: 'left', label: 'Margin kiri (mm)' },
] as const;

const DOCX_ACCEPT_HEADER = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document, application/json';

export default function DocumentTemplateEditor({
    mode,
    assetId,
    template,
    documentSettings,
    canEdit,
    onSaved,
    onCancel,
}: DocumentTemplateEditorProps) {
    const initialValues =
        mode === 'create' || !template ? createTemplateFormValues(documentSettings) : templateToFormValues(template);
    const form = useForm<DocumentTemplateFormValues>(initialValues);
    const [requiredFieldsText, setRequiredFieldsText] = useState(() => initialValues.required_fields.join(', '));
    const [clientErrors, setClientErrors] = useState<Record<string, string>>({});
    const [actionError, setActionError] = useState<string | null>(null);
    const [serverConflict, setServerConflict] = useState(false);
    const [previewingWord, setPreviewingWord] = useState(false);
    const [previewError, setPreviewError] = useState<string | null>(null);

    useEffect(() => {
        setClientErrors({});
        setPreviewError(null);
    }, [form.data]);

    const editable = mode !== 'view' && canEdit;
    const busy = form.processing;
    const disabled = !editable || busy;
    const forcedInactive = form.data.purpose === 'supporting' || form.data.purpose === 'reference';
    const idPrefix = mode === 'edit' && template ? `document-template-${template.id}` : 'document-template-new';

    const serverErrors = normalizeDocumentErrors(form.errors as Record<string, string | undefined>);
    const errors: Record<string, string | undefined> = { ...clientErrors, ...serverErrors };
    const conflict = serverConflict || isDocumentRevisionConflict(form.errors as Record<string, string | undefined>);
    const generalMessage = conflict ? DOCUMENT_TEMPLATE_CONFLICT_MESSAGE : (errors.general ?? actionError);

    function handlePurposeChange(nextPurpose: string) {
        const forced = nextPurpose === 'supporting' || nextPurpose === 'reference';

        form.setData((previous) => ({
            ...previous,
            purpose: nextPurpose,
            is_active: forced ? false : previous.is_active,
            is_default: forced ? false : previous.is_default,
        }));
    }

    function handleRequiredFieldsChange(raw: string) {
        setRequiredFieldsText(raw);
        form.setData(
            'required_fields',
            raw
                .split(',')
                .map((field) => field.trim())
                .filter((field) => field !== ''),
        );
    }

    function handleSave() {
        if (!editable || busy) {
            return;
        }

        setActionError(null);
        setServerConflict(false);
        setPreviewError(null);

        const nextErrors = validateDocumentTemplateForm(form.data);
        setClientErrors(nextErrors);

        if (Object.keys(nextErrors).length > 0) {
            return;
        }

        form.clearErrors();

        const payloadOptions =
            mode === 'edit' && template ? { assetId, expectedRevision: template.revision } : { assetId };

        form.transform((data) => buildDocumentTemplatePayload(data, payloadOptions));

        const callbacks = {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                setActionError(null);
                setServerConflict(false);
                onSaved?.();
            },
            onError: (raw: Record<string, string>) => {
                const rawErrors = raw as Record<string, string | undefined>;
                const cleaned = normalizeDocumentErrors(rawErrors);
                const nextConflict = isDocumentRevisionConflict(rawErrors);

                setServerConflict(nextConflict);
                setActionError(
                    nextConflict
                        ? DOCUMENT_TEMPLATE_CONFLICT_MESSAGE
                        : (cleaned.general ??
                              firstDocumentError(cleaned) ??
                              'Gagal menyimpan template. Silakan coba lagi.'),
                );
            },
        };

        if (mode === 'edit' && template) {
            form.put(`/documents/templates/${template.id}`, callbacks);
            return;
        }

        form.post('/documents/templates', callbacks);
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        handleSave();
    }

    async function handlePreviewWord() {
        if (!editable || busy || previewingWord) {
            return;
        }

        setPreviewError(null);

        const storedTemplate = mode === 'edit' && template ? template : null;

        if (!storedTemplate) {
            const nextErrors = validateDocumentTemplateForm(form.data);
            const firstError = firstDocumentError(nextErrors);

            if (firstError) {
                setPreviewError(firstError);
                return;
            }
        }

        setPreviewingWord(true);

        try {
            const payload = storedTemplate
                ? { template_id: storedTemplate.id }
                : {
                      template: buildDocumentTemplatePayload(form.data, { assetId }),
                      asset_id: assetId,
                  };

            const response = await fetch('/documents/preview-docx', {
                method: 'POST',
                credentials: 'same-origin',
                headers: {
                    Accept: DOCX_ACCEPT_HEADER,
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify(payload),
            });

            if (!response.ok) {
                const apiError = await parseErrorResponse(response, 'Gagal membuat pratinjau Word.');
                const firstFieldError = Object.values(apiError.fieldErrors)[0];
                setPreviewError(firstFieldError ?? apiError.message);
                return;
            }

            if (isJsonResponse(response)) {
                const body = await readJson(response);
                const apiError = parseIssueError(
                    response.status,
                    body,
                    'Respons server tidak valid. Silakan coba lagi.',
                );
                const firstFieldError = Object.values(apiError.fieldErrors)[0];
                setPreviewError(firstFieldError ?? apiError.message);
                return;
            }

            await downloadBinaryResponse(response, 'document_preview.docx');
        } catch {
            setPreviewError('Gagal membuat pratinjau Word. Periksa koneksi lalu coba lagi.');
        } finally {
            setPreviewingWord(false);
        }
    }

    function handleReload() {
        setActionError(null);
        setServerConflict(false);
        setClientErrors({});
        setPreviewError(null);
        form.clearErrors();
        router.reload({
            onSuccess: () => {
                setActionError(null);
                setServerConflict(false);
            },
        });
    }

    return (
        <div className="flex min-w-0 flex-col gap-4">
            {mode === 'create' ? (
                <section aria-label="Template baru" className={`${documentCardClasses} px-5 py-4`}>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Template baru
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Susun metadata, letterhead, dan blok dokumen untuk halaman ini. Template baru akan disimpan
                        sebagai revisi 1.
                    </p>
                </section>
            ) : template ? (
                <section
                    aria-label="Ringkasan template"
                    className={`${documentCardClasses} flex flex-col gap-3 px-5 py-4 text-xs`}
                >
                    <div className="flex flex-wrap items-start justify-between gap-3">
                        <div className="flex min-w-0 flex-col gap-1.5">
                            <div className="flex flex-wrap items-center gap-2">
                                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] break-words text-ink">
                                    {template.name.trim() || 'Template tanpa nama'}
                                </h2>
                                {template.is_default ? <Badge tone="info">Default</Badge> : null}
                                <Badge tone={template.is_active ? 'success' : 'neutral'}>
                                    {template.is_active ? 'Aktif' : 'Nonaktif'}
                                </Badge>
                                {template.purpose === 'supporting' || template.purpose === 'reference' ? (
                                    <Badge tone="warning">
                                        {template.purpose === 'supporting' ? 'Supporting' : 'Reference'}
                                    </Badge>
                                ) : null}
                                <Badge tone="neutral">Revisi {template.revision}</Badge>
                            </div>
                            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted">
                                <span>
                                    <span className="font-semibold text-ink/70">Diperbarui:</span>{' '}
                                    <time dateTime={template.updated_at} title={template.updated_at}>
                                        {formatDate(template.updated_at) || '—'}
                                    </time>
                                </span>
                                <span>
                                    <span className="font-semibold text-ink/70">Kertas:</span>{' '}
                                    {template.page_size || '—'} · {template.font_family || '—'}{' '}
                                    {template.font_size_pt || ''} pt
                                </span>
                            </div>
                        </div>
                    </div>

                    {!editable ? (
                        <p
                            role="note"
                            className="rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 leading-relaxed text-muted"
                        >
                            Mode baca saja: Anda dapat melihat konfigurasi template, tetapi perubahan membutuhkan izin{' '}
                            <span className="font-mono">edit</span>. Tombol simpan disembunyikan.
                        </p>
                    ) : null}
                </section>
            ) : null}

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                <DocumentSection
                    title="Metadata template"
                    description="Nama, tujuan, prioritas, kertas, font, margin, dan aturan pencocokan template."
                >
                    <div className="flex flex-col gap-4">
                        <TextField
                            id={`${idPrefix}-name`}
                            label="Nama template"
                            placeholder="Contoh: Surat Keterangan Aktif"
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            error={errors.name}
                            maxLength={200}
                            required
                            disabled={disabled}
                            autoComplete="off"
                        />

                        <div className="grid gap-4 md:grid-cols-2">
                            <FieldShell
                                id={`${idPrefix}-purpose`}
                                label="Purpose"
                                error={errors.purpose}
                                hint={
                                    forcedInactive
                                        ? 'Purpose supporting/reference memaksa template nonaktif dan bukan default.'
                                        : 'Dokumen biasa dapat diterbitkan; supporting/reference hanya referensi.'
                                }
                            >
                                <select
                                    id={`${idPrefix}-purpose`}
                                    value={form.data.purpose}
                                    onChange={(event) => handlePurposeChange(event.target.value)}
                                    aria-invalid={errors.purpose ? true : undefined}
                                    aria-describedby={errors.purpose ? `${idPrefix}-purpose-error` : undefined}
                                    className={documentSelectClasses}
                                    disabled={disabled}
                                >
                                    <option value="">Dokumen biasa</option>
                                    <option value="supporting">Dokumen pendukung (supporting)</option>
                                    <option value="reference">Referensi (reference)</option>
                                </select>
                            </FieldShell>

                            <TextField
                                id={`${idPrefix}-priority`}
                                label="Prioritas"
                                type="number"
                                min={0}
                                max={10000}
                                step={1}
                                value={form.data.priority}
                                onChange={(event) => form.setData('priority', parseNumberInput(event.target.value))}
                                error={errors.priority}
                                hint="0 = otomatis (100). Rentang 1–10000."
                                disabled={disabled}
                                inputMode="numeric"
                            />
                        </div>

                        <div className="grid gap-3 md:grid-cols-2">
                            <DocumentCheckbox
                                id={`${idPrefix}-is-default`}
                                label="Template default halaman"
                                description={
                                    forcedInactive
                                        ? 'Nonaktif untuk purpose supporting/reference.'
                                        : 'Jadikan template default untuk halaman ini.'
                                }
                                checked={form.data.is_default}
                                onChange={(checked) => form.setData('is_default', checked)}
                                disabled={disabled || forcedInactive}
                            />
                            <DocumentCheckbox
                                id={`${idPrefix}-is-active`}
                                label="Template aktif"
                                description={
                                    forcedInactive
                                        ? 'Nonaktif untuk purpose supporting/reference.'
                                        : 'Template dapat dipilih saat penerbitan dokumen.'
                                }
                                checked={form.data.is_active}
                                onChange={(checked) => form.setData('is_active', checked)}
                                disabled={disabled || forcedInactive}
                            />
                        </div>

                        <div className="grid gap-4 md:grid-cols-3">
                            <FieldShell id={`${idPrefix}-page-size`} label="Ukuran kertas" error={errors.page_size}>
                                <select
                                    id={`${idPrefix}-page-size`}
                                    value={form.data.page_size}
                                    onChange={(event) => form.setData('page_size', event.target.value)}
                                    aria-invalid={errors.page_size ? true : undefined}
                                    aria-describedby={errors.page_size ? `${idPrefix}-page-size-error` : undefined}
                                    className={documentSelectClasses}
                                    disabled={disabled}
                                >
                                    {DOCUMENT_PAGE_SIZES.map((size) => (
                                        <option key={size} value={size}>
                                            {size}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>

                            <FieldShell id={`${idPrefix}-font-family`} label="Font" error={errors.font_family}>
                                <select
                                    id={`${idPrefix}-font-family`}
                                    value={form.data.font_family}
                                    onChange={(event) => form.setData('font_family', event.target.value)}
                                    aria-invalid={errors.font_family ? true : undefined}
                                    aria-describedby={errors.font_family ? `${idPrefix}-font-family-error` : undefined}
                                    className={documentSelectClasses}
                                    disabled={disabled}
                                >
                                    {DOCUMENT_FONT_FAMILIES.map((family) => (
                                        <option key={family} value={family}>
                                            {family}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>

                            <FieldShell
                                id={`${idPrefix}-font-size`}
                                label="Ukuran font (pt)"
                                error={errors.font_size_pt}
                            >
                                <select
                                    id={`${idPrefix}-font-size`}
                                    value={String(form.data.font_size_pt)}
                                    onChange={(event) =>
                                        form.setData('font_size_pt', parseNumberInput(event.target.value))
                                    }
                                    aria-invalid={errors.font_size_pt ? true : undefined}
                                    aria-describedby={errors.font_size_pt ? `${idPrefix}-font-size-error` : undefined}
                                    className={documentSelectClasses}
                                    disabled={disabled}
                                >
                                    {DOCUMENT_FONT_SIZES.map((size) => (
                                        <option key={size} value={String(size)}>
                                            {size} pt
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>
                        </div>

                        <div className="grid gap-4 md:grid-cols-2">
                            <FieldShell
                                id={`${idPrefix}-date-locale`}
                                label="Locale tanggal"
                                error={errors.date_locale}
                            >
                                <select
                                    id={`${idPrefix}-date-locale`}
                                    value={form.data.date_locale}
                                    onChange={(event) => form.setData('date_locale', event.target.value)}
                                    aria-invalid={errors.date_locale ? true : undefined}
                                    aria-describedby={errors.date_locale ? `${idPrefix}-date-locale-error` : undefined}
                                    className={documentSelectClasses}
                                    disabled={disabled}
                                >
                                    <option value="">Ikuti pengaturan workspace</option>
                                    {DOCUMENT_DATE_LOCALES.map((locale) => (
                                        <option key={locale} value={locale}>
                                            {locale === 'en' ? 'English (en)' : 'Bahasa Indonesia (id)'}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>

                            <TextField
                                id={`${idPrefix}-number-pattern`}
                                label="Pola nomor default"
                                placeholder="{seq}/DOC/{year}"
                                value={form.data.default_number_pattern}
                                onChange={(event) => form.setData('default_number_pattern', event.target.value)}
                                error={errors.default_number_pattern}
                                hint="Kosongkan untuk memakai default workspace."
                                disabled={disabled}
                                autoComplete="off"
                                spellCheck={false}
                                className="font-mono"
                            />
                        </div>

                        <FieldShell
                            id={`${idPrefix}-letterhead-source`}
                            label="Sumber letterhead"
                            error={errors.letterhead_source}
                            hint={
                                form.data.letterhead_source === 'custom'
                                    ? 'Template memakai letterhead kustom di bawah.'
                                    : 'Template mewarisi letterhead default workspace saat diterbitkan.'
                            }
                        >
                            <select
                                id={`${idPrefix}-letterhead-source`}
                                value={form.data.letterhead_source}
                                onChange={(event) => form.setData('letterhead_source', event.target.value)}
                                aria-invalid={errors.letterhead_source ? true : undefined}
                                aria-describedby={
                                    errors.letterhead_source ? `${idPrefix}-letterhead-source-error` : undefined
                                }
                                className={documentSelectClasses}
                                disabled={disabled}
                            >
                                <option value="workspace">Ikuti letterhead workspace</option>
                                <option value="custom">Letterhead kustom</option>
                            </select>
                        </FieldShell>

                        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                            {MARGIN_FIELDS.map((field) => (
                                <TextField
                                    key={field.key}
                                    id={`${idPrefix}-margin-${field.key}`}
                                    label={field.label}
                                    type="number"
                                    min={0}
                                    max={60}
                                    step={1}
                                    value={form.data.margins_mm[field.key]}
                                    onChange={(event) =>
                                        form.setData('margins_mm', {
                                            ...form.data.margins_mm,
                                            [field.key]: parseNumberInput(event.target.value),
                                        })
                                    }
                                    error={errors[`margins_mm.${field.key}`]}
                                    disabled={disabled}
                                    inputMode="numeric"
                                />
                            ))}
                        </div>
                        <p className="text-xs leading-relaxed text-muted">
                            Margin 5–60 mm; seluruhnya 0 akan memakai default workspace (20/20/20/25 mm).
                        </p>

                        <TextField
                            id={`${idPrefix}-required-fields`}
                            label="Required fields"
                            placeholder="field_id_1, field_id_2"
                            value={requiredFieldsText}
                            onChange={(event) => handleRequiredFieldsChange(event.target.value)}
                            error={errors.required_fields}
                            hint={`Pisahkan dengan koma; maksimal ${MAX_DOCUMENT_REQUIRED_FIELDS} field.`}
                            disabled={disabled}
                            autoComplete="off"
                        />

                        <div className="rounded-2xl border border-black/5 bg-black/[0.02] p-3.5">
                            <DocumentConditionEditor
                                idPrefix={`${idPrefix}-match-rule`}
                                label="Aturan pencocokan (match rule)"
                                hint="Field ID kosong berarti template tidak memiliki aturan pencocokan."
                                value={form.data.match_rule}
                                errors={{
                                    operator: errors['match_rule.operator'],
                                    value: errors['match_rule.value'],
                                }}
                                disabled={disabled}
                                onChange={(next) => form.setData('match_rule', next)}
                            />
                        </div>
                    </div>
                </DocumentSection>

                {form.data.letterhead_source === 'custom' ? (
                    <DocumentSection title="Letterhead kustom" description="Atur letterhead khusus untuk template ini.">
                        <DocumentLetterheadEditor
                            idPrefix={`${idPrefix}-letterhead`}
                            value={form.data.letterhead}
                            errors={letterheadErrorsFrom(errors, 'letterhead')}
                            disabled={disabled}
                            onChange={(next) => form.setData('letterhead', next)}
                        />
                    </DocumentSection>
                ) : (
                    <p className="rounded-2xl border border-black/5 bg-black/[0.02] px-4 py-3 text-xs leading-relaxed text-muted">
                        Template ini memakai letterhead default workspace. Ubah letterhead workspace di Settings →
                        Documents atau pilih &ldquo;Letterhead kustom&rdquo;.
                    </p>
                )}

                <DocumentBlocksBuilder
                    blocks={form.data.blocks}
                    errors={errors}
                    disabled={disabled}
                    defaultNumberPattern={form.data.default_number_pattern || documentSettings.default_number_pattern}
                    onChange={(next) => form.setData('blocks', next)}
                />

                <section aria-label="Aksi template" className={documentCardClasses}>
                    <div className="flex flex-col gap-3">
                        <DocumentErrorBanner message={generalMessage} conflict={conflict} onReload={handleReload} />
                        <DocumentErrorBanner message={previewError} />

                        {editable ? (
                            <div className="flex flex-wrap items-center gap-2">
                                <Button type="submit" disabled={busy || previewingWord}>
                                    {busy ? 'Menyimpan…' : 'Simpan template'}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    onClick={() => void handlePreviewWord()}
                                    disabled={busy || previewingWord}
                                >
                                    {previewingWord ? 'Menyiapkan Word…' : 'Pratinjau Word'}
                                </Button>
                                {onCancel ? (
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        onClick={onCancel}
                                        disabled={busy || previewingWord}
                                    >
                                        Batal
                                    </Button>
                                ) : null}
                            </div>
                        ) : (
                            <p className="text-xs leading-relaxed text-muted">
                                {mode === 'view'
                                    ? 'Perubahan template membutuhkan izin edit. Formulir ini hanya dapat dilihat.'
                                    : 'Perubahan template membutuhkan izin yang sesuai.'}
                            </p>
                        )}

                        {editable ? (
                            <p className="text-xs leading-relaxed text-muted">
                                Pratinjau Word mengunduh berkas .docx tanpa menyimpan perubahan. Pada mode edit,
                                pratinjau memakai versi template yang sudah tersimpan. Template disimpan dengan
                                pengecekan revisi; jika terjadi konflik, muat ulang halaman sebelum menyimpan ulang.
                            </p>
                        ) : null}
                    </div>
                </section>
            </form>
        </div>
    );
}

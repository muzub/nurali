import { router, useForm } from '@inertiajs/react';
import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react';

import {
    DOCUMENT_DATE_LOCALES,
    DOCUMENT_FONT_FAMILIES,
    DOCUMENT_FONT_SIZES,
    DOCUMENT_PAGE_SIZES,
    DOCUMENT_SETTINGS_CONFLICT_MESSAGE,
    MAX_DOCUMENT_SIGNATORIES,
    buildDocumentSettingsPayload,
    createSignatoryPreset,
    firstDocumentError,
    isDocumentRevisionConflict,
    normalizeDocumentErrors,
    parseNumberInput,
    settingsFormValuesEqual,
    settingsToFormValues,
    validateDocumentSettingsForm,
    type DocumentSettingsFormValues,
} from '../../lib/documents';
import type { DocumentSettings, SignatoryPreset } from '../../types';
import DocumentLetterheadEditor from '../documents/DocumentLetterheadEditor';
import {
    DocumentCheckbox,
    DocumentErrorBanner,
    DocumentSection,
    documentCardClasses,
    documentSelectClasses,
    letterheadErrorsFrom,
} from '../documents/shared';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';

interface DocumentSettingsPanelProps {
    settings: DocumentSettings;
    canEdit: boolean;
}

const MARGIN_FIELDS = [
    { key: 'top', label: 'Atas (mm)' },
    { key: 'right', label: 'Kanan (mm)' },
    { key: 'bottom', label: 'Bawah (mm)' },
    { key: 'left', label: 'Kiri (mm)' },
] as const;

export default function DocumentSettingsPanel({ settings, canEdit }: DocumentSettingsPanelProps) {
    const baseline = useMemo(() => settingsToFormValues(settings), [settings]);
    const lastSynced = useRef({ revision: settings.revision, values: settingsToFormValues(settings) });
    const form = useForm<DocumentSettingsFormValues>(settingsToFormValues(settings));
    const [clientErrors, setClientErrors] = useState<Record<string, string>>({});
    const [serverError, setServerError] = useState<string | null>(null);
    const [serverConflict, setServerConflict] = useState(false);

    useEffect(() => {
        const nextSettings = settingsToFormValues(settings);
        const unchanged =
            settings.revision === lastSynced.current.revision &&
            settingsFormValuesEqual(nextSettings, lastSynced.current.values);

        if (unchanged) {
            return;
        }

        lastSynced.current = { revision: settings.revision, values: nextSettings };
        form.setData(nextSettings);
        setClientErrors({});
        setServerError(null);
        setServerConflict(false);
        form.clearErrors();
    }, [settings]);

    useEffect(() => {
        setClientErrors({});
    }, [form.data]);

    const dirty = !settingsFormValuesEqual(form.data, baseline);
    const disabled = !canEdit || form.processing;
    const idPrefix = 'document-settings';
    const signatories = form.data.default_signatories;
    const atSignatoryLimit = signatories.length >= MAX_DOCUMENT_SIGNATORIES;

    const serverErrors = normalizeDocumentErrors(form.errors as Record<string, string | undefined>);
    const errors: Record<string, string | undefined> = { ...clientErrors, ...serverErrors };
    const conflict = serverConflict || isDocumentRevisionConflict(form.errors as Record<string, string | undefined>);
    const generalMessage = conflict
        ? (serverErrors.general ?? serverError ?? DOCUMENT_SETTINGS_CONFLICT_MESSAGE)
        : (serverError ?? errors.general);

    function addSignatory() {
        if (disabled || atSignatoryLimit) {
            return;
        }

        form.setData('default_signatories', [...signatories, createSignatoryPreset()]);
    }

    function removeSignatory(index: number) {
        if (disabled) {
            return;
        }

        form.setData(
            'default_signatories',
            signatories.filter((_, currentIndex) => currentIndex !== index),
        );
    }

    function updateSignatory(index: number, patch: Partial<SignatoryPreset>) {
        form.setData(
            'default_signatories',
            signatories.map((signatory, currentIndex) =>
                currentIndex === index ? { ...signatory, ...patch } : signatory,
            ),
        );
    }

    function setDefaultSignatory(index: number) {
        if (disabled) {
            return;
        }

        form.setData(
            'default_signatories',
            signatories.map((signatory, currentIndex) => ({
                ...signatory,
                is_default: currentIndex === index,
            })),
        );
    }

    function handleReload() {
        setServerError(null);
        setServerConflict(false);
        setClientErrors({});
        form.clearErrors();
        router.reload({
            onSuccess: () => {
                setServerError(null);
                setServerConflict(false);
            },
        });
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!canEdit || form.processing) {
            return;
        }

        setServerError(null);
        setServerConflict(false);

        const nextErrors = validateDocumentSettingsForm(form.data);
        setClientErrors(nextErrors);

        if (Object.keys(nextErrors).length > 0) {
            return;
        }

        form.clearErrors();
        form.transform((data) => buildDocumentSettingsPayload(data, settings.revision));
        form.put('/settings/documents', {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                setServerError(null);
                setServerConflict(false);
            },
            onError: (raw: Record<string, string>) => {
                const rawErrors = raw as Record<string, string | undefined>;
                const cleaned = normalizeDocumentErrors(rawErrors);
                const nextConflict = isDocumentRevisionConflict(rawErrors);

                setServerConflict(nextConflict);
                setServerError(
                    nextConflict && !cleaned.general
                        ? DOCUMENT_SETTINGS_CONFLICT_MESSAGE
                        : (cleaned.general ??
                              firstDocumentError(cleaned) ??
                              'Gagal menyimpan pengaturan dokumen. Silakan coba lagi.'),
                );
            },
        });
    }

    return (
        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
            {!canEdit ? (
                <p
                    role="note"
                    className="rounded-2xl border border-black/5 bg-black/[0.02] px-4 py-3 text-xs leading-relaxed text-muted"
                >
                    Perubahan pengaturan dokumen membutuhkan izin <span className="font-mono">settings</span>, jadi
                    formulir ini hanya dapat dilihat.
                </p>
            ) : null}

            <DocumentSection
                title="Umum"
                description="Kota, nomor surat, locale, footer, kertas, font, dan margin default dokumen."
            >
                <div className="flex flex-col gap-4">
                    <div className="grid gap-4 md:grid-cols-2">
                        <TextField
                            id={`${idPrefix}-city`}
                            label="Kota default"
                            placeholder="Contoh: Jakarta"
                            value={form.data.default_city}
                            onChange={(event) => form.setData('default_city', event.target.value)}
                            error={errors.default_city}
                            hint="Maksimal 100 byte."
                            disabled={disabled}
                            autoComplete="off"
                        />

                        <TextField
                            id={`${idPrefix}-number-pattern`}
                            label="Pola nomor default"
                            placeholder="{seq}/DOC/{year}"
                            value={form.data.default_number_pattern}
                            onChange={(event) => form.setData('default_number_pattern', event.target.value)}
                            error={errors.default_number_pattern}
                            hint="Token: {seq}, {year}, {month}, {roman_month}. Maksimal 120 byte."
                            disabled={disabled}
                            autoComplete="off"
                            spellCheck={false}
                            className="font-mono"
                        />
                    </div>

                    <TextareaField
                        id={`${idPrefix}-footer`}
                        label="Template footer"
                        placeholder="{{workspace_name}} · Receipt {{receipt_number}}"
                        rows={2}
                        value={form.data.footer_template}
                        onChange={(event) => form.setData('footer_template', event.target.value)}
                        error={errors.footer_template}
                        hint="Token yang tersedia: {{workspace_name}} dan {{receipt_number}}. Maksimal 200 byte."
                        disabled={disabled}
                    />

                    <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                        <FieldShell id={`${idPrefix}-locale`} label="Locale tanggal" error={errors.default_date_locale}>
                            <select
                                id={`${idPrefix}-locale`}
                                value={form.data.default_date_locale}
                                onChange={(event) => form.setData('default_date_locale', event.target.value)}
                                aria-invalid={errors.default_date_locale ? true : undefined}
                                aria-describedby={errors.default_date_locale ? `${idPrefix}-locale-error` : undefined}
                                className={documentSelectClasses}
                                disabled={disabled}
                            >
                                {DOCUMENT_DATE_LOCALES.map((locale) => (
                                    <option key={locale} value={locale}>
                                        {locale === 'en' ? 'English (en)' : 'Bahasa Indonesia (id)'}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>

                        <FieldShell id={`${idPrefix}-page-size`} label="Ukuran kertas" error={errors.default_page_size}>
                            <select
                                id={`${idPrefix}-page-size`}
                                value={form.data.default_page_size}
                                onChange={(event) => form.setData('default_page_size', event.target.value)}
                                aria-invalid={errors.default_page_size ? true : undefined}
                                aria-describedby={errors.default_page_size ? `${idPrefix}-page-size-error` : undefined}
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

                        <FieldShell
                            id={`${idPrefix}-font-family`}
                            label="Font default"
                            error={errors.default_font_family}
                        >
                            <select
                                id={`${idPrefix}-font-family`}
                                value={form.data.default_font_family}
                                onChange={(event) => form.setData('default_font_family', event.target.value)}
                                aria-invalid={errors.default_font_family ? true : undefined}
                                aria-describedby={
                                    errors.default_font_family ? `${idPrefix}-font-family-error` : undefined
                                }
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
                            error={errors.default_font_size_pt}
                        >
                            <select
                                id={`${idPrefix}-font-size`}
                                value={String(form.data.default_font_size_pt)}
                                onChange={(event) =>
                                    form.setData('default_font_size_pt', parseNumberInput(event.target.value))
                                }
                                aria-invalid={errors.default_font_size_pt ? true : undefined}
                                aria-describedby={
                                    errors.default_font_size_pt ? `${idPrefix}-font-size-error` : undefined
                                }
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

                    <div className="flex flex-col gap-1.5">
                        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                            {MARGIN_FIELDS.map((field) => (
                                <TextField
                                    key={field.key}
                                    id={`${idPrefix}-margin-${field.key}`}
                                    label={`Margin ${field.label}`}
                                    type="number"
                                    min={0}
                                    max={60}
                                    step={1}
                                    value={form.data.default_margins_mm[field.key]}
                                    onChange={(event) =>
                                        form.setData('default_margins_mm', {
                                            ...form.data.default_margins_mm,
                                            [field.key]: parseNumberInput(event.target.value),
                                        })
                                    }
                                    error={errors[`default_margins_mm.${field.key}`]}
                                    disabled={disabled}
                                    inputMode="numeric"
                                />
                            ))}
                        </div>
                        <p className="text-xs leading-relaxed text-muted">
                            Margin 5–60 mm; seluruhnya 0 akan memakai default 20/20/20/25 mm.
                        </p>
                    </div>
                </div>
            </DocumentSection>

            <DocumentSection
                title="Letterhead default"
                description="Layout kop dokumen default workspace, termasuk banner FEB UI dan baris teks kop."
            >
                <DocumentLetterheadEditor
                    idPrefix={`${idPrefix}-letterhead`}
                    value={form.data.default_letterhead}
                    errors={letterheadErrorsFrom(errors, 'default_letterhead')}
                    disabled={disabled}
                    onChange={(next) => form.setData('default_letterhead', next)}
                />
            </DocumentSection>

            <DocumentSection
                title="Signatories"
                description="Preset penandatangan default yang dapat dipakai saat menerbitkan dokumen."
                actions={
                    <Badge tone={atSignatoryLimit ? 'warning' : 'neutral'}>
                        {signatories.length} / {MAX_DOCUMENT_SIGNATORIES}
                    </Badge>
                }
            >
                <div className="flex flex-col gap-3">
                    {errors.default_signatories ? (
                        <p role="alert" className="text-xs text-rose-700">
                            {errors.default_signatories}
                        </p>
                    ) : null}

                    {signatories.length === 0 ? (
                        <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-6 text-center text-xs leading-relaxed text-muted">
                            Belum ada signatory default.
                            {canEdit ? ' Gunakan tombol Tambah signatory untuk menambahkan.' : ''}
                        </p>
                    ) : (
                        signatories.map((signatory, index) => {
                            const error = (field: string) => errors[`default_signatories.${index}.${field}`];

                            return (
                                <article
                                    key={`${signatory.id || 'sig'}-${index}`}
                                    className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-black/[0.02] p-4"
                                >
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Badge tone="neutral">Signatory #{index + 1}</Badge>
                                            {signatory.is_default ? <Badge tone="info">Default</Badge> : null}
                                        </div>

                                        {canEdit ? (
                                            <div className="flex flex-wrap items-center gap-3">
                                                <label
                                                    htmlFor={`${idPrefix}-signatory-${index}-default`}
                                                    className="inline-flex cursor-pointer items-center gap-1.5 text-xs font-medium text-ink"
                                                >
                                                    <input
                                                        id={`${idPrefix}-signatory-${index}-default`}
                                                        type="radio"
                                                        name="document-signatory-default"
                                                        checked={signatory.is_default}
                                                        onChange={() => setDefaultSignatory(index)}
                                                        disabled={disabled}
                                                        className="h-4 w-4 accent-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                                                    />
                                                    Default
                                                </label>
                                                <Button
                                                    type="button"
                                                    variant="danger"
                                                    size="sm"
                                                    onClick={() => removeSignatory(index)}
                                                    disabled={disabled}
                                                >
                                                    Hapus
                                                </Button>
                                            </div>
                                        ) : null}
                                    </div>

                                    <div className="grid gap-4 md:grid-cols-2">
                                        <TextField
                                            id={`${idPrefix}-signatory-${index}-id`}
                                            label="ID (otomatis)"
                                            value={signatory.id}
                                            error={error('id')}
                                            hint="Dibuat otomatis untuk signatory baru."
                                            readOnly
                                            disabled
                                            className="font-mono"
                                        />
                                        <TextField
                                            id={`${idPrefix}-signatory-${index}-label`}
                                            label="Label"
                                            placeholder="Kosong = memakai jabatan"
                                            value={signatory.label}
                                            onChange={(event) => updateSignatory(index, { label: event.target.value })}
                                            error={error('label')}
                                            disabled={disabled}
                                            autoComplete="off"
                                        />
                                        <TextField
                                            id={`${idPrefix}-signatory-${index}-role`}
                                            label="Jabatan"
                                            placeholder="Contoh: Dekan"
                                            value={signatory.role_title}
                                            onChange={(event) =>
                                                updateSignatory(index, { role_title: event.target.value })
                                            }
                                            error={error('role_title')}
                                            required
                                            disabled={disabled}
                                            autoComplete="off"
                                        />
                                        <TextField
                                            id={`${idPrefix}-signatory-${index}-name`}
                                            label="Nama penandatangan"
                                            placeholder="Nama lengkap"
                                            value={signatory.signer_name}
                                            onChange={(event) =>
                                                updateSignatory(index, { signer_name: event.target.value })
                                            }
                                            error={error('signer_name')}
                                            required
                                            disabled={disabled}
                                            autoComplete="off"
                                        />
                                        <TextField
                                            id={`${idPrefix}-signatory-${index}-nip`}
                                            label="NIP"
                                            placeholder="NIP (opsional)"
                                            value={signatory.signer_nip}
                                            onChange={(event) =>
                                                updateSignatory(index, { signer_nip: event.target.value })
                                            }
                                            error={error('signer_nip')}
                                            disabled={disabled}
                                            autoComplete="off"
                                        />
                                        <TextField
                                            id={`${idPrefix}-signatory-${index}-image`}
                                            label="ID aset gambar tanda tangan (UUID, opsional)"
                                            placeholder="00000000-0000-4000-8000-000000000000"
                                            value={signatory.signature_image_asset_id ?? ''}
                                            onChange={(event) =>
                                                updateSignatory(index, {
                                                    signature_image_asset_id: event.target.value,
                                                })
                                            }
                                            error={error('signature_image_asset_id')}
                                            disabled={disabled}
                                            autoComplete="off"
                                            spellCheck={false}
                                            className="font-mono"
                                        />
                                    </div>
                                </article>
                            );
                        })
                    )}

                    {canEdit ? (
                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={addSignatory}
                                disabled={disabled || atSignatoryLimit}
                            >
                                Tambah signatory
                            </Button>
                            {atSignatoryLimit ? (
                                <span className="text-xs text-amber-800">
                                    Batas maksimal {MAX_DOCUMENT_SIGNATORIES} signatory tercapai.
                                </span>
                            ) : null}
                        </div>
                    ) : null}
                </div>
            </DocumentSection>

            <DocumentSection title="Kebijakan" description="Aturan penerbitan dan format ekspor dokumen.">
                <div className="flex flex-col gap-3">
                    <div className="grid gap-3 md:grid-cols-2">
                        <DocumentCheckbox
                            id={`${idPrefix}-require-approved`}
                            label="Wajib disetujui sebelum diterbitkan"
                            description="Dokumen resmi hanya dapat diterbitkan untuk pengajuan yang sudah disetujui."
                            checked={form.data.require_approved_before_issue}
                            onChange={(checked) => form.setData('require_approved_before_issue', checked)}
                            disabled={disabled}
                        />
                        <DocumentCheckbox
                            id={`${idPrefix}-require-letter-number`}
                            label="Wajib nomor surat"
                            description="Penerbitan resmi membutuhkan nomor surat."
                            checked={form.data.require_letter_number}
                            onChange={(checked) => form.setData('require_letter_number', checked)}
                            disabled={disabled}
                        />
                        <DocumentCheckbox
                            id={`${idPrefix}-allow-print`}
                            label="Izinkan cetak / PDF"
                            description="Format cetak dan simpan sebagai PDF tersedia."
                            checked={form.data.allow_print_export}
                            onChange={(checked) => form.setData('allow_print_export', checked)}
                            disabled={disabled}
                        />
                        <DocumentCheckbox
                            id={`${idPrefix}-allow-docx`}
                            label="Izinkan ekspor DOCX"
                            description="Format Word (DOCX) tersedia untuk diterbitkan."
                            checked={form.data.allow_docx_export}
                            onChange={(checked) => form.setData('allow_docx_export', checked)}
                            disabled={disabled}
                        />
                        <DocumentCheckbox
                            id={`${idPrefix}-allow-docx-preview`}
                            label="Izinkan pratinjau DOCX saat ekspor DOCX nonaktif"
                            description="Pratinjau Word tetap tersedia meskipun ekspor DOCX dimatikan."
                            checked={form.data.allow_docx_preview_when_disabled}
                            onChange={(checked) => form.setData('allow_docx_preview_when_disabled', checked)}
                            disabled={disabled}
                        />
                    </div>
                    {errors.exports ? (
                        <p role="alert" className="text-xs font-medium text-rose-700">
                            {errors.exports}
                        </p>
                    ) : null}
                </div>
            </DocumentSection>

            <section aria-label="Simpan pengaturan dokumen" className={documentCardClasses}>
                <div className="flex flex-col gap-3">
                    <DocumentErrorBanner message={generalMessage} conflict={conflict} onReload={handleReload} />

                    <div className="flex flex-wrap items-center gap-3">
                        <Button type="submit" disabled={!canEdit || !dirty || form.processing}>
                            {form.processing ? 'Menyimpan…' : 'Simpan pengaturan dokumen'}
                        </Button>
                        <span
                            role="status"
                            className={`inline-flex items-center gap-1.5 text-xs font-medium ${
                                dirty ? 'text-amber-800' : 'text-muted'
                            }`}
                        >
                            <span
                                aria-hidden="true"
                                className={`h-1.5 w-1.5 rounded-full ${dirty ? 'bg-amber-500' : 'bg-emerald-500'}`}
                            />
                            {form.processing
                                ? 'Menyimpan…'
                                : dirty
                                  ? 'Ada perubahan belum disimpan'
                                  : 'Tidak ada perubahan'}
                        </span>
                    </div>

                    {!canEdit ? (
                        <p className="text-xs leading-relaxed text-muted">
                            Tombol simpan dinonaktifkan karena Anda tidak memiliki izin{' '}
                            <span className="font-mono">settings</span>.
                        </p>
                    ) : null}
                </div>
            </section>
        </form>
    );
}

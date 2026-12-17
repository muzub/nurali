import { useState } from 'react';

import {
    DOCUMENT_IMAGE_ALIGNS,
    DOCUMENT_PARAGRAPH_ALIGNS,
    DOCUMENT_SIGNATURE_LAYOUTS,
    MAX_DOCUMENT_FIELD_ROWS,
    MAX_DOCUMENT_TEMBUSAN_ITEMS,
    createFieldRow,
    documentBlockTypeLabel,
    parseGridCells,
    parseNumberInput,
    serializeGridCells,
} from '../../lib/documents';
import type { DocumentBlock, FieldRow } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import DocumentConditionEditor from './DocumentConditionEditor';
import { DocumentCheckbox, documentSelectClasses } from './shared';

interface BlockFieldsProps {
    block: DocumentBlock;
    index: number;
    errors: Record<string, string | undefined>;
    disabled: boolean;
    onChange: (patch: Partial<DocumentBlock>) => void;
}

function TitleNumberFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;

    return (
        <div className="grid gap-4 md:grid-cols-2">
            <TextField
                id={`${prefix}-title`}
                label="Judul"
                placeholder="Contoh: SURAT KETERANGAN"
                value={block.title ?? ''}
                onChange={(event) => onChange({ title: event.target.value })}
                error={errors[`blocks.${index}.title`]}
                disabled={disabled}
                autoComplete="off"
            />
            <TextField
                id={`${prefix}-number-template`}
                label="Pola nomor"
                placeholder="{seq}/DOC/{year}"
                value={block.number_template ?? ''}
                onChange={(event) => onChange({ number_template: event.target.value })}
                error={errors[`blocks.${index}.number_template`]}
                hint="Kosongkan untuk mengikuti default template."
                disabled={disabled}
                autoComplete="off"
                spellCheck={false}
                className="font-mono"
            />
        </div>
    );
}

function LetterMetaFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${prefix}-subject`}
                label="Perihal (subject)"
                placeholder="Perihal surat"
                value={block.subject ?? ''}
                onChange={(event) => onChange({ subject: event.target.value })}
                error={errors[`blocks.${index}.subject`]}
                disabled={disabled}
                autoComplete="off"
            />
            <TextareaField
                id={`${prefix}-recipient`}
                label="Blok penerima (recipient_block)"
                placeholder="Kepada Yth. …"
                rows={2}
                value={block.recipient_block ?? ''}
                onChange={(event) => onChange({ recipient_block: event.target.value })}
                error={errors[`blocks.${index}.recipient_block`]}
                disabled={disabled}
            />
            <DocumentCheckbox
                id={`${prefix}-show-date-right`}
                label="Tampilkan tanggal di kanan"
                checked={Boolean(block.show_date_right)}
                onChange={(checked) => onChange({ show_date_right: checked })}
                disabled={disabled}
            />
        </div>
    );
}

function ParagraphFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;
    const align = block.align || 'justify';

    return (
        <div className="flex flex-col gap-4">
            <TextareaField
                id={`${prefix}-body`}
                label="Isi paragraf"
                placeholder="Tulis isi paragraf dokumen…"
                rows={4}
                value={block.body ?? ''}
                onChange={(event) => onChange({ body: event.target.value })}
                error={errors[`blocks.${index}.body`]}
                disabled={disabled}
            />
            <FieldShell
                id={`${prefix}-align`}
                label="Perataan"
                error={errors[`blocks.${index}.align`]}
                hint="Default justify."
            >
                <select
                    id={`${prefix}-align`}
                    value={align}
                    onChange={(event) => onChange({ align: event.target.value })}
                    aria-invalid={errors[`blocks.${index}.align`] ? true : undefined}
                    aria-describedby={errors[`blocks.${index}.align`] ? `${prefix}-align-error` : undefined}
                    className={documentSelectClasses}
                    disabled={disabled}
                >
                    {DOCUMENT_PARAGRAPH_ALIGNS.map((option) => (
                        <option key={option} value={option}>
                            {option === 'justify'
                                ? 'Justify'
                                : option === 'left'
                                  ? 'Kiri (left)'
                                  : option === 'right'
                                    ? 'Kanan (right)'
                                    : 'Tengah (center)'}
                        </option>
                    ))}
                </select>
            </FieldShell>
        </div>
    );
}

function GridTableFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;
    const [columnsText, setColumnsText] = useState(() => (block.columns ?? []).join(', '));
    const [cellsText, setCellsText] = useState(() => serializeGridCells(block.cells ?? []));
    const columns = block.columns ?? [];
    const cells = block.cells ?? [];

    function handleColumnsChange(raw: string) {
        setColumnsText(raw);
        const nextColumns = raw
            .split(',')
            .map((column) => column.trim())
            .filter((column) => column !== '');

        onChange({ columns: nextColumns });
    }

    function handleCellsChange(raw: string) {
        setCellsText(raw);
        onChange({ cells: parseGridCells(raw) });
    }

    function handleAddRow() {
        const columnCount = Math.max(2, columns.length);
        const tabs = '\t'.repeat(columnCount - 1);
        const trimmedEnd = cellsText.replace(/\n+$/g, '');
        const nextText = trimmedEnd === '' ? tabs : `${trimmedEnd}\n${tabs}`;

        handleCellsChange(nextText);
    }

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${prefix}-columns`}
                label="Kolom"
                placeholder="Kolom 1, Kolom 2"
                value={columnsText}
                onChange={(event) => handleColumnsChange(event.target.value)}
                error={errors[`blocks.${index}.columns`]}
                hint="2–6 kolom, dipisahkan koma."
                disabled={disabled}
                autoComplete="off"
            />

            <div className="flex flex-col gap-1.5">
                <TextareaField
                    id={`${prefix}-cells`}
                    label="Baris tabel"
                    placeholder={'Isi kolom 1\tIsi kolom 2'}
                    rows={4}
                    value={cellsText}
                    onChange={(event) => handleCellsChange(event.target.value)}
                    error={errors[`blocks.${index}.cells`]}
                    hint="Satu baris = satu baris tabel, pisahkan sel dengan Tab."
                    disabled={disabled}
                    spellCheck={false}
                    className="font-mono text-xs"
                />
                <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-[11px] text-muted">
                        {columns.length} kolom · {cells.length} baris (maks. 100 baris)
                    </span>
                    {!disabled ? (
                        <Button type="button" variant="secondary" size="sm" onClick={handleAddRow}>
                            Tambah baris
                        </Button>
                    ) : null}
                </div>
            </div>

            <DocumentCheckbox
                id={`${prefix}-use-verified-rows`}
                label="Gunakan baris terverifikasi (use_verified_rows)"
                description="Baris tabel diisi dari data terverifikasi saat dokumen diterbitkan."
                checked={Boolean(block.use_verified_rows)}
                onChange={(checked) => onChange({ use_verified_rows: checked })}
                disabled={disabled}
            />
        </div>
    );
}

function FieldTableFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;
    const rows = Array.isArray(block.rows) ? block.rows : [];
    const atLimit = rows.length >= MAX_DOCUMENT_FIELD_ROWS;

    function updateRow(rowIndex: number, patch: Partial<FieldRow>) {
        onChange({
            rows: rows.map((row, currentIndex) => (currentIndex === rowIndex ? { ...row, ...patch } : row)),
        });
    }

    function addRow() {
        if (disabled || atLimit) {
            return;
        }

        onChange({ rows: [...rows, createFieldRow()] });
    }

    function removeRow(rowIndex: number) {
        onChange({ rows: rows.filter((_, currentIndex) => currentIndex !== rowIndex) });
    }

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${prefix}-intro`}
                label="Intro (opsional)"
                placeholder="Teks pengantar sebelum daftar field"
                value={block.intro ?? ''}
                onChange={(event) => onChange({ intro: event.target.value })}
                error={errors[`blocks.${index}.intro`]}
                disabled={disabled}
                autoComplete="off"
            />

            {errors[`blocks.${index}.rows`] ? (
                <p role="alert" className="text-xs text-rose-700">
                    {errors[`blocks.${index}.rows`]}
                </p>
            ) : null}

            {rows.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-white/60 px-4 py-5 text-center text-xs leading-relaxed text-muted">
                    Belum ada baris field. Gunakan tombol Tambah baris untuk mulai.
                </p>
            ) : (
                <div className="flex flex-col gap-3">
                    {rows.map((row, rowIndex) => {
                        const rowPrefix = `${prefix}-row-${rowIndex}`;

                        return (
                            <div
                                key={`${row.id || 'row'}-${rowIndex}`}
                                className="flex flex-col gap-3 rounded-2xl border border-black/5 bg-white p-3"
                            >
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Badge tone="neutral">Baris #{rowIndex + 1}</Badge>
                                        <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink/75">
                                            {row.id || '—'}
                                        </code>
                                    </div>
                                    {!disabled ? (
                                        <Button
                                            type="button"
                                            variant="danger"
                                            size="sm"
                                            onClick={() => removeRow(rowIndex)}
                                        >
                                            Hapus baris
                                        </Button>
                                    ) : null}
                                </div>

                                <div className="grid gap-3 md:grid-cols-2">
                                    <TextField
                                        id={`${rowPrefix}-label`}
                                        label="Label"
                                        placeholder="Nama field"
                                        value={row.label ?? ''}
                                        onChange={(event) => updateRow(rowIndex, { label: event.target.value })}
                                        error={errors[`blocks.${index}.rows.${rowIndex}.label`]}
                                        disabled={disabled}
                                        autoComplete="off"
                                    />
                                    <TextField
                                        id={`${rowPrefix}-value-template`}
                                        label="Value template"
                                        placeholder="{{field_id}}"
                                        value={row.value_template ?? ''}
                                        onChange={(event) =>
                                            updateRow(rowIndex, { value_template: event.target.value })
                                        }
                                        error={errors[`blocks.${index}.rows.${rowIndex}.value_template`]}
                                        disabled={disabled}
                                        autoComplete="off"
                                        spellCheck={false}
                                        className="font-mono"
                                    />
                                </div>

                                <div className="rounded-2xl border border-black/5 bg-black/[0.025] p-3">
                                    <DocumentConditionEditor
                                        idPrefix={`${rowPrefix}-condition`}
                                        label="Kondisi baris (opsional)"
                                        hint="Field ID kosong berarti baris selalu tampil."
                                        value={row.condition ?? null}
                                        errors={{
                                            operator: errors[`blocks.${index}.rows.${rowIndex}.condition.operator`],
                                            value: errors[`blocks.${index}.rows.${rowIndex}.condition.value`],
                                        }}
                                        disabled={disabled}
                                        onChange={(next) => updateRow(rowIndex, { condition: next })}
                                    />
                                </div>
                            </div>
                        );
                    })}
                </div>
            )}

            {!disabled ? (
                <div className="flex flex-wrap items-center gap-2">
                    <Button type="button" variant="secondary" size="sm" onClick={addRow} disabled={atLimit}>
                        Tambah baris
                    </Button>
                    <span className="text-[11px] text-muted">
                        {rows.length} / {MAX_DOCUMENT_FIELD_ROWS} baris
                    </span>
                </div>
            ) : null}
        </div>
    );
}

function SignatureFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;
    const layout = block.layout || 'right';
    const isDual = layout === 'dual';

    return (
        <div className="flex flex-col gap-4">
            <div className="grid gap-4 md:grid-cols-[minmax(0,200px)_minmax(0,1fr)]">
                <FieldShell
                    id={`${prefix}-layout`}
                    label="Layout tanda tangan"
                    error={errors[`blocks.${index}.layout`]}
                >
                    <select
                        id={`${prefix}-layout`}
                        value={layout}
                        onChange={(event) => onChange({ layout: event.target.value })}
                        aria-invalid={errors[`blocks.${index}.layout`] ? true : undefined}
                        aria-describedby={errors[`blocks.${index}.layout`] ? `${prefix}-layout-error` : undefined}
                        className={documentSelectClasses}
                        disabled={disabled}
                    >
                        {DOCUMENT_SIGNATURE_LAYOUTS.map((option) => (
                            <option key={option} value={option}>
                                {option === 'right'
                                    ? 'Kanan (right)'
                                    : option === 'left'
                                      ? 'Kiri (left)'
                                      : 'Dual (kiri & kanan)'}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                <TextField
                    id={`${prefix}-city-template`}
                    label="Kota (city_template)"
                    placeholder="{{issue_city}}"
                    value={block.city_template ?? ''}
                    onChange={(event) => onChange({ city_template: event.target.value })}
                    error={errors[`blocks.${index}.city_template`]}
                    disabled={disabled}
                    autoComplete="off"
                    spellCheck={false}
                    className="font-mono"
                />
            </div>

            <div className="grid gap-4 md:grid-cols-3">
                <TextField
                    id={`${prefix}-role-title`}
                    label="Jabatan penandatangan"
                    placeholder="Contoh: Dekan"
                    value={block.role_title ?? ''}
                    onChange={(event) => onChange({ role_title: event.target.value })}
                    error={errors[`blocks.${index}.role_title`]}
                    disabled={disabled}
                    autoComplete="off"
                />
                <TextField
                    id={`${prefix}-signer-name`}
                    label="Nama penandatangan"
                    placeholder="Nama lengkap"
                    value={block.signer_name ?? ''}
                    onChange={(event) => onChange({ signer_name: event.target.value })}
                    error={errors[`blocks.${index}.signer_name`]}
                    disabled={disabled}
                    autoComplete="off"
                />
                <TextField
                    id={`${prefix}-signer-nip`}
                    label="NIP penandatangan"
                    placeholder="NIP"
                    value={block.signer_nip ?? ''}
                    onChange={(event) => onChange({ signer_nip: event.target.value })}
                    error={errors[`blocks.${index}.signer_nip`]}
                    disabled={disabled}
                    autoComplete="off"
                />
            </div>

            <TextField
                id={`${prefix}-signature-image`}
                label="ID aset gambar tanda tangan (UUID, opsional)"
                placeholder="00000000-0000-4000-8000-000000000000"
                value={block.signature_image_asset_id ?? ''}
                onChange={(event) => onChange({ signature_image_asset_id: event.target.value || null })}
                error={errors[`blocks.${index}.signature_image_asset_id`]}
                disabled={disabled}
                autoComplete="off"
                spellCheck={false}
                className="font-mono"
            />

            {isDual ? (
                <div className="grid gap-4 md:grid-cols-3">
                    <TextField
                        id={`${prefix}-secondary-role-title`}
                        label="Jabatan penandatangan kedua"
                        value={block.secondary_role_title ?? ''}
                        onChange={(event) => onChange({ secondary_role_title: event.target.value })}
                        error={errors[`blocks.${index}.secondary_role_title`]}
                        disabled={disabled}
                        autoComplete="off"
                    />
                    <TextField
                        id={`${prefix}-secondary-signer-name`}
                        label="Nama penandatangan kedua"
                        value={block.secondary_signer_name ?? ''}
                        onChange={(event) => onChange({ secondary_signer_name: event.target.value })}
                        error={errors[`blocks.${index}.secondary_signer_name`]}
                        disabled={disabled}
                        autoComplete="off"
                    />
                    <TextField
                        id={`${prefix}-secondary-signer-nip`}
                        label="NIP penandatangan kedua"
                        value={block.secondary_signer_nip ?? ''}
                        onChange={(event) => onChange({ secondary_signer_nip: event.target.value })}
                        error={errors[`blocks.${index}.secondary_signer_nip`]}
                        disabled={disabled}
                        autoComplete="off"
                    />
                </div>
            ) : null}

            <DocumentCheckbox
                id={`${prefix}-omit-signature-date`}
                label="Sembunyikan tanggal pada tanda tangan"
                checked={Boolean(block.omit_signature_date)}
                onChange={(checked) => onChange({ omit_signature_date: checked })}
                disabled={disabled}
            />
        </div>
    );
}

function ImageFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;
    const align = block.align || 'center';

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${prefix}-library-asset`}
                label="ID aset gambar (UUID, opsional)"
                placeholder="00000000-0000-4000-8000-000000000000"
                value={block.library_asset_id ?? ''}
                onChange={(event) => onChange({ library_asset_id: event.target.value || null })}
                error={errors[`blocks.${index}.library_asset_id`]}
                disabled={disabled}
                autoComplete="off"
                spellCheck={false}
                className="font-mono"
            />

            <div className="grid gap-4 md:grid-cols-2">
                <TextField
                    id={`${prefix}-width-mm`}
                    label="Lebar gambar (mm)"
                    type="number"
                    min={10}
                    max={160}
                    step={1}
                    value={block.width_mm ?? 50}
                    onChange={(event) => onChange({ width_mm: parseNumberInput(event.target.value) })}
                    error={errors[`blocks.${index}.width_mm`]}
                    hint="10–160 mm (default 50)."
                    disabled={disabled}
                    inputMode="numeric"
                />

                <FieldShell id={`${prefix}-align`} label="Perataan" error={errors[`blocks.${index}.align`]}>
                    <select
                        id={`${prefix}-align`}
                        value={align}
                        onChange={(event) => onChange({ align: event.target.value })}
                        aria-invalid={errors[`blocks.${index}.align`] ? true : undefined}
                        aria-describedby={errors[`blocks.${index}.align`] ? `${prefix}-align-error` : undefined}
                        className={documentSelectClasses}
                        disabled={disabled}
                    >
                        {DOCUMENT_IMAGE_ALIGNS.map((option) => (
                            <option key={option} value={option}>
                                {option === 'center'
                                    ? 'Tengah (center)'
                                    : option === 'left'
                                      ? 'Kiri (left)'
                                      : 'Kanan (right)'}
                            </option>
                        ))}
                    </select>
                </FieldShell>
            </div>

            <TextField
                id={`${prefix}-caption`}
                label="Keterangan (caption)"
                placeholder="Keterangan gambar (opsional)"
                value={block.caption ?? ''}
                onChange={(event) => onChange({ caption: event.target.value })}
                error={errors[`blocks.${index}.caption`]}
                disabled={disabled}
                autoComplete="off"
            />
        </div>
    );
}

function TembusanFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;
    const [itemsText, setItemsText] = useState(() => (block.items ?? []).join('\n'));
    const items = block.items ?? [];

    function handleItemsChange(raw: string) {
        setItemsText(raw);
        onChange({
            items: raw
                .split(/\r?\n/)
                .map((item) => item.trim())
                .filter((item) => item !== ''),
        });
    }

    return (
        <div className="flex flex-col gap-1.5">
            <TextareaField
                id={`${prefix}-items`}
                label="Daftar tembusan"
                placeholder={'1. Bagian Akademik\n2. Arsip'}
                rows={4}
                value={itemsText}
                onChange={(event) => handleItemsChange(event.target.value)}
                error={errors[`blocks.${index}.items`]}
                hint={`Satu item per baris, maksimal ${MAX_DOCUMENT_TEMBUSAN_ITEMS} item.`}
                disabled={disabled}
            />
            <span className="text-[11px] text-muted">
                {items.length} / {MAX_DOCUMENT_TEMBUSAN_ITEMS} item
            </span>
        </div>
    );
}

function SpacerFields({ block, index, errors, disabled, onChange }: BlockFieldsProps) {
    const prefix = `doc-block-${index}`;

    return (
        <TextField
            id={`${prefix}-size-mm`}
            label="Ukuran spasi (mm)"
            type="number"
            min={2}
            max={60}
            step={1}
            value={block.size_mm ?? 8}
            onChange={(event) => onChange({ size_mm: parseNumberInput(event.target.value) })}
            error={errors[`blocks.${index}.size_mm`]}
            hint="2–60 mm (default 8)."
            disabled={disabled}
            inputMode="numeric"
        />
    );
}

interface DocumentBlockCardProps {
    block: DocumentBlock;
    index: number;
    total: number;
    errors: Record<string, string | undefined>;
    disabled: boolean;
    onChange: (block: DocumentBlock) => void;
    onRemove: () => void;
    onMoveUp: () => void;
    onMoveDown: () => void;
    onDuplicate: () => void;
}

export default function DocumentBlockCard({
    block,
    index,
    total,
    errors,
    disabled,
    onChange,
    onRemove,
    onMoveUp,
    onMoveDown,
    onDuplicate,
}: DocumentBlockCardProps) {
    const typeLabel = documentBlockTypeLabel(block.type);
    const prefix = `doc-block-${index}`;

    function update(patch: Partial<DocumentBlock>) {
        onChange({ ...block, ...patch });
    }

    const fieldProps: BlockFieldsProps = {
        block,
        index,
        errors,
        disabled,
        onChange: update,
    };

    return (
        <article className="flex flex-col gap-4 rounded-2xl border border-black/5 bg-black/[0.02] p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                    <Badge tone="neutral">Block #{index + 1}</Badge>
                    <Badge tone="info">{typeLabel}</Badge>
                    <code className="rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink/75">
                        {block.id || '—'}
                    </code>
                </div>

                {!disabled ? (
                    <div className="flex flex-wrap items-center gap-1.5">
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            onClick={onMoveUp}
                            disabled={index === 0}
                            aria-label="Pindahkan block ke atas"
                        >
                            Naik
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            onClick={onMoveDown}
                            disabled={index === total - 1}
                            aria-label="Pindahkan block ke bawah"
                        >
                            Turun
                        </Button>
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={onDuplicate}
                            aria-label="Duplikat block"
                        >
                            Duplikat
                        </Button>
                        <Button type="button" variant="danger" size="sm" onClick={onRemove}>
                            Hapus
                        </Button>
                    </div>
                ) : null}
            </div>

            {errors[`blocks.${index}`] ? (
                <p role="alert" className="text-xs text-rose-700">
                    {errors[`blocks.${index}`]}
                </p>
            ) : null}

            {block.type === 'title_number' ? <TitleNumberFields {...fieldProps} /> : null}
            {block.type === 'letter_meta' ? <LetterMetaFields {...fieldProps} /> : null}
            {block.type === 'paragraph' ? <ParagraphFields {...fieldProps} /> : null}
            {block.type === 'grid_table' ? <GridTableFields {...fieldProps} /> : null}
            {block.type === 'field_table' ? <FieldTableFields {...fieldProps} /> : null}
            {block.type === 'signature' ? <SignatureFields {...fieldProps} /> : null}
            {block.type === 'image' ? <ImageFields {...fieldProps} /> : null}
            {block.type === 'tembusan' ? <TembusanFields {...fieldProps} /> : null}
            {block.type === 'spacer' ? <SpacerFields {...fieldProps} /> : null}

            <div className="rounded-2xl border border-black/5 bg-white p-3.5">
                <DocumentConditionEditor
                    idPrefix={`${prefix}-condition`}
                    label="Kondisi tampil (opsional)"
                    hint="Field ID kosong berarti block selalu tampil."
                    value={block.condition ?? null}
                    errors={{
                        operator: errors[`blocks.${index}.condition.operator`],
                        value: errors[`blocks.${index}.condition.value`],
                    }}
                    disabled={disabled}
                    onChange={(next) => update({ condition: next })}
                />
            </div>

            <DocumentCheckbox
                id={`${prefix}-start-new-page`}
                label="Mulai halaman baru"
                description="Paksa block ini dimulai pada halaman baru."
                checked={Boolean(block.start_new_page)}
                onChange={(checked) => update({ start_new_page: checked })}
                disabled={disabled}
            />
        </article>
    );
}

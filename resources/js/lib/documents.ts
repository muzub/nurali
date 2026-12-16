import type {
    DocumentBlock,
    DocumentSettings,
    DocumentTemplate,
    FieldCondition,
    FieldRow,
    Letterhead,
    MarginsMm,
    SignatoryPreset,
} from '../types/documents';

export const DOCUMENT_PAGE_SIZES = ['A4', 'F4'] as const;
export const DOCUMENT_FONT_FAMILIES = ['Times New Roman', 'Arial'] as const;
export const DOCUMENT_FONT_SIZES = [11, 12] as const;
export const DOCUMENT_DATE_LOCALES = ['en', 'id'] as const;
export const DOCUMENT_LAYOUTS = ['left', 'center', 'dual', 'none', 'header', 'banner'] as const;
export const DOCUMENT_LOGO_SIZES = ['md', 'sm', 'lg'] as const;
export const DOCUMENT_BORDER_STYLES = ['double', 'single', 'none'] as const;
export const DOCUMENT_LETTERHEAD_SOURCES = ['workspace', 'custom'] as const;
export const DOCUMENT_PURPOSES = ['', 'supporting', 'reference'] as const;
export const DOCUMENT_CONDITION_OPERATORS = ['equals', 'not_equals', 'contains', 'is_empty', 'is_not_empty'] as const;
export const DOCUMENT_PARAGRAPH_ALIGNS = ['justify', 'left', 'right', 'center'] as const;
export const DOCUMENT_SIGNATURE_LAYOUTS = ['right', 'left', 'dual'] as const;
export const DOCUMENT_IMAGE_ALIGNS = ['center', 'left', 'right'] as const;

export const MAX_DOCUMENT_SIGNATORIES = 20;
export const MAX_DOCUMENT_BLOCKS = 60;
export const MAX_DOCUMENT_REQUIRED_FIELDS = 60;
export const MAX_DOCUMENT_FIELD_ROWS = 50;
export const MAX_DOCUMENT_TEMBUSAN_ITEMS = 30;
export const MAX_GRID_TABLE_ROWS = 100;
export const MAX_GRID_TABLE_CELL_BYTES = 500;
export const MAX_DOCUMENT_CONDITION_VALUE_BYTES = 500;
export const MAX_DOCUMENT_NAME_BYTES = 200;
export const MAX_DOCUMENT_CITY_BYTES = 100;
export const MAX_DOCUMENT_PATTERN_BYTES = 120;
export const MAX_DOCUMENT_FOOTER_BYTES = 200;

export const FEB_UI_PRESET = 'feb-ui';
export const FEB_UI_BANNER_DEFAULTS = { width: 188.65, height: 22.05, top: 4 } as const;

export const DOCUMENT_TEMPLATE_CONFLICT_MESSAGE = 'Template berubah di tempat lain. Muat ulang halaman.';
export const DOCUMENT_SETTINGS_CONFLICT_MESSAGE = 'Pengaturan dokumen berubah di tempat lain. Muat ulang halaman.';

export interface DocumentBlockTypeOption {
    value: string;
    label: string;
}

export const DOCUMENT_BLOCK_TYPES: readonly DocumentBlockTypeOption[] = [
    { value: 'title_number', label: 'Judul & Nomor' },
    { value: 'letter_meta', label: 'Metadata Surat' },
    { value: 'paragraph', label: 'Paragraf' },
    { value: 'grid_table', label: 'Tabel Grid' },
    { value: 'field_table', label: 'Tabel Field' },
    { value: 'signature', label: 'Tanda Tangan' },
    { value: 'image', label: 'Gambar' },
    { value: 'tembusan', label: 'Tembusan' },
    { value: 'spacer', label: 'Spasi' },
];

const DOCUMENT_BLOCK_TYPE_VALUES: ReadonlySet<string> = new Set(DOCUMENT_BLOCK_TYPES.map((option) => option.value));
const DOCUMENT_BLOCK_TYPE_LABELS: Record<string, string> = Object.fromEntries(
    DOCUMENT_BLOCK_TYPES.map((option) => [option.value, option.label]),
);

export const DOCUMENT_CONDITION_OPERATOR_LABELS: Record<string, string> = {
    equals: 'Sama dengan (=)',
    not_equals: 'Tidak sama dengan (≠)',
    contains: 'Mengandung',
    is_empty: 'Kosong',
    is_not_empty: 'Tidak kosong',
};

export function documentBlockTypeLabel(type: string): string {
    return DOCUMENT_BLOCK_TYPE_LABELS[type] ?? type;
}

export function documentPurposeLabel(purpose: string): string {
    if (purpose === 'supporting') {
        return 'Supporting';
    }

    if (purpose === 'reference') {
        return 'Reference';
    }

    return 'Dokumen biasa';
}

const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const ROMAN_MONTHS = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI', 'XII'];

function isOneOf<T extends string>(list: readonly T[], value: string | null | undefined): value is T {
    return typeof value === 'string' && (list as readonly string[]).includes(value);
}

export function utf8ByteLength(value: string): number {
    return new TextEncoder().encode(value).length;
}

export function isUuid(value: string): boolean {
    return UUID_PATTERN.test(value.trim());
}

export function trimmedOrNull(value: string | null | undefined): string | null {
    if (typeof value !== 'string') {
        return null;
    }

    const trimmed = value.trim();

    return trimmed === '' ? null : trimmed;
}

export function parseNumberInput(raw: string): number {
    if (raw.trim() === '') {
        return 0;
    }

    const parsed = Number(raw);

    return Number.isNaN(parsed) ? 0 : parsed;
}

export function parseOptionalNumberInput(raw: string): number | null {
    if (raw.trim() === '') {
        return null;
    }

    const parsed = Number(raw);

    return Number.isNaN(parsed) ? null : parsed;
}

export function defaultLetterhead(): Letterhead {
    return {
        preset: null,
        banner_width_mm: null,
        banner_height_mm: null,
        banner_top_mm: null,
        first_page_only: false,
        layout: 'left',
        logo_size: 'md',
        logo_left_asset_id: null,
        logo_right_asset_id: null,
        line1: '',
        line2: '',
        line3: '',
        border_style: 'double',
    };
}

export function defaultMargins(): MarginsMm {
    return { top: 20, right: 20, bottom: 20, left: 25 };
}

function normalizeOptionalNumber(value: unknown): number | null {
    if (typeof value === 'number' && Number.isFinite(value)) {
        return value;
    }

    if (typeof value === 'string' && value.trim() !== '') {
        const parsed = Number(value);

        return Number.isNaN(parsed) ? null : parsed;
    }

    return null;
}

export function cloneLetterhead(letterhead?: Partial<Letterhead> | null): Letterhead {
    const base = defaultLetterhead();

    if (!letterhead) {
        return base;
    }

    return {
        preset: trimmedOrNull(letterhead.preset),
        banner_width_mm: normalizeOptionalNumber(letterhead.banner_width_mm),
        banner_height_mm: normalizeOptionalNumber(letterhead.banner_height_mm),
        banner_top_mm: normalizeOptionalNumber(letterhead.banner_top_mm),
        first_page_only: Boolean(letterhead.first_page_only),
        layout: letterhead.layout || base.layout,
        logo_size: letterhead.logo_size || base.logo_size,
        logo_left_asset_id: trimmedOrNull(letterhead.logo_left_asset_id),
        logo_right_asset_id: trimmedOrNull(letterhead.logo_right_asset_id),
        line1: letterhead.line1 ?? '',
        line2: letterhead.line2 ?? '',
        line3: letterhead.line3 ?? '',
        border_style: letterhead.border_style || base.border_style,
    };
}

export function defaultDocumentSettings(): DocumentSettings {
    return {
        revision: 0,
        default_city: 'Jakarta',
        default_number_pattern: '{seq}/DOC/{year}',
        default_date_locale: 'en',
        footer_template: '{{workspace_name}} · Receipt {{receipt_number}}',
        default_page_size: 'A4',
        default_font_family: 'Times New Roman',
        default_font_size_pt: 12,
        default_margins_mm: defaultMargins(),
        default_letterhead: defaultLetterhead(),
        default_signatories: [],
        require_approved_before_issue: false,
        require_letter_number: true,
        allow_print_export: true,
        allow_docx_export: true,
        allow_docx_preview_when_disabled: false,
    };
}

export function newBlockId(prefix: string): string {
    const cleaned = prefix.trim().replace(/-+$/g, '') || 'id';
    const bytes = new Uint8Array(4);

    if (typeof globalThis.crypto !== 'undefined' && typeof globalThis.crypto.getRandomValues === 'function') {
        globalThis.crypto.getRandomValues(bytes);
    } else {
        for (let index = 0; index < bytes.length; index += 1) {
            bytes[index] = Math.floor(Math.random() * 256);
        }
    }

    const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');

    return `${cleaned}-${hex}`;
}

export interface ConditionInputLike {
    field_id?: string | null;
    operator?: string | null;
    value?: string | null;
}

export function emptyCondition(): FieldCondition {
    return { field_id: '', operator: 'equals', value: '' };
}

export function cloneCondition(condition: FieldCondition | null | undefined): FieldCondition | null {
    if (!condition || (condition.field_id ?? '').trim() === '') {
        return null;
    }

    return {
        field_id: (condition.field_id ?? '').trim(),
        operator: (condition.operator ?? '').trim() || 'equals',
        value: condition.value ?? '',
    };
}

export function parseConditionInput(input: ConditionInputLike | null | undefined): FieldCondition | null {
    if (!input) {
        return null;
    }

    const fieldId = (input.field_id ?? '').trim();

    if (fieldId === '') {
        return null;
    }

    const rawOperator = (input.operator ?? '').trim();
    const operator = rawOperator === '' ? 'equals' : rawOperator;
    const value = operator === 'is_empty' || operator === 'is_not_empty' ? '' : (input.value ?? '').trim();

    return {
        field_id: fieldId,
        operator,
        value,
    };
}

export function isConditionOperator(value: string | null | undefined): boolean {
    return isOneOf(DOCUMENT_CONDITION_OPERATORS, value);
}

export function conditionIsComplete(condition: FieldCondition | null | undefined): condition is FieldCondition {
    if (!condition) {
        return false;
    }

    if (condition.field_id.trim() === '') {
        return false;
    }

    return isConditionOperator(condition.operator.trim());
}

export function parseGridCells(raw: string): string[][] {
    return raw
        .replace(/\r\n?/g, '\n')
        .split('\n')
        .filter((line) => line.trim() !== '' || line.includes('\t'))
        .map((line) => line.split('\t'));
}

export function serializeGridCells(cells: string[][] | null | undefined): string {
    if (!Array.isArray(cells) || cells.length === 0) {
        return '';
    }

    return cells.map((row) => (Array.isArray(row) ? row.join('\t') : '')).join('\n');
}

function extractAnswerStrings(raw: unknown): string[] {
    if (raw === null || raw === undefined) {
        return [];
    }

    if (typeof raw === 'string') {
        const trimmed = raw.trim();

        return trimmed === '' ? [] : [trimmed];
    }

    if (typeof raw === 'number') {
        return [String(raw)];
    }

    if (typeof raw === 'boolean') {
        return [raw ? 'true' : 'false'];
    }

    if (Array.isArray(raw)) {
        return raw.flatMap((item) => extractAnswerStrings(item));
    }

    if (typeof raw === 'object') {
        const record = raw as Record<string, unknown>;

        if (typeof record.original_name === 'string') {
            return extractAnswerStrings(record.original_name);
        }

        if (typeof record.name === 'string') {
            return extractAnswerStrings(record.name);
        }

        if (typeof record.value === 'string') {
            return extractAnswerStrings(record.value);
        }
    }

    return [];
}

function evaluateEquals(items: string[], target: string): boolean {
    if (items.some((item) => item.toLowerCase() === target)) {
        return true;
    }

    return items.length === 0 && target === '';
}

export function evaluateDocumentCondition(
    condition: FieldCondition | null | undefined,
    answers: Record<string, unknown>,
): boolean {
    if (!condition) {
        return true;
    }

    const fieldId = condition.field_id.trim();

    if (fieldId === '') {
        return true;
    }

    const items = extractAnswerStrings(answers[fieldId]);
    const operator = condition.operator.trim();
    const target = condition.value.trim().toLowerCase();

    if (operator === 'is_empty') {
        return items.length === 0 || items.join(' ').trim() === '';
    }

    if (operator === 'is_not_empty') {
        return !(items.length === 0 || items.join(' ').trim() === '');
    }

    if (operator === 'equals') {
        return evaluateEquals(items, target);
    }

    if (operator === 'not_equals') {
        return !evaluateEquals(items, target);
    }

    if (operator === 'contains') {
        if (target === '') {
            return false;
        }

        return items.some((item) => item.toLowerCase().includes(target));
    }

    return false;
}

export function formatNumberPattern(pattern: string, seq: number, year: number, month: number, receipt = ''): string {
    const source = pattern.trim() || '{seq}/DOC/{year}';
    const safeSeq = Math.max(1, Math.trunc(Number.isFinite(seq) ? seq : 1));
    const safeMonth = Math.min(12, Math.max(1, Math.trunc(Number.isFinite(month) ? month : 1)));
    const safeYear = Math.trunc(Number.isFinite(year) ? year : new Date().getFullYear());
    const roman = ROMAN_MONTHS[safeMonth - 1] ?? 'I';

    return source
        .replace(/\{seq\}/g, String(safeSeq).padStart(3, '0'))
        .replace(/\{receipt\}/g, receipt.trim())
        .replace(/\{year\}/g, String(safeYear).padStart(4, '0'))
        .replace(/\{month\}/g, String(safeMonth).padStart(2, '0'))
        .replace(/\{roman_month\}/g, roman);
}

export type DocumentSettingsFormValues = {
    default_city: string;
    default_number_pattern: string;
    default_date_locale: string;
    footer_template: string;
    default_page_size: string;
    default_font_family: string;
    default_font_size_pt: number;
    default_margins_mm: MarginsMm;
    default_letterhead: Letterhead;
    default_signatories: SignatoryPreset[];
    require_approved_before_issue: boolean;
    require_letter_number: boolean;
    allow_print_export: boolean;
    allow_docx_export: boolean;
    allow_docx_preview_when_disabled: boolean;
};

export function cloneMargins(margins?: Partial<MarginsMm> | null): MarginsMm {
    const base = defaultMargins();

    if (!margins) {
        return base;
    }

    return {
        top: normalizeOptionalNumber(margins.top) ?? base.top,
        right: normalizeOptionalNumber(margins.right) ?? base.right,
        bottom: normalizeOptionalNumber(margins.bottom) ?? base.bottom,
        left: normalizeOptionalNumber(margins.left) ?? base.left,
    };
}

export function createSignatoryPreset(): SignatoryPreset {
    return {
        id: newBlockId('sig'),
        label: '',
        role_title: '',
        signer_name: '',
        signer_nip: '',
        signature_image_asset_id: '',
        is_default: false,
    };
}

function cloneSignatory(signatory: SignatoryPreset): SignatoryPreset {
    return {
        id: signatory.id ?? '',
        label: signatory.label ?? '',
        role_title: signatory.role_title ?? '',
        signer_name: signatory.signer_name ?? '',
        signer_nip: signatory.signer_nip ?? '',
        signature_image_asset_id: signatory.signature_image_asset_id ?? '',
        is_default: Boolean(signatory.is_default),
    };
}

export function settingsToFormValues(settings: DocumentSettings): DocumentSettingsFormValues {
    return {
        default_city: settings.default_city ?? '',
        default_number_pattern: settings.default_number_pattern ?? '',
        default_date_locale: settings.default_date_locale || 'en',
        footer_template: settings.footer_template ?? '',
        default_page_size: settings.default_page_size || 'A4',
        default_font_family: settings.default_font_family || 'Times New Roman',
        default_font_size_pt: normalizeOptionalNumber(settings.default_font_size_pt) ?? 12,
        default_margins_mm: cloneMargins(settings.default_margins_mm),
        default_letterhead: cloneLetterhead(settings.default_letterhead),
        default_signatories: Array.isArray(settings.default_signatories)
            ? settings.default_signatories.map(cloneSignatory)
            : [],
        require_approved_before_issue: Boolean(settings.require_approved_before_issue),
        require_letter_number: Boolean(settings.require_letter_number),
        allow_print_export: Boolean(settings.allow_print_export),
        allow_docx_export: Boolean(settings.allow_docx_export),
        allow_docx_preview_when_disabled: Boolean(settings.allow_docx_preview_when_disabled),
    };
}

export function settingsFormValuesEqual(a: DocumentSettingsFormValues, b: DocumentSettingsFormValues): boolean {
    return JSON.stringify(a) === JSON.stringify(b);
}

function validateMargins(margins: MarginsMm, prefix: string, errors: Record<string, string>): void {
    const sides: Array<{ key: keyof MarginsMm; label: string }> = [
        { key: 'top', label: 'Margin atas' },
        { key: 'right', label: 'Margin kanan' },
        { key: 'bottom', label: 'Margin bawah' },
        { key: 'left', label: 'Margin kiri' },
    ];
    const values = sides.map((side) => margins[side.key]);
    const allFinite = values.every((value) => typeof value === 'number' && Number.isFinite(value));

    if (!allFinite) {
        for (const side of sides) {
            if (typeof margins[side.key] !== 'number' || !Number.isFinite(margins[side.key])) {
                errors[`${prefix}.${side.key}`] = `${side.label} harus berupa angka.`;
            }
        }

        return;
    }

    if (values.every((value) => value === 0)) {
        return;
    }

    for (const side of sides) {
        const value = margins[side.key];

        if (value < 5 || value > 60) {
            errors[`${prefix}.${side.key}`] = `${side.label} harus 5–60 mm (atau semua 0 untuk default).`;
        }
    }
}

function validateLetterhead(letterhead: Letterhead, prefix: string, errors: Record<string, string>): void {
    const key = (field: string) => `${prefix}.${field}`;

    if (!isOneOf(DOCUMENT_LAYOUTS, letterhead.layout)) {
        errors[key('layout')] = 'Layout letterhead tidak valid.';
    }

    if (!isOneOf(DOCUMENT_LOGO_SIZES, letterhead.logo_size)) {
        errors[key('logo_size')] = 'Ukuran logo harus md, sm, atau lg.';
    }

    if (!isOneOf(DOCUMENT_BORDER_STYLES, letterhead.border_style)) {
        errors[key('border_style')] = 'Gaya garis harus double, single, atau none.';
    }

    const leftAssetId = (letterhead.logo_left_asset_id ?? '').trim();
    const rightAssetId = (letterhead.logo_right_asset_id ?? '').trim();

    if (leftAssetId !== '' && !isUuid(leftAssetId)) {
        errors[key('logo_left_asset_id')] = 'ID aset logo kiri harus berupa UUID yang valid.';
    }

    if (rightAssetId !== '' && !isUuid(rightAssetId)) {
        errors[key('logo_right_asset_id')] = 'ID aset logo kanan harus berupa UUID yang valid.';
    }

    if (letterhead.layout !== 'banner') {
        return;
    }

    const preset = (letterhead.preset ?? '').trim();

    if (preset !== '' && preset !== FEB_UI_PRESET) {
        errors[key('preset')] = 'Preset banner hanya mendukung "feb-ui".';
    }

    if (preset !== FEB_UI_PRESET && leftAssetId === '') {
        errors[key('logo_left_asset_id')] = 'Layout banner membutuhkan preset "feb-ui" atau ID aset logo kiri.';
    }

    const width = letterhead.banner_width_mm ?? FEB_UI_BANNER_DEFAULTS.width;
    const height = letterhead.banner_height_mm ?? FEB_UI_BANNER_DEFAULTS.height;
    const top = letterhead.banner_top_mm ?? FEB_UI_BANNER_DEFAULTS.top;
    const widthValid = typeof width === 'number' && Number.isFinite(width) && width > 0 && width <= 210;
    const heightValid = typeof height === 'number' && Number.isFinite(height) && height > 0 && height <= 48;
    const topValid = typeof top === 'number' && Number.isFinite(top) && top >= 0;

    if (!widthValid) {
        errors[key('banner_width_mm')] = 'Lebar banner harus lebih dari 0 dan maksimal 210 mm.';
    }

    if (!heightValid) {
        errors[key('banner_height_mm')] = 'Tinggi banner harus lebih dari 0 dan maksimal 48 mm.';
    }

    if (!topValid) {
        errors[key('banner_top_mm')] = 'Posisi atas banner minimal 0 mm.';
    } else if (heightValid && top + height > 55) {
        errors[key('banner_top_mm')] = 'Posisi atas + tinggi banner maksimal 55 mm.';
    }
}

export function validateDocumentSettingsForm(values: DocumentSettingsFormValues): Record<string, string> {
    const errors: Record<string, string> = {};
    const city = values.default_city.trim();
    const numberPattern = values.default_number_pattern.trim();
    const footer = values.footer_template.trim();

    if (utf8ByteLength(city) > MAX_DOCUMENT_CITY_BYTES) {
        errors.default_city = `Kota default maksimal ${MAX_DOCUMENT_CITY_BYTES} byte.`;
    }

    if (utf8ByteLength(numberPattern) > MAX_DOCUMENT_PATTERN_BYTES) {
        errors.default_number_pattern = `Pola nomor maksimal ${MAX_DOCUMENT_PATTERN_BYTES} byte.`;
    }

    if (!isOneOf(DOCUMENT_DATE_LOCALES, values.default_date_locale)) {
        errors.default_date_locale = 'Locale tanggal harus en atau id.';
    }

    if (utf8ByteLength(footer) > MAX_DOCUMENT_FOOTER_BYTES) {
        errors.footer_template = `Footer maksimal ${MAX_DOCUMENT_FOOTER_BYTES} byte.`;
    }

    if (!isOneOf(DOCUMENT_PAGE_SIZES, values.default_page_size)) {
        errors.default_page_size = 'Ukuran kertas harus A4 atau F4.';
    }

    if (!isOneOf(DOCUMENT_FONT_FAMILIES, values.default_font_family)) {
        errors.default_font_family = 'Font harus Times New Roman atau Arial.';
    }

    if (![11, 12].includes(Number(values.default_font_size_pt))) {
        errors.default_font_size_pt = 'Ukuran font harus 11 atau 12 pt.';
    }

    validateMargins(values.default_margins_mm, 'default_margins_mm', errors);
    validateLetterhead(values.default_letterhead, 'default_letterhead', errors);

    const signatories = values.default_signatories ?? [];

    if (signatories.length > MAX_DOCUMENT_SIGNATORIES) {
        errors.default_signatories = `Maksimal ${MAX_DOCUMENT_SIGNATORIES} signatory.`;
    }

    const seenIds = new Set<string>();
    let defaultCount = 0;

    signatories.forEach((signatory, index) => {
        const key = (field: string) => `default_signatories.${index}.${field}`;
        const id = (signatory.id ?? '').trim();
        const label = (signatory.label ?? '').trim();
        const roleTitle = (signatory.role_title ?? '').trim();
        const signerName = (signatory.signer_name ?? '').trim();
        const signerNip = (signatory.signer_nip ?? '').trim();
        const imageId = (signatory.signature_image_asset_id ?? '').trim();

        if (id === '') {
            errors[key('id')] = 'ID signatory wajib diisi.';
        } else if (utf8ByteLength(id) > 64) {
            errors[key('id')] = 'ID signatory maksimal 64 byte.';
        } else if (seenIds.has(id)) {
            errors[key('id')] = 'ID signatory harus unik.';
        } else {
            seenIds.add(id);
        }

        if (roleTitle === '') {
            errors[key('role_title')] = 'Jabatan wajib diisi.';
        } else if (utf8ByteLength(roleTitle) > 120) {
            errors[key('role_title')] = 'Jabatan maksimal 120 byte.';
        }

        if (signerName === '') {
            errors[key('signer_name')] = 'Nama penandatangan wajib diisi.';
        } else if (utf8ByteLength(signerName) > 120) {
            errors[key('signer_name')] = 'Nama penandatangan maksimal 120 byte.';
        }

        if (utf8ByteLength(label) > 120) {
            errors[key('label')] = 'Label maksimal 120 byte.';
        }

        if (utf8ByteLength(signerNip) > 64) {
            errors[key('signer_nip')] = 'NIP maksimal 64 byte.';
        }

        if (imageId !== '' && !isUuid(imageId)) {
            errors[key('signature_image_asset_id')] = 'ID aset gambar tanda tangan harus UUID yang valid.';
        }

        if (signatory.is_default) {
            defaultCount += 1;
        }
    });

    if (defaultCount > 1) {
        errors.default_signatories = 'Maksimal satu signatory default.';
    }

    if (!values.allow_print_export && !values.allow_docx_export) {
        errors.exports = 'Minimal satu format ekspor (Print atau DOCX) harus diizinkan.';
    }

    return errors;
}

function normalizeLetterheadForPayload(letterhead: Letterhead): Letterhead {
    const layout = letterhead.layout || 'left';

    return {
        preset: layout === 'banner' ? trimmedOrNull(letterhead.preset) : null,
        banner_width_mm: normalizeOptionalNumber(letterhead.banner_width_mm),
        banner_height_mm: normalizeOptionalNumber(letterhead.banner_height_mm),
        banner_top_mm: normalizeOptionalNumber(letterhead.banner_top_mm),
        first_page_only: Boolean(letterhead.first_page_only),
        layout,
        logo_size: letterhead.logo_size || 'md',
        logo_left_asset_id: trimmedOrNull(letterhead.logo_left_asset_id),
        logo_right_asset_id: layout === 'banner' ? null : trimmedOrNull(letterhead.logo_right_asset_id),
        line1: (letterhead.line1 ?? '').trim(),
        line2: (letterhead.line2 ?? '').trim(),
        line3: (letterhead.line3 ?? '').trim(),
        border_style: letterhead.border_style || 'double',
    };
}

function normalizeMarginsPayload(margins: MarginsMm): MarginsMm {
    return {
        top: normalizeOptionalNumber(margins.top) ?? 0,
        right: normalizeOptionalNumber(margins.right) ?? 0,
        bottom: normalizeOptionalNumber(margins.bottom) ?? 0,
        left: normalizeOptionalNumber(margins.left) ?? 0,
    };
}

export function buildDocumentSettingsPayload(values: DocumentSettingsFormValues, expectedRevision: number) {
    return {
        expected_revision: expectedRevision,
        default_city: values.default_city.trim(),
        default_number_pattern: values.default_number_pattern.trim(),
        default_date_locale: values.default_date_locale,
        footer_template: values.footer_template.trim(),
        default_page_size: values.default_page_size,
        default_font_family: values.default_font_family,
        default_font_size_pt: Number(values.default_font_size_pt),
        default_margins_mm: normalizeMarginsPayload(values.default_margins_mm),
        default_letterhead: normalizeLetterheadForPayload(values.default_letterhead),
        default_signatories: (values.default_signatories ?? []).map((signatory) => ({
            id: (signatory.id ?? '').trim() || newBlockId('sig'),
            label: (signatory.label ?? '').trim() || (signatory.role_title ?? '').trim(),
            role_title: (signatory.role_title ?? '').trim(),
            signer_name: (signatory.signer_name ?? '').trim(),
            signer_nip: (signatory.signer_nip ?? '').trim(),
            signature_image_asset_id: trimmedOrNull(signatory.signature_image_asset_id),
            is_default: Boolean(signatory.is_default),
        })),
        require_approved_before_issue: Boolean(values.require_approved_before_issue),
        require_letter_number: Boolean(values.require_letter_number),
        allow_print_export: Boolean(values.allow_print_export),
        allow_docx_export: Boolean(values.allow_docx_export),
        allow_docx_preview_when_disabled: Boolean(values.allow_docx_preview_when_disabled),
    };
}

export type DocumentTemplateFormValues = {
    name: string;
    purpose: string;
    is_default: boolean;
    is_active: boolean;
    priority: number;
    match_rule: FieldCondition | null;
    page_size: string;
    font_family: string;
    font_size_pt: number;
    margins_mm: MarginsMm;
    default_number_pattern: string;
    letterhead_source: string;
    letterhead: Letterhead;
    date_locale: string;
    required_fields: string[];
    blocks: DocumentBlock[];
};

export function createFieldRow(): FieldRow {
    return {
        id: newBlockId('row'),
        label: '',
        value_template: '',
        condition: null,
    };
}

function normalizeBlockForForm(block: DocumentBlock): DocumentBlock {
    const copy = cloneBlock(block);
    const type = copy.type || 'paragraph';
    const defaultAlign = type === 'paragraph' ? 'justify' : type === 'image' ? 'center' : '';

    return {
        ...copy,
        id: copy.id ?? '',
        type,
        title: copy.title ?? '',
        number_template: copy.number_template ?? '',
        attachment_label: copy.attachment_label ?? '',
        subject: copy.subject ?? '',
        recipient_block: copy.recipient_block ?? '',
        show_date_right: Boolean(copy.show_date_right),
        body: copy.body ?? '',
        align: copy.align || defaultAlign,
        intro: copy.intro ?? '',
        rows: Array.isArray(copy.rows)
            ? copy.rows.map((row) => ({
                  id: row.id ?? '',
                  label: row.label ?? '',
                  value_template: row.value_template ?? '',
                  condition: cloneCondition(row.condition),
              }))
            : [],
        layout: copy.layout || (type === 'signature' ? 'right' : ''),
        omit_signature_date: Boolean(copy.omit_signature_date),
        city_template: copy.city_template ?? '',
        role_title: copy.role_title ?? '',
        signer_name: copy.signer_name ?? '',
        signer_nip: copy.signer_nip ?? '',
        signature_image_asset_id: copy.signature_image_asset_id ?? '',
        secondary_role_title: copy.secondary_role_title ?? '',
        secondary_signer_name: copy.secondary_signer_name ?? '',
        secondary_signer_nip: copy.secondary_signer_nip ?? '',
        library_asset_id: copy.library_asset_id ?? '',
        caption: copy.caption ?? '',
        width_mm: normalizeOptionalNumber(copy.width_mm) ?? 50,
        items: Array.isArray(copy.items) ? [...copy.items] : [],
        size_mm: normalizeOptionalNumber(copy.size_mm) ?? 8,
        columns: Array.isArray(copy.columns) ? [...copy.columns] : [],
        cells: Array.isArray(copy.cells)
            ? copy.cells.map((row) => (Array.isArray(row) ? row.map((cell) => String(cell ?? '')) : []))
            : [],
        use_verified_rows: Boolean(copy.use_verified_rows),
        start_new_page: Boolean(copy.start_new_page),
        condition: cloneCondition(copy.condition),
    };
}

function cloneBlock(block: DocumentBlock): DocumentBlock {
    const copy: DocumentBlock = { ...block };

    if (block.condition !== undefined) {
        copy.condition = cloneCondition(block.condition);
    }

    if (Array.isArray(block.rows)) {
        copy.rows = block.rows.map((row) => ({ ...row, condition: cloneCondition(row.condition) }));
    }

    if (Array.isArray(block.columns)) {
        copy.columns = [...block.columns];
    }

    if (Array.isArray(block.cells)) {
        copy.cells = block.cells.map((row) => (Array.isArray(row) ? [...row] : []));
    }

    if (Array.isArray(block.items)) {
        copy.items = [...block.items];
    }

    return copy;
}

export function createDocumentBlock(
    type: string,
    options?: { defaultNumberPattern?: string; defaultDateLocale?: string },
): DocumentBlock {
    const block: DocumentBlock = {
        id: newBlockId('blk'),
        type,
        title: '',
        number_template: options?.defaultNumberPattern ?? '',
        attachment_label: '',
        subject: '',
        recipient_block: '',
        show_date_right: false,
        body: '',
        align: type === 'paragraph' ? 'justify' : type === 'image' ? 'center' : '',
        intro: '',
        rows: [],
        layout: type === 'signature' ? 'right' : '',
        omit_signature_date: false,
        city_template: '',
        role_title: '',
        signer_name: '',
        signer_nip: '',
        signature_image_asset_id: '',
        secondary_role_title: '',
        secondary_signer_name: '',
        secondary_signer_nip: '',
        library_asset_id: '',
        caption: '',
        width_mm: 50,
        items: [],
        size_mm: 8,
        columns: [],
        cells: [],
        use_verified_rows: false,
        start_new_page: false,
        condition: null,
    };

    if (type === 'grid_table') {
        block.columns = ['Kolom 1', 'Kolom 2'];
        block.cells = [];
    } else if (type === 'field_table') {
        block.rows = [createFieldRow()];
    }

    return block;
}

export function duplicateDocumentBlock(block: DocumentBlock): DocumentBlock {
    const copy = cloneBlock(block);

    copy.id = newBlockId('blk');

    if (copy.condition) {
        copy.condition = { ...copy.condition };
    }

    if (Array.isArray(copy.rows)) {
        copy.rows = copy.rows.map((row) => ({
            ...row,
            id: newBlockId('row'),
            condition: cloneCondition(row.condition),
        }));
    }

    return copy;
}

export function templateToFormValues(template: DocumentTemplate): DocumentTemplateFormValues {
    return {
        name: template.name ?? '',
        purpose: template.purpose ?? '',
        is_default: Boolean(template.is_default),
        is_active: Boolean(template.is_active),
        priority: normalizeOptionalNumber(template.priority) ?? 0,
        match_rule: cloneCondition(template.match_rule),
        page_size: template.page_size || 'A4',
        font_family: template.font_family || 'Times New Roman',
        font_size_pt: normalizeOptionalNumber(template.font_size_pt) ?? 12,
        margins_mm: cloneMargins(template.margins_mm),
        default_number_pattern: template.default_number_pattern ?? '',
        letterhead_source: template.letterhead_source === 'custom' ? 'custom' : 'workspace',
        letterhead: cloneLetterhead(template.letterhead),
        date_locale: template.date_locale ?? '',
        required_fields: Array.isArray(template.required_fields)
            ? template.required_fields.map((field) => String(field ?? ''))
            : [],
        blocks: Array.isArray(template.blocks) ? template.blocks.map(normalizeBlockForForm) : [],
    };
}

export function createTemplateFormValues(settings: DocumentSettings): DocumentTemplateFormValues {
    return {
        name: '',
        purpose: '',
        is_default: false,
        is_active: true,
        priority: 0,
        match_rule: null,
        page_size: isOneOf(DOCUMENT_PAGE_SIZES, settings.default_page_size) ? settings.default_page_size : 'A4',
        font_family: isOneOf(DOCUMENT_FONT_FAMILIES, settings.default_font_family)
            ? settings.default_font_family
            : 'Times New Roman',
        font_size_pt: [11, 12].includes(Number(settings.default_font_size_pt))
            ? Number(settings.default_font_size_pt)
            : 12,
        margins_mm: cloneMargins(settings.default_margins_mm),
        default_number_pattern: settings.default_number_pattern || '{seq}/DOC/{year}',
        letterhead_source: 'workspace',
        letterhead: cloneLetterhead(settings.default_letterhead),
        date_locale: isOneOf(DOCUMENT_DATE_LOCALES, settings.default_date_locale) ? settings.default_date_locale : '',
        required_fields: [],
        blocks: [],
    };
}

function validateCondition(
    condition: FieldCondition | null | undefined,
    prefix: string,
    errors: Record<string, string>,
): void {
    if (!condition) {
        return;
    }

    const fieldId = (condition.field_id ?? '').trim();

    if (fieldId === '') {
        return;
    }

    const operator = (condition.operator ?? '').trim();

    if (!isConditionOperator(operator)) {
        errors[`${prefix}.operator`] = 'Operator kondisi tidak valid.';
    }

    if (
        operator !== 'is_empty' &&
        operator !== 'is_not_empty' &&
        utf8ByteLength((condition.value ?? '').trim()) > MAX_DOCUMENT_CONDITION_VALUE_BYTES
    ) {
        errors[`${prefix}.value`] = `Nilai kondisi maksimal ${MAX_DOCUMENT_CONDITION_VALUE_BYTES} byte.`;
    }
}

function validateTemplateBlock(block: DocumentBlock, index: number, errors: Record<string, string>): void {
    const prefix = `blocks.${index}`;
    const key = (field: string) => `${prefix}.${field}`;
    const type = block.type ?? '';

    if (!DOCUMENT_BLOCK_TYPE_VALUES.has(type)) {
        errors[prefix] = 'Tipe block tidak dikenal.';
        return;
    }

    validateCondition(block.condition, key('condition'), errors);

    if (type === 'title_number') {
        if (utf8ByteLength((block.number_template ?? '').trim()) > MAX_DOCUMENT_PATTERN_BYTES) {
            errors[key('number_template')] = `Pola nomor maksimal ${MAX_DOCUMENT_PATTERN_BYTES} byte.`;
        }

        return;
    }

    if (type === 'letter_meta') {
        return;
    }

    if (type === 'paragraph') {
        const align = block.align || 'justify';

        if (!isOneOf(DOCUMENT_PARAGRAPH_ALIGNS, align)) {
            errors[key('align')] = 'Perataan paragraf harus justify, left, right, atau center.';
        }

        return;
    }

    if (type === 'grid_table') {
        const columns = Array.isArray(block.columns) ? block.columns.map((column) => String(column ?? '').trim()) : [];
        const columnsValid = columns.length >= 2 && columns.length <= 6;

        if (!columnsValid) {
            errors[key('columns')] = 'Tabel grid membutuhkan 2–6 kolom.';
        } else if (columns.some((column) => column === '')) {
            errors[key('columns')] = 'Nama kolom tabel grid tidak boleh kosong.';
        }

        const cells = Array.isArray(block.cells) ? block.cells : [];
        let cellsError: string | null = null;

        if (cells.length > MAX_GRID_TABLE_ROWS) {
            cellsError = `Tabel grid maksimal ${MAX_GRID_TABLE_ROWS} baris.`;
        }

        for (let rowIndex = 0; rowIndex < cells.length && cellsError === null; rowIndex += 1) {
            const row = cells[rowIndex];

            if (!Array.isArray(row)) {
                cellsError = `Baris ${rowIndex + 1} tabel grid tidak valid.`;
                break;
            }

            if (columnsValid && row.length !== columns.length) {
                cellsError = `Baris ${rowIndex + 1} harus memiliki ${columns.length} sel (saat ini ${row.length}). Pisahkan sel dengan Tab.`;
                break;
            }

            if (row.some((cell) => utf8ByteLength(String(cell ?? '')) > MAX_GRID_TABLE_CELL_BYTES)) {
                cellsError = `Sel pada baris ${rowIndex + 1} maksimal ${MAX_GRID_TABLE_CELL_BYTES} byte.`;
                break;
            }
        }

        if (cellsError) {
            errors[key('cells')] = cellsError;
        }

        return;
    }

    if (type === 'field_table') {
        const rows = Array.isArray(block.rows) ? block.rows : [];

        if (rows.length > MAX_DOCUMENT_FIELD_ROWS) {
            errors[key('rows')] = `Tabel field maksimal ${MAX_DOCUMENT_FIELD_ROWS} baris.`;
        }

        rows.forEach((row, rowIndex) => {
            const rowPrefix = `${prefix}.rows.${rowIndex}`;

            if ((row.label ?? '').trim() === '') {
                errors[`${rowPrefix}.label`] = 'Label baris wajib diisi.';
            }

            validateCondition(row.condition, `${rowPrefix}.condition`, errors);
        });

        return;
    }

    if (type === 'signature') {
        const layout = block.layout || 'right';

        if (!isOneOf(DOCUMENT_SIGNATURE_LAYOUTS, layout)) {
            errors[key('layout')] = 'Layout tanda tangan harus right, left, atau dual.';
        }

        const imageId = (block.signature_image_asset_id ?? '').trim();

        if (imageId !== '' && !isUuid(imageId)) {
            errors[key('signature_image_asset_id')] = 'ID aset gambar tanda tangan harus UUID yang valid.';
        }

        return;
    }

    if (type === 'image') {
        const width = block.width_mm;

        if (width !== null && width !== undefined) {
            if (typeof width !== 'number' || !Number.isFinite(width) || width < 10 || width > 160) {
                errors[key('width_mm')] = 'Lebar gambar harus 10–160 mm (default 50).';
            }
        }

        const align = block.align || 'center';

        if (!isOneOf(DOCUMENT_IMAGE_ALIGNS, align)) {
            errors[key('align')] = 'Perataan gambar harus center, left, atau right.';
        }

        const assetId = (block.library_asset_id ?? '').trim();

        if (assetId !== '' && !isUuid(assetId)) {
            errors[key('library_asset_id')] = 'ID aset gambar harus UUID yang valid.';
        }

        return;
    }

    if (type === 'tembusan') {
        const items = Array.isArray(block.items) ? block.items : [];

        if (items.length > MAX_DOCUMENT_TEMBUSAN_ITEMS) {
            errors[key('items')] = `Tembusan maksimal ${MAX_DOCUMENT_TEMBUSAN_ITEMS} item.`;
        }

        return;
    }

    if (type === 'spacer') {
        const size = block.size_mm;

        if (size !== null && size !== undefined) {
            if (typeof size !== 'number' || !Number.isFinite(size) || size < 2 || size > 60) {
                errors[key('size_mm')] = 'Ukuran spasi harus 2–60 mm (default 8).';
            }
        }
    }
}

export function validateDocumentTemplateForm(values: DocumentTemplateFormValues): Record<string, string> {
    const errors: Record<string, string> = {};
    const name = values.name.trim();
    const numberPattern = values.default_number_pattern.trim();

    if (name === '') {
        errors.name = 'Nama template wajib diisi.';
    } else if (utf8ByteLength(name) > MAX_DOCUMENT_NAME_BYTES) {
        errors.name = `Nama template maksimal ${MAX_DOCUMENT_NAME_BYTES} byte.`;
    }

    if (!isOneOf(DOCUMENT_PURPOSES, values.purpose)) {
        errors.purpose = 'Purpose harus kosong, supporting, atau reference.';
    }

    const priority = Number(values.priority);

    if (!Number.isFinite(priority) || !Number.isInteger(priority) || priority < 0 || priority > 10000) {
        errors.priority = 'Prioritas harus bilangan bulat 0–10000 (0 = otomatis).';
    }

    if (!isOneOf(DOCUMENT_PAGE_SIZES, values.page_size)) {
        errors.page_size = 'Ukuran kertas harus A4 atau F4.';
    }

    if (!isOneOf(DOCUMENT_FONT_FAMILIES, values.font_family)) {
        errors.font_family = 'Font harus Times New Roman atau Arial.';
    }

    if (![11, 12].includes(Number(values.font_size_pt))) {
        errors.font_size_pt = 'Ukuran font harus 11 atau 12 pt.';
    }

    validateMargins(values.margins_mm, 'margins_mm', errors);

    if (utf8ByteLength(numberPattern) > MAX_DOCUMENT_PATTERN_BYTES) {
        errors.default_number_pattern = `Pola nomor maksimal ${MAX_DOCUMENT_PATTERN_BYTES} byte.`;
    }

    if (values.date_locale !== '' && !isOneOf(DOCUMENT_DATE_LOCALES, values.date_locale)) {
        errors.date_locale = 'Locale tanggal harus kosong, en, atau id.';
    }

    if (!isOneOf(DOCUMENT_LETTERHEAD_SOURCES, values.letterhead_source)) {
        errors.letterhead_source = 'Sumber letterhead harus workspace atau custom.';
    } else if (values.letterhead_source === 'custom') {
        validateLetterhead(values.letterhead, 'letterhead', errors);
    }

    validateCondition(values.match_rule, 'match_rule', errors);

    const requiredFields = Array.isArray(values.required_fields) ? values.required_fields : [];

    if (requiredFields.length > MAX_DOCUMENT_REQUIRED_FIELDS) {
        errors.required_fields = `Maksimal ${MAX_DOCUMENT_REQUIRED_FIELDS} required field.`;
    }

    const blocks = Array.isArray(values.blocks) ? values.blocks : [];

    if (blocks.length > MAX_DOCUMENT_BLOCKS) {
        errors.blocks = `Maksimal ${MAX_DOCUMENT_BLOCKS} block.`;
    }

    blocks.forEach((block, index) => validateTemplateBlock(block, index, errors));

    return errors;
}

function buildBlockPayload(block: DocumentBlock): Record<string, unknown> {
    const common: Record<string, unknown> = {
        id: (block.id ?? '').trim() || newBlockId('blk'),
        type: block.type,
        condition: parseConditionInput(block.condition),
        start_new_page: Boolean(block.start_new_page),
    };

    if (block.type === 'title_number') {
        return {
            ...common,
            title: trimmedOrNull(block.title),
            number_template: trimmedOrNull(block.number_template),
            attachment_label: trimmedOrNull(block.attachment_label),
        };
    }

    if (block.type === 'letter_meta') {
        return {
            ...common,
            subject: trimmedOrNull(block.subject),
            recipient_block: trimmedOrNull(block.recipient_block),
            show_date_right: Boolean(block.show_date_right),
        };
    }

    if (block.type === 'paragraph') {
        return {
            ...common,
            body: trimmedOrNull(block.body),
            align: block.align || 'justify',
        };
    }

    if (block.type === 'grid_table') {
        return {
            ...common,
            columns: (Array.isArray(block.columns) ? block.columns : []).map((column) => String(column ?? '').trim()),
            cells: (Array.isArray(block.cells) ? block.cells : []).map((row) =>
                Array.isArray(row) ? row.map((cell) => String(cell ?? '')) : [],
            ),
            use_verified_rows: Boolean(block.use_verified_rows),
        };
    }

    if (block.type === 'field_table') {
        return {
            ...common,
            intro: trimmedOrNull(block.intro),
            rows: (Array.isArray(block.rows) ? block.rows : []).map((row) => ({
                id: (row.id ?? '').trim() || newBlockId('row'),
                label: (row.label ?? '').trim(),
                value_template: (row.value_template ?? '').trim(),
                condition: parseConditionInput(row.condition),
            })),
        };
    }

    if (block.type === 'signature') {
        return {
            ...common,
            layout: block.layout || 'right',
            city_template: trimmedOrNull(block.city_template),
            role_title: trimmedOrNull(block.role_title),
            signer_name: trimmedOrNull(block.signer_name),
            signer_nip: trimmedOrNull(block.signer_nip),
            signature_image_asset_id: trimmedOrNull(block.signature_image_asset_id),
            secondary_role_title: trimmedOrNull(block.secondary_role_title),
            secondary_signer_name: trimmedOrNull(block.secondary_signer_name),
            secondary_signer_nip: trimmedOrNull(block.secondary_signer_nip),
            omit_signature_date: Boolean(block.omit_signature_date),
        };
    }

    if (block.type === 'image') {
        return {
            ...common,
            library_asset_id: trimmedOrNull(block.library_asset_id),
            width_mm: typeof block.width_mm === 'number' && Number.isFinite(block.width_mm) ? block.width_mm : 50,
            align: block.align || 'center',
            caption: trimmedOrNull(block.caption),
        };
    }

    if (block.type === 'tembusan') {
        return {
            ...common,
            items: (Array.isArray(block.items) ? block.items : [])
                .map((item) => String(item ?? '').trim())
                .filter((item) => item !== ''),
        };
    }

    if (block.type === 'spacer') {
        return {
            ...common,
            size_mm: typeof block.size_mm === 'number' && Number.isFinite(block.size_mm) ? block.size_mm : 8,
        };
    }

    return common;
}

export function buildDocumentTemplatePayload(
    values: DocumentTemplateFormValues,
    options: { assetId: string; expectedRevision?: number },
) {
    const forcedInactive = values.purpose === 'supporting' || values.purpose === 'reference';
    const priority = Number(values.priority);
    const payload: Record<string, unknown> = {
        asset_id: options.assetId,
        name: values.name.trim(),
        purpose: values.purpose,
        is_default: forcedInactive ? false : Boolean(values.is_default),
        is_active: forcedInactive ? false : Boolean(values.is_active),
        priority: Number.isFinite(priority) ? Math.trunc(priority) : 0,
        match_rule: parseConditionInput(values.match_rule),
        page_size: values.page_size,
        font_family: values.font_family,
        font_size_pt: Number(values.font_size_pt),
        margins_mm: normalizeMarginsPayload(values.margins_mm),
        default_number_pattern: values.default_number_pattern.trim(),
        letterhead_source: values.letterhead_source === 'custom' ? 'custom' : 'workspace',
        letterhead: normalizeLetterheadForPayload(values.letterhead),
        date_locale: values.date_locale,
        required_fields: (Array.isArray(values.required_fields) ? values.required_fields : [])
            .map((field) => String(field ?? '').trim())
            .filter((field) => field !== ''),
        blocks: (Array.isArray(values.blocks) ? values.blocks : []).map(buildBlockPayload),
    };

    if (typeof options.expectedRevision === 'number') {
        payload.expected_revision = options.expectedRevision;
    }

    return payload;
}

function cleanErrorMessage(value: unknown): string | null {
    return typeof value === 'string' && value.trim() !== '' ? value.trim() : null;
}

export function normalizeDocumentErrors(
    raw: Record<string, string | undefined> | null | undefined,
): Record<string, string> {
    const result: Record<string, string> = {};

    if (!raw) {
        return result;
    }

    for (const [rawKey, rawValue] of Object.entries(raw)) {
        const message = cleanErrorMessage(rawValue);
        const key = rawKey.trim();

        if (message && key !== '' && !(key in result)) {
            result[key] = message;
        }
    }

    return result;
}

export function firstDocumentError(errors: Record<string, string | undefined> | null | undefined): string | null {
    if (!errors) {
        return null;
    }

    const general = cleanErrorMessage(errors.general);

    if (general) {
        return general;
    }

    for (const value of Object.values(errors)) {
        const message = cleanErrorMessage(value);

        if (message) {
            return message;
        }
    }

    return null;
}

export function isDocumentRevisionConflict(errors: Record<string, string | undefined> | null | undefined): boolean {
    if (!errors) {
        return false;
    }

    return Object.entries(errors).some(([key, value]) => {
        const loweredKey = key.toLowerCase();
        const text = `${loweredKey} ${typeof value === 'string' ? value : ''}`.toLowerCase();

        return (
            loweredKey === 'expected_revision' ||
            loweredKey === 'revision' ||
            loweredKey.endsWith('.expected_revision') ||
            text.includes('revision_conflict') ||
            text.includes('revision conflict') ||
            text.includes('conflict') ||
            text.includes('konflik') ||
            text.includes('di tempat lain')
        );
    });
}

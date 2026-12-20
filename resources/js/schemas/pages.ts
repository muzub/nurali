import type {
    Choice,
    HtmlFieldInfo,
    PageDetail,
    PageField,
    PageOfficer,
    PageSettings,
    ReviewCriterion,
    SharedReportSettings,
} from '../types/pages';
import { CHECKIN_PIN_PATTERN } from './checkin';

export const MAX_PAGE_FIELDS = 200;
export const MAX_REVIEW_CRITERIA = 12;
const REVIEW_CRITERION_ID_PATTERN = /^[a-z0-9_-]{1,64}$/;
export const MAX_GOOGLE_ALLOWED_DOMAINS = 20;
export const MAX_GOOGLE_ALLOWED_DOMAINS_LENGTH = 1000;

export const PAGE_REVISION_CONFLICT_MESSAGE = 'Halaman berubah di tempat lain. Muat ulang sebelum menyimpan.';

export interface FieldTypeOption {
    value: string;
    label: string;
}

export const PAGE_FIELD_TYPES: readonly FieldTypeOption[] = [
    { value: 'short', label: 'Short text' },
    { value: 'paragraph', label: 'Paragraf' },
    { value: 'lookup', label: 'Lookup data master' },
    { value: 'dropdown', label: 'Dropdown' },
    { value: 'choice', label: 'Pilihan tunggal' },
    { value: 'checkboxes', label: 'Kotak centang' },
    { value: 'date', label: 'Tanggal' },
    { value: 'email', label: 'Email' },
    { value: 'number', label: 'Angka' },
    { value: 'phone', label: 'Telepon' },
    { value: 'rating', label: 'Rating 1–5' },
    { value: 'pin', label: 'PIN' },
    { value: 'heading', label: 'Judul' },
    { value: 'markdown', label: 'Markdown' },
    { value: 'break', label: 'Pemisah' },
    { value: 'terms', label: 'Persetujuan' },
    { value: 'file', label: 'Unggah berkas' },
];

const FIELD_TYPE_LABELS: Record<string, string> = {
    short: 'Short text',
    paragraph: 'Paragraf',
    lookup: 'Lookup data master',
    dropdown: 'Dropdown',
    choice: 'Pilihan tunggal',
    checkboxes: 'Kotak centang',
    date: 'Tanggal',
    email: 'Email',
    number: 'Angka',
    phone: 'Telepon',
    rating: 'Rating 1–5',
    pin: 'PIN',
    heading: 'Judul',
    markdown: 'Markdown',
    break: 'Pemisah',
    terms: 'Persetujuan',
    file: 'Unggah berkas',
};

const OPTION_FIELD_TYPES: ReadonlySet<string> = new Set(['dropdown', 'choice', 'checkboxes']);
const CONTENT_FIELD_TYPES: ReadonlySet<string> = new Set(['heading', 'markdown', 'break']);

export function fieldTypeLabel(type: string): string {
    return FIELD_TYPE_LABELS[type] ?? type;
}

export function isOptionFieldType(type: string): boolean {
    return OPTION_FIELD_TYPES.has(type);
}

export function isContentFieldType(type: string): boolean {
    return CONTENT_FIELD_TYPES.has(type);
}

export function isUniqueFieldCandidate(type: string): boolean {
    return !isContentFieldType(type) && type !== 'terms' && type !== 'file';
}

export function supportsPlaceholder(type: string): boolean {
    return ['short', 'paragraph', 'lookup', 'date', 'email', 'number', 'phone', 'pin'].includes(type);
}

export function supportsDefaultValue(type: string): boolean {
    return !isContentFieldType(type) && type !== 'terms' && type !== 'file';
}

function normalizeIdentifier(value: string): string {
    return value
        .normalize('NFKD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '_')
        .slice(0, 48)
        .replace(/^_+|_+$/g, '');
}

export function slugifyPageSlug(raw: string): string {
    return raw
        .normalize('NFKD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 64)
        .replace(/-+$/g, '');
}

function uniqueIdentifier(base: string, existing: Iterable<string>): string {
    const taken = new Set(existing);
    const normalizedBase = base.slice(0, 48).replace(/_+$/g, '') || 'field';

    if (!taken.has(normalizedBase)) {
        return normalizedBase;
    }

    let suffix = 2;

    while (taken.has(`${normalizedBase}_${suffix}`)) {
        suffix += 1;
    }

    return `${normalizedBase}_${suffix}`;
}

export function uniqueFieldId(label: string, existingIds: Iterable<string>): string {
    const slug = normalizeIdentifier(label) || 'field';

    return uniqueIdentifier(`f_${slug}`, existingIds);
}

export function uniqueOptionId(label: string, existingIds: Iterable<string>): string {
    const slug = normalizeIdentifier(label) || 'opsi';

    return uniqueIdentifier(`opt_${slug}`, existingIds);
}

export function createChoice(label: string, existing: Choice[]): Choice {
    return {
        id: uniqueOptionId(
            label,
            existing.map((option) => option.id),
        ),
        label,
    };
}

export function createPageField(type: string, existingFields: PageField[]): PageField {
    const label = fieldTypeLabel(type);
    const id = uniqueFieldId(
        label,
        existingFields.map((field) => field.id),
    );

    return {
        id,
        type,
        label,
        required: false,
        description: '',
        placeholder: '',
        options: isOptionFieldType(type) ? [createChoice('Opsi 1', [])] : [],
        sensitive: false,
        default_value: '',
    };
}

export type SharedReportSettingsFormValues = {
    enabled: boolean;
    id_scoped: boolean;
    protected: boolean;
    password: string;
    start_at: string;
    end_at: string;
    visible_fields: string[];
    allow_export: boolean;
};

export function createDefaultSharedReportSettingsValues(): SharedReportSettingsFormValues {
    return {
        enabled: false,
        id_scoped: false,
        protected: false,
        password: '',
        start_at: '',
        end_at: '',
        visible_fields: [],
        allow_export: false,
    };
}

export function isSharedReportSelectableField(field: PageField): boolean {
    return field.id.trim() !== '' && !isContentFieldType(field.type) && field.type !== 'pin' && !field.sensitive;
}

export function sharedReportVisibleFieldIds(fields: PageField[]): string[] {
    return fields.filter(isSharedReportSelectableField).map((field) => field.id.trim());
}

function isValidGoogleAllowedDomainEntry(entry: string): boolean {
    if (entry === '*') {
        return true;
    }

    if (entry.length > 253 || !entry.includes('.') || /\s/.test(entry) || entry.includes('@')) {
        return false;
    }

    return entry
        .split('.')
        .every(
            (label) =>
                label.length > 0 &&
                label.length <= 63 &&
                !label.startsWith('-') &&
                !label.endsWith('-') &&
                /^[a-z0-9-]+$/.test(label),
        );
}

export interface ParsedGoogleAllowedDomains {
    entries: string[];
    invalidEntries: string[];
    normalized: string;
}

// Trims, lowercases, drops empties and dedupes comma-separated Google allowed-domain entries.
export function parseGoogleAllowedDomains(raw: string | null | undefined): ParsedGoogleAllowedDomains {
    const entries: string[] = [];
    const invalidEntries: string[] = [];
    const seen = new Set<string>();

    if (typeof raw === 'string') {
        for (const part of raw.split(',')) {
            const entry = part.trim().toLowerCase();

            if (entry === '' || seen.has(entry)) {
                continue;
            }

            seen.add(entry);
            entries.push(entry);

            if (!isValidGoogleAllowedDomainEntry(entry)) {
                invalidEntries.push(entry);
            }
        }
    }

    return { entries, invalidEntries, normalized: entries.join(',') };
}

export function normalizeGoogleAllowedDomains(raw: string | null | undefined): string {
    return parseGoogleAllowedDomains(raw).normalized;
}

export type ReviewCriterionFormValues = {
    id: string;
    label: string;
    field_ids: string[];
    allow_not_applicable: boolean;
};

export function createEmptyReviewCriterion(): ReviewCriterionFormValues {
    return { id: '', label: '', field_ids: [], allow_not_applicable: false };
}

export type PageSettingsFormValues = {
    locale: string;
    collect_responses: boolean;
    allow_manual: boolean;
    receipt: boolean;
    approval: boolean;
    protected: boolean;
    password: string;
    checkin_pin: string;
    pin_expires: string;
    start_at: string;
    end_at: string;
    unique_key: boolean;
    unique_field_id: string;
    ticket: boolean;
    show_tracking_stages: boolean;
    result_mode: string;
    enable_quick_actions: boolean;
    require_ui_sign_in: boolean;
    google_allowed_domains: string;
    officers: PageOfficer[];
    notify_officers: boolean;
    notify_only_on_duty: boolean;
    assignment_mode: string;
    enable_sla_tracking: boolean;
    sla_hours: number;
    escalate_to_email: string;
    escalation_timeout_hours: number;
    shared_report: SharedReportSettingsFormValues;
    review_criteria: ReviewCriterionFormValues[];
    html_fields?: HtmlFieldInfo[];
};

export type PageEditorFormValues = {
    title: string;
    description: string;
    slug: string;
    fields: PageField[];
    settings: PageSettingsFormValues;
};

export type PageEditorErrors = Partial<Record<string, string>> & { form?: string; shared_report?: string };

export type PageCreateFormValues = {
    project_id: string;
    title: string;
    description: string;
    slug: string;
};

export type PageCreateErrors = Partial<Record<'title' | 'description' | 'slug' | 'project_id' | 'form', string>>;

const LOCAL_DATETIME_PATTERN = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/;

function padTwo(value: number): string {
    return String(value).padStart(2, '0');
}

export function isValidLocalDateTimeInput(raw: string): boolean {
    const trimmed = raw.trim();
    const match = LOCAL_DATETIME_PATTERN.exec(trimmed);

    if (!match) {
        return false;
    }

    const year = Number(match[1]);
    const month = Number(match[2]);
    const day = Number(match[3]);
    const hour = Number(match[4]);
    const minute = Number(match[5]);
    const second = match[6] === undefined ? 0 : Number(match[6]);

    if (month < 1 || month > 12 || day < 1) {
        return false;
    }

    const daysInMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();

    if (day > daysInMonth || hour > 23 || minute > 59 || second > 59) {
        return false;
    }

    return !Number.isNaN(new Date(trimmed).getTime());
}

// Saved RFC3339 instants are shown in the browser's local timezone for `datetime-local` inputs.
export function isoToLocalDateTimeInput(value: string | null | undefined): string {
    if (typeof value !== 'string' || value.trim() === '') {
        return '';
    }

    const date = new Date(value);

    if (Number.isNaN(date.getTime())) {
        return '';
    }

    return `${date.getFullYear()}-${padTwo(date.getMonth() + 1)}-${padTwo(date.getDate())}T${padTwo(date.getHours())}:${padTwo(date.getMinutes())}`;
}

// Local `datetime-local` values are converted back to a UTC RFC3339 instant (null = cleared).
export function localDateTimeInputToIso(value: string): string | null {
    const trimmed = value.trim();

    if (trimmed === '' || !isValidLocalDateTimeInput(trimmed)) {
        return null;
    }

    const date = new Date(trimmed);

    return Number.isNaN(date.getTime()) ? null : date.toISOString();
}

function sharedReportValuesFromSettings(
    sharedReport: Partial<SharedReportSettings> | null | undefined,
): SharedReportSettingsFormValues {
    const visibleFields = Array.isArray(sharedReport?.visible_fields)
        ? Array.from(
              new Set(
                  sharedReport.visible_fields
                      .filter((id): id is string => typeof id === 'string')
                      .map((id) => id.trim())
                      .filter((id) => id !== ''),
              ),
          )
        : [];

    return {
        enabled: Boolean(sharedReport?.enabled),
        id_scoped: Boolean(sharedReport?.id_scoped),
        protected: Boolean(sharedReport?.protected),
        password: '',
        start_at: isoToLocalDateTimeInput(sharedReport?.start_at),
        end_at: isoToLocalDateTimeInput(sharedReport?.end_at),
        visible_fields: visibleFields,
        allow_export: Boolean(sharedReport?.allow_export),
    };
}

function reviewCriteriaValuesFromSettings(raw: ReviewCriterion[] | null | undefined): ReviewCriterionFormValues[] {
    if (!Array.isArray(raw)) {
        return [];
    }

    return raw.map((criterion) => ({
        id: typeof criterion?.id === 'string' ? criterion.id : '',
        label: typeof criterion?.label === 'string' ? criterion.label : '',
        field_ids: Array.isArray(criterion?.field_ids)
            ? Array.from(
                  new Set(
                      criterion.field_ids
                          .filter((id): id is string => typeof id === 'string')
                          .map((id) => id.trim())
                          .filter((id) => id !== ''),
                  ),
              )
            : [],
        allow_not_applicable: Boolean(criterion?.allow_not_applicable),
    }));
}

export function pageEditorValuesFromDetail(detail: PageDetail): PageEditorFormValues {
    const { draft } = detail;
    const settings: Partial<PageSettings> = draft.settings ?? {};
    const fields = Array.isArray(draft.fields) ? draft.fields : [];

    return {
        title: detail.asset.title ?? '',
        description: detail.asset.description ?? '',
        slug: detail.asset.slug ?? '',
        fields: fields.map((field) => {
            const masterId = (field.master_id ?? '').trim();
            const lookupField = (field.lookup_field ?? '').trim();
            const lookupColumn = (field.lookup_column ?? '').trim();

            return {
                id: field.id ?? '',
                type: field.type || 'short',
                label: field.label ?? '',
                required: Boolean(field.required),
                description: field.description ?? '',
                placeholder: field.placeholder ?? '',
                options: (field.options ?? []).map((option) => ({
                    id: option.id ?? '',
                    label: option.label ?? '',
                })),
                sensitive: Boolean(field.sensitive),
                default_value: field.default_value ?? '',
                ...(masterId !== ''
                    ? {
                          master_id: masterId,
                          master_version: field.master_version ?? null,
                          key_column: field.key_column ?? '',
                      }
                    : {}),
                ...(lookupField !== '' || lookupColumn !== ''
                    ? { lookup_field: lookupField, lookup_column: lookupColumn }
                    : {}),
            };
        }),
        settings: {
            locale: settings.locale || 'id',
            collect_responses: settings.collect_responses ?? true,
            allow_manual: settings.allow_manual ?? true,
            receipt: settings.receipt ?? true,
            approval: Boolean(settings.approval),
            protected: Boolean(settings.protected),
            password: '',
            checkin_pin: '',
            pin_expires: isoToLocalDateTimeInput(settings.pin_expires),
            start_at: settings.start_at ?? '',
            end_at: settings.end_at ?? '',
            unique_key: Boolean(settings.unique_key),
            unique_field_id: settings.unique_field_id ?? '',
            ticket: Boolean(settings.ticket),
            show_tracking_stages: Boolean(settings.show_tracking_stages),
            result_mode: settings.result_mode || 'personal',
            enable_quick_actions: Boolean(settings.enable_quick_actions),
            require_ui_sign_in: Boolean(settings.require_ui_sign_in),
            google_allowed_domains:
                typeof settings.google_allowed_domains === 'string' ? settings.google_allowed_domains : '',
            officers: Array.isArray(settings.officers)
                ? settings.officers.map((officer) => ({
                      ...officer,
                      days: Array.isArray(officer.days) ? officer.days : [],
                  }))
                : [],
            notify_officers: Boolean(settings.notify_officers),
            notify_only_on_duty: Boolean(settings.notify_only_on_duty),
            assignment_mode: settings.assignment_mode || 'broadcast',
            enable_sla_tracking: Boolean(settings.enable_sla_tracking),
            sla_hours:
                typeof settings.sla_hours === 'number' && Number.isFinite(settings.sla_hours) ? settings.sla_hours : 24,
            escalate_to_email: typeof settings.escalate_to_email === 'string' ? settings.escalate_to_email : '',
            escalation_timeout_hours:
                typeof settings.escalation_timeout_hours === 'number' &&
                Number.isFinite(settings.escalation_timeout_hours)
                    ? settings.escalation_timeout_hours
                    : 0,
            shared_report: sharedReportValuesFromSettings(settings.shared_report),
            review_criteria: reviewCriteriaValuesFromSettings(settings.review_criteria),
            html_fields: Array.isArray(settings.html_fields)
                ? settings.html_fields.map((field) => ({
                      id: field.id,
                      name: field.name,
                      type: field.type,
                      required: Boolean(field.required),
                      sensitive: Boolean(field.sensitive),
                  }))
                : [],
        },
    };
}

export function createDefaultPageCreateValues(): PageCreateFormValues {
    return {
        project_id: '',
        title: '',
        description: '',
        slug: '',
    };
}

const SLUG_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const ISO_TIME_PATTERN =
    /^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2})(?:\.\d{1,9})?)?(?:Z|[+-]\d{2}:\d{2})?)?$/;

function parseIsoTime(raw: string): number | null {
    const trimmed = raw.trim();
    const match = ISO_TIME_PATTERN.exec(trimmed);

    if (!match) {
        return null;
    }

    const year = Number(match[1]);
    const month = Number(match[2]);
    const day = Number(match[3]);

    if (month < 1 || month > 12 || day < 1) {
        return null;
    }

    const daysInMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();

    if (day > daysInMonth) {
        return null;
    }

    const timestamp = Date.parse(trimmed.replace(' ', 'T'));

    return Number.isNaN(timestamp) ? null : timestamp;
}

export function hasErrors(errors: Record<string, string | undefined>): boolean {
    return Object.values(errors).some((value) => typeof value === 'string' && value.trim() !== '');
}

export function validatePageCreateForm(values: PageCreateFormValues): PageCreateErrors {
    const errors: PageCreateErrors = {};
    const title = values.title.trim();
    const slug = values.slug.trim();

    if (title === '') {
        errors.title = 'Judul halaman wajib diisi.';
    } else if (title.length > 255) {
        errors.title = 'Judul halaman maksimal 255 karakter.';
    }

    if (slug !== '' && (slug.length < 3 || slug.length > 64 || !SLUG_PATTERN.test(slug))) {
        errors.slug = 'Slug harus 3–64 huruf kecil, angka, atau tanda hubung tunggal.';
    }

    return errors;
}

export function validatePageEditorForm(
    values: PageEditorFormValues,
    opts: { passwordSet: boolean; sharedReportPasswordSet?: boolean },
): PageEditorErrors {
    const errors: PageEditorErrors = {};
    const title = values.title.trim();
    const slug = values.slug.trim();

    if (title === '') {
        errors.title = 'Judul halaman wajib diisi.';
    } else if (title.length > 255) {
        errors.title = 'Judul halaman maksimal 255 karakter.';
    }

    if (slug !== '' && (slug.length < 3 || slug.length > 64 || !SLUG_PATTERN.test(slug))) {
        errors.slug = 'Slug harus 3–64 huruf kecil, angka, atau tanda hubung tunggal.';
    }

    const fields = values.fields ?? [];

    if (fields.length === 0) {
        errors.fields = 'Halaman harus memiliki minimal 1 field.';
    } else if (fields.length > MAX_PAGE_FIELDS) {
        errors.fields = `Halaman maksimal ${MAX_PAGE_FIELDS} field.`;
    }

    const seenFieldIds = new Set<string>();

    fields.forEach((field, index) => {
        const id = (field.id ?? '').trim();
        const label = (field.label ?? '').trim();

        if (id === '') {
            errors[`field-${index}-id`] = 'ID field wajib diisi.';
        } else if (seenFieldIds.has(id)) {
            errors[`field-${index}-id`] = `ID field "${id}" duplikat.`;
        } else {
            seenFieldIds.add(id);
        }

        if (field.type !== 'break' && label === '') {
            errors[`field-${index}-label`] = 'Label field wajib diisi.';
        }

        if (isOptionFieldType(field.type)) {
            const options = Array.isArray(field.options) ? field.options : [];

            if (options.length === 0) {
                errors[`field-${index}-options`] = 'Tambahkan minimal 1 pilihan.';
            } else {
                const seenOptionIds = new Set<string>();
                const seenOptionLabels = new Set<string>();

                for (const option of options) {
                    const optionId = (option.id ?? '').trim();
                    const optionLabel = (option.label ?? '').trim();

                    if (optionId === '') {
                        errors[`field-${index}-options`] ??= 'ID pilihan wajib diisi.';
                    } else if (seenOptionIds.has(optionId)) {
                        errors[`field-${index}-options`] ??= `ID pilihan "${optionId}" duplikat.`;
                    } else {
                        seenOptionIds.add(optionId);
                    }

                    if (optionLabel === '') {
                        errors[`field-${index}-options`] ??= 'Label pilihan wajib diisi.';
                    } else if (seenOptionLabels.has(optionLabel.toLowerCase())) {
                        errors[`field-${index}-options`] ??= `Label pilihan "${optionLabel}" duplikat.`;
                    } else {
                        seenOptionLabels.add(optionLabel.toLowerCase());
                    }
                }
            }
        }

        if (field.type === 'rating') {
            const defaultValue = (field.default_value ?? '').trim();

            if (defaultValue !== '' && !/^[1-5]$/.test(defaultValue)) {
                errors[`field-${index}-default`] = 'Nilai default rating harus 1–5.';
            }
        }

        const masterId = (field.master_id ?? '').trim();

        if (field.type === 'lookup' || masterId !== '') {
            if (masterId === '') {
                errors[`field-${index}-binding`] = 'Pilih dataset master untuk field lookup.';
            } else if (masterId === '00000000-0000-0000-0000-000000000000') {
                errors[`field-${index}-binding`] = 'Dataset master tidak valid.';
            } else {
                const version = field.master_version;
                if (typeof version !== 'number' || !Number.isInteger(version) || version <= 0) {
                    errors[`field-${index}-binding`] = 'Versi dataset harus bilangan bulat positif.';
                } else if ((field.key_column ?? '').trim() === '') {
                    errors[`field-${index}-binding`] = 'Kolom kunci lookup wajib dipilih.';
                }
            }
        }

        if (!isContentFieldType(field.type) && field.type !== 'lookup') {
            const lookupField = (field.lookup_field ?? '').trim();
            const lookupColumn = (field.lookup_column ?? '').trim();

            if (lookupField !== '' || lookupColumn !== '') {
                if (lookupField === '') {
                    errors[`field-${index}-binding`] ??= 'Pilih field lookup sumber untuk autofill.';
                } else if (lookupField === id) {
                    errors[`field-${index}-binding`] ??= 'Field autofill tidak boleh merujuk dirinya sendiri.';
                } else if (
                    !fields.some(
                        (other) =>
                            (other.id ?? '').trim() === lookupField &&
                            (other.type === 'lookup' || (other.master_id ?? '').trim() !== ''),
                    )
                ) {
                    errors[`field-${index}-binding`] ??= 'Field lookup sumber tidak ditemukan.';
                }

                if (lookupColumn === '') {
                    errors[`field-${index}-binding`] ??= 'Pilih kolom dataset untuk autofill.';
                }
            }
        }
    });

    const settings = values.settings;
    const protectedFlag = settings.protected;
    const password = settings.password ?? '';

    if (protectedFlag) {
        if (!opts.passwordSet && password.length < 4) {
            errors.password = 'Gunakan password minimal 4 karakter.';
        } else if (password.length > 0 && password.length < 4) {
            errors.password = 'Gunakan password minimal 4 karakter.';
        }
    }

    const checkinPin = (settings.checkin_pin ?? '').trim();

    if (checkinPin !== '' && !CHECKIN_PIN_PATTERN.test(checkinPin)) {
        errors.checkin_pin = 'PIN check-in harus 4–6 digit angka.';
    }

    const pinExpiresRaw = (settings.pin_expires ?? '').trim();

    if (pinExpiresRaw !== '' && !isValidLocalDateTimeInput(pinExpiresRaw)) {
        errors.pin_expires = 'Kedaluwarsa PIN harus berupa tanggal dan waktu yang valid.';
    }

    const startRaw = settings.start_at.trim();
    const endRaw = settings.end_at.trim();
    let startTimestamp: number | null = null;
    let endTimestamp: number | null = null;

    if (startRaw !== '') {
        startTimestamp = parseIsoTime(startRaw);

        if (startTimestamp === null) {
            errors.start_at = 'Format waktu mulai harus RFC3339/ISO yang valid, mis. 2026-01-01T00:00:00Z.';
        }
    }

    if (endRaw !== '') {
        endTimestamp = parseIsoTime(endRaw);

        if (endTimestamp === null) {
            errors.end_at = 'Format waktu selesai harus RFC3339/ISO yang valid, mis. 2026-01-01T00:00:00Z.';
        }
    }

    if (startTimestamp !== null && endTimestamp !== null && endTimestamp <= startTimestamp) {
        errors.end_at = 'Waktu selesai harus setelah waktu mulai.';
    }

    if (settings.unique_key) {
        const uniqueFieldId = settings.unique_field_id.trim();

        if (uniqueFieldId === '') {
            errors.unique_field_id = 'Pilih field kunci unik.';
        } else if (!fields.some((field) => field.id.trim() === uniqueFieldId && isUniqueFieldCandidate(field.type))) {
            errors.unique_field_id = 'Field kunci unik harus salah satu field input yang tersedia.';
        }
    }

    const sharedReportError = validateSharedReportSettings(
        settings.shared_report,
        Boolean(opts.sharedReportPasswordSet),
    );

    if (sharedReportError !== null) {
        errors.shared_report = sharedReportError;
    }

    validateReviewCriteria(settings.review_criteria, errors);

    const googleAllowedDomains = parseGoogleAllowedDomains(settings.google_allowed_domains ?? '');

    if (googleAllowedDomains.invalidEntries.length > 0) {
        const preview = googleAllowedDomains.invalidEntries.slice(0, 3).join(', ');
        const suffix = googleAllowedDomains.invalidEntries.length > 3 ? ', …' : '';
        errors.google_allowed_domains = `Domain Google tidak valid: ${preview}${suffix}. Gunakan domain seperti ui.ac.id atau * untuk mengizinkan semua domain.`;
    } else if (googleAllowedDomains.entries.length > MAX_GOOGLE_ALLOWED_DOMAINS) {
        errors.google_allowed_domains = `Maksimal ${MAX_GOOGLE_ALLOWED_DOMAINS} domain Google yang diizinkan.`;
    } else if (googleAllowedDomains.normalized.length > MAX_GOOGLE_ALLOWED_DOMAINS_LENGTH) {
        errors.google_allowed_domains = `Daftar domain Google maksimal ${MAX_GOOGLE_ALLOWED_DOMAINS_LENGTH} karakter.`;
    }

    return errors;
}

function validateReviewCriteria(criteria: ReviewCriterionFormValues[] | undefined, errors: PageEditorErrors): void {
    if (!Array.isArray(criteria) || criteria.length === 0) {
        return;
    }

    if (criteria.length > MAX_REVIEW_CRITERIA) {
        errors.review_criteria = `Maksimal ${MAX_REVIEW_CRITERIA} kriteria tinjauan.`;
        return;
    }

    const seenIds = new Set<string>();

    criteria.forEach((criterion, index) => {
        const id = (criterion.id ?? '').trim().toLowerCase();
        const label = (criterion.label ?? '').trim();

        if (!REVIEW_CRITERION_ID_PATTERN.test(id)) {
            errors[`review_criterion-${index}-id`] =
                'ID kriteria wajib 1–64 karakter: huruf kecil, angka, garis bawah, atau tanda hubung.';
        } else if (seenIds.has(id)) {
            errors[`review_criterion-${index}-id`] = 'ID kriteria harus unik.';
        }

        if (id !== '') {
            seenIds.add(id);
        }

        const labelLength = Array.from(label).length;

        if (labelLength === 0 || labelLength > 200) {
            errors[`review_criterion-${index}-label`] = 'Label kriteria wajib 1–200 karakter.';
        }
    });
}

function validateSharedReportSettings(
    sharedReport: SharedReportSettingsFormValues | undefined,
    sharedReportPasswordSet: boolean,
): string | null {
    if (!sharedReport) {
        return null;
    }

    const password = (sharedReport.password ?? '').trim();

    if (sharedReport.protected && !sharedReportPasswordSet && password === '') {
        return 'Password laporan bersama wajib diisi minimal 4 karakter.';
    }

    if (password !== '' && password.length < 4) {
        return 'Password laporan bersama minimal 4 karakter.';
    }

    const startRaw = (sharedReport.start_at ?? '').trim();
    const endRaw = (sharedReport.end_at ?? '').trim();
    let startTimestamp: number | null = null;
    let endTimestamp: number | null = null;

    if (startRaw !== '') {
        if (!isValidLocalDateTimeInput(startRaw)) {
            return 'Waktu mulai laporan bersama tidak valid.';
        }

        startTimestamp = new Date(startRaw).getTime();
    }

    if (endRaw !== '') {
        if (!isValidLocalDateTimeInput(endRaw)) {
            return 'Waktu selesai laporan bersama tidak valid.';
        }

        endTimestamp = new Date(endRaw).getTime();
    }

    if (startTimestamp !== null && endTimestamp !== null && endTimestamp < startTimestamp) {
        return 'Waktu selesai laporan bersama tidak boleh sebelum waktu mulai.';
    }

    return null;
}

export function buildPageCreatePayload(values: PageCreateFormValues) {
    const slug = values.slug.trim();

    return {
        project_id: values.project_id ? values.project_id : null,
        title: values.title.trim(),
        description: values.description.trim(),
        ...(slug !== '' ? { slug } : {}),
    };
}

export function buildDraftPayload(values: PageEditorFormValues, expectedRevision: number) {
    const settings = values.settings;
    const startAt = settings.start_at.trim();
    const endAt = settings.end_at.trim();
    const password = settings.password;
    const checkinPin = (settings.checkin_pin ?? '').trim();
    const sharedReport = settings.shared_report;
    const sharedReportPassword = (sharedReport?.password ?? '').trim();
    const selectableVisibleFields = new Set([
        ...sharedReportVisibleFieldIds(values.fields),
        ...(settings.html_fields ?? [])
            .filter((field) => !field.sensitive && field.id.trim() !== '')
            .map((field) => field.id.trim()),
    ]);
    const sharedVisibleFields = Array.from(
        new Set(
            (sharedReport?.visible_fields ?? [])
                .map((id) => id.trim())
                .filter((id) => id !== '' && selectableVisibleFields.has(id)),
        ),
    );

    return {
        expected_revision: expectedRevision,
        title: values.title.trim(),
        description: values.description.trim(),
        slug: values.slug.trim(),
        fields: values.fields.map((field) => {
            const masterId = (field.master_id ?? '').trim();
            const lookupField = (field.lookup_field ?? '').trim();
            const lookupColumn = (field.lookup_column ?? '').trim();

            return {
                id: field.id.trim(),
                type: field.type,
                label: (field.label ?? '').trim(),
                required: Boolean(field.required),
                description: (field.description ?? '').trim(),
                placeholder: (field.placeholder ?? '').trim(),
                options: isOptionFieldType(field.type)
                    ? (field.options ?? []).map((option) => ({
                          id: option.id.trim(),
                          label: option.label.trim(),
                      }))
                    : [],
                sensitive: Boolean(field.sensitive),
                default_value: (field.default_value ?? '').trim(),
                ...(masterId !== ''
                    ? {
                          master_id: masterId,
                          master_version: field.master_version ?? null,
                          key_column: (field.key_column ?? '').trim(),
                      }
                    : {}),
                ...(lookupField !== '' || lookupColumn !== ''
                    ? { lookup_field: lookupField, lookup_column: lookupColumn }
                    : {}),
            };
        }),
        settings: {
            locale: settings.locale,
            collect_responses: settings.collect_responses,
            allow_manual: settings.allow_manual,
            receipt: settings.receipt,
            approval: settings.approval,
            protected: settings.protected,
            ...(settings.protected && password.length > 0 ? { password } : {}),
            ...(checkinPin !== '' ? { checkin_pin: checkinPin } : {}),
            pin_expires: localDateTimeInputToIso(settings.pin_expires ?? ''),
            start_at: startAt !== '' ? startAt : null,
            end_at: endAt !== '' ? endAt : null,
            unique_key: settings.unique_key,
            unique_field_id: settings.unique_key ? settings.unique_field_id.trim() || null : null,
            ticket: settings.ticket,
            show_tracking_stages: settings.show_tracking_stages,
            result_mode: settings.result_mode,
            enable_quick_actions: Boolean(settings.enable_quick_actions),
            require_ui_sign_in: Boolean(settings.require_ui_sign_in),
            google_allowed_domains: normalizeGoogleAllowedDomains(settings.google_allowed_domains ?? '') || null,
            officers: settings.officers ?? [],
            notify_officers: Boolean(settings.notify_officers),
            notify_only_on_duty: Boolean(settings.notify_only_on_duty),
            assignment_mode: settings.assignment_mode || 'broadcast',
            enable_sla_tracking: Boolean(settings.enable_sla_tracking),
            sla_hours: settings.sla_hours,
            escalate_to_email: (settings.escalate_to_email ?? '').trim() || null,
            escalation_timeout_hours: settings.escalation_timeout_hours ?? 0,
            shared_report: {
                enabled: Boolean(sharedReport?.enabled),
                id_scoped: Boolean(sharedReport?.id_scoped),
                protected: Boolean(sharedReport?.protected),
                ...(sharedReport?.protected && sharedReportPassword !== '' ? { password: sharedReportPassword } : {}),
                start_at: localDateTimeInputToIso(sharedReport?.start_at ?? ''),
                end_at: localDateTimeInputToIso(sharedReport?.end_at ?? ''),
                visible_fields: sharedVisibleFields,
                allow_export: Boolean(sharedReport?.allow_export),
            },
            review_criteria: (settings.review_criteria ?? []).map((criterion) => ({
                id: criterion.id.trim().toLowerCase(),
                label: criterion.label.trim(),
                field_ids: Array.from(
                    new Set((criterion.field_ids ?? []).map((id) => id.trim()).filter((id) => id !== '')),
                ),
                allow_not_applicable: Boolean(criterion.allow_not_applicable),
            })),
        },
    };
}

function cleanErrorMessage(value: unknown): string | null {
    return typeof value === 'string' && value.trim() !== '' ? value.trim() : null;
}

export function isPageRevisionConflict(raw: Record<string, string | undefined> | null | undefined): boolean {
    if (!raw) {
        return false;
    }

    return Object.entries(raw).some(([key, value]) => {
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

export function firstErrorMessage(
    errors: Record<string, string | undefined> | null | undefined,
    fallback: string | null = null,
): string | null {
    if (!errors) {
        return fallback;
    }

    for (const value of Object.values(errors)) {
        const message = cleanErrorMessage(value);

        if (message) {
            return message;
        }
    }

    return fallback;
}

export function normalizePageCreateServerErrors(
    raw: Record<string, string | undefined> | null | undefined,
): PageCreateErrors {
    const errors: PageCreateErrors = {};

    if (!raw) {
        return errors;
    }

    const fields: ReadonlySet<string> = new Set(['title', 'description', 'slug', 'project_id']);

    for (const [rawKey, rawValue] of Object.entries(raw)) {
        const message = cleanErrorMessage(rawValue);

        if (!message) {
            continue;
        }

        const key = rawKey.toLowerCase().replace(/^page\./, '');

        if (fields.has(key)) {
            const target = key as keyof PageCreateErrors;

            if (!errors[target]) {
                errors[target] = message;
            }
        } else if (!errors.form) {
            errors.form = message;
        }
    }

    return errors;
}

export function normalizePageServerErrors(
    raw: Record<string, string | undefined> | null | undefined,
): PageEditorErrors {
    const errors: PageEditorErrors = {};

    if (!raw) {
        return errors;
    }

    const conflict = isPageRevisionConflict(raw);
    const directFields: ReadonlySet<string> = new Set([
        'title',
        'description',
        'slug',
        'password',
        'checkin_pin',
        'pin_expires',
        'start_at',
        'end_at',
        'unique_field_id',
        'google_allowed_domains',
        'fields',
    ]);

    for (const [rawKey, rawValue] of Object.entries(raw)) {
        const message = cleanErrorMessage(rawValue);

        if (!message) {
            continue;
        }

        let key = rawKey.toLowerCase();

        if (key.startsWith('draft.')) {
            key = key.slice('draft.'.length);
        }

        if (key.startsWith('page.')) {
            key = key.slice('page.'.length);
        }

        if (key.startsWith('settings.')) {
            key = key.slice('settings.'.length);
        }

        const fieldMatch =
            /^fields(?:\.(\d+)(?:\.(.+))?|\[(\d+)\](?:\.(.+))?)$/.exec(key) ?? /^fields(?:\.(\d+))?\.(.+)$/.exec(key);

        if (fieldMatch) {
            const index = fieldMatch[1] ?? fieldMatch[3] ?? '';
            const sub = (fieldMatch[2] ?? fieldMatch[4] ?? '').trim();
            let target = `field-${index}`;

            if (sub === 'label') {
                target = `field-${index}-label`;
            } else if (sub === 'id') {
                target = `field-${index}-id`;
            } else if (sub === 'options' || sub.startsWith('options.')) {
                target = `field-${index}-options`;
            } else if (sub === 'default_value' || sub === 'default') {
                target = `field-${index}-default`;
            }

            if (!errors[target]) {
                errors[target] = message;
            }

            continue;
        }

        if (directFields.has(key)) {
            if (!errors[key]) {
                errors[key] = message;
            }
        } else if (key === 'shared_report' || key.startsWith('shared_report.') || key.startsWith('shared_report[')) {
            if (!errors.shared_report) {
                errors.shared_report = message;
            }
        } else if (
            key === 'review_criteria' ||
            key.startsWith('review_criteria.') ||
            key.startsWith('review_criteria[')
        ) {
            if (!errors.review_criteria) {
                errors.review_criteria = message;
            }
        } else if (key === 'form' || key === 'general' || key === 'error') {
            if (!errors.form) {
                errors.form = message;
            }
        } else if (key.startsWith('field')) {
            if (!errors.fields) {
                errors.fields = message;
            }
        } else if (!errors.form) {
            errors.form = message;
        }
    }

    if (conflict) {
        errors.form = PAGE_REVISION_CONFLICT_MESSAGE;
    }

    return errors;
}

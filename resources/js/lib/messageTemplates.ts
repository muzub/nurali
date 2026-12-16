import type { MessageTemplate, MessageTemplateGroup } from '../types';

export const MAX_MESSAGE_TEMPLATES = 100;
export const MAX_TEMPLATE_NAME_LENGTH = 100;
export const MAX_TEMPLATE_SUBJECT_LENGTH = 200;
export const MAX_TEMPLATE_BODY_LENGTH = 5000;
export const TELEGRAM_MAX_BODY_LENGTH = 4096;
export const TEMPLATE_ID_PATTERN = /^[a-zA-Z0-9._-]{1,80}$/;

const VARIABLE_KEY_PATTERN = /^[a-zA-Z0-9_.-]+$/;

const SAMPLE_VALUES: Record<string, string> = {
    form_title: 'Formulir Pendaftaran',
    form_name: 'Formulir Pendaftaran',
    receipt_number: 'RC-2026-ABCDEF',
    status: 'pending',
    submitted_at: '17 Des 2026, 10:30 WIB',
    response_url: 'https://nuralink.test/analytics',
    verify_url: 'https://nuralink.test/verify/pendaftaran/RC-2026-ABCDEF',
    response_details: 'Nama Lengkap: Siti Rahma\nProgram Studi: Teknik Informatika\nNomor Telepon: 081234567890',
    officer_name: 'Budi Santoso',
    respondent_name: 'Siti Rahma',
    respondent_phone: '081234567890',
    officer_phone: '081298765432',
    respondent_whatsapp: '081234567890',
    officer_whatsapp: '081298765432',
    officer_message: 'Mohon lengkapi berkas pendukung melalui tautan berikut.',
    reply_url: 'https://nuralink.test/reply/abc123',
    message_body: 'Halo, berikut informasi terbaru mengenai pengajuan Anda.',
    reply_text: 'Berkas tambahan sudah saya unggah.',
    file_count: '2',
    resume_url: 'https://nuralink.test/draft/lanjutkan',
    expires_at: '20 Des 2026, 23:59 WIB',
    author_name: 'Budi Santoso',
    discussion_url: 'https://nuralink.test/diskusi/abc123',
};

const REPLY_FOOTER = '\n\nGunakan tautan resmi dari petugas untuk membalas.';
const PRIVATE_LINK_FOOTER = '\n\nJangan bagikan tautan pribadi ini kepada orang lain.';

export function countCodePoints(value: string): number {
    return Array.from(value).length;
}

export function renderTemplate(text: string, values: Record<string, string>): string {
    let result = '';
    let cursor = 0;

    while (cursor < text.length) {
        const open = text.indexOf('{{', cursor);

        if (open === -1) {
            result += text.slice(cursor);
            break;
        }

        result += text.slice(cursor, open);

        const close = text.indexOf('}}', open + 2);

        if (close === -1) {
            result += text.slice(open);
            break;
        }

        const key = text.slice(open + 2, close);
        result += Object.prototype.hasOwnProperty.call(values, key) ? (values[key] ?? '') : '';
        cursor = close + 2;
    }

    return result;
}

function escapeHtml(value: string): string {
    return value
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
}

export function renderEmailHtmlPreview(renderedBody: string): string {
    return `<div style="white-space:pre-wrap">${escapeHtml(renderedBody)}</div>`;
}

export function renderSubject(text: string, values: Record<string, string>): string {
    return renderTemplate(text, values).replace(/\r\n|[\r\n]/g, ' ');
}

export function appendTemplateFooter(templateId: string, renderedBody: string): string {
    if (templateId === 'respondent_whatsapp') {
        return `${renderedBody}${REPLY_FOOTER}`;
    }

    if (templateId === 'discussion_link' || templateId === 'discussion_message' || templateId === 'draft_resume') {
        return `${renderedBody}${PRIVATE_LINK_FOOTER}`;
    }

    return renderedBody;
}

interface PlaceholderScan {
    keys: string[];
    invalid: boolean;
}

function scanPlaceholders(text: string): PlaceholderScan {
    const keys: string[] = [];
    let cursor = 0;

    while (cursor < text.length) {
        const open = text.indexOf('{{', cursor);
        const strayClose = text.indexOf('}}', cursor);

        if (strayClose !== -1 && (open === -1 || strayClose < open)) {
            return { keys, invalid: true };
        }

        if (open === -1) {
            break;
        }

        const close = text.indexOf('}}', open + 2);

        if (close === -1) {
            return { keys, invalid: true };
        }

        const key = text.slice(open + 2, close);

        if (!VARIABLE_KEY_PATTERN.test(key)) {
            return { keys, invalid: true };
        }

        keys.push(key);
        cursor = close + 2;
    }

    return { keys, invalid: false };
}

function placeholderIssue(
    scan: PlaceholderScan,
    group: MessageTemplateGroup,
    field: 'subject' | 'body',
): string | null {
    if (scan.invalid) {
        return `Placeholder pada ${field} tidak valid. Gunakan format {{nama_variabel}} tanpa spasi.`;
    }

    const unknown = Array.from(new Set(scan.keys.filter((key) => !group.variables.includes(key))));

    if (unknown.length > 0) {
        return `Variabel tidak dikenal pada ${field}: ${unknown.map((key) => `{{${key}}}`).join(', ')}.`;
    }

    return null;
}

export function validateTemplateDocument(
    groups: MessageTemplateGroup[],
    templates: MessageTemplate[],
): Record<string, string> {
    const errors: Record<string, string> = {};
    const groupById = new Map(groups.map((group) => [group.id, group]));
    const autoGroupById = new Map(groups.filter((group) => !group.selectable).map((group) => [group.id, group]));
    const globalMessages: string[] = [];
    const seenIds = new Map<string, number>();

    if (templates.length > MAX_MESSAGE_TEMPLATES) {
        errors.templates = `Maksimal ${MAX_MESSAGE_TEMPLATES} template.`;
    }

    templates.forEach((template, index) => {
        const key = (field: string) => `templates.${index}.${field}`;
        const group = groupById.get(template.group);
        const idMessages: string[] = [];
        const nameMessages: string[] = [];
        const subjectMessages: string[] = [];
        const bodyMessages: string[] = [];
        const groupMessages: string[] = [];

        if (template.id.trim() === '') {
            idMessages.push('ID template wajib diisi.');
        } else if (!TEMPLATE_ID_PATTERN.test(template.id)) {
            idMessages.push(
                'ID hanya boleh berisi huruf, angka, titik, garis bawah, dan tanda hubung (maksimal 80 karakter).',
            );
        }

        if (template.id !== '') {
            const firstIndex = seenIds.get(template.id);

            if (firstIndex !== undefined) {
                idMessages.push('ID template harus unik di seluruh workspace.');
            } else {
                seenIds.set(template.id, index);
            }
        }

        const reservedAutoGroup = autoGroupById.get(template.id);

        if (reservedAutoGroup && template.group !== reservedAutoGroup.id) {
            idMessages.push(
                `ID "${reservedAutoGroup.id}" adalah template bawaan grup "${reservedAutoGroup.label}" dan tidak dapat dipindahkan.`,
            );
        }

        if (!group) {
            groupMessages.push('Grup template tidak dikenal.');
            globalMessages.push(
                `Template "${template.name.trim() || template.id || `#${index + 1}`}" merujuk grup yang tidak dikenal.`,
            );
        } else if (!group.selectable && template.id !== group.id) {
            idMessages.push(`Grup otomatis hanya mengizinkan template dengan ID "${group.id}".`);
        }

        const trimmedName = template.name.trim();

        if (trimmedName === '') {
            nameMessages.push('Nama template wajib diisi.');
        } else if (countCodePoints(trimmedName) > MAX_TEMPLATE_NAME_LENGTH) {
            nameMessages.push(`Nama template maksimal ${MAX_TEMPLATE_NAME_LENGTH} karakter.`);
        }

        if (group) {
            if (/[\r\n]/.test(template.subject)) {
                subjectMessages.push('Subject tidak boleh mengandung baris baru.');
            }

            if (group.channel === 'email') {
                if (template.subject.trim() === '') {
                    subjectMessages.push('Subject wajib diisi untuk channel email.');
                }

                if (countCodePoints(template.subject) > MAX_TEMPLATE_SUBJECT_LENGTH) {
                    subjectMessages.push(`Subject maksimal ${MAX_TEMPLATE_SUBJECT_LENGTH} karakter.`);
                }

                const subjectIssue = placeholderIssue(scanPlaceholders(template.subject), group, 'subject');

                if (subjectIssue) {
                    subjectMessages.push(subjectIssue);
                }
            } else if (template.subject !== '') {
                subjectMessages.push('Subject harus kosong untuk channel ini.');
            }
        }

        if (template.body.trim() === '') {
            bodyMessages.push('Body template wajib diisi.');
        }

        const bodyLength = countCodePoints(template.body);

        if (bodyLength > MAX_TEMPLATE_BODY_LENGTH) {
            bodyMessages.push(`Body template maksimal ${MAX_TEMPLATE_BODY_LENGTH} karakter.`);
        }

        if (group?.channel === 'telegram' && bodyLength > TELEGRAM_MAX_BODY_LENGTH) {
            bodyMessages.push(`Body Telegram maksimal ${TELEGRAM_MAX_BODY_LENGTH} karakter.`);
        }

        if (group) {
            const bodyScan = scanPlaceholders(template.body);
            const bodyIssue = placeholderIssue(bodyScan, group, 'body');

            if (bodyIssue) {
                bodyMessages.push(bodyIssue);
            }

            const presentKeys = new Set(bodyScan.keys);
            const missingRequired = group.required.filter((required) => !presentKeys.has(required));

            if (missingRequired.length > 0) {
                bodyMessages.push(
                    `Body wajib memuat variabel: ${missingRequired.map((required) => `{{${required}}}`).join(', ')}.`,
                );
            }
        }

        if (idMessages.length > 0) {
            errors[key('id')] = idMessages.join(' ');
        }

        if (nameMessages.length > 0) {
            errors[key('name')] = nameMessages.join(' ');
        }

        if (subjectMessages.length > 0) {
            errors[key('subject')] = subjectMessages.join(' ');
        }

        if (bodyMessages.length > 0) {
            errors[key('body')] = bodyMessages.join(' ');
        }

        if (groupMessages.length > 0) {
            errors[key('group')] = groupMessages.join(' ');
        }
    });

    for (const group of groups) {
        if (group.selectable) {
            continue;
        }

        const entries = templates
            .map((template, index) => ({ template, index }))
            .filter((entry) => entry.template.group === group.id);
        const validStock = entries.length === 1 && entries[0].template.id === group.id;

        if (!validStock) {
            globalMessages.push(
                `Grup "${group.label}" wajib memiliki tepat satu template bawaan dengan ID "${group.id}".`,
            );
        }
    }

    if (globalMessages.length > 0) {
        errors.general = Array.from(new Set(globalMessages)).join(' ');
    }

    return errors;
}

export function sampleTemplateValues(group: MessageTemplateGroup): Record<string, string> {
    const values: Record<string, string> = {};

    for (const key of group.variables) {
        values[key] = SAMPLE_VALUES[key] ?? `Contoh ${key.replace(/_/g, ' ')}`;
    }

    return values;
}

export function fillMissingTemplates(groups: MessageTemplateGroup[], templates: MessageTemplate[]): MessageTemplate[] {
    const next = templates.map((template) => ({ ...template }));

    for (const group of groups) {
        if (group.selectable) {
            continue;
        }

        const hasStockEntry = next.some((template) => template.id === group.id && template.group === group.id);

        if (!hasStockEntry) {
            next.push({
                id: group.id,
                group: group.id,
                name: group.label,
                subject: group.channel === 'email' ? '{{form_title}}' : '',
                body:
                    group.required.length > 0
                        ? group.required.map((required) => `{{${required}}}`).join(' ')
                        : '{{form_title}}',
            });
        }
    }

    return next;
}

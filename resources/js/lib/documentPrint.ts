import type { DocumentBlock, IssueResponse, Letterhead, MarginsMm } from '../types';

export interface PrintContext {
    pageTitle?: string;
    workspaceName?: string;
}

const PARAGRAPH_ALIGNS: ReadonlySet<string> = new Set(['justify', 'left', 'right', 'center']);
const IMAGE_ALIGNS: ReadonlySet<string> = new Set(['center', 'left', 'right']);
const SIGNATURE_LAYOUTS: ReadonlySet<string> = new Set(['right', 'left', 'dual']);

export function escapeHtml(value: unknown): string {
    const raw =
        typeof value === 'string'
            ? value
            : typeof value === 'number' || typeof value === 'boolean'
              ? String(value)
              : '';

    return raw
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
}

function text(value: unknown): string {
    if (typeof value === 'string') {
        return value;
    }

    if (typeof value === 'number' || typeof value === 'boolean') {
        return String(value);
    }

    return '';
}

function filledOr(value: unknown, fallback: string): string {
    const raw = text(value);

    return raw.trim() !== '' ? raw : fallback;
}

function formatNip(nip: string): string {
    const trimmed = nip.trim();

    if (trimmed === '') {
        return '';
    }

    return /^nip\b/i.test(trimmed) ? trimmed : `NIP. ${trimmed}`;
}

function pageSize(pageSizeValue: string): { width: string; height: string; cssSize: string } {
    if ((pageSizeValue || '').trim().toUpperCase() === 'F4') {
        return { width: '215mm', height: '330mm', cssSize: '215mm 330mm' };
    }

    return { width: '210mm', height: '297mm', cssSize: 'A4' };
}

function fontFamilyStack(family: string): string {
    if ((family || '').toLowerCase().includes('arial')) {
        return 'Arial, Helvetica, sans-serif';
    }

    return "'Times New Roman', Times, serif";
}

function finiteMargin(value: unknown, fallback: number): number {
    return typeof value === 'number' && Number.isFinite(value) && value >= 0 ? value : fallback;
}

function normalizeMargins(margins?: Partial<MarginsMm> | null): MarginsMm {
    return {
        top: finiteMargin(margins?.top, 20),
        right: finiteMargin(margins?.right, 20),
        bottom: finiteMargin(margins?.bottom, 20),
        left: finiteMargin(margins?.left, 25),
    };
}

function renderLetterhead(letterhead: Letterhead | null | undefined): string {
    if (!letterhead) {
        return '';
    }

    const lines = [letterhead.line1, letterhead.line2, letterhead.line3]
        .map((line) => text(line).trim())
        .filter((line) => line !== '');
    const borderStyle = text(letterhead.border_style) || 'none';

    if (lines.length === 0 && borderStyle === 'none') {
        return '';
    }

    const align =
        letterhead.layout === 'center' || letterhead.layout === 'header' || letterhead.layout === 'banner'
            ? 'center'
            : 'left';
    const borderCss =
        borderStyle === 'double' ? '3px double #111' : borderStyle === 'single' ? '1px solid #111' : 'none';
    const linesHtml = lines
        .map((line, index) => `<div class="lh-line lh-line-${index + 1}">${escapeHtml(line)}</div>`)
        .join('');

    return `<header class="letterhead" style="text-align:${align};border-bottom:${borderCss};">${linesHtml}</header>`;
}

function renderTitleNumber(block: DocumentBlock, response: IssueResponse): string {
    const title = text(block.title).trim();
    const number = filledOr(block.number_template, text(response.variables?.letter_number).trim());
    const attachment = text(block.attachment_label).trim();

    if (title === '' && number === '' && attachment === '') {
        return '';
    }

    return `<section class="block title-number">
        ${title !== '' ? `<h1 class="doc-title">${escapeHtml(title)}</h1>` : ''}
        ${number !== '' ? `<p class="doc-number">${escapeHtml(number)}</p>` : ''}
        ${attachment !== '' ? `<p class="doc-attachment">${escapeHtml(attachment)}</p>` : ''}
    </section>`;
}

function renderLetterMeta(block: DocumentBlock, response: IssueResponse): string {
    const subject = text(block.subject).trim();
    const recipient = text(block.recipient_block).trim();
    const city = text(response.variables?.issue_city).trim();
    const date = text(response.variables?.letter_date).trim();
    const dateLine = [city, date].filter((part) => part !== '').join(', ');
    const left = [
        subject !== '' ? `<div class="meta-subject"><strong>Perihal:</strong> ${escapeHtml(subject)}</div>` : '',
        recipient !== '' ? `<div class="meta-recipient">${escapeHtml(recipient)}</div>` : '',
    ].join('');
    const right =
        block.show_date_right && dateLine !== '' ? `<div class="meta-date">${escapeHtml(dateLine)}</div>` : '';

    if (left === '' && right === '') {
        return '';
    }

    return `<section class="block letter-meta">
        <div class="meta-left">${left}</div>
        ${right !== '' ? `<div class="meta-right">${right}</div>` : ''}
    </section>`;
}

function renderParagraph(block: DocumentBlock): string {
    const body = text(block.body);

    if (body.trim() === '') {
        return '';
    }

    const align = PARAGRAPH_ALIGNS.has(text(block.align)) ? text(block.align) : 'justify';

    return `<section class="block paragraph"><p style="text-align:${align};">${escapeHtml(body)}</p></section>`;
}

function renderGridTable(block: DocumentBlock): string {
    const columns = Array.isArray(block.columns) ? block.columns.map((column) => text(column)) : [];
    const cells = Array.isArray(block.cells) ? block.cells : [];

    if (columns.length === 0 && cells.length === 0) {
        return '';
    }

    const columnCount = columns.length > 0 ? columns.length : (cells[0]?.length ?? 0);
    const head =
        columns.length > 0
            ? `<thead><tr>${columns.map((column) => `<th>${escapeHtml(column)}</th>`).join('')}</tr></thead>`
            : '';
    const bodyRows = cells
        .map((row) => {
            const values = Array.isArray(row) ? row.map((cell) => text(cell)) : [];
            const padded = [...values];

            while (padded.length < columnCount) {
                padded.push('');
            }

            return `<tr>${padded.map((cell) => `<td>${escapeHtml(cell)}</td>`).join('')}</tr>`;
        })
        .join('');

    return `<section class="block"><table class="grid-table">${head}<tbody>${bodyRows}</tbody></table></section>`;
}

function renderFieldTable(block: DocumentBlock): string {
    const intro = text(block.intro).trim();
    const rows = (Array.isArray(block.rows) ? block.rows : []).filter(
        (row) => text(row?.label).trim() !== '' || text(row?.value_template).trim() !== '',
    );

    if (intro === '' && rows.length === 0) {
        return '';
    }

    const rowsHtml = rows
        .map(
            (row) => `<tr><th>${escapeHtml(text(row.label))}</th><td>${escapeHtml(text(row.value_template))}</td></tr>`,
        )
        .join('');

    return `<section class="block field-table-block">
        ${intro !== '' ? `<p class="field-intro">${escapeHtml(intro)}</p>` : ''}
        ${rowsHtml !== '' ? `<table class="field-table"><tbody>${rowsHtml}</tbody></table>` : ''}
    </section>`;
}

function renderSignatureColumn(roleTitle: string, signerName: string, signerNip: string, hasImage: boolean): string {
    const nip = formatNip(signerNip);

    return `<div class="sig-col">
        ${roleTitle !== '' ? `<div class="sig-role">${escapeHtml(roleTitle)}</div>` : ''}
        <div class="sig-space${hasImage ? ' sig-space-image' : ''}"></div>
        <div class="sig-name">${escapeHtml(signerName)}</div>
        ${nip !== '' ? `<div class="sig-nip">${escapeHtml(nip)}</div>` : ''}
    </div>`;
}

function renderSignature(block: DocumentBlock, response: IssueResponse): string {
    const variables = response.variables ?? {};
    const layout = SIGNATURE_LAYOUTS.has(text(block.layout)) ? text(block.layout) : 'right';
    const roleTitle = filledOr(block.role_title, text(variables.signer_title));
    const signerName = filledOr(block.signer_name, text(variables.signer_name));
    const signerNip = filledOr(block.signer_nip, text(variables.signer_nip));
    const hasImage = text(block.signature_image_asset_id).trim() !== '';
    const city = filledOr(block.city_template, text(variables.issue_city).trim());
    const date = text(variables.letter_date).trim();
    const dateLine = [city.trim(), date].filter((part) => part !== '').join(', ');
    const showDate = !block.omit_signature_date && dateLine !== '';

    if (layout === 'dual') {
        const secondRole = text(block.secondary_role_title);
        const secondName = text(block.secondary_signer_name);
        const secondNip = text(block.secondary_signer_nip);
        const secondHasImage = text(block.secondary_signer_name).trim() !== '' && hasImage;

        if (
            roleTitle === '' &&
            signerName === '' &&
            signerNip === '' &&
            secondRole === '' &&
            secondName === '' &&
            secondNip === ''
        ) {
            return '';
        }

        return `<section class="block signature">
            ${showDate ? `<div class="sig-date" style="text-align:right;">${escapeHtml(dateLine)}</div>` : ''}
            <div class="sig-dual">
                ${renderSignatureColumn(roleTitle, signerName, signerNip, hasImage)}
                ${renderSignatureColumn(secondRole, secondName, secondNip, secondHasImage)}
            </div>
        </section>`;
    }

    const alignClass = layout === 'left' ? 'sig-left' : 'sig-right';

    return `<section class="block signature">
        <div class="sig-single ${alignClass}">
            ${showDate ? `<div class="sig-date">${escapeHtml(dateLine)}</div>` : ''}
            ${renderSignatureColumn(roleTitle, signerName, signerNip, hasImage)}
        </div>
    </section>`;
}

function renderImage(block: DocumentBlock): string {
    const width =
        typeof block.width_mm === 'number' && Number.isFinite(block.width_mm)
            ? Math.min(160, Math.max(10, block.width_mm))
            : 50;
    const align = IMAGE_ALIGNS.has(text(block.align)) ? text(block.align) : 'center';
    const caption = text(block.caption).trim();

    return `<section class="block image-block" style="text-align:${align};">
        <div class="image-placeholder" style="width:${width}mm;">${escapeHtml(caption || 'Gambar')}</div>
    </section>`;
}

function renderTembusan(block: DocumentBlock): string {
    const items = (Array.isArray(block.items) ? block.items : [])
        .map((item) => text(item).trim())
        .filter((item) => item !== '');

    if (items.length === 0) {
        return '';
    }

    return `<section class="block tembusan">
        <div class="tembusan-title">Tembusan:</div>
        <ol>${items.map((item) => `<li>${escapeHtml(item)}</li>`).join('')}</ol>
    </section>`;
}

function renderSpacer(block: DocumentBlock): string {
    const size =
        typeof block.size_mm === 'number' && Number.isFinite(block.size_mm)
            ? Math.min(60, Math.max(2, block.size_mm))
            : 8;

    return `<div class="block spacer" style="height:${size}mm;"></div>`;
}

function renderBlock(block: DocumentBlock, index: number, response: IssueResponse): string {
    if (!block || typeof block.type !== 'string') {
        return '';
    }

    let inner = '';

    switch (block.type) {
        case 'title_number':
            inner = renderTitleNumber(block, response);
            break;
        case 'letter_meta':
            inner = renderLetterMeta(block, response);
            break;
        case 'paragraph':
            inner = renderParagraph(block);
            break;
        case 'grid_table':
            inner = renderGridTable(block);
            break;
        case 'field_table':
            inner = renderFieldTable(block);
            break;
        case 'signature':
            inner = renderSignature(block, response);
            break;
        case 'image':
            inner = renderImage(block);
            break;
        case 'tembusan':
            inner = renderTembusan(block);
            break;
        case 'spacer':
            inner = renderSpacer(block);
            break;
        default:
            inner = '';
    }

    if (inner === '') {
        return '';
    }

    const breakStyle = index > 0 && block.start_new_page ? ' style="break-before:page;page-break-before:always;"' : '';

    return `<div class="doc-block"${breakStyle}>${inner}</div>`;
}

const BASE_CSS = `
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body {
    font-family: var(--doc-font);
    font-size: var(--doc-font-size);
    line-height: 1.5;
    color: #111;
    background: #e5e7eb;
    -webkit-print-color-adjust: exact;
    print-color-adjust: exact;
}
.paper {
    width: var(--page-width);
    min-height: var(--page-height);
    margin: 12mm auto;
    padding: var(--margin-top) var(--margin-right) var(--margin-bottom) var(--margin-left);
    background: #fff;
    box-shadow: 0 2px 12px rgba(0, 0, 0, 0.15);
}
.letterhead {
    padding-bottom: 4mm;
    margin-bottom: 6mm;
}
.lh-line { line-height: 1.3; }
.lh-line-1 { font-size: 1.15em; font-weight: 700; text-transform: uppercase; }
.lh-line-2 { font-size: 0.95em; }
.lh-line-3 { font-size: 0.85em; color: #333; }
.doc-block { break-inside: auto; }
.title-number { text-align: center; margin-bottom: 6mm; break-inside: avoid; }
.doc-title { margin: 0; font-size: 1.15em; font-weight: 700; text-transform: uppercase; letter-spacing: 0.01em; }
.doc-number { margin: 2mm 0 0; font-weight: 600; }
.doc-attachment { margin: 1mm 0 0; font-size: 0.9em; }
.letter-meta { display: flex; justify-content: space-between; align-items: flex-start; gap: 6mm; margin-bottom: 5mm; }
.meta-left { min-width: 0; }
.meta-subject { margin-bottom: 1mm; }
.meta-recipient { white-space: pre-wrap; }
.meta-right { text-align: right; white-space: nowrap; }
.paragraph p { margin: 0 0 3.5mm; white-space: pre-wrap; }
.grid-table, .field-table { width: 100%; border-collapse: collapse; margin-bottom: 4mm; }
.grid-table th, .grid-table td { border: 1px solid #111; padding: 1.5mm 2mm; text-align: left; vertical-align: top; white-space: pre-wrap; }
.grid-table th { font-weight: 700; }
.field-intro { margin: 0 0 2mm; white-space: pre-wrap; }
.field-table th { width: 34%; border: 1px solid #111; padding: 1.2mm 2mm; text-align: left; vertical-align: top; font-weight: 600; }
.field-table td { border: 1px solid #111; padding: 1.2mm 2mm; vertical-align: top; white-space: pre-wrap; }
.signature { margin-top: 8mm; break-inside: avoid; }
.sig-single { width: 72mm; max-width: 100%; }
.sig-right { margin-left: auto; }
.sig-left { margin-left: 0; }
.sig-dual { display: flex; justify-content: space-between; gap: 10mm; }
.sig-dual .sig-col { flex: 1 1 0; min-width: 0; }
.sig-date { margin-bottom: 1.5mm; font-size: 0.95em; }
.sig-role { margin-bottom: 1mm; }
.sig-space { height: 18mm; }
.sig-space-image { height: 20mm; margin-bottom: 1mm; border: 1px dashed #9ca3af; border-radius: 2px; }
.sig-name { min-height: 1.2em; font-weight: 700; text-decoration: underline; white-space: pre-wrap; }
.sig-nip { font-size: 0.9em; }
.image-block { margin-bottom: 4mm; break-inside: avoid; }
.image-placeholder {
    display: inline-block;
    max-width: 100%;
    padding: 10mm 3mm;
    border: 1px dashed #9ca3af;
    color: #4b5563;
    font-size: 0.85em;
    text-align: center;
    white-space: pre-wrap;
}
.tembusan { margin-top: 6mm; font-size: 0.9em; }
.tembusan-title { font-weight: 700; }
.tembusan ol { margin: 1mm 0 0; padding-left: 6mm; }
.tembusan li { white-space: pre-wrap; }
.spacer { width: 100%; }
.doc-footer {
    margin-top: 10mm;
    padding-top: 2mm;
    border-top: 1px solid #999;
    color: #555;
    font-size: 0.8em;
    white-space: pre-wrap;
}
@media print {
    body { background: #fff; }
    .paper {
        width: auto;
        min-height: 0;
        margin: 0;
        padding: 0;
        box-shadow: none;
    }
}
`.trim();

export function renderIssueHtml(response: IssueResponse, context: PrintContext = {}): string {
    const template = response.template;
    const paper = pageSize(template?.page_size ?? 'A4');
    const margins = normalizeMargins(template?.margins_mm);
    const fontFamily = fontFamilyStack(template?.font_family ?? '');
    const fontPt =
        typeof template?.font_size_pt === 'number' &&
        Number.isFinite(template.font_size_pt) &&
        template.font_size_pt > 0
            ? template.font_size_pt
            : 12;
    const letterNumber = text(response.variables?.letter_number).trim();
    const titleParts = [text(context.pageTitle).trim(), letterNumber].filter((part) => part !== '');
    const docTitle = titleParts.length > 0 ? titleParts.join(' · ') : 'Dokumen';
    const blocks = Array.isArray(response.rendered_blocks) ? response.rendered_blocks : [];
    const blocksHtml = blocks.map((block, index) => renderBlock(block, index, response)).join('');
    const footerText = text(response.footer_text).trim();
    const footerHtml = footerText !== '' ? `<footer class="doc-footer">${escapeHtml(footerText)}</footer>` : '';
    const paperAttrs = [
        `--doc-font:${fontFamily}`,
        `--doc-font-size:${fontPt}pt`,
        `--page-width:${paper.width}`,
        `--page-height:${paper.height}`,
        `--margin-top:${margins.top}mm`,
        `--margin-right:${margins.right}mm`,
        `--margin-bottom:${margins.bottom}mm`,
        `--margin-left:${margins.left}mm`,
    ].join(';');

    return `<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escapeHtml(docTitle)}</title>
<style>
@page { size: ${paper.cssSize}; margin: ${margins.top}mm ${margins.right}mm ${margins.bottom}mm ${margins.left}mm; }
${BASE_CSS}
</style>
</head>
<body style="${paperAttrs}">
<main class="paper">
${renderLetterhead(template?.letterhead)}
${blocksHtml}
${footerHtml}
</main>
</body>
</html>`;
}

export function openPrintWindow(html: string): boolean {
    if (typeof window === 'undefined') {
        return false;
    }

    const printWindow = window.open('', '_blank', 'width=900,height=700');

    if (!printWindow) {
        return false;
    }

    printWindow.document.open();
    printWindow.document.write(html);
    printWindow.document.close();
    printWindow.focus();
    window.setTimeout(() => {
        try {
            printWindow.print();
        } catch {
            // The user can still print manually from the opened window.
        }
    }, 200);

    return true;
}

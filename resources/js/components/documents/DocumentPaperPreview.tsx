import type { ReactNode } from 'react';

import type { DocumentBlock, IssueResponse, Letterhead, MarginsMm } from '../../types';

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

function paperWidthPx(pageSize: string): number {
    return (pageSize || '').trim().toUpperCase() === 'F4' ? 813 : 794;
}

function fontFamilyCss(family: string): string {
    if ((family || '').toLowerCase().includes('arial')) {
        return 'Arial, Helvetica, sans-serif';
    }

    return "'Times New Roman', Times, serif";
}

function PreviewLetterhead({ letterhead }: { letterhead?: Letterhead | null }) {
    if (!letterhead) {
        return null;
    }

    const lines = [letterhead.line1, letterhead.line2, letterhead.line3]
        .map((line) => text(line).trim())
        .filter((line) => line !== '');
    const borderStyle = text(letterhead.border_style) || 'none';

    if (lines.length === 0 && borderStyle === 'none') {
        return null;
    }

    const align =
        letterhead.layout === 'center' || letterhead.layout === 'header' || letterhead.layout === 'banner'
            ? 'center'
            : 'left';
    const borderCss =
        borderStyle === 'double' ? '3px double #111' : borderStyle === 'single' ? '1px solid #111' : undefined;

    return (
        <header style={{ textAlign: align, borderBottom: borderCss, paddingBottom: '4mm', marginBottom: '6mm' }}>
            {lines.map((line, index) => (
                <div
                    key={`${index}-${line}`}
                    style={{
                        lineHeight: 1.3,
                        fontSize: index === 0 ? '1.15em' : index === 1 ? '0.95em' : '0.85em',
                        fontWeight: index === 0 ? 700 : undefined,
                        textTransform: index === 0 ? 'uppercase' : undefined,
                        color: index === 2 ? '#333' : undefined,
                        whiteSpace: 'pre-wrap',
                    }}
                >
                    {line}
                </div>
            ))}
        </header>
    );
}

function renderSignatureColumn(roleTitle: string, signerName: string, signerNip: string, hasImage: boolean) {
    const nip = formatNip(signerNip);

    return (
        <div style={{ flex: '1 1 0', minWidth: 0 }}>
            {roleTitle !== '' ? <div style={{ marginBottom: '1mm' }}>{roleTitle}</div> : null}
            <div
                style={{
                    height: hasImage ? '20mm' : '18mm',
                    marginBottom: hasImage ? '1mm' : undefined,
                    border: hasImage ? '1px dashed #9ca3af' : undefined,
                    borderRadius: hasImage ? 2 : undefined,
                }}
            />
            <div style={{ minHeight: '1.2em', fontWeight: 700, textDecoration: 'underline', whiteSpace: 'pre-wrap' }}>
                {signerName}
            </div>
            {nip !== '' ? <div style={{ fontSize: '0.9em' }}>{nip}</div> : null}
        </div>
    );
}

function renderBlockInner(block: DocumentBlock, response: IssueResponse): ReactNode {
    const variables = response.variables ?? {};

    if (block.type === 'title_number') {
        const title = text(block.title).trim();
        const number = filledOr(block.number_template, text(variables.letter_number).trim());
        const attachment = text(block.attachment_label).trim();

        if (title === '' && number === '' && attachment === '') {
            return null;
        }

        return (
            <section className="mb-6 text-center" style={{ breakInside: 'avoid' }}>
                {title !== '' ? <h1 className="m-0 text-[1.15em] font-bold tracking-wide uppercase">{title}</h1> : null}
                {number !== '' ? <p className="mt-2 mb-0 font-semibold">{number}</p> : null}
                {attachment !== '' ? <p className="mt-1 mb-0 text-[0.9em]">{attachment}</p> : null}
            </section>
        );
    }

    if (block.type === 'letter_meta') {
        const subject = text(block.subject).trim();
        const recipient = text(block.recipient_block).trim();
        const dateLine = [text(variables.issue_city).trim(), text(variables.letter_date).trim()]
            .filter((part) => part !== '')
            .join(', ');
        const showRight = Boolean(block.show_date_right) && dateLine !== '';

        if (subject === '' && recipient === '' && !showRight) {
            return null;
        }

        return (
            <section className="mb-5 flex items-start justify-between gap-6">
                <div className="min-w-0">
                    {subject !== '' ? (
                        <div className="mb-1">
                            <strong>Perihal:</strong> {subject}
                        </div>
                    ) : null}
                    {recipient !== '' ? <div className="whitespace-pre-wrap">{recipient}</div> : null}
                </div>
                {showRight ? <div className="shrink-0 text-right whitespace-nowrap">{dateLine}</div> : null}
            </section>
        );
    }

    if (block.type === 'paragraph') {
        const body = text(block.body);

        if (body.trim() === '') {
            return null;
        }

        const rawAlign = text(block.align);
        const align = ['left', 'right', 'center', 'justify'].includes(rawAlign) ? rawAlign : 'justify';

        return (
            <section>
                <p
                    style={{
                        margin: '0 0 3.5mm',
                        textAlign: align as 'left' | 'right' | 'center' | 'justify',
                        whiteSpace: 'pre-wrap',
                    }}
                >
                    {body}
                </p>
            </section>
        );
    }

    if (block.type === 'grid_table') {
        const columns = Array.isArray(block.columns) ? block.columns.map((column) => text(column)) : [];
        const cells = Array.isArray(block.cells) ? block.cells : [];

        if (columns.length === 0 && cells.length === 0) {
            return null;
        }

        const columnCount = columns.length > 0 ? columns.length : (cells[0]?.length ?? 0);

        return (
            <section className="mb-4 overflow-x-auto">
                <table style={{ width: '100%', borderCollapse: 'collapse' }}>
                    {columns.length > 0 ? (
                        <thead>
                            <tr>
                                {columns.map((column, index) => (
                                    <th
                                        key={`${index}-${column}`}
                                        style={{
                                            border: '1px solid #111',
                                            padding: '1.5mm 2mm',
                                            textAlign: 'left',
                                            verticalAlign: 'top',
                                            fontWeight: 700,
                                            whiteSpace: 'pre-wrap',
                                        }}
                                    >
                                        {column}
                                    </th>
                                ))}
                            </tr>
                        </thead>
                    ) : null}
                    <tbody>
                        {cells.map((row, rowIndex) => {
                            const values = Array.isArray(row) ? row.map((cell) => text(cell)) : [];
                            const padded = [...values];

                            while (padded.length < columnCount) {
                                padded.push('');
                            }

                            return (
                                <tr key={rowIndex}>
                                    {padded.map((cell, cellIndex) => (
                                        <td
                                            key={cellIndex}
                                            style={{
                                                border: '1px solid #111',
                                                padding: '1.5mm 2mm',
                                                textAlign: 'left',
                                                verticalAlign: 'top',
                                                whiteSpace: 'pre-wrap',
                                            }}
                                        >
                                            {cell}
                                        </td>
                                    ))}
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </section>
        );
    }

    if (block.type === 'field_table') {
        const intro = text(block.intro).trim();
        const rows = (Array.isArray(block.rows) ? block.rows : []).filter(
            (row) => text(row?.label).trim() !== '' || text(row?.value_template).trim() !== '',
        );

        if (intro === '' && rows.length === 0) {
            return null;
        }

        return (
            <section className="mb-4">
                {intro !== '' ? <p style={{ margin: '0 0 2mm', whiteSpace: 'pre-wrap' }}>{intro}</p> : null}
                {rows.length > 0 ? (
                    <table style={{ width: '100%', borderCollapse: 'collapse' }}>
                        <tbody>
                            {rows.map((row, index) => (
                                <tr key={row.id || index}>
                                    <th
                                        style={{
                                            width: '34%',
                                            border: '1px solid #111',
                                            padding: '1.2mm 2mm',
                                            textAlign: 'left',
                                            verticalAlign: 'top',
                                            fontWeight: 600,
                                        }}
                                    >
                                        {text(row.label)}
                                    </th>
                                    <td
                                        style={{
                                            border: '1px solid #111',
                                            padding: '1.2mm 2mm',
                                            verticalAlign: 'top',
                                            whiteSpace: 'pre-wrap',
                                        }}
                                    >
                                        {text(row.value_template)}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                ) : null}
            </section>
        );
    }

    if (block.type === 'signature') {
        const layout = ['right', 'left', 'dual'].includes(text(block.layout)) ? text(block.layout) : 'right';
        const roleTitle = filledOr(block.role_title, text(variables.signer_title));
        const signerName = filledOr(block.signer_name, text(variables.signer_name));
        const signerNip = filledOr(block.signer_nip, text(variables.signer_nip));
        const hasImage = text(block.signature_image_asset_id).trim() !== '';
        const city = filledOr(block.city_template, text(variables.issue_city).trim());
        const dateLine = [city.trim(), text(variables.letter_date).trim()].filter((part) => part !== '').join(', ');
        const showDate = !block.omit_signature_date && dateLine !== '';
        const secondRole = text(block.secondary_role_title);
        const secondName = text(block.secondary_signer_name);
        const secondNip = text(block.secondary_signer_nip);

        if (
            roleTitle === '' &&
            signerName === '' &&
            signerNip === '' &&
            secondRole === '' &&
            secondName === '' &&
            secondNip === ''
        ) {
            return null;
        }

        if (layout === 'dual') {
            return (
                <section className="mt-8" style={{ breakInside: 'avoid' }}>
                    {showDate ? (
                        <div style={{ textAlign: 'right', marginBottom: '1.5mm', fontSize: '0.95em' }}>{dateLine}</div>
                    ) : null}
                    <div className="flex justify-between gap-10">
                        {renderSignatureColumn(roleTitle, signerName, signerNip, hasImage)}
                        {renderSignatureColumn(secondRole, secondName, secondNip, secondName.trim() !== '' && hasImage)}
                    </div>
                </section>
            );
        }

        return (
            <section className="mt-8" style={{ breakInside: 'avoid' }}>
                <div
                    style={{
                        width: '72mm',
                        maxWidth: '100%',
                        marginLeft: layout === 'left' ? 0 : 'auto',
                    }}
                >
                    {showDate ? <div style={{ marginBottom: '1.5mm', fontSize: '0.95em' }}>{dateLine}</div> : null}
                    {renderSignatureColumn(roleTitle, signerName, signerNip, hasImage)}
                </div>
            </section>
        );
    }

    if (block.type === 'image') {
        const width =
            typeof block.width_mm === 'number' && Number.isFinite(block.width_mm)
                ? Math.min(160, Math.max(10, block.width_mm))
                : 50;
        const rawAlign = text(block.align);
        const align = ['left', 'right', 'center'].includes(rawAlign) ? rawAlign : 'center';
        const caption = text(block.caption).trim();

        return (
            <section className="mb-4" style={{ textAlign: align as 'left' | 'right' | 'center', breakInside: 'avoid' }}>
                <div
                    style={{
                        display: 'inline-block',
                        width: `${width}mm`,
                        maxWidth: '100%',
                        boxSizing: 'border-box',
                        padding: '10mm 3mm',
                        border: '1px dashed #9ca3af',
                        color: '#4b5563',
                        fontSize: '0.85em',
                        textAlign: 'center',
                        whiteSpace: 'pre-wrap',
                    }}
                >
                    {caption || 'Gambar'}
                </div>
            </section>
        );
    }

    if (block.type === 'tembusan') {
        const items = (Array.isArray(block.items) ? block.items : [])
            .map((item) => text(item).trim())
            .filter((item) => item !== '');

        if (items.length === 0) {
            return null;
        }

        return (
            <section className="mt-6" style={{ fontSize: '0.9em' }}>
                <div className="font-bold">Tembusan:</div>
                <ol style={{ margin: '1mm 0 0', paddingLeft: '6mm' }}>
                    {items.map((item, index) => (
                        <li key={`${index}-${item}`} className="whitespace-pre-wrap">
                            {item}
                        </li>
                    ))}
                </ol>
            </section>
        );
    }

    if (block.type === 'spacer') {
        const size =
            typeof block.size_mm === 'number' && Number.isFinite(block.size_mm)
                ? Math.min(60, Math.max(2, block.size_mm))
                : 8;

        return <div style={{ height: `${size}mm` }} />;
    }

    return null;
}

function PreviewBlock({ block, index, response }: { block: DocumentBlock; index: number; response: IssueResponse }) {
    const inner = renderBlockInner(block, response);

    if (!inner) {
        return null;
    }

    return <div style={index > 0 && block.start_new_page ? { breakBefore: 'page' } : undefined}>{inner}</div>;
}

export default function DocumentPaperPreview({ response }: { response: IssueResponse }) {
    const template = response.template;
    const paper = paperWidthPx(template?.page_size ?? 'A4');
    const margins = normalizeMargins(template?.margins_mm);
    const fontFamily = fontFamilyCss(template?.font_family ?? '');
    const fontPt =
        typeof template?.font_size_pt === 'number' &&
        Number.isFinite(template.font_size_pt) &&
        template.font_size_pt > 0
            ? template.font_size_pt
            : 12;
    const padding = {
        top: Math.max(18, Math.round(margins.top * 2.4)),
        right: Math.max(18, Math.round(margins.right * 2.4)),
        bottom: Math.max(18, Math.round(margins.bottom * 2.4)),
        left: Math.max(20, Math.round(margins.left * 2.4)),
    };
    const blocks = Array.isArray(response.rendered_blocks) ? response.rendered_blocks : [];
    const footer = text(response.footer_text).trim();

    return (
        <div className="overflow-x-auto rounded-xl border border-line bg-canvas/60 p-2 sm:p-3">
            <div
                className="mx-auto box-border bg-white shadow-[0_2px_12px_rgba(0,0,0,0.12)] ring-1 ring-black/5"
                style={{
                    width: '100%',
                    maxWidth: `${paper}px`,
                    minHeight: '420px',
                    padding: `${padding.top}px ${padding.right}px ${padding.bottom}px ${padding.left}px`,
                    color: '#111',
                    fontFamily,
                    fontSize: `${fontPt}pt`,
                    lineHeight: 1.5,
                }}
            >
                <PreviewLetterhead letterhead={template?.letterhead} />
                {blocks.map((block, index) => (
                    <PreviewBlock
                        key={`${block.id || 'block'}-${index}`}
                        block={block}
                        index={index}
                        response={response}
                    />
                ))}
                {footer !== '' ? (
                    <footer
                        style={{
                            marginTop: '10mm',
                            paddingTop: '2mm',
                            borderTop: '1px solid #999',
                            color: '#555',
                            fontSize: '0.8em',
                            whiteSpace: 'pre-wrap',
                        }}
                    >
                        {footer}
                    </footer>
                ) : null}
            </div>
        </div>
    );
}

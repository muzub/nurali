import { useState } from 'react';

import {
    DOCUMENT_BLOCK_TYPES,
    MAX_DOCUMENT_BLOCKS,
    createDocumentBlock,
    duplicateDocumentBlock,
} from '../../lib/documents';
import type { DocumentBlock } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell } from '../ui/Field';
import DocumentBlockCard from './DocumentBlockCard';
import { documentCardClasses, documentSelectClasses } from './shared';

interface DocumentBlocksBuilderProps {
    blocks: DocumentBlock[];
    errors: Record<string, string | undefined>;
    disabled: boolean;
    defaultNumberPattern: string;
    onChange: (blocks: DocumentBlock[]) => void;
}

export default function DocumentBlocksBuilder({
    blocks,
    errors,
    disabled,
    defaultNumberPattern,
    onChange,
}: DocumentBlocksBuilderProps) {
    const [newType, setNewType] = useState('title_number');
    const atLimit = blocks.length >= MAX_DOCUMENT_BLOCKS;

    function handleAddBlock() {
        if (disabled || atLimit) {
            return;
        }

        onChange([...blocks, createDocumentBlock(newType, { defaultNumberPattern })]);
    }

    function handleChangeBlock(index: number, next: DocumentBlock) {
        onChange(blocks.map((block, currentIndex) => (currentIndex === index ? next : block)));
    }

    function handleRemoveBlock(index: number) {
        onChange(blocks.filter((_, currentIndex) => currentIndex !== index));
    }

    function handleMoveBlock(index: number, direction: -1 | 1) {
        const target = index + direction;

        if (target < 0 || target >= blocks.length) {
            return;
        }

        const next = [...blocks];
        const [item] = next.splice(index, 1);

        if (!item) {
            return;
        }

        next.splice(target, 0, item);
        onChange(next);
    }

    function handleDuplicateBlock(index: number) {
        if (disabled || atLimit) {
            return;
        }

        const block = blocks[index];

        if (!block) {
            return;
        }

        const next = [...blocks];
        next.splice(index + 1, 0, duplicateDocumentBlock(block));
        onChange(next);
    }

    return (
        <section aria-label="Blocks dokumen" className={documentCardClasses}>
            <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Blocks
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Susun blok konten dokumen sesuai urutan tampil saat dokumen diterbitkan.
                    </p>
                </div>
                <Badge tone={blocks.length > MAX_DOCUMENT_BLOCKS ? 'warning' : 'neutral'}>
                    {blocks.length} / {MAX_DOCUMENT_BLOCKS} block
                </Badge>
            </div>

            {disabled ? (
                <p className="mb-4 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs leading-relaxed text-muted">
                    Mode baca saja: blok hanya dapat dilihat. Perubahan membutuhkan izin{' '}
                    <span className="font-mono">edit</span>.
                </p>
            ) : (
                <div className="mb-4 flex flex-col gap-2 rounded-2xl border border-black/5 bg-black/[0.02] p-3">
                    <div className="flex flex-wrap items-end gap-2">
                        <div className="w-full sm:w-64">
                            <FieldShell id="document-add-block-type" label="Tipe block baru">
                                <select
                                    id="document-add-block-type"
                                    value={newType}
                                    onChange={(event) => setNewType(event.target.value)}
                                    className={documentSelectClasses}
                                    disabled={atLimit}
                                >
                                    {DOCUMENT_BLOCK_TYPES.map((type) => (
                                        <option key={type.value} value={type.value}>
                                            {type.label}
                                        </option>
                                    ))}
                                </select>
                            </FieldShell>
                        </div>
                        <Button type="button" variant="secondary" onClick={handleAddBlock} disabled={atLimit}>
                            Tambah block
                        </Button>
                    </div>
                    {atLimit ? (
                        <p role="status" className="text-xs text-amber-800">
                            Batas maksimal {MAX_DOCUMENT_BLOCKS} block tercapai. Hapus block lain untuk menambah block
                            baru.
                        </p>
                    ) : null}
                </div>
            )}

            {errors.blocks ? (
                <p
                    role="alert"
                    className="mb-4 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-800"
                >
                    {errors.blocks}
                </p>
            ) : null}

            {blocks.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-8 text-center text-xs leading-relaxed text-muted">
                    Belum ada block. Pilih tipe block lalu tekan Tambah block untuk mulai menyusun template.
                </p>
            ) : (
                <div className="flex flex-col gap-3">
                    {blocks.map((block, index) => (
                        <DocumentBlockCard
                            key={`${block.id || 'blk'}-${index}`}
                            block={block}
                            index={index}
                            total={blocks.length}
                            errors={errors}
                            disabled={disabled}
                            onChange={(next) => handleChangeBlock(index, next)}
                            onRemove={() => handleRemoveBlock(index)}
                            onMoveUp={() => handleMoveBlock(index, -1)}
                            onMoveDown={() => handleMoveBlock(index, 1)}
                            onDuplicate={() => handleDuplicateBlock(index)}
                        />
                    ))}
                </div>
            )}
        </section>
    );
}

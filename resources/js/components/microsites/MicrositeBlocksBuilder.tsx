import {
    createMicrositeBlock,
    MAX_MICROSITE_BLOCKS,
    MICROSITE_BLOCK_TYPES,
    type MicrositeEditorErrors,
} from '../../schemas/microsites';
import type { MicrositeBlock, MicrositeBlockType } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import MicrositeBlockCard from './MicrositeBlockCard';
import { micrositeCardClasses } from './shared';

interface MicrositeBlocksBuilderProps {
    blocks: MicrositeBlock[];
    errors: MicrositeEditorErrors;
    disabled: boolean;
    onChange: (blocks: MicrositeBlock[]) => void;
}

export default function MicrositeBlocksBuilder({ blocks, errors, disabled, onChange }: MicrositeBlocksBuilderProps) {
    const atLimit = blocks.length >= MAX_MICROSITE_BLOCKS;

    function handleAdd(type: MicrositeBlockType) {
        if (disabled || atLimit) {
            return;
        }

        onChange([...blocks, createMicrositeBlock(type, blocks)]);
    }

    function handleChange(index: number, next: MicrositeBlock) {
        onChange(blocks.map((block, currentIndex) => (currentIndex === index ? next : block)));
    }

    function handleRemove(index: number) {
        onChange(blocks.filter((_, currentIndex) => currentIndex !== index));
    }

    function handleMove(index: number, direction: -1 | 1) {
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

    return (
        <section aria-label="Blok konten microsite" className={micrositeCardClasses}>
            <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Blok konten
                    </h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Susun blok yang tampil di halaman publik sesuai urutan. Setiap blok dapat dipindahkan atau
                        dihapus.
                    </p>
                </div>
                <Badge tone={blocks.length > MAX_MICROSITE_BLOCKS ? 'warning' : 'neutral'}>
                    {blocks.length} / {MAX_MICROSITE_BLOCKS} blok
                </Badge>
            </div>

            {disabled ? (
                <p className="mb-4 rounded-2xl border border-black/5 bg-black/[0.025] px-3 py-2.5 text-xs leading-relaxed text-muted">
                    Mode baca saja: blok konten hanya dapat dilihat. Perubahan membutuhkan izin{' '}
                    <span className="font-mono">edit</span>.
                </p>
            ) : (
                <div className="mb-4 flex flex-col gap-2.5 rounded-2xl border border-black/5 bg-black/[0.02] p-3">
                    <p className="text-xs font-medium text-muted">Tambah blok</p>
                    <div className="flex flex-wrap gap-2">
                        {MICROSITE_BLOCK_TYPES.map((type) => (
                            <Button
                                key={type.value}
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => handleAdd(type.value)}
                                disabled={atLimit}
                                title={type.description}
                                aria-label={`Tambah blok ${type.label}`}
                            >
                                <span aria-hidden="true" className="text-[15px] leading-none">
                                    +
                                </span>
                                {type.label}
                            </Button>
                        ))}
                    </div>
                    {atLimit ? (
                        <p role="status" className="text-xs leading-relaxed text-amber-800">
                            Batas maksimal {MAX_MICROSITE_BLOCKS} blok tercapai. Hapus blok lain untuk menambah blok
                            baru.
                        </p>
                    ) : null}
                </div>
            )}

            {errors.blocks ? (
                <p
                    role="alert"
                    className="mb-4 rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                >
                    {errors.blocks}
                </p>
            ) : null}

            {blocks.length === 0 ? (
                <p className="rounded-2xl border border-dashed border-black/10 bg-black/[0.02] px-4 py-8 text-center text-xs leading-relaxed text-muted">
                    Belum ada blok. Gunakan tombol di atas untuk menambah blok Hero, Teks, Tautan, Kontak, Statistik,
                    atau FAQ.
                </p>
            ) : (
                <div className="flex flex-col gap-3">
                    {blocks.map((block, index) => (
                        <MicrositeBlockCard
                            key={`${block.id || 'blok'}-${index}`}
                            block={block}
                            index={index}
                            total={blocks.length}
                            errors={errors}
                            disabled={disabled}
                            onChange={(next) => handleChange(index, next)}
                            onRemove={() => handleRemove(index)}
                            onMoveUp={() => handleMove(index, -1)}
                            onMoveDown={() => handleMove(index, 1)}
                        />
                    ))}
                </div>
            )}
        </section>
    );
}

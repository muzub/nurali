import { router } from '@inertiajs/react';
import { useState } from 'react';

import type { PageTemplate } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { PageSection } from './shared';

interface PageTemplatePickerProps {
    assetId: string;
    draftRevision: number;
    disabled: boolean;
    dirty: boolean;
    templates: PageTemplate[];
}

const CATEGORY_LABELS: Record<string, string> = {
    Academic: 'Akademik',
    Events: 'Acara',
    Career: 'Karier',
    Quality: 'Kualitas',
};

function categoryLabel(category: string): string {
    return CATEGORY_LABELS[category] ?? category;
}

function firstError(errors: Record<string, string | undefined>, fallback: string): string {
    for (const value of Object.values(errors)) {
        if (typeof value === 'string' && value.trim() !== '') {
            return value.trim();
        }
    }
    return fallback;
}

function templateMatches(template: PageTemplate, query: string): boolean {
    const needle = query.trim().toLowerCase();
    if (needle === '') {
        return true;
    }
    const haystack = [
        template.title,
        template.short_title,
        template.description,
        template.category,
        categoryLabel(template.category),
        ...(template.highlights ?? []),
    ]
        .join(' ')
        .toLowerCase();
    return haystack.includes(needle);
}

export default function PageTemplatePicker({
    assetId,
    draftRevision,
    disabled,
    dirty,
    templates,
}: PageTemplatePickerProps) {
    const [query, setQuery] = useState('');
    const [selectedId, setSelectedId] = useState('');
    const [applying, setApplying] = useState(false);
    const [error, setError] = useState<string | null>(null);

    if (!templates || templates.length === 0) {
        return null;
    }

    const filtered = templates.filter((template) => templateMatches(template, query));
    const selected = templates.find((template) => template.id === selectedId) ?? null;
    const applyDisabled = disabled || dirty || applying || selected === null;

    function handleApply() {
        if (!selected || applyDisabled) {
            return;
        }
        setError(null);
        setApplying(true);
        router.post(
            `/pages/${encodeURIComponent(assetId)}/template`,
            { template_id: selected.id, expected_revision: draftRevision },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setError(null);
                },
                onError: (errors) => {
                    setError(firstError(errors, 'Template halaman gagal diterapkan. Coba lagi.'));
                },
                onFinish: () => setApplying(false),
            },
        );
    }

    return (
        <PageSection
            title="Template halaman"
            description="Mulai cepat dari template siap pakai. Menerapkan template akan mengganti seluruh field draft dan memperbarui pengaturan persetujuan, tiket, serta kriteria review."
        >
            <div className="flex flex-col gap-4">
                {dirty ? (
                    <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                        Simpan draf atau muat ulang halaman sebelum menerapkan template agar perubahan yang belum
                        disimpan tidak tertimpa.
                    </p>
                ) : null}

                <div className="flex flex-col gap-1.5">
                    <label htmlFor="page-template-search" className="field-label">
                        Cari template
                    </label>
                    <input
                        id="page-template-search"
                        type="search"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Contoh: seminar, survei, mentoring…"
                        disabled={disabled}
                        autoComplete="off"
                        className="input-field h-10"
                    />
                </div>

                {filtered.length === 0 ? (
                    <div className="flex flex-col items-start gap-2 surface-inset border-dashed px-4 py-5">
                        <p className="text-sm font-medium text-ink">Tidak ada template yang cocok.</p>
                        <p className="text-xs leading-relaxed text-muted">
                            Coba kata kunci lain atau hapus pencarian untuk melihat semua template.
                        </p>
                        <Button type="button" variant="secondary" size="sm" onClick={() => setQuery('')}>
                            Hapus pencarian
                        </Button>
                    </div>
                ) : (
                    <div className="grid gap-3 md:grid-cols-2">
                        {filtered.map((template) => {
                            const active = template.id === selectedId;
                            return (
                                <button
                                    key={template.id}
                                    type="button"
                                    aria-pressed={active}
                                    onClick={() => {
                                        setSelectedId(template.id);
                                        setError(null);
                                    }}
                                    disabled={disabled}
                                    className={`flex flex-col gap-2.5 rounded-[var(--r-md)] border p-3.5 text-left transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-60 ${
                                        active
                                            ? 'border-[var(--primary)] bg-[var(--surface)]'
                                            : 'border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--row-hover)]'
                                    }`}
                                >
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span
                                            aria-hidden="true"
                                            className="h-1.5 w-8 shrink-0 rounded-full"
                                            style={{ backgroundColor: template.color }}
                                        />
                                        <Badge tone="neutral">{categoryLabel(template.category)}</Badge>
                                        {template.badge ? <Badge tone="primary">{template.badge}</Badge> : null}
                                        <span className="ml-auto font-mono text-xs text-muted tabular-nums">
                                            {template.fields.length} field
                                        </span>
                                    </div>
                                    <div>
                                        <p className="font-display text-base leading-snug font-semibold text-ink">
                                            {template.title}
                                        </p>
                                        <p className="mt-1 text-xs leading-relaxed text-muted">
                                            {template.description}
                                        </p>
                                    </div>
                                    <ul className="flex flex-col gap-1 text-xs leading-relaxed text-ink/85">
                                        {(template.highlights ?? []).slice(0, 3).map((highlight, index) => (
                                            <li
                                                key={`${template.id}-highlight-${index}`}
                                                className="flex items-start gap-1.5"
                                            >
                                                <span
                                                    aria-hidden="true"
                                                    className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--primary)]"
                                                />
                                                <span className="min-w-0 break-words">{highlight}</span>
                                            </li>
                                        ))}
                                    </ul>
                                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted">
                                        <span>
                                            {template.settings.approval ? 'Dengan persetujuan' : 'Tanpa persetujuan'}
                                        </span>
                                        <span>{template.settings.ticket ? 'Tiket check-in' : 'Tanpa tiket'}</span>
                                        {template.settings.enable_sla_tracking ? (
                                            <span>SLA {template.settings.sla_hours} jam</span>
                                        ) : null}
                                        {(template.settings.review_criteria?.length ?? 0) > 0 ? (
                                            <span>{template.settings.review_criteria?.length} kriteria review</span>
                                        ) : null}
                                    </div>
                                </button>
                            );
                        })}
                    </div>
                )}

                {selected ? (
                    <div className="flex flex-col gap-3 surface-inset p-3.5">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="min-w-0">
                                <p className="text-xs font-semibold text-ink">Template dipilih: {selected.title}</p>
                                <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                    Field dan pengaturan draft saat ini akan diganti. Judul, slug, dan deskripsi halaman
                                    tidak berubah.
                                </p>
                            </div>
                            <Button type="button" onClick={handleApply} disabled={applyDisabled}>
                                {applying ? 'Menerapkan…' : 'Terapkan template'}
                            </Button>
                        </div>
                    </div>
                ) : (
                    <p className="text-xs leading-relaxed text-muted">
                        Pilih salah satu kartu template di atas untuk melihat ringkasan dan tombol terapkan.
                    </p>
                )}

                {error ? (
                    <p role="alert" className="text-xs leading-relaxed text-[var(--danger-ink)]">
                        {error}
                    </p>
                ) : null}
            </div>
        </PageSection>
    );
}

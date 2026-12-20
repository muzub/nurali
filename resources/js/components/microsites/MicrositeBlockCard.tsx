import { useEffect, useRef, useState } from 'react';

import {
    isGenericMapTitle,
    isShortGoogleMapsLink,
    MAP_LABEL_MAX,
    mapEmbedUrl,
    MAP_QUERY_MAX,
} from '../../lib/micrositeMap';
import {
    createMicrositeFaqItem,
    createMicrositeLinkItem,
    createMicrositeStatItem,
    MAX_MICROSITE_FAQ,
    MAX_MICROSITE_LINKS,
    MAX_MICROSITE_STATS,
    MICROSITE_LIMITS,
    micrositeBlockTypeLabel,
    type MicrositeEditorErrors,
} from '../../schemas/microsites';
import type {
    MicrositeBlock,
    MicrositeContactBlock,
    MicrositeFaqBlock,
    MicrositeHeroBlock,
    MicrositeLinksBlock,
    MicrositeMapBlock,
    MicrositeStatsBlock,
    MicrositeTextBlock,
} from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextareaField, TextField } from '../ui/Field';

interface BlockFieldsProps<T extends MicrositeBlock> {
    block: T;
    index: number;
    errors: MicrositeEditorErrors;
    disabled: boolean;
    onChange: (block: T) => void;
}

function HeroFields({ block, index, errors, disabled, onChange }: BlockFieldsProps<MicrositeHeroBlock>) {
    const prefix = `block-${index}`;
    const idPrefix = `microsite-block-${index}`;

    return (
        <div className="grid gap-4 md:grid-cols-2">
            <div className="md:col-span-2">
                <TextField
                    id={`${idPrefix}-title`}
                    label="Judul hero"
                    placeholder="Contoh: Halo, saya Rani — desainer produk"
                    value={block.title}
                    onChange={(event) => onChange({ ...block, title: event.target.value })}
                    error={errors[`${prefix}-title`]}
                    maxLength={MICROSITE_LIMITS.blockTitle}
                    required
                    disabled={disabled}
                    autoComplete="off"
                />
            </div>

            <div className="md:col-span-2">
                <TextField
                    id={`${idPrefix}-subtitle`}
                    label="Subjudul"
                    placeholder="Satu kalimat pendukung (opsional)"
                    value={block.subtitle}
                    onChange={(event) => onChange({ ...block, subtitle: event.target.value })}
                    error={errors[`${prefix}-subtitle`]}
                    maxLength={MICROSITE_LIMITS.heroSubtitle}
                    disabled={disabled}
                    autoComplete="off"
                />
            </div>

            <div className="md:col-span-2">
                <TextField
                    id={`${idPrefix}-image_url`}
                    label="URL gambar latar"
                    placeholder="https://…"
                    hint="Opsional. Gunakan URL http atau https."
                    value={block.image_url}
                    onChange={(event) => onChange({ ...block, image_url: event.target.value })}
                    error={errors[`${prefix}-image_url`]}
                    maxLength={MICROSITE_LIMITS.heroImageUrl}
                    inputMode="url"
                    disabled={disabled}
                    autoComplete="off"
                    spellCheck={false}
                />
            </div>

            <TextField
                id={`${idPrefix}-cta_label`}
                label="Label tombol"
                placeholder="Contoh: Hubungi saya"
                value={block.cta_label}
                onChange={(event) => onChange({ ...block, cta_label: event.target.value })}
                error={errors[`${prefix}-cta_label`]}
                maxLength={MICROSITE_LIMITS.heroCtaLabel}
                disabled={disabled}
                autoComplete="off"
            />

            <TextField
                id={`${idPrefix}-cta_url`}
                label="URL tombol"
                placeholder="https://…"
                hint="Tombol tampil bila label dan URL terisi."
                value={block.cta_url}
                onChange={(event) => onChange({ ...block, cta_url: event.target.value })}
                error={errors[`${prefix}-cta_url`]}
                maxLength={MICROSITE_LIMITS.heroCtaUrl}
                inputMode="url"
                disabled={disabled}
                autoComplete="off"
                spellCheck={false}
            />
        </div>
    );
}

function TextFields({ block, index, errors, disabled, onChange }: BlockFieldsProps<MicrositeTextBlock>) {
    const prefix = `block-${index}`;
    const idPrefix = `microsite-block-${index}`;

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${idPrefix}-title`}
                label="Judul"
                placeholder="Contoh: Tentang kami"
                hint="Opsional."
                value={block.title}
                onChange={(event) => onChange({ ...block, title: event.target.value })}
                error={errors[`${prefix}-title`]}
                maxLength={MICROSITE_LIMITS.blockTitle}
                disabled={disabled}
                autoComplete="off"
            />

            <TextareaField
                id={`${idPrefix}-body`}
                label="Isi teks"
                placeholder="Tulis paragraf atau cerita singkat…"
                rows={5}
                hint="Baris baru dipertahankan. Maksimal 5.000 karakter."
                value={block.body}
                onChange={(event) => onChange({ ...block, body: event.target.value })}
                error={errors[`${prefix}-body`]}
                maxLength={MICROSITE_LIMITS.textBody}
                required
                disabled={disabled}
            />

            <div className="flex flex-col gap-3">
                <label className="flex cursor-pointer items-center gap-2 text-sm text-ink">
                    <input
                        type="checkbox"
                        checked={block.protected === true}
                        onChange={(event) => {
                            const checked = event.target.checked;
                            onChange({ ...block, protected: checked, passcode: checked ? (block.passcode ?? '') : '' });
                        }}
                        disabled={disabled}
                        className="h-4 w-4 accent-primary"
                    />
                    Lindungi blok dengan passcode
                </label>
                <TextField
                    id={`${idPrefix}-passcode`}
                    label="Passcode"
                    type="password"
                    placeholder={block.protectedKeySet ? 'Kosongkan untuk mempertahankan' : 'Masukkan passcode blok'}
                    hint={
                        block.protectedKeySet
                            ? 'Passcode tersimpan. Isi hanya jika ingin menggantinya.'
                            : 'Wajib diisi saat mengaktifkan perlindungan blok.'
                    }
                    value={block.passcode ?? ''}
                    onChange={(event) => onChange({ ...block, passcode: event.target.value })}
                    error={errors[`${prefix}-passcode`]}
                    maxLength={200}
                    autoComplete="new-password"
                    disabled={disabled || block.protected !== true}
                />
            </div>
        </div>
    );
}

function LinksFields({ block, index, errors, disabled, onChange }: BlockFieldsProps<MicrositeLinksBlock>) {
    const prefix = `block-${index}`;
    const idPrefix = `microsite-block-${index}`;
    const items = Array.isArray(block.items) ? block.items : [];
    const atLimit = items.length >= MAX_MICROSITE_LINKS;

    function updateItem(itemIndex: number, patch: Partial<MicrositeLinksBlock['items'][number]>) {
        onChange({
            ...block,
            items: items.map((item, current) => (current === itemIndex ? { ...item, ...patch } : item)),
        });
    }

    function removeItem(itemIndex: number) {
        onChange({ ...block, items: items.filter((_, current) => current !== itemIndex) });
    }

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${idPrefix}-title`}
                label="Judul blok"
                placeholder="Contoh: Layanan"
                hint="Opsional."
                value={block.title}
                onChange={(event) => onChange({ ...block, title: event.target.value })}
                error={errors[`${prefix}-title`]}
                maxLength={MICROSITE_LIMITS.blockTitle}
                disabled={disabled}
                autoComplete="off"
            />

            <FieldShell
                id={`${idPrefix}-items`}
                label="Daftar tautan"
                error={errors[`${prefix}-items`]}
                hint="Label dan URL wajib diisi; URL hanya http atau https. Maksimal 20 tautan."
            >
                <div id={`${idPrefix}-items`} className="flex flex-col gap-2.5">
                    {items.length === 0 ? (
                        <p className="surface-inset border-dashed px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Belum ada tautan. Tambahkan tautan agar pengunjung dapat membukanya.
                        </p>
                    ) : null}

                    {items.map((item, itemIndex) => {
                        const itemPrefix = `${prefix}-item-${itemIndex}`;
                        const itemId = `${idPrefix}-item-${itemIndex}`;

                        return (
                            <div
                                key={itemIndex}
                                className="flex flex-col gap-3 rounded-xl border border-black/5 bg-white p-3"
                            >
                                <div className="flex items-center justify-between gap-2">
                                    <span className="text-xs font-medium text-muted">Tautan #{itemIndex + 1}</span>
                                    {!disabled ? (
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="sm"
                                            onClick={() => removeItem(itemIndex)}
                                            aria-label={`Hapus tautan ${itemIndex + 1}`}
                                        >
                                            Hapus
                                        </Button>
                                    ) : null}
                                </div>

                                <div className="grid gap-3 md:grid-cols-2">
                                    <TextField
                                        id={`${itemId}-label`}
                                        label="Label"
                                        placeholder="Contoh: Situs web"
                                        value={item.label}
                                        onChange={(event) => updateItem(itemIndex, { label: event.target.value })}
                                        error={errors[`${itemPrefix}-label`]}
                                        maxLength={MICROSITE_LIMITS.linkLabel}
                                        disabled={disabled}
                                        autoComplete="off"
                                    />
                                    <TextField
                                        id={`${itemId}-url`}
                                        label="URL"
                                        placeholder="https://…"
                                        value={item.url}
                                        onChange={(event) => updateItem(itemIndex, { url: event.target.value })}
                                        error={errors[`${itemPrefix}-url`]}
                                        maxLength={MICROSITE_LIMITS.linkUrl}
                                        inputMode="url"
                                        spellCheck={false}
                                        disabled={disabled}
                                        autoComplete="off"
                                    />
                                    <div className="md:col-span-2">
                                        <TextField
                                            id={`${itemId}-description`}
                                            label="Deskripsi"
                                            placeholder="Keterangan singkat (opsional)"
                                            value={item.description}
                                            onChange={(event) =>
                                                updateItem(itemIndex, { description: event.target.value })
                                            }
                                            error={errors[`${itemPrefix}-description`]}
                                            maxLength={MICROSITE_LIMITS.linkDescription}
                                            disabled={disabled}
                                            autoComplete="off"
                                        />
                                    </div>
                                </div>
                            </div>
                        );
                    })}

                    {!disabled ? (
                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => onChange({ ...block, items: [...items, createMicrositeLinkItem()] })}
                                disabled={atLimit}
                            >
                                Tambah tautan
                            </Button>
                            {atLimit ? (
                                <span role="status" className="text-xs text-amber-800">
                                    Batas {MAX_MICROSITE_LINKS} tautan tercapai.
                                </span>
                            ) : null}
                        </div>
                    ) : null}
                </div>
            </FieldShell>
        </div>
    );
}

function ContactFields({ block, index, errors, disabled, onChange }: BlockFieldsProps<MicrositeContactBlock>) {
    const prefix = `block-${index}`;
    const idPrefix = `microsite-block-${index}`;

    return (
        <div className="grid gap-4 md:grid-cols-2">
            <div className="md:col-span-2">
                <TextField
                    id={`${idPrefix}-title`}
                    label="Judul blok"
                    placeholder="Contoh: Hubungi kami"
                    hint="Opsional."
                    value={block.title}
                    onChange={(event) => onChange({ ...block, title: event.target.value })}
                    error={errors[`${prefix}-title`]}
                    maxLength={MICROSITE_LIMITS.blockTitle}
                    disabled={disabled}
                    autoComplete="off"
                />
            </div>

            <TextField
                id={`${idPrefix}-email`}
                label="Email"
                type="email"
                placeholder="nama@contoh.com"
                value={block.email}
                onChange={(event) => onChange({ ...block, email: event.target.value })}
                error={errors[`${prefix}-email`]}
                maxLength={MICROSITE_LIMITS.email}
                inputMode="email"
                disabled={disabled}
                autoComplete="off"
            />

            <TextField
                id={`${idPrefix}-phone`}
                label="Telepon"
                type="tel"
                placeholder="+62 812 3456 7890"
                value={block.phone}
                onChange={(event) => onChange({ ...block, phone: event.target.value })}
                error={errors[`${prefix}-phone`]}
                maxLength={MICROSITE_LIMITS.phone}
                inputMode="tel"
                disabled={disabled}
                autoComplete="off"
            />

            <div className="md:col-span-2">
                <TextField
                    id={`${idPrefix}-address`}
                    label="Alamat"
                    placeholder="Jl. Contoh No. 1, Bandung"
                    value={block.address}
                    onChange={(event) => onChange({ ...block, address: event.target.value })}
                    error={errors[`${prefix}-address`]}
                    maxLength={MICROSITE_LIMITS.contactAddress}
                    disabled={disabled}
                    autoComplete="off"
                />
            </div>

            <div className="md:col-span-2">
                <TextField
                    id={`${idPrefix}-website`}
                    label="Situs web"
                    placeholder="https://contoh.com"
                    hint="Gunakan URL http atau https."
                    value={block.website}
                    onChange={(event) => onChange({ ...block, website: event.target.value })}
                    error={errors[`${prefix}-website`]}
                    maxLength={MICROSITE_LIMITS.contactWebsite}
                    inputMode="url"
                    spellCheck={false}
                    disabled={disabled}
                    autoComplete="off"
                />
            </div>

            <TextField
                id={`${idPrefix}-instagram`}
                label="Instagram"
                placeholder="@namapengguna atau https://instagram.com/…"
                hint="Nama pengguna atau tautan profil (opsional)."
                value={block.instagram}
                onChange={(event) => onChange({ ...block, instagram: event.target.value })}
                error={errors[`${prefix}-instagram`]}
                maxLength={MICROSITE_LIMITS.contactInstagram}
                disabled={disabled}
                autoComplete="off"
            />

            <TextField
                id={`${idPrefix}-whatsapp`}
                label="WhatsApp"
                placeholder="0812… atau https://wa.me/62812…"
                hint="Nomor atau tautan WhatsApp (opsional)."
                value={block.whatsapp}
                onChange={(event) => onChange({ ...block, whatsapp: event.target.value })}
                error={errors[`${prefix}-whatsapp`]}
                maxLength={MICROSITE_LIMITS.contactWhatsapp}
                disabled={disabled}
                autoComplete="off"
            />
        </div>
    );
}

function StatsFields({ block, index, errors, disabled, onChange }: BlockFieldsProps<MicrositeStatsBlock>) {
    const prefix = `block-${index}`;
    const idPrefix = `microsite-block-${index}`;
    const items = Array.isArray(block.items) ? block.items : [];
    const atLimit = items.length >= MAX_MICROSITE_STATS;

    function updateItem(itemIndex: number, patch: Partial<MicrositeStatsBlock['items'][number]>) {
        onChange({
            ...block,
            items: items.map((item, current) => (current === itemIndex ? { ...item, ...patch } : item)),
        });
    }

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${idPrefix}-title`}
                label="Judul blok"
                placeholder="Contoh: Pencapaian kami"
                hint="Opsional."
                value={block.title}
                onChange={(event) => onChange({ ...block, title: event.target.value })}
                error={errors[`${prefix}-title`]}
                maxLength={MICROSITE_LIMITS.blockTitle}
                disabled={disabled}
                autoComplete="off"
            />

            <FieldShell
                id={`${idPrefix}-items`}
                label="Item statistik"
                error={errors[`${prefix}-items`]}
                hint="Label dan nilai wajib diisi. Maksimal 12 item."
            >
                <div id={`${idPrefix}-items`} className="flex flex-col gap-2.5">
                    {items.length === 0 ? (
                        <p className="surface-inset border-dashed px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Belum ada item statistik.
                        </p>
                    ) : null}

                    {items.map((item, itemIndex) => {
                        const itemPrefix = `${prefix}-item-${itemIndex}`;
                        const itemId = `${idPrefix}-item-${itemIndex}`;

                        return (
                            <div
                                key={itemIndex}
                                className="flex flex-col gap-3 rounded-xl border border-black/5 bg-white p-3"
                            >
                                <div className="flex items-center justify-between gap-2">
                                    <span className="text-xs font-medium text-muted">Statistik #{itemIndex + 1}</span>
                                    {!disabled ? (
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="sm"
                                            onClick={() =>
                                                onChange({
                                                    ...block,
                                                    items: items.filter((_, current) => current !== itemIndex),
                                                })
                                            }
                                            aria-label={`Hapus statistik ${itemIndex + 1}`}
                                        >
                                            Hapus
                                        </Button>
                                    ) : null}
                                </div>

                                <div className="grid gap-3 md:grid-cols-2">
                                    <TextField
                                        id={`${itemId}-label`}
                                        label="Label"
                                        placeholder="Contoh: Tahun pengalaman"
                                        value={item.label}
                                        onChange={(event) => updateItem(itemIndex, { label: event.target.value })}
                                        error={errors[`${itemPrefix}-label`]}
                                        maxLength={MICROSITE_LIMITS.statLabel}
                                        disabled={disabled}
                                        autoComplete="off"
                                    />
                                    <TextField
                                        id={`${itemId}-value`}
                                        label="Nilai"
                                        placeholder="Contoh: 12+"
                                        value={item.value}
                                        onChange={(event) => updateItem(itemIndex, { value: event.target.value })}
                                        error={errors[`${itemPrefix}-value`]}
                                        maxLength={MICROSITE_LIMITS.statValue}
                                        disabled={disabled}
                                        autoComplete="off"
                                    />
                                </div>
                            </div>
                        );
                    })}

                    {!disabled ? (
                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => onChange({ ...block, items: [...items, createMicrositeStatItem()] })}
                                disabled={atLimit}
                            >
                                Tambah statistik
                            </Button>
                            {atLimit ? (
                                <span role="status" className="text-xs text-amber-800">
                                    Batas {MAX_MICROSITE_STATS} item tercapai.
                                </span>
                            ) : null}
                        </div>
                    ) : null}
                </div>
            </FieldShell>
        </div>
    );
}

function FaqFields({ block, index, errors, disabled, onChange }: BlockFieldsProps<MicrositeFaqBlock>) {
    const prefix = `block-${index}`;
    const idPrefix = `microsite-block-${index}`;
    const items = Array.isArray(block.items) ? block.items : [];
    const atLimit = items.length >= MAX_MICROSITE_FAQ;

    function updateItem(itemIndex: number, patch: Partial<MicrositeFaqBlock['items'][number]>) {
        onChange({
            ...block,
            items: items.map((item, current) => (current === itemIndex ? { ...item, ...patch } : item)),
        });
    }

    return (
        <div className="flex flex-col gap-4">
            <TextField
                id={`${idPrefix}-title`}
                label="Judul blok"
                placeholder="Contoh: Pertanyaan yang sering diajukan"
                hint="Opsional."
                value={block.title}
                onChange={(event) => onChange({ ...block, title: event.target.value })}
                error={errors[`${prefix}-title`]}
                maxLength={MICROSITE_LIMITS.blockTitle}
                disabled={disabled}
                autoComplete="off"
            />

            <FieldShell
                id={`${idPrefix}-items`}
                label="Daftar pertanyaan"
                error={errors[`${prefix}-items`]}
                hint="Pertanyaan dan jawaban wajib diisi. Maksimal 20 item."
            >
                <div id={`${idPrefix}-items`} className="flex flex-col gap-2.5">
                    {items.length === 0 ? (
                        <p className="surface-inset border-dashed px-3 py-2.5 text-xs leading-relaxed text-muted">
                            Belum ada pertanyaan. Tambahkan pasangan pertanyaan dan jawaban.
                        </p>
                    ) : null}

                    {items.map((item, itemIndex) => {
                        const itemPrefix = `${prefix}-item-${itemIndex}`;
                        const itemId = `${idPrefix}-item-${itemIndex}`;

                        return (
                            <div
                                key={itemIndex}
                                className="flex flex-col gap-3 rounded-xl border border-black/5 bg-white p-3"
                            >
                                <div className="flex items-center justify-between gap-2">
                                    <span className="text-xs font-medium text-muted">FAQ #{itemIndex + 1}</span>
                                    {!disabled ? (
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="sm"
                                            onClick={() =>
                                                onChange({
                                                    ...block,
                                                    items: items.filter((_, current) => current !== itemIndex),
                                                })
                                            }
                                            aria-label={`Hapus FAQ ${itemIndex + 1}`}
                                        >
                                            Hapus
                                        </Button>
                                    ) : null}
                                </div>

                                <TextField
                                    id={`${itemId}-question`}
                                    label="Pertanyaan"
                                    placeholder="Contoh: Bagaimana cara memesan?"
                                    value={item.question}
                                    onChange={(event) => updateItem(itemIndex, { question: event.target.value })}
                                    error={errors[`${itemPrefix}-question`]}
                                    maxLength={MICROSITE_LIMITS.faqQuestion}
                                    disabled={disabled}
                                    autoComplete="off"
                                />

                                <TextareaField
                                    id={`${itemId}-answer`}
                                    label="Jawaban"
                                    placeholder="Tulis jawaban yang jelas dan ringkas…"
                                    rows={3}
                                    value={item.answer}
                                    onChange={(event) => updateItem(itemIndex, { answer: event.target.value })}
                                    error={errors[`${itemPrefix}-answer`]}
                                    maxLength={MICROSITE_LIMITS.faqAnswer}
                                    disabled={disabled}
                                />
                            </div>
                        );
                    })}

                    {!disabled ? (
                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => onChange({ ...block, items: [...items, createMicrositeFaqItem()] })}
                                disabled={atLimit}
                            >
                                Tambah pertanyaan
                            </Button>
                            {atLimit ? (
                                <span role="status" className="text-xs text-amber-800">
                                    Batas {MAX_MICROSITE_FAQ} item tercapai.
                                </span>
                            ) : null}
                        </div>
                    ) : null}
                </div>
            </FieldShell>
        </div>
    );
}

function MapFields({ block, index, errors, disabled, onChange }: BlockFieldsProps<MicrositeMapBlock>) {
    const prefix = `block-${index}`;
    const idPrefix = `microsite-block-${index}`;
    const [resolving, setResolving] = useState(false);
    const [resolveNote, setResolveNote] = useState('');
    const [resolveError, setResolveError] = useState('');
    const [previewUrl, setPreviewUrl] = useState('');
    const latestBlockRef = useRef(block);
    const onChangeRef = useRef(onChange);
    latestBlockRef.current = block;
    onChangeRef.current = onChange;

    useEffect(() => {
        const rawUrl = block.url.trim();
        if (disabled || !isShortGoogleMapsLink(rawUrl)) {
            setResolving(false);
            return;
        }
        let cancelled = false;
        const timer = window.setTimeout(() => {
            setResolving(true);
            setResolveNote('');
            setResolveError('');
            void (async () => {
                try {
                    const response = await fetch(`/api/v1/public/resolve-map?url=${encodeURIComponent(rawUrl)}`, {
                        method: 'GET',
                        headers: { Accept: 'application/json' },
                        cache: 'no-store',
                    });
                    const body: unknown = await response.json().catch(() => null);
                    if (cancelled) {
                        return;
                    }
                    if (!response.ok || typeof body !== 'object' || body === null) {
                        setResolveError(
                            'Tautan pendek belum dapat diselesaikan otomatis. Isi alamat atau query peta secara manual.',
                        );
                        return;
                    }
                    const record = body as Record<string, unknown>;
                    const resolvedUrl = typeof record.resolvedUrl === 'string' ? record.resolvedUrl.trim() : '';
                    const embedUrl = typeof record.embedUrl === 'string' ? record.embedUrl.trim() : '';
                    const placeName = typeof record.placeName === 'string' ? record.placeName.trim().slice(0, 160) : '';
                    const nextUrl = /^https?:\/\//i.test(resolvedUrl)
                        ? resolvedUrl
                        : /^https?:\/\//i.test(embedUrl)
                          ? embedUrl
                          : '';
                    if (nextUrl === '') {
                        setResolveError('Tautan Google Maps tidak memuat lokasi yang dapat dibaca.');
                        return;
                    }
                    const latest = latestBlockRef.current;
                    if (latest.url.trim() !== rawUrl) {
                        return;
                    }
                    const patch: Partial<MicrositeMapBlock> = { url: nextUrl };
                    if (placeName !== '') {
                        if (latest.map_query.trim() === '') {
                            patch.map_query = placeName;
                        }
                        if (latest.title.trim() === '' || isGenericMapTitle(latest.title)) {
                            patch.title = placeName;
                        }
                    }
                    onChangeRef.current({ ...latest, ...patch });
                    setResolveNote(
                        placeName !== ''
                            ? `Tautan dipetakan ke ${placeName}.`
                            : 'Tautan Google Maps berhasil diselesaikan.',
                    );
                } catch {
                    if (!cancelled) {
                        setResolveError('Tidak dapat terhubung ke server untuk menyelesaikan tautan pendek.');
                    }
                } finally {
                    if (!cancelled) {
                        setResolving(false);
                    }
                }
            })();
        }, 700);
        return () => {
            cancelled = true;
            window.clearTimeout(timer);
        };
    }, [block.url, disabled]);

    useEffect(() => {
        const timer = window.setTimeout(() => {
            setPreviewUrl(disabled ? '' : mapEmbedUrl(block));
        }, 700);
        return () => window.clearTimeout(timer);
    }, [block, disabled]);

    return (
        <div className="flex flex-col gap-4">
            <div className="grid gap-4 md:grid-cols-2">
                <TextField
                    id={`${idPrefix}-title`}
                    label="Judul blok"
                    placeholder="Contoh: Lokasi kami"
                    hint="Opsional. Judul generik seperti Location/Map diisi otomatis dari tautan Google Maps."
                    value={block.title}
                    onChange={(event) => onChange({ ...block, title: event.target.value })}
                    error={errors[`${prefix}-title`]}
                    maxLength={MICROSITE_LIMITS.blockTitle}
                    disabled={disabled}
                    autoComplete="off"
                />

                <TextField
                    id={`${idPrefix}-map_label`}
                    label="Label tautan peta"
                    placeholder="Buka di Google Maps"
                    value={block.map_label}
                    onChange={(event) => onChange({ ...block, map_label: event.target.value })}
                    error={errors[`${prefix}-map_label`]}
                    maxLength={MAP_LABEL_MAX}
                    disabled={disabled}
                    autoComplete="off"
                />

                <div className="md:col-span-2">
                    <TextField
                        id={`${idPrefix}-url`}
                        label="URL Google Maps"
                        placeholder="https://maps.app.goo.gl/… atau https://www.google.com/maps/…"
                        hint="Tempel tautan Google Maps. Tautan pendek maps.app.goo.gl diselesaikan otomatis."
                        value={block.url}
                        onChange={(event) => onChange({ ...block, url: event.target.value })}
                        error={errors[`${prefix}-url`]}
                        maxLength={MICROSITE_LIMITS.mapUrl}
                        inputMode="url"
                        spellCheck={false}
                        disabled={disabled}
                        autoComplete="off"
                    />
                    {resolving ? (
                        <p role="status" className="mt-1.5 text-xs text-muted">
                            Menyelesaikan tautan Google Maps…
                        </p>
                    ) : null}
                    {resolveNote !== '' && !resolving ? (
                        <p role="status" className="mt-1.5 text-xs font-medium text-ink">
                            {resolveNote}
                        </p>
                    ) : null}
                    {resolveError !== '' && !resolving ? (
                        <p role="alert" className="mt-1.5 text-xs leading-relaxed text-[var(--danger-ink)]">
                            {resolveError}
                        </p>
                    ) : null}
                </div>

                <div className="md:col-span-2">
                    <TextField
                        id={`${idPrefix}-address`}
                        label="Alamat / lokasi"
                        placeholder="Contoh: Jl. Salemba Raya No. 4, Jakarta"
                        value={block.address}
                        onChange={(event) => onChange({ ...block, address: event.target.value })}
                        error={errors[`${prefix}-address`]}
                        maxLength={MICROSITE_LIMITS.mapAddress}
                        disabled={disabled}
                        autoComplete="off"
                    />
                </div>

                <div className="md:col-span-2">
                    <TextField
                        id={`${idPrefix}-map_query`}
                        label="Query peta"
                        placeholder="Contoh: FEB UI Salemba Jakarta"
                        hint="Dipakai bila URL tidak dapat disematkan atau tautan kosong."
                        value={block.map_query}
                        onChange={(event) => onChange({ ...block, map_query: event.target.value })}
                        error={errors[`${prefix}-map_query`]}
                        maxLength={MAP_QUERY_MAX}
                        disabled={disabled}
                        autoComplete="off"
                    />
                </div>
            </div>

            {previewUrl !== '' ? (
                <div className="overflow-hidden rounded-[var(--r-md)] border border-[var(--border)]">
                    <iframe
                        src={previewUrl}
                        title="Pratinjau peta"
                        loading="lazy"
                        referrerPolicy="strict-origin-when-cross-origin"
                        sandbox="allow-scripts allow-same-origin allow-popups"
                        className="h-56 w-full border-0"
                    />
                </div>
            ) : null}
        </div>
    );
}

interface MicrositeBlockCardProps {
    block: MicrositeBlock;
    index: number;
    total: number;
    errors: MicrositeEditorErrors;
    disabled: boolean;
    onChange: (block: MicrositeBlock) => void;
    onRemove: () => void;
    onMoveUp: () => void;
    onMoveDown: () => void;
}

export default function MicrositeBlockCard({
    block,
    index,
    total,
    errors,
    disabled,
    onChange,
    onRemove,
    onMoveUp,
    onMoveDown,
}: MicrositeBlockCardProps) {
    const typeLabel = micrositeBlockTypeLabel(block.type);
    const generalError = errors[`block-${index}`];

    return (
        <article className="flex flex-col gap-4 surface-inset p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex min-w-0 flex-wrap items-center gap-2">
                    <Badge tone="neutral">Blok #{index + 1}</Badge>
                    <Badge tone="primary">{typeLabel}</Badge>
                    <code
                        className="max-w-[9rem] truncate rounded-md bg-black/[0.05] px-1.5 py-0.5 font-mono text-[11px] text-ink/75"
                        title={block.id}
                    >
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
                            aria-label={`Pindahkan blok ${typeLabel} nomor ${index + 1} ke atas`}
                        >
                            Naik
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            onClick={onMoveDown}
                            disabled={index === total - 1}
                            aria-label={`Pindahkan blok ${typeLabel} nomor ${index + 1} ke bawah`}
                        >
                            Turun
                        </Button>
                        <Button
                            type="button"
                            variant="danger"
                            size="sm"
                            onClick={onRemove}
                            aria-label={`Hapus blok ${typeLabel} nomor ${index + 1}`}
                        >
                            Hapus
                        </Button>
                    </div>
                ) : null}
            </div>

            {generalError ? (
                <p role="alert" className="text-xs leading-relaxed text-rose-700">
                    {generalError}
                </p>
            ) : null}

            {block.type === 'hero' ? (
                <HeroFields block={block} index={index} errors={errors} disabled={disabled} onChange={onChange} />
            ) : null}
            {block.type === 'text' ? (
                <TextFields block={block} index={index} errors={errors} disabled={disabled} onChange={onChange} />
            ) : null}
            {block.type === 'links' ? (
                <LinksFields block={block} index={index} errors={errors} disabled={disabled} onChange={onChange} />
            ) : null}
            {block.type === 'contact' ? (
                <ContactFields block={block} index={index} errors={errors} disabled={disabled} onChange={onChange} />
            ) : null}
            {block.type === 'stats' ? (
                <StatsFields block={block} index={index} errors={errors} disabled={disabled} onChange={onChange} />
            ) : null}
            {block.type === 'faq' ? (
                <FaqFields block={block} index={index} errors={errors} disabled={disabled} onChange={onChange} />
            ) : null}
            {block.type === 'map' ? (
                <MapFields block={block} index={index} errors={errors} disabled={disabled} onChange={onChange} />
            ) : null}
        </article>
    );
}

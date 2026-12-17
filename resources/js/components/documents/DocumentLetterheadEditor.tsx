import { FEB_UI_BANNER_DEFAULTS, FEB_UI_PRESET, parseOptionalNumberInput } from '../../lib/documents';
import type { Letterhead } from '../../types';
import { FieldShell, TextField } from '../ui/Field';
import { DocumentCheckbox, documentSelectClasses } from './shared';

interface DocumentLetterheadEditorProps {
    idPrefix: string;
    value: Letterhead;
    errors?: Record<string, string | undefined>;
    disabled?: boolean;
    onChange: (next: Letterhead) => void;
}

export default function DocumentLetterheadEditor({
    idPrefix,
    value,
    errors = {},
    disabled = false,
    onChange,
}: DocumentLetterheadEditorProps) {
    const isBanner = value.layout === 'banner';
    const showRightLogo = value.layout === 'dual';
    const showLogoLeft = isBanner || value.layout === 'left' || value.layout === 'center' || value.layout === 'header';

    function update(patch: Partial<Letterhead>) {
        onChange({ ...value, ...patch });
    }

    function handleLayoutChange(nextLayout: string) {
        const patch: Partial<Letterhead> = { layout: nextLayout };

        if (nextLayout !== 'banner') {
            patch.preset = null;
        }

        if (nextLayout === 'banner') {
            patch.logo_right_asset_id = null;

            if (value.banner_width_mm === null || value.banner_width_mm === undefined) {
                patch.banner_width_mm = FEB_UI_BANNER_DEFAULTS.width;
            }

            if (value.banner_height_mm === null || value.banner_height_mm === undefined) {
                patch.banner_height_mm = FEB_UI_BANNER_DEFAULTS.height;
            }

            if (value.banner_top_mm === null || value.banner_top_mm === undefined) {
                patch.banner_top_mm = FEB_UI_BANNER_DEFAULTS.top;
            }
        }

        update(patch);
    }

    function handlePresetChange(checked: boolean) {
        if (checked) {
            update({
                preset: FEB_UI_PRESET,
                banner_width_mm: FEB_UI_BANNER_DEFAULTS.width,
                banner_height_mm: FEB_UI_BANNER_DEFAULTS.height,
                banner_top_mm: FEB_UI_BANNER_DEFAULTS.top,
            });
            return;
        }

        update({ preset: null });
    }

    return (
        <div className="flex flex-col gap-4">
            <div className="grid gap-4 md:grid-cols-3">
                <FieldShell id={`${idPrefix}-layout`} label="Layout letterhead" error={errors.layout}>
                    <select
                        id={`${idPrefix}-layout`}
                        value={value.layout}
                        onChange={(event) => handleLayoutChange(event.target.value)}
                        aria-invalid={errors.layout ? true : undefined}
                        aria-describedby={errors.layout ? `${idPrefix}-layout-error` : undefined}
                        className={documentSelectClasses}
                        disabled={disabled}
                    >
                        <option value="left">Kiri (left)</option>
                        <option value="center">Tengah (center)</option>
                        <option value="dual">Kiri &amp; kanan (dual)</option>
                        <option value="header">Header</option>
                        <option value="banner">Banner</option>
                        <option value="none">Tanpa letterhead (none)</option>
                    </select>
                </FieldShell>

                <FieldShell id={`${idPrefix}-logo-size`} label="Ukuran logo" error={errors.logo_size}>
                    <select
                        id={`${idPrefix}-logo-size`}
                        value={value.logo_size}
                        onChange={(event) => update({ logo_size: event.target.value })}
                        aria-invalid={errors.logo_size ? true : undefined}
                        aria-describedby={errors.logo_size ? `${idPrefix}-logo-size-error` : undefined}
                        className={documentSelectClasses}
                        disabled={disabled}
                    >
                        <option value="sm">Kecil (sm)</option>
                        <option value="md">Sedang (md)</option>
                        <option value="lg">Besar (lg)</option>
                    </select>
                </FieldShell>

                <FieldShell id={`${idPrefix}-border-style`} label="Gaya garis" error={errors.border_style}>
                    <select
                        id={`${idPrefix}-border-style`}
                        value={value.border_style}
                        onChange={(event) => update({ border_style: event.target.value })}
                        aria-invalid={errors.border_style ? true : undefined}
                        aria-describedby={errors.border_style ? `${idPrefix}-border-style-error` : undefined}
                        className={documentSelectClasses}
                        disabled={disabled}
                    >
                        <option value="double">Ganda (double)</option>
                        <option value="single">Tunggal (single)</option>
                        <option value="none">Tanpa garis (none)</option>
                    </select>
                </FieldShell>
            </div>

            <div className="grid gap-4 md:grid-cols-3">
                <TextField
                    id={`${idPrefix}-line1`}
                    label="Baris 1"
                    placeholder="Nama institusi"
                    value={value.line1}
                    onChange={(event) => update({ line1: event.target.value })}
                    error={errors.line1}
                    disabled={disabled}
                    autoComplete="off"
                />
                <TextField
                    id={`${idPrefix}-line2`}
                    label="Baris 2"
                    placeholder="Alamat atau unit"
                    value={value.line2}
                    onChange={(event) => update({ line2: event.target.value })}
                    error={errors.line2}
                    disabled={disabled}
                    autoComplete="off"
                />
                <TextField
                    id={`${idPrefix}-line3`}
                    label="Baris 3"
                    placeholder="Kontak atau keterangan"
                    value={value.line3}
                    onChange={(event) => update({ line3: event.target.value })}
                    error={errors.line3}
                    disabled={disabled}
                    autoComplete="off"
                />
            </div>

            {isBanner ? (
                <div className="flex flex-col gap-4 rounded-2xl border border-black/5 bg-black/[0.02] p-3.5">
                    <div className="flex flex-col gap-1.5">
                        <DocumentCheckbox
                            id={`${idPrefix}-preset`}
                            label='Gunakan preset banner "feb-ui"'
                            description="Mengisi ukuran banner FEB UI: 188.65 × 22.05 mm, top 4 mm."
                            checked={value.preset === FEB_UI_PRESET}
                            onChange={handlePresetChange}
                            disabled={disabled}
                        />
                        {errors.preset ? (
                            <p role="alert" className="text-xs text-rose-700">
                                {errors.preset}
                            </p>
                        ) : null}
                    </div>

                    <TextField
                        id={`${idPrefix}-banner-logo-left`}
                        label="ID aset logo kiri (UUID)"
                        placeholder="00000000-0000-4000-8000-000000000000"
                        value={value.logo_left_asset_id ?? ''}
                        onChange={(event) => update({ logo_left_asset_id: event.target.value || null })}
                        error={errors.logo_left_asset_id}
                        hint="Wajib bila preset feb-ui tidak dipakai."
                        disabled={disabled}
                        autoComplete="off"
                        spellCheck={false}
                        className="font-mono"
                    />

                    <div className="grid gap-4 sm:grid-cols-3">
                        <TextField
                            id={`${idPrefix}-banner-width`}
                            label="Lebar banner (mm)"
                            type="number"
                            min={0.01}
                            max={210}
                            step={0.01}
                            value={value.banner_width_mm ?? ''}
                            onChange={(event) =>
                                update({ banner_width_mm: parseOptionalNumberInput(event.target.value) })
                            }
                            error={errors.banner_width_mm}
                            hint="0 < lebar ≤ 210 mm."
                            disabled={disabled}
                            inputMode="decimal"
                        />
                        <TextField
                            id={`${idPrefix}-banner-height`}
                            label="Tinggi banner (mm)"
                            type="number"
                            min={0.01}
                            max={48}
                            step={0.01}
                            value={value.banner_height_mm ?? ''}
                            onChange={(event) =>
                                update({ banner_height_mm: parseOptionalNumberInput(event.target.value) })
                            }
                            error={errors.banner_height_mm}
                            hint="0 < tinggi ≤ 48 mm."
                            disabled={disabled}
                            inputMode="decimal"
                        />
                        <TextField
                            id={`${idPrefix}-banner-top`}
                            label="Posisi atas (mm)"
                            type="number"
                            min={0}
                            max={55}
                            step={0.01}
                            value={value.banner_top_mm ?? ''}
                            onChange={(event) =>
                                update({ banner_top_mm: parseOptionalNumberInput(event.target.value) })
                            }
                            error={errors.banner_top_mm}
                            hint="Top ≥ 0 dan top + tinggi ≤ 55 mm."
                            disabled={disabled}
                            inputMode="decimal"
                        />
                    </div>

                    <DocumentCheckbox
                        id={`${idPrefix}-first-page-only`}
                        label="Hanya tampil di halaman pertama"
                        description="Banner tidak diulang pada halaman berikutnya."
                        checked={Boolean(value.first_page_only)}
                        onChange={(checked) => update({ first_page_only: checked })}
                        disabled={disabled}
                    />
                </div>
            ) : null}

            {!isBanner && showLogoLeft ? (
                <div className="grid gap-4 md:grid-cols-2">
                    <TextField
                        id={`${idPrefix}-logo-left`}
                        label="ID aset logo kiri (UUID, opsional)"
                        placeholder="00000000-0000-4000-8000-000000000000"
                        value={value.logo_left_asset_id ?? ''}
                        onChange={(event) => update({ logo_left_asset_id: event.target.value || null })}
                        error={errors.logo_left_asset_id}
                        disabled={disabled}
                        autoComplete="off"
                        spellCheck={false}
                        className="font-mono"
                    />
                    {showRightLogo ? (
                        <TextField
                            id={`${idPrefix}-logo-right`}
                            label="ID aset logo kanan (UUID, opsional)"
                            placeholder="00000000-0000-4000-8000-000000000000"
                            value={value.logo_right_asset_id ?? ''}
                            onChange={(event) => update({ logo_right_asset_id: event.target.value || null })}
                            error={errors.logo_right_asset_id}
                            disabled={disabled}
                            autoComplete="off"
                            spellCheck={false}
                            className="font-mono"
                        />
                    ) : null}
                </div>
            ) : null}
        </div>
    );
}

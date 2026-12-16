import type { ReactNode } from 'react';

import {
    SHORTLINK_THEMES,
    SHORTLINK_THEME_LABELS,
    safeUrl,
    type LinkFormErrors,
    type LinkFormValues,
} from '../../schemas/shortlink';
import { FieldShell, TextField, TextareaField } from '../ui/Field';
import ToggleField from './ToggleField';

const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas';

interface LinkEditorFieldsProps {
    idPrefix: string;
    values: LinkFormValues;
    errors: LinkFormErrors;
    onChange: (patch: Partial<LinkFormValues>) => void;
    disabled: boolean;
    passwordSet: boolean;
}

function parseNumberInput(raw: string): number {
    if (raw.trim() === '') {
        return 0;
    }

    const parsed = Number(raw);

    return Number.isNaN(parsed) ? 0 : parsed;
}

function EditorSection({ title, description, children }: { title: string; description: string; children: ReactNode }) {
    return (
        <section className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]">
            <div className="mb-4">
                <h2 className="font-display text-base font-bold text-ink">{title}</h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">{description}</p>
            </div>
            {children}
        </section>
    );
}

export default function LinkEditorFields({
    idPrefix,
    values,
    errors,
    onChange,
    disabled,
    passwordSet,
}: LinkEditorFieldsProps) {
    function normalizeTargetOnBlur() {
        const normalized = safeUrl(values.target);

        if (normalized) {
            onChange({ target: normalized });
        }
    }

    function normalizeFallbackOnBlur() {
        const normalized = safeUrl(values.fallback_url);

        if (normalized) {
            onChange({ fallback_url: normalized });
        }
    }

    return (
        <div className="flex flex-col gap-6">
            <EditorSection title="Tujuan & identitas" description="URL tujuan, judul, slug, dan deskripsi tautan.">
                <div className="grid gap-4 md:grid-cols-2">
                    <div className="md:col-span-2">
                        <TextField
                            id={`${idPrefix}-target`}
                            label="URL tujuan"
                            placeholder="https://example.com/tujuan"
                            value={values.target}
                            onChange={(event) => onChange({ target: event.target.value })}
                            onBlur={normalizeTargetOnBlur}
                            error={errors.target}
                            hint="Wajib berupa URL http/https yang valid."
                            inputMode="url"
                            autoComplete="url"
                            disabled={disabled}
                            required
                        />
                    </div>

                    <TextField
                        id={`${idPrefix}-title`}
                        label="Judul"
                        placeholder="Contoh: Panduan PMB"
                        value={values.title}
                        onChange={(event) => onChange({ title: event.target.value })}
                        error={errors.title}
                        hint="Opsional."
                        autoComplete="off"
                        disabled={disabled}
                    />

                    <TextField
                        id={`${idPrefix}-slug`}
                        label="Slug"
                        placeholder="panduan-pmb"
                        value={values.slug}
                        onChange={(event) => onChange({ slug: event.target.value })}
                        error={errors.slug}
                        hint="3–64 huruf kecil, angka, atau tanda hubung tunggal. Kosongkan saat draft bila belum siap dipublikasikan."
                        autoComplete="off"
                        spellCheck={false}
                        disabled={disabled}
                        className="font-mono"
                    />

                    <div className="md:col-span-2">
                        <TextareaField
                            id={`${idPrefix}-description`}
                            label="Deskripsi"
                            placeholder="Ringkasan singkat tentang tautan ini…"
                            value={values.description}
                            onChange={(event) => onChange({ description: event.target.value })}
                            error={errors.description}
                            autoComplete="off"
                            disabled={disabled}
                        />
                    </div>
                </div>
            </EditorSection>

            <EditorSection title="Mode pengalihan" description="Atur cara pengunjung dialihkan ke tujuan.">
                <div className="grid gap-4 md:grid-cols-2">
                    <FieldShell id={`${idPrefix}-redirect-mode`} label="Mode pengalihan" error={errors.redirect_mode}>
                        <select
                            id={`${idPrefix}-redirect-mode`}
                            value={values.redirect_mode}
                            onChange={(event) => onChange({ redirect_mode: event.target.value })}
                            aria-invalid={errors.redirect_mode ? true : undefined}
                            aria-describedby={errors.redirect_mode ? `${idPrefix}-redirect-mode-error` : undefined}
                            className={selectClasses}
                            disabled={disabled}
                        >
                            <option value="timer">Timer</option>
                            <option value="instant">Instant</option>
                            <option value="manual">Manual</option>
                        </select>
                    </FieldShell>

                    <TextField
                        id={`${idPrefix}-delay-seconds`}
                        label="Jeda (detik)"
                        type="number"
                        min={1}
                        max={30}
                        step={1}
                        value={values.delay_seconds}
                        onChange={(event) => onChange({ delay_seconds: parseNumberInput(event.target.value) })}
                        error={errors.delay_seconds}
                        hint="Berlaku untuk mode Timer (1–30 detik)."
                        disabled={disabled || values.redirect_mode !== 'timer'}
                        inputMode="numeric"
                    />

                    <FieldShell id={`${idPrefix}-status-code`} label="Kode status" error={errors.status_code}>
                        <select
                            id={`${idPrefix}-status-code`}
                            value={String(values.status_code)}
                            onChange={(event) => onChange({ status_code: parseNumberInput(event.target.value) })}
                            aria-invalid={errors.status_code ? true : undefined}
                            aria-describedby={errors.status_code ? `${idPrefix}-status-code-error` : undefined}
                            className={selectClasses}
                            disabled={disabled}
                        >
                            <option value="301">301 · Permanen</option>
                            <option value="302">302 · Sementara</option>
                            <option value="307">307 · Sementara (metode dipertahankan)</option>
                        </select>
                    </FieldShell>

                    <label
                        htmlFor={`${idPrefix}-open-new-tab`}
                        className={`flex items-center justify-between gap-3 rounded-xl border border-line bg-canvas/60 px-3 py-2.5 ${
                            disabled ? 'cursor-not-allowed opacity-60' : 'cursor-pointer'
                        }`}
                    >
                        <span className="flex min-w-0 flex-col">
                            <span className="text-sm font-medium text-ink">Buka di tab baru</span>
                            <span className="text-xs leading-relaxed text-muted">
                                Tautan tujuan dibuka di tab browser baru.
                            </span>
                        </span>
                        <input
                            id={`${idPrefix}-open-new-tab`}
                            type="checkbox"
                            checked={values.open_in_new_tab}
                            onChange={(event) => onChange({ open_in_new_tab: event.target.checked })}
                            disabled={disabled}
                            className="h-4 w-4 shrink-0 cursor-pointer accent-primary disabled:cursor-not-allowed"
                        />
                    </label>

                    <ToggleField
                        id={`${idPrefix}-pass-query`}
                        label="Teruskan query string"
                        description="Salin parameter query dari tautan publik ke tujuan."
                        checked={values.pass_query}
                        onChange={(checked) => onChange({ pass_query: checked })}
                        disabled={disabled}
                    />

                    <ToggleField
                        id={`${idPrefix}-show-branding`}
                        label="Tampilkan branding"
                        description="Tampilkan branding Nuralink pada halaman interstitial."
                        checked={values.show_branding}
                        onChange={(checked) => onChange({ show_branding: checked })}
                        disabled={disabled}
                    />
                </div>
            </EditorSection>

            <EditorSection
                title="Keamanan & batas"
                description="Lindungi tautan dengan password, batas waktu, fallback, dan kuota klik."
            >
                <div className="grid gap-4 md:grid-cols-2">
                    <div className="md:col-span-2">
                        <ToggleField
                            id={`${idPrefix}-protected`}
                            label="Lindungi dengan password"
                            description="Pengunjung harus memasukkan password sebelum dialihkan."
                            checked={values.protected}
                            onChange={(checked) => onChange({ protected: checked })}
                            disabled={disabled}
                        />
                    </div>

                    <TextField
                        id={`${idPrefix}-password`}
                        label="Password"
                        type="password"
                        placeholder="Minimal 4 karakter"
                        value={values.password}
                        onChange={(event) => onChange({ password: event.target.value })}
                        error={errors.password}
                        hint={
                            passwordSet
                                ? 'Kosongkan untuk mempertahankan password yang ada'
                                : 'Wajib diisi minimal 4 karakter saat tautan dilindungi.'
                        }
                        autoComplete="new-password"
                        disabled={disabled}
                    />

                    <TextField
                        id={`${idPrefix}-expires`}
                        label="Kedaluwarsa"
                        placeholder="2030-01-01T00:00:00Z"
                        value={values.expires}
                        onChange={(event) => onChange({ expires: event.target.value })}
                        error={errors.expires}
                        hint="Opsional. Format RFC3339/ISO dalam waktu UTC, mis. 2030-01-01T00:00:00Z."
                        autoComplete="off"
                        spellCheck={false}
                        disabled={disabled}
                        className="font-mono"
                    />

                    <TextField
                        id={`${idPrefix}-fallback-url`}
                        label="URL fallback"
                        placeholder="https://example.com/cadangan"
                        value={values.fallback_url}
                        onChange={(event) => onChange({ fallback_url: event.target.value })}
                        onBlur={normalizeFallbackOnBlur}
                        error={errors.fallback_url}
                        hint="Opsional, dipakai saat batas klik habis atau tujuan tidak tersedia."
                        inputMode="url"
                        autoComplete="off"
                        disabled={disabled}
                    />

                    <TextField
                        id={`${idPrefix}-max-clicks`}
                        label="Maksimal klik"
                        type="number"
                        min={0}
                        step={1}
                        placeholder="0"
                        value={values.max_clicks}
                        onChange={(event) => onChange({ max_clicks: parseNumberInput(event.target.value) })}
                        error={errors.max_clicks}
                        hint="0 = tanpa batas."
                        inputMode="numeric"
                        disabled={disabled}
                    />
                </div>
            </EditorSection>

            <EditorSection
                title="Tampilan interstitial"
                description="Sesuaikan halaman perantara untuk mode timer atau manual."
            >
                <div className="grid gap-4 md:grid-cols-2">
                    <FieldShell id={`${idPrefix}-theme-color`} label="Tema" error={errors.theme_color}>
                        <select
                            id={`${idPrefix}-theme-color`}
                            value={values.theme_color}
                            onChange={(event) => onChange({ theme_color: event.target.value })}
                            aria-invalid={errors.theme_color ? true : undefined}
                            aria-describedby={errors.theme_color ? `${idPrefix}-theme-color-error` : undefined}
                            className={selectClasses}
                            disabled={disabled}
                        >
                            {SHORTLINK_THEMES.map((theme) => (
                                <option key={theme} value={theme}>
                                    {SHORTLINK_THEME_LABELS[theme]}
                                </option>
                            ))}
                        </select>
                    </FieldShell>

                    <TextField
                        id={`${idPrefix}-custom-title`}
                        label="Judul kustom"
                        placeholder="Judul pada halaman perantara"
                        value={values.custom_title}
                        onChange={(event) => onChange({ custom_title: event.target.value })}
                        error={errors.custom_title}
                        autoComplete="off"
                        disabled={disabled}
                    />

                    <div className="md:col-span-2">
                        <TextareaField
                            id={`${idPrefix}-custom-message`}
                            label="Pesan kustom"
                            placeholder="Pesan yang ditampilkan kepada pengunjung…"
                            value={values.custom_message}
                            onChange={(event) => onChange({ custom_message: event.target.value })}
                            error={errors.custom_message}
                            disabled={disabled}
                        />
                    </div>

                    <TextField
                        id={`${idPrefix}-button-label`}
                        label="Label tombol"
                        placeholder="Buka tautan"
                        value={values.button_label}
                        onChange={(event) => onChange({ button_label: event.target.value })}
                        error={errors.button_label}
                        autoComplete="off"
                        disabled={disabled}
                    />

                    <TextField
                        id={`${idPrefix}-notice-text`}
                        label="Teks pemberitahuan"
                        placeholder="Contoh: Tautan ini akan terbuka dalam beberapa detik."
                        value={values.notice_text}
                        onChange={(event) => onChange({ notice_text: event.target.value })}
                        error={errors.notice_text}
                        autoComplete="off"
                        disabled={disabled}
                    />

                    <TextField
                        id={`${idPrefix}-og-title`}
                        label="Judul Open Graph"
                        placeholder="Judul saat dibagikan"
                        value={values.og_title}
                        onChange={(event) => onChange({ og_title: event.target.value })}
                        error={errors.og_title}
                        autoComplete="off"
                        disabled={disabled}
                    />

                    <TextField
                        id={`${idPrefix}-og-desc`}
                        label="Deskripsi Open Graph"
                        placeholder="Deskripsi saat dibagikan"
                        value={values.og_desc}
                        onChange={(event) => onChange({ og_desc: event.target.value })}
                        error={errors.og_desc}
                        autoComplete="off"
                        disabled={disabled}
                    />
                </div>
            </EditorSection>

            <EditorSection
                title="UTM"
                description="Tambahkan parameter atribusi kampanye. Kosongkan parameter yang tidak ingin dikirim."
            >
                <div className="grid gap-4 md:grid-cols-2">
                    <TextField
                        id={`${idPrefix}-utm-source`}
                        label="Source"
                        placeholder="newsletter"
                        value={values.utm_source}
                        onChange={(event) => onChange({ utm_source: event.target.value })}
                        error={errors.utm_source}
                        hint="utm_source"
                        autoComplete="off"
                        disabled={disabled}
                    />
                    <TextField
                        id={`${idPrefix}-utm-medium`}
                        label="Medium"
                        placeholder="email"
                        value={values.utm_medium}
                        onChange={(event) => onChange({ utm_medium: event.target.value })}
                        error={errors.utm_medium}
                        hint="utm_medium"
                        autoComplete="off"
                        disabled={disabled}
                    />
                    <TextField
                        id={`${idPrefix}-utm-campaign`}
                        label="Campaign"
                        placeholder="pmb-2026"
                        value={values.utm_campaign}
                        onChange={(event) => onChange({ utm_campaign: event.target.value })}
                        error={errors.utm_campaign}
                        hint="utm_campaign"
                        autoComplete="off"
                        disabled={disabled}
                    />
                    <TextField
                        id={`${idPrefix}-utm-term`}
                        label="Term"
                        placeholder="kata kunci"
                        value={values.utm_term}
                        onChange={(event) => onChange({ utm_term: event.target.value })}
                        error={errors.utm_term}
                        hint="utm_term"
                        autoComplete="off"
                        disabled={disabled}
                    />
                    <div className="md:col-span-2">
                        <TextField
                            id={`${idPrefix}-utm-content`}
                            label="Content"
                            placeholder="banner-utama"
                            value={values.utm_content}
                            onChange={(event) => onChange({ utm_content: event.target.value })}
                            error={errors.utm_content}
                            hint="utm_content"
                            autoComplete="off"
                            disabled={disabled}
                        />
                    </div>
                </div>
            </EditorSection>
        </div>
    );
}

import { DEFAULT_MICROSITE_ACCENT, normalizeHexColor } from '../../lib/micrositeTheme';
import { MICROSITE_THEME_STYLES, type MicrositeEditorErrors } from '../../schemas/microsites';
import type { MicrositeTheme, MicrositeThemeStyle } from '../../types';
import { FieldShell } from '../ui/Field';
import MicrositeMediaPicker from './MicrositeMediaPicker';
import { micrositeSelectClasses, MicrositeSection } from './shared';

interface MicrositeThemeSectionProps {
    micrositeId: string;
    theme: MicrositeTheme;
    errors: MicrositeEditorErrors;
    disabled: boolean;
    onChange: (patch: Partial<MicrositeTheme>) => void;
}

export default function MicrositeThemeSection({
    micrositeId,
    theme,
    errors,
    disabled,
    onChange,
}: MicrositeThemeSectionProps) {
    const accentError = errors['theme.accent'];
    const styleError = errors['theme.style'];
    const swatchValue = normalizeHexColor(theme.accent) ?? DEFAULT_MICROSITE_ACCENT;
    const styleDescription = MICROSITE_THEME_STYLES.find((item) => item.value === theme.style)?.description ?? '';

    return (
        <MicrositeSection title="Tema" description="Warna aksen dan gaya visual halaman publik microsite.">
            <div className="grid gap-4 md:grid-cols-2">
                <FieldShell
                    id="microsite-theme-accent"
                    label="Warna aksen"
                    error={accentError}
                    hint="Format heksadesimal #RRGGBB. Dipakai untuk tombol dan aksen halaman publik."
                >
                    <div className="flex items-center gap-2.5">
                        <input
                            type="color"
                            value={swatchValue}
                            onChange={(event) => onChange({ accent: event.target.value })}
                            disabled={disabled}
                            aria-label="Pilih warna aksen"
                            className="h-11 w-14 shrink-0 cursor-pointer rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] p-1 shadow-sm transition focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus disabled:cursor-not-allowed disabled:opacity-50"
                        />
                        <input
                            id="microsite-theme-accent"
                            type="text"
                            value={theme.accent}
                            onChange={(event) => onChange({ accent: event.target.value })}
                            placeholder="#0f7a4f"
                            maxLength={7}
                            spellCheck={false}
                            autoComplete="off"
                            disabled={disabled}
                            aria-invalid={accentError ? true : undefined}
                            aria-describedby={accentError ? 'microsite-theme-accent-error' : undefined}
                            className="input-field h-11 min-w-0 flex-1 font-mono"
                        />
                    </div>
                </FieldShell>

                <FieldShell
                    id="microsite-theme-style"
                    label="Gaya tampilan"
                    error={styleError}
                    hint={styleDescription || 'Minimal, Hangat, atau Berani.'}
                >
                    <select
                        id="microsite-theme-style"
                        value={theme.style}
                        onChange={(event) => onChange({ style: event.target.value as MicrositeThemeStyle })}
                        aria-invalid={styleError ? true : undefined}
                        aria-describedby={styleError ? 'microsite-theme-style-error' : undefined}
                        className={micrositeSelectClasses}
                        disabled={disabled}
                    >
                        {MICROSITE_THEME_STYLES.map((style) => (
                            <option key={style.value} value={style.value}>
                                {style.label} — {style.description}
                            </option>
                        ))}
                    </select>
                </FieldShell>
            </div>
            <div className="mt-4">
                <MicrositeMediaPicker
                    inputId="microsite-theme-background-media"
                    micrositeId={micrositeId}
                    label="Gambar latar (opsional)"
                    hint="Gambar ini tampil sebagai latar lembut di halaman publik setelah microsite diterbitkan."
                    mediaId={theme.backgroundMediaId}
                    preview="background"
                    disabled={disabled}
                    error={errors['theme.backgroundMediaId']}
                    onChange={(backgroundMediaId) => onChange({ backgroundMediaId })}
                />
            </div>
            {errors.theme ? (
                <p role="alert" className="mt-3 text-xs leading-relaxed text-rose-700">
                    {errors.theme}
                </p>
            ) : null}
        </MicrositeSection>
    );
}

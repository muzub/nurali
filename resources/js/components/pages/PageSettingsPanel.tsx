import { isUniqueFieldCandidate, type PageEditorErrors, type PageSettingsFormValues } from '../../schemas/pages';
import type { PageField } from '../../types';
import ToggleField from '../links/ToggleField';
import { FieldShell, TextField } from '../ui/Field';
import { pageCardClasses, pageSelectClasses } from './shared';

interface PageSettingsPanelProps {
    settings: PageSettingsFormValues;
    fields: PageField[];
    errors: PageEditorErrors;
    disabled: boolean;
    passwordSet: boolean;
    onChange: (patch: Partial<PageSettingsFormValues>) => void;
}

export default function PageSettingsPanel({
    settings,
    fields,
    errors,
    disabled,
    passwordSet,
    onChange,
}: PageSettingsPanelProps) {
    const uniqueCandidates = fields.filter((field) => field.id.trim() !== '' && isUniqueFieldCandidate(field.type));
    const candidateIds = uniqueCandidates.map((field) => field.id);
    const missingUniqueField = settings.unique_field_id !== '' && !candidateIds.includes(settings.unique_field_id);
    const uniqueDisabled = disabled || !settings.unique_key || uniqueCandidates.length === 0;

    return (
        <section aria-label="Pengaturan halaman" className={pageCardClasses}>
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Pengaturan halaman
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Atur pengumpulan jawaban, jadwal, keamanan, dan alur respons.
                </p>
            </div>

            <div className="flex flex-col gap-4">
                <div className="grid gap-3 md:grid-cols-2">
                    <ToggleField
                        id="page-setting-collect-responses"
                        label="Kumpulkan respons"
                        description="Terima jawaban peserta untuk halaman ini."
                        checked={settings.collect_responses}
                        onChange={(checked) => onChange({ collect_responses: checked })}
                        disabled={disabled}
                    />
                    <ToggleField
                        id="page-setting-receipt"
                        label="Tampilkan kartu receipt"
                        description="Tampilkan nomor receipt dan status setelah pengiriman."
                        checked={settings.receipt}
                        onChange={(checked) => onChange({ receipt: checked })}
                        disabled={disabled}
                    />
                    <ToggleField
                        id="page-setting-approval"
                        label="Alur persetujuan (approval)"
                        description="Respons perlu ditinjau sebelum diputuskan."
                        checked={settings.approval}
                        onChange={(checked) => onChange({ approval: checked })}
                        disabled={disabled}
                    />
                    <ToggleField
                        id="page-setting-allow-manual"
                        label="Izinkan input manual petugas"
                        description="Petugas dapat mengisi jawaban atas nama responden."
                        checked={settings.allow_manual}
                        onChange={(checked) => onChange({ allow_manual: checked })}
                        disabled={disabled}
                    />
                </div>

                <div className="grid gap-4 md:grid-cols-2">
                    <FieldShell id="page-setting-locale" label="Bahasa (locale)">
                        <select
                            id="page-setting-locale"
                            value={settings.locale}
                            onChange={(event) => onChange({ locale: event.target.value })}
                            className={pageSelectClasses}
                            disabled={disabled}
                        >
                            <option value="id">Bahasa Indonesia (id)</option>
                            <option value="en">English (en)</option>
                        </select>
                    </FieldShell>

                    <FieldShell id="page-setting-result-mode" label="Mode hasil">
                        <select
                            id="page-setting-result-mode"
                            value={settings.result_mode}
                            onChange={(event) => onChange({ result_mode: event.target.value })}
                            className={pageSelectClasses}
                            disabled={disabled}
                        >
                            <option value="personal">Personal</option>
                            <option value="aggregate">Agregat</option>
                            <option value="score">Skor</option>
                        </select>
                    </FieldShell>
                </div>

                <div className="grid gap-4 md:grid-cols-2">
                    <TextField
                        id="page-setting-start-at"
                        label="Mulai dibuka (start_at)"
                        placeholder="2026-01-01T00:00:00Z"
                        value={settings.start_at}
                        onChange={(event) => onChange({ start_at: event.target.value })}
                        error={errors.start_at}
                        hint="Format RFC3339/ISO dalam UTC. Kosong = tanpa batas."
                        autoComplete="off"
                        spellCheck={false}
                        disabled={disabled}
                        className="font-mono"
                    />
                    <TextField
                        id="page-setting-end-at"
                        label="Ditutup (end_at)"
                        placeholder="2026-01-01T00:00:00Z"
                        value={settings.end_at}
                        onChange={(event) => onChange({ end_at: event.target.value })}
                        error={errors.end_at}
                        hint="Format RFC3339/ISO dalam UTC. Kosong = tanpa batas."
                        autoComplete="off"
                        spellCheck={false}
                        disabled={disabled}
                        className="font-mono"
                    />
                </div>

                <div className="grid gap-4 md:grid-cols-2 md:items-start">
                    <ToggleField
                        id="page-setting-protected"
                        label="Lindungi dengan password"
                        description="Pengunjung harus memasukkan password sebelum mengisi formulir."
                        checked={settings.protected}
                        onChange={(checked) => onChange({ protected: checked })}
                        disabled={disabled}
                    />
                    <TextField
                        id="page-setting-password"
                        label="Password"
                        type="password"
                        placeholder="Minimal 4 karakter"
                        value={settings.password}
                        onChange={(event) => onChange({ password: event.target.value })}
                        error={errors.password}
                        hint={
                            passwordSet
                                ? 'Kosongkan untuk mempertahankan password yang ada'
                                : 'Wajib diisi minimal 4 karakter saat halaman dilindungi.'
                        }
                        autoComplete="new-password"
                        disabled={disabled || !settings.protected}
                    />
                </div>

                <div className="grid gap-4 md:grid-cols-2 md:items-start">
                    <ToggleField
                        id="page-setting-unique-key"
                        label="Wajibkan kunci unik (unique key)"
                        description="Cegah jawaban ganda berdasarkan satu field input."
                        checked={settings.unique_key}
                        onChange={(checked) => onChange({ unique_key: checked })}
                        disabled={disabled}
                    />
                    <FieldShell
                        id="page-setting-unique-field"
                        label="Field kunci unik"
                        error={errors.unique_field_id}
                        hint="Pilih field input yang nilainya harus unik."
                    >
                        <select
                            id="page-setting-unique-field"
                            value={settings.unique_field_id}
                            onChange={(event) => onChange({ unique_field_id: event.target.value })}
                            aria-invalid={errors.unique_field_id ? true : undefined}
                            aria-describedby={errors.unique_field_id ? 'page-setting-unique-field-error' : undefined}
                            className={pageSelectClasses}
                            disabled={uniqueDisabled}
                        >
                            <option value="">
                                {uniqueCandidates.length === 0 ? 'Belum ada field input' : 'Pilih field…'}
                            </option>
                            {missingUniqueField ? (
                                <option value={settings.unique_field_id}>
                                    {settings.unique_field_id} (tidak tersedia)
                                </option>
                            ) : null}
                            {uniqueCandidates.map((field) => (
                                <option key={field.id} value={field.id}>
                                    {field.label.trim() || field.id} ({field.id})
                                </option>
                            ))}
                        </select>
                    </FieldShell>
                </div>

                <div className="grid gap-3 md:grid-cols-2">
                    <ToggleField
                        id="page-setting-ticket"
                        label="Terbitkan tiket"
                        description="Buat token tiket setelah jawaban terkirim."
                        checked={settings.ticket}
                        onChange={(checked) => onChange({ ticket: checked })}
                        disabled={disabled}
                    />
                    <ToggleField
                        id="page-setting-show-tracking-stages"
                        label="Tampilkan tahap pelacakan"
                        description="Tampilkan progres tahap kepada pengisi atau petugas."
                        checked={settings.show_tracking_stages}
                        onChange={(checked) => onChange({ show_tracking_stages: checked })}
                        disabled={disabled}
                    />
                </div>
            </div>
        </section>
    );
}

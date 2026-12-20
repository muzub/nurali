import {
    createEmptyReviewCriterion,
    fieldTypeLabel,
    isContentFieldType,
    isSharedReportSelectableField,
    isUniqueFieldCandidate,
    MAX_REVIEW_CRITERIA,
    type PageEditorErrors,
    type PageSettingsFormValues,
    type ReviewCriterionFormValues,
    type SharedReportSettingsFormValues,
} from '../../schemas/pages';
import type { PageField } from '../../types';
import ToggleField from '../links/ToggleField';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField, TextareaField } from '../ui/Field';
import { pageCardClasses, pageSelectClasses } from './shared';

interface PageSettingsPanelProps {
    settings: PageSettingsFormValues;
    fields: PageField[];
    errors: PageEditorErrors;
    disabled: boolean;
    passwordSet: boolean;
    checkinPinSet: boolean;
    sharedReportPasswordSet: boolean;
    sharedReportUrl?: string | null;
    collectResponsesLocked?: boolean;
    onChange: (patch: Partial<PageSettingsFormValues>) => void;
}

export default function PageSettingsPanel({
    settings,
    fields,
    errors,
    disabled,
    passwordSet,
    checkinPinSet,
    sharedReportPasswordSet,
    sharedReportUrl = null,
    collectResponsesLocked = false,
    onChange,
}: PageSettingsPanelProps) {
    const checkinPinId = 'page-setting-checkin-pin';
    const checkinPinErrorId = `${checkinPinId}-error`;
    const checkinPinHintId = `${checkinPinId}-hint`;
    const uniqueCandidates = fields.filter((field) => field.id.trim() !== '' && isUniqueFieldCandidate(field.type));
    const candidateIds = uniqueCandidates.map((field) => field.id);
    const missingUniqueField = settings.unique_field_id !== '' && !candidateIds.includes(settings.unique_field_id);
    const uniqueDisabled = disabled || !settings.unique_key || uniqueCandidates.length === 0;
    const sharedReport = settings.shared_report;
    const htmlSharedFields: PageField[] = (settings.html_fields ?? [])
        .filter((field) => field.id.trim() !== '' && !field.sensitive)
        .map((field) => ({
            id: field.id.trim(),
            type: 'html',
            label: `${field.name} (HTML)`,
            required: field.required,
            description: '',
            placeholder: '',
            options: [],
            sensitive: false,
            default_value: '',
        }));
    const htmlSharedFieldIds = new Set(htmlSharedFields.map((field) => field.id));
    const selectableSharedFields = [...fields.filter(isSharedReportSelectableField), ...htmlSharedFields];
    const reviewCriteria = settings.review_criteria ?? [];
    const reviewFieldCandidates = fields.filter((field) => field.id.trim() !== '' && !isContentFieldType(field.type));

    function updateReviewCriteria(next: ReviewCriterionFormValues[]) {
        onChange({ review_criteria: next });
    }

    function addReviewCriterion() {
        if (disabled || reviewCriteria.length >= MAX_REVIEW_CRITERIA) {
            return;
        }
        updateReviewCriteria([...reviewCriteria, createEmptyReviewCriterion()]);
    }

    function updateReviewCriterion(index: number, patch: Partial<ReviewCriterionFormValues>) {
        updateReviewCriteria(
            reviewCriteria.map((criterion, currentIndex) =>
                currentIndex === index ? { ...criterion, ...patch } : criterion,
            ),
        );
    }

    function removeReviewCriterion(index: number) {
        updateReviewCriteria(reviewCriteria.filter((_, currentIndex) => currentIndex !== index));
    }

    function toggleReviewCriterionField(index: number, fieldId: string, checked: boolean) {
        const criterion = reviewCriteria[index];

        if (!criterion) {
            return;
        }

        const selected = new Set(criterion.field_ids);

        if (checked) {
            selected.add(fieldId);
        } else {
            selected.delete(fieldId);
        }

        updateReviewCriterion(index, { field_ids: Array.from(selected) });
    }

    function updateSharedReport(patch: Partial<SharedReportSettingsFormValues>) {
        onChange({ shared_report: { ...sharedReport, ...patch } });
    }

    function handleSharedReportProtectedChange(checked: boolean) {
        updateSharedReport({ protected: checked, password: checked ? sharedReport.password : '' });
    }

    function handleSharedReportFieldToggle(fieldId: string, checked: boolean) {
        const selected = new Set(sharedReport.visible_fields);

        if (checked) {
            selected.add(fieldId);
        } else {
            selected.delete(fieldId);
        }

        updateSharedReport({
            visible_fields: selectableSharedFields.map((field) => field.id.trim()).filter((id) => selected.has(id)),
        });
    }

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
                        description={
                            collectResponsesLocked
                                ? 'Selalu aktif selama pengumpulan HTML sandbox aktif.'
                                : 'Terima jawaban peserta untuk halaman ini.'
                        }
                        checked={collectResponsesLocked ? true : settings.collect_responses}
                        onChange={(checked) => onChange({ collect_responses: checked })}
                        disabled={disabled || collectResponsesLocked}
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
                    <ToggleField
                        id="page-setting-notify-officers"
                        label="Kirim tautan diskusi otomatis"
                        description="Saat respons baru masuk, buat tautan diskusi dan email ke petugas aktif di roster halaman."
                        checked={settings.notify_officers}
                        onChange={(checked) => onChange({ notify_officers: checked })}
                        disabled={disabled}
                    />
                    <ToggleField
                        id="page-setting-notify-only-on-duty"
                        label="Hanya petugas yang sedang bertugas"
                        description="Batasi pengiriman tautan diskusi otomatis ke petugas roster yang on-duty saat respons masuk."
                        checked={settings.notify_only_on_duty}
                        onChange={(checked) => onChange({ notify_only_on_duty: checked })}
                        disabled={disabled || !settings.notify_officers}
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

                <div className="flex flex-col gap-3 border-t border-black/5 pt-4">
                    <div>
                        <h3 className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Tiket &amp; check-in
                        </h3>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted">
                            Terbitkan tiket untuk peserta dan atur PIN petugas untuk check-in di lokasi.
                        </p>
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

                    <div className="grid gap-4 md:grid-cols-2 md:items-start">
                        <div className="flex flex-col">
                            <div className="flex flex-wrap items-center justify-between gap-2">
                                <label htmlFor={checkinPinId} className="field-label">
                                    PIN check-in petugas
                                </label>
                                <Badge tone={checkinPinSet ? 'success' : 'neutral'}>
                                    {checkinPinSet ? 'PIN tersimpan' : 'Belum diisi'}
                                </Badge>
                            </div>
                            <input
                                id={checkinPinId}
                                type="password"
                                inputMode="numeric"
                                pattern="[0-9]*"
                                maxLength={6}
                                autoComplete="off"
                                spellCheck={false}
                                placeholder={
                                    checkinPinSet ? 'Tersimpan — kosongkan untuk mempertahankan' : 'Belum diisi'
                                }
                                value={settings.checkin_pin}
                                onChange={(event) => onChange({ checkin_pin: event.target.value })}
                                aria-invalid={errors.checkin_pin ? true : undefined}
                                aria-describedby={errors.checkin_pin ? checkinPinErrorId : checkinPinHintId}
                                disabled={disabled}
                                className="input-field h-11"
                            />
                            {errors.checkin_pin ? (
                                <p
                                    id={checkinPinErrorId}
                                    role="alert"
                                    className="text-[13px] leading-snug text-rose-700"
                                >
                                    {errors.checkin_pin}
                                </p>
                            ) : (
                                <p id={checkinPinHintId} className="text-[13px] leading-snug text-muted">
                                    4–6 digit angka. Dipakai petugas untuk check-in tiket.
                                </p>
                            )}
                        </div>

                        <TextField
                            id="page-setting-pin-expires"
                            label="Kedaluwarsa PIN (opsional)"
                            type="datetime-local"
                            value={settings.pin_expires}
                            onChange={(event) => onChange({ pin_expires: event.target.value })}
                            error={errors.pin_expires}
                            hint="PIN hanya valid sebelum waktu ini (UTC ditampilkan sesuai waktu lokal)."
                            autoComplete="off"
                            disabled={disabled}
                        />
                    </div>
                </div>

                <div className="flex flex-col gap-3 border-t border-black/5 pt-4">
                    <div>
                        <h3 className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                            Akses pengunjung
                        </h3>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted">
                            Batasi siapa yang dapat melihat dan mengisi formulir di halaman publik.
                        </p>
                    </div>

                    <div className="grid gap-4 md:grid-cols-2 md:items-start">
                        <ToggleField
                            id="page-setting-require-ui-sign-in"
                            label="Wajib masuk dengan Google"
                            description="Pengunjung halaman publik harus masuk dengan akun Google sebelum melihat dan mengisi formulir."
                            checked={settings.require_ui_sign_in}
                            onChange={(checked) => onChange({ require_ui_sign_in: checked })}
                            disabled={disabled}
                        />
                        <TextareaField
                            id="page-setting-google-allowed-domains"
                            label="Domain Google yang diizinkan (opsional)"
                            placeholder="ui.ac.id, example.com"
                            value={settings.google_allowed_domains}
                            onChange={(event) => onChange({ google_allowed_domains: event.target.value })}
                            error={errors.google_allowed_domains}
                            hint="Pisahkan dengan koma. Kosongkan untuk memakai domain Google workspace (default ui.ac.id). Gunakan * untuk mengizinkan semua domain."
                            rows={2}
                            autoComplete="off"
                            autoCapitalize="off"
                            spellCheck={false}
                            disabled={disabled}
                            className="font-mono"
                        />
                    </div>
                </div>

                <div className="flex flex-col gap-3 border-t border-black/5 pt-4">
                    <div>
                        <h3
                            id="page-setting-review-criteria-heading"
                            className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink"
                        >
                            Kriteria tinjauan
                        </h3>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted">
                            Daftar kelengkapan yang dapat diminta petugas saat mengirim klarifikasi kepada responden.
                            Maksimal {MAX_REVIEW_CRITERIA} kriteria.
                        </p>
                    </div>

                    {errors.review_criteria ? (
                        <p id="page-setting-review-criteria-error" role="alert" className="alert alert-danger">
                            {errors.review_criteria}
                        </p>
                    ) : null}

                    {reviewCriteria.length === 0 ? (
                        <p className="surface-inset border-dashed px-3 py-2.5 text-xs text-muted">
                            Belum ada kriteria tinjauan. Tambahkan kriteria agar petugas dapat memilih kelengkapan yang
                            diminta.
                        </p>
                    ) : (
                        <ol className="flex flex-col gap-3">
                            {reviewCriteria.map((criterion, index) => {
                                const selectedFields = new Set(criterion.field_ids);

                                return (
                                    <li
                                        key={index}
                                        className="flex flex-col gap-3 surface-inset p-3.5"
                                        aria-label={`Kriteria tinjauan ${index + 1}`}
                                    >
                                        <div className="grid gap-3 md:grid-cols-2">
                                            <TextField
                                                id={`page-setting-review-criterion-${index}-id`}
                                                label="ID kriteria"
                                                placeholder="berkas"
                                                value={criterion.id}
                                                onChange={(event) =>
                                                    updateReviewCriterion(index, { id: event.target.value })
                                                }
                                                error={errors[`review_criterion-${index}-id`]}
                                                hint="Huruf kecil, angka, garis bawah, atau tanda hubung (maks. 64)."
                                                autoComplete="off"
                                                spellCheck={false}
                                                disabled={disabled}
                                                className="font-mono"
                                            />
                                            <TextField
                                                id={`page-setting-review-criterion-${index}-label`}
                                                label="Label kriteria"
                                                placeholder="Kelengkapan berkas"
                                                value={criterion.label}
                                                onChange={(event) =>
                                                    updateReviewCriterion(index, { label: event.target.value })
                                                }
                                                error={errors[`review_criterion-${index}-label`]}
                                                autoComplete="off"
                                                disabled={disabled}
                                            />
                                        </div>

                                        <div className="flex flex-col gap-2">
                                            <span className="field-label">Field terkait (opsional)</span>
                                            {reviewFieldCandidates.length === 0 ? (
                                                <p className="text-xs leading-relaxed text-muted">
                                                    Belum ada field input yang dapat dihubungkan.
                                                </p>
                                            ) : (
                                                <div className="grid gap-2 sm:grid-cols-2">
                                                    {reviewFieldCandidates.map((field) => {
                                                        const fieldId = field.id.trim();
                                                        const checkboxId = `page-setting-review-criterion-${index}-field-${fieldId}`;

                                                        return (
                                                            <label
                                                                key={fieldId}
                                                                htmlFor={checkboxId}
                                                                className={`flex items-start gap-2 rounded-xl border border-black/5 bg-white px-3 py-2 text-sm text-ink transition-colors ${
                                                                    disabled
                                                                        ? 'cursor-not-allowed opacity-60'
                                                                        : 'cursor-pointer hover:border-primary/20'
                                                                }`}
                                                            >
                                                                <input
                                                                    id={checkboxId}
                                                                    type="checkbox"
                                                                    checked={selectedFields.has(fieldId)}
                                                                    onChange={(event) =>
                                                                        toggleReviewCriterionField(
                                                                            index,
                                                                            fieldId,
                                                                            event.target.checked,
                                                                        )
                                                                    }
                                                                    disabled={disabled}
                                                                    className="mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                                                                />
                                                                <span className="min-w-0">
                                                                    <span className="block font-medium break-words">
                                                                        {field.label.trim() || fieldId}
                                                                    </span>
                                                                    <span className="mt-0.5 block text-[11px] text-muted">
                                                                        {fieldTypeLabel(field.type)} ·{' '}
                                                                        <code className="font-mono">{fieldId}</code>
                                                                    </span>
                                                                </span>
                                                            </label>
                                                        );
                                                    })}
                                                </div>
                                            )}
                                        </div>

                                        <div className="flex flex-wrap items-end justify-between gap-3">
                                            <div className="min-w-0 flex-1">
                                                <ToggleField
                                                    id={`page-setting-review-criterion-${index}-allow-na`}
                                                    label="Izinkan tidak berlaku"
                                                    description="Petugas dapat menandai kriteria ini tidak relevan untuk respons tertentu."
                                                    checked={criterion.allow_not_applicable}
                                                    onChange={(checked) =>
                                                        updateReviewCriterion(index, {
                                                            allow_not_applicable: checked,
                                                        })
                                                    }
                                                    disabled={disabled}
                                                />
                                            </div>
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="sm"
                                                onClick={() => removeReviewCriterion(index)}
                                                disabled={disabled}
                                            >
                                                Hapus kriteria
                                            </Button>
                                        </div>
                                    </li>
                                );
                            })}
                        </ol>
                    )}

                    <div>
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            onClick={addReviewCriterion}
                            disabled={disabled || reviewCriteria.length >= MAX_REVIEW_CRITERIA}
                        >
                            Tambah kriteria
                        </Button>
                    </div>
                </div>

                <div className="flex flex-col gap-3 border-t border-black/5 pt-4">
                    <div>
                        <h3
                            id="page-setting-shared-report-heading"
                            className="font-display text-[15px] leading-snug font-semibold tracking-[-0.01em] text-ink"
                        >
                            Laporan bersama
                        </h3>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted">
                            Bagikan ringkasan dan tabel jawaban sebagai portal publik hanya-baca melalui tautan khusus.
                        </p>
                    </div>

                    {errors.shared_report ? (
                        <p id="page-setting-shared-report-error" role="alert" className="alert alert-danger">
                            {errors.shared_report}
                        </p>
                    ) : null}

                    <div className="grid gap-3 md:grid-cols-2">
                        <ToggleField
                            id="page-setting-shared-report-enabled"
                            label="Aktifkan laporan bersama"
                            description="Terbitkan ringkasan agregat dan tabel jawaban di tautan publik."
                            checked={sharedReport.enabled}
                            onChange={(checked) => updateSharedReport({ enabled: checked })}
                            disabled={disabled}
                        />

                        <div className="flex flex-col justify-center gap-1 surface-inset px-3 py-2.5">
                            <span className="text-xs font-medium text-ink/80">Tautan laporan publik</span>
                            {sharedReport.enabled ? (
                                sharedReportUrl ? (
                                    <>
                                        <code className="font-mono text-[11px] break-all text-ink/80">
                                            {sharedReportUrl}
                                        </code>
                                        <span className="text-[11px] leading-relaxed text-muted">
                                            Dapat dibuka setelah halaman dipublikasikan dan pengaturan disimpan.
                                        </span>
                                    </>
                                ) : (
                                    <span className="text-[11px] leading-relaxed text-muted">
                                        Isi slug halaman untuk melihat tautan laporan publik.
                                    </span>
                                )
                            ) : (
                                <span className="text-[11px] leading-relaxed text-muted">
                                    Aktifkan laporan bersama untuk membagikan tautan publik.
                                </span>
                            )}
                        </div>
                    </div>

                    <div className="grid gap-3 md:grid-cols-2">
                        <ToggleField
                            id="page-setting-shared-report-allow-export"
                            label="Izinkan unduhan laporan"
                            description="Pengunjung dapat mengunduh laporan dalam format CSV, XLSX, atau PDF."
                            checked={sharedReport.allow_export}
                            onChange={(checked) => updateSharedReport({ allow_export: checked })}
                            disabled={disabled}
                        />
                        <ToggleField
                            id="page-setting-shared-report-id-scoped"
                            label="Hanya rekaman tertentu (ID-scoped)"
                            description="Batasi laporan ke rekaman milik identitas atau pemegang token akses."
                            checked={sharedReport.id_scoped}
                            onChange={(checked) => updateSharedReport({ id_scoped: checked })}
                            disabled={disabled}
                        />
                    </div>

                    <div className="grid gap-4 md:grid-cols-2 md:items-start">
                        <ToggleField
                            id="page-setting-shared-report-protected"
                            label="Lindungi laporan dengan password"
                            description="Pengunjung harus memasukkan password laporan sebelum membuka data."
                            checked={sharedReport.protected}
                            onChange={handleSharedReportProtectedChange}
                            disabled={disabled}
                        />

                        <div className="flex flex-col">
                            <div className="flex flex-wrap items-center justify-between gap-2">
                                <label htmlFor="page-setting-shared-report-password" className="field-label">
                                    Password laporan
                                </label>
                                <Badge tone={sharedReportPasswordSet ? 'success' : 'neutral'}>
                                    {sharedReportPasswordSet ? 'Password tersimpan' : 'Belum diisi'}
                                </Badge>
                            </div>
                            <input
                                id="page-setting-shared-report-password"
                                type="password"
                                autoComplete="off"
                                spellCheck={false}
                                placeholder={
                                    sharedReportPasswordSet
                                        ? 'Tersimpan — kosongkan untuk mempertahankan'
                                        : 'Belum diisi'
                                }
                                value={sharedReport.password}
                                onChange={(event) => updateSharedReport({ password: event.target.value })}
                                aria-invalid={errors.shared_report ? true : undefined}
                                aria-describedby={
                                    errors.shared_report
                                        ? 'page-setting-shared-report-error'
                                        : 'page-setting-shared-report-password-hint'
                                }
                                disabled={disabled || !sharedReport.protected}
                                className="input-field h-11"
                            />
                            <p
                                id="page-setting-shared-report-password-hint"
                                className="text-[13px] leading-snug text-muted"
                            >
                                {sharedReportPasswordSet
                                    ? 'Kosongkan untuk mempertahankan password yang tersimpan.'
                                    : 'Wajib diisi minimal 4 karakter saat laporan dilindungi.'}
                            </p>
                        </div>
                    </div>

                    <div className="grid gap-4 md:grid-cols-2">
                        <TextField
                            id="page-setting-shared-report-start-at"
                            label="Laporan dibuka (opsional)"
                            type="datetime-local"
                            value={sharedReport.start_at}
                            onChange={(event) => updateSharedReport({ start_at: event.target.value })}
                            hint="Kosong = langsung tersedia. Waktu mengikuti zona waktu perangkat Anda."
                            autoComplete="off"
                            disabled={disabled}
                        />
                        <TextField
                            id="page-setting-shared-report-end-at"
                            label="Laporan ditutup (opsional)"
                            type="datetime-local"
                            value={sharedReport.end_at}
                            onChange={(event) => updateSharedReport({ end_at: event.target.value })}
                            hint="Kosong = tanpa batas waktu."
                            autoComplete="off"
                            disabled={disabled}
                        />
                    </div>

                    <div className="flex flex-col gap-2 surface-inset p-3.5">
                        <div>
                            <h4 className="text-sm font-medium text-ink">Field yang ditampilkan</h4>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                Kosongkan untuk menampilkan semua field non-sensitif (kecuali PIN dan blok konten).
                            </p>
                        </div>

                        {selectableSharedFields.length === 0 ? (
                            <p className="surface-inset border-dashed px-3 py-2.5 text-xs text-muted">
                                Belum ada field yang dapat ditampilkan. Tambahkan field input terlebih dahulu.
                            </p>
                        ) : (
                            <div className="grid gap-2 sm:grid-cols-2">
                                {selectableSharedFields.map((field, index) => {
                                    const checkboxId = `page-setting-shared-report-field-${index}`;
                                    const fieldId = field.id.trim();
                                    const checked = sharedReport.visible_fields.includes(fieldId);

                                    return (
                                        <label
                                            key={fieldId}
                                            htmlFor={checkboxId}
                                            className={`flex items-start gap-2.5 rounded-xl border border-black/5 bg-white px-3 py-2.5 text-sm text-ink transition-colors ${
                                                disabled
                                                    ? 'cursor-not-allowed opacity-60'
                                                    : 'cursor-pointer hover:border-primary/20'
                                            }`}
                                        >
                                            <input
                                                id={checkboxId}
                                                type="checkbox"
                                                checked={checked}
                                                onChange={(event) =>
                                                    handleSharedReportFieldToggle(fieldId, event.target.checked)
                                                }
                                                disabled={disabled}
                                                className="mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                                            />
                                            <span className="min-w-0">
                                                <span className="block font-medium break-words">
                                                    {field.label.trim() || fieldId}
                                                </span>
                                                <span className="mt-0.5 block text-[11px] text-muted">
                                                    {htmlSharedFieldIds.has(fieldId)
                                                        ? 'HTML sandbox'
                                                        : fieldTypeLabel(field.type)}{' '}
                                                    · <code className="font-mono">{fieldId}</code>
                                                </span>
                                            </span>
                                        </label>
                                    );
                                })}
                            </div>
                        )}

                        <p className="text-[11px] leading-relaxed text-muted">
                            Jawaban dari field sensitif dan field PIN selalu dihapus dari laporan publik.
                        </p>
                    </div>
                </div>
            </div>
        </section>
    );
}

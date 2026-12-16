import { ROLE_PRESETS, type RolePreset } from '../../lib/rolePresets';

type RolePresetsPickerProps = {
    activePresetId: string | null;
    onSelect: (preset: RolePreset) => void;
};

export default function RolePresetsPicker({ activePresetId, onSelect }: RolePresetsPickerProps) {
    const activePreset = activePresetId ? (ROLE_PRESETS.find((preset) => preset.id === activePresetId) ?? null) : null;

    return (
        <fieldset className="flex flex-col gap-2">
            <legend className="text-xs font-semibold tracking-wide text-ink/80 uppercase">Mulai dari preset</legend>
            <p className="text-[11px] leading-relaxed text-muted">
                Pilih template izin untuk role kustom baru. ID dan nama yang masih kosong akan diisi otomatis, dan izin
                tetap dapat diubah manual. Preset tidak mengubah role bawaan.
            </p>

            <div className="grid grid-cols-2 gap-1.5">
                {ROLE_PRESETS.map((preset) => {
                    const active = preset.id === activePresetId;

                    return (
                        <button
                            key={preset.id}
                            type="button"
                            aria-pressed={active}
                            title={preset.description}
                            onClick={() => onSelect(preset)}
                            className={`flex flex-col gap-0.5 rounded-xl border px-2.5 py-2 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus ${
                                active
                                    ? 'border-primary bg-emerald-50/70 ring-1 ring-primary/25'
                                    : 'border-line bg-white hover:border-focus/60 hover:bg-canvas'
                            }`}
                        >
                            <span className="flex items-start justify-between gap-1.5">
                                <span className="text-xs leading-tight font-semibold text-ink">{preset.label}</span>
                                {active ? (
                                    <span className="shrink-0 text-[10px] font-semibold text-primary">Aktif</span>
                                ) : null}
                            </span>
                            <span className="text-[11px] leading-tight text-muted">
                                {preset.permissions.length} izin · {preset.category}
                            </span>
                        </button>
                    );
                })}
            </div>

            {activePreset ? (
                <div className="rounded-lg border border-primary/20 bg-primary/5 px-2.5 py-2 text-[11px] leading-relaxed text-ink/75">
                    <span className="font-semibold text-primary">{activePreset.label}</span> dipilih — izin sudah diisi
                    dan masih bisa diubah manual. {activePreset.description}
                </div>
            ) : null}
        </fieldset>
    );
}

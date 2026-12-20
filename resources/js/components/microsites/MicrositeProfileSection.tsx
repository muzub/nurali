import { MAX_MICROSITE_SOCIAL_ITEMS, MICROSITE_LIMITS, type MicrositeEditorErrors } from '../../schemas/microsites';
import type { MicrositeProfile, MicrositeSocialItem } from '../../types';
import Button from '../ui/Button';
import { TextareaField, TextField } from '../ui/Field';
import { MICRO_ICON_GROUPS, MicroIcon, isMicroIconName, resolveSocialIcon } from './micro-icons';
import MicrositeMediaPicker from './MicrositeMediaPicker';
import { MicrositeSection } from './shared';

interface MicrositeProfileSectionProps {
    micrositeId: string;
    profile: MicrositeProfile;
    errors: MicrositeEditorErrors;
    disabled: boolean;
    onChange: (patch: Partial<MicrositeProfile>) => void;
}

const VISIBILITY_FIELDS: {
    key: keyof Pick<MicrositeProfile, 'show_avatar' | 'show_title' | 'show_bio' | 'show_socials' | 'show_branding'>;
    label: string;
}[] = [
    { key: 'show_avatar', label: 'Tampilkan avatar' },
    { key: 'show_title', label: 'Tampilkan nama & headline' },
    { key: 'show_bio', label: 'Tampilkan bio' },
    { key: 'show_socials', label: 'Tampilkan tautan sosial' },
    { key: 'show_branding', label: 'Tampilkan branding Nuralink' },
];

function nextSocialId(items: MicrositeSocialItem[]): string {
    let index = items.length + 1;
    let candidate = `social-${index}`;
    while (items.some((item) => item.id === candidate)) {
        index += 1;
        candidate = `social-${index}`;
    }
    return candidate;
}

export default function MicrositeProfileSection({
    micrositeId,
    profile,
    errors,
    disabled,
    onChange,
}: MicrositeProfileSectionProps) {
    return (
        <MicrositeSection title="Profil" description="Informasi utama yang tampil di bagian atas halaman publik.">
            <div className="flex flex-col gap-4">
                <div className="grid gap-4 md:grid-cols-2">
                    <TextField
                        id="microsite-profile-display-name"
                        label="Nama tampilan"
                        placeholder="Contoh: Rani Prameswari"
                        hint="Opsional — jika kosong, judul microsite yang dipakai."
                        value={profile.display_name}
                        onChange={(event) => onChange({ display_name: event.target.value })}
                        error={errors['profile.display_name']}
                        maxLength={MICROSITE_LIMITS.displayName}
                        disabled={disabled}
                        autoComplete="off"
                    />

                    <TextField
                        id="microsite-profile-headline"
                        label="Headline"
                        placeholder="Contoh: Desainer produk & konsultan UX"
                        value={profile.headline}
                        onChange={(event) => onChange({ headline: event.target.value })}
                        error={errors['profile.headline']}
                        maxLength={MICROSITE_LIMITS.headline}
                        disabled={disabled}
                        autoComplete="off"
                    />
                </div>

                <TextareaField
                    id="microsite-profile-bio"
                    label="Bio"
                    placeholder="Ceritakan singkat tentang Anda atau organisasi Anda…"
                    rows={4}
                    hint="Baris baru dipertahankan. Maksimal 2.000 karakter."
                    value={profile.bio}
                    onChange={(event) => onChange({ bio: event.target.value })}
                    error={errors['profile.bio']}
                    maxLength={MICROSITE_LIMITS.bio}
                    disabled={disabled}
                />

                <TextField
                    id="microsite-profile-avatar-url"
                    label="URL avatar"
                    placeholder="https://…"
                    hint="Opsional. Gunakan URL http atau https menuju foto profil."
                    value={profile.avatar_url}
                    onChange={(event) => onChange({ avatar_url: event.target.value })}
                    error={errors['profile.avatar_url']}
                    maxLength={MICROSITE_LIMITS.avatarUrl}
                    inputMode="url"
                    spellCheck={false}
                    disabled={disabled}
                    autoComplete="off"
                />

                <MicrositeMediaPicker
                    inputId="microsite-profile-avatar-media"
                    micrositeId={micrositeId}
                    label="Media avatar"
                    hint="Unggah gambar untuk dipakai sebagai avatar. Bila diisi, media ini menggantikan URL avatar di halaman publik."
                    mediaId={profile.avatarMediaId}
                    preview="avatar"
                    disabled={disabled}
                    error={errors['profile.avatarMediaId']}
                    onChange={(avatarMediaId) => onChange({ avatarMediaId })}
                />

                <div className="grid gap-4 md:grid-cols-2">
                    <TextField
                        id="microsite-profile-email"
                        label="Email"
                        type="email"
                        placeholder="nama@contoh.com"
                        value={profile.email}
                        onChange={(event) => onChange({ email: event.target.value })}
                        error={errors['profile.email']}
                        maxLength={MICROSITE_LIMITS.email}
                        inputMode="email"
                        disabled={disabled}
                        autoComplete="off"
                    />

                    <TextField
                        id="microsite-profile-phone"
                        label="Telepon"
                        type="tel"
                        placeholder="+62 812 3456 7890"
                        value={profile.phone}
                        onChange={(event) => onChange({ phone: event.target.value })}
                        error={errors['profile.phone']}
                        maxLength={MICROSITE_LIMITS.phone}
                        inputMode="tel"
                        disabled={disabled}
                        autoComplete="off"
                    />
                </div>

                <TextField
                    id="microsite-profile-location"
                    label="Lokasi"
                    placeholder="Contoh: Bandung, Indonesia"
                    value={profile.location}
                    onChange={(event) => onChange({ location: event.target.value })}
                    error={errors['profile.location']}
                    maxLength={MICROSITE_LIMITS.location}
                    disabled={disabled}
                    autoComplete="off"
                />

                <fieldset className="flex flex-col gap-2 surface-inset p-3.5">
                    <legend className="px-1 text-xs font-semibold text-ink">Visibilitas profil</legend>
                    <div className="grid gap-2 sm:grid-cols-2">
                        {VISIBILITY_FIELDS.map((field) => (
                            <label key={field.key} className="flex cursor-pointer items-center gap-2 text-sm text-ink">
                                <input
                                    type="checkbox"
                                    checked={profile[field.key] !== false}
                                    onChange={(event) => onChange({ [field.key]: event.target.checked })}
                                    disabled={disabled}
                                    className="h-4 w-4 accent-primary"
                                />
                                {field.label}
                            </label>
                        ))}
                    </div>
                </fieldset>

                <div className="flex flex-col gap-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div>
                            <h3 className="text-sm font-semibold text-ink">Tautan sosial</h3>
                            <p className="mt-0.5 text-xs leading-relaxed text-muted">
                                Maksimal {MAX_MICROSITE_SOCIAL_ITEMS} tautan. URL boleh http(s), email, mailto:, atau
                                tel:.
                            </p>
                        </div>
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            disabled={disabled || profile.social_items.length >= MAX_MICROSITE_SOCIAL_ITEMS}
                            onClick={() =>
                                onChange({
                                    social_items: [
                                        ...profile.social_items,
                                        {
                                            id: nextSocialId(profile.social_items),
                                            platform: 'Instagram',
                                            label: '',
                                            icon: '',
                                            url: '',
                                            active: true,
                                        },
                                    ],
                                })
                            }
                        >
                            Tambah tautan
                        </Button>
                    </div>
                    {errors['profile.social_items'] ? (
                        <p role="alert" className="text-xs text-[var(--danger-ink)]">
                            {errors['profile.social_items']}
                        </p>
                    ) : null}
                    {profile.social_items.length === 0 ? (
                        <p className="surface-inset border-dashed px-3 py-2.5 text-xs text-muted">
                            Belum ada tautan sosial.
                        </p>
                    ) : (
                        <ul className="flex flex-col gap-2.5">
                            {profile.social_items.map((item, index) => {
                                const update = (patch: Partial<MicrositeSocialItem>) => {
                                    onChange({
                                        social_items: profile.social_items.map((current, currentIndex) =>
                                            currentIndex === index ? { ...current, ...patch } : current,
                                        ),
                                    });
                                };
                                return (
                                    <li key={item.id} className="flex flex-col gap-3 surface-inset p-3">
                                        <div className="grid gap-3 sm:grid-cols-2">
                                            <TextField
                                                id={`social-platform-${item.id}`}
                                                label="Platform"
                                                value={item.platform}
                                                onChange={(event) => update({ platform: event.target.value })}
                                                maxLength={40}
                                                disabled={disabled}
                                            />
                                            <TextField
                                                id={`social-label-${item.id}`}
                                                label="Label (opsional)"
                                                value={item.label}
                                                onChange={(event) => update({ label: event.target.value })}
                                                maxLength={80}
                                                disabled={disabled}
                                            />
                                        </div>
                                        <div className="flex flex-col gap-1.5">
                                            <label htmlFor={`social-icon-${item.id}`} className="field-label">
                                                Ikon
                                            </label>
                                            <div className="flex items-center gap-2">
                                                <span
                                                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--r-md)] bg-[var(--surface-2)] text-ink"
                                                    aria-hidden="true"
                                                >
                                                    <MicroIcon name={resolveSocialIcon(item)} />
                                                </span>
                                                <select
                                                    id={`social-icon-${item.id}`}
                                                    value={
                                                        isMicroIconName(item.icon) ? item.icon.trim().toLowerCase() : ''
                                                    }
                                                    onChange={(event) => update({ icon: event.target.value })}
                                                    disabled={disabled}
                                                    className="select-field h-10"
                                                >
                                                    <option value="">
                                                        Otomatis ({resolveSocialIcon({ ...item, icon: '' })})
                                                    </option>
                                                    {MICRO_ICON_GROUPS.map((group) => (
                                                        <optgroup key={group.label} label={group.label}>
                                                            {group.icons.map((name) => (
                                                                <option key={name} value={name}>
                                                                    {name}
                                                                </option>
                                                            ))}
                                                        </optgroup>
                                                    ))}
                                                </select>
                                            </div>
                                        </div>
                                        <TextField
                                            id={`social-url-${item.id}`}
                                            label="URL"
                                            placeholder="https://instagram.com/… atau nama@email.com"
                                            value={item.url}
                                            onChange={(event) => update({ url: event.target.value })}
                                            maxLength={500}
                                            disabled={disabled}
                                        />
                                        <div className="flex flex-wrap items-center justify-between gap-2">
                                            <label className="flex cursor-pointer items-center gap-2 text-xs text-ink">
                                                <input
                                                    type="checkbox"
                                                    checked={item.active !== false}
                                                    onChange={(event) => update({ active: event.target.checked })}
                                                    disabled={disabled}
                                                    className="h-4 w-4 accent-primary"
                                                />
                                                Tampilkan tautan ini
                                            </label>
                                            <button
                                                type="button"
                                                onClick={() =>
                                                    onChange({
                                                        social_items: profile.social_items.filter(
                                                            (_, currentIndex) => currentIndex !== index,
                                                        ),
                                                    })
                                                }
                                                disabled={disabled}
                                                className="btn btn-ghost btn-sm"
                                                aria-label={`Hapus tautan ${item.platform || item.id}`}
                                            >
                                                Hapus
                                            </button>
                                        </div>
                                    </li>
                                );
                            })}
                        </ul>
                    )}
                </div>
            </div>
        </MicrositeSection>
    );
}

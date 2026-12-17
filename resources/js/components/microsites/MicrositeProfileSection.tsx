import { MICROSITE_LIMITS, type MicrositeEditorErrors } from '../../schemas/microsites';
import type { MicrositeProfile } from '../../types';
import { TextareaField, TextField } from '../ui/Field';
import { MicrositeSection } from './shared';

interface MicrositeProfileSectionProps {
    profile: MicrositeProfile;
    errors: MicrositeEditorErrors;
    disabled: boolean;
    onChange: (patch: Partial<MicrositeProfile>) => void;
}

export default function MicrositeProfileSection({ profile, errors, disabled, onChange }: MicrositeProfileSectionProps) {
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
            </div>
        </MicrositeSection>
    );
}
